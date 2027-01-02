import SwiftUI
import UniformTypeIdentifiers

extension Color {
  static let coral = Color(red: 1, green: 0.52, blue: 0.41)
  static let base = Color(red: 0.052, green: 0.032, blue: 0.072)
  static let card = Color(red: 0.144, green: 0.097, blue: 0.175)
  static let dim = Color(red: 0.73, green: 0.66, blue: 0.77)
}
func timeText(_ seconds: Double) -> String {
  let value = seconds.isFinite ? Int(max(0, min(864000, seconds))) : 0
  return String(format: "%d:%02d", value / 60, value % 60)
}

@main struct MusicaApp: App {
  @State private var model = Player()
  @Environment(\.scenePhase) private var phase
  var body: some Scene {
    WindowGroup {
      Home(model: model)
        .preferredColorScheme(.dark)
        .tint(.coral)
        .onChange(of: phase) { _, new in
          if new == .background {
            model.enterBackground()
          } else if new == .inactive {
            model.save()
          }
        }
    }
  }
}

struct Record: View {
  var body: some View {
    ZStack {
      Circle().fill(
        AngularGradient(colors: [Color.base, .card, .base, .card, .base], center: .center))
      ForEach(0..<13, id: \.self) { i in
        Circle().inset(by: CGFloat(i) * 4 + 4).stroke(.white.opacity(0.075), lineWidth: 0.8)
      }
      Circle().stroke(
        .linearGradient(
          colors: [.purple, .pink, .coral, .orange], startPoint: .topLeading,
          endPoint: .bottomTrailing), lineWidth: 1.5)
      Circle().fill(
        LinearGradient(
          colors: [.coral, .pink, .purple], startPoint: .topLeading, endPoint: .bottomTrailing)
      )
      .frame(width: 65, height: 65)
      Circle().fill(Color.base).frame(width: 16, height: 16)
    }.frame(width: 176, height: 176).shadow(color: .purple.opacity(0.26), radius: 29)
      .accessibilityHidden(true)
  }
}

enum Panel: String, Identifiable {
  case dj, eq, about
  var id: String { rawValue }
}

struct Home: View {
  @Bindable var model: Player
  @State private var text = ""
  @State private var service = Provider.youtube
  @State private var panel: Panel?
  @State private var lists: ListRequest?
  @State private var browsingQueue = false
  @State private var catalog = Catalog()
  @State private var searchExpanded = false
  @State private var files = false
  @State private var edit: Song?
  @State private var bpm = ""
  @State private var dragging: Double?
  @FocusState private var typing: Bool

  private var suggestionQuery: SuggestionQuery? {
    typing ? SuggestionQuery(service, text: text) : nil
  }

  var body: some View {
    let query = suggestionQuery
    VStack(spacing: 10) {
      if !typing { header }
      if model.web == nil || catalog.showingResults || searchExpanded || typing {
        input.onAppear { if searchExpanded { typing = true } }
      }
      if let web = model.web, model.preview == nil {
        EmbeddedPlayer(view: web.view).id(ObjectIdentifier(web))
          .frame(height: catalog.showingResults || typing ? 200 : 218)
          .clipShape(RoundedRectangle(cornerRadius: 14))
          .padding(.horizontal, 16)
      }
      if let query {
        completions(query)
      } else if catalog.showingResults, let search = catalog.search {
        results(search)
      } else {
        tracks
      }
      if !typing, let song = model.song {
        if catalog.showingResults || model.library.compactPlayer == true {
          miniPlayer(song)
        } else {
          player(song)
        }
      }
    }
    .padding(.top, 8)
    .background(
      LinearGradient(
        colors: [Color.card.opacity(0.8), .base, .base], startPoint: .top, endPoint: .bottom
      )
      .background(Color.base).ignoresSafeArea()
    )
    .sheet(item: $lists) { request in
      Playlists(model: model, adding: request.adding) {
        typing = false
        browsingQueue = false
        catalog.showingResults = false
      }.presentationDragIndicator(.visible)
    }
    .onChange(of: model.library.listID) { _, _ in browsingQueue = false }
    .sheet(item: $panel) { value in
      Group {
        switch value {
        case .dj: DJPanel(model: model)
        case .eq: EqualizerPanel(model: model)
        case .about: About(model: model)
        }
      }.presentationDragIndicator(.visible).presentationBackground(Color.card)
    }
    .task(id: catalog.search?.id) { await catalog.load() }
    .task(id: query) { await catalog.suggest(query) }
    .onChange(of: typing) { _, focused in
      if !focused { searchExpanded = false }
    }
    .onChange(of: text) { _, value in
      if value.isEmpty { catalog.clear() }
    }
    .fileImporter(isPresented: $files, allowedContentTypes: [.audio], allowsMultipleSelection: true)
    { result in
      switch result {
      case .success(let urls): model.addFiles(urls)
      case .failure(let error): model.message = error.localizedDescription
      }
    }
    .alert(
      "Tempo de la pista",
      isPresented: Binding(get: { edit != nil }, set: { if !$0 { edit = nil } })
    ) {
      TextField("BPM", text: $bpm).keyboardType(.numberPad)
      Button("Guardar") {
        if let edit, let value = Float(bpm), (40...240).contains(value) {
          model.setBPM(edit, value)
        } else {
          model.message = "Introduce un valor de 40 a 240 BPM."
        }
      }
      Button("Automático") { if let edit { model.setBPM(edit, 0) } }
      Button("Cancelar", role: .cancel) {}
    } message: {
      Text("De 40 a 240 BPM. El análisis automático está disponible para archivos locales.")
    }
    .alert(
      "Musica",
      isPresented: Binding(
        get: { lists == nil && model.message != nil }, set: { if !$0 { model.message = nil } })
    ) {
      Button("Aceptar") { model.message = nil }
    } message: {
      Text(model.message ?? "")
    }
    .onOpenURL { url in
      if url.isFileURL {
        model.addFiles([url])
      } else {
        text = url.absoluteString
        submit()
      }
    }
    #if DEBUG && targetEnvironment(simulator)
      .task {
        if let initial = ProcessInfo.processInfo.environment["MUSICA_PANEL"] {
          if let provider = Provider(rawValue: initial) {
            service = provider
            text = "NASA Apollo 11"
            catalog.begin(provider, query: text)
          } else if initial == "autocomplete" || initial == "autocomplete-sc" {
            service = initial == "autocomplete" ? .youtube : .soundCloud
            text = service == .youtube ? "50 ce" : "NASA"
            typing = true
          } else if initial == "controls" || initial == "compact" {
            model.library = Library()
            model.library.queue = (0..<5).map { i in
              Song(
                title: ["Horizonte", "La bahía", "Días de verano", "Ecos", "Brisa"][i],
                artist: "Musica · Demo", source: "https://example.invalid/track\(i)")
            }
            model.library.current = model.queue.first?.id
            model.library.compactPlayer = initial == "compact"
            model.duration = 207
            model.position = 56
            model.library.setShuffle(true, startingAt: model.library.current)
            model.library.repeatMode = .all
          } else if initial == "offline" {
            model.library = Library()
            for (n, title) in ["Horizonte", "La bahía", "Días de verano", "Brisa"].enumerated() {
              var item = Song(
                title: title, artist: "Musica · Demo",
                source: "https://example.invalid/audio/\(n).caf")
              item.bpm = [120, 122, 95, 106][n]
              if n < 2 && Downloads.shared.file(item) == nil,
                let pulse = try? SimulatorCheck.fixture(Int(item.bpm))
              {
                try? await Downloads.shared.install(pulse, ext: "caf", for: item)
              }
              model.library.queue.append(item)
            }
            model.library.current = model.queue.first?.id
            model.duration = 14
          } else if initial == "discovery" {
            var sample = try! Song.remote(
              URL(string: "https://music.youtube.com/watch?v=MRxSKFYdJQQ")!,
              name: "Apollo 11 Excerpt 2")
            sample.artist = "NASA"
            model.library = Library()
            model.library.playlists = [Playlist(name: "Misiones Apollo", songs: [sample])]
            lists = ListRequest()
          } else if initial == "lists" {
            lists = ListRequest()
          } else {
            panel = Panel(rawValue: initial)
          }
        }
        await SimulatorCheck.run(model, catalog: catalog)
      }
    #endif
  }

  private var header: some View {
    HStack(spacing: 6) {
      Button {
        panel = .about
      } label: {
        HStack(spacing: 9) {
          Image("Brand").resizable().scaledToFit().frame(width: 42, height: 42)
          VStack(alignment: .leading, spacing: 1) {
            Text("Musica").font(.title3.bold()).foregroundStyle(.white)
            Text("by sp001").font(.caption2).foregroundStyle(Color.dim)
          }
        }
      }.accessibilityLabel("Acerca de Musica")
      Spacer(minLength: 0)
      Button {
        lists = ListRequest()
      } label: {
        Image(systemName: "music.note.list").font(.title3.weight(.semibold)).frame(
          width: 40, height: 42)
      }.accessibilityLabel("Mis listas")
      Button {
        files = true
      } label: {
        if model.importing {
          ProgressView()
        } else {
          Image(systemName: "folder.badge.plus").font(.title3).frame(width: 34, height: 42)
        }
      }.disabled(model.importing).foregroundStyle(Color.dim).accessibilityLabel("Añadir archivos")
      Button {
        panel = .eq
      } label: {
        Image(systemName: "slider.vertical.3").font(.system(size: 19, weight: .semibold)).frame(
          width: 40, height: 40
        )
        .background(model.library.eq ? Color.coral.opacity(0.18) : Color.card, in: Circle())
      }.accessibilityLabel("Ecualizador")
      Button {
        panel = .dj
      } label: {
        HStack(spacing: 6) {
          Image(systemName: "opticaldisc").font(.title3)
          Text("DJ").font(.subheadline.bold())
        }.padding(.horizontal, 13).frame(height: 40)
          .foregroundStyle(model.library.dj ? Color.base : Color.coral)
          .background(model.library.dj ? Color.coral : Color.card, in: Capsule())
      }.accessibilityLabel("Modo DJ")
    }.padding(.horizontal, 16).minimumScaleFactor(0.76)
  }
  private var input: some View {
    VStack(spacing: 10) {
      HStack(spacing: 8) {
        Image(systemName: "magnifyingglass").foregroundStyle(Color.dim)
        TextField("Artista, canción o enlace", text: $text)
          .focused($typing).autocorrectionDisabled().textInputAutocapitalization(.never)
          .submitLabel(.search).onSubmit { submit() }
        if !text.isEmpty || typing {
          Button {
            if text.isEmpty { typing = false } else { text = "" }
          } label: {
            Image(systemName: text.isEmpty ? "keyboard.chevron.compact.down" : "xmark.circle.fill")
              .foregroundStyle(Color.dim).frame(width: 32, height: 44)
          }.accessibilityLabel(text.isEmpty ? "Cerrar teclado" : "Borrar búsqueda")
        }
        Button {
          submit()
        } label: {
          Image(systemName: "arrow.right").font(.body.bold()).foregroundStyle(Color.base)
            .frame(width: 38, height: 38).background(Color.coral, in: Circle())
        }.accessibilityLabel("Buscar o añadir enlace")
      }.padding(.leading, 15).padding(.trailing, 6).frame(height: 50)
        .background(Color.white.opacity(0.065), in: RoundedRectangle(cornerRadius: 18))
      HStack(spacing: 4) {
        ForEach(Provider.allCases) { s in
          Button {
            guard service != s else {
              typing = true
              return
            }
            service = s
            if !typing && catalog.showingResults && !text.isEmpty && !text.contains("://") {
              submit()
            } else {
              typing = true
            }
          } label: {
            HStack(spacing: 6) {
              Image(systemName: s == .youtube ? "play.circle.fill" : "waveform")
              Text(s.rawValue)
            }.font(.subheadline.weight(.semibold)).frame(maxWidth: .infinity).frame(height: 36)
              .foregroundStyle(service == s ? .white : Color.dim)
              .background(service == s ? Color.white.opacity(0.12) : .clear, in: Capsule())
          }
        }
      }.padding(3).background(Color.black.opacity(0.24), in: Capsule())
    }.padding(.horizontal, 16)
  }
  private func submit() {
    let term = text.trimmingCharacters(in: .whitespacesAndNewlines)
    typing = false
    if term.contains("://"), let url = URL(string: term), url.scheme != nil {
      do {
        model.add(try Song.remote(url))
        text = ""
      } catch { model.message = error.localizedDescription }
    } else if !term.isEmpty {
      catalog.begin(service, query: term)
    } else {
      typing = true
    }
  }

  private func find(_ phrase: String, profile: URL? = nil) {
    text = phrase
    typing = false
    catalog.begin(service, query: phrase, profile: profile)
  }

  private func fillButton(_ phrase: String) -> some View {
    Button {
      text = phrase
      typing = true
    } label: {
      Image(systemName: "arrow.up.left").frame(width: 44, height: 44)
    }.accessibilityLabel("Completar con \(phrase)")
  }

  private func completions(_ query: SuggestionQuery) -> some View {
    ScrollView {
      if let result = catalog.suggestions, result.key == query {
        let items = result.items
        let queued = Set(model.queue.filter { !$0.local }.map(\.source))
        LazyVStack(spacing: 2) {
          ForEach(items.artists, id: \.name) { artist in
            HStack {
              Button {
                find(artist.name, profile: artist.profile)
              } label: {
                HStack(spacing: 11) {
                  AsyncImage(url: artist.artwork) { picture in
                    picture.resizable().scaledToFill()
                  } placeholder: {
                    ZStack {
                      Color.card
                      Image(systemName: "person.fill").foregroundStyle(Color.coral)
                    }
                  }.frame(width: 46, height: 46).clipShape(Circle())
                  VStack(alignment: .leading, spacing: 4) {
                    Text(artist.name).font(.headline).foregroundStyle(.white)
                    Text("Artista · \(query.provider.rawValue)").font(.caption).foregroundStyle(
                      Color.dim)
                  }.lineLimit(1)
                  Spacer(minLength: 0)
                }.contentShape(Rectangle())
              }.accessibilityHint("Buscar canciones del artista")
              fillButton(artist.name)
            }.padding(.leading, 9).padding(.vertical, 7)
          }
          ForEach(items.songs) { song in
            resultRow(song, queued: queued.contains(song.source), suggestion: true)
          }
          if !items.phrases.isEmpty && (!items.songs.isEmpty || !items.artists.isEmpty) {
            Divider().padding(.horizontal, 9).padding(.vertical, 5)
          }
          ForEach(items.phrases, id: \.self) { phrase in
            HStack {
              Button {
                find(phrase)
              } label: {
                HStack(spacing: 11) {
                  Image(systemName: "magnifyingglass").frame(width: 46).foregroundStyle(Color.dim)
                  Text(phrase).font(.subheadline).foregroundStyle(.white).lineLimit(1)
                  Spacer(minLength: 0)
                }.frame(minHeight: 44).contentShape(Rectangle())
              }
              fillButton(phrase)
            }.padding(.leading, 9)
          }
          if items.isEmpty {
            Button {
              find(query.term)
            } label: {
              Label(
                "Buscar «\(query.term)» en \(query.provider.rawValue)",
                systemImage: "magnifyingglass"
              )
              .lineLimit(2).frame(minHeight: 44)
            }.padding()
          }
        }.padding(.horizontal, 10)
      } else {
        ProgressView().padding().accessibilityLabel("Buscando sugerencias")
      }
    }.scrollDismissesKeyboard(.never).id(query)
  }

  private func results(_ search: CatalogSearch) -> some View {
    VStack(spacing: 4) {
      HStack {
        Text("Canciones").font(.title3.bold())
        if case .results(let songs) = catalog.state {
          Text("\(songs.count)").font(.caption.bold()).foregroundStyle(Color.dim)
        }
        Spacer()
        Button {
          typing = false
          catalog.showingResults = false
        } label: {
          Label(
            displayedList == nil ? "Tu cola · \(model.queue.count)" : "Volver a lista",
            systemImage: "list.bullet"
          )
          .font(.subheadline.weight(.semibold)).frame(minHeight: 36)
        }
      }.padding(.horizontal, 19)
      switch catalog.state {
      case .loading:
        ProgressView("Buscando en \(search.provider.rawValue)…")
          .frame(maxHeight: .infinity)
      case .failed:
        ScrollView {
          VStack(spacing: 10) {
            Text("No se pudo consultar \(search.provider.rawValue).").font(.headline)
            Text("Revisa la conexión o pega el enlace de una pista.")
              .font(.subheadline).foregroundStyle(Color.dim)
            Button("Reintentar") {
              catalog.begin(search.provider, query: search.query, profile: search.profile)
            }
            .buttonStyle(.bordered)
          }.multilineTextAlignment(.center).padding()
        }
      case .results(let songs):
        let queued = Set(model.queue.filter { !$0.local }.map(\.source))
        ScrollView {
          if songs.isEmpty {
            Text("Sin canciones para «\(search.query)». Prueba con otro título o artista.")
              .foregroundStyle(Color.dim).multilineTextAlignment(.center).padding()
          } else {
            LazyVStack(spacing: 4) {
              ForEach(songs) { song in
                resultRow(song, queued: queued.contains(song.source))
              }
            }.padding(.horizontal, 10)
          }
        }.id(search.id).scrollDismissesKeyboard(.immediately)
      }
    }.frame(maxHeight: .infinity)
  }

  private func resultRow(_ item: Song, queued: Bool, suggestion: Bool = false) -> some View {
    let current = model.song?.source == item.source
    return HStack(spacing: 4) {
      Button {
        typing = false
        if suggestion { catalog.showingResults = false }
        model.choose(item, playNow: true)
      } label: {
        HStack(spacing: 11) {
          TrackCover(item: item, active: current && model.playing)
          VStack(alignment: .leading, spacing: 5) {
            Text(item.title).font(.subheadline.bold()).foregroundStyle(
              current ? Color.coral : .white)
            Text(item.subtitle).font(.caption).foregroundStyle(Color.dim)
          }.lineLimit(1)
          Spacer(minLength: 0)
          if item.seconds > 0 {
            Text(timeText(item.seconds)).font(.caption.monospacedDigit()).foregroundStyle(Color.dim)
          }
        }.contentShape(Rectangle())
      }.accessibilityHint("Reproducir en Musica")
        .contextMenu {
          favoriteAction(item)
          Button("Añadir a lista", systemImage: "text.badge.plus") {
            lists = ListRequest(adding: item)
          }
        }
      Button {
        lists = ListRequest(adding: item)
      } label: {
        Image(systemName: "text.badge.plus").frame(width: 38, height: 44).foregroundStyle(Color.dim)
      }.accessibilityLabel("Añadir a lista")
      Button {
        model.choose(item, playNow: false)
      } label: {
        Image(systemName: queued ? "checkmark.circle.fill" : "plus.circle")
          .font(.title3).frame(width: 44, height: 44)
          .foregroundStyle(queued ? Color.dim : Color.coral)
      }.disabled(queued).accessibilityLabel(queued ? "Ya en la cola" : "Añadir a la cola")
    }.padding(.leading, 9).padding(.vertical, 7)
      .background(
        current ? Color.coral.opacity(0.1) : Color.clear, in: RoundedRectangle(cornerRadius: 15))
  }

  private func favoriteAction(_ item: Song) -> some View {
    let liked = model.library.favorites?.contains(item) == true
    return Button(
      liked ? "Quitar de Tus me gusta" : "Añadir a Tus me gusta",
      systemImage: liked ? "heart.slash" : "heart"
    ) {
      model.toggleFavorite(item)
    }
  }

  private func favoriteButton(_ item: Song) -> some View {
    let liked = model.library.favorites?.contains(item) == true
    return Button {
      model.toggleFavorite(item)
    } label: {
      Image(systemName: liked ? "heart.fill" : "heart").font(.title3)
        .foregroundStyle(liked ? Color.coral : Color.dim).frame(width: 44, height: 44)
        .symbolEffect(.bounce, value: liked)
    }.accessibilityLabel(liked ? "Quitar de Tus me gusta" : "Añadir a Tus me gusta")
  }

  private func miniPlayer(_ item: Song) -> some View {
    HStack(spacing: 6) {
      Button {
        catalog.showingResults = false
        browsingQueue = false
        model.library.compactPlayer = false
        model.save()
      } label: {
        HStack(spacing: 10) {
          TrackCover(item: item)
          VStack(alignment: .leading, spacing: 4) {
            Text(item.title).font(.subheadline.bold()).foregroundStyle(.white)
            Text(item.subtitle).font(.caption).foregroundStyle(Color.dim)
          }.lineLimit(1)
          Spacer(minLength: 0)
        }.contentShape(Rectangle())
      }.accessibilityHint("Mostrar la cola y el reproductor")
      if model.buffering { ProgressView() }
      favoriteButton(item)
      Button {
        model.toggle()
      } label: {
        Image(systemName: model.playing ? "pause.fill" : "play.fill")
          .frame(width: 44, height: 44).background(Color.coral, in: Circle()).foregroundStyle(
            Color.base)
      }.accessibilityLabel(model.playing ? "Pausa" : "Reproducir")
      Button {
        model.advance(user: true)
      } label: {
        Image(systemName: "forward.end.fill").frame(width: 44, height: 44)
      }.accessibilityLabel("Siguiente")
    }.padding(10).background(Color.card, in: RoundedRectangle(cornerRadius: 20))
      .padding(.horizontal, 10)
  }

  private var displayedList: Playlist? { browsingQueue ? nil : model.library.activeList }

  private var tracks: some View {
    let songs = displayedList?.songs ?? model.queue
    return VStack(spacing: 6) {
      HStack {
        Text(displayedList?.name ?? "Tu cola").font(.title3.bold()).lineLimit(1)
        if !songs.isEmpty {
          Text("\(songs.count)").font(.caption.bold()).foregroundStyle(Color.dim)
            .padding(.horizontal, 8).padding(.vertical, 3).background(Color.card, in: Capsule())
        }
        Spacer()
        if model.library.activeList != nil {
          Button {
            browsingQueue.toggle()
          } label: {
            Image(systemName: browsingQueue ? "music.note.list" : "list.bullet")
              .frame(width: 40, height: 40)
          }.accessibilityLabel(browsingQueue ? "Volver a lista" : "Tu cola")
        }
        if catalog.search != nil && (model.web == nil || model.library.activeList == nil) {
          Button("Resultados") {
            typing = false
            catalog.showingResults = true
          }.font(.subheadline)
        }
        if model.web != nil && !typing {
          Button {
            searchExpanded = true
            if catalog.search != nil { catalog.showingResults = true }
          } label: {
            Label("Buscar", systemImage: "magnifyingglass")
          }.font(.subheadline)
        } else if !songs.isEmpty && catalog.search == nil && model.library.activeList == nil {
          Button("Añadir archivos") { files = true }.font(.subheadline).disabled(model.importing)
        }
      }.padding(.horizontal, 19)
      if songs.isEmpty {
        ScrollView {
          VStack(spacing: 12) {
            Record().padding(.bottom, 18)
            Text("Tu próxima mezcla").font(.title2.bold())
            Text("Busca una canción, pega un enlace\no añade música desde Archivos.")
              .multilineTextAlignment(.center).foregroundStyle(Color.dim).font(.subheadline)
            Button {
              files = true
            } label: {
              Label("Añadir archivos", systemImage: "plus").font(.subheadline.bold())
                .padding(.horizontal, 22).frame(height: 46)
                .background(Color.coral, in: Capsule()).foregroundStyle(Color.base)
            }.padding(.top, 12).disabled(model.importing)
          }.frame(maxWidth: .infinity).padding(.top, typing ? 8 : 62)
        }.scrollDismissesKeyboard(.interactively)
      } else {
        ScrollViewReader { scroll in
          ScrollView {
            LazyVStack(spacing: 4) {
              ForEach(songs) { song in row(song).id(song.id) }
            }.padding(.horizontal, 10)
          }.onAppear {
            if let id = model.library.current, displayedList?.id == model.library.listID {
              scroll.scrollTo(id, anchor: .center)
            }
          }.onChange(of: model.library.current) { _, id in
            if let id { withAnimation { scroll.scrollTo(id, anchor: .center) } }
          }.scrollDismissesKeyboard(.interactively)
        }
      }
    }.frame(maxHeight: .infinity)
  }

  private func row(_ song: Song) -> some View {
    let selected = song.id == model.library.current && displayedList?.id == model.library.listID
    return HStack(spacing: 4) {
      Button {
        typing = false
        if selected {
          model.toggle()
        } else if let displayedList {
          model.playList(displayedList.id, startingAt: song.id)
        } else {
          model.playQueueItem(song)
        }
      } label: {
        HStack(spacing: 11) {
          TrackCover(item: song, active: selected && model.playing)
          VStack(alignment: .leading, spacing: 5) {
            Text(song.title).font(.subheadline.bold()).foregroundStyle(
              selected ? Color.coral : .white)
            Text(song.subtitle).font(.caption).foregroundStyle(Color.dim)
          }.lineLimit(1)
          Spacer(minLength: 1)
          if song.bpm > 0 {
            Text("\(Int(song.bpm.rounded())) BPM").font(.caption2).foregroundStyle(Color.dim)
          }
        }.contentShape(Rectangle())
      }
      DownloadControl(model: model, song: song)
      Menu {
        favoriteAction(song)
        Button("Añadir a lista", systemImage: "text.badge.plus") {
          lists = ListRequest(adding: song)
        }
        if let link = song.youtubeMusicLink(at: selected ? model.position : 0) {
          Link("Abrir en YouTube Music", destination: link)
        }
        if !song.local { Link("Abrir enlace original", destination: song.url) }
        if song.nativePlayback {
          Button("Ajustar BPM") {
            bpm = song.bpm > 0 ? String(Int(song.bpm.rounded())) : ""
            edit = song
          }
        }
        if let displayedList {
          Button("Quitar de la lista", role: .destructive) {
            model.removeFromList(displayedList, songID: song.id)
          }
        } else {
          Button("Quitar de la cola", role: .destructive) { model.remove(song) }
        }
      } label: {
        Image(systemName: "ellipsis").frame(width: 38, height: 44).foregroundStyle(Color.dim)
      }
    }.padding(.vertical, 9).padding(.leading, 9)
      .background(
        selected ? Color.coral.opacity(0.1) : Color.clear, in: RoundedRectangle(cornerRadius: 16))
  }

  private func player(_ item: Song) -> some View {
    let loop = model.library.dj ? Library.RepeatMode.off : (model.library.repeatMode ?? .off)
    let shuffle = model.library.shuffle && !model.library.dj
    return VStack(spacing: 4) {
      HStack(spacing: 6) {
        TrackCover(item: item)
        VStack(alignment: .leading, spacing: 4) {
          Text(item.title).font(.headline)
          Text(
            model.fading
              ? "Mezclando con \(model.nextTitle)"
              : (model.library.dj && !model.nextTitle.isEmpty
                ? "Sigue · \(model.nextTitle)" : item.subtitle)
          )
          .font(.caption).foregroundStyle(model.fading ? Color.coral : Color.dim)
        }.lineLimit(1)
        if model.buffering { ProgressView().tint(.coral) }
        Spacer(minLength: 0)
        favoriteButton(item)
        if let link = item.youtubeMusicLink(at: model.position) {
          Link(destination: link) {
            Image(systemName: "arrow.up.right.square").font(.title3).frame(width: 44, height: 44)
          }.accessibilityLabel("Abrir en YouTube Music")
        }
        Button {
          model.library.compactPlayer = true
          model.save()
        } label: {
          Image(systemName: "chevron.down").frame(width: 40, height: 44)
        }.accessibilityLabel("Contraer reproductor")
      }
      if model.duration > 0 {
        Slider(
          value: Binding(
            get: { min(dragging ?? model.position, model.duration) }, set: { dragging = $0 }),
          in: 0...max(0.01, model.duration),
          onEditingChanged: { changing in
            if !changing, let target = dragging {
              model.seek(target)
              dragging = nil
            }
          }
        ).frame(height: 26).accessibilityLabel("Posición")
        HStack {
          Text(timeText(dragging ?? model.position))
          Spacer()
          Text(timeText(model.duration))
        }
        .font(.caption2.monospacedDigit()).foregroundStyle(Color.dim)
      }
      HStack(spacing: 0) {
        Button {
          model.toggleShuffle()
        } label: {
          Image(systemName: "shuffle").font(.title3.weight(.semibold))
            .foregroundStyle(shuffle ? Color.coral : Color.dim)
            .frame(width: 44, height: 44)
        }.accessibilityLabel("Aleatorio")
          .accessibilityValue(shuffle ? "Activado" : "Desactivado")
          .disabled(model.library.dj).opacity(model.library.dj ? 0.4 : 1)
        Spacer(minLength: 2)
        Button {
          model.previous()
        } label: {
          Image(systemName: "backward.end.fill").frame(width: 44, height: 44)
        }.accessibilityLabel("Anterior")
        Spacer(minLength: 2)
        Button {
          model.toggle()
        } label: {
          Image(systemName: model.playing ? "pause.fill" : "play.fill").foregroundStyle(Color.base)
            .frame(width: 56, height: 56).background(Color.coral, in: Circle())
        }.accessibilityLabel(model.playing ? "Pausa" : "Reproducir")
        Spacer(minLength: 2)
        Button {
          model.advance(user: true)
        } label: {
          Image(systemName: "forward.end.fill").frame(width: 44, height: 44)
        }.accessibilityLabel("Siguiente")
        Spacer(minLength: 2)
        Button {
          model.cycleRepeat()
        } label: {
          Image(systemName: loop == .one ? "repeat.1" : "repeat")
            .font(.title3.weight(.semibold))
            .foregroundStyle(loop == .off ? Color.dim : Color.coral)
            .frame(width: 44, height: 44)
        }.accessibilityLabel(loop.label)
          .accessibilityHint("Cambiar a \(loop.next.label)")
          .disabled(model.library.dj).opacity(model.library.dj ? 0.4 : 1)
      }.font(.title2).foregroundStyle(Color.dim)
    }.padding(.horizontal, 19).padding(.vertical, 13)
      .background(Color.card.opacity(0.85), in: RoundedRectangle(cornerRadius: 24))
      .padding(.horizontal, 6)
  }
}

struct TrackCover: View {
  let item: Song
  var active = false
  var body: some View {
    ZStack {
      Color.card
      Image(
        systemName: item.provider == .soundCloud
          ? "waveform" : item.local ? "music.note" : "play.fill"
      )
      .foregroundStyle(Color.coral)
      if let url = item.artwork {
        AsyncImage(url: url) { image in
          image.resizable().scaledToFill()
        } placeholder: {
          Color.clear
        }
      }
      if active {
        Color.black.opacity(0.56)
        Image(systemName: "waveform").foregroundStyle(Color.coral).font(.title3.bold())
      }
    }.frame(width: 46, height: 46).clipShape(RoundedRectangle(cornerRadius: 10))
      .accessibilityHidden(true)
  }

}
