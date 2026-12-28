mod autosave_recovery;
mod smf_roundtrip;
mod smf_validation;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, PortDirection, PortKind, PortName,
    PortSpec, StaticNodeRegistry,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

pub(super) fn build_registry() -> StaticNodeRegistry {
    let mut registry = StaticNodeRegistry::new();
    registry.register(NodeSpec {
        kind: NodeKindId::new("synth.poly").expect("kind"),
        ports: vec![PortSpec {
            name: PortName::new("out").expect("port"),
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params: BTreeMap::new(),
    });
    registry
}

pub(super) fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("unbound_daw_e4_{label}_{pid}_{nanos}_{seq}"));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

pub(super) type NoteSpec = (u64, u64, u8, u8);
pub(super) type TrackNotes = (String, Vec<NoteSpec>);

pub(super) fn build_two_track_project(
    bpm_milli: u32,
    numerator: u8,
    beat_unit: BeatUnit,
) -> Project {
    let timebase = Timebase::new(
        BpmMilli::new(bpm_milli).expect("bpm"),
        TimeSignature::new(numerator, beat_unit).expect("ts"),
    );
    let mut project = Project::new(
        NonEmptyString::new("Roundtrip Song").expect("name"),
        timebase,
    );

    let track_specs: [(&str, &[NoteSpec]); 2] = [
        (
            "Lead Synth",
            &[
                (0, 480, 60, 100),
                (480, 480, 60, 90),
                (960, 960, 64, 110),
                (960, 960, 67, 105),
            ],
        ),
        ("Bass Line", &[(0, 960, 36, 120), (1920, 480, 43, 115)]),
    ];

    for (name, note_specs) in track_specs {
        let track_id = project.id_allocator.allocate_track().expect("track");
        let node_id = project.id_allocator.allocate_patch_node().expect("node");
        let clip_id = project.id_allocator.allocate_clip().expect("clip");
        let mut notes = BTreeMap::new();
        let mut max_end = 0_u64;
        for &(start, dur, pitch, vel) in note_specs {
            let note_id = project.id_allocator.allocate_note().expect("note");
            max_end = max_end.max(start + dur);
            notes.insert(
                note_id,
                MidiNote {
                    id: note_id,
                    start_offset: Tick::new(start),
                    duration: TickDuration::new(dur).expect("dur"),
                    pitch: MidiPitch::new(pitch).expect("pitch"),
                    velocity: MidiVelocity::new(vel).expect("vel"),
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        let track_name = NonEmptyString::new(name).expect("name");
        let mut clips = BTreeMap::new();
        clips.insert(
            clip_id,
            MidiClip {
                id: clip_id,
                name: track_name.clone(),
                start: Tick::ZERO,
                duration: TickDuration::new(max_end).expect("clip dur"),
                notes,
                extra_fields: BTreeMap::new(),
            },
        );
        let patch = PatchGraph::new(PatchNode {
            id: node_id,
            kind: NodeKindId::new("synth.poly").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        });
        project.tracks.insert(
            track_id,
            Track {
                id: track_id,
                name: track_name,
                mute: false,
                solo: false,
                gain_db: GainDb::new(0.0).expect("gain"),
                pan: Pan::new(0.0).expect("pan"),
                color_index: 0,
                output_target: BusTarget::Master,
                sends: BTreeMap::new(),
                record_arm: Default::default(),
                patch,
                clips,
                audio_clips: BTreeMap::new(),
                freeze_state: Default::default(),
                extra_fields: BTreeMap::new(),
            },
        );
    }

    project
}

pub(super) fn collect_track_notes(project: &Project) -> Vec<TrackNotes> {
    let mut out = Vec::new();
    for track in project.tracks.values() {
        let mut notes = Vec::new();
        for clip in track.clips.values() {
            for note in clip.notes.values() {
                notes.push((
                    clip.start.get() + note.start_offset.get(),
                    note.duration.get(),
                    note.pitch.get(),
                    note.velocity.get(),
                ));
            }
        }
        notes.sort();
        out.push((track.name.as_str().to_owned(), notes));
    }
    out
}

pub(super) fn make_smf(format: u16, division: u16, chunks: &[([u8; 4], &[u8])]) -> Vec<u8> {
    let mtrk_count = chunks.iter().filter(|(id, _)| id == b"MTrk").count() as u16;
    let mut out = Vec::new();
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&format.to_be_bytes());
    out.extend_from_slice(&mtrk_count.to_be_bytes());
    out.extend_from_slice(&division.to_be_bytes());
    for (id, body) in chunks {
        out.extend_from_slice(id);
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(body);
    }
    out
}
