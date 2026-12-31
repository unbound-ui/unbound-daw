use serde::{Deserialize, Serialize};

use crate::id::{PatchNodeId, TrackId};

use super::patch::{
    MixFixSuggestion, MixParameterKind, MixParameterTarget, MixPatchOp, ReversibleMixPatch,
};
use super::reference::{
    ReferenceCurveComparison, ReferenceTargetCurve, compare_to_reference_curve,
    reference_curve_for_profile,
};
use super::types::{
    CommercialGenreProfile, MIX_DOCTOR_REPORT_SCHEMA_V1, MaskingCollisionInput,
    MixDiagnosticCategory, MixDoctorError, MixDoctorMetricsInput, MixDoctorSummary,
    MixIssueFinding, MixSeverity,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MixDoctorReport {
    pub schema_version: u32,
    pub genre_profile: CommercialGenreProfile,
    pub health_score: f64,
    pub reference_comparison: ReferenceCurveComparison,
    pub findings: Vec<MixIssueFinding>,
    pub suggestions: Vec<MixFixSuggestion>,
    pub summary: MixDoctorSummary,
}

pub fn diagnose_mix(
    input: &MixDoctorMetricsInput,
    profile: CommercialGenreProfile,
) -> Result<MixDoctorReport, MixDoctorError> {
    input.validate()?;
    let curve = reference_curve_for_profile(profile);
    let reference_comparison = compare_to_reference_curve(input, profile);

    let mut findings = Vec::new();
    let mut suggestions = Vec::new();

    diagnose_low_freq_phase(input, &curve, &mut findings, &mut suggestions)?;
    diagnose_dynamics_and_loudness(input, &curve, &mut findings, &mut suggestions)?;
    diagnose_harshness(input, &curve, &mut findings, &mut suggestions)?;
    diagnose_frequency_masking(input, &mut findings, &mut suggestions)?;
    diagnose_spectral_balance(
        input,
        &curve,
        &reference_comparison,
        &mut findings,
        &mut suggestions,
    )?;

    findings.sort_by(|lhs, rhs| {
        rhs.severity
            .cmp(&lhs.severity)
            .then_with(|| rhs.score.total_cmp(&lhs.score))
            .then_with(|| lhs.finding_id.cmp(&rhs.finding_id))
    });

    suggestions.sort_by(|lhs, rhs| {
        rhs.severity
            .cmp(&lhs.severity)
            .then_with(|| rhs.priority_score.total_cmp(&lhs.priority_score))
            .then_with(|| lhs.suggestion_id.cmp(&rhs.suggestion_id))
    });

    let mut critical_count = 0;
    let mut warning_count = 0;
    let mut info_count = 0;
    for finding in &findings {
        match finding.severity {
            MixSeverity::Critical => critical_count += 1,
            MixSeverity::Warning => warning_count += 1,
            MixSeverity::Info => info_count += 1,
        }
    }

    let issue_penalty =
        (critical_count as f64) * 20.0 + (warning_count as f64) * 8.0 + (info_count as f64) * 2.5;
    let health_score = (0.55 * reference_comparison.compliance_score
        + 0.45 * (100.0 - issue_penalty))
        .clamp(0.0, 100.0);

    let summary = MixDoctorSummary {
        integrated_lufs: input.integrated_lufs,
        true_peak_dbtp: input.true_peak_dbtp,
        crest_factor_db: input.crest_factor_db,
        low_freq_correlation: input.low_freq_correlation,
        harshness_ratio_db: input.harshness_ratio_db,
        masking_collision_count: input.masking_collisions.len(),
        critical_count,
        warning_count,
        info_count,
    };

    Ok(MixDoctorReport {
        schema_version: MIX_DOCTOR_REPORT_SCHEMA_V1,
        genre_profile: profile,
        health_score,
        reference_comparison,
        findings,
        suggestions,
        summary,
    })
}

fn make_node_or_master_ops(
    track_id: Option<TrackId>,
    node_id: Option<PatchNodeId>,
    param_key: &str,
    previous_value: f64,
    target_value: f64,
) -> (MixPatchOp, MixPatchOp) {
    match (track_id, node_id) {
        (Some(tid), Some(nid)) => (
            MixPatchOp::SetNodeFloatParam {
                track_id: tid,
                node_id: nid,
                param_key: param_key.to_owned(),
                value: target_value,
            },
            MixPatchOp::SetNodeFloatParam {
                track_id: tid,
                node_id: nid,
                param_key: param_key.to_owned(),
                value: previous_value,
            },
        ),
        _ => (
            MixPatchOp::SetMasterParam {
                param_key: param_key.to_owned(),
                value: target_value,
            },
            MixPatchOp::SetMasterParam {
                param_key: param_key.to_owned(),
                value: previous_value,
            },
        ),
    }
}

fn diagnose_low_freq_phase(
    input: &MixDoctorMetricsInput,
    curve: &ReferenceTargetCurve,
    findings: &mut Vec<MixIssueFinding>,
    suggestions: &mut Vec<MixFixSuggestion>,
) -> Result<(), MixDoctorError> {
    if input.low_freq_correlation >= curve.min_low_freq_correlation {
        return Ok(());
    }

    let is_cancellation = input.low_freq_correlation < 0.0;
    let severity = if is_cancellation {
        MixSeverity::Critical
    } else {
        MixSeverity::Warning
    };
    let score = if is_cancellation {
        (0.8 + (-input.low_freq_correlation) * 0.2).clamp(0.0, 1.0)
    } else {
        ((curve.min_low_freq_correlation - input.low_freq_correlation)
            / curve.min_low_freq_correlation.max(0.1))
        .clamp(0.2, 0.79)
    };

    let affected_tracks = input.master_track_id.into_iter().collect::<Vec<_>>();
    findings.push(MixIssueFinding {
        finding_id: "phase.low_freq_correlation".to_owned(),
        category: MixDiagnosticCategory::LowFreqPhaseCancellation,
        severity,
        score,
        affected_tracks: affected_tracks.clone(),
        center_hz: Some(120.0),
        measured_value: input.low_freq_correlation,
        target_min: curve.min_low_freq_correlation,
        target_max: 1.0,
        unit: "correlation".to_owned(),
        title: if is_cancellation {
            "低频严重相位抵消".to_owned()
        } else {
            "低频立体声相关性偏低".to_owned()
        },
        detail: format!(
            "120 Hz 以下立体声相关系数为 {:.2}，单声道塌陷损失 {:.1} dB，低于目标下限 {:.2}",
            input.low_freq_correlation, input.low_freq_mono_loss_db, curve.min_low_freq_correlation
        ),
    });

    let current_width = if is_cancellation { 1.0 } else { 0.65 };
    let target_width = 0.0;
    let (fwd, rev) = make_node_or_master_ops(
        input.master_track_id,
        input.master_imager_node_id,
        "low_band_width",
        current_width,
        target_width,
    );
    let patch = ReversibleMixPatch::new("patch.phase.low_mono", vec![fwd], vec![rev])?;

    suggestions.push(MixFixSuggestion {
        suggestion_id: "fix.phase.low_mono".to_owned(),
        category: MixDiagnosticCategory::LowFreqPhaseCancellation,
        severity,
        priority_score: if is_cancellation { 98.0 } else { 72.0 },
        affected_tracks,
        title: "将 120 Hz 以下低频收拢为单声道".to_owned(),
        rationale: "消除低频反相抵消，确保俱乐部系统与单声道设备上的低音冲击力不塌陷".to_owned(),
        parameter_targets: vec![MixParameterTarget {
            track_id: input.master_track_id,
            node_id: input.master_imager_node_id,
            parameter_kind: MixParameterKind::StereoWidthLow,
            param_key: "low_band_width".to_owned(),
            current_value: current_width,
            target_value: target_width,
            unit: "ratio".to_owned(),
        }],
        patch,
        expected_improvement: "120 Hz 以下相关性提升至 >= 0.95，单声道低频能量损失降至 < 0.5 dB"
            .to_owned(),
    });
    Ok(())
}

fn diagnose_dynamics_and_loudness(
    input: &MixDoctorMetricsInput,
    curve: &ReferenceTargetCurve,
    findings: &mut Vec<MixIssueFinding>,
    suggestions: &mut Vec<MixFixSuggestion>,
) -> Result<(), MixDoctorError> {
    let affected_tracks = input.master_track_id.into_iter().collect::<Vec<_>>();

    if input.true_peak_dbtp > curve.max_true_peak_dbtp {
        let excess = input.true_peak_dbtp - curve.max_true_peak_dbtp;
        let score = (0.75 + excess * 0.15).clamp(0.0, 1.0);
        findings.push(MixIssueFinding {
            finding_id: "dynamics.true_peak_overload".to_owned(),
            category: MixDiagnosticCategory::DynamicsHeadroom,
            severity: MixSeverity::Critical,
            score,
            affected_tracks: affected_tracks.clone(),
            center_hz: None,
            measured_value: input.true_peak_dbtp,
            target_min: -6.0,
            target_max: curve.max_true_peak_dbtp,
            unit: "dBTP".to_owned(),
            title: "真峰值超出发行安全上限".to_owned(),
            detail: format!(
                "当前真峰值为 {:.2} dBTP，超出目标上限 {:.2} dBTP 达 {:.2} dB",
                input.true_peak_dbtp, curve.max_true_peak_dbtp, excess
            ),
        });
        let (fwd, rev) = make_node_or_master_ops(
            input.master_track_id,
            input.master_limiter_node_id,
            "ceiling_dbtp",
            input.true_peak_dbtp.min(0.0),
            curve.max_true_peak_dbtp,
        );
        let patch =
            ReversibleMixPatch::new("patch.dynamics.limiter_ceiling", vec![fwd], vec![rev])?;
        suggestions.push(MixFixSuggestion {
            suggestion_id: "fix.dynamics.limiter_ceiling".to_owned(),
            category: MixDiagnosticCategory::DynamicsHeadroom,
            severity: MixSeverity::Critical,
            priority_score: 96.0,
            affected_tracks: affected_tracks.clone(),
            title: format!(
                "将母带限制器上限收紧至 {:.1} dBTP",
                curve.max_true_peak_dbtp
            ),
            rationale: "防止有损编码转码与数模转换时产生采样间削波失真".to_owned(),
            parameter_targets: vec![MixParameterTarget {
                track_id: input.master_track_id,
                node_id: input.master_limiter_node_id,
                parameter_kind: MixParameterKind::LimiterCeilingDbtp,
                param_key: "ceiling_dbtp".to_owned(),
                current_value: input.true_peak_dbtp.min(0.0),
                target_value: curve.max_true_peak_dbtp,
                unit: "dBTP".to_owned(),
            }],
            patch,
            expected_improvement: format!(
                "真峰值稳定控制在 <= {:.1} dBTP",
                curve.max_true_peak_dbtp
            ),
        });
    }

    let lufs_delta = input.integrated_lufs - curve.target_integrated_lufs;
    if lufs_delta.abs() > curve.lufs_tolerance_db {
        let severity = if lufs_delta.abs() > curve.lufs_tolerance_db * 2.5 {
            MixSeverity::Warning
        } else {
            MixSeverity::Info
        };
        let score = (lufs_delta.abs() / 10.0).clamp(0.2, 0.9);
        let gain_adjust = (-lufs_delta).clamp(-6.0, 6.0);
        findings.push(MixIssueFinding {
            finding_id: "loudness.integrated_deviation".to_owned(),
            category: MixDiagnosticCategory::LoudnessDeviation,
            severity,
            score,
            affected_tracks: affected_tracks.clone(),
            center_hz: None,
            measured_value: input.integrated_lufs,
            target_min: curve.target_integrated_lufs - curve.lufs_tolerance_db,
            target_max: curve.target_integrated_lufs + curve.lufs_tolerance_db,
            unit: "LUFS".to_owned(),
            title: if lufs_delta > 0.0 {
                "整体响度偏高".to_owned()
            } else {
                "整体响度偏低".to_owned()
            },
            detail: format!(
                "综合响度 {:.1} LUFS，偏离目标 {:.1} LUFS（差值 {:+.1} dB）",
                input.integrated_lufs, curve.target_integrated_lufs, lufs_delta
            ),
        });
        let (fwd, rev) = make_node_or_master_ops(
            input.master_track_id,
            input.master_limiter_node_id,
            "input_gain_db",
            0.0,
            gain_adjust,
        );
        let patch = ReversibleMixPatch::new("patch.loudness.master_gain", vec![fwd], vec![rev])?;
        suggestions.push(MixFixSuggestion {
            suggestion_id: "fix.loudness.master_gain".to_owned(),
            category: MixDiagnosticCategory::LoudnessDeviation,
            severity,
            priority_score: 65.0 + score * 15.0,
            affected_tracks: affected_tracks.clone(),
            title: format!("调整母带增益 {:+.1} dB 对齐目标响度", gain_adjust),
            rationale: "避免平台响度归一化过度压低或拉升导致听感失衡".to_owned(),
            parameter_targets: vec![MixParameterTarget {
                track_id: input.master_track_id,
                node_id: input.master_limiter_node_id,
                parameter_kind: MixParameterKind::TrackGainDb,
                param_key: "input_gain_db".to_owned(),
                current_value: 0.0,
                target_value: gain_adjust,
                unit: "dB".to_owned(),
            }],
            patch,
            expected_improvement: format!(
                "综合响度收敛至 {:.1} ± {:.1} LUFS 区间",
                curve.target_integrated_lufs, curve.lufs_tolerance_db
            ),
        });
    }

    if input.crest_factor_db < curve.min_crest_factor_db {
        let deficit = curve.min_crest_factor_db - input.crest_factor_db;
        let severity = if deficit > 2.5 {
            MixSeverity::Warning
        } else {
            MixSeverity::Info
        };
        let score = (deficit / 6.0).clamp(0.25, 0.9);
        findings.push(MixIssueFinding {
            finding_id: "dynamics.over_compressed".to_owned(),
            category: MixDiagnosticCategory::DynamicsHeadroom,
            severity,
            score,
            affected_tracks: affected_tracks.clone(),
            center_hz: None,
            measured_value: input.crest_factor_db,
            target_min: curve.min_crest_factor_db,
            target_max: curve.max_crest_factor_db,
            unit: "dB".to_owned(),
            title: "动态波峰因数偏低（疑似过度压缩）".to_owned(),
            detail: format!(
                "波峰因数为 {:.1} dB，低于建议下限 {:.1} dB，瞬态呼吸感不足",
                input.crest_factor_db, curve.min_crest_factor_db
            ),
        });
        let (fwd, rev) = make_node_or_master_ops(
            input.master_track_id,
            input.master_limiter_node_id,
            "comp_ratio",
            4.0,
            2.0,
        );
        let patch = ReversibleMixPatch::new("patch.dynamics.relax_comp", vec![fwd], vec![rev])?;
        suggestions.push(MixFixSuggestion {
            suggestion_id: "fix.dynamics.relax_comp".to_owned(),
            category: MixDiagnosticCategory::DynamicsHeadroom,
            severity,
            priority_score: 60.0 + score * 18.0,
            affected_tracks,
            title: "放松总线压缩比至 2.0:1 恢复瞬态余量".to_owned(),
            rationale: "减轻过度挤压带来的听觉疲劳，保留鼓组与乐器瞬态弹性".to_owned(),
            parameter_targets: vec![MixParameterTarget {
                track_id: input.master_track_id,
                node_id: input.master_limiter_node_id,
                parameter_kind: MixParameterKind::CompressorRatio,
                param_key: "comp_ratio".to_owned(),
                current_value: 4.0,
                target_value: 2.0,
                unit: "ratio".to_owned(),
            }],
            patch,
            expected_improvement: format!(
                "波峰因数回升至 {:.1}–{:.1} dB 合理动态区间",
                curve.min_crest_factor_db, curve.max_crest_factor_db
            ),
        });
    } else if input.crest_factor_db > curve.max_crest_factor_db {
        let excess = input.crest_factor_db - curve.max_crest_factor_db;
        let severity = if excess > 4.0 {
            MixSeverity::Warning
        } else {
            MixSeverity::Info
        };
        let score = (excess / 8.0).clamp(0.2, 0.85);
        findings.push(MixIssueFinding {
            finding_id: "dynamics.excessive_crest".to_owned(),
            category: MixDiagnosticCategory::DynamicsHeadroom,
            severity,
            score,
            affected_tracks: affected_tracks.clone(),
            center_hz: None,
            measured_value: input.crest_factor_db,
            target_min: curve.min_crest_factor_db,
            target_max: curve.max_crest_factor_db,
            unit: "dB".to_owned(),
            title: "动态起伏过大（波峰因数偏高）".to_owned(),
            detail: format!(
                "波峰因数为 {:.1} dB，高于建议上限 {:.1} dB，建议温和控制瞬态峰值",
                input.crest_factor_db, curve.max_crest_factor_db
            ),
        });
        let (fwd, rev) = make_node_or_master_ops(
            input.master_track_id,
            input.master_limiter_node_id,
            "comp_threshold_db",
            -6.0,
            -12.0,
        );
        let patch = ReversibleMixPatch::new("patch.dynamics.tame_peaks", vec![fwd], vec![rev])?;
        suggestions.push(MixFixSuggestion {
            suggestion_id: "fix.dynamics.tame_peaks".to_owned(),
            category: MixDiagnosticCategory::DynamicsHeadroom,
            severity,
            priority_score: 55.0 + score * 16.0,
            affected_tracks,
            title: "施加温和总线压缩（阈值 -12 dB）收拢瞬态峰值".to_owned(),
            rationale: "平稳动态起伏并提升有效响度密度，避免小音量段落被环境噪声淹没".to_owned(),
            parameter_targets: vec![MixParameterTarget {
                track_id: input.master_track_id,
                node_id: input.master_limiter_node_id,
                parameter_kind: MixParameterKind::CompressorThresholdDb,
                param_key: "comp_threshold_db".to_owned(),
                current_value: -6.0,
                target_value: -12.0,
                unit: "dB".to_owned(),
            }],
            patch,
            expected_improvement: "降低过高的峰均比，提升整体听感紧实度".to_owned(),
        });
    }

    Ok(())
}

fn diagnose_harshness(
    input: &MixDoctorMetricsInput,
    curve: &ReferenceTargetCurve,
    findings: &mut Vec<MixIssueFinding>,
    suggestions: &mut Vec<MixFixSuggestion>,
) -> Result<(), MixDoctorError> {
    if input.harshness_ratio_db <= curve.max_harshness_ratio_db || input.harshness_score <= 0.15 {
        return Ok(());
    }

    let excess_db = input.harshness_ratio_db - curve.max_harshness_ratio_db;
    let severity = if excess_db >= 4.0 || input.harshness_score >= 0.65 {
        MixSeverity::Critical
    } else {
        MixSeverity::Warning
    };
    let cut_db = -(1.5 + excess_db * 0.45).clamp(1.5, 4.5);
    let freq_hz = input.peak_harsh_hz.clamp(2_000.0, 5_000.0);
    let affected_tracks = input.master_track_id.into_iter().collect::<Vec<_>>();

    findings.push(MixIssueFinding {
        finding_id: "harshness.upper_mid_2k_5k".to_owned(),
        category: MixDiagnosticCategory::Harshness,
        severity,
        score: input.harshness_score.clamp(0.0, 1.0),
        affected_tracks: affected_tracks.clone(),
        center_hz: Some(freq_hz),
        measured_value: input.harshness_ratio_db,
        target_min: -18.0,
        target_max: curve.max_harshness_ratio_db,
        unit: "dB".to_owned(),
        title: format!("2–5 kHz 频段刺耳能量堆积（峰值 {:.0} Hz）", freq_hz),
        detail: format!(
            "2–5 kHz 相对全频段能量比为 {:.1} dB，超出参考上限 {:.1} dB",
            input.harshness_ratio_db, curve.max_harshness_ratio_db
        ),
    });

    let (fwd_freq, rev_freq) = make_node_or_master_ops(
        input.master_track_id,
        input.master_eq_node_id,
        "high_mid_freq_hz",
        3_000.0,
        freq_hz,
    );
    let (fwd_gain, rev_gain) = make_node_or_master_ops(
        input.master_track_id,
        input.master_eq_node_id,
        "high_mid_gain_db",
        0.0,
        cut_db,
    );
    let patch = ReversibleMixPatch::new(
        "patch.harshness.deharsh_eq",
        vec![fwd_freq, fwd_gain],
        vec![rev_freq, rev_gain],
    )?;

    suggestions.push(MixFixSuggestion {
        suggestion_id: "fix.harshness.deharsh_eq".to_owned(),
        category: MixDiagnosticCategory::Harshness,
        severity,
        priority_score: if severity == MixSeverity::Critical {
            90.0
        } else {
            74.0
        },
        affected_tracks,
        title: format!("在 {:.0} Hz 施加 {:.1} dB 柔化衰减", freq_hz, cut_db),
        rationale: "人耳对 2–5 kHz 极度敏感，适度动态切槽可显著降低听觉刺耳与疲劳感".to_owned(),
        parameter_targets: vec![
            MixParameterTarget {
                track_id: input.master_track_id,
                node_id: input.master_eq_node_id,
                parameter_kind: MixParameterKind::EqBandFreqHz,
                param_key: "high_mid_freq_hz".to_owned(),
                current_value: 3_000.0,
                target_value: freq_hz,
                unit: "Hz".to_owned(),
            },
            MixParameterTarget {
                track_id: input.master_track_id,
                node_id: input.master_eq_node_id,
                parameter_kind: MixParameterKind::DeHarshGainDb,
                param_key: "high_mid_gain_db".to_owned(),
                current_value: 0.0,
                target_value: cut_db,
                unit: "dB".to_owned(),
            },
        ],
        patch,
        expected_improvement: "2–5 kHz 能量比回落至目标平滑区间，高频更耐听".to_owned(),
    });
    Ok(())
}

fn diagnose_frequency_masking(
    input: &MixDoctorMetricsInput,
    findings: &mut Vec<MixIssueFinding>,
    suggestions: &mut Vec<MixFixSuggestion>,
) -> Result<(), MixDoctorError> {
    let mut sorted_collisions: Vec<&MaskingCollisionInput> =
        input.masking_collisions.iter().collect();
    sorted_collisions.sort_by(|lhs, rhs| {
        rhs.severity
            .total_cmp(&lhs.severity)
            .then_with(|| lhs.band_index.cmp(&rhs.band_index))
            .then_with(|| lhs.dominant_track.cmp(&rhs.dominant_track))
            .then_with(|| lhs.masked_track.cmp(&rhs.masked_track))
    });

    for (rank, collision) in sorted_collisions.into_iter().take(6).enumerate() {
        if collision.severity < 0.25 {
            continue;
        }
        let severity = if collision.severity >= 0.72 {
            MixSeverity::Critical
        } else if collision.severity >= 0.45 {
            MixSeverity::Warning
        } else {
            MixSeverity::Info
        };
        let cut_db = collision.recommended_cut_db.clamp(-4.5, -1.5);
        let q = collision.recommended_q.clamp(1.2, 3.5);
        let affected_tracks = vec![collision.dominant_track, collision.masked_track];

        findings.push(MixIssueFinding {
            finding_id: format!(
                "masking.b{}.t{}_t{}",
                collision.band_index,
                collision.dominant_track.get(),
                collision.masked_track.get()
            ),
            category: MixDiagnosticCategory::FrequencyMasking,
            severity,
            score: collision.severity.clamp(0.0, 1.0),
            affected_tracks: affected_tracks.clone(),
            center_hz: Some(collision.center_hz),
            measured_value: collision.severity,
            target_min: 0.0,
            target_max: 0.25,
            unit: "severity".to_owned(),
            title: format!(
                "轨道 {} 与轨道 {} 在 {:.0} Hz 发生频谱掩蔽",
                collision.dominant_track.get(),
                collision.masked_track.get(),
                collision.center_hz
            ),
            detail: format!(
                "掩蔽严重度 {:.2}，建议在被掩蔽轨道 {} 处进行 {:.1} dB（Q={:.2}）切槽让位",
                collision.severity,
                collision.masked_track.get(),
                cut_db,
                q
            ),
        });

        let eq_node = collision.masked_eq_node_id.or_else(|| {
            input
                .track_contexts
                .get(&collision.masked_track)
                .and_then(|ctx| ctx.eq_node_id)
        });
        let (fwd_freq, rev_freq) = make_node_or_master_ops(
            Some(collision.masked_track),
            eq_node,
            "mid_freq_hz",
            1_000.0,
            collision.center_hz,
        );
        let (fwd_gain, rev_gain) = make_node_or_master_ops(
            Some(collision.masked_track),
            eq_node,
            "mid_gain_db",
            0.0,
            cut_db,
        );
        let (fwd_q, rev_q) =
            make_node_or_master_ops(Some(collision.masked_track), eq_node, "mid_q", 1.0, q);
        let patch = ReversibleMixPatch::new(
            format!("patch.masking.{rank}"),
            vec![fwd_freq, fwd_gain, fwd_q],
            vec![rev_freq, rev_gain, rev_q],
        )?;

        suggestions.push(MixFixSuggestion {
            suggestion_id: format!(
                "fix.masking.b{}.t{}",
                collision.band_index,
                collision.masked_track.get()
            ),
            category: MixDiagnosticCategory::FrequencyMasking,
            severity,
            priority_score: (50.0 + collision.severity * 42.0).clamp(0.0, 95.0),
            affected_tracks,
            title: format!(
                "对轨道 {} 在 {:.0} Hz 执行 {:.1} dB 去掩蔽切槽",
                collision.masked_track.get(),
                collision.center_hz,
                cut_db
            ),
            rationale: format!(
                "为主导轨道 {} 在 {:.0} Hz 腾出频谱空间，提升分离度与清晰度",
                collision.dominant_track.get(),
                collision.center_hz
            ),
            parameter_targets: vec![
                MixParameterTarget {
                    track_id: Some(collision.masked_track),
                    node_id: eq_node,
                    parameter_kind: MixParameterKind::EqBandFreqHz,
                    param_key: "mid_freq_hz".to_owned(),
                    current_value: 1_000.0,
                    target_value: collision.center_hz,
                    unit: "Hz".to_owned(),
                },
                MixParameterTarget {
                    track_id: Some(collision.masked_track),
                    node_id: eq_node,
                    parameter_kind: MixParameterKind::EqBandGainDb,
                    param_key: "mid_gain_db".to_owned(),
                    current_value: 0.0,
                    target_value: cut_db,
                    unit: "dB".to_owned(),
                },
                MixParameterTarget {
                    track_id: Some(collision.masked_track),
                    node_id: eq_node,
                    parameter_kind: MixParameterKind::EqBandQ,
                    param_key: "mid_q".to_owned(),
                    current_value: 1.0,
                    target_value: q,
                    unit: "Q".to_owned(),
                },
            ],
            patch,
            expected_improvement: format!(
                "目标频段 {:.0} Hz 掩蔽冲突预计下降 >= 30%",
                collision.center_hz
            ),
        });
    }
    Ok(())
}

fn diagnose_spectral_balance(
    input: &MixDoctorMetricsInput,
    curve: &ReferenceTargetCurve,
    comparison: &ReferenceCurveComparison,
    findings: &mut Vec<MixIssueFinding>,
    suggestions: &mut Vec<MixFixSuggestion>,
) -> Result<(), MixDoctorError> {
    if comparison.spectral_rmse_db <= curve.band_tolerance_db + 1.5 {
        return Ok(());
    }

    let mut worst_band = None;
    let mut worst_abs = 0.0_f64;
    for dev in &comparison.band_deviations {
        let abs = dev.delta_db.abs();
        if abs > worst_abs {
            worst_abs = abs;
            worst_band = Some(dev);
        }
    }
    let Some(worst) = worst_band else {
        return Ok(());
    };

    let severity = if comparison.spectral_rmse_db > curve.band_tolerance_db + 4.5 {
        MixSeverity::Warning
    } else {
        MixSeverity::Info
    };
    let score = (comparison.spectral_rmse_db / 12.0).clamp(0.2, 0.85);
    let adjust_db = (-worst.delta_db * 0.5).clamp(-3.5, 3.5);
    let affected_tracks = input.master_track_id.into_iter().collect::<Vec<_>>();

    findings.push(MixIssueFinding {
        finding_id: format!("spectral.reference_tilt.b{}", worst.band_index),
        category: MixDiagnosticCategory::SpectralBalance,
        severity,
        score,
        affected_tracks: affected_tracks.clone(),
        center_hz: Some(worst.center_hz),
        measured_value: worst.delta_db,
        target_min: -curve.band_tolerance_db,
        target_max: curve.band_tolerance_db,
        unit: "dB".to_owned(),
        title: format!(
            "整体频谱曲线偏离商业参考（最大偏差 {:.0} Hz: {:+.1} dB）",
            worst.center_hz, worst.delta_db
        ),
        detail: format!(
            "24 频段频谱均方根误差为 {:.1} dB，高于参考容差 {:.1} dB",
            comparison.spectral_rmse_db, curve.band_tolerance_db
        ),
    });

    let (fwd_freq, rev_freq) = make_node_or_master_ops(
        input.master_track_id,
        input.master_eq_node_id,
        "tilt_freq_hz",
        1_000.0,
        worst.center_hz,
    );
    let (fwd_gain, rev_gain) = make_node_or_master_ops(
        input.master_track_id,
        input.master_eq_node_id,
        "tilt_gain_db",
        0.0,
        adjust_db,
    );
    let patch = ReversibleMixPatch::new(
        "patch.spectral.reference_tilt",
        vec![fwd_freq, fwd_gain],
        vec![rev_freq, rev_gain],
    )?;

    suggestions.push(MixFixSuggestion {
        suggestion_id: "fix.spectral.reference_tilt".to_owned(),
        category: MixDiagnosticCategory::SpectralBalance,
        severity,
        priority_score: 48.0 + score * 20.0,
        affected_tracks,
        title: format!(
            "在 {:.0} Hz 微调 {:+.1} dB 对齐商业参考曲线",
            worst.center_hz, adjust_db
        ),
        rationale: "使整体音色倾斜度更贴近目标发行流派的商业听感基准".to_owned(),
        parameter_targets: vec![
            MixParameterTarget {
                track_id: input.master_track_id,
                node_id: input.master_eq_node_id,
                parameter_kind: MixParameterKind::EqBandFreqHz,
                param_key: "tilt_freq_hz".to_owned(),
                current_value: 1_000.0,
                target_value: worst.center_hz,
                unit: "Hz".to_owned(),
            },
            MixParameterTarget {
                track_id: input.master_track_id,
                node_id: input.master_eq_node_id,
                parameter_kind: MixParameterKind::EqBandGainDb,
                param_key: "tilt_gain_db".to_owned(),
                current_value: 0.0,
                target_value: adjust_db,
                unit: "dB".to_owned(),
            },
        ],
        patch,
        expected_improvement: "降低频谱参考曲线均方根误差，提升跨设备翻译一致性".to_owned(),
    });
    Ok(())
}
