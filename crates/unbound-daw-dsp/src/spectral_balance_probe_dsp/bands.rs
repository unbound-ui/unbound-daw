use core::f64::consts::{FRAC_1_SQRT_2, PI};

use super::sanitize::MIN_DB_FLOOR;

pub const PROBE_BAND_COUNT: usize = 8;
pub const PROBE_CROSSOVER_HZ: [f32; PROBE_BAND_COUNT - 1] =
    [60.0, 120.0, 250.0, 500.0, 1000.0, 2500.0, 6000.0];
pub const PROBE_BAND_CENTERS_HZ: [f32; PROBE_BAND_COUNT] =
    [40.0, 85.0, 175.0, 350.0, 700.0, 1580.0, 3870.0, 10000.0];
pub const DEFAULT_PINK_TARGET_DB: [f32; PROBE_BAND_COUNT] =
    [0.0, -3.0, -6.0, -9.0, -12.0, -15.0, -18.0, -21.0];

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
    pub fn bypass() -> Self {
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

    pub fn lowpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let clamped_sr = sample_rate_hz.max(8000.0);
        let max_freq = (clamped_sr * 0.45).max(20.0);
        let fc = freq_hz.clamp(10.0, max_freq);
        let safe_q = q.max(0.1);
        let w0 = 2.0 * PI * fc / clamped_sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1 = (1.0 - cos_w0) * inv_a0;
        let b0 = b1 * 0.5;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn highpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let clamped_sr = sample_rate_hz.max(8000.0);
        let max_freq = (clamped_sr * 0.45).max(20.0);
        let fc = freq_hz.clamp(10.0, max_freq);
        let safe_q = q.max(0.1);
        let w0 = 2.0 * PI * fc / clamped_sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = (1.0 + cos_w0) * 0.5 * inv_a0;
        let b1 = -(1.0 + cos_w0) * inv_a0;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn bandpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let clamped_sr = sample_rate_hz.max(8000.0);
        let max_freq = (clamped_sr * 0.45).max(20.0);
        let fc = freq_hz.clamp(10.0, max_freq);
        let safe_q = q.max(0.1);
        let w0 = 2.0 * PI * fc / clamped_sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = alpha * inv_a0;
        Self {
            b0,
            b1: 0.0,
            b2: -b0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * out + self.z2;
        let next_z2 = self.b2 * input - self.a2 * out;
        self.z1 = if next_z1.abs() < 1.0e-30 || !next_z1.is_finite() {
            0.0
        } else {
            next_z1
        };
        self.z2 = if next_z2.abs() < 1.0e-30 || !next_z2.is_finite() {
            0.0
        } else {
            next_z2
        };
        if out.is_finite() { out } else { 0.0 }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkwitzRiley4 {
    stage1: BiquadFilter,
    stage2: BiquadFilter,
}

impl LinkwitzRiley4 {
    pub fn lowpass(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let f = BiquadFilter::lowpass(sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
        Self {
            stage1: f,
            stage2: f,
        }
    }

    pub fn highpass(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let f = BiquadFilter::highpass(sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
        Self {
            stage1: f,
            stage2: f,
        }
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        self.stage2.process(self.stage1.process(input))
    }

    pub fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EightBandFilterbank {
    lp_stages: [LinkwitzRiley4; PROBE_BAND_COUNT - 1],
    hp_stages: [LinkwitzRiley4; PROBE_BAND_COUNT - 1],
}

impl EightBandFilterbank {
    pub fn new(sample_rate_hz: f64) -> Self {
        let lp_stages = [
            LinkwitzRiley4::lowpass(sample_rate_hz, f64::from(PROBE_CROSSOVER_HZ[0])),
            LinkwitzRiley4::lowpass(sample_rate_hz, f64::from(PROBE_CROSSOVER_HZ[1])),
            LinkwitzRiley4::lowpass(sample_rate_hz, f64::from(PROBE_CROSSOVER_HZ[2])),
            LinkwitzRiley4::lowpass(sample_rate_hz, f64::from(PROBE_CROSSOVER_HZ[3])),
            LinkwitzRiley4::lowpass(sample_rate_hz, f64::from(PROBE_CROSSOVER_HZ[4])),
            LinkwitzRiley4::lowpass(sample_rate_hz, f64::from(PROBE_CROSSOVER_HZ[5])),
            LinkwitzRiley4::lowpass(sample_rate_hz, f64::from(PROBE_CROSSOVER_HZ[6])),
        ];
        let hp_stages = [
            LinkwitzRiley4::highpass(sample_rate_hz, f64::from(PROBE_CROSSOVER_HZ[0])),
            LinkwitzRiley4::highpass(sample_rate_hz, f64::from(PROBE_CROSSOVER_HZ[1])),
            LinkwitzRiley4::highpass(sample_rate_hz, f64::from(PROBE_CROSSOVER_HZ[2])),
            LinkwitzRiley4::highpass(sample_rate_hz, f64::from(PROBE_CROSSOVER_HZ[3])),
            LinkwitzRiley4::highpass(sample_rate_hz, f64::from(PROBE_CROSSOVER_HZ[4])),
            LinkwitzRiley4::highpass(sample_rate_hz, f64::from(PROBE_CROSSOVER_HZ[5])),
            LinkwitzRiley4::highpass(sample_rate_hz, f64::from(PROBE_CROSSOVER_HZ[6])),
        ];
        Self {
            lp_stages,
            hp_stages,
        }
    }

    pub fn reset(&mut self) {
        for stage in &mut self.lp_stages {
            stage.reset();
        }
        for stage in &mut self.hp_stages {
            stage.reset();
        }
    }

    #[inline]
    pub fn split_sample(&mut self, input: f64) -> [f32; PROBE_BAND_COUNT] {
        let mut out = [0.0_f32; PROBE_BAND_COUNT];
        let mut remainder = input;
        let mut i = 0;
        while i < PROBE_BAND_COUNT - 1 {
            let low = self.lp_stages[i].process(remainder);
            let high = self.hp_stages[i].process(remainder);
            out[i] = low as f32;
            remainder = high;
            i += 1;
        }
        out[PROBE_BAND_COUNT - 1] = remainder as f32;
        out
    }
}

pub fn compute_spectral_tilt_db_per_oct(band_energies_db: &[f32; PROBE_BAND_COUNT]) -> f32 {
    let mut active_count = 0.0_f64;
    let mut sum_x = 0.0_f64;
    let mut sum_y = 0.0_f64;
    let mut i = 0;
    while i < PROBE_BAND_COUNT {
        let y = f64::from(band_energies_db[i]);
        if y.is_finite() && y > f64::from(MIN_DB_FLOOR) + 1.0 {
            let x = f64::from(PROBE_BAND_CENTERS_HZ[i]).log2();
            sum_x += x;
            sum_y += y;
            active_count += 1.0;
        }
        i += 1;
    }
    if active_count < 2.0 {
        return 0.0;
    }
    let mean_x = sum_x / active_count;
    let mean_y = sum_y / active_count;
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    let mut j = 0;
    while j < PROBE_BAND_COUNT {
        let y = f64::from(band_energies_db[j]);
        if y.is_finite() && y > f64::from(MIN_DB_FLOOR) + 1.0 {
            let dx = f64::from(PROBE_BAND_CENTERS_HZ[j]).log2() - mean_x;
            let dy = y - mean_y;
            num += dx * dy;
            den += dx * dx;
        }
        j += 1;
    }
    if den <= 1.0e-12 {
        return 0.0;
    }
    (num / den).clamp(-24.0, 24.0) as f32
}

pub fn compute_low_mid_ratio_db(band_energies_db: &[f32; PROBE_BAND_COUNT]) -> f32 {
    let low_mid = 0.5 * (band_energies_db[2] + band_energies_db[3]);
    let upper_mid = 0.5 * (band_energies_db[5] + band_energies_db[6]);
    let diff = low_mid - upper_mid;
    if diff.is_finite() {
        diff.clamp(-60.0, 60.0)
    } else {
        0.0
    }
}

pub fn compute_resonance_prominence(band_energies_db: &[f32; PROBE_BAND_COUNT]) -> (f32, f32) {
    let mut max_band_energy = MIN_DB_FLOOR;
    let mut k = 0;
    while k < PROBE_BAND_COUNT {
        if band_energies_db[k].is_finite() && band_energies_db[k] > max_band_energy {
            max_band_energy = band_energies_db[k];
        }
        k += 1;
    }
    let active_floor = (max_band_energy - 24.0).max(MIN_DB_FLOOR + 1.0);
    let mut best_prom = 0.0_f32;
    let mut best_freq = PROBE_BAND_CENTERS_HZ[4];
    let mut i = 1;
    while i < PROBE_BAND_COUNT - 1 {
        let center = band_energies_db[i];
        let left = band_energies_db[i - 1];
        let right = band_energies_db[i + 1];
        let neighbor_avg = 0.5 * (left + right);
        if center.is_finite()
            && neighbor_avg.is_finite()
            && center > active_floor
            && center >= left
            && center >= right
        {
            let prom = center - neighbor_avg;
            if prom > best_prom {
                best_prom = prom;
                best_freq = PROBE_BAND_CENTERS_HZ[i];
            }
        }
        i += 1;
    }
    (best_prom.clamp(0.0, 60.0), best_freq)
}

pub fn compute_band_masking_ratios(
    primary_db: &[f32; PROBE_BAND_COUNT],
    masker_db: &[f32; PROBE_BAND_COUNT],
) -> ([f32; PROBE_BAND_COUNT], f32, usize) {
    let mut scores = [0.0_f32; PROBE_BAND_COUNT];
    let mut weighted_sum = 0.0_f64;
    let mut total_weight = 0.0_f64;
    let mut worst_band = 0_usize;
    let mut worst_score = 0.0_f32;
    let mut i = 0;
    while i < PROBE_BAND_COUNT {
        let p = primary_db[i];
        let m = masker_db[i];
        if p > MIN_DB_FLOOR + 6.0 && m > MIN_DB_FLOOR + 6.0 {
            let diff = f64::from(m - p);
            let overlap = 1.0 / (1.0 + (-(diff + 3.0) * 0.35).exp());
            let score = overlap.clamp(0.0, 1.0) as f32;
            scores[i] = score;
            let weight = 10.0_f64.powf((f64::from(p) + 60.0) * 0.05).max(0.0);
            weighted_sum += f64::from(score) * weight;
            total_weight += weight;
            if score > worst_score {
                worst_score = score;
                worst_band = i;
            }
        }
        i += 1;
    }
    let global = if total_weight > 1.0e-12 {
        (weighted_sum / total_weight).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    (scores, global, worst_band)
}
