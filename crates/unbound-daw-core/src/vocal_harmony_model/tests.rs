use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    BreathProtection, HarmonyDriveMode, HarmonyVoiceConfig, HumanizeParams, MAJOR_SCALE_MASK_12,
    MAX_BREATH_FLOOR_DBFS_Q8, MAX_DEPTH_Q12, MAX_DETUNE_CENTS, MAX_DRY_WET_Q12,
    MAX_FORMANT_DRIFT_CENTS, MAX_FORMANT_SHIFT_CENTS, MAX_GAIN_DBFS_Q8, MAX_HARMONY_VOICES,
    MAX_INTERVAL_SEMITONES, MAX_MICRO_DELAY_MS_Q4, MAX_PAN_Q12, MAX_PITCH_CENTS_SPREAD,
    MAX_THROAT_LENGTH_RATIO_Q12, MAX_TIMING_MS_SPREAD, MIN_BREATH_FLOOR_DBFS_Q8, MIN_DETUNE_CENTS,
    MIN_FORMANT_SHIFT_CENTS, MIN_GAIN_DBFS_Q8, MIN_INTERVAL_SEMITONES, MIN_PAN_Q12,
    MIN_THROAT_LENGTH_RATIO_Q12, PRESET_ID_EIGHT_VOICE_WIDE_CHOIR, PRESET_ID_GENDER_FORMANT_SWAP,
    PRESET_ID_MODERN_POP_DOUBLE, PRESET_ID_SATB_CHORALE, ScaleConstraint, VOCAL_HARMONY_SCHEMA_KEY,
    VocalHarmonyError, VocalHarmonyStudioState, VoiceRole, builtin_presets,
    decode_vocal_harmony_json, encode_vocal_harmony_json, find_builtin_preset,
    load_vocal_harmony_from_project, save_vocal_harmony_to_project, vocal_harmony_fingerprint,
};

fn sample_project(name: &str) -> Project {
    let title = NonEmptyString::new(name).expect("project name");
    let bpm = BpmMilli::new(120_000).expect("bpm");
    let sig = TimeSignature::new(4, BeatUnit::Quarter).expect("time signature");
    Project::new(title, Timebase::new(bpm, sig))
}

#[test]
fn clamp_valid_enforces_all_fixed_point_bounds() {
    let mut state = VocalHarmonyStudioState {
        schema_version: 99,
        drive_mode: HarmonyDriveMode::FixedInterval,
        scale: ScaleConstraint {
            root_pc: 25,
            scale_mask_12: 0xF000,
        },
        humanize: HumanizeParams {
            pitch_cents_spread: 999,
            timing_ms_spread: 999,
            formant_drift_cents: -50,
            seed: 42,
        },
        breath_protection: BreathProtection {
            enabled: true,
            sibilance_bypass_q8: 255,
            breath_floor_dbfs_q8: 500,
            unvoiced_dry_mix_q8: 128,
        },
        dry_wet_q12: 9999,
        lead_dry_passthrough: true,
        lead_dry_gain_dbfs_q8: 9999,
        active_preset_id: None,
        voices: BTreeMap::from([
            (
                0,
                HarmonyVoiceConfig {
                    enabled: true,
                    role: VoiceRole::Custom(99),
                    interval_semitones: 60,
                    detune_cents: 500,
                    formant_shift_cents: 5000,
                    throat_length_ratio_q12: 12000,
                    pan_q12: 9000,
                    depth_q12: 9000,
                    gain_dbfs_q8: 9000,
                    micro_delay_ms_q4: 9000,
                    mute: false,
                    solo: false,
                },
            ),
            (
                1,
                HarmonyVoiceConfig {
                    enabled: true,
                    role: VoiceRole::Bass,
                    interval_semitones: -60,
                    detune_cents: -500,
                    formant_shift_cents: -5000,
                    throat_length_ratio_q12: 100,
                    pan_q12: -9000,
                    depth_q12: 0,
                    gain_dbfs_q8: -30000,
                    micro_delay_ms_q4: 0,
                    mute: false,
                    solo: false,
                },
            ),
            (12, HarmonyVoiceConfig::default()),
        ]),
    };

    assert!(!state.is_valid());
    state.clamp_valid();
    assert!(state.is_valid());

    assert_eq!(state.voices.len(), MAX_HARMONY_VOICES);
    assert!(!state.voices.contains_key(&12));
    assert_eq!(state.scale.root_pc, 11);
    assert_eq!(state.scale.scale_mask_12, 0x0001);
    assert_eq!(state.humanize.pitch_cents_spread, MAX_PITCH_CENTS_SPREAD);
    assert_eq!(state.humanize.timing_ms_spread, MAX_TIMING_MS_SPREAD);
    assert_eq!(state.humanize.formant_drift_cents, 0);
    assert_eq!(
        state.breath_protection.breath_floor_dbfs_q8,
        MAX_BREATH_FLOOR_DBFS_Q8
    );
    assert_eq!(state.dry_wet_q12, MAX_DRY_WET_Q12);
    assert_eq!(state.lead_dry_gain_dbfs_q8, MAX_GAIN_DBFS_Q8);

    let v0 = state.voice(0).expect("slot 0 exists");
    assert_eq!(v0.role, VoiceRole::Custom(7));
    assert_eq!(v0.interval_semitones, MAX_INTERVAL_SEMITONES);
    assert_eq!(v0.detune_cents, MAX_DETUNE_CENTS);
    assert_eq!(v0.formant_shift_cents, MAX_FORMANT_SHIFT_CENTS);
    assert_eq!(v0.throat_length_ratio_q12, MAX_THROAT_LENGTH_RATIO_Q12);
    assert_eq!(v0.pan_q12, MAX_PAN_Q12);
    assert_eq!(v0.depth_q12, MAX_DEPTH_Q12);
    assert_eq!(v0.gain_dbfs_q8, MAX_GAIN_DBFS_Q8);
    assert_eq!(v0.micro_delay_ms_q4, MAX_MICRO_DELAY_MS_Q4);

    let v1 = state.voice(1).expect("slot 1 exists");
    assert_eq!(v1.interval_semitones, MIN_INTERVAL_SEMITONES);
    assert_eq!(v1.detune_cents, MIN_DETUNE_CENTS);
    assert_eq!(v1.formant_shift_cents, MIN_FORMANT_SHIFT_CENTS);
    assert_eq!(v1.throat_length_ratio_q12, MIN_THROAT_LENGTH_RATIO_Q12);
    assert_eq!(v1.pan_q12, MIN_PAN_Q12);
    assert_eq!(v1.gain_dbfs_q8, MIN_GAIN_DBFS_Q8);

    let mut low_breath = BreathProtection {
        enabled: true,
        sibilance_bypass_q8: 100,
        breath_floor_dbfs_q8: -30000,
        unvoiced_dry_mix_q8: 100,
    };
    low_breath.clamp_valid();
    assert_eq!(low_breath.breath_floor_dbfs_q8, MIN_BREATH_FLOOR_DBFS_Q8);

    let mut high_drift = HumanizeParams {
        pitch_cents_spread: -10,
        timing_ms_spread: 0,
        formant_drift_cents: 999,
        seed: 1,
    };
    high_drift.clamp_valid();
    assert_eq!(high_drift.pitch_cents_spread, 0);
    assert_eq!(high_drift.formant_drift_cents, MAX_FORMANT_DRIFT_CENTS);
}

#[test]
fn drive_mode_switching_and_scale_quantization_work() {
    let mut state = VocalHarmonyStudioState::default();
    for mode in HarmonyDriveMode::all() {
        state.set_drive_mode(mode);
        assert_eq!(state.drive_mode, mode);
        assert!(!mode.label_zh().is_empty());
    }

    let c_major = ScaleConstraint::new(0, MAJOR_SCALE_MASK_12);
    assert!(c_major.contains_midi_note(60));
    assert!(!c_major.contains_midi_note(61));
    assert_eq!(c_major.quantize_midi_note(61), 60);
    assert_eq!(c_major.quantize_midi_note(64), 64);
}

#[test]
fn solo_and_mute_rules_determine_effective_audibility() {
    let mut state = VocalHarmonyStudioState::default();
    state
        .apply_builtin_preset(PRESET_ID_SATB_CHORALE)
        .expect("satb preset loads");

    assert_eq!(state.effective_audible_slots(), vec![0, 1, 2, 3]);
    assert!(!state.any_solo());

    state.set_voice_mute(1, true).expect("mute slot 1");
    assert_eq!(state.effective_audible_slots(), vec![0, 2, 3]);
    assert!(!state.is_voice_audible(1));

    state.set_voice_solo(2, true).expect("solo slot 2");
    assert!(state.any_solo());
    assert_eq!(state.effective_audible_slots(), vec![2]);
    assert!(state.is_voice_audible(2));
    assert!(!state.is_voice_audible(0));

    state.set_voice_solo(3, true).expect("solo slot 3");
    assert_eq!(state.effective_audible_slots(), vec![2, 3]);

    state.set_voice_mute(2, true).expect("mute soloed slot 2");
    assert_eq!(state.effective_audible_slots(), vec![3]);

    assert_eq!(
        state.set_voice_solo(9, true),
        Err(VocalHarmonyError::InvalidVoiceSlot { slot: 9 })
    );
}

#[test]
fn builtin_presets_are_valid_and_cover_required_four_presets() {
    let presets = builtin_presets();
    assert!(presets.len() >= 4);

    let required_names = [
        "四部圣咏 SATB",
        "现代流行双轨加厚",
        "八声部宽幅合唱",
        "男女声部共振峰互换",
    ];
    for name in required_names {
        let preset = find_builtin_preset(name).expect("required preset exists");
        assert!(preset.state.is_valid());
        assert_eq!(preset.state.voices.len(), MAX_HARMONY_VOICES);
    }

    let wide = find_builtin_preset(PRESET_ID_EIGHT_VOICE_WIDE_CHOIR).expect("wide choir exists");
    assert_eq!(wide.state.effective_audible_slots().len(), 8);

    let swap = find_builtin_preset(PRESET_ID_GENDER_FORMANT_SWAP).expect("formant swap exists");
    let v0 = swap.state.voice(0).expect("slot 0");
    let v1 = swap.state.voice(1).expect("slot 1");
    assert!(v0.formant_shift_cents > 0);
    assert!(v1.formant_shift_cents < 0);
    assert!(v0.throat_length_ratio_q12 < 4096);
    assert!(v1.throat_length_ratio_q12 > 4096);

    let mut state = VocalHarmonyStudioState::default();
    state
        .apply_builtin_preset(PRESET_ID_MODERN_POP_DOUBLE)
        .expect("apply pop preset");
    assert_eq!(
        state.active_preset_id.as_deref(),
        Some(PRESET_ID_MODERN_POP_DOUBLE)
    );
    assert_eq!(
        state.apply_builtin_preset("nonexistent"),
        Err(VocalHarmonyError::UnknownPreset {
            preset_id: "nonexistent".to_string(),
        })
    );
}

#[test]
fn persistence_roundtrip_is_bit_exact_and_fnv1a_deterministic() {
    let preset = find_builtin_preset(PRESET_ID_EIGHT_VOICE_WIDE_CHOIR).expect("wide preset");
    let json_a = encode_vocal_harmony_json(&preset.state).expect("encode a");
    let json_b = encode_vocal_harmony_json(&preset.state).expect("encode b");
    assert_eq!(json_a, json_b);

    let fp_a = vocal_harmony_fingerprint(&preset.state).expect("fp a");
    let fp_b = vocal_harmony_fingerprint(&preset.state).expect("fp b");
    assert_eq!(fp_a, fp_b);

    let decoded = decode_vocal_harmony_json(&json_a).expect("decode");
    assert_eq!(decoded, preset.state);
    assert_eq!(decoded.fingerprint_fnv1a_64().expect("fp decoded"), fp_a);

    let mut project = sample_project("Vocal Harmony Test");
    let saved_fp = save_vocal_harmony_to_project(&mut project, &preset.state).expect("save");
    assert_eq!(saved_fp, fp_a);
    assert!(project.extra_fields.contains_key(VOCAL_HARMONY_SCHEMA_KEY));

    let loaded = load_vocal_harmony_from_project(&project).expect("load");
    assert_eq!(loaded, preset.state);

    let mut mutated = preset.state.clone();
    mutated.dry_wet_q12 = 1024;
    let mutated_fp = vocal_harmony_fingerprint(&mutated).expect("fp mutated");
    assert_ne!(mutated_fp, fp_a);

    let snap = preset.state.to_snapshot().expect("snapshot");
    assert_eq!(snap.fingerprint_fnv1a_64, fp_a);
}

#[test]
fn corrupted_json_and_unsupported_version_return_typed_errors() {
    let err_syntax = decode_vocal_harmony_json("{not valid json").expect_err("syntax err");
    assert!(matches!(
        err_syntax,
        VocalHarmonyError::DeserializationFailed { .. }
    ));

    let mut project = sample_project("Vocal Harmony Test");
    project.extra_fields.insert(
        VOCAL_HARMONY_SCHEMA_KEY.to_string(),
        serde_json::json!({ "unexpected": 123 }),
    );
    let err_project = load_vocal_harmony_from_project(&project).expect_err("corrupt project err");
    assert!(matches!(
        err_project,
        VocalHarmonyError::DeserializationFailed { .. }
    ));

    let valid_state = VocalHarmonyStudioState {
        schema_version: 7,
        ..VocalHarmonyStudioState::default()
    };
    let raw_v7 = serde_json::to_string(&valid_state).expect("serialize v7");
    let err_version = decode_vocal_harmony_json(&raw_v7).expect_err("version err");
    assert_eq!(
        err_version,
        VocalHarmonyError::UnsupportedSchemaVersion { version: 7 }
    );

    let empty_project = sample_project("Empty Project");
    let default_loaded = load_vocal_harmony_from_project(&empty_project).expect("default load");
    assert_eq!(default_loaded, VocalHarmonyStudioState::default());
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/vocal_harmony_model");
    let slash_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let pat_u = concat!("un", "safe");
    let pat_e = concat!("ex", "tern");
    let pat_hm = concat!("Hash", "Map");
    let pat_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let call_pn = concat!("pa", "nic!(");
    let call_td = concat!("to", "do!(");
    let call_ui = concat!("unimple", "mented!(");

    let mut checked_files = 0usize;
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let content = fs::read_to_string(&path)?;
        assert!(
            !content.contains(slash_comment),
            "{file_name} contains line comment"
        );
        assert!(
            !content.contains(block_comment),
            "{file_name} contains block comment"
        );
        assert!(
            !content.contains(pat_u),
            "{file_name} violates memory-safety policy"
        );
        assert!(
            !content.contains(pat_e),
            "{file_name} violates pure-rust policy"
        );
        assert!(
            !content.contains(pat_hm),
            "{file_name} violates determinism map policy"
        );
        assert!(
            !content.contains(pat_hs),
            "{file_name} violates determinism set policy"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(call_uw),
                "{file_name} violates error handling policy (u)"
            );
            assert!(
                !content.contains(call_ex),
                "{file_name} violates error handling policy (e)"
            );
            assert!(
                !content.contains(call_pn),
                "{file_name} violates error handling policy (p)"
            );
            assert!(
                !content.contains(call_td),
                "{file_name} violates error handling policy (t)"
            );
            assert!(
                !content.contains(call_ui),
                "{file_name} violates error handling policy (ui)"
            );
        }
    }
    assert!(checked_files >= 5);
    Ok(())
}
