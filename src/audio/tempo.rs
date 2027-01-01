//! Estimate tempo and beat phase off the audio thread. Keep only a small onset envelope.
use super::decode;
use crate::quick_start::Key;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

#[path = "beat.rs"]
mod beat;
pub use beat::{transition, Beat};
use beat::{detect, HOP, RATE};

pub enum Input {
    File(PathBuf),
    Stream(Key),
}

fn tag(path: &PathBuf) -> Option<f64> {
    use lofty::{file::TaggedFileExt, tag::ItemKey};
    let f = lofty::read_from_path(path).ok()?;
    let t = f.primary_tag().or_else(|| f.first_tag())?;
    t.get_string(&ItemKey::Bpm)
        .or_else(|| t.get_string(&ItemKey::IntegerBpm))?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|n| (35.0..=260.0).contains(n))
}

pub fn analyse(input: Input, cancelled: &AtomicBool) -> Option<Beat> {
    if cancelled.load(Ordering::Relaxed) {
        return None;
    }
    let (src, hint) = match input {
        Input::File(path) => (decode::open(&path.to_string_lossy(), RATE, 0), tag(&path)),
        Input::Stream(key) => (key.open(), None),
    };
    let mut src = src.ok()?;
    let mut levels = Vec::with_capacity(3600);
    let (mut count, mut lo, mut energy, mut bass) = (0, 0.0f32, 0.0f32, 0.0f32);
    while levels.len() < 3600 {
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        let Some(chunk) = src.next_chunk() else { break };
        for lr in chunk.chunks_exact(2) {
            let v = (lr[0] + lr[1]) * 0.5;
            lo += 0.045 * (v - lo);
            energy += v * v;
            bass += lo * lo;
            count += 1;
            if count == HOP {
                levels.push((energy.sqrt(), bass.sqrt()));
                count = 0;
                energy = 0.0;
                bass = 0.0;
            }
        }
    }
    detect(&levels, hint).or_else(|| {
        hint.map(|bpm| Beat {
            bpm,
            phase_ms: None,
        })
    })
}
