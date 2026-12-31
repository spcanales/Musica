//! Estimate tempo and beat phase off the audio thread. Keep only a small onset envelope.
use super::decode;
use crate::quick_start::Key;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, Debug)]
pub struct Beat {
    pub bpm: f64,
    pub phase_ms: Option<f64>,
}

pub enum Input {
    File(PathBuf),
    Stream(Key),
}

const RATE: u32 = 22050;
const HOP: usize = 110;
const MS: f64 = HOP as f64 * 1000.0 / RATE as f64;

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

fn detect(levels: &[(f32, f32)], hint: Option<f64>) -> Option<Beat> {
    if levels.len() < 800 {
        return None;
    }
    let mut onset = vec![0.0f64; levels.len()];
    for (i, w) in levels.windows(4).enumerate() {
        let d = (w[3].0 - w[0].0).max(0.) + 1.5 * (w[3].1 - w[0].1).max(0.);
        // Smooth transients over a few milliseconds to tolerate nonintegral periods.
        for (j, weight) in [0.5, 1.0, 1.0, 0.5].iter().enumerate() {
            onset[i + j] += weight * (d as f64).sqrt();
        }
    }
    let mean = onset.iter().sum::<f64>() / onset.len() as f64;
    for v in &mut onset {
        *v = (*v - mean * 1.35).max(0.);
    }
    let power = onset.iter().map(|x| x * x).sum::<f64>();
    if power < 0.0001 {
        return None;
    }
    let corr = |lag: usize| {
        onset
            .iter()
            .zip(onset.iter().skip(lag))
            .map(|(a, b)| a * b)
            .sum::<f64>()
            / power
    };
    let mut scores = vec![0.0; 205];
    for (n, s) in scores.iter_mut().enumerate().skip(60) {
        *s = corr(n) + 0.4 * corr(2 * n);
    }
    // Prefer the first strong pulse over a half-time multiple.
    let best = (61..=201).max_by(|&a, &b| scores[a].total_cmp(&scores[b]))?;
    let background = scores[61..=201].iter().sum::<f64>() / 141.0;
    if scores[best] < (background * 1.35).max(0.16) && hint.is_none() {
        return None;
    }
    let n = (61..best)
        .find(|&n| {
            scores[n] > scores[best] * 0.91
                && scores[n] > scores[n - 1]
                && scores[n] >= scores[n + 1]
        })
        .unwrap_or(best);
    let diff = 2. * scores[n] - scores[n - 1] - scores[n + 1];
    let fine = if diff > 1e-8 {
        0.5 * (scores[n + 1] - scores[n - 1]) / diff
    } else {
        0.
    };
    // Speech and isolated pairs of transients can yield a strong first peak.
    // Require the same period to stand out again several beats later.
    if hint.is_none() {
        let repeated = (2..=4)
            .filter(|&count| {
                let lag = ((n as f64 + fine) * count as f64).round() as usize;
                let peak = (lag - 1..=lag + 1).map(corr).fold(0., f64::max);
                let floor = (8..=20).map(|i| corr(lag - i) + corr(lag + i)).sum::<f64>() / 26.;
                peak > (floor + 0.055).max(1.3 * floor)
            })
            .count();
        if repeated < 2 {
            return None;
        }
    }
    let bpm = hint.unwrap_or(60000. / ((n as f64 + fine) * MS));
    let period = 60000. / bpm;
    let bins = (period / MS).round() as usize;
    let mut phases = vec![0.; bins];
    for (i, v) in onset.iter().enumerate() {
        let k = (i as f64 * MS / period * bins as f64).round() as usize % bins;
        phases[k] += v;
    }
    let (k, peak) = phases
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    let phase_ms = (*peak > 2. * phases.iter().sum::<f64>() / bins as f64)
        .then_some(k as f64 * period / bins as f64);
    Some(Beat { bpm, phase_ms })
}

// Align the two beats closest to the midpoint, keeping the original pitch and end time.
pub fn transition(end: u64, fade: u64, pair: Option<(Beat, Beat)>) -> u64 {
    let nominal = end.saturating_sub(fade);
    let Some((a, b)) = pair else { return nominal };
    let (Some(pa), Some(pb)) = (a.phase_ms, b.phase_ms) else {
        return nominal;
    };
    let closest = |t: f64, p: f64, bpm: f64| p + ((t - p) * bpm / 60000.).round() * 60000. / bpm;
    let middle = fade as f64 / 2.;
    let beat = closest(nominal as f64 + middle, pa, a.bpm);
    let incoming = closest(beat - nominal as f64, pb, b.bpm);
    ((beat - incoming).round() as u64).clamp(nominal.saturating_sub(fade / 3), nominal + fade / 3)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_tempo_and_phase() {
        for bpm in [72., 90., 108., 120., 127., 154., 182.] {
            let mut frames = vec![(0., 0.); 3200];
            for i in 0..60 {
                let n = ((175. + i as f64 * 60000. / bpm) / MS).round() as usize;
                if n < frames.len() {
                    frames[n] = (0.7, 0.5);
                }
            }
            let beat = detect(&frames, None).unwrap();
            assert!((beat.bpm - bpm).abs() < 0.6, "{bpm}: {beat:?}");
            assert!((beat.phase_ms.unwrap() - 175.).abs() < 22., "{beat:?}");
        }
        assert!(detect(&vec![(0., 0.); 3000], None).is_none());
    }
    #[test]
    fn isolated_pairs_are_not_a_steady_beat() {
        let mut frames = vec![(0., 0.); 3400];
        for i in [24, 765, 1410, 2354, 3150] {
            frames[i] = (0.6, 0.5);
            frames[i + 100] = (0.6, 0.5);
        }
        assert!(detect(&frames, None).is_none());
    }
    #[test]
    fn aligns_beats_without_changing_deadline() {
        let beat = |p| Beat {
            bpm: 120.,
            phase_ms: Some(p),
        };
        assert_eq!(
            transition(60000, 6000, Some((beat(200.), beat(100.)))),
            54100
        );
        assert_eq!(transition(60000, 6000, None), 54000);
    }
}
