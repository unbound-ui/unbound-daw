use std::collections::{BTreeMap, BTreeSet};

use crate::freeze::TrackFreezeState;
use crate::id::{PatchNodeId, TrackId};
use crate::midi_record::TrackRecordArm;
use crate::model::{BusTarget, GainDb, Pan, Project, Track};
use crate::patch::{
    NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, StaticNodeRegistry,
};
use crate::persistence::{decode_json, encode_json};
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::commands::{
    AmpPedalboardCommand, AmpPedalboardHistory, apply_amp_pedalboard_command,
    redo_amp_pedalboard_record, undo_amp_pedalboard_record,
};
use super::model::{
    AMP_PEDALBOARD_EXTENSION_KEY, AmpHeadSpec, AmpPedalboardError, AmpPedalboardProjectState,
    AmpTopology, CabIrSource, CabModel, CabRigSpec, CustomIrSourceRef, DualMicSpec,
    MAX_CUSTOM_IR_FILE_BYTES, MAX_PEDAL_SLOTS, MicModel, MicPlacementSpec, OversamplingFactor,
    PedalKind, PedalSlotId, PedalZone, validate_amp_head, validate_cab_rig, validate_custom_ir_ref,
    validate_dual_mic, validate_pedalboard,
};
use super::presets::{
    FACTORY_AMP_PRESET_COUNT, PresetCategoryZh, build_factory_amp_presets,
    decode_amp_pedalboard_json, encode_amp_pedalboard_json, find_factory_amp_preset,
    load_project_amp_pedalboard, store_project_amp_pedalboard, validate_factory_amp_preset,
};

fn make_track(id: TrackId, node_id: PatchNodeId, name: &str) -> Track {
    let output_node = PatchNode {
        id: node_id,
        kind: NodeKindId::new("audio.pass").expect("valid node kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    Track {
        id,
        name: NonEmptyString::new(name).expect("non-empty track name"),
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).expect("valid gain"),
        pan: Pan::new(0.0).expect("valid pan"),
        color_index: 0,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: TrackRecordArm::default(),
        patch: PatchGraph::new(output_node),
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        freeze_state: TrackFreezeState::Unfrozen,
        extra_fields: BTreeMap::new(),
    }
}

fn build_test_project() -> (Project, TrackId, TrackId) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("valid bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature"),
    );
    let mut project = Project::new(
        NonEmptyString::new("测试工程").expect("non-empty name"),
        timebase,
    );
    let t1 = project
        .id_allocator
        .allocate_track()
        .expect("allocate track 1");
    let n1 = project
        .id_allocator
        .allocate_patch_node()
        .expect("allocate node 1");
    let t2 = project
        .id_allocator
        .allocate_track()
        .expect("allocate track 2");
    let n2 = project
        .id_allocator
        .allocate_patch_node()
        .expect("allocate node 2");
    project.tracks.insert(t1, make_track(t1, n1, "吉他轨"));
    project.tracks.insert(t2, make_track(t2, n2, "贝斯轨"));
    (project, t1, t2)
}

#[test]
fn factory_presets_count_validation_and_chinese_naming() {
    let presets = build_factory_amp_presets();
    assert_eq!(presets.len(), FACTORY_AMP_PRESET_COUNT);

    let mut ids = BTreeSet::new();
    let mut categories = BTreeSet::new();
    let forbidden_terms = [
        "Fender",
        "Marshall",
        "Mesa",
        "Ampeg",
        "Tube Screamer",
        "Big Muff",
        "Boss",
        "IR",
        "FFT",
        "DSP",
        "HIIR",
        "Biquad",
        "Sag",
        "Cab",
    ];

    for preset in &presets {
        assert!(ids.insert(preset.id.clone()));
        categories.insert(preset.category);
        assert!(validate_factory_amp_preset(preset).is_ok());
        assert_eq!(find_factory_amp_preset(&preset.id).as_ref(), Some(preset));
        assert!(!preset.name.is_ascii());
        assert!(!preset.description.is_ascii());
        assert!(!preset.category.label().is_ascii());
        for term in &forbidden_terms {
            assert!(!preset.name.contains(term));
            assert!(!preset.description.contains(term));
            for tag in &preset.tags {
                assert!(!tag.contains(term));
            }
        }
    }

    assert!(categories.contains(&PresetCategoryZh::Clean));
    assert!(categories.contains(&PresetCategoryZh::BritishDrive));
    assert!(categories.contains(&PresetCategoryZh::ModernHighGain));
    assert!(categories.contains(&PresetCategoryZh::ClassicBass));
    assert!(categories.contains(&PresetCategoryZh::AmbientSpace));
}

#[test]
fn validation_rejects_nan_inf_and_out_of_range_parameters() {
    let mut head = AmpHeadSpec::for_topology(AmpTopology::ModernLead);
    assert!(validate_amp_head(&head).is_ok());

    head.input_gain = f64::NAN;
    assert!(matches!(
        validate_amp_head(&head),
        Err(AmpPedalboardError::NonFiniteParameter { .. })
    ));

    head.input_gain = f64::INFINITY;
    assert!(matches!(
        validate_amp_head(&head),
        Err(AmpPedalboardError::NonFiniteParameter { .. })
    ));

    head.input_gain = 1.25;
    assert!(matches!(
        validate_amp_head(&head),
        Err(AmpPedalboardError::ParameterOutOfRange { .. })
    ));

    let mut dual_mic = DualMicSpec::default();
    dual_mic.mic_a.distance_cm = 1.0;
    assert!(matches!(
        validate_dual_mic(&dual_mic),
        Err(AmpPedalboardError::ParameterOutOfRange { .. })
    ));

    dual_mic.mic_a.distance_cm = 10.0;
    dual_mic.mic_b_delay_ms = 6.5;
    assert!(matches!(
        validate_dual_mic(&dual_mic),
        Err(AmpPedalboardError::ParameterOutOfRange { .. })
    ));

    dual_mic.mic_b_delay_ms = 1.0;
    dual_mic.mic_b.angle_deg = f64::NEG_INFINITY;
    assert!(matches!(
        validate_dual_mic(&dual_mic),
        Err(AmpPedalboardError::NonFiniteParameter { .. })
    ));
}

#[test]
fn validation_rejects_invalid_custom_ir_metadata() {
    let valid = CustomIrSourceRef {
        asset_path: "assets/cab_ir/studio_4x12.wav".to_string(),
        display_name: "自录四十二箱体脉冲".to_string(),
        sha256_hex: Some("a".repeat(64)),
        file_size_bytes: 65_536,
        sample_rate_hz: 48_000,
        channels: 1,
        duration_ms: 42.7,
        trim_leading_silence: true,
        normalize_rms: true,
    };
    assert!(validate_custom_ir_ref(&valid).is_ok());

    let mut oversize = valid.clone();
    oversize.file_size_bytes = MAX_CUSTOM_IR_FILE_BYTES + 1;
    assert!(matches!(
        validate_custom_ir_ref(&oversize),
        Err(AmpPedalboardError::InvalidCustomIrMetadata { .. })
    ));

    let mut bad_hash = valid.clone();
    bad_hash.sha256_hex = Some("not-a-valid-hash".to_string());
    assert!(matches!(
        validate_custom_ir_ref(&bad_hash),
        Err(AmpPedalboardError::InvalidCustomIrMetadata { .. })
    ));

    let mut too_long = valid.clone();
    too_long.duration_ms = 550.0;
    assert!(matches!(
        validate_custom_ir_ref(&too_long),
        Err(AmpPedalboardError::ParameterOutOfRange { .. })
    ));

    let mut empty_name = valid;
    empty_name.display_name = "   ".to_string();
    assert!(matches!(
        validate_custom_ir_ref(&empty_name),
        Err(AmpPedalboardError::EmptyStringField { .. })
    ));
}

#[test]
fn commands_pedalboard_crud_reorder_zone_and_slot_limit() {
    let (mut project, t1, _t2) = build_test_project();
    let mut history = AmpPedalboardHistory::new(32);

    let kinds = [
        PedalKind::Overdrive,
        PedalKind::Fuzz,
        PedalKind::AutoWah,
        PedalKind::Chorus,
        PedalKind::Phaser,
        PedalKind::Flanger,
        PedalKind::Tremolo,
        PedalKind::SpringReverb,
    ];
    for kind in kinds {
        let cmd = AmpPedalboardCommand::AddPedal {
            track_id: t1,
            kind,
            zone: kind.default_zone(),
            insert_index: None,
        };
        assert!(history.apply(&mut project, &cmd).is_ok());
    }

    let before_overflow = load_project_amp_pedalboard(&project).expect("load before overflow");
    assert_eq!(
        before_overflow.rig_or_default(t1).pedalboard.len(),
        MAX_PEDAL_SLOTS
    );

    let overflow_err = history.apply(
        &mut project,
        &AmpPedalboardCommand::AddPedal {
            track_id: t1,
            kind: PedalKind::Overdrive,
            zone: PedalZone::PreAmp,
            insert_index: None,
        },
    );
    assert!(matches!(
        overflow_err,
        Err(AmpPedalboardError::PedalSlotLimitExceeded {
            max_slots: MAX_PEDAL_SLOTS
        })
    ));
    assert_eq!(
        load_project_amp_pedalboard(&project).expect("unchanged after overflow"),
        before_overflow
    );

    let bad_reorder = history.apply(
        &mut project,
        &AmpPedalboardCommand::ReorderPedal {
            track_id: t1,
            from_index: 0,
            to_index: 8,
        },
    );
    assert!(matches!(
        bad_reorder,
        Err(AmpPedalboardError::PedalSlotOutOfBounds { index: 8, len: 8 })
    ));

    assert!(
        history
            .apply(
                &mut project,
                &AmpPedalboardCommand::ReorderPedal {
                    track_id: t1,
                    from_index: 0,
                    to_index: 3,
                }
            )
            .is_ok()
    );
    let after_reorder = load_project_amp_pedalboard(&project).expect("load after reorder");
    assert_eq!(
        after_reorder.rig_or_default(t1).pedalboard.slots[3].kind,
        PedalKind::Overdrive
    );

    let moved_slot_id = after_reorder.rig_or_default(t1).pedalboard.slots[3].slot_id;
    assert!(
        history
            .apply(
                &mut project,
                &AmpPedalboardCommand::MovePedalZone {
                    track_id: t1,
                    slot_id: moved_slot_id,
                    zone: PedalZone::PostAmpLoop,
                }
            )
            .is_ok()
    );
    assert!(
        history
            .apply(
                &mut project,
                &AmpPedalboardCommand::SetPedalBypass {
                    track_id: t1,
                    slot_id: moved_slot_id,
                    bypassed: true,
                }
            )
            .is_ok()
    );
    assert!(
        history
            .apply(
                &mut project,
                &AmpPedalboardCommand::SetPedalParam {
                    track_id: t1,
                    slot_id: moved_slot_id,
                    key: "drive".to_string(),
                    value: 0.88,
                }
            )
            .is_ok()
    );

    let invalid_key_err = history.apply(
        &mut project,
        &AmpPedalboardCommand::SetPedalParam {
            track_id: t1,
            slot_id: moved_slot_id,
            key: "nonexistent_knob".to_string(),
            value: 0.5,
        },
    );
    assert!(matches!(
        invalid_key_err,
        Err(AmpPedalboardError::InvalidPedalParamKey { .. })
    ));

    let invalid_val_err = history.apply(
        &mut project,
        &AmpPedalboardCommand::SetPedalParam {
            track_id: t1,
            slot_id: moved_slot_id,
            key: "drive".to_string(),
            value: f64::NAN,
        },
    );
    assert!(matches!(
        invalid_val_err,
        Err(AmpPedalboardError::NonFiniteParameter { .. })
    ));

    assert!(
        history
            .apply(
                &mut project,
                &AmpPedalboardCommand::RemovePedal {
                    track_id: t1,
                    slot_id: moved_slot_id,
                }
            )
            .is_ok()
    );
    let after_remove = load_project_amp_pedalboard(&project).expect("load after remove");
    assert_eq!(after_remove.rig_or_default(t1).pedalboard.len(), 7);
    assert!(
        after_remove
            .rig_or_default(t1)
            .pedalboard
            .find_slot(moved_slot_id)
            .is_none()
    );
}

#[test]
fn apply_undo_redo_is_byte_exact_and_covers_all_rig_operations() {
    let (mut project, t1, t2) = build_test_project();
    let mut history = AmpPedalboardHistory::new(64);
    let mut snapshots: Vec<String> = Vec::new();
    snapshots.push(encode_json(&project).expect("initial snapshot"));

    let custom_cab = CabRigSpec {
        bypassed: false,
        cab_model: CabModel::Vintage4x12,
        dual_mic: DualMicSpec {
            mic_a: MicPlacementSpec {
                model: MicModel::Dynamic57,
                axis_offset: 0.15,
                distance_cm: 4.5,
                angle_deg: 5.0,
            },
            mic_b: MicPlacementSpec {
                model: MicModel::Ribbon121,
                axis_offset: 0.50,
                distance_cm: 12.0,
                angle_deg: 18.0,
            },
            mic_b_invert_phase: true,
            mic_b_delay_ms: 0.75,
            blend: 0.45,
        },
        ir_source: CabIrSource::CustomWav(CustomIrSourceRef {
            asset_path: "assets/ir/custom.wav".to_string(),
            display_name: "定制脉冲".to_string(),
            sha256_hex: None,
            file_size_bytes: 32_768,
            sample_rate_hz: 48_000,
            channels: 2,
            duration_ms: 48.0,
            trim_leading_silence: true,
            normalize_rms: true,
        }),
    };
    assert!(validate_cab_rig(&custom_cab).is_ok());

    let commands = vec![
        AmpPedalboardCommand::LoadFactoryPreset {
            track_id: t1,
            preset_id: "modern_tight_lead".to_string(),
        },
        AmpPedalboardCommand::SetAmpTopology {
            track_id: t1,
            topology: AmpTopology::BritishCrunch,
            reset_to_topology_defaults: true,
        },
        AmpPedalboardCommand::UpdateCabRig {
            track_id: t1,
            cab_rig: custom_cab,
        },
        AmpPedalboardCommand::UpdateDualMic {
            track_id: t1,
            dual_mic: DualMicSpec {
                mic_b_invert_phase: false,
                mic_b_delay_ms: 1.25,
                blend: 0.60,
                ..DualMicSpec::default()
            },
        },
        AmpPedalboardCommand::SetOutputMixAndGain {
            track_id: t1,
            dry_wet_mix: 0.85,
            output_gain_db: -2.5,
        },
        AmpPedalboardCommand::LoadFactoryPreset {
            track_id: t2,
            preset_id: "vintage_bass_groove".to_string(),
        },
        AmpPedalboardCommand::SetAmpHeadBypass {
            track_id: t2,
            bypassed: true,
        },
        AmpPedalboardCommand::SetCabBypass {
            track_id: t2,
            bypassed: true,
        },
        AmpPedalboardCommand::SetRigEnabled {
            track_id: t2,
            enabled: false,
        },
    ];

    for cmd in &commands {
        assert!(history.apply(&mut project, cmd).is_ok());
        snapshots.push(encode_json(&project).expect("snapshot after apply"));
    }

    assert_eq!(history.undo_len(), commands.len());
    assert!(!history.can_redo());

    for step in (0..commands.len()).rev() {
        assert!(history.undo(&mut project).expect("undo").is_some());
        let actual = encode_json(&project).expect("snapshot after undo");
        assert_eq!(actual, snapshots[step]);
    }
    assert!(!history.can_undo());
    assert_eq!(history.redo_len(), commands.len());

    for expected in snapshots.iter().skip(1) {
        assert!(history.redo(&mut project).expect("redo").is_some());
        let actual = encode_json(&project).expect("snapshot after redo");
        assert_eq!(&actual, expected);
    }
}

#[test]
fn project_extra_fields_json_roundtrip_is_lossless() {
    let (mut project, t1, t2) = build_test_project();

    let rec1 = apply_amp_pedalboard_command(
        &mut project,
        &AmpPedalboardCommand::LoadFactoryPreset {
            track_id: t1,
            preset_id: "ambient_shimmer_space".to_string(),
        },
    )
    .expect("load preset on t1");
    let _rec2 = apply_amp_pedalboard_command(
        &mut project,
        &AmpPedalboardCommand::LoadFactoryPreset {
            track_id: t2,
            preset_id: "classic_brit_crunch".to_string(),
        },
    )
    .expect("load preset on t2");

    assert!(
        project
            .extra_fields
            .contains_key(AMP_PEDALBOARD_EXTENSION_KEY)
    );

    let state_before = load_project_amp_pedalboard(&project).expect("load before json");
    let standalone_json = encode_amp_pedalboard_json(&state_before).expect("encode standalone");
    let decoded_standalone =
        decode_amp_pedalboard_json(&standalone_json).expect("decode standalone");
    assert_eq!(decoded_standalone, state_before);

    let encoded_project = encode_json(&project).expect("encode project");
    let mut registry = StaticNodeRegistry::new();
    registry.register(NodeSpec {
        kind: NodeKindId::new("audio.pass").expect("valid kind"),
        ports: Vec::new(),
        params: BTreeMap::new(),
    });
    let decoded_outcome = decode_json(&encoded_project, &registry).expect("decode project");
    let state_after =
        load_project_amp_pedalboard(&decoded_outcome.project).expect("load after json");
    assert_eq!(state_after, state_before);

    assert!(undo_amp_pedalboard_record(&mut project, &rec1).is_ok());
    assert!(
        !project
            .extra_fields
            .contains_key(AMP_PEDALBOARD_EXTENSION_KEY)
    );
    assert!(redo_amp_pedalboard_record(&mut project, &rec1).is_ok());
    assert!(
        project
            .extra_fields
            .contains_key(AMP_PEDALBOARD_EXTENSION_KEY)
    );

    let clear = apply_amp_pedalboard_command(
        &mut project,
        &AmpPedalboardCommand::ClearTrackRig { track_id: t1 },
    )
    .expect("clear t1");
    assert!(
        !project
            .extra_fields
            .contains_key(AMP_PEDALBOARD_EXTENSION_KEY)
    );
    assert!(undo_amp_pedalboard_record(&mut project, &clear).is_ok());
    assert!(
        project
            .extra_fields
            .contains_key(AMP_PEDALBOARD_EXTENSION_KEY)
    );
}

#[test]
fn rejects_unknown_track_and_unknown_preset_and_duplicate_slot_ids() {
    let (mut project, t1, _t2) = build_test_project();
    let missing_track = TrackId::new(99_999);

    let missing_track_err = apply_amp_pedalboard_command(
        &mut project,
        &AmpPedalboardCommand::SetRigEnabled {
            track_id: missing_track,
            enabled: true,
        },
    );
    assert!(matches!(
        missing_track_err,
        Err(AmpPedalboardError::TrackNotFound(id)) if id == missing_track
    ));

    let missing_preset_err = apply_amp_pedalboard_command(
        &mut project,
        &AmpPedalboardCommand::LoadFactoryPreset {
            track_id: t1,
            preset_id: "nonexistent_preset".to_string(),
        },
    );
    assert!(matches!(
        missing_preset_err,
        Err(AmpPedalboardError::PresetNotFound { .. })
    ));

    let mut state = AmpPedalboardProjectState::default();
    let mut rig = state.rig_or_default(t1);
    rig.amp_head.oversampling = OversamplingFactor::X8;
    rig.pedalboard
        .slots
        .push(super::model::PedalSlotSpec::with_defaults(
            PedalSlotId::new(1),
            PedalKind::Overdrive,
            PedalZone::PreAmp,
        ));
    rig.pedalboard
        .slots
        .push(super::model::PedalSlotSpec::with_defaults(
            PedalSlotId::new(1),
            PedalKind::Chorus,
            PedalZone::PostAmpLoop,
        ));
    rig.pedalboard.next_slot_id = 3;
    assert!(matches!(
        validate_pedalboard(&rig.pedalboard),
        Err(AmpPedalboardError::DuplicatePedalSlotId { .. })
    ));

    state.rigs.insert(t1, rig);
    assert!(matches!(
        store_project_amp_pedalboard(&mut project, &state),
        Err(AmpPedalboardError::DuplicatePedalSlotId { .. })
    ));
}
