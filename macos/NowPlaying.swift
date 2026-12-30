// macOS Now Playing: Control Centre, the lock screen, media keys and headphone buttons.
// Rust (src/smtc.rs) calls the two `@_cdecl` functions below on the main thread; controls pressed
// by the person come back through the callback given to `senthym_np_start`.

import AppKit
import MediaPlayer

/// Command numbers shared with src/smtc.rs.
private enum Command: Int32 {
    case play = 0, pause, toggle, stop, next, previous, setPosition
}

public typealias NowPlayingCallback = @convention(c) (Int32, Int64) -> Void

private final class NowPlaying {
    static let shared = NowPlaying()

    private var callback: NowPlayingCallback?
    private var info: [String: Any] = [:]
    /// Grows with every new song, so a cover that arrives late is not put on the next one.
    private var song = 0

    func start(_ callback: @escaping NowPlayingCallback) {
        self.callback = callback
        let center = MPRemoteCommandCenter.shared()
        let buttons: [(MPRemoteCommand, Command)] = [
            (center.playCommand, .play),
            (center.pauseCommand, .pause),
            (center.togglePlayPauseCommand, .toggle),
            (center.stopCommand, .stop),
            (center.nextTrackCommand, .next),
            (center.previousTrackCommand, .previous),
        ]
        for (button, command) in buttons {
            button.addTarget { [weak self] _ in
                self?.send(command)
                return .success
            }
        }
        // The seek bar.
        center.changePlaybackPositionCommand.addTarget { [weak self] event in
            guard let event = event as? MPChangePlaybackPositionCommandEvent else { return .commandFailed }
            self?.send(.setPosition, Int64(event.positionTime * 1000))
            return .success
        }
    }

    private func send(_ command: Command, _ value: Int64 = 0) {
        callback?(command.rawValue, value)
    }

    func setSong(title: String, artist: String, album: String, artURL: String?, duration: Double) {
        song += 1
        info = [
            MPMediaItemPropertyTitle: title,
            MPMediaItemPropertyArtist: artist,
            MPMediaItemPropertyPlaybackDuration: duration,
        ]
        if !album.isEmpty {
            info[MPMediaItemPropertyAlbumTitle] = album
        }
        if let artURL = artURL, let url = URL(string: artURL) {
            loadCover(url, for: song)
        }
    }

    private func loadCover(_ url: URL, for wanted: Int) {
        DispatchQueue.global(qos: .utility).async {
            guard let image = NSImage(contentsOf: url) else { return }
            DispatchQueue.main.async {
                guard wanted == self.song else { return }
                self.info[MPMediaItemPropertyArtwork] = MPMediaItemArtwork(boundsSize: image.size) { _ in image }
                MPNowPlayingInfoCenter.default().nowPlayingInfo = self.info
            }
        }
    }

    func setStatus(playing: Bool, position: Double) {
        info[MPNowPlayingInfoPropertyElapsedPlaybackTime] = position
        info[MPNowPlayingInfoPropertyPlaybackRate] = playing ? 1.0 : 0.0
        let center = MPNowPlayingInfoCenter.default()
        center.nowPlayingInfo = info
        center.playbackState = playing ? .playing : .paused
    }

    func clear() {
        song += 1
        info = [:]
        let center = MPNowPlayingInfoCenter.default()
        center.nowPlayingInfo = nil
        center.playbackState = .stopped
    }
}

@_cdecl("senthym_np_start")
public func senthymNowPlayingStart(_ callback: @escaping NowPlayingCallback) {
    NowPlaying.shared.start(callback)
}

/// `title` is nil when nothing is loaded. The song's details are read only when `newSong` is true.
@_cdecl("senthym_np_update")
public func senthymNowPlayingUpdate(
    _ title: UnsafePointer<CChar>?,
    _ artist: UnsafePointer<CChar>?,
    _ album: UnsafePointer<CChar>?,
    _ artURL: UnsafePointer<CChar>?,
    _ newSong: Bool,
    _ durationMs: UInt64,
    _ positionMs: UInt64,
    _ playing: Bool
) {
    guard let title = title else {
        NowPlaying.shared.clear()
        return
    }
    if newSong {
        NowPlaying.shared.setSong(
            title: String(cString: title),
            artist: artist.map { String(cString: $0) } ?? "",
            album: album.map { String(cString: $0) } ?? "",
            artURL: artURL.map { String(cString: $0) },
            duration: Double(durationMs) / 1000)
    }
    NowPlaying.shared.setStatus(playing: playing, position: Double(positionMs) / 1000)
}
