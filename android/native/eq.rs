//! One filter history per Media3 audio processor. State lives in an aligned
//! direct ByteBuffer, so abandoning a deck needs no native destructor.
#[path = "../../src/audio/eq_dsp.rs"]
mod dsp;
use dsp::{soft_limit, Curve, Equalizer, BANDS, HZ, PRESETS};

#[no_mangle]
pub extern "C" fn eq_size() -> usize {
    std::mem::size_of::<Equalizer>()
}

// SAFETY: bridge.c validates the direct buffers. Each is owned exclusively by
// one render thread. On the first call and after each flush, fresh is true.
#[no_mangle]
pub unsafe extern "C" fn eq_configure(
    state: *mut Equalizer,
    rate: u32,
    gains: *const [i32; BANDS],
    fresh: bool,
) {
    if fresh {
        state.write(Equalizer::new(rate));
    }
    let eq = &mut *state;
    eq.set(Curve::from_db((*gains).map(|v| v as f32), rate));
    if fresh {
        eq.reset();
    }
}

// SAFETY: pcm contains complete interleaved little-endian PCM16 frames.
// Returning false lets Java bypass JNI until the next gain change.
#[no_mangle]
pub unsafe extern "C" fn eq_render(
    state: *mut Equalizer,
    pcm: *mut i16,
    samples: usize,
    channels: usize,
) -> bool {
    let eq = &mut *state;
    for frame in std::slice::from_raw_parts_mut(pcm, samples).chunks_exact_mut(channels) {
        let mut l = frame[0] as f32 / 32768.;
        let mut r = if channels == 2 {
            frame[1] as f32 / 32768.
        } else {
            0.
        };
        if !eq.process(&mut l, &mut r) {
            return false;
        }
        frame[0] = (soft_limit(l) * 32768.).round() as i16;
        if channels == 2 {
            frame[1] = (soft_limit(r) * 32768.).round() as i16;
        }
    }
    true
}

// SAFETY: caller provides seven integers and a 64-byte label buffer. The
// static labels are BMP text without embedded NULs, compatible with NewStringUTF.
#[no_mangle]
pub unsafe extern "C" fn eq_preset(index: i32, values: *mut [i32; BANDS], name: *mut u8) -> bool {
    let label = if index == -1 {
        *values = HZ.map(|v| v as i32);
        ""
    } else if let Some(&(label, db)) = PRESETS.get(index as usize) {
        *values = db.map(|v| v as i32);
        label
    } else {
        return false;
    };
    if label.len() >= 64 {
        return false;
    }
    std::ptr::copy_nonoverlapping(label.as_ptr(), name, label.len());
    *name.add(label.len()) = 0;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_eq_is_selective_and_isolates_channels() {
        for (rate, channels) in [(22050, 1), (44100, 2), (48000, 2)] {
            let mut eq = Equalizer::new(rate);
            let mut pcm = vec![0i16; rate as usize * channels];
            for i in 0..rate as usize {
                pcm[i * channels] =
                    (4000. * (std::f32::consts::TAU * i as f32 * 1000. / rate as f32).sin()) as i16;
            }
            let power = |v: &[i16]| {
                v[v.len() / 2..]
                    .iter()
                    .map(|&x| (x as f64).powi(2))
                    .sum::<f64>()
            };
            let dry = power(&pcm);
            for gain in [6, -6] {
                let mut wet = pcm.clone();
                unsafe {
                    eq_configure(&mut eq, rate, &[0, 0, 0, gain, 0, 0, 0], true);
                    assert!(eq_render(&mut eq, wet.as_mut_ptr(), wet.len(), channels));
                }
                assert!((10. * (power(&wet) / dry).log10() - gain as f64).abs() < 0.1);
                if channels == 2 {
                    assert!(wet.iter().skip(1).step_by(2).all(|&x| x == 0));
                }
            }
        }
    }

    #[test]
    fn bypass_is_bit_exact_after_short_ramp() {
        let mut eq = Equalizer::new(48000);
        let mut pcm = [9876i16; 4096];
        unsafe {
            eq_configure(&mut eq, 48000, &[6; BANDS], true);
            assert!(eq_render(&mut eq, pcm.as_mut_ptr(), pcm.len(), 2));
            eq_configure(&mut eq, 48000, &[0; BANDS], false);
            pcm.fill(9876);
            assert!(!eq_render(&mut eq, pcm.as_mut_ptr(), pcm.len(), 2));
            assert!(pcm[1440..].iter().all(|&v| v == 9876));
        }
    }
}
