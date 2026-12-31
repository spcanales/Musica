//! One ordered queue. Only its front item is being written to disk.
use super::*;
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Local,
    OnlineOnly,
    Missing,
    Queued,
    Downloading,
    Saved,
    Failed,
}

impl State {
    pub fn can_start(self) -> bool {
        matches!(self, Self::Missing | Self::Failed)
    }
}

#[derive(Default)]
pub struct Downloads {
    pending: VecDeque<Track>,
    queued: HashSet<Source>,
    errors: HashMap<Source, String>,
    saved: HashSet<Source>,
    revision: u64,
    scanning: bool,
    last_scan: Option<Instant>,
}

#[derive(Default)]
pub struct Progress {
    pub total: usize,
    pub saved: usize,
    pub pending: usize,
    pub failed: usize,
}

impl Progress {
    pub fn can_start(&self) -> bool {
        self.saved + self.pending < self.total
    }
}

impl Downloads {
    pub fn pending(&self) -> &VecDeque<Track> {
        &self.pending
    }
    pub fn count(&self) -> usize {
        self.saved.len()
    }
    pub fn error(&self, t: &Track) -> Option<&str> {
        self.errors.get(&t.source).map(String::as_str)
    }

    pub fn state(&self, t: &Track) -> State {
        let key = &t.source;
        if matches!(key, Source::Local(_)) {
            return State::Local;
        }
        if self
            .pending
            .front()
            .is_some_and(|first| first.source == *key)
        {
            return State::Downloading;
        }
        if self.queued.contains(key) {
            return State::Queued;
        }
        if self.saved.contains(key) {
            return State::Saved;
        }
        if self.errors.contains_key(key) {
            return State::Failed;
        }
        match key {
            Source::YouTube(_) | Source::Spotify(_) | Source::Deezer(_) | Source::Subsonic(_) => {
                State::Missing
            }
            Source::Url(url) if crate::providers::is_soundcloud(url) => State::Missing,
            _ => State::OnlineOnly,
        }
    }

    pub fn progress(&self, tracks: &[Track]) -> Progress {
        let mut p = Progress::default();
        for track in tracks {
            match self.state(track) {
                State::Local | State::OnlineOnly => continue,
                State::Saved => p.saved += 1,
                State::Downloading | State::Queued => p.pending += 1,
                State::Failed => p.failed += 1,
                State::Missing => {}
            }
            p.total += 1;
        }
        p
    }

    fn enqueue(&mut self, track: Track) -> bool {
        if !self.state(&track).can_start() {
            return false;
        }
        self.errors.remove(&track.source);
        self.queued.insert(track.source.clone());
        self.pending.push_back(track);
        true
    }

    fn finish(&mut self, t: &Track, result: &Result<String, String>) {
        self.pending.pop_front();
        self.queued.remove(&t.source);
        match result {
            Ok(_) => {
                self.saved.insert(t.source.clone());
                self.revision += 1;
            }
            Err(message) => {
                self.errors.insert(t.source.clone(), message.clone());
            }
        }
    }

    pub(super) fn cancel_waiting(&mut self) {
        for t in self.pending.drain(1.min(self.pending.len())..) {
            self.queued.remove(&t.source);
        }
    }

    pub(super) fn removed(&mut self, t: &Track) {
        self.saved.remove(&t.source);
        self.revision += 1;
    }

    pub(super) fn accept_scan(&mut self, revision: u64, files: HashSet<Source>) {
        self.scanning = false;
        // A completion or removal during the scan wins over the stale snapshot.
        if revision == self.revision {
            self.saved = files;
            self.last_scan = Some(Instant::now());
        } else {
            self.last_scan = None;
        }
    }
}

impl App {
    // Check saved files in the background, not once per row on every repaint.
    pub(super) fn refresh_downloads(&mut self) {
        let d = &mut self.downloads;
        if self.store.downloads.is_empty()
            || d.scanning
            || d.last_scan
                .is_some_and(|last| last.elapsed() < Duration::from_secs(5))
        {
            return;
        }
        d.scanning = true;
        let revision = d.revision;
        let files: Vec<_> = self
            .store
            .downloads
            .iter()
            .map(|e| (e.track.source.clone(), e.path.clone()))
            .collect();
        self.spawn(move || {
            let saved = files
                .into_iter()
                .filter_map(|(id, path)| crate::store::download_exists(&path).then_some(id))
                .collect();
            Msg::DownloadFiles(revision, saved)
        });
    }

    pub(super) fn queue_downloads(&mut self, tracks: impl IntoIterator<Item = Track>) -> usize {
        let idle = self.downloads.pending.is_empty();
        let mut added = 0;
        for t in tracks {
            // A click can arrive before the first check of a restored library.
            if self.downloads.last_scan.is_none() && self.store.download_for(&t).is_some() {
                continue;
            }
            if self.downloads.enqueue(t) {
                added += 1;
            }
        }
        if idle && added > 0 {
            self.next_download();
        }
        added
    }

    pub(super) fn complete_download(&mut self, track: Track, result: Result<String, String>) {
        if !self
            .downloads
            .pending
            .front()
            .is_some_and(|t| t.source == track.source)
        {
            return;
        }
        self.downloads.finish(&track, &result);
        match result {
            Ok(path) => {
                self.store
                    .downloads
                    .retain(|d| d.track.source != track.source);
                self.store.downloads.insert(
                    0,
                    DownloadEntry {
                        track: track.clone(),
                        path,
                        ts: chrono::Local::now().timestamp_millis(),
                    },
                );
                self.store.save();
                self.toast(crate::i18n::trf("Downloaded “{}”", &[&track.title]));
            }
            Err(e) => self.toast(crate::i18n::trf("Download failed: {}", &[&e])),
        }
        self.next_download();
    }

    fn next_download(&mut self) {
        let Some(t) = self.downloads.pending.front().cloned() else {
            return;
        };
        let quality = self.store.settings.download_quality;
        let folder = self.store.settings.download_dir.clone();
        let known = self.known_video_id(&t);
        let videos = self.store.settings.video_fallback;
        let tx = self.tx.clone();
        self.spawn(move || {
            let file = match &t.source {
                Source::Url(url) if crate::providers::is_soundcloud(url) => {
                    helper::fetch_url(url, quality)
                }
                Source::Subsonic(id) => crate::subsonic::fetch(id),
                Source::YouTube(_) | Source::Spotify(_) | Source::Deezer(_) => {
                    let id = match known {
                        Some(id) => Ok(ytm::audio_id_for(&t, &id)),
                        None => {
                            let r = crate::spotify::find_on_youtube(&t, videos);
                            if let Ok(vid) = &r {
                                let _ = tx.send(Msg::SpotifyMatch(t.key(), vid.clone()));
                            }
                            r
                        }
                    };
                    id.and_then(|id| helper::fetch(&id, quality))
                }
                _ => Err(crate::i18n::tr("Unavailable").into()),
            };
            let result = file.and_then(|path| helper::save_download(&t, &path, &folder));
            Msg::Downloaded(t, result)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(source: Source) -> Track {
        Track {
            source,
            title: "Día".into(),
            artist: "Norte".into(),
            album: String::new(),
            genre: None,
            thumb: None,
            artist_id: None,
            album_id: None,
            duration_ms: 120000,
        }
    }

    #[test]
    fn mixed_playlist_counts_only_eligible_tracks_and_deduplicates_work() {
        let mut d = Downloads::default();
        let songs = [
            track(Source::Local("audio.flac".into())),
            track(Source::Url("https://example.org/live".into())),
            track(Source::YouTube("one".into())),
            track(Source::Url("https://soundcloud.com/test/track".into())),
            track(Source::Subsonic("two".into())),
        ];
        assert_eq!(d.state(&songs[0]), State::Local);
        assert_eq!(d.state(&songs[1]), State::OnlineOnly);
        assert_eq!(d.state(&songs[2]), State::Missing);
        assert_eq!(songs.iter().filter(|t| d.enqueue((*t).clone())).count(), 3);
        assert!(!d.enqueue(songs[2].clone()));
        assert_eq!(d.state(&songs[2]), State::Downloading);
        assert_eq!(d.state(&songs[3]), State::Queued);
        d.finish(&songs[2], &Ok("one.flac".into()));
        assert!(!d.enqueue(songs[2].clone()));
        assert_eq!(d.state(&songs[3]), State::Downloading);
        let p = d.progress(&songs);
        assert_eq!((p.total, p.saved, p.pending, p.failed), (3, 1, 2, 0));
        assert!(!p.can_start());
        d.cancel_waiting();
        assert_eq!(d.state(&songs[3]), State::Downloading);
        assert_eq!(d.state(&songs[4]), State::Missing);
        d.finish(&songs[3], &Err("offline".into()));
        assert_eq!(d.error(&songs[3]), Some("offline"));
        assert_eq!(d.state(&songs[3]), State::Failed);
        assert_eq!(d.progress(&songs).failed, 1);
        assert!(d.enqueue(songs[3].clone()));
        assert!(d.error(&songs[3]).is_none());
        d.finish(&songs[3], &Ok("two.flac".into()));
        assert_eq!(d.progress(&songs).saved, 2);
        assert!(d.progress(&songs).can_start());
    }

    #[test]
    fn old_disk_checks_never_undo_completion_or_removal() {
        let mut d = Downloads::default();
        let t = track(Source::YouTube("song".into()));
        d.enqueue(t.clone());
        d.finish(&t, &Ok("audio.flac".into()));
        d.accept_scan(0, HashSet::new());
        assert_eq!(d.state(&t), State::Saved);
        d.removed(&t);
        d.accept_scan(1, HashSet::from([t.source.clone()]));
        assert_eq!(d.state(&t), State::Missing);
        d.accept_scan(2, HashSet::from([t.source.clone()]));
        assert_eq!(d.state(&t), State::Saved);
        d.accept_scan(2, HashSet::new());
        assert_eq!(d.state(&t), State::Missing);
    }

    #[test]
    fn missing_and_empty_files_are_not_downloads_and_names_never_collide() {
        let folder = std::env::temp_dir().join(format!("musica-save-{}", rand::random::<u64>()));
        std::fs::create_dir(&folder).unwrap();
        let source = folder.join("source.wav");
        let t = track(Source::YouTube("one".into()));
        let mut store = Store::default();
        let path = source.to_str().unwrap().to_owned();
        store.downloads.push(DownloadEntry {
            track: t.clone(),
            path: path.clone(),
            ts: 0,
        });
        assert!(!crate::store::download_exists(folder.to_str().unwrap()));
        assert!(store.download_for(&t).is_none());
        std::fs::write(&source, []).unwrap();
        assert!(store.download_for(&t).is_none());
        assert!(helper::save_download(&t, &source, folder.to_str().unwrap()).is_err());
        std::fs::write(&source, b"first test file").unwrap();
        assert!(store.download_for(&t).is_some());
        let first = helper::save_download(&t, &source, folder.to_str().unwrap()).unwrap();
        std::fs::write(&source, b"second test file").unwrap();
        let second = helper::save_download(&t, &source, folder.to_str().unwrap()).unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read(&first).unwrap(), b"first test file");
        assert_eq!(std::fs::read(&second).unwrap(), b"second test file");
        std::fs::remove_dir_all(folder).unwrap();
        assert!(store.download_for(&t).is_none());
    }
}
