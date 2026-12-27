use serde::{Deserialize, Serialize};

use crate::acoustic::types::{
    AcousticGateProfile, AcousticGateVerdict, AcousticPolicyError, BandAssertion, BandAssertions,
    CLEAN_MIX_MAX_LUFS, CLEAN_MIX_MAX_TRUE_PEAK_DBTP, CLEAN_MIX_MIN_LUFS, DEFAULT_MAX_DC_OFFSET,
    DEFAULT_MIN_RMS_DBFS, DetailedAcousticReport, GateFinding, GateFindingSeverity,
    GateVerdictStatus, SATURATED_MAX_CLIP_RATIO, SATURATED_MAX_LUFS, SATURATED_MAX_TRUE_PEAK_DBTP,
    SATURATED_MIN_LUFS,
};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcousticGatePolicy {
    #[serde(default)]
    pub profile: AcousticGateProfile,
    #[serde(default)]
    pub min_rms_dbfs: Option<f64>,
    #[serde(default)]
    pub max_dc_offset: Option<f64>,
    #[serde(default)]
    pub max_true_peak_dbtp: Option<f64>,
    #[serde(default)]
    pub min_integrated_lufs: Option<f64>,
    #[serde(default)]
    pub max_integrated_lufs: Option<f64>,
    #[serde(default)]
    pub max_clip_sample_count: Option<u64>,
    #[serde(default)]
    pub max_clip_ratio: Option<f64>,
    #[serde(default)]
    pub max_nan_inf: Option<u64>,
    #[serde(default)]
    pub max_step_delta: Option<f64>,
    #[serde(default)]
    pub band_assertions: Option<BandAssertions>,
}

impl AcousticGatePolicy {
    pub fn clean_mix() -> Self {
        Self {
            profile: AcousticGateProfile::CleanMix,
            ..Self::default()
        }
    }

    pub fn saturated_sound_design() -> Self {
        Self {
            profile: AcousticGateProfile::SaturatedSoundDesign,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), AcousticPolicyError> {
        check_opt_finite("min_rms_dbfs", self.min_rms_dbfs)?;
        check_opt_non_negative("max_dc_offset", self.max_dc_offset)?;
        check_opt_finite("max_true_peak_dbtp", self.max_true_peak_dbtp)?;
        check_opt_finite("min_integrated_lufs", self.min_integrated_lufs)?;
        check_opt_finite("max_integrated_lufs", self.max_integrated_lufs)?;
        if let (Some(min_lufs), Some(max_lufs)) =
            (self.min_integrated_lufs, self.max_integrated_lufs)
            && min_lufs > max_lufs
        {
            return Err(AcousticPolicyError::InvalidField {
                field: "min_integrated_lufs",
                message: "min_integrated_lufs must be less than or equal to max_integrated_lufs"
                    .to_string(),
            });
        }
        if let Some(ratio) = self.max_clip_ratio
            && (!ratio.is_finite() || !(0.0..=1.0).contains(&ratio))
        {
            return Err(AcousticPolicyError::InvalidField {
                field: "max_clip_ratio",
                message: "max_clip_ratio must be finite and within [0.0, 1.0]".to_string(),
            });
        }
        check_opt_non_negative("max_step_delta", self.max_step_delta)?;
        if let Some(bands) = self.band_assertions {
            validate_band_assertion("band_assertions.low", bands.low)?;
            validate_band_assertion("band_assertions.mid", bands.mid)?;
            validate_band_assertion("band_assertions.high", bands.high)?;
        }
        Ok(())
    }

    pub fn evaluate(&self, report: &DetailedAcousticReport) -> AcousticGateVerdict {
        let mut findings = Vec::new();
        let core = &report.core;
        let min_rms_dbfs = self.min_rms_dbfs.unwrap_or(DEFAULT_MIN_RMS_DBFS);
        let max_dc_offset = self.max_dc_offset.unwrap_or(DEFAULT_MAX_DC_OFFSET);
        let max_nan_inf = self.max_nan_inf.unwrap_or(0);

        if core.frame_count == 0 {
            findings.push(GateFinding {
                code: "empty_render".to_string(),
                severity: GateFindingSeverity::Fail,
                metric: "frame_count".to_string(),
                actual: 0.0,
                limit: 1.0,
                message: "rendered audio buffer has zero frames".to_string(),
            });
        }

        if core.nan_inf_count > max_nan_inf {
            findings.push(GateFinding {
                code: "non_finite_samples".to_string(),
                severity: GateFindingSeverity::Fail,
                metric: "nan_inf_count".to_string(),
                actual: core.nan_inf_count as f64,
                limit: max_nan_inf as f64,
                message: format!(
                    "detected {} non-finite (NaN/Inf) samples exceeding limit {}",
                    core.nan_inf_count, max_nan_inf
                ),
            });
        }

        if core.rms_dbfs < min_rms_dbfs {
            findings.push(GateFinding {
                code: "silence_detected".to_string(),
                severity: GateFindingSeverity::Fail,
                metric: "rms_dbfs".to_string(),
                actual: core.rms_dbfs,
                limit: min_rms_dbfs,
                message: format!(
                    "RMS {:.2} dBFS is below non-silence floor {:.2} dBFS",
                    core.rms_dbfs, min_rms_dbfs
                ),
            });
        }

        let max_abs_dc = core.dc_offset_l.abs().max(core.dc_offset_r.abs());
        if max_abs_dc > max_dc_offset {
            findings.push(GateFinding {
                code: "dc_offset_exceeded".to_string(),
                severity: GateFindingSeverity::Fail,
                metric: "dc_offset".to_string(),
                actual: max_abs_dc,
                limit: max_dc_offset,
                message: format!(
                    "DC offset {:.5} exceeds limit {:.5}",
                    max_abs_dc, max_dc_offset
                ),
            });
        }

        if let Some(limit) = self.max_step_delta
            && core.max_step_delta > limit
        {
            findings.push(GateFinding {
                code: "step_delta_exceeded".to_string(),
                severity: GateFindingSeverity::Fail,
                metric: "max_step_delta".to_string(),
                actual: core.max_step_delta,
                limit,
                message: format!(
                    "max step delta {:.5} exceeds limit {:.5}",
                    core.max_step_delta, limit
                ),
            });
        }

        match self.profile {
            AcousticGateProfile::CleanMix => {
                let max_peak = self
                    .max_true_peak_dbtp
                    .unwrap_or(CLEAN_MIX_MAX_TRUE_PEAK_DBTP);
                let max_clips = self.max_clip_sample_count.unwrap_or(0);
                let min_lufs = self.min_integrated_lufs.unwrap_or(CLEAN_MIX_MIN_LUFS);
                let max_lufs = self.max_integrated_lufs.unwrap_or(CLEAN_MIX_MAX_LUFS);

                if core.clip_sample_count > max_clips {
                    findings.push(GateFinding {
                        code: "hard_clipping".to_string(),
                        severity: GateFindingSeverity::Fail,
                        metric: "clip_sample_count".to_string(),
                        actual: core.clip_sample_count as f64,
                        limit: max_clips as f64,
                        message: format!(
                            "clip sample count {} exceeds clean_mix limit {}",
                            core.clip_sample_count, max_clips
                        ),
                    });
                }
                if report.true_peak_dbtp > max_peak {
                    findings.push(GateFinding {
                        code: "true_peak_exceeded".to_string(),
                        severity: GateFindingSeverity::Fail,
                        metric: "true_peak_dbtp".to_string(),
                        actual: report.true_peak_dbtp,
                        limit: max_peak,
                        message: format!(
                            "true peak {:.2} dBTP exceeds clean_mix limit {:.2} dBTP",
                            report.true_peak_dbtp, max_peak
                        ),
                    });
                }
                if report.integrated_lufs > max_lufs {
                    findings.push(GateFinding {
                        code: "loudness_too_hot".to_string(),
                        severity: GateFindingSeverity::Fail,
                        metric: "integrated_lufs".to_string(),
                        actual: report.integrated_lufs,
                        limit: max_lufs,
                        message: format!(
                            "integrated loudness {:.2} LUFS exceeds clean_mix ceiling {:.2} LUFS",
                            report.integrated_lufs, max_lufs
                        ),
                    });
                } else if report.integrated_lufs < min_lufs {
                    findings.push(GateFinding {
                        code: "loudness_below_target".to_string(),
                        severity: GateFindingSeverity::Warning,
                        metric: "integrated_lufs".to_string(),
                        actual: report.integrated_lufs,
                        limit: min_lufs,
                        message: format!(
                            "integrated loudness {:.2} LUFS is below target floor {:.2} LUFS",
                            report.integrated_lufs, min_lufs
                        ),
                    });
                }
            }
            AcousticGateProfile::SaturatedSoundDesign => {
                let max_peak = self
                    .max_true_peak_dbtp
                    .unwrap_or(SATURATED_MAX_TRUE_PEAK_DBTP);
                let max_clip_ratio = self.max_clip_ratio.unwrap_or(SATURATED_MAX_CLIP_RATIO);
                let min_lufs = self.min_integrated_lufs.unwrap_or(SATURATED_MIN_LUFS);
                let max_lufs = self.max_integrated_lufs.unwrap_or(SATURATED_MAX_LUFS);

                if report.clip_ratio > max_clip_ratio {
                    findings.push(GateFinding {
                        code: "excessive_clipping".to_string(),
                        severity: GateFindingSeverity::Fail,
                        metric: "clip_ratio".to_string(),
                        actual: report.clip_ratio,
                        limit: max_clip_ratio,
                        message: format!(
                            "clip ratio {:.5} exceeds saturated_sound_design limit {:.5}",
                            report.clip_ratio, max_clip_ratio
                        ),
                    });
                } else if core.clip_sample_count > 0 {
                    findings.push(GateFinding {
                        code: "controlled_saturation_clipping".to_string(),
                        severity: GateFindingSeverity::Warning,
                        metric: "clip_sample_count".to_string(),
                        actual: core.clip_sample_count as f64,
                        limit: 0.0,
                        message: format!(
                            "detected {} clipped samples within saturated_sound_design tolerance",
                            core.clip_sample_count
                        ),
                    });
                }

                if report.true_peak_dbtp > max_peak {
                    findings.push(GateFinding {
                        code: "true_peak_exceeded".to_string(),
                        severity: GateFindingSeverity::Fail,
                        metric: "true_peak_dbtp".to_string(),
                        actual: report.true_peak_dbtp,
                        limit: max_peak,
                        message: format!(
                            "true peak {:.2} dBTP exceeds saturated_sound_design limit {:.2} dBTP",
                            report.true_peak_dbtp, max_peak
                        ),
                    });
                } else if report.true_peak_dbtp > CLEAN_MIX_MAX_TRUE_PEAK_DBTP {
                    findings.push(GateFinding {
                        code: "saturated_true_peak_headroom".to_string(),
                        severity: GateFindingSeverity::Warning,
                        metric: "true_peak_dbtp".to_string(),
                        actual: report.true_peak_dbtp,
                        limit: CLEAN_MIX_MAX_TRUE_PEAK_DBTP,
                        message: format!(
                            "true peak {:.2} dBTP is hotter than clean_mix headroom {:.2} dBTP",
                            report.true_peak_dbtp, CLEAN_MIX_MAX_TRUE_PEAK_DBTP
                        ),
                    });
                }

                if report.integrated_lufs > max_lufs {
                    findings.push(GateFinding {
                        code: "loudness_too_hot".to_string(),
                        severity: GateFindingSeverity::Fail,
                        metric: "integrated_lufs".to_string(),
                        actual: report.integrated_lufs,
                        limit: max_lufs,
                        message: format!(
                            "integrated loudness {:.2} LUFS exceeds saturated_sound_design ceiling {:.2} LUFS",
                            report.integrated_lufs, max_lufs
                        ),
                    });
                } else if report.integrated_lufs > CLEAN_MIX_MAX_LUFS {
                    findings.push(GateFinding {
                        code: "saturated_loudness_hot".to_string(),
                        severity: GateFindingSeverity::Warning,
                        metric: "integrated_lufs".to_string(),
                        actual: report.integrated_lufs,
                        limit: CLEAN_MIX_MAX_LUFS,
                        message: format!(
                            "integrated loudness {:.2} LUFS exceeds clean_mix ceiling {:.2} LUFS",
                            report.integrated_lufs, CLEAN_MIX_MAX_LUFS
                        ),
                    });
                } else if report.integrated_lufs < min_lufs {
                    findings.push(GateFinding {
                        code: "loudness_below_target".to_string(),
                        severity: GateFindingSeverity::Warning,
                        metric: "integrated_lufs".to_string(),
                        actual: report.integrated_lufs,
                        limit: min_lufs,
                        message: format!(
                            "integrated loudness {:.2} LUFS is below target floor {:.2} LUFS",
                            report.integrated_lufs, min_lufs
                        ),
                    });
                }
            }
            AcousticGateProfile::Custom => {
                if let Some(max_clips) = self.max_clip_sample_count
                    && core.clip_sample_count > max_clips
                {
                    findings.push(GateFinding {
                        code: "hard_clipping".to_string(),
                        severity: GateFindingSeverity::Fail,
                        metric: "clip_sample_count".to_string(),
                        actual: core.clip_sample_count as f64,
                        limit: max_clips as f64,
                        message: format!(
                            "clip sample count {} exceeds custom limit {}",
                            core.clip_sample_count, max_clips
                        ),
                    });
                }
                if let Some(max_ratio) = self.max_clip_ratio
                    && report.clip_ratio > max_ratio
                {
                    findings.push(GateFinding {
                        code: "excessive_clipping".to_string(),
                        severity: GateFindingSeverity::Fail,
                        metric: "clip_ratio".to_string(),
                        actual: report.clip_ratio,
                        limit: max_ratio,
                        message: format!(
                            "clip ratio {:.5} exceeds custom limit {:.5}",
                            report.clip_ratio, max_ratio
                        ),
                    });
                }
                if let Some(max_peak) = self.max_true_peak_dbtp
                    && report.true_peak_dbtp > max_peak
                {
                    findings.push(GateFinding {
                        code: "true_peak_exceeded".to_string(),
                        severity: GateFindingSeverity::Fail,
                        metric: "true_peak_dbtp".to_string(),
                        actual: report.true_peak_dbtp,
                        limit: max_peak,
                        message: format!(
                            "true peak {:.2} dBTP exceeds custom limit {:.2} dBTP",
                            report.true_peak_dbtp, max_peak
                        ),
                    });
                }
                if let Some(min_lufs) = self.min_integrated_lufs
                    && report.integrated_lufs < min_lufs
                {
                    findings.push(GateFinding {
                        code: "loudness_below_target".to_string(),
                        severity: GateFindingSeverity::Fail,
                        metric: "integrated_lufs".to_string(),
                        actual: report.integrated_lufs,
                        limit: min_lufs,
                        message: format!(
                            "integrated loudness {:.2} LUFS is below custom minimum {:.2} LUFS",
                            report.integrated_lufs, min_lufs
                        ),
                    });
                }
                if let Some(max_lufs) = self.max_integrated_lufs
                    && report.integrated_lufs > max_lufs
                {
                    findings.push(GateFinding {
                        code: "loudness_too_hot".to_string(),
                        severity: GateFindingSeverity::Fail,
                        metric: "integrated_lufs".to_string(),
                        actual: report.integrated_lufs,
                        limit: max_lufs,
                        message: format!(
                            "integrated loudness {:.2} LUFS exceeds custom maximum {:.2} LUFS",
                            report.integrated_lufs, max_lufs
                        ),
                    });
                }
            }
        }

        if let Some(bands) = self.band_assertions {
            eval_band_assertion(
                "band_energies.low_dbfs",
                core.band_energies.low_dbfs,
                bands.low,
                &mut findings,
            );
            eval_band_assertion(
                "band_energies.mid_dbfs",
                core.band_energies.mid_dbfs,
                bands.mid,
                &mut findings,
            );
            eval_band_assertion(
                "band_energies.high_dbfs",
                core.band_energies.high_dbfs,
                bands.high,
                &mut findings,
            );
        }

        let status = if findings
            .iter()
            .any(|f| f.severity == GateFindingSeverity::Fail)
        {
            GateVerdictStatus::Fail
        } else if findings
            .iter()
            .any(|f| f.severity == GateFindingSeverity::Warning)
        {
            GateVerdictStatus::Warning
        } else {
            GateVerdictStatus::Pass
        };

        AcousticGateVerdict {
            status,
            profile: self.profile,
            findings,
        }
    }
}

fn check_opt_finite(field: &'static str, value: Option<f64>) -> Result<(), AcousticPolicyError> {
    if let Some(v) = value
        && !v.is_finite()
    {
        return Err(AcousticPolicyError::InvalidField {
            field,
            message: format!("{field} must be a finite number"),
        });
    }
    Ok(())
}

fn check_opt_non_negative(
    field: &'static str,
    value: Option<f64>,
) -> Result<(), AcousticPolicyError> {
    if let Some(v) = value
        && (!v.is_finite() || v < 0.0)
    {
        return Err(AcousticPolicyError::InvalidField {
            field,
            message: format!("{field} must be finite and non-negative"),
        });
    }
    Ok(())
}

fn validate_band_assertion(
    field: &'static str,
    assertion: Option<BandAssertion>,
) -> Result<(), AcousticPolicyError> {
    if let Some(a) = assertion {
        check_opt_finite(field, a.min_dbfs)?;
        check_opt_finite(field, a.max_dbfs)?;
        if let (Some(min_v), Some(max_v)) = (a.min_dbfs, a.max_dbfs)
            && min_v > max_v
        {
            return Err(AcousticPolicyError::InvalidField {
                field,
                message: format!("{field}.min_dbfs must be <= max_dbfs"),
            });
        }
    }
    Ok(())
}

fn eval_band_assertion(
    metric: &str,
    actual: f64,
    assertion: Option<BandAssertion>,
    findings: &mut Vec<GateFinding>,
) {
    let Some(bounds) = assertion else {
        return;
    };
    if let Some(min_v) = bounds.min_dbfs
        && actual < min_v
    {
        findings.push(GateFinding {
            code: "band_energy_below_min".to_string(),
            severity: GateFindingSeverity::Fail,
            metric: metric.to_string(),
            actual,
            limit: min_v,
            message: format!("{metric} ({actual:.2} dBFS) is below minimum {min_v:.2} dBFS"),
        });
    }
    if let Some(max_v) = bounds.max_dbfs
        && actual > max_v
    {
        findings.push(GateFinding {
            code: "band_energy_above_max".to_string(),
            severity: GateFindingSeverity::Fail,
            metric: metric.to_string(),
            actual,
            limit: max_v,
            message: format!("{metric} ({actual:.2} dBFS) exceeds maximum {max_v:.2} dBFS"),
        });
    }
}
