use std::collections::BTreeMap;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    ALLOWED_BBD_STAGES, ALLOWED_PHASER_STAGES, AnalogColorMode, AnalogColorSpec,
    COLOR_DRIVE_DB_MAX, COLOR_NOISE_FLOOR_DB_MAX, COLOR_NOISE_FLOOR_DB_MIN, DRY_WET_MIX_MAX,
    DUCKING_ATTACK_MS_MAX, DUCKING_ATTACK_MS_MIN, DUCKING_MAX_DEPTH_DB_MAX,
    DUCKING_MAX_DEPTH_DB_MIN, DUCKING_RATIO_MAX, DUCKING_RATIO_MIN, DUCKING_RELEASE_MS_MAX,
    DUCKING_RELEASE_MS_MIN, DUCKING_SIDECHAIN_HPF_HZ_MAX, DUCKING_SIDECHAIN_HPF_HZ_MIN,
    DUCKING_THRESHOLD_DB_MAX, DUCKING_THRESHOLD_DB_MIN, DelayInterpolationMode, DelayTapSpec,
    DuckingSpec, FEEDBACK_DIFFUSION_AMOUNT_MAX, FEEDBACK_DIFFUSION_SIZE_MS_MAX,
    FEEDBACK_DIFFUSION_SIZE_MS_MIN, FEEDBACK_MATRIX_MAX, FEEDBACK_MATRIX_MIN,
    FEEDBACK_RESONANCE_Q_MAX, FEEDBACK_RESONANCE_Q_MIN, FeedbackMatrixSpec, FeedbackTopology,
    LfoWaveform, MOD_CHORUS_VOICES_MAX, MOD_CHORUS_VOICES_MIN, MOD_FEEDBACK_MAX, MOD_FEEDBACK_MIN,
    MOD_RATE_HZ_MAX, MOD_RATE_HZ_MIN, MOD_STEREO_PHASE_DEG_MAX, MOD_STEREO_PHASE_DEG_MIN,
    MODFX_EXTENSION_KEY, MODFX_MAX_TAPS, MODFX_SCHEMA_VERSION, ModEffectKind, ModFxModelError,
    ModFxProjectState, ModFxStudioPatch, ModInsertionPoint, ModStageSpec, OUTPUT_TRIM_DB_MAX,
    OUTPUT_TRIM_DB_MIN, STEREO_WIDTH_MAX, SyncNoteDivision, TAP_DELAY_MS_MAX, TAP_DELAY_MS_MIN,
    TAP_FEEDBACK_SEND_MAX, TAP_GAIN_DB_MAX, TAP_GAIN_DB_MIN, TAP_GROOVE_OFFSET_PCT_MAX,
    TAP_GROOVE_OFFSET_PCT_MIN, TAP_PAN_MAX, TAP_PAN_MIN, TapTimeMode, load_from_project,
    save_to_project,
};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("modfx_test_project").expect("valid project name");
    let bpm = BpmMilli::new(120_000).expect("valid bpm");
    let sig = TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature");
    Project::new(name, Timebase::new(bpm, sig))
}

#[test]
fn tap_spec_delay_pan_gain_bounds_and_nan_inf_sanitize() {
    let mut tap_low = DelayTapSpec {
        tap_index: 0,
        enabled: true,
        time_mode: TapTimeMode::Milliseconds,
        delay_ms: -10.0,
        sync_division: SyncNoteDivision::Quarter,
        groove_offset_pct: -120.0,
        gain_db: -200.0,
        pan: -5.0,
        invert_polarity: false,
        feedback_send: -0.5,
        high_cut_hz: 12000.0,
        low_cut_hz: 80.0,
    };
    assert!(tap_low.validate(0).is_err());
    tap_low.sanitize();
    assert_eq!(tap_low.delay_ms, TAP_DELAY_MS_MIN);
    assert_eq!(tap_low.groove_offset_pct, TAP_GROOVE_OFFSET_PCT_MIN);
    assert_eq!(tap_low.gain_db, TAP_GAIN_DB_MIN);
    assert_eq!(tap_low.pan, TAP_PAN_MIN);
    assert_eq!(tap_low.feedback_send, 0.0);
    assert!(tap_low.validate(0).is_ok());

    let mut tap_high = DelayTapSpec {
        tap_index: 1,
        enabled: true,
        time_mode: TapTimeMode::TempoSync,
        delay_ms: 9999.0,
        sync_division: SyncNoteDivision::EighthDotted,
        groove_offset_pct: 99.0,
        gain_db: 40.0,
        pan: 5.0,
        invert_polarity: true,
        feedback_send: 2.5,
        high_cut_hz: 50000.0,
        low_cut_hz: 5.0,
    };
    tap_high.sanitize();
    assert_eq!(tap_high.delay_ms, TAP_DELAY_MS_MAX);
    assert_eq!(tap_high.groove_offset_pct, TAP_GROOVE_OFFSET_PCT_MAX);
    assert_eq!(tap_high.gain_db, TAP_GAIN_DB_MAX);
    assert_eq!(tap_high.pan, TAP_PAN_MAX);
    assert_eq!(tap_high.feedback_send, TAP_FEEDBACK_SEND_MAX);
    assert!(tap_high.validate(1).is_ok());

    let mut tap_non_finite = DelayTapSpec {
        tap_index: 2,
        enabled: true,
        time_mode: TapTimeMode::Milliseconds,
        delay_ms: f32::NAN,
        sync_division: SyncNoteDivision::Sixteenth,
        groove_offset_pct: f32::INFINITY,
        gain_db: f32::NEG_INFINITY,
        pan: f32::NAN,
        invert_polarity: false,
        feedback_send: f32::INFINITY,
        high_cut_hz: f32::NAN,
        low_cut_hz: f32::NEG_INFINITY,
    };
    assert!(tap_non_finite.validate(2).is_err());
    tap_non_finite.sanitize();
    assert!(tap_non_finite.delay_ms.is_finite());
    assert!(tap_non_finite.groove_offset_pct.is_finite());
    assert!(tap_non_finite.gain_db.is_finite());
    assert!(tap_non_finite.pan.is_finite());
    assert!(tap_non_finite.feedback_send.is_finite());
    assert!(tap_non_finite.low_cut_hz.is_finite());
    assert!(tap_non_finite.high_cut_hz.is_finite());
    assert!(tap_non_finite.low_cut_hz < tap_non_finite.high_cut_hz);
    assert!(tap_non_finite.validate(2).is_ok());
}

#[test]
fn tap_and_feedback_filter_order_enforcement() {
    let mut tap = DelayTapSpec {
        low_cut_hz: 6000.0,
        high_cut_hz: 2000.0,
        ..DelayTapSpec::default_for_index(0)
    };
    assert!(matches!(
        tap.validate(0),
        Err(ModFxModelError::InvalidFilterOrder { context: "tap", .. })
    ));
    tap.sanitize();
    assert!(tap.low_cut_hz < tap.high_cut_hz);
    assert!(tap.validate(0).is_ok());

    let mut tap_equal = DelayTapSpec {
        low_cut_hz: 4000.0,
        high_cut_hz: 4000.0,
        ..DelayTapSpec::default_for_index(3)
    };
    assert!(matches!(
        tap_equal.validate(3),
        Err(ModFxModelError::InvalidFilterOrder { context: "tap", .. })
    ));
    tap_equal.sanitize();
    assert!(tap_equal.low_cut_hz < tap_equal.high_cut_hz);
    assert!(tap_equal.validate(3).is_ok());

    let mut fb = FeedbackMatrixSpec {
        feedback_low_cut_hz: 10000.0,
        feedback_high_cut_hz: 5000.0,
        ..FeedbackMatrixSpec::default()
    };
    assert!(matches!(
        fb.validate(),
        Err(ModFxModelError::InvalidFilterOrder {
            context: "feedback",
            ..
        })
    ));
    fb.sanitize();
    assert!(fb.feedback_low_cut_hz < fb.feedback_high_cut_hz);
    assert!(fb.validate().is_ok());
}

#[test]
fn phaser_stages_and_bbd_stages_discrete_constraints() {
    for &valid_stages in &ALLOWED_PHASER_STAGES {
        let stage = ModStageSpec {
            phaser_stages: valid_stages,
            ..ModStageSpec::default()
        };
        assert!(stage.validate(0).is_ok());
    }

    for (invalid, expected_snap) in [(0_u8, 4_u8), (3, 4), (7, 6), (9, 8), (11, 10), (20, 12)] {
        let mut stage = ModStageSpec {
            phaser_stages: invalid,
            ..ModStageSpec::default()
        };
        assert!(matches!(
            stage.validate(1),
            Err(ModFxModelError::InvalidPhaserStages { stage: 1, found }) if found == invalid
        ));
        stage.sanitize();
        assert_eq!(stage.phaser_stages, expected_snap);
        assert!(stage.validate(1).is_ok());
    }

    for &valid_bbd in &ALLOWED_BBD_STAGES {
        let color = AnalogColorSpec {
            bbd_stages: valid_bbd,
            ..AnalogColorSpec::default()
        };
        assert!(color.validate().is_ok());
    }

    for (invalid, expected_snap) in [
        (0_u16, 512_u16),
        (700, 512),
        (1000, 1024),
        (1800, 2048),
        (3500, 4096),
        (9000, 4096),
    ] {
        let mut color = AnalogColorSpec {
            bbd_stages: invalid,
            ..AnalogColorSpec::default()
        };
        assert!(matches!(
            color.validate(),
            Err(ModFxModelError::InvalidBbdStages { found }) if found == invalid
        ));
        color.sanitize();
        assert_eq!(color.bbd_stages, expected_snap);
        assert!(color.validate().is_ok());
    }
}

#[test]
fn ducking_spec_bounds_and_clamp() {
    let mut low = DuckingSpec {
        enabled: true,
        use_external_sidechain: true,
        threshold_db: -120.0,
        ratio: 0.2,
        max_depth_db: -90.0,
        attack_ms: 0.1,
        release_ms: 5.0,
        sidechain_hpf_hz: 5.0,
    };
    assert!(matches!(
        low.validate(),
        Err(ModFxModelError::InvalidDuckingParam { .. })
    ));
    low.sanitize();
    assert_eq!(low.threshold_db, DUCKING_THRESHOLD_DB_MIN);
    assert_eq!(low.ratio, DUCKING_RATIO_MIN);
    assert_eq!(low.max_depth_db, DUCKING_MAX_DEPTH_DB_MIN);
    assert_eq!(low.attack_ms, DUCKING_ATTACK_MS_MIN);
    assert_eq!(low.release_ms, DUCKING_RELEASE_MS_MIN);
    assert_eq!(low.sidechain_hpf_hz, DUCKING_SIDECHAIN_HPF_HZ_MIN);
    assert!(low.validate().is_ok());

    let mut high = DuckingSpec {
        enabled: true,
        use_external_sidechain: false,
        threshold_db: 12.0,
        ratio: 99.0,
        max_depth_db: 6.0,
        attack_ms: 500.0,
        release_ms: 9000.0,
        sidechain_hpf_hz: 2000.0,
    };
    assert!(matches!(
        high.validate(),
        Err(ModFxModelError::InvalidDuckingParam { .. })
    ));
    high.sanitize();
    assert_eq!(high.threshold_db, DUCKING_THRESHOLD_DB_MAX);
    assert_eq!(high.ratio, DUCKING_RATIO_MAX);
    assert_eq!(high.max_depth_db, DUCKING_MAX_DEPTH_DB_MAX);
    assert_eq!(high.attack_ms, DUCKING_ATTACK_MS_MAX);
    assert_eq!(high.release_ms, DUCKING_RELEASE_MS_MAX);
    assert_eq!(high.sidechain_hpf_hz, DUCKING_SIDECHAIN_HPF_HZ_MAX);
    assert!(high.validate().is_ok());

    let mut non_finite = DuckingSpec {
        threshold_db: f32::NAN,
        ratio: f32::INFINITY,
        max_depth_db: f32::NEG_INFINITY,
        attack_ms: f32::NAN,
        release_ms: f32::INFINITY,
        sidechain_hpf_hz: f32::NAN,
        ..DuckingSpec::default()
    };
    assert!(matches!(
        non_finite.validate(),
        Err(ModFxModelError::InvalidDuckingParam { .. })
    ));
    non_finite.sanitize();
    assert!(non_finite.validate().is_ok());
}

#[test]
fn feedback_matrix_topologies_and_bounds() {
    for topology in [
        FeedbackTopology::StereoDual,
        FeedbackTopology::PingPong,
        FeedbackTopology::CrossMatrix,
    ] {
        let mut fb = FeedbackMatrixSpec {
            topology,
            matrix_ll: 2.5,
            matrix_lr: -2.5,
            matrix_rl: f32::NAN,
            matrix_rr: f32::INFINITY,
            feedback_high_cut_hz: 16000.0,
            feedback_low_cut_hz: 80.0,
            feedback_resonance_q: 15.0,
            diffusion_amount: 3.0,
            diffusion_size_ms: 40.0,
        };
        assert!(fb.validate().is_err());
        fb.sanitize();
        assert_eq!(fb.topology, topology);
        assert_eq!(fb.matrix_ll, FEEDBACK_MATRIX_MAX);
        assert_eq!(fb.matrix_lr, FEEDBACK_MATRIX_MIN);
        assert!(fb.matrix_rl.is_finite());
        assert!(fb.matrix_rr.is_finite());
        assert_eq!(fb.feedback_resonance_q, FEEDBACK_RESONANCE_Q_MAX);
        assert_eq!(fb.diffusion_amount, FEEDBACK_DIFFUSION_AMOUNT_MAX);
        assert_eq!(fb.diffusion_size_ms, FEEDBACK_DIFFUSION_SIZE_MS_MAX);
        assert!(fb.validate().is_ok());

        let json = serde_json::to_string(&fb).expect("serialize feedback");
        let decoded: FeedbackMatrixSpec =
            serde_json::from_str(&json).expect("deserialize feedback");
        assert_eq!(decoded, fb);
    }

    let mut fb_low = FeedbackMatrixSpec {
        feedback_resonance_q: 0.05,
        diffusion_size_ms: 0.5,
        ..FeedbackMatrixSpec::default()
    };
    fb_low.sanitize();
    assert_eq!(fb_low.feedback_resonance_q, FEEDBACK_RESONANCE_Q_MIN);
    assert_eq!(fb_low.diffusion_size_ms, FEEDBACK_DIFFUSION_SIZE_MS_MIN);
    assert!(fb_low.validate().is_ok());
}

#[test]
fn mod_stage_feedback_phase_and_insertion_points() {
    let insertions = [
        ModInsertionPoint::PreDelay,
        ModInsertionPoint::InFeedback,
        ModInsertionPoint::PostDelay,
    ];
    let waveforms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::SineExp,
        LfoWaveform::RandomDrift,
    ];
    let kinds = [
        ModEffectKind::Bypass,
        ModEffectKind::PhaserAllpass,
        ModEffectKind::BbdChorusDimension,
        ModEffectKind::StereoFlanger,
    ];

    for (idx, &insertion) in insertions.iter().enumerate() {
        let mut stage = ModStageSpec {
            enabled: true,
            kind: kinds[idx + 1],
            insertion,
            lfo_waveform: waveforms[idx],
            tempo_sync: idx % 2 == 0,
            rate_hz: 100.0,
            sync_division: SyncNoteDivision::QuarterTriplet,
            depth: 2.0,
            feedback: 0.99,
            stereo_phase_deg: 270.0,
            phaser_stages: 8,
            chorus_voices: 9,
            dimension_cross_mix: 1.5,
            thru_zero_flange: idx == 2,
            mix: 1.8,
        };
        assert!(stage.validate(0).is_err());
        stage.sanitize();
        assert_eq!(stage.rate_hz, MOD_RATE_HZ_MAX);
        assert_eq!(stage.depth, 1.0);
        assert_eq!(stage.feedback, MOD_FEEDBACK_MAX);
        assert_eq!(stage.stereo_phase_deg, MOD_STEREO_PHASE_DEG_MAX);
        assert_eq!(stage.chorus_voices, MOD_CHORUS_VOICES_MAX);
        assert_eq!(stage.dimension_cross_mix, 1.0);
        assert_eq!(stage.mix, 1.0);
        assert!(stage.validate(0).is_ok());

        let json = serde_json::to_string(&stage).expect("serialize mod stage");
        let decoded: ModStageSpec = serde_json::from_str(&json).expect("deserialize mod stage");
        assert_eq!(decoded, stage);
    }

    let mut stage_low = ModStageSpec {
        lfo_waveform: LfoWaveform::RandomDrift,
        rate_hz: 0.001,
        feedback: -0.99,
        stereo_phase_deg: -45.0,
        chorus_voices: 0,
        ..ModStageSpec::default()
    };
    stage_low.sanitize();
    assert_eq!(stage_low.rate_hz, MOD_RATE_HZ_MIN);
    assert_eq!(stage_low.feedback, MOD_FEEDBACK_MIN);
    assert_eq!(stage_low.stereo_phase_deg, MOD_STEREO_PHASE_DEG_MIN);
    assert_eq!(stage_low.chorus_voices, MOD_CHORUS_VOICES_MIN);
    assert!(stage_low.validate(1).is_ok());
}

#[test]
fn patch_default_is_valid_and_clean() {
    let patch = ModFxStudioPatch::default();
    assert_eq!(patch.schema_version, MODFX_SCHEMA_VERSION);
    assert_eq!(patch.taps.len(), MODFX_MAX_TAPS);
    for (idx, tap) in patch.taps.iter().enumerate() {
        assert_eq!(usize::from(tap.tap_index), idx);
    }
    assert!(patch.validate().is_ok());

    let mut sanitized = patch.clone();
    sanitized.sanitize();
    assert_eq!(patch, sanitized);
}

#[test]
fn project_state_deterministic_byte_roundtrip() {
    let mut slot_a = ModFxStudioPatch {
        patch_id: String::from("vintage_bbd_dotted"),
        patch_name_zh: String::from("复古斗链附点回声"),
        category_zh: String::from("BBD模拟延迟"),
        interp_mode: DelayInterpolationMode::ThiranAllpass,
        ..ModFxStudioPatch::default()
    };
    slot_a.taps[0].delay_ms = 375.0;
    slot_a.taps[1].enabled = true;
    slot_a.taps[1].delay_ms = 500.0;
    slot_a.taps[1].pan = -0.6;
    slot_a.feedback.topology = FeedbackTopology::PingPong;
    slot_a.feedback.matrix_lr = 0.45;
    slot_a.feedback.matrix_rl = 0.45;
    slot_a.color.mode = AnalogColorMode::VintageBbd;
    slot_a.color.bbd_stages = 1024;
    slot_a.color.drive_db = 6.5;
    slot_a.mod_stages[0].enabled = true;
    slot_a.mod_stages[0].kind = ModEffectKind::PhaserAllpass;
    slot_a.mod_stages[0].insertion = ModInsertionPoint::InFeedback;
    slot_a.mod_stages[0].phaser_stages = 10;
    slot_a.ducking.enabled = true;
    slot_a.ducking.threshold_db = -22.0;

    let mut slot_b = ModFxStudioPatch {
        patch_id: String::from("space_tape_dimension"),
        patch_name_zh: String::from("磁带维度合唱"),
        category_zh: String::from("经典磁带回声"),
        ..ModFxStudioPatch::default()
    };
    slot_b.color.mode = AnalogColorMode::AnalogTape;
    slot_b.color.tape_wow_depth = 0.3;
    slot_b.color.tape_flutter_depth = 0.2;
    slot_b.mod_stages[1].enabled = true;
    slot_b.mod_stages[1].kind = ModEffectKind::BbdChorusDimension;
    slot_b.mod_stages[1].insertion = ModInsertionPoint::PostDelay;

    let mut track_patches = BTreeMap::new();
    track_patches.insert(10, slot_a.clone());
    track_patches.insert(25, slot_b.clone());

    let state = ModFxProjectState::new(true, slot_a, slot_b, track_patches);
    assert!(state.validate().is_ok());

    let mut project = make_test_project();
    save_to_project(&state, &mut project).expect("save modfx state");

    let bytes_first =
        serde_json::to_vec(&project.extra_fields[MODFX_EXTENSION_KEY]).expect("serialize first");
    let loaded = load_from_project(&project)
        .expect("load modfx state")
        .expect("state should exist");
    assert_eq!(loaded, state);
    assert_eq!(loaded.checksum_fnv1a64, state.compute_checksum());

    let mut project_second = make_test_project();
    loaded
        .save_to_project(&mut project_second)
        .expect("save second time");
    let bytes_second = serde_json::to_vec(&project_second.extra_fields[MODFX_EXTENSION_KEY])
        .expect("serialize second");
    assert_eq!(bytes_first, bytes_second);
}

#[test]
fn project_state_extra_fields_isolation() {
    let mut project = make_test_project();
    project.extra_fields.insert(
        String::from("tape_console_v1"),
        serde_json::json!({"schema_version": 1, "bias": 0.4}),
    );
    project.extra_fields.insert(
        String::from("spatial_reverb_v1"),
        serde_json::json!({"room": "hall"}),
    );

    assert_eq!(load_from_project(&project).expect("empty load"), None);

    let state = ModFxProjectState::default();
    state.save_to_project(&mut project).expect("save");

    assert_eq!(
        project.extra_fields.get("tape_console_v1"),
        Some(&serde_json::json!({"schema_version": 1, "bias": 0.4}))
    );
    assert_eq!(
        project.extra_fields.get("spatial_reverb_v1"),
        Some(&serde_json::json!({"room": "hall"}))
    );
    assert!(project.extra_fields.contains_key(MODFX_EXTENSION_KEY));
}

#[test]
fn fnv1a64_checksum_tamper_detection() {
    let state = ModFxProjectState::default();
    let mut project = make_test_project();
    state.save_to_project(&mut project).expect("save");

    let entry = project
        .extra_fields
        .get_mut(MODFX_EXTENSION_KEY)
        .expect("extra key exists");
    entry["slot_a"]["color"]["drive_db"] = serde_json::json!(9.5);

    let err = load_from_project(&project).expect_err("tampered payload must fail checksum");
    assert!(matches!(err, ModFxModelError::ChecksumMismatch { .. }));

    let mut project_tap = make_test_project();
    state.save_to_project(&mut project_tap).expect("save tap");
    let entry_tap = project_tap
        .extra_fields
        .get_mut(MODFX_EXTENSION_KEY)
        .expect("extra key exists");
    entry_tap["slot_b"]["taps"][0]["delay_ms"] = serde_json::json!(777.0);
    let err_tap = load_from_project(&project_tap).expect_err("tampered tap must fail checksum");
    assert!(matches!(err_tap, ModFxModelError::ChecksumMismatch { .. }));
}

#[test]
fn corrupt_json_and_unsupported_schema_version_errors() {
    let mut project = make_test_project();
    project.extra_fields.insert(
        MODFX_EXTENSION_KEY.to_owned(),
        serde_json::json!({
            "schema_version": 99,
            "active_slot_b": false,
            "checksum_fnv1a64": 0
        }),
    );
    let err_version = load_from_project(&project).expect_err("unsupported schema version");
    assert_eq!(
        err_version,
        ModFxModelError::UnsupportedSchemaVersion {
            found: 99,
            expected: MODFX_SCHEMA_VERSION,
        }
    );

    project.extra_fields.insert(
        MODFX_EXTENSION_KEY.to_owned(),
        serde_json::json!("corrupted_payload_not_an_object"),
    );
    let err_corrupt = load_from_project(&project).expect_err("corrupt json must fail");
    assert!(matches!(err_corrupt, ModFxModelError::InvalidJson(_)));
}

#[test]
fn global_patch_params_and_analog_color_bounds_sanitize() {
    let mut patch = ModFxStudioPatch {
        stereo_width: 9.0,
        dry_wet_mix: 2.0,
        output_trim_db: 50.0,
        color: AnalogColorSpec {
            mode: AnalogColorMode::TubeDrive,
            drive_db: 99.0,
            bbd_stages: 2048,
            tape_wow_depth: f32::NAN,
            tape_flutter_depth: 5.0,
            tape_age_damping: -3.0,
            noise_floor_db: -10.0,
        },
        ..ModFxStudioPatch::default()
    };
    assert!(patch.validate().is_err());
    patch.sanitize();
    assert_eq!(patch.stereo_width, STEREO_WIDTH_MAX);
    assert_eq!(patch.dry_wet_mix, DRY_WET_MIX_MAX);
    assert_eq!(patch.output_trim_db, OUTPUT_TRIM_DB_MAX);
    assert_eq!(patch.color.drive_db, COLOR_DRIVE_DB_MAX);
    assert_eq!(patch.color.tape_wow_depth, 0.0);
    assert_eq!(patch.color.tape_flutter_depth, 1.0);
    assert_eq!(patch.color.tape_age_damping, 0.0);
    assert_eq!(patch.color.noise_floor_db, COLOR_NOISE_FLOOR_DB_MAX);
    assert!(patch.validate().is_ok());

    patch.output_trim_db = -99.0;
    patch.color.noise_floor_db = -200.0;
    patch.sanitize();
    assert_eq!(patch.output_trim_db, OUTPUT_TRIM_DB_MIN);
    assert_eq!(patch.color.noise_floor_db, COLOR_NOISE_FLOOR_DB_MIN);
    assert!(patch.validate().is_ok());
}

fn contains_identifier_token(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    let needle_bytes = needle.as_bytes();
    if needle_bytes.is_empty() || needle_bytes.len() > bytes.len() {
        return false;
    }
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(needle) {
        let idx = start + rel;
        let left_ok = idx == 0 || {
            let b = bytes[idx - 1];
            !(b.is_ascii_alphanumeric() || b == b'_')
        };
        let right_idx = idx + needle_bytes.len();
        let right_ok = right_idx == bytes.len() || {
            let b = bytes[right_idx];
            !(b.is_ascii_alphanumeric() || b == b'_')
        };
        if left_ok && right_ok {
            return true;
        }
        start = idx + 1;
    }
    false
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("multitap_delay_mod_model");
    let entries = std::fs::read_dir(&module_dir).expect("read multitap_delay_mod_model dir");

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
            "line comment found in {:?}",
            path
        );
        assert!(
            !content.contains(slash_star),
            "block comment start found in {:?}",
            path
        );
        assert!(
            !content.contains(star_slash),
            "block comment end found in {:?}",
            path
        );
        assert!(
            !contains_identifier_token(&content, kw_u),
            "forbidden kw_u in {:?}",
            path
        );
        assert!(
            !contains_identifier_token(&content, kw_e),
            "forbidden kw_e in {:?}",
            path
        );
        assert!(
            !contains_identifier_token(&content, kw_hm),
            "forbidden kw_hm in {:?}",
            path
        );
        assert!(
            !contains_identifier_token(&content, kw_hs),
            "forbidden kw_hs in {:?}",
            path
        );

        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden unwrap in prod file {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden expect in prod file {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden panic! in prod file {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden todo! in prod file {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden unimplemented! in prod file {:?}",
                path
            );
        }
    }

    assert!(
        checked_files >= 9,
        "expected at least 9 .rs files in multitap_delay_mod_model, found {checked_files}"
    );
}
