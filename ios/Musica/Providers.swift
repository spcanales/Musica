import SwiftUI
import WebKit

extension Song {
  // Ask only the selected provider for the title of a public track.
  func details() async -> (String, String)? {
    guard let provider, !Task.isCancelled else { return nil }
    let endpoint =
      provider == .youtube ? "https://www.youtube.com/oembed" : "https://soundcloud.com/oembed"
    var components = URLComponents(string: endpoint)!
    let address =
      provider == .youtube ? source : "https://soundcloud.com" + url.path(percentEncoded: true)
    if url.host == "on.soundcloud.com" { return nil }
    components.queryItems = [
      .init(name: "url", value: address), .init(name: "format", value: "json"),
    ]
    guard let u = components.url else { return nil }
    var request = URLRequest(url: u, timeoutInterval: 7)
    request.httpShouldHandleCookies = false
    guard let (data, response) = try? await URLSession.shared.data(for: request),
      (response as? HTTPURLResponse)?.statusCode == 200, data.count <= 256_000,
      let values = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
      let title = values["title"] as? String, !title.isEmpty
    else { return nil }
    return (String(title.prefix(250)), String((values["author_name"] as? String ?? "").prefix(100)))
  }
}

struct Browser: UIViewRepresentable {
  let view: WKWebView
  func makeUIView(context: Context) -> WKWebView { view }
  func updateUIView(_ uiView: WKWebView, context: Context) {}
}

struct Search: Identifiable {
  let id = UUID()
  let provider: Provider
  let query: String
}

struct Catalog: View {
  let search: Search
  let add: (Song) -> Void
  @Environment(\.dismiss) private var dismiss
  @State private var view = WKWebView()
  @State private var item: Song?
  @State private var loading = true
  var body: some View {
    NavigationStack {
      VStack(spacing: 0) {
        if loading { ProgressView().padding(8) }
        Browser(view: view)
        HStack(spacing: 14) {
          Button {
            view.goBack()
          } label: {
            Image(systemName: "chevron.backward")
          }
          .accessibilityLabel("Atrás")
          Text(item?.title ?? "Abre una pista para añadirla")
            .font(.subheadline).lineLimit(2).frame(maxWidth: .infinity, alignment: .leading)
          Button("Añadir") {
            guard var item else { return }
            if let title = view.title, !title.isEmpty {
              item.title = title.replacingOccurrences(of: " - YouTube Music", with: "")
            }
            view.pauseAllMediaPlayback()
            add(item)
            dismiss()
          }.buttonStyle(.borderedProminent).disabled(item == nil)
        }.padding()
      }
      .navigationTitle(search.provider.rawValue).navigationBarTitleDisplayMode(.inline)
      .toolbar { Button("Cerrar") { dismiss() } }
      .onAppear { view.load(URLRequest(url: search.provider.search(search.query))) }
      .onReceive(view.publisher(for: \.url)) { url in
        item = nil
        if let url, Provider.match(url) == search.provider { item = try? Song.remote(url) }
      }
      .onReceive(view.publisher(for: \.isLoading)) { loading = $0 }
      .onDisappear {
        view.stopLoading()
        view.pauseAllMediaPlayback()
      }
    }
  }
}

// Providers keep control of playback. No audio extraction, cookies or stream URLs in the queue.
@MainActor final class ProviderPlayer: NSObject, WKScriptMessageHandler, WKNavigationDelegate {
  let view: WKWebView
  var event: ((String, Double) -> Void)?
  private let song: Song
  private var pending: Double
  private var wantsPlay = true
  private var ready = false
  private var timeout: Task<Void, Never>?
  init(song: Song, position: Double) {
    self.song = song
    pending = position
    let config = WKWebViewConfiguration()
    config.allowsInlineMediaPlayback = true
    config.mediaTypesRequiringUserActionForPlayback = []
    view = WKWebView(frame: .zero, configuration: config)
    super.init()
    view.navigationDelegate = self
    view.scrollView.isScrollEnabled = false
    view.isOpaque = false
    view.configuration.userContentController.add(self, name: "events")
  }

  func start() {
    guard let service = song.provider else { return }
    let body: String
    if service == .youtube, let id = Provider.videoID(song.url) {
      body = """
        <div id="player"></div><script>
        function onYouTubeIframeAPIReady() {
          window.player=new YT.Player('player',{width:'100%',height:'100%',videoId:'\(id)',
            playerVars:{playsinline:1,origin:window.location.origin},
            events:{
              onReady:()=>{
                window.play=()=>player.playVideo(); window.pause=()=>player.pauseVideo();
                window.jump=t=>player.seekTo(t,true); emit('ready');
                setInterval(()=>{if(player.getPlayerState()===1){
                  emit('duration',player.getDuration());emit('time',player.getCurrentTime())
                }},700);
              },
              onAutoplayBlocked:()=>emit('pause'),
              onError:()=>emit('error'),
              onStateChange:e=>{if(e.data===0)emit('ended'); if(e.data===1)emit('play'); if(e.data===2)emit('pause')}
            }});
        }
        </script><script src="https://www.youtube.com/iframe_api"></script>
        """
    } else {
      let encoded = song.source.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? ""
      body = """
        <iframe id="player" allow="autoplay" src="https://w.soundcloud.com/player/?url=\(encoded)&amp;visual=true"></iframe>
        <script src="https://w.soundcloud.com/player/api.js"></script>
        <script>
          const p=SC.Widget('player'), e=SC.Widget.Events;
          window.play=()=>p.play(); window.pause=()=>p.pause(); window.jump=t=>p.seekTo(t*1000);
          p.bind(e.READY,()=>{p.getDuration(n=>emit('duration',n/1000));emit('ready')});
          p.bind(e.PLAY,()=>emit('play'));p.bind(e.PAUSE,()=>emit('pause'));
          p.bind(e.PLAY_PROGRESS,v=>emit('time',v.currentPosition/1000));
          p.bind(e.FINISH,()=>emit('ended'));p.bind(e.ERROR,()=>emit('error'));
        </script>
        """
    }
    let html = """
      <!doctype html><html><head><meta name="viewport" content="width=device-width,initial-scale=1">
      <style>html,body,iframe,#player{margin:0;width:100%;height:100%;border:0;background:#100b15}</style></head>
      <body><script>function emit(type,n=0){window.webkit.messageHandlers.events.postMessage([type,n])}</script>
      \(body)</body></html>
      """
    let id = Bundle.main.bundleIdentifier?.lowercased() ?? "local.musica.ios"
    view.loadHTMLString(html, baseURL: URL(string: "https://\(id)/"))
    timeout = Task { [weak self] in
      try? await Task.sleep(for: .seconds(25))
      if !Task.isCancelled, self?.ready == false { self?.event?("error", 0) }
    }
  }

  func command(_ op: String) {
    wantsPlay = op == "play"
    guard ready else { return }
    view.evaluateJavaScript(wantsPlay ? "window.play()" : "window.pause()")
  }
  func seek(_ t: Double) {
    guard t.isFinite, t >= 0 else { return }
    if ready { view.evaluateJavaScript("window.jump(\(t))") } else { pending = t }
  }
  func close() {
    timeout?.cancel()
    event = nil
    view.configuration.userContentController.removeScriptMessageHandler(forName: "events")
    view.pauseAllMediaPlayback()
    view.stopLoading()
  }
  func userContentController(
    _ controller: WKUserContentController, didReceive message: WKScriptMessage
  ) {
    guard message.frameInfo.isMainFrame, let values = message.body as? [Any], values.count == 2,
      let type = values[0] as? String, let n = values[1] as? Double, n.isFinite, n >= 0
    else { return }
    if type == "ready" {
      ready = true
      timeout?.cancel()
      if pending > 0 { seek(pending) }
      #if DEBUG && targetEnvironment(simulator)
        if ProcessInfo.processInfo.environment["MUSICA_TEST"] != nil {
          view.evaluateJavaScript(song.provider == .youtube ? "player.mute()" : "p.setVolume(0)")
        }
      #endif
      command(wantsPlay ? "play" : "pause")
    }
    if type == "error" { timeout?.cancel() }
    event?(type, n)
  }
  func webView(
    _ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
    decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
  ) {
    // Keep the local bridge exclusive to the generated document.
    guard action.targetFrame?.isMainFrame == true else {
      decisionHandler(.allow)
      return
    }
    let local =
      action.request.url?.host == Bundle.main.bundleIdentifier?.lowercased()
      || action.request.url?.scheme == "about"
    decisionHandler(action.navigationType == .other && local ? .allow : .cancel)
  }
  func webViewWebContentProcessDidTerminate(_ webView: WKWebView) { event?("error", 0) }
}
