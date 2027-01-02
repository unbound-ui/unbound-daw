use super::*;

fn default_clock_4_4_120bpm() -> Result<MusicalClockConfig, DmxTimelineSyncError> {
    Ok(MusicalClockConfig {
        ppq: 960,
        time_signature: TimeSignature::new(4, 4)?,
        initial_bpm_milli: 120_000,
        lookahead_ticks: 0,
    })
}

fn new_default_engine() -> Result<DmxLightingCueSyncEngine, DmxTimelineSyncError> {
    DmxLightingCueSyncEngine::new(default_clock_4_4_120bpm()?, 44, BlackoutPolicy::default())
}

#[test]
fn test_dmx_spec_limits_and_address_boundaries() -> Result<(), DmxTimelineSyncError> {
    let limits = dmx_spec_limits();
    assert_eq!(limits.max_universes, 64);
    assert_eq!(limits.max_channel, 512);
    assert_eq!(limits.slots_per_universe, 512);
    assert_eq!(limits.max_refresh_hz, 44);
    assert_eq!(limits.min_frame_interval_us_at_44hz, 22_727);
    assert_eq!(limits.basis_points_max, 10_000);
    assert_eq!(limits.max_active_cues, 128);

    let first = DmxAddress::new(1, 1)?;
    assert_eq!(first.universe(), 1);
    assert_eq!(first.channel(), 1);
    assert_eq!(first.slot_index(), 0);

    let last = DmxAddress::new(64, 512)?;
    assert_eq!(last.slot_index(), 511);

    assert!(matches!(
        DmxAddress::new(0, 1),
        Err(DmxTimelineSyncError::InvalidUniverse(0))
    ));
    assert!(matches!(
        DmxAddress::new(65, 1),
        Err(DmxTimelineSyncError::InvalidUniverse(65))
    ));
    assert!(matches!(
        DmxAddress::new(1, 0),
        Err(DmxTimelineSyncError::ChannelOutOfBounds(1, 0))
    ));
    assert!(matches!(
        DmxAddress::new(1, 513),
        Err(DmxTimelineSyncError::ChannelOutOfBounds(1, 513))
    ));
    Ok(())
}

#[test]
fn test_fixture_patch_bounds_and_overlap_detection() -> Result<(), DmxTimelineSyncError> {
    let mut engine = new_default_engine()?;
    let par1 = build_standard_rgbw_par_patch(1, "主舞台帕灯A", 1, 1);
    assert_eq!(par1.footprint(), 6);
    engine.patch_fixture(par1)?;

    let overlapping = build_standard_rgbw_par_patch(2, "冲突帕灯B", 1, 6);
    assert!(matches!(
        engine.patch_fixture(overlapping),
        Err(DmxTimelineSyncError::FixtureChannelOverlap(1, 6, 1, 2))
    ));

    let overflow = build_standard_moving_head_patch(3, "越界摇头灯", 1, 505);
    assert!(matches!(
        engine.patch_fixture(overflow),
        Err(DmxTimelineSyncError::FixtureFootprintOverflow(3, 505, 10))
    ));

    let edge_ok = build_standard_moving_head_patch(4, "边界摇头灯", 2, 503);
    engine.patch_fixture(edge_ok)?;
    assert_eq!(engine.patch_table().fixture_count(), 2);
    assert_eq!(engine.patch_table().patched_channel_count(), 16);
    assert_eq!(engine.patch_table().active_universes().len(), 2);

    let removed = engine.unpatch_fixture(4)?;
    assert_eq!(removed.fixture_id, 4);
    assert_eq!(engine.patch_table().fixture_count(), 1);
    assert!(matches!(
        engine.unpatch_fixture(4),
        Err(DmxTimelineSyncError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn test_musical_timeline_conversion_and_tempo_changes() -> Result<(), DmxTimelineSyncError> {
    let mut timeline = MusicalTimelineSync::new(default_clock_4_4_120bpm()?)?;
    assert_eq!(timeline.ppq, 960);
    assert_eq!(timeline.time_signature.numerator, 4);
    assert_eq!(timeline.time_signature.denominator, 4);

    let bar2 = MusicalPosition::bar_downbeat(2);
    let bar2_ticks = timeline.position_to_ticks(bar2)?;
    assert_eq!(bar2_ticks, 3_840);
    assert_eq!(timeline.ticks_to_position(bar2_ticks), bar2);
    assert_eq!(timeline.ticks_to_us(bar2_ticks), 2_000_000);
    assert_eq!(timeline.us_to_ticks(2_000_000), bar2_ticks);

    timeline.add_tempo_change(bar2_ticks, 240_000)?;
    let bar3_ticks = timeline.position_to_ticks(MusicalPosition::bar_downbeat(3))?;
    assert_eq!(bar3_ticks, 7_680);
    assert_eq!(timeline.ticks_to_us(bar3_ticks), 3_000_000);
    assert_eq!(timeline.us_to_ticks(3_000_000), bar3_ticks);

    assert_eq!(timeline.quantize_ticks(100, QuantizeGrid::Sixteenth), 240);
    assert_eq!(timeline.quantize_ticks(100, QuantizeGrid::Eighth), 480);
    assert_eq!(timeline.quantize_ticks(100, QuantizeGrid::Beat), 960);
    assert_eq!(timeline.quantize_ticks(960, QuantizeGrid::Beat), 960);
    assert_eq!(timeline.quantize_ticks(100, QuantizeGrid::Bar), 3_840);
    assert_eq!(timeline.quantize_ticks(3_841, QuantizeGrid::TwoBars), 7_680);
    assert_eq!(timeline.quantize_ticks(123, QuantizeGrid::Immediate), 123);

    assert!(matches!(
        timeline.add_tempo_change(bar2_ticks, 150_000),
        Err(DmxTimelineSyncError::InvalidConfig(_))
    ));
    assert!(matches!(
        timeline.position_to_ticks(MusicalPosition::new(1, 5, 0)),
        Err(DmxTimelineSyncError::InvalidMusicalPosition(1, 5, 0))
    ));
    Ok(())
}

#[test]
fn test_htp_arbitration_and_grand_master_scaling() -> Result<(), DmxTimelineSyncError> {
    let mut engine = new_default_engine()?;
    engine.patch_fixture(build_standard_rgbw_par_patch(10, "面光帕灯", 1, 1))?;

    let dimmer = DmxAddress::new(1, 1)?;
    let red = DmxAddress::new(1, 2)?;

    engine.register_cue(LightingCue {
        cue_id: 101,
        name: String::from("主歌低亮暖光"),
        priority: 40,
        trigger: CueTriggerRule::ExactPosition(MusicalPosition::bar_downbeat(1)),
        fade_in_us: 0,
        hold_us: None,
        fade_out_us: 0,
        curve: FadeCurve::Linear,
        targets: vec![
            CueChannelTarget {
                address: dimmer,
                target_value: 120,
                override_policy: None,
            },
            CueChannelTarget {
                address: red,
                target_value: 200,
                override_policy: None,
            },
        ],
    })?;

    engine.register_cue(LightingCue {
        cue_id: 102,
        name: String::from("副歌高能主光"),
        priority: 60,
        trigger: CueTriggerRule::ExactPosition(MusicalPosition::bar_downbeat(2)),
        fade_in_us: 1_000_000,
        hold_us: None,
        fade_out_us: 500_000,
        curve: FadeCurve::Linear,
        targets: vec![
            CueChannelTarget {
                address: dimmer,
                target_value: 240,
                override_policy: None,
            },
            CueChannelTarget {
                address: red,
                target_value: 100,
                override_policy: None,
            },
        ],
    })?;

    let t0 = engine.advance_to_time(0)?;
    assert_eq!(t0.triggered_cues, vec![101]);
    let snap0 = engine.universe_snapshot(1)?;
    assert_eq!(snap0.channel_value(1)?, 120);
    assert_eq!(snap0.channel_value(2)?, 200);

    let t_bar2 = engine.advance_to_time(2_000_000)?;
    assert_eq!(t_bar2.triggered_cues, vec![102]);
    let snap_bar2 = engine.universe_snapshot(1)?;
    assert_eq!(snap_bar2.channel_value(1)?, 120);

    engine.advance_to_time(2_750_000)?;
    let rec_dimmer = engine.channel_arbitration(dimmer)?;
    assert_eq!(rec_dimmer.policy, ChannelMergePolicy::Htp);
    assert_eq!(rec_dimmer.winning_cue_id, Some(102));
    assert_eq!(rec_dimmer.raw_value, 180);
    assert_eq!(rec_dimmer.contributors, 2);

    let rec_red = engine.channel_arbitration(red)?;
    assert_eq!(rec_red.winning_cue_id, Some(101));
    assert_eq!(rec_red.raw_value, 200);

    engine.set_grand_master_bp(5_000)?;
    engine.advance_to_time(3_000_000)?;
    let snap_half = engine.universe_snapshot(1)?;
    assert_eq!(snap_half.channel_value(1)?, 120);
    assert_eq!(snap_half.channel_value(2)?, 100);
    Ok(())
}

#[test]
fn test_ltp_latest_takes_precedence_and_smooth_interpolation() -> Result<(), DmxTimelineSyncError> {
    let mut engine = new_default_engine()?;
    engine.patch_fixture(build_standard_moving_head_patch(20, "左翼摇头灯", 1, 1))?;

    let pan = DmxAddress::new(1, 1)?;
    let color = DmxAddress::new(1, 7)?;
    let dimmer = DmxAddress::new(1, 5)?;

    engine.register_cue(LightingCue {
        cue_id: 201,
        name: String::from("左翼定位蓝色"),
        priority: 50,
        trigger: CueTriggerRule::ManualImmediate,
        fade_in_us: 0,
        hold_us: None,
        fade_out_us: 0,
        curve: FadeCurve::Linear,
        targets: vec![
            CueChannelTarget {
                address: pan,
                target_value: 200,
                override_policy: None,
            },
            CueChannelTarget {
                address: color,
                target_value: 90,
                override_policy: None,
            },
            CueChannelTarget {
                address: dimmer,
                target_value: 255,
                override_policy: None,
            },
        ],
    })?;

    engine.register_cue(LightingCue {
        cue_id: 202,
        name: String::from("回中切暖色"),
        priority: 30,
        trigger: CueTriggerRule::ManualImmediate,
        fade_in_us: 1_000_000,
        hold_us: None,
        fade_out_us: 0,
        curve: FadeCurve::Linear,
        targets: vec![
            CueChannelTarget {
                address: pan,
                target_value: 100,
                override_policy: None,
            },
            CueChannelTarget {
                address: color,
                target_value: 30,
                override_policy: None,
            },
        ],
    })?;

    engine.trigger_cue_manual(201, 100_000)?;
    engine.advance_to_time(100_000)?;
    assert_eq!(engine.universe_snapshot(1)?.channel_value(1)?, 200);
    assert_eq!(engine.universe_snapshot(1)?.channel_value(7)?, 90);

    engine.set_grand_master_bp(5_000)?;
    engine.advance_to_time(200_000)?;
    assert_eq!(engine.universe_snapshot(1)?.channel_value(1)?, 200);
    assert_eq!(engine.universe_snapshot(1)?.channel_value(5)?, 128);

    engine.trigger_cue_manual(202, 500_000)?;
    engine.advance_to_time(1_000_000)?;
    let pan_mid = engine.channel_arbitration(pan)?;
    assert_eq!(pan_mid.policy, ChannelMergePolicy::Ltp);
    assert_eq!(pan_mid.winning_cue_id, Some(202));
    assert_eq!(pan_mid.final_value, 150);

    engine.advance_to_time(1_500_000)?;
    assert_eq!(engine.universe_snapshot(1)?.channel_value(1)?, 100);
    assert_eq!(engine.universe_snapshot(1)?.channel_value(7)?, 30);
    Ok(())
}

#[test]
fn test_44hz_refresh_throttling_coalescing() -> Result<(), DmxTimelineSyncError> {
    let mut engine = new_default_engine()?;
    engine.patch_fixture(build_standard_rgbw_par_patch(30, "频闪帕灯", 1, 1))?;
    let dimmer = DmxAddress::new(1, 1)?;

    engine.register_cue(LightingCue {
        cue_id: 301,
        name: String::from("线性渐亮"),
        priority: 50,
        trigger: CueTriggerRule::ExactPosition(MusicalPosition::bar_downbeat(1)),
        fade_in_us: 100_000,
        hold_us: None,
        fade_out_us: 0,
        curve: FadeCurve::Linear,
        targets: vec![CueChannelTarget {
            address: dimmer,
            target_value: 255,
            override_policy: None,
        }],
    })?;

    let r0 = engine.advance_to_time(0)?;
    assert!(matches!(
        r0.emit_result,
        DmxFrameEmitResult::Emitted {
            emitted_at_us: 0,
            blackout_bypass: false,
            ..
        }
    ));

    let r1 = engine.advance_to_time(10_000)?;
    assert!(matches!(
        r1.emit_result,
        DmxFrameEmitResult::Throttled {
            next_due_us: 22_727,
            ..
        }
    ));

    let r2 = engine.advance_to_time(20_000)?;
    assert!(matches!(
        r2.emit_result,
        DmxFrameEmitResult::Throttled { .. }
    ));

    let r3 = engine.advance_to_time(22_727)?;
    assert!(matches!(
        r3.emit_result,
        DmxFrameEmitResult::Emitted {
            emitted_at_us: 22_727,
            blackout_bypass: false,
            ..
        }
    ));

    let diag = engine.diagnostics();
    assert_eq!(diag.frames_emitted, 2);
    assert_eq!(diag.frames_throttled, 2);
    assert_eq!(engine.universe_snapshot(1)?.frame_sequence, 2);
    Ok(())
}

#[test]
fn test_emergency_blackout_latch_bypass_and_recovery() -> Result<(), DmxTimelineSyncError> {
    let mut engine = new_default_engine()?;
    engine.patch_fixture(build_standard_moving_head_patch(40, "主梁摇头灯", 1, 1))?;

    let pan = DmxAddress::new(1, 1)?;
    let dimmer = DmxAddress::new(1, 5)?;
    let shutter = DmxAddress::new(1, 6)?;

    engine.register_cue(LightingCue {
        cue_id: 401,
        name: String::from("全场高亮"),
        priority: 80,
        trigger: CueTriggerRule::ManualImmediate,
        fade_in_us: 0,
        hold_us: None,
        fade_out_us: 0,
        curve: FadeCurve::Linear,
        targets: vec![
            CueChannelTarget {
                address: pan,
                target_value: 190,
                override_policy: None,
            },
            CueChannelTarget {
                address: dimmer,
                target_value: 255,
                override_policy: None,
            },
            CueChannelTarget {
                address: shutter,
                target_value: 255,
                override_policy: None,
            },
        ],
    })?;

    engine.register_cue(LightingCue {
        cue_id: 402,
        name: String::from("黑场期间误触场景"),
        priority: 90,
        trigger: CueTriggerRule::ManualImmediate,
        fade_in_us: 0,
        hold_us: None,
        fade_out_us: 0,
        curve: FadeCurve::Linear,
        targets: vec![CueChannelTarget {
            address: dimmer,
            target_value: 255,
            override_policy: None,
        }],
    })?;

    engine.trigger_cue_manual(401, 0)?;
    engine.advance_to_time(0)?;
    assert_eq!(engine.universe_snapshot(1)?.channel_value(5)?, 255);
    assert_eq!(engine.universe_snapshot(1)?.channel_value(6)?, 255);

    let emit = engine.trigger_emergency_blackout(5_000, String::from("舞台安全员触发急停"))?;
    assert!(matches!(
        emit,
        DmxFrameEmitResult::Emitted {
            emitted_at_us: 5_000,
            blackout_bypass: true,
            ..
        }
    ));

    let snap_dark = engine.universe_snapshot(1)?;
    assert_eq!(snap_dark.channel_value(5)?, 0);
    assert_eq!(snap_dark.channel_value(6)?, 0);
    assert_eq!(snap_dark.channel_value(1)?, 190);
    assert!(engine.channel_arbitration(dimmer)?.blackout_clamped);
    assert!(!engine.channel_arbitration(pan)?.blackout_clamped);

    assert!(matches!(
        engine.trigger_cue_manual(402, 10_000),
        Err(DmxTimelineSyncError::BlackoutLatchLocked(402))
    ));
    assert!(matches!(
        engine.release_blackout(20_000, false),
        Err(DmxTimelineSyncError::BlackoutConfirmationRequired)
    ));

    let mode = engine.release_blackout(50_000, true)?;
    assert_eq!(mode, BlackoutMode::RecoveringFadeIn);

    engine.advance_to_time(175_000)?;
    let mid_dimmer = engine.universe_snapshot(1)?.channel_value(5)?;
    assert!(mid_dimmer > 0 && mid_dimmer < 255);

    engine.advance_to_time(300_000)?;
    assert_eq!(engine.blackout_controller().mode, BlackoutMode::Inactive);
    assert_eq!(engine.universe_snapshot(1)?.channel_value(5)?, 255);
    assert_eq!(engine.blackout_controller().trigger_count, 1);
    assert_eq!(engine.blackout_controller().blocked_cue_attempts, 1);
    assert_eq!(
        engine.blackout_controller().last_reason.as_deref(),
        Some("舞台安全员触发急停")
    );
    Ok(())
}

#[test]
fn test_fade_curves_hold_release_and_error_messages_in_chinese() -> Result<(), DmxTimelineSyncError>
{
    assert_eq!(evaluate_fade_curve_bp(FadeCurve::Linear, 5_000), 5_000);
    assert_eq!(evaluate_fade_curve_bp(FadeCurve::EaseIn, 5_000), 2_500);
    assert_eq!(evaluate_fade_curve_bp(FadeCurve::EaseOut, 5_000), 7_500);
    assert_eq!(evaluate_fade_curve_bp(FadeCurve::EaseInOut, 5_000), 5_000);
    assert_eq!(evaluate_fade_curve_bp(FadeCurve::SCurve, 5_000), 5_000);
    assert_eq!(evaluate_fade_curve_bp(FadeCurve::Step, 9_999), 0);
    assert_eq!(evaluate_fade_curve_bp(FadeCurve::Step, 10_000), 10_000);

    let mut engine = new_default_engine()?;
    engine.patch_fixture(build_standard_rgbw_par_patch(50, "尾奏帕灯", 1, 1))?;
    let dimmer = DmxAddress::new(1, 1)?;
    engine.register_cue(LightingCue {
        cue_id: 501,
        name: String::from("定时闪回"),
        priority: 50,
        trigger: CueTriggerRule::BarQuantized {
            target_bar: 1,
            grid: QuantizeGrid::Bar,
        },
        fade_in_us: 100_000,
        hold_us: Some(100_000),
        fade_out_us: 100_000,
        curve: FadeCurve::SCurve,
        targets: vec![CueChannelTarget {
            address: dimmer,
            target_value: 200,
            override_policy: None,
        }],
    })?;

    engine.advance_to_musical_position(MusicalPosition::bar_downbeat(1))?;
    engine.advance_to_time(150_000)?;
    assert_eq!(engine.universe_snapshot(1)?.channel_value(1)?, 200);

    let done = engine.advance_to_time(300_000)?;
    assert_eq!(done.completed_cues, vec![501]);
    assert_eq!(engine.universe_snapshot(1)?.channel_value(1)?, 0);

    assert!(matches!(
        engine.advance_to_time(250_000),
        Err(DmxTimelineSyncError::MonotonicClockViolation(
            300_000, 250_000
        ))
    ));

    let err = DmxTimelineSyncError::InvalidRefreshRateHz(60);
    let msg = format!("{}", err);
    assert!(msg.contains("赫兹"));
    assert!(engine.audit_events().len() >= 3);
    Ok(())
}
