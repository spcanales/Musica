import AVFoundation
import MediaPlayer
import Observation
import UIKit

#if MUSICA_NATIVE_YT
  import os
  // CPython owns one interpreter. All extraction happens on one worker, off the UI/audio threads.
  private actor StreamSource {
    static let shared = StreamSource()
    private var cache: [String: (URL, Date)] = [:]
    private let worker = DispatchQueue(label: "musica.catalog.stream", qos: .userInitiated)
    func resolve(_ video: String) async -> URL? {
      guard !Task.isCancelled else { return nil }
      if let (url, until) = cache[video], until > Date() { return url }
      let home = Bundle.main.bundleURL.appending(path: "python").path
      let cancelled = OSAllocatedUnfairLock(initialState: false)
      let url: URL? = await withTaskCancellationHandler {
        await withCheckedContinuation { continuation in
          worker.async {
            guard !cancelled.withLock({ $0 }), let raw = musica_resolve(home, video) else {
              continuation.resume(returning: nil)
              return
            }
            defer { free(raw) }
            let value = String(validatingUTF8: raw).flatMap(URL.init(string:))
            continuation.resume(returning: value)
          }
        }
      } onCancel: {
        cancelled.withLock { $0 = true }
      }
      guard let url, !Task.isCancelled else { return nil }
      cache = cache.filter { $0.value.1 > Date() }
      if cache.count >= 8, let key = cache.min(by: { $0.value.1 < $1.value.1 })?.key {
        cache.removeValue(forKey: key)
      }
      cache[video] = (url, Date().addingTimeInterval(120))
      return url
    }
    func invalidate(_ id: String) { cache[id] = nil }
  }
#endif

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
    #if DEBUG && MUSICA_NATIVE_YT
      if ProcessInfo.processInfo.environment["MUSICA_VOICE_QA"] == "1" { player.volume = 0.12 }
    #endif
    player.actionAtItemEnd = .pause
    task = Task { [weak self] in
      var source = Downloads.shared.file(song) ?? song.url
      #if MUSICA_NATIVE_YT
        if !source.isFileURL, let key = song.streamKey {
          guard let address = await StreamSource.shared.resolve(key) else {
            if !Task.isCancelled, let self { failed(self) }
            return
          }
          source = address
        }
      #endif
      guard !Task.isCancelled else { return }
      let asset = AVURLAsset(url: source)
      let hls = source.pathExtension.lowercased() == "m3u8"
      let track = hls ? nil : try? await asset.loadTracks(withMediaType: .audio).first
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
  @ObservationIgnored private(set) var standby: ProviderPlayer?
  private(set) var preview: Song?
  @ObservationIgnored private var resumeAfterPreview = false
  @ObservationIgnored private var savedDuration = 0.0
  var song: Song? { preview ?? library.song }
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
    #if DEBUG && MUSICA_NATIVE_YT
      if ProcessInfo.processInfo.environment["MUSICA_VOICE_QA"] == "1" {
        Task { await self.checkVoiceQueue() }
      }
    #endif
  }

  @discardableResult func save() -> Bool {
    if preview == nil { library.position = position }
    lastSave = Date()
    do {
      try library.save()
      return true
    } catch {
      message = "No se pudieron guardar la cola y las listas."
      return false
    }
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

  // A search result refers to one public track, even after the user searches again.
  func choose(_ item: Song, playNow: Bool) {
    if playNow { endPreview(resume: false) }
    guard let existing = queue.first(where: { $0.source == item.source && !$0.local }) else {
      add(item, playNow: playNow)
      return
    }
    guard playNow else { return }
    if existing.id != library.current || library.listID != nil {
      playQueueItem(existing)
    } else if !playing {
      play()
    }
  }

  // Listen without committing a selection to Library.current, the playlist or the queue.
  func listen(_ item: Song) {
    if preview?.source == item.source {
      toggle()
      return
    }
    if preview == nil {
      resumeAfterPreview = playing
      savedDuration = duration
      library.position = position
    }
    preview = item
    select(item, audition: true)
  }

  func endPreview(resume: Bool = true) {
    guard preview != nil else { return }
    stop()
    preview = nil
    position = library.position
    duration = savedDuration
    let shouldPlay = resume && resumeAfterPreview
    resumeAfterPreview = false
    if shouldPlay, let current = library.song {
      select(current, from: position, automatic: true, restoring: true)
    }
  }

  func add(_ item: Song, playNow: Bool = false) {
    guard queue.count < 500 else {
      message = ImportError.full.localizedDescription
      return
    }
    library.queue.append(item)
    if item.provider != nil && (item.artist.isEmpty || item.provider == .soundCloud) {
      Task {
        guard let info = await item.details() else { return }
        library.updateTrack(item) {
          $0.title = info.0
          $0.artist = info.1
        }
        if library.current == item.id { self.info() }
        save()
      }
    }
    if playNow {
      playQueueItem(item)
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
    let selected = library.listID == nil && library.current == item.id
    if selected { endPreview(resume: false) }
    let resume = selected && playing
    if selected { stop() }
    if incoming?.id == item.id { cancelMix() }
    library.queue.remove(at: index)
    visited.remove(item.id)
    if selected {
      library.current = queue.isEmpty ? nil : queue[min(index, queue.count - 1)].id
      position = 0
      duration = song?.seconds ?? 0
      if resume, let song { select(song) }
    }
    prepareNext()
    if save() { releaseIfUnused(item) }
  }

  private func releaseIfUnused(_ song: Song) {
    if song.local && !library.references(song.source) {
      try? FileManager.default.removeItem(at: song.url)
    }
  }

  func playQueueItem(_ track: Song) {
    library.listID = nil
    if library.shuffle { library.setShuffle(true, startingAt: track.id) }
    select(track)
    scan()
  }

  func playList(_ id: UUID, startingAt start: UUID? = nil) {
    guard let list = library.playlists.first(where: { $0.id == id }),
      let track = list.songs.first(where: { start == nil || $0.id == start })
    else { return }
    library.listID = id
    if library.shuffle { library.setShuffle(true, startingAt: track.id) }
    select(track)
    scan()
  }

  func toggleFavorite(_ item: Song) {
    if let list = library.favorites,
      let existing = list.songs.first(where: {
        $0.local == item.local && $0.source == item.source
      })
    {
      removeFromList(list, songID: existing.id)
      return
    }
    var list = library.favorites ?? Playlist(name: "Tus me gusta")
    if library.favorites == nil {
      var suffix = 1
      while library.playlists.contains(where: {
        $0.name.localizedCaseInsensitiveCompare(list.name) == .orderedSame
      }) {
        suffix += 1
        list.name = "Tus me gusta \(suffix)"
      }
    }
    guard list.songs.count < 500 else {
      message = "La lista admite hasta 500 pistas."
      return
    }
    let previous = library.favoritesID
    library.favoritesID = list.id
    list.songs.append(item)
    if !storeList(list) { library.favoritesID = previous }
  }

  func toggleShuffle() {
    guard !library.dj else { return }
    library.setShuffle(!library.shuffle, startingAt: library.current)
    prepareNext()
    save()
  }

  func cycleRepeat() {
    guard !library.dj else { return }
    library.repeatMode = (library.repeatMode ?? .off).next
    prepareNext()
    save()
  }

  @discardableResult
  func storeList(_ list: Playlist) -> Bool {
    let old = library.playlists
    if let i = old.firstIndex(where: { $0.id == list.id }) {
      library.playlists[i] = list
    } else {
      library.playlists.append(list)
    }
    guard save() else {
      library.playlists = old
      return false
    }
    if library.listID == list.id { prepareNext() }
    return true
  }

  func removeFromList(_ list: Playlist, songID: UUID? = nil) {
    guard let i = library.playlists.firstIndex(where: { $0.id == list.id }) else { return }
    let removed = list.songs.filter { songID == nil || $0.id == songID }
    let active = list.id == library.listID
    let selected = active && removed.contains { $0.id == library.current }
    if selected { endPreview(resume: false) }
    let resume = selected && playing
    let index = library.index ?? 0
    if active { cancelMix() }
    if selected { stop() }
    if let songID {
      library.playlists[i].songs.removeAll { $0.id == songID }
      visited.remove(songID)
    } else {
      library.playlists.remove(at: i)
      if library.favoritesID == list.id { library.favoritesID = nil }
    }
    if active && library.activeList?.songs.isEmpty != false { library.listID = nil }
    if selected {
      let next = library.order
      library.current = next.isEmpty ? nil : next[min(index, next.count - 1)].id
      position = 0
      duration = song?.seconds ?? 0
      if resume, library.listID != nil, let song { select(song) }
    }
    prepareNext()
    if save() { removed.forEach(releaseIfUnused) }
  }

  func setBPM(_ item: Song, _ bpm: Float) {
    library.updateTrack(item) {
      $0.bpm = bpm
      $0.phase = -1
      $0.analyzed = bpm > 0
    }
    scan()
    prepareNext()
    save()
  }
  func refreshOffline() {
    if !fading {
      cancelMix()
      discardStandby()
      prepareNext()
    }
    scan()
  }
  private func scan() {
    guard !scanning, library.dj else { return }
    scanning = true
    Task {
      defer { scanning = false }
      while library.dj,
        let s = library.order.first(where: {
          !$0.analyzed && ($0.local || Downloads.shared.file($0) != nil)
        })
      {
        let location = Downloads.shared.file(s) ?? s.url
        let result = await Task.detached(priority: .utility) { Song.analyze(location) }.value
        library.updateTrack(s) { track in
          if !track.analyzed {
            track.bpm = result.0
            track.phase = result.1
            track.analyzed = true
          }
        }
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

  private var playingThroughSoundCloud: Bool {
    web != nil && song?.provider == .soundCloud
  }

  // The YouTube embed must stay in the foreground, including during queue changes.
  private var needsForeground: Bool {
    song?.provider == .youtube && web != nil && UIApplication.shared.applicationState == .background
  }

  func enterBackground() {
    if song?.provider == .youtube, let web {
      pause()
      web.view.pauseAllMediaPlayback()
    } else {
      save()
    }
  }

  func select(
    _ item: Song, from: Double = 0, automatic: Bool = false, fallback: Bool = false,
    audition: Bool = false, restoring: Bool = false
  ) {
    if !audition { endPreview(resume: false) }
    let embedded = fallback || !item.nativePlayback
    let warmed = standby?.source == item.source && item.provider == .soundCloud ? standby : nil
    if warmed != nil { standby = nil }
    let reuse =
      embedded && warmed == nil && web?.canReuse(for: item) == true
      && !(item.provider == .youtube && UIApplication.shared.applicationState == .background)
    stop(keepingWeb: reuse)
    if !audition && !restoring {
      if !automatic { visited = [] }
      mark(item.id)
    }
    position = from
    duration = item.seconds
    playing = true
    buffering = true
    if embedded {
      if item.provider == .youtube && UIApplication.shared.applicationState == .background {
        playing = false
        buffering = false
        save()
        return
      }
      let widget = warmed ?? web ?? ProviderPlayer(song: item, position: from)
      web = widget
      widget.event = { [weak self, weak widget] event, value in
        guard let self, let widget, self.web === widget else { return }
        switch event {
        case "time":
          self.position = value
          if self.playingThroughSoundCloud && Date().timeIntervalSince(self.lastSave) > 15 {
            self.save()
          }
        case "duration":
          if self.duration != value {
            self.duration = value
            self.info()
          }
        case "ready":
          self.buffering = false
          self.playing = false
        case "play":
          if self.needsForeground {
            self.enterBackground()
            return
          }
          self.playing = true
          self.buffering = false
          self.info()
          self.prepareNext()
        case "pause":
          self.playing = false
          self.buffering = false
          self.save()
          self.info()
        case "ended": self.advance()
        case "error":
          self.stop()
          self.save()
          self.message =
            "El proveedor no pudo reproducir esta pista. Puedes abrir el enlace original."
        default: break
        }
      }
      if warmed != nil {
        if widget.knownDuration > 0 { duration = widget.knownDuration }
        if from > 0 { widget.seek(from) }
        widget.command("play")
      } else if reuse {
        widget.replace(with: item, position: from)
      } else {
        widget.start()
      }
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
          if self.playing {
            d.player.play()
            self.prepareNext()
          }
        }
      },
      ended: { [weak self] d in
        guard let self else { return }
        if self.active === d { self.advance() } else if self.incoming === d { self.cancelMix() }
      },
      failed: { [weak self] d in
        guard let self else { return }
        self.failedDeck(d)
      })
  }
  private func failedDeck(_ deck: Deck) {
    guard !deck.error else { return }
    deck.error = true
    if incoming === deck {
      cancelMix()
      if playing { clock() }
      return
    }
    guard active === deck, let item = song else { return }
    #if MUSICA_NATIVE_YT
      if let key = item.streamKey {
        Task { await StreamSource.shared.invalidate(key) }
        if playing && UIApplication.shared.applicationState == .active {
          select(item, from: position, automatic: true, fallback: true, audition: preview != nil)
          return
        }
        pause()
        message =
          "Esta pista no está disponible en el reproductor nativo. Pulsa reproducir con Musica abierta."
        return
      }
    #endif
    pause()
    message = "Se interrumpió el audio. Pulsa reproducir para retomar la pista."
  }
  private func discardStandby() {
    standby?.close()
    standby = nil
  }

  private func prepareNext() {
    guard preview == nil else { return }
    if playingThroughSoundCloud {
      // Prime only the next SoundCloud widget. It is paused until selected, never mixed.
      let next = library.next(played: visited)
      if next?.source == standby?.source { return }
      discardStandby()
      guard playing, !buffering, let next, !next.nativePlayback, next.provider == .soundCloud else {
        return
      }
      let prepared = ProviderPlayer(song: next, position: 0)
      standby = prepared
      prepared.command("pause")
      prepared.event = { [weak self, weak prepared] event, _ in
        guard let self, let prepared, self.standby === prepared else { return }
        if event == "error" || event == "play" { self.discardStandby() }
      }
      prepared.start()
      return
    }
    guard active != nil, !fading else { return }
    let candidate = library.next(played: visited)
    guard let candidate, candidate.nativePlayback else {
      cancelMix()
      return
    }
    guard candidate.id != incoming?.id else { return }
    cancelMix()
    if candidate.provider != nil && (!playing || active?.player.currentItem == nil) { return }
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
  private func stop(keepingWeb: Bool = false) {
    discardStandby()
    resumeAfterInterruption = false
    timer?.invalidate()
    timer = nil
    cancelMix()
    active?.close()
    active = nil
    if !keepingWeb {
      web?.close()
      web = nil
    }
    playing = false
    buffering = false
    applyingEQ = false
    MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
  }
  func pause() {
    resumeAfterInterruption = false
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
    guard let song, !needsForeground else { return }
    resumeAfterInterruption = false
    if let web {
      web.command("play")
      return
    }
    guard let active, !active.error else {
      select(song, from: position, audition: preview != nil)
      return
    }
    activate()
    active.player.play()
    prepareNext()
    if fading { incoming?.player.play() }
    playing = true
    clock()
    info()
  }
  func toggle() { playing ? pause() : play() }
  func seek(_ value: Double) {
    guard value.isFinite, !needsForeground else { return }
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
    if preview != nil {
      seek(0)
      return
    }
    if position > 4 {
      seek(0)
      return
    }
    let sequence = library.playbackOrder
    if let i = sequence.firstIndex(where: { $0.id == library.current }), i > 0 {
      select(sequence[i - 1])
    } else if !library.dj, library.repeatMode == .all, let last = sequence.last {
      select(last)
    } else {
      seek(0)
    }
  }
  func advance(user: Bool = false) {
    if preview != nil {
      endPreview()
      return
    }
    guard let next = library.next(played: visited, manual: user) else {
      if user, let first = library.playbackOrder.first {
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
    #if DEBUG && MUSICA_NATIVE_YT
      if ProcessInfo.processInfo.environment["MUSICA_VOICE_QA"] == "1" {
        second.player.volume = 0.12
      }
    #endif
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
      failedDeck(d)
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
      failedDeck(b)
      return
    }
    if !b.ready, item.status == .readyToPlay, b.player.status == .readyToPlay {
      b.ready = true
      b.player.preroll(atRate: 1) { _ in }
    }
    guard library.dj, b.ready, let next = library.order.first(where: { $0.id == b.id }) else {
      return
    }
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
    guard let song, active != nil || playingThroughSoundCloud else { return }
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
        forName: UIApplication.didReceiveMemoryWarningNotification, object: nil, queue: .main
      ) { [weak self] _ in
        Task { @MainActor in self?.discardStandby() }
      })
    observers.append(
      center.addObserver(
        forName: AVAudioSession.interruptionNotification, object: nil, queue: .main
      ) { [weak self] n in
        let type = n.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
        let options = n.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0
        Task { @MainActor in
          // WKWebView manages its own media session. Its startup can interrupt our native
          // session on a physical iPhone. Only pause native decks in response to this notification.
          guard let self, self.active != nil else { return }
          if type == AVAudioSession.InterruptionType.began.rawValue {
            let wasPlaying = self.playing
            self.pause()
            self.resumeAfterInterruption = wasPlaying
          } else if type == AVAudioSession.InterruptionType.ended.rawValue {
            let resume = self.resumeAfterInterruption
            self.resumeAfterInterruption = false
            if resume
              && AVAudioSession.InterruptionOptions(rawValue: options).contains(.shouldResume)
            {
              self.play()
            }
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
