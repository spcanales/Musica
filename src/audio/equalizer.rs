//! Stereo master EQ. Design the filters on the UI thread and ramp them in the mixer.
use serde::{Deserialize, Serialize};

#[path = "eq_dsp.rs"]
mod dsp;
pub use dsp::*;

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

impl Curve {
    pub fn new(settings: Settings, rate: u32) -> Self {
        Self::from_db(
            if settings.enabled {
                settings.db
            } else {
                [0.; BANDS]
            },
            rate,
        )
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
