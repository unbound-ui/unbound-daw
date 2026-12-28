use std::f64::consts::TAU;

use crate::nodes::NoteSource;
use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

const DRUM_MAX_VOICES: usize = 16;

const HASH_KICK_DECAY_MS: u64 = param_key_hash("kick_decay_ms");
const HASH_KICK_PITCH_HZ: u64 = param_key_hash("kick_pitch_hz");
const HASH_SNARE_TONE: u64 = param_key_hash("snare_tone");
const HASH_SNARE_DECAY_MS: u64 = param_key_hash("snare_decay_ms");
const HASH_HAT_DECAY_MS: u64 = param_key_hash("hat_decay_ms");
const HASH_TOM_TUNE_HZ: u64 = param_key_hash("tom_tune_hz");
const HASH_GAIN: u64 = param_key_hash("gain");

#[derive(Debug, Clone, Copy)]
pub struct DrumKitParams {
    pub kick_decay_ms: f64,
    pub kick_pitch_hz: f64,
    pub snare_tone: f64,
    pub snare_decay_ms: f64,
    pub hat_decay_ms: f64,
    pub tom_tune_hz: f64,
    pub gain: f64,
}

impl Default for DrumKitParams {
    fn default() -> Self {
        Self {
            kick_decay_ms: 240.0,
            kick_pitch_hz: 46.0,
            snare_tone: 0.65,
            snare_decay_ms: 140.0,
            hat_decay_ms: 180.0,
            tom_tune_hz: 110.0,
            gain: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DrumPiece {
    Kick,
    Snare,
    Clap,
    ClosedHat,
    OpenHat,
    LowTom,
    MidTom,
    HighTom,
    Rim,
    Ride,
}

#[derive(Debug, Clone, Copy)]
struct DrumVoice {
    active: bool,
    piece: DrumPiece,
    velocity_gain: f64,
    age_samples: u64,
    phase_a: f64,
    phase_b: f64,
    phase_c: f64,
    hp_prev_in: f64,
    hp_prev_out: f64,
    hard_fade_left: usize,
    hard_fade_total: usize,
    trigger_order: u64,
}

impl DrumVoice {
    const fn idle() -> Self {
        Self {
            active: false,
            piece: DrumPiece::Kick,
            velocity_gain: 0.0,
            age_samples: 0,
            phase_a: 0.0,
            phase_b: 0.0,
            phase_c: 0.0,
            hp_prev_in: 0.0,
            hp_prev_out: 0.0,
            hard_fade_left: 0,
            hard_fade_total: 0,
            trigger_order: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DrumKit {
    params: DrumKitParams,
    sample_rate_hz: f64,
    rng: DeterministicRng,
    voices: [DrumVoice; DRUM_MAX_VOICES],
    trigger_counter: u64,
    gain_smoother: ParamSmoother,
}

impl DrumKit {
    pub fn new(params: DrumKitParams, sample_rate_hz: f64, seed: RenderSeed, salt: u64) -> Self {
        let gain_smoother = ParamSmoother::new(params.gain.clamp(0.0, 2.0), 8.0, sample_rate_hz);
        Self {
            params,
            sample_rate_hz,
            rng: DeterministicRng::derive(seed, salt),
            voices: [DrumVoice::idle(); DRUM_MAX_VOICES],
            trigger_counter: 0,
            gain_smoother,
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_KICK_DECAY_MS => {
                self.params.kick_decay_ms = value.clamp(30.0, 1000.0);
                true
            }
            HASH_KICK_PITCH_HZ => {
                self.params.kick_pitch_hz = value.clamp(28.0, 120.0);
                true
            }
            HASH_SNARE_TONE => {
                self.params.snare_tone = value.clamp(0.0, 1.0);
                true
            }
            HASH_SNARE_DECAY_MS => {
                self.params.snare_decay_ms = value.clamp(30.0, 600.0);
                true
            }
            HASH_HAT_DECAY_MS => {
                self.params.hat_decay_ms = value.clamp(10.0, 800.0);
                true
            }
            HASH_TOM_TUNE_HZ => {
                self.params.tom_tune_hz = value.clamp(55.0, 260.0);
                true
            }
            HASH_GAIN => {
                let clamped = value.clamp(0.0, 2.0);
                self.params.gain = clamped;
                self.gain_smoother.set_target(clamped);
                true
            }
            _ => false,
        }
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, _source: NoteSource) {
        let piece = map_pitch_to_piece(pitch);
        if piece == DrumPiece::ClosedHat {
            for voice in &mut self.voices {
                if voice.active && voice.piece == DrumPiece::OpenHat {
                    voice.hard_fade_left = 32;
                    voice.hard_fade_total = 32;
                }
            }
        }
        let slot = self.select_slot();
        self.trigger_counter = self.trigger_counter.wrapping_add(1);
        self.voices[slot] = DrumVoice {
            active: true,
            piece,
            velocity_gain: f64::from(velocity) / 127.0,
            age_samples: 0,
            phase_a: 0.0,
            phase_b: 0.0,
            phase_c: 0.0,
            hp_prev_in: 0.0,
            hp_prev_out: 0.0,
            hard_fade_left: 0,
            hard_fade_total: 0,
            trigger_order: self.trigger_counter,
        };
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    pub fn all_notes_off(&mut self) {
        self.hard_fade(64);
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        let frames = fade_frames.max(1);
        for voice in &mut self.voices {
            if voice.active {
                voice.hard_fade_left = frames;
                voice.hard_fade_total = frames;
            }
        }
    }

    pub fn render_range(
        &mut self,
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
    ) {
        out_l[start..end].fill(0.0);
        out_r[start..end].fill(0.0);

        let sr = self.sample_rate_hz;
        let kick_decay_s = self.params.kick_decay_ms.clamp(30.0, 1000.0) * 0.001;
        let kick_pitch_hz = self.params.kick_pitch_hz.clamp(28.0, 120.0);
        let snare_decay_s = self.params.snare_decay_ms.clamp(30.0, 600.0) * 0.001;
        let hat_decay_s = self.params.hat_decay_ms.clamp(10.0, 800.0) * 0.001;
        let tom_base_hz = self.params.tom_tune_hz.clamp(55.0, 260.0);
        let snare_tone = self.params.snare_tone.clamp(0.0, 1.0);

        let mut gain_buf = [0.0_f64; BLOCK_FRAMES];
        for sample_gain in &mut gain_buf[start..end] {
            *sample_gain = self.gain_smoother.next() * 0.65;
        }

        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }
            for i in start..end {
                if !voice.active {
                    break;
                }
                let t = (voice.age_samples as f64) / sr;
                let (sample_l, sample_r, alive) = match voice.piece {
                    DrumPiece::Kick => {
                        let env = (-t / (kick_decay_s * 0.45)).exp();
                        let freq = kick_pitch_hz + 130.0 * (-t / 0.025).exp();
                        voice.phase_a = (voice.phase_a + freq / sr).fract();
                        let body = (TAU * voice.phase_a).sin();
                        let click = (-t / 0.003).exp() * (TAU * 1200.0 * t).sin() * 0.3;
                        let s = (body + click) * env;
                        (s, s, env > 1e-4)
                    }
                    DrumPiece::Snare => {
                        let body_env = (-t / (snare_decay_s * 0.5)).exp();
                        let noise_env = (-t / snare_decay_s).exp();
                        voice.phase_a = (voice.phase_a + 185.0 / sr).fract();
                        let body = (TAU * voice.phase_a).sin() * body_env * 0.55;
                        let white = self.rng.next_f64_bipolar();
                        let hp =
                            highpass_1p(white, &mut voice.hp_prev_in, &mut voice.hp_prev_out, 0.72);
                        let noise = hp * noise_env * (0.45 + 0.55 * snare_tone);
                        let s = body + noise;
                        (s * 0.98, s * 1.02, noise_env > 1e-4)
                    }
                    DrumPiece::Clap => {
                        let burst_env = if t < 0.010 {
                            (-t / 0.004).exp()
                        } else if t < 0.020 {
                            (-(t - 0.010) / 0.004).exp()
                        } else if t < 0.030 {
                            (-(t - 0.020) / 0.004).exp()
                        } else {
                            (-(t - 0.030) / 0.120).exp() * 0.85
                        };
                        let white = self.rng.next_f64_bipolar();
                        let hp =
                            highpass_1p(white, &mut voice.hp_prev_in, &mut voice.hp_prev_out, 0.80);
                        let s = hp * burst_env * 0.9;
                        (s * 1.04, s * 0.96, t < 0.6 && burst_env > 1e-4)
                    }
                    DrumPiece::ClosedHat | DrumPiece::OpenHat => {
                        let decay_s = if voice.piece == DrumPiece::ClosedHat {
                            (hat_decay_s * 0.25).max(0.015)
                        } else {
                            hat_decay_s
                        };
                        let env = (-t / (decay_s * 0.45)).exp();
                        voice.phase_a = (voice.phase_a + 3_520.0 / sr).fract();
                        voice.phase_b = (voice.phase_b + 5_380.0 / sr).fract();
                        let metal = (if voice.phase_a < 0.5 { 1.0 } else { -1.0 }) * 0.25
                            + (if voice.phase_b < 0.5 { 1.0 } else { -1.0 }) * 0.25;
                        let white = self.rng.next_f64_bipolar();
                        let hp = highpass_1p(
                            white * 0.75 + metal * 0.4,
                            &mut voice.hp_prev_in,
                            &mut voice.hp_prev_out,
                            0.88,
                        );
                        let s = hp * env * 0.6;
                        (s * 0.95, s * 1.05, env > 1e-4)
                    }
                    DrumPiece::LowTom | DrumPiece::MidTom | DrumPiece::HighTom => {
                        let (ratio, pan_l, pan_r) = match voice.piece {
                            DrumPiece::LowTom => (0.85, 1.08, 0.92),
                            DrumPiece::MidTom => (1.15, 1.0, 1.0),
                            _ => (1.50, 0.92, 1.08),
                        };
                        let env = (-t / 0.175).exp();
                        let freq = tom_base_hz * ratio * (1.0 + 0.65 * (-t / 0.032).exp());
                        voice.phase_a = (voice.phase_a + freq / sr).fract();
                        voice.phase_b = (voice.phase_b + (freq * 1.52) / sr).fract();
                        let body = (TAU * voice.phase_a).sin() * 0.85
                            + (TAU * voice.phase_b).sin() * 0.18 * (-t / 0.045).exp();
                        let attack_click = (-t / 0.004).exp() * self.rng.next_f64_bipolar() * 0.16;
                        let s = (body + attack_click) * env * 0.85;
                        (s * pan_l, s * pan_r, env > 1e-4)
                    }
                    DrumPiece::Rim => {
                        let env = (-t / 0.022).exp();
                        voice.phase_a = (voice.phase_a + 1_680.0 / sr).fract();
                        voice.phase_b = (voice.phase_b + 465.0 / sr).fract();
                        let knock =
                            (TAU * voice.phase_a).sin() * 0.55 + (TAU * voice.phase_b).sin() * 0.45;
                        let white = self.rng.next_f64_bipolar();
                        let hp =
                            highpass_1p(white, &mut voice.hp_prev_in, &mut voice.hp_prev_out, 0.78);
                        let s = (knock * 0.8 + hp * 0.25) * env * 0.85;
                        (s * 0.94, s * 1.06, env > 1e-4)
                    }
                    DrumPiece::Ride => {
                        let decay_s = (hat_decay_s * 2.2).clamp(0.18, 1.2);
                        let env = (-t / decay_s).exp();
                        let ping_env = (-t / 0.085).exp();
                        voice.phase_a = (voice.phase_a + 2_840.0 / sr).fract();
                        voice.phase_b = (voice.phase_b + 4_190.0 / sr).fract();
                        voice.phase_c = (voice.phase_c + 6_310.0 / sr).fract();
                        let bell = (TAU * voice.phase_a).sin() * ping_env * 0.4;
                        let shimmer = (if voice.phase_b < 0.5 { 1.0 } else { -1.0 }) * 0.18
                            + (if voice.phase_c < 0.5 { 1.0 } else { -1.0 }) * 0.16;
                        let white = self.rng.next_f64_bipolar();
                        let hp = highpass_1p(
                            white * 0.5 + shimmer,
                            &mut voice.hp_prev_in,
                            &mut voice.hp_prev_out,
                            0.85,
                        );
                        let s = (bell + hp * 0.55) * env * 0.65;
                        (s * 0.90, s * 1.10, env > 1e-4)
                    }
                };

                let fade_mul = if voice.hard_fade_left > 0 {
                    let mul = (voice.hard_fade_left as f64) / (voice.hard_fade_total.max(1) as f64);
                    voice.hard_fade_left -= 1;
                    if voice.hard_fade_left == 0 {
                        voice.active = false;
                    }
                    mul
                } else {
                    1.0
                };

                let amp = voice.velocity_gain * gain_buf[i] * fade_mul;
                out_l[i] += sample_l * amp;
                out_r[i] += sample_r * amp;
                voice.age_samples += 1;

                if !alive {
                    voice.active = false;
                }
            }
        }
    }

    fn select_slot(&self) -> usize {
        if let Some((idx, _)) = self.voices.iter().enumerate().find(|(_, v)| !v.active) {
            return idx;
        }
        self.voices
            .iter()
            .enumerate()
            .min_by_key(|(_, v)| v.trigger_order)
            .map_or(0, |(idx, _)| idx)
    }
}

fn highpass_1p(input: f64, prev_in: &mut f64, prev_out: &mut f64, r: f64) -> f64 {
    let out = flush_denormal(input - *prev_in + r * *prev_out);
    *prev_in = input;
    *prev_out = out;
    out
}

fn map_pitch_to_piece(pitch: u8) -> DrumPiece {
    match pitch {
        35 | 36 => DrumPiece::Kick,
        37 => DrumPiece::Rim,
        38 | 40 => DrumPiece::Snare,
        39 => DrumPiece::Clap,
        41 | 43 => DrumPiece::LowTom,
        42 | 44 => DrumPiece::ClosedHat,
        45 | 47 => DrumPiece::MidTom,
        46 => DrumPiece::OpenHat,
        48 | 50 => DrumPiece::HighTom,
        51 | 53 | 59 => DrumPiece::Ride,
        other => match other % 8 {
            0 => DrumPiece::Kick,
            1 => DrumPiece::Snare,
            2 => DrumPiece::Clap,
            3 => DrumPiece::ClosedHat,
            4 => DrumPiece::OpenHat,
            5 => DrumPiece::LowTom,
            6 => DrumPiece::Rim,
            _ => DrumPiece::Ride,
        },
    }
}
