use std::f64::consts::PI;

use unbound_daw_core::acoustic::SILENCE_DBFS;
use unbound_daw_core::timebase::SampleRate;

use crate::smoother::flush_denormal;
use crate::telemetry::linear_to_dbfs;

pub const MIX_DOCTOR_BAND_COUNT: usize = 24;

pub const MIX_DOCTOR_BAND_CENTERS_HZ: [f64; MIX_DOCTOR_BAND_COUNT] = [
    31.5, 45.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0, 630.0, 800.0,
    1_000.0, 1_250.0, 1_600.0, 2_000.0, 2_500.0, 3_150.0, 4_000.0, 5_000.0, 8_000.0, 16_000.0,
];

pub const HARSHNESS_BAND_START_INDEX: usize = 17;
pub const HARSHNESS_BAND_END_INDEX: usize = 21;
pub const ONE_THIRD_OCTAVE_Q: f64 = 4.318_472_663_584_452;
pub const ACTIVE_BAND_THRESHOLD_LINEAR_SQ: f64 = 1.584_893_192_461_114e-5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadFilter {
    pub fn normalized(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        let inv_a0 = if a0.is_finite() && a0.abs() > 1.0e-18 {
            1.0 / a0
        } else {
            1.0
        };
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn bandpass_zero_db_peak(center_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let freq = center_hz.clamp(15.0, sr * 0.45);
        let safe_q = q.clamp(0.25, 24.0);
        let omega = 2.0 * PI * freq / sr;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * safe_q);
        let b0 = alpha;
        let b1 = 0.0;
        let b2 = -alpha;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        Self::normalized(b0, b1, b2, a0, a1, a2)
    }

    pub fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let clamped = cutoff_hz.clamp(10.0, sr * 0.45);
        let k = (PI * clamped / sr).tan();
        let k2 = k * k;
        let sqrt2 = std::f64::consts::SQRT_2;
        let a0 = 1.0 + sqrt2 * k + k2;
        Self::normalized(k2, 2.0 * k2, k2, a0, 2.0 * (k2 - 1.0), 1.0 - sqrt2 * k + k2)
    }

    pub fn butterworth_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let clamped = cutoff_hz.clamp(10.0, sr * 0.45);
        let k = (PI * clamped / sr).tan();
        let k2 = k * k;
        let sqrt2 = std::f64::consts::SQRT_2;
        let a0 = 1.0 + sqrt2 * k + k2;
        Self::normalized(1.0, -2.0, 1.0, a0, 2.0 * (k2 - 1.0), 1.0 - sqrt2 * k + k2)
    }

    pub fn process(&mut self, input: f64) -> f64 {
        let x = if input.is_finite() { input } else { 0.0 };
        let out = self.b0 * x + self.z1;
        self.z1 = flush_denormal(self.b1 * x - self.a1 * out + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * out);
        flush_denormal(out)
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectrumBandSnapshot {
    pub band_energies_dbfs: [f64; MIX_DOCTOR_BAND_COUNT],
    pub active_ratios: [f64; MIX_DOCTOR_BAND_COUNT],
    pub frame_count: u64,
}

impl SpectrumBandSnapshot {
    pub const fn silent() -> Self {
        Self {
            band_energies_dbfs: [SILENCE_DBFS; MIX_DOCTOR_BAND_COUNT],
            active_ratios: [0.0; MIX_DOCTOR_BAND_COUNT],
            frame_count: 0,
        }
    }

    pub fn peak_harsh_band(&self) -> (usize, f64, f64) {
        let mut best_idx = HARSHNESS_BAND_START_INDEX;
        let mut best_db = SILENCE_DBFS;
        let mut idx = HARSHNESS_BAND_START_INDEX;
        while idx <= HARSHNESS_BAND_END_INDEX {
            let db = self.band_energies_dbfs[idx];
            if db > best_db {
                best_db = db;
                best_idx = idx;
            }
            idx += 1;
        }
        (best_idx, MIX_DOCTOR_BAND_CENTERS_HZ[best_idx], best_db)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SpectrumAnalyzer24 {
    filters: [BiquadFilter; MIX_DOCTOR_BAND_COUNT],
    energy_sum_sq: [f64; MIX_DOCTOR_BAND_COUNT],
    active_frames: [u64; MIX_DOCTOR_BAND_COUNT],
    frame_count: u64,
}

impl SpectrumAnalyzer24 {
    pub fn new(sample_rate: SampleRate) -> Self {
        let sr = f64::from(sample_rate.get());
        let filters = std::array::from_fn(|idx| {
            BiquadFilter::bandpass_zero_db_peak(
                MIX_DOCTOR_BAND_CENTERS_HZ[idx],
                ONE_THIRD_OCTAVE_Q,
                sr,
            )
        });
        Self {
            filters,
            energy_sum_sq: [0.0; MIX_DOCTOR_BAND_COUNT],
            active_frames: [0; MIX_DOCTOR_BAND_COUNT],
            frame_count: 0,
        }
    }

    pub fn reset(&mut self) {
        for filter in &mut self.filters {
            filter.reset();
        }
        self.energy_sum_sq = [0.0; MIX_DOCTOR_BAND_COUNT];
        self.active_frames = [0; MIX_DOCTOR_BAND_COUNT];
        self.frame_count = 0;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) {
        let l = if left.is_finite() {
            f64::from(left)
        } else {
            0.0
        };
        let r = if right.is_finite() {
            f64::from(right)
        } else {
            0.0
        };
        let mono = 0.5 * (l + r);
        for idx in 0..MIX_DOCTOR_BAND_COUNT {
            let y = self.filters[idx].process(mono);
            let sq = y * y;
            self.energy_sum_sq[idx] += sq;
            if sq >= ACTIVE_BAND_THRESHOLD_LINEAR_SQ {
                self.active_frames[idx] += 1;
            }
        }
        self.frame_count += 1;
    }

    pub fn process_block(&mut self, left: &[f32], right: &[f32]) {
        let frames = left.len().min(right.len());
        for idx in 0..frames {
            self.process_frame(left[idx], right[idx]);
        }
    }

    pub fn snapshot(&self) -> SpectrumBandSnapshot {
        if self.frame_count == 0 {
            return SpectrumBandSnapshot::silent();
        }
        let inv_frames = 1.0 / (self.frame_count as f64);
        let mut band_energies_dbfs = [SILENCE_DBFS; MIX_DOCTOR_BAND_COUNT];
        let mut active_ratios = [0.0; MIX_DOCTOR_BAND_COUNT];
        for idx in 0..MIX_DOCTOR_BAND_COUNT {
            let rms = (self.energy_sum_sq[idx] * inv_frames).sqrt();
            band_energies_dbfs[idx] = linear_to_dbfs(rms);
            active_ratios[idx] = (self.active_frames[idx] as f64) * inv_frames;
        }
        SpectrumBandSnapshot {
            band_energies_dbfs,
            active_ratios,
            frame_count: self.frame_count,
        }
    }
}
