use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use unbound_daw_core::id::{ClipId, NoteId, PatchNodeId, ProjectRevision, TrackId};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, Tick, TickDuration, TickRange, TimeSignature, Timebase,
};

use super::{
    ClipWindowQuery, RevisionDeltaQuery, TrackProjectionMask, TrackSliceFilter, TrackSliceQuery,
    query_clip_window, query_project_outline, query_revision_delta, query_track_slice,
    tiered_query_tool_descriptors,
};

fn build_large_project(
    track_count: usize,
    clips_per_track: usize,
    notes_per_clip: usize,
) -> Project {
    let mut project = Project::new(
        NonEmptyString::new("Commercial 256 Track Session").unwrap(),
        Timebase::new(
            BpmMilli::new(124_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let mut next_clip_id = 1u64;
    let mut next_note_id = 1u64;

    for t in 1..=track_count {
        let track_id = TrackId::new(t as u64);
        let mut clips = BTreeMap::new();
        for c in 0..clips_per_track {
            let clip_id = ClipId::new(next_clip_id);
            next_clip_id += 1;
            let mut notes = BTreeMap::new();
            for n in 0..notes_per_clip {
                let note_id = NoteId::new(next_note_id);
                next_note_id += 1;
                notes.insert(
                    note_id,
                    MidiNote {
                        id: note_id,
                        start_offset: Tick::new((n as u64) * 120),
                        duration: TickDuration::new(100).unwrap(),
                        pitch: MidiPitch::new(48 + ((n % 24) as u8)).unwrap(),
                        velocity: MidiVelocity::new(100).unwrap(),
                        extra_fields: BTreeMap::new(),
                    },
                );
            }
            clips.insert(
                clip_id,
                MidiClip {
                    id: clip_id,
                    name: NonEmptyString::new(format!("Clip {t}-{c}")).unwrap(),
                    start: Tick::new((c as u64) * 3840),
                    duration: TickDuration::new(3840).unwrap(),
                    notes,
                    extra_fields: BTreeMap::new(),
                },
            );
        }

        let node = PatchNode {
            id: PatchNodeId::new(1),
            kind: NodeKindId::new("utility.gain").unwrap(),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        };
        let track = Track {
            id: track_id,
            name: NonEmptyString::new(format!("Track {t:03}")).unwrap(),
            mute: t % 16 == 0,
            solo: false,
            gain_db: GainDb::new(-3.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            color_index: (t % 8) as u8,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: Default::default(),
            patch: PatchGraph::new(node),
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        };
        project.tracks.insert(track_id, track);
    }
    project
}

#[test]
fn outline_under_4kib_and_track_slice_and_clip_window_meet_size_budgets() {
    let project = build_large_project(128, 8, 32);
    let outline = query_project_outline(&project, None).unwrap();
    let outline_bytes = serde_json::to_string(&outline).unwrap().len();
    assert!(
        outline_bytes <= 4_096,
        "outline size {outline_bytes} > 4096"
    );
    assert_eq!(outline.total_tracks, 128);
    assert_eq!(outline.total_midi_clips, 128 * 8);
    assert_eq!(outline.total_notes, 128 * 8 * 32);

    let slice = query_track_slice(
        &project,
        &TrackSliceQuery {
            filter: TrackSliceFilter::default(),
            projection: TrackProjectionMask::MixOnly,
            limit: 16,
            cursor: None,
            max_bytes: None,
        },
    )
    .unwrap();
    assert_eq!(slice.returned_count, 16);
    assert!(
        slice.actual_bytes <= 6_144,
        "slice size {} > 6144",
        slice.actual_bytes
    );

    let window = query_clip_window(
        &project,
        &ClipWindowQuery {
            track_ids: vec![
                TrackId::new(1),
                TrackId::new(2),
                TrackId::new(3),
                TrackId::new(4),
            ],
            tick_range: TickRange::new(Tick::new(0), Tick::new(3840 * 2)).unwrap(),
            include_midi_notes: true,
            max_notes_per_clip: 16,
            include_audio_clips: true,
            include_automation_points: false,
            include_patch_params: false,
            cursor: None,
            max_bytes: Some(16_384),
        },
    )
    .unwrap();
    assert!(window.actual_bytes <= 16_384);
    assert!(!window.items.is_empty());
}

#[test]
fn response_byte_budget_paginates_all_tracks_without_gaps_or_duplicates() {
    let project = build_large_project(64, 2, 4);
    for budget_bytes in [4_096usize, 16_384, 32_768] {
        let mut cursor = None;
        let mut seen = BTreeSet::new();
        let mut pages = 0usize;
        loop {
            pages += 1;
            let page = query_track_slice(
                &project,
                &TrackSliceQuery {
                    filter: TrackSliceFilter::default(),
                    projection: TrackProjectionMask::WithClipHeaders,
                    limit: 64,
                    cursor: cursor.clone(),
                    max_bytes: Some(budget_bytes),
                },
            )
            .unwrap();
            let serialized = serde_json::to_string(&page).unwrap();
            assert!(
                serialized.len() <= budget_bytes,
                "serialized {} exceeded budget {}",
                serialized.len(),
                budget_bytes
            );
            assert!(page.actual_bytes <= budget_bytes);
            for item in &page.items {
                assert!(seen.insert(item.track_id.get()), "duplicate track id");
            }
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => break,
            }
            assert!(pages <= 100);
        }
        assert_eq!(seen.len(), 64);
    }
}

#[test]
fn revision_delta_tracks_changes_and_flags_resync_when_baseline_evicted() {
    let base = build_large_project(4, 1, 2);
    let mut current = base.clone();
    current.revision = ProjectRevision::new(5);
    if let Some(track) = current.tracks.get_mut(&TrackId::new(2)) {
        track.mute = true;
    }
    current.tracks.remove(&TrackId::new(4));

    let mut snapshots = BTreeMap::new();
    snapshots.insert(base.revision, Arc::new(base.clone()));

    let delta = query_revision_delta(
        &current,
        &snapshots,
        &RevisionDeltaQuery {
            since_revision: base.revision,
            cursor: None,
            max_events: 64,
            max_bytes: None,
        },
    )
    .unwrap();
    assert!(!delta.resync_required);
    assert_eq!(delta.changed_entities.len(), 2);

    let missing = query_revision_delta(
        &current,
        &BTreeMap::new(),
        &RevisionDeltaQuery {
            since_revision: ProjectRevision::new(1),
            cursor: None,
            max_events: 64,
            max_bytes: None,
        },
    )
    .unwrap();
    assert!(missing.resync_required);
}

#[test]
fn tiered_query_tool_schemas_enforce_strict_additional_properties_false() {
    let descriptors = tiered_query_tool_descriptors();
    assert_eq!(descriptors.len(), 4);
    for desc in descriptors {
        assert_eq!(desc.input_schema["additionalProperties"], false);
    }
}
