use super::{
    BeamSpanInfo, BoundingBox, BracketVisibilityPolicy, BracketVisibilityReason, NoteValueUnit,
    PlacementPreference, PlacementReason, RationalDuration, ScoreObstacleBox, StemDirection,
    TupletLabelStyle, TupletLayoutConfig, TupletLayoutError, TupletMemberAnchor, TupletNodeInput,
    TupletPlacementSide, TupletRatio, VoiceRole, compose_ratios, decide_bracket_visibility,
    format_tuplet_label, layout_single_tuplet, layout_tuplet_hierarchy, resolve_placement_side,
};

fn make_member(
    note_id: u32,
    x_ss: f64,
    notehead_y_ss: f64,
    stem_tip_y_ss: f64,
    stem_direction: StemDirection,
    unit: NoteValueUnit,
    is_rest: bool,
    beam_group_id: Option<u32>,
) -> TupletMemberAnchor {
    let top = notehead_y_ss.max(stem_tip_y_ss) + 0.4;
    let bottom = notehead_y_ss.min(stem_tip_y_ss) - 0.4;
    TupletMemberAnchor {
        note_id,
        x_ss,
        notehead_y_ss,
        stem_tip_y_ss,
        stem_direction,
        written_duration: unit.whole_fraction(),
        is_rest,
        beam_group_id,
        obstacle_top_y_ss: top,
        obstacle_bottom_y_ss: bottom,
    }
}

#[test]
fn rational_duration_exact_arithmetic_and_ticks() -> Result<(), String> {
    let q = NoteValueUnit::Quarter.whole_fraction();
    let dotted_q = NoteValueUnit::Quarter
        .with_dots(1)
        .map_err(|e| e.to_string())?;
    assert_eq!(dotted_q.numerator(), 3);
    assert_eq!(dotted_q.denominator(), 8);

    let triplet = TupletRatio::triplet(NoteValueUnit::Eighth);
    let one_triplet_eighth = triplet
        .scale_duration(NoteValueUnit::Eighth.whole_fraction())
        .map_err(|e| e.to_string())?;
    assert_eq!(one_triplet_eighth.numerator(), 1);
    assert_eq!(one_triplet_eighth.denominator(), 12);

    let sum_three = one_triplet_eighth
        .checked_add(one_triplet_eighth)
        .and_then(|v| v.checked_add(one_triplet_eighth))
        .map_err(|e| e.to_string())?;
    assert_eq!(sum_three, q);

    let diff = dotted_q.checked_sub(q).map_err(|e| e.to_string())?;
    assert_eq!(diff, NoteValueUnit::Eighth.whole_fraction());

    let ratio_div = q.checked_div(diff).map_err(|e| e.to_string())?;
    assert_eq!(ratio_div, RationalDuration::from_u64(2));
    assert!((ratio_div.to_f64() - 2.0).abs() < 1e-12);
    assert!(!ratio_div.is_zero());
    assert!(RationalDuration::zero().is_zero());

    let ticks_exact = one_triplet_eighth
        .to_ticks_exact(480)
        .map_err(|e| e.to_string())?;
    assert_eq!(ticks_exact, Some(160));

    let quintuplet = TupletRatio::quintuplet(NoteValueUnit::Sixteenth);
    let one_quint = quintuplet
        .scale_duration(NoteValueUnit::Sixteenth.whole_fraction())
        .map_err(|e| e.to_string())?;
    assert_eq!(
        one_quint.to_ticks_exact(480).map_err(|e| e.to_string())?,
        Some(96)
    );

    let septuplet = TupletRatio::septuplet(NoteValueUnit::Sixteenth);
    let one_sept = septuplet
        .scale_duration(NoteValueUnit::Sixteenth.whole_fraction())
        .map_err(|e| e.to_string())?;
    assert_eq!(
        one_sept.to_ticks_exact(480).map_err(|e| e.to_string())?,
        None
    );
    assert_eq!(
        one_sept.to_ticks_rounded(480).map_err(|e| e.to_string())?,
        69
    );

    assert!(matches!(
        RationalDuration::new(1, 0),
        Err(TupletLayoutError::ZeroDenominator)
    ));
    assert!(matches!(
        q.checked_sub(dotted_q),
        Err(TupletLayoutError::SubtractionUnderflow)
    ));
    assert!(matches!(
        q.checked_div(RationalDuration::zero()),
        Err(TupletLayoutError::DivisionByZero)
    ));
    assert!(matches!(
        NoteValueUnit::Eighth.with_dots(5),
        Err(TupletLayoutError::InvalidAugmentationDots {
            dots: 5,
            max_dots: 4
        })
    ));
    Ok(())
}

#[test]
fn tuplet_ratio_presets_and_nested_composition() -> Result<(), String> {
    let triplet = TupletRatio::triplet(NoteValueUnit::Eighth);
    let duplet = TupletRatio::duplet(NoteValueUnit::Eighth);
    let quad = TupletRatio::quadruplet(NoteValueUnit::Sixteenth);
    let quint = TupletRatio::quintuplet(NoteValueUnit::Sixteenth);
    let sext = TupletRatio::sextuplet(NoteValueUnit::Sixteenth);
    let sept = TupletRatio::septuplet(NoteValueUnit::ThirtySecond);
    let non = TupletRatio::nonuplet(NoteValueUnit::SixtyFourth);

    assert_eq!(triplet.actual_count(), 3);
    assert_eq!(triplet.normal_count(), 2);
    assert_eq!(triplet.unit().chinese_name(), "八分音符");
    assert_eq!(
        duplet.scale_factor(),
        RationalDuration::new(3, 2).map_err(|e| e.to_string())?
    );
    assert_eq!(
        quad.scale_factor(),
        RationalDuration::new(3, 4).map_err(|e| e.to_string())?
    );
    assert_eq!(
        sext.scale_factor(),
        RationalDuration::new(2, 3).map_err(|e| e.to_string())?
    );
    assert_eq!(sept.unit().chinese_name(), "三十二分音符");
    assert_eq!(non.unit().chinese_name(), "六十四分音符");
    assert_eq!(NoteValueUnit::Whole.chinese_name(), "全音符");
    assert_eq!(NoteValueUnit::Half.chinese_name(), "二分音符");
    assert_eq!(NoteValueUnit::Quarter.chinese_name(), "四分音符");
    assert_eq!(NoteValueUnit::Sixteenth.chinese_name(), "十六分音符");

    let composed = compose_ratios(&[triplet, quint]).map_err(|e| e.to_string())?;
    assert_eq!(
        composed,
        RationalDuration::new(8, 15).map_err(|e| e.to_string())?
    );

    let sounding = triplet.actual_sounding_span().map_err(|e| e.to_string())?;
    assert_eq!(sounding, NoteValueUnit::Quarter.whole_fraction());

    assert_eq!(format_tuplet_label(&triplet, TupletLabelStyle::None), "");
    assert_eq!(format_tuplet_label(&triplet, TupletLabelStyle::Number), "3");
    assert_eq!(
        format_tuplet_label(&triplet, TupletLabelStyle::Ratio),
        "3:2"
    );
    assert_eq!(
        format_tuplet_label(&triplet, TupletLabelStyle::RatioWithUnit),
        "3:2(八分)"
    );

    let custom = TupletRatio::new(11, 8, NoteValueUnit::ThirtySecond).map_err(|e| e.to_string())?;
    assert_eq!(
        format_tuplet_label(&custom, TupletLabelStyle::RatioWithUnit),
        "11:8(三十二分)"
    );
    assert!(matches!(
        TupletRatio::new(1, 1, NoteValueUnit::Eighth),
        Err(TupletLayoutError::InvalidTupletRatio {
            actual: 1,
            normal: 1
        })
    ));
    assert!(matches!(
        TupletRatio::new(4, 4, NoteValueUnit::Eighth),
        Err(TupletLayoutError::InvalidTupletRatio {
            actual: 4,
            normal: 4
        })
    ));
    Ok(())
}

#[test]
fn bracket_visibility_auto_rules_cover_beam_rest_and_nesting() {
    let beamed_members = vec![
        make_member(
            1,
            0.0,
            2.0,
            5.0,
            StemDirection::Up,
            NoteValueUnit::Eighth,
            false,
            Some(10),
        ),
        make_member(
            2,
            2.0,
            2.5,
            5.3,
            StemDirection::Up,
            NoteValueUnit::Eighth,
            false,
            Some(10),
        ),
        make_member(
            3,
            4.0,
            3.0,
            5.6,
            StemDirection::Up,
            NoteValueUnit::Eighth,
            false,
            Some(10),
        ),
    ];
    let exact_beam = BeamSpanInfo {
        beam_group_id: 10,
        side: TupletPlacementSide::Above,
        start_x_ss: 0.0,
        start_y_ss: 5.0,
        end_x_ss: 4.0,
        end_y_ss: 5.6,
        thickness_ss: 0.5,
        extends_beyond_tuplet: false,
    };

    assert_eq!(
        decide_bracket_visibility(
            BracketVisibilityPolicy::Auto,
            &beamed_members,
            Some(&exact_beam),
            false
        ),
        (false, BracketVisibilityReason::ExactBeamMatchHidden)
    );
    assert_eq!(
        decide_bracket_visibility(
            BracketVisibilityPolicy::AlwaysShow,
            &beamed_members,
            Some(&exact_beam),
            false
        ),
        (true, BracketVisibilityReason::ForcedShow)
    );
    assert_eq!(
        decide_bracket_visibility(
            BracketVisibilityPolicy::AlwaysHide,
            &beamed_members,
            None,
            true
        ),
        (false, BracketVisibilityReason::ForcedHide)
    );
    assert_eq!(
        decide_bracket_visibility(
            BracketVisibilityPolicy::Auto,
            &beamed_members,
            Some(&exact_beam),
            true
        ),
        (true, BracketVisibilityReason::NestedOuterClarity)
    );

    let extended_beam = BeamSpanInfo {
        extends_beyond_tuplet: true,
        ..exact_beam
    };
    assert_eq!(
        decide_bracket_visibility(
            BracketVisibilityPolicy::Auto,
            &beamed_members,
            Some(&extended_beam),
            false
        ),
        (true, BracketVisibilityReason::BeamExtendsBeyondTuplet)
    );

    let mut with_rest = beamed_members.clone();
    with_rest[1].is_rest = true;
    assert_eq!(
        decide_bracket_visibility(
            BracketVisibilityPolicy::Auto,
            &with_rest,
            Some(&exact_beam),
            false
        ),
        (true, BracketVisibilityReason::RestPresent)
    );

    let mut split_beam = beamed_members;
    split_beam[2].beam_group_id = Some(11);
    assert_eq!(
        decide_bracket_visibility(
            BracketVisibilityPolicy::Auto,
            &split_beam,
            Some(&exact_beam),
            false
        ),
        (true, BracketVisibilityReason::UnbeamedOrSplitBeam)
    );
}

#[test]
fn placement_side_prefers_beam_side_voice_role_and_stem_direction() {
    let up_members = vec![
        make_member(
            1,
            0.0,
            1.0,
            4.5,
            StemDirection::Up,
            NoteValueUnit::Eighth,
            false,
            Some(7),
        ),
        make_member(
            2,
            2.0,
            1.5,
            4.8,
            StemDirection::Up,
            NoteValueUnit::Eighth,
            false,
            Some(7),
        ),
        make_member(
            3,
            4.0,
            2.0,
            5.1,
            StemDirection::Up,
            NoteValueUnit::Eighth,
            false,
            Some(7),
        ),
    ];
    let beam_below = BeamSpanInfo {
        beam_group_id: 7,
        side: TupletPlacementSide::Below,
        start_x_ss: 0.0,
        start_y_ss: -1.2,
        end_x_ss: 4.0,
        end_y_ss: -1.0,
        thickness_ss: 0.5,
        extends_beyond_tuplet: false,
    };

    assert_eq!(
        resolve_placement_side(
            PlacementPreference::Auto,
            VoiceRole::Single,
            &up_members,
            Some(&beam_below)
        ),
        (
            TupletPlacementSide::Below,
            PlacementReason::BeamSidePreferred
        )
    );
    assert_eq!(
        resolve_placement_side(
            PlacementPreference::ForceAbove,
            VoiceRole::Lower,
            &up_members,
            Some(&beam_below)
        ),
        (TupletPlacementSide::Above, PlacementReason::ForcedAbove)
    );
    assert_eq!(
        resolve_placement_side(
            PlacementPreference::ForceBelow,
            VoiceRole::Upper,
            &up_members,
            None
        ),
        (TupletPlacementSide::Below, PlacementReason::ForcedBelow)
    );
    assert_eq!(
        resolve_placement_side(
            PlacementPreference::Auto,
            VoiceRole::Upper,
            &up_members,
            Some(&beam_below)
        ),
        (TupletPlacementSide::Above, PlacementReason::VoiceRoleUpper)
    );
    assert_eq!(
        resolve_placement_side(
            PlacementPreference::Auto,
            VoiceRole::Lower,
            &up_members,
            None
        ),
        (TupletPlacementSide::Below, PlacementReason::VoiceRoleLower)
    );

    let down_members = vec![
        make_member(
            1,
            0.0,
            3.0,
            -0.5,
            StemDirection::Down,
            NoteValueUnit::Quarter,
            false,
            None,
        ),
        make_member(
            2,
            3.0,
            2.5,
            -1.0,
            StemDirection::Down,
            NoteValueUnit::Quarter,
            false,
            None,
        ),
        make_member(
            3,
            6.0,
            2.0,
            -1.5,
            StemDirection::Down,
            NoteValueUnit::Quarter,
            false,
            None,
        ),
    ];
    assert_eq!(
        resolve_placement_side(
            PlacementPreference::Auto,
            VoiceRole::Single,
            &down_members,
            None
        ),
        (TupletPlacementSide::Below, PlacementReason::StemTipSide)
    );

    let mixed_members = vec![
        make_member(
            1,
            0.0,
            1.0,
            4.5,
            StemDirection::Up,
            NoteValueUnit::Quarter,
            false,
            None,
        ),
        make_member(
            2,
            3.0,
            3.0,
            -0.5,
            StemDirection::Down,
            NoteValueUnit::Quarter,
            false,
            None,
        ),
        make_member(
            3,
            6.0,
            2.0,
            2.0,
            StemDirection::None,
            NoteValueUnit::Quarter,
            true,
            None,
        ),
    ];
    assert_eq!(
        resolve_placement_side(
            PlacementPreference::Auto,
            VoiceRole::Single,
            &mixed_members,
            None
        ),
        (
            TupletPlacementSide::Above,
            PlacementReason::MixedStemDefaultAbove
        )
    );
}

#[test]
fn bracket_slope_clamping_and_concave_contour_flattening() -> Result<(), String> {
    let config = TupletLayoutConfig::default();
    assert!((TupletLayoutConfig::default_max_bracket_slope() - 0.25).abs() < 1e-9);
    assert!((TupletLayoutConfig::default_nested_layer_spacing_ss() - 1.1).abs() < 1e-9);

    let steep_input = TupletNodeInput {
        id: 1,
        parent_id: None,
        ratio: TupletRatio::triplet(NoteValueUnit::Quarter),
        members: vec![
            make_member(
                1,
                0.0,
                1.0,
                4.0,
                StemDirection::Up,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
            make_member(
                2,
                2.0,
                3.0,
                6.5,
                StemDirection::Up,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
            make_member(
                3,
                4.0,
                5.5,
                9.5,
                StemDirection::Up,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
        ],
        beam: None,
        voice_role: VoiceRole::Single,
        placement_preference: PlacementPreference::Auto,
        bracket_policy: BracketVisibilityPolicy::Auto,
        label_style: TupletLabelStyle::Number,
        extra_obstacles: Vec::new(),
    };
    let steep_res = layout_single_tuplet(&steep_input, &config).map_err(|e| e.to_string())?;
    assert!(steep_res.bracket.visible);
    assert!(steep_res.bracket.slope_clamped);
    assert!(steep_res.bracket.slope.abs() <= config.max_bracket_slope + 1e-6);
    assert!(
        (steep_res.bracket.end_y_ss - steep_res.bracket.start_y_ss).abs()
            <= config.max_bracket_rise_ss + 1e-6
    );
    assert!(steep_res.bracket.left_arm.is_some());
    assert!(steep_res.bracket.right_arm.is_some());
    assert!(steep_res.bracket.hook_start_tip_y_ss < steep_res.bracket.start_y_ss);

    let concave_input = TupletNodeInput {
        id: 2,
        parent_id: None,
        ratio: TupletRatio::triplet(NoteValueUnit::Quarter),
        members: vec![
            make_member(
                1,
                0.0,
                1.5,
                4.5,
                StemDirection::Up,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
            make_member(
                2,
                3.0,
                5.0,
                8.5,
                StemDirection::Up,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
            make_member(
                3,
                6.0,
                2.5,
                5.5,
                StemDirection::Up,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
        ],
        beam: None,
        voice_role: VoiceRole::Single,
        placement_preference: PlacementPreference::Auto,
        bracket_policy: BracketVisibilityPolicy::Auto,
        label_style: TupletLabelStyle::Ratio,
        extra_obstacles: Vec::new(),
    };
    let concave_res = layout_single_tuplet(&concave_input, &config).map_err(|e| e.to_string())?;
    assert!(concave_res.bracket.concave_flattened);
    assert!(concave_res.bracket.slope.abs() < 1e-9);
    assert!(concave_res.bracket.y_at_x(3.0) >= 8.9 + config.min_obstacle_clearance_ss - 1e-5);
    Ok(())
}

#[test]
fn beam_same_side_avoidance_and_label_collision_resolution() -> Result<(), String> {
    let config = TupletLayoutConfig::default();
    let beam = BeamSpanInfo {
        beam_group_id: 20,
        side: TupletPlacementSide::Above,
        start_x_ss: 0.0,
        start_y_ss: 5.5,
        end_x_ss: 6.0,
        end_y_ss: 6.1,
        thickness_ss: 0.6,
        extends_beyond_tuplet: false,
    };
    let blocking_articulation = ScoreObstacleBox {
        label: String::from("重音记号"),
        bounds: BoundingBox::new(2.6, 3.4, 5.6, 7.6),
    };

    let input = TupletNodeInput {
        id: 10,
        parent_id: None,
        ratio: TupletRatio::triplet(NoteValueUnit::Eighth),
        members: vec![
            make_member(
                1,
                0.0,
                1.5,
                5.0,
                StemDirection::Up,
                NoteValueUnit::Eighth,
                false,
                Some(20),
            ),
            make_member(
                2,
                3.0,
                2.0,
                5.2,
                StemDirection::Up,
                NoteValueUnit::Eighth,
                false,
                Some(20),
            ),
            make_member(
                3,
                6.0,
                2.2,
                5.4,
                StemDirection::Up,
                NoteValueUnit::Eighth,
                false,
                Some(20),
            ),
        ],
        beam: Some(beam),
        voice_role: VoiceRole::Single,
        placement_preference: PlacementPreference::Auto,
        bracket_policy: BracketVisibilityPolicy::Auto,
        label_style: TupletLabelStyle::Number,
        extra_obstacles: vec![blocking_articulation.clone()],
    };

    let res = layout_single_tuplet(&input, &config).map_err(|e| e.to_string())?;
    assert!(!res.bracket.visible);
    assert_eq!(res.placement_side, TupletPlacementSide::Above);
    assert!(res.label.visible);
    assert!(!res.label.bounds.intersects(blocking_articulation.bounds));
    assert!(res.label.bounds.min_y >= beam.outer_y_at_x(res.label.center_x_ss) - 0.05);
    assert_eq!(res.member_timings.len(), 3);
    assert_eq!(
        res.member_timings[2].onset_offset,
        RationalDuration::new(1, 6).map_err(|e| e.to_string())?
    );
    Ok(())
}

#[test]
fn narrow_span_moves_label_outside_bracket_to_prevent_arm_inversion() -> Result<(), String> {
    let config = TupletLayoutConfig::default();
    let input = TupletNodeInput {
        id: 30,
        parent_id: None,
        ratio: TupletRatio::quintuplet(NoteValueUnit::Sixteenth),
        members: vec![
            make_member(
                1,
                0.0,
                1.0,
                4.0,
                StemDirection::Up,
                NoteValueUnit::Sixteenth,
                false,
                None,
            ),
            make_member(
                2,
                0.3,
                1.2,
                4.1,
                StemDirection::Up,
                NoteValueUnit::Sixteenth,
                false,
                None,
            ),
            make_member(
                3,
                0.6,
                1.4,
                4.2,
                StemDirection::Up,
                NoteValueUnit::Sixteenth,
                false,
                None,
            ),
            make_member(
                4,
                0.9,
                1.3,
                4.1,
                StemDirection::Up,
                NoteValueUnit::Sixteenth,
                false,
                None,
            ),
            make_member(
                5,
                1.2,
                1.1,
                4.0,
                StemDirection::Up,
                NoteValueUnit::Sixteenth,
                false,
                None,
            ),
        ],
        beam: None,
        voice_role: VoiceRole::Single,
        placement_preference: PlacementPreference::ForceAbove,
        bracket_policy: BracketVisibilityPolicy::AlwaysShow,
        label_style: TupletLabelStyle::RatioWithUnit,
        extra_obstacles: Vec::new(),
    };

    let res = layout_single_tuplet(&input, &config).map_err(|e| e.to_string())?;
    assert!(res.bracket.visible);
    assert!(res.label.placed_outside_bracket);
    assert!(res.bracket.left_arm.is_some());
    assert!(res.bracket.right_arm.is_none());
    assert!(res.label.center_y_ss > res.bracket.y_at_x(res.label.center_x_ss));
    Ok(())
}

#[test]
fn nested_tuplet_hierarchy_stacks_layers_and_composes_effective_scales() -> Result<(), String> {
    let mut config = TupletLayoutConfig::default();
    config.strict_written_duration_check = false;

    let outer = TupletNodeInput {
        id: 100,
        parent_id: None,
        ratio: TupletRatio::triplet(NoteValueUnit::Quarter),
        members: vec![
            make_member(
                1,
                0.0,
                1.5,
                4.5,
                StemDirection::Up,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
            make_member(
                2,
                4.0,
                2.0,
                5.0,
                StemDirection::Up,
                NoteValueUnit::Eighth,
                false,
                Some(50),
            ),
            make_member(
                3,
                8.0,
                2.2,
                5.2,
                StemDirection::Up,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
        ],
        beam: None,
        voice_role: VoiceRole::Single,
        placement_preference: PlacementPreference::ForceAbove,
        bracket_policy: BracketVisibilityPolicy::Auto,
        label_style: TupletLabelStyle::Ratio,
        extra_obstacles: Vec::new(),
    };

    let inner = TupletNodeInput {
        id: 101,
        parent_id: Some(100),
        ratio: TupletRatio::quintuplet(NoteValueUnit::Sixteenth),
        members: vec![
            make_member(
                11,
                2.0,
                1.8,
                4.8,
                StemDirection::Up,
                NoteValueUnit::Sixteenth,
                false,
                Some(50),
            ),
            make_member(
                12,
                3.0,
                2.0,
                5.0,
                StemDirection::Up,
                NoteValueUnit::Sixteenth,
                false,
                Some(50),
            ),
            make_member(
                13,
                4.0,
                2.1,
                5.1,
                StemDirection::Up,
                NoteValueUnit::Sixteenth,
                false,
                Some(50),
            ),
            make_member(
                14,
                5.0,
                2.0,
                5.0,
                StemDirection::Up,
                NoteValueUnit::Sixteenth,
                false,
                Some(50),
            ),
            make_member(
                15,
                6.0,
                1.9,
                4.9,
                StemDirection::Up,
                NoteValueUnit::Sixteenth,
                false,
                Some(50),
            ),
        ],
        beam: Some(BeamSpanInfo {
            beam_group_id: 50,
            side: TupletPlacementSide::Above,
            start_x_ss: 2.0,
            start_y_ss: 5.0,
            end_x_ss: 6.0,
            end_y_ss: 5.1,
            thickness_ss: 0.4,
            extends_beyond_tuplet: false,
        }),
        voice_role: VoiceRole::Single,
        placement_preference: PlacementPreference::ForceAbove,
        bracket_policy: BracketVisibilityPolicy::AlwaysShow,
        label_style: TupletLabelStyle::Number,
        extra_obstacles: Vec::new(),
    };

    let hierarchy = layout_tuplet_hierarchy(&[outer, inner], &config).map_err(|e| e.to_string())?;
    assert_eq!(hierarchy.max_depth, 1);
    assert_eq!(hierarchy.nesting_depths.get(&100), Some(&0));
    assert_eq!(hierarchy.nesting_depths.get(&101), Some(&1));

    let inner_scale = hierarchy
        .effective_scales
        .get(&101)
        .copied()
        .ok_or_else(|| String::from("缺少内层连音符复合比率"))?;
    assert_eq!(
        inner_scale,
        RationalDuration::new(8, 15).map_err(|e| e.to_string())?
    );

    let outer_layout = hierarchy
        .layouts
        .get(&100)
        .ok_or_else(|| String::from("缺少外层连音符布局结果"))?;
    let inner_layout = hierarchy
        .layouts
        .get(&101)
        .ok_or_else(|| String::from("缺少内层连音符布局结果"))?;

    assert!(outer_layout.bracket.visible);
    assert_eq!(
        outer_layout.bracket.visibility_reason,
        BracketVisibilityReason::NestedOuterClarity
    );
    assert!(outer_layout.nested_layer_shift_ss > 0.0);
    assert!(
        outer_layout.bracket.y_at_x(4.0)
            >= inner_layout.overall_bounds.max_y + config.nested_layer_spacing_ss - 1e-5
    );
    assert!(
        !outer_layout
            .label
            .bounds
            .intersects(inner_layout.overall_bounds)
    );
    assert!(hierarchy.total_collision_shifts >= 1);
    Ok(())
}

#[test]
fn sibling_brackets_keep_minimum_horizontal_gap() -> Result<(), String> {
    let config = TupletLayoutConfig::default();
    let left_tuplet = TupletNodeInput {
        id: 201,
        parent_id: None,
        ratio: TupletRatio::triplet(NoteValueUnit::Quarter),
        members: vec![
            make_member(
                1,
                0.0,
                1.0,
                4.0,
                StemDirection::Up,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
            make_member(
                2,
                1.5,
                1.5,
                4.5,
                StemDirection::Up,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
            make_member(
                3,
                3.0,
                1.0,
                4.0,
                StemDirection::Up,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
        ],
        beam: None,
        voice_role: VoiceRole::Single,
        placement_preference: PlacementPreference::ForceAbove,
        bracket_policy: BracketVisibilityPolicy::AlwaysShow,
        label_style: TupletLabelStyle::Number,
        extra_obstacles: Vec::new(),
    };
    let right_tuplet = TupletNodeInput {
        id: 202,
        parent_id: None,
        ratio: TupletRatio::triplet(NoteValueUnit::Quarter),
        members: vec![
            make_member(
                4,
                3.5,
                1.0,
                4.0,
                StemDirection::Up,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
            make_member(
                5,
                5.0,
                1.5,
                4.5,
                StemDirection::Up,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
            make_member(
                6,
                6.5,
                1.0,
                4.0,
                StemDirection::Up,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
        ],
        beam: None,
        voice_role: VoiceRole::Single,
        placement_preference: PlacementPreference::ForceAbove,
        bracket_policy: BracketVisibilityPolicy::AlwaysShow,
        label_style: TupletLabelStyle::Number,
        extra_obstacles: Vec::new(),
    };

    let hierarchy = layout_tuplet_hierarchy(&[left_tuplet, right_tuplet], &config)
        .map_err(|e| e.to_string())?;
    let left_res = hierarchy
        .layouts
        .get(&201)
        .ok_or_else(|| String::from("缺少左侧兄弟连音符结果"))?;
    let right_res = hierarchy
        .layouts
        .get(&202)
        .ok_or_else(|| String::from("缺少右侧兄弟连音符结果"))?;
    assert!(right_res.bracket.start_x_ss >= left_res.bracket.end_x_ss - 1e-6);
    Ok(())
}

#[test]
fn below_placement_and_hidden_label_geometry_are_consistent() -> Result<(), String> {
    let config = TupletLayoutConfig::default();
    let input = TupletNodeInput {
        id: 300,
        parent_id: None,
        ratio: TupletRatio::triplet(NoteValueUnit::Quarter),
        members: vec![
            make_member(
                1,
                0.0,
                2.0,
                -1.5,
                StemDirection::Down,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
            make_member(
                2,
                2.5,
                1.5,
                -2.0,
                StemDirection::Down,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
            make_member(
                3,
                5.0,
                1.0,
                -2.5,
                StemDirection::Down,
                NoteValueUnit::Quarter,
                false,
                None,
            ),
        ],
        beam: None,
        voice_role: VoiceRole::Lower,
        placement_preference: PlacementPreference::Auto,
        bracket_policy: BracketVisibilityPolicy::AlwaysShow,
        label_style: TupletLabelStyle::None,
        extra_obstacles: Vec::new(),
    };

    let res = layout_single_tuplet(&input, &config).map_err(|e| e.to_string())?;
    assert_eq!(res.placement_side, TupletPlacementSide::Below);
    assert!(!res.label.visible);
    assert!(res.bracket.hook_start_tip_y_ss > res.bracket.start_y_ss);
    assert!(res.bracket.left_arm.is_some());
    assert!(res.bracket.right_arm.is_none());
    assert!(res.overall_bounds.max_y <= config.staff_bottom_y_ss + config.hook_length_ss);
    Ok(())
}

#[test]
fn hierarchy_and_input_validation_errors_are_simplified_chinese() {
    let mut bad_cfg = TupletLayoutConfig::default();
    bad_cfg.max_bracket_slope = f64::NAN;
    let err = bad_cfg.validate();
    assert!(matches!(
        err,
        Err(TupletLayoutError::NonFiniteMetric { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("非有限浮点数"));
    }

    let mut zero_depth_cfg = TupletLayoutConfig::default();
    zero_depth_cfg.max_nesting_depth = 0;
    assert!(matches!(
        zero_depth_cfg.validate(),
        Err(TupletLayoutError::InvalidConfigValue { .. })
    ));

    let cfg = TupletLayoutConfig::default();
    let empty_node = TupletNodeInput {
        id: 1,
        parent_id: None,
        ratio: TupletRatio::triplet(NoteValueUnit::Eighth),
        members: Vec::new(),
        beam: None,
        voice_role: VoiceRole::Single,
        placement_preference: PlacementPreference::Auto,
        bracket_policy: BracketVisibilityPolicy::Auto,
        label_style: TupletLabelStyle::Number,
        extra_obstacles: Vec::new(),
    };
    assert!(matches!(
        layout_single_tuplet(&empty_node, &cfg),
        Err(TupletLayoutError::EmptyTupletMembers { tuplet_id: 1 })
    ));

    let mismatch_node = TupletNodeInput {
        id: 2,
        parent_id: None,
        ratio: TupletRatio::triplet(NoteValueUnit::Eighth),
        members: vec![
            make_member(
                1,
                0.0,
                2.0,
                5.0,
                StemDirection::Up,
                NoteValueUnit::Eighth,
                false,
                None,
            ),
            make_member(
                2,
                2.0,
                2.0,
                5.0,
                StemDirection::Up,
                NoteValueUnit::Eighth,
                false,
                None,
            ),
        ],
        beam: None,
        voice_role: VoiceRole::Single,
        placement_preference: PlacementPreference::Auto,
        bracket_policy: BracketVisibilityPolicy::Auto,
        label_style: TupletLabelStyle::Number,
        extra_obstacles: Vec::new(),
    };
    let mismatch_err = layout_single_tuplet(&mismatch_node, &cfg);
    assert!(matches!(
        mismatch_err,
        Err(TupletLayoutError::WrittenDurationMismatch { tuplet_id: 2, .. })
    ));

    let mut non_strict_cfg = TupletLayoutConfig::default();
    non_strict_cfg.strict_written_duration_check = false;

    let cyclic_a = TupletNodeInput {
        id: 10,
        parent_id: Some(11),
        ratio: TupletRatio::triplet(NoteValueUnit::Eighth),
        members: vec![
            make_member(
                1,
                0.0,
                2.0,
                5.0,
                StemDirection::Up,
                NoteValueUnit::Eighth,
                false,
                None,
            ),
            make_member(
                2,
                2.0,
                2.0,
                5.0,
                StemDirection::Up,
                NoteValueUnit::Eighth,
                false,
                None,
            ),
        ],
        beam: None,
        voice_role: VoiceRole::Single,
        placement_preference: PlacementPreference::Auto,
        bracket_policy: BracketVisibilityPolicy::Auto,
        label_style: TupletLabelStyle::Number,
        extra_obstacles: Vec::new(),
    };
    let cyclic_b = TupletNodeInput {
        id: 11,
        parent_id: Some(10),
        ..cyclic_a.clone()
    };
    assert!(matches!(
        layout_tuplet_hierarchy(&[cyclic_a.clone(), cyclic_b], &non_strict_cfg),
        Err(TupletLayoutError::CyclicNesting { .. })
    ));

    let dup_a = TupletNodeInput {
        id: 10,
        parent_id: None,
        ..cyclic_a.clone()
    };
    assert!(matches!(
        layout_tuplet_hierarchy(&[dup_a.clone(), dup_a], &non_strict_cfg),
        Err(TupletLayoutError::DuplicateTupletId { tuplet_id: 10 })
    ));

    let missing_parent = TupletNodeInput {
        id: 12,
        parent_id: Some(999),
        ..cyclic_a.clone()
    };
    assert!(matches!(
        layout_tuplet_hierarchy(&[missing_parent], &non_strict_cfg),
        Err(TupletLayoutError::MissingParentTuplet {
            tuplet_id: 12,
            parent_id: 999
        })
    ));

    let parent_span = TupletNodeInput {
        id: 20,
        parent_id: None,
        ratio: TupletRatio::triplet(NoteValueUnit::Eighth),
        members: vec![
            make_member(
                1,
                1.0,
                2.0,
                5.0,
                StemDirection::Up,
                NoteValueUnit::Eighth,
                false,
                None,
            ),
            make_member(
                2,
                3.0,
                2.0,
                5.0,
                StemDirection::Up,
                NoteValueUnit::Eighth,
                false,
                None,
            ),
        ],
        beam: None,
        voice_role: VoiceRole::Single,
        placement_preference: PlacementPreference::Auto,
        bracket_policy: BracketVisibilityPolicy::Auto,
        label_style: TupletLabelStyle::Number,
        extra_obstacles: Vec::new(),
    };
    let child_overflow = TupletNodeInput {
        id: 21,
        parent_id: Some(20),
        ratio: TupletRatio::triplet(NoteValueUnit::Sixteenth),
        members: vec![
            make_member(
                3,
                0.0,
                2.0,
                5.0,
                StemDirection::Up,
                NoteValueUnit::Sixteenth,
                false,
                None,
            ),
            make_member(
                4,
                4.0,
                2.0,
                5.0,
                StemDirection::Up,
                NoteValueUnit::Sixteenth,
                false,
                None,
            ),
        ],
        beam: None,
        voice_role: VoiceRole::Single,
        placement_preference: PlacementPreference::Auto,
        bracket_policy: BracketVisibilityPolicy::Auto,
        label_style: TupletLabelStyle::Number,
        extra_obstacles: Vec::new(),
    };
    assert!(matches!(
        layout_tuplet_hierarchy(&[parent_span, child_overflow], &non_strict_cfg),
        Err(TupletLayoutError::ChildExceedsParentSpan {
            child_id: 21,
            parent_id: 20
        })
    ));
}
