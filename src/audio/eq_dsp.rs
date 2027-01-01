//! Stereo filters, presets and peak protection shared by desktop and Android.
pub const BANDS: usize = 7;
pub const HZ: [u32; BANDS] = [90, 180, 400, 1000, 2500, 5500, 10000];
pub const LIMIT: f32 = 12.;

pub const PRESETS: [(&str, [f32; BANDS]); 8] = [
    ("Rock", [4., 2., -2., -1., 2., 4., 3.]),
    ("Hip hop", [6., 4., 1., 0., 2., 1., 3.]),
    ("House", [5., 3., -2., -2., 1., 3., 5.]),
    ("Pop", [1., 2., 1., 3., 3., 1., 2.]),
    ("Jazz", [3., 1., -1., 1., 0., 2., 3.]),
    ("Clásica", [2., 1., 0., -1., 0., 2., 3.]),
    ("Acústica", [1., 0., 2., 2., 1., 3., 1.]),
    ("Voz", [-5., -3., -1., 2., 4., 2., 0.]),
];

/// Keeps peaks from clipping without touching normal levels.
pub fn soft_limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.85 {
        x
    } else {
        x.signum() * (0.85 + 0.15 * ((a - 0.85) / 0.15).tanh())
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
    pub fn from_db(gains: [f32; BANDS], rate: u32) -> Self {
        let active = gains.iter().any(|&x| x != 0.);
        let filters = std::array::from_fn(|i| {
            let db = if active {
                gains[i].clamp(-LIMIT, LIMIT)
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
        let target = Curve::from_db([0.; BANDS], rate);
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
