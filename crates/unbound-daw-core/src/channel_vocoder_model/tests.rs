use std::fs;
use std::path::Path;

use crate::autosave::fnv1a_64;
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    AbSlot, BandCountPreset, BandScaleDistribution, CarrierSourceKind, PersistedVocoderEnvelope,
    UnvoicedSibilanceMode, VOCODER_EXTRA_FIELD_KEY, VOCODER_MAX_BANDS, VOCODER_SCHEMA_VERSION,
    VocoderBandStripConfig, VocoderCarrierConfig, VocoderEngineMode, VocoderEngineState,
    VocoderModelError, VocoderStudioState,
};

fn test_project() -> Project {
    let name = NonEmptyString::new("Channel Vocoder Studio Test").expect("valid project name");
    let bpm = BpmMilli::new(120_000).expect("valid bpm");
    let sig = TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature");
    Project::new(name, Timebase::new(bpm, sig))
}

fn assert_engine_in_bounds(engine: &VocoderEngineState) {
    assert!(engine.min_hz.is_finite());
    assert!(engine.max_hz.is_finite());
    assert!((40.0..=400.0).contains(&engine.min_hz));
    assert!((2000.0..=18_000.0).contains(&engine.max_hz));
    assert!(engine.max_hz >= engine.min_hz * 4.0);
    assert!((0.5..=200.0).contains(&engine.env_attack_ms));
    assert!((5.0..=1500.0).contains(&engine.env_release_ms));
    assert!((-12.0..=12.0).contains(&engine.formant_shift_semitones));
    assert!((0.25..=3.0).contains(&engine.bandwidth_scale));
    assert!((8..=16).contains(&engine.lpc_order));
    assert!((0.0..=1.0).contains(&engine.sibilance_sensitivity));
    assert!((-24.0..=12.0).contains(&engine.sibilance_level_db));
    assert!((-2..=2).contains(&engine.carrier.octave_shift));
    assert!((0.0..=50.0).contains(&engine.carrier.detune_cents));
    assert!((0.05..=0.95).contains(&engine.carrier.pulse_width));
    assert!((0.0..=1.0).contains(&engine.carrier.stereo_spread));
    assert!((-36.0..=6.0).contains(&engine.carrier.level_db));
    assert!((0.0..=1.0).contains(&engine.dry_wet_mix));
    assert!((-24.0..=24.0).contains(&engine.output_trim_db));
    assert_eq!(engine.bands.len(), VOCODER_MAX_BANDS);
    for band in &engine.bands {
        assert!((-36.0..=18.0).contains(&band.gain_db));
        assert!((-1.0..=1.0).contains(&band.pan));
    }
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn contains_ident_token(src: &str, token: &str) -> bool {
    src.split(|ch: char| !is_ident_char(ch))
        .any(|part| part == token)
}

#[test]
fn default_state_is_valid_and_within_bounds() {
    let state = VocoderStudioState::default();
    assert_eq!(VOCODER_SCHEMA_VERSION, 1);
    assert_eq!(VOCODER_EXTRA_FIELD_KEY, "channel_vocoder_talkbox_v1");
    assert_eq!(VOCODER_MAX_BANDS, 32);

    assert_eq!(state.schema_version, VOCODER_SCHEMA_VERSION);
    assert_eq!(state.active_slot, AbSlot::SlotA);
    assert_eq!(state.selected_band, 0);

    for engine in [&state.slot_a, &state.slot_b] {
        assert_eq!(engine.mode, VocoderEngineMode::ModernErbBank);
        assert_eq!(engine.band_count, BandCountPreset::Bands32);
        assert_eq!(engine.scale_distribution, BandScaleDistribution::ErbModern);
        assert_eq!(engine.min_hz.to_bits(), 80.0_f32.to_bits());
        assert_eq!(engine.max_hz.to_bits(), 12_000.0_f32.to_bits());
        assert_eq!(engine.lpc_order, 12);
        assert_engine_in_bounds(engine);
    }

    assert!(state.validate().is_ok());
}

#[test]
fn sanitize_clamps_nan_inf_and_invalid_freq_span() {
    let mut state = VocoderStudioState {
        selected_band: u8::MAX,
        ..VocoderStudioState::default()
    };

    state.slot_a.min_hz = f32::NAN;
    state.slot_a.max_hz = f32::INFINITY;
    state.slot_a.env_attack_ms = f32::NEG_INFINITY;
    state.slot_a.env_release_ms = f32::NAN;
    state.slot_a.formant_shift_semitones = 999.0;
    state.slot_a.bandwidth_scale = f32::NAN;
    state.slot_a.lpc_order = 0;
    state.slot_a.sibilance_sensitivity = f32::INFINITY;
    state.slot_a.sibilance_level_db = f32::NEG_INFINITY;
    state.slot_a.carrier = VocoderCarrierConfig {
        source: CarrierSourceKind::SuperSaw,
        octave_shift: 99,
        detune_cents: f32::NAN,
        pulse_width: f32::INFINITY,
        stereo_spread: f32::NEG_INFINITY,
        chord_hold: true,
        level_db: f32::NAN,
    };
    state.slot_a.bands[0] = VocoderBandStripConfig {
        gain_db: f32::INFINITY,
        pan: -5.0,
        mute: true,
        solo: false,
    };
    state.slot_a.bands[VOCODER_MAX_BANDS - 1] = VocoderBandStripConfig {
        gain_db: f32::NEG_INFINITY,
        pan: f32::NAN,
        mute: false,
        solo: true,
    };
    state.slot_a.dry_wet_mix = f32::INFINITY;
    state.slot_a.output_trim_db = f32::NEG_INFINITY;

    state.slot_b.min_hz = 10_000.0;
    state.slot_b.max_hz = 1_000.0;

    state.sanitize();

    assert!(usize::from(state.selected_band) < VOCODER_MAX_BANDS);
    assert_engine_in_bounds(&state.slot_a);
    assert_engine_in_bounds(&state.slot_b);
    assert_eq!(state.slot_b.min_hz.to_bits(), 400.0_f32.to_bits());
    assert_eq!(state.slot_b.max_hz.to_bits(), 2000.0_f32.to_bits());
    assert!(state.validate().is_ok());
}

#[test]
fn validate_rejects_non_finite_and_bad_schema_version() {
    let mut bad_schema = VocoderStudioState {
        schema_version: VOCODER_SCHEMA_VERSION + 1,
        ..VocoderStudioState::default()
    };
    assert_eq!(
        bad_schema.validate(),
        Err(VocoderModelError::UnsupportedSchemaVersion(
            VOCODER_SCHEMA_VERSION + 1
        ))
    );
    bad_schema.schema_version = 0;
    assert_eq!(
        bad_schema.validate(),
        Err(VocoderModelError::UnsupportedSchemaVersion(0))
    );

    let mut nan_attack = VocoderStudioState::default();
    nan_attack.slot_a.env_attack_ms = f32::NAN;
    assert_eq!(
        nan_attack.validate(),
        Err(VocoderModelError::NonFiniteParameter)
    );

    let mut inf_carrier = VocoderStudioState::default();
    inf_carrier.slot_b.carrier.level_db = f32::INFINITY;
    assert_eq!(
        inf_carrier.validate(),
        Err(VocoderModelError::NonFiniteParameter)
    );

    let mut nan_band = VocoderStudioState::default();
    nan_band.slot_a.bands[15].pan = f32::NAN;
    assert_eq!(
        nan_band.validate(),
        Err(VocoderModelError::NonFiniteParameter)
    );

    let mut neg_inf_mix = VocoderStudioState::default();
    neg_inf_mix.slot_a.dry_wet_mix = f32::NEG_INFINITY;
    assert_eq!(
        neg_inf_mix.validate(),
        Err(VocoderModelError::NonFiniteParameter)
    );

    let bad_band = VocoderStudioState {
        selected_band: VOCODER_MAX_BANDS as u8,
        ..VocoderStudioState::default()
    };
    assert_eq!(
        bad_band.validate(),
        Err(VocoderModelError::NonFiniteParameter)
    );
}

#[test]
fn deterministic_byte_roundtrip_and_fnv1a_checksum() {
    let mut state = VocoderStudioState {
        active_slot: AbSlot::SlotB,
        selected_band: 7,
        ..VocoderStudioState::default()
    };
    state.slot_b.mode = VocoderEngineMode::LpcTalkbox;
    state.slot_b.band_count = BandCountPreset::Bands16;
    state.slot_b.scale_distribution = BandScaleDistribution::BarkPerceptual;
    state.slot_b.sibilance_mode = UnvoicedSibilanceMode::NoiseInjection;
    state.slot_b.active_preset_id = 7;
    state.slot_b.bands[7].gain_db = 6.5;
    state.slot_b.bands[7].pan = -0.25;

    let env_first = state.to_envelope().expect("serialize first envelope");
    let env_second = state.to_envelope().expect("serialize second envelope");

    assert_eq!(env_first.schema_version, VOCODER_SCHEMA_VERSION);
    assert_eq!(
        env_first.payload_canonical_json,
        env_second.payload_canonical_json
    );
    assert_eq!(env_first.fnv1a_checksum, env_second.fnv1a_checksum);
    assert_eq!(
        env_first.fnv1a_checksum,
        fnv1a_64(env_first.payload_canonical_json.as_bytes())
    );

    let decoded = VocoderStudioState::from_envelope(&env_first).expect("roundtrip envelope");
    assert_eq!(decoded, state);
}

#[test]
fn project_extra_fields_isolation() {
    let mut project = test_project();
    let other_key = "unrelated_plugin_state_v1".to_owned();
    let other_value = serde_json::json!({ "gain": -3.0, "keep": true });
    project
        .extra_fields
        .insert(other_key.clone(), other_value.clone());

    let mut state = VocoderStudioState::default();
    state.slot_a.mode = VocoderEngineMode::SpectralCrossSynth;
    state.slot_a.freeze_enabled = true;

    state
        .save_to_project(&mut project)
        .expect("save vocoder state to project");

    assert_eq!(project.extra_fields.get(&other_key), Some(&other_value));
    assert!(project.extra_fields.contains_key(VOCODER_EXTRA_FIELD_KEY));

    let loaded = VocoderStudioState::load_from_project(&project)
        .expect("load vocoder state from project")
        .expect("vocoder state present");
    assert_eq!(loaded, state);

    let empty_project = test_project();
    let missing = VocoderStudioState::load_from_project(&empty_project)
        .expect("missing key should not error");
    assert!(missing.is_none());
}

#[test]
fn tampered_checksum_returns_mismatch_error() {
    let state = VocoderStudioState::default();
    let mut envelope = state.to_envelope().expect("create envelope");
    let original = envelope.fnv1a_checksum;
    envelope.fnv1a_checksum = original ^ 0xDEAD_BEEF_CAFE_BABE;

    let err = VocoderStudioState::from_envelope(&envelope).expect_err("must reject bad checksum");
    assert_eq!(
        err,
        VocoderModelError::ChecksumMismatch {
            expected: envelope.fnv1a_checksum,
            actual: original,
        }
    );

    let mut tampered_payload = state.to_envelope().expect("create envelope");
    tampered_payload.payload_canonical_json.push(' ');
    let recomputed = fnv1a_64(tampered_payload.payload_canonical_json.as_bytes());
    let payload_err = VocoderStudioState::from_envelope(&tampered_payload)
        .expect_err("must reject tampered payload");
    assert_eq!(
        payload_err,
        VocoderModelError::ChecksumMismatch {
            expected: tampered_payload.fnv1a_checksum,
            actual: recomputed,
        }
    );
}

#[test]
fn corrupt_json_returns_invalid_json_without_panic() {
    let corrupt_payload = "{not valid json".to_owned();
    let checksum = fnv1a_64(corrupt_payload.as_bytes());
    let envelope = PersistedVocoderEnvelope {
        schema_version: VOCODER_SCHEMA_VERSION,
        payload_canonical_json: corrupt_payload,
        fnv1a_checksum: checksum,
    };

    let err = VocoderStudioState::from_envelope(&envelope).expect_err("must reject corrupt json");
    assert!(matches!(err, VocoderModelError::InvalidJson(_)));

    let mut project = test_project();
    project.extra_fields.insert(
        VOCODER_EXTRA_FIELD_KEY.to_owned(),
        serde_json::json!("[[[broken"),
    );
    let proj_err =
        VocoderStudioState::load_from_project(&project).expect_err("must reject corrupt project");
    assert!(matches!(proj_err, VocoderModelError::InvalidJson(_)));
}

#[test]
fn ab_slot_copy_and_swap_isolation() {
    let mut state = VocoderStudioState::default();
    state.active_engine_mut().mode = VocoderEngineMode::AnalogFilterBank;
    state.active_engine_mut().band_count = BandCountPreset::Bands8;
    state.active_engine_mut().bands[0].mute = true;

    state.slot_b.mode = VocoderEngineMode::LpcTalkbox;
    state.slot_b.band_count = BandCountPreset::Bands24;
    state.slot_b.bands[0].mute = false;

    state.copy_active_to_inactive();
    assert_eq!(state.slot_b.mode, VocoderEngineMode::AnalogFilterBank);
    assert_eq!(state.slot_b.band_count, BandCountPreset::Bands8);
    assert!(state.slot_b.bands[0].mute);

    state.switch_slot(AbSlot::SlotB);
    state.active_engine_mut().bands[0].mute = false;
    state.active_engine_mut().mode = VocoderEngineMode::SpectralCrossSynth;
    assert!(state.slot_a.bands[0].mute);
    assert_eq!(state.slot_a.mode, VocoderEngineMode::AnalogFilterBank);
    assert_eq!(
        state.active_engine().mode,
        VocoderEngineMode::SpectralCrossSynth
    );

    let prev_a = state.slot_a.clone();
    let prev_b = state.slot_b.clone();
    state.swap_slots();
    assert_eq!(state.slot_a, prev_b);
    assert_eq!(state.slot_b, prev_a);
    assert_eq!(
        state.active_engine().mode,
        VocoderEngineMode::AnalogFilterBank
    );
}

#[test]
fn carrier_sibilance_lpc_and_32_band_bounds() {
    let mut state = VocoderStudioState::default();
    state.slot_a.mode = VocoderEngineMode::LpcTalkbox;
    state.slot_a.sibilance_mode = UnvoicedSibilanceMode::HighPassDryBypass;
    state.slot_a.sibilance_sensitivity = 1.8;
    state.slot_a.sibilance_level_db = 25.0;
    state.slot_a.lpc_order = 24;
    state.slot_a.carrier.source = CarrierSourceKind::PolyPulsePwm;
    state.slot_a.carrier.octave_shift = -5;
    state.slot_a.carrier.detune_cents = 75.0;
    state.slot_a.carrier.pulse_width = 0.01;
    state.slot_a.carrier.stereo_spread = 2.0;
    state.slot_a.carrier.chord_hold = true;
    state.slot_a.carrier.level_db = -50.0;

    state.slot_b.lpc_order = 2;
    state.slot_b.carrier.octave_shift = 5;

    for (idx, band) in state.slot_a.bands.iter_mut().enumerate() {
        band.gain_db = -40.0 + f32::from(idx as u8) * 2.0;
        band.pan = -1.5 + f32::from(idx as u8) / 31.0 * 3.0;
        band.mute = idx % 5 == 0;
        band.solo = idx == 31;
    }

    state.sanitize();
    assert!(state.validate().is_ok());
    assert_eq!(state.slot_a.lpc_order, 16);
    assert_eq!(state.slot_b.lpc_order, 8);
    assert_eq!(state.slot_a.carrier.octave_shift, -2);
    assert_eq!(state.slot_b.carrier.octave_shift, 2);
    assert_eq!(
        state.slot_a.carrier.detune_cents.to_bits(),
        50.0_f32.to_bits()
    );
    assert_eq!(
        state.slot_a.carrier.pulse_width.to_bits(),
        0.05_f32.to_bits()
    );
    assert_eq!(
        state.slot_a.carrier.stereo_spread.to_bits(),
        1.0_f32.to_bits()
    );
    assert_eq!(
        state.slot_a.carrier.level_db.to_bits(),
        (-36.0_f32).to_bits()
    );
    assert_eq!(
        state.slot_a.sibilance_sensitivity.to_bits(),
        1.0_f32.to_bits()
    );
    assert_eq!(
        state.slot_a.sibilance_level_db.to_bits(),
        12.0_f32.to_bits()
    );
    assert_eq!(state.slot_a.bands.len(), VOCODER_MAX_BANDS);
    assert!(state.slot_a.bands[31].solo);
    assert!(state.slot_a.bands[0].mute);
    assert_engine_in_bounds(&state.slot_a);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("channel_vocoder_model");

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
    let entries = fs::read_dir(&dir).expect("read channel_vocoder_model dir");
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
        "expected at least 5 rust files in channel_vocoder_model, found {checked_files}"
    );
}

#[test]
fn validate_rejects_invalid_frequency_bounds_and_display_errors() {
    let mut equal_bounds = VocoderStudioState::default();
    equal_bounds.slot_a.min_hz = 1_000.0;
    equal_bounds.slot_a.max_hz = 1_000.0;
    assert_eq!(
        equal_bounds.validate(),
        Err(VocoderModelError::InvalidFrequencyBounds)
    );

    let mut inverted_bounds = VocoderStudioState::default();
    inverted_bounds.slot_b.min_hz = 8_000.0;
    inverted_bounds.slot_b.max_hz = 500.0;
    assert_eq!(
        inverted_bounds.validate(),
        Err(VocoderModelError::InvalidFrequencyBounds)
    );

    let errors = [
        VocoderModelError::UnsupportedSchemaVersion(99),
        VocoderModelError::ChecksumMismatch {
            expected: 1,
            actual: 2,
        },
        VocoderModelError::InvalidJson("bad token".to_owned()),
        VocoderModelError::NonFiniteParameter,
        VocoderModelError::InvalidFrequencyBounds,
    ];
    for err in errors {
        assert!(!err.to_string().is_empty());
    }
}

#[test]
fn negative_zero_canonicalizes_deterministically() {
    let mut pos_zero = VocoderStudioState::default();
    pos_zero.slot_a.formant_shift_semitones = 0.0_f32;
    pos_zero.slot_a.bands[0].pan = 0.0_f32;
    pos_zero.slot_a.output_trim_db = 0.0_f32;

    let mut neg_zero = VocoderStudioState::default();
    neg_zero.slot_a.formant_shift_semitones = -0.0_f32;
    neg_zero.slot_a.bands[0].pan = -0.0_f32;
    neg_zero.slot_a.output_trim_db = -0.0_f32;

    let env_pos = pos_zero.to_envelope().expect("serialize +0.0");
    let env_neg = neg_zero.to_envelope().expect("serialize -0.0");

    assert_eq!(
        env_pos.payload_canonical_json,
        env_neg.payload_canonical_json
    );
    assert_eq!(env_pos.fnv1a_checksum, env_neg.fnv1a_checksum);
}

#[test]
fn band_count_preset_as_usize_and_all_enums_roundtrip() {
    assert_eq!(BandCountPreset::Bands8.as_usize(), 8);
    assert_eq!(BandCountPreset::Bands16.as_usize(), 16);
    assert_eq!(BandCountPreset::Bands24.as_usize(), 24);
    assert_eq!(BandCountPreset::Bands32.as_usize(), 32);

    let modes = [
        VocoderEngineMode::AnalogFilterBank,
        VocoderEngineMode::ModernErbBank,
        VocoderEngineMode::LpcTalkbox,
        VocoderEngineMode::SpectralCrossSynth,
    ];
    let scales = [
        BandScaleDistribution::AnalogLog,
        BandScaleDistribution::BarkPerceptual,
        BandScaleDistribution::ErbModern,
    ];
    let carriers = [
        CarrierSourceKind::PolySaw,
        CarrierSourceKind::PolyPulsePwm,
        CarrierSourceKind::SuperSaw,
        CarrierSourceKind::ChoirNoise,
        CarrierSourceKind::ExternalSidechain,
    ];
    let sibilance_modes = [
        UnvoicedSibilanceMode::Off,
        UnvoicedSibilanceMode::NoiseInjection,
        UnvoicedSibilanceMode::HighPassDryBypass,
    ];

    for (idx, mode) in modes.iter().enumerate() {
        let mut state = VocoderStudioState::default();
        state.slot_a.mode = *mode;
        state.slot_a.scale_distribution = scales[idx % scales.len()];
        state.slot_a.carrier.source = carriers[idx % carriers.len()];
        state.slot_a.sibilance_mode = sibilance_modes[idx % sibilance_modes.len()];
        let env = state.to_envelope().expect("encode enum combination");
        let decoded = VocoderStudioState::from_envelope(&env).expect("decode enum combination");
        assert_eq!(decoded, state);
    }
}
