//! Getting the audio of a YouTube Music song onto disk, using the open-source yt-dlp tool.
//! The app keeps its own up-to-date copy of yt-dlp (YouTube changes often and old copies
//! stop working), and falls back to one installed on the system.

use crate::store::{cache_dir, data_dir, Quality};
use std::path::{Path, PathBuf};
use std::sync::Mutex;


const SUMS_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS";
/// Size limit of the song cache, in bytes (estimated; the original uses ExoPlayer's cache).
pub const CACHE_LIMIT_BYTES: u64 = 1024 * 1024 * 1024;

static INSTALL_LOCK: Mutex<()> = Mutex::new(());

pub fn managed_path() -> PathBuf {
    data_dir().join("bin").join(crate::sys::ENGINE_FILE)
}

fn version_of(bin: &Path) -> Option<String> {
    let out = crate::sys::cmd(bin).arg("--version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn bundled() -> Option<PathBuf> {
    let base = std::env::current_exe().ok()?;
    let prefix = base.parent()?.parent()?;
    #[cfg(target_os = "linux")]
    let p = prefix.join("lib/musica/yt-dlp");
    #[cfg(not(target_os = "linux"))]
    let p = prefix.join("Helpers/yt-dlp");
    p.is_file().then_some(p)
}

/// The yt-dlp to use and its version, if any is available.
pub fn find() -> Option<(PathBuf, String)> {
    let managed = managed_path();
    if managed.exists() {
        if let Some(v) = version_of(&managed) {
            return Some((managed, v));
        }
    }
    if let Some(path) = bundled() {
        if let Some(v) = version_of(&path) { return Some((path,v)); }
    }
    let sys = PathBuf::from("yt-dlp");
    version_of(&sys).map(|v| (sys, v))
}

/// Download the latest yt-dlp release into the app's folder.
pub fn install_latest() -> Result<String, String> {
    let _g = INSTALL_LOCK.lock().unwrap();
    let dest = managed_path();
    let _ = std::fs::create_dir_all(dest.parent().unwrap());
    let resp = ureq::get(&format!("https://github.com/yt-dlp/yt-dlp/releases/latest/download/{}", crate::sys::ENGINE_ASSET))
        .timeout(std::time::Duration::from_secs(120))
        .call()
        .map_err(|e| crate::i18n::trf("Couldn't download the Musica streaming engine ({})", &[&e]))?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(resp.into_reader(), 80 * 1024 * 1024), &mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() < 100_000 {
        return Err(crate::i18n::tr("The Musica streaming engine download looks broken").into());
    }
    // The program is run on this computer, so it is only installed when it matches the checksum that
    // the project publishes next to it.
    let sums = ureq::get(SUMS_URL)
        .timeout(std::time::Duration::from_secs(30))
        .call()
        .map_err(|e| crate::i18n::trf("Couldn't check the Musica streaming engine download ({})", &[&e]))?
        .into_string()
        .map_err(|e| e.to_string())?;
    let expected = sums
        .lines()
        .find_map(|l| {
            let mut it = l.split_whitespace();
            match (it.next(), it.next()) {
                (Some(h), Some(n)) if n == crate::sys::ENGINE_ASSET => Some(h.to_lowercase()),
                _ => None,
            }
        })
        .ok_or(crate::i18n::tr("The Musica streaming engine's checksum wasn't found"))?;
    let got: String = {
        use sha2::Digest;
        sha2::Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect()
    };
    if got != expected {
        return Err(crate::i18n::tr("The Musica streaming engine download doesn't match its checksum, so it was not installed").into());
    }
    let tmp = dest.with_extension("part");
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
    }
    std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    version_of(&dest).ok_or_else(|| {
        if cfg!(windows) {
            crate::i18n::tr("The Musica streaming engine won't start. On Windows 10 this usually means the Microsoft Visual C++ Redistributable (x64) is missing: install it from aka.ms/vs/17/release/vc_redist.x64.exe and try again").into()
        } else {
            crate::i18n::tr("The Musica streaming engine won't start").to_string()
        }
    })
}

/// The managed copy, installing it on first use.
pub fn ensure() -> Result<PathBuf, String> {
    // Starting yt-dlp just to read its version costs about half a second, so do it once per run.
    static VERIFIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let managed = managed_path();
    if managed.exists() && VERIFIED.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(managed);
    }
    if managed.exists() && version_of(&managed).is_some() {
        VERIFIED.store(true, std::sync::atomic::Ordering::Relaxed);
        return Ok(managed);
    }
    if let Some(path) = bundled() { return Ok(path); }
    static FIRST_USE: Mutex<()> = Mutex::new(());
    let _guard = FIRST_USE.lock().unwrap();
    if let Some((path, _)) = find() { return Ok(path); }
    match install_latest() {
        Ok(_) => Ok(managed),
        Err(e) => find().map(|(p, _)| p).ok_or(e),
    }
}

/// The folder made inside the one the person picks, so nothing of theirs is ever mixed with the cache.
const CACHE_FOLDER_NAME: &str = "Musica Cache";

/// Where the choice is remembered (read before anything else is loaded, so it has its own file).
fn cache_choice_file() -> PathBuf {
    data_dir().join("song-cache.txt")
}

/// The song cache the person chose, if they chose one.
pub fn custom_cache() -> Option<PathBuf> {
    static CHOICE: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    CHOICE.get_or_init(|| {
        let saved = std::fs::read_to_string(cache_choice_file()).unwrap_or_default();
        let saved = saved.trim_end_matches(['\r', '\n']);
        *CUSTOM_CACHE.lock().unwrap() = (!saved.is_empty()).then(|| PathBuf::from(saved));
    });
    CUSTOM_CACHE.lock().unwrap().clone()
}

static CUSTOM_CACHE: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn default_audio_cache() -> PathBuf {
    cache_dir().join("audio")
}

/// The chosen folder, unless the disk it is on is gone (it is never recreated somewhere else).
fn usable(custom: Option<PathBuf>) -> Option<PathBuf> {
    let c = custom?;
    if !c.parent()?.is_dir() {
        return None;
    }
    std::fs::create_dir_all(&c).ok()?;
    Some(c)
}

/// True when a folder was chosen but cannot be used right now.
pub fn custom_cache_missing() -> bool {
    custom_cache().is_some_and(|c| usable(Some(c)).is_none())
}

pub fn audio_cache() -> PathBuf {
    if let Some(d) = usable(custom_cache()) {
        return d;
    }
    let d = default_audio_cache();
    let _ = std::fs::create_dir_all(&d);
    d
}

/// The cache folder to use for the folder the person picked.
fn cache_inside(picked: &Path) -> PathBuf {
    if picked.file_name().is_some_and(|n| n == CACHE_FOLDER_NAME) {
        picked.to_path_buf()
    } else {
        picked.join(CACHE_FOLDER_NAME)
    }
}

/// Keep new songs in `picked` from now on (`None`: the default place). Returns the old and new folders,
/// for `move_songs`. Nothing changes when the folder cannot be written to.
pub fn set_cache_folder(picked: Option<&Path>) -> std::io::Result<(PathBuf, PathBuf)> {
    let old = audio_cache();
    let new = picked.map(cache_inside);
    let dir = new.clone().unwrap_or_else(default_audio_cache);
    std::fs::create_dir_all(&dir)?;
    let probe = dir.join("write-test.part");
    std::fs::write(&probe, b"ok")?;
    std::fs::remove_file(&probe)?;
    match &new {
        Some(n) => std::fs::write(cache_choice_file(), n.to_string_lossy().as_bytes())?,
        None => match std::fs::remove_file(cache_choice_file()) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        },
    }
    custom_cache(); // make sure the saved choice was read before replacing it
    *CUSTOM_CACHE.lock().unwrap() = new;
    Ok((old, dir))
}

/// Only files the cache itself makes are ever moved, counted or deleted.
fn is_cache_file(p: &Path) -> bool {
    p.is_file()
        && p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| ["m4a", "webm", "opus", "mp4", "mp3", "flac", "ogg", "aac", "wav", "part", "ytdl", "temp"].contains(&e) || e.starts_with("part-"))
}

fn cache_files(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| is_cache_file(p)).collect()).unwrap_or_default()
}

/// Take the saved songs along to the new folder, also across disks. Unfinished downloads stay behind.
/// Returns how many songs could not be moved (they stay where they were).
pub fn move_songs(old: &Path, new: &Path) -> usize {
    if old == new || std::fs::canonicalize(old).ok() == std::fs::canonicalize(new).ok() {
        return 0;
    }
    let mut failed = 0;
    for from in cache_files(old) {
        if from.extension().is_some_and(|e| e.to_string_lossy().starts_with("part") || e == "ytdl" || e == "temp") {
            continue;
        }
        let Some(name) = from.file_name() else { continue };
        let to = new.join(name);
        if to.exists() {
            let _ = std::fs::remove_file(&from);
        } else if std::fs::rename(&from, &to).is_err() && copy_song(&from, &to).is_err() {
            failed += 1;
        }
    }
    failed
}

/// Copy under a temporary name first, so a half copied song is never played.
fn copy_song(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut name = to.as_os_str().to_owned();
    name.push(".part");
    let tmp = PathBuf::from(name);
    let done = std::fs::copy(from, &tmp).and_then(|_| {
        // Keep the age: the songs used longest ago are removed first.
        if let Ok(t) = std::fs::metadata(from).and_then(|m| m.modified()) {
            let _ = std::fs::File::options().append(true).open(&tmp).and_then(|f| f.set_modified(t));
        }
        std::fs::rename(&tmp, to)
    });
    match done {
        Ok(()) => {
            let _ = std::fs::remove_file(from);
            Ok(())
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// A song already in the cache, if any.
pub fn cached(video_id: &str) -> Option<PathBuf> {
    let dir = audio_cache();
    for ext in ["m4a", "webm", "opus", "mp4", "mp3", "flac", "ogg"] {
        let p = dir.join(format!("{video_id}.{ext}"));
        if p.exists() && std::fs::metadata(&p).map(|m| m.len() > 10_000).unwrap_or(false) {
            return Some(p);
        }
        if p.exists() {
            let _ = std::fs::remove_file(&p);
        }
    }
    None
}

/// Remove sign-in copies left behind if the app was closed while a download was running.
pub fn cleanup_temp() {
    if let Ok(rd) = std::fs::read_dir(cache_dir()) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("yt-login-") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Use the YouTube sign-in saved in this browser (firefox, chrome, chromium, brave, edge…).
static BROWSER: Mutex<String> = Mutex::new(String::new());

pub fn set_browser(name: &str) {
    *BROWSER.lock().unwrap() = name.to_string();
}

/// The browser the sign-in is read from (empty when none was chosen).
pub fn browser() -> String {
    BROWSER.lock().unwrap().clone()
}

/// The browsers the sign-in can be read from, in the order they are offered (the names the helper uses).
pub const KNOWN_BROWSERS: &[&str] = if cfg!(target_os = "macos") {
    &["safari", "chrome", "firefox", "edge", "brave", "vivaldi", "opera", "chromium"]
} else {
    &["chrome", "edge", "firefox", "brave", "vivaldi", "opera", "chromium"]
};

/// What this computer has: the browsers the helper can read from, and the one that is the system's default.
pub struct Browsers {
    pub installed: Vec<&'static str>,
    pub default: Option<&'static str>,
}

/// Looked up once (it asks the system a few questions), the first time it is needed.
pub fn browsers() -> &'static Browsers {
    static B: std::sync::OnceLock<Browsers> = std::sync::OnceLock::new();
    B.get_or_init(|| {
        let installed = detect_installed();
        let default = crate::sys::default_browser().filter(|d| KNOWN_BROWSERS.contains(d));
        Browsers { installed, default }
    })
}

/// The browser to suggest when none was chosen yet: the system's default, else the first one found.
pub fn suggested_browser() -> Option<&'static str> {
    let b = browsers();
    b.default.or_else(|| b.installed.first().copied())
}

/// Where each browser keeps its profile on this system (a browser counts as installed when it exists).
fn browser_profile_dirs() -> Vec<(&'static str, Vec<std::path::PathBuf>)> {
    #[cfg(not(target_os = "windows"))]
    let home = dirs::home_dir().unwrap_or_default();
    #[cfg(target_os = "windows")]
    {
        let local = dirs::data_local_dir().unwrap_or_default();
        let roaming = dirs::data_dir().unwrap_or_default();
        vec![
            ("chrome", vec![local.join("Google/Chrome/User Data")]),
            ("edge", vec![local.join("Microsoft/Edge/User Data")]),
            ("firefox", vec![roaming.join("Mozilla/Firefox/Profiles")]),
            ("brave", vec![local.join("BraveSoftware/Brave-Browser/User Data")]),
            ("vivaldi", vec![local.join("Vivaldi/User Data")]),
            ("opera", vec![roaming.join("Opera Software/Opera Stable")]),
            ("chromium", vec![local.join("Chromium/User Data")]),
        ]
    }
    #[cfg(target_os = "macos")]
    {
        let base = home.join("Library/Application Support");
        vec![
            ("safari", vec![home.join("Library/Cookies/Cookies.binarycookies"), home.join("Library/Containers/com.apple.Safari/Data/Library/Cookies/Cookies.binarycookies")]),
            ("chrome", vec![base.join("Google/Chrome")]),
            ("firefox", vec![base.join("Firefox/Profiles")]),
            ("edge", vec![base.join("Microsoft Edge")]),
            ("brave", vec![base.join("BraveSoftware/Brave-Browser")]),
            ("vivaldi", vec![base.join("Vivaldi")]),
            ("opera", vec![base.join("com.operasoftware.Opera")]),
            ("chromium", vec![base.join("Chromium")]),
        ]
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let cfg = dirs::config_dir().unwrap_or_default();
        vec![
            ("chrome", vec![cfg.join("google-chrome")]),
            ("edge", vec![cfg.join("microsoft-edge")]),
            ("firefox", vec![home.join(".mozilla/firefox"), home.join("snap/firefox/common/.mozilla/firefox"), home.join(".var/app/org.mozilla.firefox")]),
            ("brave", vec![cfg.join("BraveSoftware/Brave-Browser")]),
            ("vivaldi", vec![cfg.join("vivaldi")]),
            ("opera", vec![cfg.join("opera")]),
            ("chromium", vec![cfg.join("chromium")]),
        ]
    }
}

fn detect_installed() -> Vec<&'static str> {
    let dirs = browser_profile_dirs();
    KNOWN_BROWSERS.iter().copied().filter(|name| dirs.iter().any(|(n, paths)| n == name && paths.iter().any(|p| p.exists()))).collect()
}

/// A short, friendly name for a browser.
pub fn browser_label(name: &str) -> &'static str {
    match name {
        "chrome" => "Google Chrome",
        "chromium" => "Chromium",
        "edge" => "Microsoft Edge",
        "firefox" => "Firefox",
        "brave" => "Brave",
        "vivaldi" => "Vivaldi",
        "opera" => "Opera",
        "safari" => "Safari",
        _ => "Browser",
    }
}

/// Words that help when reading the sign-in from a browser fails, by what went wrong.
pub fn browser_help(browser: &str, raw: &str) -> String {
    let name = browser_label(browser);
    let low = raw.to_lowercase();
    let chromium_family = matches!(browser, "chrome" | "edge" | "brave" | "vivaldi" | "opera" | "chromium");
    if low.contains("could not copy") || low.contains("database is locked") || low.contains("permission denied") || low.contains("being used by another process") {
        return crate::i18n::trf("{} is still open and keeps its sign-in locked. Close {} completely (also from the tray icon near the clock) and press Connect again.", &[&name, &name]);
    }
    if low.contains("dpapi") || low.contains("decrypt") || low.contains("app-bound") || low.contains("app bound") {
        return if cfg!(windows) && chromium_family {
            crate::i18n::trf("{} on Windows protects its sign-in so other programs can't read it. Pick Firefox instead (sign in to music.youtube.com there once), or use Musica without an account.", &[&name])
        } else {
            crate::i18n::trf("Musica couldn't decrypt {}'s sign-in ({}).", &[&name, &raw])
        };
    }
    if low.contains("could not find") || low.contains("no such file") || low.contains("not found") || low.contains("unsupported browser") {
        return crate::i18n::trf("Musica couldn't find a {} profile on this computer. Pick the browser you use, and sign in to music.youtube.com in it first.", &[&name]);
    }
    if low.contains("keyring") || low.contains("secretstorage") || low.contains("kwallet") {
        return crate::i18n::trf("{}'s sign-in is stored in your system keyring, which Musica couldn't open. Unlock the keyring and try again.", &[&name]);
    }
    crate::i18n::trf("Couldn't read your Google sign-in from {}: {}", &[&name, &raw])
}

/// JavaScript runtimes found on this computer. yt-dlp needs one to solve YouTube's signature
/// challenge; without it, signed-in requests come back with only pictures ("Requested format is
/// not available"). yt-dlp enables deno by default; node and bun have to be named.
fn js_runtimes() -> &'static Vec<&'static str> {
    static FOUND: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    FOUND.get_or_init(|| {
        ["deno", "node", "bun"]
            .into_iter()
            .filter(|n| crate::sys::cmd(n).arg("--version").output().map(|o| o.status.success()).unwrap_or(false))
            .collect()
    })
}

/// The YouTube sign-in handed to yt-dlp. The app's own saved copy of the Google sign-in is used when
/// there is one (no browser to open, no lock on its cookie database, no password-keyring prompt on
/// every song); otherwise the browser the person picked. A private copy of the file is used per run
/// (yt-dlp rewrites the file it is given) and removed afterwards.
struct Login {
    args: Vec<String>,
    temp: Option<PathBuf>,
}

impl Drop for Login {
    fn drop(&mut self) {
        if let Some(t) = &self.temp {
            let _ = std::fs::remove_file(t);
        }
    }
}

fn login() -> Option<Login> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    if crate::providers::google_connected() {
        let saved = data_dir().join("youtube-cookies.txt");
        if std::fs::metadata(&saved).map(|m| m.len() > 0).unwrap_or(false) {
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let copy = cache_dir().join(format!("yt-login-{}-{n}.txt", std::process::id()));
            if std::fs::copy(&saved, &copy).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(0o600));
                }
                return Some(Login { args: vec!["--cookies".into(), copy.to_string_lossy().into_owned()], temp: Some(copy) });
            }
        }
    }
    let browser = BROWSER.lock().unwrap().clone();
    if browser.is_empty() {
        None
    } else {
        Some(Login { args: vec!["--cookies-from-browser".into(), browser], temp: None })
    }
}

/// The order to try things in: the plain request first (fastest, and enough for most songs, signed in
/// or not), then the browser's sign-in with the runtime (for age-restricted or bot-checked songs),
/// then plain with the runtime.
fn attempt_plan() -> Vec<(bool, bool)> {
    let signed_in = !BROWSER.lock().unwrap().is_empty() || crate::providers::google_connected();
    let mut plan = if signed_in { vec![(false, false), (true, true), (false, true)] } else { vec![(false, false), (false, true)] };
    // The way that worked last time goes first (for ten minutes), so a request isn't slowed by tries
    // that YouTube has just been refusing.
    if let Some((step, at)) = *LAST_OK.lock().unwrap() {
        if at.elapsed() < std::time::Duration::from_secs(600) {
            if let Some(i) = plan.iter().position(|p| *p == step) {
                let s = plan.remove(i);
                plan.insert(0, s);
            }
        }
    }
    plan
}

static LAST_OK: Mutex<Option<((bool, bool), std::time::Instant)>> = Mutex::new(None);

fn note_ok(step: (bool, bool)) {
    *LAST_OK.lock().unwrap() = Some((step, std::time::Instant::now()));
}

/// Try the fastest way that is likely to work first.
/// - Without an account: plain request, no JavaScript runtime (about twice as fast, since the
///   runtime's challenge solving is skipped); only if that fails, again with the runtime.
/// - With the browser's sign-in: sign-in plus runtime (YouTube hides the audio formats otherwise),
///   then the plain ways as a fallback.
fn run_ytdlp(bin: &Path, url: &str, quality: Quality, out_template: &str) -> Result<String, String> {
    let plan = attempt_plan();
    let mut first_err: Option<String> = None;
    let mut last_err = String::from("unknown error");
    for (i, (cookies, js)) in plan.iter().enumerate() {
        // The runtime step is pointless when none is installed.
        if *js && js_runtimes().is_empty() && i > 0 {
            continue;
        }
        let _ = i;
        match run_ytdlp_once(bin, url, quality, out_template, *cookies, *js) {
            Ok(p) => {
                note_ok((*cookies, *js));
                return Ok(p);
            }
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(e.clone());
                }
                last_err = e;
            }
        }
    }
    // Keep the sign-in advice when that is what the first attempt asked for.
    match first_err {
        Some(e) if e.contains("Sign in") || e.contains("cookies") => Err(e),
        _ => Err(last_err),
    }
}

fn run_ytdlp_once(bin: &Path, url: &str, quality: Quality, out_template: &str, with_cookies: bool, with_js: bool) -> Result<String, String> {
    let mut cmd = crate::sys::cmd(bin);
    if with_js {
        for rt in js_runtimes() {
            cmd.args(["--js-runtimes", rt]);
        }
    }
    let _login = if with_cookies { login() } else { None };
    if let Some(l) = &_login {
        cmd.args(&l.args);
    }
    let out = cmd
        .args(["-q", "--no-warnings", "--no-playlist", "--no-mtime"])
        .args(["-f", quality.ytdlp_format()])
        .args(["-o", out_template, "--print", "after_move:filepath", &url])
        .output()
        .map_err(|e| crate::i18n::trf("Couldn't start the Musica streaming engine ({})", &[&e]))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let path = stdout.lines().last().unwrap_or("").trim().to_string();
    if out.status.success() && !path.is_empty() && Path::new(&path).exists() {
        return Ok(path);
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let msg = err.lines().filter(|l| l.contains("ERROR")).last().unwrap_or("unknown error").replace("ERROR: ", "");
    if msg.contains("Sign in to confirm") || msg.contains("age") && msg.contains("Sign in") || msg.contains("cookies") {
        return Err(crate::i18n::trf("{} — open Settings › YouTube Music account and pick the browser where you're signed in to YouTube", &[&msg]));
    }
    Err(msg)
}


/// Resolve only the selected provider. Keep expiring media URLs out of library.json.
pub fn live_source(page: &str, quality: Quality, rate: u32, start: u64, refresh: bool) -> Result<Box<dyn crate::audio::decode::PcmSource>, String> {
    let soundcloud = crate::providers::is_soundcloud(page);
    if !soundcloud && !page.starts_with("https://music.youtube.com/watch?v=") {
        return Err("Invalid provider".into());
    }
    if let Some((url, duration)) = crate::resolver::endpoint(page, quality.ytdlp_format(), refresh) {
        if let Ok(source) = open_endpoint(&url, soundcloud, rate, start, duration) {
            return Ok(source);
        }
        if refresh { return Err("Could not resume the stream".into()); }
    }
    // Keep the standalone, full-format resolver for unavailable runtimes and incompatible streams.
    let bin = ensure()?;
    let mut cmd = crate::sys::cmd(bin);
    cmd.args(["--ignore-config","--no-playlist","--socket-timeout","12","--retries","1","--extractor-retries","1","--no-warnings"]);
    if !soundcloud {
        for rt in js_runtimes() { cmd.args(["--js-runtimes",rt]); }
    }
    let out = cmd.args(["-f", quality.ytdlp_format(), "--print", "%(url)s\t%(duration)s", "--", page])
        .output().map_err(|e| e.to_string())?;
    if !out.status.success() { return Err("No media URL".into()); }
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|s| s.starts_with("https://")).ok_or("Missing HTTPS stream")?;
    let (url, seconds) = line.split_once('\t').unwrap_or((line, ""));
    let duration = (seconds.parse::<f64>().unwrap_or_default() * 1000.).round() as u64;
    open_endpoint(url, soundcloud, rate, start, duration)
}

fn open_endpoint(url: &str, soundcloud: bool, rate: u32, start: u64, duration: u64) -> Result<Box<dyn crate::audio::decode::PcmSource>, String> {
    if !url.starts_with("https://") { return Err("Invalid transport".into()); }
    let host = url[8..].split('/').next().unwrap_or_default();
    let valid = if soundcloud {
        host.ends_with(".soundcloud.cloud") || host.ends_with(".sndcdn.com") || host.ends_with(".soundcloud.com")
    } else { host.ends_with(".googlevideo.com") };
    if !valid { return Err("Unsupported media server".into()); }
    crate::audio::decode::open_stream(url,rate,start,duration)
}

/// Ask yt-dlp only for the direct audio address (no download), using the same attempt order.
/// Returns (address, file extension).
fn resolve_direct(bin: &Path, page_url: &str, quality: Quality) -> Result<(String, String), String> {
    resolve_direct_fmt(bin, page_url, quality.ytdlp_format())
}

/// One try at finding the direct address, a given way (with / without the sign-in and the JS runtime).
fn attempt_direct(bin: &Path, page_url: &str, format: &str, cookies: bool, js: bool) -> Result<(String, String), String> {
    let mut cmd = crate::sys::cmd(bin);
    if js {
        for rt in js_runtimes() {
            cmd.args(["--js-runtimes", rt]);
        }
    }
    let _login = if cookies { login() } else { None };
    if let Some(l) = &_login {
        cmd.args(&l.args);
    }
    let out = cmd
        .args(["-q", "--no-warnings", "--no-playlist", "-f", format])
        .args(["--print", "%(url)s\t%(ext)s", page_url])
        .output()
        .map_err(|e| crate::i18n::trf("Couldn't start the Musica streaming engine ({})", &[&e]))?;
    if out.status.success() {
        let text = String::from_utf8_lossy(&out.stdout);
        if let Some(line) = text.lines().rev().find(|l| l.starts_with("http")) {
            let mut it = line.splitn(2, '\t');
            let url = it.next().unwrap_or("").to_string();
            let ext = it.next().unwrap_or("m4a").trim().to_string();
            if !url.is_empty() {
                note_ok((cookies, js));
                return Ok((url, if ext.is_empty() { "m4a".into() } else { ext }));
            }
        }
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(err.lines().filter(|l| l.contains("ERROR")).last().unwrap_or("unknown error").replace("ERROR: ", ""))
}

/// Find the direct address. The two most likely ways are tried at the same time and the first answer
/// wins, so a way that YouTube is refusing right now doesn't hold up the one that works; any further
/// ways are tried one after another only if both fail.
fn resolve_direct_fmt(bin: &Path, page_url: &str, format: &str) -> Result<(String, String), String> {
    resolve_with(bin, page_url, format, attempt_direct)
}

/// Run one kind of lookup the quickest way that works: the two likeliest ways side by side, then the rest.
fn resolve_with<T: Send + 'static>(bin: &Path, page_url: &str, format: &str, attempt: fn(&Path, &str, &str, bool, bool) -> Result<T, String>) -> Result<T, String> {
    let plan: Vec<(bool, bool)> = attempt_plan().into_iter().filter(|(_, js)| !*js || !js_runtimes().is_empty()).collect();
    let mut last = String::from("unknown error");
    let racing = plan.len().min(2);
    if racing >= 2 {
        let (tx, rx) = std::sync::mpsc::channel();
        for &(cookies, js) in &plan[..racing] {
            let (tx, bin, url, fmt) = (tx.clone(), bin.to_path_buf(), page_url.to_string(), format.to_string());
            std::thread::spawn(move || {
                let _ = tx.send(attempt(&bin, &url, &fmt, cookies, js));
            });
        }
        drop(tx);
        for _ in 0..racing {
            match rx.recv() {
                Ok(Ok(r)) => return Ok(r),
                Ok(Err(e)) => last = e,
                Err(_) => break,
            }
        }
    }
    for &(cookies, js) in plan.iter().skip(if racing >= 2 { racing } else { 0 }) {
        match attempt(bin, page_url, format, cookies, js) {
            Ok(r) => return Ok(r),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Recent download speed in kilobits per second (0 = not measured yet). Used to pick a video quality
/// the connection can keep up with.
static MEASURED_KBPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn measured_kbps() -> u64 {
    MEASURED_KBPS.load(std::sync::atomic::Ordering::Relaxed)
}

fn record_speed(bytes: usize, started: std::time::Instant) {
    let ms = started.elapsed().as_millis().max(1) as u64;
    // Small files are dominated by the first round trip; only trust bigger ones.
    if bytes < 1_500_000 {
        return;
    }
    let kbps = bytes as u64 * 8 / ms;
    let old = MEASURED_KBPS.load(std::sync::atomic::Ordering::Relaxed);
    let new = if old == 0 { kbps } else { (old * 2 + kbps) / 3 };
    MEASURED_KBPS.store(new, std::sync::atomic::Ordering::Relaxed);
}

/// Time a 2 MB piece of a direct address to learn how fast the connection is right now.
pub fn probe_speed(url: &str) {
    let started = std::time::Instant::now();
    let Ok(resp) = ureq::get(url).set("Range", "bytes=0-2097151").timeout(std::time::Duration::from_secs(15)).call() else { return };
    let mut buf = Vec::new();
    if std::io::Read::read_to_end(&mut resp.into_reader(), &mut buf).is_ok() {
        record_speed(buf.len(), started);
    }
}

const AUDIO_CHUNK: usize = 1024 * 1024;

fn read_piece(range: &str, mut reader: impl std::io::Read, start: usize, end: usize) -> Result<(Vec<u8>, usize), String> {
    let invalid = "unexpected audio range";
    let (bounds, size) = range.trim().split_once('/').ok_or(invalid)?;
    let total = size.parse::<usize>().map_err(|_| invalid)?;
    if total == 0 || total > 200 * 1024 * 1024 || start >= total || start > end || end - start >= AUDIO_CHUNK {
        return Err(invalid.into());
    }
    let last = end.min(total - 1);
    if bounds != format!("bytes {start}-{last}") {
        return Err(invalid.into());
    }
    let mut bytes = vec![0; last - start + 1];
    reader.read_exact(&mut bytes).map_err(|_| "a piece of the song came back short")?;
    Ok((bytes, total))
}

/// Keep just one piece per worker. Only publish the temporary file once
/// every range (including the first) has been received and verified.
fn download_parallel(url: &str, file: &mut std::fs::File) -> Result<(), String> {
    let started = std::time::Instant::now();
    let total = write_pieces(file, |a, b| {
        let resp = ureq::get(url)
            .set("Range", &format!("bytes={a}-{b}"))
            .timeout(std::time::Duration::from_secs(30))
            .call()
            .map_err(|e| e.to_string())?;
        let header = resp.header("Content-Range").ok_or("missing audio range")?.to_owned();
        read_piece(&header, resp.into_reader(), a, b)
    })?;
    record_speed(total, started);
    Ok(())
}

fn write_pieces(
    file: &mut std::fs::File,
    get_range: impl Fn(usize, usize) -> Result<(Vec<u8>, usize), String> + Sync,
) -> Result<usize, String> {
    use std::io::{Seek, SeekFrom, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let (first, total) = get_range(0, AUDIO_CHUNK - 1)?;
    file.write_all(&first).map_err(|e| e.to_string())?;
    drop(first);
    let output = Mutex::new(file);
    let next = AtomicUsize::new(AUDIO_CHUNK);
    let failed = Mutex::new(None);
    std::thread::scope(|sc| {
        for _ in 0..6.min((total - 1) / AUDIO_CHUNK) {
            sc.spawn(|| loop {
                let a = next.fetch_add(AUDIO_CHUNK, Ordering::Relaxed);
                if a >= total || failed.lock().unwrap().is_some() { break; }
                let b = (a + AUDIO_CHUNK).min(total) - 1;
                let result = get_range(a, b).or_else(|_| get_range(a, b)).and_then(|(bytes, size)| {
                    if size != total { return Err("audio size changed".into()); }
                    let mut out = output.lock().unwrap();
                    out.seek(SeekFrom::Start(a as u64))
                        .and_then(|_| out.write_all(&bytes)).map_err(|e| e.to_string())
                });
                if let Err(err) = result {
                    *failed.lock().unwrap() = Some(err);
                    break;
                }
            });
        }
    });
    if let Some(err) = failed.into_inner().unwrap() { return Err(err); }
    Ok(total)
}

#[test]
fn cache_rejects_truncated_or_misplaced_ranges_even_on_the_first_request() {
    let data = &b"test"[..];
    assert_eq!(read_piece("bytes 0-3/4", data, 0, 99).unwrap(), (data.to_vec(), 4));
    assert_eq!(read_piece("bytes 4-7/8", data, 4, 7).unwrap().1, 8);
    assert!(read_piece("bytes 0-3/8", &data[..3], 0, 3).is_err());
    assert!(read_piece("bytes 0-2/8", data, 0, 3).is_err());
    assert!(read_piece("bytes 0-3/8", data, 4, 7).is_err());
    assert!(read_piece("bytes 0-3/0", data, 0, 7).is_err());
}

#[test]
fn cache_writes_in_offset_order_and_retries_only_the_failed_piece() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let total = 2 * AUDIO_CHUNK + 173;
    let tries = AtomicUsize::new(0);
    let tmp = tempfile::NamedTempFile::new().unwrap();
    let mut file = tmp.reopen().unwrap();
    let written = write_pieces(&mut file, |start, end| {
        if start == AUDIO_CHUNK && tries.fetch_add(1, Ordering::Relaxed) == 0 {
            return Err("interrupted".into());
        }
        Ok((vec![(start / AUDIO_CHUNK) as u8; end - start + 1], total))
    });
    assert_eq!(written, Ok(total));
    assert_eq!(tries.load(Ordering::Relaxed), 2);
    let data = std::fs::read(tmp.path()).unwrap();
    assert_eq!(data.len(), total);
    assert!(data.iter().enumerate().all(|(i, byte)| *byte == (i / AUDIO_CHUNK) as u8));
}

/// The picture qualities offered, best first.
pub const VIDEO_HEIGHTS: [u32; 5] = [1080, 720, 480, 360, 240];

/// Every address a lookup printed, in order.
fn attempt_lines(bin: &Path, page_url: &str, format: &str, cookies: bool, js: bool) -> Result<Vec<String>, String> {
    let mut cmd = crate::sys::cmd(bin);
    if js {
        for rt in js_runtimes() {
            cmd.args(["--js-runtimes", rt]);
        }
    }
    let _login = if cookies { login() } else { None };
    if let Some(l) = &_login {
        cmd.args(&l.args);
    }
    let out = cmd
        .args(["-q", "--no-warnings", "--no-playlist", "-f", format])
        .args(["--print", "%(url)s", page_url])
        .output()
        .map_err(|e| crate::i18n::trf("Couldn't start the Musica streaming engine ({})", &[&e]))?;
    let lines: Vec<String> = String::from_utf8_lossy(&out.stdout).lines().filter(|l| l.starts_with("http")).map(String::from).collect();
    if out.status.success() && !lines.is_empty() {
        note_ok((cookies, js));
        return Ok(lines);
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(err.lines().filter(|l| l.contains("ERROR")).last().unwrap_or("unknown error").replace("ERROR: ", ""))
}

/// The picture addresses of a video for every quality, from ONE lookup (it costs the same as asking
/// for one), so changing quality later needs no lookup at all.
pub fn video_urls(video_id: &str) -> Result<Vec<(u32, String)>, String> {
    let bin = ensure()?;
    let fmt = VIDEO_HEIGHTS.iter().map(|h| format!("bestvideo[height<={h}][vcodec^=avc1]/bestvideo[height<={h}]/worstvideo[height<=1080]")).collect::<Vec<_>>().join(",");
    let lines = resolve_with(&bin, &format!("https://music.youtube.com/watch?v={video_id}"), &fmt, attempt_lines)?;
    if lines.len() != VIDEO_HEIGHTS.len() {
        return Err("unexpected answer for the picture addresses".into());
    }
    Ok(VIDEO_HEIGHTS.iter().copied().zip(lines).collect())
}

/// A direct address of a video-only stream (no sound) at most `height` pixels tall, for the music video.
pub fn video_url(video_id: &str, height: u32) -> Result<String, String> {
    let bin = ensure()?;
    // Never above 1080p, whatever was asked for.
    let height = height.clamp(144, 1080);
    let fmt = format!("bestvideo[height<={height}][vcodec^=avc1]/bestvideo[height<={height}]/worstvideo[height<=1080]");
    resolve_direct_fmt(&bin, &format!("https://music.youtube.com/watch?v={video_id}"), &fmt).map(|(u, _)| u)
}

/// The quick way to get a YouTube song: find the audio address, then download it in parallel pieces.
fn fetch_fast(video_id: &str, quality: Quality) -> Result<PathBuf, String> {
    let bin = ensure()?;
    let (url, ext) = resolve_direct(&bin, &format!("https://music.youtube.com/watch?v={video_id}"), quality)?;
    let dir = audio_cache();
    let dest = dir.join(format!("{video_id}.{ext}"));
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    download_parallel(&url, tmp.as_file_mut())?;
    if !crate::audio::decode::is_playable(&tmp.path().to_string_lossy()) {
        return Err("the downloaded audio is damaged".into());
    }
    tmp.persist(&dest).map_err(|e| e.to_string())?;
    prune_cache();
    Ok(dest)
}

/// The cached file, or the quick fetch only (no slow fallback).
pub fn fetch_quick(video_id: &str, quality: Quality) -> Result<PathBuf, String> {
    if let Some(p) = cached(video_id) {
        if crate::audio::decode::is_playable(&p.to_string_lossy()) {
            touch(&p);
            return Ok(p);
        }
        let _ = std::fs::remove_file(&p);
    }
    fetch_fast(video_id, quality)
}

/// The full download (with its own retries and a helper update), used when the quick way failed.
pub fn fetch_full(video_id: &str, quality: Quality) -> Result<PathBuf, String> {
    fetch_target(&format!("https://music.youtube.com/watch?v={video_id}"), quality)
}

/// Make sure a song's audio is on disk (fetching it if needed) and return the file.
pub fn fetch(video_id: &str, quality: Quality) -> Result<PathBuf, String> {
    if let Some(p) = cached(video_id) {
        if crate::audio::decode::is_playable(&p.to_string_lossy()) {
            touch(&p);
            return Ok(p);
        }
        // A broken or half-written file: fetch it again.
        let _ = std::fs::remove_file(&p);
    }
    // Quick way first; the full yt-dlp download (with its own retries and updates) is the fallback.
    match fetch_fast(video_id, quality) {
        Ok(p) => Ok(p),
        Err(e) => {
            eprintln!("[senthym] quick fetch of {video_id} failed ({e}); using the full download");
            fetch_target(&format!("https://music.youtube.com/watch?v={video_id}"), quality)
        }
    }
}

/// Audio of any link yt-dlp can play (e.g. a SoundCloud track).
pub fn fetch_url(url: &str, quality: Quality) -> Result<PathBuf, String> {
    fetch_target(url, quality)
}

fn fetch_target(target: &str, quality: Quality) -> Result<PathBuf, String> {
    let bin = ensure()?;
    let template = audio_cache().join("%(id)s.%(ext)s").to_string_lossy().into_owned();
    let result = run_ytdlp(&bin, target, quality, &template);
    let path = match result {
        Ok(p) => p,
        Err(e) => {
            // An old helper is the usual reason: update once and try again.
            if install_latest().is_ok() {
                run_ytdlp(&managed_path(), target, quality, &template).map_err(|e| crate::i18n::trf("Couldn't get this song: {}", &[&e]))?
            } else {
                return Err(crate::i18n::trf("Couldn't get this song: {}", &[&e]));
            }
        }
    };
    prune_cache();
    if !crate::audio::decode::is_playable(&path) {
        let _ = std::fs::remove_file(&path);
        return Err(crate::i18n::tr("the downloaded audio is damaged, please try again").into());
    }
    Ok(PathBuf::from(path))
}

fn touch(p: &Path) {
    if let Ok(f) = std::fs::File::options().append(true).open(p) {
        let _ = f.set_modified(std::time::SystemTime::now());
    }
}

/// Keep the cache under its size limit, removing the songs used longest ago.
fn prune_cache() {
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = cache_files(&audio_cache())
        .into_iter()
        .filter_map(|p| {
            let m = std::fs::metadata(&p).ok()?;
            Some((m.modified().ok()?, m.len(), p))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort_by_key(|f| f.0);
    for (_, len, p) in files {
        if total <= CACHE_LIMIT_BYTES {
            break;
        }
        if std::fs::remove_file(&p).is_ok() {
            total -= len;
        }
    }
}

pub fn cache_size() -> u64 {
    cache_files(&audio_cache()).iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum()
}

pub fn clear_cache() {
    for p in cache_files(&audio_cache()) {
        let _ = std::fs::remove_file(p);
    }
}

fn safe_name(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if "/\\:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect();
    cleaned.trim().chars().take(120).collect()
}

/// Save a song into the music folder with its title, artist and album written into the file.
pub fn save_download(track: &crate::model::Track, src: &Path, folder: &str) -> Result<String, String> {
    let dir = PathBuf::from(folder);
    std::fs::create_dir_all(&dir).map_err(|e| crate::i18n::trf("Can't create the music folder ({})", &[&e]))?;
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("m4a");
    let name = safe_name(&format!("{} - {}", track.artist, track.title));
    // Two recordings can share an artist and title. Never replace another file.
    let mut input = std::fs::File::open(src).map_err(|e| e.to_string())?;
    let mut suffix = 1;
    let dest = loop {
        let filename = if suffix == 1 { format!("{name}.{ext}") } else { format!("{name} ({suffix}).{ext}") };
        let dest = dir.join(filename);
        match std::fs::File::create_new(&dest) {
            Ok(mut output) => {
                let result = std::io::copy(&mut input, &mut output);
                drop(output);
                if !matches!(result, Ok(n) if n > 0) {
                    let _ = std::fs::remove_file(&dest);
                    return Err(result.err().map(|e|e.to_string()).unwrap_or_else(|| "Empty audio file".into()));
                }
                break dest;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => suffix += 1,
            Err(e) => return Err(e.to_string()),
        }
    };
    write_tags(&dest, track);
    Ok(dest.to_string_lossy().into_owned())
}

fn write_tags(path: &Path, t: &crate::model::Track) {
    use lofty::config::WriteOptions;
    use lofty::file::TaggedFileExt;
    use lofty::tag::{Accessor, Tag, TagExt};
    let Ok(mut file) = lofty::read_from_path(path) else { return };
    let tag_type = file.primary_tag_type();
    if file.primary_tag().is_none() {
        file.insert_tag(Tag::new(tag_type));
    }
    if let Some(tag) = file.primary_tag_mut() {
        tag.set_title(t.title.clone());
        tag.set_artist(t.artist.clone());
        if !t.album.is_empty() {
            tag.set_album(t.album.clone());
        }
        let _ = tag.save_to_path(path, WriteOptions::default());
    }
}

/// Windows only: make sure ffmpeg is available (it decodes the picture and some sound files). The program
/// is one .exe, so a copy is downloaded once into the app's folder; it is only kept when it matches the
/// checksum published next to it.
#[cfg(windows)]
pub fn ensure_ffmpeg() -> Result<(), String> {
    use std::io::{Cursor, Read};
    let dest = crate::store::data_dir().join("bin").join("ffmpeg.exe");
    if dest.exists() || crate::sys::cmd("ffmpeg").arg("-version").output().is_ok() {
        return Ok(());
    }
    let _ = std::fs::create_dir_all(dest.parent().unwrap());
    const BASE: &str = "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/";
    const FILE: &str = "ffmpeg-master-latest-win64-lgpl.zip";
    let sums = ureq::get(&format!("{BASE}checksums.sha256")).timeout(std::time::Duration::from_secs(30)).call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
    let expected = sums
        .lines()
        .find_map(|l| {
            let mut it = l.split_whitespace();
            match (it.next(), it.next()) {
                (Some(h), Some(n)) if n.trim_start_matches('*') == FILE => Some(h.to_lowercase()),
                _ => None,
            }
        })
        .ok_or("ffmpeg checksum not found")?;
    let resp = ureq::get(&format!("{BASE}{FILE}")).timeout(std::time::Duration::from_secs(900)).call().map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    Read::read_to_end(&mut Read::take(resp.into_reader(), 400 * 1024 * 1024), &mut bytes).map_err(|e| e.to_string())?;
    let got: String = {
        use sha2::Digest;
        sha2::Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect()
    };
    if got != expected {
        return Err("ffmpeg download doesn't match its checksum".into());
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        if f.name().ends_with("/bin/ffmpeg.exe") {
            let mut out = Vec::new();
            f.read_to_end(&mut out).map_err(|e| e.to_string())?;
            let tmp = dest.with_extension("part");
            std::fs::write(&tmp, out).map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
            return Ok(());
        }
    }
    Err(crate::i18n::tr("ffmpeg.exe not found in the download").into())
}

#[cfg(test)]
mod browser_tests {
    use super::browser_help;

    #[test]
    fn help_for_a_locked_browser_says_to_close_it() {
        let t = browser_help("chrome", "Could not copy Chrome cookie database. See https://github.com/yt-dlp/yt-dlp/issues/7271");
        assert!(t.contains("Close Google Chrome completely"), "{t}");
    }

    #[test]
    fn help_for_encrypted_cookies_points_to_firefox_on_windows_only() {
        let t = browser_help("edge", "Failed to decrypt with DPAPI");
        if cfg!(windows) {
            assert!(t.contains("Pick Firefox"), "{t}");
        } else {
            assert!(t.contains("couldn't decrypt"), "{t}");
        }
    }

    #[test]
    fn unknown_errors_keep_their_text() {
        assert!(browser_help("firefox", "something odd").contains("something odd"));
    }
}

#[cfg(test)]
mod cache_folder_tests {
    use super::*;

    fn fresh(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("senthym-cache-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn moves_songs_and_leaves_other_files() {
        let (old, new) = (fresh("old"), fresh("new"));
        for f in ["a.m4a", "b.webm", "c.m4a.part", "notes.txt"] {
            std::fs::write(old.join(f), f).unwrap();
        }
        assert_eq!(move_songs(&old, &new), 0);
        assert!(new.join("a.m4a").exists() && new.join("b.webm").exists());
        assert!(!old.join("a.m4a").exists());
        assert!(old.join("notes.txt").exists() && old.join("c.m4a.part").exists());
        assert_eq!(move_songs(&new, &new), 0);
        assert!(new.join("a.m4a").exists());
        copy_song(&new.join("a.m4a"), &old.join("a.m4a")).unwrap();
        assert!(old.join("a.m4a").exists() && !new.join("a.m4a").exists());
        let _ = (std::fs::remove_dir_all(old), std::fs::remove_dir_all(new));
    }

    #[test]
    fn own_folder_and_missing_disk() {
        let d = fresh("pick");
        assert_eq!(cache_inside(&d), d.join(CACHE_FOLDER_NAME));
        assert_eq!(cache_inside(&d.join(CACHE_FOLDER_NAME)), d.join(CACHE_FOLDER_NAME));
        assert!(usable(Some(d.join(CACHE_FOLDER_NAME))).is_some());
        assert!(usable(Some(d.join("gone").join(CACHE_FOLDER_NAME))).is_none());
        let _ = std::fs::remove_dir_all(d);
    }
}
