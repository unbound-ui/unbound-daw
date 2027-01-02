use super::*;
use std::collections::BTreeSet;

fn must_ok<T, E: fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "预期成功但返回错误：{}", err);
            loop {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_stem(
    id: &str,
    name: &str,
    category: StemCategory,
    zone: &str,
    foh_policy: PanicActionPolicy,
    iem_policy: PanicActionPolicy,
    tier: u8,
    nominal_db: f64,
    fade_in_override: Option<f64>,
    allow_selective: bool,
) -> BackingStemConfig {
    BackingStemConfig {
        stem_id: must_ok(StemId::new(id)),
        display_name: name.to_string(),
        category,
        zone_id: must_ok(ZoneId::new(zone)),
        foh_policy,
        iem_policy,
        recovery_tier: tier,
        nominal_gain_db: nominal_db,
        fade_out_ms_override: None,
        fade_in_ms_override: fade_in_override,
        allow_selective_recovery: allow_selective,
    }
}

fn make_standard_engine() -> BackingTrackPanicEngine {
    let sr = must_ok(SampleRateHz::new(48_000));
    let policy = StageProtectionPolicy::arena_tour_preset(sr);
    let clock = must_ok(MusicalClockPosition::new(
        0,
        1,
        1,
        0,
        120.0,
        MeterSignature::common_time(),
    ));
    let mut engine = must_ok(BackingTrackPanicEngine::new(policy, clock));

    must_ok(engine.register_zone(RoutingZoneConfig {
        zone_id: must_ok(ZoneId::new("zone_foh_main")),
        display_name: "主扩伴奏总线".to_string(),
        feeds_foh: true,
        feeds_iem: true,
        feeds_broadcast_record: true,
        allow_panic_mute: true,
    }));
    must_ok(engine.register_zone(RoutingZoneConfig {
        zone_id: must_ok(ZoneId::new("zone_stage_sync")),
        display_name: "舞台同步与返听总线".to_string(),
        feeds_foh: false,
        feeds_iem: true,
        feeds_broadcast_record: false,
        allow_panic_mute: false,
    }));

    let stems = vec![
        build_stem(
            "stem_click",
            "主节拍器",
            StemCategory::ClickTrack,
            "zone_stage_sync",
            PanicActionPolicy::PreserveAlways,
            PanicActionPolicy::PreserveAlways,
            0,
            0.0,
            None,
            false,
        ),
        build_stem(
            "stem_cue",
            "乐手人声导唱",
            StemCategory::CueGuide,
            "zone_stage_sync",
            PanicActionPolicy::PreserveAlways,
            PanicActionPolicy::PreserveAlways,
            0,
            -2.0,
            None,
            false,
        ),
        build_stem(
            "stem_drums",
            "伴奏鼓组",
            StemCategory::BackingDrums,
            "zone_foh_main",
            PanicActionPolicy::SafeFadeMute,
            PanicActionPolicy::PreserveInEarOnly,
            0,
            0.0,
            Some(60.0),
            true,
        ),
        build_stem(
            "stem_synth",
            "主合成器铺底",
            StemCategory::BackingSynth,
            "zone_foh_main",
            PanicActionPolicy::SafeFadeMute,
            PanicActionPolicy::SafeFadeMute,
            1,
            -1.5,
            Some(120.0),
            true,
        ),
        build_stem(
            "stem_vox",
            "伴奏和声",
            StemCategory::BackingVocals,
            "zone_foh_main",
            PanicActionPolicy::HardZeroCrossingMute,
            PanicActionPolicy::SafeFadeMute,
            2,
            -3.0,
            None,
            false,
        ),
        build_stem(
            "stem_ambient",
            "救场氛围垫音",
            StemCategory::AmbientBed,
            "zone_foh_main",
            PanicActionPolicy::DuckToFloorDb(-18.0),
            PanicActionPolicy::PreserveInEarOnly,
            1,
            -6.0,
            None,
            true,
        ),
    ];

    for stem in stems {
        must_ok(engine.register_stem(stem));
    }
    must_ok(engine.register_section_marker(4, "副歌强拍"));
    must_ok(engine.register_section_marker(8, "间奏桥段"));
    engine
}

#[test]
fn test_identifiers_sample_rate_and_clock_math() {
    assert!(StemId::new("").is_err());
    assert!(StemId::new("   ").is_err());
    assert!(StemId::new("非法分轨").is_err());
    assert!(ZoneId::new("a".repeat(65)).is_err());
    assert_eq!(
        must_ok(TriggerSourceId::new("footswitch:1")).as_str(),
        "footswitch:1"
    );

    assert!(SampleRateHz::new(8_000).is_err());
    assert!(SampleRateHz::new(768_000).is_err());
    let sr = must_ok(SampleRateHz::new(48_000));
    assert_eq!(sr.ms_to_samples(10.0), 480);
    assert!((sr.samples_to_ms(480) - 10.0).abs() < 1.0e-6);

    assert!(MeterSignature::new(0, 4).is_err());
    assert!(MeterSignature::new(4, 3).is_err());
    let meter = must_ok(MeterSignature::new(4, 4));
    assert_eq!(meter.beats_per_bar(), 4);
    assert!((meter.bar_duration_ms(120.0) - 2000.0).abs() < 1.0e-6);

    assert!(MusicalClockPosition::new(0, 0, 1, 0, 120.0, meter).is_err());
    assert!(MusicalClockPosition::new(0, 1, 5, 0, 120.0, meter).is_err());
    assert!(MusicalClockPosition::new(0, 1, 1, 960, 120.0, meter).is_err());
    assert!(MusicalClockPosition::new(0, 1, 1, 0, 10.0, meter).is_err());

    let mut pos = must_ok(MusicalClockPosition::new(0, 1, 1, 0, 120.0, meter));
    pos.advance_samples(24_000, sr);
    assert_eq!(pos.bar, 1);
    assert_eq!(pos.beat, 2);
    assert_eq!(pos.tick_in_beat, 0);

    pos.advance_samples(72_000, sr);
    assert_eq!(pos.bar, 2);
    assert_eq!(pos.beat, 1);
}

#[test]
fn test_fade_curves_db_conversion_and_zero_crossing() {
    let curves = [
        FadeCurveKind::Linear,
        FadeCurveKind::EqualPowerCosine,
        FadeCurveKind::LogarithmicFastDrop,
        FadeCurveKind::SCurveSmooth,
    ];
    for curve in curves {
        assert!((curve.evaluate_fade_out(0.0) - 1.0).abs() < 1.0e-9);
        assert!(curve.evaluate_fade_out(1.0).abs() < 1.0e-9);
        assert!(curve.evaluate_fade_in(0.0).abs() < 1.0e-9);
        assert!((curve.evaluate_fade_in(1.0) - 1.0).abs() < 1.0e-9);
        assert!(curve.evaluate_fade_out(0.25) >= curve.evaluate_fade_out(0.75));
        assert!(curve.evaluate_fade_in(0.25) <= curve.evaluate_fade_in(0.75));
    }

    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-9);
    assert!((db_to_linear(-6.020_599_9) - 0.5).abs() < 1.0e-4);
    assert_eq!(db_to_linear(-140.0), 0.0);
    assert!((linear_to_db(1.0)).abs() < 1.0e-9);
    assert_eq!(linear_to_db(0.0), -120.0);

    let wave = [0.6, 0.4, 0.1, -0.2, -0.5];
    assert_eq!(find_zero_crossing_offset(&wave, 4), 3);

    let no_cross = [0.8, 0.5, 0.2, 0.4];
    assert_eq!(find_zero_crossing_offset(&no_cross, 3), 2);

    let with_nan = [0.5, f64::NAN, 0.2];
    assert_eq!(find_zero_crossing_offset(&with_nan, 2), 0);
}

#[test]
fn test_policy_presets_and_validation_guardrails() {
    let sr = must_ok(SampleRateHz::new(48_000));
    let arena = StageProtectionPolicy::arena_tour_preset(sr);
    let club = StageProtectionPolicy::club_live_preset(sr);
    let broadcast = StageProtectionPolicy::broadcast_strict_preset(sr);

    assert!(arena.validate().is_ok());
    assert!(club.validate().is_ok());
    assert!(broadcast.validate().is_ok());
    assert!(broadcast.max_phase_drift_samples() < arena.max_phase_drift_samples());

    let mut bad = arena.clone();
    bad.emergency_fade_out_ms = bad.default_fade_out_ms + 5.0;
    if let Err(err) = bad.validate() {
        assert!(err.to_string().contains("紧急淡出时长"));
    } else {
        assert!(false, "预期紧急淡出时长校验失败");
    }

    let mut bad_window = arena.clone();
    bad_window.double_hit_window_ms = 50;
    assert!(bad_window.validate().is_err());

    let mut bad_duck = arena;
    bad_duck.ambient_bed_duck_db = 2.0;
    assert!(bad_duck.validate().is_err());
}

#[test]
fn test_registration_duplicates_and_constraints() {
    let mut engine = make_standard_engine();
    let dup_zone = RoutingZoneConfig {
        zone_id: must_ok(ZoneId::new("zone_foh_main")),
        display_name: "重复总线".to_string(),
        feeds_foh: true,
        feeds_iem: false,
        feeds_broadcast_record: false,
        allow_panic_mute: true,
    };
    assert!(matches!(
        engine.register_zone(dup_zone),
        Err(PanicMuteError::DuplicateZone(_))
    ));

    let bad_stem = build_stem(
        "stem_orphan",
        "孤立分轨",
        StemCategory::BackingBass,
        "zone_missing",
        PanicActionPolicy::SafeFadeMute,
        PanicActionPolicy::SafeFadeMute,
        0,
        0.0,
        None,
        true,
    );
    assert!(matches!(
        engine.register_stem(bad_stem),
        Err(PanicMuteError::ZoneNotFound(_))
    ));

    let dup_stem = build_stem(
        "stem_drums",
        "重复鼓组",
        StemCategory::BackingDrums,
        "zone_foh_main",
        PanicActionPolicy::SafeFadeMute,
        PanicActionPolicy::SafeFadeMute,
        0,
        0.0,
        None,
        true,
    );
    assert!(matches!(
        engine.register_stem(dup_stem),
        Err(PanicMuteError::DuplicateStem(_))
    ));
}

#[test]
fn test_emergency_panic_mute_preserves_sync_and_ambient_bed() {
    let mut engine = make_standard_engine();
    let lookahead = [0.75, 0.50, 0.20, -0.15, -0.40];
    let src = must_ok(TriggerSourceId::new("foh_hotkey_f12"));

    let outcome = must_ok(engine.trigger_panic(
        src,
        PanicTriggerKind::OperatorHotKey,
        PanicSeverity::EmergencyMute,
        1_000,
        Some(&lookahead),
    ));

    assert_eq!(outcome.new_stage, RecoveryStage::FadingOut);
    assert_eq!(outcome.zero_crossing_offset_samples, 3);
    assert!(
        outcome
            .muted_foh_stems
            .contains(&must_ok(StemId::new("stem_drums")))
    );
    assert!(
        outcome
            .muted_foh_stems
            .contains(&must_ok(StemId::new("stem_synth")))
    );
    assert!(
        outcome
            .muted_foh_stems
            .contains(&must_ok(StemId::new("stem_vox")))
    );
    assert!(
        !outcome
            .muted_iem_stems
            .contains(&must_ok(StemId::new("stem_drums")))
    );
    assert!(
        outcome
            .muted_iem_stems
            .contains(&must_ok(StemId::new("stem_synth")))
    );
    assert!(
        outcome
            .preserved_sync_stems
            .contains(&must_ok(StemId::new("stem_click")))
    );
    assert!(
        outcome
            .preserved_sync_stems
            .contains(&must_ok(StemId::new("stem_cue")))
    );
    assert!(
        outcome
            .ambient_fallback_stems
            .contains(&must_ok(StemId::new("stem_ambient")))
    );

    let step = must_ok(engine.advance_timeline(4_800, 1_100));
    assert_eq!(step.stage_after, RecoveryStage::PanicMuted);
    assert!(!step.timeline_frozen);
    assert_eq!(step.current_sample_pos, 4_800);

    if let Some(rt) = engine.stem_runtime(&must_ok(StemId::new("stem_drums"))) {
        assert!(rt.foh_ramp.current_gain.abs() < 1.0e-9);
        assert!((rt.iem_ramp.current_gain - 1.0).abs() < 1.0e-6);
    } else {
        assert!(false, "未找到鼓组分轨运行态");
    }

    if let Some(rt) = engine.stem_runtime(&must_ok(StemId::new("stem_click"))) {
        assert!((rt.iem_ramp.current_gain - 1.0).abs() < 1.0e-6);
        assert!(rt.preserved_by_guardrail);
    } else {
        assert!(false, "未找到节拍器分轨运行态");
    }
}

#[test]
fn test_debounce_total_kill_double_hit_and_unlock_flow() {
    let mut engine = make_standard_engine();
    let pedal = must_ok(TriggerSourceId::new("midi_pedal_cc64"));

    must_ok(engine.trigger_panic(
        pedal.clone(),
        PanicTriggerKind::FootswitchMidiCc,
        PanicSeverity::SoftHold,
        1_000,
        None,
    ));

    let bounced = engine.trigger_panic(
        pedal.clone(),
        PanicTriggerKind::FootswitchMidiCc,
        PanicSeverity::SoftHold,
        1_100,
        None,
    );
    assert!(matches!(
        bounced,
        Err(PanicMuteError::CooldownActive { .. })
    ));

    let first_kill = engine.trigger_panic(
        pedal.clone(),
        PanicTriggerKind::FootswitchMidiCc,
        PanicSeverity::TotalStageKill,
        1_150,
        None,
    );
    assert!(matches!(
        first_kill,
        Err(PanicMuteError::ConfirmationRequired {
            required_hits: 2,
            current_hits: 1,
            ..
        })
    ));

    let second_kill = must_ok(engine.trigger_panic(
        pedal.clone(),
        PanicTriggerKind::FootswitchMidiCc,
        PanicSeverity::TotalStageKill,
        1_600,
        None,
    ));
    assert_eq!(second_kill.new_stage, RecoveryStage::StageLocked);
    assert_eq!(engine.stage(), RecoveryStage::StageLocked);

    let early_unlock = engine.unlock_stage_lock(pedal.clone(), 1_900);
    assert!(matches!(
        early_unlock,
        Err(PanicMuteError::CooldownActive { .. })
    ));

    let blocked_resync =
        engine.schedule_resync_recovery(ResyncQuantizeMode::NextBarDownbeat, 0.0, 0, 2_500, None);
    assert!(matches!(
        blocked_resync,
        Err(PanicMuteError::GuardrailBlocked { .. })
    ));

    must_ok(engine.unlock_stage_lock(pedal, 2_600));
    assert_eq!(engine.stage(), RecoveryStage::PanicMuted);
}

#[test]
fn test_resync_quantize_staggered_recovery_and_cancel() {
    let mut engine = make_standard_engine();
    let hotkey = must_ok(TriggerSourceId::new("console_key"));

    must_ok(engine.trigger_panic(
        hotkey,
        PanicTriggerKind::OperatorHotKey,
        PanicSeverity::EmergencyMute,
        1_000,
        None,
    ));
    must_ok(engine.advance_timeline(24_000, 1_500));
    assert_eq!(engine.stage(), RecoveryStage::PanicMuted);
    assert_eq!(engine.clock().bar, 1);
    assert_eq!(engine.clock().beat, 2);

    assert!(matches!(
        engine.schedule_resync_recovery(
            ResyncQuantizeMode::NextBarDownbeat,
            50.0,
            500,
            2_000,
            None
        ),
        Err(PanicMuteError::LatencyDriftExceeded { .. })
    ));
    assert!(matches!(
        engine.schedule_resync_recovery(
            ResyncQuantizeMode::NextSectionMarker(12),
            0.0,
            0,
            2_000,
            None
        ),
        Err(PanicMuteError::ResyncWindowUnavailable { .. })
    ));

    let mut disallow_set = BTreeSet::new();
    disallow_set.insert(must_ok(StemId::new("stem_vox")));
    assert!(matches!(
        engine.schedule_resync_recovery(
            ResyncQuantizeMode::NextBeat,
            0.0,
            0,
            2_000,
            Some(&disallow_set)
        ),
        Err(PanicMuteError::GuardrailBlocked { .. })
    ));

    let plan = must_ok(engine.schedule_resync_recovery(
        ResyncQuantizeMode::NextBarDownbeat,
        40.0,
        24,
        2_000,
        None,
    ));
    assert_eq!(plan.target_bar, 2);
    assert_eq!(plan.target_beat, 1);
    assert_eq!(plan.target_entry_sample, 96_000);
    assert_eq!(engine.stage(), RecoveryStage::ResyncQueued);

    must_ok(engine.cancel_resync_recovery(2_100));
    assert_eq!(engine.stage(), RecoveryStage::PanicMuted);
    assert!(engine.active_resync_plan().is_none());

    let plan2 = must_ok(engine.schedule_resync_recovery(
        ResyncQuantizeMode::NextBarDownbeat,
        40.0,
        12,
        2_200,
        None,
    ));
    let d = plan2
        .stem_schedules
        .get(&must_ok(StemId::new("stem_drums")));
    let s = plan2
        .stem_schedules
        .get(&must_ok(StemId::new("stem_synth")));
    let v = plan2.stem_schedules.get(&must_ok(StemId::new("stem_vox")));
    if let (Some(d), Some(s), Some(v)) = (d, s, v) {
        assert!(d.entry_sample < s.entry_sample);
        assert!(s.entry_sample < v.entry_sample);
    } else {
        assert!(false, "预期包含三组分层恢复计划");
    }

    let r1 = must_ok(engine.advance_timeline(72_000, 3_700));
    assert_eq!(r1.stage_after, RecoveryStage::FadingIn);
    assert!(
        r1.activated_recovery_stems
            .contains(&must_ok(StemId::new("stem_drums")))
    );

    let r2 = must_ok(engine.advance_timeline(8_000, 3_900));
    assert_eq!(r2.stage_after, RecoveryStage::FadingIn);
    assert!(
        r2.activated_recovery_stems
            .contains(&must_ok(StemId::new("stem_synth")))
    );
    assert!(
        r2.activated_recovery_stems
            .contains(&must_ok(StemId::new("stem_vox")))
    );

    let r3 = must_ok(engine.advance_timeline(12_000, 4_200));
    assert_eq!(r3.stage_after, RecoveryStage::Armed);
    assert!(engine.active_resync_plan().is_none());
}

#[test]
fn test_dsp_block_rendering_dc_clip_and_sanitization() {
    let mut engine = make_standard_engine();
    let src = must_ok(TriggerSourceId::new("watchdog_clip"));
    must_ok(engine.trigger_panic(
        src,
        PanicTriggerKind::DcOffsetOrClipDetector,
        PanicSeverity::EmergencyMute,
        500,
        None,
    ));

    let drums_id = must_ok(StemId::new("stem_drums"));
    let mut foh = vec![0.8; 320];
    let mut iem = vec![0.8; 320];
    foh[5] = f64::NAN;
    iem[6] = f64::INFINITY;

    let metrics = must_ok(engine.render_stem_block(&drums_id, &mut foh, &mut iem));
    assert_eq!(metrics.frames_processed, 320);
    assert_eq!(metrics.sanitized_non_finite_samples, 2);
    assert!(foh[0] > foh[150]);
    assert!(foh[319].abs() < 1.0e-6);
    assert!((iem[319] - 0.8).abs() < 1.0e-6);

    let mut short_foh = vec![0.1; 8];
    let mut long_iem = vec![0.1; 16];
    assert!(
        engine
            .render_stem_block(&drums_id, &mut short_foh, &mut long_iem)
            .is_err()
    );

    let click_id = must_ok(StemId::new("stem_click"));
    let mut dc_foh = vec![1.2; 64];
    let mut dc_iem = vec![0.5; 64];
    let dc_metrics = must_ok(engine.render_stem_block(&click_id, &mut dc_foh, &mut dc_iem));
    assert!(dc_metrics.dc_offset_detected);
    assert_eq!(dc_metrics.clip_count, 64);
}

#[test]
fn test_audit_digest_time_regression_and_stage_readiness() {
    let mut engine = make_standard_engine();
    let readiness = evaluate_stage_readiness(&engine);
    assert!(readiness.ready_for_show);
    assert_eq!(readiness.registered_zones, 2);
    assert_eq!(readiness.registered_stems, 6);
    assert_eq!(readiness.sync_stems_protected, 2);

    let snap1 = engine.health_snapshot();
    assert!(engine.verify_audit_digest(snap1.audit_digest).is_ok());
    assert!(matches!(
        engine.verify_audit_digest(snap1.audit_digest ^ 0x55),
        Err(PanicMuteError::AuditIntegrityFailed { .. })
    ));

    must_ok(engine.advance_timeline(4_800, 1_000));
    let reg_err = engine.advance_timeline(4_800, 999);
    assert!(matches!(
        reg_err,
        Err(PanicMuteError::TimeRegression {
            last_ms: 1_000,
            provided_ms: 999
        })
    ));

    let sr = must_ok(SampleRateHz::new(48_000));
    let mut risky_policy = StageProtectionPolicy::club_live_preset(sr);
    risky_policy.protect_click_and_cue_on_panic = false;
    let clock = must_ok(MusicalClockPosition::new(
        0,
        1,
        1,
        0,
        128.0,
        MeterSignature::common_time(),
    ));
    let empty_engine = must_ok(BackingTrackPanicEngine::new(risky_policy, clock));
    let unready = evaluate_stage_readiness(&empty_engine);
    assert!(!unready.ready_for_show);
    assert!(
        unready
            .items
            .iter()
            .any(|i| i.code == "STEM_INVENTORY" && !i.passed)
    );
    assert!(
        unready
            .items
            .iter()
            .any(|i| i.code == "SYNC_GUARDRAIL" && !i.passed)
    );
}
