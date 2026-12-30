use std::collections::BTreeMap;

use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::freeze::TrackFreezeState;
use unbound_daw_core::id::{ClipId, TrackId, TransactionId};
use unbound_daw_core::midi_record::TrackRecordArm;
use unbound_daw_core::model::{BusTarget, GainDb, Pan, Project, Track};
use unbound_daw_core::patch::{
    NodeKindId, NodeRegistry, NodeSpec, NonEmptyString, PatchGraph, PatchNode,
};
use unbound_daw_core::session_arrangement_bridge::{
    ArrangementBakeOptions, CapturedEventKind, CapturedPerformanceEvent, LiveCaptureStream,
    apply_arrangement_bake_plan, build_arrangement_bake_plan, rollback_arrangement_bake,
};
use unbound_daw_core::session_launcher::{
    ClipSlot as LegacyClipSlot, LaunchQuantize as LegacyLaunchQuantize, SceneId as LegacySceneId,
    SessionDocument as LegacySessionDocument, SessionScene as LegacySessionScene,
    SlotClipRef as LegacySlotClipRef, SlotClipSource as LegacySlotClipSource,
    save_session_document,
};
use unbound_daw_core::session_launcher_model::{
    LIVE_SESSION_EXTENSION_KEY, LaunchQuantizeGrid, SessionMatrixModel,
};
use unbound_daw_core::session_studio_bridge::{
    SessionStudioPersistenceHealth, build_slot_catalog_from_matrix,
    load_project_live_session_model_or_fallback, save_project_live_session_model,
    showcase_live_session_matrix_model, showcase_live_setlist,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn project_with_tracks(count: u64) -> Project {
    let name = NonEmptyString::new("现场发射总装工程").expect("project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    let mut project = Project::new(name, tb);
    for i in 1..=count {
        let track_id = TrackId::new(i);
        let out_id = project
            .id_allocator
            .allocate_patch_node()
            .expect("alloc node");
        let patch = PatchGraph::new(PatchNode {
            id: out_id,
            kind: NodeKindId::new("audio.out").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        });
        let track = Track {
            id: track_id,
            name: NonEmptyString::new(format!("轨道 {i}")).expect("track name"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: (i % 12) as u8,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch,
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        };
        project.tracks.insert(track_id, track);
    }
    project
}

#[test]
fn persistence_roundtrip_and_tamper_fallback() {
    let mut project = project_with_tracks(8);
    let showcase = showcase_live_session_matrix_model();
    save_project_live_session_model(&mut project, &showcase).expect("save session model");

    let loaded = load_project_live_session_model_or_fallback(&project);
    assert_eq!(loaded.health, SessionStudioPersistenceHealth::PresentValid);
    assert_eq!(loaded.model, showcase);

    project.extra_fields.insert(
        LIVE_SESSION_EXTENSION_KEY.to_owned(),
        serde_json::json!({"schema_version": 1, "checksum_fnv1a": 42}),
    );
    let tampered = load_project_live_session_model_or_fallback(&project);
    assert!(matches!(
        tampered.health,
        SessionStudioPersistenceHealth::TamperedOrCorrupted { .. }
    ));
}

#[test]
fn legacy_m6_session_launcher_migrates_read_only() {
    let mut project = project_with_tracks(2);
    let mut legacy = LegacySessionDocument {
        global_quantize: LegacyLaunchQuantize::Bar2,
        ..LegacySessionDocument::default()
    };
    let scene_id = LegacySceneId::new(10);
    legacy.scenes.push(LegacySessionScene {
        id: scene_id,
        name: NonEmptyString::new("旧版主歌场景").expect("non empty"),
        color_index: 2,
        bpm_override: Some(125.0),
        time_signature_override: None,
        extra_fields: std::collections::BTreeMap::new(),
    });
    let mut slot = LegacyClipSlot::empty(TrackId::new(1), scene_id);
    slot.clip = Some(LegacySlotClipRef {
        source: LegacySlotClipSource::Midi {
            clip_id: ClipId::new(901),
        },
        name: NonEmptyString::new("鼓组循环").expect("non empty"),
        start_offset_ticks: 0,
        length_ticks: TickDuration::new(PPQ * 4).expect("dur"),
        loop_enabled: true,
        loop_start_ticks: 0,
        loop_length_ticks: TickDuration::new(PPQ * 4).expect("dur"),
        extra_fields: std::collections::BTreeMap::new(),
    });
    legacy.slots.push(slot);
    save_session_document(&mut project, &legacy).expect("save legacy");

    let outcome = load_project_live_session_model_or_fallback(&project);
    assert_eq!(
        outcome.health,
        SessionStudioPersistenceHealth::MigratedFromLegacy
    );
    assert_eq!(outcome.model.global_quantize, LaunchQuantizeGrid::Bar2);
    assert_eq!(outcome.model.scenes.len(), 1);
    assert!(outcome.model.slot(TrackId::new(1), 0).is_some());
    assert!(project.extra_fields.contains_key("session_launcher_v1"));
    assert!(
        !project
            .extra_fields
            .contains_key(LIVE_SESSION_EXTENSION_KEY)
    );
}

#[test]
fn transaction_bus_commit_undo_redo_and_invalid_rejection() {
    let project = project_with_tracks(0);
    let reg = EmptyRegistry;
    let history = HistoryConfig::new(16).expect("history config");
    let mut bus = TransactionBus::new(project, history, &reg).expect("bus");
    let showcase = showcase_live_session_matrix_model();

    let tx1 = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("设置现场发射矩阵").expect("label"),
        commands: vec![Command::SetLiveSessionMatrixState {
            state: Some(Box::new(showcase.clone())),
        }],
    };
    let _ = bus.dispatch(tx1, &reg).expect("commit live session state");

    let after_commit = load_project_live_session_model_or_fallback(&bus.snapshot());
    assert_eq!(
        after_commit.health,
        SessionStudioPersistenceHealth::PresentValid
    );
    assert_eq!(after_commit.model, showcase);

    let _ = bus.undo().expect("undo live session state");
    let after_undo = load_project_live_session_model_or_fallback(&bus.snapshot());
    assert_eq!(after_undo.health, SessionStudioPersistenceHealth::Missing);

    let _ = bus.redo().expect("redo live session state");
    let after_redo = load_project_live_session_model_or_fallback(&bus.snapshot());
    assert_eq!(
        after_redo.health,
        SessionStudioPersistenceHealth::PresentValid
    );

    let mut invalid = SessionMatrixModel::new(1, LaunchQuantizeGrid::Bar1).expect("new");
    invalid.global_quantize = LaunchQuantizeGrid::Global;
    let tx_bad = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Human,
        label: NonEmptyString::new("非法全局量化").expect("label"),
        commands: vec![Command::SetLiveSessionMatrixState {
            state: Some(Box::new(invalid)),
        }],
    };
    let err = bus
        .dispatch(tx_bad, &reg)
        .expect_err("must reject invalid session state");
    assert!(matches!(err, BusError::InvalidLiveSessionState(_)));
}

#[test]
fn arrangement_bake_rollback_and_setlist_snapshots() {
    let mut project = project_with_tracks(8);
    let showcase = showcase_live_session_matrix_model();
    let setlist = showcase_live_setlist(&project, &showcase).expect("showcase setlist");
    assert_eq!(setlist.entries.len(), 3);
    assert_eq!(setlist.snapshots.len(), 2);

    let catalog = build_slot_catalog_from_matrix(&showcase);
    let mut stream = LiveCaptureStream::new(
        SampleRate::new(48_000).expect("sr"),
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
    );
    stream.events.push(CapturedPerformanceEvent {
        sequence: 1,
        tick: Tick::ZERO,
        sample_frame: SampleFrame::ZERO,
        kind: CapturedEventKind::SlotLaunch {
            track_id: TrackId::new(1),
            scene_index: 0,
            legato: false,
            source_offset_ticks: 0,
            source_offset_frames: 0,
        },
    });
    stream.events.push(CapturedPerformanceEvent {
        sequence: 2,
        tick: Tick::new(PPQ * 4),
        sample_frame: SampleFrame::new(92_903),
        kind: CapturedEventKind::SlotStop {
            track_id: TrackId::new(1),
        },
    });
    stream.capture_end_tick = Some(Tick::new(PPQ * 4));

    let plan = build_arrangement_bake_plan(&stream, &catalog, &ArrangementBakeOptions::default())
        .expect("bake plan");
    assert!(!plan.clips.is_empty());

    let before_clips = project
        .tracks
        .get(&TrackId::new(1))
        .expect("t1")
        .clips
        .len();
    let receipt = apply_arrangement_bake_plan(&mut project, &plan).expect("apply bake");
    let baked_clips = project
        .tracks
        .get(&TrackId::new(1))
        .expect("t1")
        .clips
        .len();
    assert!(baked_clips > before_clips);

    rollback_arrangement_bake(&mut project, &receipt).expect("rollback bake");
    let restored_clips = project
        .tracks
        .get(&TrackId::new(1))
        .expect("t1")
        .clips
        .len();
    assert_eq!(restored_clips, before_clips);
}
