use super::{
    FollowActionRule, FollowActionSlot, FollowActionTarget, FollowActionTiming, LaunchQuantization,
    LaunchRoundingMode, SceneEntry, SceneGridSpec, SceneSpecError, SceneStatus, TimeSignature,
    ValidationSeverity, align_launch_tick, normalize_follow_action_weights,
    quantization_step_ticks, select_follow_action_deterministic, validate_scene_grid,
    validate_scene_jump,
};

fn base_spec(scenes: Vec<SceneEntry>) -> SceneGridSpec {
    SceneGridSpec {
        spec_version: 1,
        ppq: 480,
        default_time_sig: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        global_quant: LaunchQuantization::OneBar,
        default_rounding: LaunchRoundingMode::NextGrid,
        allow_cross_disabled_jump: false,
        allow_self_loop: false,
        max_follow_chain_depth: 16,
        scenes,
    }
}

fn simple_scene(id: &str, name: &str, order_index: usize, status: SceneStatus) -> SceneEntry {
    SceneEntry {
        id: String::from(id),
        name: String::from(name),
        order_index,
        status,
        quant_override: None,
        tempo_bpm_milli: Some(120_000),
        time_sig_override: None,
        follow_action: None,
        lock_jump_source: false,
        max_auto_repeats: None,
    }
}

#[test]
fn test_time_signature_and_quant_ticks() {
    let sig_44 = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    assert_eq!(sig_44.beat_ticks(480), Ok(480));
    assert_eq!(sig_44.bar_ticks(480), Ok(1920));
    assert_eq!(
        quantization_step_ticks(LaunchQuantization::OneBar, sig_44, 480),
        Ok(1920)
    );
    assert_eq!(
        quantization_step_ticks(LaunchQuantization::FourBars, sig_44, 480),
        Ok(7680)
    );
    assert_eq!(
        quantization_step_ticks(LaunchQuantization::QuarterNote, sig_44, 480),
        Ok(480)
    );
    assert_eq!(
        quantization_step_ticks(LaunchQuantization::TripletEighth, sig_44, 480),
        Ok(160)
    );
    assert_eq!(
        quantization_step_ticks(LaunchQuantization::CustomTicks { ticks: 360 }, sig_44, 480),
        Ok(360)
    );

    let sig_68 = TimeSignature {
        numerator: 6,
        denominator: 8,
    };
    assert_eq!(sig_68.beat_ticks(480), Ok(240));
    assert_eq!(sig_68.bar_ticks(480), Ok(1440));

    let bad_sig = TimeSignature {
        numerator: 4,
        denominator: 3,
    };
    assert!(bad_sig.validate().is_err());
    assert_eq!(
        quantization_step_ticks(LaunchQuantization::CustomTicks { ticks: 0 }, sig_44, 480),
        Err(SceneSpecError::InvalidCustomQuantTicks { ticks: 0 })
    );
}

#[test]
fn test_align_launch_tick_modes() {
    let sig = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    let next = align_launch_tick(
        500,
        0,
        LaunchQuantization::OneBar,
        LaunchRoundingMode::NextGrid,
        sig,
        480,
    );
    assert!(next.is_ok());
    if let Ok(aligned) = next {
        assert_eq!(aligned.scheduled_tick, 1920);
        assert_eq!(aligned.wait_ticks, 1420);
        assert_eq!(aligned.wait_bars_floor, 0);
    }

    let nearest_down = align_launch_tick(
        400,
        0,
        LaunchQuantization::OneBar,
        LaunchRoundingMode::NearestGrid,
        sig,
        480,
    );
    assert!(nearest_down.is_ok());
    if let Ok(aligned) = nearest_down {
        assert_eq!(aligned.scheduled_tick, 0);
        assert_eq!(aligned.wait_ticks, 0);
    }

    let immediate = align_launch_tick(
        500,
        0,
        LaunchQuantization::OneBar,
        LaunchRoundingMode::Immediate,
        sig,
        480,
    );
    assert!(immediate.is_ok());
    if let Ok(aligned) = immediate {
        assert_eq!(aligned.scheduled_tick, 500);
        assert_eq!(aligned.wait_ticks, 0);
    }

    let bad_origin = align_launch_tick(
        10,
        100,
        LaunchQuantization::OneBar,
        LaunchRoundingMode::NextGrid,
        sig,
        480,
    );
    assert!(matches!(
        bad_origin,
        Err(SceneSpecError::InvalidOriginTick { .. })
    ));
}

#[test]
fn test_follow_action_weight_normalization_and_selection() {
    let rule = FollowActionRule {
        enabled: true,
        timing: FollowActionTiming {
            bars: 4,
            beats: 0,
            sixteenths: 0,
        },
        slots: vec![
            FollowActionSlot {
                target: FollowActionTarget::Next,
                weight: 1,
            },
            FollowActionSlot {
                target: FollowActionTarget::JumpToScene {
                    target_id: String::from("chorus"),
                },
                weight: 1,
            },
            FollowActionSlot {
                target: FollowActionTarget::Stop,
                weight: 1,
            },
        ],
        require_valid_target: true,
    };
    let probs = normalize_follow_action_weights("verse", &rule);
    assert!(probs.is_ok());
    if let Ok(items) = probs {
        let sum: u32 = items.iter().map(|i| i.probability_permille).sum();
        assert_eq!(sum, 1000);
        assert_eq!(items[0].probability_permille, 334);
        assert_eq!(items[1].probability_permille, 333);
        assert_eq!(items[2].probability_permille, 333);
    }

    assert_eq!(
        select_follow_action_deterministic("verse", &rule, 0),
        Ok(Some(FollowActionTarget::Next))
    );
    assert_eq!(
        select_follow_action_deterministic("verse", &rule, 500),
        Ok(Some(FollowActionTarget::JumpToScene {
            target_id: String::from("chorus"),
        }))
    );
    assert_eq!(
        select_follow_action_deterministic("verse", &rule, 999),
        Ok(Some(FollowActionTarget::Stop))
    );
    assert!(matches!(
        select_follow_action_deterministic("verse", &rule, 1000),
        Err(SceneSpecError::InvalidProbabilityRoll { .. })
    ));
}

#[test]
fn test_validate_scene_grid_happy_path() {
    let mut intro = simple_scene("intro", "前奏", 0, SceneStatus::Active);
    intro.follow_action = Some(FollowActionRule {
        enabled: true,
        timing: FollowActionTiming {
            bars: 4,
            beats: 0,
            sixteenths: 0,
        },
        slots: vec![FollowActionSlot {
            target: FollowActionTarget::Next,
            weight: 100,
        }],
        require_valid_target: true,
    });
    let mut verse = simple_scene("verse", "主歌", 1, SceneStatus::Active);
    verse.follow_action = Some(FollowActionRule {
        enabled: true,
        timing: FollowActionTiming {
            bars: 8,
            beats: 0,
            sixteenths: 0,
        },
        slots: vec![
            FollowActionSlot {
                target: FollowActionTarget::JumpToScene {
                    target_id: String::from("chorus"),
                },
                weight: 70,
            },
            FollowActionSlot {
                target: FollowActionTarget::Stop,
                weight: 30,
            },
        ],
        require_valid_target: true,
    });
    let chorus = simple_scene("chorus", "副歌", 2, SceneStatus::Active);
    let spec = base_spec(vec![intro, verse, chorus]);

    let report = validate_scene_grid(&spec);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.is_valid);
        assert_eq!(r.scene_count, 3);
        assert_eq!(r.active_scene_count, 3);
        assert!(r.unreachable_scene_ids.is_empty());
        assert!(!r.has_absorbing_cycle);
        assert_eq!(r.jump_edges.len(), 2);
    }
}

#[test]
fn test_reject_duplicate_and_invalid_tempo_and_timing() {
    let dup = base_spec(vec![
        simple_scene("s1", "场景一", 0, SceneStatus::Active),
        simple_scene("s1", "场景二", 1, SceneStatus::Active),
    ]);
    assert!(matches!(
        validate_scene_grid(&dup),
        Err(SceneSpecError::DuplicateSceneId { .. })
    ));

    let mut bad_bpm = simple_scene("s1", "场景一", 0, SceneStatus::Active);
    bad_bpm.tempo_bpm_milli = Some(10_000);
    assert!(matches!(
        validate_scene_grid(&base_spec(vec![bad_bpm])),
        Err(SceneSpecError::InvalidTempoBpmMilli { .. })
    ));

    let mut bad_timing = simple_scene("s1", "场景一", 0, SceneStatus::Active);
    bad_timing.follow_action = Some(FollowActionRule {
        enabled: true,
        timing: FollowActionTiming {
            bars: 0,
            beats: 0,
            sixteenths: 0,
        },
        slots: vec![FollowActionSlot {
            target: FollowActionTarget::Stop,
            weight: 1,
        }],
        require_valid_target: true,
    });
    assert!(matches!(
        validate_scene_grid(&base_spec(vec![bad_timing])),
        Err(SceneSpecError::InvalidFollowActionTiming { .. })
    ));
}

#[test]
fn test_illegal_jump_disabled_and_self_loop_rules() {
    let mut s1 = simple_scene("s1", "主场景", 0, SceneStatus::Active);
    s1.follow_action = Some(FollowActionRule {
        enabled: true,
        timing: FollowActionTiming {
            bars: 2,
            beats: 0,
            sixteenths: 0,
        },
        slots: vec![
            FollowActionSlot {
                target: FollowActionTarget::PlayAgain,
                weight: 50,
            },
            FollowActionSlot {
                target: FollowActionTarget::JumpToScene {
                    target_id: String::from("s2"),
                },
                weight: 50,
            },
        ],
        require_valid_target: true,
    });
    let s2 = simple_scene("s2", "禁用场景", 1, SceneStatus::Disabled);
    let spec = base_spec(vec![s1, s2]);

    let self_edge = validate_scene_jump(&spec, "s1", "s1");
    assert!(self_edge.is_ok());
    if let Ok(edge) = self_edge {
        assert!(!edge.legal);
        assert!(edge.reason.contains("自循环"));
    }

    let report = validate_scene_grid(&spec);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(!r.is_valid);
        let error_count = r
            .issues
            .iter()
            .filter(|i| i.severity == ValidationSeverity::Error)
            .count();
        assert_eq!(error_count, 2);
    }
}

#[test]
fn test_reachability_and_absorbing_cycle_detection() {
    let mut a = simple_scene("a", "循环甲", 0, SceneStatus::Active);
    a.follow_action = Some(FollowActionRule {
        enabled: true,
        timing: FollowActionTiming {
            bars: 1,
            beats: 0,
            sixteenths: 0,
        },
        slots: vec![FollowActionSlot {
            target: FollowActionTarget::JumpToScene {
                target_id: String::from("b"),
            },
            weight: 100,
        }],
        require_valid_target: true,
    });
    let mut b = simple_scene("b", "循环乙", 1, SceneStatus::Active);
    b.follow_action = Some(FollowActionRule {
        enabled: true,
        timing: FollowActionTiming {
            bars: 1,
            beats: 0,
            sixteenths: 0,
        },
        slots: vec![FollowActionSlot {
            target: FollowActionTarget::JumpToScene {
                target_id: String::from("a"),
            },
            weight: 100,
        }],
        require_valid_target: true,
    });
    let island = simple_scene("c", "孤岛场景", 2, SceneStatus::Active);
    let report = validate_scene_grid(&base_spec(vec![a, b, island]));
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.is_valid);
        assert!(r.has_absorbing_cycle);
        assert!(r.unreachable_scene_ids.contains("c"));
    }
}

#[test]
fn test_deterministic_fingerprint_and_zh_errors() {
    let spec_a = base_spec(vec![
        simple_scene("intro", "前奏", 0, SceneStatus::Active),
        simple_scene("outro", "尾声", 1, SceneStatus::Standby),
    ]);
    let spec_b = spec_a.clone();
    let r1 = validate_scene_grid(&spec_a);
    let r2 = validate_scene_grid(&spec_b);
    assert!(r1.is_ok() && r2.is_ok());
    if let (Ok(rep1), Ok(rep2)) = (r1, r2) {
        assert_eq!(rep1.spec_fingerprint_fnv1a64, rep2.spec_fingerprint_fnv1a64);
    }

    let err = SceneSpecError::InvalidPpq { ppq: 8 };
    let msg = err.message_zh();
    assert!(msg.contains("越界"));
    assert!(msg.contains("PPQ"));
}
