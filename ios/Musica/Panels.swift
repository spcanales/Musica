import SwiftUI

struct DJPanel: View {
  let model: Player
  @State private var clip: Double
  @State private var fade: Double
  @Environment(\.dismiss) private var dismiss

  init(model: Player) {
    self.model = model
    _clip = State(initialValue: model.library.clip)
    _fade = State(initialValue: model.library.fade)
  }
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 22) {
        Label("Modo DJ", systemImage: "opticaldisc").font(.title2.bold())
        Text("Mezcla por BPM sin cambiar el tono. Si no hay tempo, sigue la cola.")
          .foregroundStyle(Color.dim)
        VStack {
          HStack {
            Text("Tiempo por canción")
            Spacer()
            Text(timeText(clip)).foregroundStyle(Color.coral)
          }
          Slider(value: $clip, in: 10...300, step: 5).accessibilityLabel("Tiempo por canción")
            .onChange(of: clip) { _, t in fade = min(t / 2, fade) }
        }
        VStack {
          HStack {
            Text("Fundido")
            Spacer()
            Text("\(Int(fade)) s").foregroundStyle(Color.coral)
          }
          Slider(value: $fade, in: 1...min(12, clip / 2), step: 1).accessibilityLabel(
            "Duración del fundido")
        }
        Text(
          "Añade al menos dos archivos o enlaces de audio directo. El DJ espera a que la siguiente pista tenga audio. Los reproductores web conservan sus propios controles."
        )
        .foregroundStyle(Color.dim).font(.footnote)
        if model.library.dj {
          Button("Desactivar DJ") {
            model.configureDJ(false, clip, fade)
            dismiss()
          }
          .buttonStyle(ActionStyle(primary: false))
        }
        Button(model.library.dj ? "Guardar cambios" : "Activar DJ") {
          model.configureDJ(true, clip, fade)
          dismiss()
        }.buttonStyle(ActionStyle())
      }.monospacedDigit().padding(24).padding(.top, 12)
    }.presentationDetents([.height(model.library.dj ? 585 : 510), .large])
  }
}

struct ActionStyle: ButtonStyle {
  var primary = true
  func makeBody(configuration: Configuration) -> some View {
    configuration.label.font(.headline).frame(maxWidth: .infinity).frame(height: 48)
      .background(primary ? Color.coral : Color.white.opacity(0.1), in: Capsule())
      .foregroundStyle(primary ? Color.base : .white).opacity(configuration.isPressed ? 0.7 : 1)
  }
}

struct EqualizerPanel: View {
  @Bindable var model: Player
  @Environment(\.dismiss) private var dismiss
  let hz = ["90", "180", "400", "1k", "2,5k", "5,5k", "10k"]
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 14) {
        Toggle(isOn: $model.library.eq) {
          Label("Ecualizador", systemImage: "slider.vertical.3").font(.title2.bold())
        }.onChange(of: model.library.eq) { model.applyEQ() }
        if model.web != nil || model.song?.hls == true
          || (model.song?.provider == .soundCloud && !model.applyingEQ)
        {
          Text(
            "El ecualizador se aplica a archivos y audio directo compatible. No modifica los reproductores web ni HLS."
          ).font(.footnote).foregroundStyle(Color.dim)
        } else {
          Text(
            model.library.eq ? "Activo · Cambios en tiempo real" : "Desactivado · Ajustes guardados"
          )
          .font(.subheadline).foregroundStyle(Color.dim)
        }
        LazyVGrid(
          columns: Array(repeating: GridItem(.flexible(), spacing: 6), count: 4), spacing: 8
        ) {
          ForEach(Library.presets, id: \.0) { preset in
            let selected = model.library.gains == preset.1
            Button {
              model.library.gains = preset.1
              model.library.eq = true
              model.applyEQ()
            } label: {
              Text(preset.0).font(.caption.bold()).lineLimit(1).minimumScaleFactor(0.75)
                .frame(maxWidth: .infinity).frame(height: 37)
                .foregroundStyle(selected ? Color.base : .white)
                .background(selected ? Color.coral : Color.white.opacity(0.1), in: Capsule())
            }
          }
        }
        HStack {
          Text("Hz")
          Spacer()
          Text("−12")
          Spacer()
          Text("0")
          Spacer()
          Text("+12")
          Spacer()
          Text("dB")
        }
        .foregroundStyle(Color.dim).font(.caption)
        ForEach(hz.indices, id: \.self) { i in
          HStack(spacing: 12) {
            Text(hz[i]).frame(width: 38, alignment: .leading)
            Slider(
              value: Binding(
                get: { Double(model.library.gains[i]) },
                set: { gain in
                  model.library.gains[i] = Int8(gain.rounded())
                  model.library.eq = true
                  model.applyEQ()
                }), in: -12...12, step: 1
            ).accessibilityLabel("\(hz[i]) Hz")
            Text(String(format: "%+d", Int(model.library.gains[i]))).monospacedDigit()
              .foregroundStyle(Color.coral).frame(width: 34, alignment: .trailing)
          }.font(.subheadline.weight(.medium))
        }
        HStack {
          Button("Restablecer") {
            model.library.gains = Array(repeating: 0, count: 7)
            model.applyEQ()
          }.buttonStyle(ActionStyle(primary: false))
          Button("Listo") {
            model.save()
            dismiss()
          }.buttonStyle(ActionStyle())
        }.padding(.top, 6)
      }.padding(20).padding(.top, 16)
    }.presentationDetents([.height(675), .large])
  }
}

struct About: View {
  let model: Player
  @Environment(\.dismiss) private var dismiss
  var body: some View {
    NavigationStack {
      List {
        HStack(spacing: 14) {
          Image("Brand").resizable().scaledToFit().frame(width: 65, height: 65)
          VStack(alignment: .leading) {
            Text("Musica").font(.title2.bold())
            Text("by sp001").foregroundStyle(Color.coral)
            Text(
              "iPhone · \(Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "") · Prueba"
            ).font(.caption)
          }
        }
        #if MUSICA_NATIVE_YT
          Section("Prueba de audio") {
            NavigationLink {
              ApolloView(model: model)
            } label: {
              Label("Probar con Apollo 11", systemImage: "waveform")
            }
            Text(
              "Pausa la pista actual y reproduce un fragmento de voz de la NASA con yt-dlp y Rust. Las pistas compatibles de YouTube Music también usan este motor."
            )
            .font(.footnote)
          }
        #endif
        Section("Reproducción") {
          Text(
            "El corazón guarda la pista en Tus me gusta. Contrae el reproductor con la flecha y toca la carátula para volver a ampliarlo. Con DJ activo se suspenden el orden aleatorio y la repetición."
          )
          Text(
            "Para mezclar, importa archivos o pega enlaces HTTPS de audio. Toca un resultado para reproducirlo o pulsa + para añadirlo a la cola. Puedes seguir buscando mientras suena. SoundCloud puede seguir sonando con la pantalla bloqueada. Cuando se usa el reproductor web de YouTube, la reproducción se pausa al salir. Usa «Abrir en YouTube Music» para escuchar en la app oficial con Premium."
          )
          Text("Esta edición de desarrollo se instala y actualiza con Xcode.")
        }.font(.subheadline)
        Section("Créditos y licencia") {
          Text(
            "Basado en Senthym de fabox-os. Motor de audio en Rust con AVFoundation. Reproductores de YouTube y SoundCloud."
          )
          Link("Código fuente", destination: URL(string: "https://github.com/spcanales/Musica")!)
          Link("Proyecto Senthym", destination: URL(string: "https://github.com/fabox-os/Senthym")!)
          NavigationLink("Licencia GNU GPL-3.0") {
            ScrollView {
              if let url = Bundle.main.url(forResource: "LICENSE", withExtension: nil),
                let text = try? String(contentsOf: url, encoding: .utf8)
              {
                Text(text).font(.caption.monospaced()).textSelection(.enabled).padding()
              }
            }.navigationTitle("GNU GPL-3.0")
          }
        }
      }.navigationTitle("Acerca de Musica").navigationBarTitleDisplayMode(.inline)
        .toolbar { Button("Listo") { dismiss() } }
    }
  }
}
