//! The system's media controls: Windows SMTC (`SystemMediaTransportControls`: the media flyout, media
//! keys and "notch" widgets, issue [#9](https://github.com/fabox-os/Senthym/issues/9)) and macOS Now
//! Playing (Control Centre, the lock screen, media keys and headphone buttons). Linux has MPRIS
//! instead (`src/mpris.rs`). Windows uses the `souvlaki` crate; macOS is written in Swift
//! (`macos/NowPlaying.swift`, compiled by `build.rs`) and bridged over plain C functions.
//!
//! Unlike the Linux MPRIS integration (`src/mpris.rs`), this runs entirely on the main (UI)
//! thread, with no background thread or executor: `SystemMediaTransportControls` is obtained
//! `for` a specific window (`ISystemMediaTransportControlsInterop::GetForWindow`), and the
//! `souvlaki` crate's own example constructs and drives it from the thread that owns that
//! window's message loop — the pattern followed here, rather than an unproven alternative that
//! can't be checked against a real Windows machine from this project's Linux-only build
//! environment. Every call is a synchronous, in-process WinRT call (no `.await` anywhere in
//! `souvlaki`'s Windows backend), so there is nothing to run concurrently in the first place.
//!
//! The one piece that has to happen before the app itself exists is getting the window's HWND —
//! `main.rs` reads it from `eframe`'s `CreationContext` and passes it to [`start`].

/// What the OS flyout and third-party widgets should show right now.
pub struct Update {
    pub playing: bool,
    pub position_ms: u64,
    /// `None` when nothing is loaded (shown as stopped, with no metadata).
    pub track: Option<TrackInfo>,
}

pub struct TrackInfo {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art_url: Option<String>,
    pub duration_ms: u64,
}

/// A control the flyout, a hardware media key, or a widget like Nock sent.
#[derive(Debug, Clone)]
pub enum Command {
    Play,
    Pause,
    /// The flyout's own play/pause button reports which state it wants directly, so this is
    /// never actually sent today — kept so a later media-key binding that only knows "toggle"
    /// (as media keys usually do) has somewhere to go without widening this enum again.
    Toggle,
    Stop,
    Next,
    Previous,
    /// The flyout's seek buttons give only a direction, never an amount; mapped to a fixed step.
    SeekBy(i64),
    /// The flyout's own seek bar was dragged to an absolute position (ms).
    SetPosition(u64),
}

#[cfg(target_os = "windows")]
mod native {
    use super::{Command, Update};
    use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig, SeekDirection};
    use std::sync::mpsc::Sender;
    use std::time::Duration;

    /// A ten-second step for the flyout's plain forward/back seek buttons, which give no amount
    /// of their own — the same step Senthym's own "seek forwards/back" shortcuts use.
    const SEEK_STEP_MS: i64 = 10_000;

    pub struct Handle {
        controls: MediaControls,
        /// The song last described to the system, so its cover isn't fetched again each tick.
        shown: Option<(String, String, Option<String>, u64)>,
    }

    /// `hwnd`: the app window's native handle, read once at startup (`None` on a
    /// build where it couldn't be obtained — SMTC needs a specific window, so there is nothing to
    /// attach to without one). Every control the flyout sends is turned into `to_msg(Command)` and
    /// placed on `tx`, the app's own existing message channel, right there in the callback.
    pub fn start<M, F>(hwnd: Option<isize>, tx: Sender<M>, to_msg: F) -> Option<Handle>
    where
        M: Send + 'static,
        F: Fn(Command) -> M + Send + 'static,
    {
        // SMTC belongs to one window.
        hwnd?;
        let config = PlatformConfig { dbus_name: "senthym", display_name: "Senthym", hwnd: hwnd.map(|h| h as *mut std::ffi::c_void) };
        let mut controls = match MediaControls::new(config) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("[senthym] media controls: couldn't create them ({e}); the system's player and media keys won't see Senthym");
                return None;
            }
        };
        let result = controls.attach(move |ev| {
            let cmd = match ev {
                MediaControlEvent::Play => Command::Play,
                MediaControlEvent::Pause => Command::Pause,
                MediaControlEvent::Toggle => Command::Toggle,
                MediaControlEvent::Stop => Command::Stop,
                MediaControlEvent::Next => Command::Next,
                MediaControlEvent::Previous => Command::Previous,
                MediaControlEvent::Seek(SeekDirection::Forward) => Command::SeekBy(SEEK_STEP_MS),
                MediaControlEvent::Seek(SeekDirection::Backward) => Command::SeekBy(-SEEK_STEP_MS),
                MediaControlEvent::SeekBy(SeekDirection::Forward, d) => Command::SeekBy(d.as_millis() as i64),
                MediaControlEvent::SeekBy(SeekDirection::Backward, d) => Command::SeekBy(-(d.as_millis() as i64)),
                MediaControlEvent::SetPosition(p) => Command::SetPosition(p.0.as_millis() as u64),
                // Volume and shuffle aren't part of the SMTC flyout's own controls (souvlaki only
                // emits them on other backends); raising/quitting the window isn't meaningful here
                // the way it is for a D-Bus client asking a background player to show itself.
                _ => return,
            };
            let _ = tx.send(to_msg(cmd));
        });
        if let Err(e) = result {
            eprintln!("[senthym] media controls: couldn't attach ({e}); the system's player and media keys won't see Senthym");
            return None;
        }
        Some(Handle { controls, shown: None })
    }

    impl Handle {
        /// Sent only when something actually changed (see `App::update_smtc`): every call here is
        /// a real WinRT round trip, unlike `src/mpris.rs`'s cheap, always-safe position cache.
        pub fn update(&mut self, u: Update) {
            let song = u.track.as_ref().map(|t| (t.title.clone(), t.artist.clone(), t.art_url.clone(), t.duration_ms));
            if song != self.shown {
                let metadata = u.track.as_ref().map(|t| MediaMetadata {
                    title: Some(t.title.as_str()),
                    artist: Some(t.artist.as_str()),
                    album: if t.album.is_empty() { None } else { Some(t.album.as_str()) },
                    cover_url: t.art_url.as_deref(),
                    duration: Some(Duration::from_millis(t.duration_ms)),
                });
                match self.controls.set_metadata(metadata.unwrap_or_default()) {
                    Ok(()) => self.shown = song,
                    Err(e) => eprintln!("[senthym] media controls: couldn't update the song shown ({e})"),
                }
            }
            let progress = Some(MediaPosition(Duration::from_millis(u.position_ms)));
            let playback = match &u.track {
                None => MediaPlayback::Stopped,
                Some(_) if u.playing => MediaPlayback::Playing { progress },
                Some(_) => MediaPlayback::Paused { progress },
            };
            if let Err(e) = self.controls.set_playback(playback) {
                eprintln!("[senthym] media controls: couldn't update playback status ({e})");
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub use native::{start, Handle};

/// The Rust side of the bridge to `macos/NowPlaying.swift`.
#[cfg(target_os = "macos")]
mod swift {
    use super::{Command, Update};
    use std::ffi::{c_char, CString};
    use std::sync::mpsc::Sender;
    use std::sync::{Mutex, OnceLock};

    extern "C" {
        fn senthym_np_start(callback: extern "C" fn(i32, i64));
        fn senthym_np_update(title: *const c_char, artist: *const c_char, album: *const c_char, art_url: *const c_char, new_song: bool, duration_ms: u64, position_ms: u64, playing: bool);
    }

    /// Where the controls go: the callback Swift calls carries no context of its own.
    static SINK: OnceLock<Mutex<Box<dyn Fn(Command) + Send>>> = OnceLock::new();

    extern "C" fn pressed(command: i32, value: i64) {
        // The numbers are the `Command` enum in NowPlaying.swift.
        let command = match command {
            0 => Command::Play,
            1 => Command::Pause,
            2 => Command::Toggle,
            3 => Command::Stop,
            4 => Command::Next,
            5 => Command::Previous,
            6 => Command::SetPosition(value.max(0) as u64),
            _ => return,
        };
        if let Some(Ok(send)) = SINK.get().map(Mutex::lock) {
            send(command);
        }
    }

    pub struct Handle {
        /// The song last described to the system, so its cover isn't fetched again each tick.
        shown: Option<(String, String, Option<String>, u64)>,
    }

    pub fn start<M, F>(_hwnd: Option<isize>, tx: Sender<M>, to_msg: F) -> Option<Handle>
    where
        M: Send + 'static,
        F: Fn(Command) -> M + Send + 'static,
    {
        SINK.set(Mutex::new(Box::new(move |c| {
            let _ = tx.send(to_msg(c));
        })))
        .ok()?;
        // SAFETY: `pressed` lives as long as the program, and this runs on the main thread.
        unsafe { senthym_np_start(pressed) };
        Some(Handle { shown: None })
    }

    fn c_text(s: &str) -> CString {
        CString::new(s.replace('\0', "")).unwrap_or_default()
    }

    impl Handle {
        pub fn update(&mut self, u: Update) {
            let Some(t) = u.track else {
                self.shown = None;
                let none = std::ptr::null();
                // SAFETY: a null title means "nothing loaded"; nothing else is read.
                unsafe { senthym_np_update(none, none, none, none, false, 0, 0, false) };
                return;
            };
            let song = Some((t.title.clone(), t.artist.clone(), t.art_url.clone(), t.duration_ms));
            let new_song = song != self.shown;
            self.shown = song;
            let (title, artist, album) = (c_text(&t.title), c_text(&t.artist), c_text(&t.album));
            let art = t.art_url.as_deref().map(c_text);
            // SAFETY: every pointer is a NUL-terminated string that lives through the call, and Swift copies it.
            unsafe {
                senthym_np_update(title.as_ptr(), artist.as_ptr(), album.as_ptr(), art.as_ref().map_or(std::ptr::null(), |a| a.as_ptr()), new_song, t.duration_ms, u.position_ms, u.playing);
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub use swift::{start, Handle};

/// Elsewhere there is nothing to start, and every
/// `Handle` call is a no-op — the app's own calls need no `#[cfg]` of their own either way.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod stub {
    use super::{Command, Update};
    use std::sync::mpsc::Sender;

    pub struct Handle;

    impl Handle {
        pub fn update(&mut self, _u: Update) {}
    }

    pub fn start<M, F>(_hwnd: Option<isize>, _tx: Sender<M>, _to_msg: F) -> Option<Handle>
    where
        M: Send + 'static,
        F: Fn(Command) -> M + Send + 'static,
    {
        None
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub use stub::{start, Handle};
