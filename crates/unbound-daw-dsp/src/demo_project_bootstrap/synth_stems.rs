use std::f32::consts::TAU;

use super::DemoTrackSummary;
use super::presets::DemoTrackPreset;
use super::sequencer::StepTrigger;
use super::verify::linear_to_dbfs;

pub const DEMO_SOFT_LIMITER_CEILING: f32 = 0.94;
const DENORMAL_THRESHOLD: f32 = 1.0e-24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoVoiceKind {
    Silent,
    Kick,
    SoftKick,
    Snare,
    ClapSnare,
    HiHat,
    Rimshot,
    SawBass,
    SubBass,
    BouncyBass,
    DetunedPad,
    EpChord,
    ArpLead,
    PluckedArp,
    MellowLead,
    ChorusLead,
    ShimmerAtmo,
    TapeTexture,
    TransitionSweep,
    MasterLimiterBus,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DemoVoiceState {
    pub track_index: usize,
    pub title_zh: &'static str,
    pub kind: DemoVoiceKind,
    pub gain: f32,
    pub pan_l: f32,
    pub pan_r: f32,
    pub delay_send: f32,
    pub phase: f32,
    pub phase2: f32,
    pub phase3: f32,
    pub freq_hz: f32,
    pub amp_env: f32,
    pub pitch_env: f32,
    pub filter_state: f32,
    pub filter_state2: f32,
    pub noise_state: u64,
    pub base_seed: u64,
    pub active_notes: u32,
    pub peak_abs: f32,
    pub energy_sum: f64,
    pub energy_samples: u64,
}

#[inline]
pub fn flush_denormal_f32(value: f32) -> f32 {
    if value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_f32(value: f32) -> f32 {
    if value.is_finite() {
        flush_denormal_f32(value)
    } else {
        0.0
    }
}

#[inline]
pub fn soft_limit_stereo_pair(left: f32, right: f32, ceiling: f32) -> (f32, f32) {
    let safe_ceiling = if ceiling.is_finite() && ceiling > 0.01 {
        ceiling
    } else {
        DEMO_SOFT_LIMITER_CEILING
    };
    let out_l = flush_denormal_f32((sanitize_f32(left) / safe_ceiling).tanh() * safe_ceiling);
    let out_r = flush_denormal_f32((sanitize_f32(right) / safe_ceiling).tanh() * safe_ceiling);
    (out_l, out_r)
}

fn equal_power_pan(pan: f32) -> (f32, f32) {
    let clamped = pan.clamp(-1.0, 1.0);
    let angle = (clamped + 1.0) * (std::f32::consts::FRAC_PI_4);
    (angle.cos(), angle.sin())
}

fn next_noise_bipolar(state: &mut u64) -> f32 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let unit = ((z >> 40) as f32) * (1.0 / 16_777_216.0);
    unit * 2.0 - 1.0
}

fn wrap_phase(phase: &mut f32, inc: f32) {
    *phase += inc;
    if *phase >= 1.0 {
        *phase -= 1.0;
    }
}

fn saw_wave(phase: f32) -> f32 {
    phase * 2.0 - 1.0
}

fn tri_wave(phase: f32) -> f32 {
    1.0 - 4.0 * (phase - 0.5).abs()
}

impl DemoVoiceState {
    pub fn from_preset(preset: DemoTrackPreset, seed: u64) -> Self {
        let (pan_l, pan_r) = equal_power_pan(preset.pan);
        let derived_seed = seed
            ^ ((preset.track_index as u64).wrapping_add(1)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        Self {
            track_index: preset.track_index,
            title_zh: preset.title_zh,
            kind: preset.voice_kind,
            gain: preset.gain,
            pan_l,
            pan_r,
            delay_send: preset.delay_send,
            phase: 0.0,
            phase2: 0.0,
            phase3: 0.0,
            freq_hz: 110.0,
            amp_env: 0.0,
            pitch_env: 0.0,
            filter_state: 0.0,
            filter_state2: 0.0,
            noise_state: derived_seed,
            base_seed: derived_seed,
            active_notes: 0,
            peak_abs: 0.0,
            energy_sum: 0.0,
            energy_samples: 0,
        }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.phase2 = 0.0;
        self.phase3 = 0.0;
        self.freq_hz = 110.0;
        self.amp_env = 0.0;
        self.pitch_env = 0.0;
        self.filter_state = 0.0;
        self.filter_state2 = 0.0;
        self.noise_state = self.base_seed;
        self.active_notes = 0;
        self.peak_abs = 0.0;
        self.energy_sum = 0.0;
        self.energy_samples = 0;
    }

    pub fn trigger(&mut self, trigger: StepTrigger) {
        if !trigger.active || self.kind == DemoVoiceKind::Silent {
            return;
        }
        if self.kind == DemoVoiceKind::MasterLimiterBus {
            return;
        }
        self.freq_hz = trigger.freq_hz.max(20.0);
        self.amp_env = trigger.velocity.clamp(0.0, 1.0);
        self.pitch_env = 1.0;
        self.active_notes = self.active_notes.saturating_add(1);
    }

    pub fn record_bus_sample(&mut self, sample_abs: f32) {
        let safe = sanitize_f32(sample_abs);
        if safe > self.peak_abs {
            self.peak_abs = safe;
        }
        self.energy_sum += f64::from(safe) * f64::from(safe);
        self.energy_samples = self.energy_samples.saturating_add(1);
    }

    pub fn next_sample(&mut self, sample_rate_hz: f32) -> (f32, f32, f32) {
        let inv_sr = 1.0 / sample_rate_hz.max(1.0);
        let raw = match self.kind {
            DemoVoiceKind::Silent | DemoVoiceKind::MasterLimiterBus => 0.0,
            DemoVoiceKind::Kick => self.render_kick(inv_sr, 0.999_15, 0.998_3, 44.0),
            DemoVoiceKind::SoftKick => self.render_kick(inv_sr, 0.999_25, 0.998_6, 48.0),
            DemoVoiceKind::Snare => self.render_snare(inv_sr, 0.998_65, 0.55, 0.65),
            DemoVoiceKind::ClapSnare => self.render_snare(inv_sr, 0.998_85, 0.42, 0.72),
            DemoVoiceKind::HiHat => self.render_hihat(0.997_4),
            DemoVoiceKind::Rimshot => self.render_rimshot(inv_sr),
            DemoVoiceKind::SawBass => self.render_bass_saw(inv_sr, 0.999_42, 0.16),
            DemoVoiceKind::SubBass => self.render_sub_bass(inv_sr, 0.999_65),
            DemoVoiceKind::BouncyBass => self.render_bass_saw(inv_sr, 0.999_28, 0.22),
            DemoVoiceKind::DetunedPad => self.render_detuned_pad(inv_sr),
            DemoVoiceKind::EpChord => self.render_ep_chord(inv_sr),
            DemoVoiceKind::ArpLead => self.render_lead(inv_sr, 0.999_18, 0.45),
            DemoVoiceKind::PluckedArp => self.render_lead(inv_sr, 0.999_05, 0.60),
            DemoVoiceKind::MellowLead => self.render_lead(inv_sr, 0.999_58, 0.15),
            DemoVoiceKind::ChorusLead => self.render_lead(inv_sr, 0.999_42, 0.35),
            DemoVoiceKind::ShimmerAtmo => self.render_shimmer(inv_sr),
            DemoVoiceKind::TapeTexture => self.render_tape_texture(),
            DemoVoiceKind::TransitionSweep => self.render_transition_sweep(),
        };
        let scaled = sanitize_f32(raw * self.gain);
        let abs_val = scaled.abs();
        if abs_val > self.peak_abs {
            self.peak_abs = abs_val;
        }
        self.energy_sum += f64::from(scaled) * f64::from(scaled);
        self.energy_samples = self.energy_samples.saturating_add(1);
        (
            scaled * self.pan_l,
            scaled * self.pan_r,
            scaled * self.delay_send,
        )
    }

    fn render_kick(&mut self, inv_sr: f32, amp_decay: f32, pitch_decay: f32, base_hz: f32) -> f32 {
        let freq = base_hz + (self.freq_hz - base_hz) * self.pitch_env;
        wrap_phase(&mut self.phase, freq * inv_sr);
        let body = (self.phase * TAU).sin();
        let punch = (body * 1.35).tanh();
        let sample = punch * self.amp_env;
        self.amp_env = flush_denormal_f32(self.amp_env * amp_decay);
        self.pitch_env = flush_denormal_f32(self.pitch_env * pitch_decay);
        sample
    }

    fn render_snare(&mut self, inv_sr: f32, decay: f32, body_mix: f32, noise_mix: f32) -> f32 {
        wrap_phase(&mut self.phase, self.freq_hz * inv_sr);
        let body = (self.phase * TAU).sin();
        let noise = next_noise_bipolar(&mut self.noise_state);
        let hp = noise - self.filter_state;
        self.filter_state =
            flush_denormal_f32(self.filter_state + 0.25 * (noise - self.filter_state));
        let sample = (body * body_mix + hp * noise_mix) * self.amp_env;
        self.amp_env = flush_denormal_f32(self.amp_env * decay);
        sample
    }

    fn render_hihat(&mut self, decay: f32) -> f32 {
        let noise = next_noise_bipolar(&mut self.noise_state);
        let hp = noise - self.filter_state;
        self.filter_state =
            flush_denormal_f32(self.filter_state + 0.65 * (noise - self.filter_state));
        let sample = hp * self.amp_env;
        self.amp_env = flush_denormal_f32(self.amp_env * decay);
        sample
    }

    fn render_rimshot(&mut self, inv_sr: f32) -> f32 {
        wrap_phase(&mut self.phase, self.freq_hz * inv_sr);
        wrap_phase(&mut self.phase2, self.freq_hz * 1.62 * inv_sr);
        let tone = (self.phase * TAU).sin() * 0.65 + (self.phase2 * TAU).sin() * 0.35;
        let click = next_noise_bipolar(&mut self.noise_state) * self.pitch_env * 0.45;
        let sample = (tone + click) * self.amp_env;
        self.amp_env = flush_denormal_f32(self.amp_env * 0.997_8);
        self.pitch_env = flush_denormal_f32(self.pitch_env * 0.994);
        sample
    }

    fn render_bass_saw(&mut self, inv_sr: f32, decay: f32, cutoff: f32) -> f32 {
        wrap_phase(&mut self.phase, self.freq_hz * inv_sr);
        wrap_phase(&mut self.phase2, self.freq_hz * 0.5 * inv_sr);
        let raw = saw_wave(self.phase) * 0.68 + (self.phase2 * TAU).sin() * 0.48;
        let alpha = (cutoff + 0.25 * self.amp_env).clamp(0.02, 0.75);
        self.filter_state =
            flush_denormal_f32(self.filter_state + alpha * (raw - self.filter_state));
        let sample = self.filter_state * self.amp_env;
        self.amp_env = flush_denormal_f32(self.amp_env * decay);
        sample
    }

    fn render_sub_bass(&mut self, inv_sr: f32, decay: f32) -> f32 {
        wrap_phase(&mut self.phase, self.freq_hz * inv_sr);
        let raw = (self.phase * TAU).sin() * 0.8 + tri_wave(self.phase) * 0.2;
        self.filter_state =
            flush_denormal_f32(self.filter_state + 0.14 * (raw - self.filter_state));
        let sample = self.filter_state * self.amp_env;
        self.amp_env = flush_denormal_f32(self.amp_env * decay);
        sample
    }

    fn render_detuned_pad(&mut self, inv_sr: f32) -> f32 {
        wrap_phase(&mut self.phase, self.freq_hz * 0.995 * inv_sr);
        wrap_phase(&mut self.phase2, self.freq_hz * 1.005 * inv_sr);
        wrap_phase(&mut self.phase3, self.freq_hz * 1.498 * inv_sr);
        let chord = (saw_wave(self.phase) + saw_wave(self.phase2) + tri_wave(self.phase3)) * 0.34;
        self.filter_state =
            flush_denormal_f32(self.filter_state + 0.08 * (chord - self.filter_state));
        self.filter_state2 = flush_denormal_f32(
            self.filter_state2 + 0.10 * (self.filter_state - self.filter_state2),
        );
        let sample = self.filter_state2 * self.amp_env;
        self.amp_env = flush_denormal_f32(self.amp_env * 0.999_90);
        sample
    }

    fn render_ep_chord(&mut self, inv_sr: f32) -> f32 {
        wrap_phase(&mut self.phase, self.freq_hz * inv_sr);
        wrap_phase(&mut self.phase2, self.freq_hz * 1.189 * inv_sr);
        wrap_phase(&mut self.phase3, self.freq_hz * 1.498 * inv_sr);
        let fund = ((self.phase * TAU).sin()
            + (self.phase2 * TAU).sin() * 0.85
            + (self.phase3 * TAU).sin() * 0.78)
            * 0.38;
        let bell = ((self.phase * TAU * 2.0).sin()) * self.pitch_env * 0.25;
        let sample = (fund + bell) * self.amp_env;
        self.amp_env = flush_denormal_f32(self.amp_env * 0.999_86);
        self.pitch_env = flush_denormal_f32(self.pitch_env * 0.998_5);
        sample
    }

    fn render_lead(&mut self, inv_sr: f32, decay: f32, saw_mix: f32) -> f32 {
        wrap_phase(&mut self.phase, self.freq_hz * inv_sr);
        let sine_mix = 1.0 - saw_mix;
        let raw = saw_wave(self.phase) * saw_mix + tri_wave(self.phase) * sine_mix;
        self.filter_state =
            flush_denormal_f32(self.filter_state + 0.24 * (raw - self.filter_state));
        let sample = self.filter_state * self.amp_env;
        self.amp_env = flush_denormal_f32(self.amp_env * decay);
        sample
    }

    fn render_shimmer(&mut self, inv_sr: f32) -> f32 {
        wrap_phase(&mut self.phase, self.freq_hz * inv_sr);
        wrap_phase(&mut self.phase2, self.freq_hz * 1.5 * inv_sr);
        let raw = (self.phase * TAU).sin() * 0.65 + (self.phase2 * TAU).sin() * 0.35;
        let sample = raw * self.amp_env;
        self.amp_env = flush_denormal_f32(self.amp_env * 0.999_62);
        sample
    }

    fn render_tape_texture(&mut self) -> f32 {
        let noise = next_noise_bipolar(&mut self.noise_state);
        self.filter_state =
            flush_denormal_f32(self.filter_state + 0.08 * (noise - self.filter_state));
        self.filter_state * 0.55
    }

    fn render_transition_sweep(&mut self) -> f32 {
        let noise = next_noise_bipolar(&mut self.noise_state);
        let alpha = (0.04 + 0.42 * self.amp_env).clamp(0.03, 0.65);
        self.filter_state =
            flush_denormal_f32(self.filter_state + alpha * (noise - self.filter_state));
        let sample = self.filter_state * self.amp_env;
        self.amp_env = flush_denormal_f32(self.amp_env * 0.999_55);
        sample
    }

    pub fn summary(&self) -> DemoTrackSummary {
        let rms = if self.energy_samples > 0 {
            (self.energy_sum / (self.energy_samples as f64)).sqrt() as f32
        } else {
            0.0
        };
        DemoTrackSummary {
            track_index: self.track_index,
            title_zh: self.title_zh,
            peak_dbfs: linear_to_dbfs(self.peak_abs),
            rms_dbfs: linear_to_dbfs(rms),
            active_notes: self.active_notes,
        }
    }
}
