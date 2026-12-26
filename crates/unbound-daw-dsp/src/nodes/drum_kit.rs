use std::f64::consts::TAU;

use crate::nodes::NoteSource;
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

const DRUM_MAX_VOICES: usize = 12;

#[derive(Debug, Clone, Copy)]
pub struct DrumKitParams {
    pub kick_decay_ms: f64,
    pub snare_tone: f64,
    pub hat_decay_ms: f64,
    pub gain: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DrumPiece {
    Kick,
    Snare,
    Clap,
    ClosedHat,
    OpenHat,
}

#[derive(Debug, Clone, Copy)]
struct DrumVoice {
    active: bool,
    piece: DrumPiece,
    velocity_gain: f64,
    age_samples: u64,
    phase_a: f64,
    phase_b: f64,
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
}

impl DrumKit {
    pub fn new(params: DrumKitParams, sample_rate_hz: f64, seed: RenderSeed, salt: u64) -> Self {
        Self {
            params,
            sample_rate_hz,
            rng: DeterministicRng::derive(seed, salt),
            voices: [DrumVoice::idle(); DRUM_MAX_VOICES],
            trigger_counter: 0,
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
            hp_prev_in: 0.0,
            hp_prev_out: 0.0,
            hard_fade_left: 0,
            hard_fade_total: 0,
            trigger_order: self.trigger_counter,
        };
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
        let kick_decay_s = self.params.kick_decay_ms.max(30.0) * 0.001;
        let hat_decay_s = self.params.hat_decay_ms.max(10.0) * 0.001;
        let snare_tone = self.params.snare_tone.clamp(0.0, 1.0);
        let gain = self.params.gain * 0.65;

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
                        let freq = 46.0 + 130.0 * (-t / 0.025).exp();
                        voice.phase_a = (voice.phase_a + freq / sr).fract();
                        let body = (TAU * voice.phase_a).sin();
                        let click = (-t / 0.003).exp() * (TAU * 1200.0 * t).sin() * 0.3;
                        let s = (body + click) * env;
                        (s, s, env > 1e-4)
                    }
                    DrumPiece::Snare => {
                        let body_env = (-t / 0.070).exp();
                        let noise_env = (-t / 0.140).exp();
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

                let amp = voice.velocity_gain * gain * fade_mul;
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
    let out = input - *prev_in + r * *prev_out;
    *prev_in = input;
    *prev_out = out;
    out
}

fn map_pitch_to_piece(pitch: u8) -> DrumPiece {
    match pitch {
        35 | 36 => DrumPiece::Kick,
        38 | 40 => DrumPiece::Snare,
        39 => DrumPiece::Clap,
        42 | 44 => DrumPiece::ClosedHat,
        46 => DrumPiece::OpenHat,
        other => match other % 5 {
            0 => DrumPiece::Kick,
            1 => DrumPiece::Snare,
            2 => DrumPiece::Clap,
            3 => DrumPiece::ClosedHat,
            _ => DrumPiece::OpenHat,
        },
    }
}
