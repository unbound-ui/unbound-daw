use super::{
    ClipSlotEntry, CountdownPhase, CountdownState, DeterministicPrng, FollowActionBranch,
    FollowActionChainEngine, FollowActionConfig, FollowActionDelay, FollowActionError,
    FollowActionKind, GlobalQuantization, LinkedClipMode, SceneEntry, TimeSignature,
    resolve_target_index, select_follow_action_branch,
};

#[test]
fn test_time_signature_and_delay_ticks_roundtrip() {
    let sig = TimeSignature::new(4, 4).ok();
    assert!(sig.is_some());
    if let Some(ts) = sig {
        let ppq = 960;
        assert_eq!(ts.ticks_per_beat(ppq), Ok(960));
        assert_eq!(ts.ticks_per_bar(ppq), Ok(3840));
        assert_eq!(ts.ticks_per_sixteenth(ppq), Ok(240));

        let delay = FollowActionDelay::new(2, 3, 2);
        let ticks = delay.to_ticks(ts, ppq);
        assert_eq!(ticks, Ok(2 * 3840 + 3 * 960 + 2 * 240));
        if let Ok(t) = ticks {
            assert_eq!(FollowActionDelay::from_ticks(t, ts, ppq), Ok(delay));
        }
    }

    let sig_6_8 = TimeSignature::new(6, 8);
    assert!(sig_6_8.is_ok());
    if let Ok(ts) = sig_6_8 {
        assert_eq!(ts.ticks_per_beat(960), Ok(480));
        assert_eq!(ts.ticks_per_bar(960), Ok(2880));
    }

    assert!(matches!(
        TimeSignature::new(0, 4),
        Err(FollowActionError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        TimeSignature::new(4, 3),
        Err(FollowActionError::InvalidTimeSignature { .. })
    ));
}

#[test]
fn test_probability_distribution_normalizes_exact_bps() {
    let mut cfg = FollowActionConfig::new_ab(
        FollowActionDelay::new(1, 0, 0),
        FollowActionBranch::new(FollowActionKind::Next, 1),
        FollowActionBranch::new(FollowActionKind::Previous, 1),
    );
    cfg.extra_branches
        .push(FollowActionBranch::new(FollowActionKind::First, 1));

    let dist = cfg.normalized_distribution();
    assert!(dist.is_ok());
    if let Ok(d) = dist {
        assert_eq!(d.total_weight, 3);
        assert_eq!(d.total_bps(), 10_000);
        assert_eq!(d.branches[0].share_bps, 3334);
        assert_eq!(d.branches[1].share_bps, 3333);
        assert_eq!(d.branches[2].share_bps, 3333);
    }

    let zero_cfg = FollowActionConfig::new_ab(
        FollowActionDelay::new(1, 0, 0),
        FollowActionBranch::new(FollowActionKind::Next, 0),
        FollowActionBranch::new(FollowActionKind::Stop, 0),
    );
    assert_eq!(
        zero_cfg.validate(TimeSignature::common_time(), 960),
        Err(FollowActionError::ZeroTotalWeight)
    );
}

#[test]
fn test_weighted_selection_and_global_chance() {
    let mut cfg = FollowActionConfig::new_ab(
        FollowActionDelay::new(1, 0, 0),
        FollowActionBranch::new(FollowActionKind::Next, 3),
        FollowActionBranch::new(FollowActionKind::Last, 1),
    );
    cfg.global_chance_bps = 5000;

    let skipped = select_follow_action_branch(&cfg, 6000, 0);
    assert!(skipped.is_ok());
    if let Ok(a) = skipped {
        assert!(a.skipped_by_chance);
        assert_eq!(a.chosen_kind, FollowActionKind::NoAction);
    }

    let pick_a = select_follow_action_branch(&cfg, 4999, 2);
    assert!(pick_a.is_ok());
    if let Ok(a) = pick_a {
        assert!(!a.skipped_by_chance);
        assert_eq!(a.chosen_branch_index, Some(0));
        assert_eq!(a.chosen_kind, FollowActionKind::Next);
    }

    let pick_b = select_follow_action_branch(&cfg, 0, 3);
    assert!(pick_b.is_ok());
    if let Ok(a) = pick_b {
        assert_eq!(a.chosen_branch_index, Some(1));
        assert_eq!(a.chosen_kind, FollowActionKind::Last);
    }
}

#[test]
fn test_resolve_target_index_boundaries() {
    assert_eq!(
        resolve_target_index(FollowActionKind::Stop, 0, 4, 0),
        Ok(None)
    );
    assert_eq!(
        resolve_target_index(FollowActionKind::Previous, 0, 4, 0),
        Ok(Some(0))
    );
    assert_eq!(
        resolve_target_index(FollowActionKind::Next, 3, 4, 0),
        Ok(Some(3))
    );
    assert_eq!(
        resolve_target_index(FollowActionKind::First, 2, 4, 0),
        Ok(Some(0))
    );
    assert_eq!(
        resolve_target_index(FollowActionKind::Last, 1, 4, 0),
        Ok(Some(3))
    );
    assert_eq!(
        resolve_target_index(FollowActionKind::Other, 1, 1, 0),
        Ok(None)
    );

    for roll in 0..10 {
        let out = resolve_target_index(FollowActionKind::Other, 2, 4, roll);
        assert!(out.is_ok());
        if let Ok(Some(idx)) = out {
            assert_ne!(idx, 2);
            assert!(idx < 4);
        }
    }

    assert!(matches!(
        resolve_target_index(FollowActionKind::JumpToIndex(5), 0, 4, 0),
        Err(FollowActionError::TargetOutOfRange {
            target: 5,
            limit: 4
        })
    ));
}

#[test]
fn test_countdown_state_quantization_and_cancel() {
    let ts = TimeSignature::common_time();
    let armed = CountdownState::arm(1000, 1000, GlobalQuantization::OneBar, ts, 960);
    assert!(armed.is_ok());
    if let Ok(mut cd) = armed {
        assert_eq!(cd.delay_fire_tick, 2000);
        assert_eq!(cd.quantized_fire_tick, 3840);
        assert_eq!(cd.phase, CountdownPhase::Counting);

        assert_eq!(cd.update(2500, ts, 960), Ok(false));
        assert_eq!(cd.phase, CountdownPhase::QuantizeWaiting);
        assert!(cd.progress_bps > 0 && cd.progress_bps < 10_000);

        assert_eq!(cd.update(3840, ts, 960), Ok(true));
        assert_eq!(cd.phase, CountdownPhase::Fired);
        assert_eq!(cd.remaining_ticks, 0);
        assert_eq!(cd.progress_bps, 10_000);
    }

    let armed2 = CountdownState::arm(0, 3840, GlobalQuantization::None, ts, 960);
    if let Ok(mut cd) = armed2 {
        cd.cancel();
        assert_eq!(cd.phase, CountdownPhase::Cancelled);
        assert_eq!(cd.update(5000, ts, 960), Ok(false));
    }
}

#[test]
fn test_engine_scene_chain_advance_and_clip_link() {
    let ts = TimeSignature::common_time();
    let mut engine = FollowActionChainEngine::new(ts, 42);

    let cfg_1 = FollowActionConfig::new_ab(
        FollowActionDelay::new(1, 0, 0),
        FollowActionBranch::new(FollowActionKind::Next, 1),
        FollowActionBranch::new(FollowActionKind::Stop, 0),
    );
    let cfg_2 = FollowActionConfig::new_ab(
        FollowActionDelay::new(1, 0, 0),
        FollowActionBranch::new(FollowActionKind::JumpToIndex(2), 1),
        FollowActionBranch::new(FollowActionKind::Stop, 0),
    );
    let cfg_3 = FollowActionConfig::new_ab(
        FollowActionDelay::new(1, 0, 0),
        FollowActionBranch::new(FollowActionKind::Stop, 1),
        FollowActionBranch::new(FollowActionKind::NoAction, 0),
    );

    assert!(
        engine
            .register_scene(
                SceneEntry::new(10, "前奏", cfg_1)
                    .ok()
                    .unwrap_or_else(|| SceneEntry {
                        scene_id: 10,
                        name: String::from("前奏"),
                        config: FollowActionConfig::disabled(),
                        clip_count: 0,
                        tags: std::collections::BTreeSet::new(),
                    })
            )
            .is_ok()
    );
    assert!(
        engine
            .register_scene(SceneEntry {
                scene_id: 20,
                name: String::from("主歌"),
                config: cfg_2,
                clip_count: 2,
                tags: std::collections::BTreeSet::new(),
            })
            .is_ok()
    );
    assert!(
        engine
            .register_scene(SceneEntry {
                scene_id: 30,
                name: String::from("尾声"),
                config: cfg_3,
                clip_count: 1,
                tags: std::collections::BTreeSet::new(),
            })
            .is_ok()
    );

    let mut clip_cfg = FollowActionConfig::new_ab(
        FollowActionDelay::new(0, 0, 0),
        FollowActionBranch::new(FollowActionKind::PlayAgain, 1),
        FollowActionBranch::new(FollowActionKind::Stop, 0),
    );
    clip_cfg.linked = LinkedClipMode::LinkedToClipLength { cycles: 2 };
    let clip_res = ClipSlotEntry::new(1, 100, "鼓组循环", 1920, clip_cfg);
    assert!(clip_res.is_ok());
    if let Ok(clip) = clip_res {
        assert!(engine.register_clip(clip).is_ok());
    }
    let clip_cd = engine.clip_countdown(1, 100, 0);
    assert!(clip_cd.is_ok());
    if let Ok(cd) = clip_cd {
        assert_eq!(cd.quantized_fire_tick, 3840);
    }

    assert!(engine.launch_scene(10, 0).is_ok());
    let mid = engine.advance_to_tick(1920);
    assert_eq!(mid, Ok(Vec::new()));
    assert_eq!(engine.countdown().progress_bps, 5000);

    let events = engine.advance_to_tick(12_000);
    assert!(events.is_ok());
    if let Ok(evs) = events {
        assert_eq!(evs.len(), 3);
        assert_eq!(evs[0].from_scene_id, 10);
        assert_eq!(evs[0].to_scene_id, Some(20));
        assert_eq!(evs[0].tick, 3840);
        assert_eq!(evs[1].from_scene_id, 20);
        assert_eq!(evs[1].to_scene_id, Some(30));
        assert_eq!(evs[1].tick, 7680);
        assert_eq!(evs[2].from_scene_id, 30);
        assert_eq!(evs[2].to_scene_id, None);
        assert_eq!(evs[2].tick, 11_520);
    }
    assert_eq!(engine.current_scene_id(), None);
}

#[test]
fn test_safety_validation_and_deterministic_simulation() {
    let ts = TimeSignature::common_time();
    let mut engine = FollowActionChainEngine::new(ts, 2027);

    let cfg_a = FollowActionConfig::new_ab(
        FollowActionDelay::new(1, 0, 0),
        FollowActionBranch::new(FollowActionKind::JumpToIndex(1), 3),
        FollowActionBranch::new(FollowActionKind::JumpToIndex(2), 1),
    );
    let cfg_b = FollowActionConfig::new_ab(
        FollowActionDelay::new(1, 0, 0),
        FollowActionBranch::new(FollowActionKind::First, 1),
        FollowActionBranch::new(FollowActionKind::Stop, 0),
    );
    let cfg_c = FollowActionConfig::new_ab(
        FollowActionDelay::new(1, 0, 0),
        FollowActionBranch::new(FollowActionKind::First, 1),
        FollowActionBranch::new(FollowActionKind::Stop, 0),
    );

    assert!(
        engine
            .register_scene(SceneEntry {
                scene_id: 1,
                name: String::from("段落A"),
                config: cfg_a,
                clip_count: 1,
                tags: std::collections::BTreeSet::new(),
            })
            .is_ok()
    );
    assert!(
        engine
            .register_scene(SceneEntry {
                scene_id: 2,
                name: String::from("段落B"),
                config: cfg_b,
                clip_count: 1,
                tags: std::collections::BTreeSet::new(),
            })
            .is_ok()
    );
    assert!(
        engine
            .register_scene(SceneEntry {
                scene_id: 3,
                name: String::from("段落C"),
                config: cfg_c,
                clip_count: 1,
                tags: std::collections::BTreeSet::new(),
            })
            .is_ok()
    );

    let safety = engine.validate_chain_safety(false);
    assert!(safety.is_ok());
    if let Ok(report) = safety {
        assert!(report.is_clean());
    }

    let sim = engine.simulate_scene_steps(1, 400);
    assert!(sim.is_ok());
    if let Ok(report) = sim {
        assert_eq!(report.steps_executed, 400);
        assert!(!report.stopped_early);
        let b_cnt = report.visit_counts.get(&2).copied().unwrap_or(0);
        let c_cnt = report.visit_counts.get(&3).copied().unwrap_or(0);
        assert!(b_cnt > c_cnt);
    }

    let mut prng = DeterministicPrng::new(7);
    assert!(matches!(
        prng.next_bound(0),
        Err(FollowActionError::InvalidRollBound)
    ));
}

#[test]
fn test_chinese_error_messages() {
    let err = FollowActionError::ZeroTotalWeight;
    assert!(err.to_string().contains("总权重"));

    let err2 = FollowActionError::ClockRegression {
        previous_tick: 100,
        current_tick: 50,
    };
    assert!(err2.to_string().contains("倒退"));
}
