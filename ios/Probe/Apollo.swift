// Appended only to the temporary copy of Player.swift so the test uses the real Deck.
// The sample URL is transient and never enters the library.
import SwiftUI

struct ApolloView: View {
  let model: Player
  @Environment(\.dismiss) private var dismiss
  @State private var stage = "Preparando el audio…"
  @State private var progress = 0.0
  @State private var background = 0.0
  @State private var deck: Deck?
  @State private var started = false

  var body: some View {
    VStack(spacing: 16) {
      Image("Brand").resizable().frame(width: 76, height: 76)
      Text("Musica").font(.title.bold())
      Text("Apollo 11 Excerpt 2").font(.title2)
      Text("NASA · YouTube Music").foregroundStyle(Color.dim)
      ProgressView(value: min(progress, 25), total: 25).tint(.coral)
      Text(stage).monospacedDigit()
      if background > 0 {
        Text("En segundo plano · \(timeText(background))")
          .font(.subheadline.monospacedDigit()).foregroundStyle(Color.coral)
      }
      Text("Prueba de audio · yt-dlp + Rust").font(.caption).foregroundStyle(Color.dim)
      Button("Volver a Musica") { dismiss() }.buttonStyle(.bordered).tint(.coral)
    }.padding(32).frame(maxWidth: .infinity, maxHeight: .infinity).background(Color.base)
      .task { await run() }
  }

  private func log(_ event: String) {
    let line = "Apollo \(Date().timeIntervalSince1970) \(event)\n"
    fputs(line, stderr)
    fflush(stderr)
  }

  private func run() async {
    guard !started else { return }
    started = true
    if model.playing || model.buffering { model.pause() }
    log("START")
    defer {
      deck?.close()
      deck = nil
      MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
      try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
      log("END")
    }
    let link = await StreamSource.shared.resolve("MRxSKFYdJQQ")?.absoluteString
    guard !Task.isCancelled else { return }
    guard let link, let url = URL(string: link),
      let sample = try? Song.remote(url, name: "Apollo 11")
    else {
      stage = "No se pudo abrir la grabación."
      log("FAIL resolver")
      return
    }
    log("RESOLVED")
    do {
      let session = AVAudioSession.sharedInstance()
      try session.setCategory(.playback, mode: .default)
      try session.setActive(true)
    } catch {
      stage = "No se pudo activar el audio."
      log("FAIL session")
      return
    }
    let clip = Deck(
      sample, from: 0,
      prepared: { d in
        log("READY tap=\(d.hasEQ)")
        d.player.volume = 0.12
        d.player.play()
      }, ended: { _ in log("FINISHED") }, failed: { d in d.error = true })
    deck = clip
    var displayed = false
    var previous: (Double, UInt64)?
    for _ in 0..<106 {
      do { try await Task.sleep(for: .milliseconds(500)) } catch { break }
      let item = clip.player.currentItem
      if item?.status == .failed || clip.error {
        let code = (item?.error as NSError?)?.code ?? 0
        log("FAIL player \(code) http=\(item?.errorLog()?.events.last?.errorStatusCode ?? 0)")
        stage = "La prueba no pudo reproducirse."
        break
      }
      let app = UIApplication.shared
      progress = clip.time
      let frames = musica_rendered()
      if app.applicationState == .background {
        if let (time, count) = previous, frames > count {
          background += max(0, progress - time)
        }
        previous = (progress, frames)
      } else {
        previous = nil
      }
      log(
        "time=\(progress) frames=\(frames) bg=\(app.applicationState == .background) protected=\(!app.isProtectedDataAvailable) rate=\(clip.player.rate)"
      )
      if !displayed && progress > 0.5 {
        displayed = true
        MPNowPlayingInfoCenter.default().nowPlayingInfo = [
          MPMediaItemPropertyTitle: "Apollo 11 Excerpt 2", MPMediaItemPropertyArtist: "NASA",
          MPMediaItemPropertyPlaybackDuration: 25.0,
          MPNowPlayingInfoPropertyElapsedPlaybackTime: progress,
          MPNowPlayingInfoPropertyPlaybackRate: 1.0,
        ]
        log("PLAYING")
      }
      if displayed { stage = "Reproduciendo · \(timeText(progress))" }
      if progress >= 25 || (clip.duration > 0 && progress >= clip.duration - 0.1) {
        stage = "Prueba finalizada"
        break
      }
    }
    if !Task.isCancelled && progress < 0.1 && !clip.error {
      stage = "No se pudo iniciar la reproducción."
    }
  }
}

#if DEBUG
  extension Player {
    // Physical-device test, started only by Xcode with an isolated library.
    func checkVoiceQueue() async {
      func log(_ s: String) {
        fputs("VoiceQA \(Date().timeIntervalSince1970) \(s)\n", stderr)
        fflush(stderr)
      }
      guard Library.path.lastPathComponent == "VoiceLibrary.json" else { return }
      library = Library()
      let samples = [
        ("MRxSKFYdJQQ", "Apollo 11 Excerpt 2"), ("5l5s9ORsKyw", "Apollo 17 Excerpt 14"),
      ]
      let songs: [Song] = samples.compactMap { id, title in
        guard let url = URL(string: "https://music.youtube.com/watch?v=" + id),
          var sample = try? Song.remote(url, name: title)
        else { return nil }
        sample.artist = "NASA"
        return sample
      }
      guard songs.count == 2 else { return }
      log("START")
      let test = Playlist(name: "Apollo · Prueba de audio", songs: songs)
      library.playlists = [test]
      if ProcessInfo.processInfo.environment["MUSICA_PREVIEW_QA"] == "1" {
        guard
          let voice = try? Song.remote(
            URL(string: "https://soundcloud.com/nasa/apollo-11-thats-one-small-step-for-a-man")!,
            name: "Apollo 11")
        else {
          log("FAIL source")
          return
        }
        listen(voice)
        active?.player.volume = 0.12
        defer {
          endPreview()
          log("END")
        }
        for _ in 0..<100 {
          try? await Task.sleep(for: .milliseconds(250))
          guard web == nil, let deck = active, message == nil else {
            log("FAIL native playback")
            return
          }
          guard deck.time > 1 else { continue }
          guard preview?.id == voice.id, queue.isEmpty, !library.playlists[0].contains(voice)
          else {
            log("FAIL preview changed library")
            return
          }
          log("NATIVE time=\(deck.time)")
          listen(voice)
          guard !playing else {
            log("FAIL pause")
            return
          }
          listen(voice)
          var edited = test
          edited.songs.append(voice)
          let time = deck.time
          guard storeList(edited), Library.load().playlists.first?.contains(voice) == true
          else {
            log("FAIL add")
            return
          }
          try? await Task.sleep(for: .seconds(1.5))
          guard active === deck, web == nil, playing, deck.time > time + 0.5, queue.isEmpty
          else {
            log("FAIL continue")
            return
          }
          log("SUCCESS time=\(deck.time)")
          return
        }
        log("FAIL timeout")
        return
      }
      playList(test.id)
      active?.player.volume = 0.12
      var firstBackground: Double?
      var sinceSecond: Double?
      var skipped = false
      for _ in 0..<120 {
        try? await Task.sleep(for: .milliseconds(500))
        guard web == nil, let active, message == nil else {
          log("FAIL no native player")
          break
        }
        let bg = UIApplication.shared.applicationState == .background
        let second = active.id == songs[1].id
        let t = active.time
        log(
          "track=\(second ? 2 : 1) time=\(t) frames=\(musica_rendered()) bg=\(bg) rate=\(active.player.rate) ready=\(incoming?.ready == true) tap=\(active.hasEQ)"
        )
        if bg && firstBackground == nil && !second && t > 0.5 { firstBackground = t }
        if !skipped && !second && bg && incoming?.ready == true && t - (firstBackground ?? t) > 5 {
          skipped = true
          log("NEXT")
          advance(user: true)
          self.active?.player.volume = 0.12
        }
        if second && t > 0.4 && bg && sinceSecond == nil { sinceSecond = t }
        if let sinceSecond, t - sinceSecond > 4 && second && bg && active.hasEQ {
          log("SUCCESS")
          break
        }
      }
      pause()
      log("END")
    }
  }
#endif
