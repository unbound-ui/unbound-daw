use std::collections::BTreeMap;

use unbound_daw_core::preset_library::{
    PresetPayload, build_factory_fx_chain_presets, build_factory_instrument_presets,
};
use unbound_daw_core::sampler_mastering::{
    MacroCurve, evaluate_macro_bank, evaluate_macro_binding,
};
use unbound_daw_core::track_macros::{
    MAX_BINDINGS_PER_MACRO, MacroCommand, MacroDiffAction, MacroHistory, PhysicalValueRange,
    ProjectTrackMacrosState, TRACK_MACRO_SLOT_COUNT, TRACK_MACROS_EXTENSION_KEY,
    TrackMacroBindingSpec, TrackMacroError, apply_macro_command, build_empty_track_macro_bank,
    convert_legacy_macro_bank, evaluate_track_macro_bank, evaluate_track_macro_binding_norm,
    evaluate_track_macro_binding_physical, export_to_legacy_macro_bank, import_preset_macro_bank,
    load_project_track_macros, store_project_track_macros, validate_track_macro_bank,
    validate_track_macro_slot,
};
use unbound_daw_core::{
    BeatUnit, BpmMilli, BusTarget, GainDb, NodeKindId, NodeSpec, NonEmptyString, Pan, ParamKey,
    PatchGraph, PatchNode, PatchNodeId, PortDirection, PortKind, PortName, PortSpec, Project,
    StaticNodeRegistry, TimeSignature, Timebase, Track, TrackFreezeState, TrackId, TrackRecordArm,
    decode_json, encode_json,
};

fn build_registry() -> StaticNodeRegistry {
    let mut reg = StaticNodeRegistry::new();
    for kind in ["synth.wavetable", "fx.svf_filter", "fx.reverb", "output"] {
        reg.register(NodeSpec {
            kind: NodeKindId::new(kind).expect("kind"),
            ports: vec![PortSpec {
                name: PortName::new("out").expect("port"),
                kind: PortKind::Audio,
                direction: PortDirection::Output,
            }],
            params: BTreeMap::new(),
        });
    }
    reg
}

fn build_multi_node_patch(
    synth_id: PatchNodeId,
    filter_id: PatchNodeId,
    reverb_id: PatchNodeId,
    output_id: PatchNodeId,
) -> PatchGraph {
    let mut graph = PatchGraph::new(PatchNode {
        id: output_id,
        kind: NodeKindId::new("output").expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    graph.nodes.insert(
        synth_id,
        PatchNode {
            id: synth_id,
            kind: NodeKindId::new("synth.wavetable").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );
    graph.nodes.insert(
        filter_id,
        PatchNode {
            id: filter_id,
            kind: NodeKindId::new("fx.svf_filter").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );
    graph.nodes.insert(
        reverb_id,
        PatchNode {
            id: reverb_id,
            kind: NodeKindId::new("fx.reverb").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );
    graph
}

fn build_fixture_project() -> (
    Project,
    TrackId,
    TrackId,
    [PatchNodeId; 4],
    [PatchNodeId; 4],
) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
    );
    let mut project = Project::new(
        NonEmptyString::new("M9 Track Macros Fixture").expect("name"),
        timebase,
    );

    let track_a = project.id_allocator.allocate_track().expect("track a");
    let track_b = project.id_allocator.allocate_track().expect("track b");

    let nodes_a = [
        project.id_allocator.allocate_patch_node().expect("a0"),
        project.id_allocator.allocate_patch_node().expect("a1"),
        project.id_allocator.allocate_patch_node().expect("a2"),
        project.id_allocator.allocate_patch_node().expect("a3"),
    ];
    let nodes_b = [
        project.id_allocator.allocate_patch_node().expect("b0"),
        project.id_allocator.allocate_patch_node().expect("b1"),
        project.id_allocator.allocate_patch_node().expect("b2"),
        project.id_allocator.allocate_patch_node().expect("b3"),
    ];

    project.tracks.insert(
        track_a,
        Track {
            id: track_a,
            name: NonEmptyString::new("Lead Synth").expect("track a name"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: 1,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: build_multi_node_patch(nodes_a[0], nodes_a[1], nodes_a[2], nodes_a[3]),
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_b,
        Track {
            id: track_b,
            name: NonEmptyString::new("Pad Layer").expect("track b name"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(-3.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: 2,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: build_multi_node_patch(nodes_b[0], nodes_b[1], nodes_b[2], nodes_b[3]),
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    (project, track_a, track_b, nodes_a, nodes_b)
}

#[test]
fn all_112_factory_instruments_and_46_factory_fx_chains_convert_losslessly() {
    let instruments = build_factory_instrument_presets().expect("factory instruments");
    let fx_chains = build_factory_fx_chain_presets().expect("factory fx chains");
    assert_eq!(instruments.len(), 112);
    assert_eq!(fx_chains.len(), 46);

    let track_id = TrackId::new(1);
    let fallback_node = PatchNodeId::new(999);
    let sample_points = [0.0_f64, 0.25, 0.5, 0.75, 1.0];

    for preset in instruments.iter().chain(fx_chains.iter()) {
        let legacy_bank = match &preset.payload {
            PresetPayload::SynthPatch(p) => p.macro_bank.as_ref().expect("synth macro bank"),
            PresetPayload::DrumSamplerKit(p) => p.macro_bank.as_ref().expect("drum macro bank"),
            PresetPayload::MasteringChain(p) => {
                p.macro_bank.as_ref().expect("mastering macro bank")
            }
        };

        let converted = import_preset_macro_bank(track_id, fallback_node, preset)
            .expect("preset macro bank conversion must succeed");
        validate_track_macro_bank(&converted, None).expect("converted bank must be valid");
        assert_eq!(converted.track_id, track_id);
        assert_eq!(converted.slots.len(), TRACK_MACRO_SLOT_COUNT);

        let exported_legacy =
            export_to_legacy_macro_bank(&converted).expect("lossless export back to legacy");
        assert_eq!(
            &exported_legacy, legacy_bank,
            "lossless roundtrip mismatch on preset {}",
            preset.metadata.id
        );

        let legacy_default_eval = evaluate_macro_bank(legacy_bank).expect("legacy eval");
        let track_default_eval = evaluate_track_macro_bank(&converted).expect("track eval");
        assert_eq!(legacy_default_eval.len(), track_default_eval.len());
        for (old_t, new_t) in legacy_default_eval.iter().zip(track_default_eval.iter()) {
            assert_eq!(old_t.slot_index, new_t.slot_index);
            assert_eq!(old_t.target_param, new_t.param_key);
            let phys = new_t.physical_value.expect("physical value preserved");
            assert!(
                (old_t.value - phys).abs() <= 1e-12,
                "preset {} slot {} param {}: legacy {} vs track {}",
                preset.metadata.id,
                old_t.slot_index,
                old_t.target_param.as_str(),
                old_t.value,
                phys
            );
        }

        for (slot_idx, (old_slot, new_slot)) in legacy_bank
            .slots
            .iter()
            .zip(converted.slots.iter())
            .enumerate()
        {
            let idx_u8 = u8::try_from(slot_idx).expect("slot u8");
            for (old_b, new_b) in old_slot.bindings.iter().zip(new_slot.bindings.iter()) {
                for &m in &sample_points {
                    let old_v = evaluate_macro_binding(idx_u8, m, old_b).expect("old binding eval");
                    let new_v = evaluate_track_macro_binding_physical(idx_u8, m, new_b)
                        .expect("new binding eval")
                        .expect("physical range present");
                    assert!(
                        (old_v - new_v).abs() <= 1e-12,
                        "preset {} slot {} param {} at m={}: old={} new={}",
                        preset.metadata.id,
                        idx_u8,
                        old_b.target_param.as_str(),
                        m,
                        old_v,
                        new_v
                    );
                }
            }
        }
    }
}

#[test]
fn inverted_sweep_and_clamping_work_across_all_curves() {
    let node_id = PatchNodeId::new(10);
    let curves = [
        MacroCurve::Linear,
        MacroCurve::Logarithmic,
        MacroCurve::Bipolar,
    ];

    for curve in curves {
        let inverted_binding = TrackMacroBindingSpec {
            node_id,
            param_key: ParamKey::new("cutoff_hz").expect("param"),
            range_start_norm: 0.85,
            range_end_norm: 0.15,
            curve,
            enabled: true,
            physical_range: Some(PhysicalValueRange {
                min: 80.0,
                max: 16_000.0,
            }),
        };
        assert!(inverted_binding.is_inverted());

        let norm_at_0 =
            evaluate_track_macro_binding_norm(0, 0.0, &inverted_binding).expect("norm at 0");
        let norm_at_mid =
            evaluate_track_macro_binding_norm(0, 0.5, &inverted_binding).expect("norm at 0.5");
        let norm_at_1 =
            evaluate_track_macro_binding_norm(0, 1.0, &inverted_binding).expect("norm at 1");

        assert!((norm_at_0 - 0.85).abs() <= 1e-12);
        assert!((norm_at_1 - 0.15).abs() <= 1e-12);
        assert!((0.15..=0.85).contains(&norm_at_mid));
        assert!(norm_at_0 > norm_at_mid && norm_at_mid > norm_at_1);

        let phys_at_0 = evaluate_track_macro_binding_physical(0, 0.0, &inverted_binding)
            .expect("phys 0")
            .expect("some");
        let phys_at_mid = evaluate_track_macro_binding_physical(0, 0.5, &inverted_binding)
            .expect("phys 0.5")
            .expect("some");
        let phys_at_1 = evaluate_track_macro_binding_physical(0, 1.0, &inverted_binding)
            .expect("phys 1")
            .expect("some");

        assert!(phys_at_0 > phys_at_mid && phys_at_mid > phys_at_1);
        assert!((80.0..=16_000.0).contains(&phys_at_0));
        assert!((80.0..=16_000.0).contains(&phys_at_mid));
        assert!((80.0..=16_000.0).contains(&phys_at_1));
    }

    let constant_binding = TrackMacroBindingSpec {
        node_id,
        param_key: ParamKey::new("mix").expect("param"),
        range_start_norm: 0.42,
        range_end_norm: 0.42,
        curve: MacroCurve::Linear,
        enabled: true,
        physical_range: None,
    };
    assert!(!constant_binding.is_inverted());
    let val = evaluate_track_macro_binding_norm(0, 0.73, &constant_binding).expect("const eval");
    assert!((val - 0.42).abs() <= 1e-12);
    assert_eq!(
        evaluate_track_macro_binding_physical(0, 0.73, &constant_binding).expect("none phys"),
        None
    );
}

#[test]
fn validation_enforces_16_bindings_cross_node_addressing_midi_cc_and_finite_bounds() {
    let (project, track_a, _, nodes_a, nodes_b) = build_fixture_project();
    let mut bank = build_empty_track_macro_bank(track_a).expect("empty bank");

    for idx in 0..MAX_BINDINGS_PER_MACRO {
        let node_id = nodes_a[idx % 3];
        let param_key = ParamKey::new(format!("p_{idx}")).expect("param");
        bank.slots[0].bindings.push(TrackMacroBindingSpec {
            node_id,
            param_key,
            range_start_norm: 0.9,
            range_end_norm: 0.1,
            curve: MacroCurve::Linear,
            enabled: true,
            physical_range: None,
        });
    }
    bank.slots[0].midi_cc = Some(74);
    validate_track_macro_bank(&bank, Some(&project)).expect("16 cross-node bindings valid");

    let mut overflow_slot = bank.slots[0].clone();
    overflow_slot.bindings.push(TrackMacroBindingSpec {
        node_id: nodes_a[0],
        param_key: ParamKey::new("p_overflow").expect("param"),
        range_start_norm: 0.0,
        range_end_norm: 1.0,
        curve: MacroCurve::Linear,
        enabled: true,
        physical_range: None,
    });
    let err = validate_track_macro_slot(0, &overflow_slot, project.tracks.get(&track_a))
        .expect_err("17th binding must fail");
    assert!(matches!(
        err,
        TrackMacroError::TooManyBindings {
            slot_index: 0,
            count: 17,
            max: 16
        }
    ));

    let mut dup_slot = build_empty_track_macro_bank(track_a).expect("empty").slots[1].clone();
    let binding_same_param_node_0 = TrackMacroBindingSpec {
        node_id: nodes_a[0],
        param_key: ParamKey::new("gain_db").expect("param"),
        range_start_norm: 0.0,
        range_end_norm: 1.0,
        curve: MacroCurve::Linear,
        enabled: true,
        physical_range: None,
    };
    let binding_same_param_node_1 = TrackMacroBindingSpec {
        node_id: nodes_a[1],
        param_key: ParamKey::new("gain_db").expect("param"),
        range_start_norm: 1.0,
        range_end_norm: 0.0,
        curve: MacroCurve::Linear,
        enabled: true,
        physical_range: None,
    };
    dup_slot.bindings.push(binding_same_param_node_0.clone());
    dup_slot.bindings.push(binding_same_param_node_1);
    validate_track_macro_slot(1, &dup_slot, project.tracks.get(&track_a))
        .expect("same param on different nodes is allowed");

    dup_slot.bindings.push(binding_same_param_node_0);
    let dup_err = validate_track_macro_slot(1, &dup_slot, project.tracks.get(&track_a))
        .expect_err("duplicate (node_id, param_key) must fail");
    assert!(matches!(
        dup_err,
        TrackMacroError::DuplicateBindingTarget { slot_index: 1, .. }
    ));

    let mut foreign_node_slot =
        build_empty_track_macro_bank(track_a).expect("empty").slots[2].clone();
    foreign_node_slot.bindings.push(TrackMacroBindingSpec {
        node_id: nodes_b[0],
        param_key: ParamKey::new("cutoff_hz").expect("param"),
        range_start_norm: 0.0,
        range_end_norm: 1.0,
        curve: MacroCurve::Linear,
        enabled: true,
        physical_range: None,
    });
    let node_err = validate_track_macro_slot(2, &foreign_node_slot, project.tracks.get(&track_a))
        .expect_err("foreign track patch node must fail");
    assert!(matches!(
        node_err,
        TrackMacroError::PatchNodeNotFound { .. }
    ));

    let mut bad_cc_slot = build_empty_track_macro_bank(track_a).expect("empty").slots[3].clone();
    bad_cc_slot.midi_cc = Some(128);
    assert!(matches!(
        validate_track_macro_slot(3, &bad_cc_slot, None).expect_err("cc 128 must fail"),
        TrackMacroError::InvalidMidiCc { cc: 128 }
    ));

    let mut nan_slot = build_empty_track_macro_bank(track_a).expect("empty").slots[4].clone();
    nan_slot.value_norm = f64::NAN;
    assert!(matches!(
        validate_track_macro_slot(4, &nan_slot, None).expect_err("NaN must fail"),
        TrackMacroError::NonFiniteFloat {
            field: "slot.value_norm",
            ..
        }
    ));

    let mut oob_slot = build_empty_track_macro_bank(track_a).expect("empty").slots[5].clone();
    oob_slot.value_norm = 1.01;
    assert!(matches!(
        validate_track_macro_slot(5, &oob_slot, None).expect_err("oob must fail"),
        TrackMacroError::FloatOutOfRange {
            field: "slot.value_norm",
            ..
        }
    ));
}

#[test]
fn extra_fields_persistence_roundtrip_and_legacy_project_compatibility() {
    let (mut project, track_a, track_b, nodes_a, nodes_b) = build_fixture_project();
    let registry = build_registry();

    assert!(
        !project
            .extra_fields
            .contains_key(TRACK_MACROS_EXTENSION_KEY)
    );
    let empty_loaded = load_project_track_macros(&project).expect("legacy project without key");
    assert!(empty_loaded.is_empty());

    let mut bank_a = build_empty_track_macro_bank(track_a).expect("bank a");
    bank_a.slots[0].label = NonEmptyString::new("明亮与空间").expect("label");
    bank_a.slots[0].value_norm = 0.6;
    bank_a.slots[0].default_norm = 0.25;
    bank_a.slots[0].midi_cc = Some(1);
    bank_a.slots[0].bindings.push(TrackMacroBindingSpec {
        node_id: nodes_a[1],
        param_key: ParamKey::new("cutoff_hz").expect("param"),
        range_start_norm: 0.9,
        range_end_norm: 0.2,
        curve: MacroCurve::Logarithmic,
        enabled: true,
        physical_range: Some(PhysicalValueRange {
            min: 100.0,
            max: 12_000.0,
        }),
    });
    bank_a.slots[0].bindings.push(TrackMacroBindingSpec {
        node_id: nodes_a[2],
        param_key: ParamKey::new("mix").expect("param"),
        range_start_norm: 0.1,
        range_end_norm: 0.85,
        curve: MacroCurve::Linear,
        enabled: true,
        physical_range: None,
    });

    let mut bank_b = build_empty_track_macro_bank(track_b).expect("bank b");
    bank_b.slots[7].bipolar_display = true;
    bank_b.slots[7].value_norm = 0.5;
    bank_b.slots[7].bindings.push(TrackMacroBindingSpec {
        node_id: nodes_b[0],
        param_key: ParamKey::new("morph").expect("param"),
        range_start_norm: 0.0,
        range_end_norm: 1.0,
        curve: MacroCurve::Bipolar,
        enabled: true,
        physical_range: None,
    });

    let mut state = ProjectTrackMacrosState::default();
    state.banks.insert(track_a, bank_a);
    state.banks.insert(track_b, bank_b);
    store_project_track_macros(&mut project, &state).expect("store");
    assert!(
        project
            .extra_fields
            .contains_key(TRACK_MACROS_EXTENSION_KEY)
    );

    let json = encode_json(&project).expect("encode json");
    let decoded = decode_json(&json, &registry).expect("decode json").project;
    let reloaded = load_project_track_macros(&decoded).expect("reload track macros");
    assert_eq!(reloaded, state);

    let mut corrupted = decoded;
    corrupted.extra_fields.insert(
        TRACK_MACROS_EXTENSION_KEY.to_string(),
        serde_json::json!({ "banks": "invalid" }),
    );
    assert!(matches!(
        load_project_track_macros(&corrupted).expect_err("corrupted payload must fail"),
        TrackMacroError::InvalidExtensionPayload { .. }
    ));
}

#[test]
fn macro_commands_and_undo_redo_history_are_transactional() {
    let (mut project, track_a, track_b, nodes_a, _) = build_fixture_project();
    let mut history = MacroHistory::new();
    let initial_rev = project.revision;

    let bank_a = build_empty_track_macro_bank(track_a).expect("bank a");
    let rec_add = history
        .apply(
            &mut project,
            &MacroCommand::UpsertTrackBank {
                bank: Box::new(bank_a),
            },
        )
        .expect("upsert bank");
    assert_eq!(rec_add.previous_revision, initial_rev);
    assert_eq!(rec_add.diff.tracks_added, vec![track_a]);
    assert_eq!(rec_add.diff.changes[0].action, MacroDiffAction::Added);

    let instruments = build_factory_instrument_presets().expect("instruments");
    let first_legacy = match &instruments[0].payload {
        PresetPayload::SynthPatch(p) => p.macro_bank.as_ref().expect("macro bank").clone(),
        _ => panic!("expected synth patch"),
    };
    history
        .apply(
            &mut project,
            &MacroCommand::ImportLegacyBank {
                track_id: track_a,
                default_node_id: nodes_a[0],
                legacy_bank: Box::new(first_legacy.clone()),
            },
        )
        .expect("import legacy bank");

    let cross_binding = TrackMacroBindingSpec {
        node_id: nodes_a[2],
        param_key: ParamKey::new("reverb_mix").expect("param"),
        range_start_norm: 0.8,
        range_end_norm: 0.1,
        curve: MacroCurve::Linear,
        enabled: true,
        physical_range: None,
    };
    history
        .apply(
            &mut project,
            &MacroCommand::UpsertBinding {
                track_id: track_a,
                slot_index: 0,
                binding: cross_binding.clone(),
            },
        )
        .expect("upsert cross binding");

    history
        .apply(
            &mut project,
            &MacroCommand::SetSlotValue {
                track_id: track_a,
                slot_index: 0,
                value_norm: 0.9,
            },
        )
        .expect("set slot value");

    history
        .apply(
            &mut project,
            &MacroCommand::RenameSlot {
                track_id: track_a,
                slot_index: 0,
                label: NonEmptyString::new("主滤波与混响").expect("label"),
            },
        )
        .expect("rename slot");

    history
        .apply(
            &mut project,
            &MacroCommand::SetSlotMidiCc {
                track_id: track_a,
                slot_index: 0,
                midi_cc: Some(71),
            },
        )
        .expect("set midi cc");

    history
        .apply(
            &mut project,
            &MacroCommand::SetBindingEnabled {
                track_id: track_a,
                slot_index: 0,
                node_id: nodes_a[2],
                param_key: ParamKey::new("reverb_mix").expect("param"),
                enabled: false,
            },
        )
        .expect("disable binding");

    let state_now = load_project_track_macros(&project).expect("load");
    let eval_disabled =
        evaluate_track_macro_bank(state_now.banks.get(&track_a).expect("bank")).expect("eval");
    assert!(
        !eval_disabled
            .iter()
            .any(|t| t.node_id == nodes_a[2] && t.param_key.as_str() == "reverb_mix")
    );

    history
        .apply(
            &mut project,
            &MacroCommand::ResetSlotValue {
                track_id: track_a,
                slot_index: 0,
            },
        )
        .expect("reset slot");
    let after_reset = load_project_track_macros(&project).expect("load");
    let slot0 = &after_reset.banks.get(&track_a).expect("bank").slots[0];
    assert!((slot0.value_norm - slot0.default_norm).abs() <= 1e-12);

    let rev_before_fail = project.revision;
    let fail_err = apply_macro_command(
        &mut project,
        &MacroCommand::RemoveTrackBank { track_id: track_b },
    )
    .expect_err("removing non-existent bank must fail");
    assert!(matches!(fail_err, TrackMacroError::TrackBankNotFound(id) if id == track_b));
    assert_eq!(project.revision, rev_before_fail);

    let total_steps = history.undo_len();
    assert!(total_steps >= 8);
    while history.can_undo() {
        history.undo(&mut project).expect("undo");
    }
    assert_eq!(project.revision, initial_rev);
    assert!(
        load_project_track_macros(&project)
            .expect("load")
            .is_empty()
    );
    assert!(
        !project
            .extra_fields
            .contains_key(TRACK_MACROS_EXTENSION_KEY)
    );

    while history.can_redo() {
        history.redo(&mut project).expect("redo");
    }
    assert_eq!(history.undo_len(), total_steps);
    let final_state = load_project_track_macros(&project).expect("load");
    let final_slot0 = &final_state.banks.get(&track_a).expect("bank").slots[0];
    assert_eq!(final_slot0.label.as_str(), "主滤波与混响");
    assert_eq!(final_slot0.midi_cc, Some(71));

    let legacy_direct =
        convert_legacy_macro_bank(track_a, nodes_a[0], &first_legacy, None).expect("direct");
    assert_eq!(legacy_direct.slots.len(), TRACK_MACRO_SLOT_COUNT);
}
