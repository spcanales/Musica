import AVFoundation
import Foundation

enum Provider: String, Codable, CaseIterable, Identifiable {
  case youtube = "YouTube Music"
  case soundCloud = "SoundCloud"
  var id: String { rawValue }
  static func match(_ url: URL) -> Provider? {
    let host = url.host?.lowercased() ?? ""
    if ["youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com", "youtu.be"]
      .contains(host)
    {
      return .youtube
    }
    if ["soundcloud.com", "m.soundcloud.com", "www.soundcloud.com", "on.soundcloud.com"].contains(
      host)
    {
      return .soundCloud
    }
    return nil
  }

  static func videoID(_ url: URL) -> String? {
    guard match(url) == .youtube else { return nil }
    let value: String?
    if url.host == "youtu.be" || url.path.hasPrefix("/shorts/") || url.path.hasPrefix("/embed/") {
      value = url.lastPathComponent
    } else {
      value =
        URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems?.first {
          $0.name == "v"
        }?.value
    }
    guard let value, value.range(of: "^[a-zA-Z0-9_-]{11}$", options: .regularExpression) != nil
    else { return nil }
    return value
  }
}

enum ImportError: String, LocalizedError {
  case invalid = "Usa un enlace HTTPS de audio o de una pista de YouTube o SoundCloud."
  case noTrack = "Selecciona una pista individual para añadirla a la cola."
  case failed = "No se pudo leer este archivo o enlace de audio."
  case full = "La cola admite hasta 500 pistas."
  var errorDescription: String? { rawValue }
}

struct Song: Identifiable, Codable, Equatable, Sendable {
  var id = UUID()
  var title: String
  var artist: String
  var source: String
  var artwork: URL?
  var local = false
  var bpm: Float = 0
  var phase: Float = -1
  var seconds: Double = 0
  var analyzed = false
  static var folder: URL {
    #if DEBUG && targetEnvironment(simulator)
      if ProcessInfo.processInfo.environment["MUSICA_TEST"] != nil
        || ProcessInfo.processInfo.environment["MUSICA_PANEL"] != nil
      {
        return URL.temporaryDirectory.appending(path: "TestAudio")
      }
    #endif
    return URL.documentsDirectory.appending(path: "Audio", directoryHint: .isDirectory)
  }
  var url: URL {
    local ? Self.folder.appending(path: source) : URL(string: source)!
  }
  var provider: Provider? { local ? nil : Provider.match(url) }
  var streamKey: String? {
    if provider == .soundCloud, url.host != "on.soundcloud.com", url.pathComponents.count == 3 {
      return "sc:/" + url.pathComponents.dropFirst().joined(separator: "/")
    }
    return Provider.videoID(url)
  }
  @MainActor var nativePlayback: Bool {
    if Downloads.shared.file(self) != nil { return true }
    #if MUSICA_NATIVE_YT
      return provider == nil || streamKey != nil
    #else
      return provider == nil
    #endif
  }
  var hls: Bool { url.pathExtension.lowercased() == "m3u8" }
  var subtitle: String {
    artist.isEmpty
      ? (provider?.rawValue ?? (local ? "En mi iPhone" : url.host ?? "Stream")) : artist
  }

  static func remote(_ url: URL, name: String = "") throws -> Song {
    guard url.scheme?.lowercased() == "https", let host = url.host, !host.isEmpty,
      url.user == nil, url.password == nil
    else { throw ImportError.invalid }
    var address = url
    var fallback = url.deletingPathExtension().lastPathComponent.removingPercentEncoding ?? host
    if let service = Provider.match(url) {
      switch service {
      case .youtube:
        guard let code = Provider.videoID(url) else { throw ImportError.noTrack }
        address = URL(string: "https://www.youtube.com/watch?v=\(code)")!
        fallback = "YouTube · \(code)"
      case .soundCloud:
        let parts = url.path.split(separator: "/")
        guard
          (host == "on.soundcloud.com" && !parts.isEmpty)
            || (parts.count == 2
              && !["discover", "search", "charts", "stream", "you", "settings", "stations", "tags"]
                .contains(String(parts[0]))
              && !["sets", "likes", "tracks", "reposts", "albums", "followers", "popular-tracks"]
                .contains(String(parts[1])))
        else { throw ImportError.noTrack }
        fallback = fallback.replacingOccurrences(of: "-", with: " ")
      }
    }
    return Song(
      title: name.isEmpty ? (fallback.isEmpty ? host : fallback) : name,
      artist: "", source: address.absoluteString)
  }

  static func file(_ url: URL) async throws -> Song {
    let access = url.startAccessingSecurityScopedResource()
    defer { if access { url.stopAccessingSecurityScopedResource() } }
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let filename = UUID().uuidString + "." + url.pathExtension.lowercased()
    let dest = folder.appending(path: filename)
    try FileManager.default.copyItem(at: url, to: dest)
    var song = Song(
      title: url.deletingPathExtension().lastPathComponent, artist: "", source: filename,
      local: true)
    do {
      let asset = AVURLAsset(url: dest)
      guard try await !asset.loadTracks(withMediaType: .audio).isEmpty else {
        throw ImportError.failed
      }
      let duration = try await asset.load(.duration).seconds
      song.seconds = duration.isFinite ? max(0, duration) : 0
      for entry in (try? await asset.load(.commonMetadata)) ?? [] {
        if entry.commonKey == .commonKeyTitle, let title = try? await entry.load(.stringValue) {
          song.title = title
        }
        if entry.commonKey == .commonKeyArtist, let artist = try? await entry.load(.stringValue) {
          song.artist = artist
        }
      }
      return song
    } catch {
      try? FileManager.default.removeItem(at: dest)
      throw error
    }
  }

  // Read at most 18 seconds in small blocks. No second network request for streams.
  static func analyze(_ url: URL) -> (Float, Float) {
    guard url.isFileURL, let file = try? AVAudioFile(forReading: url) else { return (0, -1) }
    let fmt = file.processingFormat
    let rate = Int(fmt.sampleRate)
    guard (8000...192000).contains(rate), fmt.channelCount > 0,
      let buffer = AVAudioPCMBuffer(pcmFormat: fmt, frameCapacity: 8192)
    else { return (0, -1) }
    var samples = [Float]()
    samples.reserveCapacity(rate * 18)
    while samples.count < rate * 18 {
      do { try file.read(into: buffer) } catch { break }
      guard buffer.frameLength > 0, let src = buffer.floatChannelData else { break }
      for i in 0..<Int(buffer.frameLength) {
        samples.append(fmt.channelCount > 1 ? (src[0][i] + src[1][i]) * 0.5 : src[0][i])
      }
    }
    var output: [Float] = [0, -1]
    if !samples.isEmpty { analyse_pcm(samples, samples.count, rate, &output) }
    return (output[0], output[1])
  }
}

struct Playlist: Identifiable, Codable {
  var id = UUID()
  var name: String
  var songs: [Song] = []
}

struct Library: Codable {
  enum RepeatMode: String, Codable {
    case off, all, one
    var next: Self { self == .off ? .all : self == .all ? .one : .off }
    var label: String {
      switch self {
      case .off: "Sin repetición"
      case .all: "Repetir lista"
      case .one: "Repetir canción"
      }
    }
  }

  // Optional storage keeps libraries from earlier builds decodable.
  private var savedLists: [Playlist]?
  var favoritesID: UUID?
  var favorites: Playlist? { playlists.first { $0.id == favoritesID } }
  var repeatMode: RepeatMode?
  private var shuffled: [UUID]?
  var shuffle: Bool { shuffled != nil }
  var compactPlayer: Bool?
  var listID: UUID?
  var playlists: [Playlist] {
    get { savedLists ?? [] }
    set { savedLists = newValue }
  }
  var activeList: Playlist? { playlists.first { $0.id == listID } }
  var order: [Song] { activeList?.songs ?? queue }
  // Store the sequence once so preloading, skip and previous all agree. Never reorder the list.
  var playbackOrder: [Song] {
    guard !dj, let shuffled else { return order }
    let tracks = order
    var remaining = Dictionary(uniqueKeysWithValues: tracks.map { ($0.id, $0) })
    let planned = shuffled.compactMap { remaining.removeValue(forKey: $0) }
    return planned + tracks.filter { remaining[$0.id] != nil }
  }
  mutating func setShuffle(_ enabled: Bool, startingAt first: UUID?) {
    guard enabled else {
      shuffled = nil
      return
    }
    let ids = order.map(\.id).filter { $0 != first }.shuffled()
    shuffled = [first].compactMap { $0 } + ids
  }
  func references(_ file: String) -> Bool {
    queue.contains { $0.local && $0.source == file }
      || playlists.contains { list in list.songs.contains { $0.local && $0.source == file } }
  }
  mutating func updateTrack(_ song: Song, with update: (inout Song) -> Void) {
    for i in queue.indices where queue[i].local == song.local && queue[i].source == song.source {
      update(&queue[i])
    }
    guard var lists = savedLists else { return }
    for i in lists.indices {
      for j in lists[i].songs.indices
      where lists[i].songs[j].source == song.source && lists[i].songs[j].local == song.local {
        update(&lists[i].songs[j])
      }
    }
    savedLists = lists
  }

  var queue: [Song] = []
  var current: UUID?
  var position = 0.0
  var dj = false
  var clip = 120.0
  var fade = 6.0
  var eq = false
  var gains: [Int8] = Array(repeating: 0, count: 7)
  var song: Song? { order.first { $0.id == current } }
  var index: Int? { order.firstIndex { $0.id == current } }
  var crossfade: Double { min(clip / 2, fade) }

  @MainActor func next(played: Set<UUID>, manual: Bool = false) -> Song? {
    let queue = playbackOrder
    guard let index = queue.firstIndex(where: { $0.id == current }), let song else {
      return queue.first
    }
    guard dj && song.nativePlayback else {
      if !dj && !manual && repeatMode == .one { return song }
      if index + 1 < queue.count { return queue[index + 1] }
      return !dj && repeatMode == .all ? queue.first : nil
    }
    let order = Array(queue.dropFirst(index + 1)) + Array(queue.prefix(index))
    let rest = order.filter { !played.contains($0.id) }
    let choices = rest.isEmpty ? order : rest
    guard song.bpm > 0 else { return choices.first }
    return choices.filter { $0.nativePlayback && $0.bpm > 0 }.min {
      abs($0.bpm - song.bpm) < abs($1.bpm - song.bpm)
    } ?? choices.first
  }

  func start(of next: Song, end: Double) -> Double {
    guard let song else { return end }
    return Double(
      mix_at(
        Int64(end * 1000), Int64(min(crossfade, end / 2) * 1000),
        song.bpm, song.phase, next.bpm, next.phase)) / 1000
  }

  static let presets: [(String, [Int8])] = (0..<8).map { index in
    var db = [Int32](repeating: 0, count: 7)
    var name = [UInt8](repeating: 0, count: 64)
    _ = eq_preset(Int32(index), &db, &name)
    let label = String(decoding: name.prefix { $0 != 0 }, as: UTF8.self)
    let spanish = [
      "Hip Hop": "Hip hop", "Classical": "Clásica", "Acoustic": "Acústica", "Vocal": "Voz",
    ]
    return (spanish[label] ?? label, db.map { Int8($0) })
  }

  static var path: URL {
    #if DEBUG && MUSICA_NATIVE_YT
      if ProcessInfo.processInfo.environment["MUSICA_VOICE_QA"] == "1" {
        return URL.temporaryDirectory.appending(path: "VoiceLibrary.json")
      }
    #endif
    #if DEBUG && targetEnvironment(simulator)
      if ProcessInfo.processInfo.environment["MUSICA_TEST"] != nil
        || ProcessInfo.processInfo.environment["MUSICA_PANEL"] != nil
      {
        return URL.temporaryDirectory.appending(path: "TestLibrary.json")
      }
    #endif
    let dir = URL.applicationSupportDirectory
    try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    return dir.appending(path: "musica.json")
  }
  static func load() -> Library {
    func valid(_ tracks: [Song]) -> Bool {
      tracks.count <= 500 && Set(tracks.map(\.id)).count == tracks.count
        && tracks.allSatisfy { song in
          if song.local {
            return !song.source.isEmpty && !song.source.contains("/") && song.source != ".."
              && song.source != "."
          }
          guard let url = URL(string: song.source) else { return false }
          return (try? Song.remote(url)) != nil
        }
    }
    guard let data = try? Data(contentsOf: path),
      var result = try? JSONDecoder().decode(Library.self, from: data),
      result.gains.count == 7, valid(result.queue)
    else { return Library() }
    var ids = Set<UUID>()
    result.playlists = result.playlists.filter { valid($0.songs) && ids.insert($0.id).inserted }
    if result.activeList?.songs.isEmpty != false { result.listID = nil }
    if result.song == nil {
      result.current = result.order.first?.id
      result.position = 0
    }
    return result
  }
  func save() throws {
    try JSONEncoder().encode(self).write(to: Self.path, options: .atomic)
  }
}
