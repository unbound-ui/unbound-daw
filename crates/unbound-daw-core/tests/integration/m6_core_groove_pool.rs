use std::collections::BTreeMap;

use unbound_daw_core::freeze::{FreezeAssetMeta, TrackFreezeState};
use unbound_daw_core::groove_pool::{
    FACTORY_GROOVE_COUNT, GROOVE_POOL_EXTENSION_KEY, GrooveBinding, GrooveGrid, GrooveId,
    GroovePoint, GroovePoolCommand, GroovePoolError, GroovePoolHistory, GroovePoolState,
    GrooveSourceKind, GrooveTemplate, MAX_GROOVE_STEPS, MAX_HUMANIZE_TIMING_TICKS,
    MAX_HUMANIZE_VELOCITY, apply_groove_pool_command, clip_groove_binding, factory_groove_by_id,
    factory_groove_presets, load_project_groove_pool, resolve_clip_groove_template,
    store_project_groove_pool, validate_groove_binding, validate_groove_template,
};
use unbound_daw_core::id::{AudioAssetId, ClipId, NoteId, PatchNodeId, TrackId};
use unbound_daw_core::midi_record::TrackRecordArm;
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, PortDirection, PortKind, PortName,
    PortSpec, StaticNodeRegistry,
};
use unbound_daw_core::persistence::{decode_json, encode_json};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};

fn registry() -> StaticNodeRegistry {
    let mut reg = StaticNodeRegistry::new();
    reg.register(NodeSpec {
        kind: NodeKindId::new("audio.pass").unwrap(),
        ports: vec![PortSpec {
            name: PortName::new("out").unwrap(),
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
        kind: NodeKindId::new("audio.pass").unwrap(),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn make_test_project() -> (Project, TrackId, ClipId) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(NonEmptyString::new("GrooveTest").unwrap(), timebase);
    project.id_allocator.ensure_above(500).unwrap();
    let track_id = TrackId::new(1);
    let clip_id = ClipId::new(2);
    let mut notes = BTreeMap::new();
    for step in 0..8_u64 {
        let note_id = NoteId::new(100 + step);
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::new(step * 240),
                duration: TickDuration::new(200).unwrap(),
                pitch: MidiPitch::new(36 + (step as u8 % 4)).unwrap(),
                velocity: MidiVelocity::new(100).unwrap(),
                extra_fields: BTreeMap::new(),
            },
        );
    }
    let clip = MidiClip {
        id: clip_id,
        name: NonEmptyString::new("Drums").unwrap(),
        start: Tick::ZERO,
        duration: TickDuration::new(1920).unwrap(),
        notes,
        extra_fields: BTreeMap::new(),
    };
    let mut clips = BTreeMap::new();
    clips.insert(clip_id, clip);
    let track = Track {
        id: track_id,
        name: NonEmptyString::new("Drum Track").unwrap(),
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).unwrap(),
        pan: Pan::new(0.0).unwrap(),
        color_index: 0,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: TrackRecordArm::default(),
        patch: pass_patch(10),
        clips,
        audio_clips: BTreeMap::new(),
        freeze_state: TrackFreezeState::default(),
        extra_fields: BTreeMap::new(),
    };
    project.tracks.insert(track_id, track);
    (project, track_id, clip_id)
}

#[test]
fn factory_presets_cover_mpc_triplet_and_vintage_drum_machines() {
    let presets = factory_groove_presets();
    assert_eq!(presets.len(), FACTORY_GROOVE_COUNT);
    assert!(presets.len() >= 10);

    let mut seen_ids = std::collections::BTreeSet::new();
    for preset in &presets {
        assert!(validate_groove_template(preset).is_ok());
        assert_eq!(preset.source, GrooveSourceKind::Factory);
        assert!(seen_ids.insert(preset.id.as_str().to_string()));
        assert!(preset.loop_length_ticks() > 0);
    }

    let mpc62 = factory_groove_by_id("mpc_16_swing_62").unwrap();
    assert_eq!(mpc62.grid, GrooveGrid::Sixteenth);
    assert_eq!(mpc62.step_count(), 16);
    assert_eq!(mpc62.point_at_step(0).unwrap().timing_offset_ticks, 0);
    assert_eq!(mpc62.point_at_step(1).unwrap().timing_offset_ticks, 58);

    let triplet = factory_groove_by_id("triplet_16t_shuffle").unwrap();
    assert_eq!(triplet.grid, GrooveGrid::SixteenthTriplet);
    assert_eq!(triplet.step_count(), 24);

    assert!(factory_groove_by_id("vintage_sp1200_16").is_some());
    assert!(factory_groove_by_id("vintage_tr808_16").is_some());
    assert!(factory_groove_by_id("vintage_tr909_16").is_some());
    assert!(factory_groove_by_id("vintage_linndrum_16").is_some());
}

#[test]
fn commands_undo_redo_json_roundtrip_and_non_destructive_binding() {
    let (mut project, track_id, clip_id) = make_test_project();
    let original_notes = project.tracks[&track_id].clips[&clip_id].notes.clone();

    let mut history = GroovePoolHistory::new();
    history
        .execute(&mut project, &GroovePoolCommand::LoadFactoryPresets)
        .unwrap();
    assert!(project.extra_fields.contains_key(GROOVE_POOL_EXTENSION_KEY));

    let binding = GrooveBinding {
        groove_id: GrooveId::new("mpc_16_swing_66").unwrap(),
        quantize_amount: 0.9,
        timing_amount: 0.85,
        velocity_amount: 0.6,
        humanize_timing_ticks: 14,
        humanize_velocity: 8,
        seed: 42_007,
    };
    history
        .execute(
            &mut project,
            &GroovePoolCommand::BindClip {
                track_id,
                clip_id,
                binding: binding.clone(),
            },
        )
        .unwrap();

    assert_eq!(
        project.tracks[&track_id].clips[&clip_id].notes,
        original_notes
    );
    assert_eq!(
        clip_groove_binding(&project, clip_id).unwrap(),
        Some(binding.clone())
    );
    let (resolved_binding, resolved_template) = resolve_clip_groove_template(&project, clip_id)
        .unwrap()
        .unwrap();
    assert_eq!(resolved_binding, binding);
    assert_eq!(resolved_template.id.as_str(), "mpc_16_swing_66");

    let reg = registry();
    let encoded = encode_json(&project).unwrap();
    let decoded = decode_json(&encoded, &reg).unwrap();
    let reloaded = load_project_groove_pool(&decoded.project).unwrap();
    assert_eq!(reloaded.templates.len(), FACTORY_GROOVE_COUNT);
    assert_eq!(reloaded.bindings.get(&clip_id), Some(&binding));

    let remove_in_use = apply_groove_pool_command(
        &mut project,
        &GroovePoolCommand::RemoveTemplate {
            groove_id: GrooveId::new("mpc_16_swing_66").unwrap(),
        },
    );
    assert!(matches!(
        remove_in_use,
        Err(GroovePoolError::TemplateInUse { .. })
    ));

    assert!(history.undo(&mut project).unwrap());
    assert_eq!(clip_groove_binding(&project, clip_id).unwrap(), None);
    assert!(history.undo(&mut project).unwrap());
    assert!(!project.extra_fields.contains_key(GROOVE_POOL_EXTENSION_KEY));
    assert!(!history.undo(&mut project).unwrap());

    assert!(history.redo(&mut project).unwrap());
    assert!(history.redo(&mut project).unwrap());
    assert_eq!(
        clip_groove_binding(&project, clip_id).unwrap(),
        Some(binding)
    );
    assert_eq!(
        project.tracks[&track_id].clips[&clip_id].notes,
        original_notes
    );
}

#[test]
fn fail_fast_validation_rejects_invalid_templates_bindings_and_frozen_tracks() {
    assert!(matches!(
        GrooveId::new(""),
        Err(GroovePoolError::InvalidGrooveId { .. })
    ));
    assert!(matches!(
        GrooveId::new("bad id!"),
        Err(GroovePoolError::InvalidGrooveId { .. })
    ));

    let empty_template = GrooveTemplate {
        id: GrooveId::new("empty_tpl").unwrap(),
        name: NonEmptyString::new("Empty").unwrap(),
        grid: GrooveGrid::Sixteenth,
        source: GrooveSourceKind::Custom,
        points: Vec::new(),
    };
    assert!(matches!(
        validate_groove_template(&empty_template),
        Err(GroovePoolError::InvalidStepCount { count: 0 })
    ));

    let too_many_steps = GrooveTemplate {
        id: GrooveId::new("too_long").unwrap(),
        name: NonEmptyString::new("Too Long").unwrap(),
        grid: GrooveGrid::Sixteenth,
        source: GrooveSourceKind::Custom,
        points: vec![GroovePoint::neutral(); MAX_GROOVE_STEPS + 1],
    };
    assert!(matches!(
        validate_groove_template(&too_many_steps),
        Err(GroovePoolError::InvalidStepCount { .. })
    ));

    let bad_point = GrooveTemplate {
        id: GrooveId::new("bad_pt").unwrap(),
        name: NonEmptyString::new("Bad Point").unwrap(),
        grid: GrooveGrid::Sixteenth,
        source: GrooveSourceKind::Custom,
        points: vec![GroovePoint::new(0, f64::NAN, 1.0)],
    };
    assert!(matches!(
        validate_groove_template(&bad_point),
        Err(GroovePoolError::InvalidGroovePoint {
            field: "velocity_scale",
            ..
        })
    ));

    let bad_binding = GrooveBinding {
        groove_id: GrooveId::new("mpc_16_swing_58").unwrap(),
        quantize_amount: 1.2,
        timing_amount: 0.5,
        velocity_amount: 0.5,
        humanize_timing_ticks: 0,
        humanize_velocity: 0,
        seed: 1,
    };
    assert!(matches!(
        validate_groove_binding(&bad_binding),
        Err(GroovePoolError::InvalidBindingParam {
            field: "quantize_amount",
            ..
        })
    ));

    let bad_humanize_timing = GrooveBinding {
        groove_id: GrooveId::new("mpc_16_swing_58").unwrap(),
        quantize_amount: 1.0,
        timing_amount: 1.0,
        velocity_amount: 1.0,
        humanize_timing_ticks: MAX_HUMANIZE_TIMING_TICKS + 1,
        humanize_velocity: 0,
        seed: 1,
    };
    assert!(matches!(
        validate_groove_binding(&bad_humanize_timing),
        Err(GroovePoolError::InvalidBindingParam {
            field: "humanize_timing_ticks",
            ..
        })
    ));

    let bad_humanize_vel = GrooveBinding {
        groove_id: GrooveId::new("mpc_16_swing_58").unwrap(),
        quantize_amount: 1.0,
        timing_amount: 1.0,
        velocity_amount: 1.0,
        humanize_timing_ticks: 0,
        humanize_velocity: MAX_HUMANIZE_VELOCITY + 1,
        seed: 1,
    };
    assert!(matches!(
        validate_groove_binding(&bad_humanize_vel),
        Err(GroovePoolError::InvalidBindingParam {
            field: "humanize_velocity",
            ..
        })
    ));

    let (mut project, track_id, clip_id) = make_test_project();
    apply_groove_pool_command(&mut project, &GroovePoolCommand::LoadFactoryPresets).unwrap();

    let valid_binding = GrooveBinding {
        groove_id: GrooveId::new("mpc_16_swing_58").unwrap(),
        quantize_amount: 1.0,
        timing_amount: 1.0,
        velocity_amount: 1.0,
        humanize_timing_ticks: 10,
        humanize_velocity: 6,
        seed: 99,
    };
    let missing_template_binding = GrooveBinding {
        groove_id: GrooveId::new("nonexistent_groove").unwrap(),
        ..valid_binding.clone()
    };
    assert!(matches!(
        apply_groove_pool_command(
            &mut project,
            &GroovePoolCommand::BindClip {
                track_id,
                clip_id,
                binding: missing_template_binding,
            },
        ),
        Err(GroovePoolError::TemplateNotFound(_))
    ));

    project.tracks.get_mut(&track_id).unwrap().freeze_state =
        TrackFreezeState::Frozen(FreezeAssetMeta {
            asset_id: AudioAssetId::new(1),
            sample_rate: 48_000,
            channels: 2,
            frame_count: 48_000,
            tail_frames: 0,
            source_revision: project.revision.get(),
            sha256_hex: "0".repeat(64),
        });
    assert!(matches!(
        apply_groove_pool_command(
            &mut project,
            &GroovePoolCommand::BindClip {
                track_id,
                clip_id,
                binding: valid_binding.clone(),
            },
        ),
        Err(GroovePoolError::TrackFrozen(id)) if id == track_id
    ));

    let mut orphan_state = GroovePoolState::default();
    let preset = factory_groove_by_id("mpc_16_swing_58").unwrap();
    orphan_state.templates.insert(preset.id.clone(), preset);
    orphan_state
        .bindings
        .insert(ClipId::new(999_999), valid_binding);
    assert!(matches!(
        store_project_groove_pool(&mut project, &orphan_state),
        Err(GroovePoolError::OrphanBindingClip(_))
    ));
}
