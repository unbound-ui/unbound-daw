use serde::{Deserialize, Serialize};

use crate::acoustic::calibration::{
    BaselineRelativeTolerance, SparseRegionContext, TIER0_DEAD_SILENCE_DBFS,
    calibrated_profile_thresholds, derive_verdict_status, evaluate_tier0_safety,
    evaluate_with_baseline, evaluate_with_baseline_and_context, resolve_effective_rms_for_report,
};
use crate::acoustic::types::{
    AcousticGateProfile, AcousticGateVerdict, AcousticPolicyError, BandAssertion, BandAssertions,
    CLEAN_MIX_MAX_LUFS, DetailedAcousticReport, GateFinding, GateFindingSeverity,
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
    pub fn from_profile(profile: AcousticGateProfile) -> Self {
        Self {
            profile,
            ..Self::default()
        }
    }

    pub fn clean_mix() -> Self {
        Self::from_profile(AcousticGateProfile::CleanMix)
    }

    pub fn streaming_master() -> Self {
        Self::from_profile(AcousticGateProfile::StreamingMaster)
    }

    pub fn club_edm_master() -> Self {
        Self::from_profile(AcousticGateProfile::ClubEdmMaster)
    }

    pub fn lofi_saturated() -> Self {
        Self::from_profile(AcousticGateProfile::LofiSaturated)
    }

    pub fn ambient_cinematic() -> Self {
        Self::from_profile(AcousticGateProfile::AmbientCinematic)
    }

    pub fn solo_stem_percussion() -> Self {
        Self::from_profile(AcousticGateProfile::SoloStemPercussion)
    }

    pub fn saturated_sound_design() -> Self {
        Self::from_profile(AcousticGateProfile::SaturatedSoundDesign)
    }

    pub fn custom() -> Self {
        Self::from_profile(AcousticGateProfile::Custom)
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
        self.evaluate_with_sparse_context(report, None)
    }

    pub fn evaluate_with_sparse_context(
        &self,
        report: &DetailedAcousticReport,
        sparse_context: Option<SparseRegionContext>,
    ) -> AcousticGateVerdict {
        let mut findings = Vec::new();
        let core = &report.core;
        let calibrated = calibrated_profile_thresholds(self.profile);
        let min_rms_dbfs = self.min_rms_dbfs.unwrap_or(calibrated.min_rms_dbfs);
        let max_dc_offset = self.max_dc_offset.unwrap_or(calibrated.max_dc_offset);
        let effective_rms_dbfs = resolve_effective_rms_for_report(report, sparse_context);
        let enforce_dead_silence = self
            .min_rms_dbfs
            .is_none_or(|explicit_floor| explicit_floor > TIER0_DEAD_SILENCE_DBFS);

        evaluate_tier0_safety(
            report,
            effective_rms_dbfs,
            enforce_dead_silence,
            &mut findings,
        );

        if let Some(rms_dbfs) = effective_rms_dbfs
            && rms_dbfs > TIER0_DEAD_SILENCE_DBFS
            && rms_dbfs < min_rms_dbfs
        {
            findings.push(GateFinding {
                code: "silence_detected".to_string(),
                severity: GateFindingSeverity::Fail,
                metric: "rms_dbfs".to_string(),
                actual: rms_dbfs,
                limit: min_rms_dbfs,
                message: format!(
                    "RMS {:.2} dBFS is below non-silence floor {:.2} dBFS",
                    rms_dbfs, min_rms_dbfs
                ),
            });
        }

        let max_abs_dc = core.dc_offset_l.abs().max(core.dc_offset_r.abs());
        if max_abs_dc.is_finite()
            && max_abs_dc > max_dc_offset
            && !findings.iter().any(|f| f.code == "tier0_extreme_dc_offset")
        {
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
            AcousticGateProfile::Custom => {
                self.evaluate_custom_profile(report, &mut findings);
            }
            AcousticGateProfile::SaturatedSoundDesign => {
                self.evaluate_legacy_saturated_profile(report, &mut findings);
            }
            _ => {
                self.evaluate_calibrated_profile(report, &calibrated, &mut findings);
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

        let status = derive_verdict_status(&findings);

        AcousticGateVerdict {
            status,
            profile: self.profile,
            findings,
        }
    }

    pub fn evaluate_with_baseline(
        &self,
        baseline: &DetailedAcousticReport,
        candidate: &DetailedAcousticReport,
    ) -> AcousticGateVerdict {
        evaluate_with_baseline(self, baseline, candidate)
    }

    pub fn evaluate_with_baseline_and_context(
        &self,
        baseline: &DetailedAcousticReport,
        candidate: &DetailedAcousticReport,
        sparse_context: Option<SparseRegionContext>,
        tolerance: BaselineRelativeTolerance,
    ) -> AcousticGateVerdict {
        evaluate_with_baseline_and_context(self, baseline, candidate, sparse_context, tolerance)
    }

    fn evaluate_calibrated_profile(
        &self,
        report: &DetailedAcousticReport,
        calibrated: &crate::acoustic::calibration::CalibratedProfileThresholds,
        findings: &mut Vec<GateFinding>,
    ) {
        let core = &report.core;
        let profile_label = profile_name(self.profile);

        if let Some(max_clips) = self.max_clip_sample_count {
            if core.clip_sample_count > max_clips {
                findings.push(GateFinding {
                    code: "hard_clipping".to_string(),
                    severity: GateFindingSeverity::Fail,
                    metric: "clip_sample_count".to_string(),
                    actual: core.clip_sample_count as f64,
                    limit: max_clips as f64,
                    message: format!(
                        "clip sample count {} exceeds {profile_label} limit {}",
                        core.clip_sample_count, max_clips
                    ),
                });
            }
        } else if let Some(fail_ratio) = self.max_clip_ratio.or(calibrated.fail_clip_ratio) {
            if fail_ratio == 0.0 {
                if core.clip_sample_count > 0 || report.clip_ratio > 0.0 {
                    findings.push(GateFinding {
                        code: "hard_clipping".to_string(),
                        severity: GateFindingSeverity::Fail,
                        metric: "clip_sample_count".to_string(),
                        actual: core.clip_sample_count as f64,
                        limit: 0.0,
                        message: format!(
                            "clip sample count {} exceeds {profile_label} zero-clipping limit",
                            core.clip_sample_count
                        ),
                    });
                }
            } else if report.clip_ratio > fail_ratio {
                let code = if self.profile == AcousticGateProfile::CleanMix {
                    "hard_clipping"
                } else {
                    "excessive_clipping"
                };
                findings.push(GateFinding {
                    code: code.to_string(),
                    severity: GateFindingSeverity::Fail,
                    metric: "clip_ratio".to_string(),
                    actual: report.clip_ratio,
                    limit: fail_ratio,
                    message: format!(
                        "clip ratio {:.5} exceeds {profile_label} limit {:.5}",
                        report.clip_ratio, fail_ratio
                    ),
                });
            } else if core.clip_sample_count > 0 || report.clip_ratio > 0.0 {
                let warn_limit = calibrated.warn_clip_ratio.unwrap_or(0.0);
                let code = if self.profile == AcousticGateProfile::LofiSaturated {
                    "controlled_saturation_clipping"
                } else {
                    "clip_ratio_warning"
                };
                findings.push(GateFinding {
                    code: code.to_string(),
                    severity: GateFindingSeverity::Warning,
                    metric: "clip_ratio".to_string(),
                    actual: report.clip_ratio,
                    limit: warn_limit,
                    message: format!(
                        "clip ratio {:.5} ({} samples) within {profile_label} soft tolerance {:.5}",
                        report.clip_ratio, core.clip_sample_count, fail_ratio
                    ),
                });
            }
        }

        let has_tier0_tp = findings.iter().any(|f| f.code == "tier0_extreme_true_peak");
        if !has_tier0_tp {
            let fail_peak = self.max_true_peak_dbtp.or(calibrated.fail_true_peak_dbtp);
            let warn_peak = calibrated
                .warn_true_peak_dbtp
                .filter(|&w| fail_peak.is_none_or(|f| w < f));

            if let Some(fail_limit) = fail_peak
                && report.true_peak_dbtp > fail_limit
            {
                findings.push(GateFinding {
                    code: "true_peak_exceeded".to_string(),
                    severity: GateFindingSeverity::Fail,
                    metric: "true_peak_dbtp".to_string(),
                    actual: report.true_peak_dbtp,
                    limit: fail_limit,
                    message: format!(
                        "true peak {:.2} dBTP exceeds {profile_label} limit {:.2} dBTP",
                        report.true_peak_dbtp, fail_limit
                    ),
                });
            } else if let Some(warn_limit) = warn_peak
                && report.true_peak_dbtp > warn_limit
            {
                findings.push(GateFinding {
                    code: "true_peak_headroom_warning".to_string(),
                    severity: GateFindingSeverity::Warning,
                    metric: "true_peak_dbtp".to_string(),
                    actual: report.true_peak_dbtp,
                    limit: warn_limit,
                    message: format!(
                        "true peak {:.2} dBTP exceeds {profile_label} soft headroom {:.2} dBTP",
                        report.true_peak_dbtp, warn_limit
                    ),
                });
            }
        }

        let min_lufs = self.min_integrated_lufs.or(calibrated.min_integrated_lufs);
        let max_lufs = self.max_integrated_lufs.or(calibrated.max_integrated_lufs);

        if let Some(max_limit) = max_lufs
            && report.integrated_lufs > max_limit
        {
            findings.push(GateFinding {
                code: "loudness_too_hot".to_string(),
                severity: GateFindingSeverity::Fail,
                metric: "integrated_lufs".to_string(),
                actual: report.integrated_lufs,
                limit: max_limit,
                message: format!(
                    "integrated loudness {:.2} LUFS exceeds {profile_label} ceiling {:.2} LUFS",
                    report.integrated_lufs, max_limit
                ),
            });
        } else if let Some(min_limit) = min_lufs
            && report.integrated_lufs < min_limit
        {
            findings.push(GateFinding {
                code: "loudness_below_target".to_string(),
                severity: GateFindingSeverity::Warning,
                metric: "integrated_lufs".to_string(),
                actual: report.integrated_lufs,
                limit: min_limit,
                message: format!(
                    "integrated loudness {:.2} LUFS is below {profile_label} target floor {:.2} LUFS",
                    report.integrated_lufs, min_limit
                ),
            });
        }
    }

    fn evaluate_legacy_saturated_profile(
        &self,
        report: &DetailedAcousticReport,
        findings: &mut Vec<GateFinding>,
    ) {
        let core = &report.core;
        let calibrated = calibrated_profile_thresholds(AcousticGateProfile::SaturatedSoundDesign);
        let max_peak = self
            .max_true_peak_dbtp
            .or(calibrated.fail_true_peak_dbtp)
            .unwrap_or(-0.1);
        let warn_peak = calibrated.warn_true_peak_dbtp.unwrap_or(-1.0);
        let max_clip_ratio = self
            .max_clip_ratio
            .or(calibrated.fail_clip_ratio)
            .unwrap_or(0.005);
        let min_lufs = self
            .min_integrated_lufs
            .or(calibrated.min_integrated_lufs)
            .unwrap_or(-24.0);
        let max_lufs = self
            .max_integrated_lufs
            .or(calibrated.max_integrated_lufs)
            .unwrap_or(-3.0);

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

        let has_tier0_tp = findings.iter().any(|f| f.code == "tier0_extreme_true_peak");
        if !has_tier0_tp {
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
            } else if report.true_peak_dbtp > warn_peak {
                findings.push(GateFinding {
                    code: "saturated_true_peak_headroom".to_string(),
                    severity: GateFindingSeverity::Warning,
                    metric: "true_peak_dbtp".to_string(),
                    actual: report.true_peak_dbtp,
                    limit: warn_peak,
                    message: format!(
                        "true peak {:.2} dBTP is hotter than clean_mix headroom {:.2} dBTP",
                        report.true_peak_dbtp, warn_peak
                    ),
                });
            }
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

    fn evaluate_custom_profile(
        &self,
        report: &DetailedAcousticReport,
        findings: &mut Vec<GateFinding>,
    ) {
        let core = &report.core;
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
        let has_tier0_tp = findings.iter().any(|f| f.code == "tier0_extreme_true_peak");
        if !has_tier0_tp
            && let Some(max_peak) = self.max_true_peak_dbtp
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

const fn profile_name(profile: AcousticGateProfile) -> &'static str {
    match profile {
        AcousticGateProfile::CleanMix => "clean_mix",
        AcousticGateProfile::StreamingMaster => "streaming_master",
        AcousticGateProfile::ClubEdmMaster => "club_edm_master",
        AcousticGateProfile::LofiSaturated => "lofi_saturated",
        AcousticGateProfile::AmbientCinematic => "ambient_cinematic",
        AcousticGateProfile::SoloStemPercussion => "solo_stem_percussion",
        AcousticGateProfile::SaturatedSoundDesign => "saturated_sound_design",
        AcousticGateProfile::Custom => "custom",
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
