use super::{
    BounceBatchEntry, ChannelPeakReading, ComplianceSeverity, ComplianceVerdict, DeliveryStandard,
    ExportFormatKind, ExportLoudnessMeasurement, LoudnessGuardError, LoudnessTargetProfile,
    NormalizationAction, StandardPresetRegistry, ViolationKind, audit_bounce_batch,
    build_normalization_plan, compute_channel_metrics_from_pcm,
    compute_integrated_lufs_from_blocks, compute_simple_lra_lu, db_to_linear, enforce_strict_guard,
    estimate_true_peak_4x_linear, evaluate_export_compliance, linear_to_db,
    render_batch_summary_zh,
};
use std::collections::BTreeMap;

fn sample_measurement(
    stem_id: &str,
    format: ExportFormatKind,
    integrated_lufs: f64,
    true_peak_dbtp: f64,
) -> ExportLoudnessMeasurement {
    ExportLoudnessMeasurement {
        stem_id: String::from(stem_id),
        sample_rate_hz: 48_000,
        duration_ms: 180_000,
        format,
        integrated_lufs,
        short_term_max_lufs: integrated_lufs + 3.0,
        momentary_max_lufs: integrated_lufs + 5.0,
        loudness_range_lu: 7.5,
        true_peak_dbtp,
        sample_peak_dbfs: true_peak_dbtp - 0.2,
        dc_offset_abs: 0.0005,
        silent_ratio: 0.05,
        phase_correlation: 0.65,
        channel_readings: vec![
            ChannelPeakReading {
                channel_label: String::from("L"),
                sample_peak_dbfs: true_peak_dbtp - 0.2,
                true_peak_dbtp,
                rms_dbfs: integrated_lufs - 1.0,
                dc_offset: 0.0002,
                clipped_samples: 0,
                inter_sample_overs: 0,
            },
            ChannelPeakReading {
                channel_label: String::from("R"),
                sample_peak_dbfs: true_peak_dbtp - 0.3,
                true_peak_dbtp: true_peak_dbtp - 0.1,
                rms_dbfs: integrated_lufs - 1.2,
                dc_offset: -0.0001,
                clipped_samples: 0,
                inter_sample_overs: 0,
            },
        ],
        metadata: BTreeMap::new(),
    }
}

#[test]
fn built_in_registry_and_custom_lifecycle() -> Result<(), String> {
    let mut registry = StandardPresetRegistry::with_built_in_presets();
    assert_eq!(registry.len(), 12);
    assert!(registry.get("spotify_streaming").is_some());
    assert!(registry.get("ebu_r128_broadcast").is_some());

    let mut custom =
        LoudnessTargetProfile::preset(DeliveryStandard::Custom(String::from("live_stage_v1")));
    custom.target_integrated_lufs = -15.0;
    custom.max_true_peak_dbtp = -1.5;
    custom.recommended_true_peak_dbtp = -2.0;
    registry
        .register_custom(custom.clone())
        .map_err(|e| e.to_string())?;
    assert_eq!(registry.len(), 13);

    let dup_err = registry.register_custom(custom);
    assert!(matches!(
        dup_err,
        Err(LoudnessGuardError::ProfileAlreadyExists(_))
    ));

    let protect_err = registry.remove_custom("spotify_streaming");
    assert!(matches!(
        protect_err,
        Err(LoudnessGuardError::BuiltInProfileProtected(_))
    ));

    let removed = registry
        .remove_custom("live_stage_v1")
        .map_err(|e| e.to_string())?;
    assert_eq!(removed.profile_id, "live_stage_v1");
    assert_eq!(registry.len(), 12);
    Ok(())
}

#[test]
fn db_and_linear_round_trip() {
    let values = [-60.0, -23.0, -14.0, -6.0, -1.0, 0.0];
    for db in values {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 1e-6);
    }
    assert_eq!(db_to_linear(-200.0), 0.0);
    assert_eq!(linear_to_db(0.0), -144.0);
}

#[test]
fn inter_sample_true_peak_detection_and_channel_metrics() -> Result<(), String> {
    let samples = [0.0, 0.85, 0.85, -0.85, -0.85, 0.0, 0.7, 0.7];
    let true_peak = estimate_true_peak_4x_linear(&samples).map_err(|e| e.to_string())?;
    assert!(true_peak > 0.85);

    let reading = compute_channel_metrics_from_pcm("L", &samples).map_err(|e| e.to_string())?;
    assert!(reading.true_peak_dbtp > reading.sample_peak_dbfs);
    assert_eq!(reading.clipped_samples, 0);

    let bad = compute_channel_metrics_from_pcm("L", &[0.0, f64::NAN]);
    assert!(matches!(bad, Err(LoudnessGuardError::NonFiniteMetric(_))));
    Ok(())
}

#[test]
fn loudness_block_integration_and_lra() -> Result<(), String> {
    let blocks = [-75.0, -20.0, -14.5, -14.0, -13.5, -14.2];
    let integrated = compute_integrated_lufs_from_blocks(&blocks).map_err(|e| e.to_string())?;
    assert!(integrated > -16.0 && integrated < -13.0);

    let short_term = [-24.0, -21.0, -18.0, -16.0, -14.0, -12.0, -11.0, -10.0];
    let lra = compute_simple_lra_lu(&short_term).map_err(|e| e.to_string())?;
    assert!(lra > 8.0 && lra < 15.0);

    let empty = compute_integrated_lufs_from_blocks(&[]);
    assert!(matches!(
        empty,
        Err(LoudnessGuardError::InsufficientLoudnessBlocks(0))
    ));
    Ok(())
}

#[test]
fn evaluate_pass_warning_and_block_paths() -> Result<(), String> {
    let spotify = LoudnessTargetProfile::preset(DeliveryStandard::SpotifyStreaming);
    let clean = sample_measurement("master_clean", ExportFormatKind::WavPcm24, -14.0, -2.1);
    let pass_report = evaluate_export_compliance(&clean, &spotify).map_err(|e| e.to_string())?;
    assert_eq!(pass_report.verdict, ComplianceVerdict::Pass);
    assert_eq!(pass_report.compliance_score_bps, 10_000);
    assert!(!pass_report.requires_limiter);

    let lossy_tight = sample_measurement("master_mp3", ExportFormatKind::Mp3Cbr320, -14.0, -1.2);
    let warn_report =
        evaluate_export_compliance(&lossy_tight, &spotify).map_err(|e| e.to_string())?;
    assert_eq!(warn_report.verdict, ComplianceVerdict::PassWithWarnings);
    assert!(
        warn_report
            .finding_counts
            .contains_key(&ViolationKind::CodecHeadroomInsufficient)
    );

    let mut hot = sample_measurement("master_hot", ExportFormatKind::WavPcm24, -9.0, 0.4);
    hot.channel_readings[0].clipped_samples = 12;
    let block_report = evaluate_export_compliance(&hot, &spotify).map_err(|e| e.to_string())?;
    assert_eq!(block_report.verdict, ComplianceVerdict::BlockExport);
    assert!(
        block_report
            .findings
            .iter()
            .any(|f| f.severity == ComplianceSeverity::Error)
    );
    assert!(matches!(
        enforce_strict_guard(&hot, &spotify),
        Err(LoudnessGuardError::StrictModeBlocked(_))
    ));
    Ok(())
}

#[test]
fn normalization_plan_covers_all_actions() -> Result<(), String> {
    let spotify = LoudnessTargetProfile::preset(DeliveryStandard::SpotifyStreaming);
    let ok = sample_measurement("stem_ok", ExportFormatKind::WavPcm24, -14.2, -2.0);
    let plan_ok = build_normalization_plan(&ok, &spotify).map_err(|e| e.to_string())?;
    assert_eq!(plan_ok.action, NormalizationAction::NoChangeNeeded);

    let quiet = sample_measurement("stem_quiet", ExportFormatKind::WavPcm24, -19.0, -8.0);
    let plan_gain = build_normalization_plan(&quiet, &spotify).map_err(|e| e.to_string())?;
    assert_eq!(plan_gain.action, NormalizationAction::ApplyPureGain);
    assert!((plan_gain.applied_gain_db - 5.0).abs() < 1e-6);

    let needs_lim = sample_measurement("stem_lim", ExportFormatKind::WavPcm24, -18.0, -2.0);
    let plan_lim = build_normalization_plan(&needs_lim, &spotify).map_err(|e| e.to_string())?;
    assert_eq!(
        plan_lim.action,
        NormalizationAction::ApplyGainWithTruePeakLimiter
    );
    assert!(plan_lim.predicted_limiter_reduction_db > 2.9);

    let broadcast = LoudnessTargetProfile::preset(DeliveryStandard::EbuR128Broadcast);
    let strict_lim = sample_measurement("stem_bcast", ExportFormatKind::WavPcm24, -29.0, -1.5);
    let plan_att = build_normalization_plan(&strict_lim, &broadcast).map_err(|e| e.to_string())?;
    assert_eq!(
        plan_att.action,
        NormalizationAction::AttenuateToPeakCeilingOnly
    );

    let extreme = sample_measurement("stem_extreme", ExportFormatKind::WavPcm24, -45.0, -20.0);
    let plan_rej = build_normalization_plan(&extreme, &spotify).map_err(|e| e.to_string())?;
    assert_eq!(
        plan_rej.action,
        NormalizationAction::RejectExceedsCompensationBounds
    );
    Ok(())
}

#[test]
fn batch_audit_and_summary_rendering() -> Result<(), String> {
    let registry = StandardPresetRegistry::with_built_in_presets();
    let entries = vec![
        BounceBatchEntry {
            measurement: sample_measurement("mix_main", ExportFormatKind::WavPcm24, -14.0, -2.1),
            profile_id: String::from("spotify_streaming"),
        },
        BounceBatchEntry {
            measurement: sample_measurement("mix_bcast", ExportFormatKind::WavPcm24, -23.0, -1.6),
            profile_id: String::from("ebu_r128_broadcast"),
        },
        BounceBatchEntry {
            measurement: sample_measurement("mix_mp3", ExportFormatKind::Mp3Cbr320, -14.0, -1.1),
            profile_id: String::from("spotify_streaming"),
        },
    ];
    let report = audit_bounce_batch(&entries, &registry).map_err(|e| e.to_string())?;
    assert_eq!(report.total_entries, 3);
    assert_eq!(report.passed_count, 2);
    assert_eq!(report.warning_count, 1);
    assert_eq!(report.blocked_count, 0);
    assert_eq!(report.overall_verdict, ComplianceVerdict::PassWithWarnings);
    assert_eq!(report.worst_stem_id.as_deref(), Some("mix_mp3"));

    let summary = render_batch_summary_zh(&report);
    assert!(summary.contains("并轨导出响度合规总览"));
    assert!(summary.contains("mix_main"));
    assert!(summary.contains("mix_bcast"));
    assert!(summary.contains("mix_mp3"));

    let dup_err = audit_bounce_batch(&[entries[0].clone(), entries[0].clone()], &registry);
    assert!(matches!(
        dup_err,
        Err(LoudnessGuardError::DuplicateStemId(_))
    ));
    Ok(())
}
