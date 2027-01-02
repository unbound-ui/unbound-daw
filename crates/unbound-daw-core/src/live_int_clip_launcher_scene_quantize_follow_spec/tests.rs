use super::*;

fn build_basic_engine(
    global_quantize: QuantizeGrid,
    seed: u64,
) -> Result<ClipLauncherEngine, LauncherError> {
    let mut engine =
        ClipLauncherEngine::new(124.0, TimeSignature::four_four(), global_quantize, seed)?;
    engine.add_track(TrackChannelSpec::new(TrackId(1), "鼓组")?.with_quantize(global_quantize)?)?;
    engine.add_track(TrackChannelSpec::new(TrackId(2), "贝斯")?.with_quantize(global_quantize)?)?;
    engine
        .add_track(TrackChannelSpec::new(TrackId(3), "合成器")?.with_quantize(global_quantize)?)?;
    engine.add_scene(SceneSpec::new(SceneId(1), "前奏", 0)?)?;
    engine.add_scene(SceneSpec::new(SceneId(2), "主歌", 1)?)?;
    engine.add_scene(SceneSpec::new(SceneId(3), "副歌", 2)?)?;
    engine.add_scene(SceneSpec::new(SceneId(4), "尾声", 3)?)?;
    Ok(engine)
}

fn make_clip(id: u64, name: &str, bars: u64) -> Result<ClipSpec, LauncherError> {
    let length_ticks = bars.saturating_mul(TimeSignature::four_four().ticks_per_bar());
    ClipSpec::new(ClipId(id), name, length_ticks, true)
}

#[test]
fn time_signature_and_musical_position_math() -> Result<(), LauncherError> {
    let ts44 = TimeSignature::new(4, 4)?;
    assert_eq!(ts44.ticks_per_beat(), 960);
    assert_eq!(ts44.ticks_per_bar(), 3840);
    assert_eq!(MusicalPos::from_tick(0).to_bar_beat_tick(ts44), (1, 1, 0));
    assert_eq!(
        MusicalPos::from_tick(3840 + 960 + 240).to_bar_beat_tick(ts44),
        (2, 2, 240)
    );
    let ts38 = TimeSignature::new(3, 8)?;
    assert_eq!(ts38.ticks_per_beat(), 480);
    assert_eq!(ts38.ticks_per_bar(), 1440);
    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());
    Ok(())
}

#[test]
fn quantize_window_exact_early_latch_and_next_boundary() -> Result<(), LauncherError> {
    let ts = TimeSignature::four_four();
    let exact = compute_quantize_window(3840, QuantizeGrid::OneBar, ts, 0, 12)?;
    assert!(exact.exact_boundary);
    assert!(exact.latched_current_boundary);
    assert_eq!(exact.fire_tick, 3840);
    assert_eq!(exact.wait_ticks, 0);

    let early = compute_quantize_window(3848, QuantizeGrid::OneBar, ts, 0, 12)?;
    assert!(!early.exact_boundary);
    assert!(early.latched_current_boundary);
    assert_eq!(early.fire_tick, 3848);
    assert_eq!(early.wait_ticks, 0);

    let queued = compute_quantize_window(1000, QuantizeGrid::OneBar, ts, 0, 12)?;
    assert!(!queued.exact_boundary);
    assert!(!queued.latched_current_boundary);
    assert_eq!(queued.fire_tick, 3840);
    assert_eq!(queued.wait_ticks, 2840);

    let custom = compute_quantize_window(250, QuantizeGrid::CustomTicks(500), ts, 0, 0)?;
    assert_eq!(custom.fire_tick, 500);
    assert!(compute_quantize_window(0, QuantizeGrid::CustomTicks(0), ts, 0, 0).is_err());
    Ok(())
}

#[test]
fn clip_launch_quantized_and_override() -> Result<(), LauncherError> {
    let mut engine = build_basic_engine(QuantizeGrid::OneBar, 42)?;
    let clip_a = make_clip(101, "底鼓A", 2)?;
    let clip_b = make_clip(102, "底鼓B", 2)?.with_launch_spec(
        ClipLaunchSpec::default_trigger()
            .with_quantize(QuantizeResolution::Override(QuantizeGrid::QuarterNote)),
    )?;
    engine.set_slot_clip(SlotCoord::new(TrackId(1), SceneId(1)), clip_a)?;
    engine.set_slot_clip(SlotCoord::new(TrackId(1), SceneId(2)), clip_b)?;

    engine.advance_to_tick(480)?;
    engine.trigger_clip(TrackId(1), SceneId(1), 0.9)?;
    let state_queued = engine.slot_state(SlotCoord::new(TrackId(1), SceneId(1)))?;
    assert!(state_queued.is_queued());
    assert!(engine.active_clip_on_track(TrackId(1)).is_none());

    engine.advance_to_tick(3839)?;
    assert!(engine.active_clip_on_track(TrackId(1)).is_none());
    engine.advance_to_tick(3840)?;
    assert_eq!(
        engine.active_clip_on_track(TrackId(1)).map(|v| (v.0, v.1)),
        Some((SceneId(1), ClipId(101)))
    );

    engine.advance_to_tick(4000)?;
    engine.trigger_clip(TrackId(1), SceneId(2), 0.8)?;
    engine.advance_to_tick(4800)?;
    assert_eq!(
        engine.active_clip_on_track(TrackId(1)).map(|v| (v.0, v.1)),
        Some((SceneId(2), ClipId(102)))
    );
    Ok(())
}

#[test]
fn legato_phase_continuation_wraps_loop_region() -> Result<(), LauncherError> {
    let mut engine = build_basic_engine(QuantizeGrid::QuarterNote, 7)?;
    let clip_a = make_clip(201, "贝斯A", 2)?;
    let clip_b = make_clip(202, "贝斯B", 1)?
        .with_launch_spec(ClipLaunchSpec::default_trigger().legato(true))?;
    engine.set_slot_clip(SlotCoord::new(TrackId(2), SceneId(1)), clip_a)?;
    engine.set_slot_clip(SlotCoord::new(TrackId(2), SceneId(2)), clip_b)?;

    engine.trigger_clip(TrackId(2), SceneId(1), 1.0)?;
    engine.advance_to_tick(4800)?;
    let active_a = engine.active_clip_on_track(TrackId(2));
    assert_eq!(active_a.map(|v| v.2), Some(4800));

    engine.trigger_clip(TrackId(2), SceneId(2), 1.0)?;
    engine.advance_to_tick(4800)?;
    let active_b = engine.active_clip_on_track(TrackId(2));
    assert_eq!(
        active_b.map(|v| (v.0, v.1)),
        Some((SceneId(2), ClipId(202)))
    );
    assert_eq!(active_b.map(|v| v.2), Some(960));
    assert!(engine.diagnostics().total_legato_syncs >= 1);
    Ok(())
}

#[test]
fn scene_launch_applies_tempo_time_sig_and_stop_slots() -> Result<(), LauncherError> {
    let mut engine = build_basic_engine(QuantizeGrid::None, 99)?;
    let drums_1 = make_clip(1, "鼓1", 1)?;
    let bass_1 = make_clip(2, "贝斯1", 1)?;
    let drums_2 = make_clip(3, "鼓2", 1)?;
    engine.set_slot_clip(SlotCoord::new(TrackId(1), SceneId(1)), drums_1)?;
    engine.set_slot_clip(SlotCoord::new(TrackId(2), SceneId(1)), bass_1)?;
    engine.set_slot_clip(SlotCoord::new(TrackId(1), SceneId(2)), drums_2)?;

    engine.set_slot_stop_button(SlotCoord::new(TrackId(3), SceneId(2)), false)?;
    engine.add_scene(
        SceneSpec::new(SceneId(5), "加速段", 4)?
            .with_tempo_override(138.5)?
            .with_time_sig_override(TimeSignature::new(3, 4)?),
    )?;
    engine.set_slot_clip(
        SlotCoord::new(TrackId(1), SceneId(5)),
        make_clip(4, "加速鼓", 1)?,
    )?;

    let summary_1 = engine.trigger_scene(SceneId(1))?;
    assert_eq!(summary_1.queued_clips.len(), 2);
    assert!(engine.active_clip_on_track(TrackId(1)).is_some());
    assert!(engine.active_clip_on_track(TrackId(2)).is_some());

    let summary_2 = engine.trigger_scene(SceneId(2))?;
    assert_eq!(summary_2.queued_clips.len(), 1);
    assert_eq!(summary_2.queued_stops, vec![TrackId(2)]);
    assert!(engine.active_clip_on_track(TrackId(2)).is_none());

    let summary_5 = engine.trigger_scene(SceneId(5))?;
    assert_eq!(summary_5.tempo_applied, Some(13850));
    assert_eq!(summary_5.time_sig_applied, Some(TimeSignature::new(3, 4)?));
    assert_eq!(engine.transport().tempo_bpm, 138.5);
    assert_eq!(engine.transport().time_sig.numerator, 3);
    Ok(())
}

#[test]
fn toggle_and_gate_launch_modes() -> Result<(), LauncherError> {
    let mut engine = build_basic_engine(QuantizeGrid::None, 15)?;
    let toggle_clip = make_clip(301, "切换音色", 1)?
        .with_launch_spec(ClipLaunchSpec::default_trigger().with_mode(LaunchMode::Toggle))?;
    let gate_clip = make_clip(302, "门控音色", 1)?
        .with_launch_spec(ClipLaunchSpec::default_trigger().with_mode(LaunchMode::Gate))?;
    engine.set_slot_clip(SlotCoord::new(TrackId(1), SceneId(1)), toggle_clip)?;
    engine.set_slot_clip(SlotCoord::new(TrackId(2), SceneId(1)), gate_clip)?;

    engine.trigger_clip(TrackId(1), SceneId(1), 1.0)?;
    assert!(engine.active_clip_on_track(TrackId(1)).is_some());
    engine.trigger_clip(TrackId(1), SceneId(1), 1.0)?;
    assert!(engine.active_clip_on_track(TrackId(1)).is_none());

    engine.trigger_clip(TrackId(2), SceneId(1), 1.0)?;
    assert!(engine.active_clip_on_track(TrackId(2)).is_some());
    engine.release_clip_gate(TrackId(2), SceneId(1))?;
    assert!(engine.active_clip_on_track(TrackId(2)).is_none());
    assert!(engine.release_clip_gate(TrackId(1), SceneId(1)).is_err());
    Ok(())
}

#[test]
fn deterministic_follow_action_next_and_stop() -> Result<(), LauncherError> {
    let mut engine = build_basic_engine(QuantizeGrid::None, 1234)?;
    let fa_next = FollowActionSpec::new(
        FollowActionTiming::Beats(2),
        FollowActionSlot::new(FollowActionKind::NextClip, 100)?,
        FollowActionSlot::disabled(),
        8,
    )?;
    let fa_stop = FollowActionSpec::new(
        FollowActionTiming::Beats(2),
        FollowActionSlot::new(FollowActionKind::Stop, 100)?,
        FollowActionSlot::disabled(),
        8,
    )?;

    engine.set_slot_clip(
        SlotCoord::new(TrackId(1), SceneId(1)),
        make_clip(401, "段落1", 2)?.with_follow_action(fa_next)?,
    )?;
    engine.set_slot_clip(
        SlotCoord::new(TrackId(1), SceneId(2)),
        make_clip(402, "段落2", 2)?.with_follow_action(fa_stop)?,
    )?;

    engine.trigger_clip(TrackId(1), SceneId(1), 1.0)?;
    assert_eq!(
        engine.active_clip_on_track(TrackId(1)).map(|v| v.0),
        Some(SceneId(1))
    );

    let decisions_1 = engine.advance_to_tick(1920)?;
    assert_eq!(decisions_1.len(), 1);
    assert_eq!(decisions_1[0].selected_action, FollowActionKind::NextClip);
    assert_eq!(
        decisions_1[0].target,
        Some(SlotCoord::new(TrackId(1), SceneId(2)))
    );
    assert_eq!(
        engine.active_clip_on_track(TrackId(1)).map(|v| v.0),
        Some(SceneId(2))
    );

    let decisions_2 = engine.advance_to_tick(3840)?;
    assert_eq!(decisions_2.len(), 1);
    assert_eq!(decisions_2[0].selected_action, FollowActionKind::Stop);
    assert!(engine.active_clip_on_track(TrackId(1)).is_none());
    Ok(())
}

#[test]
fn deterministic_probabilistic_follow_action_reproducible() -> Result<(), LauncherError> {
    let run_once = |seed: u64| -> Result<Vec<FollowActionKind>, LauncherError> {
        let mut engine = build_basic_engine(QuantizeGrid::None, seed)?;
        let fa = FollowActionSpec::new(
            FollowActionTiming::Beats(1),
            FollowActionSlot::new(FollowActionKind::PlayAgain, 70)?,
            FollowActionSlot::new(FollowActionKind::NextClip, 30)?,
            16,
        )?;
        let fa_loop_back = FollowActionSpec::new(
            FollowActionTiming::Beats(1),
            FollowActionSlot::new(FollowActionKind::FirstClip, 100)?,
            FollowActionSlot::disabled(),
            16,
        )?;
        engine.set_slot_clip(
            SlotCoord::new(TrackId(1), SceneId(1)),
            make_clip(501, "主段", 1)?.with_follow_action(fa)?,
        )?;
        engine.set_slot_clip(
            SlotCoord::new(TrackId(1), SceneId(2)),
            make_clip(502, "过门", 1)?.with_follow_action(fa_loop_back)?,
        )?;
        engine.trigger_clip(TrackId(1), SceneId(1), 1.0)?;
        let decisions = engine.advance_to_tick(960 * 12)?;
        Ok(decisions.into_iter().map(|d| d.selected_action).collect())
    };

    let seq_a = run_once(2027)?;
    let seq_b = run_once(2027)?;
    assert_eq!(seq_a, seq_b);
    assert!(!seq_a.is_empty());
    Ok(())
}

#[test]
fn follow_action_chain_depth_guard_stops_infinite_loop() -> Result<(), LauncherError> {
    let mut engine = build_basic_engine(QuantizeGrid::None, 55)?;
    let fa_self = FollowActionSpec::new(
        FollowActionTiming::Ticks(100),
        FollowActionSlot::new(FollowActionKind::PlayAgain, 100)?,
        FollowActionSlot::disabled(),
        3,
    )?;
    engine.set_slot_clip(
        SlotCoord::new(TrackId(1), SceneId(1)),
        make_clip(601, "循环守卫", 1)?.with_follow_action(fa_self)?,
    )?;
    engine.trigger_clip(TrackId(1), SceneId(1), 1.0)?;
    let decisions = engine.advance_to_tick(1000)?;
    assert!(
        decisions
            .iter()
            .any(|d| d.branch == FollowBranch::FallbackStop)
    );
    assert!(engine.active_clip_on_track(TrackId(1)).is_none());
    Ok(())
}

#[test]
fn stop_all_cancel_pending_and_validation_report() -> Result<(), LauncherError> {
    let mut engine = build_basic_engine(QuantizeGrid::OneBar, 77)?;
    engine.set_slot_clip(
        SlotCoord::new(TrackId(1), SceneId(1)),
        make_clip(701, "鼓", 1)?,
    )?;
    engine.set_slot_clip(
        SlotCoord::new(TrackId(2), SceneId(1)),
        make_clip(702, "贝斯", 1)?,
    )?;
    engine.advance_to_tick(480)?;
    engine.trigger_clip(TrackId(1), SceneId(1), 1.0)?;
    engine.trigger_clip(TrackId(2), SceneId(1), 1.0)?;
    assert_eq!(engine.diagnostics().queued_command_count, 2);

    assert!(engine.cancel_pending_track(TrackId(1))?);
    assert_eq!(engine.diagnostics().queued_command_count, 1);
    assert_eq!(engine.cancel_all_pending(), 1);
    assert_eq!(engine.diagnostics().queued_command_count, 0);

    engine.set_global_quantize(QuantizeGrid::None)?;
    engine.trigger_scene(SceneId(1))?;
    assert_eq!(engine.diagnostics().playing_track_count, 2);

    engine.set_track_soloed(TrackId(1), true)?;
    assert!(engine.is_track_audible(TrackId(1)));
    assert!(!engine.is_track_audible(TrackId(2)));

    engine.set_track_muted(TrackId(1), true)?;
    assert!(!engine.is_track_audible(TrackId(1)));

    let report = engine.validate_matrix();
    assert!(report.is_valid);
    assert!(report.issues.is_empty());

    let text = engine.format_status_report();
    assert!(text.contains("发射器状态"));
    assert!(engine.snapshot().tracks.len() == 3);
    assert!(engine.advance_to_tick(0).is_err());

    let mut engine_now = build_basic_engine(QuantizeGrid::None, 88)?;
    engine_now.set_slot_clip(
        SlotCoord::new(TrackId(1), SceneId(1)),
        make_clip(801, "即时鼓", 1)?,
    )?;
    engine_now.set_slot_clip(
        SlotCoord::new(TrackId(2), SceneId(1)),
        make_clip(802, "即时贝斯", 1)?,
    )?;
    engine_now.trigger_scene(SceneId(1))?;
    let stops = engine_now.stop_all_tracks()?;
    assert_eq!(stops.len(), 3);
    assert_eq!(engine_now.diagnostics().playing_track_count, 0);
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_no_panic_paths() -> Result<(), LauncherError> {
    let mut engine = build_basic_engine(QuantizeGrid::OneBar, 10)?;
    let err_track = engine.trigger_clip(TrackId(999), SceneId(1), 0.5);
    assert!(err_track.is_err());
    if let Err(e) = err_track {
        assert!(e.to_string().contains("未找到指定轨道"));
    }

    let err_tempo = ClipLauncherEngine::new(5.0, TimeSignature::four_four(), QuantizeGrid::None, 1);
    assert!(err_tempo.is_err());
    if let Err(e) = err_tempo {
        assert!(e.to_string().contains("速度值无效"));
    }

    let err_weight = FollowActionSlot::new(FollowActionKind::Stop, 5000);
    assert!(err_weight.is_err());
    if let Err(e) = err_weight {
        assert!(e.to_string().contains("权重无效"));
    }

    let err_name = ClipSpec::new(ClipId(1), "", 960, true);
    assert!(err_name.is_err());
    if let Err(e) = err_name {
        assert!(e.to_string().contains("名称长度无效"));
    }
    Ok(())
}

#[test]
fn follow_action_relative_jump_and_missing_target_fallback() -> Result<(), LauncherError> {
    let mut engine = build_basic_engine(QuantizeGrid::None, 31415)?;
    let fa_jump = FollowActionSpec::new(
        FollowActionTiming::Beats(1),
        FollowActionSlot::new(FollowActionKind::JumpToScene(SceneId(4)), 100)?,
        FollowActionSlot::disabled(),
        8,
    )?;
    let fa_prev = FollowActionSpec::new(
        FollowActionTiming::Beats(1),
        FollowActionSlot::new(FollowActionKind::PreviousClip, 100)?,
        FollowActionSlot::disabled(),
        8,
    )?;
    let fa_rel_missing = FollowActionSpec::new(
        FollowActionTiming::Beats(1),
        FollowActionSlot::new(FollowActionKind::TriggerRelative(5), 100)?,
        FollowActionSlot::disabled(),
        8,
    )?;
    engine.set_slot_clip(
        SlotCoord::new(TrackId(1), SceneId(1)),
        make_clip(901, "跳转起点", 1)?.with_follow_action(fa_jump)?,
    )?;
    engine.set_slot_clip(
        SlotCoord::new(TrackId(1), SceneId(3)),
        make_clip(903, "越界相对", 1)?.with_follow_action(fa_rel_missing)?,
    )?;
    engine.set_slot_clip(
        SlotCoord::new(TrackId(1), SceneId(4)),
        make_clip(904, "跳转终点", 1)?.with_follow_action(fa_prev)?,
    )?;

    engine.trigger_clip(TrackId(1), SceneId(1), 1.0)?;
    let d1 = engine.advance_to_tick(960)?;
    assert_eq!(d1.len(), 1);
    assert_eq!(d1[0].target, Some(SlotCoord::new(TrackId(1), SceneId(4))));

    let d2 = engine.advance_to_tick(1920)?;
    assert_eq!(d2.len(), 1);
    assert_eq!(d2[0].target, Some(SlotCoord::new(TrackId(1), SceneId(3))));

    let d3 = engine.advance_to_tick(2880)?;
    assert_eq!(d3.len(), 1);
    assert_eq!(d3[0].branch, FollowBranch::FallbackStop);
    assert!(engine.active_clip_on_track(TrackId(1)).is_none());
    Ok(())
}

#[test]
fn scene_reorder_and_clear_slot_stop_consistency() -> Result<(), LauncherError> {
    let mut engine = build_basic_engine(QuantizeGrid::None, 808)?;
    engine.set_slot_clip(
        SlotCoord::new(TrackId(1), SceneId(1)),
        make_clip(1001, "片段一", 1)?,
    )?;
    engine.trigger_clip(TrackId(1), SceneId(1), 1.0)?;
    assert!(engine.active_clip_on_track(TrackId(1)).is_some());

    engine.reorder_scene(SceneId(4), 0)?;
    let report = engine.validate_matrix();
    assert!(report.is_valid);

    engine.clear_slot_clip(SlotCoord::new(TrackId(1), SceneId(1)))?;
    assert!(engine.active_clip_on_track(TrackId(1)).is_none());
    assert_eq!(
        engine.slot_state(SlotCoord::new(TrackId(1), SceneId(1)))?,
        SlotState::Empty
    );

    let events = engine.recent_events(5);
    assert!(!events.is_empty());
    assert!(engine.transport().ticks_to_ms(960) > 400.0);
    Ok(())
}

#[test]
fn deterministic_rng_and_loop_region_validation() -> Result<(), LauncherError> {
    let mut r1 = DeterministicRng::new(0);
    let mut r2 = DeterministicRng::new(0);
    assert_eq!(r1.next_u64(), r2.next_u64());
    assert_eq!(r1.next_u32(), r2.next_u32());
    let u = r1.next_unit_f64();
    assert!((0.0..1.0).contains(&u));
    assert_eq!(r1.draws(), 3);
    r1.reseed(42);
    assert_eq!(r1.draws(), 0);
    assert_ne!(r1.state(), 0);

    let region = LoopRegion::new(960, 2880)?;
    assert_eq!(region.len_ticks(), 1920);
    assert_eq!(region.wrap_phase(2000), 80);
    assert_eq!(region.absolute_tick_from_phase(2000), 1040);
    assert!(LoopRegion::new(1000, 1000).is_err());

    let clip = ClipSpec::new(ClipId(77), "局部循环", 3840, true)?.with_loop_region(region)?;
    assert_eq!(clip.loop_region.len_ticks(), 1920);
    assert!(
        ClipSpec::new(ClipId(78), "越界循环", 1000, true)?
            .with_loop_region(region)
            .is_err()
    );
    Ok(())
}

#[test]
fn track_stop_disabled_and_muted_slot_guards() -> Result<(), LauncherError> {
    let mut engine =
        ClipLauncherEngine::new(120.0, TimeSignature::four_four(), QuantizeGrid::None, 66)?;
    engine.add_track(TrackChannelSpec::new(TrackId(1), "锁定轨")?.with_stop_button(false))?;
    engine.add_scene(SceneSpec::new(SceneId(1), "锁定场景", 0)?)?;
    engine.set_slot_clip(
        SlotCoord::new(TrackId(1), SceneId(1)),
        make_clip(1101, "静音片段", 1)?.with_muted(true),
    )?;
    assert!(engine.stop_track(TrackId(1)).is_err());
    assert!(engine.trigger_clip(TrackId(1), SceneId(1), 1.0).is_err());
    assert!(engine.trigger_scene(SceneId(1)).is_err());
    Ok(())
}
