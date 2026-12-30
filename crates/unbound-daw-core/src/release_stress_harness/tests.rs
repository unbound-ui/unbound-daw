use std::collections::{BTreeMap, BTreeSet};

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::release_stress_harness::{
    CERT_ACTIVE_STUDIOS_COUNT, CERT_MIN_AUTOMATION_POINTS, CERT_TARGET_TRACK_COUNT,
    CertGateVerdict, MAX_STRESS_TRACK_COUNT, PersistedReleaseCertEnvelope, RELEASE_CERT_SCHEMA_V1,
    RELEASE_STRESS_CERT_EXT_KEY, ReleaseCertError, ReleaseCertReport, ReleaseSlaThresholds,
    StressScenarioProfile, StressTelemetrySample, decode_report_envelope, encode_report_envelope,
    evaluate_release_sla, generate_deterministic_stress_fixture,
    generate_deterministic_stress_fixture_with_tracks, load_report_from_extra_fields,
    load_report_from_project, remove_report_from_extra_fields, save_report_to_extra_fields,
    save_report_to_project,
};
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn healthy_sample(profile: StressScenarioProfile) -> StressTelemetrySample {
    StressTelemetrySample {
        profile,
        track_count: 128,
        automation_points_total: 8192,
        active_studios_count: 12,
        rt_cpu_percent_p99: 42.5,
        peak_rss_mib: 620,
        ui_fps_p01: 72.0,
        peak_frame_primitives: 1850,
        rt_offline_max_abs_diff: 2.5e-7,
        recovery_rto_ms: 480,
        xrun_count: 0,
        nan_inf_count: 0,
        golden_checksum_u64: 0xDEAD_BEEF_CAFE_0001,
    }
}

#[test]
fn default_sla_thresholds_match_commercial_baseline() {
    let t = ReleaseSlaThresholds::default();
    assert_eq!(t.max_rt_cpu_percent, 65.0);
    assert_eq!(t.max_rss_mib, 1024);
    assert_eq!(t.min_ui_fps, 60.0);
    assert_eq!(t.max_frame_primitives, 2400);
    assert_eq!(t.max_rt_offline_abs_diff, 1e-6);
    assert_eq!(t.max_recovery_rto_ms, 1500);
    assert_eq!(t.max_xrun_count, 0);
    assert_eq!(t.max_nan_inf_count, 0);
}

#[test]
fn sla_thresholds_validation_accepts_default() -> Result<(), ReleaseCertError> {
    ReleaseSlaThresholds::commercial_default().validate()
}

#[test]
fn sla_thresholds_validation_rejects_invalid_cpu() {
    let mut t = ReleaseSlaThresholds {
        max_rt_cpu_percent: 0.0,
        ..Default::default()
    };
    assert!(matches!(
        t.validate(),
        Err(ReleaseCertError::InvalidThreshold { .. })
    ));
    t.max_rt_cpu_percent = 101.0;
    assert!(matches!(
        t.validate(),
        Err(ReleaseCertError::InvalidThreshold { .. })
    ));
    t.max_rt_cpu_percent = f32::NAN;
    assert!(matches!(
        t.validate(),
        Err(ReleaseCertError::InvalidThreshold { .. })
    ));
}

#[test]
fn sla_thresholds_validation_rejects_zero_rss_and_primitives() {
    let t = ReleaseSlaThresholds {
        max_rss_mib: 0,
        ..Default::default()
    };
    assert!(matches!(
        t.validate(),
        Err(ReleaseCertError::InvalidThreshold { .. })
    ));

    let t2 = ReleaseSlaThresholds {
        max_frame_primitives: 0,
        ..Default::default()
    };
    assert!(matches!(
        t2.validate(),
        Err(ReleaseCertError::InvalidThreshold { .. })
    ));
}

#[test]
fn sla_thresholds_validation_rejects_invalid_fps_and_diff() {
    let t = ReleaseSlaThresholds {
        min_ui_fps: -1.0,
        ..Default::default()
    };
    assert!(matches!(
        t.validate(),
        Err(ReleaseCertError::InvalidThreshold { .. })
    ));

    let mut t2 = ReleaseSlaThresholds {
        max_rt_offline_abs_diff: -1e-7,
        ..Default::default()
    };
    assert!(matches!(
        t2.validate(),
        Err(ReleaseCertError::InvalidThreshold { .. })
    ));
    t2.max_rt_offline_abs_diff = f64::INFINITY;
    assert!(matches!(
        t2.validate(),
        Err(ReleaseCertError::InvalidThreshold { .. })
    ));
}

#[test]
fn sla_thresholds_validation_rejects_zero_rto() {
    let t = ReleaseSlaThresholds {
        max_recovery_rto_ms: 0,
        ..Default::default()
    };
    assert!(matches!(
        t.validate(),
        Err(ReleaseCertError::InvalidThreshold { .. })
    ));
}

#[test]
fn fixture_commercial_128_track_full_studio_meets_all_baselines() -> Result<(), ReleaseCertError> {
    let fixture = generate_deterministic_stress_fixture(
        StressScenarioProfile::Commercial128TrackFullStudio,
        2026_1231,
    )?;
    assert_eq!(fixture.schema_version, RELEASE_CERT_SCHEMA_V1);
    assert_eq!(fixture.track_count(), CERT_TARGET_TRACK_COUNT);
    assert!(fixture.automation_points_total as usize >= CERT_MIN_AUTOMATION_POINTS);
    assert_eq!(
        fixture.automation_points_total,
        fixture.counted_automation_points()
    );
    assert_eq!(fixture.active_studios_count(), CERT_ACTIVE_STUDIOS_COUNT);
    assert_ne!(fixture.fixture_fingerprint_u64, 0);

    let studio_ids: BTreeSet<&str> = fixture
        .active_studios
        .iter()
        .map(|s| s.studio_id.as_str())
        .collect();
    assert_eq!(studio_ids.len(), CERT_ACTIVE_STUDIOS_COUNT);
    Ok(())
}

#[test]
fn fixture_same_seed_is_byte_for_byte_deterministic() -> Result<(), ReleaseCertError> {
    let a = generate_deterministic_stress_fixture(
        StressScenarioProfile::Commercial128TrackFullStudio,
        987_001,
    )?;
    let b = generate_deterministic_stress_fixture(
        StressScenarioProfile::Commercial128TrackFullStudio,
        987_001,
    )?;
    assert_eq!(a, b);
    assert_eq!(a.fixture_fingerprint_u64, b.fixture_fingerprint_u64);
    assert_eq!(a.canonical_json_bytes()?, b.canonical_json_bytes()?);
    Ok(())
}

#[test]
fn fixture_different_seeds_produce_distinct_fingerprints() -> Result<(), ReleaseCertError> {
    let a = generate_deterministic_stress_fixture(
        StressScenarioProfile::Commercial128TrackFullStudio,
        100,
    )?;
    let b = generate_deterministic_stress_fixture(
        StressScenarioProfile::Commercial128TrackFullStudio,
        101,
    )?;
    assert_ne!(a.fixture_fingerprint_u64, b.fixture_fingerprint_u64);
    assert_ne!(a.canonical_json_bytes()?, b.canonical_json_bytes()?);
    Ok(())
}

#[test]
fn fixture_all_five_profiles_generate_valid_distinct_fixtures() -> Result<(), ReleaseCertError> {
    let mut fingerprints = BTreeSet::new();
    for profile in StressScenarioProfile::ALL {
        let fixture = generate_deterministic_stress_fixture(profile, 42)?;
        assert_eq!(fixture.track_count(), CERT_TARGET_TRACK_COUNT);
        assert!(fixture.automation_points_total as usize >= CERT_MIN_AUTOMATION_POINTS);
        assert_eq!(fixture.active_studios_count(), CERT_ACTIVE_STUDIOS_COUNT);
        assert!(fingerprints.insert(fixture.fixture_fingerprint_u64));
    }

    let storm =
        generate_deterministic_stress_fixture(StressScenarioProfile::DenseAutomationStorm, 42)?;
    assert!(storm.automation_points_total >= 16_384);

    let undo =
        generate_deterministic_stress_fixture(StressScenarioProfile::RapidUndoRedoThrash, 42)?;
    assert!(undo.undo_redo_script_len >= 1024);

    let switch =
        generate_deterministic_stress_fixture(StressScenarioProfile::MultiStudioSwitchTorture, 42)?;
    assert!(switch.studio_switch_sequence.len() >= 240);

    let longform =
        generate_deterministic_stress_fixture(StressScenarioProfile::LongForm60MinMixdown, 42)?;
    assert_eq!(longform.duration_seconds, 3600);
    Ok(())
}

#[test]
fn fixture_zero_seed_is_supported_and_deterministic() -> Result<(), ReleaseCertError> {
    let a = generate_deterministic_stress_fixture(
        StressScenarioProfile::Commercial128TrackFullStudio,
        0,
    )?;
    let b = generate_deterministic_stress_fixture(
        StressScenarioProfile::Commercial128TrackFullStudio,
        0,
    )?;
    assert_eq!(a.canonical_json_bytes()?, b.canonical_json_bytes()?);
    assert_ne!(a.fixture_fingerprint_u64, 0);
    Ok(())
}

#[test]
fn fixture_custom_track_count_rejects_zero_and_overflow() {
    let zero_res = generate_deterministic_stress_fixture_with_tracks(
        StressScenarioProfile::Commercial128TrackFullStudio,
        7,
        0,
    );
    assert!(matches!(
        zero_res,
        Err(ReleaseCertError::InvalidTrackCount { track_count: 0, .. })
    ));

    let over_res = generate_deterministic_stress_fixture_with_tracks(
        StressScenarioProfile::Commercial128TrackFullStudio,
        7,
        MAX_STRESS_TRACK_COUNT + 1,
    );
    assert!(matches!(
        over_res,
        Err(ReleaseCertError::InvalidTrackCount { .. })
    ));
}

#[test]
fn fixture_automation_points_have_monotonic_ticks_and_valid_ranges() -> Result<(), ReleaseCertError>
{
    let fixture = generate_deterministic_stress_fixture(
        StressScenarioProfile::Commercial128TrackFullStudio,
        777,
    )?;
    for track in &fixture.tracks {
        assert!(track.gain_db.is_finite());
        assert!(track.pan >= -1.0 && track.pan <= 1.0);
        for lane in &track.automation_lanes {
            let mut prev_tick: Option<u64> = None;
            for pt in &lane.points {
                if let Some(prev) = prev_tick {
                    assert!(pt.tick > prev);
                }
                prev_tick = Some(pt.tick);
                assert!(pt.value_norm >= 0.0 && pt.value_norm <= 1.0);
                assert!(pt.curve_tension >= -0.5 && pt.curve_tension <= 0.5);
            }
        }
    }
    Ok(())
}

#[test]
fn evaluate_sla_passes_all_five_healthy_scenarios() {
    let thresholds = ReleaseSlaThresholds::default();
    let samples: Vec<StressTelemetrySample> = StressScenarioProfile::ALL
        .iter()
        .map(|&profile| healthy_sample(profile))
        .collect();

    let report = evaluate_release_sla(&thresholds, &samples);
    assert_eq!(report.schema_version, RELEASE_CERT_SCHEMA_V1);
    assert_eq!(report.verdict, CertGateVerdict::CertifiedPass);
    assert!(report.is_release_certified());
    assert!(report.failed_reasons_zh.is_empty());
    assert_eq!(report.scenario_verdicts.len(), 5);
    assert!(report.verify_fingerprint());
}

#[test]
fn evaluate_sla_blocks_on_empty_samples_with_zh_reason() {
    let report = evaluate_release_sla(&ReleaseSlaThresholds::default(), &[]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(!report.is_release_certified());
    assert_eq!(report.failed_reasons_zh.len(), 1);
    assert!(report.failed_reasons_zh[0].contains("遥测样本"));
    assert!(report.verify_fingerprint());
}

#[test]
fn evaluate_sla_blocks_on_invalid_thresholds() {
    let thresholds = ReleaseSlaThresholds {
        max_rt_cpu_percent: -5.0,
        ..Default::default()
    };
    let samples = [healthy_sample(
        StressScenarioProfile::Commercial128TrackFullStudio,
    )];
    let report = evaluate_release_sla(&thresholds, &samples);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(!report.failed_reasons_zh.is_empty());
    assert!(report.failed_reasons_zh[0].contains("P0 阻断"));
}

#[test]
fn evaluate_sla_blocks_on_xrun_count_violation() {
    let mut sample = healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    sample.xrun_count = 1;
    let report = evaluate_release_sla(&ReleaseSlaThresholds::default(), &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(
        report
            .failed_reasons_zh
            .iter()
            .any(|r| r.contains("欠载丢帧"))
    );
}

#[test]
fn evaluate_sla_blocks_on_nan_inf_count_violation() {
    let mut sample = healthy_sample(StressScenarioProfile::DenseAutomationStorm);
    sample.nan_inf_count = 2;
    let report = evaluate_release_sla(&ReleaseSlaThresholds::default(), &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(
        report
            .failed_reasons_zh
            .iter()
            .any(|r| r.contains("NaN/Inf"))
    );
}

#[test]
fn evaluate_sla_blocks_on_rt_offline_abs_diff_violation() {
    let mut sample = healthy_sample(StressScenarioProfile::LongForm60MinMixdown);
    sample.rt_offline_max_abs_diff = 1.5e-6;
    let report = evaluate_release_sla(&ReleaseSlaThresholds::default(), &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(
        report
            .failed_reasons_zh
            .iter()
            .any(|r| r.contains("最大绝对误差"))
    );
}

#[test]
fn evaluate_sla_blocks_on_frame_primitives_cap_violation() {
    let mut sample = healthy_sample(StressScenarioProfile::MultiStudioSwitchTorture);
    sample.peak_frame_primitives = 2401;
    let report = evaluate_release_sla(&ReleaseSlaThresholds::default(), &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(
        report
            .failed_reasons_zh
            .iter()
            .any(|r| r.contains("单帧图元峰值"))
    );
}

#[test]
fn evaluate_sla_blocks_on_rt_cpu_violation() {
    let mut sample = healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    sample.rt_cpu_percent_p99 = 65.1;
    let report = evaluate_release_sla(&ReleaseSlaThresholds::default(), &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(
        report
            .failed_reasons_zh
            .iter()
            .any(|r| r.contains("CPU P99"))
    );
}

#[test]
fn evaluate_sla_blocks_on_peak_rss_violation() {
    let mut sample = healthy_sample(StressScenarioProfile::RapidUndoRedoThrash);
    sample.peak_rss_mib = 1025;
    let report = evaluate_release_sla(&ReleaseSlaThresholds::default(), &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(
        report
            .failed_reasons_zh
            .iter()
            .any(|r| r.contains("峰值内存占用"))
    );
}

#[test]
fn evaluate_sla_blocks_on_low_ui_fps_violation() {
    let mut sample = healthy_sample(StressScenarioProfile::MultiStudioSwitchTorture);
    sample.ui_fps_p01 = 59.9;
    let report = evaluate_release_sla(&ReleaseSlaThresholds::default(), &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(
        report
            .failed_reasons_zh
            .iter()
            .any(|r| r.contains("最低帧率"))
    );
}

#[test]
fn evaluate_sla_blocks_on_recovery_rto_violation() {
    let mut sample = healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    sample.recovery_rto_ms = 1501;
    let report = evaluate_release_sla(&ReleaseSlaThresholds::default(), &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(
        report
            .failed_reasons_zh
            .iter()
            .any(|r| r.contains("异常恢复耗时"))
    );
}

#[test]
fn evaluate_sla_blocks_on_non_finite_telemetry_values() {
    let mut sample = healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    sample.rt_cpu_percent_p99 = f32::NAN;
    let report = evaluate_release_sla(&ReleaseSlaThresholds::default(), &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(
        report
            .failed_reasons_zh
            .iter()
            .any(|r| r.contains("非有限数值"))
    );
}

#[test]
fn evaluate_sla_blocks_on_zero_golden_checksum() {
    let mut sample = healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    sample.golden_checksum_u64 = 0;
    let report = evaluate_release_sla(&ReleaseSlaThresholds::default(), &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(
        report
            .failed_reasons_zh
            .iter()
            .any(|r| r.contains("黄金校验和"))
    );
}

#[test]
fn evaluate_sla_blocks_on_insufficient_128_track_commercial_coverage() {
    let mut sample = healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    sample.track_count = 64;
    sample.automation_points_total = 4096;
    sample.active_studios_count = 8;
    let report = evaluate_release_sla(&ReleaseSlaThresholds::default(), &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert_eq!(report.failed_reasons_zh.len(), 3);
}

#[test]
fn evaluate_sla_emits_warning_degraded_near_thresholds() {
    let mut sample = healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    sample.rt_cpu_percent_p99 = 60.0;
    let report = evaluate_release_sla(&ReleaseSlaThresholds::default(), &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::WarningDegraded);
    assert!(!report.is_release_certified());
    assert!(report.failed_reasons_zh.is_empty());
    assert_eq!(
        report
            .scenario_verdicts
            .get(&StressScenarioProfile::Commercial128TrackFullStudio),
        Some(&CertGateVerdict::WarningDegraded)
    );
}

#[test]
fn evaluate_sla_is_order_independent_and_fingerprint_deterministic() {
    let thresholds = ReleaseSlaThresholds::default();
    let forward = vec![
        healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio),
        healthy_sample(StressScenarioProfile::DenseAutomationStorm),
        healthy_sample(StressScenarioProfile::LongForm60MinMixdown),
    ];
    let reversed = vec![
        healthy_sample(StressScenarioProfile::LongForm60MinMixdown),
        healthy_sample(StressScenarioProfile::DenseAutomationStorm),
        healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio),
    ];
    let report_a = evaluate_release_sla(&thresholds, &forward);
    let report_b = evaluate_release_sla(&thresholds, &reversed);
    assert_eq!(report_a, report_b);
    assert_eq!(
        report_a.summary_fingerprint_u64,
        report_b.summary_fingerprint_u64
    );
}

#[test]
fn persistence_roundtrip_via_extra_fields_and_project() -> Result<(), ReleaseCertError> {
    let thresholds = ReleaseSlaThresholds::default();
    let samples = [
        healthy_sample(StressScenarioProfile::Commercial128TrackFullStudio),
        healthy_sample(StressScenarioProfile::DenseAutomationStorm),
    ];
    let report = evaluate_release_sla(&thresholds, &samples);

    let mut extra_fields = BTreeMap::new();
    assert!(load_report_from_extra_fields(&extra_fields)?.is_none());
    save_report_to_extra_fields(&mut extra_fields, &report)?;
    assert!(extra_fields.contains_key(RELEASE_STRESS_CERT_EXT_KEY));

    let loaded = load_report_from_extra_fields(&extra_fields)?;
    assert_eq!(loaded, Some(report.clone()));

    let name = NonEmptyString::new("release-cert-test")
        .map_err(|err| ReleaseCertError::InvalidJson(err.to_string()))?;
    let bpm =
        BpmMilli::new(120_000).map_err(|err| ReleaseCertError::InvalidJson(err.to_string()))?;
    let sig = TimeSignature::new(4, BeatUnit::Quarter)
        .map_err(|err| ReleaseCertError::InvalidJson(err.to_string()))?;
    let mut project = Project::new(name, Timebase::new(bpm, sig));
    save_report_to_project(&mut project, &report)?;
    let loaded_from_project = load_report_from_project(&project)?;
    assert_eq!(loaded_from_project, Some(report));
    Ok(())
}

#[test]
fn persistence_detects_checksum_tampering_and_bad_schema_version() -> Result<(), ReleaseCertError> {
    let report = evaluate_release_sla(
        &ReleaseSlaThresholds::default(),
        &[healthy_sample(
            StressScenarioProfile::Commercial128TrackFullStudio,
        )],
    );
    let mut envelope = encode_report_envelope(&report)?;

    let mut tampered_checksum = envelope.clone();
    tampered_checksum.checksum_fnv1a ^= 1;
    assert!(matches!(
        decode_report_envelope(&tampered_checksum),
        Err(ReleaseCertError::ChecksumMismatch { .. })
    ));

    envelope.schema_version = RELEASE_CERT_SCHEMA_V1 + 1;
    assert!(matches!(
        decode_report_envelope(&envelope),
        Err(ReleaseCertError::UnsupportedSchemaVersion { .. })
    ));
    Ok(())
}

#[test]
fn persistence_detects_report_fingerprint_tampering_and_supports_remove()
-> Result<(), ReleaseCertError> {
    let mut report: ReleaseCertReport = evaluate_release_sla(
        &ReleaseSlaThresholds::default(),
        &[healthy_sample(
            StressScenarioProfile::Commercial128TrackFullStudio,
        )],
    );
    let mut extra_fields = BTreeMap::new();
    save_report_to_extra_fields(&mut extra_fields, &report)?;
    assert!(remove_report_from_extra_fields(&mut extra_fields));
    assert!(!remove_report_from_extra_fields(&mut extra_fields));

    report.summary_fingerprint_u64 ^= 0xFF;
    assert!(!report.verify_fingerprint());
    assert!(matches!(
        encode_report_envelope(&report),
        Err(ReleaseCertError::FingerprintMismatch { .. })
    ));

    let raw_payload = serde_json::to_string(&report)
        .map_err(|err| ReleaseCertError::InvalidJson(err.to_string()))?;
    let bad_fp_envelope = PersistedReleaseCertEnvelope {
        schema_version: RELEASE_CERT_SCHEMA_V1,
        checksum_fnv1a: crate::autosave::fnv1a_64(raw_payload.as_bytes()),
        payload_json: raw_payload,
    };
    assert!(matches!(
        decode_report_envelope(&bad_fp_envelope),
        Err(ReleaseCertError::FingerprintMismatch { .. })
    ));
    Ok(())
}
