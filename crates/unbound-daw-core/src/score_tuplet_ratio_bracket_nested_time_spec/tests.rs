use super::{
    BracketContext, BracketDecisionReason, BracketOmissionPolicy, RationalTime, TupletBracketMode,
    TupletGroup, TupletNode, TupletNumberDisplay, TupletRatio, TupletSpecError, decide_bracket,
    resolve_tick_timeline, validate_and_resolve_tuplet_tree,
};

fn note(item_id: u64, mult: u64, den: u32, beamed: bool) -> TupletNode {
    TupletNode::Item {
        item_id,
        written_duration: RationalTime::from_note_value(mult, den)
            .ok()
            .unwrap_or_else(RationalTime::zero),
        is_rest: false,
        beamed_with_group: beamed,
    }
}

fn rest(item_id: u64, mult: u64, den: u32) -> TupletNode {
    TupletNode::Item {
        item_id,
        written_duration: RationalTime::from_note_value(mult, den)
            .ok()
            .unwrap_or_else(RationalTime::zero),
        is_rest: true,
        beamed_with_group: false,
    }
}

#[test]
fn triplet_3_to_2_and_quintuplet_5_to_4_ratio_conversion() {
    let triplet = TupletRatio::triplet();
    let eighth = RationalTime::from_note_value(1, 8).ok();
    assert!(eighth.is_some());
    let eighth = match eighth {
        Some(v) => v,
        None => return,
    };
    let sounding_triplet = triplet.written_to_sounding(eighth);
    assert_eq!(sounding_triplet, RationalTime::new(1, 12));

    let back_written = triplet.sounding_to_written(
        RationalTime::new(1, 12)
            .ok()
            .unwrap_or_else(RationalTime::zero),
    );
    assert_eq!(back_written, Ok(eighth));

    let quint = TupletRatio::quintuplet();
    let sixteenth = RationalTime::from_note_value(1, 16)
        .ok()
        .unwrap_or_else(RationalTime::zero);
    let sounding_quint = quint.written_to_sounding(sixteenth);
    assert_eq!(sounding_quint, RationalTime::new(1, 20));
    assert_eq!(quint.format_label(TupletNumberDisplay::Ratio), "5:4");
    assert_eq!(triplet.format_label(TupletNumberDisplay::ActualOnly), "3");
}

#[test]
fn rational_exact_and_rounded_ticks() {
    let quarter = RationalTime::from_note_value(1, 4)
        .ok()
        .unwrap_or_else(RationalTime::zero);
    assert_eq!(quarter.to_ticks_exact(480), Ok(480));

    let triplet_eighth = RationalTime::new(1, 12)
        .ok()
        .unwrap_or_else(RationalTime::zero);
    assert_eq!(triplet_eighth.to_ticks_exact(480), Ok(160));
    assert_eq!(triplet_eighth.to_ticks_exact(960), Ok(320));

    let unaligned = triplet_eighth.to_ticks_exact(100);
    assert!(matches!(
        unaligned,
        Err(TupletSpecError::UnalignedTickConversion { .. })
    ));

    let rounded = triplet_eighth.to_ticks_rounded(100);
    assert!(rounded.is_ok());
    if let Ok((ticks, residual)) = rounded {
        assert_eq!(ticks, 33);
        assert!(residual > RationalTime::zero());
    }
}

#[test]
fn nested_triplet_inside_quintuplet_conserves_duration() {
    let policy = BracketOmissionPolicy::default();
    let inner_triplet = TupletGroup {
        group_id: 2,
        ratio: TupletRatio::triplet(),
        unit_duration: RationalTime::from_note_value(1, 32)
            .ok()
            .unwrap_or_else(RationalTime::zero),
        bracket_mode: TupletBracketMode::Auto,
        crosses_barline: false,
        consecutive_same_pattern: 0,
        children: vec![
            note(10, 1, 32, true),
            note(11, 1, 32, true),
            note(12, 1, 32, true),
        ],
    };
    let outer_quint = TupletGroup {
        group_id: 1,
        ratio: TupletRatio::quintuplet(),
        unit_duration: RationalTime::from_note_value(1, 16)
            .ok()
            .unwrap_or_else(RationalTime::zero),
        bracket_mode: TupletBracketMode::Auto,
        crosses_barline: false,
        consecutive_same_pattern: 0,
        children: vec![
            note(1, 1, 16, true),
            note(2, 1, 16, true),
            TupletNode::Group(inner_triplet),
            note(4, 1, 16, true),
            note(5, 1, 16, true),
        ],
    };

    let report = validate_and_resolve_tuplet_tree(&outer_quint, RationalTime::zero(), &policy);
    assert!(report.is_ok());
    let report = match report {
        Ok(r) => r,
        Err(_) => return,
    };

    assert!(report.conservation_verified);
    assert_eq!(
        report.total_sounding_duration,
        RationalTime::new(1, 4)
            .ok()
            .unwrap_or_else(RationalTime::zero)
    );
    assert_eq!(report.leaves.len(), 7);
    assert_eq!(report.depth_histogram.get(&1), Some(&1));
    assert_eq!(report.depth_histogram.get(&2), Some(&1));

    let inner_leaf = &report.leaves[2];
    assert_eq!(inner_leaf.item_id, 10);
    assert_eq!(inner_leaf.nesting_depth, 2);
    assert_eq!(
        inner_leaf.sounding_duration,
        RationalTime::new(1, 60)
            .ok()
            .unwrap_or_else(RationalTime::zero)
    );
    assert_eq!(inner_leaf.enclosing_group_ids, vec![1, 2]);

    let timeline = resolve_tick_timeline(&report, 960);
    assert!(timeline.is_ok());
    if let Ok(tl) = timeline {
        assert_eq!(tl.exact_total_ticks, 960);
        assert_eq!(tl.quantized_total_ticks, 960);
        assert_eq!(tl.max_residual, RationalTime::zero());
    }
}

#[test]
fn bracket_omission_rules_cover_all_cases() {
    let policy = BracketOmissionPolicy::default();

    let beamed = decide_bracket(
        &policy,
        &BracketContext {
            mode: TupletBracketMode::Auto,
            ratio: TupletRatio::triplet(),
            nesting_depth: 1,
            all_children_beamed: true,
            has_unbeamed_child: false,
            has_boundary_rest: false,
            crosses_barline: false,
            consecutive_same_pattern: 0,
        },
    );
    assert!(beamed.is_ok());
    if let Ok(d) = beamed {
        assert!(!d.show_bracket);
        assert_eq!(d.reason, BracketDecisionReason::OmittedFullBeamMatch);
    }

    let boundary_rest = decide_bracket(
        &policy,
        &BracketContext {
            mode: TupletBracketMode::Auto,
            ratio: TupletRatio::triplet(),
            nesting_depth: 1,
            all_children_beamed: true,
            has_unbeamed_child: false,
            has_boundary_rest: true,
            crosses_barline: false,
            consecutive_same_pattern: 0,
        },
    );
    assert!(boundary_rest.is_ok());
    if let Ok(d) = boundary_rest {
        assert!(d.show_bracket);
        assert_eq!(d.reason, BracketDecisionReason::ShownBoundaryRest);
    }

    let nested = decide_bracket(
        &policy,
        &BracketContext {
            mode: TupletBracketMode::Auto,
            ratio: TupletRatio::triplet(),
            nesting_depth: 2,
            all_children_beamed: true,
            has_unbeamed_child: false,
            has_boundary_rest: false,
            crosses_barline: false,
            consecutive_same_pattern: 0,
        },
    );
    assert!(nested.is_ok());
    if let Ok(d) = nested {
        assert!(d.show_bracket);
        assert_eq!(d.reason, BracketDecisionReason::ShownNestedLevel);
    }

    let repeat_policy = BracketOmissionPolicy {
        omit_after_consecutive_repeats: Some(2),
        ..BracketOmissionPolicy::default()
    };
    let repeated = decide_bracket(
        &repeat_policy,
        &BracketContext {
            mode: TupletBracketMode::Auto,
            ratio: TupletRatio::quintuplet(),
            nesting_depth: 1,
            all_children_beamed: false,
            has_unbeamed_child: true,
            has_boundary_rest: false,
            crosses_barline: false,
            consecutive_same_pattern: 3,
        },
    );
    assert!(repeated.is_ok());
    if let Ok(d) = repeated {
        assert!(!d.show_bracket);
        assert_eq!(d.number_display, TupletNumberDisplay::None);
        assert_eq!(d.reason, BracketDecisionReason::OmittedRepeatedPattern);
    }
}

#[test]
fn conservation_mismatch_and_boundary_errors_use_chinese() {
    let policy = BracketOmissionPolicy::default();
    let bad_group = TupletGroup {
        group_id: 99,
        ratio: TupletRatio::triplet(),
        unit_duration: RationalTime::from_note_value(1, 8)
            .ok()
            .unwrap_or_else(RationalTime::zero),
        bracket_mode: TupletBracketMode::Auto,
        crosses_barline: false,
        consecutive_same_pattern: 0,
        children: vec![note(1, 1, 8, true), note(2, 1, 8, true)],
    };
    let err = validate_and_resolve_tuplet_tree(&bad_group, RationalTime::zero(), &policy);
    assert!(matches!(
        err,
        Err(TupletSpecError::DurationConservationMismatch { group_id: 99, .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("时值不守恒"));
    }

    let rest_group = TupletGroup {
        group_id: 7,
        ratio: TupletRatio::triplet(),
        unit_duration: RationalTime::from_note_value(1, 8)
            .ok()
            .unwrap_or_else(RationalTime::zero),
        bracket_mode: TupletBracketMode::Auto,
        crosses_barline: false,
        consecutive_same_pattern: 0,
        children: vec![
            rest(101, 1, 8),
            note(102, 1, 8, true),
            note(103, 1, 8, true),
        ],
    };
    let res = validate_and_resolve_tuplet_tree(&rest_group, RationalTime::zero(), &policy);
    assert!(res.is_ok());
    if let Ok(r) = res {
        let g = r.groups.get(&7);
        assert!(g.is_some());
        if let Some(g) = g {
            assert!(g.bracket_decision.show_bracket);
            assert_eq!(
                g.bracket_decision.reason,
                BracketDecisionReason::ShownBoundaryRest
            );
        }
    }

    assert!(matches!(
        TupletRatio::new(3, 3),
        Err(TupletSpecError::DegenerateRatio {
            actual: 3,
            normal: 3
        })
    ));
    assert!(matches!(
        RationalTime::new(1, 0),
        Err(TupletSpecError::ZeroDenominator)
    ));
}
