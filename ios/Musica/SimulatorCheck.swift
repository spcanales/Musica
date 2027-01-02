#if DEBUG && targetEnvironment(simulator)
  import Foundation
  import AVFoundation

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

    static func run(_ player: Player) async {
      guard let mode = ProcessInfo.processInfo.environment["MUSICA_TEST"] else { return }
      try? "".write(to: log, atomically: true, encoding: .utf8)
      do {
        for song in player.queue { player.remove(song) }
        player.library = Library()
        if mode == "youtube" || mode == "soundcloud" {
          let yt = mode == "youtube"
          let url =
            yt
            ? "https://music.youtube.com/watch?v=MRxSKFYdJQQ"
            : "https://soundcloud.com/nasa/apollo-11-thats-one-small-step-for-a-man"
          player.add(try .remote(URL(string: url)!, name: "NASA · Apollo 11"), playNow: true)
          try check(await wait(28) { player.position > 0.8 || player.message != nil }, "evento web")
          record("tiempo \(player.position), duración \(player.duration), \(player.message ?? "")")
          try check(player.position > 0.8 && player.playing, "reproducción \(mode)")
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
        }
        record("SUCCESS")
      } catch {
        player.pause()
        record("FAIL \(error) \(player.message ?? "")")
      }
    }
  }
#endif
