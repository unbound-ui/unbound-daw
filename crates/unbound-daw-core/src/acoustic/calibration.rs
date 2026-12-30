use serde::{Deserialize, Serialize};

use crate::acoustic::policy::AcousticGatePolicy;
use crate::acoustic::types::{
    AcousticGateProfile, AcousticGateVerdict, CLEAN_MIX_MAX_LUFS, CLEAN_MIX_MAX_TRUE_PEAK_DBTP,
    CLEAN_MIX_MIN_LUFS, DEFAULT_MAX_DC_OFFSET, DEFAULT_MIN_RMS_DBFS, DetailedAcousticReport,
    GateFinding, GateFindingSeverity, GateVerdictStatus, SATURATED_MAX_CLIP_RATIO,
    SATURATED_MAX_LUFS, SATURATED_MAX_TRUE_PEAK_DBTP, SATURATED_MIN_LUFS,
};

pub const TIER0_MAX_TRUE_PEAK_DBTP: f64 = 3.0;
pub const TIER0_MAX_DC_OFFSET: f64 = 0.10;
pub const TIER0_DEAD_SILENCE_DBFS: f64 = -96.0;

pub const BASELINE_TRUE_PEAK_TOLERANCE_DBTP: f64 = 0.15;
pub const BASELINE_CLIP_RATIO_TOLERANCE: f64 = 0.0005;
pub const BASELINE_DC_OFFSET_TOLERANCE: f64 = 0.005;
pub const BASELINE_LUFS_TOLERANCE: f64 = 0.3;
pub const BASELINE_RMS_TOLERANCE_DBFS: f64 = 0.5;
pub const SPARSE_ACTIVE_DUTY_CYCLE_THRESHOLD: f64 = 0.35;

pub const CODE_PREEXISTING_BASELINE_EXCEEDANCE: &str = "preexisting_baseline_exceedance";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateTier {
    Tier0PhysicalSafety,
    Tier1ProfileCalibration,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalibratedProfileThresholds {
    pub profile: AcousticGateProfile,
    pub warn_true_peak_dbtp: Option<f64>,
    pub fail_true_peak_dbtp: Option<f64>,
    pub min_integrated_lufs: Option<f64>,
    pub max_integrated_lufs: Option<f64>,
    pub warn_clip_ratio: Option<f64>,
    pub fail_clip_ratio: Option<f64>,
    pub min_rms_dbfs: f64,
    pub max_dc_offset: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaselineRelativeTolerance {
    pub max_true_peak_regression_dbtp: f64,
    pub max_clip_ratio_regression: f64,
    pub max_dc_offset_regression: f64,
    pub max_lufs_regression: f64,
    pub max_rms_regression_dbfs: f64,
}

impl Default for BaselineRelativeTolerance {
    fn default() -> Self {
        Self {
            max_true_peak_regression_dbtp: BASELINE_TRUE_PEAK_TOLERANCE_DBTP,
            max_clip_ratio_regression: BASELINE_CLIP_RATIO_TOLERANCE,
            max_dc_offset_regression: BASELINE_DC_OFFSET_TOLERANCE,
            max_lufs_regression: BASELINE_LUFS_TOLERANCE,
            max_rms_regression_dbfs: BASELINE_RMS_TOLERANCE_DBFS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SparseRegionContext {
    pub has_active_events: bool,
    pub active_duty_cycle: f64,
    #[serde(default)]
    pub active_window_rms_dbfs: Option<f64>,
}

impl SparseRegionContext {
    pub const fn intentional_rest() -> Self {
        Self {
            has_active_events: false,
            active_duty_cycle: 0.0,
            active_window_rms_dbfs: None,
        }
    }

    pub const fn dense() -> Self {
        Self {
            has_active_events: true,
            active_duty_cycle: 1.0,
            active_window_rms_dbfs: None,
        }
    }

    pub const fn sparse(active_duty_cycle: f64, active_window_rms_dbfs: Option<f64>) -> Self {
        Self {
            has_active_events: true,
            active_duty_cycle,
            active_window_rms_dbfs,
        }
    }
}

pub const fn calibrated_profile_thresholds(
    profile: AcousticGateProfile,
) -> CalibratedProfileThresholds {
    match profile {
        AcousticGateProfile::CleanMix => CalibratedProfileThresholds {
            profile,
            warn_true_peak_dbtp: Some(-1.0),
            fail_true_peak_dbtp: Some(-0.3),
            min_integrated_lufs: Some(CLEAN_MIX_MIN_LUFS),
            max_integrated_lufs: Some(CLEAN_MIX_MAX_LUFS),
            warn_clip_ratio: Some(0.0002),
            fail_clip_ratio: Some(0.001),
            min_rms_dbfs: -66.0,
            max_dc_offset: 0.03,
        },
        AcousticGateProfile::StreamingMaster => CalibratedProfileThresholds {
            profile,
            warn_true_peak_dbtp: None,
            fail_true_peak_dbtp: Some(-1.0),
            min_integrated_lufs: Some(-16.0),
            max_integrated_lufs: Some(-9.0),
            warn_clip_ratio: None,
            fail_clip_ratio: Some(0.0),
            min_rms_dbfs: -60.0,
            max_dc_offset: 0.02,
        },
        AcousticGateProfile::ClubEdmMaster => CalibratedProfileThresholds {
            profile,
            warn_true_peak_dbtp: Some(-0.3),
            fail_true_peak_dbtp: Some(0.0),
            min_integrated_lufs: Some(-11.0),
            max_integrated_lufs: Some(-4.5),
            warn_clip_ratio: Some(0.003),
            fail_clip_ratio: Some(0.01),
            min_rms_dbfs: -60.0,
            max_dc_offset: 0.03,
        },
        AcousticGateProfile::LofiSaturated => CalibratedProfileThresholds {
            profile,
            warn_true_peak_dbtp: Some(-0.1),
            fail_true_peak_dbtp: Some(0.5),
            min_integrated_lufs: Some(-24.0),
            max_integrated_lufs: Some(-5.0),
            warn_clip_ratio: Some(0.015),
            fail_clip_ratio: Some(0.05),
            min_rms_dbfs: -72.0,
            max_dc_offset: 0.05,
        },
        AcousticGateProfile::AmbientCinematic => CalibratedProfileThresholds {
            profile,
            warn_true_peak_dbtp: Some(-1.0),
            fail_true_peak_dbtp: Some(-0.3),
            min_integrated_lufs: Some(-32.0),
            max_integrated_lufs: Some(-12.0),
            warn_clip_ratio: None,
            fail_clip_ratio: Some(0.0),
            min_rms_dbfs: -84.0,
            max_dc_offset: 0.025,
        },
        AcousticGateProfile::SoloStemPercussion => CalibratedProfileThresholds {
            profile,
            warn_true_peak_dbtp: Some(-0.5),
            fail_true_peak_dbtp: Some(0.5),
            min_integrated_lufs: None,
            max_integrated_lufs: None,
            warn_clip_ratio: Some(0.001),
            fail_clip_ratio: Some(0.005),
            min_rms_dbfs: -80.0,
            max_dc_offset: 0.04,
        },
        AcousticGateProfile::SaturatedSoundDesign => CalibratedProfileThresholds {
            profile,
            warn_true_peak_dbtp: Some(CLEAN_MIX_MAX_TRUE_PEAK_DBTP),
            fail_true_peak_dbtp: Some(SATURATED_MAX_TRUE_PEAK_DBTP),
            min_integrated_lufs: Some(SATURATED_MIN_LUFS),
            max_integrated_lufs: Some(SATURATED_MAX_LUFS),
            warn_clip_ratio: Some(SATURATED_MAX_CLIP_RATIO),
            fail_clip_ratio: Some(SATURATED_MAX_CLIP_RATIO),
            min_rms_dbfs: DEFAULT_MIN_RMS_DBFS,
            max_dc_offset: DEFAULT_MAX_DC_OFFSET,
        },
        AcousticGateProfile::Custom => CalibratedProfileThresholds {
            profile,
            warn_true_peak_dbtp: None,
            fail_true_peak_dbtp: None,
            min_integrated_lufs: None,
            max_integrated_lufs: None,
            warn_clip_ratio: None,
            fail_clip_ratio: None,
            min_rms_dbfs: DEFAULT_MIN_RMS_DBFS,
            max_dc_offset: DEFAULT_MAX_DC_OFFSET,
        },
    }
}

pub fn finding_tier(finding: &GateFinding) -> GateTier {
    match finding.code.as_str() {
        "empty_render"
        | "non_finite_samples"
        | "tier0_extreme_true_peak"
        | "tier0_extreme_dc_offset" => GateTier::Tier0PhysicalSafety,
        "silence_detected" if finding.actual <= TIER0_DEAD_SILENCE_DBFS => {
            GateTier::Tier0PhysicalSafety
        }
        _ => GateTier::Tier1ProfileCalibration,
    }
}

pub fn active_envelope_window_rms_dbfs(report: &DetailedAcousticReport) -> Option<(f64, f64)> {
    let features = report.acoustic_features?;
    let curve = &features.envelope_profile.envelope_rms_curve;
    let mut active_count = 0usize;
    let mut power_sum = 0.0f64;
    for &bin_dbfs in curve {
        if bin_dbfs.is_finite() && bin_dbfs > TIER0_DEAD_SILENCE_DBFS {
            active_count += 1;
            power_sum += 10.0f64.powf(bin_dbfs / 10.0);
        }
    }
    if active_count == 0 {
        return None;
    }
    let duty_cycle = active_count as f64 / curve.len() as f64;
    let mean_power = power_sum / active_count as f64;
    let active_rms_dbfs = 10.0 * mean_power.log10();
    Some((duty_cycle, active_rms_dbfs))
}

pub fn resolve_effective_rms_for_report(
    report: &DetailedAcousticReport,
    sparse_context: Option<SparseRegionContext>,
) -> Option<f64> {
    if let Some(ctx) = sparse_context {
        if !ctx.has_active_events {
            return None;
        }
        let is_sparse = ctx.active_duty_cycle.is_finite()
            && ctx.active_duty_cycle <= SPARSE_ACTIVE_DUTY_CYCLE_THRESHOLD;
        if is_sparse {
            if let Some(window_rms) = ctx.active_window_rms_dbfs
                && window_rms.is_finite()
            {
                return Some(window_rms.max(report.core.rms_dbfs));
            }
            if let Some((_, env_rms)) = active_envelope_window_rms_dbfs(report) {
                return Some(env_rms.max(report.core.rms_dbfs));
            }
        }
        return Some(report.core.rms_dbfs);
    }

    if let Some((duty_cycle, env_rms)) = active_envelope_window_rms_dbfs(report)
        && duty_cycle <= SPARSE_ACTIVE_DUTY_CYCLE_THRESHOLD
    {
        return Some(env_rms.max(report.core.rms_dbfs));
    }

    Some(report.core.rms_dbfs)
}

pub(crate) fn evaluate_tier0_safety(
    report: &DetailedAcousticReport,
    effective_rms_dbfs: Option<f64>,
    enforce_dead_silence: bool,
    findings: &mut Vec<GateFinding>,
) {
    let core = &report.core;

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

    if core.nan_inf_count > 0 {
        findings.push(GateFinding {
            code: "non_finite_samples".to_string(),
            severity: GateFindingSeverity::Fail,
            metric: "nan_inf_count".to_string(),
            actual: core.nan_inf_count as f64,
            limit: 0.0,
            message: format!(
                "detected {} non-finite (NaN/Inf) samples exceeding Tier 0 hard safety limit 0",
                core.nan_inf_count
            ),
        });
    }

    if !report.true_peak_dbtp.is_finite() || report.true_peak_dbtp > TIER0_MAX_TRUE_PEAK_DBTP {
        findings.push(GateFinding {
            code: "tier0_extreme_true_peak".to_string(),
            severity: GateFindingSeverity::Fail,
            metric: "true_peak_dbtp".to_string(),
            actual: report.true_peak_dbtp,
            limit: TIER0_MAX_TRUE_PEAK_DBTP,
            message: format!(
                "true peak {:.2} dBTP exceeds Tier 0 hard physical safety ceiling {:.2} dBTP",
                report.true_peak_dbtp, TIER0_MAX_TRUE_PEAK_DBTP
            ),
        });
    }

    let max_abs_dc = core.dc_offset_l.abs().max(core.dc_offset_r.abs());
    if !max_abs_dc.is_finite() || max_abs_dc > TIER0_MAX_DC_OFFSET {
        findings.push(GateFinding {
            code: "tier0_extreme_dc_offset".to_string(),
            severity: GateFindingSeverity::Fail,
            metric: "dc_offset".to_string(),
            actual: max_abs_dc,
            limit: TIER0_MAX_DC_OFFSET,
            message: format!(
                "DC offset {:.5} exceeds Tier 0 hard physical safety limit {:.5}",
                max_abs_dc, TIER0_MAX_DC_OFFSET
            ),
        });
    }

    if enforce_dead_silence
        && let Some(rms_dbfs) = effective_rms_dbfs
        && rms_dbfs <= TIER0_DEAD_SILENCE_DBFS
    {
        findings.push(GateFinding {
            code: "silence_detected".to_string(),
            severity: GateFindingSeverity::Fail,
            metric: "rms_dbfs".to_string(),
            actual: rms_dbfs,
            limit: TIER0_DEAD_SILENCE_DBFS,
            message: format!(
                "active region RMS {:.2} dBFS is at or below Tier 0 dead-silence floor {:.2} dBFS",
                rms_dbfs, TIER0_DEAD_SILENCE_DBFS
            ),
        });
    }
}

pub fn evaluate_with_baseline(
    policy: &AcousticGatePolicy,
    baseline: &DetailedAcousticReport,
    candidate: &DetailedAcousticReport,
) -> AcousticGateVerdict {
    evaluate_with_baseline_and_context(
        policy,
        baseline,
        candidate,
        None,
        BaselineRelativeTolerance::default(),
    )
}

pub fn evaluate_with_baseline_and_context(
    policy: &AcousticGatePolicy,
    baseline: &DetailedAcousticReport,
    candidate: &DetailedAcousticReport,
    sparse_context: Option<SparseRegionContext>,
    tolerance: BaselineRelativeTolerance,
) -> AcousticGateVerdict {
    let mut verdict = policy.evaluate_with_sparse_context(candidate, sparse_context);
    let baseline_dc = baseline
        .core
        .dc_offset_l
        .abs()
        .max(baseline.core.dc_offset_r.abs());
    let candidate_dc = candidate
        .core
        .dc_offset_l
        .abs()
        .max(candidate.core.dc_offset_r.abs());
    let baseline_rms = resolve_effective_rms_for_report(baseline, sparse_context)
        .unwrap_or(baseline.core.rms_dbfs);

    for finding in &mut verdict.findings {
        if finding.severity != GateFindingSeverity::Fail {
            continue;
        }
        if finding.tier() == GateTier::Tier0PhysicalSafety {
            continue;
        }

        let downgrade = match finding.code.as_str() {
            "true_peak_exceeded" => {
                baseline.true_peak_dbtp > finding.limit
                    && candidate.true_peak_dbtp
                        <= baseline.true_peak_dbtp + tolerance.max_true_peak_regression_dbtp
            }
            "hard_clipping" | "excessive_clipping" => {
                let baseline_already_exceeded = if finding.metric == "clip_sample_count" {
                    (baseline.core.clip_sample_count as f64) > finding.limit
                } else {
                    baseline.clip_ratio > finding.limit
                };
                baseline_already_exceeded
                    && candidate.clip_ratio
                        <= baseline.clip_ratio + tolerance.max_clip_ratio_regression
            }
            "dc_offset_exceeded" => {
                baseline_dc > finding.limit
                    && candidate_dc <= baseline_dc + tolerance.max_dc_offset_regression
            }
            "loudness_too_hot" => {
                baseline.integrated_lufs > finding.limit
                    && candidate.integrated_lufs
                        <= baseline.integrated_lufs + tolerance.max_lufs_regression
            }
            "loudness_below_target" => {
                baseline.integrated_lufs < finding.limit
                    && candidate.integrated_lufs
                        >= baseline.integrated_lufs - tolerance.max_lufs_regression
            }
            "silence_detected" => {
                baseline_rms < finding.limit
                    && finding.actual >= baseline_rms - tolerance.max_rms_regression_dbfs
            }
            _ => false,
        };

        if downgrade {
            let original_code = finding.code.clone();
            finding.code = CODE_PREEXISTING_BASELINE_EXCEEDANCE.to_string();
            finding.severity = GateFindingSeverity::Warning;
            finding.message = format!(
                "preexisting baseline exceedance for {original_code} ({}): candidate {:.5} did not worsen beyond tolerance",
                finding.metric, finding.actual
            );
        }
    }

    verdict.status = derive_verdict_status(&verdict.findings);
    verdict
}

pub(crate) fn derive_verdict_status(findings: &[GateFinding]) -> GateVerdictStatus {
    if findings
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
    }
}
