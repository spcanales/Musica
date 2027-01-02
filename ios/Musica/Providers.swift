import SwiftUI
import WebKit

extension Song {
  func youtubeMusicLink(at position: Double) -> URL? {
    guard provider == .youtube, let id = Provider.videoID(url) else { return nil }
    var address = URLComponents(string: "https://music.youtube.com/watch")!
    address.queryItems = [.init(name: "v", value: id)]
    if position.isFinite, position >= 1, position <= 864000 {
      address.queryItems?.append(.init(name: "t", value: "\(Int(position))s"))
    }
    return address.url
  }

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
    let artist = String((values["author_name"] as? String ?? "").prefix(100))
    let suffix = " by " + artist
    let name =
      provider == .soundCloud && !artist.isEmpty && title.hasSuffix(suffix)
      ? String(title.dropLast(suffix.count)) : title
    return (String(name.prefix(250)), artist)
  }
}

struct EmbeddedPlayer: UIViewRepresentable {
  let view: WKWebView
  func makeUIView(context: Context) -> WKWebView { view }
  func updateUIView(_ uiView: WKWebView, context: Context) {}
}

// Providers keep control of playback. No audio extraction, cookies or stream URLs in the queue.
@MainActor final class ProviderPlayer: NSObject, WKScriptMessageHandler, WKNavigationDelegate {
  let view: WKWebView
  var event: ((String, Double) -> Void)?
  private var song: Song
  private var generation = 0
  private var pending: Double
  private var wantsPlay = true
  private(set) var ready = false
  var source: String { song.source }
  private(set) var knownDuration = 0.0
  private var timeout: Task<Void, Never>?
  init(song: Song, position: Double) {
    self.song = song
    pending = position
    let config = WKWebViewConfiguration()
    config.allowsInlineMediaPlayback = true
    config.mediaTypesRequiringUserActionForPlayback = []
    if song.provider == .soundCloud {
      config.defaultWebpagePreferences.preferredContentMode = .desktop
      // Request playback on the document that owns the audio element, including the widget frame.
      let script = WKUserScript(
        source: """
          if (location.hostname === "w.soundcloud.com" && navigator.audioSession) {
            try { navigator.audioSession.type = "playback" } catch {}
          }
          """, injectionTime: .atDocumentStart, forMainFrameOnly: false)
      config.userContentController.addUserScript(script)
    }
    view = WKWebView(frame: .zero, configuration: config)
    super.init()
    view.navigationDelegate = self
    view.scrollView.isScrollEnabled = false
    view.isOpaque = false
    view.configuration.userContentController.add(self, name: "events")
  }

  func canReuse(for next: Song) -> Bool {
    ready && next.provider == song.provider && next.provider != nil && !view.isLoading
  }

  // Keep the visible player and its connections. Never start a hidden second player.
  func replace(with next: Song, position: Double) {
    song = next
    knownDuration = 0
    ready = false
    wantsPlay = true
    pending = position
    generation += 1
    let token = generation
    let target = Provider.videoID(next.url) ?? next.source
    view.callAsyncJavaScript(
      "window.switchTrack(target, token)", arguments: ["target": target, "token": token], in: nil,
      in: .page
    ) { [weak self] result in
      guard let self, self.generation == token, !self.ready, self.event != nil else { return }
      if case .failure = result { self.start() }
    }
    timeout?.cancel()
    timeout = Task { [weak self] in
      try? await Task.sleep(for: .seconds(6))
      guard !Task.isCancelled, let self, self.generation == token, !self.ready else { return }
      self.start()
    }
  }

  func start() {
    guard let service = song.provider else { return }
    timeout?.cancel()
    generation += 1
    let origin = "https://" + (Bundle.main.bundleIdentifier?.lowercased() ?? "local.musica.ios")
    let body: String
    if service == .youtube, let id = Provider.videoID(song.url) {
      body = """
        <link rel="preconnect" href="https://i.ytimg.com">
        <iframe id="player" allow="autoplay; encrypted-media; fullscreen"
          src="https://www.youtube.com/embed/\(id)?enablejsapi=1&amp;playsinline=1&amp;origin=\(origin)"></iframe>
        <script>
        let incoming = null;
        window.switchTrack=(video,token)=>{
          incoming={video,token};
          player.cueVideoById(video);
        };
        function onYouTubeIframeAPIReady() {
          window.player=new YT.Player('player',{
            events:{
              onReady:()=>{
                window.play=()=>player.playVideo(); window.pause=()=>player.pauseVideo();
                window.jump=t=>player.seekTo(t,true); emit('ready');
                setInterval(()=>{if(!incoming && player.getPlayerState()===1){
                  emit('duration',player.getDuration());emit('time',player.getCurrentTime())
                }},700);
              },
              onAutoplayBlocked:()=>emit('pause'),
              onError:()=>emit('error'),
              onStateChange:e=>{
                if(incoming) {
                  if(e.data===5 && player.getVideoData().video_id===incoming.video) {
                    generation=incoming.token; incoming=null; emit('ready');
                  }
                  return;
                }
                if(e.data===0)emit('ended'); if(e.data===1)emit('play'); if(e.data===2)emit('pause')
              }
            }});
        }
        </script><script src="https://www.youtube.com/iframe_api"></script>
        """
    } else {
      let encoded = song.source.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? ""
      body = """
        <link rel="preconnect" href="https://api-widget.soundcloud.com">
        <link rel="preconnect" href="https://a-v2.sndcdn.com">
        <script>
          try { if (navigator.audioSession) navigator.audioSession.type = "playback"; } catch {}
        </script>
        <iframe id="player" allow="autoplay" src="https://w.soundcloud.com/player/?url=\(encoded)&amp;visual=false&amp;show_comments=false"></iframe>
        <script src="https://w.soundcloud.com/player/api.js"></script>
        <script>
          const p=SC.Widget('player'), e=SC.Widget.Events;
          window.play=()=>p.play(); window.pause=()=>p.pause(); window.jump=t=>p.seekTo(t*1000);
          const loaded=()=>{p.getDuration(n=>emit('duration',n/1000));emit('ready')};
          p.bind(e.READY,loaded);
          window.switchTrack=(url,token)=>{
            p.unbind(e.READY);
            p.pause();
            p.load(url,{auto_play:false,visual:false,show_comments:false,callback:()=>{
              generation=token; loaded();
            }});
          };
          p.bind(e.PLAY,()=>emit('play'));p.bind(e.PAUSE,()=>emit('pause'));
          p.bind(e.PLAY_PROGRESS,v=>emit('time',v.currentPosition/1000));
          p.bind(e.FINISH,()=>emit('ended'));p.bind(e.ERROR,()=>emit('error'));
        </script>
        """
    }
    let html = """
      <!doctype html><html><head><meta name="viewport" content="width=device-width,initial-scale=1">
      <style>html,body,iframe,#player{margin:0;width:100%;height:100%;border:0;background:#100b15}</style></head>
      <body><script>let generation=\(generation);
      function emit(type,n=0){window.webkit.messageHandlers.events.postMessage([generation,type,n])}</script>
      \(body)</body></html>
      """
    view.loadHTMLString(html, baseURL: URL(string: origin + "/"))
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
    guard message.frameInfo.isMainFrame, let values = message.body as? [Any], values.count == 3,
      values[0] as? Int == generation,
      let type = values[1] as? String, let n = values[2] as? Double, n.isFinite, n >= 0
    else { return }
    if type == "ready" {
      guard !ready else { return }
      ready = true
      timeout?.cancel()
      if pending > 0 {
        seek(pending)
        pending = 0
      }
      #if DEBUG && targetEnvironment(simulator)
        if ProcessInfo.processInfo.environment["MUSICA_TEST"] != nil {
          // A muted web page may be suspended by WebKit. Exercise audible background audio
          // only for the short NASA speech sample in the dedicated simulator test.
          let volume =
            ProcessInfo.processInfo.environment["MUSICA_TEST"] == "soundcloud-background" ? 4 : 0
          view.evaluateJavaScript(
            song.provider == .youtube ? "player.mute()" : "p.setVolume(\(volume))")
        }
      #endif
      command(wantsPlay ? "play" : "pause")
    }
    if type == "duration" { knownDuration = n }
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
