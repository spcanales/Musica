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
          if new != .active { model.save() }
          if new == .background, model.web != nil { model.pause() }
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
  @State private var search: Search?
  @State private var files = false
  @State private var edit: Song?
  @State private var bpm = ""
  @State private var dragging: Double?
  @FocusState private var typing: Bool
  @Environment(\.verticalSizeClass) var size

  var body: some View {
    VStack(spacing: 12) {
      header
      if (size != .compact && model.web == nil) || typing { input }
      if let web = model.web {
        Browser(view: web.view).id(ObjectIdentifier(web))
          .frame(minHeight: 200, idealHeight: 220, maxHeight: 240)
          .clipShape(RoundedRectangle(cornerRadius: 14))
          .padding(.horizontal, 16)
      }
      if size != .compact || model.web == nil { tracks }
      if let song = model.song { player(song) }
    }
    .padding(.top, 8)
    .background(
      LinearGradient(
        colors: [Color.card.opacity(0.8), .base, .base], startPoint: .top, endPoint: .bottom
      )
      .background(Color.base).ignoresSafeArea()
    )
    .sheet(item: $panel) { value in
      Group {
        switch value {
        case .dj: DJPanel(model: model)
        case .eq: EqualizerPanel(model: model)
        case .about: About()
        }
      }.presentationDragIndicator(.visible).presentationBackground(Color.card)
    }
    .sheet(item: $search) { s in Catalog(search: s) { item in model.add(item) } }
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
      isPresented: Binding(get: { model.message != nil }, set: { if !$0 { model.message = nil } })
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
            search = Search(provider: provider, query: "NASA Apollo 11")
          } else {
            panel = Panel(rawValue: initial)
          }
        }
        await SimulatorCheck.run(model)
      }
    #endif
  }

  private var header: some View {
    HStack(spacing: 10) {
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
        if !text.isEmpty {
          Button {
            text = ""
          } label: {
            Image(systemName: "xmark.circle.fill").foregroundStyle(Color.dim)
          }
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
            service = s
            if text.isEmpty { typing = true }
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
    if let url = URL(string: term), url.scheme != nil {
      do {
        model.add(try Song.remote(url))
        text = ""
      } catch { model.message = error.localizedDescription }
    } else if !term.isEmpty {
      if model.playing { model.pause() }
      search = Search(provider: service, query: term)
    } else {
      typing = true
    }
  }

  private var tracks: some View {
    VStack(spacing: 6) {
      HStack {
        Text("Tu cola").font(.title3.bold())
        if !model.queue.isEmpty {
          Text("\(model.queue.count)").font(.caption.bold()).foregroundStyle(Color.dim)
            .padding(.horizontal, 8).padding(.vertical, 3).background(Color.card, in: Capsule())
        }
        Spacer()
        if model.web != nil {
          Button("Buscar") {
            model.leaveWeb()
            typing = true
          }.font(.subheadline)
        } else if !model.queue.isEmpty {
          Button("Añadir archivos") { files = true }.font(.subheadline).disabled(model.importing)
        }
      }.padding(.horizontal, 19)
      if model.queue.isEmpty {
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
              ForEach(model.queue) { song in row(song).id(song.id) }
            }.padding(.horizontal, 10)
          }.onChange(of: model.library.current) { _, id in
            if let id { withAnimation { scroll.scrollTo(id, anchor: .center) } }
          }.scrollDismissesKeyboard(.interactively)
        }
      }
    }.frame(maxHeight: .infinity)
  }

  private func row(_ song: Song) -> some View {
    let selected = song.id == model.library.current
    return HStack(spacing: 4) {
      Button {
        typing = false
        if selected { model.toggle() } else { model.select(song) }
      } label: {
        HStack(spacing: 11) {
          Image(
            systemName: selected && model.playing
              ? "waveform" : song.local ? "music.note" : "play.fill"
          )
          .foregroundStyle(Color.coral).frame(width: 44, height: 44)
          .background(Color.card, in: RoundedRectangle(cornerRadius: 11))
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
      Menu {
        if !song.local { Link("Abrir enlace original", destination: song.url) }
        if song.provider == nil {
          Button("Ajustar BPM") {
            bpm = song.bpm > 0 ? String(Int(song.bpm.rounded())) : ""
            edit = song
          }
        }
        Button("Quitar de la cola", role: .destructive) { model.remove(song) }
      } label: {
        Image(systemName: "ellipsis").frame(width: 38, height: 44).foregroundStyle(Color.dim)
      }
    }.padding(.vertical, 9).padding(.leading, 9)
      .background(
        selected ? Color.coral.opacity(0.1) : Color.clear, in: RoundedRectangle(cornerRadius: 16))
  }

  private func player(_ item: Song) -> some View {
    VStack(spacing: 4) {
      HStack(spacing: 12) {
        Image("Brand").resizable().scaledToFit().frame(width: 45, height: 45)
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
        Spacer()
        if model.buffering { ProgressView().tint(.coral) }
        if model.web != nil {
          Button {
            model.leaveWeb()
          } label: {
            Image(systemName: "xmark.circle.fill").font(.title2)
          }
          .accessibilityLabel("Cerrar reproductor web")
        }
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
      HStack(spacing: 38) {
        Button {
          model.previous()
        } label: {
          Image(systemName: "backward.end.fill").frame(width: 44, height: 44)
        }.accessibilityLabel("Anterior")
        Button {
          model.toggle()
        } label: {
          Image(systemName: model.playing ? "pause.fill" : "play.fill").foregroundStyle(Color.base)
            .frame(width: 56, height: 56).background(Color.coral, in: Circle())
        }.accessibilityLabel(model.playing ? "Pausa" : "Reproducir")
        Button {
          model.advance(user: true)
        } label: {
          Image(systemName: "forward.end.fill").frame(width: 44, height: 44)
        }.accessibilityLabel("Siguiente")
      }.font(.title2).foregroundStyle(Color.dim)
    }.padding(.horizontal, 19).padding(.vertical, 13)
      .background(Color.card.opacity(0.85), in: RoundedRectangle(cornerRadius: 24))
      .padding(.horizontal, 6)
  }
}
