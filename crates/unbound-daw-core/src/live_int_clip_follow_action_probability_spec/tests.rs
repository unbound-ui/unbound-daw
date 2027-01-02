use super::*;

fn make_engine(tracks: u32, scenes: u32, seed: u64) -> FollowActionEngine {
    let config = GridConfig::new(tracks, scenes);
    match FollowActionEngine::new(config, seed) {
        Ok(engine) => engine,
        Err(err) => {
            assert!(false, "初始化引擎失败：{}", err);
            loop {}
        }
    }
}

fn register_basic_slot(
    engine: &mut FollowActionEngine,
    track: u32,
    scene: u32,
    length_ticks: u64,
    rule: FollowActionRule,
) {
    let coord = SlotCoordinate::new(track, scene);
    let id = format!("clip_t{}_s{}", track, scene);
    let spec = ClipSlotSpec::occupied(coord, &id, length_ticks, true, rule);
    assert!(engine.register_slot(spec).is_ok());
}

#[test]
fn schema_and_limits_are_sane() {
    assert_eq!(spec_schema_version(), "UNBOUND_LIVE_INT_W78_V1");
    assert!(max_supported_tracks() >= 64);
    assert!(max_supported_scenes() >= 64);
    assert!(max_supported_chain_depth() >= 16);
}

#[test]
fn config_validation_rejects_invalid_values() {
    let zero_track = GridConfig::new(0, 4);
    assert!(zero_track.validate().is_err());

    let zero_scene = GridConfig::new(4, 0);
    assert!(zero_scene.validate().is_err());

    let mut bad_ppq = GridConfig::new(4, 4);
    bad_ppq.ppq = 0;
    assert!(bad_ppq.validate().is_err());

    let mut bad_bpm = GridConfig::new(4, 4);
    bad_bpm.tempo_bpm_x100 = 100;
    assert!(bad_bpm.validate().is_err());

    let mut bad_sr = GridConfig::new(4, 4);
    bad_sr.sample_rate_hz = 1000;
    assert!(bad_sr.validate().is_err());

    let mut bad_depth = GridConfig::new(4, 4);
    bad_depth.max_chain_depth = 0;
    assert!(bad_depth.validate().is_err());
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = FollowActionError::ZeroTotalWeight;
    assert!(err.to_string().contains("总权重"));

    let err_seed = FollowActionError::InvalidPrngSeed;
    assert!(err_seed.to_string().contains("种子"));

    let err_track = FollowActionError::TrackOutOfBounds {
        track_index: 9,
        limit: 4,
    };
    assert!(err_track.to_string().contains("轨道索引"));

    let err_checksum = FollowActionError::ChecksumMismatch {
        expected: String::from("aa"),
        actual: String::from("bb"),
    };
    assert!(err_checksum.to_string().contains("校验和"));
}

#[test]
fn prng_rejects_zero_seed_and_is_deterministic() {
    assert!(DeterministicPrng::from_seed(0).is_err());

    let mut a = match DeterministicPrng::from_seed(42) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let mut b = match DeterministicPrng::from_seed(42) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    for _ in 0..32 {
        assert_eq!(a.next_u64(), b.next_u64());
    }
    assert_eq!(a.step_count(), 32);
    a.reset();
    assert_eq!(a.step_count(), 0);
    assert_eq!(a.current_state(), 42);
}

#[test]
fn prng_weighted_index_respects_zero_weights() {
    let mut prng = match DeterministicPrng::from_seed(1337) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    assert!(prng.next_weighted_index(&[0, 0, 0]).is_err());
    for _ in 0..50 {
        let idx = prng.next_weighted_index(&[0, 100, 0]);
        assert_eq!(idx, Ok(1));
    }
}

#[test]
fn branch_selection_dual_weight_distribution_within_tolerance() {
    let mut engine = make_engine(2, 4, 20270102);
    let rule = FollowActionRule::dual_branch(
        ClipFollowActionKind::Next,
        70,
        ClipFollowActionKind::Previous,
        30,
        FollowTriggerMode::LoopCount(1),
        EmptySlotPolicy::SkipEmptyWrap,
        QuantizationGrid::Bar,
    );
    register_basic_slot(&mut engine, 0, 0, 3840, rule);
    register_basic_slot(&mut engine, 0, 1, 3840, FollowActionRule::disabled());

    let stats_res = engine.simulate_distribution(SlotCoordinate::new(0, 0), 20_000, 20_000);
    assert!(stats_res.is_ok());
    if let Ok(stats) = stats_res {
        assert_eq!(stats.iterations, 20_000);
        assert_eq!(stats.branch_a_hits + stats.branch_b_hits, 20_000);
        assert_eq!(stats.expected_ratio_a_ppm, 700_000);
        assert!(stats.within_tolerance, "偏差过大：{}", stats.abs_error_ppm);
    }
}

#[test]
fn branch_selection_rejects_zero_total_weight() {
    let rule = FollowActionRule::dual_branch(
        ClipFollowActionKind::Next,
        0,
        ClipFollowActionKind::Stop,
        0,
        FollowTriggerMode::LoopCount(1),
        EmptySlotPolicy::StopOnEmpty,
        QuantizationGrid::Bar,
    );
    assert_eq!(rule.total_weight(), Err(FollowActionError::ZeroTotalWeight));
    assert!(rule.validate().is_err());
}

#[test]
fn action_label_roundtrip_works() {
    let actions = [
        ClipFollowActionKind::None,
        ClipFollowActionKind::Stop,
        ClipFollowActionKind::PlayAgain,
        ClipFollowActionKind::Previous,
        ClipFollowActionKind::Next,
        ClipFollowActionKind::First,
        ClipFollowActionKind::Last,
        ClipFollowActionKind::Any,
        ClipFollowActionKind::Other,
        ClipFollowActionKind::JumpToScene(5),
        ClipFollowActionKind::JumpToSlot(12),
    ];
    for action in actions {
        let lbl = action.label();
        assert_eq!(ClipFollowActionKind::parse_label(&lbl), Ok(action));
    }
    assert!(ClipFollowActionKind::parse_label("unknown_action").is_err());
}

#[test]
fn empty_slot_policy_skip_wrap_and_clamp() {
    let mut engine = make_engine(1, 5, 99);
    register_basic_slot(&mut engine, 0, 0, 3840, FollowActionRule::disabled());
    register_basic_slot(&mut engine, 0, 3, 3840, FollowActionRule::disabled());

    let mut prng = match DeterministicPrng::from_seed(77) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    let wrap_res = engine.resolve_action_target(
        SlotCoordinate::new(0, 0),
        ClipFollowActionKind::Next,
        EmptySlotPolicy::SkipEmptyWrap,
        &mut prng,
    );
    if let Ok((target, skipped, stopped, _)) = wrap_res {
        assert_eq!(target, Some(SlotCoordinate::new(0, 3)));
        assert_eq!(skipped.len(), 2);
        assert!(!stopped);
    } else {
        assert!(false, "SkipEmptyWrap 解析失败");
    }

    let clamp_res = engine.resolve_action_target(
        SlotCoordinate::new(0, 3),
        ClipFollowActionKind::Next,
        EmptySlotPolicy::SkipEmptyClamp,
        &mut prng,
    );
    if let Ok((target, skipped, stopped, _)) = clamp_res {
        assert_eq!(target, None);
        assert_eq!(skipped.len(), 1);
        assert!(stopped);
    } else {
        assert!(false, "SkipEmptyClamp 解析失败");
    }

    let stop_res = engine.resolve_action_target(
        SlotCoordinate::new(0, 0),
        ClipFollowActionKind::Next,
        EmptySlotPolicy::StopOnEmpty,
        &mut prng,
    );
    if let Ok((target, skipped, stopped, _)) = stop_res {
        assert_eq!(target, None);
        assert_eq!(skipped.len(), 1);
        assert!(stopped);
    } else {
        assert!(false, "StopOnEmpty 解析失败");
    }

    let self_res = engine.resolve_action_target(
        SlotCoordinate::new(0, 0),
        ClipFollowActionKind::Next,
        EmptySlotPolicy::TreatEmptyAsSelf,
        &mut prng,
    );
    if let Ok((target, _, stopped, retriggered)) = self_res {
        assert_eq!(target, Some(SlotCoordinate::new(0, 0)));
        assert!(!stopped);
        assert!(retriggered);
    } else {
        assert!(false, "TreatEmptyAsSelf 解析失败");
    }
}

#[test]
fn other_action_never_selects_self_when_other_clips_exist() {
    let mut engine = make_engine(1, 4, 12345);
    for s in 0..4 {
        register_basic_slot(&mut engine, 0, s, 3840, FollowActionRule::disabled());
    }
    let mut prng = match DeterministicPrng::from_seed(555) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };
    let source = SlotCoordinate::new(0, 2);
    let mut seen = BTreeSet::new();
    for _ in 0..100 {
        if let Ok((Some(target), _, stopped, retriggered)) = engine.resolve_action_target(
            source,
            ClipFollowActionKind::Other,
            EmptySlotPolicy::FallbackPlayAgain,
            &mut prng,
        ) {
            assert_ne!(target, source);
            assert!(!stopped);
            assert!(!retriggered);
            seen.insert(target.scene_index);
        } else {
            assert!(false, "Other 动作必须返回非自身候选");
        }
    }
    assert_eq!(seen.len(), 3);
}

#[test]
fn first_last_previous_jump_actions_work() {
    let mut engine = make_engine(1, 4, 888);
    register_basic_slot(&mut engine, 0, 0, 3840, FollowActionRule::disabled());
    register_basic_slot(&mut engine, 0, 2, 3840, FollowActionRule::disabled());
    register_basic_slot(&mut engine, 0, 3, 3840, FollowActionRule::disabled());

    let mut prng = match DeterministicPrng::from_seed(999) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{}", e);
            return;
        }
    };

    let first = engine.resolve_action_target(
        SlotCoordinate::new(0, 3),
        ClipFollowActionKind::First,
        EmptySlotPolicy::StopOnEmpty,
        &mut prng,
    );
    assert_eq!(
        first.ok().and_then(|v| v.0),
        Some(SlotCoordinate::new(0, 0))
    );

    let last = engine.resolve_action_target(
        SlotCoordinate::new(0, 0),
        ClipFollowActionKind::Last,
        EmptySlotPolicy::StopOnEmpty,
        &mut prng,
    );
    assert_eq!(last.ok().and_then(|v| v.0), Some(SlotCoordinate::new(0, 3)));

    let prev = engine.resolve_action_target(
        SlotCoordinate::new(0, 2),
        ClipFollowActionKind::Previous,
        EmptySlotPolicy::SkipEmptyWrap,
        &mut prng,
    );
    assert_eq!(prev.ok().and_then(|v| v.0), Some(SlotCoordinate::new(0, 0)));

    let jump = engine.resolve_action_target(
        SlotCoordinate::new(0, 0),
        ClipFollowActionKind::JumpToScene(2),
        EmptySlotPolicy::StopOnEmpty,
        &mut prng,
    );
    assert_eq!(jump.ok().and_then(|v| v.0), Some(SlotCoordinate::new(0, 2)));
}

#[test]
fn quantization_boundary_and_sample_offset_calculation() {
    let engine = make_engine(2, 4, 1);

    let b_bar = engine.compute_quantization_boundary(1200, QuantizationGrid::Bar);
    if let Ok(b) = b_bar {
        assert_eq!(b.scheduled_tick, 3840);
        assert_eq!(b.delta_ticks, 2640);
        assert!(!b.aligned);
        assert_eq!(b.bar_index, 1);
        assert_eq!(b.beat_index, 0);
        assert_eq!(b.sample_offset, 96000);
    } else {
        assert!(false, "小节量化计算失败");
    }

    let b_exact = engine.compute_quantization_boundary(3840, QuantizationGrid::Bar);
    if let Ok(b) = b_exact {
        assert_eq!(b.scheduled_tick, 3840);
        assert_eq!(b.delta_ticks, 0);
        assert!(b.aligned);
    } else {
        assert!(false, "对齐量化计算失败");
    }

    let b_none = engine.compute_quantization_boundary(1234, QuantizationGrid::None);
    if let Ok(b) = b_none {
        assert_eq!(b.scheduled_tick, 1234);
        assert_eq!(b.delta_ticks, 0);
        assert!(b.aligned);
    } else {
        assert!(false, "无量化计算失败");
    }

    assert!(QuantizationGrid::Ticks(0).validate().is_err());
}

#[test]
fn loop_count_trigger_waits_until_threshold_and_advances_tick() {
    let mut engine = make_engine(1, 3, 2027);
    let rule = FollowActionRule::single_branch(
        ClipFollowActionKind::Next,
        FollowTriggerMode::LoopCount(3),
        EmptySlotPolicy::SkipEmptyWrap,
        QuantizationGrid::Bar,
    );
    register_basic_slot(&mut engine, 0, 0, 3840, rule);
    register_basic_slot(&mut engine, 0, 1, 3840, FollowActionRule::disabled());

    assert!(engine.start_clip(SlotCoordinate::new(0, 0), 0).is_ok());

    let res_early = engine.evaluate_clip_trigger(SlotCoordinate::new(0, 0), 2000, 2, 0);
    if let Ok(r) = res_early {
        assert_eq!(r.action, ClipFollowActionKind::None);
        assert_eq!(r.target, None);
    } else {
        assert!(false, "未达标评估失败");
    }

    let res_ready = engine.evaluate_clip_trigger(SlotCoordinate::new(0, 0), 2000, 3, 0);
    if let Ok(r) = res_ready {
        assert_eq!(r.action, ClipFollowActionKind::Next);
        assert_eq!(r.target, Some(SlotCoordinate::new(0, 1)));
        assert_eq!(r.boundary.scheduled_tick, 3840);
    } else {
        assert!(false, "达标评估失败");
    }

    let executed = engine.advance_tick(3840);
    if let Ok(list) = executed {
        assert_eq!(list.len(), 1);
        assert_eq!(engine.active_slot_on_track(0), Some(1));
    } else {
        assert!(false, "推进 Tick 执行失败");
    }

    assert!(engine.advance_tick(1000).is_err());
}

#[test]
fn scene_chain_modes_and_ping_pong_work() {
    let mut engine = make_engine(2, 3, 303);
    for s in 0..3 {
        register_basic_slot(&mut engine, 0, s, 3840, FollowActionRule::disabled());
    }

    let rule_ping_0 = SceneChainRule::new(0, 1, SceneChainMode::PingPong, QuantizationGrid::Bar);
    let rule_ping_1 = SceneChainRule::new(1, 1, SceneChainMode::PingPong, QuantizationGrid::Bar);
    let rule_ping_2 = SceneChainRule::new(2, 1, SceneChainMode::PingPong, QuantizationGrid::Bar);
    assert!(engine.register_scene_chain(rule_ping_0).is_ok());
    assert!(engine.register_scene_chain(rule_ping_1).is_ok());
    assert!(engine.register_scene_chain(rule_ping_2).is_ok());

    let dup = SceneChainRule::new(0, 1, SceneChainMode::WrapFirst, QuantizationGrid::Bar);
    assert!(engine.register_scene_chain(dup).is_err());

    let r0 = engine.evaluate_scene_chain(0, 0, 1);
    assert_eq!(r0.ok().flatten().map(|v| v.0), Some(1));
    let r1 = engine.evaluate_scene_chain(1, 3840, 1);
    assert_eq!(r1.ok().flatten().map(|v| v.0), Some(2));
    let r2 = engine.evaluate_scene_chain(2, 7680, 1);
    assert_eq!(r2.ok().flatten().map(|v| v.0), Some(1));
    assert_eq!(engine.ping_pong_direction(), -1);
    let r3 = engine.evaluate_scene_chain(1, 11520, 1);
    assert_eq!(r3.ok().flatten().map(|v| v.0), Some(0));
}

#[test]
fn static_cycle_detection_and_depth_guard() {
    let mut engine = make_engine(1, 3, 404);
    let to_1 = FollowActionRule::single_branch(
        ClipFollowActionKind::Next,
        FollowTriggerMode::LoopCount(1),
        EmptySlotPolicy::SkipEmptyWrap,
        QuantizationGrid::Bar,
    );
    let back_0 = FollowActionRule::single_branch(
        ClipFollowActionKind::First,
        FollowTriggerMode::LoopCount(1),
        EmptySlotPolicy::SkipEmptyWrap,
        QuantizationGrid::Bar,
    );
    register_basic_slot(&mut engine, 0, 0, 3840, to_1);
    register_basic_slot(&mut engine, 0, 1, 3840, back_0);

    let cycles = engine.detect_potential_cycles(0);
    assert!(!cycles.is_empty());

    let over =
        engine.evaluate_clip_trigger(SlotCoordinate::new(0, 0), 0, 1, max_supported_chain_depth());
    assert!(matches!(
        over,
        Err(FollowActionError::MaxChainDepthExceeded { .. })
    ));
}

#[test]
fn canonical_snapshot_checksum_and_tamper_detection() {
    let mut engine = make_engine(2, 2, 505);
    let rule = FollowActionRule::single_branch(
        ClipFollowActionKind::PlayAgain,
        FollowTriggerMode::LoopCount(2),
        EmptySlotPolicy::FallbackPlayAgain,
        QuantizationGrid::Quarter,
    );
    register_basic_slot(&mut engine, 0, 0, 1920, rule);
    let snap = engine.encode_canonical_snapshot();
    assert!(snap.contains("schema=UNBOUND_LIVE_INT_W78_V1"));
    assert!(snap.contains("checksum="));

    let verified = FollowActionEngine::verify_canonical_snapshot(&snap);
    assert!(verified.is_ok());

    let tampered = snap.replace("prng_seed=505", "prng_seed=999");
    let bad = FollowActionEngine::verify_canonical_snapshot(&tampered);
    assert!(matches!(
        bad,
        Err(FollowActionError::ChecksumMismatch { .. })
    ));
}

#[test]
fn prng_snapshot_stack_and_summary_metrics() {
    let mut engine = make_engine(1, 2, 707);
    let rule = FollowActionRule::dual_branch(
        ClipFollowActionKind::Next,
        50,
        ClipFollowActionKind::Stop,
        50,
        FollowTriggerMode::LoopCount(1),
        EmptySlotPolicy::SkipEmptyWrap,
        QuantizationGrid::Bar,
    );
    register_basic_slot(&mut engine, 0, 0, 3840, rule);
    register_basic_slot(&mut engine, 0, 1, 3840, FollowActionRule::disabled());

    let initial = engine.prng_state();
    engine.push_prng_snapshot();
    assert!(
        engine
            .evaluate_clip_trigger(SlotCoordinate::new(0, 0), 0, 1, 0)
            .is_ok()
    );
    assert_ne!(engine.prng_state(), initial);
    assert_eq!(engine.pop_prng_snapshot(), Ok(initial));
    assert_eq!(engine.prng_state(), initial);
    assert!(engine.pop_prng_snapshot().is_err());

    let summary = engine.build_summary();
    assert_eq!(summary.total_evaluations, 1);
    assert_eq!(summary.branch_a_count + summary.branch_b_count, 1);
    assert!(!summary.action_histogram.is_empty());
}
