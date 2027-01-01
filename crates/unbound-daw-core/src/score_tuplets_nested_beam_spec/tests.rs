use super::{
    BeamBreakPolicy, BeamBreakReason, BeamHookDirection, CrossBeatRecommendation, MeasureCapacity,
    RationalDuration, ScoreEvent, StemDirection, TupletBeamError, TupletEntry, TupletNode,
    TupletRatio, TupletValidationOptions, evaluate_cross_beat_tuplet_placement,
    resolve_beam_groups, resolve_stem_direction, validate_and_resolve_tuplet_tree,
};

fn rat(num: u128, den: u128) -> RationalDuration {
    RationalDuration::new(num, den)
        .ok()
        .unwrap_or_else(RationalDuration::zero)
}

fn note(id: u64, num: u128, den: u128, staff_step: i16) -> TupletEntry {
    TupletEntry::Leaf(ScoreEvent {
        event_id: id,
        written_duration: rat(num, den),
        staff_step,
        is_rest: false,
        break_beam_before: false,
        break_beam_after: false,
    })
}

#[test]
fn rational_arithmetic_and_reduction() {
    let a = RationalDuration::new(2, 4);
    let b = RationalDuration::new(1, 3);
    assert!(a.is_ok());
    assert!(b.is_ok());
    if let (Ok(x), Ok(y)) = (a, b) {
        assert_eq!(x.numerator(), 1);
        assert_eq!(x.denominator(), 2);
        let sum = x.checked_add(y);
        assert_eq!(sum.ok(), Some(rat(5, 6)));
        let diff = x.checked_sub(y);
        assert_eq!(diff.ok(), Some(rat(1, 6)));
        let prod = x.checked_mul(y);
        assert_eq!(prod.ok(), Some(rat(1, 6)));
        let quot = x.checked_div(y);
        assert_eq!(quot.ok(), Some(rat(3, 2)));
    }
    assert_eq!(
        RationalDuration::new(1, 0),
        Err(TupletBeamError::ZeroDenominator)
    );
    assert!(matches!(
        rat(1, 4).checked_sub(rat(1, 2)),
        Err(TupletBeamError::NegativeDuration { .. })
    ));
}

#[test]
fn nested_triplet_inside_quintuplet_resolves_exact_durations() {
    let inner_triplet = TupletNode {
        node_id: 20,
        declared_depth: 2,
        ratio: TupletRatio::triplet(),
        base_duration: rat(1, 16),
        items: vec![
            note(201, 1, 16, -2),
            note(202, 1, 16, 0),
            note(203, 1, 16, 2),
        ],
    };

    let outer = TupletNode {
        node_id: 10,
        declared_depth: 1,
        ratio: TupletRatio::quintuplet(),
        base_duration: rat(1, 8),
        items: vec![
            note(101, 1, 8, -1),
            TupletEntry::Nested(inner_triplet),
            note(102, 1, 8, 1),
            note(103, 1, 8, 3),
            note(104, 1, 8, 2),
        ],
    };

    let report = validate_and_resolve_tuplet_tree(&outer, &TupletValidationOptions::default());
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.max_observed_depth, 2);
        assert_eq!(rep.total_tuplet_nodes, 2);
        assert_eq!(rep.total_leaf_events, 7);
        assert_eq!(rep.total_sounding_duration, rat(1, 2));
        assert_eq!(rep.events[1].sounding_duration, rat(1, 30));
        assert_eq!(rep.events[0].sounding_duration, rat(1, 10));
        let mut total = RationalDuration::zero();
        for ev in &rep.events {
            total = total
                .checked_add(ev.sounding_duration)
                .ok()
                .unwrap_or_else(RationalDuration::zero);
        }
        assert_eq!(total, rat(1, 2));
        assert_ne!(rep.fingerprint, 0);
    }
}

#[test]
fn nesting_depth_and_validation_errors_are_chinese() {
    let inner = TupletNode {
        node_id: 2,
        declared_depth: 2,
        ratio: TupletRatio::triplet(),
        base_duration: rat(1, 16),
        items: vec![note(11, 1, 16, 0), note(12, 1, 16, 0), note(13, 1, 16, 0)],
    };
    let root = TupletNode {
        node_id: 1,
        declared_depth: 1,
        ratio: TupletRatio::triplet(),
        base_duration: rat(1, 8),
        items: vec![
            TupletEntry::Nested(inner),
            note(14, 1, 8, 0),
            note(15, 1, 8, 0),
        ],
    };
    let strict_depth = TupletValidationOptions {
        max_nesting_depth: 1,
        enforce_declared_depth: true,
        enforce_written_span: true,
    };
    let err = validate_and_resolve_tuplet_tree(&root, &strict_depth);
    assert!(matches!(
        err,
        Err(TupletBeamError::NestingDepthExceeded {
            node_id: 2,
            depth: 2,
            limit: 1
        })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("嵌套深度"));
        assert!(e.message_zh().contains("超过上限"));
    }

    let dup_root = TupletNode {
        node_id: 99,
        declared_depth: 1,
        ratio: TupletRatio::triplet(),
        base_duration: rat(1, 8),
        items: vec![note(5, 1, 8, 0), note(5, 1, 8, 1), note(6, 1, 8, 2)],
    };
    assert!(matches!(
        validate_and_resolve_tuplet_tree(&dup_root, &TupletValidationOptions::default()),
        Err(TupletBeamError::DuplicateEventId { event_id: 5 })
    ));
}

#[test]
fn stem_direction_and_beam_grouping_with_hooks() {
    assert_eq!(
        resolve_stem_direction(&[0, 0], 0, true, StemDirection::Auto),
        StemDirection::Down
    );
    assert_eq!(
        resolve_stem_direction(&[-4, 1], 0, true, StemDirection::Auto),
        StemDirection::Up
    );
    assert_eq!(
        resolve_stem_direction(&[-1, 5], 0, true, StemDirection::Auto),
        StemDirection::Down
    );

    let root = TupletNode {
        node_id: 30,
        declared_depth: 1,
        ratio: TupletRatio::triplet(),
        base_duration: rat(1, 8),
        items: vec![
            TupletEntry::Leaf(ScoreEvent {
                event_id: 1,
                written_duration: rat(1, 8),
                staff_step: 2,
                is_rest: false,
                break_beam_before: false,
                break_beam_after: false,
            }),
            TupletEntry::Leaf(ScoreEvent {
                event_id: 2,
                written_duration: rat(1, 16),
                staff_step: 3,
                is_rest: false,
                break_beam_before: false,
                break_beam_after: false,
            }),
            TupletEntry::Leaf(ScoreEvent {
                event_id: 3,
                written_duration: rat(1, 16),
                staff_step: 1,
                is_rest: false,
                break_beam_before: false,
                break_beam_after: true,
            }),
            TupletEntry::Leaf(ScoreEvent {
                event_id: 4,
                written_duration: rat(1, 8),
                staff_step: -3,
                is_rest: false,
                break_beam_before: false,
                break_beam_after: false,
            }),
        ],
    };
    let opts = TupletValidationOptions {
        max_nesting_depth: 4,
        enforce_declared_depth: true,
        enforce_written_span: false,
    };
    let rep = validate_and_resolve_tuplet_tree(&root, &opts);
    assert!(rep.is_ok());
    if let Ok(r) = rep {
        let policy = BeamBreakPolicy::standard_quarter_beat();
        let groups = resolve_beam_groups(&r.events, &policy);
        assert!(groups.is_ok());
        if let Ok(gs) = groups {
            assert_eq!(gs.len(), 2);
            assert_eq!(gs[0].stem_direction, StemDirection::Down);
            assert_eq!(
                gs[0].break_reason_after,
                Some(BeamBreakReason::ExplicitBreak)
            );
            assert_eq!(gs[0].max_beam_level, 2);
            assert_eq!(gs[0].level_spans.len(), 2);
            assert!(gs[0].hooks.is_empty());
        }
    }
}

#[test]
fn isolated_sixteenth_produces_secondary_hook() {
    let root = TupletNode {
        node_id: 40,
        declared_depth: 1,
        ratio: TupletRatio::triplet(),
        base_duration: rat(1, 8),
        items: vec![note(1, 1, 16, 1), note(2, 1, 8, 2), note(3, 3, 16, 1)],
    };
    let rep = validate_and_resolve_tuplet_tree(&root, &TupletValidationOptions::default());
    assert!(rep.is_ok());
    if let Ok(r) = rep {
        let groups = resolve_beam_groups(&r.events, &BeamBreakPolicy::standard_quarter_beat());
        assert!(groups.is_ok());
        if let Ok(gs) = groups {
            assert_eq!(gs.len(), 1);
            assert_eq!(gs[0].hooks.len(), 1);
            assert_eq!(gs[0].hooks[0].event_id, 1);
            assert_eq!(gs[0].hooks[0].direction, BeamHookDirection::Right);
        }
    }
}

#[test]
fn cross_beat_and_cross_barline_measure_capacity_diagnosis() {
    let root = TupletNode {
        node_id: 50,
        declared_depth: 1,
        ratio: TupletRatio::triplet(),
        base_duration: rat(1, 4),
        items: vec![note(1, 1, 4, 0), note(2, 1, 4, 0), note(3, 1, 4, 0)],
    };
    let rep = validate_and_resolve_tuplet_tree(&root, &TupletValidationOptions::default());
    assert!(rep.is_ok());
    if let Ok(r) = rep {
        let cap_fit = MeasureCapacity::new(1, 4, 4, rat(1, 4));
        assert!(cap_fit.is_ok());
        if let Ok(cap) = cap_fit {
            let placement = evaluate_cross_beat_tuplet_placement(cap, &r, false);
            assert!(placement.is_ok());
            if let Ok(p) = placement {
                assert!(p.spans_beat_boundary);
                assert!(!p.spans_barline);
                assert_eq!(
                    p.recommendation,
                    CrossBeatRecommendation::FitAcrossBeatBoundary
                );
                assert_eq!(p.remaining_after, rat(1, 4));
            }
        }

        let cap_over = MeasureCapacity::new(2, 4, 4, rat(3, 4));
        assert!(cap_over.is_ok());
        if let Ok(cap) = cap_over {
            let soft = evaluate_cross_beat_tuplet_placement(cap, &r, false);
            assert!(soft.is_ok());
            if let Ok(p) = soft {
                assert!(p.spans_barline);
                assert_eq!(p.overflow_duration, rat(1, 4));
                assert_eq!(p.recommendation, CrossBeatRecommendation::TieAcrossBarline);
                assert!(p.diagnosis_zh.contains("延音线拆分"));
            }
            let hard = evaluate_cross_beat_tuplet_placement(cap, &r, true);
            assert!(matches!(
                hard,
                Err(TupletBeamError::CrossBarlineTupletRejected {
                    measure_index: 2,
                    node_id: 50,
                    overflow_num: 1,
                    overflow_den: 4
                })
            ));
        }
    }
}
