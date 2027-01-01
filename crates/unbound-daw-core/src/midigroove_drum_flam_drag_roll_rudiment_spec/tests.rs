use super::{
    BuzzRollConfig, GraceNoteConfig, HandBiasConfig, OpenRollConfig, RollSubdivisionParity,
    RudimentEngineConfig, RudimentHitAnchor, RudimentKind, RudimentSpecError, StickHand,
    StickingPattern, StickingStep, StrokeRole, TimingGrid, VelocityEnvelope, VelocityEnvelopeKind,
    compute_audit_summary, render_rudiment_sequence,
};

fn default_grid() -> TimingGrid {
    TimingGrid {
        bpm: 120.0,
        ppq: 480,
    }
}

fn anchor(
    tick: u64,
    duration_ticks: u64,
    base_velocity: u8,
    kind: RudimentKind,
    lead_hand: StickHand,
) -> RudimentHitAnchor {
    RudimentHitAnchor {
        tick,
        duration_ticks,
        base_velocity,
        kind,
        lead_hand,
        note_number: 38,
    }
}

#[test]
fn test_sticking_pattern_parsing_and_alternation_validation() {
    let parsed = StickingPattern::from_symbols("R l - R l _");
    assert!(parsed.is_ok());
    let Ok(pattern) = parsed else {
        return;
    };
    assert_eq!(pattern.steps.len(), 4);
    assert_eq!(
        pattern.step_at(5),
        Some(StickingStep {
            hand: StickHand::Left,
            accented: false
        })
    );
    assert_eq!(StickHand::Left.label(), "L");
    assert_eq!(StickHand::Right.label(), "R");
    assert_eq!(StickHand::Left.opposite(), StickHand::Right);

    let report = pattern.validate_alternating(1);
    assert!(report.is_strictly_alternating);
    assert!(report.within_limit);
    assert_eq!(report.left_count, 2);
    assert_eq!(report.right_count, 2);
    assert_eq!(report.max_consecutive_same_hand, 1);
    assert!(report.violation_indices.is_empty());

    let paradiddle = RudimentKind::SingleParadiddle.canonical_sticking(StickHand::Right);
    let para_report = paradiddle.validate_alternating(2);
    assert!(!para_report.is_strictly_alternating);
    assert!(para_report.within_limit);
    assert_eq!(para_report.max_consecutive_same_hand, 2);

    let strict_err = paradiddle.require_alternating(1);
    assert!(matches!(
        strict_err,
        Err(RudimentSpecError::StickingAlternationViolation {
            max_allowed_consecutive: 1,
            actual_consecutive: 2,
            ..
        })
    ));

    assert!(matches!(
        StickingPattern::from_symbols("R X L"),
        Err(RudimentSpecError::InvalidStickingSymbol('X'))
    ));
    assert!(matches!(
        StickingPattern::new(Vec::new()),
        Err(RudimentSpecError::EmptyStickingPattern)
    ));
}

#[test]
fn test_canonical_rudiment_properties_and_hand_bias() {
    assert_eq!(RudimentKind::Flam.grace_count(), 1);
    assert_eq!(RudimentKind::Drag.grace_count(), 2);
    assert_eq!(RudimentKind::Ruff.grace_count(), 3);
    assert_eq!(RudimentKind::SingleStroke.grace_count(), 0);
    assert!(RudimentKind::OpenRoll.is_roll());
    assert!(RudimentKind::BuzzRoll.is_roll());
    assert!(!RudimentKind::Flam.is_roll());
    assert!(RudimentKind::DoubleParadiddle.is_paradiddle());
    assert!(RudimentKind::TripleParadiddle.is_paradiddle());
    assert!(RudimentKind::ParadiddleDiddle.is_paradiddle());

    assert_eq!(
        RudimentKind::DoubleParadiddle
            .canonical_sticking(StickHand::Left)
            .steps
            .len(),
        12
    );
    assert_eq!(
        RudimentKind::TripleParadiddle
            .canonical_sticking(StickHand::Right)
            .steps
            .len(),
        16
    );
    assert_eq!(
        RudimentKind::ParadiddleDiddle
            .canonical_sticking(StickHand::Right)
            .steps
            .len(),
        6
    );

    let bias = HandBiasConfig::default_balanced();
    assert!(bias.validate().is_ok());
    assert!(bias.pan_for(StickHand::Left) < 0.0);
    assert!(bias.pan_for(StickHand::Right) > 0.0);
    assert!(bias.timbre_for(StickHand::Left) < bias.timbre_for(StickHand::Right));
    assert!(bias.velocity_scale_for(StickHand::Left) < bias.velocity_scale_for(StickHand::Right));
}

#[test]
fn test_flam_drag_ruff_grace_lead_and_handing() {
    let config = RudimentEngineConfig::default_for_grid(default_grid());
    let anchors = vec![
        anchor(480, 240, 100, RudimentKind::Flam, StickHand::Right),
        anchor(960, 240, 100, RudimentKind::Drag, StickHand::Left),
        anchor(1440, 240, 100, RudimentKind::Ruff, StickHand::Right),
    ];

    let rendered = render_rudiment_sequence(&anchors, &config);
    assert!(rendered.is_ok());
    let Ok(res) = rendered else {
        return;
    };

    assert_eq!(res.audit.primary_notes, 3);
    assert_eq!(res.audit.grace_notes, 6);
    assert_eq!(res.audit.total_notes, 9);
    assert_eq!(res.audit.conflict_trim_count, 0);

    assert_eq!(res.notes[0].role, StrokeRole::Grace);
    assert_eq!(res.notes[0].hand, StickHand::Left);
    assert_eq!(res.notes[1].role, StrokeRole::Primary);
    assert_eq!(res.notes[1].hand, StickHand::Right);
    assert!(res.notes[0].tick < res.notes[1].tick);
    assert!(res.notes[0].velocity < res.notes[1].velocity);

    assert_eq!(res.notes[2].hand, StickHand::Right);
    assert_eq!(res.notes[3].hand, StickHand::Right);
    assert_eq!(res.notes[4].hand, StickHand::Left);
    assert_eq!(res.notes[4].role, StrokeRole::Primary);

    assert_eq!(res.notes[5].hand, StickHand::Left);
    assert_eq!(res.notes[6].hand, StickHand::Right);
    assert_eq!(res.notes[7].hand, StickHand::Left);
    assert_eq!(res.notes[8].hand, StickHand::Right);
    assert_eq!(res.notes[8].role, StrokeRole::Primary);
}

#[test]
fn test_grace_physical_gap_clamping_and_collision_protection() {
    let mut config = RudimentEngineConfig::default_for_grid(default_grid());
    config.grace.lead_offset_ms = 120.0;
    config.grace.max_physical_gap_ms = 50.0;
    config.grace.min_physical_gap_ms = 12.0;
    config.grace.min_inter_hit_gap_ms = 15.0;

    let anchors = vec![
        anchor(480, 120, 100, RudimentKind::SingleStroke, StickHand::Left),
        anchor(510, 120, 100, RudimentKind::Ruff, StickHand::Right),
    ];

    let rendered = render_rudiment_sequence(&anchors, &config);
    assert!(rendered.is_ok());
    let Ok(res) = rendered else {
        return;
    };

    assert!(res.audit.conflict_trim_count > 0);
    for pair in res.notes.windows(2) {
        assert!(pair[0].tick <= pair[1].tick);
    }
    let primary_count = res
        .notes
        .iter()
        .filter(|n| n.role == StrokeRole::Primary)
        .count();
    assert_eq!(primary_count, 2);
}

#[test]
fn test_open_roll_even_odd_subdivision_and_bpm_scaling() {
    let slow_grid = TimingGrid::new(90.0, 480);
    assert!(slow_grid.is_ok());
    let Ok(slow_grid) = slow_grid else {
        return;
    };
    let mut even_cfg = RudimentEngineConfig::default_for_grid(slow_grid);
    let cresc = VelocityEnvelope::crescendo(0.45, 1.0, 1.2);
    assert!(cresc.is_ok());
    let Ok(cresc) = cresc else {
        return;
    };
    even_cfg.open_roll = OpenRollConfig {
        envelope: cresc,
        ..OpenRollConfig::default_even()
    };

    let even_res = render_rudiment_sequence(
        &[anchor(
            0,
            480,
            100,
            RudimentKind::OpenRoll,
            StickHand::Right,
        )],
        &even_cfg,
    );
    assert!(even_res.is_ok());
    let Ok(even_res) = even_res else {
        return;
    };
    assert_eq!(even_res.audit.roll_notes, 8);
    assert_eq!(even_res.audit.roll_notes % 2, 0);
    assert!(even_res.notes[0].velocity < even_res.notes[7].velocity);
    assert_eq!(even_res.notes[0].hand, StickHand::Right);
    assert_eq!(even_res.notes[1].hand, StickHand::Right);
    assert_eq!(even_res.notes[2].hand, StickHand::Left);
    assert_eq!(even_res.notes[3].hand, StickHand::Left);

    let mut odd_cfg = RudimentEngineConfig::default_for_grid(slow_grid);
    let decresc = VelocityEnvelope::decrescendo(0.4, 1.0, 1.0);
    assert!(decresc.is_ok());
    let Ok(decresc) = decresc else {
        return;
    };
    odd_cfg.open_roll = OpenRollConfig {
        parity: RollSubdivisionParity::Odd,
        subdivisions_per_beat: 5,
        double_stroke_diddle: false,
        tie_release_accent: false,
        envelope: decresc,
        ..OpenRollConfig::default_odd()
    };

    let odd_res = render_rudiment_sequence(
        &[anchor(0, 480, 100, RudimentKind::OpenRoll, StickHand::Left)],
        &odd_cfg,
    );
    assert!(odd_res.is_ok());
    let Ok(odd_res) = odd_res else {
        return;
    };
    assert_eq!(odd_res.audit.roll_notes, 5);
    assert_eq!(odd_res.audit.roll_notes % 2, 1);
    assert!(odd_res.notes[0].velocity > odd_res.notes[4].velocity);

    let fast_grid = TimingGrid::new(320.0, 480);
    assert!(fast_grid.is_ok());
    let Ok(fast_grid) = fast_grid else {
        return;
    };
    assert!(fast_grid.ticks_to_ms(480) < slow_grid.ticks_to_ms(480));
    let mut fast_cfg = RudimentEngineConfig::default_for_grid(fast_grid);
    fast_cfg.open_roll.subdivisions_per_beat = 16;
    fast_cfg.open_roll.min_stroke_gap_ms = 25.0;
    let fast_res = render_rudiment_sequence(
        &[anchor(
            0,
            480,
            100,
            RudimentKind::OpenRoll,
            StickHand::Right,
        )],
        &fast_cfg,
    );
    assert!(fast_res.is_ok());
    let Ok(fast_res) = fast_res else {
        return;
    };
    assert!(fast_res.audit.roll_notes < 16);
    assert!(fast_res.audit.conflict_trim_count > 0);
}

#[test]
fn test_buzz_roll_geometric_decay_and_swell_envelope() {
    let mut config = RudimentEngineConfig::default_for_grid(default_grid());
    let swell = VelocityEnvelope::swell(0.5, 1.0, 1.0);
    assert!(swell.is_ok());
    let Ok(swell) = swell else {
        return;
    };
    config.buzz_roll = BuzzRollConfig {
        presses_per_beat: 2,
        bounces_per_press: 5,
        initial_bounce_gap_ms: 28.0,
        bounce_time_decay_ratio: 0.75,
        bounce_velocity_decay_ratio: 0.70,
        min_bounce_velocity: 10,
        min_bounce_gap_ms: 6.0,
        envelope: swell,
    };

    let res = render_rudiment_sequence(
        &[anchor(
            0,
            960,
            110,
            RudimentKind::BuzzRoll,
            StickHand::Right,
        )],
        &config,
    );
    assert!(res.is_ok());
    let Ok(res) = res else {
        return;
    };
    assert!(res.audit.roll_notes >= 8);
    assert_eq!(res.audit.primary_notes, 0);
    assert_eq!(
        res.audit.role_counts.get(&StrokeRole::BuzzBounce).copied(),
        Some(res.audit.roll_notes)
    );

    let first_press: Vec<_> = res
        .notes
        .iter()
        .take_while(|n| n.hand == StickHand::Right)
        .collect();
    assert!(first_press.len() >= 3);
    for pair in first_press.windows(2) {
        assert!(pair[1].velocity <= pair[0].velocity);
        assert!(pair[1].tick > pair[0].tick);
    }
    if first_press.len() >= 3 {
        let gap1 = first_press[1].tick - first_press[0].tick;
        let gap2 = first_press[2].tick - first_press[1].tick;
        assert!(gap2 <= gap1);
    }
}

#[test]
fn test_paradiddle_expansion_and_deterministic_fingerprint() {
    let mut config = RudimentEngineConfig::default_for_grid(default_grid());
    config.hand_bias.left_micro_delay_ticks = 4;
    config.hand_bias.right_micro_delay_ticks = -2;

    let seq = vec![anchor(
        480,
        960,
        100,
        RudimentKind::SingleParadiddle,
        StickHand::Right,
    )];

    let r1 = render_rudiment_sequence(&seq, &config);
    let r2 = render_rudiment_sequence(&seq, &config);
    assert!(r1.is_ok());
    assert!(r2.is_ok());
    let (Ok(r1), Ok(r2)) = (r1, r2) else {
        return;
    };

    assert_eq!(r1.notes.len(), 8);
    assert_eq!(r1.audit.fingerprint_fnv1a64, r2.audit.fingerprint_fnv1a64);
    assert_eq!(r1.audit.hand_counts.get(&StickHand::Left), Some(&4));
    assert_eq!(r1.audit.hand_counts.get(&StickHand::Right), Some(&4));
    assert!(r1.audit.active_note_numbers.contains(&38));
    assert!(r1.audit.min_interval_ticks.is_some());
    assert!(r1.audit.max_interval_ticks.is_some());

    let recomputed = compute_audit_summary(&r1.notes, r1.audit.conflict_trim_count);
    assert_eq!(recomputed, r1.audit);
}

#[test]
fn test_validation_errors_and_chinese_diagnostics() {
    let err_bpm = TimingGrid::new(5.0, 480);
    assert!(matches!(err_bpm, Err(RudimentSpecError::InvalidTempoBpm)));
    if let Err(err) = err_bpm {
        assert!(err.to_string().contains("速度参数无效"));
    }

    let err_ppq = TimingGrid::new(120.0, 12);
    assert!(matches!(err_ppq, Err(RudimentSpecError::InvalidPpq)));
    if let Err(err) = err_ppq {
        assert!(err.to_string().contains("时基分辨率无效"));
    }

    let mut cfg = RudimentEngineConfig::default_for_grid(default_grid());
    let empty_err = render_rudiment_sequence(&[], &cfg);
    assert!(matches!(empty_err, Err(RudimentSpecError::EmptySequence)));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("输入序列为空"));
    }

    let non_mono = render_rudiment_sequence(
        &[
            anchor(960, 240, 90, RudimentKind::Flam, StickHand::Right),
            anchor(480, 240, 90, RudimentKind::Flam, StickHand::Left),
        ],
        &cfg,
    );
    assert!(matches!(
        non_mono,
        Err(RudimentSpecError::NonMonotonicAnchorTicks { .. })
    ));
    if let Err(err) = non_mono {
        assert!(err.to_string().contains("锚点时间顺序无效"));
    }

    let zero_dur = render_rudiment_sequence(
        &[anchor(
            0,
            0,
            90,
            RudimentKind::SingleStroke,
            StickHand::Right,
        )],
        &cfg,
    );
    assert!(matches!(
        zero_dur,
        Err(RudimentSpecError::InvalidDurationTicks)
    ));

    let zero_vel = render_rudiment_sequence(
        &[anchor(
            0,
            240,
            0,
            RudimentKind::SingleStroke,
            StickHand::Right,
        )],
        &cfg,
    );
    assert!(matches!(
        zero_vel,
        Err(RudimentSpecError::InvalidVelocityRange)
    ));

    cfg.grace = GraceNoteConfig {
        min_physical_gap_ms: 40.0,
        max_physical_gap_ms: 10.0,
        ..GraceNoteConfig::default_spec()
    };
    assert!(matches!(
        cfg.validate(),
        Err(RudimentSpecError::InvalidPhysicalGapRange)
    ));

    let bad_env = VelocityEnvelope {
        kind: VelocityEnvelopeKind::Linear {
            start_scale: 0.0,
            end_scale: 1.0,
        },
        min_scale: 0.5,
        max_scale: 1.0,
        curve_exponent: 1.0,
    };
    assert!(matches!(
        bad_env.validate(),
        Err(RudimentSpecError::InvalidEnvelopeCurve)
    ));

    let mut bad_roll = OpenRollConfig::default_even();
    bad_roll.subdivisions_per_beat = 5;
    assert!(matches!(
        bad_roll.validate(),
        Err(RudimentSpecError::InvalidRollConfig)
    ));

    let mut bad_buzz = BuzzRollConfig::default_spec();
    bad_buzz.bounces_per_press = 1;
    assert!(matches!(
        bad_buzz.validate(),
        Err(RudimentSpecError::InvalidBounceConfig)
    ));
}
