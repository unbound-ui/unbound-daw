use std::collections::BTreeSet;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    AbComparisonSlot, AuditionListenMode, ChannelProcessingMode, DynamicEqNodeSpec, EqFilterShape,
    MAX_DYNAMIC_EQ_NODES, MultibandTransientConfig, ResonanceCharacterMode,
    SPECTRAL_DYNAMICS_EXTENSION_KEY, SPECTRAL_DYNAMICS_SCHEMA_VERSION, SpectralDynamicsCommand,
    SpectralDynamicsModelError, SpectralDynamicsStudioState, SpectralResonanceConfig,
    apply_studio_command, builtin_spectral_dynamics_presets, find_builtin_preset,
    load_spectral_dynamics_state, redo_studio_command, remove_spectral_dynamics_state,
    save_spectral_dynamics_state, state_fnv1a_checksum, undo_studio_command, validate_studio_state,
};

fn test_project() -> Project {
    let name = NonEmptyString::new("频谱动态工作室测试工程").expect("non-empty name");
    let bpm = BpmMilli::new(120_000).expect("valid bpm");
    let ts = TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature");
    Project::new(name, Timebase::new(bpm, ts))
}

#[test]
fn default_studio_state_is_valid() {
    let state = SpectralDynamicsStudioState::default();
    assert_eq!(state.schema_version, SPECTRAL_DYNAMICS_SCHEMA_VERSION);
    assert!(validate_studio_state(&state).is_ok());
}

#[test]
fn validation_rejects_nan_and_inf_values() {
    let mut state = SpectralDynamicsStudioState::default();
    state.slot_a.eq_nodes.push(DynamicEqNodeSpec {
        freq_hz: f64::NAN,
        ..DynamicEqNodeSpec::default()
    });
    assert!(matches!(
        validate_studio_state(&state),
        Err(SpectralDynamicsModelError::NonFiniteValue {
            field: "eq_node.freq_hz",
            ..
        })
    ));

    let mut state = SpectralDynamicsStudioState::default();
    state.slot_a.resonance.depth = f64::INFINITY;
    assert!(matches!(
        validate_studio_state(&state),
        Err(SpectralDynamicsModelError::NonFiniteValue {
            field: "resonance.depth",
            ..
        })
    ));

    let mut state = SpectralDynamicsStudioState::default();
    state.slot_a.transient.bands[0].transient_gain_db = f64::NEG_INFINITY;
    assert!(matches!(
        validate_studio_state(&state),
        Err(SpectralDynamicsModelError::NonFiniteValue {
            field: "transient.band.transient_gain_db",
            ..
        })
    ));
}

#[test]
fn validation_rejects_out_of_range_parameters() {
    let mut low_freq = SpectralDynamicsStudioState::default();
    low_freq.slot_a.eq_nodes.push(DynamicEqNodeSpec {
        freq_hz: 19.9,
        ..DynamicEqNodeSpec::default()
    });
    assert!(matches!(
        validate_studio_state(&low_freq),
        Err(SpectralDynamicsModelError::OutOfRange {
            field: "eq_node.freq_hz",
            ..
        })
    ));

    let mut high_freq = SpectralDynamicsStudioState::default();
    high_freq.slot_a.eq_nodes.push(DynamicEqNodeSpec {
        freq_hz: 20_000.1,
        ..DynamicEqNodeSpec::default()
    });
    assert!(matches!(
        validate_studio_state(&high_freq),
        Err(SpectralDynamicsModelError::OutOfRange {
            field: "eq_node.freq_hz",
            ..
        })
    ));

    let mut bad_q = SpectralDynamicsStudioState::default();
    bad_q.slot_a.eq_nodes.push(DynamicEqNodeSpec {
        q: 0.05,
        ..DynamicEqNodeSpec::default()
    });
    assert!(matches!(
        validate_studio_state(&bad_q),
        Err(SpectralDynamicsModelError::OutOfRange {
            field: "eq_node.q",
            ..
        })
    ));

    let mut bad_dyn_range = SpectralDynamicsStudioState::default();
    bad_dyn_range.slot_a.eq_nodes.push(DynamicEqNodeSpec {
        dynamic_range_db: 24.5,
        ..DynamicEqNodeSpec::default()
    });
    assert!(matches!(
        validate_studio_state(&bad_dyn_range),
        Err(SpectralDynamicsModelError::OutOfRange {
            field: "eq_node.dynamic_range_db",
            ..
        })
    ));

    let mut bad_dyn_range_neg = SpectralDynamicsStudioState::default();
    bad_dyn_range_neg.slot_a.eq_nodes.push(DynamicEqNodeSpec {
        dynamic_range_db: -24.5,
        ..DynamicEqNodeSpec::default()
    });
    assert!(matches!(
        validate_studio_state(&bad_dyn_range_neg),
        Err(SpectralDynamicsModelError::OutOfRange {
            field: "eq_node.dynamic_range_db",
            ..
        })
    ));

    let mut bad_knee = SpectralDynamicsStudioState::default();
    bad_knee.slot_a.eq_nodes.push(DynamicEqNodeSpec {
        knee_db: 12.1,
        ..DynamicEqNodeSpec::default()
    });
    assert!(matches!(
        validate_studio_state(&bad_knee),
        Err(SpectralDynamicsModelError::OutOfRange {
            field: "eq_node.knee_db",
            ..
        })
    ));

    let mut bad_stereo_link = SpectralDynamicsStudioState::default();
    bad_stereo_link.slot_a.resonance.stereo_link = 1.05;
    assert!(matches!(
        validate_studio_state(&bad_stereo_link),
        Err(SpectralDynamicsModelError::OutOfRange {
            field: "resonance.stereo_link",
            ..
        })
    ));

    let mut bad_res_wet = SpectralDynamicsStudioState::default();
    bad_res_wet.slot_a.resonance.wet_mix = -0.01;
    assert!(matches!(
        validate_studio_state(&bad_res_wet),
        Err(SpectralDynamicsModelError::OutOfRange {
            field: "resonance.wet_mix",
            ..
        })
    ));

    let mut bad_trans_wet = SpectralDynamicsStudioState::default();
    bad_trans_wet.slot_a.transient.wet_mix = 1.2;
    assert!(matches!(
        validate_studio_state(&bad_trans_wet),
        Err(SpectralDynamicsModelError::OutOfRange {
            field: "transient.wet_mix",
            ..
        })
    ));
}

#[test]
fn validation_rejects_non_monotonic_crossovers_and_invalid_cutoffs() {
    let mut equal_xover = SpectralDynamicsStudioState::default();
    equal_xover.slot_a.transient.crossover_hz = [1000.0, 1000.0, 5000.0];
    assert!(matches!(
        validate_studio_state(&equal_xover),
        Err(SpectralDynamicsModelError::NonMonotonicCrossover { .. })
    ));

    let mut inverted_xover = SpectralDynamicsStudioState::default();
    inverted_xover.slot_a.transient.crossover_hz = [180.0, 5500.0, 5000.0];
    assert!(matches!(
        validate_studio_state(&inverted_xover),
        Err(SpectralDynamicsModelError::NonMonotonicCrossover { .. })
    ));

    let mut bad_sc_cutoff = SpectralDynamicsStudioState::default();
    bad_sc_cutoff.slot_a.sidechain_hpf_hz = 2000.0;
    bad_sc_cutoff.slot_a.sidechain_lpf_hz = 2000.0;
    assert!(matches!(
        validate_studio_state(&bad_sc_cutoff),
        Err(SpectralDynamicsModelError::InvalidCutoffOrder { .. })
    ));

    let mut bad_res_cutoff = SpectralDynamicsStudioState::default();
    bad_res_cutoff.slot_a.resonance.low_cut_hz = 8000.0;
    bad_res_cutoff.slot_a.resonance.high_cut_hz = 4000.0;
    assert!(matches!(
        validate_studio_state(&bad_res_cutoff),
        Err(SpectralDynamicsModelError::InvalidCutoffOrder { .. })
    ));
}

#[test]
fn validation_rejects_excess_and_duplicate_eq_nodes() {
    let mut too_many = SpectralDynamicsStudioState::default();
    for idx in 0..=MAX_DYNAMIC_EQ_NODES {
        too_many.slot_a.eq_nodes.push(DynamicEqNodeSpec {
            node_id: (idx + 1) as u8,
            ..DynamicEqNodeSpec::default()
        });
    }
    assert!(matches!(
        validate_studio_state(&too_many),
        Err(SpectralDynamicsModelError::TooManyEqNodes { count: 13, max: 12 })
    ));

    let mut dup_id = SpectralDynamicsStudioState::default();
    dup_id.slot_a.eq_nodes.push(DynamicEqNodeSpec {
        node_id: 3,
        ..DynamicEqNodeSpec::default()
    });
    dup_id.slot_a.eq_nodes.push(DynamicEqNodeSpec {
        node_id: 3,
        freq_hz: 2400.0,
        ..DynamicEqNodeSpec::default()
    });
    assert!(matches!(
        validate_studio_state(&dup_id),
        Err(SpectralDynamicsModelError::DuplicateEqNodeId { node_id: 3 })
    ));
}

#[test]
fn builtin_presets_are_complete_valid_and_json_roundtrip() {
    let presets = builtin_spectral_dynamics_presets();
    assert_eq!(presets.len(), 6);

    let expected_names = [
        "母带顺滑去毛刺",
        "人声齿音与箱体共振抑制",
        "底鼓贝斯动态避让",
        "鼓组四频段瞬态冲击增强",
        "原声吉他拨弦柔化",
        "宽广母带中侧精修",
    ];

    let mut ids = BTreeSet::new();
    for (idx, preset) in presets.iter().enumerate() {
        assert!(!preset.id.is_empty());
        assert!(ids.insert(preset.id.clone()));
        assert_eq!(preset.name_zh, expected_names[idx]);
        assert!(!preset.description_zh.is_empty());
        assert!(find_builtin_preset(&preset.id).is_some());

        let state = SpectralDynamicsStudioState {
            slot_a: preset.slot.clone(),
            active_preset_id: Some(preset.id.clone()),
            ..SpectralDynamicsStudioState::default()
        };
        assert!(validate_studio_state(&state).is_ok());

        let json = serde_json::to_string(&state).expect("serialize preset state");
        let decoded: SpectralDynamicsStudioState =
            serde_json::from_str(&json).expect("deserialize preset state");
        assert_eq!(decoded, state);
        assert_eq!(
            state_fnv1a_checksum(&decoded).expect("decoded checksum"),
            state_fnv1a_checksum(&state).expect("original checksum")
        );
    }
}

#[test]
fn commands_and_ab_slots_are_strictly_reversible() {
    let mut state = SpectralDynamicsStudioState::default();
    let initial_checksum = state_fnv1a_checksum(&state).expect("initial checksum");

    let node = DynamicEqNodeSpec {
        node_id: 1,
        enabled: true,
        solo: false,
        shape: EqFilterShape::Bell,
        channel_mode: ChannelProcessingMode::Mid,
        freq_hz: 2400.0,
        static_gain_db: -1.5,
        q: 2.2,
        dynamic_enabled: true,
        dynamic_range_db: -4.0,
        threshold_db: -18.0,
        auto_threshold: false,
        knee_db: 3.0,
        attack_ms: 5.0,
        release_ms: 90.0,
        use_external_sidechain: false,
    };

    let commands = vec![
        SpectralDynamicsCommand::UpsertEqNode(node),
        SpectralDynamicsCommand::SetResonanceConfig(SpectralResonanceConfig {
            enabled: true,
            character: ResonanceCharacterMode::Hard,
            depth: 4.5,
            ..SpectralResonanceConfig::default()
        }),
        SpectralDynamicsCommand::SetTransientConfig(MultibandTransientConfig {
            enabled: true,
            crossover_hz: [150.0, 1000.0, 4500.0],
            ..MultibandTransientConfig::default()
        }),
        SpectralDynamicsCommand::SetSidechainFilter {
            hpf_hz: 60.0,
            lpf_hz: 12_000.0,
        },
        SpectralDynamicsCommand::SetOutputTrimDb(-1.5),
        SpectralDynamicsCommand::CopySlotAToB,
        SpectralDynamicsCommand::SwitchAbSlot(AbComparisonSlot::SlotB),
        SpectralDynamicsCommand::ApplyBuiltinPreset {
            preset_id: "kick_bass_dynamic_ducking".to_owned(),
        },
        SpectralDynamicsCommand::SwapAbSlots,
        SpectralDynamicsCommand::CopySlotBToA,
        SpectralDynamicsCommand::SetAutoGainMatch(false),
        SpectralDynamicsCommand::SetBypass(true),
        SpectralDynamicsCommand::SetListenMode(AuditionListenMode::ResonanceDelta),
        SpectralDynamicsCommand::SaveCustomPreset {
            preset_id: "我的母带模板".to_owned(),
        },
        SpectralDynamicsCommand::LoadCustomPreset {
            preset_id: "我的母带模板".to_owned(),
        },
        SpectralDynamicsCommand::DeleteCustomPreset {
            preset_id: "我的母带模板".to_owned(),
        },
    ];

    let mut history = Vec::new();
    let mut checksums = vec![initial_checksum];
    for cmd in commands {
        let rec = apply_studio_command(&mut state, cmd).expect("apply command");
        let after_hash = state_fnv1a_checksum(&state).expect("after checksum");
        checksums.push(after_hash);
        history.push(rec);
    }

    let final_state = state.clone();
    let final_hash = state_fnv1a_checksum(&final_state).expect("final checksum");

    for (idx, rec) in history.iter().enumerate().rev() {
        undo_studio_command(&mut state, rec).expect("undo command");
        let hash = state_fnv1a_checksum(&state).expect("undo checksum");
        assert_eq!(hash, checksums[idx]);
    }
    assert_eq!(state, SpectralDynamicsStudioState::default());
    assert_eq!(
        state_fnv1a_checksum(&state).expect("restored initial checksum"),
        initial_checksum
    );

    for (idx, rec) in history.iter().enumerate() {
        redo_studio_command(&mut state, rec).expect("redo command");
        let hash = state_fnv1a_checksum(&state).expect("redo checksum");
        assert_eq!(hash, checksums[idx + 1]);
    }
    assert_eq!(state, final_state);
    assert_eq!(
        state_fnv1a_checksum(&state).expect("redone final checksum"),
        final_hash
    );
}

#[test]
fn invalid_command_leaves_state_unchanged() {
    let mut state = SpectralDynamicsStudioState::default();
    let snapshot = state.clone();

    let err = apply_studio_command(
        &mut state,
        SpectralDynamicsCommand::SetSidechainFilter {
            hpf_hz: 5000.0,
            lpf_hz: 1000.0,
        },
    );
    assert!(matches!(
        err,
        Err(SpectralDynamicsModelError::InvalidCutoffOrder { .. })
    ));
    assert_eq!(state, snapshot);
}

#[test]
fn project_persistence_roundtrip_preserves_other_extra_fields_and_rejects_corrupt_data() {
    let mut project = test_project();
    project.extra_fields.insert(
        "other_unrelated_extension".to_owned(),
        serde_json::json!({"keep": true, "count": 42}),
    );

    assert!(
        load_spectral_dynamics_state(&project)
            .expect("empty load")
            .is_none()
    );

    let mut state = SpectralDynamicsStudioState::default();
    apply_studio_command(
        &mut state,
        SpectralDynamicsCommand::ApplyBuiltinPreset {
            preset_id: "drums_four_band_transient_punch".to_owned(),
        },
    )
    .expect("apply preset");
    apply_studio_command(
        &mut state,
        SpectralDynamicsCommand::SaveCustomPreset {
            preset_id: "自定义鼓组".to_owned(),
        },
    )
    .expect("save custom preset");

    let expected_checksum = state_fnv1a_checksum(&state).expect("checksum");
    assert_eq!(
        state_fnv1a_checksum(&state).expect("repeat checksum"),
        expected_checksum
    );

    save_spectral_dynamics_state(&mut project, &state).expect("save to project");
    assert_eq!(
        project.extra_fields.get("other_unrelated_extension"),
        Some(&serde_json::json!({"keep": true, "count": 42}))
    );

    let loaded = load_spectral_dynamics_state(&project)
        .expect("load saved")
        .expect("some state");
    assert_eq!(loaded, state);
    assert_eq!(
        state_fnv1a_checksum(&loaded).expect("loaded checksum"),
        expected_checksum
    );

    let mut neg_zero_state = state.clone();
    neg_zero_state.slot_a.output_trim_db = -0.0;
    assert_eq!(
        state_fnv1a_checksum(&neg_zero_state).expect("neg zero checksum"),
        expected_checksum
    );

    project.extra_fields.insert(
        SPECTRAL_DYNAMICS_EXTENSION_KEY.to_owned(),
        serde_json::json!({"schema_version": 99}),
    );
    assert!(matches!(
        load_spectral_dynamics_state(&project),
        Err(SpectralDynamicsModelError::UnsupportedSchemaVersion {
            found: 99,
            supported: 1
        })
    ));

    project.extra_fields.insert(
        SPECTRAL_DYNAMICS_EXTENSION_KEY.to_owned(),
        serde_json::json!({"active_slot": "SlotA"}),
    );
    assert!(matches!(
        load_spectral_dynamics_state(&project),
        Err(SpectralDynamicsModelError::MissingSchemaVersion)
    ));

    project.extra_fields.insert(
        SPECTRAL_DYNAMICS_EXTENSION_KEY.to_owned(),
        serde_json::json!({"schema_version": 1, "active_slot": "InvalidSlot"}),
    );
    assert!(matches!(
        load_spectral_dynamics_state(&project),
        Err(SpectralDynamicsModelError::Deserialization { .. })
    ));

    assert!(remove_spectral_dynamics_state(&mut project));
    assert!(
        load_spectral_dynamics_state(&project)
            .expect("after remove")
            .is_none()
    );
    assert_eq!(
        project.extra_fields.get("other_unrelated_extension"),
        Some(&serde_json::json!({"keep": true, "count": 42}))
    );
}

fn contains_identifier_token(content: &str, target: &str) -> bool {
    content
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .any(|token| token == target)
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("spectral_dynamics_model");
    let entries = std::fs::read_dir(&module_dir).expect("read spectral_dynamics_model dir");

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

        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(
            !content.contains(star_slash),
            "block comment end in {:?}",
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
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden macro_t in {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden macro_ui in {:?}",
                path
            );
        }
    }
    assert_eq!(checked_files, 11);
}
