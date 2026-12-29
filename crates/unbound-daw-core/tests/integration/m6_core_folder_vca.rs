use std::collections::BTreeMap;

use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::automation::{
    AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget,
};
use unbound_daw_core::folder_vca::{
    FOLDER_VCA_EXTENSION_KEY, FolderMember, FolderSummaryClipKind, FolderVcaCommand,
    FolderVcaError, FolderVcaHistory, ProjectFolderVcaState, TrackFolder, TrackFolderId,
    VcaAutomationLane, VcaAutomationPoint, apply_folder_vca_command,
    collect_folder_descendant_tracks, compute_folder_summary_overview, db_to_linear,
    evaluate_effective_track_vca, load_project_folder_vca, validate_folder_dag,
};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, ClipId, PatchNodeId, TrackId};
use unbound_daw_core::model::{BusTarget, GainDb, MidiClip, Pan, Project, Track};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, PortDirection,
    PortKind, PortName, PortSpec, StaticNodeRegistry,
};
use unbound_daw_core::persistence::{decode_json, encode_json};
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::timebase::{BpmMilli, Tick, TickDuration, TimeSignature, Timebase};

fn test_registry() -> StaticNodeRegistry {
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

fn pass_patch(node_id: PatchNodeId) -> PatchGraph {
    PatchGraph::new(PatchNode {
        id: node_id,
        kind: NodeKindId::new("audio.pass").expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn make_test_project() -> (Project, TrackId, TrackId, TrackId) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, unbound_daw_core::timebase::BeatUnit::Quarter).expect("ts"),
    );
    let mut project = Project::new(NonEmptyString::new("编组工程").expect("name"), timebase);

    let mut add_track = |name: &str, gain_db: f64, color_index: u8| -> TrackId {
        let id = project.id_allocator.allocate_track().expect("track id");
        let node_id = project.id_allocator.allocate_patch_node().expect("node id");
        project.tracks.insert(
            id,
            Track {
                id,
                name: NonEmptyString::new(name).expect("track name"),
                mute: false,
                solo: false,
                gain_db: GainDb::new(gain_db).expect("gain"),
                pan: Pan::new(0.0).expect("pan"),
                color_index,
                output_target: BusTarget::Master,
                sends: BTreeMap::new(),
                record_arm: Default::default(),
                patch: pass_patch(node_id),
                clips: BTreeMap::new(),
                audio_clips: BTreeMap::new(),
                freeze_state: Default::default(),
                extra_fields: BTreeMap::new(),
            },
        );
        id
    };

    let t1 = add_track("底鼓", -3.0, 1);
    let t2 = add_track("军鼓", -6.0, 4);
    let t3 = add_track("贝斯", 0.0, 7);
    (project, t1, t2, t3)
}

fn add_midi_clip(project: &mut Project, track_id: TrackId, start: u64, dur: u64) -> ClipId {
    let cid = project.id_allocator.allocate_clip().expect("clip id");
    let track = project.tracks.get_mut(&track_id).expect("track");
    track.clips.insert(
        cid,
        MidiClip {
            id: cid,
            name: NonEmptyString::new("乐段").expect("clip name"),
            start: Tick::new(start),
            duration: TickDuration::new(dur).expect("dur"),
            notes: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );
    cid
}

fn add_audio_clip(project: &mut Project, track_id: TrackId, start: u64, dur: u64) -> AudioClipId {
    let asset_id: AudioAssetId = project.id_allocator.allocate_audio_asset().expect("asset");
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("人声素材").expect("asset name"),
            relative_path: "audio/take.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 96_000,
            content_fnv1a_64: 0x1234_5678,
            extra_fields: BTreeMap::new(),
        },
    );
    let cid = project.id_allocator.allocate_audio_clip().expect("aclip");
    let track = project.tracks.get_mut(&track_id).expect("track");
    track.audio_clips.insert(
        cid,
        AudioClip {
            id: cid,
            asset_id,
            name: NonEmptyString::new("音频片").expect("aclip name"),
            start: Tick::new(start),
            duration: TickDuration::new(dur).expect("dur"),
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).expect("gain"),
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: AudioStretchMode::Off,
            stretch_ratio_milli: StretchRatioMilli::UNITY,
            source_bpm_milli: None,
            extra_fields: BTreeMap::new(),
        },
    );
    cid
}

#[test]
fn folder_dag_rejects_cycles_and_duplicate_track_ownership() {
    let (mut project, t1, t2, _t3) = make_test_project();
    let mut history = FolderVcaHistory::new();

    let rec_a = history
        .apply(
            &mut project,
            &FolderVcaCommand::CreateFolder {
                name: NonEmptyString::new("鼓组总文件夹").expect("name"),
                color_index: 2,
                parent_folder_id: None,
                members: vec![FolderMember::Track(t1)],
            },
        )
        .expect("create folder A");
    let folder_a = rec_a.created_folder_id.expect("id A");

    let rec_b = history
        .apply(
            &mut project,
            &FolderVcaCommand::CreateFolder {
                name: NonEmptyString::new("子鼓组").expect("name"),
                color_index: 3,
                parent_folder_id: Some(folder_a),
                members: vec![FolderMember::Track(t2)],
            },
        )
        .expect("create folder B");
    let folder_b = rec_b.created_folder_id.expect("id B");

    let rec_c = history
        .apply(
            &mut project,
            &FolderVcaCommand::CreateFolder {
                name: NonEmptyString::new("深层子夹").expect("name"),
                color_index: 4,
                parent_folder_id: Some(folder_b),
                members: vec![],
            },
        )
        .expect("create folder C");
    let folder_c = rec_c.created_folder_id.expect("id C");

    let rev_before = project.revision;
    let cycle_err = history
        .apply(
            &mut project,
            &FolderVcaCommand::MoveFolder {
                folder_id: folder_a,
                new_parent_id: Some(folder_c),
            },
        )
        .expect_err("moving ancestor into descendant must fail with cycle");
    assert!(matches!(
        cycle_err,
        FolderVcaError::FolderCycleDetected { .. }
    ));
    assert_eq!(project.revision, rev_before);

    let self_err = history
        .apply(
            &mut project,
            &FolderVcaCommand::MoveFolder {
                folder_id: folder_b,
                new_parent_id: Some(folder_b),
            },
        )
        .expect_err("self-parenting must fail");
    assert!(matches!(
        self_err,
        FolderVcaError::FolderCycleDetected { .. }
    ));

    let dup_track_err = history
        .apply(
            &mut project,
            &FolderVcaCommand::AddFolderMember {
                folder_id: folder_c,
                member: FolderMember::Track(t1),
            },
        )
        .expect_err("track cannot belong to two folders");
    assert!(matches!(
        dup_track_err,
        FolderVcaError::TrackAlreadyInFolder { .. }
    ));

    let mut manual_cycle = BTreeMap::new();
    manual_cycle.insert(
        TrackFolderId::new(1),
        TrackFolder {
            id: TrackFolderId::new(1),
            name: NonEmptyString::new("F1").expect("n"),
            color_index: 0,
            collapsed: false,
            parent_folder_id: Some(TrackFolderId::new(2)),
            members: vec![FolderMember::Folder(TrackFolderId::new(2))],
            extra_fields: BTreeMap::new(),
        },
    );
    manual_cycle.insert(
        TrackFolderId::new(2),
        TrackFolder {
            id: TrackFolderId::new(2),
            name: NonEmptyString::new("F2").expect("n"),
            color_index: 1,
            collapsed: false,
            parent_folder_id: Some(TrackFolderId::new(1)),
            members: vec![FolderMember::Folder(TrackFolderId::new(1))],
            extra_fields: BTreeMap::new(),
        },
    );
    assert!(matches!(
        validate_folder_dag(&manual_cycle),
        Err(FolderVcaError::FolderCycleDetected { .. })
    ));
}

#[test]
fn collapsed_folder_summary_merges_overlapping_midi_and_audio_clips_across_nested_folders() {
    let (mut project, t1, t2, t3) = make_test_project();
    add_midi_clip(&mut project, t1, 0, 960);
    add_audio_clip(&mut project, t2, 480, 960);
    add_midi_clip(&mut project, t2, 1440, 480);
    add_midi_clip(&mut project, t3, 3000, 960);

    let rec_root = apply_folder_vca_command(
        &mut project,
        &FolderVcaCommand::CreateFolder {
            name: NonEmptyString::new("节奏声部").expect("n"),
            color_index: 1,
            parent_folder_id: None,
            members: vec![FolderMember::Track(t1)],
        },
    )
    .expect("root folder");
    let root_id = rec_root.created_folder_id.expect("root id");

    apply_folder_vca_command(
        &mut project,
        &FolderVcaCommand::CreateFolder {
            name: NonEmptyString::new("子层打击乐").expect("n"),
            color_index: 4,
            parent_folder_id: Some(root_id),
            members: vec![FolderMember::Track(t2), FolderMember::Track(t3)],
        },
    )
    .expect("child folder");

    let state = load_project_folder_vca(&project).expect("load state");
    let descendants = collect_folder_descendant_tracks(&state, root_id).expect("descendants");
    assert_eq!(descendants, vec![t1, t2, t3]);

    let overview = compute_folder_summary_overview(&project, &state, root_id).expect("overview");
    assert_eq!(overview.total_clip_count, 4);
    assert_eq!(overview.segments.len(), 2);

    let first = &overview.segments[0];
    assert_eq!(first.start_tick, Tick::new(0));
    assert_eq!(first.end_tick, Tick::new(1920));
    assert_eq!(first.clip_count, 3);
    assert_eq!(first.color_indices, vec![1, 4]);
    assert_eq!(first.kind, FolderSummaryClipKind::Mixed);

    let second = &overview.segments[1];
    assert_eq!(second.start_tick, Tick::new(3000));
    assert_eq!(second.end_tick, Tick::new(3960));
    assert_eq!(second.clip_count, 1);
    assert_eq!(second.color_indices, vec![7]);
    assert_eq!(second.kind, FolderSummaryClipKind::Midi);
}

#[test]
fn multi_vca_stacking_automation_and_baking_roundtrip_with_undo_redo() {
    let (mut project, t1, t2, _t3) = make_test_project();
    let mut history = FolderVcaHistory::new();

    let vca_a = history
        .apply(
            &mut project,
            &FolderVcaCommand::CreateVcaGroup {
                name: NonEmptyString::new("鼓组 VCA").expect("n"),
                color_index: 2,
                master_gain_db: GainDb::new(-6.0).expect("g"),
                member_track_ids: vec![t1, t2],
            },
        )
        .expect("vca A")
        .created_vca_id
        .expect("id A");

    let vca_b = history
        .apply(
            &mut project,
            &FolderVcaCommand::CreateVcaGroup {
                name: NonEmptyString::new("全曲总线 VCA").expect("n"),
                color_index: 5,
                master_gain_db: GainDb::new(-3.0).expect("g"),
                member_track_ids: vec![t1],
            },
        )
        .expect("vca B")
        .created_vca_id
        .expect("id B");

    let state = load_project_folder_vca(&project).expect("load");
    let eval_t1 = evaluate_effective_track_vca(&project, &state, t1, Tick::ZERO).expect("eval t1");
    assert!((eval_t1.track_base_gain_db - (-3.0)).abs() < 1e-9);
    assert!((eval_t1.vca_offset_db - (-9.0)).abs() < 1e-9);
    assert!((eval_t1.effective_gain_db - (-12.0)).abs() < 1e-9);
    let expected_linear = db_to_linear(-3.0) * db_to_linear(-6.0) * db_to_linear(-3.0);
    assert!((eval_t1.effective_linear_gain - expected_linear).abs() < 1e-9);
    assert_eq!(eval_t1.contributing_vca_ids, vec![vca_a, vca_b]);

    history
        .apply(
            &mut project,
            &FolderVcaCommand::SetVcaMute {
                vca_id: vca_a,
                muted: true,
            },
        )
        .expect("mute vca A");
    let state_muted = load_project_folder_vca(&project).expect("load muted");
    let eval_muted =
        evaluate_effective_track_vca(&project, &state_muted, t1, Tick::ZERO).expect("eval muted");
    assert!(eval_muted.muted_by_vca);
    assert!(!eval_muted.audible);
    assert_eq!(eval_muted.effective_linear_gain, 0.0);

    history.undo(&mut project).expect("undo mute");

    let vca_lane = VcaAutomationLane {
        enabled: true,
        points: vec![
            VcaAutomationPoint {
                tick: Tick::new(0),
                gain_db: GainDb::new(0.0).expect("g0"),
                curve: AutomationCurve::Linear,
            },
            VcaAutomationPoint {
                tick: Tick::new(960),
                gain_db: GainDb::new(-12.0).expect("g1"),
                curve: AutomationCurve::Linear,
            },
        ],
        extra_fields: BTreeMap::new(),
    };
    history
        .apply(
            &mut project,
            &FolderVcaCommand::SetVcaAutomationLane {
                vca_id: vca_a,
                lane: Some(vca_lane),
            },
        )
        .expect("set vca automation");

    let state_auto = load_project_folder_vca(&project).expect("load auto");
    let eval_mid = evaluate_effective_track_vca(&project, &state_auto, t1, Tick::new(480))
        .expect("eval midpoint");
    assert!((eval_mid.vca_offset_db - (-9.0)).abs() < 1e-6);
    assert!((eval_mid.effective_gain_db - (-12.0)).abs() < 1e-6);

    let snapshot_before_bake = project.clone();
    history
        .apply(
            &mut project,
            &FolderVcaCommand::BakeVcaAutomationToMembers {
                vca_id: vca_a,
                reset_vca_after_bake: true,
            },
        )
        .expect("bake vca automation");

    let state_after_bake = load_project_folder_vca(&project).expect("load after bake");
    let vca_a_after = state_after_bake.vca_groups.get(&vca_a).expect("vca A");
    assert_eq!(vca_a_after.master_gain_db.get(), 0.0);
    assert!(vca_a_after.automation_lane.is_none());

    let eval_mid_after_bake =
        evaluate_effective_track_vca(&project, &state_after_bake, t1, Tick::new(480))
            .expect("eval midpoint after bake");
    assert!((eval_mid_after_bake.effective_gain_db - eval_mid.effective_gain_db).abs() < 1e-6);

    let t1_lane = project
        .automation_lanes
        .values()
        .find(|l| l.target == AutomationTarget::TrackGainDb { track_id: t1 })
        .expect("baked lane created on t1");
    assert_eq!(t1_lane.points.len(), 2);

    history.undo(&mut project).expect("undo bake");
    assert_eq!(project, snapshot_before_bake);

    history.redo(&mut project).expect("redo bake");
    let state_redone = load_project_folder_vca(&project).expect("load redone");
    assert!(
        state_redone
            .vca_groups
            .get(&vca_a)
            .expect("vca A")
            .automation_lane
            .is_none()
    );
}

#[test]
fn schema_v1_forward_and_backward_compatibility_roundtrip() {
    let (mut project, t1, t2, _t3) = make_test_project();
    let legacy_json = encode_json(&project).expect("encode legacy");
    assert!(!legacy_json.contains(FOLDER_VCA_EXTENSION_KEY));

    let reg = test_registry();
    let decoded_legacy = decode_json(&legacy_json, &reg).expect("decode legacy");
    let empty_state = load_project_folder_vca(&decoded_legacy.project).expect("load empty");
    assert_eq!(empty_state, ProjectFolderVcaState::default());
    assert!(empty_state.is_empty());

    let lane_id = project
        .id_allocator
        .allocate_automation_lane()
        .expect("lane id");
    let pt_id = project
        .id_allocator
        .allocate_automation_point()
        .expect("pt id");
    let mut points = BTreeMap::new();
    points.insert(
        pt_id,
        AutomationPoint {
            id: pt_id,
            tick: Tick::ZERO,
            value: FiniteF64::new(-2.0).expect("v"),
            curve: AutomationCurve::Linear,
            extra_fields: BTreeMap::new(),
        },
    );
    project.automation_lanes.insert(
        lane_id,
        AutomationLane {
            id: lane_id,
            target: AutomationTarget::TrackGainDb { track_id: t1 },
            enabled: true,
            points,
            extra_fields: BTreeMap::new(),
        },
    );

    apply_folder_vca_command(
        &mut project,
        &FolderVcaCommand::CreateFolder {
            name: NonEmptyString::new("人声夹").expect("n"),
            color_index: 6,
            parent_folder_id: None,
            members: vec![FolderMember::Track(t1)],
        },
    )
    .expect("create folder");
    apply_folder_vca_command(
        &mut project,
        &FolderVcaCommand::CreateVcaGroup {
            name: NonEmptyString::new("人声 VCA").expect("n"),
            color_index: 6,
            master_gain_db: GainDb::new(-4.5).expect("g"),
            member_track_ids: vec![t1, t2],
        },
    )
    .expect("create vca");

    let encoded = encode_json(&project).expect("encode with folder_vca_v1");
    assert!(encoded.contains(FOLDER_VCA_EXTENSION_KEY));
    let decoded = decode_json(&encoded, &reg).expect("decode with folder_vca_v1");
    let reloaded = load_project_folder_vca(&decoded.project).expect("reload");
    assert_eq!(reloaded.folders.len(), 1);
    assert_eq!(reloaded.vca_groups.len(), 1);
}
