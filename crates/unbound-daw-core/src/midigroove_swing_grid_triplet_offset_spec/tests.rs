use super::{
    SwingGridDivision, SwingOffsetError, SwingOffsetEvent, SwingQuantizeParams,
    TripletAlignmentMode, apply_strength_blend, canonical_triplet_target_tick,
    compute_even_subbeat_offset_ticks, nearest_grid_position, normalize_swing_percent_from_ratio,
    quantize_batch, quantize_single_event,
};

#[test]
fn division_step_and_pair_ticks_at_960_ppq() {
    assert_eq!(SwingGridDivision::Quarter.base_step_ticks(960), Ok(960));
    assert_eq!(SwingGridDivision::Eighth.base_step_ticks(960), Ok(480));
    assert_eq!(SwingGridDivision::Sixteenth.base_step_ticks(960), Ok(240));
    assert_eq!(
        SwingGridDivision::ThirtySecond.base_step_ticks(960),
        Ok(120)
    );
    assert_eq!(
        SwingGridDivision::EighthTriplet.base_step_ticks(960),
        Ok(320)
    );
    assert_eq!(
        SwingGridDivision::SixteenthTriplet.base_step_ticks(960),
        Ok(160)
    );
    assert_eq!(SwingGridDivision::Eighth.pair_span_ticks(960), Ok(960));
    assert_eq!(SwingGridDivision::Sixteenth.pair_span_ticks(960), Ok(480));
}

#[test]
fn validation_rejects_out_of_range_parameters() {
    let mut params = SwingQuantizeParams::default_sixteenth();
    params.swing_bp = 4_999;
    let err = params.validate();
    assert_eq!(
        err,
        Err(SwingOffsetError::SwingPercentOutOfRange {
            actual_bp: 4_999,
            min_bp: 5_000,
            max_bp: 7_500,
        })
    );
    assert!(
        err.err()
            .is_some_and(|e| e.to_string().contains("摇摆比例超出允许范围"))
    );

    params.swing_bp = 7_501;
    assert!(matches!(
        params.validate(),
        Err(SwingOffsetError::SwingPercentOutOfRange { .. })
    ));

    params.swing_bp = 6_000;
    params.strength_bp = 10_001;
    assert!(matches!(
        params.validate(),
        Err(SwingOffsetError::StrengthOutOfRange { .. })
    ));

    params.strength_bp = 5_000;
    params.triplet_tolerance_ticks = 481;
    assert!(matches!(
        params.validate(),
        Err(SwingOffsetError::ToleranceOutOfRange { .. })
    ));

    params.triplet_tolerance_ticks = 0;
    params.ppq = 0;
    assert_eq!(
        params.validate(),
        Err(SwingOffsetError::InvalidPpq { actual: 0 })
    );
}

#[test]
fn triplet_division_conflict_with_straight_swing() {
    let params = SwingQuantizeParams {
        ppq: 960,
        division: SwingGridDivision::EighthTriplet,
        swing_bp: 6_000,
        strength_bp: 10_000,
        triplet_mode: TripletAlignmentMode::PreserveStraight,
        triplet_tolerance_ticks: 0,
    };
    assert_eq!(
        params.validate(),
        Err(SwingOffsetError::TripletConflictWithStraightSwing {
            swing_bp: 6_000,
            division: SwingGridDivision::EighthTriplet,
        })
    );
}

#[test]
fn unsupported_ppq_for_division_is_reported() {
    assert_eq!(
        SwingGridDivision::EighthTriplet.base_step_ticks(500),
        Err(SwingOffsetError::UnsupportedPpqForDivision {
            ppq: 500,
            division: SwingGridDivision::EighthTriplet,
        })
    );
    assert_eq!(
        SwingGridDivision::ThirtySecond.base_step_ticks(100),
        Err(SwingOffsetError::UnsupportedPpqForDivision {
            ppq: 100,
            division: SwingGridDivision::ThirtySecond,
        })
    );
}

#[test]
fn normalize_swing_ratio_handles_triplet_and_bounds() {
    assert_eq!(normalize_swing_percent_from_ratio(1, 2), Ok(5_000));
    assert_eq!(normalize_swing_percent_from_ratio(2, 3), Ok(6_667));
    assert_eq!(normalize_swing_percent_from_ratio(3, 4), Ok(7_500));
    assert_eq!(
        normalize_swing_percent_from_ratio(2, 0),
        Err(SwingOffsetError::InvalidSwingRatio {
            numerator: 2,
            denominator: 0,
        })
    );
    assert!(matches!(
        normalize_swing_percent_from_ratio(4, 5),
        Err(SwingOffsetError::SwingPercentOutOfRange { .. })
    ));
}

#[test]
fn even_subbeat_offset_matches_straight_triplet_and_max_swing() {
    let mut params = SwingQuantizeParams::default_sixteenth();
    assert_eq!(compute_even_subbeat_offset_ticks(&params), Ok((0, false)));

    params.swing_bp = 6_667;
    assert_eq!(compute_even_subbeat_offset_ticks(&params), Ok((80, false)));

    params.swing_bp = 7_500;
    assert_eq!(compute_even_subbeat_offset_ticks(&params), Ok((120, false)));

    let triplet = SwingQuantizeParams::classic_triplet_eighth();
    assert_eq!(compute_even_subbeat_offset_ticks(&triplet), Ok((160, true)));
}

#[test]
fn hybrid_blend_snaps_to_triplet_only_within_tolerance() {
    let within = SwingQuantizeParams {
        ppq: 960,
        division: SwingGridDivision::Eighth,
        swing_bp: 6_600,
        strength_bp: 10_000,
        triplet_mode: TripletAlignmentMode::HybridBlend,
        triplet_tolerance_ticks: 10,
    };
    assert_eq!(compute_even_subbeat_offset_ticks(&within), Ok((160, true)));

    let outside = SwingQuantizeParams {
        triplet_tolerance_ticks: 2,
        ..within
    };
    assert_eq!(
        compute_even_subbeat_offset_ticks(&outside),
        Ok((154, false))
    );
}

#[test]
fn canonical_triplet_target_and_nearest_grid_positions() {
    assert_eq!(
        canonical_triplet_target_tick(0, SwingGridDivision::Eighth, 960),
        Ok(640)
    );
    assert_eq!(
        canonical_triplet_target_tick(960, SwingGridDivision::Sixteenth, 960),
        Ok(1_280)
    );
    assert_eq!(
        canonical_triplet_target_tick(0, SwingGridDivision::EighthTriplet, 960),
        Ok(320)
    );
    assert_eq!(nearest_grid_position(120, 240), (240, 1));
    assert_eq!(nearest_grid_position(119, 240), (0, 0));
}

#[test]
fn strength_blend_interpolates_positively_and_negatively() {
    assert_eq!(apply_strength_blend(240, 360, 0), Ok((240, 0)));
    assert_eq!(apply_strength_blend(240, 360, 5_000), Ok((300, 60)));
    assert_eq!(apply_strength_blend(240, 360, 10_000), Ok((360, 120)));
    assert_eq!(apply_strength_blend(360, 240, 5_000), Ok((300, -60)));
}

#[test]
fn single_event_quantizes_only_even_offbeat_slots() {
    let params = SwingQuantizeParams {
        ppq: 960,
        division: SwingGridDivision::Sixteenth,
        swing_bp: 7_500,
        strength_bp: 5_000,
        triplet_mode: TripletAlignmentMode::PreserveStraight,
        triplet_tolerance_ticks: 0,
    };
    let onbeat = quantize_single_event(
        SwingOffsetEvent {
            event_id: 1,
            raw_tick: 0,
            velocity: 100,
        },
        &params,
    );
    assert_eq!(
        onbeat.map(|r| (
            r.is_offbeat_even_slot,
            r.raw_swing_offset_ticks,
            r.quantized_tick
        )),
        Ok((false, 0, 0))
    );

    let offbeat = quantize_single_event(
        SwingOffsetEvent {
            event_id: 2,
            raw_tick: 240,
            velocity: 96,
        },
        &params,
    );
    assert_eq!(
        offbeat.map(|r| (
            r.is_offbeat_even_slot,
            r.raw_swing_offset_ticks,
            r.applied_delta_ticks,
            r.quantized_tick
        )),
        Ok((true, 120, 60, 300))
    );
}

#[test]
fn batch_quantize_aggregates_histogram_and_rejects_duplicates() {
    let params = SwingQuantizeParams::classic_triplet_eighth();
    let events = [
        SwingOffsetEvent {
            event_id: 10,
            raw_tick: 0,
            velocity: 110,
        },
        SwingOffsetEvent {
            event_id: 11,
            raw_tick: 480,
            velocity: 90,
        },
        SwingOffsetEvent {
            event_id: 12,
            raw_tick: 1_440,
            velocity: 85,
        },
    ];
    let report = quantize_batch(&events, &params);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.offbeat_count, 2);
        assert_eq!(r.triplet_aligned_count, 2);
        assert_eq!(r.max_abs_delta_ticks, 160);
        assert_eq!(r.aligned_event_ids.len(), 2);
        assert_eq!(r.by_subbeat_histogram.get(&0).copied(), Some(1));
        assert_eq!(r.by_subbeat_histogram.get(&1).copied(), Some(1));
        assert_eq!(r.by_subbeat_histogram.get(&3).copied(), Some(1));
    }

    let dup_events = [
        SwingOffsetEvent {
            event_id: 42,
            raw_tick: 0,
            velocity: 100,
        },
        SwingOffsetEvent {
            event_id: 42,
            raw_tick: 480,
            velocity: 100,
        },
    ];
    assert_eq!(
        quantize_batch(&dup_events, &params),
        Err(SwingOffsetError::DuplicateEventId { event_id: 42 })
    );
}
