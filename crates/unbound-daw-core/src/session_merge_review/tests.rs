use std::collections::{BTreeMap, BTreeSet};

use crate::automation::{AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget};
use crate::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use crate::patch::{FiniteF64, NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use crate::session_merge_review::{
    ConflictResolutionStrategy, NewReviewAnnotation, ReviewCategory, ReviewFilterQuery,
    ReviewStatus, SESSION_REVIEW_EXTENSION_KEY, SessionMergeReviewError, SessionReviewDocument,
    TrackImportMask, apply_three_way_merge, import_selected_tracks, load_session_review,
    plan_three_way_merge, save_session_review,
};
use crate::timebase::{BpmMilli, Tick, TickDuration, TimeSignature, Timebase};

fn make_sample_project(track_count: usize) -> Project {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, crate::timebase::BeatUnit::Quarter).expect("ts"),
    );
    let mut project = Project::new(NonEmptyString::new("协作工程").expect("name"), timebase);
    for idx in 0..track_count {
        let tid = project.id_allocator.allocate_track().expect("tid");
        let out_id = project.id_allocator.allocate_patch_node().expect("nid");
        let out_node = PatchNode {
            id: out_id,
            kind: NodeKindId::new("output").expect("k"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        };
        let cid = project.id_allocator.allocate_clip().expect("cid");
        let nid = project.id_allocator.allocate_note().expect("note");
        let mut notes = BTreeMap::new();
        notes.insert(
            nid,
            MidiNote {
                id: nid,
                start_offset: Tick::new(0),
                duration: TickDuration::new(480).expect("dur"),
                pitch: MidiPitch::new(60 + idx as u8).expect("p"),
                velocity: MidiVelocity::new(96).expect("v"),
                extra_fields: BTreeMap::new(),
            },
        );
        let mut clips = BTreeMap::new();
        clips.insert(
            cid,
            MidiClip {
                id: cid,
                name: NonEmptyString::new(format!("片段{}", idx + 1)).expect("cname"),
                start: Tick::new(0),
                duration: TickDuration::new(1920).expect("cdur"),
                notes,
                extra_fields: BTreeMap::new(),
            },
        );
        project.tracks.insert(
            tid,
            Track {
                id: tid,
                name: NonEmptyString::new(format!("轨道{}", idx + 1)).expect("tname"),
                mute: false,
                solo: false,
                gain_db: GainDb::new(0.0).expect("g"),
                pan: Pan::new(0.0).expect("pan"),
                color_index: 0,
                output_target: BusTarget::Master,
                sends: BTreeMap::new(),
                record_arm: Default::default(),
                patch: PatchGraph::new(out_node),
                clips,
                audio_clips: BTreeMap::new(),
                freeze_state: Default::default(),
                extra_fields: BTreeMap::new(),
            },
        );
    }
    project
}

#[test]
fn selective_import_respects_mask_and_preserves_mixer_and_plugins() {
    let mut target = make_sample_project(2);
    let mut source = target.clone();
    let tid0 = *target.tracks.keys().next().expect("t0");

    if let Some(t) = target.tracks.get_mut(&tid0) {
        t.gain_db = GainDb::new(-4.5).expect("g");
        t.pan = Pan::new(-0.25).expect("p");
    }
    if let Some(t) = source.tracks.get_mut(&tid0) {
        t.gain_db = GainDb::new(3.0).expect("g");
        t.pan = Pan::new(0.5).expect("p");
        if let Some(clip) = t.clips.values_mut().next()
            && let Some(note) = clip.notes.values_mut().next()
        {
            note.pitch = MidiPitch::new(72).expect("p72");
        }
    }
    let lane_id = source.id_allocator.allocate_automation_lane().expect("lid");
    let pt_id = source
        .id_allocator
        .allocate_automation_point()
        .expect("pid");
    let mut pts = BTreeMap::new();
    pts.insert(
        pt_id,
        AutomationPoint {
            id: pt_id,
            tick: Tick::new(480),
            value: FiniteF64::new(0.8).expect("v"),
            curve: AutomationCurve::Linear,
            extra_fields: BTreeMap::new(),
        },
    );
    source.automation_lanes.insert(
        lane_id,
        AutomationLane {
            id: lane_id,
            target: AutomationTarget::TrackGainDb { track_id: tid0 },
            enabled: true,
            points: pts,
            extra_fields: BTreeMap::new(),
        },
    );

    let mut mask = TrackImportMask::none();
    mask.midi_clips = true;
    mask.automation_lanes = true;
    let mut selected = BTreeMap::new();
    selected.insert(tid0, mask);

    let report = import_selected_tracks(&mut target, &source, &selected).expect("import");
    assert_eq!(report.imported_midi_clips, 1);
    assert_eq!(report.imported_automation_lanes, 1);
    let dst = target.tracks.get(&tid0).expect("dst");
    assert_eq!(dst.gain_db.get(), -4.5);
    assert_eq!(dst.pan.get(), -0.25);
    let imported_pitch = dst
        .clips
        .values()
        .next()
        .and_then(|c| c.notes.values().next())
        .expect("note")
        .pitch
        .get();
    assert_eq!(imported_pitch, 72);
}

#[test]
fn three_way_merge_detects_conflicts_and_applies_all_three_strategies() {
    let base = make_sample_project(2);
    let tids: Vec<_> = base.tracks.keys().copied().collect();
    let mut current = base.clone();
    let mut incoming = base.clone();

    if let Some(t) = current.tracks.get_mut(&tids[0]) {
        t.gain_db = GainDb::new(-2.0).expect("g");
    }
    if let Some(t) = incoming.tracks.get_mut(&tids[0]) {
        t.gain_db = GainDb::new(1.5).expect("g");
    }
    if let Some(t) = incoming.tracks.get_mut(&tids[1]) {
        t.pan = Pan::new(0.4).expect("p");
    }

    let plan = plan_three_way_merge(&base, &current, &incoming, None).expect("plan");
    assert_eq!(plan.auto_applied_tracks, vec![tids[1]]);
    assert_eq!(plan.conflicts.len(), 1);
    let cid = plan.conflicts[0].conflict_id.clone();

    let empty_res = BTreeMap::new();
    assert!(matches!(
        apply_three_way_merge(&base, &current, &incoming, &plan, &empty_res),
        Err(SessionMergeReviewError::UnresolvedConflict(_))
    ));

    let mut res_keep = BTreeMap::new();
    res_keep.insert(cid.clone(), ConflictResolutionStrategy::KeepCurrent);
    let (m_keep, r_keep) =
        apply_three_way_merge(&base, &current, &incoming, &plan, &res_keep).expect("keep");
    assert_eq!(m_keep.tracks.get(&tids[0]).expect("t0").gain_db.get(), -2.0);
    assert_eq!(m_keep.tracks.get(&tids[1]).expect("t1").pan.get(), 0.4);
    assert_eq!(r_keep.resolved_keep_current, 1);

    let mut res_take = BTreeMap::new();
    res_take.insert(cid.clone(), ConflictResolutionStrategy::TakeIncoming);
    let (m_take, r_take) =
        apply_three_way_merge(&base, &current, &incoming, &plan, &res_take).expect("take");
    assert_eq!(m_take.tracks.get(&tids[0]).expect("t0").gain_db.get(), 1.5);
    assert_eq!(r_take.resolved_take_incoming, 1);

    let mut res_coexist = BTreeMap::new();
    res_coexist.insert(cid, ConflictResolutionStrategy::CoexistNewTrack);
    let (m_coexist, r_coexist) =
        apply_three_way_merge(&base, &current, &incoming, &plan, &res_coexist).expect("coexist");
    assert_eq!(m_coexist.tracks.len(), 3);
    assert_eq!(r_coexist.resolved_coexist_new_track, 1);
    assert_eq!(r_coexist.created_coexist_track_ids.len(), 1);
}

#[test]
fn review_annotations_lifecycle_export_and_persistence() {
    let mut project = make_sample_project(1);
    let tid = *project.tracks.keys().next().expect("t0");
    let mut doc = SessionReviewDocument::new();

    let id1 = doc
        .add_annotation(NewReviewAnnotation {
            author_name: "混音师".to_string(),
            anchor_tick: Tick::new(1920),
            end_tick: Some(Tick::new(3840)),
            bar_beat_label: "2.1.000".to_string(),
            timecode_ms: 2000,
            track_id: Some(tid),
            alternative_label: Some("电台缩混版".to_string()),
            category: ReviewCategory::Vocal,
            body_text: "副歌人声可再提亮 1.5 dB".to_string(),
            tags: BTreeSet::new(),
        })
        .expect("a1");

    let id2 = doc
        .add_annotation(NewReviewAnnotation {
            author_name: "制作人".to_string(),
            anchor_tick: Tick::new(0),
            end_tick: None,
            bar_beat_label: "1.1.000".to_string(),
            timecode_ms: 0,
            track_id: None,
            alternative_label: None,
            category: ReviewCategory::MixBalance,
            body_text: "前奏低频偏厚".to_string(),
            tags: BTreeSet::new(),
        })
        .expect("a2");

    doc.transition_status(id1, ReviewStatus::InProgress)
        .expect("inprog");
    doc.transition_status(id1, ReviewStatus::Resolved)
        .expect("resolved");
    doc.transition_status(id2, ReviewStatus::InProgress)
        .expect("inprog2");

    let summary = doc.progress_summary();
    assert_eq!(summary.total_count, 2);
    assert_eq!(summary.resolved_count, 1);
    assert_eq!(summary.in_progress_count, 1);
    assert_eq!(summary.completion_percent_milli, 50_000);

    let filtered = doc.filter_annotations(&ReviewFilterQuery {
        status: Some(ReviewStatus::Resolved),
        category: Some(ReviewCategory::Vocal),
        track_id: Some(tid),
    });
    assert_eq!(filtered.len(), 1);

    let md1 = doc.export_checklist_markdown_zh("测试母带");
    let md2 = doc.export_checklist_markdown_zh("测试母带");
    assert_eq!(md1, md2);
    assert!(md1.contains("副歌人声可再提亮 1.5 dB"));

    let json1 = doc.export_checklist_json().expect("json");
    let json2 = doc.export_checklist_json().expect("json2");
    assert_eq!(json1, json2);

    save_session_review(&mut project, &doc).expect("save");
    let loaded = load_session_review(&project).expect("load").expect("some");
    assert_eq!(loaded, doc);

    if let Some(raw) = project.extra_fields.get_mut(SESSION_REVIEW_EXTENSION_KEY)
        && let Some(obj) = raw.as_object_mut()
    {
        obj.insert("fnv1a_64".to_string(), serde_json::json!(42_u64));
    }
    assert!(matches!(
        load_session_review(&project),
        Err(SessionMergeReviewError::IntegrityMismatch(_))
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/session_merge_review");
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
