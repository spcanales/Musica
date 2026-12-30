//! Keep a small number of primed, single-use decoders, without writing audio or URLs to disk.
use crate::{
    audio::decode::PcmSource,
    model::{Source, Track},
    store::Quality,
};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const LIMIT: usize = 3;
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
        crate::helper::live_source(&self.page, self.quality, self.rate, self.start)
    }
}

#[derive(Default)]
pub struct Pool {
    pending: HashMap<Key, Option<u64>>,
    ready: HashMap<Key, (Instant, Audio)>,
    // Do not repeatedly request a failed/expired candidate on every frame.
    tried: HashMap<Key, Instant>,
}
pub enum Decision {
    Open,
    Joined,
    Take(Audio),
    Skip,
}

impl Pool {
    pub fn expire(&mut self) {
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
            .min_by_key(|(_, v)| v.0)
            .map(|(k, _)| k.clone())
        {
            self.ready.remove(&key);
        }
    }

    pub fn finish(&mut self, key: Key, result: ResultAudio) -> Option<(u64, ResultAudio)> {
        if let Some(generation) = self.pending.remove(&key)? {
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
        assert!(matches!(
            pool.request(&key(0), None, true),
            Decision::Open
        ));
    }
}
