use core::f64::consts::FRAC_1_SQRT_2;

use super::bands::{
    BiquadFilter, DEFAULT_PINK_TARGET_DB, EightBandFilterbank, LinkwitzRiley4,
    PROBE_BAND_CENTERS_HZ, PROBE_BAND_COUNT, compute_band_masking_ratios, compute_low_mid_ratio_db,
    compute_resonance_prominence, compute_spectral_tilt_db_per_oct,
};
use super::sanitize::{
    amp_to_db, compute_linear_crest_db, compute_phase_correlation, energy_to_db,
    sanitize_stereo_pair,
};

pub const PROBE_MAX_BLOCK_SIZE: usize = 4096;
pub const DEFAULT_LOW_CROSSOVER_HZ: f32 = 120.0;
pub const DEFAULT_SIBILANCE_LOW_HZ: f32 = 5000.0;
pub const DEFAULT_SIBILANCE_HIGH_HZ: f32 = 10000.0;
pub const DEFAULT_SMOOTHING_COEFF: f32 = 0.01;
pub const DEFAULT_MASKING_WARN_DB: f32 = -6.0;
pub const DEFAULT_BALANCE_TOLERANCE_DB: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralBalanceProbeConfig {
    pub sample_rate_hz: u32,
    pub low_crossover_hz: f32,
    pub sibilance_low_hz: f32,
    pub sibilance_high_hz: f32,
    pub smoothing_coeff: f32,
    pub masking_warn_db: f32,
    pub balance_tolerance_db: f32,
}

impl Default for SpectralBalanceProbeConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            low_crossover_hz: DEFAULT_LOW_CROSSOVER_HZ,
            sibilance_low_hz: DEFAULT_SIBILANCE_LOW_HZ,
            sibilance_high_hz: DEFAULT_SIBILANCE_HIGH_HZ,
            smoothing_coeff: DEFAULT_SMOOTHING_COEFF,
            masking_warn_db: DEFAULT_MASKING_WARN_DB,
            balance_tolerance_db: DEFAULT_BALANCE_TOLERANCE_DB,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralBalanceMetrics {
    pub spectral_tilt_db_per_oct: f32,
    pub low_mid_ratio_db: f32,
    pub masking_index: f32,
    pub band_masking_scores: [f32; PROBE_BAND_COUNT],
    pub dominant_masking_band: usize,
    pub crest_factor_db: f32,
    pub low_band_correlation: f32,
    pub sibilance_ratio_db: f32,
    pub max_resonance_prominence_db: f32,
    pub resonance_freq_hz: f32,
    pub true_peak_dbfs: f32,
    pub rms_dbfs: f32,
    pub band_energies_db: [f32; PROBE_BAND_COUNT],
    pub band_balance_deltas_db: [f32; PROBE_BAND_COUNT],
    pub balance_score: f32,
    pub non_finite_sanitized_count: u64,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaskingProbeReport {
    pub band_overlap_scores: [f32; PROBE_BAND_COUNT],
    pub global_masking_index: f32,
    pub worst_band_index: usize,
    pub worst_band_center_hz: f32,
    pub primary_band_energies_db: [f32; PROBE_BAND_COUNT],
    pub masker_band_energies_db: [f32; PROBE_BAND_COUNT],
    pub non_finite_sanitized_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralBalanceProbe {
    config: SpectralBalanceProbeConfig,
    primary_bank: EightBandFilterbank,
    masker_bank: EightBandFilterbank,
    low_lp_l: LinkwitzRiley4,
    low_lp_r: LinkwitzRiley4,
    sib_hp: BiquadFilter,
    sib_lp: BiquadFilter,
    primary_band_sq: [f64; PROBE_BAND_COUNT],
    masker_band_sq: [f64; PROBE_BAND_COUNT],
    target_curve_db: [f32; PROBE_BAND_COUNT],
    low_l_sq: f64,
    low_r_sq: f64,
    low_lr_prod: f64,
    peak_abs: f32,
    rms_sq: f64,
    sibilance_sq: f64,
    full_band_sq: f64,
    non_finite_sanitized_count: u64,
    processed_frames: u64,
}

impl SpectralBalanceProbe {
    pub fn new(config: SpectralBalanceProbeConfig) -> Self {
        let safe_sr = config.sample_rate_hz.max(8_000);
        let raw_low = if config.low_crossover_hz.is_finite() {
            config.low_crossover_hz
        } else {
            DEFAULT_LOW_CROSSOVER_HZ
        };
        let safe_low = raw_low.clamp(20.0, (safe_sr as f32) * 0.25);
        let raw_sib_low = if config.sibilance_low_hz.is_finite() {
            config.sibilance_low_hz
        } else {
            DEFAULT_SIBILANCE_LOW_HZ
        };
        let safe_sib_low = raw_sib_low.clamp(1000.0, (safe_sr as f32) * 0.42);
        let raw_sib_high = if config.sibilance_high_hz.is_finite() {
            config.sibilance_high_hz
        } else {
            DEFAULT_SIBILANCE_HIGH_HZ
        };
        let safe_sib_high = raw_sib_high.clamp(safe_sib_low + 200.0, (safe_sr as f32) * 0.46);
        let raw_smooth = if config.smoothing_coeff.is_finite() {
            config.smoothing_coeff
        } else {
            DEFAULT_SMOOTHING_COEFF
        };
        let safe_smooth = raw_smooth.clamp(1.0e-5, 1.0);
        let sanitized_config = SpectralBalanceProbeConfig {
            sample_rate_hz: safe_sr,
            low_crossover_hz: safe_low,
            sibilance_low_hz: safe_sib_low,
            sibilance_high_hz: safe_sib_high,
            smoothing_coeff: safe_smooth,
            masking_warn_db: if config.masking_warn_db.is_finite() {
                config.masking_warn_db
            } else {
                DEFAULT_MASKING_WARN_DB
            },
            balance_tolerance_db: if config.balance_tolerance_db.is_finite()
                && config.balance_tolerance_db > 0.1
            {
                config.balance_tolerance_db
            } else {
                DEFAULT_BALANCE_TOLERANCE_DB
            },
        };
        let sr = f64::from(safe_sr);
        let low_lp = LinkwitzRiley4::lowpass(sr, f64::from(safe_low));
        let sib_hp = BiquadFilter::highpass(sr, f64::from(safe_sib_low), FRAC_1_SQRT_2);
        let sib_lp = BiquadFilter::lowpass(sr, f64::from(safe_sib_high), FRAC_1_SQRT_2);
        Self {
            config: sanitized_config,
            primary_bank: EightBandFilterbank::new(sr),
            masker_bank: EightBandFilterbank::new(sr),
            low_lp_l: low_lp,
            low_lp_r: low_lp,
            sib_hp,
            sib_lp,
            primary_band_sq: [0.0; PROBE_BAND_COUNT],
            masker_band_sq: [0.0; PROBE_BAND_COUNT],
            target_curve_db: DEFAULT_PINK_TARGET_DB,
            low_l_sq: 0.0,
            low_r_sq: 0.0,
            low_lr_prod: 0.0,
            peak_abs: 0.0,
            rms_sq: 0.0,
            sibilance_sq: 0.0,
            full_band_sq: 0.0,
            non_finite_sanitized_count: 0,
            processed_frames: 0,
        }
    }

    pub fn config(&self) -> SpectralBalanceProbeConfig {
        self.config
    }

    pub fn set_target_curve_db(&mut self, target_db: [f32; PROBE_BAND_COUNT]) {
        let mut i = 0;
        while i < PROBE_BAND_COUNT {
            self.target_curve_db[i] = if target_db[i].is_finite() {
                target_db[i].clamp(-120.0, 24.0)
            } else {
                DEFAULT_PINK_TARGET_DB[i]
            };
            i += 1;
        }
    }

    pub fn reset(&mut self) {
        self.primary_bank.reset();
        self.masker_bank.reset();
        self.low_lp_l.reset();
        self.low_lp_r.reset();
        self.sib_hp.reset();
        self.sib_lp.reset();
        self.primary_band_sq = [0.0; PROBE_BAND_COUNT];
        self.masker_band_sq = [0.0; PROBE_BAND_COUNT];
        self.low_l_sq = 0.0;
        self.low_r_sq = 0.0;
        self.low_lr_prod = 0.0;
        self.peak_abs = 0.0;
        self.rms_sq = 0.0;
        self.sibilance_sq = 0.0;
        self.full_band_sq = 0.0;
        self.non_finite_sanitized_count = 0;
        self.processed_frames = 0;
    }

    pub fn process_stereo_block(&mut self, left: &[f32], right: &[f32]) {
        let frames = left.len().min(right.len()).min(PROBE_MAX_BLOCK_SIZE);
        let mut i = 0;
        while i < frames {
            self.process_primary_frame(left[i], right[i]);
            i += 1;
        }
    }

    pub fn process_with_masker_block(
        &mut self,
        primary_left: &[f32],
        primary_right: &[f32],
        masker_left: &[f32],
        masker_right: &[f32],
    ) {
        let frames = primary_left
            .len()
            .min(primary_right.len())
            .min(masker_left.len())
            .min(masker_right.len())
            .min(PROBE_MAX_BLOCK_SIZE);
        let alpha = f64::from(self.config.smoothing_coeff);
        let one_minus = 1.0 - alpha;
        let mut i = 0;
        while i < frames {
            self.process_primary_frame(primary_left[i], primary_right[i]);
            let (ml, mr, bad) = sanitize_stereo_pair(masker_left[i], masker_right[i]);
            self.non_finite_sanitized_count += bad;
            let masker_mono = 0.5 * (f64::from(ml) + f64::from(mr));
            let bands = self.masker_bank.split_sample(masker_mono);
            let mut b = 0;
            while b < PROBE_BAND_COUNT {
                let s = f64::from(bands[b]);
                self.masker_band_sq[b] = one_minus * self.masker_band_sq[b] + alpha * (s * s);
                b += 1;
            }
            i += 1;
        }
    }

    #[inline]
    fn process_primary_frame(&mut self, raw_l: f32, raw_r: f32) {
        let (l, r, bad) = sanitize_stereo_pair(raw_l, raw_r);
        self.non_finite_sanitized_count += bad;
        let abs_max = l.abs().max(r.abs());
        if abs_max > self.peak_abs {
            self.peak_abs = abs_max;
        }
        let l64 = f64::from(l);
        let r64 = f64::from(r);
        let mono = 0.5 * (l64 + r64);
        let mono_sq = mono * mono;
        let alpha = f64::from(self.config.smoothing_coeff);
        let one_minus = 1.0 - alpha;

        self.rms_sq += 0.5 * (l64 * l64 + r64 * r64);
        self.full_band_sq = one_minus * self.full_band_sq + alpha * mono_sq;

        let sib = self.sib_lp.process(self.sib_hp.process(mono));
        self.sibilance_sq = one_minus * self.sibilance_sq + alpha * (sib * sib);

        let low_l = self.low_lp_l.process(l64);
        let low_r = self.low_lp_r.process(r64);
        self.low_l_sq = one_minus * self.low_l_sq + alpha * (low_l * low_l);
        self.low_r_sq = one_minus * self.low_r_sq + alpha * (low_r * low_r);
        self.low_lr_prod = one_minus * self.low_lr_prod + alpha * (low_l * low_r);

        let bands = self.primary_bank.split_sample(mono);
        let mut b = 0;
        while b < PROBE_BAND_COUNT {
            let s = f64::from(bands[b]);
            self.primary_band_sq[b] = one_minus * self.primary_band_sq[b] + alpha * (s * s);
            b += 1;
        }
        self.processed_frames += 1;
    }

    pub fn snapshot(&self) -> SpectralBalanceMetrics {
        let mut band_energies_db = [0.0_f32; PROBE_BAND_COUNT];
        let mut masker_energies_db = [0.0_f32; PROBE_BAND_COUNT];
        let mut b = 0;
        while b < PROBE_BAND_COUNT {
            band_energies_db[b] = energy_to_db(self.primary_band_sq[b] as f32);
            masker_energies_db[b] = energy_to_db(self.masker_band_sq[b] as f32);
            b += 1;
        }
        let (band_masking_scores, masking_index, dominant_masking_band) =
            compute_band_masking_ratios(&band_energies_db, &masker_energies_db);
        let spectral_tilt_db_per_oct = compute_spectral_tilt_db_per_oct(&band_energies_db);
        let low_mid_ratio_db = compute_low_mid_ratio_db(&band_energies_db);
        let (max_resonance_prominence_db, resonance_freq_hz) =
            compute_resonance_prominence(&band_energies_db);
        let rms_linear = if self.processed_frames > 0 {
            (self.rms_sq / (self.processed_frames as f64)).sqrt() as f32
        } else {
            0.0
        };
        let crest_factor_db = compute_linear_crest_db(self.peak_abs, rms_linear);
        let low_band_correlation = compute_phase_correlation(
            self.low_l_sq as f32,
            self.low_r_sq as f32,
            self.low_lr_prod as f32,
        );
        let sibilance_ratio_db =
            energy_to_db(self.sibilance_sq as f32) - energy_to_db(self.full_band_sq as f32);
        let (band_balance_deltas_db, balance_score) = self.compute_balance_delta(&band_energies_db);

        SpectralBalanceMetrics {
            spectral_tilt_db_per_oct,
            low_mid_ratio_db,
            masking_index,
            band_masking_scores,
            dominant_masking_band,
            crest_factor_db,
            low_band_correlation,
            sibilance_ratio_db: sibilance_ratio_db.clamp(-120.0, 24.0),
            max_resonance_prominence_db,
            resonance_freq_hz,
            true_peak_dbfs: amp_to_db(self.peak_abs),
            rms_dbfs: amp_to_db(rms_linear),
            band_energies_db,
            band_balance_deltas_db,
            balance_score,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
            processed_frames: self.processed_frames,
        }
    }

    pub fn masking_report(&self) -> MaskingProbeReport {
        let mut primary_band_energies_db = [0.0_f32; PROBE_BAND_COUNT];
        let mut masker_band_energies_db = [0.0_f32; PROBE_BAND_COUNT];
        let mut b = 0;
        while b < PROBE_BAND_COUNT {
            primary_band_energies_db[b] = energy_to_db(self.primary_band_sq[b] as f32);
            masker_band_energies_db[b] = energy_to_db(self.masker_band_sq[b] as f32);
            b += 1;
        }
        let (band_overlap_scores, global_masking_index, worst_band_index) =
            compute_band_masking_ratios(&primary_band_energies_db, &masker_band_energies_db);
        MaskingProbeReport {
            band_overlap_scores,
            global_masking_index,
            worst_band_index,
            worst_band_center_hz: PROBE_BAND_CENTERS_HZ[worst_band_index],
            primary_band_energies_db,
            masker_band_energies_db,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
        }
    }

    fn compute_balance_delta(
        &self,
        band_energies_db: &[f32; PROBE_BAND_COUNT],
    ) -> ([f32; PROBE_BAND_COUNT], f32) {
        let ref_primary = band_energies_db[3];
        let ref_target = self.target_curve_db[3];
        let mut deltas = [0.0_f32; PROBE_BAND_COUNT];
        let mut abs_sum = 0.0_f32;
        let mut i = 0;
        while i < PROBE_BAND_COUNT {
            let rel_meas = band_energies_db[i] - ref_primary;
            let rel_targ = self.target_curve_db[i] - ref_target;
            let delta = (rel_meas - rel_targ).clamp(-60.0, 60.0);
            deltas[i] = delta;
            abs_sum += delta.abs();
            i += 1;
        }
        let mean_abs = abs_sum / (PROBE_BAND_COUNT as f32);
        let tol = self.config.balance_tolerance_db.max(0.5);
        let score = (1.0 - (mean_abs / (tol * 2.0))).clamp(0.0, 1.0);
        (deltas, score)
    }
}
