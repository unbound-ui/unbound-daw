use std::collections::BTreeMap;

use super::{
    ClipFollowActionRule, ClipSlotCoord, FollowActionBranch, FollowActionChainRegistry,
    FollowActionChainSpec, FollowActionKind, FollowActionLinkPolicy, FollowActionSpecError,
    FollowActionTiming, normalize_dual_branches, resolve_effective_trigger_ticks,
    validate_follow_action_chain,
};

fn timing_bars(bars: u32) -> FollowActionTiming {
    FollowActionTiming {
        bars,
        beats: 0,
        sub_ticks: 0,
        ticks_per_beat: 480,
        beats_per_bar: 4,
    }
}

fn make_rule(
    clip_id: &str,
    track_index: u32,
    scene_index: u32,
    bars: u32,
    primary: FollowActionBranch,
    secondary: FollowActionBranch,
) -> ClipFollowActionRule {
    ClipFollowActionRule {
        clip_id: clip_id.to_owned(),
        slot: ClipSlotCoord {
            track_index,
            scene_index,
        },
        clip_length_ticks: 1920,
        enabled: true,
        timing: timing_bars(bars),
        link_policy: FollowActionLinkPolicy::Unlinked,
        primary,
        secondary,
        allow_wrap_around: false,
        max_chain_steps: 16,
    }
}

#[test]
fn dual_branch_normalization_handles_all_weight_cases() {
    let both_zero = normalize_dual_branches(
        "clip_a",
        &FollowActionBranch {
            action: FollowActionKind::NextClip,
            weight: 0.0,
        },
        &FollowActionBranch {
            action: FollowActionKind::Stop,
            weight: 0.0,
        },
    );
    assert!(both_zero.is_ok());
    if let Ok(pair) = both_zero {
        assert_eq!(pair.active_branch_count, 0);
        assert_eq!(pair.primary_probability, 0.0);
        assert_eq!(pair.secondary_probability, 0.0);
        assert_eq!(pair.primary_action, FollowActionKind::NoAction);
    }

    let single = normalize_dual_branches(
        "clip_a",
        &FollowActionBranch {
            action: FollowActionKind::NextClip,
            weight: 0.0,
        },
        &FollowActionBranch {
            action: FollowActionKind::FirstClip,
            weight: 3.5,
        },
    );
    assert!(single.is_ok());
    if let Ok(pair) = single {
        assert_eq!(pair.active_branch_count, 1);
        assert_eq!(pair.primary_probability, 0.0);
        assert_eq!(pair.secondary_probability, 1.0);
        assert_eq!(pair.secondary_action, FollowActionKind::FirstClip);
    }

    let dual = normalize_dual_branches(
        "clip_a",
        &FollowActionBranch {
            action: FollowActionKind::NextClip,
            weight: 3.0,
        },
        &FollowActionBranch {
            action: FollowActionKind::PreviousClip,
            weight: 1.0,
        },
    );
    assert!(dual.is_ok());
    if let Ok(pair) = dual {
        assert_eq!(pair.active_branch_count, 2);
        assert!((pair.primary_probability - 0.75).abs() < 1e-12);
        assert!((pair.secondary_probability - 0.25).abs() < 1e-12);
        assert!((pair.primary_probability + pair.secondary_probability - 1.0).abs() < 1e-12);
    }
}

#[test]
fn rejects_negative_or_non_finite_weights_with_zh_message() {
    let neg = normalize_dual_branches(
        "clip_neg",
        &FollowActionBranch {
            action: FollowActionKind::NextClip,
            weight: -0.5,
        },
        &FollowActionBranch {
            action: FollowActionKind::Stop,
            weight: 1.0,
        },
    );
    assert_eq!(
        neg,
        Err(FollowActionSpecError::InvalidBranchWeight {
            clip_id: "clip_neg".to_owned(),
            branch_name: "主分支",
        })
    );
    if let Err(err) = neg {
        assert!(err.to_string().contains("非负有限数"));
    }

    let nan = normalize_dual_branches(
        "clip_nan",
        &FollowActionBranch {
            action: FollowActionKind::Stop,
            weight: 1.0,
        },
        &FollowActionBranch {
            action: FollowActionKind::NextClip,
            weight: f64::NAN,
        },
    );
    assert!(matches!(
        nan,
        Err(FollowActionSpecError::InvalidBranchWeight {
            branch_name: "副分支",
            ..
        })
    ));
}

#[test]
fn detects_zero_duration_self_loop() {
    let mut rules = BTreeMap::new();
    rules.insert(
        "intro".to_owned(),
        make_rule(
            "intro",
            0,
            0,
            0,
            FollowActionBranch {
                action: FollowActionKind::PlayAgain,
                weight: 1.0,
            },
            FollowActionBranch {
                action: FollowActionKind::NoAction,
                weight: 0.0,
            },
        ),
    );
    let spec = FollowActionChainSpec {
        rules,
        default_ticks_per_beat: 480,
        default_beats_per_bar: 4,
        max_global_chain_depth: 16,
    };
    let result = validate_follow_action_chain(&spec);
    assert_eq!(
        result,
        Err(FollowActionSpecError::ZeroDurationSelfLoop {
            clip_id: "intro".to_owned(),
        })
    );
    if let Err(err) = result {
        assert!(err.to_string().contains("零时值自跳转"));
    }
}

#[test]
fn detects_multi_node_zero_duration_cycle() {
    let mut rules = BTreeMap::new();
    rules.insert(
        "clip_a".to_owned(),
        make_rule(
            "clip_a",
            0,
            0,
            0,
            FollowActionBranch {
                action: FollowActionKind::JumpToClip {
                    target_id: "clip_b".to_owned(),
                },
                weight: 1.0,
            },
            FollowActionBranch {
                action: FollowActionKind::NoAction,
                weight: 0.0,
            },
        ),
    );
    rules.insert(
        "clip_b".to_owned(),
        make_rule(
            "clip_b",
            0,
            1,
            0,
            FollowActionBranch {
                action: FollowActionKind::JumpToClip {
                    target_id: "clip_c".to_owned(),
                },
                weight: 1.0,
            },
            FollowActionBranch {
                action: FollowActionKind::NoAction,
                weight: 0.0,
            },
        ),
    );
    rules.insert(
        "clip_c".to_owned(),
        make_rule(
            "clip_c",
            0,
            2,
            0,
            FollowActionBranch {
                action: FollowActionKind::JumpToClip {
                    target_id: "clip_a".to_owned(),
                },
                weight: 1.0,
            },
            FollowActionBranch {
                action: FollowActionKind::NoAction,
                weight: 0.0,
            },
        ),
    );

    let spec = FollowActionChainSpec {
        rules,
        default_ticks_per_beat: 480,
        default_beats_per_bar: 4,
        max_global_chain_depth: 16,
    };
    let result = validate_follow_action_chain(&spec);
    assert!(matches!(
        result,
        Err(FollowActionSpecError::ZeroDurationCycle { .. })
    ));
    if let Err(err) = result {
        assert!(err.to_string().contains("零时值跟进动作死循环"));
    }
}

#[test]
fn allows_timed_loop_and_zero_duration_stop() {
    let mut rules = BTreeMap::new();
    let mut verse = make_rule(
        "verse",
        0,
        0,
        2,
        FollowActionBranch {
            action: FollowActionKind::NextClip,
            weight: 4.0,
        },
        FollowActionBranch {
            action: FollowActionKind::PlayAgain,
            weight: 1.0,
        },
    );
    verse.link_policy = FollowActionLinkPolicy::LoopCountThenFollow { loop_count: 2 };
    let verse_ticks = resolve_effective_trigger_ticks(&verse);
    assert_eq!(verse_ticks, Ok(3840));
    rules.insert("verse".to_owned(), verse);

    rules.insert(
        "outro".to_owned(),
        make_rule(
            "outro",
            0,
            1,
            0,
            FollowActionBranch {
                action: FollowActionKind::Stop,
                weight: 1.0,
            },
            FollowActionBranch {
                action: FollowActionKind::NoAction,
                weight: 0.0,
            },
        ),
    );

    let spec = FollowActionChainSpec {
        rules,
        default_ticks_per_beat: 480,
        default_beats_per_bar: 4,
        max_global_chain_depth: 16,
    };
    let report = validate_follow_action_chain(&spec);
    assert!(report.is_ok());
    if let Ok(audit) = report {
        assert_eq!(audit.total_clips, 2);
        assert_eq!(audit.enabled_clips, 2);
        assert!(audit.zero_duration_edges.is_empty());
        assert_eq!(audit.warnings.len(), 1);
        assert_eq!(audit.max_observed_depth, 1);
        assert_ne!(audit.deterministic_fingerprint, 0);
    }
}

#[test]
fn enforces_wrap_around_and_unknown_target_checks() {
    let mut rules = BTreeMap::new();
    rules.insert(
        "solo".to_owned(),
        make_rule(
            "solo",
            0,
            0,
            1,
            FollowActionBranch {
                action: FollowActionKind::NextClip,
                weight: 1.0,
            },
            FollowActionBranch {
                action: FollowActionKind::NoAction,
                weight: 0.0,
            },
        ),
    );
    let spec_no_wrap = FollowActionChainSpec {
        rules,
        default_ticks_per_beat: 480,
        default_beats_per_bar: 4,
        max_global_chain_depth: 16,
    };
    assert_eq!(
        validate_follow_action_chain(&spec_no_wrap),
        Err(FollowActionSpecError::UnreachableSlotAction {
            source_clip: "solo".to_owned(),
            action_name: "切换至下一片段",
        })
    );

    let mut missing_rules = BTreeMap::new();
    missing_rules.insert(
        "alpha".to_owned(),
        make_rule(
            "alpha",
            0,
            0,
            1,
            FollowActionBranch {
                action: FollowActionKind::JumpToClip {
                    target_id: "missing_clip".to_owned(),
                },
                weight: 1.0,
            },
            FollowActionBranch {
                action: FollowActionKind::NoAction,
                weight: 0.0,
            },
        ),
    );
    let spec_missing = FollowActionChainSpec {
        rules: missing_rules,
        default_ticks_per_beat: 480,
        default_beats_per_bar: 4,
        max_global_chain_depth: 16,
    };
    assert_eq!(
        validate_follow_action_chain(&spec_missing),
        Err(FollowActionSpecError::UnknownTargetClip {
            source_clip: "alpha".to_owned(),
            target_clip: "missing_clip".to_owned(),
        })
    );
}

#[test]
fn registry_orders_track_clips_and_produces_stable_fingerprint() {
    let mut reg = FollowActionChainRegistry::new();
    let r2 = make_rule(
        "chorus",
        1,
        2,
        4,
        FollowActionBranch {
            action: FollowActionKind::FirstClip,
            weight: 2.0,
        },
        FollowActionBranch {
            action: FollowActionKind::Stop,
            weight: 1.0,
        },
    );
    let r1 = make_rule(
        "intro",
        1,
        0,
        1,
        FollowActionBranch {
            action: FollowActionKind::NextClip,
            weight: 1.0,
        },
        FollowActionBranch {
            action: FollowActionKind::NoAction,
            weight: 0.0,
        },
    );
    assert!(reg.insert_rule(r2).is_ok());
    assert!(reg.insert_rule(r1).is_ok());
    assert_eq!(
        reg.clips_on_track(1),
        vec!["intro".to_owned(), "chorus".to_owned()]
    );

    let first_audit = reg.audit(480, 4, 8);
    let second_audit = reg.audit(480, 4, 8);
    assert!(first_audit.is_ok());
    assert!(second_audit.is_ok());
    if let (Ok(a), Ok(b)) = (first_audit, second_audit) {
        assert_eq!(a.deterministic_fingerprint, b.deterministic_fingerprint);
        assert_eq!(a.max_observed_depth, 1);
    }

    assert!(reg.remove_rule("chorus").is_some());
    assert!(reg.get_rule("chorus").is_none());
}

#[test]
fn enforces_depth_limit_and_invalid_clip_ids() {
    let mut rules = BTreeMap::new();
    rules.insert(
        "s1".to_owned(),
        make_rule(
            "s1",
            0,
            0,
            1,
            FollowActionBranch {
                action: FollowActionKind::JumpToClip {
                    target_id: "s2".to_owned(),
                },
                weight: 1.0,
            },
            FollowActionBranch {
                action: FollowActionKind::NoAction,
                weight: 0.0,
            },
        ),
    );
    rules.insert(
        "s2".to_owned(),
        make_rule(
            "s2",
            0,
            1,
            1,
            FollowActionBranch {
                action: FollowActionKind::JumpToClip {
                    target_id: "s3".to_owned(),
                },
                weight: 1.0,
            },
            FollowActionBranch {
                action: FollowActionKind::NoAction,
                weight: 0.0,
            },
        ),
    );
    rules.insert(
        "s3".to_owned(),
        make_rule(
            "s3",
            0,
            2,
            1,
            FollowActionBranch {
                action: FollowActionKind::Stop,
                weight: 1.0,
            },
            FollowActionBranch {
                action: FollowActionKind::NoAction,
                weight: 0.0,
            },
        ),
    );
    let spec = FollowActionChainSpec {
        rules,
        default_ticks_per_beat: 480,
        default_beats_per_bar: 4,
        max_global_chain_depth: 1,
    };
    assert_eq!(
        validate_follow_action_chain(&spec),
        Err(FollowActionSpecError::ChainDepthExceeded {
            start_clip: "s1".to_owned(),
            depth: 2,
            limit: 1,
        })
    );

    let mut reg = FollowActionChainRegistry::new();
    let bad_rule = make_rule(
        "bad id!",
        0,
        0,
        1,
        FollowActionBranch {
            action: FollowActionKind::Stop,
            weight: 1.0,
        },
        FollowActionBranch {
            action: FollowActionKind::NoAction,
            weight: 0.0,
        },
    );
    assert!(matches!(
        reg.insert_rule(bad_rule),
        Err(FollowActionSpecError::InvalidClipIdChar { .. })
    ));
}
