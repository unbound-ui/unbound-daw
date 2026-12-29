use std::f64::consts::{PI, TAU};

use crate::DeterministicRng;
use crate::nodes::drum_designer::config::{
    DrumChokeGroupId, DrumLayerConfig, DrumLayerEngine, DrumPadConfig, PadFilterMode,
};
use crate::smoother::flush_denormal;

#[derive(Debug, Clone, Copy)]
pub struct VoiceSvfState {
    ic1eq: f64,
    ic2eq: f64,
}

impl VoiceSvfState {
    pub const fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    #[inline]
    pub fn process(
        &mut self,
        v0: f64,
        k: f64,
        a1: f64,
        a2: f64,
        a3: f64,
        mode: PadFilterMode,
    ) -> f64 {
        let v3 = v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        match mode {
            PadFilterMode::Lowpass => v2,
            PadFilterMode::Bandpass => v1,
            PadFilterMode::Highpass => v0 - k * v1 - v2,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DrumDesignerVoice {
    pub active: bool,
    pub pad_index: u8,
    pub layer_index: u8,
    pub choke_group: Option<DrumChokeGroupId>,
    pub velocity_gain: f64,
    pub layer_weight: f64,
    pub age_samples: u64,
    pub phase_a: f64,
    pub phase_b: f64,
    pub phase_c: f64,
    pub phase_d: f64,
    pub phase_e: f64,
    pub phase_f: f64,
    pub noise_prev_in: f64,
    pub noise_prev_out: f64,
    pub noise_lp_state: f64,
    pub sample_playhead: f64,
    pub fade_left: usize,
    pub fade_total: usize,
    pub trigger_order: u64,
    pub rng: DeterministicRng,
    pub filter_l: VoiceSvfState,
    pub filter_r: VoiceSvfState,
}

impl DrumDesignerVoice {
    pub const fn idle(rng: DeterministicRng) -> Self {
        Self {
            active: false,
            pad_index: 0,
            layer_index: 0,
            choke_group: None,
            velocity_gain: 0.0,
            layer_weight: 0.0,
            age_samples: 0,
            phase_a: 0.0,
            phase_b: 0.0,
            phase_c: 0.0,
            phase_d: 0.0,
            phase_e: 0.0,
            phase_f: 0.0,
            noise_prev_in: 0.0,
            noise_prev_out: 0.0,
            noise_lp_state: 0.0,
            sample_playhead: 0.0,
            fade_left: 0,
            fade_total: 0,
            trigger_order: 0,
            rng,
            filter_l: VoiceSvfState::new(),
            filter_r: VoiceSvfState::new(),
        }
    }

    pub fn begin_fade(&mut self, fade_frames: usize) {
        let frames = fade_frames.max(1);
        if self.fade_left == 0 || frames < self.fade_left {
            self.fade_left = frames;
            self.fade_total = frames;
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SvfCoeffs {
    pub k: f64,
    pub a1: f64,
    pub a2: f64,
    pub a3: f64,
}

impl SvfCoeffs {
    #[inline]
    pub fn compute(cutoff_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let max_cutoff = (sample_rate_hz * 0.45).max(20.0);
        let clamped_cutoff = cutoff_hz.clamp(20.0, max_cutoff);
        let clamped_q = q.clamp(0.5, 12.0);
        let g = (PI * clamped_cutoff / sample_rate_hz.max(1.0)).tan();
        let k = 1.0 / clamped_q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Self { k, a1, a2, a3 }
    }
}

#[inline]
pub fn synthesize_voice_sample(
    voice: &mut DrumDesignerVoice,
    pad: &DrumPadConfig,
    layer: &DrumLayerConfig,
    sample_rate_hz: f64,
    master_punch: f64,
) -> (f64, f64, bool) {
    let sr = sample_rate_hz.max(1.0);
    let t = (voice.age_samples as f64) / sr;
    let sustain_scale = 0.65 + 0.70 * pad.transient.body_sustain.clamp(0.0, 1.0);
    let decay_s = (layer.decay_ms.clamp(4.0, 4_000.0) * 0.001) * sustain_scale;
    let fine_ratio = 2.0_f64.powf(
        (layer.detune_st.clamp(-24.0, 24.0)
            + pad.pitch_env.fine_tune_cents.clamp(-100.0, 100.0) / 100.0)
            / 12.0,
    );
    let pitch_env_decay_s = pad.pitch_env.pitch_env_decay_ms.clamp(2.0, 500.0) * 0.001;
    let pitch_env_st =
        pad.pitch_env.pitch_env_st.clamp(-48.0, 48.0) * (-t / pitch_env_decay_s).exp();
    let pitch_ratio = fine_ratio * 2.0_f64.powf(pitch_env_st / 12.0);
    let base_freq = (layer.pitch_hz.clamp(24.0, 16_000.0) * pitch_ratio).clamp(16.0, sr * 0.45);
    let tone = layer.tone.clamp(0.0, 1.0);

    let (raw_l, raw_r, alive) = match layer.engine {
        DrumLayerEngine::MembraneSweep => {
            let env = (-t / (decay_s * 0.45).max(0.002)).exp();
            voice.phase_a = (voice.phase_a + base_freq / sr).fract();
            let harmonic_freq = (base_freq * (1.58 + 0.42 * tone)).min(sr * 0.45);
            voice.phase_b = (voice.phase_b + harmonic_freq / sr).fract();
            let sub_freq = (base_freq * 0.5).max(16.0);
            voice.phase_c = (voice.phase_c + sub_freq / sr).fract();

            let fundamental = (TAU * voice.phase_a).sin();
            let overtone_env = (-t / (decay_s * 0.18).max(0.0015)).exp();
            let overtone = (TAU * voice.phase_b).sin() * overtone_env * (0.12 + 0.45 * tone);
            let sub = (TAU * voice.phase_c).sin() * 0.18 * (1.0 - tone * 0.5);
            let body = (fundamental + overtone + sub) * env;
            (body, body, env > 1e-4)
        }
        DrumLayerEngine::FmMetallic => {
            let env = (-t / (decay_s * 0.5).max(0.003)).exp();
            let ratios = [1.0, 1.447, 1.617, 1.926, 2.502, 2.663];
            let f0 = (base_freq * ratios[0]).min(sr * 0.45);
            let f1 = (base_freq * ratios[1]).min(sr * 0.45);
            let f2 = (base_freq * ratios[2]).min(sr * 0.45);
            let f3 = (base_freq * ratios[3]).min(sr * 0.45);
            let f4 = (base_freq * ratios[4]).min(sr * 0.45);
            let f5 = (base_freq * ratios[5]).min(sr * 0.45);

            voice.phase_a = (voice.phase_a + f0 / sr).fract();
            voice.phase_b = (voice.phase_b + f1 / sr).fract();
            voice.phase_c = (voice.phase_c + f2 / sr).fract();
            voice.phase_d = (voice.phase_d + f3 / sr).fract();
            voice.phase_e = (voice.phase_e + f4 / sr).fract();
            voice.phase_f = (voice.phase_f + f5 / sr).fract();

            let fm_index = (0.4 + 2.2 * tone) * (-t / (decay_s * 0.35).max(0.004)).exp();
            let mod_a = (TAU * voice.phase_b).sin() + (TAU * voice.phase_d).sin();
            let mod_b = (TAU * voice.phase_e).sin() + (TAU * voice.phase_f).sin();
            let car_a = (TAU * voice.phase_a + fm_index * mod_a).sin();
            let car_b = (TAU * voice.phase_c + fm_index * mod_b).sin();
            let sq_a = if voice.phase_d < 0.5 { 0.22 } else { -0.22 };
            let sq_b = if voice.phase_f < 0.5 { 0.22 } else { -0.22 };
            let white = voice.rng.next_f64_bipolar();
            let hp = highpass_1p(
                white,
                &mut voice.noise_prev_in,
                &mut voice.noise_prev_out,
                0.86,
            );
            let metal_l = (car_a * 0.42 + car_b * 0.36 + sq_a + hp * 0.28 * tone) * env;
            let metal_r = (car_a * 0.36 + car_b * 0.42 + sq_b + hp * 0.28 * tone) * env;
            (metal_l, metal_r, env > 1e-4)
        }
        DrumLayerEngine::ShapedNoise => {
            let env = if tone > 0.88 {
                if t < 0.009 {
                    (-t / 0.0035).exp()
                } else if t < 0.018 {
                    (-(t - 0.009) / 0.0035).exp()
                } else if t < 0.027 {
                    (-(t - 0.018) / 0.0035).exp()
                } else {
                    (-(t - 0.027) / (decay_s * 0.65).max(0.005)).exp() * 0.88
                }
            } else {
                (-t / (decay_s * 0.55).max(0.003)).exp()
            };
            let white_l = voice.rng.next_f64_bipolar();
            let white_r = voice.rng.next_f64_bipolar();
            let hp_r = 0.55 + 0.38 * tone;
            let hp = highpass_1p(
                white_l,
                &mut voice.noise_prev_in,
                &mut voice.noise_prev_out,
                hp_r,
            );
            let lp_alpha = (base_freq / (sr * 0.5)).clamp(0.02, 0.95);
            voice.noise_lp_state =
                flush_denormal(voice.noise_lp_state + lp_alpha * (hp - voice.noise_lp_state));
            let shaped_l = (hp * tone + voice.noise_lp_state * (1.0 - tone)) * env;
            let shaped_r = (shaped_l * 0.82 + white_r * 0.18 * env * tone).clamp(-2.0, 2.0);
            (
                shaped_l,
                shaped_r,
                t < (decay_s * 5.0).max(0.08) && env > 1e-4,
            )
        }
        DrumLayerEngine::TransientClick => {
            let click_decay = (decay_s * 0.28).clamp(0.001, 0.045);
            let env = (-t / click_decay).exp();
            voice.phase_a = (voice.phase_a + base_freq / sr).fract();
            let f_hi = (base_freq * 2.31).min(sr * 0.45);
            voice.phase_b = (voice.phase_b + f_hi / sr).fract();
            let knock = (TAU * voice.phase_a).sin() * 0.62 + (TAU * voice.phase_b).sin() * 0.38;
            let snap = voice.rng.next_f64_bipolar() * (-t / 0.0025).exp() * (0.25 + 0.55 * tone);
            let s = (knock + snap) * env;
            (s, s, env > 1e-4)
        }
        DrumLayerEngine::SampleSlice => {
            if let Some(slice) = layer.sample_slice.as_ref() {
                let slice_len = slice.frame_len();
                let pos = voice.sample_playhead;
                let idx = pos as usize;
                if idx + 1 >= slice_len {
                    (0.0, 0.0, false)
                } else {
                    let frac = pos - (idx as f64);
                    let f0 = slice.start_frame + idx;
                    let f1 = f0 + 1;
                    let l0 = f64::from(slice.left[f0]);
                    let l1 = f64::from(slice.left[f1]);
                    let r0 = f64::from(slice.right[f0]);
                    let r1 = f64::from(slice.right[f1]);
                    let sl = l0 + (l1 - l0) * frac;
                    let sr_val = r0 + (r1 - r0) * frac;
                    let step = (slice.source_sample_rate_hz / sr) * pitch_ratio;
                    voice.sample_playhead += step.max(0.01);
                    let env = (-t / (decay_s * 2.5).max(0.02)).exp();
                    (
                        sl * env,
                        sr_val * env,
                        voice.sample_playhead < (slice_len.saturating_sub(1) as f64),
                    )
                }
            } else {
                (0.0, 0.0, false)
            }
        }
    };

    let punch_amount = (pad.transient.attack_punch.clamp(0.0, 1.0) * 0.75
        + master_punch.clamp(0.0, 1.0) * 0.25)
        .clamp(0.0, 1.0);
    let punch_boost = 1.0 + punch_amount * 1.15 * (-t / 0.010).exp();
    let click_blend = pad.transient.click_blend.clamp(0.0, 1.0);
    let click_inject = if click_blend > 1e-4 && t < 0.012 {
        let click_env = (-t / 0.0018).exp();
        let click_osc = (TAU * (2_200.0 + 1_400.0 * tone) * t).sin();
        click_osc * click_env * click_blend * 0.32
    } else {
        0.0
    };

    let shaped_l = raw_l * punch_boost + click_inject;
    let shaped_r = raw_r * punch_boost + click_inject;

    let pan_offset = layer.pan_offset.clamp(-1.0, 1.0);
    let angle = (pan_offset + 1.0) * 0.25 * PI;
    let pan_l = angle.cos() * std::f64::consts::SQRT_2;
    let pan_r = angle.sin() * std::f64::consts::SQRT_2;

    let layer_gain = layer.gain.clamp(0.0, 2.0) * voice.layer_weight;
    (
        shaped_l * pan_l * layer_gain,
        shaped_r * pan_r * layer_gain,
        alive,
    )
}

#[inline]
pub fn apply_soft_saturation(sample: f64, drive: f64) -> f64 {
    let d = drive.clamp(0.0, 1.0);
    if d <= 1e-5 {
        return sample;
    }
    let k = 1.0 + d * 3.5;
    (sample * k).tanh() / k.tanh()
}

#[inline]
pub fn soft_clip_ceiling(sample: f64) -> f64 {
    if !sample.is_finite() {
        return 0.0;
    }
    let abs = sample.abs();
    if abs <= 0.85 {
        sample
    } else {
        let excess = (abs - 0.85) / 0.15;
        let shaped = 0.85 + 0.15 * excess.tanh();
        shaped.copysign(sample).clamp(-1.0, 1.0)
    }
}

#[inline]
fn highpass_1p(input: f64, prev_in: &mut f64, prev_out: &mut f64, r: f64) -> f64 {
    let out = flush_denormal(input - *prev_in + r * *prev_out);
    *prev_in = input;
    *prev_out = out;
    out
}
