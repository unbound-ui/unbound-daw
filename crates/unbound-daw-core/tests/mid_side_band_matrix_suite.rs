#[path = "../src/mid_side_band_matrix/mod.rs"]
mod mid_side_band_matrix;

use std::collections::BTreeSet;

use mid_side_band_matrix::{
    AuditionSlot, DEFAULT_BAND_COUNT, MAX_BAND_COUNT, MAX_FREQ_HZ, MAX_GAIN_DB, MAX_PAN,
    MAX_PHASE_OFFSET_DEG, MAX_ROUTING_SNAPSHOTS, MAX_STEM_ROUTES, MAX_STEREO_WIDTH,
    MID_SIDE_BAND_MATRIX_EXTRA_FIELD_KEY, MID_SIDE_BAND_MATRIX_SCHEMA_VERSION, MIN_FREQ_HZ,
    MIN_GAIN_DB, MIN_PAN, MIN_PHASE_OFFSET_DEG, MIN_STEREO_WIDTH, MatrixBandConfig, MatrixSnapshot,
    MidSideBandMatrixState, MidSideMatrixError, MsChannel, RouteDestination, StemLane,
    StemRouteRule, UI_COPY_CATALOG, active_bands, active_routes, any_band_solo_active,
    band_effective_gains, canonical_state_digest_bytes, compute_state_fnv1a64, copy_slot_a_to_b,
    db_to_linear, decode_matrix_state, decode_ms, default_four_band_configs,
    default_four_band_matrix, default_stem_routes, encode_matrix_state, encode_ms, fnv1a_64_bytes,
    process_band_ms_sample, redo_matrix_edit, remove_band, remove_route, rollback_to_snapshot,
    route_effective_gain, route_matrix_for_lane, sanitize_sample, swap_ab_slots,
    switch_audition_slot, undo_matrix_edit, upsert_band, upsert_route, validate_band_config,
    validate_bands, validate_matrix_state, validate_route_rule, validate_routes,
};

fn sign_payload(body: &str) -> String {
    let checksum = fnv1a_64_bytes(body.as_bytes());
    format!("{body}CHK|{checksum:016x}\n")
}

fn make_band(band_id: u32, label: &str, low_hz: f32, high_hz: f32) -> MatrixBandConfig {
    MatrixBandConfig {
        band_id,
        label: label.to_string(),
        low_hz,
        high_hz,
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
    }
}

fn make_route(
    route_id: u32,
    source_lane: StemLane,
    band_id: Option<u32>,
    destination: RouteDestination,
) -> StemRouteRule {
    StemRouteRule {
        route_id,
        source_lane,
        band_id,
        destination,
        send_gain_db: 0.0,
        pan: 0.0,
        muted: false,
        solo: false,
        phase_invert: false,
        enabled: true,
    }
}

fn make_contiguous_bands(count: usize) -> Vec<MatrixBandConfig> {
    let span = (MAX_FREQ_HZ - MIN_FREQ_HZ) / (count as f32);
    let mut bands = Vec::with_capacity(count);
    for idx in 0..count {
        let low = MIN_FREQ_HZ + (idx as f32) * span;
        let high = if idx + 1 == count {
            MAX_FREQ_HZ
        } else {
            MIN_FREQ_HZ + ((idx + 1) as f32) * span
        };
        bands.push(make_band(
            (idx as u32) + 1,
            &format!("分频段{}", idx + 1),
            low,
            high,
        ));
    }
    bands
}

fn make_max_routes(bands: &[MatrixBandConfig]) -> Vec<StemRouteRule> {
    let mut routes = Vec::with_capacity(MAX_STEM_ROUTES);
    for idx in 0..MAX_STEM_ROUTES {
        let lane = StemLane::ALL[idx % StemLane::ALL.len()];
        let band_id = if idx % 2 == 0 {
            Some(bands[idx % bands.len()].band_id)
        } else {
            None
        };
        let destination = match idx % 4 {
            0 => RouteDestination::Master,
            1 => RouteDestination::SubBus(idx as u16),
            2 => RouteDestination::DirectStemOut(idx as u16 + 10),
            _ => RouteDestination::SidechainSend(idx as u16 + 20),
        };
        routes.push(StemRouteRule {
            route_id: (idx as u32) + 1,
            source_lane: lane,
            band_id,
            destination,
            send_gain_db: if idx % 3 == 0 { -6.0 } else { 0.0 },
            pan: -0.5 + ((idx % 5) as f32) * 0.25,
            muted: idx % 7 == 0,
            solo: false,
            phase_invert: idx % 5 == 0,
            enabled: idx % 9 != 0,
        });
    }
    routes
}

#[test]
fn schema_version_constants_and_rejections() {
    assert_eq!(
        MID_SIDE_BAND_MATRIX_EXTRA_FIELD_KEY,
        "mid_side_band_matrix_v1"
    );
    assert_eq!(MID_SIDE_BAND_MATRIX_SCHEMA_VERSION, 1);
    assert_eq!(DEFAULT_BAND_COUNT, 4);
    assert_eq!(MAX_BAND_COUNT, 16);
    assert_eq!(MAX_STEM_ROUTES, 32);
    assert_eq!(MAX_ROUTING_SNAPSHOTS, 32);

    let invalid_versions = [0_u16, 2, 7, 99, u16::MAX];
    for version in invalid_versions {
        let mut state = default_four_band_matrix(1001);
        state.schema_version = version;
        assert_eq!(
            validate_matrix_state(&state),
            Err(MidSideMatrixError::UnsupportedSchemaVersion(version))
        );
        assert_eq!(
            encode_matrix_state(&state),
            Err(MidSideMatrixError::UnsupportedSchemaVersion(version))
        );
        assert_eq!(
            canonical_state_digest_bytes(&state),
            Err(MidSideMatrixError::UnsupportedSchemaVersion(version))
        );
    }
}

#[test]
fn codec_rejects_unsupported_schema_version_with_valid_checksum() -> Result<(), MidSideMatrixError>
{
    let state = default_four_band_matrix(2026);
    let encoded = encode_matrix_state(&state)?;
    let Some(chk_pos) = encoded.rfind("CHK|") else {
        return Err(MidSideMatrixError::MalformedPayload(
            "缺少校验尾".to_string(),
        ));
    };
    let body = &encoded[..chk_pos];

    for version in [0_u16, 2, u16::MAX] {
        let replacement = format!("MS_MATRIX_V1|{version}|");
        let rewritten_body = body.replacen("MS_MATRIX_V1|1|", &replacement, 1);
        let signed = sign_payload(&rewritten_body);
        assert_eq!(
            decode_matrix_state(&signed),
            Err(MidSideMatrixError::UnsupportedSchemaVersion(version))
        );
    }
    Ok(())
}

#[test]
fn band_parameter_exact_bounds_and_invalid_values() {
    let min_band = MatrixBandConfig {
        band_id: 1,
        label: "边界低值".to_string(),
        low_hz: MIN_FREQ_HZ,
        high_hz: MIN_FREQ_HZ + 0.01,
        mid_gain_db: MIN_GAIN_DB,
        side_gain_db: MIN_GAIN_DB,
        stereo_width: MIN_STEREO_WIDTH,
        mid_pan: MIN_PAN,
        side_pan: MIN_PAN,
        side_phase_deg: MIN_PHASE_OFFSET_DEG,
        side_phase_invert: false,
        mid_muted: false,
        side_muted: false,
        mid_solo: false,
        side_solo: false,
        enabled: true,
    };
    assert_eq!(validate_band_config(&min_band), Ok(()));

    let max_band = MatrixBandConfig {
        band_id: 2,
        label: "边界高值".to_string(),
        low_hz: MAX_FREQ_HZ - 1.0,
        high_hz: MAX_FREQ_HZ,
        mid_gain_db: MAX_GAIN_DB,
        side_gain_db: MAX_GAIN_DB,
        stereo_width: MAX_STEREO_WIDTH,
        mid_pan: MAX_PAN,
        side_pan: MAX_PAN,
        side_phase_deg: MAX_PHASE_OFFSET_DEG,
        side_phase_invert: true,
        mid_muted: true,
        side_muted: true,
        mid_solo: true,
        side_solo: true,
        enabled: false,
    };
    assert_eq!(validate_band_config(&max_band), Ok(()));

    let mut blank_label = min_band.clone();
    blank_label.label = "   \t\n ".to_string();
    assert_eq!(
        validate_band_config(&blank_label),
        Err(MidSideMatrixError::EmptyLabel)
    );

    let bad_freq_cases = [
        (19.99_f32, 100.0_f32),
        (100.0, 24_000.01),
        (200.0, 200.0),
        (300.0, 150.0),
        (f32::NAN, 100.0),
        (100.0, f32::INFINITY),
        (f32::NEG_INFINITY, 100.0),
    ];
    for (low, high) in bad_freq_cases {
        let mut band = min_band.clone();
        band.low_hz = low;
        band.high_hz = high;
        assert_eq!(
            validate_band_config(&band),
            Err(MidSideMatrixError::InvalidBandFrequencyRange { band_id: 1 })
        );
    }

    for value in [
        -60.01_f32,
        12.01,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let mut b_mid = min_band.clone();
        b_mid.mid_gain_db = value;
        assert_eq!(
            validate_band_config(&b_mid),
            Err(MidSideMatrixError::InvalidGainDb {
                value_bits: value.to_bits()
            })
        );
        let mut b_side = min_band.clone();
        b_side.side_gain_db = value;
        assert_eq!(
            validate_band_config(&b_side),
            Err(MidSideMatrixError::InvalidGainDb {
                value_bits: value.to_bits()
            })
        );
    }

    for value in [-0.01_f32, 2.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut band = min_band.clone();
        band.stereo_width = value;
        assert_eq!(
            validate_band_config(&band),
            Err(MidSideMatrixError::InvalidStereoWidth {
                value_bits: value.to_bits()
            })
        );
    }

    for value in [-1.01_f32, 1.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut b_mid = min_band.clone();
        b_mid.mid_pan = value;
        assert_eq!(
            validate_band_config(&b_mid),
            Err(MidSideMatrixError::InvalidPan {
                value_bits: value.to_bits()
            })
        );
        let mut b_side = min_band.clone();
        b_side.side_pan = value;
        assert_eq!(
            validate_band_config(&b_side),
            Err(MidSideMatrixError::InvalidPan {
                value_bits: value.to_bits()
            })
        );
    }

    for value in [
        -180.01_f32,
        180.01,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let mut band = min_band.clone();
        band.side_phase_deg = value;
        assert_eq!(
            validate_band_config(&band),
            Err(MidSideMatrixError::InvalidPhaseOffset {
                value_bits: value.to_bits()
            })
        );
    }
}

#[test]
fn band_set_capacity_duplicate_and_ordering_rules() {
    assert_eq!(validate_bands(&[]), Err(MidSideMatrixError::EmptyBandSet));

    let max_bands = make_contiguous_bands(MAX_BAND_COUNT);
    assert_eq!(validate_bands(&max_bands), Ok(()));

    let overflow_bands = make_contiguous_bands(MAX_BAND_COUNT + 1);
    assert_eq!(
        validate_bands(&overflow_bands),
        Err(MidSideMatrixError::TooManyBands(MAX_BAND_COUNT + 1))
    );

    let mut dup_id = default_four_band_configs();
    dup_id[1].band_id = dup_id[0].band_id;
    assert_eq!(
        validate_bands(&dup_id),
        Err(MidSideMatrixError::DuplicateBandId(1))
    );

    let unordered = vec![
        make_band(10, "高频", 1000.0, 4000.0),
        make_band(20, "低频", 100.0, 500.0),
    ];
    assert_eq!(
        validate_bands(&unordered),
        Err(MidSideMatrixError::OverlappingBandRange {
            prev_id: 10,
            next_id: 20,
        })
    );

    let touching = vec![
        make_band(1, "低频", 20.0, 500.0),
        make_band(2, "高频", 500.0, 2000.0),
    ];
    assert_eq!(validate_bands(&touching), Ok(()));
}

#[test]
fn route_validation_and_capacity_boundaries() {
    let bands = default_four_band_configs();
    let valid_ids: BTreeSet<u32> = bands.iter().map(|b| b.band_id).collect();

    let bad_band_ref = make_route(
        1,
        StemLane::HarmonicMid,
        Some(999),
        RouteDestination::Master,
    );
    assert_eq!(
        validate_route_rule(&bad_band_ref, &valid_ids),
        Err(MidSideMatrixError::BandNotFound(999))
    );

    let mut bad_send = make_route(2, StemLane::HarmonicSide, None, RouteDestination::SubBus(1));
    bad_send.send_gain_db = 12.5;
    assert!(matches!(
        validate_route_rule(&bad_send, &valid_ids),
        Err(MidSideMatrixError::InvalidGainDb { .. })
    ));

    let mut bad_pan = make_route(
        3,
        StemLane::PercussiveMid,
        Some(1),
        RouteDestination::DirectStemOut(3),
    );
    bad_pan.pan = -1.5;
    assert!(matches!(
        validate_route_rule(&bad_pan, &valid_ids),
        Err(MidSideMatrixError::InvalidPan { .. })
    ));

    let max_routes = make_max_routes(&bands);
    assert_eq!(validate_routes(&max_routes, &bands), Ok(()));

    let mut overflow = max_routes;
    overflow.push(make_route(
        999,
        StemLane::ResidualMid,
        None,
        RouteDestination::SidechainSend(1),
    ));
    assert_eq!(
        validate_routes(&overflow, &bands),
        Err(MidSideMatrixError::TooManyRoutes(MAX_STEM_ROUTES + 1))
    );

    let dup_routes = vec![
        make_route(7, StemLane::HarmonicMid, None, RouteDestination::Master),
        make_route(7, StemLane::HarmonicSide, None, RouteDestination::SubBus(2)),
    ];
    assert_eq!(
        validate_routes(&dup_routes, &bands),
        Err(MidSideMatrixError::DuplicateRouteId(7))
    );
}

#[test]
fn enum_codes_labels_and_chinese_catalog_boundaries() {
    for lane in StemLane::ALL {
        assert_eq!(StemLane::from_code(lane.code()), Some(lane));
        assert!(!lane.label_zh().is_empty());
    }
    assert_eq!(StemLane::from_code(6), None);
    assert_eq!(StemLane::from_code(u8::MAX), None);

    for slot in [
        AuditionSlot::BypassDry,
        AuditionSlot::SlotA,
        AuditionSlot::SlotB,
    ] {
        assert_eq!(AuditionSlot::from_code(slot.code()), Some(slot));
        assert!(!slot.label_zh().is_empty());
    }
    assert_eq!(AuditionSlot::from_code(3), None);
    assert_eq!(AuditionSlot::from_code(u8::MAX), None);

    assert_eq!(MsChannel::Mid.label_zh(), "中置通道");
    assert_eq!(MsChannel::Side.label_zh(), "侧边通道");
    assert_eq!(RouteDestination::Master.label_zh(), "主输出总线");
    assert_eq!(RouteDestination::SubBus(3).label_zh(), "子总线 #3");
    assert_eq!(RouteDestination::DirectStemOut(8).label_zh(), "分轨直出 #8");
    assert_eq!(
        RouteDestination::SidechainSend(12).label_zh(),
        "侧链发送 #12"
    );
    assert!(!UI_COPY_CATALOG.is_empty());
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.trim().is_empty());
    }
}

#[test]
fn ms_dsp_helpers_and_gain_aggregation_boundaries() -> Result<(), MidSideMatrixError> {
    assert_eq!(db_to_linear(f32::NAN), 0.0);
    assert_eq!(db_to_linear(f32::INFINITY), 0.0);
    assert_eq!(db_to_linear(f32::NEG_INFINITY), 0.0);
    assert_eq!(db_to_linear(MIN_GAIN_DB), 0.0);
    assert_eq!(db_to_linear(-80.0), 0.0);
    assert!((db_to_linear(0.0) - 1.0).abs() <= 1.0e-6);
    assert!((db_to_linear(MAX_GAIN_DB) - db_to_linear(40.0)).abs() <= 1.0e-6);

    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(9.9e-21), 0.0);
    assert_eq!(sanitize_sample(-9.9e-21), 0.0);
    assert_eq!(sanitize_sample(1.0e-19), 1.0e-19);

    let (mid, side) = encode_ms(f32::NAN, 0.4);
    assert!((mid - 0.2).abs() <= 1.0e-6);
    assert!((side + 0.2).abs() <= 1.0e-6);
    assert_eq!(decode_ms(f32::INFINITY, 0.5), (0.5, -0.5));

    let mut bands = default_four_band_configs();
    bands[0].enabled = false;
    bands[0].mid_solo = true;
    assert!(!any_band_solo_active(&bands));
    assert_eq!(band_effective_gains(&bands, 1), Some((0.0, 0.0)));
    assert_eq!(band_effective_gains(&bands, 999), None);
    assert_eq!(process_band_ms_sample(&bands, 999, 0.5, -0.5), (0.0, 0.0));

    let mut state = default_four_band_matrix(55);
    upsert_route(
        &mut state,
        StemRouteRule {
            route_id: 50,
            source_lane: StemLane::HarmonicMid,
            band_id: Some(1),
            destination: RouteDestination::Master,
            send_gain_db: 0.0,
            pan: 0.0,
            muted: false,
            solo: false,
            phase_invert: true,
            enabled: true,
        },
    )?;
    assert_eq!(route_effective_gain(&state.slot_a_routes, 50), Some(-1.0));
    assert_eq!(route_effective_gain(&state.slot_a_routes, 999), None);

    let summed = route_matrix_for_lane(&state, StemLane::HarmonicMid);
    assert_eq!(summed.len(), 1);
    assert_eq!(summed[0].0, RouteDestination::Master);
    assert!(summed[0].1.abs() <= 1.0e-6);
    Ok(())
}

#[test]
fn slot_isolation_history_errors_and_state_digest_sensitivity() -> Result<(), MidSideMatrixError> {
    let mut state = default_four_band_matrix(77);
    assert_eq!(
        undo_matrix_edit(&mut state),
        Err(MidSideMatrixError::HistoryEmpty)
    );
    assert_eq!(
        redo_matrix_edit(&mut state),
        Err(MidSideMatrixError::HistoryEmpty)
    );
    assert_eq!(
        rollback_to_snapshot(&mut state, 999),
        Err(MidSideMatrixError::SnapshotNotFound(999))
    );
    assert_eq!(
        remove_band(&mut state, 999),
        Err(MidSideMatrixError::BandNotFound(999))
    );
    assert_eq!(
        remove_route(&mut state, 999),
        Err(MidSideMatrixError::RouteNotFound(999))
    );

    let base_digest = compute_state_fnv1a64(&state)?;
    let same_digest = compute_state_fnv1a64(&default_four_band_matrix(77))?;
    assert_eq!(base_digest, same_digest);

    switch_audition_slot(&mut state, AuditionSlot::SlotB);
    let mut b_band = make_band(10, "额外高频段", 20_000.0, 24_000.0);
    b_band.side_gain_db = 3.0;
    upsert_band(&mut state, b_band)?;
    assert_eq!(active_bands(&state).len(), 5);
    assert_eq!(state.slot_a_bands.len(), 4);
    assert_eq!(active_routes(&state).len(), StemLane::ALL.len());
    let snap: Option<&MatrixSnapshot> = state.undo_stack.first();
    assert_eq!(snap.map(|s| s.snapshot_id), Some(1));

    let after_b_edit = compute_state_fnv1a64(&state)?;
    assert_ne!(base_digest, after_b_edit);

    let single_band_only_err = {
        let mut s = default_four_band_matrix(78);
        remove_band(&mut s, 2)?;
        remove_band(&mut s, 3)?;
        remove_band(&mut s, 4)?;
        remove_band(&mut s, 1)
    };
    assert_eq!(single_band_only_err, Err(MidSideMatrixError::EmptyBandSet));

    let mut swapped = state.clone();
    swap_ab_slots(&mut swapped);
    assert_eq!(swapped.slot_a_bands.len(), 5);
    assert_eq!(swapped.slot_b_bands.len(), 4);
    copy_slot_a_to_b(&mut swapped);
    assert_eq!(swapped.slot_b_bands.len(), 5);

    undo_matrix_edit(&mut state)?;
    assert_eq!(state.slot_b_bands.len(), 4);
    redo_matrix_edit(&mut state)?;
    assert_eq!(state.slot_b_bands.len(), 5);

    let mut capped = default_four_band_matrix(80);
    for step in 0..40_u32 {
        let mut band = capped.slot_a_bands[0].clone();
        band.side_pan = -1.0 + (step as f32) * 0.04;
        upsert_band(&mut capped, band)?;
    }
    assert_eq!(capped.undo_stack.len(), MAX_ROUTING_SNAPSHOTS);
    assert_eq!(
        rollback_to_snapshot(&mut capped, 1),
        Err(MidSideMatrixError::SnapshotNotFound(1))
    );
    Ok(())
}

#[test]
fn codec_roundtrip_max_capacity_unicode_and_bit_exact_floats() -> Result<(), MidSideMatrixError> {
    let mut slot_a_bands = make_contiguous_bands(MAX_BAND_COUNT);
    slot_a_bands[0].label = "超低|换行\n回车\r制表\t✨".to_string();
    slot_a_bands[0].mid_gain_db = -0.0;
    slot_a_bands[0].side_gain_db = 0.0;
    slot_a_bands[0].stereo_width = MIN_STEREO_WIDTH;
    slot_a_bands[0].mid_pan = MIN_PAN;
    slot_a_bands[0].side_pan = MAX_PAN;
    slot_a_bands[0].side_phase_deg = MIN_PHASE_OFFSET_DEG;
    slot_a_bands[0].side_phase_invert = true;
    slot_a_bands[0].mid_muted = true;
    slot_a_bands[0].side_solo = true;
    slot_a_bands[MAX_BAND_COUNT - 1].side_phase_deg = MAX_PHASE_OFFSET_DEG;
    slot_a_bands[MAX_BAND_COUNT - 1].stereo_width = MAX_STEREO_WIDTH;

    let slot_b_bands = default_four_band_configs();
    let mut slot_a_routes = make_max_routes(&slot_a_bands);
    slot_a_routes[1].destination = RouteDestination::SubBus(u16::MAX);
    slot_a_routes[2].destination = RouteDestination::DirectStemOut(u16::MAX);
    slot_a_routes[3].destination = RouteDestination::SidechainSend(u16::MAX);
    let slot_b_routes = default_stem_routes();

    let state = MidSideBandMatrixState {
        schema_version: MID_SIDE_BAND_MATRIX_SCHEMA_VERSION,
        matrix_id: u64::MAX,
        active_slot: AuditionSlot::SlotB,
        slot_a_bands,
        slot_b_bands,
        slot_a_routes,
        slot_b_routes,
        undo_stack: Vec::new(),
        redo_stack: Vec::new(),
        next_snapshot_id: u64::MAX - 1,
    };

    let encoded_1 = encode_matrix_state(&state)?;
    let encoded_2 = encode_matrix_state(&state)?;
    assert_eq!(encoded_1, encoded_2);
    assert!(encoded_1.starts_with("MS_MATRIX_V1|1|"));
    assert!(encoded_1.contains("\nCHK|"));

    let decoded = decode_matrix_state(&encoded_1)?;
    assert_eq!(decoded.schema_version, state.schema_version);
    assert_eq!(decoded.matrix_id, u64::MAX);
    assert_eq!(decoded.active_slot, AuditionSlot::SlotB);
    assert_eq!(decoded.next_snapshot_id, u64::MAX - 1);
    assert_eq!(decoded.slot_a_bands.len(), MAX_BAND_COUNT);
    assert_eq!(decoded.slot_a_routes.len(), MAX_STEM_ROUTES);
    assert_eq!(decoded.slot_a_bands[0].label, "超低|换行\n回车\r制表\t✨");
    assert_eq!(
        decoded.slot_a_bands[0].mid_gain_db.to_bits(),
        (-0.0_f32).to_bits()
    );
    assert_eq!(
        decoded.slot_a_bands[0].side_gain_db.to_bits(),
        0.0_f32.to_bits()
    );
    assert_eq!(
        decoded.slot_a_routes[1].destination,
        RouteDestination::SubBus(u16::MAX)
    );
    assert_eq!(
        decoded.slot_a_routes[2].destination,
        RouteDestination::DirectStemOut(u16::MAX)
    );
    assert_eq!(
        decoded.slot_a_routes[3].destination,
        RouteDestination::SidechainSend(u16::MAX)
    );
    assert_eq!(
        compute_state_fnv1a64(&decoded)?,
        compute_state_fnv1a64(&state)?
    );
    Ok(())
}

#[test]
fn codec_accepts_blank_lines_and_uppercase_hex_labels() -> Result<(), MidSideMatrixError> {
    let mut state = default_four_band_matrix(303);
    state.slot_a_bands[0].label = "高频".to_string();
    let encoded = encode_matrix_state(&state)?;
    let Some(chk_pos) = encoded.rfind("CHK|") else {
        return Err(MidSideMatrixError::MalformedPayload(
            "缺少校验尾".to_string(),
        ));
    };
    let mut body = encoded[..chk_pos].to_string();
    body = body.replacen("\nBA|", "\n\nBA|", 1);
    let lower_hex = "e9ab98e9a291";
    let upper_hex = "E9AB98E9A291";
    assert!(body.contains(lower_hex));
    body = body.replacen(lower_hex, upper_hex, 1);

    let signed = sign_payload(&body);
    let decoded = decode_matrix_state(&signed)?;
    assert_eq!(decoded.slot_a_bands[0].label, "高频");
    Ok(())
}

#[test]
fn codec_rejects_malformed_headers_checksums_and_records() {
    let missing_chk = "MS_MATRIX_V1|1|1|1|1\n";
    assert!(matches!(
        decode_matrix_state(missing_chk),
        Err(MidSideMatrixError::MalformedPayload(_))
    ));

    let bad_chk_hex = "MS_MATRIX_V1|1|1|1|1\nCHK|zzzz\n";
    assert!(matches!(
        decode_matrix_state(bad_chk_hex),
        Err(MidSideMatrixError::MalformedPayload(_))
    ));

    let wrong_chk = "MS_MATRIX_V1|1|1|1|1\nCHK|0000000000000000\n";
    assert!(matches!(
        decode_matrix_state(wrong_chk),
        Err(MidSideMatrixError::ChecksumMismatch { .. })
    ));

    let empty_body = sign_payload("");
    assert!(matches!(
        decode_matrix_state(&empty_body),
        Err(MidSideMatrixError::MalformedPayload(_))
    ));

    let malformed_bodies = [
        "MS_MATRIX_V2|1|1|1|1\n",
        "MS_MATRIX_V1|1|1|1\n",
        "MS_MATRIX_V1|abc|1|1|1\n",
        "MS_MATRIX_V1|1|not_u64|1|1\n",
        "MS_MATRIX_V1|1|1|9|1\n",
        "MS_MATRIX_V1|1|1|1|bad\n",
        "MS_MATRIX_V1|1|1|1|1\nZZ|1|2\n",
        "MS_MATRIX_V1|1|1|1|1\nBA|1|61\n",
        "MS_MATRIX_V1|1|1|1|1\nBA|1|abc|41a00000|42f00000|00000000|00000000|3f800000|00000000|00000000|00000000|0|0|0|0|0|1\n",
        "MS_MATRIX_V1|1|1|1|1\nBA|1|zz|41a00000|42f00000|00000000|00000000|3f800000|00000000|00000000|00000000|0|0|0|0|0|1\n",
        "MS_MATRIX_V1|1|1|1|1\nBA|1|fffe|41a00000|42f00000|00000000|00000000|3f800000|00000000|00000000|00000000|0|0|0|0|0|1\n",
        "MS_MATRIX_V1|1|1|1|1\nBA|1|61|not_hex|42f00000|00000000|00000000|3f800000|00000000|00000000|00000000|0|0|0|0|0|1\n",
        "MS_MATRIX_V1|1|1|1|1\nBA|1|61|41a00000|42f00000|00000000|00000000|3f800000|00000000|00000000|00000000|2|0|0|0|0|1\n",
        "MS_MATRIX_V1|1|1|1|1\nRA|1|0|-|M:0\n",
        "MS_MATRIX_V1|1|1|1|1\nRA|1|9|-|M:0|00000000|00000000|0|0|0|1\n",
        "MS_MATRIX_V1|1|1|1|1\nRA|1|0|-|M0|00000000|00000000|0|0|0|1\n",
        "MS_MATRIX_V1|1|1|1|1\nRA|1|0|-|X:0|00000000|00000000|0|0|0|1\n",
        "MS_MATRIX_V1|1|1|1|1\nRA|1|0|-|B:70000|00000000|00000000|0|0|0|1\n",
    ];

    for body in malformed_bodies {
        let signed = sign_payload(body);
        assert!(matches!(
            decode_matrix_state(&signed),
            Err(MidSideMatrixError::MalformedPayload(_))
        ));
    }
}

#[test]
fn codec_rejects_semantically_invalid_signed_payloads() {
    let empty_bands = sign_payload("MS_MATRIX_V1|1|42|1|1\n");
    assert_eq!(
        decode_matrix_state(&empty_bands),
        Err(MidSideMatrixError::EmptyBandSet)
    );

    let overlapping_bands = sign_payload(
        "MS_MATRIX_V1|1|42|1|1\n\
BA|1|61|41a00000|43480000|00000000|00000000|3f800000|00000000|00000000|00000000|0|0|0|0|0|1\n\
BA|2|62|42c80000|43fa0000|00000000|00000000|3f800000|00000000|00000000|00000000|0|0|0|0|0|1\n\
BB|1|61|41a00000|43480000|00000000|00000000|3f800000|00000000|00000000|00000000|0|0|0|0|0|1\n",
    );
    assert_eq!(
        decode_matrix_state(&overlapping_bands),
        Err(MidSideMatrixError::OverlappingBandRange {
            prev_id: 1,
            next_id: 2,
        })
    );

    let dangling_route = sign_payload(
        "MS_MATRIX_V1|1|42|1|1\n\
BA|1|61|41a00000|43480000|00000000|00000000|3f800000|00000000|00000000|00000000|0|0|0|0|0|1\n\
BB|1|61|41a00000|43480000|00000000|00000000|3f800000|00000000|00000000|00000000|0|0|0|0|0|1\n\
RA|7|0|99|M:0|00000000|00000000|0|0|0|1\n",
    );
    assert_eq!(
        decode_matrix_state(&dangling_route),
        Err(MidSideMatrixError::BandNotFound(99))
    );
}
