use crate::autosave::fnv1a_64;
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    AbSlot, AdaaOrder, CrossoverPhaseMode, PersistedSaturatorEnvelope, SATURATOR_BAND_COUNT,
    SATURATOR_EXTRA_FIELD_KEY, SATURATOR_SCHEMA_VERSION, SaturationTopology, SaturatorEngineState,
    SaturatorModelError, SaturatorStudioState,
};

fn test_project() -> Project {
    let name = NonEmptyString::new("Saturator Studio Test").expect("valid project name");
    let bpm = BpmMilli::new(120_000).expect("valid bpm");
    let sig = TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature");
    Project::new(name, Timebase::new(bpm, sig))
}

fn contains_identifier_token(haystack: &str, token: &str) -> bool {
    let bytes = haystack.as_bytes();
    let token_bytes = token.as_bytes();
    if token_bytes.is_empty() || bytes.len() < token_bytes.len() {
        return false;
    }
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut i = 0usize;
    while i + token_bytes.len() <= bytes.len() {
        if &bytes[i..i + token_bytes.len()] == token_bytes {
            let left_ok = i == 0 || !is_ident(bytes[i - 1]);
            let right_ok =
                i + token_bytes.len() == bytes.len() || !is_ident(bytes[i + token_bytes.len()]);
            if left_ok && right_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

#[test]
fn default_state_is_valid_and_monotonic() {
    let state = SaturatorStudioState::default();
    assert_eq!(state.schema_version, SATURATOR_SCHEMA_VERSION);
    assert_eq!(state.active_slot, AbSlot::SlotA);
    assert_eq!(state.selected_band, 0);
    assert_eq!(state.slot_a.split_hz, [160.0, 1200.0, 5600.0]);
    assert_eq!(state.slot_b.split_hz, [160.0, 1200.0, 5600.0]);
    assert_eq!(state.slot_a.bands.len(), SATURATOR_BAND_COUNT);
    assert!(state.validate().is_ok());
    assert!(state.slot_a.split_hz[0] >= 40.0);
    assert!(state.slot_a.split_hz[1] >= state.slot_a.split_hz[0] * 1.25);
    assert!(state.slot_a.split_hz[2] >= state.slot_a.split_hz[1] * 1.25);
    assert!(state.slot_a.split_hz[2] <= 18_000.0);
}

#[test]
fn sanitize_clamps_nan_inf_and_unordered_splits() {
    let mut state = SaturatorStudioState {
        selected_band: 99,
        ..SaturatorStudioState::default()
    };
    state.slot_a.split_hz = [5000.0, 200.0, 100.0];
    state.slot_a.input_trim_db = f32::NAN;
    state.slot_a.output_trim_db = f32::INFINITY;
    state.slot_a.global_mix = f32::NEG_INFINITY;
    state.slot_a.bands[0].drive_db = 120.0;
    state.slot_a.bands[0].bias_dc = -5.0;
    state.slot_a.bands[0].dynamics_depth = f32::NAN;
    state.slot_a.bands[0].env_attack_ms = 0.01;
    state.slot_a.bands[0].env_release_ms = 9999.0;
    state.slot_a.bands[0].ms_ratio = 4.0;
    state.slot_a.bands[0].band_mix = -0.5;
    state.slot_a.bands[0].output_trim_db = -99.0;

    state.slot_b.split_hz = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];

    state.sanitize();

    assert!(state.validate().is_ok());
    assert!(state.selected_band < SATURATOR_BAND_COUNT as u8);
    assert!(state.slot_a.split_hz[0] >= 40.0);
    assert!(state.slot_a.split_hz[1] >= state.slot_a.split_hz[0] * 1.25);
    assert!(state.slot_a.split_hz[2] >= state.slot_a.split_hz[1] * 1.25);
    assert!(state.slot_a.split_hz[2] <= 18_000.0);
    assert_eq!(state.slot_a.bands[0].drive_db.to_bits(), 36.0_f32.to_bits());
    assert_eq!(
        state.slot_a.bands[0].bias_dc.to_bits(),
        (-1.0_f32).to_bits()
    );
    assert_eq!(state.slot_a.bands[0].ms_ratio.to_bits(), 1.0_f32.to_bits());
    assert_eq!(
        state.slot_a.bands[0].env_attack_ms.to_bits(),
        0.5_f32.to_bits()
    );
    assert_eq!(
        state.slot_a.bands[0].env_release_ms.to_bits(),
        2000.0_f32.to_bits()
    );
    assert_eq!(state.slot_a.bands[0].band_mix.to_bits(), 0.0_f32.to_bits());
    assert_eq!(
        state.slot_a.bands[0].output_trim_db.to_bits(),
        (-24.0_f32).to_bits()
    );
    assert_eq!(state.slot_b.split_hz, [160.0, 1200.0, 5600.0]);
}

#[test]
fn validate_rejects_non_finite_and_invalid_schema() {
    let mut bad_schema = SaturatorStudioState {
        schema_version: 99,
        ..SaturatorStudioState::default()
    };
    assert_eq!(
        bad_schema.validate(),
        Err(SaturatorModelError::UnsupportedSchemaVersion(99))
    );
    bad_schema.schema_version = 0;
    assert_eq!(
        bad_schema.validate(),
        Err(SaturatorModelError::UnsupportedSchemaVersion(0))
    );

    let mut nan_state = SaturatorStudioState::default();
    nan_state.slot_a.bands[2].drive_db = f32::NAN;
    assert_eq!(
        nan_state.validate(),
        Err(SaturatorModelError::NonFiniteParameter)
    );

    let mut inf_state = SaturatorStudioState::default();
    inf_state.slot_b.split_hz[1] = f32::INFINITY;
    assert_eq!(
        inf_state.validate(),
        Err(SaturatorModelError::NonFiniteParameter)
    );

    let bad_split = SaturatorEngineState {
        split_hz: [1000.0, 1100.0, 5000.0],
        ..SaturatorEngineState::default()
    };
    assert_eq!(
        bad_split.validate(),
        Err(SaturatorModelError::NonFiniteParameter)
    );

    let bad_band_idx = SaturatorStudioState {
        selected_band: 4,
        ..SaturatorStudioState::default()
    };
    assert_eq!(
        bad_band_idx.validate(),
        Err(SaturatorModelError::NonFiniteParameter)
    );
}

#[test]
fn deterministic_byte_roundtrip_and_checksum() {
    let mut state = SaturatorStudioState {
        active_slot: AbSlot::SlotB,
        selected_band: 2,
        ..SaturatorStudioState::default()
    };
    state.slot_a.crossover_mode = CrossoverPhaseMode::LinearPhaseFirLr4;
    state.slot_a.bands[0].topology = SaturationTopology::Transformer;
    state.slot_a.bands[0].drive_db = 14.5;
    state.slot_a.bands[1].topology = SaturationTopology::Wavefolder;
    state.slot_a.bands[1].adaa_order = AdaaOrder::SecondOrder;
    state.slot_b.bands[3].topology = SaturationTopology::Bitcrusher;
    state.slot_b.bands[3].ms_ratio = -0.35;
    state.slot_b.active_preset_id = 7;

    let env1 = state.to_envelope().expect("serialize envelope 1");
    let mut project = test_project();
    state
        .save_to_project(&mut project)
        .expect("save to project");

    let loaded = SaturatorStudioState::load_from_project(&project)
        .expect("load from project")
        .expect("state present");
    assert_eq!(loaded, state);

    let env2 = loaded.to_envelope().expect("serialize envelope 2");
    assert_eq!(env1.payload_canonical_json, env2.payload_canonical_json);
    assert_eq!(env1.fnv1a_checksum, env2.fnv1a_checksum);
    assert_eq!(
        env1.fnv1a_checksum,
        fnv1a_64(env1.payload_canonical_json.as_bytes())
    );
}

#[test]
fn project_extra_fields_isolation() {
    let mut project = test_project();
    assert_eq!(
        SaturatorStudioState::load_from_project(&project).expect("empty load"),
        None
    );

    project.extra_fields.insert(
        "other_studio_v1".to_owned(),
        serde_json::json!({ "keep": true, "count": 42 }),
    );
    project.extra_fields.insert(
        "user_note".to_owned(),
        serde_json::Value::String("untouched".to_owned()),
    );

    let state = SaturatorStudioState::default();
    state.save_to_project(&mut project).expect("save saturator");

    assert!(project.extra_fields.contains_key(SATURATOR_EXTRA_FIELD_KEY));
    assert_eq!(
        project.extra_fields.get("other_studio_v1"),
        Some(&serde_json::json!({ "keep": true, "count": 42 }))
    );
    assert_eq!(
        project.extra_fields.get("user_note"),
        Some(&serde_json::Value::String("untouched".to_owned()))
    );
}

#[test]
fn tampered_checksum_returns_error() {
    let state = SaturatorStudioState::default();
    let mut env = state.to_envelope().expect("to_envelope");
    let original_checksum = env.fnv1a_checksum;

    env.fnv1a_checksum = original_checksum.wrapping_add(1);
    let err = SaturatorStudioState::from_envelope(&env).expect_err("must reject bad checksum");
    assert_eq!(
        err,
        SaturatorModelError::ChecksumMismatch {
            expected: original_checksum.wrapping_add(1),
            actual: original_checksum,
        }
    );

    let mut tampered_payload = state.to_envelope().expect("to_envelope");
    tampered_payload.payload_canonical_json.push(' ');
    let expected_actual = fnv1a_64(tampered_payload.payload_canonical_json.as_bytes());
    let err_payload = SaturatorStudioState::from_envelope(&tampered_payload)
        .expect_err("must reject tampered payload");
    assert_eq!(
        err_payload,
        SaturatorModelError::ChecksumMismatch {
            expected: tampered_payload.fnv1a_checksum,
            actual: expected_actual,
        }
    );
}

#[test]
fn corrupt_json_returns_invalid_json_error() {
    let corrupt_payload = "{not valid json".to_owned();
    let checksum = fnv1a_64(corrupt_payload.as_bytes());
    let env = PersistedSaturatorEnvelope {
        schema_version: SATURATOR_SCHEMA_VERSION,
        payload_canonical_json: corrupt_payload,
        fnv1a_checksum: checksum,
    };
    let err = SaturatorStudioState::from_envelope(&env).expect_err("must reject corrupt json");
    assert!(matches!(err, SaturatorModelError::InvalidJson(_)));
    assert!(!err.to_string().is_empty());

    let mut project = test_project();
    project.extra_fields.insert(
        SATURATOR_EXTRA_FIELD_KEY.to_owned(),
        serde_json::json!("not_an_envelope"),
    );
    let project_err = SaturatorStudioState::load_from_project(&project)
        .expect_err("must reject corrupt project field");
    assert!(matches!(project_err, SaturatorModelError::InvalidJson(_)));
}

#[test]
fn ab_slot_copy_and_swap_isolation() {
    let mut state = SaturatorStudioState::default();
    state.active_engine_mut().bands[0].drive_db = 18.0;
    state.active_engine_mut().bands[0].topology = SaturationTopology::Pentode;

    state.copy_active_to_inactive();
    assert_eq!(state.slot_b.bands[0].drive_db.to_bits(), 18.0_f32.to_bits());
    assert_eq!(state.slot_b.bands[0].topology, SaturationTopology::Pentode);

    state.switch_slot(AbSlot::SlotB);
    state.active_engine_mut().bands[0].drive_db = 3.0;
    state.active_engine_mut().bands[0].topology = SaturationTopology::Jfet;
    assert_eq!(state.slot_a.bands[0].drive_db.to_bits(), 18.0_f32.to_bits());
    assert_eq!(state.slot_a.bands[0].topology, SaturationTopology::Pentode);
    assert_eq!(
        state.active_engine().bands[0].topology,
        SaturationTopology::Jfet
    );

    state.swap_slots();
    assert_eq!(state.slot_a.bands[0].topology, SaturationTopology::Jfet);
    assert_eq!(state.slot_b.bands[0].topology, SaturationTopology::Pentode);
    assert_eq!(
        state.active_engine().bands[0].topology,
        SaturationTopology::Pentode
    );

    state.active_engine_mut().bands[0].drive_db = 24.0;
    assert_eq!(state.slot_a.bands[0].drive_db.to_bits(), 3.0_f32.to_bits());
    assert_eq!(state.slot_b.bands[0].drive_db.to_bits(), 24.0_f32.to_bits());
}

#[test]
fn band_flags_and_ms_dynamics_bounds() {
    let topologies = [
        SaturationTopology::Triode,
        SaturationTopology::Pentode,
        SaturationTopology::Jfet,
        SaturationTopology::Transformer,
        SaturationTopology::Wavefolder,
        SaturationTopology::Bitcrusher,
    ];
    let adaa_orders = [
        AdaaOrder::Off,
        AdaaOrder::FirstOrder,
        AdaaOrder::SecondOrder,
    ];
    let phase_modes = [
        CrossoverPhaseMode::MinimumPhaseLr4,
        CrossoverPhaseMode::LinearPhaseFirLr4,
    ];

    for (idx, topology) in topologies.iter().enumerate() {
        let mut engine = SaturatorEngineState {
            crossover_mode: phase_modes[idx % phase_modes.len()],
            ..SaturatorEngineState::default()
        };
        let band = &mut engine.bands[idx % SATURATOR_BAND_COUNT];
        band.topology = *topology;
        band.adaa_order = adaa_orders[idx % adaa_orders.len()];
        band.solo = idx % 2 == 0;
        band.mute = idx % 3 == 0;
        band.bypass = idx % 2 == 1;
        band.dynamics_depth = -1.5 + (idx as f32) * 0.7;
        band.ms_ratio = 1.5 - (idx as f32) * 0.7;
        band.env_attack_ms = 0.1 + (idx as f32) * 80.0;
        band.env_release_ms = 5.0 + (idx as f32) * 600.0;
        engine.sanitize();
        assert!(engine.validate().is_ok());

        let clean = &engine.bands[idx % SATURATOR_BAND_COUNT];
        assert!(clean.dynamics_depth >= -1.0 && clean.dynamics_depth <= 1.0);
        assert!(clean.ms_ratio >= -1.0 && clean.ms_ratio <= 1.0);
        assert!(clean.env_attack_ms >= 0.5 && clean.env_attack_ms <= 250.0);
        assert!(clean.env_release_ms >= 10.0 && clean.env_release_ms <= 2000.0);
    }
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("multiband_saturator_model");
    let entries = std::fs::read_dir(&module_dir).expect("read multiband_saturator_model dir");

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let star_slash = concat!("*", "/");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let content = std::fs::read_to_string(&path).expect("read source file");

        assert!(
            !content.contains(slash_slash),
            "line comment found in {path:?}"
        );
        assert!(
            !content.contains(slash_star),
            "block comment start found in {path:?}"
        );
        assert!(
            !content.contains(star_slash),
            "block comment end found in {path:?}"
        );
        assert!(
            !contains_identifier_token(&content, kw_u),
            "forbidden {kw_u} in {path:?}"
        );
        assert!(
            !contains_identifier_token(&content, kw_e),
            "forbidden {kw_e} in {path:?}"
        );
        assert!(
            !contains_identifier_token(&content, kw_hm),
            "forbidden {kw_hm} in {path:?}"
        );
        assert!(
            !contains_identifier_token(&content, kw_hs),
            "forbidden {kw_hs} in {path:?}"
        );

        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden unwrap in prod file {path:?}"
            );
            assert!(
                !content.contains(call_ex),
                "forbidden expect in prod file {path:?}"
            );
            assert!(
                !content.contains(macro_p),
                "forbidden panic! in prod file {path:?}"
            );
            assert!(
                !content.contains(macro_t),
                "forbidden todo! in prod file {path:?}"
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden unimplemented! in prod file {path:?}"
            );
        }
    }

    assert!(
        checked_files >= 5,
        "expected at least 5 .rs files in multiband_saturator_model, found {checked_files}"
    );
}
