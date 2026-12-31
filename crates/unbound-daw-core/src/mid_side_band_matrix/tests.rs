use super::*;

#[test]
fn default_four_band_matrix_is_valid() -> Result<(), MidSideMatrixError> {
    let state = default_four_band_matrix(42);
    validate_matrix_state(&state)?;
    assert_eq!(state.schema_version, MID_SIDE_BAND_MATRIX_SCHEMA_VERSION);
    assert_eq!(state.slot_a_bands.len(), DEFAULT_BAND_COUNT);
    assert_eq!(state.slot_b_bands.len(), DEFAULT_BAND_COUNT);
    assert_eq!(state.slot_a_routes.len(), StemLane::ALL.len());
    assert_eq!(state.active_slot, AuditionSlot::SlotA);
    Ok(())
}

#[test]
fn ms_encode_decode_roundtrip_is_lossless() {
    let samples = [
        (0.0_f32, 0.0_f32),
        (0.8, -0.35),
        (-1.0, 1.0),
        (0.25, 0.25),
        (0.123_456, 0.654_321),
    ];
    for (left, right) in samples {
        let (mid, side) = encode_ms(left, right);
        let (rec_l, rec_r) = decode_ms(mid, side);
        assert!((rec_l - left).abs() <= 1.0e-6);
        assert!((rec_r - right).abs() <= 1.0e-6);
    }
}

#[test]
fn sanitize_sample_flushes_non_finite_and_denormal() {
    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(1.0e-30), 0.0);
    assert_eq!(sanitize_sample(-5.0e-25), 0.0);
    assert_eq!(sanitize_sample(0.5), 0.5);
}

#[test]
fn band_effective_gains_respect_mute_solo_and_width() {
    let mut bands = default_four_band_configs();
    bands[0].stereo_width = 0.0;
    bands[1].mid_gain_db = 0.0;
    bands[1].side_gain_db = 0.0;
    bands[1].stereo_width = 1.5;

    let g0 = band_effective_gains(&bands, 1);
    assert_eq!(g0, Some((1.0, 0.0)));
    let g1 = band_effective_gains(&bands, 2);
    assert_eq!(g1, Some((1.0, 1.5)));

    bands[1].side_solo = true;
    assert_eq!(band_effective_gains(&bands, 1), Some((0.0, 0.0)));
    assert_eq!(band_effective_gains(&bands, 2), Some((0.0, 1.5)));

    bands[1].side_muted = true;
    assert_eq!(band_effective_gains(&bands, 2), Some((0.0, 0.0)));
}

#[test]
fn band_phase_invert_flips_side_polarity() {
    let mut bands = default_four_band_configs();
    bands[2].stereo_width = 1.0;
    bands[2].side_phase_invert = true;
    let (out_l, out_r) = process_band_ms_sample(&bands, 3, 0.8, 0.2);
    assert!((out_l - 0.2).abs() <= 1.0e-6);
    assert!((out_r - 0.8).abs() <= 1.0e-6);
}

#[test]
fn reject_overlapping_and_out_of_range_bands() {
    let mut bands = default_four_band_configs();
    bands[1].low_hz = 100.0;
    assert_eq!(
        validate_bands(&bands),
        Err(MidSideMatrixError::OverlappingBandRange {
            prev_id: 1,
            next_id: 2,
        })
    );

    let mut bad_freq = default_four_band_configs();
    bad_freq[0].low_hz = 5.0;
    assert_eq!(
        validate_band_config(&bad_freq[0]),
        Err(MidSideMatrixError::InvalidBandFrequencyRange { band_id: 1 })
    );

    let mut bad_gain = default_four_band_configs();
    bad_gain[0].mid_gain_db = f32::NAN;
    assert!(matches!(
        validate_band_config(&bad_gain[0]),
        Err(MidSideMatrixError::InvalidGainDb { .. })
    ));

    let mut bad_width = default_four_band_configs();
    bad_width[0].stereo_width = 3.5;
    assert!(matches!(
        validate_band_config(&bad_width[0]),
        Err(MidSideMatrixError::InvalidStereoWidth { .. })
    ));
}

#[test]
fn reject_too_many_bands() {
    let mut bands = Vec::new();
    for i in 0..=MAX_BAND_COUNT {
        let low = 20.0 + (i as f32) * 1000.0;
        let high = low + 900.0;
        bands.push(MatrixBandConfig {
            band_id: (i as u32) + 1,
            label: format!("频段{}", i + 1),
            low_hz: low,
            high_hz: high,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            stereo_width: 1.0,
            mid_pan: 0.0,
            side_pan: 0.0,
            side_phase_deg: 0.0,
            side_phase_invert: false,
            mid_muted: false,
            side_muted: false,
            mid_solo: false,
            side_solo: false,
            enabled: true,
        });
    }
    assert_eq!(
        validate_bands(&bands),
        Err(MidSideMatrixError::TooManyBands(MAX_BAND_COUNT + 1))
    );
}

#[test]
fn route_matrix_aggregates_and_respects_bypass_and_solo() -> Result<(), MidSideMatrixError> {
    let mut state = default_four_band_matrix(7);
    upsert_route(
        &mut state,
        StemRouteRule {
            route_id: 100,
            source_lane: StemLane::HarmonicMid,
            band_id: Some(2),
            destination: RouteDestination::SubBus(1),
            send_gain_db: 0.0,
            pan: -0.2,
            muted: false,
            solo: false,
            phase_invert: false,
            enabled: true,
        },
    )?;

    let matrix = route_matrix_for_lane(&state, StemLane::HarmonicMid);
    assert_eq!(matrix.len(), 2);
    assert_eq!(matrix[0].0, RouteDestination::Master);
    assert_eq!(matrix[1].0, RouteDestination::SubBus(1));

    switch_audition_slot(&mut state, AuditionSlot::BypassDry);
    let bypass = route_matrix_for_lane(&state, StemLane::HarmonicMid);
    assert_eq!(bypass, vec![(RouteDestination::Master, 1.0)]);

    switch_audition_slot(&mut state, AuditionSlot::SlotA);
    upsert_route(
        &mut state,
        StemRouteRule {
            route_id: 101,
            source_lane: StemLane::HarmonicMid,
            band_id: Some(3),
            destination: RouteDestination::DirectStemOut(2),
            send_gain_db: 0.0,
            pan: 0.0,
            muted: false,
            solo: true,
            phase_invert: false,
            enabled: true,
        },
    )?;
    assert_eq!(route_effective_gain(&state.slot_a_routes, 100), Some(0.0));
    assert_eq!(route_effective_gain(&state.slot_a_routes, 101), Some(1.0));
    Ok(())
}

#[test]
fn cannot_remove_band_referenced_by_route() -> Result<(), MidSideMatrixError> {
    let mut state = default_four_band_matrix(9);
    upsert_route(
        &mut state,
        StemRouteRule {
            route_id: 55,
            source_lane: StemLane::PercussiveSide,
            band_id: Some(4),
            destination: RouteDestination::SidechainSend(1),
            send_gain_db: -6.0,
            pan: 0.0,
            muted: false,
            solo: false,
            phase_invert: false,
            enabled: true,
        },
    )?;
    assert_eq!(
        remove_band(&mut state, 4),
        Err(MidSideMatrixError::BandReferencedByRoute {
            band_id: 4,
            route_id: 55,
        })
    );
    remove_route(&mut state, 55)?;
    remove_band(&mut state, 4)?;
    assert_eq!(state.slot_a_bands.len(), 3);
    Ok(())
}

#[test]
fn ab_slot_copy_and_swap_work_independently() -> Result<(), MidSideMatrixError> {
    let mut state = default_four_band_matrix(11);
    let mut modified = state.slot_a_bands[0].clone();
    modified.mid_gain_db = -6.0;
    upsert_band(&mut state, modified)?;

    assert_eq!(state.slot_a_bands[0].mid_gain_db, -6.0);
    assert_eq!(state.slot_b_bands[0].mid_gain_db, 0.0);

    swap_ab_slots(&mut state);
    assert_eq!(state.slot_a_bands[0].mid_gain_db, 0.0);
    assert_eq!(state.slot_b_bands[0].mid_gain_db, -6.0);

    copy_slot_a_to_b(&mut state);
    assert_eq!(state.slot_b_bands[0].mid_gain_db, 0.0);
    Ok(())
}

#[test]
fn undo_redo_and_rollback_preserve_state() -> Result<(), MidSideMatrixError> {
    let mut state = default_four_band_matrix(13);
    let initial_digest = compute_state_fnv1a64(&state)?;

    let mut b1 = state.slot_a_bands[0].clone();
    b1.mid_gain_db = 3.0;
    upsert_band(&mut state, b1)?;
    let mid_digest = compute_state_fnv1a64(&state)?;

    let mut b2 = state.slot_a_bands[1].clone();
    b2.side_gain_db = -4.5;
    upsert_band(&mut state, b2)?;
    let final_digest = compute_state_fnv1a64(&state)?;

    assert_ne!(initial_digest, mid_digest);
    assert_ne!(mid_digest, final_digest);

    undo_matrix_edit(&mut state)?;
    assert_eq!(compute_state_fnv1a64(&state)?, mid_digest);

    redo_matrix_edit(&mut state)?;
    assert_eq!(compute_state_fnv1a64(&state)?, final_digest);

    rollback_to_snapshot(&mut state, 1)?;
    assert_eq!(compute_state_fnv1a64(&state)?, initial_digest);
    assert!(state.undo_stack.is_empty());
    assert!(state.redo_stack.is_empty());
    Ok(())
}

#[test]
fn undo_stack_is_bounded_fifo() -> Result<(), MidSideMatrixError> {
    let mut state = default_four_band_matrix(17);
    for step in 0..45_u32 {
        let mut band = state.slot_a_bands[0].clone();
        band.mid_gain_db = -10.0 + (step as f32) * 0.25;
        upsert_band(&mut state, band)?;
    }
    assert_eq!(state.undo_stack.len(), MAX_ROUTING_SNAPSHOTS);
    assert_eq!(state.undo_stack[0].snapshot_id, 14);
    Ok(())
}

#[test]
fn codec_roundtrip_and_tamper_detection() -> Result<(), MidSideMatrixError> {
    let mut state = default_four_band_matrix(99);
    let mut band = state.slot_a_bands[2].clone();
    band.label = "人声核心频段".to_string();
    band.side_gain_db = 2.5;
    band.side_phase_invert = true;
    upsert_band(&mut state, band)?;
    upsert_route(
        &mut state,
        StemRouteRule {
            route_id: 201,
            source_lane: StemLane::ResidualSide,
            band_id: Some(3),
            destination: RouteDestination::DirectStemOut(4),
            send_gain_db: -3.0,
            pan: 0.4,
            muted: false,
            solo: false,
            phase_invert: true,
            enabled: true,
        },
    )?;

    let encoded = encode_matrix_state(&state)?;
    let decoded = decode_matrix_state(&encoded)?;
    assert_eq!(decoded.matrix_id, state.matrix_id);
    assert_eq!(decoded.slot_a_bands, state.slot_a_bands);
    assert_eq!(decoded.slot_b_bands, state.slot_b_bands);
    assert_eq!(decoded.slot_a_routes, state.slot_a_routes);
    assert_eq!(decoded.slot_b_routes, state.slot_b_routes);
    assert_eq!(
        compute_state_fnv1a64(&decoded)?,
        compute_state_fnv1a64(&state)?
    );

    let tampered = encoded.replace("MS_MATRIX_V1|1|", "MS_MATRIX_V1|2|");
    assert!(matches!(
        decode_matrix_state(&tampered),
        Err(MidSideMatrixError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn ui_copy_catalog_and_errors_are_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.trim().is_empty());
        assert!(
            value
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
    let err = MidSideMatrixError::UnsupportedSchemaVersion(9);
    assert!(err.to_string().contains("不支持"));
    assert_eq!(StemLane::HarmonicMid.label_zh(), "谐波 · 中置");
    assert_eq!(MsChannel::Side.label_zh(), "侧边通道");
    assert_eq!(AuditionSlot::BypassDry.label_zh(), "原始干声");
}
