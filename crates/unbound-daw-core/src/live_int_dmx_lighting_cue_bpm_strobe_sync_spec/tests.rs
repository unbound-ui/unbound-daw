use super::*;

#[test]
fn dmx_frame_channel_bounds_and_wire_roundtrip() -> Result<(), DmxError> {
    assert_eq!(dmx_channel_count(), 512);
    assert_eq!(dmx_wire_frame_len(), 513);

    let mut frame = DmxFrame::new(1);
    assert_eq!(frame.universe(), 1);
    assert_eq!(frame.start_code(), 0x00);
    assert_eq!(frame.active_channel_count(), 0);

    assert_eq!(frame.get(0), Err(DmxError::InvalidChannel(0)));
    assert_eq!(frame.get(513), Err(DmxError::InvalidChannel(513)));
    assert_eq!(frame.set(0, 128), Err(DmxError::InvalidChannel(0)));
    assert_eq!(frame.set(513, 128), Err(DmxError::InvalidChannel(513)));

    frame.set(1, 255)?;
    frame.set(256, 127)?;
    frame.set(512, 42)?;
    assert_eq!(frame.get(1)?, 255);
    assert_eq!(frame.get(256)?, 127);
    assert_eq!(frame.get(512)?, 42);
    assert_eq!(frame.active_channel_count(), 3);

    let wire = frame.to_wire_frame();
    assert_eq!(wire[0], 0x00);
    assert_eq!(wire[1], 255);
    assert_eq!(wire[256], 127);
    assert_eq!(wire[512], 42);

    let restored = DmxFrame::from_wire_frame(1, &wire)?;
    assert_eq!(restored, frame);

    assert_eq!(
        DmxFrame::from_wire_frame(1, &[0u8; 512]),
        Err(DmxError::InvalidFrameLength(512))
    );
    let mut bad_start = wire;
    bad_start[0] = 0x17;
    assert_eq!(
        DmxFrame::from_wire_frame(1, &bad_start),
        Err(DmxError::InvalidStartCode(0x17))
    );

    let mut other = DmxFrame::new(1);
    other.set(1, 200)?;
    other.set(256, 127)?;
    other.set(10, 88)?;
    let diffs = frame.diff_channels(&other);
    assert_eq!(diffs, vec![(1, 255, 200), (10, 0, 88), (512, 42, 0)]);

    let mut sparse = BTreeMap::new();
    sparse.insert(5, 99);
    sparse.insert(512, 11);
    other.load_sparse(&sparse)?;
    assert_eq!(other.get(5)?, 99);
    assert_eq!(other.get(512)?, 11);

    let mut invalid_sparse = BTreeMap::new();
    invalid_sparse.insert(600, 1);
    assert_eq!(
        other.load_sparse(&invalid_sparse),
        Err(DmxError::InvalidChannel(600))
    );

    other.fill(10);
    assert_eq!(other.active_channel_count(), 512);
    other.clear();
    assert_eq!(other.active_channel_count(), 0);
    Ok(())
}

#[test]
fn merge_htp_and_ltp_priorities() -> Result<(), DmxError> {
    let mut cfg = ChannelMergeConfig::new(MergeMode::Htp);
    assert_eq!(cfg.default_mode(), MergeMode::Htp);
    cfg.set_channel_mode(2, MergeMode::Ltp)?;
    assert_eq!(cfg.mode_for(1)?, MergeMode::Htp);
    assert_eq!(cfg.mode_for(2)?, MergeMode::Ltp);
    assert_eq!(cfg.mode_for(513), Err(DmxError::InvalidChannel(513)));

    let mut l1 = DmxLayer::new(1, "base".to_string(), 10, 1);
    l1.set_channel(1, 180)?;
    l1.set_channel(2, 220)?;

    let mut l2 = DmxLayer::new(2, "fx".to_string(), 10, 2);
    l2.set_channel(1, 90)?;
    l2.set_channel(2, 45)?;

    let mut l3 = DmxLayer::new(3, "disabled".to_string(), 99, 99);
    l3.enabled = false;
    l3.set_channel(1, 255)?;
    l3.set_channel(2, 255)?;

    assert_eq!(l1.set_channel(0, 1), Err(DmxError::LayerChannelInvalid(0)));

    let merged = merge_layers(0, &[&l1, &l2, &l3], &cfg)?;
    assert_eq!(merged.get(1)?, 180);
    assert_eq!(merged.get(2)?, 45);

    let mut high_prio = DmxLayer::new(4, "override".to_string(), 50, 1);
    high_prio.set_channel(2, 130)?;
    let merged_prio = merge_layers(0, &[&high_prio, &l2, &l1], &cfg)?;
    assert_eq!(merged_prio.get(2)?, 130);

    cfg.clear_channel_mode(2)?;
    assert_eq!(cfg.mode_for(2)?, MergeMode::Htp);
    Ok(())
}

#[test]
fn cue_stack_crossfade_curves_and_navigation() -> Result<(), DmxError> {
    let mut stack = CueStack::new();
    assert!(stack.is_empty());
    assert_eq!(stack.go_next(), Err(DmxError::EmptyCueStack));
    assert_eq!(stack.go_prev(), Err(DmxError::EmptyCueStack));

    let mut v1 = BTreeMap::new();
    v1.insert(1, 200);
    v1.insert(2, 0);
    let c1 = Cue::new(10, "开场".to_string(), 0, 0, FadeCurve::Linear, v1)?;

    let mut v2 = BTreeMap::new();
    v2.insert(1, 0);
    v2.insert(2, 100);
    let c2 = Cue::new(20, "副歌".to_string(), 1000, 500, FadeCurve::Linear, v2)?;

    stack.push_cue(c1.clone())?;
    assert_eq!(stack.push_cue(c1), Err(DmxError::DuplicateCueId(10)));
    stack.push_cue(c2)?;
    assert_eq!(stack.len(), 2);

    assert_eq!(stack.go_next()?, 10);
    assert_eq!(stack.active_cue_id(), Some(10));
    assert!(!stack.is_transitioning());
    assert_eq!(stack.current_values().get(&1), Some(&200));

    assert_eq!(stack.go_next()?, 20);
    assert!(stack.is_transitioning());
    stack.advance(250);
    let mid = stack.current_values();
    assert_eq!(mid.get(&1), Some(&100));
    assert_eq!(mid.get(&2), Some(&25));

    stack.pause_transition();
    stack.advance(500);
    assert_eq!(stack.current_values().get(&2), Some(&25));

    stack.resume_transition();
    stack.advance(250);
    let mid2 = stack.current_values();
    assert_eq!(mid2.get(&1), None);
    assert_eq!(mid2.get(&2), Some(&50));

    stack.advance(500);
    assert!(!stack.is_transitioning());
    assert_eq!(stack.current_values().get(&2), Some(&100));

    assert_eq!(stack.go_prev()?, 10);
    assert_eq!(stack.active_cue_id(), Some(10));
    assert_eq!(stack.remove_cue(99), Err(DmxError::CueNotFound(99)));
    let removed = stack.remove_cue(10)?;
    assert_eq!(removed.id, 10);
    assert_eq!(stack.active_cue_id(), None);

    assert!((FadeCurve::SmoothStep.evaluate(0.5) - 0.5).abs() < 1e-6);
    assert!((FadeCurve::EqualPower.evaluate(0.5) - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-6);
    assert_eq!(FadeCurve::Snap.evaluate(0.99), 0.0);
    assert_eq!(FadeCurve::Snap.evaluate(1.0), 1.0);
    Ok(())
}

#[test]
fn blackout_overrides_frame_and_requires_confirmation() -> Result<(), DmxError> {
    let mut blackout = BlackoutState::new();
    assert!(!blackout.is_active());
    blackout.add_exempt_channel(512)?;
    assert_eq!(
        blackout.add_exempt_channel(513),
        Err(DmxError::InvalidChannel(513))
    );

    let mut frame = DmxFrame::new(0);
    frame.set(1, 255)?;
    frame.set(200, 128)?;
    frame.set(512, 64)?;

    blackout.engage("舞台急停".to_string());
    assert!(blackout.is_active());
    assert_eq!(blackout.reason(), Some("舞台急停"));
    assert_eq!(blackout.activation_count(), 1);

    blackout.apply_to_frame(&mut frame);
    assert_eq!(frame.get(1)?, 0);
    assert_eq!(frame.get(200)?, 0);
    assert_eq!(frame.get(512)?, 64);

    assert_eq!(
        blackout.release(false),
        Err(DmxError::BlackoutConfirmRequired)
    );
    assert!(blackout.is_active());

    blackout.release(true)?;
    assert!(!blackout.is_active());
    assert_eq!(blackout.reason(), None);
    blackout.remove_exempt_channel(512)?;
    assert!(blackout.exempt_channels().is_empty());
    Ok(())
}

#[test]
fn strobe_bpm_division_and_waveforms() -> Result<(), DmxError> {
    let mut targets = BTreeSet::new();
    targets.insert(1);
    targets.insert(2);

    let cfg = StrobeConfig {
        enabled: true,
        division: StrobeDivision::Eighth,
        waveform: StrobeWaveform::Pulse,
        blend_mode: StrobeBlendMode::Override,
        duty_cycle: 0.5,
        phase_offset: 0.0,
        min_value: 20,
        max_value: 220,
        target_channels: targets,
    };

    assert!(matches!(
        StrobeSync::new(10.0, cfg.clone()),
        Err(DmxError::InvalidBpm(_))
    ));
    assert!(matches!(
        StrobeSync::new(f64::NAN, cfg.clone()),
        Err(DmxError::InvalidBpm(_))
    ));

    let mut bad_duty = cfg.clone();
    bad_duty.duty_cycle = 1.5;
    assert!(matches!(
        bad_duty.validate(),
        Err(DmxError::InvalidDutyCycle(_))
    ));

    let mut bad_phase = cfg.clone();
    bad_phase.phase_offset = -0.1;
    assert!(matches!(
        bad_phase.validate(),
        Err(DmxError::InvalidPhaseOffset(_))
    ));

    let mut inverted = cfg.clone();
    inverted.min_value = 200;
    inverted.max_value = 100;
    assert_eq!(
        inverted.validate(),
        Err(DmxError::StrobeRangeInverted {
            min_value: 200,
            max_value: 100
        })
    );

    let mut sync = StrobeSync::new(120.0, cfg)?;
    assert_eq!(sync.compute_level(), 220);

    let lvl_quarter_beat = sync.advance_ms(125);
    assert_eq!(lvl_quarter_beat, 20);
    assert!((sync.beat_phase() - 0.25).abs() < 1e-6);

    sync.realign_beat(2.0);
    assert_eq!(sync.last_level(), 220);

    let mut frame = DmxFrame::new(0);
    frame.set(1, 100)?;
    sync.apply_to_frame(&mut frame);
    assert_eq!(frame.get(1)?, 220);

    let mut mult_cfg = sync.config().clone();
    mult_cfg.blend_mode = StrobeBlendMode::Multiply;
    mult_cfg.waveform = StrobeWaveform::Square;
    sync.set_config(mult_cfg)?;
    sync.set_bpm(140.0)?;
    assert_eq!(sync.bpm(), 140.0);

    let mut frame2 = DmxFrame::new(0);
    frame2.set(1, 255)?;
    sync.apply_to_frame(&mut frame2);
    assert_eq!(frame2.get(1)?, 220);

    assert_eq!(StrobeWaveform::SawDown.sample(0.25, 0.5), 0.75);
    assert_eq!(StrobeWaveform::Triangle.sample(0.25, 0.5), 0.5);
    assert_eq!(StrobeWaveform::Triangle.sample(0.75, 0.5), 0.5);
    assert_eq!(StrobeDivision::Whole.cycles_per_beat(), 0.25);
    assert_eq!(StrobeDivision::Sixteenth.cycles_per_beat(), 4.0);
    assert_eq!(StrobeDivision::TripletQuarter.cycles_per_beat(), 1.5);
    assert_eq!(StrobeDivision::TripletEighth.cycles_per_beat(), 3.0);
    assert!((StrobeDivision::DottedEighth.cycles_per_beat() - (4.0 / 3.0)).abs() < 1e-9);
    Ok(())
}

#[test]
fn stage_controller_end_to_end_pipeline() -> Result<(), DmxError> {
    let mut merge = ChannelMergeConfig::new(MergeMode::Htp);
    merge.set_channel_mode(3, MergeMode::Ltp)?;

    let mut strobe_targets = BTreeSet::new();
    strobe_targets.insert(1);

    let strobe_cfg = StrobeConfig {
        enabled: true,
        division: StrobeDivision::Quarter,
        waveform: StrobeWaveform::Pulse,
        blend_mode: StrobeBlendMode::Htp,
        duty_cycle: 0.5,
        phase_offset: 0.0,
        min_value: 0,
        max_value: 255,
        target_channels: strobe_targets,
    };

    let mut ctrl = StageDmxController::new(2, merge, 120.0, strobe_cfg)?;

    let mut cue_vals = BTreeMap::new();
    cue_vals.insert(1, 100);
    cue_vals.insert(2, 180);
    cue_vals.insert(3, 50);
    ctrl.cue_stack_mut().push_cue(Cue::new(
        1,
        "主歌".to_string(),
        0,
        0,
        FadeCurve::Linear,
        cue_vals,
    )?)?;

    let mut layer_vals = BTreeMap::new();
    layer_vals.insert(2, 210);
    layer_vals.insert(3, 199);
    ctrl.upsert_layer(10, "手动推杆".to_string(), 5, true, layer_vals)?;

    let mut bad_layer = BTreeMap::new();
    bad_layer.insert(0, 10);
    assert_eq!(
        ctrl.upsert_layer(11, "非法".to_string(), 1, true, bad_layer),
        Err(DmxError::LayerChannelInvalid(0))
    );

    assert_eq!(ctrl.go_next_cue()?, 1);
    let snap1 = ctrl.tick(0)?;
    assert_eq!(snap1.universe, 2);
    assert_eq!(snap1.active_cue_id, Some(1));
    assert_eq!(snap1.strobe_level, 255);
    assert_eq!(ctrl.frame().get(1)?, 255);
    assert_eq!(ctrl.frame().get(2)?, 210);
    assert_eq!(ctrl.frame().get(3)?, 199);

    let snap2 = ctrl.tick(250)?;
    assert_eq!(snap2.strobe_level, 0);
    assert_eq!(ctrl.frame().get(1)?, 100);

    ctrl.blackout_mut().add_exempt_channel(512)?;
    ctrl.engage_blackout("安全演练".to_string());
    assert_eq!(ctrl.go_next_cue(), Err(DmxError::BlackoutLocked));
    assert_eq!(ctrl.go_prev_cue(), Err(DmxError::BlackoutLocked));
    assert_eq!(ctrl.jump_to_cue(1), Err(DmxError::BlackoutLocked));

    let snap3 = ctrl.tick(0)?;
    assert!(snap3.blackout_active);
    assert_eq!(ctrl.frame().get(1)?, 0);
    assert_eq!(ctrl.frame().get(2)?, 0);
    assert_eq!(ctrl.frame().get(3)?, 0);

    assert_eq!(
        ctrl.release_blackout(false),
        Err(DmxError::BlackoutConfirmRequired)
    );
    ctrl.release_blackout(true)?;
    let _ = ctrl.remove_layer(10)?;
    assert_eq!(ctrl.remove_layer(10), Err(DmxError::LayerNotFound(10)));

    let snap4 = ctrl.tick(0)?;
    assert!(!snap4.blackout_active);
    assert_eq!(ctrl.frame().get(2)?, 180);
    assert_eq!(ctrl.frame().get(3)?, 50);
    Ok(())
}

#[test]
fn chinese_error_messages_are_non_empty() {
    let errors = [
        DmxError::InvalidChannel(0),
        DmxError::InvalidFrameLength(10),
        DmxError::InvalidStartCode(1),
        DmxError::CueNotFound(9),
        DmxError::DuplicateCueId(9),
        DmxError::EmptyCueStack,
        DmxError::InvalidBpm("0".to_string()),
        DmxError::InvalidDutyCycle("2".to_string()),
        DmxError::InvalidPhaseOffset("-1".to_string()),
        DmxError::InvalidFadeCurveValue,
        DmxError::BlackoutLocked,
        DmxError::BlackoutConfirmRequired,
        DmxError::StrobeRangeInverted {
            min_value: 20,
            max_value: 10,
        },
        DmxError::LayerNotFound(4),
        DmxError::LayerChannelInvalid(0),
    ];

    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}
