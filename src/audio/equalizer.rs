//! Stereo master EQ. Design the filters on the UI thread and ramp them in the mixer.
use serde::{Deserialize, Serialize};

pub const BANDS: usize = 7;
pub const HZ: [u32; BANDS] = [90, 180, 400, 1000, 2500, 5500, 10000];
pub const LIMIT: f32 = 12.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub db: [f32; BANDS],
}

impl Settings {
    pub fn active(self) -> bool {
        self.enabled && self.db.iter().any(|&x| x != 0.)
    }
}

// Normalized [b0, b1, b2, a1, a2] in direct form I. The input/output histories
// remain meaningful as the coefficients change. Shelves at the two ends cover
// sub-bass and the top octave. See https://www.w3.org/TR/audio-eq-cookbook/
type Coeff = [f64; 5];

pub struct Curve {
    filters: [Coeff; BANDS],
    active: bool,
}

impl Curve {
    pub fn new(settings: Settings, rate: u32) -> Self {
        let active = settings.active();
        let filters = std::array::from_fn(|i| {
            let db = if active {
                settings.db[i].clamp(-LIMIT, LIMIT)
            } else {
                0.
            };
            let freq = HZ[i] as f64 / rate as f64;
            if freq >= 0.49 {
                return [1., 0., 0., 0., 0.];
            }
            let a = 10_f64.powf(db as f64 / 40.);
            let (s, c) = (std::f64::consts::TAU * freq).sin_cos();
            let (b0, b1, b2, a0, a1, a2) = if i == 0 || i == BANDS - 1 {
                let sign = if i == 0 { 1. } else { -1. };
                let (p, m) = (a + 1., a - 1.);
                let root = (2. * a).sqrt() * s;
                let x = p - sign * m * c;
                let y = p + sign * m * c;
                (
                    a * (x + root),
                    2. * a * (sign * m - p * c),
                    a * (x - root),
                    y + root,
                    -2. * (sign * m + p * c),
                    y - root,
                )
            } else {
                let alpha = s / (2. * 1.1);
                (
                    1. + alpha * a,
                    -2. * c,
                    1. - alpha * a,
                    1. + alpha / a,
                    -2. * c,
                    1. - alpha / a,
                )
            };
            [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0]
        });
        Self { filters, active }
    }
}

#[derive(Default, Clone, Copy)]
struct State {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}
impl State {
    #[inline]
    fn tick(&mut self, x: f64, [b0, b1, b2, a1, a2]: Coeff) -> f64 {
        let y = b0 * x + b1 * self.x1 + b2 * self.x2 - a1 * self.y1 - a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

pub struct Equalizer {
    current: [Coeff; BANDS],
    target: Curve,
    state: [[State; 2]; BANDS],
    ramp: u32,
    remaining: u32,
}

impl Equalizer {
    pub fn new(rate: u32) -> Self {
        let target = Curve::new(Settings::default(), rate);
        Self {
            current: target.filters,
            target,
            state: Default::default(),
            ramp: (rate * 15 / 1000).max(1),
            remaining: 0,
        }
    }

    pub fn set(&mut self, curve: Curve) {
        self.target = curve;
        self.remaining = self.ramp;
    }

    // Never smear a previous track or a pre-seek sample into a fresh start.
    pub fn reset(&mut self) {
        self.current = self.target.filters;
        self.remaining = 0;
        self.state = Default::default();
    }

    #[inline]
    pub fn process(&mut self, l: &mut f32, r: &mut f32) -> bool {
        if self.remaining > 0 {
            let step = 1. / self.remaining as f64;
            for (now, end) in self.current.iter_mut().zip(&self.target.filters) {
                for (x, y) in now.iter_mut().zip(end) {
                    *x += (y - *x) * step;
                }
            }
            self.remaining -= 1;
            if self.remaining == 0 && !self.target.active {
                self.reset();
                return false;
            }
        } else if !self.target.active {
            return false;
        }
        let (mut a, mut b) = (*l as f64, *r as f64);
        for (state, coeff) in self.state.iter_mut().zip(&self.current) {
            a = state[0].tick(a, *coeff);
            b = state[1].tick(b, *coeff);
        }
        *l = a as f32;
        *r = b as f32;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gain(rate: u32, band: usize, db: f32, hz: f32) -> f32 {
        let mut eq = Equalizer::new(rate);
        let mut setting = Settings {
            enabled: true,
            ..Default::default()
        };
        setting.db[band] = db;
        eq.set(Curve::new(setting, rate));
        let mut power = 0.;
        for n in 0..rate {
            let mut l = (std::f32::consts::TAU * hz * n as f32 / rate as f32).sin();
            let mut r = 0.;
            eq.process(&mut l, &mut r);
            assert_eq!(r, 0.);
            if n >= rate / 2 {
                power += l * l;
            }
        }
        10. * (power * 4. / rate as f32).log10()
    }

    #[test]
    fn shelves_and_midrange_are_selective() {
        for rate in [44100, 48000] {
            for (band, hz, other) in [(0, 32., 2000.), (3, 1000., 40.), (6, 17000., 100.)] {
                for db in [-6., 6.] {
                    assert!((gain(rate, band, db, hz) - db).abs() < 0.6);
                    assert!(gain(rate, band, db, other).abs() < 0.15);
                }
            }
        }
    }

    #[test]
    fn rapid_changes_and_bypass_are_stable() {
        for rate in [8000, 44100, 96000] {
            let mut eq = Equalizer::new(rate);
            for n in 0..20000 {
                if n % 321 == 0 {
                    eq.set(Curve::new(
                        Settings {
                            enabled: true,
                            db: [if n % 2 == 0 { LIMIT } else { -LIMIT }; BANDS],
                        },
                        rate,
                    ));
                }
                let (mut l, mut r) = (0.2, -0.2);
                eq.process(&mut l, &mut r);
                assert!(l.abs() < 8. && r == -l);
            }
            eq.set(Curve::new(Settings::default(), rate));
            for _ in 0..rate / 50 {
                let (mut l, mut r) = (0., 0.);
                eq.process(&mut l, &mut r);
            }
            let (mut l, mut r) = (0.33, 0.78);
            assert!(!eq.process(&mut l, &mut r));
            assert_eq!((l, r), (0.33, 0.78));
        }
    }
}
