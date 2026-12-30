pub mod adsr;
pub mod lfo;
pub mod mixer;
pub mod sh;
pub mod vca;
pub mod vcf;
pub mod vco;

#[cfg(test)]
mod tests;

pub use adsr::{
    ADSR_IN_GATE, ADSR_IN_TRIGGER, ADSR_OUT_ENV, ADSR_OUT_EOC, ADSR_PARAM_ATTACK_SEC,
    ADSR_PARAM_CURVE, ADSR_PARAM_DECAY_SEC, ADSR_PARAM_RELEASE_SEC, ADSR_PARAM_RETRIGGER,
    ADSR_PARAM_SUSTAIN_LEVEL, AdsrCore, AdsrCurve, AdsrStage,
};
pub use lfo::{
    LFO_IN_RATE_CV, LFO_IN_RESET, LFO_OUT_INVERTED, LFO_OUT_MAIN, LFO_PARAM_BPM,
    LFO_PARAM_PHASE_OFFSET, LFO_PARAM_POLARITY, LFO_PARAM_RATE_HZ, LFO_PARAM_RATE_MODE,
    LFO_PARAM_SYNC_BEATS, LFO_PARAM_WAVEFORM, LfoCore, LfoPolarity, LfoRateMode, LfoWaveform,
};
pub use mixer::{
    MIXER_IN_CH1, MIXER_IN_CH2, MIXER_IN_CH3, MIXER_IN_CH4, MIXER_OUT_INVERTED, MIXER_OUT_SUM,
    MIXER_PARAM_DC_OFFSET, MIXER_PARAM_GAIN_1, MIXER_PARAM_GAIN_2, MIXER_PARAM_GAIN_3,
    MIXER_PARAM_GAIN_4, MIXER_PARAM_SOFT_CLIP, MixerAttenuverter, MixerAttenuverterCore,
};
pub use sh::{
    SH_IN_SIGNAL, SH_IN_TRIGGER, SH_OUT_HELD, SH_OUT_NOISE, SH_PARAM_NOISE_GAIN, SH_PARAM_SLEW_MS,
    SH_PARAM_USE_INTERNAL_NOISE, SampleAndHold, ShCore,
};
pub use vca::{
    VCA_IN_CH1_AUDIO, VCA_IN_CH1_CV, VCA_IN_CH2_AUDIO, VCA_IN_CH2_CV, VCA_OUT_CH1, VCA_OUT_CH2,
    VCA_OUT_MIX, VCA_PARAM_CH1_CV_AMOUNT, VCA_PARAM_CH1_LEVEL, VCA_PARAM_CH2_CV_AMOUNT,
    VCA_PARAM_CH2_LEVEL, VCA_PARAM_CURVE, VCA_PARAM_SMOOTH_MS, VcaCore, VcaResponseCurve,
};
pub use vcf::{
    MultiModeVcf, VCF_IN_AUDIO, VCF_IN_CUTOFF_CV, VCF_IN_RESONANCE_CV, VCF_OUT_BP, VCF_OUT_HP,
    VCF_OUT_LP, VCF_OUT_MAIN, VCF_OUT_NOTCH, VCF_PARAM_CUTOFF_CV_DEPTH, VCF_PARAM_CUTOFF_HZ,
    VCF_PARAM_DRIVE, VCF_PARAM_MODE, VCF_PARAM_RESONANCE, VcfMode, ZdfSvfCore,
};
pub use vco::{
    VCO_IN_EXP_FM, VCO_IN_LIN_FM, VCO_IN_PITCH_VOCT, VCO_IN_PWM, VCO_IN_SYNC, VCO_OUT_MAIN,
    VCO_OUT_SAW, VCO_OUT_SINE, VCO_OUT_SQUARE, VCO_OUT_TRIANGLE, VCO_PARAM_BASE_FREQ_HZ,
    VCO_PARAM_DETUNE_SEMITONES, VCO_PARAM_EXP_FM_DEPTH_OCT, VCO_PARAM_LIN_FM_DEPTH_HZ,
    VCO_PARAM_PULSE_WIDTH, VCO_PARAM_PWM_DEPTH, VCO_PARAM_WAVEFORM, VcoCore, VcoWaveform,
};

use crate::RenderSeed;
use crate::smoother::flush_denormal;

pub const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const MAX_BLOCK_PORTS: usize = 8;
pub const MAX_SAFE_CV_MAGNITUDE: f64 = 10.0;
pub const F32_DENORMAL_FLUSH_THRESHOLD: f32 = 1e-18;

#[inline]
pub(crate) fn sanitize_sample_rate(sample_rate: f32) -> f64 {
    if sample_rate.is_finite() && sample_rate > 0.0 {
        f64::from(sample_rate).clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
    } else {
        f64::from(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[inline]
pub(crate) fn sanitize_f64(value: f64) -> f64 {
    if value.is_finite() {
        flush_denormal(value)
    } else {
        0.0
    }
}

#[inline]
pub(crate) fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || value.is_subnormal() || value.abs() < F32_DENORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        flush_denormal(f64::from(value)) as f32
    }
}

#[inline]
pub(crate) fn soft_clip_f64(value: f64, limit: f64) -> f64 {
    let safe = sanitize_f64(value);
    let safe_limit = if limit.is_finite() && limit > 1e-6 {
        limit
    } else {
        1.0
    };
    flush_denormal(safe_limit * (safe / safe_limit).tanh())
}

#[inline]
pub(crate) fn soft_clip_knee_f64(value: f64, knee: f64, limit: f64) -> f64 {
    let safe = sanitize_f64(value);
    let abs_val = safe.abs();
    if abs_val <= knee {
        return flush_denormal(safe);
    }
    let headroom = (limit - knee).max(1e-6);
    let excess = (abs_val - knee) / headroom;
    flush_denormal(safe.signum() * (knee + headroom * excess.tanh()))
}

#[inline]
pub(crate) fn read_input(inputs: &[f32], index: usize) -> f64 {
    match inputs.get(index) {
        Some(&v) if v.is_finite() => flush_denormal(f64::from(v)),
        _ => 0.0,
    }
}

#[inline]
pub(crate) fn read_param(params: &[f32], index: usize, default: f64) -> f64 {
    match params.get(index) {
        Some(&v) if v.is_finite() => flush_denormal(f64::from(v)),
        _ => default,
    }
}

#[inline]
pub(crate) fn write_output(outputs: &mut [f32], index: usize, value: f64) {
    if let Some(slot) = outputs.get_mut(index) {
        *slot = sanitize_f32(sanitize_f64(value) as f32);
    }
}

#[derive(Debug, Clone)]
pub enum ModularUnitState {
    Vco(VcoCore),
    Vcf(ZdfSvfCore),
    Adsr(AdsrCore),
    Lfo(LfoCore),
    Vca(VcaCore),
    SampleAndHold(ShCore),
    Mixer(MixerAttenuverterCore),
}

impl ModularUnitState {
    pub fn reset(&mut self, sample_rate: f32, seed: RenderSeed) {
        match self {
            Self::Vco(core) => core.reset(sample_rate, seed),
            Self::Vcf(core) => core.reset(sample_rate, seed),
            Self::Adsr(core) => core.reset(sample_rate, seed),
            Self::Lfo(core) => core.reset(sample_rate, seed),
            Self::Vca(core) => core.reset(sample_rate, seed),
            Self::SampleAndHold(core) => core.reset(sample_rate, seed),
            Self::Mixer(core) => core.reset(sample_rate, seed),
        }
    }

    pub fn process_sample(&mut self, inputs: &[f32], params: &[f32], outputs: &mut [f32]) {
        match self {
            Self::Vco(core) => core.process_sample(inputs, params, outputs),
            Self::Vcf(core) => core.process_sample(inputs, params, outputs),
            Self::Adsr(core) => core.process_sample(inputs, params, outputs),
            Self::Lfo(core) => core.process_sample(inputs, params, outputs),
            Self::Vca(core) => core.process_sample(inputs, params, outputs),
            Self::SampleAndHold(core) => core.process_sample(inputs, params, outputs),
            Self::Mixer(core) => core.process_sample(inputs, params, outputs),
        }
    }

    pub fn process_block(
        &mut self,
        block_frames: usize,
        inputs: &[&[f32]],
        params: &[f32],
        outputs: &mut [&mut [f32]],
    ) {
        let in_count = inputs.len().min(MAX_BLOCK_PORTS);
        let out_count = outputs.len().min(MAX_BLOCK_PORTS);
        let mut in_frame = [0.0_f32; MAX_BLOCK_PORTS];
        let mut out_frame = [0.0_f32; MAX_BLOCK_PORTS];

        for frame_idx in 0..block_frames {
            for (port_idx, slot) in in_frame.iter_mut().enumerate().take(in_count) {
                *slot = inputs
                    .get(port_idx)
                    .and_then(|channel| channel.get(frame_idx).copied())
                    .map_or(0.0, sanitize_f32);
            }
            for slot in out_frame.iter_mut().take(out_count) {
                *slot = 0.0;
            }

            self.process_sample(&in_frame[..in_count], params, &mut out_frame[..out_count]);

            for (port_idx, out_val) in out_frame.iter().copied().enumerate().take(out_count) {
                if let Some(channel) = outputs.get_mut(port_idx)
                    && let Some(dst) = channel.get_mut(frame_idx)
                {
                    *dst = sanitize_f32(out_val);
                }
            }
        }
    }
}
