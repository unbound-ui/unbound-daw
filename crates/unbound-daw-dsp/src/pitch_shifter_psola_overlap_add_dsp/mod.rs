#![cfg_attr(not(test), no_std)]

use core::fmt;

const ANALYSIS_RING_CAPACITY: usize = 4096;
const ANALYSIS_RING_MASK: usize = ANALYSIS_RING_CAPACITY - 1;
const SYNTH_RING_CAPACITY: usize = 4096;
const SYNTH_RING_MASK: usize = SYNTH_RING_CAPACITY - 1;
const ANALYSIS_WINDOW_LEN: usize = 1024;
const ANALYSIS_DELAY: usize = 1536;
const OLA_LATENCY: usize = 1536;
const TOTAL_LATENCY: usize = ANALYSIS_DELAY + OLA_LATENCY;
const MIN_PITCH_PERIOD: usize = 16;
const MAX_PITCH_PERIOD: usize = 1200;
const MAX_GRAIN_HALF_LEN: usize = 1400;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192000.0;
const MIN_SEMITONES: f32 = -24.0;
const MAX_SEMITONES: f32 = 24.0;
const MIN_CENTS: f32 = -100.0;
const MAX_CENTS: f32 = 100.0;
const MIN_ALLOWED_PITCH_HZ: f32 = 40.0;
const MAX_ALLOWED_PITCH_HZ: f32 = 1600.0;
const WEIGHT_EPSILON: f32 = 1.0e-5;
const SILENCE_RMS_THRESHOLD: f32 = 1.0e-4;
const PITCH_UPDATE_INTERVAL: usize = 128;
const DC_BLOCKER_POLE: f32 = 0.995;
const PI_F32: f32 = core::f32::consts::PI;
const TAU_F32: f32 = core::f32::consts::TAU;
const FRAC_PI_2_F32: f32 = core::f32::consts::FRAC_PI_2;
const LN_2_F32: f32 = core::f32::consts::LN_2;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PsolaPitchShifterError {
    InvalidSampleRate,
    InvalidSemitones,
    InvalidCents,
    InvalidDryWetMix,
    InvalidPitchRange,
    InvalidVoicingThreshold,
    InvalidFormantPreservation,
    InvalidSmoothingCoeff,
    BufferLengthMismatch,
    NonFiniteInputSample,
}

impl fmt::Display for PsolaPitchShifterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于八千至十九万两千赫兹之间",
            Self::InvalidSemitones => "目标半音偏移必须为有限值且位于负二十四至正二十四之间",
            Self::InvalidCents => "音分微调必须为有限值且位于负一百至正一百之间",
            Self::InvalidDryWetMix => "干湿混合比必须为有限值且位于零至一之间",
            Self::InvalidPitchRange => "基音频率搜索范围无效或上限未大于下限",
            Self::InvalidVoicingThreshold => "清浊音判定门限必须为有限值且位于零至一之间",
            Self::InvalidFormantPreservation => "共振峰保留强度必须为有限值且位于零至一之间",
            Self::InvalidSmoothingCoeff => "参数平滑系数必须为有限值且位于零至一之间",
            Self::BufferLengthMismatch => "输入音频缓冲长度与输出音频缓冲长度不一致",
            Self::NonFiniteInputSample => "输入音频采样包含非有限浮点值",
        };
        f.write_str(msg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PsolaPitchShifterConfig {
    pub sample_rate_hz: f32,
    pub semitones: f32,
    pub cents: f32,
    pub dry_wet_mix: f32,
    pub min_pitch_hz: f32,
    pub max_pitch_hz: f32,
    pub voicing_threshold: f32,
    pub formant_preservation: f32,
    pub mix_smoothing_coeff: f32,
}

impl PsolaPitchShifterConfig {
    pub fn default_for_sample_rate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            semitones: 0.0,
            cents: 0.0,
            dry_wet_mix: 1.0,
            min_pitch_hz: 65.0,
            max_pitch_hz: 600.0,
            voicing_threshold: 0.45,
            formant_preservation: 1.0,
            mix_smoothing_coeff: 0.015,
        }
    }

    pub fn validate(&self) -> Result<(), PsolaPitchShifterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(PsolaPitchShifterError::InvalidSampleRate);
        }
        if !self.semitones.is_finite()
            || self.semitones < MIN_SEMITONES
            || self.semitones > MAX_SEMITONES
        {
            return Err(PsolaPitchShifterError::InvalidSemitones);
        }
        if !self.cents.is_finite() || self.cents < MIN_CENTS || self.cents > MAX_CENTS {
            return Err(PsolaPitchShifterError::InvalidCents);
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(PsolaPitchShifterError::InvalidDryWetMix);
        }
        if !self.min_pitch_hz.is_finite()
            || !self.max_pitch_hz.is_finite()
            || self.min_pitch_hz < MIN_ALLOWED_PITCH_HZ
            || self.max_pitch_hz > MAX_ALLOWED_PITCH_HZ
            || self.max_pitch_hz <= self.min_pitch_hz
        {
            return Err(PsolaPitchShifterError::InvalidPitchRange);
        }
        if !self.voicing_threshold.is_finite()
            || self.voicing_threshold <= 0.0
            || self.voicing_threshold >= 1.0
        {
            return Err(PsolaPitchShifterError::InvalidVoicingThreshold);
        }
        if !self.formant_preservation.is_finite()
            || self.formant_preservation < 0.0
            || self.formant_preservation > 1.0
        {
            return Err(PsolaPitchShifterError::InvalidFormantPreservation);
        }
        if !self.mix_smoothing_coeff.is_finite()
            || self.mix_smoothing_coeff <= 0.0
            || self.mix_smoothing_coeff > 1.0
        {
            return Err(PsolaPitchShifterError::InvalidSmoothingCoeff);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PsolaTelemetry {
    pub estimated_pitch_hz: f32,
    pub estimated_period_samples: f32,
    pub voicing_confidence: f32,
    pub is_voiced: bool,
    pub active_pitch_ratio: f32,
    pub last_window_weight: f32,
    pub grains_synthesized: u64,
}

pub struct PsolaPitchShifter {
    config: PsolaPitchShifterConfig,
    analysis_ring: [f32; ANALYSIS_RING_CAPACITY],
    synth_ring: [f32; SYNTH_RING_CAPACITY],
    weight_ring: [f32; SYNTH_RING_CAPACITY],
    write_pos: usize,
    synth_read_pos: usize,
    samples_since_pitch_update: usize,
    samples_until_next_grain: f32,
    estimated_period: f32,
    voicing_confidence: f32,
    is_voiced: bool,
    voiced_mix_env: f32,
    current_dry_wet: f32,
    target_dry_wet: f32,
    pitch_ratio: f32,
    min_lag: usize,
    max_lag: usize,
    dc_prev_in: f32,
    dc_prev_out: f32,
    last_window_weight: f32,
    grains_synthesized: u64,
}

impl PsolaPitchShifter {
    pub fn new(config: PsolaPitchShifterConfig) -> Result<Self, PsolaPitchShifterError> {
        config.validate()?;
        let min_lag = clamp_usize(
            (config.sample_rate_hz / config.max_pitch_hz) as usize,
            MIN_PITCH_PERIOD,
            MAX_PITCH_PERIOD - 1,
        );
        let max_lag = clamp_usize(
            (config.sample_rate_hz / config.min_pitch_hz) as usize,
            min_lag + 1,
            MAX_PITCH_PERIOD,
        );
        let default_period = clamp_f32(
            config.sample_rate_hz / 200.0,
            min_lag as f32,
            max_lag as f32,
        );
        let pitch_ratio = semitones_cents_to_ratio(config.semitones, config.cents);
        Ok(Self {
            config,
            analysis_ring: [0.0; ANALYSIS_RING_CAPACITY],
            synth_ring: [0.0; SYNTH_RING_CAPACITY],
            weight_ring: [0.0; SYNTH_RING_CAPACITY],
            write_pos: 0,
            synth_read_pos: 0,
            samples_since_pitch_update: PITCH_UPDATE_INTERVAL,
            samples_until_next_grain: 0.0,
            estimated_period: default_period,
            voicing_confidence: 0.0,
            is_voiced: false,
            voiced_mix_env: 0.0,
            current_dry_wet: config.dry_wet_mix,
            target_dry_wet: config.dry_wet_mix,
            pitch_ratio,
            min_lag,
            max_lag,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            last_window_weight: 0.0,
            grains_synthesized: 0,
        })
    }

    pub fn reset(&mut self) {
        self.analysis_ring.fill(0.0);
        self.synth_ring.fill(0.0);
        self.weight_ring.fill(0.0);
        self.write_pos = 0;
        self.synth_read_pos = 0;
        self.samples_since_pitch_update = PITCH_UPDATE_INTERVAL;
        self.samples_until_next_grain = 0.0;
        self.estimated_period = clamp_f32(
            self.config.sample_rate_hz / 200.0,
            self.min_lag as f32,
            self.max_lag as f32,
        );
        self.voicing_confidence = 0.0;
        self.is_voiced = false;
        self.voiced_mix_env = 0.0;
        self.current_dry_wet = self.target_dry_wet;
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
        self.last_window_weight = 0.0;
        self.grains_synthesized = 0;
    }

    pub fn set_pitch_shift(
        &mut self,
        semitones: f32,
        cents: f32,
    ) -> Result<(), PsolaPitchShifterError> {
        if !semitones.is_finite() || semitones < MIN_SEMITONES || semitones > MAX_SEMITONES {
            return Err(PsolaPitchShifterError::InvalidSemitones);
        }
        if !cents.is_finite() || cents < MIN_CENTS || cents > MAX_CENTS {
            return Err(PsolaPitchShifterError::InvalidCents);
        }
        self.config.semitones = semitones;
        self.config.cents = cents;
        self.pitch_ratio = semitones_cents_to_ratio(semitones, cents);
        Ok(())
    }

    pub fn set_dry_wet_mix(&mut self, dry_wet_mix: f32) -> Result<(), PsolaPitchShifterError> {
        if !dry_wet_mix.is_finite() || dry_wet_mix < 0.0 || dry_wet_mix > 1.0 {
            return Err(PsolaPitchShifterError::InvalidDryWetMix);
        }
        self.config.dry_wet_mix = dry_wet_mix;
        self.target_dry_wet = dry_wet_mix;
        Ok(())
    }

    pub fn set_formant_preservation(
        &mut self,
        formant_preservation: f32,
    ) -> Result<(), PsolaPitchShifterError> {
        if !formant_preservation.is_finite()
            || formant_preservation < 0.0
            || formant_preservation > 1.0
        {
            return Err(PsolaPitchShifterError::InvalidFormantPreservation);
        }
        self.config.formant_preservation = formant_preservation;
        Ok(())
    }

    pub fn latency_samples(&self) -> usize {
        TOTAL_LATENCY
    }

    pub fn pitch_ratio(&self) -> f32 {
        self.pitch_ratio
    }

    pub fn telemetry(&self) -> PsolaTelemetry {
        let pitch_hz = if self.estimated_period > 0.0 {
            self.config.sample_rate_hz / self.estimated_period
        } else {
            0.0
        };
        PsolaTelemetry {
            estimated_pitch_hz: pitch_hz,
            estimated_period_samples: self.estimated_period,
            voicing_confidence: self.voicing_confidence,
            is_voiced: self.is_voiced,
            active_pitch_ratio: self.pitch_ratio,
            last_window_weight: self.last_window_weight,
            grains_synthesized: self.grains_synthesized,
        }
    }

    pub fn process_sample(&mut self, input: f32) -> Result<f32, PsolaPitchShifterError> {
        if !input.is_finite() {
            return Err(PsolaPitchShifterError::NonFiniteInputSample);
        }
        self.analysis_ring[self.write_pos & ANALYSIS_RING_MASK] = input;
        self.samples_since_pitch_update = self.samples_since_pitch_update.saturating_add(1);
        if self.samples_since_pitch_update >= PITCH_UPDATE_INTERVAL {
            self.samples_since_pitch_update = 0;
            self.update_pitch_estimate();
        }
        if self.samples_until_next_grain <= 0.0 {
            let synth_hop = self.synthesize_grain();
            self.samples_until_next_grain += synth_hop;
        }
        self.samples_until_next_grain -= 1.0;

        let read_idx = self.synth_read_pos & SYNTH_RING_MASK;
        let acc = self.synth_ring[read_idx];
        let weight = self.weight_ring[read_idx];
        self.synth_ring[read_idx] = 0.0;
        self.weight_ring[read_idx] = 0.0;
        self.last_window_weight = weight;

        let normalized_wet = self.normalize_ola_sample(acc, weight);
        let wet_psola = if abs_f32(self.pitch_ratio - 1.0) < 1.0e-4 {
            normalized_wet
        } else {
            let dc_out = normalized_wet - self.dc_prev_in + DC_BLOCKER_POLE * self.dc_prev_out;
            self.dc_prev_in = normalized_wet;
            self.dc_prev_out = sanitize_finite(dc_out);
            self.dc_prev_out
        };

        let dry_pos = self.write_pos.wrapping_sub(TOTAL_LATENCY);
        let dry_aligned = self.analysis_ring[dry_pos & ANALYSIS_RING_MASK];

        let target_voiced = if self.is_voiced { 1.0 } else { 0.0 };
        self.voiced_mix_env +=
            self.config.mix_smoothing_coeff * (target_voiced - self.voiced_mix_env);
        let processed_wet =
            dry_aligned * (1.0 - self.voiced_mix_env) + wet_psola * self.voiced_mix_env;

        self.current_dry_wet +=
            self.config.mix_smoothing_coeff * (self.target_dry_wet - self.current_dry_wet);
        let output =
            dry_aligned * (1.0 - self.current_dry_wet) + processed_wet * self.current_dry_wet;

        self.write_pos = self.write_pos.wrapping_add(1);
        self.synth_read_pos = self.synth_read_pos.wrapping_add(1);
        Ok(sanitize_finite(output))
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), PsolaPitchShifterError> {
        if input.len() != output.len() {
            return Err(PsolaPitchShifterError::BufferLengthMismatch);
        }
        for (in_sample, out_sample) in input.iter().zip(output.iter_mut()) {
            *out_sample = self.process_sample(*in_sample)?;
        }
        Ok(())
    }

    fn normalize_ola_sample(&self, acc: f32, weight: f32) -> f32 {
        if weight <= WEIGHT_EPSILON {
            return 0.0;
        }
        if self.pitch_ratio >= 0.95 || self.config.formant_preservation < 0.5 {
            sanitize_finite(acc / weight)
        } else if weight > 1.0 {
            sanitize_finite(acc / weight)
        } else {
            sanitize_finite(acc)
        }
    }

    fn update_pitch_estimate(&mut self) {
        let base_end = self.write_pos;
        let window_len = ANALYSIS_WINDOW_LEN;
        let mut energy_sum = 0.0_f32;
        let mut i = 0_usize;
        while i < window_len {
            let s = self.read_analysis_offset(base_end, i);
            energy_sum += s * s;
            i += 1;
        }
        let rms = sqrt_f32(energy_sum / (window_len as f32));
        if rms < SILENCE_RMS_THRESHOLD {
            self.voicing_confidence = 0.0;
            self.is_voiced = false;
            return;
        }

        let mut best_global_score = -1.0_f32;
        let mut best_lag = self.min_lag;
        let mut lag = self.min_lag;
        while lag <= self.max_lag {
            let (_, score) = self.evaluate_lag_score(base_end, window_len, lag);
            if score > best_global_score {
                best_global_score = score;
                best_lag = lag;
            }
            lag += 2;
        }

        let threshold_score = best_global_score * 0.88;
        let mut first_peak_lag = best_lag;
        let mut scan_lag = self.min_lag + 2;
        while scan_lag + 2 <= self.max_lag {
            let (_, prev_s) = self.evaluate_lag_score(base_end, window_len, scan_lag - 2);
            let (_, curr_s) = self.evaluate_lag_score(base_end, window_len, scan_lag);
            let (_, next_s) = self.evaluate_lag_score(base_end, window_len, scan_lag + 2);
            if curr_s >= prev_s && curr_s >= next_s && curr_s >= threshold_score {
                first_peak_lag = scan_lag;
                break;
            }
            scan_lag += 2;
        }

        let refine_start = if first_peak_lag > self.min_lag + 2 {
            first_peak_lag - 2
        } else {
            self.min_lag
        };
        let refine_end = if first_peak_lag + 2 < self.max_lag {
            first_peak_lag + 2
        } else {
            self.max_lag
        };

        let mut refined_lag = first_peak_lag;
        let mut refined_score = -1.0_f32;
        let mut refined_corr = 0.0_f32;
        let mut r_lag = refine_start;
        while r_lag <= refine_end {
            let (corr, score) = self.evaluate_lag_score(base_end, window_len, r_lag);
            if score > refined_score {
                refined_score = score;
                refined_corr = corr;
                refined_lag = r_lag;
            }
            r_lag += 1;
        }

        let fractional_lag = if refined_lag > self.min_lag && refined_lag < self.max_lag {
            let (_, s_left) = self.evaluate_lag_score(base_end, window_len, refined_lag - 1);
            let (_, s_mid) = self.evaluate_lag_score(base_end, window_len, refined_lag);
            let (_, s_right) = self.evaluate_lag_score(base_end, window_len, refined_lag + 1);
            let denom = s_left - 2.0 * s_mid + s_right;
            if abs_f32(denom) > 1.0e-6 {
                let delta = clamp_f32(0.5 * (s_left - s_right) / denom, -0.5, 0.5);
                (refined_lag as f32) + delta
            } else {
                refined_lag as f32
            }
        } else {
            refined_lag as f32
        };

        let confidence = clamp_f32(refined_corr, 0.0, 1.0);
        self.voicing_confidence = confidence;
        let was_voiced = self.is_voiced;
        self.is_voiced = confidence >= self.config.voicing_threshold;
        if self.is_voiced {
            if was_voiced {
                self.estimated_period = self.estimated_period * 0.65 + fractional_lag * 0.35;
            } else {
                self.estimated_period = fractional_lag;
            }
            self.estimated_period = clamp_f32(
                self.estimated_period,
                self.min_lag as f32,
                self.max_lag as f32,
            );
        }
    }

    fn evaluate_lag_score(&self, base_end: usize, window_len: usize, lag: usize) -> (f32, f32) {
        let compare_len = if window_len > lag {
            window_len - lag
        } else {
            return (0.0, -1.0);
        };
        let step = 2_usize;
        let mut dot = 0.0_f32;
        let mut e0 = 0.0_f32;
        let mut e1 = 0.0_f32;
        let mut amdf = 0.0_f32;
        let mut abs_sum = 0.0_f32;
        let mut idx = 0_usize;
        while idx < compare_len {
            let a = self.read_analysis_offset(base_end, idx);
            let b = self.read_analysis_offset(base_end, idx + lag);
            dot += a * b;
            e0 += a * a;
            e1 += b * b;
            amdf += abs_f32(a - b);
            abs_sum += abs_f32(a) + abs_f32(b);
            idx += step;
        }
        let denom = sqrt_f32(e0 * e1);
        if denom <= 1.0e-9 {
            return (0.0, -1.0);
        }
        let norm_corr = dot / denom;
        let norm_amdf = if abs_sum > 1.0e-9 {
            amdf / abs_sum
        } else {
            1.0
        };
        let hybrid_score = norm_corr / (1.0 + norm_amdf);
        (norm_corr, hybrid_score)
    }

    fn read_analysis_offset(&self, base_end: usize, back_offset: usize) -> f32 {
        let idx = base_end.wrapping_sub(back_offset) & ANALYSIS_RING_MASK;
        self.analysis_ring[idx]
    }

    fn read_analysis_interp(&self, pos_f: f32) -> f32 {
        let base_i = floor_f32(pos_f) as i64;
        let frac = pos_f - (base_i as f32);
        let idx0 = (base_i.rem_euclid(ANALYSIS_RING_CAPACITY as i64)) as usize;
        let idx1 = (idx0 + 1) & ANALYSIS_RING_MASK;
        let s0 = self.analysis_ring[idx0];
        let s1 = self.analysis_ring[idx1];
        s0 + frac * (s1 - s0)
    }

    fn locate_pitch_mark_center(&self, nominal_center: usize, period_samples: usize) -> usize {
        if abs_f32(self.pitch_ratio - 1.0) < 1.0e-4 || !self.is_voiced {
            return nominal_center;
        }
        let half_search = clamp_usize(period_samples / 2, 4, MAX_PITCH_PERIOD / 2);
        let mut best_pos = nominal_center;
        let mut best_val = f32::NEG_INFINITY;
        let mut offset = 0_usize;
        while offset <= half_search * 2 {
            let candidate = nominal_center
                .wrapping_sub(half_search)
                .wrapping_add(offset);
            let val = self.analysis_ring[candidate & ANALYSIS_RING_MASK];
            if val > best_val {
                best_val = val;
                best_pos = candidate;
            }
            offset += 1;
        }
        best_pos
    }

    fn synthesize_grain(&mut self) -> f32 {
        let period = clamp_f32(
            self.estimated_period,
            self.min_lag as f32,
            self.max_lag as f32,
        );
        let ratio = self.pitch_ratio;
        let synth_hop = clamp_f32(period / ratio, 8.0, MAX_GRAIN_HALF_LEN as f32);

        let raw_half_len = if ratio >= 1.0 {
            synth_hop
        } else {
            let formant = self.config.formant_preservation;
            period + (1.0 - formant) * (synth_hop - period)
        };
        let half_len = clamp_usize(
            round_f32(raw_half_len) as usize,
            MIN_PITCH_PERIOD / 2,
            MAX_GRAIN_HALF_LEN,
        );
        let window_len = half_len * 2;

        let nominal_analysis_center = self.write_pos.wrapping_sub(ANALYSIS_DELAY);
        let analysis_center =
            self.locate_pitch_mark_center(nominal_analysis_center, round_f32(period) as usize);
        let synth_center = self.synth_read_pos.wrapping_add(OLA_LATENCY);

        let grain_rate = 1.0 + (1.0 - self.config.formant_preservation) * (ratio - 1.0);
        let analysis_center_f = (analysis_center & ANALYSIS_RING_MASK) as f32;

        let mut i = 0_usize;
        while i < window_len {
            let rel = (i as isize) - (half_len as isize);
            let weight = hann_window_sample(i, window_len);
            let sample = if abs_f32(grain_rate - 1.0) < 1.0e-5 {
                let src_idx = analysis_center.wrapping_add_signed(rel) & ANALYSIS_RING_MASK;
                self.analysis_ring[src_idx]
            } else {
                self.read_analysis_interp(analysis_center_f + (rel as f32) * grain_rate)
            };
            let dst_idx = synth_center.wrapping_add_signed(rel) & SYNTH_RING_MASK;
            self.synth_ring[dst_idx] += sample * weight;
            self.weight_ring[dst_idx] += weight;
            i += 1;
        }

        self.grains_synthesized = self.grains_synthesized.saturating_add(1);
        synth_hop
    }
}

pub fn semitones_cents_to_ratio(semitones: f32, cents: f32) -> f32 {
    let total_semitones = semitones + cents * 0.01;
    exp2_f32(total_semitones / 12.0)
}

pub fn hann_window_sample(index: usize, length: usize) -> f32 {
    if length <= 1 || index >= length {
        return 0.0;
    }
    let phase = TAU_F32 * (index as f32) / (length as f32);
    0.5 * (1.0 - cos_f32(phase))
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn clamp_usize(x: usize, lo: usize, hi: usize) -> usize {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn sanitize_finite(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn floor_f32(x: f32) -> f32 {
    let xi = x as i64;
    let xf = xi as f32;
    if x < xf { xf - 1.0 } else { xf }
}

fn round_f32(x: f32) -> f32 {
    if x >= 0.0 {
        floor_f32(x + 0.5)
    } else {
        -floor_f32(-x + 0.5)
    }
}

fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let half = 0.5 * x;
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1fc0_0000;
    let mut y = f32::from_bits(approx_bits);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    if y <= 0.0 { half } else { y }
}

fn cos_f32(x: f32) -> f32 {
    let k = floor_f32((x + PI_F32) / TAU_F32);
    let mut r = abs_f32(x - k * TAU_F32);
    let mut sign = 1.0_f32;
    if r > FRAC_PI_2_F32 {
        r = PI_F32 - r;
        sign = -1.0;
    }
    let r2 = r * r;
    let poly =
        1.0 - r2 * (0.5 - r2 * (0.041_666_668 - r2 * (0.001_388_888_9 - r2 * 0.000_024_801_587)));
    sign * poly
}

fn exp2_f32(x: f32) -> f32 {
    let clamped = clamp_f32(x, -20.0, 20.0);
    let n_f = floor_f32(clamped);
    let n = n_f as i32;
    let frac = clamped - n_f;
    let z = frac * LN_2_F32;
    let exp_frac = 1.0
        + z * (1.0
            + z * (0.5
                + z * (0.166_666_67
                    + z * (0.041_666_668 + z * (0.008_333_334 + z * 0.001_388_888_9)))));
    let pow2_n = f32::from_bits(((n + 127) as u32) << 23);
    pow2_n * exp_frac
}
