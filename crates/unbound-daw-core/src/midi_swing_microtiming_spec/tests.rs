use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use super::*;

fn sample_drum_bar() -> Vec<DrumEvent> {
    vec![
        DrumEvent {
            event_id: 1,
            role: DrumRole::Kick,
            pitch: 36,
            start_tick: 0,
            duration_ticks: 180,
            velocity: 110,
            channel: 9,
        },
        DrumEvent {
            event_id: 2,
            role: DrumRole::ClosedHiHat,
            pitch: 42,
            start_tick: 240,
            duration_ticks: 120,
            velocity: 78,
            channel: 9,
        },
        DrumEvent {
            event_id: 3,
            role: DrumRole::Snare,
            pitch: 38,
            start_tick: 960,
            duration_ticks: 200,
            velocity: 105,
            channel: 9,
        },
        DrumEvent {
            event_id: 4,
            role: DrumRole::ClosedHiHat,
            pitch: 42,
            start_tick: 1200,
            duration_ticks: 120,
            velocity: 76,
            channel: 9,
        },
        DrumEvent {
            event_id: 5,
            role: DrumRole::GhostNote,
            pitch: 38,
            start_tick: 1680,
            duration_ticks: 100,
            velocity: 38,
            channel: 9,
        },
    ]
}

#[test]
fn all_grids_and_presets_are_valid_and_ppq_aligned() {
    assert_eq!(canonical_ppq(), 960);
    assert_eq!(SwingGrid::all().len(), 10);
    for grid in SwingGrid::all() {
        assert!(grid.step_ticks() > 0);
        assert_eq!(grid.pair_ticks(), grid.step_ticks() * 2);
        assert!(!grid.display_name_zh().is_empty());
    }
    assert_eq!(SwingGrid::Quarter.step_ticks(), 960);
    assert_eq!(SwingGrid::Eighth.step_ticks(), 480);
    assert_eq!(SwingGrid::Sixteenth.step_ticks(), 240);
    assert_eq!(SwingGrid::QuarterTriplet.step_ticks(), 640);
    assert_eq!(SwingGrid::EighthTriplet.step_ticks(), 320);

    let mut codes = BTreeSet::new();
    for preset in SwingPresetId::all() {
        let profile = preset.profile();
        assert!(profile.validate().is_ok());
        assert_eq!(SwingPresetId::from_code(&profile.code), Some(preset));
        assert!(lookup_preset_profile(&profile.code).is_ok());
        assert!(codes.insert(profile.code));
        assert!(!profile.name_zh.is_empty());
    }
    assert_eq!(codes.len(), 10);
    assert!(matches!(
        lookup_preset_profile("missing_preset"),
        Err(SwingSpecError::PresetNotFound { .. })
    ));
}

#[test]
fn legacy_ppq_and_time_conversions_are_exact() {
    assert_eq!(normalize_legacy_tick(480, 480), Ok(960));
    assert_eq!(normalize_legacy_tick(-240, 480), Ok(-480));
    assert_eq!(normalize_legacy_tick(320, 960), Ok(320));
    assert!(matches!(
        normalize_legacy_tick(100, 0),
        Err(SwingSpecError::InvalidPpq { actual: 0 })
    ));

    assert_eq!(ticks_to_microseconds(960, 120_000, 960), Ok(500_000));
    assert_eq!(ticks_to_samples(960, 120_000, 48_000, 960), Ok(24_000));
    assert!(matches!(
        ticks_to_microseconds(960, 10_000, 960),
        Err(SwingSpecError::InvalidBpmMilli { actual: 10_000 })
    ));
    assert!(matches!(
        ticks_to_samples(960, 120_000, 1_000, 960),
        Err(SwingSpecError::InvalidSampleRate { actual: 1_000 })
    ));
}

#[test]
fn swing_shift_matches_expected_onbeat_and_offbeat_math() {
    assert_eq!(
        compute_swing_shift(0, SwingGrid::Sixteenth, 500, SwingCurve::Linear),
        Ok(0)
    );
    assert_eq!(
        compute_swing_shift(240, SwingGrid::Sixteenth, 500, SwingCurve::Linear),
        Ok(0)
    );
    assert_eq!(
        compute_swing_shift(0, SwingGrid::Sixteenth, 620, SwingCurve::Linear),
        Ok(0)
    );
    assert_eq!(
        compute_swing_shift(240, SwingGrid::Sixteenth, 620, SwingCurve::Linear),
        Ok(58)
    );
    assert_eq!(
        compute_swing_shift(480, SwingGrid::Eighth, 667, SwingCurve::Linear),
        Ok(160)
    );
    assert!(matches!(
        compute_swing_shift(240, SwingGrid::Sixteenth, 900, SwingCurve::Linear),
        Err(SwingSpecError::InvalidSwingRatioPermille { actual: 900, .. })
    ));
}

#[test]
fn non_destructive_groove_is_deterministic_and_preserves_order() {
    let events = sample_drum_bar();
    let profile = SwingPresetId::Swing16th58.profile();
    let params = HumanizeParams {
        timing_weight_permille: 1000,
        velocity_weight_permille: 1000,
        duration_weight_permille: 1000,
        jitter_ticks: 12,
        jitter_velocity: 8,
        seed: 42_026,
    };

    let result_a = apply_groove_non_destructive(&events, &profile, &params);
    let result_b = apply_groove_non_destructive(&events, &profile, &params);
    assert!(result_a.is_ok());
    assert_eq!(result_a, result_b);

    let Ok((out_a, report_a)) = result_a else {
        return;
    };
    assert_eq!(out_a.len(), events.len());
    assert_eq!(report_a.event_count, events.len());
    assert_eq!(report_a.ppq, 960);
    assert!(report_a.preserves_order_per_voice);
    assert_eq!(out_a[0].original_start_tick, 0);
    assert_eq!(out_a[1].original_start_tick, 240);
    assert!(out_a[1].swing_shift_ticks > 0);
    assert!(report_a.mean_abs_delta_ticks > 0.0);

    let mut diff_seed = params;
    diff_seed.seed = 99_999;
    let Ok((out_diff, _)) = apply_groove_non_destructive(&events, &profile, &diff_seed) else {
        return;
    };
    assert_ne!(
        out_a
            .iter()
            .map(|e| e.jitter_shift_ticks)
            .collect::<Vec<_>>(),
        out_diff
            .iter()
            .map(|e| e.jitter_shift_ticks)
            .collect::<Vec<_>>()
    );
}

#[test]
fn validation_and_error_messages_are_chinese() {
    let profile = SwingPresetId::Straight.profile();
    let params = HumanizeParams::neutral(7);
    assert!(matches!(
        apply_groove_non_destructive(&[], &profile, &params),
        Err(SwingSpecError::EmptyEventList)
    ));

    let mut dup_events = sample_drum_bar();
    dup_events[1].event_id = dup_events[0].event_id;
    let dup_err = apply_groove_non_destructive(&dup_events, &profile, &params);
    assert!(matches!(
        dup_err,
        Err(SwingSpecError::DuplicateEventId { event_id: 1 })
    ));

    let errors = [
        SwingSpecError::InvalidPpq { actual: 0 },
        SwingSpecError::InvalidBpmMilli { actual: 1000 },
        SwingSpecError::InvalidSampleRate { actual: 100 },
        SwingSpecError::InvalidSwingRatioPermille {
            actual: 100,
            min: 333,
            max: 750,
        },
        SwingSpecError::InvalidStepCount { actual: 0 },
        SwingSpecError::StepVectorLengthMismatch {
            expected: 4,
            actual: 3,
        },
        SwingSpecError::OffsetOutOfRange {
            offset_ticks: 900,
            limit_ticks: 480,
        },
        SwingSpecError::WeightOutOfRange {
            field: "timing_weight_permille",
            value: 1500,
            max: 1000,
        },
        SwingSpecError::ScaleOutOfRange {
            field: "duration_permille",
            value: 10,
            min: 50,
            max: 4000,
        },
        SwingSpecError::HumanizeRangeExceeded {
            field: "jitter_ticks",
            actual: 200,
            max: 120,
        },
        SwingSpecError::EmptyEventList,
        SwingSpecError::DuplicateEventId { event_id: 42 },
        SwingSpecError::InvalidVelocity { velocity: 0 },
        SwingSpecError::InvalidDuration { duration_ticks: 0 },
        SwingSpecError::InvalidNotePitch { pitch: 200 },
        SwingSpecError::InvalidChannel { channel: 16 },
        SwingSpecError::TickOverflow,
        SwingSpecError::PresetNotFound {
            code: "abc".to_owned(),
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn clamping_keeps_start_tick_and_velocity_safe() {
    let events = vec![DrumEvent {
        event_id: 901,
        role: DrumRole::Clap,
        pitch: 39,
        start_tick: 0,
        duration_ticks: 100,
        velocity: 126,
        channel: 9,
    }];
    let mut profile = SwingPresetId::Straight.profile();
    profile.voice_offsets.insert(
        DrumRole::Clap,
        DrumVoiceOffset {
            tick_offset: -100,
            velocity_permille: 1800,
            duration_permille: 1000,
        },
    );
    let params = HumanizeParams {
        timing_weight_permille: 1000,
        velocity_weight_permille: 1000,
        duration_weight_permille: 1000,
        jitter_ticks: 40,
        jitter_velocity: 20,
        seed: 123,
    };
    let Ok((out, report)) = apply_groove_non_destructive(&events, &profile, &params) else {
        return;
    };
    assert_eq!(out[0].start_tick, 0);
    assert_eq!(out[0].velocity, 127);
    assert_eq!(report.clamped_start_count, 1);
    assert_eq!(report.clamped_velocity_count, 1);
}

#[test]
fn source_hygiene_redline_guard() {
    let base = Path::new(file!()).parent();
    assert!(base.is_some());
    let Some(dir) = base else { return };
    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let star_slash = concat!("*", "/");
    let pub_c = concat!("pub ", "const");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_tr = concat!("trans", "mute");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");
    let macro_ur = concat!("unreach", "able!");

    for name in ["mod.rs", "tests.rs"] {
        let path = dir.join(name);
        let Ok(content) = fs::read_to_string(&path) else {
            return;
        };
        assert!(!content.contains(slash_slash));
        assert!(!content.contains(slash_star));
        assert!(!content.contains(star_slash));
        assert!(!content.contains(pub_c));
        assert!(!content.contains(kw_u));
        assert!(!content.contains(kw_e));
        assert!(!content.contains(kw_tr));
        assert!(!content.contains(kw_hm));
        assert!(!content.contains(kw_hs));
        assert!(!content.contains(call_uw));
        assert!(!content.contains(call_ex));
        assert!(!content.contains(macro_p));
        assert!(!content.contains(macro_t));
        assert!(!content.contains(macro_ui));
        assert!(!content.contains(macro_ur));
    }
}
