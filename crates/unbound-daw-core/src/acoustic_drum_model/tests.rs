use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::acoustic_drum_model::{
    ACDRUM_EXTRA_FIELD_KEY, ACDRUM_MIC_BUS_COUNT, ACDRUM_PIECE_COUNT, ACDRUM_SCHEMA_VERSION,
    AbSlot, AcousticDrumModelError, AcousticDrumStudioState, DrumPieceId, MAX_BLEED_SCALE,
    MAX_HPF_HZ, MAX_MASTER_OUTPUT_DB, MAX_OVERHEAD_HEIGHT_M, MAX_OVERHEAD_SPREAD_M,
    MAX_PIECE_GAIN_DB, MAX_ROOM_WIDTH_M, MAX_VELOCITY_CURVE, MIN_BLEED_SCALE, MIN_HPF_HZ,
    MIN_MASTER_OUTPUT_DB, MIN_OVERHEAD_HEIGHT_M, MIN_PIECE_GAIN_DB, MIN_ROOM_DECAY_S,
    MIN_ROOM_DISTANCE_M, MIN_ROOM_WIDTH_M, MIN_VELOCITY_CURVE, MicBusId,
    PersistedAcousticDrumEnvelope, RoomProfileKind, ShellMaterialKind, decode_envelope,
    encode_envelope, load_from_extra_fields, save_to_extra_fields, validate_geometry,
};
use crate::autosave::fnv1a_64;

fn contains_identifier_token(source: &str, ident: &str) -> bool {
    let bytes = source.as_bytes();
    let ident_bytes = ident.as_bytes();
    if ident_bytes.is_empty() || bytes.len() < ident_bytes.len() {
        return false;
    }
    let is_ident_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut start = 0;
    while let Some(offset) = source[start..].find(ident) {
        let idx = start + offset;
        let end = idx + ident_bytes.len();
        let left_ok = idx == 0 || !is_ident_byte(bytes[idx - 1]);
        let right_ok = end == bytes.len() || !is_ident_byte(bytes[end]);
        if left_ok && right_ok {
            return true;
        }
        start = idx + 1;
    }
    false
}

#[test]
fn default_studio_state_is_valid_and_finite() {
    let state = AcousticDrumStudioState::default_studio();
    assert_eq!(state.schema_version, ACDRUM_SCHEMA_VERSION);
    assert_eq!(state.active_slot, AbSlot::SlotA);
    assert!(!state.active_preset_id.is_empty());
    assert_eq!(state.slot_a.pieces.len(), ACDRUM_PIECE_COUNT);
    assert_eq!(state.slot_a.mics.len(), ACDRUM_MIC_BUS_COUNT);
    assert_eq!(state.slot_a, state.slot_b);

    for engine in [&state.slot_a, &state.slot_b] {
        validate_geometry(&engine.geometry).expect("default geometry is valid");
        assert!(engine.master_drive.is_finite());
        assert!((0.0..=1.0).contains(&engine.master_drive));
        assert!(engine.master_output_db.is_finite());
        assert!((MIN_MASTER_OUTPUT_DB..=MAX_MASTER_OUTPUT_DB).contains(&engine.master_output_db));
        assert!(engine.global_bleed_scale.is_finite());
        assert!((MIN_BLEED_SCALE..=MAX_BLEED_SCALE).contains(&engine.global_bleed_scale));
        assert!(engine.velocity_curve.is_finite());
        assert!((MIN_VELOCITY_CURVE..=MAX_VELOCITY_CURVE).contains(&engine.velocity_curve));

        for (idx, piece) in engine.pieces.iter().enumerate() {
            let expected_id = DrumPieceId::ALL[idx];
            assert_eq!(piece.piece_id, expected_id);
            let (min_hz, max_hz) = expected_id.tuning_range_hz();
            assert!(piece.tuning_hz.is_finite());
            assert!((min_hz..=max_hz).contains(&piece.tuning_hz));
            assert!((0.0..=1.0).contains(&piece.damping));
            assert!((0.0..=1.0).contains(&piece.strike_radius));
            assert!((0.0..=1.0).contains(&piece.snare_wire_tension));
            assert!((0.0..=1.0).contains(&piece.snare_sympathetic_gain));
            assert!((0.0..=1.0).contains(&piece.hihat_openness));
            assert!((MIN_PIECE_GAIN_DB..=MAX_PIECE_GAIN_DB).contains(&piece.piece_gain_db));
            assert!((-1.0..=1.0).contains(&piece.piece_pan));
        }

        for (idx, mic) in engine.mics.iter().enumerate() {
            assert_eq!(mic.mic_id, MicBusId::ALL[idx]);
            assert!((MIN_PIECE_GAIN_DB..=MAX_PIECE_GAIN_DB).contains(&mic.gain_db));
            assert!((-1.0..=1.0).contains(&mic.pan));
            assert!((MIN_HPF_HZ..=MAX_HPF_HZ).contains(&mic.hpf_hz));
            assert!((0.0..=1.0).contains(&mic.bleed_amount));
        }
    }
}

#[test]
fn sanitize_clamps_out_of_range_and_non_finite_values() {
    let mut state = AcousticDrumStudioState::default_studio();
    state.schema_version = 999;
    state.active_preset_id = "   ".to_string();

    let engine = &mut state.slot_a;
    engine.pieces[0].piece_id = DrumPieceId::Ride;
    engine.pieces[0].tuning_hz = f32::NAN;
    engine.pieces[0].damping = f32::INFINITY;
    engine.pieces[0].strike_radius = f32::NEG_INFINITY;
    engine.pieces[0].snare_wire_tension = 5.0;
    engine.pieces[0].snare_sympathetic_gain = -2.0;
    engine.pieces[0].hihat_openness = 99.0;
    engine.pieces[0].piece_gain_db = 48.0;
    engine.pieces[0].piece_pan = -4.0;

    engine.pieces[1].tuning_hz = 10000.0;
    engine.pieces[2].tuning_hz = 1.0;

    engine.mics[0].mic_id = MicBusId::RoomStereo;
    engine.mics[0].gain_db = f32::NAN;
    engine.mics[0].pan = f32::INFINITY;
    engine.mics[0].hpf_hz = 10.0;
    engine.mics[0].bleed_amount = 4.5;
    engine.mics[1].hpf_hz = 1500.0;
    engine.mics[2].bleed_amount = f32::NEG_INFINITY;

    engine.geometry.overhead_height_m = f32::NAN;
    engine.geometry.overhead_spread_m = 50.0;
    engine.geometry.room_distance_m = 0.1;
    engine.geometry.room_width_m = f32::INFINITY;
    engine.geometry.room_decay_s = -3.0;

    engine.master_drive = f32::NAN;
    engine.master_output_db = -120.0;
    engine.global_bleed_scale = 20.0;
    engine.velocity_curve = f32::NEG_INFINITY;

    let clean = state.sanitized();
    assert_eq!(clean.schema_version, ACDRUM_SCHEMA_VERSION);
    assert!(!clean.active_preset_id.is_empty());

    let clean_a = &clean.slot_a;
    assert_eq!(clean_a.pieces[0].piece_id, DrumPieceId::Kick);
    assert_eq!(
        clean_a.pieces[0].tuning_hz,
        DrumPieceId::Kick.default_tuning_hz()
    );
    assert!((0.0..=1.0).contains(&clean_a.pieces[0].damping));
    assert!((0.0..=1.0).contains(&clean_a.pieces[0].strike_radius));
    assert_eq!(clean_a.pieces[0].snare_wire_tension, 1.0);
    assert_eq!(clean_a.pieces[0].snare_sympathetic_gain, 0.0);
    assert_eq!(clean_a.pieces[0].hihat_openness, 1.0);
    assert_eq!(clean_a.pieces[0].piece_gain_db, MAX_PIECE_GAIN_DB);
    assert_eq!(clean_a.pieces[0].piece_pan, -1.0);

    assert_eq!(
        clean_a.pieces[1].tuning_hz,
        DrumPieceId::Snare.tuning_range_hz().1
    );
    assert_eq!(
        clean_a.pieces[2].tuning_hz,
        DrumPieceId::HiHat.tuning_range_hz().0
    );

    assert_eq!(clean_a.mics[0].mic_id, MicBusId::KickClose);
    assert!(clean_a.mics[0].gain_db.is_finite());
    assert!(clean_a.mics[0].pan.is_finite());
    assert_eq!(clean_a.mics[0].hpf_hz, MIN_HPF_HZ);
    assert_eq!(clean_a.mics[0].bleed_amount, 1.0);
    assert_eq!(clean_a.mics[1].hpf_hz, MAX_HPF_HZ);
    assert!(clean_a.mics[2].bleed_amount.is_finite());
    assert!((0.0..=1.0).contains(&clean_a.mics[2].bleed_amount));

    assert!(validate_geometry(&clean_a.geometry).is_ok());
    assert!(
        (MIN_OVERHEAD_HEIGHT_M..=MAX_OVERHEAD_HEIGHT_M)
            .contains(&clean_a.geometry.overhead_height_m)
    );
    assert_eq!(clean_a.geometry.overhead_spread_m, MAX_OVERHEAD_SPREAD_M);
    assert_eq!(clean_a.geometry.room_distance_m, MIN_ROOM_DISTANCE_M);
    assert!((MIN_ROOM_WIDTH_M..=MAX_ROOM_WIDTH_M).contains(&clean_a.geometry.room_width_m));
    assert_eq!(clean_a.geometry.room_decay_s, MIN_ROOM_DECAY_S);

    assert!((0.0..=1.0).contains(&clean_a.master_drive));
    assert_eq!(clean_a.master_output_db, MIN_MASTER_OUTPUT_DB);
    assert_eq!(clean_a.global_bleed_scale, MAX_BLEED_SCALE);
    assert!((MIN_VELOCITY_CURVE..=MAX_VELOCITY_CURVE).contains(&clean_a.velocity_curve));
}

#[test]
fn piece_id_and_mic_bus_id_indexing_is_bijective() {
    assert_eq!(DrumPieceId::ALL.len(), ACDRUM_PIECE_COUNT);
    for (idx, piece) in DrumPieceId::ALL.iter().copied().enumerate() {
        assert_eq!(piece.index(), idx);
        assert_eq!(DrumPieceId::from_index(idx), Some(piece));
    }
    assert_eq!(DrumPieceId::from_index(ACDRUM_PIECE_COUNT), None);

    assert_eq!(MicBusId::ALL.len(), ACDRUM_MIC_BUS_COUNT);
    for (idx, mic) in MicBusId::ALL.iter().copied().enumerate() {
        assert_eq!(mic.index(), idx);
        assert_eq!(MicBusId::from_index(idx), Some(mic));
    }
    assert_eq!(MicBusId::from_index(ACDRUM_MIC_BUS_COUNT), None);
}

#[test]
fn ab_slot_switch_and_copy_preserves_isolation() {
    let mut state = AcousticDrumStudioState::default_studio();
    assert_eq!(state.active_slot, AbSlot::SlotA);

    state
        .active_engine_mut()
        .piece_mut(DrumPieceId::Snare)
        .tuning_hz = 215.0;
    state
        .active_engine_mut()
        .piece_mut(DrumPieceId::Snare)
        .shell_material = ShellMaterialKind::Brass;
    state.active_engine_mut().geometry.room_profile = RoomProfileKind::StoneLiveRoom;

    assert_eq!(state.slot_a.piece(DrumPieceId::Snare).tuning_hz, 215.0);
    assert_eq!(state.slot_b.piece(DrumPieceId::Snare).tuning_hz, 185.0);
    assert_eq!(
        state.slot_b.geometry.room_profile,
        RoomProfileKind::WoodStudio
    );

    state.copy_active_to_other_slot();
    assert_eq!(state.slot_a, state.slot_b);

    state.switch_slot(AbSlot::SlotB);
    assert_eq!(state.active_slot, AbSlot::SlotB);
    state.active_engine_mut().master_drive = 0.8;
    assert_eq!(state.slot_b.master_drive, 0.8);
    assert_ne!(state.slot_a.master_drive, 0.8);

    state.copy_active_to_other_slot();
    assert_eq!(state.slot_a, state.slot_b);
}

#[test]
fn envelope_roundtrip_preserves_exact_state_and_fnv1a_checksum() {
    let mut state = AcousticDrumStudioState::default_studio();
    state.selected_piece = DrumPieceId::FloorTom;
    state.active_preset_id = "metal_steel_punch".to_string();
    state.slot_a.piece_mut(DrumPieceId::Kick).shell_material = ShellMaterialKind::Birch;
    state.slot_a.mic_mut(MicBusId::SnareBottom).phase_invert = false;
    state.slot_b.geometry.room_profile = RoomProfileKind::ConcertHall;
    state.slot_b.geometry.room_decay_s = 2.4;

    let envelope = encode_envelope(&state).expect("encode succeeds");
    assert_eq!(envelope.schema_version, ACDRUM_SCHEMA_VERSION);
    assert_eq!(
        envelope.checksum_fnv1a,
        fnv1a_64(envelope.payload_json.as_bytes())
    );

    let decoded = decode_envelope(&envelope).expect("decode succeeds");
    assert_eq!(decoded, state);
}

#[test]
fn envelope_rejects_tampered_payload_with_checksum_mismatch() {
    let state = AcousticDrumStudioState::default_studio();
    let mut envelope = encode_envelope(&state).expect("encode succeeds");
    let expected = envelope.checksum_fnv1a;
    envelope.payload_json.push(' ');
    let actual = fnv1a_64(envelope.payload_json.as_bytes());

    let err = decode_envelope(&envelope).expect_err("tampered payload must fail");
    assert_eq!(
        err,
        AcousticDrumModelError::ChecksumMismatch { expected, actual }
    );
}

#[test]
fn envelope_rejects_future_schema_version() {
    let state = AcousticDrumStudioState::default_studio();
    let mut envelope = encode_envelope(&state).expect("encode succeeds");
    envelope.schema_version = 99;

    let err = decode_envelope(&envelope).expect_err("future schema version must fail");
    assert_eq!(
        err,
        AcousticDrumModelError::UnsupportedSchemaVersion {
            found: 99,
            expected: ACDRUM_SCHEMA_VERSION,
        }
    );
}

#[test]
fn extra_fields_roundtrip_and_missing_key_returns_none() {
    let mut extra_fields: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let missing = load_from_extra_fields(&extra_fields).expect("missing key returns ok");
    assert!(missing.is_none());

    let mut state = AcousticDrumStudioState::default_studio();
    state.switch_slot(AbSlot::SlotB);
    state.active_engine_mut().global_bleed_scale = 1.1;

    save_to_extra_fields(&mut extra_fields, &state).expect("save to extra_fields succeeds");
    assert!(extra_fields.contains_key(ACDRUM_EXTRA_FIELD_KEY));

    let loaded = load_from_extra_fields(&extra_fields)
        .expect("load succeeds")
        .expect("present key returns some");
    assert_eq!(loaded, state);

    extra_fields.insert(
        ACDRUM_EXTRA_FIELD_KEY.to_string(),
        serde_json::json!({ "corrupt": true }),
    );
    let corrupt_err = load_from_extra_fields(&extra_fields).expect_err("corrupt value must fail");
    assert!(matches!(
        corrupt_err,
        AcousticDrumModelError::InvalidJson(_)
    ));
}

#[test]
fn deterministic_serialization_across_repeated_encodes() {
    let mut state = AcousticDrumStudioState::default_studio();
    state.slot_a.master_output_db = -0.0;
    state.slot_b.piece_mut(DrumPieceId::HiHat).hihat_openness = 0.62;

    let first = encode_envelope(&state).expect("first encode succeeds");
    let second = encode_envelope(&state).expect("second encode succeeds");

    assert_eq!(first.payload_json, second.payload_json);
    assert_eq!(first.checksum_fnv1a, second.checksum_fnv1a);
    assert_eq!(first, second);
}

#[test]
fn encode_and_decode_reject_invalid_geometry() {
    let mut state = AcousticDrumStudioState::default_studio();
    state.slot_a.geometry.overhead_height_m = 9.5;
    let err = encode_envelope(&state).expect_err("out-of-range geometry must fail");
    assert!(matches!(err, AcousticDrumModelError::InvalidGeometry(_)));

    let invalid_json = "{not valid json}";
    let bad_env = PersistedAcousticDrumEnvelope {
        schema_version: ACDRUM_SCHEMA_VERSION,
        checksum_fnv1a: fnv1a_64(invalid_json.as_bytes()),
        payload_json: invalid_json.to_string(),
    };
    let json_err = decode_envelope(&bad_env).expect_err("invalid json must fail");
    assert!(matches!(json_err, AcousticDrumModelError::InvalidJson(_)));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("acoustic_drum_model");

    let mut rs_files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read acoustic_drum_model directory") {
        let path = entry.expect("read directory entry").path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            rs_files.push(path);
        }
    }
    rs_files.sort();
    assert!(
        rs_files.len() >= 5,
        "expected at least 5 .rs files, found {}",
        rs_files.len()
    );

    let comment_tokens = [concat!("/", "/"), concat!("/", "*"), concat!("*", "/")];
    let banned_idents = [
        concat!("un", "safe"),
        concat!("ext", "ern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let prod_banned = [
        concat!(".unw", "rap("),
        concat!(".exp", "ect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
    ];

    for path in &rs_files {
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("valid file name");
        let content = fs::read_to_string(path).expect("read source file");

        for token in &comment_tokens {
            assert!(
                !content.contains(token),
                "forbidden comment token found in {file_name}"
            );
        }
        for ident in &banned_idents {
            assert!(
                !contains_identifier_token(&content, ident),
                "forbidden identifier {ident} found in {file_name}"
            );
        }

        if file_name != "tests.rs" {
            for token in &prod_banned {
                assert!(
                    !content.contains(token),
                    "forbidden production token {token} found in {file_name}"
                );
            }
        }
    }
}
