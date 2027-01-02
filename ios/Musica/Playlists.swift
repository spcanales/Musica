import SwiftUI

struct ListRequest: Identifiable {
  let id = UUID()
  var adding: Song?
}

struct Playlists: View {
  let model: Player
  let adding: Song?
  let onPlay: () -> Void
  @Environment(\.dismiss) private var dismiss
  @State private var path: [UUID] = []
  @State private var draft: Playlist?
  @State private var name = ""
  @State private var deleting: Playlist?
  @State private var error: String?
  @State private var showPicksFirst = false

  var body: some View {
    NavigationStack(path: $path) {
      List {
        if let adding {
          Section("Canción") { title(adding) }
        }
        Section {
          Button {
            edit(Playlist(name: "", songs: adding.map { [$0] } ?? []))
          } label: {
            Label("Nueva lista", systemImage: "plus.circle.fill")
          }
          if adding == nil && !model.queue.isEmpty {
            Button {
              edit(Playlist(name: "", songs: model.queue))
            } label: {
              Label("Guardar tu cola como lista", systemImage: "text.badge.plus")
            }
          }
        }
        if adding == nil && !Downloads.shared.songs.isEmpty {
          Section {
            NavigationLink {
              List(Downloads.shared.songs) { song in
                HStack {
                  Button {
                    model.choose(song, playNow: true)
                    onPlay()
                    dismiss()
                  } label: {
                    title(song).frame(maxWidth: .infinity, alignment: .leading).contentShape(
                      Rectangle())
                  }.buttonStyle(.plain)
                  DownloadControl(model: model, song: song)
                }
              }.navigationTitle("Descargas").scrollContentBackground(.hidden).background(Color.base)
            } label: {
              Label(
                "Descargas · \(Downloads.shared.songs.count)", systemImage: "arrow.down.circle.fill"
              )
            }
          }
        }
        Section("Mis listas") {
          if model.library.playlists.isEmpty {
            Text("Crea una lista y añade canciones desde los resultados o el menú de cada pista.")
              .font(.subheadline).foregroundStyle(Color.dim)
          }
          ForEach(
            [model.library.favorites].compactMap { $0 }
              + model.library.playlists.filter { $0.id != model.library.favoritesID }
          ) { list in
            if let adding {
              let exists = list.contains(adding)
              Button {
                var updated = list
                updated.songs.append(adding)
                save(updated)
              } label: {
                HStack {
                  summary(list)
                  Spacer()
                  Image(systemName: exists ? "checkmark.circle.fill" : "plus.circle")
                }
              }.disabled(exists || list.songs.count >= 500)
            } else {
              NavigationLink(value: list.id) { summary(list) }
                .swipeActions {
                  Button("Eliminar", role: .destructive) { deleting = list }
                  Button("Renombrar") { edit(list) }.tint(Color.coral)
                }
            }
          }
        }
      }
      .navigationTitle(adding == nil ? "Listas" : "Añadir a lista")
      #if DEBUG && targetEnvironment(simulator)
        .onAppear {
          if ProcessInfo.processInfo.environment["MUSICA_PANEL"] == "discovery",
            let id = model.library.playlists.first?.id
          {
            path = [id]
          }
        }
      #endif
      .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Listo") { dismiss() } } }
      .navigationDestination(for: UUID.self) { id in
        if let list = model.library.playlists.first(where: { $0.id == id }) {
          detail(list)
        }
      }
      .scrollContentBackground(.hidden).background(Color.base)
    }
    .alert(
      draft?.name.isEmpty == true ? "Nueva lista" : "Renombrar lista",
      isPresented: Binding(get: { draft != nil }, set: { if !$0 { draft = nil } })
    ) {
      TextField("Nombre", text: $name)
      Button("Guardar") {
        if var list = draft {
          list.name = trimmed
          save(list)
        }
      }.disabled(!available)
      Button("Cancelar", role: .cancel) {}
    } message: {
      Text("Usa un nombre único de hasta 80 caracteres.")
    }
    .confirmationDialog(
      "Eliminar «\(deleting?.name ?? "")»",
      isPresented: Binding(
        get: { deleting != nil }, set: { if !$0 { deleting = nil } }), titleVisibility: .visible,
      presenting: deleting
    ) { list in
      Button("Eliminar lista", role: .destructive) {
        path.removeAll()
        model.removeFromList(list)
      }
      Button("Cancelar", role: .cancel) {}
    } message: { _ in
      Text("Se conservarán tu cola y las demás listas.")
    }
    .alert(
      "Musica",
      isPresented: Binding(get: { error != nil }, set: { if !$0 { error = nil } })
    ) {
      Button("Aceptar") {}
    } message: {
      Text(error ?? "")
    }
    .onChange(of: model.message) { _, value in
      guard let value else { return }
      error = value
      model.message = nil
    }
  }

  private var trimmed: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }
  private var available: Bool {
    !trimmed.isEmpty && trimmed.count <= 80
      && !model.library.playlists.contains {
        $0.id != draft?.id && $0.name.localizedCaseInsensitiveCompare(trimmed) == .orderedSame
      }
  }
  private func edit(_ list: Playlist) {
    name = list.name
    draft = list
  }
  private func save(_ list: Playlist) {
    let new = !model.library.playlists.contains { $0.id == list.id }
    guard model.storeList(list) else {
      error = model.message
      model.message = nil
      return
    }
    if adding != nil { dismiss() } else if new { path = [list.id] }
  }
  private func play(_ list: Playlist, _ track: Song? = nil) {
    model.playList(list.id, startingAt: track?.id)
    onPlay()
    dismiss()
  }

  private func title(_ song: Song) -> some View {
    HStack(spacing: 12) {
      TrackCover(item: song, active: model.playing && model.song?.source == song.source)
      VStack(alignment: .leading, spacing: 4) {
        Text(song.title).font(.subheadline.bold()).foregroundStyle(.white)
        Text(song.subtitle).font(.caption).foregroundStyle(Color.dim)
      }.lineLimit(1)
    }
  }
  private func summary(_ list: Playlist) -> some View {
    HStack(spacing: 12) {
      if list.id == model.library.favoritesID {
        Image(systemName: "heart.fill").font(.title2).foregroundStyle(Color.coral)
          .frame(width: 46, height: 46).background(
            Color.card, in: RoundedRectangle(cornerRadius: 10))
      } else if let track = list.songs.first {
        TrackCover(item: track)
      } else {
        Image(systemName: "music.note.list").frame(width: 46, height: 46)
          .foregroundStyle(Color.coral).background(
            Color.card, in: RoundedRectangle(cornerRadius: 10))
      }
      VStack(alignment: .leading, spacing: 4) {
        Text(list.name).font(.headline).lineLimit(1).foregroundStyle(.white)
        Text(list.songs.count == 1 ? "1 canción" : "\(list.songs.count) canciones")
          .font(.caption).foregroundStyle(Color.dim)
      }
    }.padding(.vertical, 2)
  }

  private func detail(_ list: Playlist) -> some View {
    List {
      Section {
        HStack {
          Button {
            play(list)
          } label: {
            Label("Reproducir", systemImage: "play.fill").font(.headline)
          }
          Spacer()
          Button {
            showPicksFirst.toggle()
          } label: {
            Label(
              showPicksFirst ? "Ver pistas" : "Sugerencias",
              systemImage: showPicksFirst ? "music.note.list" : "sparkles"
            )
            .font(.subheadline.bold())
          }.disabled(list.songs.count >= 500)
        }.buttonStyle(.borderless).disabled(list.songs.isEmpty)
      }
      if showPicksFirst { recommendations(list) }
      Section {
        ForEach(list.songs) { song in
          HStack {
            Button {
              play(list, song)
            } label: {
              title(song).frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
            }.buttonStyle(.plain)
            DownloadControl(model: model, song: song)
          }.swipeActions {
            Button("Quitar", role: .destructive) { model.removeFromList(list, songID: song.id) }
          }
        }.onMove { source, destination in
          var reordered = list
          reordered.songs.move(fromOffsets: source, toOffset: destination)
          save(reordered)
        }
        if list.songs.isEmpty {
          Text("Añade canciones desde los resultados de búsqueda o desde tu cola.").foregroundStyle(
            Color.dim)
        }
      }
      if !showPicksFirst { recommendations(list) }
      let choices = model.queue.filter { !list.contains($0) }
      if !choices.isEmpty && list.songs.count < 500 {
        Section("Añadir desde tu cola") {
          ForEach(choices) { song in
            Button {
              var changed = list
              changed.songs.append(song)
              save(changed)
            } label: {
              HStack {
                title(song)
                Spacer()
                Image(systemName: "plus.circle")
              }
            }
          }
        }
      }
    }.scrollContentBackground(.hidden).background(Color.base)
      .navigationTitle(list.name).navigationBarTitleDisplayMode(.inline)
      .safeAreaInset(edge: .bottom, spacing: 0) {
        if let item = model.preview {
          previewBar(item, in: list)
        }
      }
      .onDisappear { model.endPreview() }
      .toolbar {
        ToolbarItemGroup(placement: .topBarTrailing) {
          if list.songs.count > 1 { EditButton() }
          Menu {
            Button("Renombrar", systemImage: "pencil") { edit(list) }
            Button("Eliminar lista", systemImage: "trash", role: .destructive) { deleting = list }
          } label: {
            Image(systemName: "ellipsis.circle")
          }
        }
      }
  }

  private func addSuggestion(_ song: Song, to list: Playlist) {
    guard var current = model.library.playlists.first(where: { $0.id == list.id }),
      current.songs.count < 500, !current.contains(song)
    else { return }
    current.songs.append(song)
    save(current)
  }

  private func previewBar(_ item: Song, in list: Playlist) -> some View {
    let added = list.contains(item)
    return VStack(spacing: 5) {
      if let web = model.web {
        EmbeddedPlayer(view: web.view).id(ObjectIdentifier(web))
          .frame(height: 200).clipShape(RoundedRectangle(cornerRadius: 12))
      }
      HStack(spacing: 6) {
        Button {
          model.toggle()
        } label: {
          ZStack {
            Circle().fill(Color.coral)
            if model.buffering {
              ProgressView().tint(Color.base)
            } else {
              Image(systemName: model.playing ? "pause.fill" : "play.fill").foregroundStyle(
                Color.base)
            }
          }.frame(width: 44, height: 44)
        }.accessibilityLabel(model.playing ? "Pausar escucha previa" : "Reanudar escucha previa")
        VStack(alignment: .leading, spacing: 2) {
          Text(added ? "Añadida a la lista" : "Escucha previa").font(.caption.bold())
            .foregroundStyle(Color.coral)
          Text(item.title).font(.subheadline.bold()).lineLimit(1)
          Text(item.subtitle).font(.caption).foregroundStyle(Color.dim).lineLimit(1)
        }
        Spacer(minLength: 0)
        Button {
          addSuggestion(item, to: list)
        } label: {
          Image(systemName: added ? "checkmark.circle.fill" : "plus.circle")
            .font(.title2).frame(width: 44, height: 44)
        }.disabled(added || list.songs.count >= 500)
          .accessibilityLabel(added ? "Ya está en la lista" : "Añadir a la lista")
        Button {
          model.endPreview()
        } label: {
          Image(systemName: "xmark").foregroundStyle(Color.dim).frame(width: 44, height: 44)
        }.accessibilityLabel("Terminar escucha previa")
      }
      if model.duration > 0 {
        ProgressView(value: min(model.position, model.duration), total: model.duration)
          .tint(Color.coral)
      }
    }.padding(.horizontal, 16).padding(.vertical, 12).background(Color.card)
  }

  @ViewBuilder private func recommendations(_ list: Playlist) -> some View {
    if !list.songs.isEmpty && list.songs.count < 500 {
      SuggestionSection(
        model: model, list: list,
        add: { song in addSuggestion(song, to: list) }
      ).id(list.id)
    }
  }
}

private struct SuggestionSection: View {
  let model: Player
  let list: Playlist
  let add: (Song) -> Void
  @State private var picks = [Discovery.Pick]()
  @State private var loading = true
  @State private var round = 0
  @State private var offset = 0
  @State private var skipped = Set<String>()

  var body: some View {
    let available = picks.filter { !list.contains($0.song) && !skipped.contains($0.id) }
    Section {
      if loading {
        HStack {
          ProgressView()
          Text("Buscando canciones afines…").font(.subheadline)
        }
      } else if available.isEmpty {
        Text("Sin más coincidencias. Añade otro artista o vuelve a intentarlo.")
          .font(.subheadline).foregroundStyle(Color.dim)
      } else {
        let page = available.indices.map { available[($0 + offset) % available.count] }.prefix(4)
        ForEach(page) { pick in
          let selected = model.preview?.source == pick.song.source
          let playing = selected && model.playing
          HStack(spacing: 10) {
            Button {
              model.listen(pick.song)
            } label: {
              HStack(spacing: 10) {
                TrackCover(item: pick.song).overlay {
                  RoundedRectangle(cornerRadius: 10).fill(.black.opacity(0.42))
                  if selected && model.buffering {
                    ProgressView().tint(.white)
                  } else {
                    Image(systemName: playing ? "pause.fill" : "play.fill")
                      .font(.headline).foregroundStyle(.white)
                  }
                }
                VStack(alignment: .leading, spacing: 2) {
                  Text(pick.song.title).font(.subheadline.bold()).foregroundStyle(
                    selected ? Color.coral : .white)
                  Text(pick.song.subtitle).font(.caption).foregroundStyle(Color.dim)
                  Text(pick.reason).font(.caption2).foregroundStyle(Color.coral)
                }.lineLimit(1)
                Spacer(minLength: 0)
              }.contentShape(Rectangle())
            }.buttonStyle(.plain)
              .accessibilityLabel(
                (playing ? "Pausar " : "Escuchar ") + pick.song.title + ", " + pick.song.subtitle
              )
              .accessibilityHint("Sin añadir a la lista ni a la cola")
            Button {
              add(pick.song)
            } label: {
              Image(systemName: "plus.circle").font(.title2).frame(width: 44, height: 44)
            }.buttonStyle(.borderless).accessibilityLabel(
              "Añadir \(pick.song.title) a \(list.name)")
          }
          .swipeActions { Button("Descartar") { skipped.insert(pick.id) }.tint(.gray) }
        }
      }
    } header: {
      HStack {
        Label("Sugerencias", systemImage: "sparkles")
        Spacer()
        Button {
          if offset + 4 < available.count {
            offset += 4
          } else {
            offset = 0
            round += 1
          }
        } label: {
          Label(available.isEmpty ? "Reintentar" : "Más", systemImage: "arrow.clockwise")
            .frame(minHeight: 36)
        }.disabled(loading)
      }.textCase(nil)
    }
    .task(id: round) {
      loading = true
      let result = await Discovery.suggestions(list: list, library: model.library, round: round)
      guard !Task.isCancelled else { return }
      picks = result
      loading = false
    }
  }
}

extension Playlist {
  func contains(_ song: Song) -> Bool {
    songs.contains { $0.local == song.local && $0.source == song.source }
  }
}
