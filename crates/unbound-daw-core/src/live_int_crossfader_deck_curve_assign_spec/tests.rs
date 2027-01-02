use super::{
    BypassMode, CrossfadeCurveKind, CrossfaderChannelRule, CrossfaderSpecConfig,
    CrossfaderSpecError, DeckAssignment, evaluate_crossfader_spec, evaluate_curve_gains,
    reassign_channel, summarize_assignments, validate_config, validate_position,
    verify_equal_power_sweep,
};

fn sample_rules() -> Vec<CrossfaderChannelRule> {
    vec![
        CrossfaderChannelRule::new("ch_main_a", DeckAssignment::DeckA),
        CrossfaderChannelRule::new("ch_main_b", DeckAssignment::DeckB),
        CrossfaderChannelRule::new("ch_click", DeckAssignment::Bypass),
    ]
}

#[test]
fn equal_power_curve_preserves_unit_power() {
    let result = verify_equal_power_sweep(CrossfadeCurveKind::EqualPower, 0.05, 101, 1e-6);
    assert_eq!(result.map(|(ok, _)| ok), Ok(true));
}

#[test]
fn sqrt_power_curve_preserves_unit_power() {
    let result = verify_equal_power_sweep(CrossfadeCurveKind::SqrtPower, 0.05, 101, 1e-6);
    assert_eq!(result.map(|(ok, _)| ok), Ok(true));
}

#[test]
fn linear_curve_dips_at_center() {
    let gains = evaluate_curve_gains(0.5, CrossfadeCurveKind::Linear, 0.05);
    let Ok(g) = gains else {
        assert!(false);
        return;
    };
    assert!((g.deck_a - 0.5).abs() < 1e-12);
    assert!((g.deck_b - 0.5).abs() < 1e-12);
    assert!((g.combined_power - 0.5).abs() < 1e-12);
}

#[test]
fn smooth_s_curve_endpoints_and_midpoint() {
    let Ok(start) = evaluate_curve_gains(0.0, CrossfadeCurveKind::SmoothS, 0.05) else {
        assert!(false);
        return;
    };
    let Ok(mid) = evaluate_curve_gains(0.5, CrossfadeCurveKind::SmoothS, 0.05) else {
        assert!(false);
        return;
    };
    let Ok(end) = evaluate_curve_gains(1.0, CrossfadeCurveKind::SmoothS, 0.05) else {
        assert!(false);
        return;
    };
    assert!((start.deck_a - 1.0).abs() < 1e-12);
    assert!(start.deck_b.abs() < 1e-12);
    assert!((mid.deck_a - 0.5).abs() < 1e-12);
    assert!((mid.deck_b - 0.5).abs() < 1e-12);
    assert!(end.deck_a.abs() < 1e-12);
    assert!((end.deck_b - 1.0).abs() < 1e-12);
}

#[test]
fn sharp_cut_ramps_only_near_edges() {
    let Ok(left_edge) = evaluate_curve_gains(0.025, CrossfadeCurveKind::SharpCut, 0.05) else {
        assert!(false);
        return;
    };
    let Ok(center) = evaluate_curve_gains(0.5, CrossfadeCurveKind::SharpCut, 0.05) else {
        assert!(false);
        return;
    };
    let Ok(right_edge) = evaluate_curve_gains(0.975, CrossfadeCurveKind::SharpCut, 0.05) else {
        assert!(false);
        return;
    };
    assert!((left_edge.deck_a - 1.0).abs() < 1e-12);
    assert!((left_edge.deck_b - 0.5).abs() < 1e-12);
    assert!((center.deck_a - 1.0).abs() < 1e-12);
    assert!((center.deck_b - 1.0).abs() < 1e-12);
    assert!((right_edge.deck_a - 0.5).abs() < 1e-12);
    assert!((right_edge.deck_b - 1.0).abs() < 1e-12);
}

#[test]
fn invalid_positions_and_config_are_rejected() {
    assert_eq!(
        validate_position(-0.1),
        Err(CrossfaderSpecError::InvalidPosition)
    );
    assert_eq!(
        validate_position(1.1),
        Err(CrossfaderSpecError::InvalidPosition)
    );
    assert_eq!(
        validate_position(f64::NAN),
        Err(CrossfaderSpecError::InvalidPosition)
    );
    assert_eq!(
        validate_position(f64::INFINITY),
        Err(CrossfaderSpecError::InvalidPosition)
    );

    let mut cfg = CrossfaderSpecConfig::default_live();
    cfg.max_channels = 0;
    assert_eq!(
        validate_config(&cfg),
        Err(CrossfaderSpecError::ZeroMaxChannels)
    );

    let mut cfg2 = CrossfaderSpecConfig::default_live();
    cfg2.cut_threshold = 0.5;
    assert_eq!(
        validate_config(&cfg2),
        Err(CrossfaderSpecError::InvalidCutThreshold)
    );

    let mut cfg3 = CrossfaderSpecConfig::default_live();
    cfg3.power_tolerance = 0.0;
    assert_eq!(
        validate_config(&cfg3),
        Err(CrossfaderSpecError::InvalidPowerTolerance)
    );
}

#[test]
fn summarize_validates_duplicates_bypass_and_missing_decks() {
    let cfg = CrossfaderSpecConfig::default_live();
    let rules = sample_rules();
    let Ok(summary) = summarize_assignments(&rules, &cfg) else {
        assert!(false);
        return;
    };
    assert_eq!(summary.deck_a_count, 1);
    assert_eq!(summary.deck_b_count, 1);
    assert_eq!(summary.bypass_count, 1);
    assert!(summary.bypass_channels.contains("ch_click"));

    let mut no_bypass_cfg = cfg.clone();
    no_bypass_cfg.allow_bypass = false;
    assert_eq!(
        summarize_assignments(&rules, &no_bypass_cfg),
        Err(CrossfaderSpecError::BypassChannelForbidden {
            channel_id: String::from("ch_click"),
        })
    );

    let dup_rules = vec![
        CrossfaderChannelRule::new("ch_dup", DeckAssignment::DeckA),
        CrossfaderChannelRule::new("ch_dup", DeckAssignment::DeckB),
    ];
    assert_eq!(
        summarize_assignments(&dup_rules, &cfg),
        Err(CrossfaderSpecError::DuplicateChannelId {
            channel_id: String::from("ch_dup"),
        })
    );

    let missing_b = vec![CrossfaderChannelRule::new("only_a", DeckAssignment::DeckA)];
    assert_eq!(
        summarize_assignments(&missing_b, &cfg),
        Err(CrossfaderSpecError::MissingDeckChannel {
            deck: DeckAssignment::DeckB,
        })
    );
}

#[test]
fn evaluate_spec_applies_trim_and_bypass_modes() {
    let cfg = CrossfaderSpecConfig::default_live();
    let mut muted_bypass = CrossfaderChannelRule::new("ch_muted", DeckAssignment::Bypass);
    muted_bypass.bypass_mode = BypassMode::MuteWhenBypassed;

    let mut deck_a = CrossfaderChannelRule::new("ch_a", DeckAssignment::DeckA);
    deck_a.trim_gain = 1.5;

    let rules = vec![
        deck_a,
        CrossfaderChannelRule::new("ch_b", DeckAssignment::DeckB),
        CrossfaderChannelRule::new("ch_pass", DeckAssignment::Bypass),
        muted_bypass,
    ];

    let Ok(report) = evaluate_crossfader_spec(&rules, &cfg, 0.0) else {
        assert!(false);
        return;
    };
    assert!(report.equal_power_verified);
    assert_eq!(
        report.channel_gains.get("ch_a").map(|c| c.effective_gain),
        Some(1.5)
    );
    assert_eq!(
        report.channel_gains.get("ch_b").map(|c| c.effective_gain),
        Some(0.0)
    );
    assert_eq!(
        report
            .channel_gains
            .get("ch_pass")
            .map(|c| (c.effective_gain, c.is_bypassed)),
        Some((1.0, true))
    );
    assert_eq!(
        report
            .channel_gains
            .get("ch_muted")
            .map(|c| (c.effective_gain, c.is_bypassed)),
        Some((0.0, true))
    );
}

#[test]
fn reassign_respects_lock_and_not_found() {
    let mut rules = sample_rules();
    rules[0].locked = true;

    assert_eq!(
        reassign_channel(&mut rules, "ch_main_a", DeckAssignment::DeckB),
        Err(CrossfaderSpecError::ChannelLocked {
            channel_id: String::from("ch_main_a"),
        })
    );
    assert_eq!(
        reassign_channel(&mut rules, "ch_main_b", DeckAssignment::Bypass),
        Ok(DeckAssignment::DeckB)
    );
    assert_eq!(rules[1].assignment, DeckAssignment::Bypass);
    assert_eq!(
        reassign_channel(&mut rules, "ch_missing", DeckAssignment::DeckA),
        Err(CrossfaderSpecError::ChannelNotFound {
            channel_id: String::from("ch_missing"),
        })
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    let msg = CrossfaderSpecError::MissingDeckChannel {
        deck: DeckAssignment::DeckA,
    }
    .to_string();
    assert!(msg.contains("缺少分配至"));
    assert!(msg.contains("A槽"));
}
