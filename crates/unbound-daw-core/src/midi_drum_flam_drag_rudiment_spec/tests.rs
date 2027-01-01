use super::*;

#[test]
fn flam_ms_and_tick_lead_offset_and_opposite_hand_mapping() -> Result<(), RudimentSpecError> {
    let timing = TimingContext::new(120.0, 480)?;
    let mapping = HandTimbreMapping::gm_snare_default();
    let anchor = AnchorNote {
        tick: 480,
        velocity: 100,
        duration_ticks: 120,
    };

    let ms_flam = RudimentPattern::Flam(FlamSpec {
        lead_offset: LeadOffsetSpec::Milliseconds(25.0),
        grace_velocity_ratio: 0.55,
        grace_duration_ticks: 30,
        primary_hand: Hand::Right,
    });
    let report = expand_rudiment(
        &timing,
        &anchor,
        &ms_flam,
        &mapping,
        NegativeTimePolicy::ClampToZero,
    )?;

    assert_eq!(report.strokes.len(), 2);
    assert_eq!(report.clamped_negative_count, 0);
    assert_eq!(report.dropped_negative_count, 0);
    assert_eq!(report.strokes[0].tick, 456);
    assert_eq!(report.strokes[0].signed_unclamped_tick, 456);
    assert_eq!(report.strokes[0].hand, Hand::Left);
    assert_eq!(report.strokes[0].role, StrokeRole::FlamGrace);
    assert_eq!(report.strokes[0].articulation, DrumArticulation::EdgeHit);
    assert_eq!(report.strokes[0].pitch, mapping.left_hand_pitch);
    assert!((report.strokes[0].pan - (-0.18)).abs() < 1e-9);
    assert_eq!(report.strokes[0].velocity, 52);

    assert_eq!(report.strokes[1].tick, 480);
    assert_eq!(report.strokes[1].hand, Hand::Right);
    assert_eq!(report.strokes[1].role, StrokeRole::Primary);
    assert_eq!(report.strokes[1].articulation, DrumArticulation::CenterHit);
    assert_eq!(report.strokes[1].pitch, mapping.right_hand_pitch);
    assert!((report.strokes[1].pan - 0.18).abs() < 1e-9);
    assert_eq!(report.strokes[1].velocity, 100);

    let tick_flam = RudimentPattern::Flam(FlamSpec {
        lead_offset: LeadOffsetSpec::Ticks(36),
        grace_velocity_ratio: 0.60,
        grace_duration_ticks: 24,
        primary_hand: Hand::Left,
    });
    let tick_report = expand_rudiment(
        &timing,
        &anchor,
        &tick_flam,
        &mapping,
        NegativeTimePolicy::ClampToZero,
    )?;
    assert_eq!(tick_report.strokes[0].tick, 444);
    assert_eq!(tick_report.strokes[0].hand, Hand::Right);
    assert_eq!(tick_report.strokes[1].hand, Hand::Left);
    assert_eq!(tick_report.strokes[1].velocity, 94);
    Ok(())
}

#[test]
fn drag_three_stroke_and_ruff_four_stroke_crescendo_and_sticking() -> Result<(), RudimentSpecError>
{
    let timing = TimingContext::new(120.0, 480)?;
    let mapping = HandTimbreMapping::gm_snare_default();
    let anchor = AnchorNote {
        tick: 960,
        velocity: 110,
        duration_ticks: 120,
    };

    let drag_report = expand_rudiment(
        &timing,
        &anchor,
        &RudimentPattern::DragRuff(DragRuffSpec::three_stroke_drag()),
        &mapping,
        NegativeTimePolicy::ClampToZero,
    )?;
    assert_eq!(drag_report.strokes.len(), 3);
    assert_eq!(drag_report.strokes[0].role, StrokeRole::DragGrace);
    assert_eq!(drag_report.strokes[1].role, StrokeRole::DragGrace);
    assert_eq!(drag_report.strokes[2].role, StrokeRole::Primary);
    assert_eq!(drag_report.strokes[0].hand, Hand::Left);
    assert_eq!(drag_report.strokes[1].hand, Hand::Left);
    assert_eq!(drag_report.strokes[2].hand, Hand::Right);
    assert!(drag_report.strokes[0].tick < drag_report.strokes[1].tick);
    assert!(drag_report.strokes[1].tick < drag_report.strokes[2].tick);
    assert!(drag_report.strokes[0].velocity < drag_report.strokes[1].velocity);
    assert!(drag_report.strokes[1].velocity < drag_report.strokes[2].velocity);

    let ruff_report = expand_rudiment(
        &timing,
        &anchor,
        &RudimentPattern::DragRuff(DragRuffSpec::four_stroke_ruff()),
        &mapping,
        NegativeTimePolicy::ClampToZero,
    )?;
    assert_eq!(ruff_report.strokes.len(), 4);
    assert_eq!(ruff_report.strokes[0].hand, Hand::Left);
    assert_eq!(ruff_report.strokes[1].hand, Hand::Right);
    assert_eq!(ruff_report.strokes[2].hand, Hand::Left);
    assert_eq!(ruff_report.strokes[3].hand, Hand::Right);
    assert_eq!(ruff_report.strokes[0].role, StrokeRole::RuffGrace);
    assert_eq!(ruff_report.strokes[2].role, StrokeRole::RuffGrace);
    assert_eq!(ruff_report.strokes[3].role, StrokeRole::Primary);
    for pair in ruff_report.strokes.windows(2) {
        assert!(pair[0].tick < pair[1].tick);
        assert!(pair[0].velocity < pair[1].velocity);
    }
    Ok(())
}

#[test]
fn double_stroke_and_buzz_roll_crescendo_and_sticking_alternation() -> Result<(), RudimentSpecError>
{
    let timing = TimingContext::new(125.0, 960)?;
    let mapping = HandTimbreMapping::gm_snare_default();
    let anchor = AnchorNote {
        tick: 1920,
        velocity: 120,
        duration_ticks: 960,
    };

    let double_roll = RudimentPattern::Roll(RollSpec::crescendo_double_stroke(480, 8));
    let double_report = expand_rudiment(
        &timing,
        &anchor,
        &double_roll,
        &mapping,
        NegativeTimePolicy::ClampToZero,
    )?;
    assert_eq!(double_report.strokes.len(), 8);
    let target_hands = [
        Hand::Right,
        Hand::Right,
        Hand::Left,
        Hand::Left,
        Hand::Right,
        Hand::Right,
        Hand::Left,
        Hand::Left,
    ];
    for (idx, stroke) in double_report.strokes.iter().enumerate() {
        assert_eq!(stroke.hand, target_hands[idx]);
        assert_eq!(stroke.role, StrokeRole::DoubleRollStroke);
        assert_eq!(stroke.articulation, DrumArticulation::CenterHit);
    }
    assert_eq!(double_report.strokes[0].tick, 1920);
    assert_eq!(double_report.strokes[7].tick, 2400);
    assert!(double_report.strokes[0].velocity < double_report.strokes[7].velocity);

    let buzz_roll = RudimentPattern::Roll(RollSpec::buzz_lead_in(360, 6));
    let buzz_report = expand_rudiment(
        &timing,
        &anchor,
        &buzz_roll,
        &mapping,
        NegativeTimePolicy::ClampToZero,
    )?;
    assert_eq!(buzz_report.strokes.len(), 6);
    assert_eq!(buzz_report.strokes[0].tick, 1560);
    assert_eq!(buzz_report.strokes[5].tick, 1920);
    for stroke in &buzz_report.strokes {
        assert_eq!(stroke.role, StrokeRole::BuzzBounce);
        assert_eq!(stroke.articulation, DrumArticulation::BuzzPress);
        assert_eq!(stroke.pitch, mapping.buzz_pitch);
    }
    assert!(buzz_report.strokes[0].velocity < buzz_report.strokes[4].velocity);
    Ok(())
}

#[test]
fn ghost_note_pre_and_post_anchor_velocity_ceiling_and_timbre() -> Result<(), RudimentSpecError> {
    let timing = TimingContext::new(100.0, 480)?;
    let mapping = HandTimbreMapping::gm_snare_default();
    let anchor = AnchorNote {
        tick: 960,
        velocity: 127,
        duration_ticks: 120,
    };

    let pre_ghost = RudimentPattern::GhostNote(GhostNoteSpec {
        offset_mode: GhostOffsetMode::BeforeAnchor(LeadOffsetSpec::Ticks(120)),
        velocity_ratio: 0.45,
        max_velocity: 38,
        duration_ticks: 40,
        hand: Hand::Left,
        include_primary_anchor: true,
    });
    let pre_report = expand_rudiment(
        &timing,
        &anchor,
        &pre_ghost,
        &mapping,
        NegativeTimePolicy::ClampToZero,
    )?;
    assert_eq!(pre_report.strokes.len(), 2);
    assert_eq!(pre_report.strokes[0].tick, 840);
    assert_eq!(pre_report.strokes[0].role, StrokeRole::GhostNote);
    assert_eq!(
        pre_report.strokes[0].articulation,
        DrumArticulation::GhostTap
    );
    assert_eq!(pre_report.strokes[0].pitch, mapping.ghost_pitch);
    assert_eq!(pre_report.strokes[0].velocity, 38);
    assert_eq!(pre_report.strokes[1].tick, 960);
    assert_eq!(pre_report.strokes[1].hand, Hand::Right);
    assert_eq!(pre_report.strokes[1].velocity, 127);

    let post_ghost = RudimentPattern::GhostNote(GhostNoteSpec {
        offset_mode: GhostOffsetMode::AfterAnchor(LeadOffsetSpec::Milliseconds(75.0)),
        velocity_ratio: 0.25,
        max_velocity: 50,
        duration_ticks: 36,
        hand: Hand::Left,
        include_primary_anchor: false,
    });
    let post_report = expand_rudiment(
        &timing,
        &anchor,
        &post_ghost,
        &mapping,
        NegativeTimePolicy::ClampToZero,
    )?;
    assert_eq!(post_report.strokes.len(), 1);
    assert_eq!(post_report.strokes[0].tick, 1020);
    assert_eq!(post_report.strokes[0].role, StrokeRole::GhostNote);
    assert!(post_report.strokes[0].velocity <= 50);
    Ok(())
}

#[test]
fn negative_time_clamping_clamp_to_zero_and_preserve_order_and_drop()
-> Result<(), RudimentSpecError> {
    let timing = TimingContext::new(120.0, 480)?;
    let mapping = HandTimbreMapping::gm_snare_default();
    let early_anchor = AnchorNote {
        tick: 10,
        velocity: 108,
        duration_ticks: 120,
    };
    let ruff = RudimentPattern::DragRuff(DragRuffSpec {
        kind: DragRuffKind::RuffFourStroke,
        total_lead_offset: LeadOffsetSpec::Ticks(90),
        start_velocity_ratio: 0.35,
        end_velocity_ratio: 0.75,
        ramp_curve: VelocityRampCurve::Linear,
        grace_duration_ticks: 16,
        primary_hand: Hand::Right,
        sticking: StickingPattern::Alternating,
    });

    let clamped = expand_rudiment(
        &timing,
        &early_anchor,
        &ruff,
        &mapping,
        NegativeTimePolicy::ClampToZero,
    )?;
    assert_eq!(clamped.strokes.len(), 4);
    assert_eq!(clamped.clamped_negative_count, 3);
    assert_eq!(clamped.dropped_negative_count, 0);
    assert_eq!(clamped.earliest_unclamped_tick, -80);
    assert_eq!(clamped.strokes[0].tick, 0);
    assert_eq!(clamped.strokes[1].tick, 0);
    assert_eq!(clamped.strokes[2].tick, 0);
    assert!(clamped.strokes[0].was_clamped_from_negative);
    assert_eq!(clamped.strokes[0].signed_unclamped_tick, -80);
    assert_eq!(clamped.strokes[1].signed_unclamped_tick, -50);
    assert_eq!(clamped.strokes[2].signed_unclamped_tick, -20);
    assert_eq!(clamped.strokes[3].tick, 10);
    assert!(!clamped.strokes[3].was_clamped_from_negative);

    let ordered = expand_rudiment(
        &timing,
        &early_anchor,
        &ruff,
        &mapping,
        NegativeTimePolicy::ClampAndPreserveOrder {
            min_spacing_ticks: 3,
        },
    )?;
    assert_eq!(ordered.strokes.len(), 4);
    assert_eq!(ordered.clamped_negative_count, 3);
    assert_eq!(ordered.strokes[0].tick, 0);
    assert_eq!(ordered.strokes[1].tick, 3);
    assert_eq!(ordered.strokes[2].tick, 6);
    assert_eq!(ordered.strokes[3].tick, 10);

    let dropped = expand_rudiment(
        &timing,
        &early_anchor,
        &ruff,
        &mapping,
        NegativeTimePolicy::DropPreZeroStrokes,
    )?;
    assert_eq!(dropped.strokes.len(), 1);
    assert_eq!(dropped.clamped_negative_count, 0);
    assert_eq!(dropped.dropped_negative_count, 3);
    assert_eq!(dropped.earliest_unclamped_tick, -80);
    assert_eq!(dropped.strokes[0].tick, 10);
    assert_eq!(dropped.strokes[0].role, StrokeRole::Primary);

    let zero_anchor = AnchorNote {
        tick: 0,
        velocity: 100,
        duration_ticks: 60,
    };
    let lead_roll = RudimentPattern::Roll(RollSpec::buzz_lead_in(120, 5));
    let roll_clamped = expand_rudiment(
        &timing,
        &zero_anchor,
        &lead_roll,
        &mapping,
        NegativeTimePolicy::ClampToZero,
    )?;
    assert_eq!(roll_clamped.clamped_negative_count, 4);
    assert_eq!(roll_clamped.earliest_unclamped_tick, -120);
    for stroke in &roll_clamped.strokes {
        assert_eq!(stroke.tick, 0);
    }
    Ok(())
}

#[test]
fn sequence_expansion_is_deterministic_and_checksum_stable() -> Result<(), RudimentSpecError> {
    let timing = TimingContext::new(128.0, 960)?;
    let mapping = HandTimbreMapping::gm_snare_default();
    let events = [
        (
            AnchorNote {
                tick: 0,
                velocity: 100,
                duration_ticks: 120,
            },
            RudimentPattern::Flam(FlamSpec::tight_snare()),
        ),
        (
            AnchorNote {
                tick: 960,
                velocity: 112,
                duration_ticks: 120,
            },
            RudimentPattern::GhostNote(GhostNoteSpec::snare_backbeat_ghost()),
        ),
        (
            AnchorNote {
                tick: 1920,
                velocity: 118,
                duration_ticks: 240,
            },
            RudimentPattern::DragRuff(DragRuffSpec::four_stroke_ruff()),
        ),
    ];

    let report_a =
        expand_rudiment_sequence(&timing, &events, &mapping, NegativeTimePolicy::ClampToZero)?;
    let report_b =
        expand_rudiment_sequence(&timing, &events, &mapping, NegativeTimePolicy::ClampToZero)?;
    assert_eq!(report_a, report_b);
    assert_eq!(report_a.checksum_fnv1a, report_b.checksum_fnv1a);
    assert_eq!(report_a.clamped_negative_count, 1);
    assert_eq!(report_a.strokes.len(), 8);
    for pair in report_a.strokes.windows(2) {
        assert!(pair[0].tick <= pair[1].tick);
    }

    let mut perturbed = events;
    perturbed[1].0.velocity = 113;
    let report_c = expand_rudiment_sequence(
        &timing,
        &perturbed,
        &mapping,
        NegativeTimePolicy::ClampToZero,
    )?;
    assert_ne!(report_a.checksum_fnv1a, report_c.checksum_fnv1a);
    Ok(())
}

#[test]
fn paradiddle_and_hand_pan_clamping_boundaries() -> Result<(), RudimentSpecError> {
    let target_sequence = [
        Hand::Right,
        Hand::Left,
        Hand::Right,
        Hand::Right,
        Hand::Left,
        Hand::Right,
        Hand::Left,
        Hand::Left,
    ];
    for (idx, hand) in target_sequence.iter().enumerate() {
        assert_eq!(StickingPattern::Paradiddle.hand_at(Hand::Right, idx), *hand);
    }

    let wide_mapping = HandTimbreMapping {
        base_pan: 0.85,
        hand_pan_spread: 0.4,
        ..HandTimbreMapping::gm_snare_default()
    };
    let right_timbre = wide_mapping.resolve_stroke_mapping(Hand::Right, StrokeRole::Primary)?;
    let left_timbre = wide_mapping.resolve_stroke_mapping(Hand::Left, StrokeRole::Primary)?;
    assert!((right_timbre.pan - 1.0).abs() < 1e-9);
    assert!((left_timbre.pan - 0.45).abs() < 1e-9);

    let timing = TimingContext::new(120.0, 480)?;
    let ms = timing.ticks_to_ms(480)?;
    assert!((ms - 500.0).abs() < 1e-9);
    assert!((VelocityRampCurve::Logarithmic.evaluate(0.0)? - 0.0).abs() < 1e-9);
    assert!((VelocityRampCurve::Logarithmic.evaluate(1.0)? - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() -> Result<(), RudimentSpecError> {
    let bad_bpm = TimingContext::new(f64::NAN, 480);
    assert!(matches!(
        bad_bpm,
        Err(RudimentSpecError::InvalidTempoBpm { .. })
    ));
    if let Err(err) = bad_bpm {
        assert!(err.to_string().contains("无效曲速"));
    }

    let bad_ppq = TimingContext::new(120.0, 0);
    assert!(matches!(
        bad_ppq,
        Err(RudimentSpecError::InvalidPpq { ppq: 0 })
    ));
    if let Err(err) = bad_ppq {
        assert!(err.to_string().contains("无效脉冲分辨率"));
    }

    let timing = TimingContext::new(120.0, 480)?;
    let mapping = HandTimbreMapping::gm_snare_default();
    let bad_anchor = AnchorNote {
        tick: 480,
        velocity: 0,
        duration_ticks: 120,
    };
    let err_vel = expand_rudiment(
        &timing,
        &bad_anchor,
        &RudimentPattern::Flam(FlamSpec::tight_snare()),
        &mapping,
        NegativeTimePolicy::ClampToZero,
    );
    assert!(matches!(
        err_vel,
        Err(RudimentSpecError::InvalidVelocity { velocity: 0 })
    ));
    if let Err(err) = err_vel {
        assert!(err.to_string().contains("无效 MIDI 力度值"));
    }

    let good_anchor = AnchorNote {
        tick: 480,
        velocity: 100,
        duration_ticks: 120,
    };
    let bad_roll = RudimentPattern::Roll(RollSpec {
        stroke_count: 1,
        ..RollSpec::crescendo_double_stroke(480, 8)
    });
    let err_roll = expand_rudiment(
        &timing,
        &good_anchor,
        &bad_roll,
        &mapping,
        NegativeTimePolicy::ClampToZero,
    );
    assert!(matches!(
        err_roll,
        Err(RudimentSpecError::InvalidStrokeCount { count: 1 })
    ));
    if let Err(err) = err_roll {
        assert!(err.to_string().contains("无效击打次数"));
    }

    let bad_mapping = HandTimbreMapping {
        base_pan: 1.5,
        ..HandTimbreMapping::gm_snare_default()
    };
    let err_pan = expand_rudiment(
        &timing,
        &good_anchor,
        &RudimentPattern::Flam(FlamSpec::tight_snare()),
        &bad_mapping,
        NegativeTimePolicy::ClampToZero,
    );
    assert!(matches!(err_pan, Err(RudimentSpecError::InvalidPan { .. })));
    if let Err(err) = err_pan {
        assert!(err.to_string().contains("无效声像位置"));
    }

    let bad_offset = RudimentPattern::Flam(FlamSpec {
        lead_offset: LeadOffsetSpec::Milliseconds(-5.0),
        ..FlamSpec::tight_snare()
    });
    let err_offset = expand_rudiment(
        &timing,
        &good_anchor,
        &bad_offset,
        &mapping,
        NegativeTimePolicy::ClampToZero,
    );
    assert!(matches!(
        err_offset,
        Err(RudimentSpecError::InvalidLeadOffset { .. })
    ));
    if let Err(err) = err_offset {
        assert!(err.to_string().contains("无效提前量偏移"));
    }
    Ok(())
}
