import Foundation

// Playlist, queue and radio membership are implicit positive signals. Never send the library
// to a service. A station is looked up only by its public video ID, a profile by public handle.
enum Discovery {
  struct Pick: Identifiable {
    let song: Song
    let reason: String
    var id: String { song.source }
  }
  struct Group {
    let songs: [Song]
    let reason: String
    let weight: Double
  }
  static func key(_ value: String) -> String {
    value.folding(
      options: [.caseInsensitive, .diacriticInsensitive, .widthInsensitive],
      locale: Locale(identifier: "es")
    ).lowercased()
      .components(separatedBy: CharacterSet.alphanumerics.inverted)
      .filter { !$0.isEmpty }.joined(separator: " ")
  }
  static func artist(_ song: Song) -> String {
    key(song.artist.components(separatedBy: " & ").first ?? song.artist)
  }
  static func recording(_ song: Song) -> String {
    let name = artist(song)
    var title = key(song.title)
    for suffix in [" official music video", " official audio", " official video", " lyrics"]
    where title.hasSuffix(suffix) { title.removeLast(suffix.count) }
    return name.isEmpty || title.isEmpty ? song.source : name + "\t" + title
  }

  static func suggestions(list: Playlist, library: Library, round: Int) async -> [Pick] {
    guard !list.songs.isEmpty else { return [] }
    let names = Set(list.songs.map(artist)).subtracting([""])
    var groups = [Group]()
    for other in library.playlists.filter({ $0.id != list.id }).prefix(24) {
      if other.songs.contains(where: { names.contains(artist($0)) || list.contains($0) }) {
        groups.append(Group(songs: other.songs, reason: "También en " + other.name, weight: 1.8))
      }
    }
    let matches = library.queue.filter { names.contains(artist($0)) }
    if !matches.isEmpty { groups.append(Group(songs: matches, reason: "De tu cola", weight: 2)) }
    let seeds = list.songs.filter { $0.provider != nil }
    if !seeds.isEmpty {
      var used = Set<String>()
      var selected = [Song]()
      for i in seeds.indices {
        let song = seeds[(i + round) % seeds.count]
        let name = artist(song)
        guard used.insert(name.isEmpty ? song.source : name).inserted else { continue }
        selected.append(song)
        if selected.count == 3 { break }
      }
      let remote = await withTaskGroup(of: (Int, Group?).self) { tasks in
        for (index, seed) in selected.enumerated() {
          tasks.addTask {
            guard !Task.isCancelled else { return (index, nil) }
            let name = artist(seed)
            if seed.provider == .youtube {
              let radio = (try? await CatalogSearch.station(for: seed)) ?? []
              // A generic country chart often includes the seed but no related artists.
              if !name.isEmpty && radio.contains(where: { artist($0) == name }) {
                return (
                  index, Group(songs: [seed] + radio, reason: "Por " + seed.title, weight: 2.4)
                )
              }
            }
            guard !Task.isCancelled else { return (index, nil) }
            let request: CatalogSearch
            if seed.provider == .soundCloud, seed.url.pathComponents.count == 3 {
              request = CatalogSearch(
                provider: .soundCloud, query: seed.subtitle,
                profile: seed.url.deletingLastPathComponent())
            } else {
              guard !name.isEmpty, SuggestionQuery(.youtube, text: seed.artist) != nil else {
                return (index, nil)
              }
              request = CatalogSearch(provider: .youtube, query: seed.artist)
            }
            let hits = (try? await request.results()) ?? []
            var tracks = hits.filter { seed.provider == .soundCloud || artist($0) == name }
            if seed.provider == .youtube && tracks.count < 3 && !Task.isCancelled,
               let query = SuggestionQuery(.youtube, text: seed.artist + " " + seed.title) {
              let specific = CatalogSearch(provider: .youtube, query: query.term)
              tracks += ((try? await specific.results()) ?? []).filter { artist($0) == name }
            }
            return (index, Group(songs: tracks, reason: "Más de " + seed.subtitle, weight: 1.6))
          }
        }
        var results = [(Int, Group)]()
        for await (index, group) in tasks { if let group { results.append((index, group)) } }
        return results.sorted { $0.0 < $1.0 }.map { $0.1 }
      }
      groups += remote
    }
    guard !Task.isCancelled else { return [] }
    return rank(list: list, groups: groups)
  }

  static func rank(list: Playlist, groups: [Group]) -> [Pick] {
    let existing = Set(list.songs.map(recording))
    let sources = Set(list.songs.map(\.source))
    let names = list.songs.map(artist).filter { !$0.isEmpty }
    let counts = Dictionary(grouping: names, by: { $0 }).mapValues(\.count)
    let affinity = ImplicitALS.fit([names] + groups.map { $0.songs.prefix(60).map(artist) })
    var scores = [String: Double]()
    var tracks = [String: Pick]()
    for group in groups {
      var seen = Set<String>()
      for (i, song) in group.songs.prefix(60).enumerated() {
        let id = recording(song)
        guard !existing.contains(id), !sources.contains(song.source), seen.insert(id).inserted
        else { continue }
        let name = artist(song)
        let familiar = counts[name] ?? 0
        let factor = affinity[name] ?? 0
        if familiar == 0 && factor < 0.02 && group.weight < 2 { continue }
        scores[id, default: 0] += group.weight / (1 + Double(i) * 0.07)
        if tracks[id] == nil {
          tracks[id] = Pick(song: song, reason: group.reason)
          scores[id, default: 0] += 3 * factor + log1p(Double(familiar))
        }
      }
    }
    var perArtist = [String: Int]()
    var unique = Set<String>()
    var result = [Pick]()
    let sorted = scores.keys.sorted {
      scores[$0] == scores[$1] ? $0 < $1 : scores[$0]! > scores[$1]!
    }
    for limit in [2, 20] {
      for id in sorted {
        guard let pick = tracks[id] else { continue }
        let name = artist(pick.song)
        guard perArtist[name, default: 0] < limit, unique.insert(pick.song.source).inserted else {
          continue
        }
        result.append(pick)
        perArtist[name, default: 0] += 1
        if result.count == 24 { return result }
      }
    }
    return result
  }
}

// Small implicit ALS model, using the same confidence function as src/recommend/als.rs.
// Fit on the cooperative executor with bounded contexts, not on the main actor.
private enum ImplicitALS {
  static let k = 6
  typealias Row = [(Int, Double)]
  static func fit(_ contexts: [[String]]) -> [String: Double] {
    guard contexts.count > 1, !contexts[0].isEmpty else { return [:] }
    var ids = [String: Int]()
    let rows = contexts.map { names -> Row in
      var counts = [Int: Int]()
      for name in names where !name.isEmpty {
        let id = ids[name] ?? ids.count
        ids[name] = id
        counts[id, default: 0] += 1
      }
      return counts.keys.sorted().map { ($0, 1 + 12 * log1p(Double(counts[$0]!))) }
    }
    var columns = Array(repeating: Row(), count: ids.count)
    for (index, row) in rows.enumerated() {
      for (j, c) in row { columns[j].append((index, c)) }
    }
    var factors = columns.indices.map { j in
      (0..<k).map { i in 0.1 * sin(Double((i + 1) * (j + 11))) }
    }
    for _ in 0..<6 { factors = update(columns, update(rows, factors)) }
    let user = update([rows[0]], factors)[0]
    return ids.mapValues { j in
      min(1, max(0, zip(user, factors[j]).reduce(0) { $0 + $1.0 * $1.1 }))
    }
  }

  static func update(_ rows: [Row], _ vectors: [[Double]]) -> [[Double]] {
    var base = [Double](repeating: 0, count: k * k)
    for i in 0..<k { base[i * k + i] = 0.45 }
    func outer(_ a: inout [Double], _ v: [Double], _ weight: Double) {
      for i in 0..<k { for j in 0...i { a[i * k + j] += weight * v[i] * v[j] } }
    }
    for v in vectors { outer(&base, v, 1) }
    return rows.map { row in
      var a = base
      var b = [Double](repeating: 0, count: k)
      for (j, c) in row {
        outer(&a, vectors[j], c - 1)
        for i in 0..<k { b[i] += c * vectors[j][i] }
      }
      for i in 0..<k {
        for j in 0...i {
          var value = a[i * k + j]
          for t in 0..<j { value -= a[i * k + t] * a[j * k + t] }
          a[i * k + j] = i == j ? sqrt(value) : value / a[j * k + j]
        }
        for j in 0..<i { b[i] -= a[i * k + j] * b[j] }
        b[i] /= a[i * k + i]
      }
      for i in (0..<k).reversed() {
        for j in (i + 1)..<k { b[i] -= a[j * k + i] * b[j] }
        b[i] /= a[i * k + i]
      }
      return b
    }
  }
}
