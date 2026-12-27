use serde::{Deserialize, Serialize};
use unbound_daw_core::acoustic::{BandEnergies, DetailedAcousticReport, SpectralBandProfile};

use crate::error::McpError;

pub const DEFAULT_MIN_FUNDAMENTAL_CONFIDENCE: f64 = 0.5;
const UNVOICED_PITCH_PENALTY: f64 = 2.0;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetAcousticFeatures {
    #[serde(default)]
    pub spectral_centroid_hz: Option<f64>,
    #[serde(default)]
    pub spectral_rolloff_85_hz: Option<f64>,
    #[serde(default)]
    pub attack_time_ms: Option<f64>,
    #[serde(default)]
    pub decay_time_ms: Option<f64>,
    #[serde(default, alias = "envelope_crest_factor_db")]
    pub envelope_crest_factor: Option<f64>,
    #[serde(default)]
    pub integrated_lufs: Option<f64>,
    #[serde(default)]
    pub fundamental_hz: Option<f64>,
    #[serde(default)]
    pub min_fundamental_confidence: Option<f64>,
    #[serde(default)]
    pub band_energies: Option<BandEnergies>,
    #[serde(default)]
    pub spectral_bands: Option<SpectralBandProfile>,
}

impl TargetAcousticFeatures {
    pub fn from_report(report: &DetailedAcousticReport) -> Self {
        let mut target = Self {
            integrated_lufs: Some(report.integrated_lufs),
            band_energies: Some(report.core.band_energies),
            spectral_bands: Some(report.spectral_bands),
            ..Self::default()
        };
        if let Some(features) = report.acoustic_features {
            if features.spectral_centroid_hz.is_finite() && features.spectral_centroid_hz > 1.0 {
                target.spectral_centroid_hz = Some(features.spectral_centroid_hz);
            }
            if features.spectral_rolloff_85_hz.is_finite() && features.spectral_rolloff_85_hz > 1.0
            {
                target.spectral_rolloff_85_hz = Some(features.spectral_rolloff_85_hz);
            }
            if features.envelope_profile.attack_time_ms.is_finite()
                && features.envelope_profile.attack_time_ms >= 0.0
            {
                target.attack_time_ms = Some(features.envelope_profile.attack_time_ms);
            }
            if features.envelope_profile.decay_time_ms.is_finite()
                && features.envelope_profile.decay_time_ms >= 0.0
            {
                target.decay_time_ms = Some(features.envelope_profile.decay_time_ms);
            }
            if features.envelope_profile.crest_factor_db.is_finite() {
                target.envelope_crest_factor = Some(features.envelope_profile.crest_factor_db);
            }
            if features.pitch_estimate.confidence >= DEFAULT_MIN_FUNDAMENTAL_CONFIDENCE
                && let Some(f0) = features.pitch_estimate.fundamental_hz
                && f0.is_finite()
                && f0 > 1.0
            {
                target.fundamental_hz = Some(f0);
            }
        }
        target
    }

    pub fn has_any_dimension(&self) -> bool {
        self.spectral_centroid_hz.is_some()
            || self.spectral_rolloff_85_hz.is_some()
            || self.attack_time_ms.is_some()
            || self.decay_time_ms.is_some()
            || self.envelope_crest_factor.is_some()
            || self.integrated_lufs.is_some()
            || self.fundamental_hz.is_some()
            || self.band_energies.is_some()
            || self.spectral_bands.is_some()
    }

    pub fn validate(&self) -> Result<(), McpError> {
        if !self.has_any_dimension() {
            return Err(McpError::invalid_field(
                "target_features",
                "target_features must specify at least one acoustic feature dimension",
            ));
        }
        check_opt_positive(
            "target_features.spectral_centroid_hz",
            self.spectral_centroid_hz,
        )?;
        check_opt_positive(
            "target_features.spectral_rolloff_85_hz",
            self.spectral_rolloff_85_hz,
        )?;
        check_opt_non_negative("target_features.attack_time_ms", self.attack_time_ms)?;
        check_opt_non_negative("target_features.decay_time_ms", self.decay_time_ms)?;
        check_opt_finite(
            "target_features.envelope_crest_factor",
            self.envelope_crest_factor,
        )?;
        check_opt_finite("target_features.integrated_lufs", self.integrated_lufs)?;
        check_opt_positive("target_features.fundamental_hz", self.fundamental_hz)?;
        if let Some(conf) = self.min_fundamental_confidence
            && (!conf.is_finite() || !(0.0..=1.0).contains(&conf))
        {
            return Err(McpError::invalid_field(
                "target_features.min_fundamental_confidence",
                "min_fundamental_confidence must be finite and within [0.0, 1.0]",
            ));
        }
        if let Some(bands) = self.band_energies {
            check_finite("target_features.band_energies.low_dbfs", bands.low_dbfs)?;
            check_finite("target_features.band_energies.mid_dbfs", bands.mid_dbfs)?;
            check_finite("target_features.band_energies.high_dbfs", bands.high_dbfs)?;
        }
        if let Some(profile) = self.spectral_bands {
            check_finite(
                "target_features.spectral_bands.sub_bass_dbfs",
                profile.sub_bass_dbfs,
            )?;
            check_finite(
                "target_features.spectral_bands.bass_dbfs",
                profile.bass_dbfs,
            )?;
            check_finite(
                "target_features.spectral_bands.low_mid_dbfs",
                profile.low_mid_dbfs,
            )?;
            check_finite(
                "target_features.spectral_bands.high_mid_dbfs",
                profile.high_mid_dbfs,
            )?;
            check_finite(
                "target_features.spectral_bands.presence_dbfs",
                profile.presence_dbfs,
            )?;
            check_finite(
                "target_features.spectral_bands.brilliance_dbfs",
                profile.brilliance_dbfs,
            )?;
        }
        Ok(())
    }
}

fn default_weight() -> f64 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureWeights {
    #[serde(default = "default_weight")]
    pub spectral_centroid: f64,
    #[serde(default = "default_weight")]
    pub spectral_rolloff_85: f64,
    #[serde(default = "default_weight")]
    pub envelope: f64,
    #[serde(default = "default_weight")]
    pub integrated_lufs: f64,
    #[serde(default = "default_weight")]
    pub fundamental: f64,
    #[serde(default = "default_weight")]
    pub band_energies: f64,
    #[serde(default = "default_weight")]
    pub spectral_bands: f64,
}

impl Default for FeatureWeights {
    fn default() -> Self {
        Self {
            spectral_centroid: 1.0,
            spectral_rolloff_85: 1.0,
            envelope: 1.0,
            integrated_lufs: 1.0,
            fundamental: 1.0,
            band_energies: 1.0,
            spectral_bands: 1.0,
        }
    }
}

impl FeatureWeights {
    pub fn validate(&self) -> Result<(), McpError> {
        let fields = [
            ("weights.spectral_centroid", self.spectral_centroid),
            ("weights.spectral_rolloff_85", self.spectral_rolloff_85),
            ("weights.envelope", self.envelope),
            ("weights.integrated_lufs", self.integrated_lufs),
            ("weights.fundamental", self.fundamental),
            ("weights.band_energies", self.band_energies),
            ("weights.spectral_bands", self.spectral_bands),
        ];
        let mut sum = 0.0_f64;
        for (name, val) in fields {
            if !val.is_finite() || val < 0.0 {
                return Err(McpError::invalid_field(
                    name,
                    format!("{name} must be finite and non-negative"),
                ));
            }
            sum += val;
        }
        if sum <= 0.0 {
            return Err(McpError::invalid_field(
                "weights",
                "at least one feature weight must be positive",
            ));
        }
        Ok(())
    }
}

pub fn compute_feature_distance(
    candidate: &DetailedAcousticReport,
    target: &TargetAcousticFeatures,
    weights: &FeatureWeights,
) -> f64 {
    let mut weighted_sum = 0.0_f64;
    let mut total_weight = 0.0_f64;

    if let Some(features) = candidate.acoustic_features {
        if let Some(target_c) = target.spectral_centroid_hz
            && weights.spectral_centroid > 0.0
        {
            let cand_c = features.spectral_centroid_hz.max(1.0);
            let dist = (cand_c / target_c).log2().abs();
            weighted_sum += weights.spectral_centroid * dist;
            total_weight += weights.spectral_centroid;
        }

        if let Some(target_r) = target.spectral_rolloff_85_hz
            && weights.spectral_rolloff_85 > 0.0
        {
            let cand_r = features.spectral_rolloff_85_hz.max(1.0);
            let dist = (cand_r / target_r).log2().abs();
            weighted_sum += weights.spectral_rolloff_85 * dist;
            total_weight += weights.spectral_rolloff_85;
        }

        if weights.envelope > 0.0 {
            let mut env_acc = 0.0_f64;
            let mut env_count = 0usize;
            if let Some(target_att) = target.attack_time_ms {
                let cand_att = features.envelope_profile.attack_time_ms.max(0.0);
                env_acc += ((cand_att + 1.0) / (target_att + 1.0)).log2().abs();
                env_count += 1;
            }
            if let Some(target_dec) = target.decay_time_ms {
                let cand_dec = features.envelope_profile.decay_time_ms.max(0.0);
                env_acc += ((cand_dec + 1.0) / (target_dec + 1.0)).log2().abs();
                env_count += 1;
            }
            if let Some(target_crest) = target.envelope_crest_factor {
                env_acc += (features.envelope_profile.crest_factor_db - target_crest).abs() / 12.0;
                env_count += 1;
            }
            if env_count > 0 {
                weighted_sum += weights.envelope * (env_acc / (env_count as f64));
                total_weight += weights.envelope;
            }
        }

        if let Some(target_f0) = target.fundamental_hz
            && weights.fundamental > 0.0
        {
            let min_conf = target
                .min_fundamental_confidence
                .unwrap_or(DEFAULT_MIN_FUNDAMENTAL_CONFIDENCE);
            let pitch_dist = if features.pitch_estimate.confidence >= min_conf
                && let Some(cand_f0) = features.pitch_estimate.fundamental_hz
                && cand_f0 > 1.0
            {
                (1200.0 * (cand_f0 / target_f0).log2()).abs() / 100.0
            } else {
                UNVOICED_PITCH_PENALTY
            };
            weighted_sum += weights.fundamental * pitch_dist;
            total_weight += weights.fundamental;
        }
    }

    if let Some(target_lufs) = target.integrated_lufs
        && weights.integrated_lufs > 0.0
    {
        let dist = (candidate.integrated_lufs - target_lufs).abs() / 12.0;
        weighted_sum += weights.integrated_lufs * dist;
        total_weight += weights.integrated_lufs;
    }

    if let Some(target_bands) = target.band_energies
        && weights.band_energies > 0.0
    {
        let dl = candidate.core.band_energies.low_dbfs - target_bands.low_dbfs;
        let dm = candidate.core.band_energies.mid_dbfs - target_bands.mid_dbfs;
        let dh = candidate.core.band_energies.high_dbfs - target_bands.high_dbfs;
        let rms_diff = ((dl * dl + dm * dm + dh * dh) / 3.0).sqrt() / 12.0;
        weighted_sum += weights.band_energies * rms_diff;
        total_weight += weights.band_energies;
    }

    if let Some(target_spec) = target.spectral_bands
        && weights.spectral_bands > 0.0
    {
        let diffs = [
            candidate.spectral_bands.sub_bass_dbfs - target_spec.sub_bass_dbfs,
            candidate.spectral_bands.bass_dbfs - target_spec.bass_dbfs,
            candidate.spectral_bands.low_mid_dbfs - target_spec.low_mid_dbfs,
            candidate.spectral_bands.high_mid_dbfs - target_spec.high_mid_dbfs,
            candidate.spectral_bands.presence_dbfs - target_spec.presence_dbfs,
            candidate.spectral_bands.brilliance_dbfs - target_spec.brilliance_dbfs,
        ];
        let mean_sq = diffs.iter().map(|d| d * d).sum::<f64>() / 6.0;
        let rms_diff = mean_sq.sqrt() / 12.0;
        weighted_sum += weights.spectral_bands * rms_diff;
        total_weight += weights.spectral_bands;
    }

    if total_weight > 0.0 {
        weighted_sum / total_weight
    } else {
        f64::MAX
    }
}

fn check_finite(field: &str, value: f64) -> Result<(), McpError> {
    if !value.is_finite() {
        return Err(McpError::invalid_field(
            field,
            format!("{field} must be finite"),
        ));
    }
    Ok(())
}

fn check_opt_finite(field: &str, value: Option<f64>) -> Result<(), McpError> {
    if let Some(v) = value {
        check_finite(field, v)?;
    }
    Ok(())
}

fn check_opt_non_negative(field: &str, value: Option<f64>) -> Result<(), McpError> {
    if let Some(v) = value
        && (!v.is_finite() || v < 0.0)
    {
        return Err(McpError::invalid_field(
            field,
            format!("{field} must be finite and non-negative"),
        ));
    }
    Ok(())
}

fn check_opt_positive(field: &str, value: Option<f64>) -> Result<(), McpError> {
    if let Some(v) = value
        && (!v.is_finite() || v <= 0.0)
    {
        return Err(McpError::invalid_field(
            field,
            format!("{field} must be finite and greater than zero"),
        ));
    }
    Ok(())
}
