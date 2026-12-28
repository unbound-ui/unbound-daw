use std::f64::consts::TAU;

use crate::nodes::{NoteSource, midi_note_to_hz};
use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};
use crate::{BLOCK_FRAMES, DeterministicRng, RenderSeed};

pub const WIND_MAX_VOICES: usize = 8;
const MIN_WIND_MIDI_PITCH: u8 = 36;

const HASH_BREATH_PRESSURE: u64 = param_key_hash("breath_pressure");
const HASH_REED_STIFFNESS: u64 = param_key_hash("reed_stiffness");
const HASH_BLOW_NOISE: u64 = param_key_hash("blow_noise");
const HASH_BORE_DAMPING: u64 = param_key_hash("bore_damping");
const HASH_ATTACK_MS: u64 = param_key_hash("attack_ms");
const HASH_RELEASE_MS: u64 = param_key_hash("release_ms");
const HASH_VIBRATO_RATE_HZ: u64 = param_key_hash("vibrato_rate_hz");
const HASH_VIBRATO_DEPTH_CENTS: u64 = param_key_hash("vibrato_depth_cents");
const HASH_GAIN: u64 = param_key_hash("gain");

#[derive(Debug, Clone, Copy)]
pub struct SynthWindParams {
    pub breath_pressure: f64,
    pub reed_stiffness: f64,
    pub blow_noise: f64,
    pub bore_damping: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub vibrato_rate_hz: f64,
    pub vibrato_depth_cents: f64,
    pub gain: f64,
}

impl Default for SynthWindParams {
    fn default() -> Self {
        Self {
            breath_pressure: 0.75,
            reed_stiffness: 0.45,
            blow_noise: 0.12,
            bore_damping: 0.35,
            attack_ms: 45.0,
            release_ms: 160.0,
            vibrato_rate_hz: 5.0,
            vibrato_depth_cents: 10.0,
            gain: 0.85,
        }
    }
}

#[derive(Debug, Clone)]
struct WindVoice {
    active: bool,
    releasing: bool,
    pitch: u8,
    base_freq_hz: f64,
    source: NoteSource,
    velocity_gain: f64,
    env_level: f64,
    bore_line: Vec<f64>,
    write_pos: usize,
    allpass_prev_in: f64,
    allpass_prev_out: f64,
    lp_state: f64,
    dc_prev_in: f64,
    dc_prev_out: f64,
    vibrato_phase: f64,
    hard_fade_left: usize,
    hard_fade_total: usize,
    pan_l: f64,
    pan_r: f64,
    trigger_order: u64,
    release_order: u64,
}

impl WindVoice {
    fn new(max_delay_samples: usize) -> Self {
        Self {
            active: false,
            releasing: false,
            pitch: 60,
            base_freq_hz: 261.625_565_3,
            source: NoteSource::Sequence,
            velocity_gain: 0.0,
            env_level: 0.0,
            bore_line: vec![0.0; max_delay_samples],
            write_pos: 0,
            allpass_prev_in: 0.0,
            allpass_prev_out: 0.0,
            lp_state: 0.0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            vibrato_phase: 0.0,
            hard_fade_left: 0,
            hard_fade_total: 0,
            pan_l: 1.0,
            pan_r: 1.0,
            trigger_order: 0,
            release_order: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SynthWind {
    params: SynthWindParams,
    sample_rate_hz: f64,
    max_delay_samples: usize,
    rng: DeterministicRng,
    voices: Vec<WindVoice>,
    trigger_counter: u64,
    release_counter: u64,
    breath_smoother: ParamSmoother,
    stiffness_smoother: ParamSmoother,
    noise_smoother: ParamSmoother,
    damping_smoother: ParamSmoother,
    vibrato_rate_smoother: ParamSmoother,
    vibrato_depth_smoother: ParamSmoother,
    gain_smoother: ParamSmoother,
}

impl SynthWind {
    pub fn new(params: SynthWindParams, sample_rate_hz: f64, seed: RenderSeed, salt: u64) -> Self {
        let lowest_hz = midi_note_to_hz(MIN_WIND_MIDI_PITCH);
        let max_delay_samples = ((sample_rate_hz / lowest_hz).ceil() as usize).max(64) + 16;
        let mut voices = Vec::with_capacity(WIND_MAX_VOICES);
        for _ in 0..WIND_MAX_VOICES {
            voices.push(WindVoice::new(max_delay_samples));
        }
        Self {
            params,
            sample_rate_hz,
            max_delay_samples,
            rng: DeterministicRng::derive(seed, salt),
            voices,
            trigger_counter: 0,
            release_counter: 0,
            breath_smoother: ParamSmoother::new(
                params.breath_pressure.clamp(0.1, 1.0),
                12.0,
                sample_rate_hz,
            ),
            stiffness_smoother: ParamSmoother::new(
                params.reed_stiffness.clamp(0.0, 1.0),
                12.0,
                sample_rate_hz,
            ),
            noise_smoother: ParamSmoother::new(
                params.blow_noise.clamp(0.0, 0.5),
                10.0,
                sample_rate_hz,
            ),
            damping_smoother: ParamSmoother::new(
                params.bore_damping.clamp(0.0, 0.95),
                12.0,
                sample_rate_hz,
            ),
            vibrato_rate_smoother: ParamSmoother::new(
                params.vibrato_rate_hz.clamp(0.5, 12.0),
                15.0,
                sample_rate_hz,
            ),
            vibrato_depth_smoother: ParamSmoother::new(
                params.vibrato_depth_cents.clamp(0.0, 80.0),
                15.0,
                sample_rate_hz,
            ),
            gain_smoother: ParamSmoother::new(params.gain.clamp(0.0, 2.0), 8.0, sample_rate_hz),
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_BREATH_PRESSURE => {
                let v = value.clamp(0.1, 1.0);
                self.params.breath_pressure = v;
                self.breath_smoother.set_target(v);
                true
            }
            HASH_REED_STIFFNESS => {
                let v = value.clamp(0.0, 1.0);
                self.params.reed_stiffness = v;
                self.stiffness_smoother.set_target(v);
                true
            }
            HASH_BLOW_NOISE => {
                let v = value.clamp(0.0, 0.5);
                self.params.blow_noise = v;
                self.noise_smoother.set_target(v);
                true
            }
            HASH_BORE_DAMPING => {
                let v = value.clamp(0.0, 0.95);
                self.params.bore_damping = v;
                self.damping_smoother.set_target(v);
                true
            }
            HASH_ATTACK_MS => {
                self.params.attack_ms = value.clamp(5.0, 1_000.0);
                true
            }
            HASH_RELEASE_MS => {
                self.params.release_ms = value.clamp(10.0, 2_000.0);
                true
            }
            HASH_VIBRATO_RATE_HZ => {
                let v = value.clamp(0.5, 12.0);
                self.params.vibrato_rate_hz = v;
                self.vibrato_rate_smoother.set_target(v);
                true
            }
            HASH_VIBRATO_DEPTH_CENTS => {
                let v = value.clamp(0.0, 80.0);
                self.params.vibrato_depth_cents = v;
                self.vibrato_depth_smoother.set_target(v);
                true
            }
            HASH_GAIN => {
                let v = value.clamp(0.0, 2.0);
                self.params.gain = v;
                self.gain_smoother.set_target(v);
                true
            }
            _ => false,
        }
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
        let slot = self.select_slot();
        self.trigger_counter = self.trigger_counter.wrapping_add(1);
        let clamped_pitch = pitch.max(MIN_WIND_MIDI_PITCH);
        let freq = midi_note_to_hz(clamped_pitch);

        let voice = &mut self.voices[slot];
        voice.active = true;
        voice.releasing = false;
        voice.pitch = pitch;
        voice.base_freq_hz = freq;
        voice.source = source;
        voice.velocity_gain = (f64::from(velocity) / 127.0).clamp(0.05, 1.0);
        voice.env_level = 0.0;
        voice.bore_line.fill(0.0);
        voice.write_pos = 0;
        voice.allpass_prev_in = 0.0;
        voice.allpass_prev_out = 0.0;
        voice.lp_state = 0.0;
        voice.dc_prev_in = 0.0;
        voice.dc_prev_out = 0.0;
        voice.vibrato_phase = 0.0;
        voice.hard_fade_left = 0;
        voice.hard_fade_total = 0;
        let pan_offset = ((f64::from(pitch) - 60.0) / 36.0).clamp(-0.5, 0.5);
        voice.pan_l = (1.0 - pan_offset * 0.2).clamp(0.7, 1.2);
        voice.pan_r = (1.0 + pan_offset * 0.2).clamp(0.7, 1.2);
        voice.trigger_order = self.trigger_counter;
        voice.release_order = 0;
    }

    pub fn note_off(&mut self, pitch: u8, source: NoteSource) {
        for voice in &mut self.voices {
            if voice.active && !voice.releasing && voice.pitch == pitch && voice.source == source {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.releasing = true;
                voice.release_order = self.release_counter;
            }
        }
    }

    pub fn release_sequence_notes(&mut self) {
        for voice in &mut self.voices {
            if voice.active && !voice.releasing && voice.source == NoteSource::Sequence {
                self.release_counter = self.release_counter.wrapping_add(1);
                voice.releasing = true;
                voice.release_order = self.release_counter;
            }
        }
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

        let norm = 1.0 / (WIND_MAX_VOICES as f64).sqrt();
        let atk_step = 1.0
            / (self.params.attack_ms.clamp(5.0, 1_000.0) * 0.001 * self.sample_rate_hz).max(1.0);
        let rel_step = 1.0
            / (self.params.release_ms.clamp(10.0, 2_000.0) * 0.001 * self.sample_rate_hz).max(1.0);

        let mut breath_buf = [0.0_f64; BLOCK_FRAMES];
        let mut stiff_buf = [0.0_f64; BLOCK_FRAMES];
        let mut noise_buf = [0.0_f64; BLOCK_FRAMES];
        let mut damp_buf = [0.0_f64; BLOCK_FRAMES];
        let mut vib_rate_buf = [0.0_f64; BLOCK_FRAMES];
        let mut vib_depth_buf = [0.0_f64; BLOCK_FRAMES];
        let mut gain_buf = [0.0_f64; BLOCK_FRAMES];
        for i in start..end {
            breath_buf[i] = self.breath_smoother.next().clamp(0.1, 1.0);
            stiff_buf[i] = self.stiffness_smoother.next().clamp(0.0, 1.0);
            noise_buf[i] = self.noise_smoother.next().clamp(0.0, 0.5);
            damp_buf[i] = self.damping_smoother.next().clamp(0.0, 0.95);
            vib_rate_buf[i] = self.vibrato_rate_smoother.next().clamp(0.5, 12.0);
            vib_depth_buf[i] = self.vibrato_depth_smoother.next().clamp(0.0, 80.0);
            gain_buf[i] = self.gain_smoother.next() * norm * 0.75;
        }

        let buf_len = self.max_delay_samples;
        let max_delay_f = (buf_len - 4) as f64;
        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }
            for i in start..end {
                if !voice.active {
                    break;
                }
                if voice.releasing {
                    voice.env_level = (voice.env_level - rel_step).max(0.0);
                } else {
                    voice.env_level = (voice.env_level + atk_step).min(1.0);
                }

                voice.vibrato_phase =
                    (voice.vibrato_phase + vib_rate_buf[i] / self.sample_rate_hz).rem_euclid(1.0);
                let vib_cents = (TAU * voice.vibrato_phase).sin() * vib_depth_buf[i];
                let inst_freq = voice.base_freq_hz * 2.0_f64.powf(vib_cents / 1_200.0);
                let exact_delay = (0.5 * self.sample_rate_hz / inst_freq).clamp(4.0, max_delay_f);
                let int_delay = (exact_delay - 0.5).floor().max(2.0) as usize;
                let frac = (exact_delay - (int_delay as f64)).clamp(0.1, 1.5);
                let thiran_coef = (1.0 - frac) / (1.0 + frac);

                let read_idx = (voice.write_pos + buf_len - int_delay) % buf_len;
                let bore_raw = voice.bore_line[read_idx];
                let ap_out = flush_denormal(
                    thiran_coef * (bore_raw - voice.allpass_prev_out) + voice.allpass_prev_in,
                );
                voice.allpass_prev_in = bore_raw;
                voice.allpass_prev_out = ap_out;

                let damp = damp_buf[i];
                let lp_out = flush_denormal((1.0 - damp) * ap_out + damp * voice.lp_state);
                voice.lp_state = lp_out;

                let pressure = breath_buf[i] * voice.env_level * voice.velocity_gain;
                let turbulence = self.rng.next_f64_bipolar() * noise_buf[i] * pressure;
                let breath = pressure + turbulence;
                let reflected = -0.95 * lp_out;
                let pressure_diff = reflected - breath;
                let reed_slope = -(0.35 + 0.35 * stiff_buf[i]);
                let reed_refl = (0.7 + reed_slope * pressure_diff).clamp(-1.0, 1.0);
                let bore_in = flush_denormal((breath + pressure_diff * reed_refl).clamp(-1.2, 1.2));

                voice.bore_line[voice.write_pos] = bore_in;
                voice.write_pos += 1;
                if voice.write_pos >= buf_len {
                    voice.write_pos = 0;
                }

                let radiated = lp_out + turbulence * 0.25;
                let dc_out =
                    flush_denormal(radiated - voice.dc_prev_in + 0.995 * voice.dc_prev_out);
                voice.dc_prev_in = radiated;
                voice.dc_prev_out = dc_out;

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

                let amp = gain_buf[i] * fade_mul;
                out_l[i] += dc_out * amp * voice.pan_l;
                out_r[i] += dc_out * amp * voice.pan_r;

                if voice.releasing && voice.env_level <= 1e-6 && dc_out.abs() < 1e-5 {
                    voice.active = false;
                }
            }
        }
    }

    fn select_slot(&self) -> usize {
        if let Some((idx, _)) = self.voices.iter().enumerate().find(|(_, v)| !v.active) {
            return idx;
        }
        if let Some((idx, _)) = self
            .voices
            .iter()
            .enumerate()
            .filter(|(_, v)| v.releasing)
            .min_by_key(|(_, v)| v.release_order)
        {
            return idx;
        }
        self.voices
            .iter()
            .enumerate()
            .min_by_key(|(_, v)| v.trigger_order)
            .map_or(0, |(idx, _)| idx)
    }
}
