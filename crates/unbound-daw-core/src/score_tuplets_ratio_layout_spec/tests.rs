use super::{
    BeamCoverage, BracketLayoutConfig, BracketLayoutRequest, BracketPlacement, ObstacleBox,
    StemDirection, TupletBracketVisibility, TupletLabelStyle, TupletNode, TupletPoint, TupletRatio,
    TupletRatioLayoutError, compute_tuplet_bracket_layout, format_tuplet_label,
    resolve_bracket_direction, resolve_bracket_visibility, select_default_label_style,
    validate_nested_tuplet_tree,
};
use std::error::Error;

#[test]
fn presets_and_ratio_scaling_work() -> Result<(), TupletRatioLayoutError> {
    let triplet = TupletRatio::triplet();
    let quintuplet = TupletRatio::quintuplet();
    let septuplet = TupletRatio::septuplet();

    assert_eq!((triplet.actual_notes, triplet.normal_notes), (3, 2));
    assert_eq!((quintuplet.actual_notes, quintuplet.normal_notes), (5, 4));
    assert_eq!((septuplet.actual_notes, septuplet.normal_notes), (7, 4));
    assert!(triplet.is_simplified());
    assert!(triplet.is_standard_simple_ratio());

    let sextuplet = TupletRatio::sextuplet().simplified()?;
    assert_eq!((sextuplet.actual_notes, sextuplet.normal_notes), (3, 2));

    let ticks = triplet.apply_duration_ticks(480)?;
    assert_eq!(ticks, 320);

    let err = TupletRatio::new(0, 2);
    assert!(matches!(
        err,
        Err(TupletRatioLayoutError::ZeroRatioValue { .. })
    ));

    let overflow_ratio = TupletRatio::new(65, 4);
    assert!(matches!(
        overflow_ratio,
        Err(TupletRatioLayoutError::RatioOutOfRange { .. })
    ));
    Ok(())
}

#[test]
fn nested_tuplet_validation_checks_depth_and_duplicates() -> Result<(), TupletRatioLayoutError> {
    let inner = TupletNode {
        id: 2,
        ratio: TupletRatio::quintuplet(),
        nesting_depth: 1,
        base_ticks: 480,
        children: Vec::new(),
    };
    let root = TupletNode {
        id: 1,
        ratio: TupletRatio::triplet(),
        nesting_depth: 0,
        base_ticks: 960,
        children: vec![inner],
    };

    let audit = validate_nested_tuplet_tree(&root)?;
    assert_eq!(audit.total_nodes, 2);
    assert_eq!(audit.max_depth, 1);
    assert_eq!(audit.root_effective_ticks, 640);
    assert_eq!(audit.leaf_effective_ratios, vec![(2, 15, 8)]);
    assert!(!audit.has_redundant_ratio);

    let dup_tree = TupletNode {
        id: 1,
        ratio: TupletRatio::triplet(),
        nesting_depth: 0,
        base_ticks: 480,
        children: vec![TupletNode {
            id: 1,
            ratio: TupletRatio::triplet(),
            nesting_depth: 1,
            base_ticks: 240,
            children: Vec::new(),
        }],
    };
    let dup_err = validate_nested_tuplet_tree(&dup_tree);
    assert!(matches!(
        dup_err,
        Err(TupletRatioLayoutError::DuplicateNodeId { node_id: 1 })
    ));

    let bad_depth = TupletNode {
        id: 10,
        ratio: TupletRatio::triplet(),
        nesting_depth: 0,
        base_ticks: 480,
        children: vec![TupletNode {
            id: 11,
            ratio: TupletRatio::septuplet(),
            nesting_depth: 2,
            base_ticks: 240,
            children: Vec::new(),
        }],
    };
    let depth_err = validate_nested_tuplet_tree(&bad_depth);
    assert!(matches!(
        depth_err,
        Err(TupletRatioLayoutError::InconsistentNestingDepth {
            node_id: 11,
            expected: 1,
            actual: 2,
        })
    ));
    Ok(())
}

#[test]
fn label_formatting_and_defaults_match_spec() -> Result<(), TupletRatioLayoutError> {
    let triplet = TupletRatio::triplet();
    let custom = TupletRatio::new(11, 8)?;

    assert_eq!(
        format_tuplet_label(&triplet, TupletLabelStyle::NumberOnly)?,
        "3"
    );
    assert_eq!(
        format_tuplet_label(&triplet, TupletLabelStyle::RatioColon)?,
        "3:2"
    );
    assert_eq!(
        format_tuplet_label(&triplet, TupletLabelStyle::RatioSlash)?,
        "3/2"
    );
    assert_eq!(format_tuplet_label(&triplet, TupletLabelStyle::None)?, "");

    assert_eq!(
        select_default_label_style(&triplet, false),
        TupletLabelStyle::NumberOnly
    );
    assert_eq!(
        select_default_label_style(&triplet, true),
        TupletLabelStyle::RatioColon
    );
    assert_eq!(
        select_default_label_style(&custom, false),
        TupletLabelStyle::RatioColon
    );
    Ok(())
}

#[test]
fn bracket_direction_and_visibility_rules_work() {
    let up_majority = [StemDirection::Up, StemDirection::Up, StemDirection::Down];
    let down_majority = [StemDirection::Down, StemDirection::Down, StemDirection::Up];
    let tie = [StemDirection::Up, StemDirection::Down];

    assert_eq!(
        resolve_bracket_direction(&up_majority, None, false, None),
        BracketPlacement::Above
    );
    assert_eq!(
        resolve_bracket_direction(&down_majority, None, false, None),
        BracketPlacement::Below
    );
    assert_eq!(
        resolve_bracket_direction(&tie, None, false, None),
        BracketPlacement::Above
    );
    assert_eq!(
        resolve_bracket_direction(&up_majority, Some(BracketPlacement::Below), false, None),
        BracketPlacement::Below
    );
    assert_eq!(
        resolve_bracket_direction(&up_majority, None, true, Some(BracketPlacement::Below)),
        BracketPlacement::Below
    );

    assert_eq!(
        resolve_bracket_visibility(BeamCoverage::FullBeam, false, false, false),
        TupletBracketVisibility::LabelOnly
    );
    assert_eq!(
        resolve_bracket_visibility(BeamCoverage::FullBeam, true, false, false),
        TupletBracketVisibility::BracketWithLabel
    );
    assert_eq!(
        resolve_bracket_visibility(BeamCoverage::NoBeam, false, false, false),
        TupletBracketVisibility::BracketWithLabel
    );
}

#[test]
fn slope_flattening_and_clamping_work() -> Result<(), TupletRatioLayoutError> {
    let config = BracketLayoutConfig::default();

    let flat_req = BracketLayoutRequest {
        ratio: TupletRatio::triplet(),
        label_style: TupletLabelStyle::NumberOnly,
        start_anchor: TupletPoint {
            x_sp: 0.0,
            y_sp: 2.0,
        },
        end_anchor: TupletPoint {
            x_sp: 6.0,
            y_sp: 2.1,
        },
        stems: &[StemDirection::Up],
        beam_coverage: BeamCoverage::PartialBeam,
        has_rests: false,
        nesting_depth: 0,
        forced_placement: None,
        parent_placement: None,
        force_show_bracket: false,
        obstacles: &[],
    };
    let flat = compute_tuplet_bracket_layout(&flat_req, &config)?;
    assert!(flat.was_flattened);
    assert!(!flat.was_slope_clamped);
    assert_eq!(flat.applied_slope, 0.0);

    let steep_req = BracketLayoutRequest {
        ratio: TupletRatio::quintuplet(),
        label_style: TupletLabelStyle::RatioColon,
        start_anchor: TupletPoint {
            x_sp: 0.0,
            y_sp: 0.0,
        },
        end_anchor: TupletPoint {
            x_sp: 4.0,
            y_sp: 4.0,
        },
        stems: &[StemDirection::Up],
        beam_coverage: BeamCoverage::NoBeam,
        has_rests: false,
        nesting_depth: 0,
        forced_placement: None,
        parent_placement: None,
        force_show_bracket: false,
        obstacles: &[],
    };
    let steep = compute_tuplet_bracket_layout(&steep_req, &config)?;
    assert!(!steep.was_flattened);
    assert!(steep.was_slope_clamped);
    assert_eq!(steep.applied_slope, config.max_slope);
    assert_eq!(steep.label, "5:4");
    Ok(())
}

#[test]
fn obstacle_avoidance_lifts_bracket_above_and_below() -> Result<(), TupletRatioLayoutError> {
    let config = BracketLayoutConfig::default();

    let obs_above = [ObstacleBox {
        left_x_sp: 2.0,
        right_x_sp: 4.0,
        bottom_y_sp: 1.0,
        top_y_sp: 4.0,
    }];
    let req_above = BracketLayoutRequest {
        ratio: TupletRatio::septuplet(),
        label_style: TupletLabelStyle::NumberOnly,
        start_anchor: TupletPoint {
            x_sp: 0.0,
            y_sp: 1.0,
        },
        end_anchor: TupletPoint {
            x_sp: 6.0,
            y_sp: 1.0,
        },
        stems: &[StemDirection::Up],
        beam_coverage: BeamCoverage::NoBeam,
        has_rests: false,
        nesting_depth: 0,
        forced_placement: None,
        parent_placement: None,
        force_show_bracket: false,
        obstacles: &obs_above,
    };
    let layout_above = compute_tuplet_bracket_layout(&req_above, &config)?;
    assert!(layout_above.avoidance_lift_sp > 3.0);
    assert!(layout_above.start.y_sp > 4.0);

    let obs_below = [ObstacleBox {
        left_x_sp: 2.0,
        right_x_sp: 4.0,
        bottom_y_sp: -4.0,
        top_y_sp: -1.0,
    }];
    let req_below = BracketLayoutRequest {
        ratio: TupletRatio::triplet(),
        label_style: TupletLabelStyle::NumberOnly,
        start_anchor: TupletPoint {
            x_sp: 0.0,
            y_sp: -1.0,
        },
        end_anchor: TupletPoint {
            x_sp: 6.0,
            y_sp: -1.0,
        },
        stems: &[StemDirection::Down],
        beam_coverage: BeamCoverage::NoBeam,
        has_rests: false,
        nesting_depth: 0,
        forced_placement: None,
        parent_placement: None,
        force_show_bracket: false,
        obstacles: &obs_below,
    };
    let layout_below = compute_tuplet_bracket_layout(&req_below, &config)?;
    assert_eq!(layout_below.placement, BracketPlacement::Below);
    assert!(layout_below.avoidance_lift_sp > 3.0);
    assert!(layout_below.start.y_sp < -4.0);

    let layout_repeat = compute_tuplet_bracket_layout(&req_above, &config)?;
    assert_eq!(
        layout_above.layout_fingerprint,
        layout_repeat.layout_fingerprint
    );
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_and_std_error() {
    let err = TupletRatioLayoutError::SpanTooNarrow {
        span_sp: 0.5,
        min_span_sp: 1.5,
    };
    let msg = err.to_string();
    assert!(msg.contains("水平跨度"));
    assert!(err.source().is_none());
}
