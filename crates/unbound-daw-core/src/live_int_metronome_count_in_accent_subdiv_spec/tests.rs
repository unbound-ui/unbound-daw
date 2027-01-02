use super::*;

#[test]
fn standard_4_4_quarter_accent_pattern_has_primary_and_secondary()
-> Result<(), Box<dyn std::error::Error>> {
    let meter = MeterSignature::new(4, 4)?;
    let pattern = AccentPattern::standard_for_meter(meter, SubdivisionKind::Quarter)?;
    assert_eq!(pattern.steps.len(), 4);
    assert_eq!(pattern.steps[0], AccentLevel::Primary);
    assert_eq!(pattern.steps[1], AccentLevel::Normal);
    assert_eq!(pattern.steps[2], AccentLevel::Secondary);
    assert_eq!(pattern.steps[3], AccentLevel::Normal);
    assert_eq!(pattern.step_velocity(0), 124);
    assert_eq!(pattern.step_velocity(2), 104);
    Ok(())
}

#[test]
fn compound_6_8_eighth_pattern_accents_beat_one_and_four() -> Result<(), Box<dyn std::error::Error>>
{
    let meter = MeterSignature::new(6, 8)?;
    let pattern = AccentPattern::standard_for_meter(meter, SubdivisionKind::Eighth)?;
    assert_eq!(pattern.steps.len(), 12);
    assert_eq!(pattern.steps[0], AccentLevel::Primary);
    assert_eq!(pattern.steps[1], AccentLevel::Ghost);
    assert_eq!(pattern.steps[6], AccentLevel::Secondary);
    Ok(())
}

#[test]
fn custom_velocity_overrides_audible_step_but_silent_returns_zero()
-> Result<(), Box<dyn std::error::Error>> {
    let meter = MeterSignature::new(4, 4)?;
    let mut pattern = AccentPattern::standard_for_meter(meter, SubdivisionKind::Quarter)?;
    pattern.set_custom_velocity(1, 111)?;
    assert_eq!(pattern.step_velocity(1), 111);
    pattern.set_step_accent(1, AccentLevel::Silent)?;
    assert_eq!(pattern.step_velocity(1), 0);
    let invalid = pattern.set_custom_velocity(0, 128);
    assert!(matches!(
        invalid,
        Err(CountInError::InvalidAccentVelocity {
            step: 0,
            velocity: 128
        })
    ));
    Ok(())
}

#[test]
fn invalid_meter_and_bpm_return_chinese_errors() {
    let err_num = MeterSignature::new(0, 4);
    assert!(matches!(err_num, Err(CountInError::InvalidMeter { .. })));
    if let Err(err) = err_num {
        assert!(err.to_string().contains("拍号非法"));
    }

    let err_den = MeterSignature::new(4, 3);
    assert!(matches!(err_den, Err(CountInError::InvalidMeter { .. })));

    let meter = MeterSignature {
        numerator: 4,
        denominator: 4,
    };
    let err_bpm = meter.beat_duration_ms(10.0);
    assert!(matches!(err_bpm, Err(CountInError::InvalidBpm { .. })));
    if let Err(err) = err_bpm {
        assert!(err.to_string().contains("速度非法"));
    }
}

#[test]
fn routing_matrix_blocks_main_out_leak_when_enabled() -> Result<(), Box<dyn std::error::Error>> {
    let mut matrix = CountInRoutingMatrix::default_stage_iem()?;
    let main_entry = CueRouteEntry::new_isolated(CueRouteTarget::MainOut, 1, 2, 0.0)?;
    let res = matrix.upsert_route(main_entry);
    assert!(matches!(
        res,
        Err(CountInError::MainOutLeakDetected {
            target: CueRouteTarget::MainOut
        })
    ));
    let report = matrix.audit_isolation();
    assert!(report.passed);
    assert!(!report.main_out_leaked);
    assert_eq!(report.isolated_iem_count, 2);
    Ok(())
}

#[test]
fn routing_matrix_detects_overlapping_channel_pairs() -> Result<(), Box<dyn std::error::Error>> {
    let mut matrix = CountInRoutingMatrix::new(true);
    let a = CueRouteEntry::new_isolated(CueRouteTarget::DrummerIem, 3, 4, 0.0)?;
    let b = CueRouteEntry::new_isolated(CueRouteTarget::HeadphoneA, 4, 3, -2.0)?;
    matrix.upsert_route(a)?;
    matrix.upsert_route(b)?;
    let report = matrix.audit_isolation();
    assert!(!report.passed);
    assert_eq!(report.overlapping_channel_pairs, vec![(3, 4)]);
    Ok(())
}

#[test]
fn routing_matrix_requires_at_least_one_enabled_isolated_route() {
    let matrix = CountInRoutingMatrix::new(true);
    let err = matrix.validate();
    assert!(matches!(err, Err(CountInError::MissingRequiredIemRoute)));
    if let Err(e) = err {
        assert!(e.to_string().contains("独立返听路由"));
    }
}

#[test]
fn schedule_is_monotonic_and_marks_final_bar_cue_bell() -> Result<(), Box<dyn std::error::Error>> {
    let meter = MeterSignature::new(4, 4)?;
    let routing = CountInRoutingMatrix::default_stage_iem()?;
    let profile =
        MetronomeCountInProfile::new("song_01", 120.0, meter, SubdivisionKind::Eighth, 2, routing)?;
    let schedule = profile.build_schedule(48_000)?;
    assert_eq!(schedule.event_count(), 16);
    assert!(schedule.is_monotonic());
    assert_eq!(schedule.total_duration_ms, 4000.0);
    assert_eq!(schedule.total_samples, 192_000);
    let downbeats = schedule.downbeat_events();
    assert_eq!(downbeats.len(), 2);
    assert_eq!(downbeats[0].sound_role, ClickSoundRole::DownbeatWood);
    assert_eq!(downbeats[1].sound_role, ClickSoundRole::FinalCueBell);
    assert_eq!(
        schedule.events_for_target(CueRouteTarget::DrummerIem).len(),
        16
    );
    Ok(())
}

#[test]
fn disabled_mode_or_zero_bars_produces_empty_schedule() -> Result<(), Box<dyn std::error::Error>> {
    let meter = MeterSignature::new(4, 4)?;
    let routing = CountInRoutingMatrix::default_stage_iem()?;
    let mut profile = MetronomeCountInProfile::new(
        "song_02",
        100.0,
        meter,
        SubdivisionKind::Quarter,
        0,
        routing,
    )?;
    let empty_zero = profile.build_schedule(44_100)?;
    assert_eq!(empty_zero.event_count(), 0);
    profile.bars = 2;
    profile.mode = CountInMode::Disabled;
    let empty_disabled = profile.build_schedule(44_100)?;
    assert_eq!(empty_disabled.event_count(), 0);
    Ok(())
}

#[test]
fn registry_enforces_global_isolation_and_builds_song_schedule()
-> Result<(), Box<dyn std::error::Error>> {
    let mut registry = LiveMetronomeCountInSpecRegistry::new(48_000, true)?;
    let meter = MeterSignature::new(3, 4)?;
    let routing = CountInRoutingMatrix::default_stage_iem()?;
    let profile = MetronomeCountInProfile::new(
        "encore_01",
        90.0,
        meter,
        SubdivisionKind::TripletEighth,
        1,
        routing,
    )?;
    registry.register_profile(profile)?;
    assert_eq!(registry.song_ids(), vec!["encore_01"]);
    let audits = registry.audit_all_routing();
    assert!(audits.get("encore_01").is_some_and(|r| r.passed));
    let schedule = registry.build_song_schedule("encore_01")?;
    assert_eq!(schedule.event_count(), 9);
    assert_eq!(schedule.accented_count(), 1);
    let missing = registry.build_song_schedule("unknown_song");
    assert!(matches!(missing, Err(CountInError::SongNotFound { .. })));
    Ok(())
}
