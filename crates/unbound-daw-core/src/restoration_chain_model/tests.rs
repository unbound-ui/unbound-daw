use std::fs;
use std::path::Path;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::restoration_chain_model::error::RestorationChainModelError;
use crate::restoration_chain_model::persistence::{
    chain_fnv1a_checksum, load_restoration_chain, remove_restoration_chain, save_restoration_chain,
};
use crate::restoration_chain_model::presets::{
    apply_preset, builtin_restoration_presets, find_builtin_preset,
};
use crate::restoration_chain_model::types::{
    MAX_AR_ORDER, MAX_BATCH_PRESETS, MAX_CLICK_LEN_SAMPLES, MAX_HUM_HARMONICS, MIN_AR_ORDER,
    NOISE_PROFILE_BANDS, NoiseFingerprintMetadata, RESTORATION_CHAIN_EXTENSION_KEY,
    RestorationChainConfig, RestorationModuleOrder,
};
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_test_project() -> Project {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("valid bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature"),
    );
    Project::new(
        NonEmptyString::new("restoration-test").expect("valid project name"),
        timebase,
    )
}

#[test]
fn source_hygiene_guard() {
    let module_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("restoration_chain_model");

    let all_files = [
        "mod.rs",
        "error.rs",
        "types.rs",
        "validation.rs",
        "presets.rs",
        "persistence.rs",
        "tests.rs",
    ];

    let global_forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "safe "),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];

    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];

    for file in all_files {
        let path = module_dir.join(file);
        let content = fs::read_to_string(&path).expect("read module source file");
        for token in global_forbidden {
            assert!(
                !content.contains(token),
                "forbidden token found in {file}: {token}"
            );
        }
        if file != "tests.rs" {
            for token in prod_forbidden {
                assert!(
                    !content.contains(token),
                    "forbidden prod token found in {file}: {token}"
                );
            }
        }
    }
}

#[test]
fn builtin_presets_validate_roundtrip_and_apply() {
    let presets = builtin_restoration_presets();
    assert_eq!(presets.len(), 6);

    let expected_names = [
        "黑胶老唱片去噪去咔嗒",
        "爆音过载削波抢救",
        "50 Hz 交流电哼声清除",
        "室内对话底噪净化",
        "现场录音瞬态异响修复",
        "播客广播全链路精修",
    ];

    for (preset, expected_name) in presets.iter().zip(expected_names.iter()) {
        assert_eq!(preset.name_zh, *expected_name);
        preset.validate().expect("preset must validate");

        let found = find_builtin_preset(&preset.preset_id).expect("preset must be found by id");
        assert_eq!(&found, preset);

        let json = serde_json::to_string(preset).expect("serialize preset");
        let decoded: crate::restoration_chain_model::RestorationBatchPreset =
            serde_json::from_str(&json).expect("deserialize preset");
        assert_eq!(&decoded, preset);

        let mut cfg = RestorationChainConfig::default();
        apply_preset(&mut cfg, preset);
        cfg.validate().expect("config after apply must validate");
        assert_eq!(
            cfg.active_preset_id.as_deref(),
            Some(preset.preset_id.as_str())
        );
        assert_eq!(cfg.de_click, preset.de_click);
        assert_eq!(cfg.de_clip, preset.de_clip);
        assert_eq!(cfg.de_hum, preset.de_hum);
        assert_eq!(cfg.de_noise, preset.de_noise);
        assert_eq!(cfg.dry_wet_mix, preset.dry_wet_mix);
        assert_eq!(cfg.output_trim_db, preset.output_trim_db);
    }

    assert!(find_builtin_preset("missing_preset_id").is_none());
}

#[test]
fn validation_rejects_nan_inf_and_out_of_bounds() {
    let mut cfg = RestorationChainConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.dry_wet_mix = f64::NAN;
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::NonFiniteFloat { .. })
    ));

    cfg = RestorationChainConfig::default();
    cfg.output_trim_db = f64::INFINITY;
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::NonFiniteFloat { .. })
    ));

    cfg = RestorationChainConfig::default();
    cfg.de_click.max_click_len_samples = MAX_CLICK_LEN_SAMPLES + 1;
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::OutOfRangeUsize { .. })
    ));

    cfg = RestorationChainConfig::default();
    cfg.de_click.ar_order = MIN_AR_ORDER - 1;
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::OutOfRangeUsize { .. })
    ));

    cfg = RestorationChainConfig::default();
    cfg.de_click.ar_order = MAX_AR_ORDER + 1;
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::OutOfRangeUsize { .. })
    ));

    cfg = RestorationChainConfig::default();
    cfg.de_clip.threshold_linear = 0.05;
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::OutOfRangeFloat { .. })
    ));

    cfg = RestorationChainConfig::default();
    cfg.de_hum.base_freq_hz = 70.0;
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::OutOfRangeFloat { .. })
    ));

    cfg = RestorationChainConfig::default();
    cfg.de_hum.harmonic_count = MAX_HUM_HARMONICS + 1;
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::OutOfRangeUsize { .. })
    ));

    cfg = RestorationChainConfig::default();
    cfg.de_noise.dd_alpha = 0.999;
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::OutOfRangeFloat { .. })
    ));

    cfg = RestorationChainConfig::default();
    cfg.schema_version = 99;
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::UnsupportedSchemaVersion { .. })
    ));
}

#[test]
fn validation_rejects_invalid_processing_order_fingerprint_and_presets() {
    let mut cfg = RestorationChainConfig {
        processing_order: vec![
            RestorationModuleOrder::DeClick,
            RestorationModuleOrder::DeClip,
            RestorationModuleOrder::DeHum,
        ],
        ..Default::default()
    };
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::InvalidProcessingOrderLength { .. })
    ));

    cfg = RestorationChainConfig::default();
    cfg.processing_order = vec![
        RestorationModuleOrder::DeClick,
        RestorationModuleOrder::DeClick,
        RestorationModuleOrder::DeHum,
        RestorationModuleOrder::DeNoise,
    ];
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::DuplicateModuleInOrder { .. })
    ));

    cfg = RestorationChainConfig::default();
    cfg.noise_fingerprint = Some(NoiseFingerprintMetadata {
        sample_rate_hz: 48_000.0,
        learned_frames: 64,
        band_floor_db: vec![-68.0; NOISE_PROFILE_BANDS - 1],
        profile_label_zh: "空调底噪".to_string(),
    });
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::InvalidFingerprintBandCount { .. })
    ));

    cfg = RestorationChainConfig::default();
    cfg.noise_fingerprint = Some(NoiseFingerprintMetadata {
        sample_rate_hz: 48_000.0,
        learned_frames: 64,
        band_floor_db: vec![-68.0; NOISE_PROFILE_BANDS],
        profile_label_zh: "   ".to_string(),
    });
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::EmptyFingerprintLabel)
    ));

    let mut bad_preset = builtin_restoration_presets().remove(0);
    bad_preset.name_zh = "   ".to_string();
    assert!(matches!(
        bad_preset.validate(),
        Err(RestorationChainModelError::EmptyPresetField { .. })
    ));

    let mut bad_id_preset = builtin_restoration_presets().remove(0);
    bad_id_preset.preset_id = "bad id!".to_string();
    assert!(matches!(
        bad_id_preset.validate(),
        Err(RestorationChainModelError::InvalidPresetId { .. })
    ));

    cfg = RestorationChainConfig::default();
    for idx in 0..=MAX_BATCH_PRESETS {
        let mut preset = builtin_restoration_presets().remove(0);
        preset.preset_id = format!("custom_preset_{idx}");
        cfg.custom_presets.insert(preset.preset_id.clone(), preset);
    }
    assert!(matches!(
        cfg.validate(),
        Err(RestorationChainModelError::TooManyPresets { .. })
    ));
}

#[test]
fn persistence_roundtrip_checksum_normalization_and_tamper_detection() {
    let mut project = make_test_project();
    assert!(
        load_restoration_chain(&project)
            .expect("empty load")
            .is_none()
    );

    let mut cfg_pos = RestorationChainConfig {
        output_trim_db: 0.0,
        ..Default::default()
    };
    cfg_pos.de_noise.sensitivity_db = 0.0;

    let mut cfg_neg = cfg_pos.clone();
    cfg_neg.output_trim_db = -0.0;
    cfg_neg.de_noise.sensitivity_db = -0.0;

    let sum_pos = chain_fnv1a_checksum(&cfg_pos).expect("pos checksum");
    let sum_neg = chain_fnv1a_checksum(&cfg_neg).expect("neg checksum");
    assert_eq!(sum_pos, sum_neg);

    let saved_sum = save_restoration_chain(&mut project, &cfg_neg).expect("save chain");
    assert_eq!(saved_sum, sum_pos);

    let loaded = load_restoration_chain(&project)
        .expect("load chain")
        .expect("chain present");
    assert_eq!(loaded, cfg_pos);

    let raw = project
        .extra_fields
        .get_mut(RESTORATION_CHAIN_EXTENSION_KEY)
        .expect("entry present");
    if let Some(payload) = raw
        .as_object_mut()
        .and_then(|obj| obj.get_mut("payload"))
        .and_then(|v| v.as_object_mut())
    {
        payload.insert("output_trim_db".to_string(), serde_json::json!(3.5));
    }
    assert!(matches!(
        load_restoration_chain(&project),
        Err(RestorationChainModelError::ChecksumMismatch { .. })
    ));

    assert!(remove_restoration_chain(&mut project));
    assert!(!remove_restoration_chain(&mut project));
    assert!(
        load_restoration_chain(&project)
            .expect("after remove")
            .is_none()
    );
}
