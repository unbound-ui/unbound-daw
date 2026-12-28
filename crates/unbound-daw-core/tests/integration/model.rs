use std::collections::BTreeMap;

use unbound_daw_core::{
    BeatUnit, BpmMilli, FiniteF64, GainDb, IdAllocator, MidiClip, MidiNote, MidiPitch,
    MidiVelocity, ModelError, NodeKindId, NodeSpec, NonEmptyString, Pan, ParamKey, ParamSpec,
    ParamValue, PatchGraph, PatchNode, PortDirection, PortKind, PortName, PortSpec, Project,
    StaticNodeRegistry, Tick, TickDuration, TimeSignature, Timebase, Track, ValueError,
};

fn build_registry() -> StaticNodeRegistry {
    let mut registry = StaticNodeRegistry::new();
    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("gain").expect("param key"),
        ParamSpec::Float {
            min: FiniteF64::new(0.0).expect("min"),
            max: FiniteF64::new(2.0).expect("max"),
            required: true,
        },
    );
    registry.register(NodeSpec {
        kind: NodeKindId::new("synth.output").expect("kind"),
        ports: vec![PortSpec {
            name: PortName::new("in").expect("port"),
            kind: PortKind::Audio,
            direction: PortDirection::Input,
        }],
        params,
    });
    registry
}

fn build_valid_patch(alloc: &mut IdAllocator) -> PatchGraph {
    let output_id = alloc.allocate_patch_node().expect("node id");
    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("gain").expect("param key"),
        ParamValue::Float(FiniteF64::new(1.0).expect("gain")),
    );
    PatchGraph::new(PatchNode {
        id: output_id,
        kind: NodeKindId::new("synth.output").expect("kind"),
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    })
}

fn build_base_project() -> Project {
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(NonEmptyString::new("Demo").expect("name"), tb)
}

#[test]
fn model_value_objects_enforce_strict_bounds() {
    assert_eq!(NonEmptyString::new("   "), Err(ValueError::EmptyString));
    assert_eq!(FiniteF64::new(f64::NAN), Err(ValueError::NonFiniteFloat));
    assert_eq!(
        FiniteF64::new(f64::INFINITY),
        Err(ValueError::NonFiniteFloat)
    );
    assert_eq!(
        FiniteF64::new(-0.0).expect("zero"),
        FiniteF64::new(0.0).expect("zero")
    );
    assert_eq!(MidiPitch::new(128), Err(ModelError::InvalidMidiPitch(128)));
    assert!(MidiPitch::new(127).is_ok());
    assert_eq!(
        MidiVelocity::new(0),
        Err(ModelError::InvalidMidiVelocity(0))
    );
    assert_eq!(
        MidiVelocity::new(128),
        Err(ModelError::InvalidMidiVelocity(128))
    );
    assert!(MidiVelocity::new(1).is_ok());
    assert!(GainDb::new(-96.1).is_err());
    assert!(GainDb::new(12.1).is_err());
    assert!(GainDb::new(0.0).is_ok());
    assert!(Pan::new(-1.1).is_err());
    assert!(Pan::new(1.1).is_err());
    assert!(Pan::new(0.0).is_ok());
}

#[test]
fn model_allows_polyphony_and_adjacent_clips_but_rejects_overlaps_and_oob_notes() {
    let registry = build_registry();
    let mut project = build_base_project();
    let track_id = project.id_allocator.allocate_track().expect("track id");
    let clip1_id = project.id_allocator.allocate_clip().expect("clip1");
    let clip2_id = project.id_allocator.allocate_clip().expect("clip2");
    let note1_id = project.id_allocator.allocate_note().expect("note1");
    let note2_id = project.id_allocator.allocate_note().expect("note2");

    let mut notes = BTreeMap::new();
    notes.insert(
        note1_id,
        MidiNote {
            id: note1_id,
            start_offset: Tick::new(0),
            duration: TickDuration::new(960).expect("dur"),
            pitch: MidiPitch::new(60).expect("c4"),
            velocity: MidiVelocity::new(100).expect("vel"),
            extra_fields: BTreeMap::new(),
        },
    );
    notes.insert(
        note2_id,
        MidiNote {
            id: note2_id,
            start_offset: Tick::new(0),
            duration: TickDuration::new(960).expect("dur"),
            pitch: MidiPitch::new(64).expect("e4"),
            velocity: MidiVelocity::new(90).expect("vel"),
            extra_fields: BTreeMap::new(),
        },
    );

    let mut clips = BTreeMap::new();
    clips.insert(
        clip1_id,
        MidiClip {
            id: clip1_id,
            name: NonEmptyString::new("Clip 1").expect("name"),
            start: Tick::new(0),
            duration: TickDuration::new(1920).expect("dur"),
            notes,
            extra_fields: BTreeMap::new(),
        },
    );
    clips.insert(
        clip2_id,
        MidiClip {
            id: clip2_id,
            name: NonEmptyString::new("Clip 2").expect("name"),
            start: Tick::new(1920),
            duration: TickDuration::new(1920).expect("dur"),
            notes: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );

    let patch = build_valid_patch(&mut project.id_allocator);
    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: NonEmptyString::new("Lead").expect("name"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(-3.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: 0,
            output_target: unbound_daw_core::model::BusTarget::Master,
            sends: std::collections::BTreeMap::new(),
            record_arm: Default::default(),
            patch,
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    assert!(project.validate(&registry).is_ok());

    let mut overlapping = project.clone();
    if let Some(track) = overlapping.tracks.get_mut(&track_id)
        && let Some(clip2) = track.clips.get_mut(&clip2_id)
    {
        clip2.start = Tick::new(1919);
    }
    assert_eq!(
        overlapping.validate(&registry),
        Err(ModelError::OverlappingClips {
            track_id,
            first_clip: clip1_id,
            second_clip: clip2_id,
        })
    );

    let mut oob = project.clone();
    if let Some(track) = oob.tracks.get_mut(&track_id)
        && let Some(clip1) = track.clips.get_mut(&clip1_id)
        && let Some(note1) = clip1.notes.get_mut(&note1_id)
    {
        note1.start_offset = Tick::new(1000);
        note1.duration = TickDuration::new(921).expect("dur");
    }
    assert_eq!(
        oob.validate(&registry),
        Err(ModelError::NoteOutOfClipBounds {
            clip_id: clip1_id,
            note_id: note1_id,
        })
    );
}
