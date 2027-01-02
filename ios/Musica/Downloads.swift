import AVFoundation
import SwiftUI

// Only explicit, authorized file URLs can enter this path. Provider playback URLs are never saved.
private final class FileTransfer: NSObject, URLSessionDownloadDelegate {
  static let limit: Int64 = 250 * 1024 * 1024
  let update: @Sendable (Int) -> Void
  init(_ update: @escaping @Sendable (Int) -> Void) { self.update = update }

  static func accepts(_ url: URL) -> Bool {
    #if DEBUG && targetEnvironment(simulator)
      if ProcessInfo.processInfo.environment["MUSICA_TEST"] == "download",
        url.absoluteString.hasPrefix("http://127.0.0.1:18654/")
      {
        return true
      }
    #endif
    guard let host = url.host?.lowercased(), !host.isEmpty, url.scheme == "https",
      url.user == nil, url.password == nil, Provider.match(url) == nil,
      !["m3u", "m3u8", "mpd"].contains(url.pathExtension.lowercased())
    else { return false }
    return !["googlevideo.com", "soundcloud.cloud", "sndcdn.com", "youtube.com", "soundcloud.com"]
      .contains { host == $0 || host.hasSuffix("." + $0) }
  }

  func urlSession(
    _ session: URLSession, task: URLSessionTask,
    willPerformHTTPRedirection response: HTTPURLResponse,
    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void
  ) {
    completionHandler(request.url.map(Self.accepts) == true ? request : nil)
  }
  func urlSession(
    _ session: URLSession, downloadTask: URLSessionDownloadTask,
    didWriteData bytesWritten: Int64, totalBytesWritten total: Int64,
    totalBytesExpectedToWrite size: Int64
  ) {
    if max(total, size) > Self.limit {
      downloadTask.cancel()
      return
    }
    update(size > 0 ? min(99, Int(total * 100 / size)) : -1)
  }
  func urlSession(
    _ session: URLSession, downloadTask: URLSessionDownloadTask,
    didFinishDownloadingTo location: URL
  ) {}
}

@MainActor @Observable final class Downloads {
  static let shared = Downloads()
  private struct Entry: Codable {
    let song: Song
    let file: String
  }
  private let folder: URL
  private var index: [String: Entry] = [:]
  private(set) var progress: [String: Int] = [:]
  @ObservationIgnored private var jobs: [String: Task<Void, Never>] = [:]
  private static let formats = ["mp3", "m4a", "wav", "aif", "aiff", "flac", "caf", "aac"]
  var songs: [Song] {
    index.values.map(\.song).sorted {
      $0.title.localizedStandardCompare($1.title) == .orderedAscending
    }
  }

  init() {
    folder = Library.path.deletingPathExtension().appendingPathExtension("offline")
    if let data = try? Data(contentsOf: folder.appending(path: "index.json")),
      let saved = try? JSONDecoder().decode([String: Entry].self, from: data)
    {
      for (key, entry) in saved
      where !entry.song.local && key == entry.song.source && !entry.file.contains("/")
        && Self.formats.contains((entry.file as NSString).pathExtension)
        && FileManager.default.fileExists(atPath: folder.appending(path: entry.file).path)
      {
        index[key] = entry
      }
    }
  }
  func file(_ song: Song) -> URL? {
    index[song.source].map { folder.appending(path: $0.file) }
  }
  func cancel(_ song: Song) { jobs[song.source]?.cancel() }
  private func commit(_ entries: [String: Entry]) throws {
    try JSONEncoder().encode(entries).write(
      to: folder.appending(path: "index.json"), options: .atomic)
    index = entries
  }
  func remove(_ song: Song) throws {
    guard let url = file(song) else { return }
    var updated = index
    updated[song.source] = nil
    try commit(updated)
    try? FileManager.default.removeItem(at: url)
  }
  func install(_ tmp: URL, ext: String, for song: Song) async throws {
    guard Self.formats.contains(ext), !song.local, file(song) == nil,
      let size = try tmp.resourceValues(forKeys: [.fileSizeKey]).fileSize, size > 0,
      size <= FileTransfer.limit
    else { throw ImportError.invalid }
    var dir = folder
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    var flags = URLResourceValues()
    flags.isExcludedFromBackup = true
    try dir.setResourceValues(flags)
    let name = UUID().uuidString + "." + ext
    let url = dir.appending(path: name)
    try FileManager.default.moveItem(at: tmp, to: url)
    do {
      let length = try await Task.detached(priority: .utility) {
        let audio = try AVAudioFile(forReading: url)
        guard audio.length > 0 else { throw ImportError.invalid }
        return Double(audio.length) / audio.processingFormat.sampleRate
      }.value
      try Task.checkCancellation()
      guard length.isFinite, length > 0 else { throw ImportError.invalid }
      var stored = song
      stored.seconds = length
      var entries = index
      entries[song.source] = Entry(song: stored, file: name)
      try commit(entries)
    } catch {
      try? FileManager.default.removeItem(at: url)
      throw error
    }
  }

  func start(_ song: Song, url: URL, model: Player) {
    guard FileTransfer.accepts(url) else {
      model.message = "Usa el enlace HTTPS directo a un archivo de audio autorizado."
      return
    }
    let key = song.source
    guard jobs[key] == nil, file(song) == nil else { return }
    progress[key] = 0
    jobs[key] = Task {
      defer {
        jobs[key] = nil
        progress[key] = nil
      }
      let config = URLSessionConfiguration.ephemeral
      config.timeoutIntervalForResource = 600
      let session = URLSession(configuration: config)
      defer { session.invalidateAndCancel() }
      let delegate = FileTransfer { value in
        Task { @MainActor in
          guard let last = self.progress[key], last != value else { return }
          self.progress[key] = value
        }
      }
      do {
        let (tmp, response) = try await session.download(from: url, delegate: delegate)
        defer { try? FileManager.default.removeItem(at: tmp) }
        guard let http = response as? HTTPURLResponse, http.statusCode == 200,
          let final = http.url, FileTransfer.accepts(final)
        else { throw ImportError.invalid }
        let ext = ((http.suggestedFilename ?? "") as NSString).pathExtension.lowercased()
        let byMime = [
          "audio/mpeg": "mp3", "audio/mp4": "m4a", "audio/x-wav": "wav", "audio/wav": "wav",
          "audio/flac": "flac", "audio/aac": "aac",
        ]
        try await install(
          tmp,
          ext: Self.formats.contains(ext)
            ? ext : byMime[http.mimeType ?? ""] ?? url.pathExtension.lowercased(), for: song)
        model.refreshOffline()
      } catch {
        if !Task.isCancelled {
          model.message =
            "No se pudo descargar. Comprueba el archivo, la conexión y el espacio disponible. Máximo 250 MB."
        }
      }
    }
  }
}

struct DownloadControl: View {
  let model: Player
  let song: Song
  @State private var prompt = false
  @State private var address = ""
  @State private var deleting = false
  private let files = Downloads.shared
  var body: some View {
    if !song.local {
      let ready = files.file(song) != nil
      let percent = files.progress[song.source]
      let direct = song.provider == nil && !song.hls
      Button {
        if ready {
          deleting = true
        } else if percent != nil {
          files.cancel(song)
        } else if direct {
          files.start(song, url: song.url, model: model)
        } else {
          address = ""
          prompt = true
        }
      } label: {
        Group {
          if let percent {
            if percent < 0 {
              ProgressView()
            } else {
              Text("\(percent)%").font(.caption2.monospacedDigit())
            }
          } else {
            Image(
              systemName: ready
                ? "checkmark.circle.fill" : direct ? "arrow.down.circle" : "link.circle"
            )
            .font(.title3)
          }
        }.frame(width: 40, height: 44).foregroundStyle(
          ready || percent != nil ? Color.coral : Color.dim)
      }.buttonStyle(.borderless)
        .accessibilityLabel(
          ready
            ? "Eliminar descarga"
            : percent != nil
              ? "Cancelar descarga" : direct ? "Descargar" : "Vincular descarga autorizada"
        )
        .alert("Descargar archivo autorizado", isPresented: $prompt) {
          TextField("https://…", text: $address).keyboardType(.URL).textInputAutocapitalization(
            .never
          ).autocorrectionDisabled()
          Button("Descargar") {
            if let url = URL(string: address.trimmingCharacters(in: .whitespacesAndNewlines)) {
              files.start(song, url: url, model: model)
            } else {
              model.message = "Enlace de audio inválido."
            }
          }
          Button("Cancelar", role: .cancel) {}
        } message: {
          Text(
            "Pega un enlace directo a tu archivo de audio o una descarga permitida por su autor. La copia se usará al reproducir esta canción."
          )
        }
        .confirmationDialog(
          "¿Eliminar la copia de este dispositivo?", isPresented: $deleting,
          titleVisibility: .visible
        ) {
          Button("Eliminar descarga", role: .destructive) {
            do {
              try files.remove(song)
              model.refreshOffline()
            } catch { model.message = "No se pudo quitar la descarga." }
          }
        }
    }
  }
}
