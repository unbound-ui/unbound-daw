use super::{
    DebouncePhase, FootswitchBank, FootswitchChannel, FootswitchError, FootswitchId,
    FootswitchMode, FootswitchPolarity, GestureKind, LogicalEdge, PhysicalLevel, StageAction,
    TimingConfig, fast_tap_tempo_timing, heavy_stage_shoe_timing, live_stage_default_timing,
};

fn build_switch(
    mode: FootswitchMode,
    timing: TimingConfig,
) -> Result<FootswitchChannel, FootswitchError> {
    let id = FootswitchId::new(1)?;
    FootswitchChannel::new(
        id,
        "主控踏板".to_owned(),
        FootswitchPolarity::NormallyOpen,
        mode,
        timing,
    )
}

#[test]
fn test_id_and_timing_validation() -> Result<(), FootswitchError> {
    assert_eq!(FootswitchId::new(0), Err(FootswitchError::InvalidSwitchId));
    assert!(FootswitchId::new(4).is_ok());

    let mut bad = live_stage_default_timing();
    bad.press_debounce_us = 0;
    assert!(matches!(
        bad.validate(),
        Err(FootswitchError::InvalidTimingConfig(_))
    ));

    let mut bad_hold = live_stage_default_timing();
    bad_hold.hold_threshold_us = bad_hold.press_debounce_us;
    assert!(matches!(
        bad_hold.validate(),
        Err(FootswitchError::InvalidTimingConfig(_))
    ));

    assert!(fast_tap_tempo_timing().validate().is_ok());
    assert!(heavy_stage_shoe_timing().validate().is_ok());
    Ok(())
}

#[test]
fn test_polarity_decoding() {
    assert_eq!(
        FootswitchPolarity::NormallyOpen.decode_level(PhysicalLevel::Low),
        LogicalEdge::Pressed
    );
    assert_eq!(
        FootswitchPolarity::NormallyOpen.decode_level(PhysicalLevel::High),
        LogicalEdge::Released
    );
    assert_eq!(
        FootswitchPolarity::NormallyClosed.decode_level(PhysicalLevel::High),
        LogicalEdge::Pressed
    );
    assert_eq!(
        FootswitchPolarity::NormallyClosed.decode_level(PhysicalLevel::Low),
        LogicalEdge::Released
    );
}

#[test]
fn test_non_monotonic_timestamp_rejected() -> Result<(), FootswitchError> {
    let mut ch = build_switch(FootswitchMode::TapOnly, live_stage_default_timing())?;
    let _ = ch.tick(50_000)?;
    let err = ch.tick(40_000);
    assert_eq!(
        err,
        Err(FootswitchError::NonMonotonicTimestamp {
            previous_us: 50_000,
            current_us: 40_000,
        })
    );
    Ok(())
}

#[test]
fn test_press_bounce_and_chatter_lockout_rejected() -> Result<(), FootswitchError> {
    let mut ch = build_switch(FootswitchMode::TapOnly, live_stage_default_timing())?;
    let e1 = ch.ingest_edge(10_000, LogicalEdge::Pressed)?;
    assert!(e1.is_empty());
    assert_eq!(ch.phase(), DebouncePhase::DebouncePress);

    let e2 = ch.ingest_edge(12_000, LogicalEdge::Released)?;
    assert_eq!(e2.len(), 1);
    assert_eq!(e2[0].gesture, GestureKind::BounceRejected);
    assert_eq!(ch.stats().bounce_rejected, 1);

    ch.reset();
    let e3 = ch.ingest_edge(20_000, LogicalEdge::Pressed)?;
    assert!(e3.is_empty());
    let e4 = ch.ingest_edge(28_000, LogicalEdge::Released)?;
    assert_eq!(e4.len(), 1);
    assert_eq!(e4[0].gesture, GestureKind::BounceRejected);
    assert_eq!(ch.phase(), DebouncePhase::Idle);
    assert_eq!(ch.stats().bounce_rejected, 1);
    assert_eq!(ch.stats().single_taps, 0);
    Ok(())
}

#[test]
fn test_momentary_mode_press_and_release() -> Result<(), FootswitchError> {
    let mut ch = build_switch(FootswitchMode::Momentary, live_stage_default_timing())?;
    ch.bind_action(GestureKind::MomentaryPress, StageAction::LooperRecord)?;
    ch.bind_action(GestureKind::MomentaryRelease, StageAction::TogglePlay)?;

    let _ = ch.ingest_level(0, PhysicalLevel::Low)?;
    let evs = ch.tick(20_000)?;
    assert_eq!(evs.len(), 1);
    assert_eq!(evs[0].gesture, GestureKind::MomentaryPress);
    assert_eq!(evs[0].action, Some(StageAction::LooperRecord));

    let _ = ch.ingest_level(100_000, PhysicalLevel::High)?;
    let evs2 = ch.tick(130_000)?;
    assert_eq!(evs2.len(), 1);
    assert_eq!(evs2[0].gesture, GestureKind::MomentaryRelease);
    assert_eq!(evs2[0].action, Some(StageAction::TogglePlay));
    assert_eq!(ch.phase(), DebouncePhase::Idle);
    Ok(())
}

#[test]
fn test_single_tap_after_double_window_timeout() -> Result<(), FootswitchError> {
    let mut ch = build_switch(FootswitchMode::TapDoubleOrHold, live_stage_default_timing())?;
    ch.bind_action(GestureKind::SingleTap, StageAction::NextSong)?;

    let _ = ch.ingest_edge(100_000, LogicalEdge::Pressed)?;
    let _ = ch.tick(120_000)?;
    assert_eq!(ch.phase(), DebouncePhase::PressedPending);

    let _ = ch.ingest_edge(180_000, LogicalEdge::Released)?;
    let _ = ch.tick(210_000)?;
    assert_eq!(ch.phase(), DebouncePhase::WaitDoubleTap);

    let early = ch.tick(450_000)?;
    assert!(early.is_empty());

    let done = ch.tick(465_000)?;
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].gesture, GestureKind::SingleTap);
    assert_eq!(done[0].action, Some(StageAction::NextSong));
    assert_eq!(ch.stats().single_taps, 1);
    assert_eq!(ch.phase(), DebouncePhase::Idle);
    Ok(())
}

#[test]
fn test_double_tap_detection() -> Result<(), FootswitchError> {
    let mut ch = build_switch(FootswitchMode::TapDoubleOrHold, live_stage_default_timing())?;
    ch.bind_action(GestureKind::DoubleTap, StageAction::PreviousSong)?;

    let _ = ch.ingest_edge(100_000, LogicalEdge::Pressed)?;
    let _ = ch.tick(120_000)?;
    let _ = ch.ingest_edge(170_000, LogicalEdge::Released)?;
    let _ = ch.tick(195_000)?;
    assert_eq!(ch.phase(), DebouncePhase::WaitDoubleTap);

    let _ = ch.ingest_edge(280_000, LogicalEdge::Pressed)?;
    let _ = ch.tick(300_000)?;
    assert_eq!(ch.phase(), DebouncePhase::SecondPressedPending);

    let _ = ch.ingest_edge(360_000, LogicalEdge::Released)?;
    let evs = ch.tick(390_000)?;
    assert_eq!(evs.len(), 1);
    assert_eq!(evs[0].gesture, GestureKind::DoubleTap);
    assert_eq!(evs[0].action, Some(StageAction::PreviousSong));
    assert_eq!(ch.stats().double_taps, 1);
    assert_eq!(ch.stats().single_taps, 0);
    assert_eq!(ch.phase(), DebouncePhase::Idle);
    Ok(())
}

#[test]
fn test_hold_start_repeat_and_end() -> Result<(), FootswitchError> {
    let mut ch = build_switch(FootswitchMode::TapDoubleOrHold, heavy_stage_shoe_timing())?;
    ch.bind_action(GestureKind::HoldStart, StageAction::MuteAll)?;
    ch.bind_action(GestureKind::HoldRepeat, StageAction::LooperUndo)?;
    ch.bind_action(GestureKind::HoldEnd, StageAction::ToggleClick)?;

    let _ = ch.ingest_edge(100_000, LogicalEdge::Pressed)?;
    let _ = ch.tick(130_000)?;
    assert_eq!(ch.phase(), DebouncePhase::PressedPending);

    let start = ch.tick(800_000)?;
    assert_eq!(start.len(), 1);
    assert_eq!(start[0].gesture, GestureKind::HoldStart);
    assert_eq!(start[0].action, Some(StageAction::MuteAll));
    assert_eq!(ch.phase(), DebouncePhase::Holding);

    let reps = ch.tick(1_450_000)?;
    assert_eq!(reps.len(), 2);
    assert_eq!(reps[0].gesture, GestureKind::HoldRepeat);
    assert_eq!(reps[1].gesture, GestureKind::HoldRepeat);

    let _ = ch.ingest_edge(1_500_000, LogicalEdge::Released)?;
    let end = ch.tick(1_540_000)?;
    assert_eq!(end.len(), 1);
    assert_eq!(end[0].gesture, GestureKind::HoldEnd);
    assert_eq!(end[0].action, Some(StageAction::ToggleClick));
    assert_eq!(ch.stats().hold_starts, 1);
    assert_eq!(ch.stats().hold_repeats, 2);
    assert_eq!(ch.stats().hold_ends, 1);
    assert_eq!(ch.phase(), DebouncePhase::Idle);
    Ok(())
}

#[test]
fn test_bank_audit_and_deterministic_fingerprint() -> Result<(), FootswitchError> {
    let mut bank = FootswitchBank::new(4)?;
    let sw1 = FootswitchId::new(1)?;
    let sw2 = FootswitchId::new(2)?;
    bank.register_switch(
        sw1,
        "下一曲".to_owned(),
        FootswitchPolarity::NormallyOpen,
        FootswitchMode::TapOrDouble,
        live_stage_default_timing(),
    )?;
    bank.register_switch(
        sw2,
        "节拍器".to_owned(),
        FootswitchPolarity::NormallyClosed,
        FootswitchMode::TapOnly,
        fast_tap_tempo_timing(),
    )?;
    bank.bind_action(sw1, GestureKind::SingleTap, StageAction::NextSong)?;
    bank.bind_action(sw1, GestureKind::DoubleTap, StageAction::SceneJump(2))?;

    let fp1 = bank.deterministic_fingerprint();
    let _ = bank.ingest_level(sw2, 10_000, PhysicalLevel::High)?;
    let _ = bank.tick_all(25_000)?;
    let _ = bank.ingest_level(sw2, 60_000, PhysicalLevel::Low)?;
    let evs = bank.tick_all(80_000)?;
    assert_eq!(evs.len(), 1);
    assert_eq!(evs[0].gesture, GestureKind::SingleTap);
    assert_eq!(evs[0].switch_id, sw2);

    let report = bank.audit_report();
    assert_eq!(report.total_switches, 2);
    assert_eq!(report.bound_gestures_total, 2);
    assert_eq!(report.aggregate_stats.single_taps, 1);
    assert_ne!(report.fingerprint, fp1);
    assert!(report.diagnostics_zh.iter().any(|d| d.contains("尚未配置")));
    assert_eq!(
        bank.register_switch(
            sw1,
            "重复".to_owned(),
            FootswitchPolarity::NormallyOpen,
            FootswitchMode::TapOnly,
            live_stage_default_timing()
        ),
        Err(FootswitchError::DuplicateSwitchId { switch_id: 1 })
    );
    Ok(())
}
