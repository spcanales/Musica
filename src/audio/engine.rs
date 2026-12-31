//! The audio output: two "decks" mixed together so one song can fade into the next.
//!
//! Crossfade rules come from the original `SongPlayer.performCrossfade`: 50 steps,
//! each `max(ms/50, 20)` ms long, outgoing volume cos(angle), incoming sin(angle),
//! and in DJ mode a low-pass sweep (20 kHz → 200 Hz) on the old song and a high-pass
//! sweep (2 kHz → 20 Hz) on the new one, shaped by a sigmoid.

use super::biquad::{exp_interpolate, sigmoid, Biquad, FilterType};
use super::{decode, equalizer};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub const CROSSFADE_STEPS: u32 = 50;
/// Steps 0..=50 each last one delay: 51 delays in all (performCrossfade$job$1 @0x0090).
pub const CROSSFADE_STEP_COUNT_INCL_START: u64 = 51;
pub const CROSSFADE_MIN_STEP_MS: u64 = 20;
pub const CF_LPF_START_HZ: f32 = 20000.0;
pub const CF_LPF_END_HZ: f32 = 200.0;
pub const CF_HPF_START_HZ: f32 = 2000.0;
pub const CF_HPF_END_HZ: f32 = 20.0;

/// How many seconds of decoded audio each deck keeps ready.
const BUFFER_SECONDS: usize = 3;
// Playlist lengths are often rounded to whole seconds. A failed transport
// is stronger evidence of truncation than a slightly inaccurate duration.
const STREAM_RETRIES: u8 = 2;
fn interrupted(position: u64, duration: u64, failed: bool) -> bool {
    if duration == 0 { return failed; }
    let tolerance = if failed || duration % 1000 != 0 { 150 } else { 1050 };
    duration.saturating_sub(position) > tolerance
}

struct Deck {
    generation: u64,
    first_output: Option<std::time::Instant>,
    buf: VecDeque<f32>,
    /// Frames played since `base_ms`.
    frames: u64,
    base_ms: u64,
    duration_ms: u64,
    eof: bool,
    volume: f32,
    /// Fixed loudness-matching gain for this file (1.0 = untouched); never changes while it plays.
    gain: f32,
    filter: Biquad,
    seek_to: Option<u64>,
    error: Option<String>,
}

impl Deck {
    fn position_ms(&self, rate: u32) -> u64 {
        self.base_ms + self.frames * 1000 / rate as u64
    }
    fn decoded_ms(&self, rate: u32) -> u64 {
        // The callback may drain the buffer while the network reconnects.
        // Resume *after* those samples, not at the audible playhead.
        self.base_ms + (self.frames + (self.buf.len() / 2) as u64) * 1000 / rate as u64
    }
    fn finished(&self) -> bool {
        self.eof && self.buf.is_empty() && self.seek_to.is_none()
    }
}

struct Fade {
    from: usize,
    to: usize,
    /// Frames per step: max(ms / 50, 20) ms.
    step_frames: u64,
    total_frames: u64,
    elapsed: u64,
    dj: bool,
    last_step: u32,
    schedule: Option<(u64,u64)>,
    /// Only stream mixes require decoded audio covering the overlap and a safety margin.
    reserve_frames: usize,
}

struct Mixer {
    rate: u32,
    decks: [Option<Deck>; 2],
    primary: usize,
    playing: bool,
    master: f32,
    eq: equalizer::Equalizer,
    fade: Option<Fade>,
    fade_done: bool,
    starved_frames: u64,
}

fn gains() -> &'static Mutex<std::collections::HashMap<String, f32>> {
    static G: std::sync::OnceLock<Mutex<std::collections::HashMap<String, f32>>> = std::sync::OnceLock::new();
    G.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

/// Remember the fixed gain a file is played with (set before it is loaded). Currently unused:
/// automatic video matching no longer swaps in the video's own sound (that fetch used to block
/// the song's start), so nothing measures a gain to set — kept for the day that swap is made to
/// happen in the background instead, without delaying playback.
#[allow(dead_code)]
pub fn set_path_gain(path: &str, gain: f32) {
    gains().lock().unwrap().insert(path.to_string(), gain.clamp(0.25, 2.0));
}

fn path_gain(path: &str) -> f32 {
    gains().lock().unwrap().get(path).copied().unwrap_or(1.0)
}

/// Keeps peaks from clipping without touching normal levels.
fn soft_limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.85 {
        x
    } else {
        x.signum() * (0.85 + 0.15 * ((a - 0.85) / 0.15).tanh())
    }
}

impl Mixer {
    fn render(&mut self, out: &mut [f32]) {
        if !self.playing {
            out.fill(0.0);
            return;
        }
        // `out` is interleaved stereo.
        for frame in out.chunks_mut(2) {
            let (mut l, mut r) = (0.0f32, 0.0f32);
            let mut decoded = false;
            if self.playing {
                self.step_fade();
                for slot in 0..2 {
                    // A scheduled deck can fill its buffer, but must not consume samples early.
                    if self.fade.as_ref().is_some_and(|f| f.to == slot && f.elapsed == 0) { continue; }
                    if let Some(d) = self.decks[slot].as_mut() {
                        if d.volume == 0.0 && self.fade.is_none() { continue; }
                        if d.seek_to.is_some() || d.buf.len() < 2 {
                            continue;
                        }
                        let mut a = d.buf.pop_front().unwrap_or(0.0);
                        let mut b = d.buf.pop_front().unwrap_or(0.0);
                        decoded = true;
                        d.frames += 1;
                        d.filter.process(&mut a, &mut b);
                        if d.gain != 1.0 {
                            a *= d.gain;
                            b *= d.gain;
                            if d.gain > 1.0 {
                                a = soft_limit(a);
                                b = soft_limit(b);
                            }
                        }
                        l += a * d.volume;
                        r += b * d.volume;
                    }
                }
            }
            if !decoded && self.decks[self.primary].as_ref().is_some_and(|d| d.frames > 0) {
                self.starved_frames += 1;
            }
            if self.eq.process(&mut l, &mut r) {
                // Smooth boosted peaks before final clipping, without changing the dry path.
                l = soft_limit(l * self.master);
                r = soft_limit(r * self.master);
            } else {
                l *= self.master;
                r *= self.master;
            }
            frame[0] = l.clamp(-1.0, 1.0);
            if frame.len() > 1 {
                frame[1] = r.clamp(-1.0, 1.0);
            }
        }
        // Mark the first callback that consumed samples, even with the app volume at zero.
        if let Some(d) = self.decks[self.primary].as_mut() {
            if d.frames > 0 && d.first_output.is_none() {
                d.first_output = Some(std::time::Instant::now());
            }
        }
    }

    fn step_fade(&mut self) {
        let Some(f) = self.fade.as_mut() else { return };
        if self.decks[f.to].as_ref().is_none_or(|d| d.finished()) {
            self.cancel_fade();
            return;
        }
        let incoming = self.decks[f.to].as_ref().unwrap();
        let available = incoming.buf.len() / 2;
        if available == 0 { return; }
        if let Some((start, end)) = f.schedule {
            let outgoing = self.decks[f.from].as_ref().unwrap();
            let pos = outgoing.position_ms(self.rate);
            if pos < start && !outgoing.finished() { return; }
            let fade_frames = (end - start).max(1) * self.rate as u64 / 1000;
            let remaining = if outgoing.eof {
                (outgoing.buf.len() / 2) as u64
            } else if outgoing.duration_ms > 0 {
                outgoing.duration_ms.saturating_sub(pos) * self.rate as u64 / 1000
            } else { u64::MAX };
            // Don't attenuate the original on the strength of a single packet.
            // Relax the threshold only at a real track boundary or EOF.
            if available < f.reserve_frames && !incoming.eof && remaining > fade_frames {
                return;
            }
            // A late stream still gets its fade instead of a 1 ms hard cut.
            f.total_frames = fade_frames.min(remaining).max(1);
            if incoming.eof {
                f.total_frames = f.total_frames.min((available / 2).max(1) as u64);
            }
            f.step_frames = (f.total_frames / CROSSFADE_STEPS as u64).max(1);
            f.schedule = None;
        }
        f.elapsed += 1;
        // Step k (0..=50) takes effect at k step-delays; after step 50 one more delay, then hand over.
        let step = ((f.elapsed - 1) / f.step_frames.max(1)).min(CROSSFADE_STEPS as u64) as u32;
        if step != f.last_step || f.elapsed == 1 {
            f.last_step = step;
            let progress = step as f32 / CROSSFADE_STEPS as f32;
            let angle = progress * std::f32::consts::FRAC_PI_2;
            let (from, to, dj) = (f.from, f.to, f.dj);
            if let Some(d) = self.decks[from].as_mut() {
                d.volume = angle.cos();
                if dj {
                    d.filter.set(FilterType::LowPass, exp_interpolate(CF_LPF_START_HZ, CF_LPF_END_HZ, sigmoid(progress)));
                }
            }
            if let Some(d) = self.decks[to].as_mut() {
                d.volume = angle.sin();
                if dj {
                    d.filter.set(FilterType::HighPass, exp_interpolate(CF_HPF_START_HZ, CF_HPF_END_HZ, sigmoid(progress)));
                }
            }
        }
        let f = self.fade.as_ref().unwrap();
        let from_gone = self.decks[f.from].as_ref().map(|d| d.finished()).unwrap_or(true);
        if f.elapsed >= f.total_frames || from_gone {
            self.finish_fade();
        }
    }

    fn cancel_fade(&mut self) {
        if let Some(f) = self.fade.take() {
            self.decks[f.to] = None;
            if let Some(d) = self.decks[f.from].as_mut() {
                d.volume = 1.0;
                d.filter.set_enabled(false);
            }
        }
    }

    fn finish_fade(&mut self) {
        if let Some(f) = self.fade.take() {
            self.decks[f.from] = None;
            if let Some(d) = self.decks[f.to].as_mut() {
                d.volume = 1.0;
                d.filter.set_enabled(false);
            }
            self.primary = f.to;
            self.fade_done = true;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub position_ms: u64,
    pub first_output: Option<std::time::Instant>,
    pub duration_ms: u64,
    pub playing: bool,
    pub loaded: bool,
    pub finished: bool,
    #[allow(dead_code)]
    pub buffering: bool,
    pub fading: bool,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct Engine {
    mixer: Arc<Mutex<Mixer>>,
    gen: Arc<AtomicU64>,
    pub device_name: String,
    stream: Arc<Mutex<Option<StreamHolder>>>,
    wake: Arc<std::sync::Condvar>,
}

struct StreamHolder(#[allow(dead_code)] cpal::Stream);
// CoreAudio start/stop calls are serialized. Never hold the mixer while calling either.
unsafe impl Send for StreamHolder {}

impl Engine {
    pub fn new() -> Engine {
        let host = cpal::default_host();
        let device = host.default_output_device();
        let config = device.as_ref().and_then(|d| d.default_output_config().ok());
        let rate = config.as_ref().map(|c| c.sample_rate().0).unwrap_or(48000);
        let mixer = Arc::new(Mutex::new(Mixer {
            rate,
            decks: [None, None],
            primary: 0,
            playing: false,
            master: 1.0,
            eq: equalizer::Equalizer::new(rate),
            fade: None,
            fade_done: false,
            starved_frames: 0,
        }));
        let mut device_name = "No sound device".to_string();
        let mut holder = None;
        if let (Some(dev), Some(cfg)) = (device, config) {
            device_name = dev.name().unwrap_or_else(|_| "This computer".into());
            if let Some(s) = build_stream(&dev, &cfg, mixer.clone()) {
                if s.play().is_ok() {
                    let _ = s.pause();
                    holder = Some(StreamHolder(s));
                }
            }
        }
        if holder.is_none() {
            // No sound card: keep time moving with a silent clock so playback still advances.
            let m = mixer.clone();
            thread::spawn(move || {
                let mut buf = vec![0.0f32; (rate as usize / 50) * 2];
                loop {
                    thread::sleep(Duration::from_millis(20));
                    m.lock().unwrap().render(&mut buf);
                }
            });
        }
        Engine { mixer, gen: Arc::new(AtomicU64::new(1)), device_name, stream: Arc::new(Mutex::new(holder)), wake: Arc::new(std::sync::Condvar::new()) }
    }

    pub fn rate(&self) -> u32 {
        self.mixer.lock().unwrap().rate
    }

    fn spawn_decoder(&self, slot: usize, path: String, start_ms: u64, duration_hint: u64, volume: f32, prepared: Option<Box<dyn decode::PcmSource>>) {
        let generation = self.gen.fetch_add(1, Ordering::SeqCst);
        // Bound memory even for long playlists. Only the incoming network deck
        // needs space for a full 12 s fade, beat offset and one second of headroom.
        let streaming = prepared.is_some();
        let seconds = if streaming && volume == 0.0 { 15 } else { BUFFER_SECONDS };
        let rate = self.rate();
        {
            let mut m = self.mixer.lock().unwrap();
            m.decks[slot] = Some(Deck {
                generation,
                first_output: None,
                buf: VecDeque::with_capacity(rate as usize * 2 * seconds),
                frames: 0,
                base_ms: start_ms,
                duration_ms: duration_hint,
                eof: false,
                volume,
                gain: path_gain(&path),
                filter: Biquad::new(rate),
                seek_to: None,
                error: None,
            });
        }
        let mixer = self.mixer.clone();
        let wake = self.wake.clone();
        thread::spawn(move || {
            let mut src = match prepared.map(Ok).unwrap_or_else(|| decode::open(&path, rate, start_ms)) {
                Ok(s) => s,
                Err(e) => {
                    let mut m = mixer.lock().unwrap();
                    if let Some(d) = m.decks[slot].as_mut().filter(|d| d.generation == generation) {
                        d.error = Some(e);
                        d.eof = true;
                    }
                    return;
                }
            };
            {
                let mut m = mixer.lock().unwrap();
                if let Some(d) = m.decks[slot].as_mut().filter(|d| d.generation == generation) {
                    let real = src.duration_ms();
                    if real > 0 {
                        d.duration_ms = real;
                    }
                }
            }
            let cap = rate as usize * 2 * seconds;
            let mut retries = 0;
            loop {
                // Check our deck still exists and whether it wants something.
                let want_seek = {
                    let mut m = mixer.lock().unwrap();
                    let playing = m.playing;
                    let Some(d) = m.decks[slot].as_mut().filter(|d| d.generation == generation) else { return };
                    if d.seek_to.is_none() && (d.eof || d.buf.len() + 8192 > cap) {
                        // Refill in batches. Pause, seek and track changes signal
                        // the condition variable without waiting for this timer.
                        let wait = if d.eof || !playing { 2000 } else { 120 };
                        drop(wake.wait_timeout(m, Duration::from_millis(wait)).unwrap());
                        continue;
                    }
                    d.seek_to.take()
                };
                if let Some(ms) = want_seek {
                    retries = 0;
                    let ok = src.seek(ms);
                    let mut m = mixer.lock().unwrap();
                    if let Some(d) = m.decks[slot].as_mut().filter(|d| d.generation == generation) {
                        if d.seek_to.is_some() { continue; }
                        d.buf.clear();
                        d.frames = 0;
                        d.base_ms = ms;
                        d.eof = false;
                        d.error = None;
                        if !ok && !streaming {
                            d.error = Some(crate::i18n::tr("Couldn't seek in this file.").into());
                            d.eof = true;
                        }
                    }
                    continue;
                }
                match src.next_chunk() {
                    Some(chunk) => {
                        let mut m = mixer.lock().unwrap();
                        let Some(d) = m.decks[slot].as_mut().filter(|d| d.generation == generation) else { return };
                        if d.seek_to.is_none() {
                            d.buf.extend(chunk);
                        }
                    }
                    None => {
                        let mut m = mixer.lock().unwrap();
                        let Some(d) = m.decks[slot].as_mut().filter(|d| d.generation == generation) else { return };
                        if d.seek_to.is_some() { continue; }
                        let resume = d.decoded_ms(rate);
                        if streaming && interrupted(resume, d.duration_ms, src.failed()) {
                            if retries < STREAM_RETRIES {
                                retries += 1;
                                drop(m);
                                eprintln!("[Musica] stream interrupted at {resume} ms, reconnect {retries}");
                                // This is the decoder worker, never the audio callback.
                                // Keep playing queued PCM. Recheck generation and seeks
                                // on the next iteration before accepting any samples.
                                if !src.reconnect(resume) {
                                    thread::sleep(Duration::from_millis(250));
                                }
                                continue;
                            }
                            d.error = Some(crate::i18n::tr("Stream interrupted. Press Play to retry.").into());
                        } else if !streaming && src.failed() {
                            d.error = Some(crate::i18n::tr("Couldn't decode the audio file.").into());
                        }
                        d.eof = true;
                    }
                }
            }
        });
    }

    /// Replace whatever plays with this file.
    pub fn load(&self, path: &str, start_ms: u64, duration_hint: u64, autoplay: bool) {
        self.load_prepared(path,start_ms,duration_hint,autoplay,None);
    }

    pub fn load_prepared(&self, path: &str, start_ms: u64, duration_hint: u64, autoplay: bool, prepared: Option<Box<dyn decode::PcmSource>>) {
        let slot = {
            let mut m = self.mixer.lock().unwrap();
            m.fade = None;
            m.fade_done = false;
            m.decks = [None, None];
            m.primary = 0;
            m.starved_frames = 0;
            m.eq.reset();
            m.playing = autoplay;
            0
        };
        self.spawn_decoder(slot, path.to_string(), start_ms, duration_hint, 1.0, prepared);
        self.set_playing(autoplay);
    }

    /// Start the next song on the other deck and fade into it over `effective_ms`.
    pub fn crossfade_to(&self, path: &str, duration_hint: u64, effective_ms: u64, dj: bool) {
        self.crossfade_prepared(path, duration_hint, effective_ms, dj, None, None);
    }

    pub fn crossfade_prepared(&self, path: &str, duration_hint: u64, effective_ms: u64,
        dj: bool, schedule: Option<(u64,u64)>, source: Option<Box<dyn decode::PcmSource>>) {
        let (to, rate) = {
            let m = self.mixer.lock().unwrap();
            (1 - m.primary, m.rate)
        };
        let reserve_frames = match schedule {
            Some((start, end)) if source.is_some() => {
                (end.saturating_sub(start) + 1000).min(14_000) as usize * rate as usize / 1000
            }
            _ => 0,
        };
        self.spawn_decoder(to, path.to_string(), 0, duration_hint, 0.0, source);
        let step_ms = (effective_ms / CROSSFADE_STEPS as u64).max(CROSSFADE_MIN_STEP_MS);
        let total_ms = step_ms * CROSSFADE_STEP_COUNT_INCL_START;
        let mut m = self.mixer.lock().unwrap();
        let from = m.primary;
        if dj {
            if let Some(d) = m.decks[from].as_mut() {
                d.filter.set(FilterType::LowPass, CF_LPF_START_HZ);
                d.filter.set_enabled(true);
            }
            if let Some(d) = m.decks[to].as_mut() {
                d.filter.set(FilterType::HighPass, CF_HPF_START_HZ);
                d.filter.set_enabled(true);
            }
        }
        m.fade = Some(Fade { from, to, step_frames: step_ms * rate as u64 / 1000, total_frames: total_ms * rate as u64 / 1000, elapsed: 0, dj, last_step: 0, schedule, reserve_frames });
        m.fade_done = false;
        m.playing = true;
    }

    pub fn cancel_fade(&self) {
        self.mixer.lock().unwrap().cancel_fade();
        self.wake.notify_all();
    }

    /// Frames without decoded samples since the previous handover, reported once per fade.
    pub fn take_fade_done(&self) -> Option<u64> {
        let mut m = self.mixer.lock().unwrap();
        if !std::mem::take(&mut m.fade_done) { return None; }
        Some(std::mem::take(&mut m.starved_frames))
    }

    pub fn set_playing(&self, playing: bool) {
        self.mixer.lock().unwrap().playing = playing;
        self.wake.notify_all();
        if let Some(stream) = self.stream.lock().unwrap().as_ref() {
            if playing {
                if let Err(err) = stream.0.play() { eprintln!("CoreAudio: {err}"); }
            } else {
                let _ = stream.0.pause();
            }
        }
    }

    pub fn stop(&self) {
        let mut m = self.mixer.lock().unwrap();
        m.decks = [None, None];
        m.fade_done = false;
        m.fade = None;
        m.playing = false;
        drop(m);
        self.set_playing(false);
    }

    pub fn seek(&self, ms: u64) {
        let mut m = self.mixer.lock().unwrap();
        if m.fade.is_some() {
            drop(m);
            self.cancel_fade();
            m = self.mixer.lock().unwrap();
        }
        m.eq.reset();
        let p = m.primary;
        if let Some(d) = m.decks[p].as_mut() {
            d.seek_to = Some(ms);
            d.buf.clear();
            d.base_ms = ms;
            d.frames = 0;
            d.eof = false;
            d.error = None;
        }
        self.wake.notify_all();
    }

    pub fn set_equalizer(&self, settings: equalizer::Settings) {
        let curve = equalizer::Curve::new(settings, self.rate());
        let mut m = self.mixer.lock().unwrap();
        m.eq.set(curve);
        if !m.playing {
            m.eq.reset();
        }
    }

    pub fn set_volume(&self, v: f32) {
        self.mixer.lock().unwrap().master = v.clamp(0.0, 1.0);
    }

    pub fn status(&self) -> Status {
        let m = self.mixer.lock().unwrap();
        let rate = m.rate;
        match m.decks[m.primary].as_ref() {
            Some(d) => Status {
                first_output: d.first_output,
                position_ms: d.position_ms(rate).min(if d.duration_ms > 0 { d.duration_ms } else { u64::MAX }),
                duration_ms: d.duration_ms,
                playing: m.playing,
                loaded: true,
                finished: d.finished(),
                buffering: !d.eof && d.buf.len() < 2,
                fading: m.fade.is_some(),
                error: d.error.clone(),
            },
            None => Status { playing: m.playing, ..Default::default() },
        }
    }
}

fn build_stream(dev: &cpal::Device, cfg: &cpal::SupportedStreamConfig, mixer: Arc<Mutex<Mixer>>) -> Option<cpal::Stream> {
    let channels = cfg.channels() as usize;
    let config: cpal::StreamConfig = cfg.clone().into();
    let err = |e| eprintln!("audio stream error: {e}");
    let mut scratch: Vec<f32> = Vec::new();
    macro_rules! stream {
        ($t:ty, $conv:expr) => {{
            dev.build_output_stream(
                &config,
                move |data: &mut [$t], _| {
                    let frames = data.len() / channels;
                    scratch.resize(frames * 2, 0.0);
                    match mixer.lock() {
                        Ok(mut m) => m.render(&mut scratch),
                        Err(_) => scratch.iter_mut().for_each(|s| *s = 0.0),
                    }
                    for (i, frame) in data.chunks_mut(channels).enumerate() {
                        let l = scratch[i * 2];
                        let r = scratch[i * 2 + 1];
                        for (c, s) in frame.iter_mut().enumerate() {
                            let v = if c % 2 == 0 { l } else { r };
                            *s = $conv(v);
                        }
                    }
                },
                err,
                None,
            )
            .ok()
        }};
    }
    // Native stereo float on macOS: write directly into CoreAudio's buffer.
    if channels == 2 && cfg.sample_format() == cpal::SampleFormat::F32 {
        return dev.build_output_stream(&config, move |data: &mut [f32], _| {
            match mixer.lock() {
                Ok(mut m) => m.render(data),
                Err(_) => data.fill(0.0),
            }
        }, err, None).ok();
    }
    match cfg.sample_format() {
        cpal::SampleFormat::F32 => stream!(f32, |v: f32| v),
        cpal::SampleFormat::I16 => stream!(i16, |v: f32| (v * i16::MAX as f32) as i16),
        cpal::SampleFormat::U16 => stream!(u16, |v: f32| ((v * 0.5 + 0.5) * u16::MAX as f32) as u16),
        cpal::SampleFormat::I32 => stream!(i32, |v: f32| (v as f64 * i32::MAX as f64) as i32),
        _ => None,
    }
}
#[cfg(test)]
mod dj_tests {
    use super::*;
    const RATE: u32 = 44100;

    fn deck(level: f32, volume: f32) -> Deck {
        Deck {
            generation: 1,
            first_output: None,
            buf: VecDeque::from(vec![level; RATE as usize * 6]),
            frames: 0,
            base_ms: 0,
            duration_ms: 3000,
            eof: false,
            volume,
            gain: 1.,
            filter: Biquad::new(RATE),
            seek_to: None,
            error: None,
        }
    }
    fn mixer() -> Mixer {
        Mixer {
            rate: RATE,
            decks: [Some(deck(0.5, 1.)), Some(deck(0.25, 0.))],
            primary: 0,
            playing: true,
            master: 1.,
            eq: equalizer::Equalizer::new(RATE),
            fade: Some(Fade {
                from: 0,
                to: 1,
                elapsed: 0,
                total_frames: 0,
                step_frames: 0,
                dj: false,
                last_step: 0,
                schedule: Some((1000, 2000)),
                reserve_frames: 0,
            }),
            fade_done: false,
            starved_frames: 0,
        }
    }
    #[test]
    fn stream_end_tolerates_rounding_but_not_truncation_or_pipe_failure() {
        assert!(!interrupted(179_100, 180_000, false));
        assert!(interrupted(178_500, 180_000, false));
        assert!(interrupted(179_900, 180_400, false));
        assert!(interrupted(179_500, 180_000, true));
        assert!(!interrupted(180_000, 180_000, true));
        assert!(!interrupted(181_000, 180_000, false));
        assert!(!interrupted(42_000, 0, false));
        assert!(interrupted(42_000, 0, true));
        assert!(interrupted(179_000, 180_000, true));
        assert!(interrupted(135_000, 180_000, false));
    }

    #[test]
    fn reconnect_position_includes_seek_and_unplayed_pcm_exactly_once() {
        let mut m = mixer();
        m.cancel_fade();
        m.decks[0].as_mut().unwrap().base_ms = 18_000;
        for _ in 0..100 {
            m.render(&mut [0.; 1024]);
            let deck = m.decks[0].as_ref().unwrap();
            assert_eq!(deck.decoded_ms(RATE), 21_000);
            assert!(!deck.finished());
        }
    }
    #[test]
    fn dj_enters_on_time_and_overlaps() {
        let mut m = mixer();
        let mut second = vec![0.; RATE as usize * 2];
        m.render(&mut second);
        assert_eq!(m.decks[1].as_ref().unwrap().frames, 0);
        assert!(second.iter().all(|&x| x == 0.5));
        m.render(&mut second);
        assert!(second[RATE as usize] > 0.51);
        assert!(m.fade_done);
        assert_eq!(m.primary, 1);
        assert_eq!(m.decks[1].as_ref().unwrap().frames, RATE as u64);
    }
    #[test]
    fn pause_then_disable_dj_restores_original_deck() {
        let mut m = mixer();
        m.render(&mut vec![0.; RATE as usize * 3]);
        m.playing = false;
        let pos = m.decks[0].as_ref().unwrap().frames;
        let mut block = [0.; 1024];
        m.render(&mut block);
        assert_eq!(m.decks[0].as_ref().unwrap().frames, pos);
        m.cancel_fade();
        m.playing = true;
        m.render(&mut block);
        assert!(block.iter().all(|&x| x == 0.5));
        assert!(!m.fade_done && m.fade.is_none() && m.decks[1].is_none());
    }

    #[test]
    fn first_packet_then_stall_does_not_fade_out_or_consume_the_packet() {
        let mut m = mixer();
        m.decks[0].as_mut().unwrap().duration_ms = 6000;
        m.decks[0].as_mut().unwrap().buf.resize(RATE as usize * 12, 0.5);
        m.fade.as_mut().unwrap().reserve_frames = 2 * RATE as usize;
        m.decks[1].as_mut().unwrap().buf.truncate(4096);
        let mut out = vec![0.; RATE as usize * 5];
        m.render(&mut out);
        assert!(out.iter().all(|&x| x == 0.5));
        assert_eq!(m.decks[1].as_ref().unwrap().frames, 0);
        m.decks[1].as_mut().unwrap().buf.resize(RATE as usize * 4, 0.25);
        let mut overlap = vec![0.; RATE as usize * 2];
        m.render(&mut overlap);
        assert!(overlap[RATE as usize] > 0.51);
        assert_eq!(m.primary, 1);
        assert_eq!(m.starved_frames, 0);
    }

    #[test]
    fn short_track_does_not_wait_for_impossible_reserve() {
        let mut m = mixer();
        m.fade.as_mut().unwrap().reserve_frames = 4 * RATE as usize;
        m.decks[1].as_mut().unwrap().eof = true;
        m.render(&mut vec![0.; RATE as usize * 4]);
        assert_eq!(m.primary, 1);
        assert_eq!(m.starved_frames, 0);
    }
}
