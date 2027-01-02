use super::*;

fn make_spec() -> Result<CycleSkipJumpSpec, JumpError> {
    let sr = SampleRateHz::new(48_000)?;
    CycleSkipJumpSpec::new(sr, LookaheadConfig::default())
}

#[test]
fn sample_rate_validation_zh_error() {
    assert!(SampleRateHz::new(48_000).is_ok());
    let err = SampleRateHz::new(8_000);
    assert_eq!(err, Err(JumpError::InvalidSampleRate(8_000)));
    if let Err(e) = err {
        assert!(e.to_string().contains("采样率超出允许范围"));
    }
}

#[test]
fn config_validation_rejects_bad_fade_frames() {
    let mut cfg = LookaheadConfig::default();
    cfg.fade_frames = 16;
    let err = cfg.validate();
    assert_eq!(
        err,
        Err(JumpError::InvalidFadeFrames {
            value: 16,
            min: 64,
            max: 4_800,
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("淡化帧数超出允许范围"));
    }
}

#[test]
fn locator_cycle_and_inverted_skip_modes() -> Result<(), JumpError> {
    let mut spec = make_spec()?;
    assert_eq!(spec.active_mode(), LocatorMode::Disabled);
    assert_eq!(spec.mode_label_zh(), "已禁用");

    let mode = spec.set_locators(0, 960, 2880, true, true, String::from("主歌循环"))?;
    assert_eq!(mode, LocatorMode::Cycle);
    assert_eq!(spec.mode_label_zh(), "循环播放");
    assert_eq!(spec.revision(), 1);

    let mode_skip = spec.set_locators(1, 2880, 960, true, true, String::from("反向跳过"))?;
    assert_eq!(mode_skip, LocatorMode::SkipRange);
    assert_eq!(spec.mode_label_zh(), "反向跳过区间");
    assert_eq!(spec.revision(), 2);

    let disabled_err = spec.set_locators(2, 2880, 960, true, false, String::from("禁止反向"));
    assert_eq!(
        disabled_err,
        Err(JumpError::InvertedLocatorsDisabled {
            left: 2880,
            right: 960,
        })
    );
    if let Err(e) = disabled_err {
        assert!(e.to_string().contains("已禁止反向定位点跳过模式"));
    }
    Ok(())
}

#[test]
fn revision_conflict_rejected() -> Result<(), JumpError> {
    let mut spec = make_spec()?;
    spec.set_locators(0, 0, 1920, true, true, String::from("区间"))?;
    let err = spec.toggle_cycle_enabled(0, false);
    assert_eq!(
        err,
        Err(JumpError::RevisionConflict {
            expected: 0,
            actual: 1,
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("规格修订号冲突"));
    }
    Ok(())
}

#[test]
fn normal_cycle_wrap_single_and_multi_segment() -> Result<(), JumpError> {
    let mut spec = make_spec()?;
    spec.set_locators(0, 1000, 2000, true, true, String::from("副歌"))?;

    let plan = spec.plan_block(1500, 1200)?;
    assert_eq!(plan.total_covered_ticks, 1200);
    assert_eq!(plan.next_cursor_tick, 1700);
    assert_eq!(plan.segments.len(), 2);
    assert_eq!(plan.jumps.len(), 1);
    assert_eq!(plan.jumps[0].direction, JumpDirection::BackwardToLeft);
    assert_eq!(plan.jumps[0].trigger, JumpTriggerKind::CycleWrap);
    assert_eq!(plan.jumps[0].from_tick, 2000);
    assert_eq!(plan.jumps[0].to_tick, 1000);
    assert_eq!(spec.cycle_wrap_count(), 1);

    let multi = spec.plan_block(1000, 2500)?;
    assert_eq!(multi.total_covered_ticks, 2500);
    assert_eq!(multi.next_cursor_tick, 1500);
    assert_eq!(multi.jumps.len(), 2);
    assert_eq!(multi.segments.len(), 3);
    assert_eq!(spec.cycle_wrap_count(), 3);
    Ok(())
}

#[test]
fn playback_past_cycle_right_does_not_wrap() -> Result<(), JumpError> {
    let mut spec = make_spec()?;
    spec.set_locators(0, 1000, 2000, true, true, String::from("主歌"))?;

    let plan = spec.plan_block(2500, 800)?;
    assert!(plan.jumps.is_empty());
    assert_eq!(plan.segments.len(), 1);
    assert_eq!(plan.next_cursor_tick, 3300);
    assert_eq!(plan.total_covered_ticks, 800);
    Ok(())
}

#[test]
fn inverted_locator_acts_as_forward_skip_range() -> Result<(), JumpError> {
    let mut spec = make_spec()?;
    spec.set_locators(0, 2000, 1000, true, true, String::from("跳过间奏"))?;

    let plan = spec.plan_block(600, 1000)?;
    assert_eq!(plan.total_covered_ticks, 1000);
    assert_eq!(plan.next_cursor_tick, 2600);
    assert_eq!(plan.jumps.len(), 1);
    assert_eq!(plan.jumps[0].direction, JumpDirection::ForwardOverSkip);
    assert_eq!(plan.jumps[0].trigger, JumpTriggerKind::InvertedLocatorSkip);
    assert_eq!(plan.jumps[0].from_tick, 1000);
    assert_eq!(plan.jumps[0].to_tick, 2000);
    assert_eq!(spec.skip_bypass_count(), 1);

    let inside = spec.plan_block(1200, 400)?;
    assert_eq!(inside.jumps.len(), 1);
    assert_eq!(inside.jumps[0].from_tick, 1200);
    assert_eq!(inside.jumps[0].to_tick, 2000);
    assert_eq!(inside.next_cursor_tick, 2400);
    Ok(())
}

#[test]
fn named_skip_ranges_merge_overlap_and_chain() -> Result<(), JumpError> {
    let mut spec = make_spec()?;
    spec.add_skip_range(
        0,
        NamedSkipRange {
            id: SkipRangeId(1),
            start_tick: 500,
            end_tick: 900,
            enabled: true,
            priority: 1,
            label: String::from("前段静音"),
            fade_override: Some(CrossfadeShape::RaisedCosine),
        },
    )?;
    spec.add_skip_range(
        1,
        NamedSkipRange {
            id: SkipRangeId(2),
            start_tick: 800,
            end_tick: 1200,
            enabled: true,
            priority: 2,
            label: String::from("重叠跳过"),
            fade_override: None,
        },
    )?;
    spec.add_skip_range(
        2,
        NamedSkipRange {
            id: SkipRangeId(3),
            start_tick: 1400,
            end_tick: 1600,
            enabled: true,
            priority: 1,
            label: String::from("二段跳过"),
            fade_override: None,
        },
    )?;

    let merged = spec.merged_active_skip_ranges();
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[0], (500, 1200, Some(SkipRangeId(1))));
    assert_eq!(merged[1], (1400, 1600, Some(SkipRangeId(3))));

    let plan = spec.plan_block(200, 1000)?;
    assert_eq!(plan.total_covered_ticks, 1000);
    assert_eq!(plan.jumps.len(), 2);
    assert_eq!(plan.jumps[0].from_tick, 500);
    assert_eq!(plan.jumps[0].to_tick, 1200);
    assert_eq!(plan.jumps[0].fade_shape, CrossfadeShape::RaisedCosine);
    assert_eq!(plan.jumps[1].trigger, JumpTriggerKind::ChainedSkipBypass);
    assert_eq!(plan.jumps[1].from_tick, 1400);
    assert_eq!(plan.jumps[1].to_tick, 1600);
    assert_eq!(plan.next_cursor_tick, 2100);
    Ok(())
}

#[test]
fn skip_range_crud_errors_and_toggle() -> Result<(), JumpError> {
    let mut spec = make_spec()?;
    let range = NamedSkipRange {
        id: SkipRangeId(42),
        start_tick: 100,
        end_tick: 300,
        enabled: true,
        priority: 0,
        label: String::from("测试区间"),
        fade_override: None,
    };
    spec.add_skip_range(0, range.clone())?;
    assert_eq!(
        spec.add_skip_range(1, range),
        Err(JumpError::DuplicateSkipRange(42))
    );
    spec.set_skip_range_enabled(1, SkipRangeId(42), false)?;
    assert!(spec.merged_active_skip_ranges().is_empty());

    let removed = spec.remove_skip_range(2, SkipRangeId(42))?;
    assert_eq!(removed.id, SkipRangeId(42));
    assert_eq!(
        spec.remove_skip_range(3, SkipRangeId(42)),
        Err(JumpError::SkipRangeNotFound(42))
    );
    Ok(())
}

#[test]
fn cycle_and_skip_range_coexist_without_loop() -> Result<(), JumpError> {
    let mut spec = make_spec()?;
    spec.set_locators(0, 1000, 3000, true, true, String::from("总循环"))?;
    spec.add_skip_range(
        1,
        NamedSkipRange {
            id: SkipRangeId(7),
            start_tick: 1500,
            end_tick: 2500,
            enabled: true,
            priority: 1,
            label: String::from("中间略过"),
            fade_override: None,
        },
    )?;

    let plan = spec.plan_block(1000, 1500)?;
    assert_eq!(plan.total_covered_ticks, 1500);
    assert_eq!(plan.jumps.len(), 2);
    assert_eq!(plan.jumps[0].direction, JumpDirection::ForwardOverSkip);
    assert_eq!(plan.jumps[1].direction, JumpDirection::BackwardToLeft);
    assert_eq!(plan.next_cursor_tick, 1500);
    spec.verify_invariants()?;
    Ok(())
}

#[test]
fn crossfade_energy_and_click_free_transition() -> Result<(), JumpError> {
    let shapes = [CrossfadeShape::EqualPower, CrossfadeShape::Hanning];
    for shape in shapes {
        for step in 0..=20 {
            let p = (step as f64) / 20.0;
            let (go, gi) = crossfade_gains(shape, p)?;
            let energy = go * go + gi * gi;
            assert!((energy - 1.0).abs() <= 1e-9);
        }
    }

    let (lin_o, lin_i) = crossfade_gains(CrossfadeShape::Linear, 0.25)?;
    assert!((lin_o + lin_i - 1.0).abs() <= 1e-12);

    let (rc_o, rc_i) = crossfade_gains(CrossfadeShape::RaisedCosine, 0.5)?;
    assert!((rc_o - 0.5).abs() <= 1e-9);
    assert!((rc_i - 0.5).abs() <= 1e-9);

    assert_eq!(
        crossfade_gains(CrossfadeShape::EqualPower, f64::NAN),
        Err(JumpError::InvalidGainValue)
    );

    let outgoing = vec![0.8_f64; 128];
    let incoming = vec![-0.8_f64; 128];
    let mut blended = vec![0.0_f64; 128];
    let written = render_click_free_transition(
        &outgoing,
        &incoming,
        &mut blended,
        CrossfadeShape::EqualPower,
    )?;
    assert_eq!(written, 128);
    let max_delta = estimate_max_step_delta(&blended);
    assert!(max_delta < 0.05);
    Ok(())
}

#[test]
fn zero_crossing_detection_policies() {
    let wave = [-0.5, -0.2, 0.1, 0.6, 0.3, -0.1, -0.7];
    let nearest = find_zero_crossing(&wave, ZeroCrossPolicy::NearestWithinWindow, 7);
    assert!(nearest.is_some());
    if let Some(m) = nearest {
        assert_eq!(m.polarity, 1);
        assert_eq!(m.offset_frames, 2);
    }

    let falling = find_zero_crossing(&wave, ZeroCrossPolicy::FallingOnly, 7);
    assert!(falling.is_some());
    if let Some(m) = falling {
        assert_eq!(m.polarity, -1);
        assert_eq!(m.offset_frames, 5);
    }

    assert_eq!(
        find_zero_crossing(&wave, ZeroCrossPolicy::Disabled, 7),
        None
    );
}

#[test]
fn manual_relocate_and_history_trim() -> Result<(), JumpError> {
    let mut spec = make_spec()?;
    spec.set_max_history(2);
    let out_buf = [0.4, 0.2, 0.0, -0.2];
    let in_buf = [-0.3, -0.05, 0.2, 0.5];

    let e1 = spec.plan_manual_relocate(100, 500, &out_buf, &in_buf)?;
    assert_eq!(e1.trigger, JumpTriggerKind::ManualRelocate);
    assert_eq!(e1.zero_cross_offset, Some(1));

    spec.plan_manual_relocate(500, 900, &out_buf, &in_buf)?;
    spec.plan_manual_relocate(900, 1200, &out_buf, &in_buf)?;
    assert_eq!(spec.jump_history().len(), 2);
    assert_eq!(spec.jump_history()[0].sequence, 2);
    assert_eq!(spec.jump_history()[1].sequence, 3);

    spec.reset_telemetry();
    assert!(spec.jump_history().is_empty());
    assert_eq!(spec.cycle_wrap_count(), 0);
    assert_eq!(spec.skip_bypass_count(), 0);
    Ok(())
}

#[test]
fn plan_digest_is_deterministic() -> Result<(), JumpError> {
    let mut s1 = make_spec()?;
    let mut s2 = make_spec()?;
    s1.set_locators(0, 500, 1500, true, true, String::from("确定性"))?;
    s2.set_locators(0, 500, 1500, true, true, String::from("确定性"))?;
    let p1 = s1.plan_block(800, 1200)?;
    let p2 = s2.plan_block(800, 1200)?;
    assert_eq!(p1.audit_digest, p2.audit_digest);
    assert_eq!(p1.segments, p2.segments);
    assert_eq!(p1.jumps, p2.jumps);
    Ok(())
}
