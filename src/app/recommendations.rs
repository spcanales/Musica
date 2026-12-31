use super::*;
use crate::recommend::{Pick, Profile, Related};
use crate::store::UserPlaylist;
use std::sync::Arc;

#[derive(Default)]
pub struct Suggestions {
    pid: String,
    generation: u64,
    dirty: bool,
    pub pending: bool,
    pub picks: Vec<Pick>,
    pub offset: usize,
    pub collapsed: bool,
    pub online_failed: bool,
    pub local_only: bool,
    cancelled: Arc<std::sync::atomic::AtomicBool>,
    cache: Vec<Arc<Related>>,
}

pub(super) struct ResultPage {
    generation: u64,
    picks: Vec<Pick>,
    pending: bool,
    related: Vec<Arc<Related>>,
    online_failed: bool,
}

impl Suggestions {
    pub(super) fn invalidate(&mut self) {
        self.cancelled
            .store(true, std::sync::atomic::Ordering::Relaxed);
        self.dirty = true;
        self.generation += 1;
    }
    pub(super) fn leave(&mut self) {
        if !self.dirty && !self.pid.is_empty() {
            self.invalidate();
            self.picks.clear();
        }
    }
    pub(super) fn accept(&mut self, page: ResultPage) {
        if self.generation != page.generation {
            return;
        }
        self.picks = page.picks;
        self.pending = page.pending;
        self.online_failed = page.online_failed;
        self.offset = 0;
        if !page.pending {
            self.cache = page.related;
        }
    }
}

// Metadata only. Do not warm up streams, change the queue or send the listening history.
fn discover(seed: Track, known: Option<String>) -> Arc<Related> {
    let id = known.or_else(|| crate::spotify::find_on_youtube(&seed, false).ok());
    let tracks = id
        .as_deref()
        .and_then(|id| ytm::radio(id, None).ok())
        .unwrap_or_default();
    let mut list = Related::from_radio(seed, id.as_deref().unwrap_or_default(), tracks);
    let seed = &list.seed;
    if !list.confirmed && !seed.artist.trim().is_empty() {
        let artist = crate::fallback::first_artist(&seed.artist);
        let results = if matches!(&seed.source,Source::Url(url) if crate::providers::is_soundcloud(url))
        {
            crate::providers::soundcloud_search(&seed.artist)
        } else {
            ytm::search(&seed.artist, Some(ytm::FILTER_SONGS))
        };
        let direct = results
            .unwrap_or_default()
            .into_iter()
            .filter_map(|item| item.track)
            .filter(|t| t.source != seed.source && (id.is_none() || t.video_id() != id.as_deref()))
            .filter(|t| !artist.is_empty() && crate::fallback::first_artist(&t.artist) == artist);
        list.tracks.extend(direct);
    }
    Arc::new(list)
}

impl App {
    pub fn playlist_suggestions(&mut self, p: &UserPlaylist, expand: bool) {
        if !self.genre_scan_started
            && p.tracks
                .iter()
                .any(|t| matches!(t.source, Source::Local(_)))
        {
            self.genre_scan_started = true;
            let legacy: Vec<_> = self
                .store
                .local_tracks
                .iter()
                .filter_map(|t| match &t.source {
                    Source::Local(path) if t.genre.is_none() => Some(path.clone()),
                    _ => None,
                })
                .collect();
            if !legacy.is_empty() {
                self.spawn(move || Msg::Genres(crate::local::genres(legacy)));
            }
        }
        let session = &mut self.recommendations;
        if session.pid != p.id {
            session.invalidate();
            *session = Suggestions {
                pid: p.id.clone(),
                generation: session.generation + 1,
                dirty: true,
                ..Default::default()
            };
        }
        if expand {
            session.invalidate();
            session.cache.clear();
        }
        if !session.dirty || session.collapsed {
            return;
        }
        session.local_only = p
            .tracks
            .iter()
            .all(|t| matches!(t.source, Source::Local(_) | Source::Subsonic(_)));
        let include_local = expand && session.local_only;
        session.cancelled = Arc::default();
        let cancelled = session.cancelled.clone();
        session.dirty = false;
        session.pending = true;
        session.online_failed = false;
        session.offset = 0;
        session.picks.clear();
        let generation = session.generation;
        let cache = session.cache.clone();
        let pid = p.id.clone();
        // Snapshot once per change. No file I/O, training or HTTP on the UI thread.
        let s = self.store.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.spawn(move || {
            let Some(p) = s.playlists.iter().find(|p| p.id == pid) else {
                return Msg::Nothing;
            };
            if cancelled.load(std::sync::atomic::Ordering::Relaxed) {
                return Msg::Nothing;
            }
            let model = Profile::learn(&s, p);
            let mut related = vec![];
            let mut missing = vec![];
            for seed in model.seeds(include_local) {
                if let Some(hit) = cache.iter().find(|hit| hit.seed.source == seed.source) {
                    related.push(hit.clone());
                } else {
                    let known = seed
                        .video_id()
                        .map(str::to_owned)
                        .or_else(|| s.sp_matches.get(&seed.key()).cloned());
                    missing.push((seed, known));
                }
            }
            if !missing.is_empty() {
                let picks = model.rank(&s, &pid, &related);
                let _ = tx.send(Msg::Picks(ResultPage {
                    generation,
                    picks,
                    pending: true,
                    related: vec![],
                    online_failed: false,
                }));
                ctx.request_repaint();
                // Avoid fanning out catalogue queries while paging rapidly between lists.
                std::thread::sleep(Duration::from_millis(200));
                if cancelled.load(std::sync::atomic::Ordering::Relaxed) {
                    return Msg::Nothing;
                }
                std::thread::scope(|scope| {
                    let queries: Vec<_> = missing
                        .into_iter()
                        .map(|(seed, id)| scope.spawn(move || discover(seed, id)))
                        .collect();
                    for query in queries {
                        if let Ok(list) = query.join() {
                            related.push(list);
                        }
                    }
                });
            }
            if cancelled.load(std::sync::atomic::Ordering::Relaxed) {
                return Msg::Nothing;
            }
            let online_failed = !related.is_empty() && related.iter().all(|r| r.tracks.is_empty());
            related.retain(|r| !r.tracks.is_empty());
            let picks = model.rank(&s, &pid, &related);
            Msg::Picks(ResultPage {
                generation,
                picks,
                pending: false,
                related,
                online_failed,
            })
        });
    }
}

#[test]
fn ignore_stale_playlist_results() {
    let mut s = Suggestions {
        pending: true,
        ..Default::default()
    };
    let page = ResultPage {
        generation: s.generation,
        picks: vec![],
        pending: false,
        related: vec![],
        online_failed: true,
    };
    s.invalidate();
    s.accept(page);
    assert!(s.pending);
    assert!(!s.online_failed);
}
