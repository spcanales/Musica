#if DEBUG && targetEnvironment(simulator)
  import Foundation
  import AVFoundation
  import MediaPlayer
  import UIKit

  // Only in debug simulators. The test writes to a separate library and never
  // replaces the user's saved queue. Fixtures are short impulses, not songs.
  @MainActor enum SimulatorCheck {
    enum Failure: Error { case check(String) }
    static let log = URL.documentsDirectory.appending(path: "checks.txt")
    static func record(_ message: String) {
      let old = (try? String(contentsOf: log, encoding: .utf8)) ?? ""
      try? (old + message + "\n").write(to: log, atomically: true, encoding: .utf8)
    }
    static func check(_ condition: Bool, _ what: String) throws {
      if !condition { throw Failure.check(what) }
      record("OK " + what)
    }
    static func wait(_ seconds: Double, _ condition: () -> Bool) async -> Bool {
      let end = Date().addingTimeInterval(seconds)
      while !condition() && Date() < end { try? await Task.sleep(for: .milliseconds(80)) }
      return condition()
    }
    static func fixture(_ bpm: Int) throws -> URL {
      let url = URL.temporaryDirectory.appending(path: "Pulse-\(bpm).caf")
      let fmt = AVAudioFormat(standardFormatWithSampleRate: 22050, channels: 2)!
      let f = try AVAudioFile(forWriting: url, settings: fmt.settings)
      let data = AVAudioPCMBuffer(pcmFormat: fmt, frameCapacity: 22050 * 14)!
      data.frameLength = data.frameCapacity
      for channel in 0..<2 {
        let p = data.floatChannelData![channel]
        p.update(repeating: 0, count: Int(data.frameLength))
        for i in stride(from: 5512, to: Int(data.frameLength), by: 22050 * 60 / bpm) {
          p[i] = 0.001
        }
      }
      try f.write(from: data)
      return url
    }

    static func run(_ player: Player, catalog: Catalog) async {
      guard let mode = ProcessInfo.processInfo.environment["MUSICA_TEST"] else { return }
      try? "".write(to: log, atomically: true, encoding: .utf8)
      do {
        for song in player.queue { player.remove(song) }
        player.library = Library()
        if mode == "download" {
          let item = try Song.remote(URL(string: "https://example.invalid/test.wav")!)
          let files = Downloads.shared
          try files.remove(item)
          files.start(item, url: URL(string: "http://127.0.0.1:18654/slow.wav")!, model: player)
          files.cancel(item)
          try check(
            await wait(5) { files.progress[item.source] == nil } && files.file(item) == nil,
            "cancelar descarga")
          files.start(item, url: URL(string: "http://127.0.0.1:18654/pulse1.wav")!, model: player)
          try check(await wait(8) { files.file(item) != nil }, "descargar archivo por HTTP local")
          player.listen(item)
          try check(await wait(5) { player.position > 0.25 }, "reproducir copia descargada")
          player.endPreview()
          try files.remove(item)
          files.start(item, url: URL(string: "http://127.0.0.1:18654/mix.m3u")!, model: player)
          try check(
            await wait(4) { files.progress[item.source] == nil } && files.file(item) == nil,
            "rechazar archivo inválido")
          record("SUCCESS")
          return
        }
        if mode == "discovery" {
          var seed = try Song.remote(
            URL(string: "https://music.youtube.com/watch?v=MRxSKFYdJQQ")!,
            name: "Apollo 11 Excerpt 2")
          seed.artist = "NASA"
          let list = Playlist(name: "Misiones", songs: [seed])
          var duplicate = try Song.remote(
            URL(string: "https://soundcloud.com/nasa/test")!,
            name: "Apollo 11 Excerpt 2 (Official Audio)")
          duplicate.artist = "@nasa"
          var another = try Song.remote(
            URL(string: "https://music.youtube.com/watch?v=5l5s9ORsKyw")!,
            name: "Apollo 17 Excerpt 14")
          another.artist = "NASA"
          player.library.playlists = [list]
          let local = Discovery.rank(
            list: list,
            groups: [.init(songs: [duplicate, another, another], reason: "Local", weight: 2)])
          try check(
            local.map(\.song.source) == [another.source], "sin duplicados ni versiones ya guardadas"
          )
          let picks = await Discovery.suggestions(list: list, library: player.library, round: 0)
          try check(
            !picks.isEmpty && picks.allSatisfy { $0.song.source != seed.source },
            "sugerencias del catálogo")
          var updated = list
          updated.songs.append(picks[0].song)
          try check(
            player.storeList(updated) && Library.load().playlists.first?.songs.count == 2
              && player.queue.isEmpty && !player.playing,
            "añadir sugerencia sin cambiar reproducción")
          record("SUCCESS")
          return
        }
        let omitted = [
          "", " ", "a", "https://example.org/private?token=test", "www.example.org",
          "a@example.org",
        ]
        try check(
          omitted.allSatisfy { SuggestionQuery(.youtube, text: $0) == nil },
          "no enviar enlaces ni entradas incompletas")
        var unique = SearchSuggestions(
          artists: [.init(name: "NASA", artwork: nil)],
          phrases: ["NASA", "nasa", "Apollo", "APOLLO", "na"])
        unique.limit(for: "na")
        try check(unique.phrases == ["Apollo"], "sugerencias sin duplicados")
        if mode == "autocomplete" || mode == "native" {
          var calls = 0
          let recovered = try await CatalogSearch.youtubeHints {
            calls += 1
            return calls == 1 ? SearchSuggestions() : unique
          }
          try check(calls == 2 && recovered.phrases == ["Apollo"], "recuperar una respuesta vacía")
        }
        if mode == "autocomplete" {
          let hints = Catalog()
          let old = Task { await hints.suggest(SuggestionQuery(.soundCloud, text: "50 ce")) }
          try await Task.sleep(for: .milliseconds(30))
          old.cancel()
          let yt = SuggestionQuery(.youtube, text: " 50 ce ")
          await hints.suggest(yt)
          await old.value
          guard let result = hints.suggestions, result.key == yt, result.key.term == "50 ce"
          else { throw Failure.check("sugerencias de otro servicio") }
          try check(!result.items.phrases.isEmpty, "completar frases")
          guard
            let artist = result.items.artists.first(where: { $0.name.lowercased() == "50 cent" })
          else { throw Failure.check("coincidencia del artista") }
          try check(
            result.items.songs.contains {
              $0.artist.contains("50 Cent") && $0.provider == .youtube
            },
            "títulos y artistas de YouTube Music")
          catalog.begin(.youtube, query: artist.name)
          try check(
            await wait(15) {
              if case .results(let songs) = catalog.state { return !songs.isEmpty }
              return false
            }, "búsqueda completa por artista")
          let sc = SuggestionQuery(.soundCloud, text: "NASA")
          await hints.suggest(sc)
          guard let next = hints.suggestions, next.key == sc else {
            throw Failure.check("cambiar servicio")
          }
          try check(
            next.items.artists.contains { $0.name.lowercased() == "nasa" },
            "artistas de SoundCloud")
          try check(
            !next.items.songs.isEmpty && next.items.songs.allSatisfy { $0.provider == .soundCloud },
            "pistas de SoundCloud")
          guard let nasa = next.items.artists.first(where: { $0.profile?.path == "/nasa" })
          else { throw Failure.check("perfil de SoundCloud") }
          catalog.begin(.soundCloud, query: nasa.name, profile: nasa.profile)
          try check(
            await wait(12) {
              guard catalog.search?.profile == nasa.profile,
                case .results(let songs) = catalog.state
              else { return false }
              return !songs.isEmpty && songs.allSatisfy { $0.url.path.hasPrefix("/nasa/") }
            }, "solo pistas de la cuenta seleccionada")
          await hints.suggest(yt)
          try check(hints.suggestions?.items.songs == result.items.songs, "reutilizar sugerencias")
          await hints.suggest(nil)
          try check(
            hints.suggestions == nil && player.queue.isEmpty && !player.playing,
            "borrar sin afectar la cola ni reproducir")
          record("SUCCESS")
          return
        }
        let background = mode == "youtube-background" || mode == "soundcloud-background"
        if mode == "youtube" || mode == "soundcloud" || background {
          let yt = mode.hasPrefix("youtube")
          let url =
            yt
            ? "https://music.youtube.com/watch?v=MRxSKFYdJQQ"
            : "https://soundcloud.com/nasa/apollo-11-thats-one-small-step-for-a-man"
          let sample = try Song.remote(URL(string: url)!, name: "NASA · Apollo 11")
          player.choose(sample, playNow: false)
          try check(player.queue.count == 1 && !player.playing, "añadir sin reproducir")
          let boot = Date()
          player.choose(try Song.remote(sample.url), playNow: true)
          try check(
            player.queue.count == 1 && player.song?.id == sample.id, "reutilizar pista en cola")
          try check(await wait(28) { player.position > 0.8 || player.message != nil }, "evento web")
          record("inicio estimado \(Date().timeIntervalSince(boot) - player.position) s")
          record("tiempo \(player.position), duración \(player.duration), \(player.message ?? "")")
          try check(player.position > 0.8 && player.playing, "reproducción \(mode)")
          let widget = player.web
          let before = player.position
          if background {
            let address = sample.youtubeMusicLink(at: 17.2)
            try check(
              yt
                ? address?.absoluteString == "https://music.youtube.com/watch?v=MRxSKFYdJQQ&t=17s"
                : address == nil,
              "enlace externo del proveedor")
            if !yt {
              let info = MPNowPlayingInfoCenter.default().nowPlayingInfo
              try check(
                info?[MPNowPlayingInfoPropertyPlaybackRate] as? Double == 1,
                "información de reproducción")
            }
            record("BACKGROUND_READY")
            let started = Date()
            try check(
              await wait(8) { UIApplication.shared.applicationState == .background },
              "cambio de app")
            let initial = player.position
            try? await Task.sleep(for: .seconds(3))
            let elapsed = Date().timeIntervalSince(started)
            record(
              "antes \(before), al salir \(initial), después \(player.position), segundos \(elapsed)"
            )
            if yt {
              player.play()
              try check(!player.playing && player.position < initial + 1.0, "YouTube queda pausado")
            } else {
              try check(
                widget === player.web && player.playing && player.position >= initial + 2,
                "SoundCloud avanza en segundo plano")
            }
            player.pause()
            record("SUCCESS")
            return
          }
          let service: Provider = yt ? .youtube : .soundCloud
          catalog.begin(service == .youtube ? .soundCloud : .youtube, query: "Apollo")
          await Task.yield()
          catalog.begin(service, query: "NASA Apollo 11")
          try check(
            await wait(15) {
              if case .loading = catalog.state { return false }
              return true
            }, "consulta de catálogo")
          guard case .results(let songs) = catalog.state,
            !songs.isEmpty
          else { throw Failure.check("catálogo vacío o no disponible") }
          try check(
            songs.allSatisfy { $0.provider == service && !$0.title.isEmpty },
            "resultados nativos de \(service.rawValue)")
          record("resultados \(songs.count)")
          let nextURL =
            yt
            ? "https://www.youtube.com/watch?v=5l5s9ORsKyw"
            : "https://soundcloud.com/nasa/apollo-11-eagle-has-landed-1"
          let second = try Song.remote(URL(string: nextURL)!, name: "NASA")
          player.choose(second, playNow: false)
          player.choose(second, playNow: false)
          player.choose(sample, playNow: true)
          try check(
            player.queue.count == 2 && player.song?.id == sample.id,
            "añadir sin duplicar ni cambiar")
          try check(await wait(3) { player.position > before + 0.5 }, "reproduce durante búsqueda")
          let browsing = player.position
          catalog.showingResults = false
          try check(
            await wait(4) { player.position > browsing + 0.5 }, "reproduce al volver a la cola")
          catalog.showingResults = true
          try? await Task.sleep(for: .milliseconds(250))
          catalog.clear()
          let closed = player.position
          try check(
            await wait(3) { player.position > closed + 0.5 }
              && widget != nil && player.web === widget && player.playing,
            "cerrar la búsqueda mantiene el mismo reproductor")
          if !yt {
            try check(await wait(7) { player.standby?.ready == true }, "preparación de SoundCloud")
          }
          let expected = yt ? widget : player.standby
          let list = Playlist(name: "Voz", songs: [sample, second])
          try check(player.storeList(list), "guardar lista de proveedor")
          let changed = Date()
          player.playList(list.id, startingAt: second.id)
          try check(
            await wait(18) { player.position > 0.4 && player.playing },
            "reproducir segunda grabación")
          record("cambio estimado \(Date().timeIntervalSince(changed) - player.position) s")
          try check(
            player.web === expected && player.song?.id == second.id, "reutilizar reproductor")
          player.pause()
        } else {
          try check(
            (try? Song.remote(URL(string: "http://invalid.test/track")!)) == nil, "HTTP rechazado")
          try check(
            Provider.videoID(URL(string: "https://youtu.be/MRxSKFYdJQQ")!) == "MRxSKFYdJQQ",
            "enlace corto")
          try check(
            (try? Song.remote(URL(string: "https://soundcloud.com/search/sounds?q=NASA")!)) == nil,
            "búsqueda no se añade como pista")
          try check(
            Library.presets.count == 8 && Library.presets[2].0 == "House", "perfiles de Rust")
          try check(Bundle.main.url(forResource: "LICENSE", withExtension: nil) != nil, "licencia")
          let remote = try Song.remote(URL(string: "https://soundcloud.com/nasa/test-offline")!)
          let files = Downloads.shared
          try files.remove(remote)
          let pulse = try fixture(104)
          try await files.install(pulse, ext: "caf", for: remote)
          try check(
            Downloads().file(remote) != nil && remote.nativePlayback, "descarga persistente")
          player.listen(remote)
          try check(
            await wait(5) { player.position > 0.25 && player.web == nil },
            "reproducción desde el archivo sin red")
          player.endPreview()
          try files.remove(remote)
          try check(
            Downloads().file(remote) == nil && remote.provider == .soundCloud,
            "borrar copia conserva la referencia")
          player.configureDJ(true, 10, 3)
          player.library.gains = Library.presets[2].1
          player.library.eq = true
          player.applyEQ()
          for bpm in [120, 80, 122] {
            let url = try fixture(bpm)
            var item = try await Song.file(url)
            item.title = "Pulso de prueba · \(bpm)"
            item.artist = "Prueba de audio"
            player.add(item)
            try? FileManager.default.removeItem(at: url)
          }
          try check(await wait(6) { player.queue.allSatisfy(\.analyzed) }, "análisis local")
          record("BPM \(player.queue.map(\.bpm))")
          let tracks = player.queue
          try check(player.library.next(played: [])?.id == tracks[2].id, "120 → 122 BPM")
          player.play()
          try check(await wait(7) { player.position > 0.5 }, "reproducción nativa")
          try check(musica_rendered() > 0 && player.applyingEQ, "procesamiento PCM")
          player.pause()
          let paused = player.position
          try? await Task.sleep(for: .milliseconds(450))
          try check(player.position == paused && !player.playing, "pausa")
          player.play()
          try check(await wait(11) { player.fading }, "inicio del fundido")
          try check(await wait(6) { player.song?.id == tracks[2].id }, "cambio de pista")
          try check(player.position > 1.8, "solapamiento de dos reproductores")
          player.select(tracks[0])
          try check(await wait(5) { player.position > 0.3 }, "selección")
          player.seek(7.3)
          try check(await wait(5) { player.fading }, "mezcla tras adelantar")
          player.configureDJ(false, 10, 3)
          try check(
            !player.fading && !player.library.dj && player.nextTitle == tracks[1].title,
            "desactivar DJ recupera el orden")
          try check(
            await wait(7) { player.position > 11 && player.song?.id == tracks[0].id },
            "no hay corte a los 10 segundos")
          try check(await wait(5) { player.song?.id == tracks[1].id }, "avance al final real")
          try check(await wait(5) { player.position > 0.5 }, "segunda pista")
          player.pause()
          let restored = Library.load()
          try check(
            restored.song?.id == tracks[1].id && restored.position > 0
              && restored.gains == Library.presets[2].1, "cola, posición y ecualizador")
          player.listen(tracks[0])
          try check(await wait(6) { player.position > 0.3 }, "escuchar sugerencia")
          player.listen(tracks[0])
          let frozen = Library.load()
          try check(
            !player.playing && frozen.current == restored.current
              && frozen.position == restored.position && frozen.playlists.isEmpty
              && frozen.queue.map(\.id) == tracks.map(\.id), "pausar sin agregar ni alterar la cola"
          )
          player.listen(tracks[0])
          try check(player.playing, "reanudar sugerencia")
          player.listen(tracks[2])
          let temp = Playlist(name: "Temporal", songs: [tracks[2]])
          try check(
            player.storeList(temp) && player.preview?.id == tracks[2].id && player.playing
              && Library.load().current == restored.current, "añadir sin interrumpir")
          player.endPreview()
          try check(
            !player.playing && player.song?.id == restored.current
              && player.position == restored.position, "recuperar canción pausada y posición")
          player.removeFromList(temp)
          player.play()
          try check(await wait(5) { player.position > restored.position + 0.2 }, "reanudar cola")
          let offset = player.position
          player.listen(tracks[0])
          player.endPreview()
          try check(
            await wait(5) { player.song?.id == restored.current && player.position > offset + 0.2 },
            "continuar la cola al cerrar")
          var list = Playlist(name: "Prueba", songs: [tracks[2], tracks[0]])
          try check(player.storeList(list), "crear lista")
          list.name = "Nueva"
          list.songs.reverse()
          try check(player.storeList(list), "renombrar y reordenar")
          player.playList(list.id)
          try check(await wait(6) { player.position > 0.3 }, "reproducir lista")
          player.advance(user: true)
          player.pause()
          let saved = Library.load()
          try check(
            saved.activeList?.name == "Nueva" && saved.song?.id == tracks[2].id
              && saved.queue.map(\.id) == tracks.map(\.id), "persistencia y orden independiente")
          player.remove(tracks[0])
          try check(
            FileManager.default.fileExists(atPath: tracks[0].url.path), "conservar archivo en lista"
          )
          player.removeFromList(list, songID: tracks[0].id)
          try check(
            !FileManager.default.fileExists(atPath: tracks[0].url.path), "liberar última referencia"
          )
          player.removeFromList(player.library.playlists[0])
          try check(
            Library.load().playlists.isEmpty && player.queue.count == 2, "eliminar sin borrar cola")
          let base = player.queue
          player.toggleFavorite(base[0])
          guard let likes = Library.load().favorites else {
            throw Failure.check("guardar me gusta")
          }
          try check(likes.contains(base[0]), "favorito guardado")
          player.toggleFavorite(base[0])
          try check(
            Library.load().favorites?.songs.isEmpty == true && player.queue == base,
            "quitar me gusta conserva la cola")
          player.library.current = base[0].id
          player.toggleShuffle()
          let plan = player.library.playbackOrder
          try check(
            plan.first?.id == base.first?.id && plan == Library.load().playbackOrder
              && player.queue == base, "orden aleatorio estable y persistente")
          player.cycleRepeat()
          player.library.current = plan.last?.id
          try check(
            player.library.next(played: [])?.id == plan.first?.id, "repetir cola desde el final")
          player.cycleRepeat()
          player.library.current = plan[0].id
          try check(
            player.library.next(played: [])?.id == plan[0].id
              && player.library.next(played: [], manual: true)?.id == plan[1].id,
            "repetir una permite saltar manualmente")
          player.configureDJ(true, 60, 6)
          try check(player.library.next(played: [])?.id == base[1].id, "DJ tiene prioridad")
          player.configureDJ(false, 60, 6)
          player.toggleShuffle()
          player.cycleRepeat()
          player.library.compactPlayer = true
          player.save()
          try check(
            Library.load().compactPlayer == true && player.library.playbackOrder == base,
            "vista compacta y orden original")
          let data = try JSONEncoder().encode(Library())
          let migrated = try JSONDecoder().decode(Library.self, from: data)
          try check(migrated.playlists.isEmpty, "compatibilidad sin listas")
        }
        record("SUCCESS")
      } catch {
        player.pause()
        record("FAIL \(error) \(player.message ?? "")")
      }
    }
  }
#endif
