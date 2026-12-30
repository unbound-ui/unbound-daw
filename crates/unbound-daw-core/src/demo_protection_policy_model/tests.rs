use std::collections::BTreeSet;

use super::{
    DemoGuardMode, DemoPolicyError, DemoProtectionPolicy, GuardWindowSpec,
    SILENCE_DROP_ATTENUATION_DB, build_guard_schedule, is_isrc_exempt, validate_policy,
};

fn base_policy(mode: DemoGuardMode) -> DemoProtectionPolicy {
    DemoProtectionPolicy {
        policy_id: String::from("策略测试编号"),
        mode,
        window: GuardWindowSpec {
            interval_ms: 10_000,
            duration_ms: 500,
            fade_ms: 25,
            level_dbfs: -18.0,
            beep_freq_hz: 1_000.0,
        },
        cutoff_limit_ms: None,
        whitelist_isrc: BTreeSet::new(),
    }
}

#[test]
fn periodic_beep_schedule_is_monotonic_and_bounded() {
    let policy = base_policy(DemoGuardMode::PeriodicBeep);
    let sample_rate = 48_000u32;
    let total_samples = u64::from(sample_rate) * 35;

    let result = build_guard_schedule(&policy, sample_rate, total_samples);
    assert!(result.is_ok());
    let segments = result.unwrap_or_default();
    assert_eq!(segments.len(), 3);

    let mut prev_end = 0u64;
    for seg in &segments {
        assert!(seg.start_sample >= prev_end);
        assert!(seg.start_sample < seg.end_sample);
        assert!(seg.end_sample <= total_samples);
        assert_eq!(seg.mode, DemoGuardMode::PeriodicBeep);
        assert!((seg.attenuation_db - (-18.0)).abs() < 1e-6);
        prev_end = seg.end_sample;
    }
}

#[test]
fn periodic_silence_drop_with_cutoff_truncates_and_appends_tail() {
    let mut policy = base_policy(DemoGuardMode::PeriodicSilenceDrop);
    policy.cutoff_limit_ms = Some(25_000);
    let sample_rate = 44_100u32;
    let total_samples = u64::from(sample_rate) * 40;

    let result = build_guard_schedule(&policy, sample_rate, total_samples);
    assert!(result.is_ok());
    let segments = result.unwrap_or_default();
    assert_eq!(segments.len(), 3);

    let mut prev_end = 0u64;
    for seg in &segments {
        assert!(seg.start_sample >= prev_end);
        assert!(seg.start_sample < seg.end_sample);
        assert!(seg.end_sample <= total_samples);
        assert!((seg.attenuation_db - SILENCE_DROP_ATTENUATION_DB).abs() < 1e-6);
        prev_end = seg.end_sample;
    }

    let Some(last) = segments.last() else {
        assert!(false);
        return;
    };
    assert_eq!(last.mode, DemoGuardMode::TailFadeCutoff);
    assert_eq!(last.start_sample, u64::from(sample_rate) * 25);
    assert_eq!(last.end_sample, total_samples);
}

#[test]
fn periodic_window_clamped_exactly_at_cutoff_boundary() {
    let mut policy = base_policy(DemoGuardMode::WhiteNoiseBurst);
    policy.window.interval_ms = 10_000;
    policy.window.duration_ms = 2_000;
    policy.cutoff_limit_ms = Some(10_500);
    let sample_rate = 48_000u32;
    let total_samples = u64::from(sample_rate) * 20;

    let result = build_guard_schedule(&policy, sample_rate, total_samples);
    assert!(result.is_ok());
    let segments = result.unwrap_or_default();
    assert_eq!(segments.len(), 2);

    assert_eq!(segments[0].start_sample, 480_000);
    assert_eq!(segments[0].end_sample, 504_000);
    assert_eq!(segments[0].mode, DemoGuardMode::WhiteNoiseBurst);

    assert_eq!(segments[1].start_sample, 504_000);
    assert_eq!(segments[1].end_sample, total_samples);
    assert_eq!(segments[1].mode, DemoGuardMode::TailFadeCutoff);
}

#[test]
fn tail_fade_cutoff_handles_shorter_and_longer_audio() {
    let mut policy = base_policy(DemoGuardMode::TailFadeCutoff);
    policy.window.interval_ms = 0;
    policy.window.duration_ms = 1_000;
    policy.cutoff_limit_ms = Some(30_000);
    let sample_rate = 48_000u32;

    let short = build_guard_schedule(&policy, sample_rate, u64::from(sample_rate) * 20);
    assert!(short.is_ok());
    assert!(short.unwrap_or_default().is_empty());

    let long = build_guard_schedule(&policy, sample_rate, u64::from(sample_rate) * 45);
    assert!(long.is_ok());
    let segments = long.unwrap_or_default();
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].start_sample, u64::from(sample_rate) * 29);
    assert_eq!(segments[0].end_sample, u64::from(sample_rate) * 45);
    assert_eq!(segments[0].mode, DemoGuardMode::TailFadeCutoff);
}

#[test]
fn whitelist_isrc_is_100_percent_exempt_with_normalization() {
    let mut policy = base_policy(DemoGuardMode::PeriodicBeep);
    let entries = ["CN-A01-26-00001", "usrc17607839", " JP-XYZ-25-12345 "];
    for entry in entries {
        policy.whitelist_isrc.insert(String::from(entry));
    }

    assert!(is_isrc_exempt(&policy, "CNA012600001"));
    assert!(is_isrc_exempt(&policy, "cn-a01-26-00001"));
    assert!(is_isrc_exempt(&policy, "US-RC1-76-07839"));
    assert!(is_isrc_exempt(&policy, "jpxyz2512345"));
    assert!(!is_isrc_exempt(&policy, "CN-A01-26-00002"));
    assert!(!is_isrc_exempt(&policy, ""));
    assert!(!is_isrc_exempt(&policy, "   -   "));
}

#[test]
fn invalid_parameters_are_rejected() {
    let mut bad_interval = base_policy(DemoGuardMode::PeriodicBeep);
    bad_interval.window.interval_ms = 500;
    assert_eq!(
        validate_policy(&bad_interval),
        Err(DemoPolicyError::InvalidIntervalMs)
    );

    let mut bad_duration = base_policy(DemoGuardMode::PeriodicBeep);
    bad_duration.window.duration_ms = 20;
    assert_eq!(
        validate_policy(&bad_duration),
        Err(DemoPolicyError::InvalidDurationMs)
    );

    let mut overlap_duration = base_policy(DemoGuardMode::PeriodicBeep);
    overlap_duration.window.duration_ms = overlap_duration.window.interval_ms;
    assert_eq!(
        validate_policy(&overlap_duration),
        Err(DemoPolicyError::InvalidDurationMs)
    );

    let mut bad_fade = base_policy(DemoGuardMode::PeriodicBeep);
    bad_fade.window.duration_ms = 100;
    bad_fade.window.fade_ms = 150;
    assert_eq!(
        validate_policy(&bad_fade),
        Err(DemoPolicyError::InvalidDurationMs)
    );

    let mut bad_level_low = base_policy(DemoGuardMode::PeriodicBeep);
    bad_level_low.window.level_dbfs = -72.0;
    assert_eq!(
        validate_policy(&bad_level_low),
        Err(DemoPolicyError::LevelOutOfRange)
    );

    let mut bad_level_nan = base_policy(DemoGuardMode::PeriodicBeep);
    bad_level_nan.window.level_dbfs = f32::NAN;
    assert_eq!(
        validate_policy(&bad_level_nan),
        Err(DemoPolicyError::LevelOutOfRange)
    );

    let mut short_cutoff = base_policy(DemoGuardMode::PeriodicBeep);
    short_cutoff.cutoff_limit_ms = Some(2_000);
    assert_eq!(
        validate_policy(&short_cutoff),
        Err(DemoPolicyError::CutoffTooShort)
    );

    let missing_cutoff = base_policy(DemoGuardMode::TailFadeCutoff);
    assert_eq!(
        validate_policy(&missing_cutoff),
        Err(DemoPolicyError::CutoffTooShort)
    );
}

#[test]
fn zero_rate_or_zero_samples_returns_empty_schedule() {
    let policy = base_policy(DemoGuardMode::PeriodicBeep);
    assert_eq!(build_guard_schedule(&policy, 0, 48_000), Ok(Vec::new()));
    assert_eq!(build_guard_schedule(&policy, 48_000, 0), Ok(Vec::new()));
}
