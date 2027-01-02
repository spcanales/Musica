//! The mobile entry points also expose beat analysis, mix timing and presets.
#[path = "../../src/audio/eq_dsp.rs"]
#[allow(dead_code)]
mod filters;
#[path = "../../android/native/mix.rs"]
mod mobile;
use filters::{soft_limit, Curve, Equalizer, BANDS};

struct Filter {
    eq: Equalizer,
    rate: u32,
    last: Option<u64>,
}

#[no_mangle]
pub extern "C" fn musica_filter_create(rate: u32) -> *mut std::ffi::c_void {
    Box::into_raw(Box::new(Filter {
        eq: Equalizer::new(rate),
        rate,
        last: None,
    }))
    .cast()
}

// The tap owns this filter from prepare to unprepare, on one audio thread.
#[no_mangle]
pub unsafe extern "C" fn musica_filter_free(filter: *mut std::ffi::c_void) {
    if !filter.is_null() {
        drop(Box::from_raw(filter.cast::<Filter>()));
    }
}

// C validates buffer lengths. Stereo may be planar or interleaved.
#[no_mangle]
pub unsafe extern "C" fn musica_process(
    state: *mut std::ffi::c_void,
    left: *mut f32,
    right: *mut f32,
    frames: usize,
    stride: usize,
    packed: u64,
    reset: bool,
) {
    let f = &mut *state.cast::<Filter>();
    if f.last != Some(packed) {
        let gains: [f32; BANDS] = std::array::from_fn(|i| ((packed >> (8 * i)) as i8) as f32);
        f.eq.set(Curve::from_db(gains, f.rate));
    }
    if reset || f.last.is_none() {
        f.eq.reset();
    }
    f.last = Some(packed);
    for i in 0..frames {
        let p = left.add(i * stride);
        let mut l = *p;
        let mut r = if right.is_null() {
            0.
        } else {
            *right.add(i * stride)
        };
        if !f.eq.process(&mut l, &mut r) {
            break;
        }
        *p = soft_limit(l);
        if !right.is_null() {
            *right.add(i * stride) = soft_limit(r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn planar_and_interleaved_match() {
        unsafe {
            let a = musica_filter_create(44100);
            let b = musica_filter_create(44100);
            let mut left = [0.1; 1024];
            let mut right = [-0.1; 1024];
            let mut stereo = [0.; 2048];
            for s in stereo.chunks_exact_mut(2) {
                s[0] = 0.1;
                s[1] = -0.1;
            }
            musica_process(a, left.as_mut_ptr(), right.as_mut_ptr(), 1024, 1, 6, true);
            musica_process(
                b,
                stereo.as_mut_ptr(),
                stereo.as_mut_ptr().add(1),
                1024,
                2,
                6,
                true,
            );
            assert!(left[1023] > 0.15);
            for i in 0..1024 {
                assert_eq!(left[i], stereo[2 * i]);
                assert_eq!(right[i], stereo[2 * i + 1]);
            }
            musica_filter_free(a);
            musica_filter_free(b);
        }
    }
}
