use super::{
    FollowActionChancePair, FollowActionError, FollowActionFsm, FollowActionKind,
    FollowActionPhase, FollowActionQuantization, FollowActionSlotConfig, FollowActionTriggerMode,
    build_default_slot_config, quantize_up_to_grid, step_prng,
};

fn build_four_slot_fsm(seed: u64) -> Result<FollowActionFsm, FollowActionError> {
    let mut fsm = FollowActionFsm::new(480, 4, seed, 64)?;
    for idx in 0..4 {
        let cfg = build_default_slot_config(
            idx,
            1920,
            FollowActionKind::Next,
            FollowActionKind::PlayAgain,
            70,
            30,
        );
        fsm.register_slot(cfg)?;
    }
    fsm.validate_all()?;
    Ok(fsm)
}

#[test]
fn test_rejects_invalid_ppq_and_beats() {
    assert_eq!(
        FollowActionFsm::new(0, 4, 1, 16).err(),
        Some(FollowActionError::InvalidPpq(0))
    );
    assert_eq!(
        FollowActionFsm::new(480, 0, 1, 16).err(),
        Some(FollowActionError::InvalidBeatsPerBar(0))
    );
}

#[test]
fn test_chinese_error_messages() {
    let err = FollowActionError::ZeroTotalWeight(2);
    assert_eq!(err.to_string(), "槽位 2 已启用后继动作但总权重为 0");
    let reg = FollowActionError::TickRegression {
        current_tick: 1920,
        next_tick: 960,
    };
    assert_eq!(reg.to_string(), "时钟刻度不可回退：当前 1920，目标 960");
}

#[test]
fn test_validate_empty_and_duplicate_slots() {
    let mut fsm = match FollowActionFsm::new(480, 4, 42, 32) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(fsm.validate_all(), Err(FollowActionError::EmptyTrackSlots));
    let slot = build_default_slot_config(
        0,
        1920,
        FollowActionKind::Next,
        FollowActionKind::Stop,
        50,
        50,
    );
    assert!(fsm.register_slot(slot.clone()).is_ok());
    assert_eq!(
        fsm.register_slot(slot),
        Err(FollowActionError::DuplicateSlotIndex(0))
    );
}

#[test]
fn test_validate_invalid_jump_target_and_zero_weight() {
    let mut fsm = match FollowActionFsm::new(480, 4, 7, 16) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let bad_weight = FollowActionSlotConfig {
        slot_index: 0,
        has_clip: true,
        clip_length_ticks: 1920,
        trigger_mode: FollowActionTriggerMode::LinkedToClipLength,
        action_time_ticks: 1920,
        quantization: FollowActionQuantization::OneBar,
        chance_pair: FollowActionChancePair {
            action_a: FollowActionKind::Next,
            action_b: FollowActionKind::Previous,
            weight_a: 0,
            weight_b: 0,
            enabled: true,
        },
        max_consecutive_plays: None,
        follow_after_max: FollowActionKind::Stop,
    };
    assert_eq!(
        fsm.register_slot(bad_weight),
        Err(FollowActionError::ZeroTotalWeight(0))
    );

    let bad_jump = build_default_slot_config(
        0,
        1920,
        FollowActionKind::JumpToSlot(9),
        FollowActionKind::Next,
        50,
        50,
    );
    assert!(fsm.register_slot(bad_jump).is_ok());
    assert_eq!(
        fsm.validate_all(),
        Err(FollowActionError::InvalidJumpTarget {
            from_slot: 0,
            target_slot: 9,
        })
    );
}

#[test]
fn test_quantization_grid_alignment() {
    assert_eq!(FollowActionQuantization::Immediate.grid_ticks(480, 4), 0);
    assert_eq!(FollowActionQuantization::EighthNote.grid_ticks(480, 4), 240);
    assert_eq!(
        FollowActionQuantization::QuarterNote.grid_ticks(480, 4),
        480
    );
    assert_eq!(FollowActionQuantization::HalfNote.grid_ticks(480, 4), 960);
    assert_eq!(FollowActionQuantization::OneBar.grid_ticks(480, 4), 1920);
    assert_eq!(FollowActionQuantization::TwoBars.grid_ticks(480, 4), 3840);
    assert_eq!(FollowActionQuantization::FourBars.grid_ticks(480, 4), 7680);
    assert_eq!(
        FollowActionQuantization::EightBars.grid_ticks(480, 4),
        15360
    );
    assert_eq!(
        FollowActionQuantization::CustomBeats(3).grid_ticks(480, 4),
        1440
    );

    assert_eq!(quantize_up_to_grid(0, 1920), 0);
    assert_eq!(quantize_up_to_grid(1, 1920), 1920);
    assert_eq!(quantize_up_to_grid(1920, 1920), 1920);
    assert_eq!(quantize_up_to_grid(2000, 1920), 3840);
    assert_eq!(quantize_up_to_grid(500, 0), 500);
}

#[test]
fn test_deterministic_prng_and_weighted_selection() {
    let mut fsm_a = match build_four_slot_fsm(123456) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut fsm_b = match build_four_slot_fsm(123456) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(fsm_a.launch_slot(0, 0).is_ok());
    assert!(fsm_b.launch_slot(0, 0).is_ok());
    let recs_a = match fsm_a.advance_to(19200) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let recs_b = match fsm_b.advance_to(19200) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(recs_a, recs_b);
    assert_eq!(fsm_a.snapshot(), fsm_b.snapshot());
    assert_ne!(step_prng(123456), 123456);
}

#[test]
fn test_weighted_distribution_skew() {
    let pair = FollowActionChancePair {
        action_a: FollowActionKind::Next,
        action_b: FollowActionKind::Stop,
        weight_a: 80,
        weight_b: 20,
        enabled: true,
    };
    let mut state = 999_u64;
    let mut count_a = 0_u32;
    let mut count_b = 0_u32;
    for _ in 0..1000 {
        state = step_prng(state);
        match pair.select_for_roll(state) {
            Some(FollowActionKind::Next) => count_a += 1,
            Some(FollowActionKind::Stop) => count_b += 1,
            _ => assert!(false, "意外的后继动作结果"),
        }
    }
    assert!(count_a > 720 && count_a < 880);
    assert_eq!(count_a + count_b, 1000);
}

#[test]
fn test_unlinked_trigger_waits_for_quantize_grid() {
    let mut fsm = match FollowActionFsm::new(480, 4, 1, 32) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let s0 = FollowActionSlotConfig {
        slot_index: 0,
        has_clip: true,
        clip_length_ticks: 1920,
        trigger_mode: FollowActionTriggerMode::Unlinked,
        action_time_ticks: 600,
        quantization: FollowActionQuantization::OneBar,
        chance_pair: FollowActionChancePair {
            action_a: FollowActionKind::Next,
            action_b: FollowActionKind::Next,
            weight_a: 1,
            weight_b: 0,
            enabled: true,
        },
        max_consecutive_plays: None,
        follow_after_max: FollowActionKind::Stop,
    };
    let s1 = build_default_slot_config(
        1,
        1920,
        FollowActionKind::Stop,
        FollowActionKind::Stop,
        1,
        0,
    );
    assert!(fsm.register_slot(s0).is_ok());
    assert!(fsm.register_slot(s1).is_ok());
    assert!(fsm.validate_all().is_ok());
    assert!(fsm.launch_slot(0, 0).is_ok());

    let mid = match fsm.advance_to(1000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(mid.len(), 1);
    assert_eq!(fsm.phase(), FollowActionPhase::QuantizeWait);
    assert_eq!(fsm.active_slot(), Some(0));
    assert_eq!(fsm.snapshot().quantized_launch_tick, Some(1920));

    let done = match fsm.advance_to(1920) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(done.len(), 1);
    assert_eq!(fsm.active_slot(), Some(1));
    assert_eq!(fsm.phase(), FollowActionPhase::Counting);
}

#[test]
fn test_consecutive_play_cap_forces_follow_action() {
    let mut fsm = match FollowActionFsm::new(480, 4, 88, 64) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let s0 = FollowActionSlotConfig {
        slot_index: 0,
        has_clip: true,
        clip_length_ticks: 480,
        trigger_mode: FollowActionTriggerMode::LinkedToClipLength,
        action_time_ticks: 480,
        quantization: FollowActionQuantization::QuarterNote,
        chance_pair: FollowActionChancePair {
            action_a: FollowActionKind::PlayAgain,
            action_b: FollowActionKind::PlayAgain,
            weight_a: 100,
            weight_b: 0,
            enabled: true,
        },
        max_consecutive_plays: Some(3),
        follow_after_max: FollowActionKind::JumpToSlot(1),
    };
    let s1 = build_default_slot_config(
        1,
        1920,
        FollowActionKind::Stop,
        FollowActionKind::Stop,
        1,
        0,
    );
    assert!(fsm.register_slot(s0).is_ok());
    assert!(fsm.register_slot(s1).is_ok());
    assert!(fsm.validate_all().is_ok());
    assert!(fsm.launch_slot(0, 0).is_ok());

    let recs = match fsm.advance_to(1440) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(fsm.active_slot(), Some(1));
    assert_eq!(fsm.consecutive_plays(), 1);
    assert!(recs.iter().any(|r| r.forced_by_consecutive_cap));
    assert_eq!(fsm.snapshot().slot_play_counts.get(&0).copied(), Some(3));
    assert_eq!(fsm.snapshot().slot_play_counts.get(&1).copied(), Some(1));
}

#[test]
fn test_other_and_any_navigation() {
    let mut fsm = match FollowActionFsm::new(480, 4, 55, 64) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    for idx in 0..3 {
        let mut cfg = build_default_slot_config(
            idx,
            480,
            FollowActionKind::Other,
            FollowActionKind::Other,
            1,
            0,
        );
        cfg.quantization = FollowActionQuantization::QuarterNote;
        assert!(fsm.register_slot(cfg).is_ok());
    }
    assert!(fsm.launch_slot(0, 0).is_ok());
    let mut prev = 0_usize;
    for step in 1..=10_u64 {
        assert!(fsm.advance_to(step * 480).is_ok());
        let current = match fsm.active_slot() {
            Some(s) => s,
            None => {
                assert!(false, "槽位不应为空");
                return;
            }
        };
        assert_ne!(current, prev);
        prev = current;
    }
}

#[test]
fn test_suppress_resume_stop_and_reset() {
    let mut fsm = match build_four_slot_fsm(10) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(fsm.suppress(0).is_err());
    assert!(fsm.launch_slot(0, 0).is_ok());
    assert!(fsm.suppress(200).is_ok());
    assert_eq!(fsm.phase(), FollowActionPhase::Suppressed);
    assert_eq!(fsm.snapshot().total_suppressions, 1);
    assert!(fsm.advance_to(5000).is_ok());
    assert_eq!(fsm.active_slot(), Some(0));

    assert!(fsm.resume(5000).is_ok());
    assert_eq!(fsm.phase(), FollowActionPhase::Counting);
    assert!(fsm.stop(5200).is_ok());
    assert_eq!(fsm.phase(), FollowActionPhase::Stopped);
    assert_eq!(fsm.active_slot(), None);
    assert_eq!(
        fsm.advance_to(4000),
        Err(FollowActionError::TickRegression {
            current_tick: 5200,
            next_tick: 4000,
        })
    );
    fsm.reset(Some(99));
    assert_eq!(fsm.phase(), FollowActionPhase::Idle);
    assert_eq!(fsm.snapshot().prng_state, 99);
    assert!(fsm.history().is_empty());
}
