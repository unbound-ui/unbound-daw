use std::fs;
use std::path::Path;

use crate::autosave::fnv1a_64;
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    AbSlot, EPNO_EXTRA_FIELD_KEY, EPNO_KEY_COUNT, EPNO_MAX_POLYPHONY, EPNO_SCHEMA_VERSION,
    ElectricPianoEngineState, ElectricPianoModelError, ElectricPianoModelKind,
    ElectricPianoStudioState, HammerActionConfig, PersistedElectricPianoEnvelope,
    PickupGeometryConfig, PickupSwitchMode, PreampTremoloConfig, TremoloMode,
};

fn test_project() -> Project {
    let name = NonEmptyString::new("Electric Piano Studio Test").expect("valid project name");
    let bpm = BpmMilli::new(120_000).expect("valid bpm");
    let sig = TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature");
    Project::new(name, Timebase::new(bpm, sig))
}

fn assert_engine_in_bounds(engine: &ElectricPianoEngineState) {
    assert!((-1.0..=1.0).contains(&engine.pickup.horizontal_offset));
    assert!((0.1..=1.0).contains(&engine.pickup.vertical_distance));
    assert!((-0.5..=0.5).contains(&engine.pickup.pickup_bias));

    assert!((0.0..=1.0).contains(&engine.action.hammer_hardness));
    assert!((0.0..=1.0).contains(&engine.action.bell_mix));
    assert!((0.0..=1.0).contains(&engine.action.damper_noise_level));
    assert!((0.0..=1.0).contains(&engine.action.mechanical_click));
    assert!((-1.0..=1.0).contains(&engine.action.velocity_curve));
    assert!((20.0..=450.0).contains(&engine.action.key_release_decay_ms));

    assert!((0.0..=24.0).contains(&engine.preamp.drive_db));
    assert!((-12.0..=12.0).contains(&engine.preamp.bass_db));
    assert!((-12.0..=12.0).contains(&engine.preamp.treble_db));
    assert!((0.5..=14.0).contains(&engine.preamp.tremolo_rate_hz));
    assert!((0.0..=1.0).contains(&engine.preamp.tremolo_depth));
    assert!((0.0..=1.0).contains(&engine.preamp.stereo_spread));

    assert!((0.3..=2.5).contains(&engine.decay_scale));
    assert!((0.0..=1.0).contains(&engine.stereo_width));
    assert!((-50.0..=50.0).contains(&engine.tuning_cents));
    assert!((-24.0..=12.0).contains(&engine.output_trim_db));
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn contains_ident_token(src: &str, token: &str) -> bool {
    src.split(|ch: char| !is_ident_char(ch))
        .any(|part| part == token)
}

#[test]
fn default_state_validates_and_matches_stage73_voicing() {
    let state = ElectricPianoStudioState::default();
    assert_eq!(EPNO_SCHEMA_VERSION, 1);
    assert_eq!(EPNO_EXTRA_FIELD_KEY, "electric_piano_studio_v1");
    assert_eq!(EPNO_KEY_COUNT, 88);
    assert_eq!(EPNO_MAX_POLYPHONY, 32);

    assert_eq!(state.schema_version, EPNO_SCHEMA_VERSION);
    assert_eq!(state.active_slot, AbSlot::SlotA);
    assert_eq!(state.selected_preview_note, 60);

    for engine in [&state.slot_a, &state.slot_b] {
        assert_eq!(engine.model, ElectricPianoModelKind::Stage1973Tine);
        assert_eq!(engine.pickup.switch_mode, PickupSwitchMode::FullPass);
        assert_eq!(engine.preamp.tremolo_mode, TremoloMode::StereoAutoPan);
        assert_eq!(engine.preamp.tremolo_rate_hz.to_bits(), 4.5_f32.to_bits());
        assert_eq!(engine.preamp.tremolo_depth.to_bits(), 0.42_f32.to_bits());
        assert_engine_in_bounds(engine);
    }

    assert!(state.validate().is_ok());
}

#[test]
fn sanitize_clamps_geometry_action_preamp_and_recovers_nan_inf() {
    let mut state = ElectricPianoStudioState {
        selected_preview_note: 5,
        ..ElectricPianoStudioState::default()
    };

    state.slot_a.pickup = PickupGeometryConfig {
        horizontal_offset: f32::NAN,
        vertical_distance: f32::NEG_INFINITY,
        pickup_bias: 2.5,
        switch_mode: PickupSwitchMode::BrightBoost,
    };
    state.slot_a.action = HammerActionConfig {
        hammer_hardness: f32::INFINITY,
        bell_mix: -0.4,
        damper_noise_level: f32::NAN,
        mechanical_click: 4.0,
        velocity_curve: -3.5,
        key_release_decay_ms: 999.0,
    };
    state.slot_a.preamp = PreampTremoloConfig {
        drive_db: -5.0,
        bass_db: f32::INFINITY,
        treble_db: -25.0,
        tremolo_mode: TremoloMode::HarmonicTremolo,
        tremolo_rate_hz: f32::NAN,
        tremolo_depth: 1.5,
        stereo_spread: f32::NEG_INFINITY,
    };
    state.slot_a.decay_scale = 0.01;
    state.slot_a.stereo_width = f32::NAN;
    state.slot_a.tuning_cents = 120.0;
    state.slot_a.output_trim_db = -80.0;

    state.slot_b.pickup.horizontal_offset = -2.0;
    state.slot_b.pickup.vertical_distance = 5.0;
    state.slot_b.pickup.pickup_bias = -1.0;
    state.slot_b.action.key_release_decay_ms = 5.0;
    state.slot_b.preamp.drive_db = 48.0;
    state.slot_b.preamp.tremolo_rate_hz = 0.1;
    state.slot_b.decay_scale = 10.0;
    state.slot_b.tuning_cents = -90.0;
    state.slot_b.output_trim_db = 30.0;

    state.sanitize();

    assert_eq!(state.selected_preview_note, 21);
    assert_engine_in_bounds(&state.slot_a);
    assert_engine_in_bounds(&state.slot_b);

    let defaults = ElectricPianoEngineState::default();
    assert_eq!(
        state.slot_a.pickup.horizontal_offset.to_bits(),
        defaults.pickup.horizontal_offset.to_bits()
    );
    assert_eq!(
        state.slot_a.pickup.vertical_distance.to_bits(),
        defaults.pickup.vertical_distance.to_bits()
    );
    assert_eq!(state.slot_a.pickup.pickup_bias.to_bits(), 0.5_f32.to_bits());
    assert_eq!(
        state.slot_a.action.key_release_decay_ms.to_bits(),
        450.0_f32.to_bits()
    );
    assert_eq!(
        state.slot_b.action.key_release_decay_ms.to_bits(),
        20.0_f32.to_bits()
    );
    assert_eq!(state.slot_b.preamp.drive_db.to_bits(), 24.0_f32.to_bits());
    assert_eq!(
        state.slot_b.preamp.tremolo_rate_hz.to_bits(),
        0.5_f32.to_bits()
    );
    assert_eq!(state.slot_b.decay_scale.to_bits(), 2.5_f32.to_bits());
    assert_eq!(state.slot_b.tuning_cents.to_bits(), (-50.0_f32).to_bits());
    assert_eq!(state.slot_b.output_trim_db.to_bits(), 12.0_f32.to_bits());
    assert!(state.validate().is_ok());

    state.selected_preview_note = 127;
    state.sanitize();
    assert_eq!(state.selected_preview_note, 108);
}

#[test]
fn validate_rejects_out_of_range_and_non_finite_params() {
    let mut bad_note = ElectricPianoStudioState {
        selected_preview_note: 20,
        ..ElectricPianoStudioState::default()
    };
    assert_eq!(
        bad_note.validate(),
        Err(ElectricPianoModelError::InvalidParameterRange {
            field: "selected_preview_note",
        })
    );
    bad_note.selected_preview_note = 109;
    assert_eq!(
        bad_note.validate(),
        Err(ElectricPianoModelError::InvalidParameterRange {
            field: "selected_preview_note",
        })
    );

    let mut nan_pickup = ElectricPianoStudioState::default();
    nan_pickup.slot_a.pickup.horizontal_offset = f32::NAN;
    assert_eq!(
        nan_pickup.validate(),
        Err(ElectricPianoModelError::NonFiniteFloat {
            field: "pickup.horizontal_offset",
        })
    );

    let mut inf_action = ElectricPianoStudioState::default();
    inf_action.slot_b.action.key_release_decay_ms = f32::INFINITY;
    assert_eq!(
        inf_action.validate(),
        Err(ElectricPianoModelError::NonFiniteFloat {
            field: "action.key_release_decay_ms",
        })
    );

    let mut bad_vertical = ElectricPianoStudioState::default();
    bad_vertical.slot_a.pickup.vertical_distance = 0.05;
    assert_eq!(
        bad_vertical.validate(),
        Err(ElectricPianoModelError::InvalidParameterRange {
            field: "pickup.vertical_distance",
        })
    );

    let mut bad_drive = ElectricPianoStudioState::default();
    bad_drive.slot_a.preamp.drive_db = 24.5;
    assert_eq!(
        bad_drive.validate(),
        Err(ElectricPianoModelError::InvalidParameterRange {
            field: "preamp.drive_db",
        })
    );

    let mut bad_trim = ElectricPianoStudioState::default();
    bad_trim.slot_b.output_trim_db = -25.0;
    assert_eq!(
        bad_trim.validate(),
        Err(ElectricPianoModelError::InvalidParameterRange {
            field: "output_trim_db",
        })
    );

    let mut neg_inf_decay = ElectricPianoStudioState::default();
    neg_inf_decay.slot_a.decay_scale = f32::NEG_INFINITY;
    assert_eq!(
        neg_inf_decay.validate(),
        Err(ElectricPianoModelError::NonFiniteFloat {
            field: "decay_scale",
        })
    );
}

#[test]
fn ab_slot_switch_copy_and_swap_are_isolated_and_exact() {
    let mut state = ElectricPianoStudioState::default();
    state.active_engine_mut().model = ElectricPianoModelKind::MarkI1978Bark;
    state.active_engine_mut().pickup.switch_mode = PickupSwitchMode::BrightBoost;
    state.active_engine_mut().preamp.drive_db = 14.5;
    state.active_engine_mut().active_preset_id = 3;

    state.slot_b.model = ElectricPianoModelKind::Reed200AClassic;
    state.slot_b.preamp.tremolo_mode = TremoloMode::MonoBiasTremolo;
    state.slot_b.active_preset_id = 9;

    state.copy_active_to_inactive();
    assert_eq!(state.slot_b, state.slot_a);

    state.switch_slot(AbSlot::SlotB);
    assert_eq!(state.active_slot, AbSlot::SlotB);
    state.active_engine_mut().model = ElectricPianoModelKind::ClavinetD6Funk;
    state.active_engine_mut().pickup.switch_mode = PickupSwitchMode::MidScoop;
    state.active_engine_mut().action.mechanical_click = 0.85;
    state.active_engine_mut().active_preset_id = 12;

    assert_eq!(state.slot_a.model, ElectricPianoModelKind::MarkI1978Bark);
    assert_eq!(
        state.active_engine().model,
        ElectricPianoModelKind::ClavinetD6Funk
    );

    let prev_a = state.slot_a.clone();
    let prev_b = state.slot_b.clone();
    state.swap_slots();
    assert_eq!(state.slot_a, prev_b);
    assert_eq!(state.slot_b, prev_a);
    assert_eq!(state.active_engine(), &prev_a);
}

#[test]
fn envelope_roundtrip_is_bit_exact_and_deterministic() {
    let mut state = ElectricPianoStudioState {
        active_slot: AbSlot::SlotB,
        selected_preview_note: 72,
        ..ElectricPianoStudioState::default()
    };
    state.slot_a.model = ElectricPianoModelKind::Reed200AClassic;
    state.slot_a.pickup.switch_mode = PickupSwitchMode::LowCut;
    state.slot_b.model = ElectricPianoModelKind::ClavinetD6Funk;
    state.slot_b.preamp.tremolo_mode = TremoloMode::HarmonicTremolo;
    state.slot_b.preamp.tremolo_rate_hz = 6.25;
    state.slot_b.active_preset_id = 42;

    let env_first = state.to_envelope().expect("serialize first envelope");
    let env_second = state.to_envelope().expect("serialize second envelope");

    assert_eq!(env_first.schema_version, EPNO_SCHEMA_VERSION);
    assert_eq!(
        env_first.payload_canonical_json,
        env_second.payload_canonical_json
    );
    assert_eq!(env_first.fnv1a_checksum, env_second.fnv1a_checksum);
    assert_eq!(
        env_first.fnv1a_checksum,
        fnv1a_64(env_first.payload_canonical_json.as_bytes())
    );

    let decoded = ElectricPianoStudioState::from_envelope(&env_first).expect("roundtrip envelope");
    assert_eq!(decoded, state);

    let mut pos_zero = ElectricPianoStudioState::default();
    pos_zero.slot_a.pickup.horizontal_offset = 0.0_f32;
    pos_zero.slot_a.tuning_cents = 0.0_f32;

    let mut neg_zero = ElectricPianoStudioState::default();
    neg_zero.slot_a.pickup.horizontal_offset = -0.0_f32;
    neg_zero.slot_a.tuning_cents = -0.0_f32;

    let env_pos = pos_zero.to_envelope().expect("serialize +0.0");
    let env_neg = neg_zero.to_envelope().expect("serialize -0.0");
    assert_eq!(
        env_pos.payload_canonical_json,
        env_neg.payload_canonical_json
    );
    assert_eq!(env_pos.fnv1a_checksum, env_neg.fnv1a_checksum);
}

#[test]
fn envelope_detects_tampered_checksum_mismatch() {
    let state = ElectricPianoStudioState::default();
    let mut envelope = state.to_envelope().expect("create envelope");
    let original = envelope.fnv1a_checksum;
    envelope.fnv1a_checksum = original ^ 0xDEAD_BEEF_CAFE_BABE;

    let err =
        ElectricPianoStudioState::from_envelope(&envelope).expect_err("must reject bad checksum");
    assert_eq!(
        err,
        ElectricPianoModelError::ChecksumMismatch {
            expected: envelope.fnv1a_checksum,
            actual: original,
        }
    );

    let mut tampered_payload = state.to_envelope().expect("create envelope");
    tampered_payload.payload_canonical_json.push(' ');
    let recomputed = fnv1a_64(tampered_payload.payload_canonical_json.as_bytes());
    let payload_err = ElectricPianoStudioState::from_envelope(&tampered_payload)
        .expect_err("must reject tampered payload");
    assert_eq!(
        payload_err,
        ElectricPianoModelError::ChecksumMismatch {
            expected: tampered_payload.fnv1a_checksum,
            actual: recomputed,
        }
    );
}

#[test]
fn envelope_rejects_unsupported_schema_version() {
    let state = ElectricPianoStudioState::default();
    let mut envelope = state.to_envelope().expect("create envelope");
    envelope.schema_version = EPNO_SCHEMA_VERSION + 1;
    assert_eq!(
        ElectricPianoStudioState::from_envelope(&envelope),
        Err(ElectricPianoModelError::UnsupportedSchemaVersion(
            EPNO_SCHEMA_VERSION + 1
        ))
    );

    let bad_state = ElectricPianoStudioState {
        schema_version: 0,
        ..ElectricPianoStudioState::default()
    };
    assert_eq!(
        bad_state.validate(),
        Err(ElectricPianoModelError::UnsupportedSchemaVersion(0))
    );
    assert_eq!(
        bad_state.to_envelope(),
        Err(ElectricPianoModelError::UnsupportedSchemaVersion(0))
    );
}

#[test]
fn project_extra_fields_save_and_load_roundtrip() {
    let mut project = test_project();
    let unrelated_key = "unrelated_studio_state_v1".to_owned();
    let unrelated_val = serde_json::json!({ "enabled": true, "level": -6.0 });
    project
        .extra_fields
        .insert(unrelated_key.clone(), unrelated_val.clone());

    let mut state = ElectricPianoStudioState::default();
    state.slot_a.model = ElectricPianoModelKind::MarkI1978Bark;
    state.slot_a.preamp.drive_db = 9.5;
    state.slot_b.model = ElectricPianoModelKind::ClavinetD6Funk;
    state.selected_preview_note = 64;

    state
        .save_to_project(&mut project)
        .expect("save electric piano state");

    assert_eq!(
        project.extra_fields.get(&unrelated_key),
        Some(&unrelated_val)
    );
    assert!(project.extra_fields.contains_key(EPNO_EXTRA_FIELD_KEY));

    let loaded = ElectricPianoStudioState::load_from_project(&project)
        .expect("load electric piano state")
        .expect("electric piano state present");
    assert_eq!(loaded, state);

    let mut corrupt_project = test_project();
    corrupt_project.extra_fields.insert(
        EPNO_EXTRA_FIELD_KEY.to_owned(),
        serde_json::json!("not_an_envelope"),
    );
    assert_eq!(
        ElectricPianoStudioState::load_from_project(&corrupt_project),
        Err(ElectricPianoModelError::InvalidEnvelopeFormat)
    );
}

#[test]
fn project_without_epno_field_loads_none() {
    let project = test_project();
    let loaded = ElectricPianoStudioState::load_from_project(&project)
        .expect("missing field should return Ok(None)");
    assert!(loaded.is_none());
}

#[test]
fn all_models_switches_tremolo_modes_and_error_display_cover_full_matrix() {
    let models = [
        ElectricPianoModelKind::Stage1973Tine,
        ElectricPianoModelKind::MarkI1978Bark,
        ElectricPianoModelKind::Reed200AClassic,
        ElectricPianoModelKind::ClavinetD6Funk,
    ];
    let switches = [
        PickupSwitchMode::FullPass,
        PickupSwitchMode::LowCut,
        PickupSwitchMode::MidScoop,
        PickupSwitchMode::BrightBoost,
    ];
    let tremolos = [
        TremoloMode::Off,
        TremoloMode::MonoBiasTremolo,
        TremoloMode::StereoAutoPan,
        TremoloMode::HarmonicTremolo,
    ];

    for idx in 0..4 {
        let mut state = ElectricPianoStudioState::default();
        state.slot_a.model = models[idx];
        state.slot_a.pickup.switch_mode = switches[idx];
        state.slot_a.preamp.tremolo_mode = tremolos[idx];
        let env = state.to_envelope().expect("serialize matrix state");
        let decoded =
            ElectricPianoStudioState::from_envelope(&env).expect("deserialize matrix state");
        assert_eq!(decoded, state);
    }

    let corrupt_payload = "{invalid json".to_owned();
    let corrupt_env = PersistedElectricPianoEnvelope {
        schema_version: EPNO_SCHEMA_VERSION,
        fnv1a_checksum: fnv1a_64(corrupt_payload.as_bytes()),
        payload_canonical_json: corrupt_payload,
    };
    assert_eq!(
        ElectricPianoStudioState::from_envelope(&corrupt_env),
        Err(ElectricPianoModelError::InvalidEnvelopeFormat)
    );

    let errors = [
        ElectricPianoModelError::UnsupportedSchemaVersion(99),
        ElectricPianoModelError::InvalidParameterRange { field: "drive_db" },
        ElectricPianoModelError::NonFiniteFloat {
            field: "decay_scale",
        },
        ElectricPianoModelError::InvalidEnvelopeFormat,
        ElectricPianoModelError::ChecksumMismatch {
            expected: 1,
            actual: 2,
        },
        ElectricPianoModelError::SerializationFailed("io".to_owned()),
    ];
    for err in errors {
        assert!(!err.to_string().is_empty());
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("electric_piano_model");

    let line_comment = concat!("/", "/");
    let block_open = concat!("/", "*");
    let block_close = concat!("*", "/");
    let tok_unsafe = concat!("un", "safe");
    let tok_extern = concat!("ex", "tern");
    let tok_hashmap = concat!("Hash", "Map");
    let tok_hashset = concat!("Hash", "Set");

    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
    ];

    let mut checked_files = 0usize;
    let entries = fs::read_dir(&dir).expect("read electric_piano_model dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("utf8 file name");
        let content = fs::read_to_string(&path).expect("read rust source file");

        assert!(
            !content.contains(line_comment),
            "forbidden line comment in {file_name}"
        );
        assert!(
            !content.contains(block_open),
            "forbidden block comment open in {file_name}"
        );
        assert!(
            !content.contains(block_close),
            "forbidden block comment close in {file_name}"
        );
        assert!(
            !contains_ident_token(&content, tok_unsafe),
            "forbidden {tok_unsafe} token in {file_name}"
        );
        assert!(
            !contains_ident_token(&content, tok_extern),
            "forbidden {tok_extern} token in {file_name}"
        );
        assert!(
            !contains_ident_token(&content, tok_hashmap),
            "forbidden {tok_hashmap} token in {file_name}"
        );
        assert!(
            !contains_ident_token(&content, tok_hashset),
            "forbidden {tok_hashset} token in {file_name}"
        );

        if file_name != "tests.rs" {
            for needle in prod_forbidden {
                assert!(
                    !content.contains(needle),
                    "forbidden token {needle} in production file {file_name}"
                );
            }
        }
    }

    assert!(
        checked_files >= 5,
        "expected at least 5 rust files in electric_piano_model, found {checked_files}"
    );
}
