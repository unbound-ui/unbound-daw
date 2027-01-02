use super::*;

fn default_grid() -> Result<MusicalGrid, SpecError> {
    MusicalGrid::new(120.0, 4, 4, 480)
}

#[test]
fn musical_grid_quantization_and_sample_conversion() -> Result<(), SpecError> {
    let grid = default_grid()?;
    assert_eq!(grid.ticks_per_beat(), 480);
    assert_eq!(grid.ticks_per_bar(), 1920);
    assert_eq!(grid.next_quantized_tick(0, LaunchQuantization::Bar)?, 0);
    assert_eq!(grid.next_quantized_tick(1, LaunchQuantization::Bar)?, 1920);
    assert_eq!(
        grid.next_quantized_tick(500, LaunchQuantization::Quarter)?,
        960
    );
    assert_eq!(
        grid.next_quantized_tick(500, LaunchQuantization::None)?,
        500
    );
    assert_eq!(grid.ticks_to_samples(480, 48_000)?, 24_000);
    assert_eq!(grid.samples_to_ticks(24_000, 48_000)?, 480);
    Ok(())
}

#[test]
fn musical_grid_rejects_invalid_parameters() {
    assert_eq!(
        MusicalGrid::new(10.0, 4, 4, 480),
        Err(SpecError::InvalidBpm)
    );
    assert_eq!(
        MusicalGrid::new(120.0, 4, 3, 480),
        Err(SpecError::InvalidTimeSignature)
    );
    assert_eq!(
        MusicalGrid::new(120.0, 4, 4, 12),
        Err(SpecError::InvalidPpq)
    );
    if let Ok(grid) = default_grid() {
        assert_eq!(
            grid.quantization_ticks(LaunchQuantization::CustomTicks(0)),
            Err(SpecError::InvalidQuantizationTicks)
        );
        assert_eq!(
            grid.ticks_to_samples(480, 0),
            Err(SpecError::InvalidSampleRate)
        );
    }
}

#[test]
fn follow_action_selection_and_validation() -> Result<(), SpecError> {
    let grid = default_grid()?;
    let rule = FollowActionRule::new(
        2,
        120,
        FollowActionKind::Next,
        FollowActionKind::Stop,
        75,
        true,
    )?;
    assert_eq!(rule.total_delay_ticks(&grid)?, 1080);
    assert_eq!(rule.select_action(0)?, FollowActionKind::Next);
    assert_eq!(rule.select_action(74)?, FollowActionKind::Next);
    assert_eq!(rule.select_action(75)?, FollowActionKind::Stop);
    assert_eq!(
        FollowActionRule::new(
            0,
            0,
            FollowActionKind::Next,
            FollowActionKind::None,
            100,
            true
        ),
        Err(SpecError::InvalidFollowActionDelay)
    );
    assert_eq!(
        FollowActionRule::new(
            1,
            0,
            FollowActionKind::Next,
            FollowActionKind::None,
            101,
            true
        ),
        Err(SpecError::InvalidFollowActionChance)
    );
    Ok(())
}

#[test]
fn launch_queue_quantized_trigger_and_follow_chain() -> Result<(), SpecError> {
    let grid = default_grid()?;
    let mut engine = LaunchQueueEngine::new(grid, 16)?;
    engine.add_track("drums")?;

    let follow_next = FollowActionRule::new(
        4,
        0,
        FollowActionKind::Next,
        FollowActionKind::Stop,
        100,
        true,
    )?;
    let clip0 = ClipLaunchSpec::new(
        "clip-0",
        0,
        LaunchMode::Trigger,
        LaunchQuantization::Bar,
        LegatoMode::Off,
        1920,
        50,
        follow_next,
    )?;
    let clip1 = ClipLaunchSpec::new(
        "clip-1",
        1,
        LaunchMode::Trigger,
        LaunchQuantization::Bar,
        LegatoMode::PreservePhase,
        1920,
        80,
        FollowActionRule::disabled(),
    )?;

    engine.register_clip("drums", clip0)?;
    engine.register_clip("drums", clip1)?;

    let ev = engine.trigger_clip("drums", 0, 100)?;
    assert_eq!(ev.scheduled_tick, 1920);
    assert_eq!(
        engine.track_state("drums", 0)?,
        ClipPlaybackState::QueuedLaunch
    );

    let fired_first = engine.advance_to_tick(1920, 10, 0)?;
    assert_eq!(fired_first.len(), 1);
    assert_eq!(engine.active_slot("drums")?, Some(0));
    assert_eq!(engine.track_state("drums", 0)?, ClipPlaybackState::Playing);
    assert_eq!(engine.pending_count(), 1);

    let fired_second = engine.advance_to_tick(3840, 10, 0)?;
    assert_eq!(fired_second.len(), 1);
    assert!(fired_second[0].from_follow_action);
    assert_eq!(engine.active_slot("drums")?, Some(1));
    assert_eq!(engine.track_state("drums", 0)?, ClipPlaybackState::Stopped);
    assert_eq!(engine.track_state("drums", 1)?, ClipPlaybackState::Playing);
    Ok(())
}

#[test]
fn toggle_and_gate_modes_behave_per_spec() -> Result<(), SpecError> {
    let grid = default_grid()?;
    let mut engine = LaunchQueueEngine::new(grid, 8)?;
    engine.add_track("keys")?;

    let toggle_clip = ClipLaunchSpec::new(
        "pad-toggle",
        0,
        LaunchMode::Toggle,
        LaunchQuantization::Quarter,
        LegatoMode::Off,
        1920,
        100,
        FollowActionRule::disabled(),
    )?;
    let gate_clip = ClipLaunchSpec::new(
        "stab-gate",
        1,
        LaunchMode::Gate,
        LaunchQuantization::None,
        LegatoMode::Off,
        960,
        100,
        FollowActionRule::disabled(),
    )?;

    engine.register_clip("keys", toggle_clip)?;
    engine.register_clip("keys", gate_clip)?;

    engine.trigger_clip("keys", 0, 0)?;
    engine.advance_to_tick(0, 0, 0)?;
    assert_eq!(engine.active_slot("keys")?, Some(0));

    let stop_ev = engine.trigger_clip("keys", 0, 100)?;
    assert!(stop_ev.is_stop_command);
    assert_eq!(stop_ev.scheduled_tick, 480);
    engine.advance_to_tick(480, 0, 0)?;
    assert_eq!(engine.active_slot("keys")?, None);

    engine.trigger_clip("keys", 1, 500)?;
    engine.advance_to_tick(500, 0, 0)?;
    assert_eq!(engine.active_slot("keys")?, Some(1));

    let gate_stop = engine.release_gate("keys", 1, 600)?;
    assert!(gate_stop.is_some());
    engine.advance_to_tick(600, 0, 0)?;
    assert_eq!(engine.active_slot("keys")?, None);
    Ok(())
}

#[test]
fn cancel_previous_pending_and_legato_phase_calculation() -> Result<(), SpecError> {
    let grid = default_grid()?;
    let mut engine = LaunchQueueEngine::new(grid, 8)?;
    engine.add_track("bass")?;

    let c0 = ClipLaunchSpec::new(
        "b0",
        0,
        LaunchMode::Trigger,
        LaunchQuantization::None,
        LegatoMode::Off,
        1920,
        50,
        FollowActionRule::disabled(),
    )?;
    let c1 = ClipLaunchSpec::new(
        "b1",
        1,
        LaunchMode::Trigger,
        LaunchQuantization::Bar,
        LegatoMode::PreservePhase,
        1920,
        50,
        FollowActionRule::disabled(),
    )?;
    let c2 = ClipLaunchSpec::new(
        "b2",
        2,
        LaunchMode::Trigger,
        LaunchQuantization::Quarter,
        LegatoMode::PreservePhase,
        1920,
        50,
        FollowActionRule::disabled(),
    )?;

    engine.register_clip("bass", c0)?;
    engine.register_clip("bass", c1)?;
    engine.register_clip("bass", c2)?;

    engine.trigger_clip("bass", 0, 0)?;
    engine.advance_to_tick(0, 0, 0)?;

    engine.trigger_clip("bass", 1, 100)?;
    let override_ev = engine.trigger_clip("bass", 2, 200)?;
    assert_eq!(engine.cancelled_count(), 1);
    assert_eq!(override_ev.scheduled_tick, 480);
    assert_eq!(override_ev.start_phase_ticks, 480);
    assert_eq!(engine.track_state("bass", 1)?, ClipPlaybackState::Stopped);
    assert_eq!(
        engine.track_state("bass", 2)?,
        ClipPlaybackState::QueuedLaunch
    );
    Ok(())
}

#[test]
fn follow_target_resolution_covers_all_variants() -> Result<(), SpecError> {
    let mut lane = TrackLaunchLane::new("synth")?;
    for slot in 0..3 {
        let spec = ClipLaunchSpec::new(
            format!("s{}", slot),
            slot,
            LaunchMode::Trigger,
            LaunchQuantization::Bar,
            LegatoMode::Off,
            1920,
            50,
            FollowActionRule::disabled(),
        )?;
        lane.register_clip(spec)?;
    }

    assert_eq!(
        lane.resolve_follow_target(2, FollowActionKind::Next, 0)?,
        Some(0)
    );
    assert_eq!(
        lane.resolve_follow_target(0, FollowActionKind::Previous, 0)?,
        Some(2)
    );
    assert_eq!(
        lane.resolve_follow_target(1, FollowActionKind::First, 0)?,
        Some(0)
    );
    assert_eq!(
        lane.resolve_follow_target(1, FollowActionKind::Last, 0)?,
        Some(2)
    );
    assert_eq!(
        lane.resolve_follow_target(1, FollowActionKind::PlayAgain, 0)?,
        Some(1)
    );
    assert_eq!(
        lane.resolve_follow_target(1, FollowActionKind::JumpToSlot(2), 0)?,
        Some(2)
    );
    assert_eq!(
        lane.resolve_follow_target(1, FollowActionKind::JumpToSlot(9), 0),
        Err(SpecError::SlotOutOfRange(9))
    );
    let other = lane.resolve_follow_target(1, FollowActionKind::Other, 1)?;
    assert_ne!(other, Some(1));
    assert!(other.is_some());
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_and_queue_limit_enforced() -> Result<(), SpecError> {
    let grid = default_grid()?;
    let mut engine = LaunchQueueEngine::new(grid, 1)?;
    engine.add_track("lead")?;
    engine.add_track("vox")?;

    let c0 = ClipLaunchSpec::new(
        "l0",
        0,
        LaunchMode::Trigger,
        LaunchQuantization::Bar,
        LegatoMode::Off,
        1920,
        50,
        FollowActionRule::disabled(),
    )?;
    let v0 = ClipLaunchSpec::new(
        "v0",
        0,
        LaunchMode::Trigger,
        LaunchQuantization::Bar,
        LegatoMode::Off,
        1920,
        50,
        FollowActionRule::disabled(),
    )?;
    engine.register_clip("lead", c0)?;
    engine.register_clip("vox", v0)?;

    engine.trigger_clip("lead", 0, 100)?;
    let err = engine.trigger_clip("vox", 0, 100);
    assert_eq!(err, Err(SpecError::QueueCapacityExceeded(1)));
    assert!(
        SpecError::QueueCapacityExceeded(1)
            .to_string()
            .contains("排队事件数量超过上限")
    );
    Ok(())
}
