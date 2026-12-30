use super::engine::InpaintMode;
use super::fft::MAX_INPAINT_BINS;
use crate::smoother::flush_denormal;

const LOG_EPS: f64 = 1e-12;
const UNMASKED_THRESHOLD: f64 = 0.25;
const CLEAN_CLONE_THRESHOLD: f64 = 0.1;
const FREQ_NEIGHBOR_RADIUS: usize = 32;
const HISTORY_FRAMES: usize = 8;
const DIFF_FLOOR_DB: f64 = -96.0;
const MIN_GAIN_DB_ARG: f64 = 1e-6;

#[derive(Debug, Clone)]
pub struct SpectralFluxDetector {
    prev_mag: Vec<f64>,
    last_flux: f64,
    initialized: bool,
}

impl SpectralFluxDetector {
    pub fn new() -> Self {
        Self {
            prev_mag: vec![0.0_f64; MAX_INPAINT_BINS],
            last_flux: 0.0,
            initialized: false,
        }
    }

    pub fn reset(&mut self) {
        self.prev_mag.fill(0.0);
        self.last_flux = 0.0;
        self.initialized = false;
    }

    pub fn last_flux(&self) -> f64 {
        self.last_flux
    }

    pub fn compute_flux(&mut self, mag: &[f64], bins: usize) -> f64 {
        let count = bins.min(MAX_INPAINT_BINS).min(mag.len());
        if count == 0 {
            self.last_flux = 0.0;
            return 0.0;
        }

        if !self.initialized {
            let mut k = 0_usize;
            while k < count {
                self.prev_mag[k] = flush_denormal(mag[k]);
                k += 1;
            }
            self.initialized = true;
            self.last_flux = 0.0;
            return 0.0;
        }

        let mut pos_diff_sum = 0.0_f64;
        let mut mag_sum = 0.0_f64;
        let mut k = 0_usize;
        while k < count {
            let cur = flush_denormal(mag[k]);
            let prev = self.prev_mag[k];
            let diff = cur - prev;
            if diff > 0.0 {
                pos_diff_sum += diff;
            }
            mag_sum += cur;
            self.prev_mag[k] = cur;
            k += 1;
        }

        let raw = if mag_sum > LOG_EPS {
            pos_diff_sum / mag_sum
        } else {
            0.0
        };
        let norm = flush_denormal((raw * 2.5).clamp(0.0, 1.0));
        self.last_flux = norm;
        norm
    }
}

impl Default for SpectralFluxDetector {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct InpaintHistory {
    log_mag_ring: Vec<f64>,
    mask_ring: Vec<f64>,
    write_pos: usize,
    filled: usize,
}

impl InpaintHistory {
    pub fn new() -> Self {
        let total = HISTORY_FRAMES * MAX_INPAINT_BINS;
        Self {
            log_mag_ring: vec![0.0_f64; total],
            mask_ring: vec![1.0_f64; total],
            write_pos: 0,
            filled: 0,
        }
    }

    pub fn reset(&mut self) {
        self.log_mag_ring.fill(0.0);
        self.mask_ring.fill(1.0);
        self.write_pos = 0;
        self.filled = 0;
    }

    pub fn push_frame(&mut self, log_mag: &[f64], mask: &[f64], bins: usize) {
        let count = bins
            .min(MAX_INPAINT_BINS)
            .min(log_mag.len())
            .min(mask.len());
        let base = self.write_pos * MAX_INPAINT_BINS;
        let mut k = 0_usize;
        while k < count {
            self.log_mag_ring[base + k] = flush_denormal(log_mag[k]);
            self.mask_ring[base + k] = mask[k].clamp(0.0, 1.0);
            k += 1;
        }
        self.write_pos = (self.write_pos + 1) % HISTORY_FRAMES;
        if self.filled < HISTORY_FRAMES {
            self.filled += 1;
        }
    }

    pub fn estimate_temporal_log_mag(&self, bin: usize, bins: usize) -> Option<f64> {
        if bin >= bins || bin >= MAX_INPAINT_BINS || self.filled == 0 {
            return None;
        }
        let mut weighted_sum = 0.0_f64;
        let mut weight_total = 0.0_f64;
        let mut age = 0_usize;
        while age < self.filled {
            let slot = (self.write_pos + HISTORY_FRAMES - 1 - age) % HISTORY_FRAMES;
            let idx = slot * MAX_INPAINT_BINS + bin;
            let m = self.mask_ring[idx];
            if m < UNMASKED_THRESHOLD {
                let recency = (HISTORY_FRAMES - age) as f64;
                let cleanliness = 1.0 - m;
                let w = recency * cleanliness;
                weighted_sum += w * self.log_mag_ring[idx];
                weight_total += w;
            }
            age += 1;
        }
        if weight_total > 0.0 {
            Some(weighted_sum / weight_total)
        } else {
            None
        }
    }

    pub fn clone_pattern_log_mag(&self, bin: usize, bins: usize) -> Option<f64> {
        if bin >= bins || bin >= MAX_INPAINT_BINS || self.filled == 0 {
            return None;
        }
        let mut age = 0_usize;
        while age < self.filled {
            let slot = (self.write_pos + HISTORY_FRAMES - 1 - age) % HISTORY_FRAMES;
            let base = slot * MAX_INPAINT_BINS;
            if self.mask_ring[base + bin] < CLEAN_CLONE_THRESHOLD {
                let mut sum = self.log_mag_ring[base + bin];
                let mut count = 1.0_f64;
                if bin > 0 && self.mask_ring[base + bin - 1] < UNMASKED_THRESHOLD {
                    sum += 0.5 * self.log_mag_ring[base + bin - 1];
                    count += 0.5;
                }
                if bin + 1 < bins && self.mask_ring[base + bin + 1] < UNMASKED_THRESHOLD {
                    sum += 0.5 * self.log_mag_ring[base + bin + 1];
                    count += 0.5;
                }
                return Some(sum / count);
            }
            age += 1;
        }
        None
    }
}

impl Default for InpaintHistory {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct InpaintScratch {
    pub mag: Vec<f64>,
    pub log_mag: Vec<f64>,
    pub phase: Vec<f64>,
    pub gain: Vec<f64>,
}

impl InpaintScratch {
    pub fn new() -> Self {
        Self {
            mag: vec![0.0_f64; MAX_INPAINT_BINS],
            log_mag: vec![0.0_f64; MAX_INPAINT_BINS],
            phase: vec![0.0_f64; MAX_INPAINT_BINS],
            gain: vec![1.0_f64; MAX_INPAINT_BINS],
        }
    }

    pub fn reset(&mut self) {
        self.mag.fill(0.0);
        self.log_mag.fill(0.0);
        self.phase.fill(0.0);
        self.gain.fill(1.0);
    }
}

impl Default for InpaintScratch {
    fn default() -> Self {
        Self::new()
    }
}

pub fn estimate_freq_log_mag(
    log_mag: &[f64],
    mask: &[f64],
    bin: usize,
    bins: usize,
) -> Option<f64> {
    if bin >= bins || bin >= log_mag.len() || bin >= mask.len() {
        return None;
    }

    let mut left_idx: Option<usize> = None;
    let mut right_idx: Option<usize> = None;
    let mut step = 1_usize;
    let max_step = FREQ_NEIGHBOR_RADIUS.min(bins);

    while step <= max_step && (left_idx.is_none() || right_idx.is_none()) {
        if left_idx.is_none() && bin >= step {
            let idx = bin - step;
            if mask[idx] < UNMASKED_THRESHOLD {
                left_idx = Some(idx);
            }
        }
        if right_idx.is_none() && bin + step < bins {
            let idx = bin + step;
            if mask[idx] < UNMASKED_THRESHOLD {
                right_idx = Some(idx);
            }
        }
        step += 1;
    }

    match (left_idx, right_idx) {
        (Some(lo), Some(hi)) => {
            let span = (hi - lo) as f64;
            let t = ((bin - lo) as f64) / span;
            Some(log_mag[lo] * (1.0 - t) + log_mag[hi] * t)
        }
        (Some(lo), None) => Some(log_mag[lo]),
        (None, Some(hi)) => Some(log_mag[hi]),
        (None, None) => None,
    }
}

pub struct FrameInpaintParams {
    pub mode: InpaintMode,
    pub attenuation_db: f64,
    pub time_freq_balance: f64,
    pub transient_protect: f64,
}

pub struct FrameInpaintMetrics {
    pub active_masked_bins: usize,
    pub mean_attenuation_db: f64,
    pub transient_flux: f64,
}

#[allow(clippy::too_many_arguments)]
pub fn apply_inpaint_frame(
    re: &mut [f64],
    im: &mut [f64],
    fft_size: usize,
    mask: &[f64],
    params: &FrameInpaintParams,
    history: &mut InpaintHistory,
    flux_detector: &mut SpectralFluxDetector,
    scratch: &mut InpaintScratch,
    diff_column_db: &mut [f32; 128],
) -> FrameInpaintMetrics {
    let bins = (fft_size / 2 + 1).min(MAX_INPAINT_BINS).min(mask.len());
    let mut k = 0_usize;
    while k < bins {
        let r = re[k];
        let i = im[k];
        let m = (r * r + i * i).sqrt();
        scratch.mag[k] = flush_denormal(m);
        scratch.log_mag[k] = (m + LOG_EPS).ln();
        scratch.phase[k] = i.atan2(r);
        scratch.gain[k] = 1.0;
        k += 1;
    }

    let flux = flux_detector.compute_flux(&scratch.mag, bins);
    let protection_strength = params.transient_protect.clamp(0.0, 1.0);
    let protection_scale = (1.0 - protection_strength * flux).clamp(0.05, 1.0);
    let att_db = params.attenuation_db.clamp(-120.0, 0.0);
    let att_lin = 10.0_f64.powf(att_db / 20.0);
    let bal = params.time_freq_balance.clamp(0.0, 1.0);
    let fallback_log_delta = att_db.min(-24.0) * std::f64::consts::LN_10 / 20.0;

    let mut active_masked_bins = 0_usize;
    let mut att_db_sum = 0.0_f64;

    k = 0;
    while k < bins {
        let raw_mask = mask[k].clamp(0.0, 1.0);
        if raw_mask > 1e-6 {
            active_masked_bins += 1;
            let eff_mask = (raw_mask * protection_scale).clamp(0.0, 1.0);
            let cur_mag = scratch.mag[k];

            let target_mag = match params.mode {
                InpaintMode::Attenuate => cur_mag * att_lin,
                InpaintMode::ReplaceInterpolate => {
                    let f_est = estimate_freq_log_mag(&scratch.log_mag, mask, k, bins);
                    let t_est = history.estimate_temporal_log_mag(k, bins);
                    let est_log = match (f_est, t_est) {
                        (Some(fe), Some(te)) => fe * (1.0 - bal) + te * bal,
                        (Some(fe), None) => fe,
                        (None, Some(te)) => te,
                        (None, None) => scratch.log_mag[k] + fallback_log_delta,
                    };
                    est_log.exp().min(cur_mag)
                }
                InpaintMode::PatternClone => {
                    let c_est = history.clone_pattern_log_mag(k, bins);
                    let f_est = estimate_freq_log_mag(&scratch.log_mag, mask, k, bins);
                    let est_log = match (c_est, f_est) {
                        (Some(ce), Some(fe)) => fe * (1.0 - bal) + ce * bal,
                        (Some(ce), None) => ce,
                        (None, Some(fe)) => fe,
                        (None, None) => scratch.log_mag[k] + fallback_log_delta,
                    };
                    est_log.exp().min(cur_mag)
                }
            };

            let out_mag = cur_mag * (1.0 - eff_mask) + target_mag * eff_mask;
            let g = if cur_mag > LOG_EPS {
                (out_mag / cur_mag).clamp(0.0, 1.0)
            } else {
                1.0
            };
            scratch.gain[k] = flush_denormal(g);
            re[k] = flush_denormal(re[k] * g);
            im[k] = flush_denormal(im[k] * g);

            let gain_db = (20.0 * g.max(MIN_GAIN_DB_ARG).log10()).clamp(DIFF_FLOOR_DB, 0.0);
            att_db_sum += gain_db;
        }
        k += 1;
    }

    history.push_frame(&scratch.log_mag, mask, bins);

    im[0] = 0.0;
    let nyq = fft_size / 2;
    if nyq < fft_size {
        im[nyq] = 0.0;
    }
    let mut mirror = 1_usize;
    while mirror < nyq {
        let conj = fft_size - mirror;
        re[conj] = re[mirror];
        im[conj] = -im[mirror];
        mirror += 1;
    }

    let mut col = 0_usize;
    while col < 128 {
        let start = (col * bins) / 128;
        let end = (((col + 1) * bins) / 128).max(start + 1).min(bins);
        let mut worst_gain = 1.0_f64;
        let mut idx = start;
        while idx < end {
            if scratch.gain[idx] < worst_gain {
                worst_gain = scratch.gain[idx];
            }
            idx += 1;
        }
        let db = (20.0 * worst_gain.max(MIN_GAIN_DB_ARG).log10()).clamp(DIFF_FLOOR_DB, 0.0);
        diff_column_db[col] = db as f32;
        col += 1;
    }

    let mean_attenuation_db = if active_masked_bins > 0 {
        att_db_sum / (active_masked_bins as f64)
    } else {
        0.0
    };

    FrameInpaintMetrics {
        active_masked_bins,
        mean_attenuation_db,
        transient_flux: flux,
    }
}
