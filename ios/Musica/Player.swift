import AVFoundation
import MediaPlayer
import Observation
import UIKit

@MainActor
private final class Deck {
  let id: UUID
  let player = AVPlayer()
  var task: Task<Void, Never>?
  var endObserver: NSObjectProtocol?
  var failureObserver: NSObjectProtocol?
  var ready = false
  var error = false
  var hasEQ = false
  var time: Double {
    let t = player.currentTime().seconds
    return t.isFinite ? max(0, t) : 0
  }
  var duration: Double {
    let t = player.currentItem?.duration.seconds ?? 0
    return t.isFinite ? max(0, t) : 0
  }
  init(
    _ song: Song, from position: Double, prepared: @escaping (Deck) -> Void,
    ended: @escaping (Deck) -> Void, failed: @escaping (Deck) -> Void
  ) {
    id = song.id
    player.actionAtItemEnd = .pause
    task = Task { [weak self] in
      let asset = AVURLAsset(url: song.url)
      let track = song.hls ? nil : try? await asset.loadTracks(withMediaType: .audio).first
      guard !Task.isCancelled, let self else { return }
      let item = AVPlayerItem(asset: asset)
      if let track, let tap = musica_tap() {
        let params = AVMutableAudioMixInputParameters(track: track)
        params.audioTapProcessor = tap
        let mix = AVMutableAudioMix()
        mix.inputParameters = [params]
        item.audioMix = mix
        hasEQ = true
      }
      item.preferredForwardBufferDuration = 8
      endObserver = NotificationCenter.default.addObserver(
        forName: .AVPlayerItemDidPlayToEndTime,
        object: item, queue: .main
      ) { [weak self] _ in
        Task { @MainActor in if let self { ended(self) } }
      }
      failureObserver = NotificationCenter.default.addObserver(
        forName: .AVPlayerItemFailedToPlayToEndTime,
        object: item, queue: .main
      ) { [weak self] _ in
        Task { @MainActor in if let self { failed(self) } }
      }
      player.replaceCurrentItem(with: item)
      if position > 0 {
        await player.seek(to: CMTime(seconds: position, preferredTimescale: 600))
      }
      guard !Task.isCancelled else { return }
      prepared(self)
    }
  }
  func close() {
    task?.cancel()
    if let endObserver { NotificationCenter.default.removeObserver(endObserver) }
    if let failureObserver { NotificationCenter.default.removeObserver(failureObserver) }
    endObserver = nil
    failureObserver = nil
    player.cancelPendingPrerolls()
    player.pause()
    player.replaceCurrentItem(with: nil)
  }
}

@Observable @MainActor final class Player {
  var library = Library.load()
  var playing = false
  var buffering = false
  var position = 0.0
  var duration = 0.0
  var message: String?
  var nextTitle = ""
  var fading = false
  var applyingEQ = false
  var importing = false
  var web: ProviderPlayer?
  var song: Song? { library.song }
  var queue: [Song] { library.queue }
  @ObservationIgnored private var active: Deck?
  @ObservationIgnored private var incoming: Deck?
  @ObservationIgnored private var timer: Timer?
  @ObservationIgnored private var visited = Set<UUID>()
  @ObservationIgnored private var fadeOrigin = 0.0
  @ObservationIgnored private var fadeLength = 0.0
  @ObservationIgnored private var lastSave = Date.distantPast
  @ObservationIgnored private var resumeAfterInterruption = false
  @ObservationIgnored private var observers = [NSObjectProtocol]()
  @ObservationIgnored private var scanning = false
  @ObservationIgnored private var saveTask: Task<Void, Never>?

  init() {
    position = library.position
    duration = song?.seconds ?? 0
    if let id = song?.id { visited.insert(id) }
    musica_gains(library.eq ? library.gains : Array(repeating: 0, count: 7))
    controls()
    scan()
  }

  func save() {
    library.position = position
    lastSave = Date()
    do { try library.save() } catch { message = "No hay espacio para guardar la cola." }
  }
  func applyEQ() {
    musica_gains(library.eq ? library.gains : Array(repeating: 0, count: 7))
    saveTask?.cancel()
    saveTask = Task { [weak self] in
      try? await Task.sleep(for: .milliseconds(350))
      guard !Task.isCancelled else { return }
      self?.save()
    }
  }

  func add(_ item: Song, playNow: Bool = false) {
    guard queue.count < 500 else {
      message = ImportError.full.localizedDescription
      return
    }
    library.queue.append(item)
    if item.provider != nil {
      Task {
        guard let info = await item.details(),
          let index = queue.firstIndex(where: { $0.id == item.id })
        else { return }
        library.queue[index].title = info.0
        library.queue[index].artist = info.1
        save()
      }
    }
    if playNow {
      select(item)
    } else {
      if song == nil {
        library.current = item.id
        duration = item.seconds
        position = 0
      }
      prepareNext()
      save()
    }
    scan()
  }

  func addFiles(_ urls: [URL]) {
    guard !importing else { return }
    importing = true
    Task {
      defer { importing = false }
      for url in urls {
        if queue.count >= 500 {
          message = ImportError.full.localizedDescription
          break
        }
        do {
          let item = try await Task.detached(priority: .userInitiated) { try await Song.file(url) }
            .value
          add(item)
        } catch { message = "No se pudo importar \(url.lastPathComponent)." }
      }
    }
  }

  func remove(_ item: Song) {
    guard let index = queue.firstIndex(where: { $0.id == item.id }) else { return }
    let selected = library.current == item.id
    let resume = selected && playing
    if selected { stop() }
    if incoming?.id == item.id { cancelMix() }
    library.queue.remove(at: index)
    visited.remove(item.id)
    if item.local { try? FileManager.default.removeItem(at: item.url) }
    if selected {
      library.current = queue.isEmpty ? nil : queue[min(index, queue.count - 1)].id
      position = 0
      duration = song?.seconds ?? 0
      if resume, let song { select(song) }
    }
    prepareNext()
    save()
  }

  func setBPM(_ item: Song, _ bpm: Float) {
    guard let i = queue.firstIndex(where: { $0.id == item.id }) else { return }
    library.queue[i].bpm = bpm
    library.queue[i].phase = -1
    library.queue[i].analyzed = bpm > 0
    scan()
    prepareNext()
    save()
  }
  private func scan() {
    guard !scanning, library.dj else { return }
    scanning = true
    Task {
      defer { scanning = false }
      while library.dj, let s = queue.first(where: { $0.local && !$0.analyzed }) {
        let result = await Task.detached(priority: .utility) { Song.analyze(s.url) }.value
        guard let i = queue.firstIndex(where: { $0.id == s.id && !$0.analyzed }) else { continue }
        library.queue[i].bpm = result.0
        library.queue[i].phase = result.1
        library.queue[i].analyzed = true
        prepareNext()
        save()
      }
    }
  }

  func configureDJ(_ enabled: Bool, _ clip: Double, _ fade: Double) {
    cancelMix()
    library.dj = enabled
    library.clip = min(300, max(10, clip))
    library.fade = min(library.clip / 2, min(12, max(1, fade)))
    visited = Set([song?.id].compactMap { $0 })
    scan()
    prepareNext()
    save()
  }

  func select(_ item: Song, from: Double = 0, automatic: Bool = false) {
    stop()
    if !automatic { visited = [] }
    mark(item.id)
    position = from
    duration = item.seconds
    playing = true
    buffering = true
    if item.provider != nil {
      if automatic && UIApplication.shared.applicationState == .background {
        playing = false
        buffering = false
        save()
        return
      }
      let widget = ProviderPlayer(song: item, position: from)
      web = widget
      widget.event = { [weak self, weak widget] event, value in
        guard let self, let widget, self.web === widget else { return }
        switch event {
        case "time": self.position = value
        case "duration": self.duration = value
        case "ready":
          self.buffering = false
          self.playing = false
        case "play":
          self.playing = true
          self.buffering = false
        case "pause":
          self.playing = false
          self.buffering = false
          self.save()
        case "ended": self.advance()
        case "error":
          self.buffering = false
          self.playing = false
          self.message =
            "El proveedor no pudo reproducir esta pista. Puedes abrir el enlace original."
        default: break
        }
      }
      widget.start()
    } else {
      activate()
      active = deck(item, from: from)
      clock()
      prepareNext()
      info()
    }
    save()
  }
  private func mark(_ id: UUID) {
    if visited.contains(id) { visited.removeAll() }
    visited.insert(id)
    library.current = id
  }
  private func deck(_ s: Song, from: Double = 0) -> Deck {
    Deck(
      s, from: from,
      prepared: { [weak self] d in
        guard let self else { return }
        if self.active === d {
          self.applyingEQ = d.hasEQ
          if self.playing { d.player.play() }
        }
      },
      ended: { [weak self] d in
        guard let self else { return }
        if self.active === d { self.advance() } else if self.incoming === d { self.cancelMix() }
      },
      failed: { [weak self] d in
        guard let self else { return }
        if self.active === d {
          self.pause()
          d.error = true
          self.message = "Se interrumpió el audio. Pulsa reproducir para retomar la pista."
        } else if self.incoming === d {
          self.cancelMix()
          self.clock()
        }
      })
  }
  private func prepareNext() {
    guard active != nil, !fading else { return }
    let candidate = library.next(played: visited)
    guard let candidate, candidate.provider == nil else {
      cancelMix()
      return
    }
    guard candidate.id != incoming?.id else { return }
    cancelMix()
    nextTitle = candidate.title
    incoming = deck(candidate)
    incoming?.player.volume = 0
  }
  private func cancelMix() {
    incoming?.close()
    incoming = nil
    active?.player.volume = 1
    nextTitle = ""
    fading = false
  }
  private func stop() {
    timer?.invalidate()
    timer = nil
    cancelMix()
    active?.close()
    active = nil
    web?.close()
    web = nil
    playing = false
    buffering = false
    applyingEQ = false
    MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
  }
  func leaveWeb() {
    stop()
    save()
  }
  func pause() {
    playing = false
    buffering = false
    active?.player.pause()
    if fading { incoming?.player.pause() }
    web?.command("pause")
    timer?.invalidate()
    timer = nil
    save()
    info()
  }
  func play() {
    guard let song else { return }
    if let web {
      web.command("play")
      return
    }
    guard let active, !active.error else {
      select(song, from: position)
      return
    }
    activate()
    active.player.play()
    if fading { incoming?.player.play() }
    playing = true
    clock()
    info()
  }
  func toggle() { playing ? pause() : play() }
  func seek(_ value: Double) {
    guard value.isFinite else { return }
    position = max(0, min(value, duration))
    if let web {
      web.seek(position)
    } else if let active {
      if fading {
        cancelMix()
        prepareNext()
      }
      active.player.seek(
        to: CMTime(seconds: position, preferredTimescale: 600),
        toleranceBefore: .zero, toleranceAfter: .zero)
    }
    save()
    info()
  }
  func previous() {
    if position > 4 {
      seek(0)
      return
    }
    if let i = library.index, i > 0 { select(queue[i - 1]) } else { seek(0) }
  }
  func advance(user: Bool = false) {
    guard let next = library.next(played: visited) else {
      if user, let first = queue.first {
        select(first)
      } else {
        stop()
        position = 0
        save()
      }
      return
    }
    guard let second = incoming, second.id == next.id, second.ready, !second.error else {
      select(next, automatic: true)
      return
    }
    active?.close()
    active = second
    incoming = nil
    mark(next.id)
    second.player.volume = 1
    applyingEQ = second.hasEQ
    position = second.time
    duration = second.duration
    fading = false
    nextTitle = ""
    playing = true
    activate()
    second.player.play()
    clock()
    prepareNext()
    save()
    info()
  }

  private func clock() {
    timer?.invalidate()
    let timer = Timer(timeInterval: fading ? 0.04 : 0.2, repeats: true) { [weak self] _ in
      MainActor.assumeIsolated { self?.tick() }
    }
    RunLoop.main.add(timer, forMode: .common)
    self.timer = timer
  }
  private func tick() {
    guard let d = active, playing else { return }
    if d.player.currentItem?.status == .failed || d.player.status == .failed {
      d.error = true
      pause()
      message =
        "No se pudo abrir la pista. Comprueba el formato o la conexión y vuelve a pulsar reproducir."
      return
    }
    guard d.player.currentItem?.status == .readyToPlay else { return }
    position = d.time
    if duration != d.duration {
      duration = d.duration
      info()
    }
    let waiting = d.player.timeControlStatus == .waitingToPlayAtSpecifiedRate
    if waiting != buffering {
      buffering = waiting
      info()
    }
    if Date().timeIntervalSince(lastSave) > 8 { save() }
    guard let b = incoming, !b.error, let item = b.player.currentItem else { return }
    if item.status == .failed {
      b.error = true
      d.player.volume = 1
      fading = false
      nextTitle = ""
      return
    }
    if !b.ready, item.status == .readyToPlay, b.player.status == .readyToPlay {
      b.ready = true
      b.player.preroll(atRate: 1) { _ in }
    }
    guard library.dj, b.ready, let next = queue.first(where: { $0.id == b.id }) else { return }
    if !fading {
      let end = min(library.clip, duration > 0 ? duration : library.clip)
      let start = library.start(of: next, end: end)
      guard position >= start,
        item.isPlaybackLikelyToKeepUp || next.local
          || item.loadedTimeRanges.contains(where: { $0.timeRangeValue.duration.seconds >= 2 })
      else { return }
      b.player.cancelPendingPrerolls()
      b.player.play()
      fadeOrigin = b.time
      fadeLength = max(0.25, min(end - start, duration > 0 ? duration - position : end - start))
      fading = true
      clock()
    }
    // Drive the fade with the incoming media clock. A stalled stream cannot fade out the other deck.
    guard b.player.timeControlStatus == .playing, b.time > fadeOrigin else {
      d.player.volume = 1
      return
    }
    let progress = min(1, (b.time - fadeOrigin) / fadeLength)
    d.player.volume = Float(cos(progress * .pi / 2))
    b.player.volume = Float(sin(progress * .pi / 2))
    if progress >= 1 { advance() }
  }

  private func activate() {
    let session = AVAudioSession.sharedInstance()
    do {
      try session.setCategory(.playback, mode: .default)
      try session.setActive(true)
    } catch { message = "No se pudo activar el audio del iPhone." }
  }
  private func info() {
    guard let song, active != nil else { return }
    var data: [String: Any] = [
      MPMediaItemPropertyTitle: song.title, MPMediaItemPropertyArtist: song.subtitle,
      MPNowPlayingInfoPropertyElapsedPlaybackTime: position,
      MPNowPlayingInfoPropertyPlaybackRate: playing && !buffering ? 1.0 : 0.0,
    ]
    if duration > 0 { data[MPMediaItemPropertyPlaybackDuration] = duration }
    MPNowPlayingInfoCenter.default().nowPlayingInfo = data
  }
  private func controls() {
    let remote = MPRemoteCommandCenter.shared()
    func bind(_ c: MPRemoteCommand, _ action: @escaping (Player) -> Void) {
      c.addTarget { [weak self] _ in
        Task { @MainActor in if let self { action(self) } }
        return .success
      }
    }
    bind(remote.playCommand) { $0.play() }
    bind(remote.pauseCommand) { $0.pause() }
    bind(remote.togglePlayPauseCommand) { $0.toggle() }
    bind(remote.nextTrackCommand) { $0.advance(user: true) }
    bind(remote.previousTrackCommand) { $0.previous() }
    remote.changePlaybackPositionCommand.addTarget { [weak self] e in
      guard let change = e as? MPChangePlaybackPositionCommandEvent else { return .commandFailed }
      Task { @MainActor in self?.seek(change.positionTime) }
      return .success
    }
    let center = NotificationCenter.default
    observers.append(
      center.addObserver(
        forName: AVAudioSession.interruptionNotification, object: nil, queue: .main
      ) { [weak self] n in
        let type = n.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
        let options = n.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0
        Task { @MainActor in
          guard let self, self.active != nil else { return }
          if type == AVAudioSession.InterruptionType.began.rawValue {
            self.resumeAfterInterruption = self.playing
            self.pause()
          } else if self.resumeAfterInterruption,
            AVAudioSession.InterruptionOptions(rawValue: options).contains(.shouldResume)
          {
            self.resumeAfterInterruption = false
            self.play()
          }
        }
      })
    observers.append(
      center.addObserver(forName: AVAudioSession.routeChangeNotification, object: nil, queue: .main)
      { [weak self] n in
        if n.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt
          == AVAudioSession.RouteChangeReason.oldDeviceUnavailable.rawValue
        {
          Task { @MainActor in self?.pause() }
        }
      })
  }
}
