use std::collections::{BTreeMap, BTreeSet};

use crate::automation::{AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget};
use crate::id::{PatchNodeId, TrackId};
use crate::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use crate::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchGraph, PatchNode,
};
use crate::project_alternatives::{
    AlternativeKind, AutomationDiffKind, MidiNoteDiffKind, MixerChainDiffKind,
    PROJECT_ALTERNATIVES_EXTENSION_KEY, ProjectAlternativesDocument, ProjectAlternativesError,
    SnapshotId, TrackDiffKind, compute_semantic_project_diff, load_project_alternatives,
    save_project_alternatives,
};
use crate::timebase::{BpmMilli, Tick, TickDuration, TimeSignature, Timebase};

fn make_base_project(track_count: usize) -> Project {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, crate::timebase::BeatUnit::Quarter).expect("ts"),
    );
    let mut project = Project::new(NonEmptyString::new("测试工程").expect("name"), timebase);
    for idx in 0..track_count {
        let track_id = project.id_allocator.allocate_track().expect("track id");
        let output_id = project.id_allocator.allocate_patch_node().expect("node id");
        let output_node = PatchNode {
            id: output_id,
            kind: NodeKindId::new("output").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        };
        let mut clips = BTreeMap::new();
        let clip_id = project.id_allocator.allocate_clip().expect("clip id");
        let note_id = project.id_allocator.allocate_note().expect("note id");
        let mut notes = BTreeMap::new();
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::new(0),
                duration: TickDuration::new(480).expect("dur"),
                pitch: MidiPitch::new(60).expect("pitch"),
                velocity: MidiVelocity::new(100).expect("vel"),
                extra_fields: BTreeMap::new(),
            },
        );
        clips.insert(
            clip_id,
            MidiClip {
                id: clip_id,
                name: NonEmptyString::new(format!("片段{}", idx + 1)).expect("clip"),
                start: Tick::new(0),
                duration: TickDuration::new(1920).expect("dur"),
                notes,
                extra_fields: BTreeMap::new(),
            },
        );
        let track = Track {
            id: track_id,
            name: NonEmptyString::new(format!("轨道{}", idx + 1)).expect("tname"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: (idx % 12) as u8,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: Default::default(),
            patch: PatchGraph::new(output_node),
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
fn dedup_ratio_exceeds_90_percent_on_64_tracks() {
    let mut project = make_base_project(64);
    let mut doc =
        ProjectAlternativesDocument::initialize_from_project(&project, "编曲版".to_string())
            .expect("init");
    let track_ids: Vec<TrackId> = project.tracks.keys().copied().collect();
    for step in 0..16usize {
        if let Some(t0) = project.tracks.get_mut(&track_ids[0]) {
            t0.gain_db = GainDb::new(-0.5 * (step as f64 + 1.0)).expect("gain");
        }
        if let Some(t1) = project.tracks.get_mut(&track_ids[1]) {
            t1.pan = Pan::new(-0.5 + 0.08 * (step as f64)).expect("pan");
        }
        let _ = doc
            .create_snapshot(
                &project,
                format!("快照{}", step + 1),
                "微调两轨".to_string(),
                BTreeSet::new(),
            )
            .expect("snap");
    }
    let total_refs = doc.snapshots.len() * 64;
    let unique_blobs = doc.track_blobs.len();
    let dedup_ratio = 1.0 - (unique_blobs as f64 / total_refs as f64);
    assert!(
        dedup_ratio >= 0.90,
        "expected >= 90% dedup, got {:.4} (unique={unique_blobs}, total={total_refs})",
        dedup_ratio
    );
    let head = doc.active_snapshot_id.expect("head");
    let restored = doc.reconstruct_project(head).expect("reconstruct");
    assert_eq!(restored.tracks.len(), 64);
    assert_eq!(
        restored.tracks.get(&track_ids[0]),
        project.tracks.get(&track_ids[0])
    );
}

#[test]
fn rollback_fails_fast_on_corrupted_blob_without_polluting_project() {
    let mut project = make_base_project(4);
    let mut doc =
        ProjectAlternativesDocument::initialize_from_project(&project, "编曲版".to_string())
            .expect("init");
    let base_snap = doc.active_snapshot_id.expect("base");
    let first_id = *project.tracks.keys().next().expect("t0");
    if let Some(t) = project.tracks.get_mut(&first_id) {
        t.gain_db = GainDb::new(-6.0).expect("gain");
    }
    let _ = doc
        .create_snapshot(
            &project,
            "修订版".to_string(),
            String::new(),
            BTreeSet::new(),
        )
        .expect("snap");
    let original_project = project.clone();

    if let Some(first_blob) = doc.track_blobs.values_mut().next() {
        first_blob.canonical_json.push(' ');
    }
    let err = doc
        .rollback_to_snapshot(&mut project, base_snap)
        .expect_err("must fail on integrity mismatch");
    assert!(matches!(
        err,
        ProjectAlternativesError::IntegrityMismatch(_)
    ));
    assert_eq!(project, original_project);
}

#[test]
fn branch_switch_and_common_ancestor_and_cycle_rejection() {
    let mut project = make_base_project(2);
    let mut doc =
        ProjectAlternativesDocument::initialize_from_project(&project, "编曲版".to_string())
            .expect("init");
    let base_snap = doc.active_snapshot_id.expect("base");

    let radio_branch = doc
        .create_branch_from_snapshot(
            "电台缩混版".to_string(),
            AlternativeKind::RadioEdit,
            base_snap,
            "紧凑电台剪辑".to_string(),
        )
        .expect("branch");

    let first_id = *project.tracks.keys().next().expect("t0");
    if let Some(t) = project.tracks.get_mut(&first_id) {
        t.gain_db = GainDb::new(-3.0).expect("gain");
    }
    let arr_snap2 = doc
        .create_snapshot(
            &project,
            "编曲修订".to_string(),
            String::new(),
            BTreeSet::new(),
        )
        .expect("snap2");

    let switched = doc
        .switch_branch(&mut project, radio_branch)
        .expect("switch");
    assert_eq!(switched, base_snap);
    assert_eq!(
        project.tracks.get(&first_id).expect("t0").gain_db.get(),
        0.0
    );

    if let Some(t) = project.tracks.get_mut(&first_id) {
        t.gain_db = GainDb::new(2.0).expect("gain");
    }
    let radio_snap2 = doc
        .create_snapshot(
            &project,
            "电台修订".to_string(),
            String::new(),
            BTreeSet::new(),
        )
        .expect("radio snap2");

    assert_eq!(
        doc.find_common_ancestor(arr_snap2, radio_snap2),
        Some(base_snap)
    );

    let mut cyclic = doc.clone();
    if let Some(node) = cyclic.snapshots.get_mut(&base_snap) {
        node.parent_id = Some(radio_snap2);
    }
    assert!(matches!(
        cyclic.validate_integrity(),
        Err(ProjectAlternativesError::CircularReference(_))
    ));
    assert!(matches!(
        doc.reconstruct_project(SnapshotId(999_999)),
        Err(ProjectAlternativesError::UnknownSnapshot(_))
    ));
}

#[test]
fn semantic_diff_detects_all_four_dimensions_deterministically() {
    let mut project = make_base_project(2);
    let first_id = *project.tracks.keys().next().expect("t0");
    let lane_id = project
        .id_allocator
        .allocate_automation_lane()
        .expect("lane");
    let pt_id = project
        .id_allocator
        .allocate_automation_point()
        .expect("pt");
    let mut points = BTreeMap::new();
    points.insert(
        pt_id,
        AutomationPoint {
            id: pt_id,
            tick: Tick::new(0),
            value: FiniteF64::new(0.25).expect("v"),
            curve: AutomationCurve::Linear,
            extra_fields: BTreeMap::new(),
        },
    );
    project.automation_lanes.insert(
        lane_id,
        AutomationLane {
            id: lane_id,
            target: AutomationTarget::TrackGainDb { track_id: first_id },
            enabled: true,
            points,
            extra_fields: BTreeMap::new(),
        },
    );

    let mut doc =
        ProjectAlternativesDocument::initialize_from_project(&project, "编曲版".to_string())
            .expect("init");
    let snap_a = doc.active_snapshot_id.expect("a");

    if let Some(t) = project.tracks.get_mut(&first_id) {
        t.name = NonEmptyString::new("主唱轨").expect("name");
        t.gain_db = GainDb::new(-2.5).expect("gain");
        t.pan = Pan::new(0.35).expect("pan");
        if let Some(clip) = t.clips.values_mut().next()
            && let Some(note) = clip.notes.values_mut().next()
        {
            note.pitch = MidiPitch::new(64).expect("pitch");
        }
        let fx_id = PatchNodeId::new(9001);
        let mut params = BTreeMap::new();
        params.insert(
            ParamKey::new("cutoff").expect("pk"),
            ParamValue::Float(FiniteF64::new(1200.0).expect("f")),
        );
        t.patch.nodes.insert(
            fx_id,
            PatchNode {
                id: fx_id,
                kind: NodeKindId::new("fx.svf").expect("k"),
                bypass: false,
                params,
                extra_fields: BTreeMap::new(),
            },
        );
    }
    if let Some(lane) = project.automation_lanes.get_mut(&lane_id)
        && let Some(pt) = lane.points.get_mut(&pt_id)
    {
        pt.value = FiniteF64::new(0.75).expect("v2");
    }

    let snap_b = doc
        .create_snapshot(
            &project,
            "混音修订".to_string(),
            String::new(),
            BTreeSet::new(),
        )
        .expect("b");

    let diff = compute_semantic_project_diff(&doc, snap_a, snap_b).expect("diff");
    assert!(
        diff.track_changes
            .iter()
            .any(|c| c.kind == TrackDiffKind::Renamed)
    );
    assert!(
        diff.midi_note_changes
            .iter()
            .any(|c| c.kind == MidiNoteDiffKind::Modified && c.delta_pitch == 4)
    );
    assert!(
        diff.automation_changes
            .iter()
            .any(|c| c.kind == AutomationDiffKind::PointsChanged
                && (c.max_abs_value_delta - 0.5).abs() < 1e-9)
    );
    assert!(
        diff.mixer_chain_changes
            .iter()
            .any(|c| c.kind == MixerChainDiffKind::TrackGainChanged)
    );
    assert!(
        diff.mixer_chain_changes
            .iter()
            .any(|c| c.kind == MixerChainDiffKind::PluginNodeAdded)
    );
    let diff2 = compute_semantic_project_diff(&doc, snap_a, snap_b).expect("diff2");
    assert_eq!(diff, diff2);
}

#[test]
fn persistence_roundtrip_and_fnv1a_tamper_detection() {
    let mut project = make_base_project(3);
    let doc = ProjectAlternativesDocument::initialize_from_project(&project, "编曲版".to_string())
        .expect("init");
    save_project_alternatives(&mut project, &doc).expect("save");
    let loaded = load_project_alternatives(&project)
        .expect("load")
        .expect("some");
    assert_eq!(loaded, doc);

    if let Some(raw) = project
        .extra_fields
        .get_mut(PROJECT_ALTERNATIVES_EXTENSION_KEY)
        && let Some(obj) = raw.as_object_mut()
    {
        obj.insert("fnv1a_64".to_string(), serde_json::json!(12345_u64));
    }
    let err = load_project_alternatives(&project).expect_err("tamper must fail");
    assert!(matches!(
        err,
        ProjectAlternativesError::IntegrityMismatch(_)
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/project_alternatives");
    let entries = std::fs::read_dir(dir).expect("read_dir");
    for entry in entries {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let content = std::fs::read_to_string(&path).expect("read");
        let is_test = path.file_name().and_then(|n| n.to_str()) == Some("tests.rs");
        let block_open = concat!("/", "*");
        let unsafe_kw = concat!("un", "safe ");
        let extern_kw = concat!("ex", "tern ");
        let hash_map = concat!("Hash", "Map");
        let hash_set = concat!("Hash", "Set");
        for (line_no, line) in content.lines().enumerate() {
            let trimmed = line.trim();
            assert!(
                !trimmed.starts_with(concat!("/", "/")),
                "{path:?}:{} has line comment",
                line_no + 1
            );
            assert!(
                !trimmed.contains(block_open),
                "{path:?}:{} has block comment",
                line_no + 1
            );
            assert!(
                !trimmed.contains(unsafe_kw),
                "{path:?}:{} has unsafe",
                line_no + 1
            );
            assert!(
                !trimmed.contains(extern_kw),
                "{path:?}:{} has extern",
                line_no + 1
            );
            assert!(
                !trimmed.contains(hash_map),
                "{path:?}:{} has forbidden map",
                line_no + 1
            );
            assert!(
                !trimmed.contains(hash_set),
                "{path:?}:{} has forbidden set",
                line_no + 1
            );
            if !is_test {
                assert!(
                    !trimmed.contains(concat!(".un", "wrap(")),
                    "{path:?}:{} has unwrap",
                    line_no + 1
                );
                assert!(
                    !trimmed.contains(concat!(".ex", "pect(")),
                    "{path:?}:{} has expect",
                    line_no + 1
                );
                assert!(
                    !trimmed.contains(concat!("pan", "ic!(")),
                    "{path:?}:{} has panic",
                    line_no + 1
                );
                assert!(
                    !trimmed.contains(concat!("to", "do!(")),
                    "{path:?}:{} has todo",
                    line_no + 1
                );
            }
        }
    }
}
