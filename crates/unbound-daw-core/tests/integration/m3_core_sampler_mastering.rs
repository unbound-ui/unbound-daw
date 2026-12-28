use std::collections::BTreeMap;

use unbound_daw_core::{
    AudioAssetId, AudioAssetRef, BeatUnit, BpmMilli, BusId, BusKind, BusTarget, ChokeGroupId,
    GainDb, MACRO_SLOT_COUNT, MAX_MASTERING_TRUE_PEAK_CEILING_DBTP, MacroBinding, MacroCurve,
    MacroSlot, MasteringPresetKind, MixerBus, NodeKindId, NodeSpec, NonEmptyString, Pan, ParamKey,
    PatchGraph, PatchNode, PatchNodeId, PortDirection, PortKind, PortName, PortSpec, Project,
    RoundRobinGroupId, SAMPLER_MASTERING_EXTENSION_KEY, SamplerFilterAdsr, SamplerFilterKind,
    SamplerKeyRange, SamplerLoopRange, SamplerMasteringCommand, SamplerMasteringDiffAction,
    SamplerMasteringError, SamplerMasteringHistory, SamplerMatrixSpec, SamplerVelocityRange,
    SamplerZoneId, SamplerZoneSpec, SidechainBinding, SidechainEndpoint, StaticNodeRegistry,
    TimeSignature, Timebase, Track, TrackFreezeState, TrackId, TrackRecordArm,
    apply_sampler_mastering_command, build_empty_macro_bank, build_mastering_preset, decode_json,
    encode_json, evaluate_macro_bank, evaluate_macro_binding, evaluate_macro_slot,
    load_project_sampler_mastering, validate_macro_binding, validate_mastering_chain,
    validate_sampler_zone, validate_sidechain_binding,
};

fn build_registry() -> StaticNodeRegistry {
    let mut reg = StaticNodeRegistry::new();
    reg.register(NodeSpec {
        kind: NodeKindId::new("audio.pass").expect("kind"),
        ports: vec![PortSpec {
            name: PortName::new("out").expect("port"),
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params: BTreeMap::new(),
    });
    reg
}

fn pass_patch(node_id: u64) -> PatchGraph {
    PatchGraph::new(PatchNode {
        id: PatchNodeId::new(node_id),
        kind: NodeKindId::new("audio.pass").expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn build_fixture_project() -> (Project, TrackId, TrackId, BusId, AudioAssetId) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
    );
    let mut project = Project::new(
        NonEmptyString::new("M3 Sampler Mastering").expect("name"),
        timebase,
    );

    let drums_track_id = project.id_allocator.allocate_track().expect("track 1");
    let bass_track_id = project.id_allocator.allocate_track().expect("track 2");
    let drum_bus_id = project.id_allocator.allocate_bus().expect("bus 1");
    let kick_asset_id = project
        .id_allocator
        .allocate_audio_asset()
        .expect("asset 1");
    let drums_node = project.id_allocator.allocate_patch_node().expect("node 1");
    let bass_node = project.id_allocator.allocate_patch_node().expect("node 2");
    let bus_node = project.id_allocator.allocate_patch_node().expect("node 3");

    project.tracks.insert(
        drums_track_id,
        Track {
            id: drums_track_id,
            name: NonEmptyString::new("Drums").expect("drums"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: 0,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: pass_patch(drums_node.get()),
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.insert(
        bass_track_id,
        Track {
            id: bass_track_id,
            name: NonEmptyString::new("Bass").expect("bass"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: 1,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: pass_patch(bass_node.get()),
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        },
    );
    project.buses.insert(
        drum_bus_id,
        MixerBus {
            id: drum_bus_id,
            name: NonEmptyString::new("Drum Bus").expect("bus name"),
            kind: BusKind::Group,
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            output_target: BusTarget::Master,
            fx_chain: pass_patch(bus_node.get()),
            extra_fields: BTreeMap::new(),
        },
    );
    project.audio_assets.insert(
        kick_asset_id,
        AudioAssetRef {
            id: kick_asset_id,
            name: NonEmptyString::new("Kick OneShot").expect("asset name"),
            relative_path: "assets/kick.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 48_000,
            content_fnv1a_64: 0xABCD_1234_5678_90EF,
            extra_fields: BTreeMap::new(),
        },
    );

    (
        project,
        drums_track_id,
        bass_track_id,
        drum_bus_id,
        kick_asset_id,
    )
}

fn build_valid_zone(zone_id: u64, asset_id: AudioAssetId) -> SamplerZoneSpec {
    SamplerZoneSpec {
        zone_id: SamplerZoneId::new(zone_id).expect("zone id"),
        name: NonEmptyString::new(format!("Zone {zone_id}")).expect("zone name"),
        asset_id,
        key_range: SamplerKeyRange::new(36, 48).expect("key range"),
        root_key: 36,
        velocity_range: SamplerVelocityRange::new(1, 127).expect("velocity range"),
        start_frame: 0,
        end_frame: 24_000,
        loop_range: Some(SamplerLoopRange::new(4_000, 16_000).expect("loop range")),
        pitch_semitones: 0,
        pitch_cents: 0.0,
        gain_db: -1.5,
        pan: 0.0,
        filter_adsr: SamplerFilterAdsr {
            filter_kind: SamplerFilterKind::LowPass,
            cutoff_hz: 12_000.0,
            resonance: 0.25,
            attack_ms: 2.0,
            decay_ms: 120.0,
            sustain: 0.7,
            release_ms: 80.0,
            envelope_amount: 0.35,
        },
        round_robin_group: Some(RoundRobinGroupId::new(1).expect("rr group")),
        round_robin_order: 0,
        choke_group: Some(ChokeGroupId::new(1).expect("choke group")),
    }
}

fn build_valid_sidechain(source_track: TrackId, target_bus: BusId) -> SidechainBinding {
    SidechainBinding {
        target: SidechainEndpoint::Bus { bus_id: target_bus },
        source: SidechainEndpoint::Track {
            track_id: source_track,
        },
        threshold_db: -18.0,
        ratio: 4.0,
        attack_ms: 5.0,
        release_ms: 95.0,
        knee_db: 3.0,
        wet_mix: 1.0,
    }
}

#[test]
fn whitebox_mastering_presets_respect_true_peak_ceiling_and_serialize() {
    let presets = [
        MasteringPresetKind::StreamingBalanced,
        MasteringPresetKind::WarmTape,
        MasteringPresetKind::HighDynamicAcoustic,
    ];

    for preset in presets {
        let chain = build_mastering_preset(preset, None).expect("preset must build");
        assert_eq!(chain.preset, preset);
        assert!(!chain.dynamic_eq_bands.is_empty());
        assert!(
            chain.limiter.true_peak_ceiling_dbtp <= MAX_MASTERING_TRUE_PEAK_CEILING_DBTP,
            "preset {preset:?} ceiling {} exceeded {}",
            chain.limiter.true_peak_ceiling_dbtp,
            MAX_MASTERING_TRUE_PEAK_CEILING_DBTP
        );
        validate_mastering_chain(&chain, None).expect("preset must validate");

        let json = serde_json::to_string(&chain).expect("serialize preset");
        let decoded: unbound_daw_core::MasteringChainSpec =
            serde_json::from_str(&json).expect("deserialize preset");
        assert_eq!(chain, decoded);
    }
}

#[test]
fn invalid_configs_are_rejected_atomically_without_mutating_project() {
    let (mut project, drums_track_id, bass_track_id, drum_bus_id, kick_asset_id) =
        build_fixture_project();
    let initial_revision = project.revision;
    let initial_extra = project.extra_fields.clone();

    let self_loop_track = SidechainBinding {
        target: SidechainEndpoint::Track {
            track_id: drums_track_id,
        },
        source: SidechainEndpoint::Track {
            track_id: drums_track_id,
        },
        threshold_db: -18.0,
        ratio: 4.0,
        attack_ms: 5.0,
        release_ms: 90.0,
        knee_db: 2.0,
        wet_mix: 1.0,
    };
    let err = validate_sidechain_binding(&self_loop_track, Some(&project)).unwrap_err();
    assert!(matches!(
        err,
        SamplerMasteringError::SelfLoopSidechainBinding { .. }
    ));

    let self_loop_master = SidechainBinding {
        target: SidechainEndpoint::Master,
        source: SidechainEndpoint::Master,
        ..self_loop_track
    };
    let err = apply_sampler_mastering_command(
        &mut project,
        &SamplerMasteringCommand::ApplyMasteringPreset {
            preset: MasteringPresetKind::StreamingBalanced,
            sidechain: Some(self_loop_master),
        },
    )
    .unwrap_err();
    assert!(matches!(
        err,
        SamplerMasteringError::SelfLoopSidechainBinding {
            endpoint: SidechainEndpoint::Master
        }
    ));
    assert_eq!(project.revision, initial_revision);
    assert_eq!(project.extra_fields, initial_extra);

    let mut bad_key_zone = build_valid_zone(1, kick_asset_id);
    bad_key_zone.key_range = SamplerKeyRange { low: 72, high: 60 };
    assert!(matches!(
        validate_sampler_zone(&bad_key_zone, Some(48_000)).unwrap_err(),
        SamplerMasteringError::InvalidKeyRange { low: 72, high: 60 }
    ));

    let mut bad_vel_zone = build_valid_zone(2, kick_asset_id);
    bad_vel_zone.velocity_range = SamplerVelocityRange { low: 0, high: 127 };
    assert!(matches!(
        validate_sampler_zone(&bad_vel_zone, Some(48_000)).unwrap_err(),
        SamplerMasteringError::InvalidVelocityRange { low: 0, high: 127 }
    ));

    let mut bad_loop_zone = build_valid_zone(3, kick_asset_id);
    bad_loop_zone.loop_range = Some(SamplerLoopRange {
        start_frame: 18_000,
        end_frame: 12_000,
    });
    assert!(matches!(
        validate_sampler_zone(&bad_loop_zone, Some(48_000)).unwrap_err(),
        SamplerMasteringError::InvalidLoopRange {
            start_frame: 18_000,
            end_frame: 12_000
        }
    ));

    let mut loop_out_of_zone = build_valid_zone(4, kick_asset_id);
    loop_out_of_zone.loop_range = Some(SamplerLoopRange {
        start_frame: 4_000,
        end_frame: 30_000,
    });
    assert!(matches!(
        validate_sampler_zone(&loop_out_of_zone, Some(48_000)).unwrap_err(),
        SamplerMasteringError::LoopRangeOutOfZoneBounds { .. }
    ));

    let mut exceeds_asset_zone = build_valid_zone(5, kick_asset_id);
    exceeds_asset_zone.end_frame = 96_000;
    assert!(matches!(
        validate_sampler_zone(&exceeds_asset_zone, Some(48_000)).unwrap_err(),
        SamplerMasteringError::FrameRangeExceedsAsset {
            end_frame: 96_000,
            asset_frame_count: 48_000
        }
    ));

    let mut nan_zone = build_valid_zone(6, kick_asset_id);
    nan_zone.pitch_cents = f64::NAN;
    assert!(matches!(
        validate_sampler_zone(&nan_zone, Some(48_000)).unwrap_err(),
        SamplerMasteringError::NonFiniteFloat {
            field: "zone.pitch_cents",
            ..
        }
    ));

    let mut bad_ceiling_chain = build_mastering_preset(
        MasteringPresetKind::WarmTape,
        Some(build_valid_sidechain(drums_track_id, drum_bus_id)),
    )
    .expect("preset");
    bad_ceiling_chain.limiter.true_peak_ceiling_dbtp = -0.3;
    let err = apply_sampler_mastering_command(
        &mut project,
        &SamplerMasteringCommand::SetMasteringChain {
            chain: bad_ceiling_chain,
        },
    )
    .unwrap_err();
    assert!(matches!(
        err,
        SamplerMasteringError::InvalidTruePeakCeilingDbtp { .. }
    ));
    assert_eq!(project.revision, initial_revision);
    assert_eq!(project.extra_fields, initial_extra);

    let inverted_binding = MacroBinding {
        target_param: ParamKey::new("master.limiter.release_ms").expect("key"),
        min_value: 200.0,
        max_value: 40.0,
        curve: MacroCurve::Linear,
    };
    assert!(matches!(
        validate_macro_binding(0, &inverted_binding).unwrap_err(),
        SamplerMasteringError::InvertedMacroRange { slot_index: 0, .. }
    ));

    let mut bad_bank = build_empty_macro_bank().expect("empty bank");
    bad_bank.slots[0].bindings.push(inverted_binding);
    let err = apply_sampler_mastering_command(
        &mut project,
        &SamplerMasteringCommand::SetMacroBank {
            bank: Box::new(bad_bank),
        },
    )
    .unwrap_err();
    assert!(matches!(
        err,
        SamplerMasteringError::InvertedMacroRange { slot_index: 0, .. }
    ));
    assert_eq!(project.revision, initial_revision);
    assert_eq!(project.extra_fields, initial_extra);

    let err = apply_sampler_mastering_command(
        &mut project,
        &SamplerMasteringCommand::SetMacroValue {
            slot_index: 0,
            value: 0.5,
        },
    )
    .unwrap_err();
    assert!(matches!(
        err,
        SamplerMasteringError::MacroBankNotInitialized
    ));
    assert_eq!(project.revision, initial_revision);

    let _ = bass_track_id;
}

#[test]
fn macro_evaluation_covers_linear_logarithmic_bipolar_and_boundaries() {
    let linear = MacroBinding {
        target_param: ParamKey::new("master.stereo_width").expect("key"),
        min_value: 0.5,
        max_value: 1.5,
        curve: MacroCurve::Linear,
    };
    assert!((evaluate_macro_binding(0, 0.0, &linear).expect("min") - 0.5).abs() < 1e-12);
    assert!((evaluate_macro_binding(0, 0.5, &linear).expect("mid") - 1.0).abs() < 1e-12);
    assert!((evaluate_macro_binding(0, 1.0, &linear).expect("max") - 1.5).abs() < 1e-12);

    let log_positive = MacroBinding {
        target_param: ParamKey::new("filter.cutoff_hz").expect("key"),
        min_value: 100.0,
        max_value: 10_000.0,
        curve: MacroCurve::Logarithmic,
    };
    let log_min = evaluate_macro_binding(1, 0.0, &log_positive).expect("log min");
    let log_mid = evaluate_macro_binding(1, 0.5, &log_positive).expect("log mid");
    let log_max = evaluate_macro_binding(1, 1.0, &log_positive).expect("log max");
    assert!((log_min - 100.0).abs() < 1e-9);
    assert!((log_mid - 1_000.0).abs() < 1e-6);
    assert!((log_max - 10_000.0).abs() < 1e-9);

    let log_with_zero = MacroBinding {
        target_param: ParamKey::new("master.saturation_drive_db").expect("key"),
        min_value: 0.0,
        max_value: 12.0,
        curve: MacroCurve::Logarithmic,
    };
    let z_min = evaluate_macro_binding(2, 0.0, &log_with_zero).expect("z min");
    let z_mid = evaluate_macro_binding(2, 0.5, &log_with_zero).expect("z mid");
    let z_max = evaluate_macro_binding(2, 1.0, &log_with_zero).expect("z max");
    assert!((z_min - 0.0).abs() < 1e-12);
    assert!(z_mid > z_min && z_mid < z_max);
    assert!((z_max - 12.0).abs() < 1e-12);

    let bipolar = MacroBinding {
        target_param: ParamKey::new("eq.band0.static_gain_db").expect("key"),
        min_value: -12.0,
        max_value: 12.0,
        curve: MacroCurve::Bipolar,
    };
    let bp_min = evaluate_macro_binding(3, 0.0, &bipolar).expect("bp min");
    let bp_q1 = evaluate_macro_binding(3, 0.25, &bipolar).expect("bp q1");
    let bp_mid = evaluate_macro_binding(3, 0.5, &bipolar).expect("bp mid");
    let bp_q3 = evaluate_macro_binding(3, 0.75, &bipolar).expect("bp q3");
    let bp_max = evaluate_macro_binding(3, 1.0, &bipolar).expect("bp max");
    assert!((bp_min - (-12.0)).abs() < 1e-12);
    assert!(bp_q1 > bp_min && bp_q1 < 0.0);
    assert!(bp_mid.abs() < 1e-12);
    assert!((bp_q1 + bp_q3).abs() < 1e-12);
    assert!((bp_max - 12.0).abs() < 1e-12);

    let mut bank = build_empty_macro_bank().expect("bank");
    assert_eq!(bank.slots.len(), MACRO_SLOT_COUNT);
    bank.slots[0].value = 0.5;
    bank.slots[0].bindings = vec![linear, log_positive];
    bank.slots[3].value = 0.75;
    bank.slots[3].bindings = vec![bipolar];

    let slot0_eval = evaluate_macro_slot(&bank.slots[0]).expect("slot 0 eval");
    assert_eq!(slot0_eval.len(), 2);
    let bank_eval = evaluate_macro_bank(&bank).expect("bank eval");
    assert_eq!(bank_eval.len(), 3);
    assert_eq!(bank_eval[0].slot_index, 0);
    assert_eq!(bank_eval[2].slot_index, 3);

    assert!(matches!(
        evaluate_macro_binding(8, 0.5, &bank.slots[0].bindings[0]).unwrap_err(),
        SamplerMasteringError::InvalidMacroSlotIndex { index: 8 }
    ));
    assert!(matches!(
        evaluate_macro_binding(0, f64::INFINITY, &bank.slots[0].bindings[0]).unwrap_err(),
        SamplerMasteringError::NonFiniteFloat {
            field: "macro_slot.value",
            ..
        }
    ));
}

#[test]
fn transactional_commands_diff_summary_and_symmetric_undo_redo() {
    let (mut project, drums_track_id, _bass_track_id, drum_bus_id, kick_asset_id) =
        build_fixture_project();
    let initial_revision = project.revision;
    let mut history = SamplerMasteringHistory::new();

    let matrix = SamplerMatrixSpec {
        track_id: drums_track_id,
        name: NonEmptyString::new("Kit A").expect("kit"),
        max_polyphony: 32,
        choke_fade_ms: 4.0,
        zones: vec![build_valid_zone(1, kick_asset_id)],
    };

    let rec1 = history
        .apply(
            &mut project,
            &SamplerMasteringCommand::UpsertSamplerMatrix { matrix },
        )
        .expect("upsert matrix");
    assert_eq!(rec1.diff.sampler_matrices_added, vec![drums_track_id]);
    assert!(!rec1.diff.is_empty());

    let zone2 = build_valid_zone(2, kick_asset_id);
    let rec2 = history
        .apply(
            &mut project,
            &SamplerMasteringCommand::UpsertSamplerZone {
                track_id: drums_track_id,
                zone: zone2,
            },
        )
        .expect("upsert zone");
    assert_eq!(rec2.diff.sampler_matrices_modified, vec![drums_track_id]);

    let rec3 = history
        .apply(
            &mut project,
            &SamplerMasteringCommand::RemoveSamplerZone {
                track_id: drums_track_id,
                zone_id: SamplerZoneId::new(2).expect("id"),
            },
        )
        .expect("remove zone");
    assert_eq!(rec3.diff.sampler_matrices_modified, vec![drums_track_id]);

    let rec4 = history
        .apply(
            &mut project,
            &SamplerMasteringCommand::ApplyMasteringPreset {
                preset: MasteringPresetKind::HighDynamicAcoustic,
                sidechain: Some(build_valid_sidechain(drums_track_id, drum_bus_id)),
            },
        )
        .expect("apply preset");
    assert!(rec4.diff.mastering_chain_changed);
    assert_eq!(
        rec4.diff.changes[0].action,
        SamplerMasteringDiffAction::Added
    );

    let mut bank = build_empty_macro_bank().expect("bank");
    bank.slots[0].bindings.push(MacroBinding {
        target_param: ParamKey::new("master.stereo_width").expect("key"),
        min_value: 0.8,
        max_value: 1.4,
        curve: MacroCurve::Linear,
    });
    let rec5 = history
        .apply(
            &mut project,
            &SamplerMasteringCommand::SetMacroBank {
                bank: Box::new(bank),
            },
        )
        .expect("set macro bank");
    assert_eq!(rec5.diff.macro_slots_changed.len(), MACRO_SLOT_COUNT);

    let rec6 = history
        .apply(
            &mut project,
            &SamplerMasteringCommand::UpdateMacroSlot {
                slot: MacroSlot {
                    index: 1,
                    name: NonEmptyString::new("Warmth").expect("name"),
                    value: 0.5,
                    bindings: vec![MacroBinding {
                        target_param: ParamKey::new("master.saturation_drive_db").expect("key"),
                        min_value: 0.0,
                        max_value: 6.0,
                        curve: MacroCurve::Logarithmic,
                    }],
                },
            },
        )
        .expect("update macro slot");
    assert_eq!(rec6.diff.macro_slots_changed, vec![1]);

    let rec7 = history
        .apply(
            &mut project,
            &SamplerMasteringCommand::SetMacroValue {
                slot_index: 0,
                value: 0.65,
            },
        )
        .expect("set macro value");
    assert_eq!(rec7.diff.macro_slots_changed, vec![0]);

    let final_state = load_project_sampler_mastering(&project).expect("final state");
    let final_revision = project.revision;
    assert_eq!(history.undo_len(), 7);
    assert_eq!(history.redo_len(), 0);

    for _ in 0..7 {
        let undone = history.undo(&mut project).expect("undo");
        assert!(undone.is_some());
    }
    assert!(history.undo(&mut project).expect("empty undo").is_none());
    assert_eq!(project.revision, initial_revision);
    assert!(
        !project
            .extra_fields
            .contains_key(SAMPLER_MASTERING_EXTENSION_KEY)
    );
    assert!(
        load_project_sampler_mastering(&project)
            .expect("empty state")
            .is_empty()
    );

    for _ in 0..7 {
        let redone = history.redo(&mut project).expect("redo");
        assert!(redone.is_some());
    }
    assert!(history.redo(&mut project).expect("empty redo").is_none());
    assert_eq!(project.revision, final_revision);
    assert_eq!(
        load_project_sampler_mastering(&project).expect("restored state"),
        final_state
    );
}

#[test]
fn schema_v1_backward_compatibility_and_deterministic_json_roundtrip() {
    let (mut project, drums_track_id, _bass_track_id, drum_bus_id, kick_asset_id) =
        build_fixture_project();
    let registry = build_registry();

    let legacy_json = encode_json(&project).expect("encode legacy v1");
    assert!(!legacy_json.contains(SAMPLER_MASTERING_EXTENSION_KEY));

    let legacy_loaded = decode_json(&legacy_json, &registry).expect("decode legacy v1");
    let legacy_state =
        load_project_sampler_mastering(&legacy_loaded.project).expect("load legacy state");
    assert!(legacy_state.is_empty());

    let mut history = SamplerMasteringHistory::new();
    history
        .apply(
            &mut project,
            &SamplerMasteringCommand::UpsertSamplerMatrix {
                matrix: SamplerMatrixSpec {
                    track_id: drums_track_id,
                    name: NonEmptyString::new("Drum Rack").expect("name"),
                    max_polyphony: 64,
                    choke_fade_ms: 3.5,
                    zones: vec![build_valid_zone(10, kick_asset_id)],
                },
            },
        )
        .expect("matrix");
    history
        .apply(
            &mut project,
            &SamplerMasteringCommand::ApplyMasteringPreset {
                preset: MasteringPresetKind::StreamingBalanced,
                sidechain: Some(build_valid_sidechain(drums_track_id, drum_bus_id)),
            },
        )
        .expect("preset");
    let mut bank = build_empty_macro_bank().expect("bank");
    bank.slots[2].value = 0.4;
    bank.slots[2].bindings.push(MacroBinding {
        target_param: ParamKey::new("master.saturation_drive_db").expect("key"),
        min_value: 0.0,
        max_value: 6.0,
        curve: MacroCurve::Logarithmic,
    });
    history
        .apply(
            &mut project,
            &SamplerMasteringCommand::SetMacroBank {
                bank: Box::new(bank),
            },
        )
        .expect("macro bank");

    let encoded_first = encode_json(&project).expect("encode with extension");
    let loaded = decode_json(&encoded_first, &registry).expect("decode with extension");
    let state_before = load_project_sampler_mastering(&project).expect("state before");
    let state_after = load_project_sampler_mastering(&loaded.project).expect("state after");
    assert_eq!(state_before, state_after);

    let encoded_second = encode_json(&loaded.project).expect("re-encode");
    assert_eq!(encoded_first, encoded_second);
}
