//! Everything the app remembers between runs, saved as JSON in ~/.local/share/senthym.
//! Mirrors the original's SharedPreferences stores (LikedSongs, ListeningHistory,
//! RecentItems, LocalLibrary, Downloads, AlternativeStreams, settings_prefs).

use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

pub const MAX_HISTORY: usize = 500; // ListeningHistoryPrefKt.MAX_ENTRIES
pub const MAX_RECENT_ITEMS: usize = 20; // RecentItemsPrefKt.MAX_ITEMS
pub const MAX_RECENT_SEARCHES: usize = 20;
pub const CROSSFADE_DEFAULT_MS: u32 = 6000;
pub const CROSSFADE_MAX_MS: u32 = 12000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Quality {
    Low,
    Normal,
    High,
    Lossless,
}

impl Quality {
    pub const ALL: [Quality; 4] = [Quality::Low, Quality::Normal, Quality::High, Quality::Lossless];
    pub fn label(&self) -> &'static str {
        match self {
            Quality::Low => crate::i18n::tr("Low"),
            Quality::Normal => crate::i18n::tr("Normal"),
            Quality::High => crate::i18n::tr("High"),
            Quality::Lossless => crate::i18n::tr("Lossless"),
        }
    }
    pub fn detail(&self) -> &'static str {
        match self {
            Quality::Low => crate::i18n::tr("Data saver — smallest size"),
            Quality::Normal => crate::i18n::tr("Balanced for the network"),
            Quality::High => crate::i18n::tr("Best compressed quality"),
            Quality::Lossless => crate::i18n::tr("FLAC when available, else High"),
        }
    }
    /// yt-dlp format choice for this quality (m4a first: it plays without extra tools).
    pub fn ytdlp_format(&self) -> &'static str {
        match self {
            Quality::Low => "worstaudio[ext=m4a]/worstaudio",
            Quality::Normal => "bestaudio[ext=m4a][abr<=140]/bestaudio[ext=m4a]/bestaudio",
            Quality::High | Quality::Lossless => "bestaudio[ext=m4a]/bestaudio",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub stream_quality: Quality,
    pub download_quality: Quality,
    /// Older saves had a separate on/off switch; read once, then dropped.
    #[serde(skip_serializing)]
    pub crossfade_enabled: Option<bool>,
    /// 0 = crossfade off (SettingsPrefKt.isCrossfadeEnabled: getCrossfadeMs > 0).
    pub crossfade_ms: u32,
    pub crossfade_dj: bool,
    pub dj_seconds: u32,
    pub dj_fade: u32,
    pub preload: bool,
    pub fast_start: bool,
    pub video_fallback: bool,
    pub library_grid: bool,
    pub lyric_translate_lang: String,
    /// The app's language code; empty = the computer's language.
    pub language: String,
    /// The theme's name; empty = Senthym's own look.
    pub theme: String,
    pub layout: crate::layout::Layout,
    pub autoplay_radio: bool,
    // Prior Mac/Linux releases always wrote check_updates=false and had no switch.
    // A new key defaults existing installations to on, then respects the user's choice.
    #[cfg_attr(any(target_os = "macos", target_os = "linux"), serde(rename = "check_updates_on_start"))]
    pub check_updates: bool,
    /// Browser whose YouTube sign-in the streaming helper may use ("" = none).
    pub youtube_browser: String,
    pub volume: f32,
    pub equalizer: crate::audio::equalizer::Settings,
    pub download_dir: String,
    /// Play a song's music video (picture) when it has one; false = audio only.
    pub prefer_video: bool,
    /// Music video quality: 0 = automatic (follows the connection and the view), or a fixed height (240..1080).
    pub video_quality: u32,
    /// Set once the quality was reset to Auto (older saves may hold a fixed height nobody chose on purpose).
    pub video_quality_auto_reset: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let music = dirs::audio_dir().unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(crate::i18n::tr("Music")));
        Settings {
            stream_quality: Quality::High,
            download_quality: Quality::High,
            crossfade_enabled: None,
            crossfade_ms: 0,
            crossfade_dj: false,
            dj_seconds: 60,
            dj_fade: 6,
            preload: false,
            fast_start: true,
            video_fallback: true,
            library_grid: false,
            lyric_translate_lang: String::new(),
            language: "es".into(),
            theme: "Musica".into(),
            layout: Default::default(),
            autoplay_radio: false,
            check_updates: true,
            youtube_browser: String::new(),
            volume: 0.8,
            equalizer: Default::default(),
            download_dir: music.join("Musica").to_string_lossy().into_owned(),
            prefer_video: false,
            video_quality: 0,
            video_quality_auto_reset: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub ts: i64,
    pub track: Track,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserPlaylist {
    pub id: String,
    pub name: String,
    pub tracks: Vec<Track>,
    pub created: i64,
    /// A picture chosen by the person (a copy kept in the app's folder); None = the first song's cover.
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(default)]
    pub description: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DownloadEntry {
    pub track: Track,
    pub path: String,
    pub ts: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum AltStream {
    YouTube(String),
    Local(String),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    pub settings: Settings,
    pub liked: Vec<Track>,
    pub saved_albums: Vec<Item>,
    pub saved_playlists: Vec<Item>,
    pub followed_artists: Vec<Item>,
    pub playlists: Vec<UserPlaylist>,
    pub history: Vec<HistoryEntry>,
    pub recent_items: Vec<Item>,
    pub recent_searches: Vec<String>,
    /// Things picked from search (artists, albums, playlists, songs, videos), newest first.
    pub recent_search_items: Vec<Item>,
    /// Artists the person chose not to hear ("id:<artist id>" and "name:<lowercase name>").
    pub blocked_artists: Vec<String>,
    /// Songs hidden inside one playlist (playlist id → song keys): they stay in the list, greyed, and are skipped.
    pub hidden_songs: HashMap<String, Vec<String>>,
    pub local_tracks: Vec<Track>,
    pub local_folders: Vec<String>,
    pub downloads: Vec<DownloadEntry>,
    pub alt_streams: HashMap<String, AltStream>,
    /// Spotify library (refreshed after signing in).
    pub sp_user: Option<crate::spotify::User>,
    pub sp_liked: Vec<Track>,
    pub sp_playlists: Vec<Item>,
    pub sp_albums: Vec<Item>,
    pub sp_artists: Vec<Item>,
    pub sp_top: Vec<Track>,
    pub sp_recent: Vec<Track>,
    /// Spotify track id → YouTube Music video id.
    pub sp_matches: HashMap<String, String>,
    /// The person chose to use the app without an account: hides sign-in prompts and entries.
    pub welcome_dismissed: bool,
    /// YouTube Music library of the connected Google account (kept in the app).
    pub gl_liked: Vec<Track>,
    /// The songs liked on this computer have been sent to the YouTube Music account (done once per sign-in).
    pub likes_uploaded: bool,
    /// Likes (video id, liked or not) the account has not received yet. Kept until it has them.
    pub pending_likes: Vec<(String, bool)>,
    pub gl_playlists: Vec<Item>,
    pub gl_albums: Vec<Item>,
    pub gl_artists: Vec<Item>,
    pub last_queue: Vec<Track>,
    pub last_index: usize,
    pub last_position_ms: u64,
    /// The last few songs the person chose themselves, newest first: what autoplay follows.
    pub taste_anchors: Vec<Track>,
}

/// `SENTHYM_HOME` keeps everything in one folder instead (used for testing).
fn override_dir(sub: &str) -> Option<PathBuf> {
    std::env::var_os("MUSICA_HOME").or_else(|| std::env::var_os("SENTHYM_HOME")).map(|h| PathBuf::from(h).join(sub))
}

pub fn data_dir() -> PathBuf {
    let d = override_dir("data").unwrap_or_else(|| dirs::data_dir().unwrap_or_default().join("Musica"));
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn cache_dir() -> PathBuf {
    let d = override_dir("cache").unwrap_or_else(|| dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("Musica"));
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn download_exists(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() > 0)
}

impl Store {
    fn path() -> PathBuf {
        data_dir().join("library.json")
    }

    pub fn load() -> Store {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str::<Store>(&s).ok())
            .map(|mut st| {
                if st.settings.crossfade_enabled.take() == Some(false) {
                    st.settings.crossfade_ms = 0;
                }
                st.settings.crossfade_ms = st.settings.crossfade_ms.min(CROSSFADE_MAX_MS);
                for db in &mut st.settings.equalizer.db {
                    *db = db.clamp(-crate::audio::equalizer::LIMIT, crate::audio::equalizer::LIMIT);
                }
                st.settings.dj_seconds = st.settings.dj_seconds.clamp(10, 600);
                st.settings.dj_fade = st.settings.dj_fade.clamp(1, 12.min(st.settings.dj_seconds / 2));
                if !st.settings.video_quality_auto_reset {
                    st.settings.video_quality = 0;
                    st.settings.video_quality_auto_reset = true;
                }
                if let Ok(bytes) = std::fs::read(data_dir().join("position.json")) {
                    if let Ok((key, ms)) = serde_json::from_slice::<(String,u64)>(&bytes) {
                        if st.last_queue.get(st.last_index).is_some_and(|t| t.key() == key) {
                            st.last_position_ms = ms;
                        }
                    }
                }
                st
            })
            .unwrap_or_default()
    }

    /// A seek or progress tick should never serialize the entire music collection.
    pub fn save_position(&self) {
        let Some(t) = self.last_queue.get(self.last_index) else { return };
        let path = data_dir().join("position.json");
        let tmp = path.with_extension("tmp");
        if let Ok(data) = serde_json::to_vec(&(t.key(), self.last_position_ms)) {
            if std::fs::write(&tmp, data).is_ok() {
                let _ = std::fs::rename(tmp, path);
            }
        }
    }

    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string(self) {
            let tmp = Self::path().with_extension("json.tmp");
            let path = Self::path();
            let written = std::fs::write(&tmp, &s).is_ok() && std::fs::rename(&tmp, &path).is_ok();
            if !written {
                // On Windows the swap can fail while a virus scanner or the search indexer has the file
                // open; write over the file directly rather than lose the change (a new playlist, a like).
                let _ = std::fs::remove_file(&tmp);
                for attempt in 0..5 {
                    match std::fs::write(&path, &s) {
                        Ok(()) => break,
                        Err(e) if attempt == 4 => eprintln!("[senthym] couldn't save the library: {e}"),
                        Err(_) => std::thread::sleep(std::time::Duration::from_millis(60)),
                    }
                }
            }
        }
    }

    pub fn is_liked(&self, t: &Track) -> bool {
        let k = t.key();
        self.liked.iter().any(|x| x.key() == k) || self.gl_liked.iter().any(|x| x.key() == k)
    }

    /// Every liked song: the ones liked here, then the ones liked on the YouTube Music account (on any
    /// computer) that aren't already in the list.
    pub fn liked_all(&self) -> Vec<Track> {
        let mut seen: std::collections::HashSet<String> = self.liked.iter().map(|t| t.key()).collect();
        let mut v = self.liked.clone();
        for t in &self.gl_liked {
            if seen.insert(t.key()) {
                v.push(t.clone());
            }
        }
        v
    }

    /// Toggle a like; returns true when the song is now liked.
    pub fn toggle_like(&mut self, t: &Track) -> bool {
        let k = t.key();
        if self.is_liked(t) {
            self.liked.retain(|x| x.key() != k);
            self.gl_liked.retain(|x| x.key() != k);
            false
        } else {
            self.liked.insert(0, t.clone());
            true
        }
    }

    /// Remember a like or un-like to send to the account; the latest choice for a song wins.
    pub fn queue_like(&mut self, video_id: &str, like: bool) {
        self.pending_likes.retain(|(id, _)| id != video_id);
        self.pending_likes.push((video_id.to_string(), like));
    }

    /// What is still waiting to be sent for this song, if anything.
    pub fn pending_like(&self, video_id: &str) -> Option<bool> {
        self.pending_likes.iter().find(|(id, _)| id == video_id).map(|(_, like)| *like)
    }

    /// History: newest first, a repeat of the newest song isn't logged twice, 500 at most.
    pub fn add_history(&mut self, t: &Track) {
        if t.title.trim().is_empty() {
            return;
        }
        if self.history.first().map(|h| h.track.key() == t.key()).unwrap_or(false) {
            return;
        }
        self.history.insert(0, HistoryEntry { ts: chrono::Local::now().timestamp_millis(), track: t.clone() });
        self.history.truncate(MAX_HISTORY);
    }

    pub fn add_recent_item(&mut self, it: &Item) {
        self.recent_items.retain(|x| x.id != it.id);
        self.recent_items.insert(0, it.clone());
        self.recent_items.truncate(MAX_RECENT_ITEMS);
    }

    pub fn is_blocked(&self, t: &Track) -> bool {
        if self.blocked_artists.is_empty() {
            return false;
        }
        if let Some(id) = &t.artist_id {
            if self.blocked_artists.contains(&format!("id:{id}")) {
                return true;
            }
        }
        t.artist.split(',').any(|n| self.blocked_artists.contains(&format!("name:{}", n.trim().to_lowercase())))
    }

    pub fn artist_blocked(&self, id: &str, name: &str) -> bool {
        self.blocked_artists.contains(&format!("id:{id}")) || self.blocked_artists.contains(&format!("name:{}", name.trim().to_lowercase()))
    }

    pub fn add_search_item(&mut self, it: &Item) {
        if it.id == "liked" || it.id == "local" || it.title.trim().is_empty() {
            return;
        }
        self.recent_search_items.retain(|x| x.id != it.id);
        self.recent_search_items.insert(0, it.clone());
        self.recent_search_items.truncate(50);
    }

    /// Add an older entry at the end of the list (keeps the order of what was searched before).
    pub fn push_search_item_back(&mut self, it: &Item) {
        if it.title.trim().is_empty() || self.recent_search_items.iter().any(|x| x.id == it.id) {
            return;
        }
        self.recent_search_items.push(it.clone());
        self.recent_search_items.truncate(50);
    }

    pub fn add_recent_search(&mut self, q: &str) {
        let q = q.trim();
        if q.is_empty() {
            return;
        }
        self.recent_searches.retain(|x| !x.eq_ignore_ascii_case(q));
        self.recent_searches.insert(0, q.to_string());
        self.recent_searches.truncate(MAX_RECENT_SEARCHES);
    }

    pub fn download_for(&self, t: &Track) -> Option<&DownloadEntry> {
        self.downloads.iter().find(|d| d.track.source == t.source && download_exists(&d.path))
    }

    pub fn is_hidden(&self, pid: &str, key: &str) -> bool {
        self.hidden_songs.get(pid).map(|v| v.iter().any(|k| k == key)).unwrap_or(false)
    }

    /// Hide or show a song inside one playlist.
    pub fn set_hidden(&mut self, pid: &str, key: &str, hide: bool) {
        let list = self.hidden_songs.entry(pid.to_string()).or_default();
        list.retain(|k| k != key);
        if hide {
            list.push(key.to_string());
        }
        if list.is_empty() {
            self.hidden_songs.remove(pid);
        }
    }

    pub fn is_saved(&self, kind: &ItemKind, id: &str) -> bool {
        match kind {
            ItemKind::Album => self.saved_albums.iter().any(|x| x.id == id),
            ItemKind::Artist => self.followed_artists.iter().any(|x| x.id == id),
            ItemKind::Playlist => self.saved_playlists.iter().any(|x| x.id == id),
            _ => false,
        }
    }

    /// Save or remove an album / artist / playlist from the library; true when now saved.
    pub fn toggle_saved(&mut self, it: &Item) -> bool {
        let list = match it.kind {
            ItemKind::Album => &mut self.saved_albums,
            ItemKind::Artist => &mut self.followed_artists,
            ItemKind::Playlist => &mut self.saved_playlists,
            _ => return false,
        };
        if let Some(p) = list.iter().position(|x| x.id == it.id) {
            list.remove(p);
            false
        } else {
            list.insert(0, it.clone());
            true
        }
    }

    pub fn new_playlist(&mut self, name: &str) -> String {
        let id = format!("local-{}", chrono::Local::now().timestamp_millis());
        let name = if name.trim().is_empty() { crate::i18n::trf("My Playlist #{}", &[&(self.playlists.len() + 1)]) } else { name.trim().to_string() };
        self.playlists.insert(0, UserPlaylist { id: id.clone(), name, tracks: vec![], created: chrono::Local::now().timestamp_millis(), cover: None, description: String::new() });
        id
    }

    /// Add to a user playlist; false when it was already there.
    pub fn add_to_playlist(&mut self, pid: &str, t: &Track) -> bool {
        if let Some(p) = self.playlists.iter_mut().find(|p| p.id == pid) {
            if p.tracks.iter().any(|x| x.key() == t.key()) {
                return false;
            }
            p.tracks.push(t.clone());
            return true;
        }
        false
    }
}

impl Settings {
    pub fn crossfade_on(&self) -> bool {
        self.crossfade_ms > 0
    }
}

#[cfg(test)]
mod like_queue_tests {
    use super::Store;

    #[test]
    fn latest_choice_wins_and_it_survives_a_save() {
        let mut s = Store::default();
        s.queue_like("a", true);
        s.queue_like("b", true);
        s.queue_like("a", false);
        assert_eq!(s.pending_likes.len(), 2);
        let back: Store = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.pending_like("a"), Some(false));
        assert_eq!(back.pending_like("b"), Some(true));
        assert_eq!(back.pending_like("c"), None);
    }
}
