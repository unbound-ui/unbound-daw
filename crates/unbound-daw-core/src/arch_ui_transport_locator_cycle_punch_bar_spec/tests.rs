use super::*;

fn must_ok<T, E: fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    match res {
        Ok(val) => Ok(val),
        Err(err) => Err(format!("预期成功但返回错误：{}", err)),
    }
}

fn default_viewport() -> ViewportMetrics {
    ViewportMetrics {
        origin_tick: 0,
        pixels_per_tick: 0.05,
        viewport_width_px: 1200.0,
        bar_top_px: 0.0,
        cycle_lane_height_px: 20.0,
        punch_lane_height_px: 18.0,
        cue_lane_height_px: 16.0,
        handle_hit_radius_px: 6.0,
        min_visible_bar_width_px: 4.0,
    }
}

fn default_state() -> Result<TransportBarState, String> {
    let sig = must_ok(TimeSignature::new(4, 4))?;
    must_ok(TransportBarState::new(960, sig, 960 * 4 * 32))
}

#[test]
fn test_time_signature_and_snap_resolutions() -> Result<(), String> {
    let sig_4_4 = must_ok(TimeSignature::new(4, 4))?;
    assert_eq!(sig_4_4.ticks_per_beat(960), 960);
    assert_eq!(sig_4_4.ticks_per_bar(960), 3840);

    let sig_6_8 = must_ok(TimeSignature::new(6, 8))?;
    assert_eq!(sig_6_8.ticks_per_beat(960), 480);
    assert_eq!(sig_6_8.ticks_per_bar(960), 2880);

    assert_eq!(SnapResolution::Off.snap_tick(123, 960, sig_4_4), 123);
    assert_eq!(SnapResolution::Bar.snap_tick(2100, 960, sig_4_4), 3840);
    assert_eq!(SnapResolution::HalfBar.snap_tick(1000, 960, sig_4_4), 1920);
    assert_eq!(SnapResolution::Beat.snap_tick(1440, 960, sig_4_4), 1920);
    assert_eq!(SnapResolution::Eighth.snap_tick(250, 960, sig_4_4), 480);
    assert_eq!(SnapResolution::Sixteenth.snap_tick(130, 960, sig_4_4), 240);
    assert_eq!(
        SnapResolution::ThirtySecond.snap_tick(70, 960, sig_4_4),
        120
    );
    assert_eq!(
        SnapResolution::TripletEighth.snap_tick(200, 960, sig_4_4),
        320
    );
    assert_eq!(
        SnapResolution::TripletSixteenth.snap_tick(90, 960, sig_4_4),
        160
    );

    let bad_sig = TimeSignature::new(0, 3);
    assert!(bad_sig.is_err());
    if let Err(err) = bad_sig {
        assert!(err.to_string().contains("拍号无效"));
    }

    let bad_ppq = TransportBarState::new(32, sig_4_4, 3840);
    assert!(bad_ppq.is_err());
    if let Err(err) = bad_ppq {
        assert!(err.message_zh().contains("PPQ"));
    }

    let bad_end = TransportBarState::new(960, sig_4_4, 0);
    assert!(bad_end.is_err());
    Ok(())
}

#[test]
fn test_cycle_and_punch_validation_and_linking() -> Result<(), String> {
    let mut state = default_state()?;
    must_ok(state.validate())?;
    assert_eq!(state.cycle.status(), RangeStatus::Active);
    assert_eq!(state.punch.status(), RangeStatus::Disabled);

    must_ok(state.set_punch_auto_link(true))?;
    must_ok(state.set_cycle_bounds(3840, 7680))?;
    assert_eq!(state.punch.effective_bounds(state.cycle), (3840, 7680));

    must_ok(state.swap_cycle_locators())?;
    assert!(state.cycle.is_inverted());
    assert_eq!(state.cycle.status(), RangeStatus::InvertedSkip);
    assert_eq!(state.cycle.normalized_bounds(), (3840, 7680));
    assert_eq!(state.punch.effective_bounds(state.cycle), (3840, 7680));

    state.cycle.allow_inverted_skip = false;
    let err_inv = state.set_cycle_bounds(7680, 3840);
    assert!(err_inv.is_err());
    if let Err(err) = err_inv {
        assert!(err.message_zh().contains("禁止反向区间"));
    }

    state.cycle.allow_inverted_skip = true;
    state.cycle.locked = true;
    assert_eq!(state.cycle.status(), RangeStatus::Locked);
    let err_locked = state.set_cycle_bounds(0, 3840);
    assert!(err_locked.is_err());
    if let Err(err) = err_locked {
        assert!(err.message_zh().contains("循环区间条已锁定"));
    }

    state.punch.locked = true;
    assert_eq!(state.punch.status(), RangeStatus::Locked);
    assert!(state.set_punch_bounds(960, 1920).is_err());
    assert!(state.set_punch_auto_link(false).is_err());

    state.punch.locked = false;
    must_ok(state.set_punch_bounds(1920, 5760))?;
    assert!(!state.punch.auto_link_to_cycle);
    assert!(state.set_punch_bounds(1920, 1920).is_err());
    assert!(state.set_punch_bounds(5760, 1920).is_err());
    Ok(())
}

#[test]
fn test_cue_locators_hotkeys_and_jumps() -> Result<(), String> {
    let mut state = default_state()?;
    must_ok(state.set_cycle_bounds(3840, 11520))?;
    must_ok(state.set_punch_bounds(4800, 9600))?;
    state.punch.punch_in_enabled = true;
    state.punch.punch_out_enabled = true;
    state.punch.pre_roll_ticks = 960;
    state.punch.post_roll_ticks = 480;

    let cue1 = must_ok(CueLocator::new(1, 1920, "主歌入口", Some(1)))?;
    let cue2 = must_ok(CueLocator::new(2, 7680, "副歌高潮", Some(2)))?;
    must_ok(state.add_cue_locator(cue1))?;
    must_ok(state.add_cue_locator(cue2))?;

    assert!(CueLocator::new(3, 960, "   ", None).is_err());
    assert!(CueLocator::new(3, 960, "越界槽位", Some(10)).is_err());
    let dup_slot = must_ok(CueLocator::new(3, 960, "重复槽位", Some(1)))?;
    assert!(state.add_cue_locator(dup_slot).is_err());

    assert_eq!(
        must_ok(state.jump_to_locator(LocatorRole::LeftLocator))?,
        3840
    );
    assert_eq!(
        must_ok(state.jump_to_locator(LocatorRole::RightLocator))?,
        11520
    );
    assert_eq!(must_ok(state.jump_to_locator(LocatorRole::PunchIn))?, 4800);
    assert_eq!(must_ok(state.jump_to_locator(LocatorRole::PunchOut))?, 9600);
    assert_eq!(
        must_ok(state.jump_to_locator(LocatorRole::PreRollStart))?,
        3840
    );
    assert_eq!(
        must_ok(state.jump_to_locator(LocatorRole::PostRollEnd))?,
        10080
    );
    assert_eq!(
        must_ok(state.jump_to_locator(LocatorRole::CueMarker(2)))?,
        7680
    );
    assert_eq!(must_ok(state.jump_to_cue_hotkey(1))?, 1920);
    assert!(state.jump_to_cue_hotkey(9).is_err());

    must_ok(state.move_cue_locator(1, 2400))?;
    assert_eq!(must_ok(state.jump_to_cue_hotkey(1))?, 2400);

    if let Some(c) = state.cue_locators.get_mut(&1) {
        c.locked = true;
    }
    assert!(state.move_cue_locator(1, 2880).is_err());
    assert!(state.remove_cue_locator(1).is_err());

    let removed = must_ok(state.remove_cue_locator(2))?;
    assert_eq!(removed.id, 2);
    assert!(state.jump_to_locator(LocatorRole::CueMarker(2)).is_err());
    Ok(())
}

#[test]
fn test_hit_testing_and_drag_lifecycle() -> Result<(), String> {
    let mut state = default_state()?;
    let vp = default_viewport();
    must_ok(state.set_cycle_bounds(3840, 7680))?;
    must_ok(state.set_punch_bounds(4800, 6720))?;
    let cue = must_ok(CueLocator::new(7, 5760, "桥段", Some(3)))?;
    must_ok(state.add_cue_locator(cue))?;

    let left_x = vp.tick_to_x(3840);
    let hit_left = must_ok(state.hit_test(vp, left_x + 2.0, 10.0))?;
    assert_eq!(hit_left.handle, DragHandleKind::CycleLeftEdge);

    let body_x = vp.tick_to_x(5760);
    let hit_body = must_ok(state.hit_test(vp, body_x, 10.0))?;
    assert_eq!(hit_body.handle, DragHandleKind::CycleBody);

    let punch_in_x = vp.tick_to_x(4800);
    let hit_pin = must_ok(state.hit_test(vp, punch_in_x, 28.0))?;
    assert_eq!(hit_pin.handle, DragHandleKind::PunchInEdge);

    let cue_x = vp.tick_to_x(5760);
    let hit_cue = must_ok(state.hit_test(vp, cue_x + 1.0, 44.0))?;
    assert_eq!(hit_cue.handle, DragHandleKind::CueLocatorPin(7));

    let hit_scrub = must_ok(state.hit_test(vp, 5.0, 10.0))?;
    assert_eq!(hit_scrub.handle, DragHandleKind::PlayheadScrub);

    must_ok(state.begin_drag(vp, left_x, 10.0))?;
    assert!(state.begin_drag(vp, left_x, 10.0).is_err());

    let flip_x = vp.tick_to_x(9600);
    let preview = must_ok(state.update_drag(
        vp,
        flip_x,
        DragModifiers {
            bypass_snap: false,
            fine_adjust: false,
            preserve_span_slide: false,
            allow_edge_flip: true,
        },
    ))?;
    assert!(preview.cycle.is_inverted());
    assert!(preview.flipped_cycle_inverted);
    assert_eq!(preview.cycle.left_tick, 9600);

    must_ok(state.cancel_drag())?;
    assert_eq!(state.cycle.left_tick, 3840);
    assert!(!state.cycle.is_inverted());

    must_ok(state.begin_drag(vp, body_x, 10.0))?;
    let slide_target_x = vp.tick_to_x(7680);
    let _ = must_ok(state.update_drag(
        vp,
        slide_target_x,
        DragModifiers {
            bypass_snap: false,
            fine_adjust: false,
            preserve_span_slide: true,
            allow_edge_flip: false,
        },
    ))?;
    let committed = must_ok(state.commit_drag())?;
    assert_eq!(committed.cycle.span_ticks(), 3840);
    assert_eq!(committed.cycle.left_tick, 5760);
    assert_eq!(committed.cycle.right_tick, 9600);

    must_ok(state.begin_drag(vp, cue_x, 44.0))?;
    let fine_x = cue_x + 40.0;
    let cue_preview = must_ok(state.update_drag(
        vp,
        fine_x,
        DragModifiers {
            bypass_snap: true,
            fine_adjust: true,
            preserve_span_slide: false,
            allow_edge_flip: false,
        },
    ))?;
    assert_eq!(cue_preview.cue_tick, Some(5960));
    must_ok(state.commit_drag())?;
    if let Some(updated_cue) = state.cue_locators.get(&7) {
        assert_eq!(updated_cue.tick, 5960);
    } else {
        return Err("未找到已更新的记忆定位点 #7".to_string());
    }
    Ok(())
}

#[test]
fn test_transport_cycle_wrap_skip_and_punch_gate() -> Result<(), String> {
    let mut state = default_state()?;
    must_ok(state.set_cycle_bounds(1920, 5760))?;
    must_ok(state.set_punch_bounds(2880, 4800))?;
    state.punch.punch_in_enabled = true;
    state.punch.punch_out_enabled = true;
    state.punch.pre_roll_ticks = 960;
    state.punch.post_roll_ticks = 480;
    state.is_playing = true;
    state.is_recording = true;
    state.playhead_tick = 1920;

    let step = state.advance_transport(4800);
    assert_eq!(step.jumps.len(), 1);
    assert_eq!(step.jumps[0].trigger_tick, 5760);
    assert_eq!(step.jumps[0].target_tick, 1920);
    assert!(!step.jumps[0].is_skip_jump);
    assert_eq!(step.final_tick, 2880);
    assert_eq!(step.final_gate_state, RecordingGateState::PunchingIn);

    let has_pre_roll = step
        .segments
        .iter()
        .any(|s| s.gate_state == RecordingGateState::PreRoll && !s.recording_active);
    let has_recording = step
        .segments
        .iter()
        .any(|s| s.recording_active && s.start_tick == 2880 && s.end_tick == 4800);
    let has_post_roll = step
        .segments
        .iter()
        .any(|s| s.gate_state == RecordingGateState::PostRoll || s.start_tick == 4800);
    assert!(has_pre_roll);
    assert!(has_recording);
    assert!(has_post_roll);

    must_ok(state.swap_cycle_locators())?;
    state.is_recording = false;
    state.playhead_tick = 960;
    let skip_step = state.advance_transport(1920);
    assert_eq!(skip_step.jumps.len(), 1);
    assert!(skip_step.jumps[0].is_skip_jump);
    assert_eq!(skip_step.jumps[0].trigger_tick, 1920);
    assert_eq!(skip_step.jumps[0].target_tick, 5760);
    assert_eq!(skip_step.final_tick, 6720);
    Ok(())
}

#[test]
fn test_render_plan_themes_and_deterministic_checksum() -> Result<(), String> {
    let mut state = default_state()?;
    let vp = default_viewport();
    must_ok(state.set_cycle_bounds(1920, 7680))?;
    must_ok(state.set_punch_bounds(2880, 5760))?;
    state.punch.punch_in_enabled = true;
    state.punch.punch_out_enabled = true;
    state.punch.pre_roll_ticks = 960;
    state.punch.post_roll_ticks = 960;
    state.is_recording = true;
    state.playhead_tick = 3840;
    must_ok(state.add_cue_locator(must_ok(CueLocator::new(10, 4800, "间奏", Some(4)))?))?;

    let dark = TransportBarPalette::for_theme(TransportBarTheme::DarkStudio);
    let hc = TransportBarPalette::for_theme(TransportBarTheme::HighContrast);
    let light = TransportBarPalette::for_theme(TransportBarTheme::LightArrange);
    assert_ne!(dark.cycle_active_fill, hc.cycle_active_fill);
    assert_ne!(dark.cycle_active_fill, light.cycle_active_fill);
    assert_eq!(dark.cycle_active_fill.with_alpha(255).a, 255);

    let plan_a = must_ok(state.compute_render_plan(vp, dark))?;
    let plan_b = must_ok(state.compute_render_plan(vp, dark))?;
    assert_eq!(plan_a.layout_checksum, plan_b.layout_checksum);
    assert!(
        plan_a
            .primitives
            .iter()
            .any(|p| p.kind == RenderPrimitiveKind::CycleFill)
    );
    assert!(
        plan_a
            .primitives
            .iter()
            .any(|p| p.kind == RenderPrimitiveKind::PunchFill)
    );
    assert!(
        plan_a
            .primitives
            .iter()
            .any(|p| p.kind == RenderPrimitiveKind::PreRollStrip)
    );
    assert!(
        plan_a
            .primitives
            .iter()
            .any(|p| p.kind == RenderPrimitiveKind::PostRollStrip)
    );
    assert!(
        plan_a
            .primitives
            .iter()
            .any(|p| p.kind == RenderPrimitiveKind::CueLocatorPin)
    );
    assert!(
        plan_a
            .primitives
            .iter()
            .any(|p| p.kind == RenderPrimitiveKind::PlayheadCursor)
    );

    let plan_hc = must_ok(state.compute_render_plan(vp, hc))?;
    assert_ne!(plan_a.layout_checksum, plan_hc.layout_checksum);

    let r1 = vp.cycle_lane_rect();
    let r2 = vp.punch_lane_rect();
    assert!(!r1.intersects(r2));
    assert_eq!(vp.total_height_px(), 54.0);
    Ok(())
}

#[test]
fn test_conflict_audit_and_viewport_error_paths() -> Result<(), String> {
    let mut state = default_state()?;
    must_ok(state.set_cycle_bounds(3840, 7680))?;
    must_ok(state.set_punch_bounds(960, 9600))?;
    state.punch.punch_in_enabled = true;
    state.punch.punch_out_enabled = false;
    state.punch.pre_roll_ticks = 1920;
    state.is_recording = true;
    must_ok(state.swap_cycle_locators())?;

    let report = state.audit_bar_state();
    assert!(!report.is_clean);
    assert!(
        report
            .conflicts
            .contains(&BarConflictCode::PunchExceedsCycleBounds)
    );
    assert!(
        report
            .conflicts
            .contains(&BarConflictCode::OpenEndedPunchInOnly)
    );
    assert!(
        report
            .conflicts
            .contains(&BarConflictCode::PreRollClampedAtZero)
    );
    assert!(
        report
            .conflicts
            .contains(&BarConflictCode::InvertedCycleWhileRecording)
    );
    for code in &report.conflicts {
        assert!(!code.description_zh().is_empty());
    }

    let mut bad_vp = default_viewport();
    bad_vp.pixels_per_tick = 0.0;
    assert!(bad_vp.validate().is_err());

    let mut nan_vp = default_viewport();
    nan_vp.viewport_width_px = f64::NAN;
    assert!(nan_vp.validate().is_err());

    let ok_vp = default_viewport();
    assert!(state.hit_test(ok_vp, f64::INFINITY, 10.0).is_err());
    assert!(state.hit_test(ok_vp, 10.0, f64::NAN).is_err());
    assert!(state.commit_drag().is_err());
    assert!(state.cancel_drag().is_err());
    Ok(())
}
