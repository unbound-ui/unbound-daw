use serde::{Deserialize, Serialize};
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::telemetry::{AcousticReport, BandEnergies};

use crate::error::McpError;

pub const DEFAULT_MAX_RENDER_DURATION_SECS: f64 = 60.0;
pub const DEFAULT_MIN_RMS_DBFS: f64 = -60.0;
pub const DEFAULT_MAX_DC_OFFSET: f64 = 0.02;

pub const CLEAN_MIX_MAX_TRUE_PEAK_DBTP: f64 = -1.0;
pub const CLEAN_MIX_MIN_LUFS: f64 = -24.0;
pub const CLEAN_MIX_MAX_LUFS: f64 = -6.0;

pub const SATURATED_MAX_TRUE_PEAK_DBTP: f64 = -0.1;
pub const SATURATED_MAX_CLIP_RATIO: f64 = 0.005;
pub const SATURATED_MIN_LUFS: f64 = -24.0;
pub const SATURATED_MAX_LUFS: f64 = -3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcousticGateProfile {
    #[default]
    CleanMix,
    SaturatedSoundDesign,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BandAssertion {
    #[serde(default)]
    pub min_dbfs: Option<f64>,
    #[serde(default)]
    pub max_dbfs: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BandAssertions {
    #[serde(default)]
    pub low: Option<BandAssertion>,
    #[serde(default)]
    pub mid: Option<BandAssertion>,
    #[serde(default)]
    pub high: Option<BandAssertion>,
}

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

    pub fn validate(&self) -> Result<(), McpError> {
        check_opt_finite("min_rms_dbfs", self.min_rms_dbfs)?;
        check_opt_non_negative("max_dc_offset", self.max_dc_offset)?;
        check_opt_finite("max_true_peak_dbtp", self.max_true_peak_dbtp)?;
        check_opt_finite("min_integrated_lufs", self.min_integrated_lufs)?;
        check_opt_finite("max_integrated_lufs", self.max_integrated_lufs)?;
        if let (Some(min_lufs), Some(max_lufs)) =
            (self.min_integrated_lufs, self.max_integrated_lufs)
            && min_lufs > max_lufs
        {
            return Err(McpError::invalid_field(
                "min_integrated_lufs",
                "min_integrated_lufs must be less than or equal to max_integrated_lufs",
            ));
        }
        if let Some(ratio) = self.max_clip_ratio
            && (!ratio.is_finite() || !(0.0..=1.0).contains(&ratio))
        {
            return Err(McpError::invalid_field(
                "max_clip_ratio",
                "max_clip_ratio must be finite and within [0.0, 1.0]",
            ));
        }
        if let Some(bands) = self.band_assertions {
            validate_band_assertion("band_assertions.low", bands.low)?;
            validate_band_assertion("band_assertions.mid", bands.mid)?;
            validate_band_assertion("band_assertions.high", bands.high)?;
        }
        Ok(())
    }
}

fn check_opt_finite(field: &str, value: Option<f64>) -> Result<(), McpError> {
    if let Some(v) = value
        && !v.is_finite()
    {
        return Err(McpError::invalid_field(
            field,
            format!("{field} must be a finite number"),
        ));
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

fn validate_band_assertion(field: &str, assertion: Option<BandAssertion>) -> Result<(), McpError> {
    if let Some(a) = assertion {
        check_opt_finite(field, a.min_dbfs)?;
        check_opt_finite(field, a.max_dbfs)?;
        if let (Some(min_v), Some(max_v)) = (a.min_dbfs, a.max_dbfs)
            && min_v > max_v
        {
            return Err(McpError::invalid_field(
                field,
                format!("{field}.min_dbfs must be <= max_dbfs"),
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateVerdictStatus {
    Pass,
    Warning,
    Fail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateFindingSeverity {
    Warning,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GateFinding {
    pub code: String,
    pub severity: GateFindingSeverity,
    pub metric: String,
    pub actual: f64,
    pub limit: f64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticGateVerdict {
    pub status: GateVerdictStatus,
    pub profile: AcousticGateProfile,
    pub findings: Vec<GateFinding>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExtendedAcousticReport {
    pub frame_count: usize,
    pub sample_rate_hz: u32,
    pub integrated_lufs: f64,
    pub approx_lufs: f64,
    pub true_peak_dbtp: f64,
    pub peak_dbfs: f64,
    pub peak_abs: f64,
    pub rms_abs: f64,
    pub rms_dbfs: f64,
    pub dc_offset_l: f64,
    pub dc_offset_r: f64,
    pub clip_sample_count: u64,
    pub clip_ratio: f64,
    pub nan_inf_count: u64,
    pub band_energies: BandEnergies,
    pub max_step_delta: f64,
}

impl ExtendedAcousticReport {
    pub fn from_core_report(report: AcousticReport, sample_rate: SampleRate) -> Self {
        let total_samples = report.frame_count.saturating_mul(2);
        let clip_ratio = if total_samples == 0 {
            0.0
        } else {
            (report.clip_sample_count as f64) / (total_samples as f64)
        };
        Self {
            frame_count: report.frame_count,
            sample_rate_hz: sample_rate.get(),
            integrated_lufs: report.approx_lufs,
            approx_lufs: report.approx_lufs,
            true_peak_dbtp: report.peak_dbfs,
            peak_dbfs: report.peak_dbfs,
            peak_abs: report.peak_abs,
            rms_abs: report.rms_abs,
            rms_dbfs: report.rms_dbfs,
            dc_offset_l: report.dc_offset_l,
            dc_offset_r: report.dc_offset_r,
            clip_sample_count: report.clip_sample_count,
            clip_ratio,
            nan_inf_count: report.nan_inf_count,
            band_energies: report.band_energies,
            max_step_delta: report.max_step_delta,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BandEnergyDeltas {
    pub low_dbfs: f64,
    pub mid_dbfs: f64,
    pub high_dbfs: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AcousticDelta {
    pub delta_integrated_lufs: f64,
    pub delta_true_peak_dbtp: f64,
    pub delta_rms_dbfs: f64,
    pub delta_clip_sample_count: i64,
    pub delta_band_energies: BandEnergyDeltas,
}

pub fn compute_acoustic_delta(
    baseline: &ExtendedAcousticReport,
    candidate: &ExtendedAcousticReport,
) -> AcousticDelta {
    let delta_clip = (candidate.clip_sample_count as i128) - (baseline.clip_sample_count as i128);
    let delta_clip_i64 = delta_clip.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
    AcousticDelta {
        delta_integrated_lufs: candidate.integrated_lufs - baseline.integrated_lufs,
        delta_true_peak_dbtp: candidate.true_peak_dbtp - baseline.true_peak_dbtp,
        delta_rms_dbfs: candidate.rms_dbfs - baseline.rms_dbfs,
        delta_clip_sample_count: delta_clip_i64,
        delta_band_energies: BandEnergyDeltas {
            low_dbfs: candidate.band_energies.low_dbfs - baseline.band_energies.low_dbfs,
            mid_dbfs: candidate.band_energies.mid_dbfs - baseline.band_energies.mid_dbfs,
            high_dbfs: candidate.band_energies.high_dbfs - baseline.band_energies.high_dbfs,
        },
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TelemetryRenderOutcome {
    pub target: String,
    pub sample_rate_hz: u32,
    pub seed: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub report: ExtendedAcousticReport,
    pub verdict: AcousticGateVerdict,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewAcousticComparison {
    pub sample_rate_hz: u32,
    pub seed: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub baseline_a: ExtendedAcousticReport,
    pub baseline_verdict: AcousticGateVerdict,
    pub candidate_b: ExtendedAcousticReport,
    pub candidate_verdict: AcousticGateVerdict,
    pub delta: AcousticDelta,
}

pub fn evaluate_acoustic_gate(
    report: &ExtendedAcousticReport,
    policy: &AcousticGatePolicy,
) -> AcousticGateVerdict {
    let mut findings = Vec::new();
    let min_rms_dbfs = policy.min_rms_dbfs.unwrap_or(DEFAULT_MIN_RMS_DBFS);
    let max_dc_offset = policy.max_dc_offset.unwrap_or(DEFAULT_MAX_DC_OFFSET);

    if report.frame_count == 0 {
        findings.push(GateFinding {
            code: "empty_render".to_string(),
            severity: GateFindingSeverity::Fail,
            metric: "frame_count".to_string(),
            actual: 0.0,
            limit: 1.0,
            message: "rendered audio buffer has zero frames".to_string(),
        });
    }

    if report.nan_inf_count > 0 {
        findings.push(GateFinding {
            code: "non_finite_samples".to_string(),
            severity: GateFindingSeverity::Fail,
            metric: "nan_inf_count".to_string(),
            actual: report.nan_inf_count as f64,
            limit: 0.0,
            message: format!(
                "detected {} non-finite (NaN/Inf) samples",
                report.nan_inf_count
            ),
        });
    }

    if report.rms_dbfs < min_rms_dbfs {
        findings.push(GateFinding {
            code: "silence_detected".to_string(),
            severity: GateFindingSeverity::Fail,
            metric: "rms_dbfs".to_string(),
            actual: report.rms_dbfs,
            limit: min_rms_dbfs,
            message: format!(
                "RMS {:.2} dBFS is below non-silence floor {:.2} dBFS",
                report.rms_dbfs, min_rms_dbfs
            ),
        });
    }

    let max_abs_dc = report.dc_offset_l.abs().max(report.dc_offset_r.abs());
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

    match policy.profile {
        AcousticGateProfile::CleanMix => {
            let max_peak = policy
                .max_true_peak_dbtp
                .unwrap_or(CLEAN_MIX_MAX_TRUE_PEAK_DBTP);
            let max_clips = policy.max_clip_sample_count.unwrap_or(0);
            let min_lufs = policy.min_integrated_lufs.unwrap_or(CLEAN_MIX_MIN_LUFS);
            let max_lufs = policy.max_integrated_lufs.unwrap_or(CLEAN_MIX_MAX_LUFS);

            if report.clip_sample_count > max_clips {
                findings.push(GateFinding {
                    code: "hard_clipping".to_string(),
                    severity: GateFindingSeverity::Fail,
                    metric: "clip_sample_count".to_string(),
                    actual: report.clip_sample_count as f64,
                    limit: max_clips as f64,
                    message: format!(
                        "clip sample count {} exceeds clean_mix limit {}",
                        report.clip_sample_count, max_clips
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
            let max_peak = policy
                .max_true_peak_dbtp
                .unwrap_or(SATURATED_MAX_TRUE_PEAK_DBTP);
            let max_clip_ratio = policy.max_clip_ratio.unwrap_or(SATURATED_MAX_CLIP_RATIO);
            let min_lufs = policy.min_integrated_lufs.unwrap_or(SATURATED_MIN_LUFS);
            let max_lufs = policy.max_integrated_lufs.unwrap_or(SATURATED_MAX_LUFS);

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
            } else if report.clip_sample_count > 0 {
                findings.push(GateFinding {
                    code: "controlled_saturation_clipping".to_string(),
                    severity: GateFindingSeverity::Warning,
                    metric: "clip_sample_count".to_string(),
                    actual: report.clip_sample_count as f64,
                    limit: 0.0,
                    message: format!(
                        "detected {} clipped samples within saturated_sound_design tolerance",
                        report.clip_sample_count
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
            if let Some(max_clips) = policy.max_clip_sample_count
                && report.clip_sample_count > max_clips
            {
                findings.push(GateFinding {
                    code: "hard_clipping".to_string(),
                    severity: GateFindingSeverity::Fail,
                    metric: "clip_sample_count".to_string(),
                    actual: report.clip_sample_count as f64,
                    limit: max_clips as f64,
                    message: format!(
                        "clip sample count {} exceeds custom limit {}",
                        report.clip_sample_count, max_clips
                    ),
                });
            }
            if let Some(max_ratio) = policy.max_clip_ratio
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
            if let Some(max_peak) = policy.max_true_peak_dbtp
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
            if let Some(min_lufs) = policy.min_integrated_lufs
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
            if let Some(max_lufs) = policy.max_integrated_lufs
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

    if let Some(bands) = policy.band_assertions {
        eval_band_assertion(
            "band_energies.low_dbfs",
            report.band_energies.low_dbfs,
            bands.low,
            &mut findings,
        );
        eval_band_assertion(
            "band_energies.mid_dbfs",
            report.band_energies.mid_dbfs,
            bands.mid,
            &mut findings,
        );
        eval_band_assertion(
            "band_energies.high_dbfs",
            report.band_energies.high_dbfs,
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
        profile: policy.profile,
        findings,
    }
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
