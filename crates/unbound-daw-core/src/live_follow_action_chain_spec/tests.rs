use super::{
    BranchWeights, ChainConfig, ClipFollowConfig, ClipSlotSpec, FollowAction,
    FollowActionChainMachine, FollowActionError, FollowBranch, TimingSpec, TransitionOutcome,
    TriggerDelay,
};

fn build_slot(
    index: usize,
    label: &str,
    delay: TriggerDelay,
    weights: BranchWeights,
) -> Result<ClipSlotSpec, FollowActionError> {
    ClipSlotSpec::new(index, label, ClipFollowConfig::enabled(delay, weights))
}

#[test]
fn deterministic_actions_next_prev_first_last_jump_stop() -> Result<(), FollowActionError> {
    let timing = TimingSpec::four_four();
    let config = ChainConfig::new(timing, 42, 32, 100)?;
    let slots = vec![
        build_slot(
            0,
            "前奏",
            TriggerDelay::from_bars(1),
            BranchWeights::single(FollowAction::Next),
        )?,
        build_slot(
            1,
            "主歌",
            TriggerDelay::from_beats(2),
            BranchWeights::single(FollowAction::Jump { slot_index: 3 }),
        )?,
        build_slot(
            2,
            "桥段",
            TriggerDelay::from_bars(1),
            BranchWeights::single(FollowAction::Stop),
        )?,
        build_slot(
            3,
            "副歌",
            TriggerDelay::from_bars(1),
            BranchWeights::single(FollowAction::Prev),
        )?,
    ];
    let mut machine = FollowActionChainMachine::new(config, slots)?;
    machine.select_slot(0)?;

    let evs = machine.advance_ticks(3840 + 1920 + 3840)?;
    assert_eq!(evs.len(), 3);
    assert_eq!(evs[0].outcome, TransitionOutcome::Switched { to_slot: 1 });
    assert_eq!(evs[1].outcome, TransitionOutcome::Switched { to_slot: 3 });
    assert_eq!(evs[2].outcome, TransitionOutcome::Switched { to_slot: 2 });
    assert_eq!(machine.active_slot(), Some(2));

    let stop_ev = machine.trigger_now()?;
    assert_eq!(stop_ev.outcome, TransitionOutcome::Stopped);
    assert_eq!(machine.active_slot(), None);
    Ok(())
}

#[test]
fn first_and_last_actions_route_correctly() -> Result<(), FollowActionError> {
    let config = ChainConfig::new(TimingSpec::four_four(), 7, 16, 50)?;
    let slots = vec![
        build_slot(
            0,
            "A",
            TriggerDelay::from_beats(1),
            BranchWeights::single(FollowAction::Last),
        )?,
        build_slot(
            1,
            "B",
            TriggerDelay::from_beats(1),
            BranchWeights::single(FollowAction::First),
        )?,
        build_slot(
            2,
            "C",
            TriggerDelay::from_beats(1),
            BranchWeights::single(FollowAction::First),
        )?,
    ];
    let mut machine = FollowActionChainMachine::new(config, slots)?;
    machine.select_slot(0)?;
    let e1 = machine.trigger_now()?;
    let e2 = machine.trigger_now()?;
    assert_eq!(e1.outcome, TransitionOutcome::Switched { to_slot: 2 });
    assert_eq!(e2.outcome, TransitionOutcome::Switched { to_slot: 0 });
    Ok(())
}

#[test]
fn other_never_repeats_same_slot_and_single_slot_stops() -> Result<(), FollowActionError> {
    let config = ChainConfig::new(TimingSpec::four_four(), 12345, 64, 64)?;
    let slots = vec![
        build_slot(
            0,
            "甲",
            TriggerDelay::from_beats(1),
            BranchWeights::single(FollowAction::Other),
        )?,
        build_slot(
            1,
            "乙",
            TriggerDelay::from_beats(1),
            BranchWeights::single(FollowAction::Other),
        )?,
        build_slot(
            2,
            "丙",
            TriggerDelay::from_beats(1),
            BranchWeights::single(FollowAction::Other),
        )?,
    ];
    let mut machine = FollowActionChainMachine::new(config, slots)?;
    machine.select_slot(1)?;
    for _ in 0..30 {
        let ev = machine.trigger_now()?;
        match ev.outcome {
            TransitionOutcome::Switched { to_slot } => assert_ne!(to_slot, ev.from_slot),
            TransitionOutcome::Stopped => assert_eq!(machine.slots().len(), 1),
        }
    }

    let single_cfg = ChainConfig::new(TimingSpec::four_four(), 99, 8, 8)?;
    let single_slot = vec![build_slot(
        0,
        "唯一",
        TriggerDelay::from_beats(1),
        BranchWeights::single(FollowAction::Other),
    )?];
    let mut single_machine = FollowActionChainMachine::new(single_cfg, single_slot)?;
    single_machine.select_slot(0)?;
    let stopped = single_machine.trigger_now()?;
    assert_eq!(stopped.outcome, TransitionOutcome::Stopped);
    Ok(())
}

#[test]
fn dual_branch_weights_and_prng_determinism() -> Result<(), FollowActionError> {
    let timing = TimingSpec::new(4, 480)?;
    let weights = BranchWeights::new(FollowAction::Next, FollowAction::Any, 70, 30)?;
    assert!((weights.probability_a() - 0.7).abs() < 1e-9);
    assert!((weights.probability_b() - 0.3).abs() < 1e-9);

    let make_machine = || -> Result<FollowActionChainMachine, FollowActionError> {
        let cfg = ChainConfig::new(timing, 2026, 200, 200)?;
        let slots = vec![
            build_slot(0, "段落一", TriggerDelay::from_beats(1), weights)?,
            build_slot(1, "段落二", TriggerDelay::from_beats(1), weights)?,
            build_slot(2, "段落三", TriggerDelay::from_beats(1), weights)?,
        ];
        FollowActionChainMachine::new(cfg, slots)
    };

    let mut m1 = make_machine()?;
    let mut m2 = make_machine()?;
    m1.select_slot(0)?;
    m2.select_slot(0)?;
    let e1 = m1.advance_ticks(480 * 40)?;
    let e2 = m2.advance_ticks(480 * 40)?;
    assert_eq!(e1, e2);
    assert_eq!(m1.digest_fnv1a(), m2.digest_fnv1a());

    let branch_a_count = e1
        .iter()
        .filter(|e| e.branch == FollowBranch::BranchA)
        .count();
    let branch_b_count = e1
        .iter()
        .filter(|e| e.branch == FollowBranch::BranchB)
        .count();
    assert!(branch_a_count > 0);
    assert!(branch_b_count > 0);
    assert_eq!(branch_a_count + branch_b_count, 40);
    Ok(())
}

#[test]
fn delay_sub_beats_and_reset_behavior() -> Result<(), FollowActionError> {
    let timing = TimingSpec::new(3, 960)?;
    let delay = TriggerDelay {
        bars: 1,
        beats: 1,
        sub_beats: 48,
    };
    assert_eq!(delay.total_ticks(timing)?, 2880 + 960 + 480);

    let cfg = ChainConfig::new(timing, 55, 2, 10)?;
    let slots = vec![
        build_slot(0, "一", delay, BranchWeights::single(FollowAction::Next))?,
        build_slot(1, "二", delay, BranchWeights::single(FollowAction::Next))?,
    ];
    let mut machine = FollowActionChainMachine::new(cfg, slots)?;
    machine.select_slot(0)?;
    let partial = machine.advance_ticks(4319)?;
    assert!(partial.is_empty());
    assert_eq!(machine.pending_ticks(), Some(1));
    let hit = machine.advance_ticks(1)?;
    assert_eq!(hit.len(), 1);
    assert_eq!(machine.active_slot(), Some(1));

    machine.reset()?;
    assert_eq!(machine.active_slot(), None);
    assert_eq!(machine.elapsed_ticks(), 0);
    assert_eq!(machine.chain_steps(), 0);
    assert_eq!(machine.rng_state(), 55);
    assert!(machine.history().is_empty());
    Ok(())
}

#[test]
fn error_paths_return_simplified_chinese_messages() {
    assert!(ChainConfig::new(TimingSpec::four_four(), 0, 10, 10).is_err());
    assert!(TimingSpec::new(0, 960).is_err());
    assert!(BranchWeights::new(FollowAction::Next, FollowAction::Stop, 0, 0).is_err());

    let cfg = ChainConfig::new(TimingSpec::four_four(), 1, 8, 2);
    assert!(cfg.is_ok());
    if let Ok(config) = cfg {
        let bad_jump = ClipSlotSpec::new(
            0,
            "无效跳转",
            ClipFollowConfig::enabled(
                TriggerDelay::from_bars(1),
                BranchWeights::single(FollowAction::Jump { slot_index: 5 }),
            ),
        );
        if let Ok(slot) = bad_jump {
            let err = FollowActionChainMachine::new(config, vec![slot]);
            assert!(matches!(
                err,
                Err(FollowActionError::InvalidJumpTarget { .. })
            ));
            if let Err(e) = err {
                assert!(e.message_zh().contains("跳转目标槽位"));
            }
        }
    }

    if let (Ok(config), Ok(s0)) = (
        ChainConfig::new(TimingSpec::four_four(), 1, 8, 1),
        build_slot(
            0,
            "单步",
            TriggerDelay::from_beats(1),
            BranchWeights::single(FollowAction::Next),
        ),
    ) && let Ok(mut machine) = FollowActionChainMachine::new(config, vec![s0])
    {
        assert!(matches!(
            machine.trigger_now(),
            Err(FollowActionError::InactiveSlot)
        ));
        assert!(machine.select_slot(0).is_ok());
        assert!(machine.trigger_now().is_ok());
        let limit_err = machine.trigger_now();
        assert!(matches!(
            limit_err,
            Err(FollowActionError::StepLimitReached { limit: 1 })
        ));
        if let Err(e) = limit_err {
            assert!(e.to_string().contains("上限"));
        }
    }
}
