use std::collections::BTreeSet;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::release_stress_harness::{
    ALL_STRESS_SCENARIO_PROFILES, CERT_ACTIVE_STUDIO_COUNT, CERT_MIN_AUTOMATION_POINTS,
    CERT_TARGET_TRACK_COUNT, CertGateVerdict, RELEASE_CERT_SCHEMA_V1, RELEASE_STRESS_CERT_EXT_KEY,
    ReleaseCertError, ReleaseSlaThresholds, StressScenarioProfile, StressTelemetrySample,
    evaluate_release_sla, generate_deterministic_stress_fixture, load_release_cert_report,
    remove_release_cert_report, save_release_cert_report,
};
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_nominal_sample(profile: StressScenarioProfile) -> StressTelemetrySample {
    StressTelemetrySample {
        profile,
        track_count: 128,
        automation_points_total: 8192,
        active_studios_count: 12,
        rt_cpu_percent_p99: 42.5,
        peak_rss_mib: 680,
        ui_fps_p01: 72.0,
        peak_frame_primitives: 1850,
        rt_offline_max_abs_diff: 2.5e-7,
        recovery_rto_ms: 420,
        xrun_count: 0,
        nan_inf_count: 0,
        golden_checksum_u64: 0xA1B2_C3D4_E5F6_0718,
    }
}

fn make_test_project() -> Result<Project, String> {
    let name = NonEmptyString::new("发布压力认证工程").map_err(|err| err.to_string())?;
    let bpm = BpmMilli::new(120_000).map_err(|err| err.to_string())?;
    let sig = TimeSignature::new(4, BeatUnit::Quarter).map_err(|err| err.to_string())?;
    Ok(Project::new(name, Timebase::new(bpm, sig)))
}

#[test]
fn commercial_128_track_fixture_meets_scale_invariants() -> Result<(), ReleaseCertError> {
    let fixture = generate_deterministic_stress_fixture(
        StressScenarioProfile::Commercial128TrackFullStudio,
        0x2026_0001,
    )?;
    assert_eq!(fixture.schema_version, RELEASE_CERT_SCHEMA_V1);
    assert_eq!(fixture.tracks.len(), CERT_TARGET_TRACK_COUNT);
    assert!(
        usize::try_from(fixture.total_automation_points).unwrap_or(0) >= CERT_MIN_AUTOMATION_POINTS
    );
    assert_eq!(fixture.active_studios.len(), CERT_ACTIVE_STUDIO_COUNT);
    assert!(fixture.active_studios.iter().all(|studio| studio.active));
    let total_assigned_tracks: usize = fixture
        .active_studios
        .iter()
        .map(|studio| usize::from(studio.assigned_track_count))
        .sum();
    assert_eq!(total_assigned_tracks, CERT_TARGET_TRACK_COUNT);
    assert!(fixture.verify_digest()?);
    Ok(())
}

#[test]
fn commercial_128_track_fixture_is_byte_deterministic_for_same_seed() -> Result<(), ReleaseCertError>
{
    let first = generate_deterministic_stress_fixture(
        StressScenarioProfile::Commercial128TrackFullStudio,
        42_424_242,
    )?;
    let second = generate_deterministic_stress_fixture(
        StressScenarioProfile::Commercial128TrackFullStudio,
        42_424_242,
    )?;
    assert_eq!(first, second);
    assert_eq!(
        first.deterministic_digest_u64,
        second.deterministic_digest_u64
    );
    assert_eq!(
        first.to_canonical_json_bytes()?,
        second.to_canonical_json_bytes()?
    );
    Ok(())
}

#[test]
fn different_seeds_produce_distinct_fixture_digests() -> Result<(), ReleaseCertError> {
    let first = generate_deterministic_stress_fixture(
        StressScenarioProfile::Commercial128TrackFullStudio,
        1,
    )?;
    let second = generate_deterministic_stress_fixture(
        StressScenarioProfile::Commercial128TrackFullStudio,
        2,
    )?;
    assert_ne!(
        first.deterministic_digest_u64,
        second.deterministic_digest_u64
    );
    assert_ne!(
        first.to_canonical_json_bytes()?,
        second.to_canonical_json_bytes()?
    );
    Ok(())
}

#[test]
fn all_five_scenario_profiles_generate_valid_fixtures() -> Result<(), ReleaseCertError> {
    let mut digests = BTreeSet::new();
    for profile in ALL_STRESS_SCENARIO_PROFILES {
        let fixture = generate_deterministic_stress_fixture(profile, 0xCAFE_BABE)?;
        assert_eq!(fixture.profile, profile);
        assert_eq!(fixture.tracks.len(), CERT_TARGET_TRACK_COUNT);
        assert!(
            usize::try_from(fixture.total_automation_points).unwrap_or(0)
                >= CERT_MIN_AUTOMATION_POINTS
        );
        assert_eq!(fixture.active_studios.len(), CERT_ACTIVE_STUDIO_COUNT);
        assert!(fixture.verify_digest()?);
        assert!(digests.insert(fixture.deterministic_digest_u64));
    }
    assert_eq!(digests.len(), ALL_STRESS_SCENARIO_PROFILES.len());
    Ok(())
}

#[test]
fn dense_automation_storm_generates_16384_points() -> Result<(), ReleaseCertError> {
    let fixture =
        generate_deterministic_stress_fixture(StressScenarioProfile::DenseAutomationStorm, 99)?;
    assert_eq!(fixture.total_automation_points, 16_384);
    assert_eq!(fixture.automation_lanes.len(), CERT_TARGET_TRACK_COUNT);
    Ok(())
}

#[test]
fn long_form_60min_mixdown_has_1800_bars() -> Result<(), ReleaseCertError> {
    let fixture =
        generate_deterministic_stress_fixture(StressScenarioProfile::LongForm60MinMixdown, 777)?;
    assert_eq!(fixture.duration_bars, 1800);
    assert_eq!(fixture.bpm_milli, 120_000);
    assert_eq!(fixture.total_automation_points, 12_288);
    Ok(())
}

#[test]
fn rapid_undo_redo_thrash_has_high_operation_count() -> Result<(), ReleaseCertError> {
    let fixture =
        generate_deterministic_stress_fixture(StressScenarioProfile::RapidUndoRedoThrash, 512)?;
    assert_eq!(fixture.undo_redo_operations, 1024);
    Ok(())
}

#[test]
fn multi_studio_switch_torture_covers_all_12_studios() -> Result<(), ReleaseCertError> {
    let fixture = generate_deterministic_stress_fixture(
        StressScenarioProfile::MultiStudioSwitchTorture,
        888,
    )?;
    assert_eq!(fixture.studio_switch_sequence.len(), 96);
    let unique_studios: BTreeSet<&str> = fixture
        .studio_switch_sequence
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(unique_studios.len(), CERT_ACTIVE_STUDIO_COUNT);
    Ok(())
}

#[test]
fn automation_points_are_strictly_monotonic_in_tick_per_lane() -> Result<(), ReleaseCertError> {
    let fixture =
        generate_deterministic_stress_fixture(StressScenarioProfile::DenseAutomationStorm, 2026)?;
    for lane in &fixture.automation_lanes {
        for window in lane.points.windows(2) {
            assert!(window[1].tick > window[0].tick);
        }
    }
    Ok(())
}

#[test]
fn fixture_digest_verification_detects_tampering() -> Result<(), ReleaseCertError> {
    let mut fixture = generate_deterministic_stress_fixture(
        StressScenarioProfile::Commercial128TrackFullStudio,
        12345,
    )?;
    assert!(fixture.verify_digest()?);
    if let Some(first_track) = fixture.tracks.first_mut() {
        first_track.muted = true;
    }
    assert!(!fixture.verify_digest()?);
    Ok(())
}

#[test]
fn default_release_sla_thresholds_match_commercial_baseline() -> Result<(), ReleaseCertError> {
    let baseline = ReleaseSlaThresholds::default();
    assert!((baseline.max_rt_cpu_percent - 65.0).abs() <= f32::EPSILON);
    assert_eq!(baseline.max_rss_mib, 1024);
    assert!((baseline.min_ui_fps - 60.0).abs() <= f32::EPSILON);
    assert_eq!(baseline.max_frame_primitives, 2400);
    assert!((baseline.max_rt_offline_abs_diff - 1e-6).abs() <= f64::EPSILON);
    assert_eq!(baseline.max_recovery_rto_ms, 1500);
    assert_eq!(baseline.max_xrun_count, 0);
    assert_eq!(baseline.max_nan_inf_count, 0);
    baseline.validate()?;
    Ok(())
}

#[test]
fn threshold_validation_rejects_invalid_values() {
    let bad_cpu = ReleaseSlaThresholds {
        max_rt_cpu_percent: f32::NAN,
        ..ReleaseSlaThresholds::default()
    };
    assert!(matches!(
        bad_cpu.validate(),
        Err(ReleaseCertError::InvalidThreshold { .. })
    ));

    let bad_rss = ReleaseSlaThresholds {
        max_rss_mib: 0,
        ..ReleaseSlaThresholds::default()
    };
    assert!(matches!(
        bad_rss.validate(),
        Err(ReleaseCertError::InvalidThreshold { .. })
    ));

    let bad_fps = ReleaseSlaThresholds {
        min_ui_fps: 0.0,
        ..ReleaseSlaThresholds::default()
    };
    assert!(matches!(
        bad_fps.validate(),
        Err(ReleaseCertError::InvalidThreshold { .. })
    ));

    let bad_diff = ReleaseSlaThresholds {
        max_rt_offline_abs_diff: -1e-7,
        ..ReleaseSlaThresholds::default()
    };
    assert!(matches!(
        bad_diff.validate(),
        Err(ReleaseCertError::InvalidThreshold { .. })
    ));
}

#[test]
fn evaluator_certifies_pass_for_all_nominal_samples() {
    let thresholds = ReleaseSlaThresholds::default();
    let samples: Vec<StressTelemetrySample> = ALL_STRESS_SCENARIO_PROFILES
        .iter()
        .copied()
        .map(make_nominal_sample)
        .collect();
    let report = evaluate_release_sla(&thresholds, &samples);
    assert_eq!(report.schema_version, RELEASE_CERT_SCHEMA_V1);
    assert_eq!(report.verdict, CertGateVerdict::CertifiedPass);
    assert!(report.is_certified_pass());
    assert!(!report.is_blocking());
    assert!(report.failed_reasons_zh.is_empty());
    assert_eq!(
        report.scenario_verdicts.len(),
        ALL_STRESS_SCENARIO_PROFILES.len()
    );
    assert!(report.verify_fingerprint());
}

#[test]
fn evaluator_blocks_on_xrun_count_above_zero() {
    let thresholds = ReleaseSlaThresholds::default();
    let mut sample = make_nominal_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    sample.xrun_count = 1;
    let report = evaluate_release_sla(&thresholds, &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(report.is_blocking());
    assert_eq!(report.failed_reasons_zh.len(), 1);
    assert!(report.failed_reasons_zh[0].contains("欠载丢帧"));
}

#[test]
fn evaluator_blocks_on_nan_inf_count_above_zero() {
    let thresholds = ReleaseSlaThresholds::default();
    let mut sample = make_nominal_sample(StressScenarioProfile::DenseAutomationStorm);
    sample.nan_inf_count = 2;
    let report = evaluate_release_sla(&thresholds, &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(report.failed_reasons_zh[0].contains("非数值或无穷大"));
}

#[test]
fn evaluator_blocks_on_rt_offline_abs_diff_above_1e_6() {
    let thresholds = ReleaseSlaThresholds::default();
    let mut sample = make_nominal_sample(StressScenarioProfile::LongForm60MinMixdown);
    sample.rt_offline_max_abs_diff = 1.5e-6;
    let report = evaluate_release_sla(&thresholds, &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(report.failed_reasons_zh[0].contains("实时与离线回放误差超标"));
}

#[test]
fn evaluator_blocks_on_peak_frame_primitives_above_2400() {
    let thresholds = ReleaseSlaThresholds::default();
    let mut sample = make_nominal_sample(StressScenarioProfile::MultiStudioSwitchTorture);
    sample.peak_frame_primitives = 2401;
    let report = evaluate_release_sla(&thresholds, &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(report.failed_reasons_zh[0].contains("单帧界面图元数量超限"));
}

#[test]
fn evaluator_blocks_on_rt_cpu_percent_above_65() {
    let thresholds = ReleaseSlaThresholds::default();
    let mut sample = make_nominal_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    sample.rt_cpu_percent_p99 = 65.1;
    let report = evaluate_release_sla(&thresholds, &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(report.failed_reasons_zh[0].contains("处理器负载 P99 超标"));
}

#[test]
fn evaluator_blocks_on_peak_rss_mib_above_1024() {
    let thresholds = ReleaseSlaThresholds::default();
    let mut sample = make_nominal_sample(StressScenarioProfile::LongForm60MinMixdown);
    sample.peak_rss_mib = 1025;
    let report = evaluate_release_sla(&thresholds, &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(report.failed_reasons_zh[0].contains("峰值内存占用超标"));
}

#[test]
fn evaluator_blocks_on_ui_fps_below_60() {
    let thresholds = ReleaseSlaThresholds::default();
    let mut sample = make_nominal_sample(StressScenarioProfile::MultiStudioSwitchTorture);
    sample.ui_fps_p01 = 59.5;
    let report = evaluate_release_sla(&thresholds, &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(report.failed_reasons_zh[0].contains("界面最低帧率 P01 不达标"));
}

#[test]
fn evaluator_blocks_on_recovery_rto_above_1500ms() {
    let thresholds = ReleaseSlaThresholds::default();
    let mut sample = make_nominal_sample(StressScenarioProfile::RapidUndoRedoThrash);
    sample.recovery_rto_ms = 1501;
    let report = evaluate_release_sla(&thresholds, &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(report.failed_reasons_zh[0].contains("异常崩溃恢复耗时超标"));
}

#[test]
fn evaluator_blocks_on_non_finite_sample_metrics() {
    let thresholds = ReleaseSlaThresholds::default();
    let mut sample = make_nominal_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    sample.rt_cpu_percent_p99 = f32::INFINITY;
    sample.rt_offline_max_abs_diff = f64::NAN;
    let report = evaluate_release_sla(&thresholds, &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert_eq!(report.failed_reasons_zh.len(), 2);
}

#[test]
fn evaluator_blocks_on_empty_samples() {
    let thresholds = ReleaseSlaThresholds::default();
    let report = evaluate_release_sla(&thresholds, &[]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(report.scenario_verdicts.is_empty());
    assert_eq!(report.failed_reasons_zh.len(), 1);
    assert!(report.failed_reasons_zh[0].contains("缺少压力测试遥测样本"));
    assert!(report.verify_fingerprint());
}

#[test]
fn evaluator_blocks_on_invalid_thresholds() {
    let thresholds = ReleaseSlaThresholds {
        max_frame_primitives: 0,
        ..ReleaseSlaThresholds::default()
    };
    let sample = make_nominal_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    let report = evaluate_release_sla(&thresholds, &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert!(report.failed_reasons_zh[0].contains("发布门禁阈值配置无效"));
    assert!(report.verify_fingerprint());
}

#[test]
fn evaluator_reports_warning_degraded_near_sla_headroom() {
    let thresholds = ReleaseSlaThresholds::default();
    let mut sample = make_nominal_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    sample.rt_cpu_percent_p99 = 61.0;
    let report = evaluate_release_sla(&thresholds, &[sample]);
    assert_eq!(report.verdict, CertGateVerdict::WarningDegraded);
    assert_eq!(
        report
            .scenario_verdicts
            .get(&StressScenarioProfile::Commercial128TrackFullStudio),
        Some(&CertGateVerdict::WarningDegraded)
    );
    assert!(report.failed_reasons_zh.is_empty());
    assert!(report.verify_fingerprint());
}

#[test]
fn evaluator_combines_duplicate_profile_samples_conservatively() {
    let thresholds = ReleaseSlaThresholds::default();
    let passing = make_nominal_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    let mut failing = make_nominal_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    failing.xrun_count = 3;
    let report = evaluate_release_sla(&thresholds, &[passing, failing]);
    assert_eq!(report.verdict, CertGateVerdict::FailedBlocking);
    assert_eq!(
        report
            .scenario_verdicts
            .get(&StressScenarioProfile::Commercial128TrackFullStudio),
        Some(&CertGateVerdict::FailedBlocking)
    );
}

#[test]
fn evaluator_report_fingerprint_is_deterministic_and_verifiable() {
    let thresholds = ReleaseSlaThresholds::default();
    let sample = make_nominal_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    let first = evaluate_release_sla(&thresholds, std::slice::from_ref(&sample));
    let second = evaluate_release_sla(&thresholds, std::slice::from_ref(&sample));
    assert_eq!(first, second);
    assert_eq!(
        first.summary_fingerprint_u64,
        second.summary_fingerprint_u64
    );
    assert!(first.verify_fingerprint());

    let mut tampered = first;
    tampered.verdict = CertGateVerdict::FailedBlocking;
    assert!(!tampered.verify_fingerprint());
}

#[test]
fn persistence_roundtrip_via_project_extra_fields() -> Result<(), String> {
    let mut project = make_test_project()?;
    let thresholds = ReleaseSlaThresholds::default();
    let samples: Vec<StressTelemetrySample> = ALL_STRESS_SCENARIO_PROFILES
        .iter()
        .copied()
        .map(make_nominal_sample)
        .collect();
    let report = evaluate_release_sla(&thresholds, &samples);

    save_release_cert_report(&mut project, &report).map_err(|err| err.to_string())?;
    assert!(
        project
            .extra_fields
            .contains_key(RELEASE_STRESS_CERT_EXT_KEY)
    );

    let loaded = load_release_cert_report(&project).map_err(|err| err.to_string())?;
    assert_eq!(loaded, Some(report));
    Ok(())
}

#[test]
fn persistence_returns_none_when_key_missing() -> Result<(), String> {
    let project = make_test_project()?;
    let loaded = load_release_cert_report(&project).map_err(|err| err.to_string())?;
    assert_eq!(loaded, None);
    Ok(())
}

#[test]
fn persistence_rejects_tampered_checksum_payload() -> Result<(), String> {
    let mut project = make_test_project()?;
    let thresholds = ReleaseSlaThresholds::default();
    let sample = make_nominal_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    let report = evaluate_release_sla(&thresholds, &[sample]);
    save_release_cert_report(&mut project, &report).map_err(|err| err.to_string())?;

    if let Some(entry) = project.extra_fields.get_mut(RELEASE_STRESS_CERT_EXT_KEY)
        && let Some(obj) = entry.as_object_mut()
    {
        obj.insert("fnv1a_64".to_owned(), serde_json::json!(12345_u64));
    }

    let result = load_release_cert_report(&project);
    assert!(matches!(
        result,
        Err(ReleaseCertError::IntegrityMismatch { .. })
    ));
    Ok(())
}

#[test]
fn persistence_rejects_unsupported_schema_version() -> Result<(), String> {
    let mut project = make_test_project()?;
    let thresholds = ReleaseSlaThresholds::default();
    let sample = make_nominal_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    let report = evaluate_release_sla(&thresholds, &[sample]);
    save_release_cert_report(&mut project, &report).map_err(|err| err.to_string())?;

    if let Some(entry) = project.extra_fields.get_mut(RELEASE_STRESS_CERT_EXT_KEY)
        && let Some(obj) = entry.as_object_mut()
    {
        obj.insert("schema_version".to_owned(), serde_json::json!(99_u32));
    }

    let result = load_release_cert_report(&project);
    assert!(matches!(
        result,
        Err(ReleaseCertError::UnsupportedSchemaVersion {
            found: 99,
            expected: RELEASE_CERT_SCHEMA_V1
        })
    ));
    Ok(())
}

#[test]
fn persistence_remove_clears_extension_key() -> Result<(), String> {
    let mut project = make_test_project()?;
    let thresholds = ReleaseSlaThresholds::default();
    let sample = make_nominal_sample(StressScenarioProfile::Commercial128TrackFullStudio);
    let report = evaluate_release_sla(&thresholds, &[sample]);
    save_release_cert_report(&mut project, &report).map_err(|err| err.to_string())?;

    assert!(remove_release_cert_report(&mut project));
    assert!(!remove_release_cert_report(&mut project));
    assert_eq!(
        load_release_cert_report(&project).map_err(|err| err.to_string())?,
        None
    );
    Ok(())
}
