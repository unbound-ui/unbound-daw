use std::fs;
use std::path::Path;

use crate::id::AudioAssetId;
use crate::model::Project;

use super::{
    BandFilterConfig, BleedSidechainRule, DrumPieceKind, DrumTriggerChannel, DrumTriggerCommand,
    DrumTriggerError, DrumTriggerHistory, DrumTriggerStudioState, EXTRA_FIELD_KEY,
    MAX_DRUM_CHANNELS, MAX_RR_VARIATIONS, MAX_TRIGGER_SLOTS, MAX_VELOCITY_LAYERS, PhaseAlignConfig,
    PhaseAlignMode, RoundRobinMode, SCHEMA_VERSION, SuppressedBleedConfig, TriggerSampleSlot,
    VelocityLayerSlot, apply_drum_trigger_command, compute_state_fingerprint_fnv1a64,
    decode_canonical_json, encode_canonical_json, load_drum_trigger_state, save_drum_trigger_state,
    validate_state,
};

fn build_empty_project() -> Project {
    let name = crate::patch::NonEmptyString::new("drum-trigger-test").expect("valid name");
    let bpm = crate::timebase::BpmMilli::new(120_000).expect("valid bpm");
    let sig = crate::timebase::TimeSignature::new(4, crate::timebase::BeatUnit::Quarter)
        .expect("valid sig");
    Project::new(name, crate::timebase::Timebase::new(bpm, sig))
}

#[test]
fn standard_kit_preset_is_valid_and_has_expected_layout() {
    let state = DrumTriggerStudioState::with_standard_kit_preset();
    assert_eq!(state.schema_version, SCHEMA_VERSION);
    assert_eq!(state.channels.len(), 8);
    assert!(validate_state(&state).is_ok());
    for channel in state.channels.values() {
        assert_eq!(channel.slots.len(), MAX_TRIGGER_SLOTS);
        assert!(channel.slots[0].enabled);
    }
    let kick = state.channels.get(&1).expect("kick channel");
    assert_eq!(kick.piece_kind, DrumPieceKind::Kick);
    assert_eq!(kick.piece_kind.default_midi_note(), 36);
}

#[test]
fn project_extra_fields_round_trip_is_lossless() {
    let mut project = build_empty_project();
    let original = DrumTriggerStudioState::with_standard_kit_preset();
    save_drum_trigger_state(&mut project, &original).expect("save should succeed");
    assert!(project.extra_fields.contains_key(EXTRA_FIELD_KEY));
    let loaded = load_drum_trigger_state(&project).expect("load should succeed");
    assert_eq!(loaded, original);
    assert_eq!(
        compute_state_fingerprint_fnv1a64(&loaded),
        compute_state_fingerprint_fnv1a64(&original)
    );
}

#[test]
fn missing_extension_key_returns_empty_default_state() {
    let project = build_empty_project();
    let loaded = load_drum_trigger_state(&project).expect("load should succeed");
    assert_eq!(loaded, DrumTriggerStudioState::new());
    assert!(loaded.channels.is_empty());
}

#[test]
fn equivalent_states_with_different_insertion_orders_match_json_and_hash() {
    let mut state_a = DrumTriggerStudioState::new();
    let mut kick_a = DrumTriggerChannel::new_preset(1, DrumPieceKind::Kick);
    kick_a.slots.reverse();
    kick_a.bleed_config.sidechain_channel_ids.insert(4, 0.5);
    kick_a.bleed_config.sidechain_channel_ids.insert(2, 0.9);
    state_a.channels.insert(
        2,
        DrumTriggerChannel::new_preset(2, DrumPieceKind::SnareTop),
    );
    state_a.channels.insert(1, kick_a);

    let mut state_b = DrumTriggerStudioState::new();
    let mut kick_b = DrumTriggerChannel::new_preset(1, DrumPieceKind::Kick);
    kick_b.bleed_config.sidechain_channel_ids.insert(2, 0.9);
    kick_b.bleed_config.sidechain_channel_ids.insert(4, 0.5);
    state_b.channels.insert(1, kick_b);
    state_b.channels.insert(
        2,
        DrumTriggerChannel::new_preset(2, DrumPieceKind::SnareTop),
    );

    let json_a = encode_canonical_json(&state_a).expect("encode a");
    let json_b = encode_canonical_json(&state_b).expect("encode b");
    assert_eq!(json_a, json_b);
    assert_eq!(
        compute_state_fingerprint_fnv1a64(&state_a),
        compute_state_fingerprint_fnv1a64(&state_b)
    );
}

#[test]
fn negative_zero_float_normalizes_to_positive_zero() {
    let mut state_pos = DrumTriggerStudioState::with_standard_kit_preset();
    let mut state_neg = state_pos.clone();
    if let Some(ch) = state_pos.channels.get_mut(&1) {
        ch.slots[0].fine_delay_samples = 0.0;
        ch.phase_config.manual_offset_samples = 0.0;
    }
    if let Some(ch) = state_neg.channels.get_mut(&1) {
        ch.slots[0].fine_delay_samples = -0.0;
        ch.phase_config.manual_offset_samples = -0.0;
    }
    assert_eq!(
        encode_canonical_json(&state_pos).expect("pos json"),
        encode_canonical_json(&state_neg).expect("neg json")
    );
    assert_eq!(
        compute_state_fingerprint_fnv1a64(&state_pos),
        compute_state_fingerprint_fnv1a64(&state_neg)
    );
}

#[test]
fn fnv1a64_fingerprint_avalanche_on_single_field_mutations() {
    let base = DrumTriggerStudioState::with_standard_kit_preset();
    let base_hash = compute_state_fingerprint_fnv1a64(&base);

    let mut m1 = base.clone();
    m1.channels.get_mut(&1).expect("ch1").enabled = false;
    let mut m2 = base.clone();
    m2.channels.get_mut(&1).expect("ch1").slots[0].gain_db_milli = 1;
    let mut m3 = base.clone();
    m3.channels.get_mut(&1).expect("ch1").slots[0].polarity_inverted = true;
    let mut m4 = base.clone();
    m4.channels
        .get_mut(&2)
        .expect("ch2")
        .bleed_config
        .sidechain_channel_ids
        .insert(1, 0.81);
    let mut m5 = base.clone();
    m5.channels
        .get_mut(&1)
        .expect("ch1")
        .phase_config
        .dry_wet_mix = 0.500_01;

    for mutated_hash in [
        compute_state_fingerprint_fnv1a64(&m1),
        compute_state_fingerprint_fnv1a64(&m2),
        compute_state_fingerprint_fnv1a64(&m3),
        compute_state_fingerprint_fnv1a64(&m4),
        compute_state_fingerprint_fnv1a64(&m5),
    ] {
        assert_ne!(mutated_hash, base_hash);
        assert!((mutated_hash ^ base_hash).count_ones() >= 16);
    }
}

#[test]
fn command_apply_undo_and_redo_preserve_exact_state_and_hash() {
    let mut state = DrumTriggerStudioState::with_standard_kit_preset();
    let mut history = DrumTriggerHistory::new();
    let h0 = compute_state_fingerprint_fnv1a64(&state);

    let p1 = apply_drum_trigger_command(
        &mut state,
        DrumTriggerCommand::SetSlotGainDbMilli {
            channel_id: 1,
            slot_index: 0,
            gain_db_milli: -3_500,
        },
    )
    .expect("gain command");
    history.push(p1);
    let h1 = compute_state_fingerprint_fnv1a64(&state);
    assert_ne!(h0, h1);

    let p2 = apply_drum_trigger_command(
        &mut state,
        DrumTriggerCommand::SetSlotPolarity {
            channel_id: 1,
            slot_index: 0,
            polarity_inverted: true,
        },
    )
    .expect("polarity command");
    history.push(p2);
    let h2 = compute_state_fingerprint_fnv1a64(&state);
    assert_ne!(h1, h2);

    assert!(history.undo(&mut state).expect("undo 1"));
    assert_eq!(compute_state_fingerprint_fnv1a64(&state), h1);
    assert!(history.undo(&mut state).expect("undo 2"));
    assert_eq!(compute_state_fingerprint_fnv1a64(&state), h0);
    assert!(!history.undo(&mut state).expect("undo empty"));

    assert!(history.redo(&mut state).expect("redo 1"));
    assert_eq!(compute_state_fingerprint_fnv1a64(&state), h1);
    assert!(history.redo(&mut state).expect("redo 2"));
    assert_eq!(compute_state_fingerprint_fnv1a64(&state), h2);
    assert!(!history.redo(&mut state).expect("redo empty"));
}

#[test]
fn rejected_command_leaves_state_unchanged() {
    let mut state = DrumTriggerStudioState::with_standard_kit_preset();
    let before = state.clone();
    let err = apply_drum_trigger_command(
        &mut state,
        DrumTriggerCommand::SetSlotFineDelay {
            channel_id: 1,
            slot_index: 0,
            fine_delay_samples: f32::NAN,
        },
    )
    .expect_err("NaN must fail");
    assert!(matches!(err, DrumTriggerError::NonFiniteParameter { .. }));
    assert_eq!(state, before);
}

#[test]
fn rejects_non_finite_parameters_across_bleed_phase_and_slot() {
    let base = DrumTriggerStudioState::with_standard_kit_preset();

    let mut s_nan = base.clone();
    s_nan
        .channels
        .get_mut(&1)
        .expect("ch1")
        .bleed_config
        .threshold_db = f32::NAN;
    assert!(matches!(
        validate_state(&s_nan),
        Err(DrumTriggerError::NonFiniteParameter { .. })
    ));

    let mut s_inf = base.clone();
    s_inf
        .channels
        .get_mut(&1)
        .expect("ch1")
        .phase_config
        .dry_wet_mix = f32::INFINITY;
    assert!(matches!(
        validate_state(&s_inf),
        Err(DrumTriggerError::NonFiniteParameter { .. })
    ));

    let mut s_neg_inf = base;
    s_neg_inf.channels.get_mut(&1).expect("ch1").slots[0].decay_ms = f32::NEG_INFINITY;
    assert!(matches!(
        validate_state(&s_neg_inf),
        Err(DrumTriggerError::NonFiniteParameter { .. })
    ));
}

#[test]
fn rejects_invalid_velocity_bounds_zero_and_above_127() {
    let mut state = DrumTriggerStudioState::with_standard_kit_preset();
    state.channels.get_mut(&1).expect("ch1").slots[0].velocity_layers = vec![VelocityLayerSlot {
        min_velocity: 0,
        max_velocity: 127,
        rr_asset_ids: Vec::new(),
        gain_db_milli: 0,
        tune_cents: 0,
    }];
    assert!(matches!(
        validate_state(&state),
        Err(DrumTriggerError::InvalidVelocityBounds { .. })
    ));

    state.channels.get_mut(&1).expect("ch1").slots[0].velocity_layers = vec![VelocityLayerSlot {
        min_velocity: 1,
        max_velocity: 128,
        rr_asset_ids: Vec::new(),
        gain_db_milli: 0,
        tune_cents: 0,
    }];
    assert!(matches!(
        validate_state(&state),
        Err(DrumTriggerError::InvalidVelocityBounds { .. })
    ));

    state.channels.get_mut(&1).expect("ch1").slots[0].velocity_layers = vec![VelocityLayerSlot {
        min_velocity: 90,
        max_velocity: 40,
        rr_asset_ids: Vec::new(),
        gain_db_milli: 0,
        tune_cents: 0,
    }];
    assert!(matches!(
        validate_state(&state),
        Err(DrumTriggerError::InvalidVelocityBounds { .. })
    ));
}

#[test]
fn rejects_overlapping_and_gap_velocity_layers() {
    let mut state = DrumTriggerStudioState::with_standard_kit_preset();
    state.channels.get_mut(&1).expect("ch1").slots[0].velocity_layers = vec![
        VelocityLayerSlot {
            min_velocity: 1,
            max_velocity: 64,
            rr_asset_ids: Vec::new(),
            gain_db_milli: 0,
            tune_cents: 0,
        },
        VelocityLayerSlot {
            min_velocity: 64,
            max_velocity: 127,
            rr_asset_ids: Vec::new(),
            gain_db_milli: 0,
            tune_cents: 0,
        },
    ];
    assert!(matches!(
        validate_state(&state),
        Err(DrumTriggerError::OverlappingVelocityLayers { .. })
    ));

    state.channels.get_mut(&1).expect("ch1").slots[0].velocity_layers = vec![
        VelocityLayerSlot {
            min_velocity: 1,
            max_velocity: 50,
            rr_asset_ids: Vec::new(),
            gain_db_milli: 0,
            tune_cents: 0,
        },
        VelocityLayerSlot {
            min_velocity: 60,
            max_velocity: 127,
            rr_asset_ids: Vec::new(),
            gain_db_milli: 0,
            tune_cents: 0,
        },
    ];
    assert!(matches!(
        validate_state(&state),
        Err(DrumTriggerError::VelocityLayerGap { .. })
    ));

    state.channels.get_mut(&1).expect("ch1").slots[0].velocity_layers = vec![VelocityLayerSlot {
        min_velocity: 1,
        max_velocity: 100,
        rr_asset_ids: Vec::new(),
        gain_db_milli: 0,
        tune_cents: 0,
    }];
    assert!(matches!(
        validate_state(&state),
        Err(DrumTriggerError::VelocityLayerGap { .. })
    ));
}

#[test]
fn accepts_valid_multi_layer_velocity_and_round_robin_assets() {
    let mut state = DrumTriggerStudioState::with_standard_kit_preset();
    let layers = vec![
        VelocityLayerSlot {
            min_velocity: 1,
            max_velocity: 42,
            rr_asset_ids: (1..=MAX_RR_VARIATIONS as u64)
                .map(AudioAssetId::new)
                .collect(),
            gain_db_milli: -6_000,
            tune_cents: -15,
        },
        VelocityLayerSlot {
            min_velocity: 43,
            max_velocity: 90,
            rr_asset_ids: vec![AudioAssetId::new(10), AudioAssetId::new(11)],
            gain_db_milli: 0,
            tune_cents: 0,
        },
        VelocityLayerSlot {
            min_velocity: 91,
            max_velocity: 127,
            rr_asset_ids: vec![AudioAssetId::new(20)],
            gain_db_milli: 1_500,
            tune_cents: 10,
        },
    ];
    apply_drum_trigger_command(
        &mut state,
        DrumTriggerCommand::SetSlotVelocityLayers {
            channel_id: 1,
            slot_index: 0,
            velocity_layers: layers,
        },
    )
    .expect("valid layers should succeed");
    assert!(validate_state(&state).is_ok());
}

#[test]
fn rejects_round_robin_and_velocity_layer_limit_overflow() {
    let mut state = DrumTriggerStudioState::with_standard_kit_preset();
    state.channels.get_mut(&1).expect("ch1").slots[0].velocity_layers = vec![VelocityLayerSlot {
        min_velocity: 1,
        max_velocity: 127,
        rr_asset_ids: (1..=(MAX_RR_VARIATIONS + 1) as u64)
            .map(AudioAssetId::new)
            .collect(),
        gain_db_milli: 0,
        tune_cents: 0,
    }];
    assert!(matches!(
        validate_state(&state),
        Err(DrumTriggerError::RoundRobinLimitExceeded { .. })
    ));

    let too_many_layers = (0..=MAX_VELOCITY_LAYERS)
        .map(|i| VelocityLayerSlot {
            min_velocity: (i + 1) as u8,
            max_velocity: (i + 1) as u8,
            rr_asset_ids: Vec::new(),
            gain_db_milli: 0,
            tune_cents: 0,
        })
        .collect::<Vec<_>>();
    state.channels.get_mut(&1).expect("ch1").slots[0].velocity_layers = too_many_layers;
    assert!(matches!(
        validate_state(&state),
        Err(DrumTriggerError::VelocityLayerLimitExceeded { .. })
    ));
}

#[test]
fn rejects_slot_index_out_of_bounds_and_duplicates() {
    let mut state = DrumTriggerStudioState::with_standard_kit_preset();
    state.channels.get_mut(&1).expect("ch1").slots.truncate(1);
    let bad_slot = TriggerSampleSlot::new_default(8, "越界槽位");
    let err = apply_drum_trigger_command(
        &mut state,
        DrumTriggerCommand::UpsertSlot {
            channel_id: 1,
            slot: Box::new(bad_slot),
        },
    )
    .expect_err("slot 8 must fail");
    assert!(matches!(err, DrumTriggerError::InvalidSlotIndex { .. }));

    let mut full_state = DrumTriggerStudioState::with_standard_kit_preset();
    full_state
        .channels
        .get_mut(&1)
        .expect("ch1")
        .slots
        .push(TriggerSampleSlot::new_default(0, "重复槽位"));
    assert!(matches!(
        validate_state(&full_state),
        Err(DrumTriggerError::SlotLimitExceeded { .. })
    ));

    let mut dup_state = DrumTriggerStudioState::new();
    let mut ch = DrumTriggerChannel::new_preset(1, DrumPieceKind::Kick);
    ch.slots.truncate(2);
    ch.slots[1].slot_index = 0;
    dup_state.channels.insert(1, ch);
    assert!(matches!(
        validate_state(&dup_state),
        Err(DrumTriggerError::DuplicateSlotIndex { .. })
    ));
}

#[test]
fn rejects_channel_limit_exceeded_and_mismatched_key() {
    let mut state = DrumTriggerStudioState::new();
    for id in 1..=(MAX_DRUM_CHANNELS as u32 + 1) {
        state.channels.insert(
            id,
            DrumTriggerChannel::new_preset(id, DrumPieceKind::Percussion),
        );
    }
    assert!(matches!(
        validate_state(&state),
        Err(DrumTriggerError::ChannelLimitExceeded { .. })
    ));

    let mut mismatch = DrumTriggerStudioState::new();
    mismatch
        .channels
        .insert(99, DrumTriggerChannel::new_preset(1, DrumPieceKind::Kick));
    assert!(matches!(
        validate_state(&mismatch),
        Err(DrumTriggerError::MismatchedChannelKey { .. })
    ));
}

#[test]
fn rejects_invalid_bleed_sidechain_and_frequency_order() {
    let mut state = DrumTriggerStudioState::with_standard_kit_preset();
    let mut bleed = SuppressedBleedConfig::default();
    bleed.sidechain_channel_ids.insert(1, 0.5);
    let err = apply_drum_trigger_command(
        &mut state,
        DrumTriggerCommand::UpdateBleedConfig {
            channel_id: 1,
            bleed_config: Box::new(bleed),
        },
    )
    .expect_err("self sidechain must fail");
    assert!(matches!(
        err,
        DrumTriggerError::InvalidSidechainSelfReference { channel_id: 1 }
    ));

    let bad_freq = SuppressedBleedConfig {
        target_hpf_hz: 5_000.0,
        target_lpf_hz: 2_000.0,
        ..Default::default()
    };
    assert!(matches!(
        apply_drum_trigger_command(
            &mut state,
            DrumTriggerCommand::UpdateBleedConfig {
                channel_id: 1,
                bleed_config: Box::new(bad_freq),
            },
        ),
        Err(DrumTriggerError::InvalidFrequencyOrder { .. })
    ));

    let bad_lookahead = SuppressedBleedConfig {
        lookahead_samples: 200,
        ..Default::default()
    };
    assert!(matches!(
        apply_drum_trigger_command(
            &mut state,
            DrumTriggerCommand::UpdateBleedConfig {
                channel_id: 1,
                bleed_config: Box::new(bad_lookahead),
            },
        ),
        Err(DrumTriggerError::OutOfRange { .. })
    ));
}

#[test]
fn canonical_json_round_trips_full_sidechain_rules_and_phase_config() {
    let mut state = DrumTriggerStudioState::with_standard_kit_preset();
    let bleed = SuppressedBleedConfig {
        enabled: true,
        target_hpf_hz: 90.0,
        target_lpf_hz: 13_500.0,
        threshold_db: -21.5,
        hysteresis_db: 3.5,
        bleed_rejection_ratio_db: 14.0,
        sidechain_channel_ids: [(1, 0.9), (6, 0.65)].into_iter().collect(),
        band_filter: BandFilterConfig {
            low_cutoff_hz: 150.0,
            high_cutoff_hz: 5_000.0,
            low_weight: 1.2,
            mid_weight: 1.0,
            high_weight: 0.6,
        },
        sidechain_rules: vec![BleedSidechainRule {
            source_channel_id: 6,
            weight: 0.85,
            band_mask: BandFilterConfig::default(),
        }],
        lookahead_samples: 64,
    };
    apply_drum_trigger_command(
        &mut state,
        DrumTriggerCommand::UpdateBleedConfig {
            channel_id: 2,
            bleed_config: Box::new(bleed),
        },
    )
    .expect("update bleed");
    apply_drum_trigger_command(
        &mut state,
        DrumTriggerCommand::UpdatePhaseConfig {
            channel_id: 2,
            phase_config: PhaseAlignConfig {
                mode: PhaseAlignMode::ManualSamples,
                max_search_samples: 128,
                manual_offset_samples: 14.25,
                master_polarity_inverted: true,
                dry_wet_mix: 0.72,
                dynamics_preserve: 0.9,
            },
        },
    )
    .expect("update phase");
    apply_drum_trigger_command(
        &mut state,
        DrumTriggerCommand::SetSlotRoundRobinMode {
            channel_id: 2,
            slot_index: 0,
            rr_mode: RoundRobinMode::AlternatingLeftRight,
        },
    )
    .expect("update rr");

    let json = encode_canonical_json(&state).expect("encode");
    let decoded = decode_canonical_json(&json).expect("decode");
    assert_eq!(decoded, state);
}

#[test]
fn rejects_unsupported_schema_version() {
    let mut state = DrumTriggerStudioState::new();
    state.schema_version = 99;
    assert!(matches!(
        validate_state(&state),
        Err(DrumTriggerError::UnsupportedSchemaVersion {
            version: 99,
            max_supported: SCHEMA_VERSION,
        })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/drum_trigger_model");
    let entries = fs::read_dir(&dir).expect("read module dir");
    let mut checked_files = 0usize;

    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let kw_unw = [".un", "wrap("].concat();
    let kw_exp = [".ex", "pect("].concat();
    let kw_pan = ["pan", "ic!("].concat();
    let kw_td = ["to", "do!("].concat();
    let kw_uni = ["unimple", "mented!("].concat();
    let slash_comment = ["/", "/"].concat();
    let block_comment = ["/", "*"].concat();

    for entry in entries {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("utf8 filename");
        let source = fs::read_to_string(&path).expect("read rs file");

        assert!(
            !source.contains(&slash_comment),
            "{file_name} must contain zero line comments"
        );
        assert!(
            !source.contains(&block_comment),
            "{file_name} must contain zero block comments"
        );
        assert!(
            !source.contains(&kw_u),
            "{file_name} must not contain {kw_u}"
        );
        assert!(
            !source.contains(&kw_e),
            "{file_name} must not contain {kw_e}"
        );
        assert!(
            !source.contains(&kw_hm),
            "{file_name} must not contain {kw_hm}"
        );
        assert!(
            !source.contains(&kw_hs),
            "{file_name} must not contain {kw_hs}"
        );

        if file_name != "tests.rs" {
            assert!(
                !source.contains(&kw_unw),
                "{file_name} must not call {kw_unw}"
            );
            assert!(
                !source.contains(&kw_exp),
                "{file_name} must not call {kw_exp}"
            );
            assert!(
                !source.contains(&kw_pan),
                "{file_name} must not call {kw_pan}"
            );
            assert!(
                !source.contains(&kw_td),
                "{file_name} must not call {kw_td}"
            );
            assert!(
                !source.contains(&kw_uni),
                "{file_name} must not call {kw_uni}"
            );
        }
    }

    assert!(checked_files >= 6);
}
