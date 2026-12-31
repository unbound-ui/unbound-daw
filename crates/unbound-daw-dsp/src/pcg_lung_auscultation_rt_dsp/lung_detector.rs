use core::f32::consts::PI;

use super::config::{AUSCULTATION_SPECTROGRAM_BINS, CardiopulmDspConfig, flush_state};

const ANALYSIS_WINDOW_LEN: usize = 256;
const DBFS_FLOOR: f32 = -120.0;
const WHEEZE_MAX_FREQ_HZ: f32 = 1_100.0;
const CRACKLE_ABS_FLOOR: f32 = 1.0e-2;

pub(crate) struct LungSoundDetector {
    wheeze_prominence_threshold_db: f32,
    crackle_crest_threshold: f32,
    crackle_refractory_samples: u32,
    samples_since_crackle: u32,
    lung_rms_alpha: f32,
    lung_rms_ema: f32,
    window: [f32; ANALYSIS_WINDOW_LEN],
    hann: [f32; ANALYSIS_WINDOW_LEN],
    window_pos: usize,
    window_filled: usize,
    bin_freqs_hz: [f32; AUSCULTATION_SPECTROGRAM_BINS],
    goertzel_coeff: [f32; AUSCULTATION_SPECTROGRAM_BINS],
    hann_norm: f32,
    last_spectrum_dbfs: [f32; AUSCULTATION_SPECTROGRAM_BINS],
    last_prominence_db: f32,
}

impl LungSoundDetector {
    pub(crate) fn new(config: CardiopulmDspConfig) -> Self {
        let mut hann = [0.0_f32; ANALYSIS_WINDOW_LEN];
        let mut hann_sum = 0.0_f32;
        let denom = (ANALYSIS_WINDOW_LEN - 1) as f32;
        let mut idx = 0usize;
        while idx < ANALYSIS_WINDOW_LEN {
            let w = 0.5 * (1.0 - (2.0 * PI * idx as f32 / denom).cos());
            hann[idx] = w;
            hann_sum += w;
            idx += 1;
        }
        let hann_norm = if hann_sum > 0.0 {
            2.0 / hann_sum
        } else {
            1.0 / ANALYSIS_WINDOW_LEN as f32
        };

        let mut bin_freqs_hz = [0.0_f32; AUSCULTATION_SPECTROGRAM_BINS];
        let mut goertzel_coeff = [0.0_f32; AUSCULTATION_SPECTROGRAM_BINS];
        let f_min = config.lung_band_low_hz.max(20.0);
        let f_max = config.lung_band_high_hz.max(f_min + 1.0);
        let ratio = (f_max / f_min).powf(1.0 / (AUSCULTATION_SPECTROGRAM_BINS - 1) as f32);
        let mut bin = 0usize;
        while bin < AUSCULTATION_SPECTROGRAM_BINS {
            let freq = f_min * ratio.powi(bin as i32);
            bin_freqs_hz[bin] = freq;
            let omega = 2.0 * PI * freq / config.sample_rate_hz;
            goertzel_coeff[bin] = 2.0 * omega.cos();
            bin += 1;
        }

        let crackle_refractory_samples = (config.sample_rate_hz * 0.040).max(1.0) as u32;
        let lung_rms_alpha = (1.0 / (config.sample_rate_hz * 0.12)).clamp(1.0e-5, 0.05);

        Self {
            wheeze_prominence_threshold_db: config.wheeze_prominence_threshold_db,
            crackle_crest_threshold: config.crackle_crest_threshold,
            crackle_refractory_samples,
            samples_since_crackle: crackle_refractory_samples,
            lung_rms_alpha,
            lung_rms_ema: 0.0,
            window: [0.0; ANALYSIS_WINDOW_LEN],
            hann,
            window_pos: 0,
            window_filled: 0,
            bin_freqs_hz,
            goertzel_coeff,
            hann_norm,
            last_spectrum_dbfs: [DBFS_FLOOR; AUSCULTATION_SPECTROGRAM_BINS],
            last_prominence_db: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.samples_since_crackle = self.crackle_refractory_samples;
        self.lung_rms_ema = 0.0;
        self.window = [0.0; ANALYSIS_WINDOW_LEN];
        self.window_pos = 0;
        self.window_filled = 0;
        self.last_spectrum_dbfs = [DBFS_FLOOR; AUSCULTATION_SPECTROGRAM_BINS];
        self.last_prominence_db = 0.0;
    }

    #[inline]
    pub(crate) fn push_sample(&mut self, lung_sample: f32) -> bool {
        self.window[self.window_pos] = lung_sample;
        self.window_pos = (self.window_pos + 1) % ANALYSIS_WINDOW_LEN;
        if self.window_filled < ANALYSIS_WINDOW_LEN {
            self.window_filled += 1;
        }

        self.samples_since_crackle = self.samples_since_crackle.saturating_add(1);
        let abs_val = lung_sample.abs();
        let baseline = self.lung_rms_ema.max(1.0e-4);
        let crackle_hit = if self.window_filled >= 16
            && abs_val > CRACKLE_ABS_FLOOR
            && abs_val > baseline * self.crackle_crest_threshold
            && self.samples_since_crackle >= self.crackle_refractory_samples
        {
            self.samples_since_crackle = 0;
            true
        } else {
            false
        };

        let sq = lung_sample * lung_sample;
        let current_var = self.lung_rms_ema * self.lung_rms_ema;
        let next_var =
            flush_state(self.lung_rms_alpha * sq + (1.0 - self.lung_rms_alpha) * current_var);
        self.lung_rms_ema = flush_state(next_var.sqrt());

        crackle_hit
    }

    pub(crate) fn analyze_spectrum(&mut self) -> ([f32; AUSCULTATION_SPECTROGRAM_BINS], f32, bool) {
        if self.window_filled == 0 {
            return (self.last_spectrum_dbfs, 0.0, false);
        }

        let count = self.window_filled;
        let start = if self.window_filled == ANALYSIS_WINDOW_LEN {
            self.window_pos
        } else {
            0
        };

        let mut spectrum = [DBFS_FLOOR; AUSCULTATION_SPECTROGRAM_BINS];
        let mut sorted = [DBFS_FLOOR; AUSCULTATION_SPECTROGRAM_BINS];
        let mut max_wheeze_db = DBFS_FLOOR;

        let mut bin = 0usize;
        while bin < AUSCULTATION_SPECTROGRAM_BINS {
            let coeff = self.goertzel_coeff[bin];
            let mut q1 = 0.0_f32;
            let mut q2 = 0.0_f32;
            let mut i = 0usize;
            while i < count {
                let sample = self.window[(start + i) % ANALYSIS_WINDOW_LEN];
                let windowed = sample * self.hann[i];
                let q0 = coeff * q1 - q2 + windowed;
                q2 = q1;
                q1 = q0;
                i += 1;
            }
            let power = (q1 * q1 + q2 * q2 - coeff * q1 * q2).max(0.0);
            let mag = (power.sqrt() * self.hann_norm).max(1.0e-6);
            let dbfs = (20.0 * mag.log10()).clamp(DBFS_FLOOR, 0.0);
            spectrum[bin] = dbfs;
            sorted[bin] = dbfs;
            if self.bin_freqs_hz[bin] <= WHEEZE_MAX_FREQ_HZ && dbfs > max_wheeze_db {
                max_wheeze_db = dbfs;
            }
            bin += 1;
        }

        let mut i = 1usize;
        while i < AUSCULTATION_SPECTROGRAM_BINS {
            let key = sorted[i];
            let mut j = i;
            while j > 0 && sorted[j - 1] > key {
                sorted[j] = sorted[j - 1];
                j -= 1;
            }
            sorted[j] = key;
            i += 1;
        }

        let mid = AUSCULTATION_SPECTROGRAM_BINS / 2;
        let median_db = 0.5 * (sorted[mid - 1] + sorted[mid]);
        let prominence_db = (max_wheeze_db - median_db).max(0.0);
        let active =
            prominence_db >= self.wheeze_prominence_threshold_db && self.lung_rms_ema > 1.0e-5;

        self.last_spectrum_dbfs = spectrum;
        self.last_prominence_db = prominence_db;

        (spectrum, prominence_db, active)
    }

    #[inline]
    pub(crate) fn lung_rms_ema(&self) -> f32 {
        self.lung_rms_ema
    }
}
