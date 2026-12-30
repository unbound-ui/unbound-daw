use std::f64::consts::{FRAC_PI_2, PI, TAU};

use serde::{Deserialize, Serialize};

use super::CabConvolverError;
use super::fft::{CabRadix2Fft, Complex};
use super::partitioned_conv::MAX_IR_SAMPLES;

pub const DEFAULT_PROCEDURAL_IR_SAMPLES_48K: usize = 2048;
pub const CAB_PREVIEW_POINTS: usize = 64;
pub const MIN_AXIS_OFFSET: f64 = 0.0;
pub const MAX_AXIS_OFFSET: f64 = 1.0;
pub const MIN_DISTANCE_CM: f64 = 2.0;
pub const MAX_DISTANCE_CM: f64 = 40.0;
pub const MIN_ANGLE_DEG: f64 = 0.0;
pub const MAX_ANGLE_DEG: f64 = 45.0;
pub const MIN_MIC_B_DELAY_MS: f64 = 0.0;
pub const MAX_MIC_B_DELAY_MS: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CabModel {
    OpenBack1x12,
    ClosedBack2x12,
    Vintage4x12,
    Bass8x10,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MicModel {
    Dynamic57,
    Condenser414,
    Ribbon121,
    BassDynamic52,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MicPlacementSpec {
    pub mic: MicModel,
    pub axis_offset: f64,
    pub distance_cm: f64,
    pub angle_deg: f64,
}

impl MicPlacementSpec {
    pub fn new(mic: MicModel, axis_offset: f64, distance_cm: f64, angle_deg: f64) -> Self {
        Self {
            mic,
            axis_offset,
            distance_cm,
            angle_deg,
        }
    }

    pub fn validate(&self) -> Result<(), CabConvolverError> {
        if !self.axis_offset.is_finite()
            || !(MIN_AXIS_OFFSET..=MAX_AXIS_OFFSET).contains(&self.axis_offset)
        {
            return Err(CabConvolverError::InvalidParam {
                name: "axis_offset",
                value: self.axis_offset,
            });
        }
        if !self.distance_cm.is_finite()
            || !(MIN_DISTANCE_CM..=MAX_DISTANCE_CM).contains(&self.distance_cm)
        {
            return Err(CabConvolverError::InvalidParam {
                name: "distance_cm",
                value: self.distance_cm,
            });
        }
        if !self.angle_deg.is_finite() || !(MIN_ANGLE_DEG..=MAX_ANGLE_DEG).contains(&self.angle_deg)
        {
            return Err(CabConvolverError::InvalidParam {
                name: "angle_deg",
                value: self.angle_deg,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DualMicSpec {
    pub cab: CabModel,
    pub mic_a: MicPlacementSpec,
    pub mic_b: MicPlacementSpec,
    pub mic_b_invert_phase: bool,
    pub mic_b_delay_ms: f64,
    pub blend: f64,
}

impl DualMicSpec {
    pub fn validate(&self) -> Result<(), CabConvolverError> {
        self.mic_a.validate()?;
        self.mic_b.validate()?;
        if !self.mic_b_delay_ms.is_finite()
            || !(MIN_MIC_B_DELAY_MS..=MAX_MIC_B_DELAY_MS).contains(&self.mic_b_delay_ms)
        {
            return Err(CabConvolverError::InvalidParam {
                name: "mic_b_delay_ms",
                value: self.mic_b_delay_ms,
            });
        }
        if !self.blend.is_finite() || !(0.0..=1.0).contains(&self.blend) {
            return Err(CabConvolverError::InvalidParam {
                name: "blend",
                value: self.blend,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FreqResponsePoint {
    pub freq_hz: f64,
    pub magnitude_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProceduralCabIr {
    pub ir_samples: Vec<f64>,
    pub sample_rate_hz: u32,
    pub freq_response_64: [FreqResponsePoint; CAB_PREVIEW_POINTS],
}

#[derive(Debug, Clone, Copy)]
struct BiquadFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadFilter {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn lowpass(sample_rate: f64, freq_hz: f64, q: f64) -> Self {
        let clamped_f = freq_hz.clamp(20.0, sample_rate * 0.46);
        let clamped_q = q.max(0.1);
        let omega = TAU * clamped_f / sample_rate;
        let (sin_w, cos_w) = omega.sin_cos();
        let alpha = sin_w / (2.0 * clamped_q);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cos_w) * 0.5) / a0,
            b1: (1.0 - cos_w) / a0,
            b2: ((1.0 - cos_w) * 0.5) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn highpass(sample_rate: f64, freq_hz: f64, q: f64) -> Self {
        let clamped_f = freq_hz.clamp(15.0, sample_rate * 0.45);
        let clamped_q = q.max(0.1);
        let omega = TAU * clamped_f / sample_rate;
        let (sin_w, cos_w) = omega.sin_cos();
        let alpha = sin_w / (2.0 * clamped_q);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cos_w) * 0.5) / a0,
            b1: -(1.0 + cos_w) / a0,
            b2: ((1.0 + cos_w) * 0.5) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn peaking(sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        if gain_db.abs() < 1e-6 {
            return Self::identity();
        }
        let clamped_f = freq_hz.clamp(20.0, sample_rate * 0.46);
        let clamped_q = q.max(0.1);
        let a = 10.0f64.powf(gain_db / 40.0);
        let omega = TAU * clamped_f / sample_rate;
        let (sin_w, cos_w) = omega.sin_cos();
        let alpha = sin_w / (2.0 * clamped_q);
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos_w) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha / a) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn low_shelf(sample_rate: f64, freq_hz: f64, slope: f64, gain_db: f64) -> Self {
        if gain_db.abs() < 1e-6 {
            return Self::identity();
        }
        let clamped_f = freq_hz.clamp(20.0, sample_rate * 0.45);
        let a = 10.0f64.powf(gain_db / 40.0);
        let omega = TAU * clamped_f / sample_rate;
        let (sin_w, cos_w) = omega.sin_cos();
        let s = slope.clamp(0.1, 2.0);
        let alpha = (sin_w * 0.5) * ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).max(0.0).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha;
        Self {
            b0: (a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha)) / a0,
            b1: (2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w)) / a0,
            b2: (a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha)) / a0,
            a1: (-2.0 * ((a - 1.0) + (a + 1.0) * cos_w)) / a0,
            a2: ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn high_shelf(sample_rate: f64, freq_hz: f64, slope: f64, gain_db: f64) -> Self {
        if gain_db.abs() < 1e-6 {
            return Self::identity();
        }
        let clamped_f = freq_hz.clamp(20.0, sample_rate * 0.46);
        let a = 10.0f64.powf(gain_db / 40.0);
        let omega = TAU * clamped_f / sample_rate;
        let (sin_w, cos_w) = omega.sin_cos();
        let s = slope.clamp(0.1, 2.0);
        let alpha = (sin_w * 0.5) * ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).max(0.0).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha;
        Self {
            b0: (a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha)) / a0,
            b1: (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w)) / a0,
            b2: (a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha)) / a0,
            a1: (2.0 * ((a - 1.0) - (a + 1.0) * cos_w)) / a0,
            a2: ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

pub fn synthesize_dual_mic_cab_ir(
    spec: &DualMicSpec,
    sample_rate_hz: u32,
) -> Result<ProceduralCabIr, CabConvolverError> {
    if !(8_000..=192_000).contains(&sample_rate_hz) {
        return Err(CabConvolverError::InvalidSampleRate(sample_rate_hz));
    }
    spec.validate()?;

    let ir_len = (((f64::from(sample_rate_hz) / 48_000.0)
        * (DEFAULT_PROCEDURAL_IR_SAMPLES_48K as f64))
        .round() as usize)
        .clamp(256, MAX_IR_SAMPLES);

    let ir_a = synthesize_single_mic_ir(spec.cab, spec.mic_a, sample_rate_hz, ir_len);
    let ir_b_raw = synthesize_single_mic_ir(spec.cab, spec.mic_b, sample_rate_hz, ir_len);

    let delay_samples = (spec.mic_b_delay_ms * 1e-3) * f64::from(sample_rate_hz);
    let ir_b = apply_fractional_delay(&ir_b_raw, delay_samples);

    let phase_sign = if spec.mic_b_invert_phase { -1.0 } else { 1.0 };
    let angle = spec.blend * FRAC_PI_2;
    let gain_a = angle.cos();
    let gain_b = angle.sin() * phase_sign;

    let mut combined = vec![0.0f64; ir_len];
    for i in 0..ir_len {
        combined[i] = gain_a * ir_a[i] + gain_b * ir_b[i];
    }

    let fade_len = 64usize.min(ir_len / 4);
    if fade_len > 0 {
        let start = ir_len - fade_len;
        for i in 0..fade_len {
            let t = (i as f64) / (fade_len as f64);
            let win = 0.5 * (1.0 + (PI * t).cos());
            combined[start + i] *= win;
        }
    }

    let energy = combined.iter().map(|&v| v * v).sum::<f64>().sqrt();
    if energy > 1e-12 {
        let target_energy = 0.5;
        let scale = target_energy / energy;
        for sample in &mut combined {
            *sample *= scale;
        }
    }

    let freq_response_64 = compute_log_frequency_response_64(&combined, sample_rate_hz)?;

    Ok(ProceduralCabIr {
        ir_samples: combined,
        sample_rate_hz,
        freq_response_64,
    })
}

fn synthesize_single_mic_ir(
    cab: CabModel,
    placement: MicPlacementSpec,
    sample_rate_hz: u32,
    ir_len: usize,
) -> Vec<f64> {
    let sr = f64::from(sample_rate_hz);
    let mut filters = build_cab_filters(cab, sr);
    append_mic_filters(&mut filters, placement.mic, sr);
    append_placement_filters(&mut filters, placement, sr);

    let mut dry_ir = vec![0.0f64; ir_len];
    for (idx, slot) in dry_ir.iter_mut().enumerate() {
        let mut s = if idx == 0 { 1.0 } else { 0.0 };
        for filter in &mut filters {
            s = filter.process(s);
        }
        *slot = s;
    }

    add_early_cabinet_reflections(&mut dry_ir, cab, placement.distance_cm, sr);
    dry_ir
}

fn build_cab_filters(cab: CabModel, sr: f64) -> Vec<BiquadFilter> {
    match cab {
        CabModel::OpenBack1x12 => vec![
            BiquadFilter::highpass(sr, 78.0, 0.72),
            BiquadFilter::peaking(sr, 110.0, 1.8, 3.8),
            BiquadFilter::peaking(sr, 420.0, 1.2, -1.8),
            BiquadFilter::peaking(sr, 2_300.0, 1.3, 2.2),
            BiquadFilter::lowpass(sr, 5_800.0, 0.78),
            BiquadFilter::lowpass(sr, 7_200.0, 0.707),
        ],
        CabModel::ClosedBack2x12 => vec![
            BiquadFilter::highpass(sr, 68.0, 0.78),
            BiquadFilter::peaking(sr, 95.0, 2.2, 4.8),
            BiquadFilter::peaking(sr, 650.0, 1.4, 2.0),
            BiquadFilter::peaking(sr, 2_600.0, 1.5, 3.0),
            BiquadFilter::lowpass(sr, 5_400.0, 0.82),
            BiquadFilter::lowpass(sr, 6_800.0, 0.707),
        ],
        CabModel::Vintage4x12 => vec![
            BiquadFilter::highpass(sr, 60.0, 0.80),
            BiquadFilter::peaking(sr, 85.0, 2.0, 5.4),
            BiquadFilter::peaking(sr, 380.0, 1.1, -2.6),
            BiquadFilter::peaking(sr, 2_800.0, 1.9, 4.4),
            BiquadFilter::lowpass(sr, 5_000.0, 0.88),
            BiquadFilter::lowpass(sr, 6_500.0, 0.80),
        ],
        CabModel::Bass8x10 => vec![
            BiquadFilter::highpass(sr, 36.0, 0.76),
            BiquadFilter::peaking(sr, 55.0, 1.8, 6.2),
            BiquadFilter::peaking(sr, 240.0, 1.0, -2.0),
            BiquadFilter::peaking(sr, 1_200.0, 1.4, 2.6),
            BiquadFilter::lowpass(sr, 3_600.0, 0.75),
            BiquadFilter::lowpass(sr, 4_500.0, 0.707),
        ],
    }
}

fn append_mic_filters(filters: &mut Vec<BiquadFilter>, mic: MicModel, sr: f64) {
    match mic {
        MicModel::Dynamic57 => {
            filters.push(BiquadFilter::highpass(sr, 95.0, 0.707));
            filters.push(BiquadFilter::peaking(sr, 3_900.0, 1.5, 4.2));
            filters.push(BiquadFilter::high_shelf(sr, 6_200.0, 0.9, -2.5));
        }
        MicModel::Condenser414 => {
            filters.push(BiquadFilter::highpass(sr, 35.0, 0.707));
            filters.push(BiquadFilter::high_shelf(sr, 7_500.0, 0.85, 2.8));
            filters.push(BiquadFilter::peaking(sr, 2_000.0, 0.9, 0.8));
        }
        MicModel::Ribbon121 => {
            filters.push(BiquadFilter::low_shelf(sr, 220.0, 0.8, 3.0));
            filters.push(BiquadFilter::high_shelf(sr, 3_200.0, 0.85, -6.5));
            filters.push(BiquadFilter::lowpass(sr, 5_600.0, 0.707));
        }
        MicModel::BassDynamic52 => {
            filters.push(BiquadFilter::peaking(sr, 72.0, 1.5, 5.2));
            filters.push(BiquadFilter::peaking(sr, 420.0, 1.2, -3.2));
            filters.push(BiquadFilter::peaking(sr, 2_500.0, 1.6, 2.8));
            filters.push(BiquadFilter::lowpass(sr, 5_200.0, 0.707));
        }
    }
}

fn append_placement_filters(filters: &mut Vec<BiquadFilter>, placement: MicPlacementSpec, sr: f64) {
    let axis = placement.axis_offset;
    let breakup_freq = 5_200.0 - 3_000.0 * axis;
    let breakup_gain = 3.2 - 3.8 * axis;
    let axis_lpf_freq = 9_500.0 * (3_200.0 / 9_500.0f64).powf(axis);
    filters.push(BiquadFilter::peaking(sr, breakup_freq, 1.8, breakup_gain));
    filters.push(BiquadFilter::lowpass(sr, axis_lpf_freq, 0.72));

    let dist_norm = (placement.distance_cm - MIN_DISTANCE_CM) / (MAX_DISTANCE_CM - MIN_DISTANCE_CM);
    let proximity_factor = (MIN_DISTANCE_CM / placement.distance_cm).powf(0.75);
    let proximity_db = match placement.mic {
        MicModel::Ribbon121 => 7.2 * proximity_factor,
        MicModel::Dynamic57 | MicModel::BassDynamic52 => 5.5 * proximity_factor,
        MicModel::Condenser414 => 4.2 * proximity_factor,
    };
    filters.push(BiquadFilter::low_shelf(sr, 145.0, 0.85, proximity_db));

    let air_absorption_db = -4.5 * dist_norm;
    filters.push(BiquadFilter::high_shelf(
        sr,
        5_000.0,
        0.85,
        air_absorption_db,
    ));

    let angle_norm = placement.angle_deg / MAX_ANGLE_DEG;
    let off_axis_lpf = 11_000.0 * (3_000.0 / 11_000.0f64).powf(angle_norm);
    let off_axis_shelf_db = -5.0 * angle_norm;
    filters.push(BiquadFilter::lowpass(sr, off_axis_lpf, 0.707));
    filters.push(BiquadFilter::high_shelf(
        sr,
        3_500.0,
        0.85,
        off_axis_shelf_db,
    ));
}

fn add_early_cabinet_reflections(ir: &mut [f64], cab: CabModel, distance_cm: f64, sr: f64) {
    let dist_norm = (distance_cm - MIN_DISTANCE_CM) / (MAX_DISTANCE_CM - MIN_DISTANCE_CM);
    let base_gain = 0.04 + 0.10 * dist_norm;
    let taps_ms: [(f64, f64); 3] = match cab {
        CabModel::OpenBack1x12 => [
            (1.6 + 0.04 * distance_cm, -base_gain * 0.95),
            (3.4 + 0.08 * distance_cm, base_gain * 0.60),
            (6.2 + 0.12 * distance_cm, -base_gain * 0.35),
        ],
        CabModel::ClosedBack2x12 => [
            (1.9 + 0.04 * distance_cm, base_gain * 0.65),
            (4.1 + 0.07 * distance_cm, -base_gain * 0.40),
            (7.5 + 0.10 * distance_cm, base_gain * 0.22),
        ],
        CabModel::Vintage4x12 => [
            (2.2 + 0.05 * distance_cm, base_gain * 0.75),
            (4.8 + 0.08 * distance_cm, -base_gain * 0.45),
            (8.6 + 0.11 * distance_cm, base_gain * 0.25),
        ],
        CabModel::Bass8x10 => [
            (2.6 + 0.05 * distance_cm, base_gain * 0.70),
            (5.5 + 0.09 * distance_cm, -base_gain * 0.42),
            (9.8 + 0.12 * distance_cm, base_gain * 0.24),
        ],
    };

    let original = ir.to_vec();
    let len = ir.len();
    for &(delay_ms, gain) in &taps_ms {
        let delay_samples = ((delay_ms * 1e-3) * sr).round() as usize;
        if delay_samples == 0 || delay_samples >= len {
            continue;
        }
        let mut lp_state = 0.0f64;
        let lp_coeff = 0.35;
        for i in delay_samples..len {
            let src = original[i - delay_samples];
            lp_state += lp_coeff * (src - lp_state);
            ir[i] += gain * lp_state;
        }
    }
}

fn apply_fractional_delay(input: &[f64], delay_samples: f64) -> Vec<f64> {
    if delay_samples <= 1e-9 {
        return input.to_vec();
    }
    let len = input.len();
    let mut out = vec![0.0f64; len];
    for (n, dst) in out.iter_mut().enumerate() {
        let src_pos = (n as f64) - delay_samples;
        if src_pos < 0.0 {
            continue;
        }
        let idx = src_pos.floor() as isize;
        let frac = src_pos - (idx as f64);
        let y0 = sample_at(input, idx - 1);
        let y1 = sample_at(input, idx);
        let y2 = sample_at(input, idx + 1);
        let y3 = sample_at(input, idx + 2);
        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        *dst = ((c3 * frac + c2) * frac + c1) * frac + c0;
    }
    out
}

fn sample_at(buf: &[f64], idx: isize) -> f64 {
    if idx < 0 || (idx as usize) >= buf.len() {
        0.0
    } else {
        buf[idx as usize]
    }
}

pub fn compute_log_frequency_response_64(
    ir: &[f64],
    sample_rate_hz: u32,
) -> Result<[FreqResponsePoint; CAB_PREVIEW_POINTS], CabConvolverError> {
    if !(8_000..=192_000).contains(&sample_rate_hz) {
        return Err(CabConvolverError::InvalidSampleRate(sample_rate_hz));
    }
    if ir.is_empty() {
        return Err(CabConvolverError::EmptyIr);
    }

    let fft_size = ir.len().next_power_of_two().clamp(2048, 32_768);
    let fft = CabRadix2Fft::new(fft_size)?;
    let mut scratch = vec![Complex::ZERO; fft_size];
    let mut bins = vec![Complex::ZERO; fft.spectrum_bins()];
    fft.real_forward_into(ir, &mut scratch, &mut bins);

    let sr = f64::from(sample_rate_hz);
    let nyquist = sr * 0.5;
    let min_hz = 20.0f64;
    let max_hz = 20_000.0f64.min(nyquist * 0.99);
    let ratio = max_hz / min_hz;
    let max_bin = bins.len().saturating_sub(1);

    let mut out = [FreqResponsePoint {
        freq_hz: min_hz,
        magnitude_db: -120.0,
    }; CAB_PREVIEW_POINTS];

    for (i, point) in out.iter_mut().enumerate() {
        let t = (i as f64) / ((CAB_PREVIEW_POINTS - 1) as f64);
        let freq_hz = min_hz * ratio.powf(t);
        let bin_f = (freq_hz / sr) * (fft_size as f64);
        let idx0 = (bin_f.floor() as usize).min(max_bin);
        let idx1 = (idx0 + 1).min(max_bin);
        let frac = (bin_f - (idx0 as f64)).clamp(0.0, 1.0);
        let mag0 = bins[idx0].norm();
        let mag1 = bins[idx1].norm();
        let mag = mag0 + (mag1 - mag0) * frac;
        let magnitude_db = 20.0 * mag.max(1e-6).log10();
        *point = FreqResponsePoint {
            freq_hz,
            magnitude_db,
        };
    }

    Ok(out)
}
