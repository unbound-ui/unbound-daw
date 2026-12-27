use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const SILENCE_DBFS: f64 = -144.0;
pub const DEFAULT_MIN_RMS_DBFS: f64 = -60.0;
pub const DEFAULT_MAX_DC_OFFSET: f64 = 0.02;

pub const CLEAN_MIX_MAX_TRUE_PEAK_DBTP: f64 = -1.0;
pub const CLEAN_MIX_MIN_LUFS: f64 = -24.0;
pub const CLEAN_MIX_MAX_LUFS: f64 = -6.0;

pub const SATURATED_MAX_TRUE_PEAK_DBTP: f64 = -0.1;
pub const SATURATED_MAX_CLIP_RATIO: f64 = 0.005;
pub const SATURATED_MIN_LUFS: f64 = -24.0;
pub const SATURATED_MAX_LUFS: f64 = -3.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BandEnergies {
    pub low_dbfs: f64,
    pub mid_dbfs: f64,
    pub high_dbfs: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpectralBandProfile {
    pub sub_bass_dbfs: f64,
    pub bass_dbfs: f64,
    pub low_mid_dbfs: f64,
    pub high_mid_dbfs: f64,
    pub presence_dbfs: f64,
    pub brilliance_dbfs: f64,
}

impl SpectralBandProfile {
    pub const fn silence() -> Self {
        Self {
            sub_bass_dbfs: SILENCE_DBFS,
            bass_dbfs: SILENCE_DBFS,
            low_mid_dbfs: SILENCE_DBFS,
            high_mid_dbfs: SILENCE_DBFS,
            presence_dbfs: SILENCE_DBFS,
            brilliance_dbfs: SILENCE_DBFS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnvelopeProfile {
    pub attack_time_ms: f64,
    pub decay_time_ms: f64,
    pub crest_factor_db: f64,
    pub envelope_rms_curve: [f64; 16],
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PitchEstimate {
    pub fundamental_hz: Option<f64>,
    pub confidence: f64,
    pub voiced_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExtendedAcousticFeatures {
    pub spectral_centroid_hz: f64,
    pub spectral_rolloff_85_hz: f64,
    pub spectral_rolloff_95_hz: f64,
    pub spectral_flatness: f64,
    pub envelope_profile: EnvelopeProfile,
    pub pitch_estimate: PitchEstimate,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AcousticReport {
    pub frame_count: usize,
    pub peak_abs: f64,
    pub peak_dbfs: f64,
    pub rms_abs: f64,
    pub rms_dbfs: f64,
    pub dc_offset_l: f64,
    pub dc_offset_r: f64,
    pub clip_sample_count: u64,
    pub nan_inf_count: u64,
    pub band_energies: BandEnergies,
    pub approx_lufs: f64,
    pub max_step_delta: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DetailedAcousticReport {
    pub core: AcousticReport,
    pub sample_rate_hz: u32,
    pub integrated_lufs: f64,
    pub lufs_gated: bool,
    pub true_peak_abs: f64,
    pub true_peak_dbtp: f64,
    pub clip_ratio: f64,
    pub spectral_bands: SpectralBandProfile,
    #[serde(default)]
    pub acoustic_features: Option<ExtendedAcousticFeatures>,
}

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

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AcousticPolicyError {
    #[error("invalid acoustic gate policy field '{field}': {message}")]
    InvalidField {
        field: &'static str,
        message: String,
    },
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

impl AcousticGateVerdict {
    pub const fn passed(&self) -> bool {
        !matches!(self.status, GateVerdictStatus::Fail)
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
    baseline: &DetailedAcousticReport,
    candidate: &DetailedAcousticReport,
) -> AcousticDelta {
    let delta_clip =
        (candidate.core.clip_sample_count as i128) - (baseline.core.clip_sample_count as i128);
    let delta_clip_i64 = delta_clip.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
    AcousticDelta {
        delta_integrated_lufs: candidate.integrated_lufs - baseline.integrated_lufs,
        delta_true_peak_dbtp: candidate.true_peak_dbtp - baseline.true_peak_dbtp,
        delta_rms_dbfs: candidate.core.rms_dbfs - baseline.core.rms_dbfs,
        delta_clip_sample_count: delta_clip_i64,
        delta_band_energies: BandEnergyDeltas {
            low_dbfs: candidate.core.band_energies.low_dbfs - baseline.core.band_energies.low_dbfs,
            mid_dbfs: candidate.core.band_energies.mid_dbfs - baseline.core.band_energies.mid_dbfs,
            high_dbfs: candidate.core.band_energies.high_dbfs
                - baseline.core.band_energies.high_dbfs,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExportAcousticSummary {
    pub sample_rate_hz: u32,
    pub frame_count: usize,
    pub integrated_lufs: f64,
    pub lufs_gated: bool,
    pub true_peak_dbtp: f64,
    pub sample_peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub clip_sample_count: u64,
    pub nan_inf_count: u64,
    pub gate_status: GateVerdictStatus,
}

impl ExportAcousticSummary {
    pub fn from_detailed_report(
        report: &DetailedAcousticReport,
        verdict: &AcousticGateVerdict,
    ) -> Self {
        Self {
            sample_rate_hz: report.sample_rate_hz,
            frame_count: report.core.frame_count,
            integrated_lufs: report.integrated_lufs,
            lufs_gated: report.lufs_gated,
            true_peak_dbtp: report.true_peak_dbtp,
            sample_peak_dbfs: report.core.peak_dbfs,
            rms_dbfs: report.core.rms_dbfs,
            clip_sample_count: report.core.clip_sample_count,
            nan_inf_count: report.core.nan_inf_count,
            gate_status: verdict.status,
        }
    }

    pub fn from_detailed_report_with_policy(
        report: &DetailedAcousticReport,
        policy: &AcousticGatePolicy,
    ) -> Self {
        let verdict = policy.evaluate(report);
        Self::from_detailed_report(report, &verdict)
    }

    pub fn format_compact_loudness(&self) -> String {
        if !self.lufs_gated || self.integrated_lufs <= SILENCE_DBFS + 0.5 {
            format!("-∞ LUFS · {:.1} dBTP", self.true_peak_dbtp)
        } else {
            format!(
                "{:.1} LUFS · {:.1} dBTP",
                self.integrated_lufs, self.true_peak_dbtp
            )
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
