//! Session-only playback policy. Queue indices are never rearranged by DJ.
use super::*;
use crate::audio::tempo::{self, Beat, Input};
use crate::quick_start::MixRequest;
use std::collections::VecDeque;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

#[derive(Default)]
pub struct Session {
    pub enabled: bool,
    pub next: Option<usize>,
    upcoming: Vec<usize>,
    rank: HashMap<String, usize>,
    pub scan_all: bool,
    pub large_online: bool,
    history: Vec<String>,
    beats: HashMap<String, Option<Beat>>,
    pending: HashSet<String>,
    unavailable: HashSet<String>,
    todo: VecDeque<usize>,
    cancelled: Arc<AtomicBool>,
    dirty: bool,
    pub anchor: u64,
    remote_count: usize,
}

impl Session {
    pub fn beat(&self, t: &Track) -> Option<Beat> {
        self.beats.get(&t.key()).copied().flatten()
    }
    pub fn scanning(&self) -> bool {
        !self.pending.is_empty() || !self.todo.is_empty()
    }
    pub(super) fn reset(&mut self, enabled: bool) {
        self.cancelled.store(true, Ordering::Relaxed);
        *self = Self {
            enabled,
            ..Default::default()
        };
    }
    pub(super) fn invalidate(&mut self) {
        self.next = None;
        self.dirty = true;
        self.upcoming.clear();
        self.rank.clear();
        self.todo.clear();
    }
    pub(super) fn entered(&mut self, t: &Track, anchor: u64) {
        if !self.enabled {
            return;
        }
        let key = t.key();
        if self.history.last() != Some(&key) {
            self.history.push(key);
        }
        self.anchor = anchor;
        self.remote_count = 0;
        self.invalidate();
    }
    fn select(&mut self, queue: &[Track], current: &Track) {
        let reference = self.beat(current);
        let best = reference.and_then(|from| {
            self.upcoming
                .iter()
                .copied()
                .filter_map(|i| self.beat(&queue[i]).map(|b| (i, (b.bpm - from.bpm).abs())))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|v| v.0)
        });
        self.next = best.or_else(|| self.upcoming.first().copied());
    }
}

impl App {
    pub fn set_dj(&mut self, on: bool) {
        if self.dj.enabled == on {
            return;
        }
        self.ready_next_changed();
        self.quick.release_mix();
        self.dj.reset(on);
        if let Some(t) = &self.current {
            self.dj.entered(t, self.status.position_ms);
        }
        self.dj_plan();
        if !on && !self.store.settings.fast_start {
            self.quick.clear_background();
        }
    }

    pub fn dj_configure(&mut self, seconds: u32, fade: u32) {
        let s = &mut self.store.settings;
        s.dj_seconds = seconds.clamp(10, 600);
        s.dj_fade = fade.clamp(1, 12.min(s.dj_seconds / 2));
        if self.dj.enabled && self.fade_target.is_some() {
            self.ready_next_changed();
        }
    }

    fn dj_allowed(&self, t: &Track) -> bool {
        !self.dj.unavailable.contains(&t.key())
            && !self.store.is_blocked(t)
            && !self.auto_added.contains(&t.key())
            && !self
                .playing_ctx
                .as_ref()
                .is_some_and(|ctx| self.store.is_hidden(&ctx.id, &t.key()))
    }

    fn dj_plan(&mut self) {
        if !self.dj.enabled || !self.dj.dirty {
            return;
        }
        let Some(cur) = self.current.as_ref() else {
            return;
        };
        self.dj.dirty = false;
        let seen: HashSet<_> = self.dj.history.iter().cloned().collect();
        let len = self.queue.len();
        self.dj.upcoming = (self.index + 1..len)
            .chain(0..self.index.min(len))
            .filter(|&i| !seen.contains(&self.queue[i].key()) && self.dj_allowed(&self.queue[i]))
            .collect();
        self.dj.rank = self
            .dj
            .upcoming
            .iter()
            .enumerate()
            .map(|(rank, i)| (self.queue[*i].key(), rank))
            .collect();
        self.dj.large_online = self
            .dj
            .upcoming
            .iter()
            .filter(|i| self.queue[**i].is_online())
            .take(8)
            .count()
            >= 8;
        self.dj.todo = std::iter::once(self.index)
            .chain(self.dj.upcoming.iter().copied())
            .filter(|&i| {
                self.queue.get(i).is_some_and(|t| {
                    !self.dj.beats.contains_key(&t.key()) && !self.dj.pending.contains(&t.key())
                })
            })
            .collect();
        self.dj.select(&self.queue, cur);
    }

    pub fn set_dj_scan_all(&mut self, on: bool) {
        self.dj.scan_all = on;
        self.dj.invalidate();
    }

    pub fn upcoming_indices(&self) -> impl Iterator<Item = usize> + '_ {
        let len = self.queue.len();
        let start = if self.dj.enabled { len } else { self.index + 1 };
        let first = self
            .dj
            .enabled
            .then_some(self.fade_target.or(self.dj.next))
            .flatten();
        (start..len).chain(first).chain(
            self.dj
                .upcoming
                .iter()
                .copied()
                .filter(move |i| Some(*i) != first),
        )
    }

    fn dj_analyse(&mut self) {
        // Two decoders at most. Bound mobile data even on very large online playlists.
        for _ in 0..24 {
            if self.dj.pending.len() >= 2 {
                break;
            }
            let Some(i) = self.dj.todo.pop_front() else {
                break;
            };
            let Some(t) = self.queue.get(i) else { continue };
            let id = t.key();
            let input = if let Some(path) = self.ready_path(t) {
                Input::File(path)
            } else if let Some(key) = Key::new(t, self.store.settings.stream_quality, 22050, 0) {
                if !self.dj.scan_all && self.dj.remote_count >= 8 {
                    continue;
                }
                self.dj.remote_count += 1;
                Input::Stream(key)
            } else {
                continue;
            };
            let cancel = self.dj.cancelled.clone();
            self.dj.pending.insert(id.clone());
            self.spawn(move || {
                let beat = tempo::analyse(input, &cancel);
                Msg::Tempo(id, beat, cancel)
            });
        }
    }

    pub(super) fn dj_result(&mut self, key: String, beat: Option<Beat>, flag: Arc<AtomicBool>) {
        if !Arc::ptr_eq(&self.dj.cancelled, &flag) {
            return;
        }
        self.dj.pending.remove(&key);
        let rank = self.dj.rank.get(&key).copied();
        let current = self.current.as_ref().is_some_and(|t| t.key() == key);
        self.dj.beats.insert(key, beat);
        if self.fade_target.is_some() || self.dj.dirty {
            return;
        }
        // Do not replace a primed candidate with an unopened one at the last moment.
        if let Some(next) = self.dj.next.and_then(|i| self.queue.get(i)) {
            let left = self.dj_end().saturating_sub(self.status.position_ms);
            if left <= self.store.settings.dj_fade as u64 * 1000 + 3000 && self.prepared(next, 0) {
                return;
            }
        }
        let Some(t) = &self.current else { return };
        if current {
            self.dj.select(&self.queue, t);
        } else if let (Some(rank), Some(reference), Some(candidate)) = (rank, self.dj.beat(t), beat)
        {
            // A newly measured candidate competes only against the current best, even for long queues.
            let previous = self.dj.next.and_then(|i| {
                let old = self.queue.get(i)?;
                Some((
                    (self.dj.beat(old)?.bpm - reference.bpm).abs(),
                    *self.dj.rank.get(&old.key())?,
                ))
            });
            if previous.is_none_or(|old| ((candidate.bpm - reference.bpm).abs(), rank) < old) {
                self.dj.next = Some(self.dj.upcoming[rank]);
            }
        }
    }

    pub(super) fn dj_preload_failed(&mut self, key: &str) {
        if let Some(t) = self.dj.next.and_then(|i| self.queue.get(i)) {
            if self.resolve_key(t).as_deref() == Some(key) {
                self.dj.unavailable.insert(t.key());
                self.dj.invalidate();
            }
        }
    }

    pub(super) fn dj_advance(&mut self) {
        self.dj_plan();
        if let Some(i) = self.dj.next {
            if !self.queue.get(i).is_some_and(|t| self.dj_allowed(t)) {
                self.dj.invalidate();
                self.dj_plan();
            }
            if let Some(i) = self.dj.next {
                self.play_index(i);
            } else {
                self.engine.set_playing(false);
            }
        } else {
            self.engine.set_playing(false);
            self.engine.seek(0);
            self.dj.anchor = 0;
        }
    }

    pub(super) fn dj_previous(&mut self) {
        while self.dj.history.len() > 1 {
            self.dj.history.pop();
            let last = self.dj.history.last().unwrap();
            if let Some(i) = self
                .queue
                .iter()
                .position(|t| t.key() == *last && self.dj_allowed(t))
            {
                self.play_index(i);
                return;
            }
        }
        self.ready_next_changed();
        self.dj.anchor = 0;
        self.engine.seek(0);
    }

    pub fn dj_end(&self) -> u64 {
        let limit = self.dj.anchor + self.store.settings.dj_seconds as u64 * 1000;
        if self.status.duration_ms > 0 {
            limit.min(self.status.duration_ms)
        } else {
            limit
        }
    }

    pub(super) fn dj_tick(&mut self) {
        self.dj_plan();
        if self.loading || !self.status.playing || !self.status.loaded || self.status.fading {
            return;
        }
        let pos = self.status.position_ms;
        if let Some(i) = self.fade_target.take() {
            // Avoid opening the same broken file on every render tick.
            if let Some(t) = self.queue.get(i) {
                if self.ready_path(t).is_some()
                    && pos + 1500
                        >= self
                            .dj_end()
                            .saturating_sub(self.store.settings.dj_fade as u64 * 1000)
                {
                    self.dj.unavailable.insert(t.key());
                }
            }
            self.dj.invalidate();
            self.dj_plan();
        }
        let end = self.dj_end();
        let Some(i) = self.dj.next else {
            if self.queue.len() > 1 && pos >= end {
                self.dj_advance();
            }
            return;
        };
        let Some(next) = self.queue.get(i).cloned() else {
            self.dj.invalidate();
            return;
        };
        if !self.dj_allowed(&next) {
            self.dj.invalidate();
            return;
        }
        let fade = (self.store.settings.dj_fade as u64 * 1000).min(end / 2);
        let pair = self
            .current
            .as_ref()
            .and_then(|t| self.dj.beat(t))
            .zip(self.dj.beat(&next));
        let start = tempo::transition(end, fade, pair);
        // Resolve while the outgoing track is still audible. Keep the window
        // below the 75 s lifetime of a primed connection.
        let file = self.ready_path(&next);
        let stream = if file.is_none() {
            self.stream_key(&next, 0)
        } else {
            None
        };
        if pos + 45_000 >= start && file.is_none() {
            if let Some(k) = &stream {
                if !self.requested.contains(&next.key()) {
                    match self.quick.prepare_mix(k) {
                        MixRequest::Open => {
                            let k = k.clone();
                            self.spawn(move || Msg::Stream(k.clone(), k.open()));
                        }
                        MixRequest::Failed => {
                            self.quick.release_mix();
                            if self.dj.upcoming.len() > 1 {
                                self.dj.unavailable.insert(next.key());
                                self.dj.invalidate();
                            } else {
                                // The last candidate can still use the usual file fallback.
                                self.request_resolve(&next, ResolvePurpose::Preload);
                            }
                            return;
                        }
                        MixRequest::Waiting | MixRequest::Ready => {}
                    }
                }
            } else {
                self.request_resolve(&next, ResolvePurpose::Preload);
            }
        }
        // Leave time for ranking in very short sessions. On longer mixes let
        // the second deck fill up to ten seconds before the transition.
        let lead = if stream.is_some() {
            (start.saturating_sub(self.dj.anchor) / 2).clamp(1250, 10_000)
        } else {
            1250
        };
        if pos + lead < start {
            self.dj_analyse();
            return;
        }
        // The configured deadline must never stop a playable deck. If the
        // network is late, keep playing and schedule the fade when PCM arrives.
        let (path, source) = if let Some(p) = file {
            if !p.is_file() {
                self.dj.unavailable.insert(next.key());
                self.dj.invalidate();
                return;
            }
            (p.to_string_lossy().into_owned(), None)
        } else if let Some(k) = stream {
            if !self.quick.ready(&k) {
                if pos >= start {
                    // A previously ranked, already primed alternative beats a gap.
                    if let Some(other) = self.dj.upcoming.iter().copied().find(|&j| {
                        j != i
                            && self.prepared(&self.queue[j], 0)
                            && self.dj_allowed(&self.queue[j])
                    }) {
                        self.dj.next = Some(other);
                    }
                }
                return;
            }
            let Decision::Take(src) = self.quick.request(&k, Some(self.play_gen), true) else {
                return;
            };
            (String::new(), Some(src))
        } else {
            return;
        };
        self.engine.crossfade_prepared(
            &path,
            next.duration_ms,
            fade,
            true,
            Some((start, end)),
            source,
        );
        self.fade_target = Some(i);
        eprintln!(
            "[Musica] DJ fade {} -> {} at {}..{} ms, BPM {:?}",
            self.index,
            i,
            start,
            end,
            pair.map(|(a, b)| (a.bpm, b.bpm))
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closest_unplayed_and_fallback_leave_queue_intact() {
        let q: Vec<Track> = (0..4)
            .map(|i| Track {
                title: i.to_string(),
                source: Source::Local(i.to_string()),
                artist: String::new(),
                artist_id: None,
                album: String::new(),
                album_id: None,
                genre: None,
                thumb: None,
                duration_ms: 30000,
            })
            .collect();
        let mut s = Session {
            enabled: true,
            upcoming: vec![1, 2, 3],
            ..Default::default()
        };
        s.select(&q, &q[0]);
        assert_eq!(s.next, Some(1));
        for (t, bpm) in q.iter().zip([120., 90., 122., 133.]) {
            s.beats.insert(
                t.key(),
                Some(Beat {
                    bpm,
                    phase_ms: None,
                }),
            );
        }
        s.select(&q, &q[0]);
        assert_eq!(s.next, Some(2));
        s.upcoming = vec![3, 1];
        s.select(&q, &q[2]);
        assert_eq!(s.next, Some(3));
        let old = s.cancelled.clone();
        s.reset(false);
        assert!(old.load(Ordering::Relaxed));
        assert_eq!(s.next, None);
        assert_eq!(q[1].title, "1");
    }
}
