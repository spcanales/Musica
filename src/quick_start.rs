//! Keep a small number of primed, single-use decoders, without writing audio or URLs to disk.
use crate::{
    audio::decode::PcmSource,
    model::{Source, Track},
    store::Quality,
};
use std::collections::HashMap;
use std::time::{Duration, Instant};

// Two primed decoders cover the next track and a hovered row. Playback
// always wins, and a DJ transition still has its dedicated reservation.
const LIMIT: usize = 2;
const LIFE: Duration = Duration::from_secs(75);
pub type Audio = Box<dyn PcmSource>;
pub type ResultAudio = Result<Audio, String>;

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Key {
    page: String,
    quality: Quality,
    rate: u32,
    start: u64,
}
impl Key {
    pub fn new(track: &Track, quality: Quality, rate: u32, start: u64) -> Option<Self> {
        let page = match &track.source {
            Source::YouTube(id) => format!("https://music.youtube.com/watch?v={id}"),
            Source::Url(url) if crate::providers::is_soundcloud(url) => url.clone(),
            _ => return None,
        };
        Some(Self {
            page,
            quality,
            rate,
            start,
        })
    }
    pub fn open(&self) -> ResultAudio {
        let inner = crate::helper::live_source(&self.page, self.quality, self.rate, self.start, false)?;
        Ok(Box::new(Stream { key: self.clone(), inner }))
    }
}

/// The signed endpoint of a primed decoder can expire before it plays.
/// Only the provider key survives a reconnection.
struct Stream {
    key: Key,
    inner: Audio,
}

impl PcmSource for Stream {
    fn next_chunk(&mut self) -> Option<Vec<f32>> { self.inner.next_chunk() }
    fn seek(&mut self, ms: u64) -> bool { self.inner.seek(ms) }
    fn duration_ms(&self) -> u64 { self.inner.duration_ms() }
    fn failed(&self) -> bool { self.inner.failed() }
    fn reconnect(&mut self, ms: u64) -> bool {
        let k = &self.key;
        match crate::helper::live_source(&k.page, k.quality, k.rate, ms, true) {
            Ok(source) => { self.inner = source; true }
            Err(_) => false,
        }
    }
}

#[derive(Default)]
pub struct Pool {
    pending: HashMap<Key, Option<u64>>,
    ready: HashMap<Key, (Instant, Audio)>,
    // Do not repeatedly request a failed/expired candidate on every frame.
    tried: HashMap<Key, Instant>,
    // A visible row must not displace the track selected for a mix.
    mix: Option<Key>,
    failures: HashMap<Key, (u8, Instant)>,
}
#[derive(Debug, PartialEq)]
pub enum MixRequest {
    Open,
    Waiting,
    Ready,
    Failed,
}

pub enum Decision {
    Open,
    Joined,
    Take(Audio),
    Skip,
}

impl Pool {
    pub fn release_mix(&mut self) {
        self.mix = None;
    }

    /// Reserve one opening even when all browsing slots are busy. A previously
    /// evicted preview is not a failure. Retry a failed connection once.
    pub fn prepare_mix(&mut self, key: &Key) -> MixRequest {
        if self.mix.as_ref() != Some(key) {
            self.mix = Some(key.clone());
        }
        if self.ready(key) {
            return MixRequest::Ready;
        }
        if self.pending.contains_key(key) {
            return MixRequest::Waiting;
        }
        if let Some((count, at)) = self.failures.get(key) {
            if *count >= 2 {
                return MixRequest::Failed;
            }
            if at.elapsed() < Duration::from_secs(1) {
                return MixRequest::Waiting;
            }
        }
        if self.pending.len() > LIMIT {
            return MixRequest::Waiting;
        }
        if self.ready.len() + self.pending.len() >= LIMIT {
            self.evict();
        }
        self.tried.insert(key.clone(), Instant::now());
        self.pending.insert(key.clone(), None);
        MixRequest::Open
    }

    pub fn expire(&mut self) {
        self.failures.retain(|_, (_, t)| t.elapsed() < LIFE);
        self.tried
            .retain(|_, t| t.elapsed() < Duration::from_secs(210));
        self.ready.retain(|key, (t, _)| {
            if t.elapsed() < LIFE {
                return true;
            }
            self.tried.remove(key);
            false
        });
    }

    pub fn request(&mut self, key: &Key, play: Option<u64>, priority: bool) -> Decision {
        if play.is_some() && self.mix.as_ref() == Some(key) {
            self.release_mix();
        }
        if let Some(generation) = self.pending.get_mut(key) {
            if play.is_some() {
                *generation = play;
            }
            return Decision::Joined;
        }
        if self.ready.contains_key(key) {
            if play.is_none() {
                return Decision::Skip;
            }
            let (since, source) = self.ready.remove(key).unwrap();
            if since.elapsed() < LIFE {
                return Decision::Take(source);
            }
        }
        if play.is_none() {
            if self.tried.contains_key(key) || self.pending.len() >= LIMIT {
                return Decision::Skip;
            }
            if self.ready.len() + self.pending.len() >= LIMIT {
                if !priority {
                    return Decision::Skip;
                }
                self.evict();
            }
        }
        self.tried.insert(key.clone(), Instant::now());
        self.pending.insert(key.clone(), play);
        Decision::Open
    }

    fn evict(&mut self) {
        if let Some(key) = self
            .ready
            .iter()
            .filter(|(k, _)| self.mix.as_ref() != Some(*k))
            .min_by_key(|(_, v)| v.0)
            .map(|(k, _)| k.clone())
        {
            self.ready.remove(&key);
        }
    }

    pub fn finish(&mut self, key: Key, result: ResultAudio) -> Option<(u64, ResultAudio)> {
        let pending = self.pending.remove(&key)?;
        if result.is_ok() {
            self.failures.remove(&key);
        } else if self.mix.as_ref() == Some(&key) && pending.is_none() {
            let count = self
                .failures
                .get(&key)
                .map_or(1, |(n, _)| n.saturating_add(1));
            self.failures.insert(key.clone(), (count, Instant::now()));
        }
        if let Some(generation) = pending {
            return Some((generation, result));
        }
        if let Ok(source) = result {
            if self.ready.len() >= LIMIT {
                self.evict();
            }
            self.ready.insert(key, (Instant::now(), source));
        }
        None
    }
    pub fn clear_background(&mut self) {
        self.pending.retain(|_, play| play.is_some());
        self.ready.clear();
        self.tried.clear();
        self.release_mix();
        self.failures.clear();
    }
    pub fn ready(&self, key: &Key) -> bool {
        self.ready.contains_key(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Silence;
    impl PcmSource for Silence {
        fn next_chunk(&mut self) -> Option<Vec<f32>> {
            Some(vec![0.; 512])
        }
        fn seek(&mut self, _: u64) -> bool {
            true
        }
        fn duration_ms(&self) -> u64 {
            0
        }
    }
    fn key(i: u64) -> Key {
        Key {
            page: i.to_string(),
            quality: Quality::High,
            rate: 48000,
            start: 0,
        }
    }
    #[test]
    fn join_inflight_and_use_last_click() {
        let mut pool = Pool::default();
        assert!(matches!(pool.request(&key(1), None, false), Decision::Open));
        assert!(matches!(
            pool.request(&key(1), Some(4), true),
            Decision::Joined
        ));
        assert!(matches!(
            pool.request(&key(1), Some(6), true),
            Decision::Joined
        ));
        assert_eq!(pool.finish(key(1), Ok(Box::new(Silence))).unwrap().0, 6);
        assert!(!pool.ready(&key(1)));
    }
    #[test]
    fn capacity_and_expiry() {
        let mut pool = Pool::default();
        for i in 0..LIMIT as u64 {
            assert!(matches!(pool.request(&key(i), None, false), Decision::Open));
            pool.finish(key(i), Ok(Box::new(Silence)));
        }
        assert!(matches!(pool.request(&key(9), None, false), Decision::Skip));
        assert!(matches!(
            pool.request(&key(1), Some(3), true),
            Decision::Take(_)
        ));
        pool.ready.get_mut(&key(0)).unwrap().0 -= LIFE;
        pool.expire();
        assert!(matches!(pool.request(&key(0), None, true), Decision::Open));
    }

    #[test]
    fn mix_preempts_browsing_and_keeps_its_decoder() {
        let mut pool = Pool::default();
        for i in 0..LIMIT as u64 {
            pool.request(&key(i), None, false);
        }
        let target = key(9);
        assert_eq!(pool.prepare_mix(&target), MixRequest::Open);
        assert_eq!(pool.prepare_mix(&target), MixRequest::Waiting);
        pool.finish(target.clone(), Ok(Box::new(Silence)));
        for i in 0..LIMIT as u64 {
            pool.finish(key(i), Ok(Box::new(Silence)));
        }
        assert!(pool.ready.len() <= LIMIT);
        assert_eq!(pool.prepare_mix(&target), MixRequest::Ready);
        assert!(matches!(
            pool.request(&target, Some(3), true),
            Decision::Take(_)
        ));
        assert!(pool.mix.is_none());
        assert_eq!(pool.prepare_mix(&target), MixRequest::Open);
    }

    #[test]
    fn mix_joins_pending_then_retries_only_once() {
        let mut pool = Pool::default();
        let k = key(2);
        pool.request(&k, None, false);
        assert_eq!(pool.prepare_mix(&k), MixRequest::Waiting);
        pool.finish(k.clone(), Err("offline".into()));
        assert_eq!(pool.prepare_mix(&k), MixRequest::Waiting);
        pool.failures.get_mut(&k).unwrap().1 -= Duration::from_secs(2);
        assert_eq!(pool.prepare_mix(&k), MixRequest::Open);
        pool.finish(k.clone(), Err("offline".into()));
        assert_eq!(pool.prepare_mix(&k), MixRequest::Failed);
    }
}
