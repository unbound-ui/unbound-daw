use serde::{Deserialize, Serialize};

use crate::error::McpError;
use crate::ref_master_mix::profile::RefAcousticProfile;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcousticWeights {
    #[serde(default = "default_w_lufs")]
    pub lufs: f64,
    #[serde(default = "default_w_bands")]
    pub spectral_bands: f64,
    #[serde(default = "default_w_tilt")]
    pub spectral_tilt: f64,
    #[serde(default = "default_w_lra")]
    pub lra: f64,
    #[serde(default = "default_w_crest")]
    pub crest_factor: f64,
    #[serde(default = "default_w_width")]
    pub stereo_width: f64,
    #[serde(default = "default_w_corr")]
    pub stereo_correlation: f64,
}

fn default_w_lufs() -> f64 {
    2.0
}

fn default_w_bands() -> f64 {
    2.0
}

fn default_w_tilt() -> f64 {
    1.0
}

fn default_w_lra() -> f64 {
    0.8
}

fn default_w_crest() -> f64 {
    0.8
}

fn default_w_width() -> f64 {
    1.2
}

fn default_w_corr() -> f64 {
    0.6
}

impl Default for AcousticWeights {
    fn default() -> Self {
        Self {
            lufs: default_w_lufs(),
            spectral_bands: default_w_bands(),
            spectral_tilt: default_w_tilt(),
            lra: default_w_lra(),
            crest_factor: default_w_crest(),
            stereo_width: default_w_width(),
            stereo_correlation: default_w_corr(),
        }
    }
}

impl AcousticWeights {
    pub fn validate(&self) -> Result<(), McpError> {
        let fields = [
            ("weights.lufs", self.lufs),
            ("weights.spectral_bands", self.spectral_bands),
            ("weights.spectral_tilt", self.spectral_tilt),
            ("weights.lra", self.lra),
            ("weights.crest_factor", self.crest_factor),
            ("weights.stereo_width", self.stereo_width),
            ("weights.stereo_correlation", self.stereo_correlation),
        ];
        let mut sum = 0.0_f64;
        for (name, val) in fields {
            if !val.is_finite() || val < 0.0 {
                return Err(McpError::invalid_field(
                    name,
                    "weight must be finite and non-negative",
                ));
            }
            sum += val;
        }
        if sum <= 0.0 {
            return Err(McpError::invalid_field(
                "weights",
                "at least one acoustic weight must be positive",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpectralBandDeltas {
    pub sub_bass_db: f64,
    pub bass_db: f64,
    pub low_mid_db: f64,
    pub high_mid_db: f64,
    pub presence_db: f64,
    pub brilliance_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefAcousticComparisonReport {
    pub lufs_delta_db: f64,
    pub spectral_tilt_delta_db_per_oct: f64,
    pub lra_delta_lu: f64,
    pub crest_factor_delta_db: f64,
    pub stereo_width_delta: f64,
    pub stereo_correlation_delta: f64,
    pub true_peak_dbtp: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub true_peak_margin_db: f64,
    pub band_deltas: SpectralBandDeltas,
    pub composite_error: f64,
    pub passed: bool,
    pub findings: Vec<String>,
}

fn finite_delta(a: f64, b: f64) -> f64 {
    if a.is_finite() && b.is_finite() {
        a - b
    } else {
        0.0
    }
}

pub fn compare_profiles(
    current: &RefAcousticProfile,
    target: &RefAcousticProfile,
    true_peak_ceiling_dbtp: f64,
    weights: &AcousticWeights,
) -> RefAcousticComparisonReport {
    let band_deltas = SpectralBandDeltas {
        sub_bass_db: finite_delta(
            current.spectral_bands.sub_bass_dbfs,
            target.spectral_bands.sub_bass_dbfs,
        ),
        bass_db: finite_delta(
            current.spectral_bands.bass_dbfs,
            target.spectral_bands.bass_dbfs,
        ),
        low_mid_db: finite_delta(
            current.spectral_bands.low_mid_dbfs,
            target.spectral_bands.low_mid_dbfs,
        ),
        high_mid_db: finite_delta(
            current.spectral_bands.high_mid_dbfs,
            target.spectral_bands.high_mid_dbfs,
        ),
        presence_db: finite_delta(
            current.spectral_bands.presence_dbfs,
            target.spectral_bands.presence_dbfs,
        ),
        brilliance_db: finite_delta(
            current.spectral_bands.brilliance_dbfs,
            target.spectral_bands.brilliance_dbfs,
        ),
    };
    let mean_abs_band_diff = (band_deltas.sub_bass_db.abs()
        + band_deltas.bass_db.abs()
        + band_deltas.low_mid_db.abs()
        + band_deltas.high_mid_db.abs()
        + band_deltas.presence_db.abs()
        + band_deltas.brilliance_db.abs())
        / 6.0;

    let lufs_delta_db = finite_delta(current.integrated_lufs, target.integrated_lufs);
    let spectral_tilt_delta_db_per_oct = finite_delta(
        current.spectral_tilt_db_per_oct,
        target.spectral_tilt_db_per_oct,
    );
    let lra_delta_lu = finite_delta(current.lra_lu, target.lra_lu);
    let crest_factor_delta_db = finite_delta(current.crest_factor_db, target.crest_factor_db);
    let stereo_width_delta = finite_delta(current.stereo_width, target.stereo_width);
    let stereo_correlation_delta =
        finite_delta(current.stereo_correlation, target.stereo_correlation);
    let true_peak_margin_db = true_peak_ceiling_dbtp - current.true_peak_dbtp;

    let weight_sum = (weights.lufs
        + weights.spectral_bands
        + weights.spectral_tilt
        + weights.lra
        + weights.crest_factor
        + weights.stereo_width
        + weights.stereo_correlation)
        .max(1e-9);

    let weighted_sum = weights.lufs * (lufs_delta_db.abs() / 3.0)
        + weights.spectral_bands * (mean_abs_band_diff / 4.0)
        + weights.spectral_tilt * (spectral_tilt_delta_db_per_oct.abs() / 2.0)
        + weights.lra * (lra_delta_lu.abs() / 3.0)
        + weights.crest_factor * (crest_factor_delta_db.abs() / 3.0)
        + weights.stereo_width * (stereo_width_delta.abs() / 0.15)
        + weights.stereo_correlation * (stereo_correlation_delta.abs() / 0.25);

    let mut composite_error = weighted_sum / weight_sum;
    let mut findings = Vec::new();

    if current.nan_inf_count > 0 {
        composite_error += 1_000.0;
        findings.push(format!(
            "detected {} NaN/Inf samples",
            current.nan_inf_count
        ));
    }
    if current.clip_sample_count > 0 {
        composite_error += 5.0;
        findings.push(format!(
            "detected {} clipped samples",
            current.clip_sample_count
        ));
    }
    if current.true_peak_dbtp > true_peak_ceiling_dbtp {
        let excess = current.true_peak_dbtp - true_peak_ceiling_dbtp;
        composite_error += 10.0 * excess;
        findings.push(format!(
            "true peak {:.2} dBTP exceeds ceiling {:.2} dBTP",
            current.true_peak_dbtp, true_peak_ceiling_dbtp
        ));
    }
    if lufs_delta_db.abs() > 2.5 {
        findings.push(format!(
            "integrated LUFS delta {:+.2} LU exceeds 2.5 LU tolerance",
            lufs_delta_db
        ));
    }
    if mean_abs_band_diff > 4.0 {
        findings.push(format!(
            "mean 6-band spectral deviation {:.2} dB exceeds 4.0 dB tolerance",
            mean_abs_band_diff
        ));
    }

    let passed = findings.is_empty();

    RefAcousticComparisonReport {
        lufs_delta_db,
        spectral_tilt_delta_db_per_oct,
        lra_delta_lu,
        crest_factor_delta_db,
        stereo_width_delta,
        stereo_correlation_delta,
        true_peak_dbtp: current.true_peak_dbtp,
        true_peak_ceiling_dbtp,
        true_peak_margin_db,
        band_deltas,
        composite_error,
        passed,
        findings,
    }
}
