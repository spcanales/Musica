import Foundation

struct SuggestionQuery: Hashable {
  let provider: Provider
  let term: String

  init?(_ provider: Provider, text: String) {
    let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
    // The same field accepts private stream URLs. Never send pasted links to a search service.
    guard (2...100).contains(trimmed.count),
      !trimmed.contains("://"), !trimmed.contains("@"),
      !trimmed.lowercased().hasPrefix("www."), !trimmed.hasPrefix("/"),
      !trimmed.contains("?"),
      trimmed.range(of: #"^[^\s/]+\.[^\s/]+/"#, options: .regularExpression) == nil
    else { return nil }
    self.provider = provider
    term = trimmed
  }
}

struct SearchSuggestions {
  struct Artist {
    let name: String
    let artwork: URL?
    var profile: URL?
  }
  var artists: [Artist] = []
  var songs: [Song] = []
  var phrases: [String] = []

  var isEmpty: Bool { artists.isEmpty && songs.isEmpty && phrases.isEmpty }

  mutating func limit(for term: String) {
    var seen: Set<String> = []
    artists = Array(artists.filter { seen.insert($0.name.lowercased()).inserted }.prefix(2))
    seen.insert(term.lowercased())
    phrases = Array(phrases.filter { seen.insert($0.lowercased()).inserted }.prefix(4))
    var sources: Set<String> = []
    songs = Array(songs.filter { sources.insert($0.source).inserted }.prefix(4))
  }
}

// Metadata only. The selected track always goes through the provider's visible player.
struct CatalogSearch: Identifiable {
  let id = UUID()
  let provider: Provider
  let query: String
  var profile: URL?

  private enum RequestKind {
    case results, suggestions, trackPreview, radio
  }

  func results() async throws -> [Song] {
    let data = try await fetch(.results)
    var songs = try provider == .youtube ? Self.youtube(data) : Self.soundCloud(data)
    if provider == .soundCloud, let profile {
      songs = songs.filter {
        $0.url.deletingLastPathComponent().lastPathComponent == profile.lastPathComponent
      }
      for i in songs.indices { songs[i].artist = query }
    }
    var seen: Set<String> = []
    return Array(songs.filter { seen.insert($0.source).inserted }.prefix(30))
  }

  func suggestions() async throws -> SearchSuggestions {
    var items: SearchSuggestions
    switch provider {
    case .youtube:
      items = try await Self.youtubeHints {
        try Self.youtubeSuggestions(await fetch(.suggestions))
      }
    case .soundCloud:
      // SoundCloud publishes separate artist and track lists. Either can fail independently.
      async let artists = try? Self.soundCloudLinks(await fetch(.suggestions), people: true)
      async let tracks = try? Self.soundCloud(await fetch(.trackPreview))
      items = SearchSuggestions(
        artists: (await artists ?? []).map { .init(name: $0.title, artwork: nil, profile: $0.url) },
        songs: await tracks ?? [])
    }
    try Task.checkCancellation()
    items.limit(for: query)
    return items
  }

  // Retry an empty response once, only if the user is still on the same query.
  static func youtubeHints(_ load: () async throws -> SearchSuggestions) async throws
    -> SearchSuggestions
  {
    do {
      let first = try await load()
      if !first.isEmpty { return first }
    } catch let error as URLError where [.networkConnectionLost, .timedOut].contains(error.code) {
      // A dropped connection can be retried just like a missing response.
    }
    try await Task.sleep(for: .milliseconds(350))
    return try await load()
  }

  private func fetch(_ kind: RequestKind) async throws -> Data {
    var request = try request(suggesting: kind == .suggestions, radio: kind == .radio)
    if kind != .results {
      request.timeoutInterval = 4
      request.cachePolicy = .reloadIgnoringLocalCacheData
    }
    let (data, response) = try await URLSession.shared.data(for: request)
    try Task.checkCancellation()
    guard let http = response as? HTTPURLResponse, http.statusCode == 200,
      let destination = http.url, Provider.match(destination) == provider,
      data.count <= 4_000_000
    else { throw URLError(.badServerResponse) }
    return data
  }

  private func request(suggesting: Bool, radio: Bool) throws -> URLRequest {
    var request: URLRequest
    switch provider {
    case .youtube:
      // Same signed-out song search as the desktop app (src/ytm.rs).
      let origin = "https://music.youtube.com"
      let path = radio ? "next" : suggesting ? "music/get_search_suggestions" : "search"
      request = URLRequest(
        url: URL(string: origin + "/youtubei/v1/" + path + "?prettyPrint=false")!)
      request.httpMethod = "POST"
      request.setValue("application/json", forHTTPHeaderField: "Content-Type")
      request.setValue(origin, forHTTPHeaderField: "Origin")
      request.setValue(origin + "/", forHTTPHeaderField: "Referer")
      let client = [
        "clientName": "WEB_REMIX", "clientVersion": "1.20260707.12.00",
        "hl": "es", "gl": Locale.current.region?.identifier ?? "US",
      ]
      var body: Object = ["context": ["client": client]]
      if radio {
        body["videoId"] = query
        body["playlistId"] = "RDAMVM" + query
        body["isAudioOnly"] = true
      } else if suggesting {
        body["input"] = query
      } else {
        body["query"] = query
        body["params"] = "EgWKAQIIAWoKEAkQBRAKEAMQBA=="
      }
      request.httpBody = try JSONSerialization.data(withJSONObject: body)
    case .soundCloud:
      if let profile {
        guard profile.scheme == "https", profile.host == "soundcloud.com",
          profile.pathComponents.count == 2
        else { throw URLError(.badURL) }
        request = URLRequest(url: profile.appending(path: "tracks"))
        break
      }
      let path = suggesting ? "people" : "sounds"
      var address = URLComponents(string: "https://soundcloud.com/search/" + path)!
      address.queryItems = [URLQueryItem(name: "q", value: query)]
      address.percentEncodedQuery = address.percentEncodedQuery?.replacingOccurrences(
        of: "+", with: "%2B")
      guard let url = address.url else { throw URLError(.badURL) }
      request = URLRequest(url: url)
      request.setValue("text/html", forHTTPHeaderField: "Accept")
    }
    request.httpShouldHandleCookies = false
    request.timeoutInterval = 12
    return request
  }

  private typealias Object = [String: Any]

  static func station(for seed: Song) async throws -> [Song] {
    guard let video = Provider.videoID(seed.url) else { return [] }
    let data = try await CatalogSearch(provider: .youtube, query: video).fetch(.radio)
    let root = try JSONSerialization.jsonObject(with: data)
    var songs: [Song] = []
    func collect(_ value: Any, depth: Int) {
      guard depth < 24, songs.count < 30 else { return }
      if let array = value as? [Any] {
        for child in array { collect(child, depth: depth + 1) }
      } else if let node = value as? Object {
        guard let row = node["playlistPanelVideoRenderer"] as? Object else {
          for child in node.values { collect(child, depth: depth + 1) }
          return
        }
        func label(_ key: String) -> String? {
          let text = row[key] as? Object
          return (text?["runs"] as? [Object])?.first?["text"] as? String
        }
        guard let id = row["videoId"] as? String, let title = label("title"),
          let artist = label("longBylineText") ?? label("shortBylineText"),
          let url = URL(string: "https://www.youtube.com/watch?v=" + id),
          Provider.videoID(url) == id,
          var song = try? Song.remote(url, name: String(title.prefix(250)))
        else { return }
        song.artist = String(artist.prefix(120))
        song.artwork = artwork([
          "thumbnail": ["musicThumbnailRenderer": ["thumbnail": row["thumbnail"] as Any]]
        ])
        songs.append(song)
      }
    }
    collect(root, depth: 0)
    guard songs.contains(where: { $0.source == seed.source }) else { return [] }
    return songs.filter { $0.source != seed.source }
  }
  private static func isArtist(_ item: Object) -> Bool {
    let endpoint = item["navigationEndpoint"] as? Object
    let browse = endpoint?["browseEndpoint"] as? Object
    let configs = browse?["browseEndpointContextSupportedConfigs"] as? Object
    let config = configs?["browseEndpointContextMusicConfig"] as? Object
    return config?["pageType"] as? String == "MUSIC_PAGE_TYPE_ARTIST"
  }

  private static func youtubeSuggestions(_ data: Data) throws -> SearchSuggestions {
    let root = try JSONSerialization.jsonObject(with: data) as? Object
    var items = SearchSuggestions()
    for section in root?["contents"] as? [Object] ?? [] {
      let list = section["searchSuggestionsSectionRenderer"] as? Object
      for entry in list?["contents"] as? [Object] ?? [] {
        if let hint = entry["searchSuggestionRenderer"] as? Object,
          let suggestion = hint["suggestion"] as? Object, let runs = suggestion["runs"] as? [Object]
        {
          let text = runs.compactMap { $0["text"] as? String }.joined()
          if !text.isEmpty { items.phrases.append(String(text.prefix(100))) }
        } else if let row = entry["musicResponsiveListItemRenderer"] as? Object {
          if isArtist(row) {
            let name = cells(row).first?.compactMap { $0["text"] as? String }.joined() ?? ""
            if !name.isEmpty {
              items.artists.append(.init(name: String(name.prefix(120)), artwork: artwork(row)))
            }
          } else if let song = song(from: row) {
            items.songs.append(song)
          }
        }
      }
    }
    return items
  }

  private static func youtube(_ data: Data) throws -> [Song] {
    let root = try JSONSerialization.jsonObject(with: data) as? Object
    guard let contents = root?["contents"] as? Object,
      let renderer = contents["tabbedSearchResultsRenderer"] as? Object,
      let tabs = renderer["tabs"] as? [Object]
    else { throw URLError(.cannotParseResponse) }
    var songs: [Song] = []
    for tab in tabs {
      guard let item = tab["tabRenderer"] as? Object, let content = item["content"] as? Object,
        let list = content["sectionListRenderer"] as? Object,
        let sections = list["contents"] as? [Object]
      else { continue }
      for section in sections {
        guard let shelf = section["musicShelfRenderer"] as? Object,
          let rows = shelf["contents"] as? [Object]
        else { continue }
        for row in rows {
          if let track = row["musicResponsiveListItemRenderer"] as? Object,
            let song = song(from: track)
          {
            songs.append(song)
          }
        }
      }
    }
    return songs
  }

  private static func cells(_ row: Object) -> [[Object]] {
    let columns = row["flexColumns"] as? [Object] ?? []
    return columns.map { column -> [Object] in
      let renderer = column["musicResponsiveListItemFlexColumnRenderer"] as? Object
      let text = renderer?["text"] as? Object
      return text?["runs"] as? [Object] ?? []
    }
  }

  private static func song(from row: Object) -> Song? {
    let cells = cells(row)
    guard let titleRuns = cells.first else { return nil }
    let title = titleRuns.compactMap { $0["text"] as? String }.joined()
    let item = row["playlistItemData"] as? Object
    let navigation = titleRuns.first?["navigationEndpoint"] as? Object
    let watch = navigation?["watchEndpoint"] as? Object
    guard !title.isEmpty, let id = item?["videoId"] as? String ?? watch?["videoId"] as? String,
      let url = URL(string: "https://www.youtube.com/watch?v=" + id), Provider.videoID(url) == id,
      var song = try? Song.remote(url, name: String(title.prefix(250)))
    else { return nil }
    if let subtitle = cells.dropFirst().first {
      let parts = subtitle.compactMap { $0["text"] as? String }.joined().components(
        separatedBy: " • ")
      let hasLabel = ["Canción", "Video", "Vídeo", "Song"].contains(parts.first ?? "")
      let artist =
        hasLabel
        ? subtitle.first(where: isArtist)?["text"] as? String ?? parts.dropFirst().first
        : parts.first
      song.artist = String((artist ?? "").prefix(120))
      let duration = parts.last?.split(separator: ":") ?? []
      if (2...3).contains(duration.count), duration.allSatisfy({ $0.count <= 3 && Int($0) != nil })
      {
        song.seconds = duration.reduce(0) { $0 * 60 + (Double($1) ?? 0) }
      }
    }
    song.artwork = artwork(row)
    return song
  }

  private static func artwork(_ row: Object) -> URL? {
    let thumbnail = row["thumbnail"] as? Object
    let renderer = thumbnail?["musicThumbnailRenderer"] as? Object
    let image = renderer?["thumbnail"] as? Object
    if let options = image?["thumbnails"] as? [Object],
      let link = (options.first { ($0["width"] as? Int ?? 0) >= 100 } ?? options.last)?["url"]
        as? String,
      let artwork = URL(string: link), artwork.scheme == "https",
      let host = artwork.host,
      host.hasSuffix(".googleusercontent.com") || host.hasSuffix(".ytimg.com")
    {
      return artwork
    }
    return nil
  }

  // Read the track links in the public, server-rendered list. No site scripts or media are loaded.
  private static func soundCloud(_ data: Data) throws -> [Song] {
    try soundCloudLinks(data, people: false).compactMap { url, text in
      guard var song = try? Song.remote(url, name: text) else { return nil }
      song.artist = "@" + url.pathComponents[1]
      return song
    }
  }

  private static func soundCloudLinks(_ data: Data, people: Bool) throws -> [(
    url: URL, title: String
  )] {
    guard let html = String(data: data, encoding: .utf8) else {
      throw URLError(.cannotParseResponse)
    }
    let pathPattern = people ? #"/[\w-]+"# : #"/[\w-]+/[\w-]+"#
    let pattern = #"<h2\b[^>]*>\s*<a\b[^>]*\bhref=["'](\#(pathPattern))["'][^>]*>([^<]+)</a>"#
    let anchors = try NSRegularExpression(pattern: pattern, options: .caseInsensitive)
    let matches = anchors.matches(in: html, range: NSRange(html.startIndex..., in: html))
    if matches.isEmpty && !html.contains(people ? "/search/people" : "/search/sounds")
      && !html.contains("’s tracks</h2>")
    {
      throw URLError(.cannotParseResponse)
    }
    return matches.compactMap { match in
      guard let path = Range(match.range(at: 1), in: html),
        let title = Range(match.range(at: 2), in: html),
        let url = URL(string: "https://soundcloud.com" + html[path])
      else { return nil }
      let text = String(html[title].prefix(250)).replacingOccurrences(of: "&quot;", with: "\"")
        .replacingOccurrences(of: "&#39;", with: "'").replacingOccurrences(of: "&#x27;", with: "'")
        .replacingOccurrences(of: "&lt;", with: "<").replacingOccurrences(of: "&gt;", with: ">")
        .replacingOccurrences(of: "&amp;", with: "&")
      return (url, text)
    }
  }
}

@MainActor @Observable final class Catalog {
  enum State {
    case loading
    case results([Song])
    case failed
  }

  private(set) var search: CatalogSearch?
  private(set) var state = State.loading
  var showingResults = false
  private(set) var suggestions: (key: SuggestionQuery, items: SearchSuggestions)?
  @ObservationIgnored private var recent: [(key: SuggestionQuery, items: SearchSuggestions)] = []

  func suggest(_ key: SuggestionQuery?) async {
    guard !Task.isCancelled else { return }
    suggestions = nil
    guard let key else { return }
    if let hit = recent.first(where: { $0.key == key }) {
      suggestions = hit
      return
    }
    do {
      // Let fast keystrokes coalesce. SoundCloud needs two requests per term.
      try await Task.sleep(for: .milliseconds(key.provider == .youtube ? 120 : 280))
      let items = try await CatalogSearch(provider: key.provider, query: key.term).suggestions()
      try Task.checkCancellation()
      if !items.isEmpty {
        if recent.count == 12 { recent.removeFirst() }
        recent.append((key, items))
      }
      suggestions = (key, items)
    } catch {
      if !Task.isCancelled { suggestions = (key, SearchSuggestions()) }
    }
  }

  func begin(_ provider: Provider, query: String, profile: URL? = nil) {
    search = CatalogSearch(provider: provider, query: query, profile: profile)
    state = .loading
    showingResults = true
  }

  func clear() {
    search = nil
    state = .loading
    showingResults = false
  }

  func load() async {
    guard let request = search else { return }
    do {
      let items = try await request.results()
      guard !Task.isCancelled, request.id == search?.id else { return }
      state = .results(items)
    } catch {
      guard !Task.isCancelled, request.id == search?.id else { return }
      state = .failed
    }
  }
}
