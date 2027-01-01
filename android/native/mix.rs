//! Rust DSP shared with the desktop player. No I/O or platform audio handles.
#[path = "../../src/audio/beat.rs"]
mod beat;
mod eq;
use beat::{Beat, HOP, RATE};

fn analyse(mono: &[f32], rate: usize) -> Option<Beat> {
    if !(8000..=192000).contains(&rate) {
        return None;
    }
    let mut levels = Vec::with_capacity(3600);
    let (mut low, mut energy, mut bass) = (0f32, 0f32, 0f32);
    let alpha = 1. - 0.955_f32.powf(RATE as f32 / rate as f32);
    let mut clock = 0usize;
    for &v in mono {
        low += alpha * (v - low);
        energy += v * v;
        bass += low * low;
        clock += RATE as usize;
        if clock >= HOP * rate {
            clock -= HOP * rate;
            levels.push((energy.sqrt(), bass.sqrt()));
            if levels.len() == 3600 {
                break;
            }
            energy = 0.;
            bass = 0.;
        }
    }
    beat::detect(&levels, None)
}

// SAFETY: bridge.c holds the array until return and validates the number of samples.
#[no_mangle]
pub unsafe extern "C" fn analyse_pcm(ptr: *const f32, count: usize, rate: usize, output: *mut f32) {
    if let Some(result) = analyse(std::slice::from_raw_parts(ptr, count), rate) {
        *output = result.bpm as f32;
        *output.add(1) = result.phase_ms.unwrap_or(-1.) as f32;
    }
}

#[no_mangle]
pub extern "C" fn mix_at(end: i64, fade: i64, a: f32, phase_a: f32, b: f32, phase_b: f32) -> i64 {
    let beat = |bpm: f32, phase: f32| Beat {
        bpm: bpm as f64,
        phase_ms: (phase >= 0.0).then_some(phase as f64),
    };
    let pair = (a > 0. && b > 0.).then(|| (beat(a, phase_a), beat(b, phase_b)));
    beat::transition(end.max(0) as u64, fade.max(0) as u64, pair) as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_android_pcm_rates() {
        for rate in [22050, 44100, 48000] {
            let mut signal = vec![0.; rate * 12];
            for i in 0..24 {
                signal[i * rate / 2 + rate / 4] = 1.;
            }
            let pulse = analyse(&signal, rate).unwrap();
            assert!((pulse.bpm - 120.).abs() < 0.5);
        }
    }
}
