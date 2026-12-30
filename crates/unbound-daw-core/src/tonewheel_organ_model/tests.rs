use std::fs;
use std::path::Path;

use super::{
    AbSlot, ORGAN_DRAWBAR_COUNT, ORGAN_DRAWBAR_MAX_STEP, ORGAN_EXTRA_FIELD_KEY,
    ORGAN_PEDAL_DRAWBAR_COUNT, ORGAN_SCHEMA_VERSION, ORGAN_TONEWHEEL_COUNT, OrganEngineState,
    OrganManualKind, OrganModelError, OrganStudioState, PercussionConfig, PercussionHarmonic,
    PersistedOrganEnvelope, RotaryCabinetConfig, RotaryCabinetModel, RotarySpeedMode,
    ScannerVibratoMode, TonewheelModelKind,
};
use crate::autosave::fnv1a_64;
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn test_project() -> Project {
    let name = NonEmptyString::new("Tonewheel Organ Studio Test").expect("valid project name");
    let bpm = BpmMilli::new(120_000).expect("valid bpm");
    let sig = TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature");
    Project::new(name, Timebase::new(bpm, sig))
}

fn contains_identifier(source: &str, ident: &str) -> bool {
    let bytes = source.as_bytes();
    let needle = ident.as_bytes();
    if needle.is_empty() || needle.len() > bytes.len() {
        return false;
    }
    let is_ident_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut i = 0;
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let left_ok = i == 0 || !is_ident_byte(bytes[i - 1]);
            let right_idx = i + needle.len();
            let right_ok = right_idx == bytes.len() || !is_ident_byte(bytes[right_idx]);
            if left_ok && right_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

#[test]
fn default_state_validates_and_matches_classic_b3_registration() {
    let state = OrganStudioState::default();
    assert_eq!(state.schema_version, ORGAN_SCHEMA_VERSION);
    assert_eq!(state.active_slot, AbSlot::SlotA);
    assert_eq!(state.active_manual, OrganManualKind::Upper);
    assert_eq!(state.selected_drawbar, 0);
    assert_eq!(ORGAN_TONEWHEEL_COUNT, 91);
    assert_eq!(ORGAN_DRAWBAR_COUNT, 9);
    assert_eq!(ORGAN_PEDAL_DRAWBAR_COUNT, 2);
    assert_eq!(ORGAN_DRAWBAR_MAX_STEP, 8);

    let engine = state.active_engine();
    assert_eq!(engine.tonewheel_model, TonewheelModelKind::Vintage1958B3);
    assert_eq!(engine.upper_drawbars, [8, 8, 8, 0, 0, 0, 0, 0, 0]);
    assert_eq!(engine.rotary.speed_mode, RotarySpeedMode::ChoraleSlow);
    assert_eq!(engine.rotary.crossover_hz, 800.0);
    assert!(state.validate().is_ok());
}

#[test]
fn sanitize_clamps_drawbars_rpm_and_recovers_nan_inf() {
    let mut state = OrganStudioState {
        selected_drawbar: 99,
        ..OrganStudioState::default()
    };
    state.active_engine_mut().upper_drawbars = [12, 9, 255, 8, 0, 10, 11, 15, 20];
    state.active_engine_mut().lower_drawbars = [9, 10, 11, 12, 13, 14, 15, 16, 17];
    state.active_engine_mut().pedal_drawbars = [9, 42];
    state.active_engine_mut().key_click_level = f32::NAN;
    state.active_engine_mut().tube_drive_db = f32::INFINITY;
    state.active_engine_mut().output_trim_db = -0.0;
    state.active_engine_mut().rotary.horn_slow_rpm = f32::NEG_INFINITY;
    state.active_engine_mut().rotary.drum_fast_rpm = 9_999.0;
    state.active_engine_mut().rotary.crossover_hz = f32::NAN;
    state.active_engine_mut().rotary.mic_distance_m = 50.0;

    state.sanitize();

    assert!(state.validate().is_ok());
    assert!(state.selected_drawbar <= ORGAN_DRAWBAR_MAX_STEP);
    let engine = state.active_engine();
    assert_eq!(engine.upper_drawbars, [8, 8, 8, 8, 0, 8, 8, 8, 8]);
    assert_eq!(engine.lower_drawbars, [8; ORGAN_DRAWBAR_COUNT]);
    assert_eq!(engine.pedal_drawbars, [8; ORGAN_PEDAL_DRAWBAR_COUNT]);
    assert!(engine.key_click_level.is_finite());
    assert!(engine.tube_drive_db.is_finite());
    assert!(engine.output_trim_db.is_finite());
    assert_eq!(engine.output_trim_db.to_bits(), 0.0_f32.to_bits());
    assert!(engine.rotary.horn_slow_rpm.is_finite());
    assert!(engine.rotary.drum_fast_rpm.is_finite());
    assert_eq!(engine.rotary.drum_fast_rpm.to_bits(), 420.0_f32.to_bits());
    assert!(engine.rotary.crossover_hz.is_finite());
    assert!(engine.rotary.mic_distance_m.is_finite());
    assert_eq!(engine.rotary.mic_distance_m.to_bits(), 2.5_f32.to_bits());
}

#[test]
fn validate_rejects_out_of_range_drawbar_and_non_finite_params() {
    let mut upper_bad = OrganStudioState::default();
    upper_bad.active_engine_mut().upper_drawbars[0] = ORGAN_DRAWBAR_MAX_STEP + 1;
    assert_eq!(
        upper_bad.validate(),
        Err(OrganModelError::InvalidDrawbarStep {
            manual: OrganManualKind::Upper,
            index: 0,
            step: 9,
        })
    );

    let mut lower_bad = OrganStudioState::default();
    lower_bad.active_engine_mut().lower_drawbars[ORGAN_DRAWBAR_COUNT - 1] = 10;
    assert_eq!(
        lower_bad.validate(),
        Err(OrganModelError::InvalidDrawbarStep {
            manual: OrganManualKind::Lower,
            index: 8,
            step: 10,
        })
    );

    let mut pedal_bad = OrganStudioState::default();
    pedal_bad.active_engine_mut().pedal_drawbars[ORGAN_PEDAL_DRAWBAR_COUNT - 1] = 9;
    assert_eq!(
        pedal_bad.validate(),
        Err(OrganModelError::InvalidDrawbarStep {
            manual: OrganManualKind::Pedal,
            index: 1,
            step: 9,
        })
    );

    let selected_bad = OrganStudioState {
        selected_drawbar: ORGAN_DRAWBAR_MAX_STEP + 1,
        ..OrganStudioState::default()
    };
    assert_eq!(
        selected_bad.validate(),
        Err(OrganModelError::InvalidParameterRange {
            field: "selected_drawbar",
        })
    );

    let mut drive_bad = OrganStudioState::default();
    drive_bad.active_engine_mut().tube_drive_db = 30.0;
    assert_eq!(
        drive_bad.validate(),
        Err(OrganModelError::InvalidParameterRange {
            field: "tube_drive_db",
        })
    );

    let mut crossover_bad = OrganStudioState::default();
    crossover_bad.active_engine_mut().rotary.crossover_hz = 1500.0;
    assert_eq!(
        crossover_bad.validate(),
        Err(OrganModelError::InvalidParameterRange {
            field: "crossover_hz",
        })
    );

    let mut nan_bad = OrganStudioState::default();
    nan_bad.active_engine_mut().key_click_level = f32::NAN;
    assert_eq!(
        nan_bad.validate(),
        Err(OrganModelError::NonFiniteFloat {
            field: "key_click_level",
        })
    );

    let mut inf_bad = OrganStudioState::default();
    inf_bad.active_engine_mut().rotary.mic_distance_m = f32::INFINITY;
    assert_eq!(
        inf_bad.validate(),
        Err(OrganModelError::NonFiniteFloat {
            field: "mic_distance_m",
        })
    );

    let version_bad = OrganStudioState {
        schema_version: ORGAN_SCHEMA_VERSION + 1,
        ..OrganStudioState::default()
    };
    assert_eq!(
        version_bad.validate(),
        Err(OrganModelError::UnsupportedSchemaVersion(
            ORGAN_SCHEMA_VERSION + 1
        ))
    );
}

#[test]
fn ab_slot_switch_copy_and_swap_are_isolated_and_exact() {
    let mut state = OrganStudioState::default();
    state.active_engine_mut().upper_drawbars = [8, 8, 8, 0, 0, 0, 0, 0, 0];
    state.active_engine_mut().rotary.speed_mode = RotarySpeedMode::ChoraleSlow;
    let slot_a_initial = state.active_engine().clone();

    state.switch_slot(AbSlot::SlotB);
    assert_eq!(state.active_slot, AbSlot::SlotB);
    state.active_engine_mut().upper_drawbars = [8, 0, 8, 8, 4, 2, 0, 0, 8];
    state.active_engine_mut().rotary.speed_mode = RotarySpeedMode::TremoloFast;
    let slot_b_custom = state.active_engine().clone();

    state.switch_slot(AbSlot::SlotA);
    assert_eq!(state.active_slot, AbSlot::SlotA);
    assert_eq!(state.active_engine(), &slot_a_initial);

    state.copy_active_to_inactive();
    state.switch_slot(AbSlot::SlotB);
    assert_eq!(state.active_slot, AbSlot::SlotB);
    assert_eq!(state.active_engine(), &slot_a_initial);

    state.active_engine_mut().upper_drawbars = slot_b_custom.upper_drawbars;
    state.active_engine_mut().rotary.speed_mode = slot_b_custom.rotary.speed_mode;
    let before_swap_b = state.active_engine().clone();

    state.swap_slots();
    assert_eq!(state.active_engine(), &slot_a_initial);
    state.switch_slot(AbSlot::SlotA);
    assert_eq!(state.active_engine(), &before_swap_b);
}

#[test]
fn envelope_roundtrip_is_bit_exact_and_deterministic() {
    let mut state = OrganStudioState {
        active_manual: OrganManualKind::Lower,
        selected_drawbar: 3,
        ..OrganStudioState::default()
    };
    state.active_engine_mut().tonewheel_model = TonewheelModelKind::Clean1965A100;
    state.active_engine_mut().upper_drawbars = [8, 8, 8, 6, 4, 2, 1, 0, 8];
    state.active_engine_mut().lower_drawbars = [6, 5, 4, 3, 2, 1, 0, 4, 8];
    state.active_engine_mut().pedal_drawbars = [8, 6];
    state.active_engine_mut().percussion = PercussionConfig {
        harmonic: PercussionHarmonic::Second,
        ..PercussionConfig::default()
    };
    state.active_engine_mut().rotary = RotaryCabinetConfig {
        model: RotaryCabinetModel::Studio147Bright,
        speed_mode: RotarySpeedMode::TremoloFast,
        crossover_hz: 800.0,
        ..RotaryCabinetConfig::default()
    };
    state.active_engine_mut().scanner_mode = ScannerVibratoMode::Vibrato2;
    state.active_engine_mut().output_trim_db = -0.0;

    let env1 = state.to_envelope().expect("serialize envelope");
    assert_eq!(env1.schema_version, ORGAN_SCHEMA_VERSION);
    assert_eq!(
        env1.fnv1a_checksum,
        fnv1a_64(env1.payload_canonical_json.as_bytes())
    );

    let restored = OrganStudioState::from_envelope(&env1).expect("deserialize envelope");
    let env2 = restored.to_envelope().expect("re-serialize envelope");
    assert_eq!(env1.payload_canonical_json, env2.payload_canonical_json);
    assert_eq!(env1.fnv1a_checksum, env2.fnv1a_checksum);

    let mut positive_zero = state;
    positive_zero.active_engine_mut().output_trim_db = 0.0;
    let env_pos = positive_zero
        .to_envelope()
        .expect("serialize positive zero envelope");
    assert_eq!(env1.payload_canonical_json, env_pos.payload_canonical_json);
    assert_eq!(env1.fnv1a_checksum, env_pos.fnv1a_checksum);

    let _unused_type_check: fn() -> OrganEngineState = OrganEngineState::default;
    let _ = _unused_type_check;
}

#[test]
fn envelope_detects_tampered_checksum_mismatch() {
    let state = OrganStudioState::default();
    let mut altered_checksum = state.to_envelope().expect("valid envelope");
    altered_checksum.fnv1a_checksum ^= 1;
    let err =
        OrganStudioState::from_envelope(&altered_checksum).expect_err("altered checksum must fail");
    assert!(matches!(
        err,
        OrganModelError::ChecksumMismatch { expected, actual } if expected != actual
    ));

    let mut altered_payload = state.to_envelope().expect("valid envelope");
    altered_payload.payload_canonical_json.push(' ');
    let err_payload =
        OrganStudioState::from_envelope(&altered_payload).expect_err("altered payload must fail");
    assert!(matches!(
        err_payload,
        OrganModelError::ChecksumMismatch { expected, actual } if expected != actual
    ));
}

#[test]
fn envelope_rejects_unsupported_schema_version() {
    let state = OrganStudioState::default();

    let mut future_env: PersistedOrganEnvelope = state.to_envelope().expect("valid envelope");
    future_env.schema_version = 2;
    assert_eq!(
        OrganStudioState::from_envelope(&future_env),
        Err(OrganModelError::UnsupportedSchemaVersion(2))
    );

    let mut zero_env = state.to_envelope().expect("valid envelope");
    zero_env.schema_version = 0;
    assert_eq!(
        OrganStudioState::from_envelope(&zero_env),
        Err(OrganModelError::UnsupportedSchemaVersion(0))
    );
}

#[test]
fn project_extra_fields_save_and_load_roundtrip() {
    let mut project = test_project();
    project.extra_fields.insert(
        "unrelated_plugin_key".to_string(),
        serde_json::json!({ "enabled": true, "gain": 0.75 }),
    );

    let mut state = OrganStudioState {
        active_manual: OrganManualKind::Pedal,
        ..OrganStudioState::default()
    };
    state.active_engine_mut().upper_drawbars = [8, 8, 6, 4, 2, 0, 0, 0, 8];
    state
        .save_to_project(&mut project)
        .expect("save organ state to project");

    assert!(project.extra_fields.contains_key(ORGAN_EXTRA_FIELD_KEY));
    assert_eq!(
        project.extra_fields.get("unrelated_plugin_key"),
        Some(&serde_json::json!({ "enabled": true, "gain": 0.75 }))
    );

    let loaded =
        OrganStudioState::load_from_project(&project).expect("load organ state from project");
    assert_eq!(loaded, Some(state));
}

#[test]
fn project_without_organ_field_loads_none() {
    let project = test_project();
    let loaded = OrganStudioState::load_from_project(&project).expect("load missing organ field");
    assert_eq!(loaded, None);
}

#[test]
fn corrupt_envelope_and_error_display_are_well_formed() {
    let bad_json = "{not valid json";
    let bad_env = PersistedOrganEnvelope {
        schema_version: ORGAN_SCHEMA_VERSION,
        payload_canonical_json: bad_json.to_string(),
        fnv1a_checksum: fnv1a_64(bad_json.as_bytes()),
    };
    assert_eq!(
        OrganStudioState::from_envelope(&bad_env),
        Err(OrganModelError::InvalidEnvelopeFormat)
    );

    let mut project = test_project();
    project.extra_fields.insert(
        ORGAN_EXTRA_FIELD_KEY.to_string(),
        serde_json::json!("corrupt"),
    );
    assert_eq!(
        OrganStudioState::load_from_project(&project),
        Err(OrganModelError::InvalidEnvelopeFormat)
    );

    let mut env = OrganStudioState::default()
        .to_envelope()
        .expect("valid envelope");
    env.fnv1a_checksum ^= 0x55;
    let checksum_err = OrganStudioState::from_envelope(&env).expect_err("checksum mismatch");
    assert!(!checksum_err.to_string().is_empty());

    let ver_state = OrganStudioState {
        schema_version: 99,
        ..OrganStudioState::default()
    };
    let ver_err = ver_state.validate().expect_err("version error");
    assert!(!ver_err.to_string().is_empty());

    let mut drawbar_state = OrganStudioState::default();
    drawbar_state.active_engine_mut().upper_drawbars[0] = 9;
    let drawbar_err = drawbar_state.validate().expect_err("drawbar error");
    assert!(!drawbar_err.to_string().is_empty());

    let range_state = OrganStudioState {
        selected_drawbar: 99,
        ..OrganStudioState::default()
    };
    let range_err = range_state.validate().expect_err("range error");
    assert!(!range_err.to_string().is_empty());

    let mut float_state = OrganStudioState::default();
    float_state.active_engine_mut().key_click_level = f32::NAN;
    let float_err = float_state.validate().expect_err("non-finite float error");
    assert!(!float_err.to_string().is_empty());

    let format_err = OrganStudioState::from_envelope(&bad_env).expect_err("format error");
    assert!(!format_err.to_string().is_empty());

    let ser_err = OrganModelError::SerializationFailed("io".to_string());
    assert!(!ser_err.to_string().is_empty());
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("tonewheel_organ_model");
    let line_comment = concat!("/", "/");
    let block_open = concat!("/", "*");
    let block_close = concat!("*", "/");

    let forbidden_idents = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let forbidden_prod_tokens = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
    ];

    let entries = fs::read_dir(&dir).expect("read tonewheel_organ_model directory");
    let mut checked_files = 0usize;

    for entry_res in entries {
        let entry = entry_res.expect("read directory entry");
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("utf8 file name");
        let contents = fs::read_to_string(&path).expect("read rs file");
        checked_files += 1;

        assert!(
            !contents.contains(line_comment),
            "forbidden line comment in {file_name}"
        );
        assert!(
            !contents.contains(block_open),
            "forbidden block comment open in {file_name}"
        );
        assert!(
            !contents.contains(block_close),
            "forbidden block comment close in {file_name}"
        );

        for ident in forbidden_idents {
            assert!(
                !contains_identifier(&contents, ident),
                "forbidden identifier {ident} in {file_name}"
            );
        }

        if file_name != "tests.rs" {
            for token in forbidden_prod_tokens {
                assert!(
                    !contents.contains(token),
                    "forbidden production token {token} in {file_name}"
                );
            }
        }
    }

    assert!(
        checked_files >= 5,
        "expected at least 5 rs files checked, got {checked_files}"
    );
}
