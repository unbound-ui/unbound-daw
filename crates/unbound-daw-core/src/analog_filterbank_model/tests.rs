use std::fs;
use std::path::Path;

use crate::autosave::fnv1a_64;
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    ANAFILT_EXTRA_FIELD_KEY, ANAFILT_NODE_COUNT, ANAFILT_SCHEMA_VERSION, ANAFILT_STEP_COUNT,
    AbSlot, AnalogFilterModelError, AnalogFilterbankEngineState, AnalogFilterbankStudioState,
    EnvelopeFollowerConfig, FilterCircuitModel, FilterLfoConfig, FilterNodeConfig,
    FilterResponseMode, FilterRoutingTopology, ModLfoWaveform, PersistedAnalogFilterEnvelope,
    StepFilterSeqConfig,
};

fn test_project() -> Project {
    let name = NonEmptyString::new("Analog Filterbank Studio Test").expect("valid project name");
    let bpm = BpmMilli::new(120_000).expect("valid bpm");
    let sig = TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature");
    Project::new(name, Timebase::new(bpm, sig))
}

fn assert_pos_zero(value: f32, label: &str) {
    assert_eq!(
        value.to_bits(),
        0.0_f32.to_bits(),
        "{label} must normalize negative zero to positive zero"
    );
}

fn is_ident_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn contains_identifier_token(source: &str, token: &str) -> bool {
    let bytes = source.as_bytes();
    let needle = token.as_bytes();
    if needle.is_empty() || needle.len() > bytes.len() {
        return false;
    }
    for (idx, window) in bytes.windows(needle.len()).enumerate() {
        if window == needle {
            let end = idx + needle.len();
            let before_ok = idx == 0 || !is_ident_char(bytes[idx - 1]);
            let after_ok = end == bytes.len() || !is_ident_char(bytes[end]);
            if before_ok && after_ok {
                return true;
            }
        }
    }
    false
}

fn assert_non_finite_rejected(state: &AnalogFilterbankStudioState, case: &str) {
    let err = state.validate().expect_err(case);
    assert!(
        matches!(err, AnalogFilterModelError::NonFiniteFloat { .. }),
        "{case}: expected NonFiniteFloat, got {err:?}"
    );
}

fn assert_out_of_range_rejected(state: &AnalogFilterbankStudioState, case: &str) {
    let err = state.validate().expect_err(case);
    assert!(
        matches!(err, AnalogFilterModelError::InvalidParameterRange { .. }),
        "{case}: expected InvalidParameterRange, got {err:?}"
    );
}

fn canonical_engine_fixture() -> AnalogFilterbankEngineState {
    let mut engine = AnalogFilterbankStudioState::default()
        .active_engine()
        .clone();
    engine.routing = FilterRoutingTopology::MidSideMatrix;
    engine.feedback_amount = 0.62;
    engine.input_gain_db = -3.5;
    engine.output_trim_db = 1.25;
    engine.dry_wet_mix = 0.78;
    engine.active_preset_id = 42;
    engine.nodes[0] = FilterNodeConfig {
        enabled: true,
        circuit: FilterCircuitModel::MoogLadder24,
        response: FilterResponseMode::LowPass,
        cutoff_hz: 840.0,
        resonance: 0.55,
        drive_db: 6.5,
        sem_morph: 0.0,
        vowel_morph: 0.0,
        pan: -0.3,
        gain_db: 0.0,
        env_mod_depth: 0.45,
        lfo_mod_depth: -0.25,
        step_mod_depth: 0.35,
    };
    engine.nodes[1] = FilterNodeConfig {
        enabled: true,
        circuit: FilterCircuitModel::SemStateVariable,
        response: FilterResponseMode::BandPass,
        cutoff_hz: 2450.0,
        resonance: 0.42,
        drive_db: 0.0,
        sem_morph: 0.5,
        vowel_morph: 0.0,
        pan: 0.4,
        gain_db: 1.5,
        env_mod_depth: -0.2,
        lfo_mod_depth: 0.3,
        step_mod_depth: 0.1,
    };
    engine.nodes[2] = FilterNodeConfig {
        enabled: true,
        circuit: FilterCircuitModel::TripleFormantVowel,
        response: FilterResponseMode::Notch,
        cutoff_hz: 1500.0,
        resonance: 0.6,
        drive_db: 2.0,
        sem_morph: 0.25,
        vowel_morph: 2.5,
        pan: 0.0,
        gain_db: -1.0,
        env_mod_depth: 0.1,
        lfo_mod_depth: 0.2,
        step_mod_depth: -0.15,
    };
    engine.envelope = EnvelopeFollowerConfig {
        enabled: true,
        attack_ms: 12.0,
        release_ms: 180.0,
        sensitivity: 1.25,
        sidechain_highpass_hz: 120.0,
    };
    engine.lfo = FilterLfoConfig {
        enabled: true,
        waveform: ModLfoWaveform::Triangle,
        rate_hz: 2.5,
        tempo_sync: true,
        sync_division_index: 6,
        stereo_phase_deg: 90.0,
    };
    engine.sequencer = StepFilterSeqConfig {
        enabled: true,
        active_steps: 8,
        rate_division_index: 3,
        glide_ms: 25.0,
        swing: 0.2,
        steps: [
            0.0, 0.25, 0.5, 0.75, 1.0, -0.5, -0.25, 0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8,
        ],
    };
    engine
}

#[test]
fn default_state_validates_and_matches_analog_ladder_voicing() {
    let state = AnalogFilterbankStudioState::default();
    assert_eq!(state.schema_version, ANAFILT_SCHEMA_VERSION);
    assert_eq!(state.schema_version, 1);
    assert_eq!(state.active_slot, AbSlot::SlotA);
    assert_eq!(state.selected_node, 0);

    let engine = state.active_engine();
    assert_eq!(engine.routing, FilterRoutingTopology::Serial);
    assert_eq!(engine.nodes.len(), ANAFILT_NODE_COUNT);

    let n0 = &engine.nodes[0];
    assert!(n0.enabled);
    assert_eq!(n0.circuit, FilterCircuitModel::MoogLadder24);
    assert_eq!(n0.response, FilterResponseMode::LowPass);
    assert_eq!(n0.cutoff_hz.to_bits(), 1200.0_f32.to_bits());
    assert_eq!(n0.resonance.to_bits(), 0.35_f32.to_bits());
    assert_eq!(n0.drive_db.to_bits(), 4.0_f32.to_bits());

    let n1 = &engine.nodes[1];
    assert!(n1.enabled);
    assert_eq!(n1.circuit, FilterCircuitModel::SemStateVariable);
    assert_eq!(n1.cutoff_hz.to_bits(), 3200.0_f32.to_bits());

    assert!(!engine.nodes[2].enabled);
    assert!(!engine.nodes[3].enabled);
    assert!(state.validate().is_ok());
}

#[test]
fn sanitize_clamps_all_nodes_modulators_and_recovers_nan_inf() {
    let mut state = AnalogFilterbankStudioState {
        schema_version: 99,
        selected_node: 99,
        ..AnalogFilterbankStudioState::default()
    };

    {
        let engine = state.active_engine_mut();
        engine.feedback_amount = f32::INFINITY;
        engine.input_gain_db = f32::NEG_INFINITY;
        engine.output_trim_db = f32::NAN;
        engine.dry_wet_mix = -0.0;

        engine.nodes[0].cutoff_hz = f32::NAN;
        engine.nodes[0].resonance = f32::INFINITY;
        engine.nodes[0].drive_db = f32::NEG_INFINITY;
        engine.nodes[0].sem_morph = 3.0;
        engine.nodes[0].vowel_morph = 9.0;
        engine.nodes[0].pan = -0.0;
        engine.nodes[0].gain_db = 100.0;
        engine.nodes[0].env_mod_depth = -5.0;
        engine.nodes[0].lfo_mod_depth = 5.0;
        engine.nodes[0].step_mod_depth = f32::NAN;

        engine.nodes[1].cutoff_hz = 1.0;
        engine.nodes[1].resonance = -0.5;
        engine.nodes[1].drive_db = 99.0;
        engine.nodes[1].sem_morph = -1.0;
        engine.nodes[1].vowel_morph = -2.0;
        engine.nodes[1].pan = -3.0;
        engine.nodes[1].gain_db = -99.0;
        engine.nodes[1].env_mod_depth = f32::INFINITY;
        engine.nodes[1].lfo_mod_depth = f32::NEG_INFINITY;
        engine.nodes[1].step_mod_depth = -0.0;

        engine.nodes[2].cutoff_hz = 100_000.0;
        engine.nodes[2].resonance = 2.0;
        engine.nodes[2].drive_db = -99.0;
        engine.nodes[2].sem_morph = f32::NAN;
        engine.nodes[2].vowel_morph = f32::INFINITY;
        engine.nodes[2].pan = 9.0;
        engine.nodes[2].gain_db = f32::NAN;
        engine.nodes[2].env_mod_depth = -0.0;
        engine.nodes[2].lfo_mod_depth = -0.0;
        engine.nodes[2].step_mod_depth = 9.0;

        engine.nodes[3].cutoff_hz = f32::NEG_INFINITY;
        engine.nodes[3].resonance = f32::NAN;
        engine.nodes[3].drive_db = -0.0;
        engine.nodes[3].gain_db = -0.0;
        engine.nodes[3].env_mod_depth = 2.0;
        engine.nodes[3].lfo_mod_depth = -2.0;
        engine.nodes[3].step_mod_depth = -9.0;
        engine.nodes[3].pan = f32::INFINITY;

        engine.envelope.attack_ms = f32::NAN;
        engine.envelope.release_ms = f32::INFINITY;
        engine.envelope.sensitivity = -0.0;
        engine.envelope.sidechain_highpass_hz = 5.0;

        engine.lfo.rate_hz = f32::INFINITY;
        engine.lfo.sync_division_index = 255;
        engine.lfo.stereo_phase_deg = 720.0;

        engine.sequencer.active_steps = 1;
        engine.sequencer.rate_division_index = 99;
        engine.sequencer.glide_ms = -0.0;
        engine.sequencer.swing = 1.5;
        engine.sequencer.steps[0] = f32::NAN;
        engine.sequencer.steps[1] = f32::INFINITY;
        engine.sequencer.steps[2] = f32::NEG_INFINITY;
        engine.sequencer.steps[3] = -0.0;
        engine.sequencer.steps[4] = 9.0;
        engine.sequencer.steps[5] = -9.0;
    }

    state.sanitize();
    assert!(state.validate().is_ok());
    assert_eq!(state.schema_version, ANAFILT_SCHEMA_VERSION);
    assert_eq!(state.selected_node, (ANAFILT_NODE_COUNT - 1) as u8);

    let engine = state.active_engine();
    assert_pos_zero(engine.dry_wet_mix, "dry_wet_mix");
    assert_pos_zero(engine.nodes[0].pan, "nodes[0].pan");
    assert_pos_zero(engine.nodes[1].step_mod_depth, "nodes[1].step_mod_depth");
    assert_pos_zero(engine.nodes[2].env_mod_depth, "nodes[2].env_mod_depth");
    assert_pos_zero(engine.nodes[2].lfo_mod_depth, "nodes[2].lfo_mod_depth");
    assert_pos_zero(engine.nodes[3].drive_db, "nodes[3].drive_db");
    assert_pos_zero(engine.nodes[3].gain_db, "nodes[3].gain_db");
    assert_pos_zero(engine.envelope.sensitivity, "envelope.sensitivity");
    assert_pos_zero(engine.sequencer.glide_ms, "sequencer.glide_ms");
    assert_pos_zero(engine.sequencer.steps[3], "sequencer.steps[3]");

    assert_eq!(engine.nodes[0].sem_morph.to_bits(), 1.0_f32.to_bits());
    assert_eq!(engine.nodes[0].vowel_morph.to_bits(), 4.0_f32.to_bits());
    assert_eq!(engine.nodes[0].gain_db.to_bits(), 12.0_f32.to_bits());
    assert_eq!(engine.nodes[1].cutoff_hz.to_bits(), 20.0_f32.to_bits());
    assert_eq!(engine.nodes[1].drive_db.to_bits(), 24.0_f32.to_bits());
    assert_eq!(engine.nodes[1].gain_db.to_bits(), (-24.0_f32).to_bits());
    assert_eq!(engine.nodes[2].cutoff_hz.to_bits(), 20_000.0_f32.to_bits());
    assert_eq!(engine.nodes[2].resonance.to_bits(), 0.99_f32.to_bits());
    assert_eq!(
        engine.envelope.sidechain_highpass_hz.to_bits(),
        20.0_f32.to_bits()
    );
    assert_eq!(engine.lfo.sync_division_index, 15);
    assert_eq!(engine.lfo.stereo_phase_deg.to_bits(), 360.0_f32.to_bits());
    assert_eq!(engine.sequencer.active_steps, 2);
    assert_eq!(engine.sequencer.rate_division_index, 11);
    assert_eq!(engine.sequencer.swing.to_bits(), 0.75_f32.to_bits());
    assert_eq!(engine.sequencer.steps[4].to_bits(), 1.0_f32.to_bits());
    assert_eq!(engine.sequencer.steps[5].to_bits(), (-1.0_f32).to_bits());

    state.active_engine_mut().sequencer.active_steps = (ANAFILT_STEP_COUNT + 10) as u8;
    state.sanitize();
    assert_eq!(
        state.active_engine().sequencer.active_steps,
        ANAFILT_STEP_COUNT as u8
    );
    assert!(state.validate().is_ok());
}

#[test]
fn validate_rejects_out_of_range_and_non_finite_params() {
    let bad_schema = AnalogFilterbankStudioState {
        schema_version: ANAFILT_SCHEMA_VERSION + 1,
        ..AnalogFilterbankStudioState::default()
    };
    assert_eq!(
        bad_schema.validate(),
        Err(AnalogFilterModelError::UnsupportedSchemaVersion(
            ANAFILT_SCHEMA_VERSION + 1
        ))
    );

    let mut bad_node_nan = AnalogFilterbankStudioState::default();
    bad_node_nan.active_engine_mut().nodes[0].cutoff_hz = f32::NAN;
    assert_non_finite_rejected(&bad_node_nan, "node cutoff NaN");

    let mut bad_engine_inf = AnalogFilterbankStudioState::default();
    bad_engine_inf.active_engine_mut().feedback_amount = f32::INFINITY;
    assert_non_finite_rejected(&bad_engine_inf, "engine feedback Inf");

    let mut bad_env_nan = AnalogFilterbankStudioState::default();
    bad_env_nan.active_engine_mut().envelope.attack_ms = f32::NAN;
    assert_non_finite_rejected(&bad_env_nan, "envelope attack NaN");

    let mut bad_lfo_inf = AnalogFilterbankStudioState::default();
    bad_lfo_inf.active_engine_mut().lfo.rate_hz = f32::NEG_INFINITY;
    assert_non_finite_rejected(&bad_lfo_inf, "lfo rate -Inf");

    let mut bad_seq_nan = AnalogFilterbankStudioState::default();
    bad_seq_nan.active_engine_mut().sequencer.steps[0] = f32::NAN;
    assert_non_finite_rejected(&bad_seq_nan, "sequencer step NaN");

    let bad_selected = AnalogFilterbankStudioState {
        selected_node: ANAFILT_NODE_COUNT as u8,
        ..AnalogFilterbankStudioState::default()
    };
    assert_out_of_range_rejected(&bad_selected, "selected_node out of range");

    let mut bad_node_range = AnalogFilterbankStudioState::default();
    bad_node_range.active_engine_mut().nodes[0].cutoff_hz = 1.0;
    assert_out_of_range_rejected(&bad_node_range, "node cutoff below min");

    let mut bad_engine_range = AnalogFilterbankStudioState::default();
    bad_engine_range.active_engine_mut().dry_wet_mix = 1.5;
    assert_out_of_range_rejected(&bad_engine_range, "dry_wet_mix above max");

    let mut bad_env_range = AnalogFilterbankStudioState::default();
    bad_env_range.active_engine_mut().envelope.release_ms = -10.0;
    assert_out_of_range_rejected(&bad_env_range, "envelope release below min");

    let mut bad_lfo_range = AnalogFilterbankStudioState::default();
    bad_lfo_range.active_engine_mut().lfo.sync_division_index = 16;
    assert_out_of_range_rejected(&bad_lfo_range, "lfo sync_division_index out of range");

    let mut bad_seq_steps = AnalogFilterbankStudioState::default();
    bad_seq_steps.active_engine_mut().sequencer.active_steps = 1;
    assert_out_of_range_rejected(&bad_seq_steps, "sequencer active_steps below 2");

    let mut bad_seq_div = AnalogFilterbankStudioState::default();
    bad_seq_div
        .active_engine_mut()
        .sequencer
        .rate_division_index = 12;
    assert_out_of_range_rejected(&bad_seq_div, "sequencer rate_division_index above 11");

    let mut bad_seq_val = AnalogFilterbankStudioState::default();
    bad_seq_val.active_engine_mut().sequencer.steps[ANAFILT_STEP_COUNT - 1] = 2.5;
    assert_out_of_range_rejected(&bad_seq_val, "sequencer step out of range");
}

#[test]
fn ab_slot_switch_copy_and_swap_are_isolated_and_exact() {
    let mut state = AnalogFilterbankStudioState::default();
    let default_b_cutoff = state.slot_b.nodes[0].cutoff_hz;

    assert_eq!(state.active_slot, AbSlot::SlotA);
    state.active_engine_mut().nodes[0].cutoff_hz = 640.0;
    state.active_engine_mut().feedback_amount = 0.7;

    state.switch_slot(AbSlot::SlotB);
    assert_eq!(state.active_slot, AbSlot::SlotB);
    assert_eq!(
        state.active_engine().nodes[0].cutoff_hz.to_bits(),
        default_b_cutoff.to_bits()
    );

    state.switch_slot(AbSlot::SlotA);
    assert_eq!(state.active_slot, AbSlot::SlotA);
    state.copy_active_to_inactive();

    state.switch_slot(AbSlot::SlotB);
    assert_eq!(state.active_slot, AbSlot::SlotB);
    assert_eq!(
        state.active_engine().nodes[0].cutoff_hz.to_bits(),
        640.0_f32.to_bits()
    );
    assert_eq!(
        state.active_engine().feedback_amount.to_bits(),
        0.7_f32.to_bits()
    );

    state.active_engine_mut().nodes[0].cutoff_hz = 2200.0;
    state.switch_slot(AbSlot::SlotA);
    assert_eq!(
        state.active_engine().nodes[0].cutoff_hz.to_bits(),
        640.0_f32.to_bits()
    );

    state.swap_slots();
    assert_eq!(
        state.active_engine().nodes[0].cutoff_hz.to_bits(),
        2200.0_f32.to_bits()
    );
    state.switch_slot(AbSlot::SlotB);
    assert_eq!(
        state.active_engine().nodes[0].cutoff_hz.to_bits(),
        640.0_f32.to_bits()
    );
}

#[test]
fn envelope_roundtrip_is_bit_exact_and_deterministic() {
    let mut state = AnalogFilterbankStudioState::default();
    *state.active_engine_mut() = canonical_engine_fixture();
    state.switch_slot(AbSlot::SlotB);
    state.active_engine_mut().routing = FilterRoutingTopology::DualStereoSplit;
    state.active_engine_mut().dry_wet_mix = -0.0;
    state.switch_slot(AbSlot::SlotA);

    let env1 = state.to_envelope().expect("first envelope export succeeds");
    assert_eq!(
        env1.fnv1a_checksum,
        fnv1a_64(env1.payload_canonical_json.as_bytes())
    );

    let decoded =
        AnalogFilterbankStudioState::from_envelope(&env1).expect("envelope decode succeeds");
    let env2 = decoded
        .to_envelope()
        .expect("second envelope export succeeds");

    assert_eq!(env1.schema_version, env2.schema_version);
    assert_eq!(env1.payload_canonical_json, env2.payload_canonical_json);
    assert_eq!(env1.fnv1a_checksum, env2.fnv1a_checksum);
}

#[test]
fn envelope_detects_tampered_checksum_mismatch() {
    let state = AnalogFilterbankStudioState::default();
    let mut bad_checksum = state.to_envelope().expect("export envelope");
    let original = bad_checksum.fnv1a_checksum;
    bad_checksum.fnv1a_checksum = original ^ 1;
    assert_eq!(
        AnalogFilterbankStudioState::from_envelope(&bad_checksum),
        Err(AnalogFilterModelError::ChecksumMismatch {
            expected: original ^ 1,
            actual: original,
        })
    );

    let mut bad_payload = state.to_envelope().expect("export envelope");
    bad_payload.payload_canonical_json.push(' ');
    let actual = fnv1a_64(bad_payload.payload_canonical_json.as_bytes());
    assert_eq!(
        AnalogFilterbankStudioState::from_envelope(&bad_payload),
        Err(AnalogFilterModelError::ChecksumMismatch {
            expected: bad_payload.fnv1a_checksum,
            actual,
        })
    );
}

#[test]
fn envelope_rejects_unsupported_schema_version() {
    let state = AnalogFilterbankStudioState::default();
    let base: PersistedAnalogFilterEnvelope = state.to_envelope().expect("export envelope");

    let mut v99 = base.clone();
    v99.schema_version = 99;
    assert_eq!(
        AnalogFilterbankStudioState::from_envelope(&v99),
        Err(AnalogFilterModelError::UnsupportedSchemaVersion(99))
    );

    let mut v0 = base;
    v0.schema_version = 0;
    assert_eq!(
        AnalogFilterbankStudioState::from_envelope(&v0),
        Err(AnalogFilterModelError::UnsupportedSchemaVersion(0))
    );
}

#[test]
fn project_extra_fields_save_and_load_roundtrip() {
    let mut project = test_project();
    let unrelated_key = "unrelated_plugin_state_v1".to_owned();
    let unrelated_val = serde_json::json!({ "keep": true });
    project
        .extra_fields
        .insert(unrelated_key.clone(), unrelated_val.clone());

    let mut state = AnalogFilterbankStudioState::default();
    *state.active_engine_mut() = canonical_engine_fixture();
    state
        .save_to_project(&mut project)
        .expect("save state to project");

    assert_eq!(
        project.extra_fields.get(&unrelated_key),
        Some(&unrelated_val)
    );
    assert!(project.extra_fields.contains_key(ANAFILT_EXTRA_FIELD_KEY));

    let loaded = AnalogFilterbankStudioState::load_from_project(&project)
        .expect("load state from project")
        .expect("saved state exists");
    assert_eq!(loaded, state);

    let corrupt_payload = "{broken".to_owned();
    let corrupt_env = PersistedAnalogFilterEnvelope {
        schema_version: ANAFILT_SCHEMA_VERSION,
        fnv1a_checksum: fnv1a_64(corrupt_payload.as_bytes()),
        payload_canonical_json: corrupt_payload,
    };
    let corrupt_err = AnalogFilterbankStudioState::from_envelope(&corrupt_env)
        .expect_err("corrupt json must fail");
    assert_eq!(corrupt_err, AnalogFilterModelError::InvalidEnvelopeFormat);
    assert!(!corrupt_err.to_string().is_empty());

    project.extra_fields.insert(
        ANAFILT_EXTRA_FIELD_KEY.to_owned(),
        serde_json::json!("not_an_envelope"),
    );
    let invalid_format_err = AnalogFilterbankStudioState::load_from_project(&project)
        .expect_err("non-object envelope must fail");
    assert_eq!(
        invalid_format_err,
        AnalogFilterModelError::InvalidEnvelopeFormat
    );
    assert!(!invalid_format_err.to_string().is_empty());
}

#[test]
fn project_without_anafilt_field_loads_none() {
    let project = test_project();
    let loaded = AnalogFilterbankStudioState::load_from_project(&project)
        .expect("empty project load succeeds");
    assert!(loaded.is_none());
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("analog_filterbank_model");

    let mut rs_files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read analog_filterbank_model directory") {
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
