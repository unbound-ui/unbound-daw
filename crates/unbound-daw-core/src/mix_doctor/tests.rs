use std::collections::BTreeMap;

use crate::bus::Command;
use crate::id::{PatchNodeId, TrackId};

use super::{
    CommercialGenreProfile, MIX_DOCTOR_REPORT_SCHEMA_V1, MaskingCollisionInput,
    MixDiagnosticCategory, MixDoctorError, MixDoctorMetricsInput, MixPatchOp, MixSeverity,
    ReversibleMixPatch, TrackMixContext, compare_to_reference_curve, diagnose_mix,
    reference_curve_for_profile,
};

fn balanced_streaming_input() -> MixDoctorMetricsInput {
    let curve = reference_curve_for_profile(CommercialGenreProfile::Streaming);
    let mut bands = [0.0; 24];
    for (idx, slot) in bands.iter_mut().enumerate() {
        *slot = -22.0 + curve.relative_band_offsets_db[idx];
    }
    MixDoctorMetricsInput {
        band_energies_dbfs: bands,
        integrated_lufs: -14.0,
        max_short_term_lufs: -12.5,
        true_peak_dbtp: -1.2,
        sample_peak_dbfs: -1.4,
        rms_dbfs: -12.4,
        crest_factor_db: 11.0,
        full_band_correlation: 0.85,
        low_freq_correlation: 0.94,
        low_freq_mono_loss_db: 0.2,
        harsh_band_dbfs: -25.0,
        harshness_ratio_db: -8.5,
        peak_harsh_hz: 3_150.0,
        harshness_score: 0.0,
        masking_collisions: Vec::new(),
        track_contexts: BTreeMap::new(),
        master_track_id: Some(TrackId::new(100)),
        master_limiter_node_id: Some(PatchNodeId::new(200)),
        master_eq_node_id: Some(PatchNodeId::new(201)),
        master_imager_node_id: Some(PatchNodeId::new(202)),
    }
}

#[test]
fn mix_doctor_core_clean_streaming_mix_scores_high() -> Result<(), MixDoctorError> {
    let input = balanced_streaming_input();
    let report = diagnose_mix(&input, CommercialGenreProfile::Streaming)?;
    assert_eq!(report.schema_version, MIX_DOCTOR_REPORT_SCHEMA_V1);
    assert!(report.health_score >= 95.0);
    assert_eq!(report.summary.critical_count, 0);
    assert_eq!(report.summary.warning_count, 0);
    assert!(report.reference_comparison.within_lufs_tolerance);
    assert!(report.reference_comparison.within_true_peak_ceiling);
    Ok(())
}

#[test]
fn mix_doctor_core_low_freq_phase_cancellation_is_critical() -> Result<(), MixDoctorError> {
    let mut input = balanced_streaming_input();
    input.low_freq_correlation = -0.45;
    input.low_freq_mono_loss_db = 9.2;

    let report = diagnose_mix(&input, CommercialGenreProfile::Streaming)?;
    assert!(report.summary.critical_count >= 1);
    let first = report.suggestions.first();
    assert!(first.is_some());
    if let Some(suggestion) = first {
        assert_eq!(
            suggestion.category,
            MixDiagnosticCategory::LowFreqPhaseCancellation
        );
        assert_eq!(suggestion.severity, MixSeverity::Critical);
        assert!(suggestion.patch.is_reversible());
    }
    Ok(())
}

#[test]
fn mix_doctor_core_suggestions_sorted_strictly_by_severity_then_priority()
-> Result<(), MixDoctorError> {
    let mut input = balanced_streaming_input();
    input.low_freq_correlation = -0.3;
    input.true_peak_dbtp = 0.6;
    input.integrated_lufs = -17.5;
    input.harshness_ratio_db = -1.5;
    input.harshness_score = 0.72;
    input.masking_collisions.push(MaskingCollisionInput {
        dominant_track: TrackId::new(1),
        masked_track: TrackId::new(2),
        band_index: 3,
        center_hz: 80.0,
        severity: 0.55,
        recommended_cut_db: -3.1,
        recommended_q: 2.8,
        masked_eq_node_id: Some(PatchNodeId::new(10)),
    });

    let report = diagnose_mix(&input, CommercialGenreProfile::Streaming)?;
    assert!(report.suggestions.len() >= 4);
    for pair in report.suggestions.windows(2) {
        let lhs = &pair[0];
        let rhs = &pair[1];
        assert!(lhs.severity >= rhs.severity);
        if lhs.severity == rhs.severity {
            assert!(lhs.priority_score >= rhs.priority_score);
        }
    }
    Ok(())
}

#[test]
fn mix_doctor_core_reversible_patch_inverts_and_emits_commands() -> Result<(), MixDoctorError> {
    let track_id = TrackId::new(5);
    let node_id = PatchNodeId::new(12);
    let patch = ReversibleMixPatch::new(
        "patch.test.reversible",
        vec![
            MixPatchOp::SetTrackGainDb {
                track_id,
                value_db: -3.0,
            },
            MixPatchOp::SetNodeFloatParam {
                track_id,
                node_id,
                param_key: "mid_gain_db".to_owned(),
                value: -2.5,
            },
        ],
        vec![
            MixPatchOp::SetTrackGainDb {
                track_id,
                value_db: 0.0,
            },
            MixPatchOp::SetNodeFloatParam {
                track_id,
                node_id,
                param_key: "mid_gain_db".to_owned(),
                value: 0.0,
            },
        ],
    )?;

    assert!(patch.is_reversible());
    let inverted = patch.invert();
    assert_eq!(inverted.invert(), patch);

    let fwd_cmds = patch.to_forward_commands()?;
    let rev_cmds = patch.to_reverse_commands()?;
    assert_eq!(fwd_cmds.len(), 2);
    assert_eq!(rev_cmds.len(), 2);
    assert!(matches!(fwd_cmds[0], Command::SetTrackParams { .. }));
    assert!(matches!(fwd_cmds[1], Command::SetPatchNodeParam { .. }));
    Ok(())
}

#[test]
fn mix_doctor_core_commercial_reference_profiles_differentiate_targets() {
    let input = balanced_streaming_input();
    let streaming = compare_to_reference_curve(&input, CommercialGenreProfile::Streaming);
    let club = compare_to_reference_curve(&input, CommercialGenreProfile::Club);
    let broadcast = compare_to_reference_curve(&input, CommercialGenreProfile::Broadcast);

    assert!(streaming.within_lufs_tolerance);
    assert!(!club.within_lufs_tolerance);
    assert!(club.lufs_delta_db < -3.0);
    assert!(!broadcast.within_lufs_tolerance);
    assert!(broadcast.lufs_delta_db > 7.0);
    assert!(streaming.compliance_score > club.compliance_score);
    assert!(streaming.compliance_score > broadcast.compliance_score);
}

#[test]
fn mix_doctor_core_harshness_generates_2_to_5khz_eq_cut() -> Result<(), MixDoctorError> {
    let mut input = balanced_streaming_input();
    input.harshness_ratio_db = -1.0;
    input.peak_harsh_hz = 3_150.0;
    input.harshness_score = 0.78;

    let report = diagnose_mix(&input, CommercialGenreProfile::Streaming)?;
    let harsh_fix = report
        .suggestions
        .iter()
        .find(|s| s.category == MixDiagnosticCategory::Harshness);
    assert!(harsh_fix.is_some());
    if let Some(fix) = harsh_fix {
        assert_eq!(fix.severity, MixSeverity::Critical);
        assert_eq!(fix.parameter_targets.len(), 2);
        assert!((2_000.0..=5_000.0).contains(&fix.parameter_targets[0].target_value));
        assert!(fix.parameter_targets[1].target_value < -1.0);
    }
    Ok(())
}

#[test]
fn mix_doctor_core_masking_collision_generates_reversible_notch_patch() -> Result<(), MixDoctorError>
{
    let mut input = balanced_streaming_input();
    let bass_track = TrackId::new(2);
    let bass_eq = PatchNodeId::new(42);
    input.track_contexts.insert(
        bass_track,
        TrackMixContext {
            track_id: bass_track,
            current_gain_db: 0.0,
            current_pan: 0.0,
            eq_node_id: Some(bass_eq),
            compressor_node_id: None,
            imager_node_id: None,
        },
    );
    input.masking_collisions.push(MaskingCollisionInput {
        dominant_track: TrackId::new(1),
        masked_track: bass_track,
        band_index: 3,
        center_hz: 80.0,
        severity: 0.82,
        recommended_cut_db: -3.9,
        recommended_q: 3.1,
        masked_eq_node_id: None,
    });

    let report = diagnose_mix(&input, CommercialGenreProfile::Club)?;
    let masking_fix = report
        .suggestions
        .iter()
        .find(|s| s.category == MixDiagnosticCategory::FrequencyMasking);
    assert!(masking_fix.is_some());
    if let Some(fix) = masking_fix {
        assert_eq!(fix.severity, MixSeverity::Critical);
        let fwd_cmds = fix.patch.to_forward_commands()?;
        assert_eq!(fwd_cmds.len(), 3);
    }
    Ok(())
}

#[test]
fn mix_doctor_core_over_compressed_and_overly_dynamic_both_flagged() -> Result<(), MixDoctorError> {
    let mut crushed = balanced_streaming_input();
    crushed.crest_factor_db = 3.8;
    let crushed_report = diagnose_mix(&crushed, CommercialGenreProfile::Streaming)?;
    assert!(
        crushed_report
            .findings
            .iter()
            .any(|f| f.finding_id == "dynamics.over_compressed")
    );

    let mut spiky = balanced_streaming_input();
    spiky.crest_factor_db = 19.5;
    let spiky_report = diagnose_mix(&spiky, CommercialGenreProfile::Streaming)?;
    assert!(
        spiky_report
            .findings
            .iter()
            .any(|f| f.finding_id == "dynamics.excessive_crest")
    );
    Ok(())
}

#[test]
fn mix_doctor_core_rejects_non_finite_metrics() {
    let mut input = balanced_streaming_input();
    input.integrated_lufs = f64::NAN;
    let err = diagnose_mix(&input, CommercialGenreProfile::Streaming);
    assert!(matches!(
        err,
        Err(MixDoctorError::NonFiniteMetric {
            field: "integrated_lufs",
            ..
        })
    ));
}

#[test]
fn mix_doctor_core_report_serde_json_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = balanced_streaming_input();
    input.true_peak_dbtp = 0.2;
    let report = diagnose_mix(&input, CommercialGenreProfile::Broadcast)?;
    let encoded = serde_json::to_string(&report)?;
    let decoded: super::MixDoctorReport = serde_json::from_str(&encoded)?;
    assert_eq!(report.schema_version, decoded.schema_version);
    assert_eq!(report.genre_profile, decoded.genre_profile);
    assert!((report.health_score - decoded.health_score).abs() < 1.0e-12);
    assert_eq!(report.summary, decoded.summary);
    assert_eq!(report.findings.len(), decoded.findings.len());
    for (lhs, rhs) in report.findings.iter().zip(decoded.findings.iter()) {
        assert_eq!(lhs.finding_id, rhs.finding_id);
        assert_eq!(lhs.category, rhs.category);
        assert_eq!(lhs.severity, rhs.severity);
        assert!((lhs.score - rhs.score).abs() < 1.0e-12);
    }
    assert_eq!(
        report.reference_comparison.band_deviations.len(),
        decoded.reference_comparison.band_deviations.len()
    );
    for (lhs, rhs) in report
        .reference_comparison
        .band_deviations
        .iter()
        .zip(decoded.reference_comparison.band_deviations.iter())
    {
        assert_eq!(lhs.band_index, rhs.band_index);
        assert!((lhs.delta_db - rhs.delta_db).abs() < 1.0e-12);
    }
    assert_eq!(report.suggestions, decoded.suggestions);
    Ok(())
}
