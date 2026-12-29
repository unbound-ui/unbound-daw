use std::collections::BTreeMap;

use unbound_daw_core::audio_clip::{AudioAssetRef, AudioFadeCurve};
use unbound_daw_core::comping::{
    CompingCommand, CompingError, CompingHistory, CycleRecordingInput, CycleTakeRecorder,
    DEFAULT_MICRO_CROSSFADE_MS, MULTI_TAKE_COMPING_EXTENSION_KEY, TakeLaneGroupId, TakeLaneId,
    apply_comping_command, load_project_comping, redo_comping_record, store_project_comping,
    swipe_select_on_group, undo_comping_record, validate_take_lane_group,
};
use unbound_daw_core::freeze::TrackFreezeState;
use unbound_daw_core::id::{AudioAssetId, PatchNodeId, TrackId};
use unbound_daw_core::midi_record::TrackRecordArm;
use unbound_daw_core::model::{BusTarget, GainDb, Pan, Project, Track};
use unbound_daw_core::patch::{
    NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, PortDirection, PortKind, PortName,
    PortSpec, StaticNodeRegistry,
};
use unbound_daw_core::persistence::{decode_json, encode_json};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, PPQ, TimeSignature, Timebase};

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

fn make_test_project() -> (Project, TrackId, AudioAssetId) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    let mut project = Project::new(NonEmptyString::new("选轨测试工程").expect("name"), timebase);
    let track_id = project.id_allocator.allocate_track().expect("track id");
    let asset_id = project
        .id_allocator
        .allocate_audio_asset()
        .expect("asset id");
    let node_id = project
        .id_allocator
        .allocate_patch_node()
        .unwrap_or(PatchNodeId::new(900));
    let track = Track {
        id: track_id,
        name: NonEmptyString::new("主唱轨").expect("track name"),
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).expect("gain"),
        pan: Pan::new(0.0).expect("pan"),
        color_index: 0,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: TrackRecordArm::default(),
        patch: PatchGraph::new(PatchNode {
            id: node_id,
            kind: NodeKindId::new("audio.pass").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        }),
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        freeze_state: TrackFreezeState::default(),
        extra_fields: BTreeMap::new(),
    };
    project.tracks.insert(track_id, track);
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("主唱循环录音").expect("asset name"),
            relative_path: "audio/vocal_cycle.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 48_000 * 16,
            content_fnv1a_64: 0xABCD_1234_5678_90EF,
            extra_fields: BTreeMap::new(),
        },
    );
    (project, track_id, asset_id)
}

#[test]
fn cycle_recorder_splits_multiple_cycles_and_selects_latest_complete_take() {
    let (_project, track_id, asset_id) = make_test_project();
    let cycle_len = PPQ * 4;
    let mut recorder = CycleTakeRecorder::with_default_crossfade(
        TakeLaneGroupId::new(100),
        track_id,
        NonEmptyString::new("主唱循环组").expect("name"),
        PPQ * 4,
        PPQ * 8,
        10,
    )
    .expect("recorder");

    let input = CycleRecordingInput {
        asset_id,
        total_recorded_ticks: cycle_len * 3 + cycle_len / 2,
        total_recorded_frames: 96_000 * 3 + 48_000,
        sample_rate_hz: 48_000,
        bpm_milli: 120_000,
        base_source_offset_frames: 0,
    };
    let group = recorder
        .split_recording_into_group(&input)
        .expect("split group");

    assert_eq!(group.lanes.len(), 4);
    assert_eq!(group.lanes[0].take_number, 1);
    assert!(group.lanes[0].complete);
    assert_eq!(group.lanes[1].take_number, 2);
    assert!(group.lanes[1].complete);
    assert_eq!(group.lanes[2].take_number, 3);
    assert!(group.lanes[2].complete);
    assert_eq!(group.lanes[3].take_number, 4);
    assert!(!group.lanes[3].complete);

    assert_eq!(group.comp_regions.len(), 1);
    assert_eq!(group.comp_regions[0].take_id, group.lanes[2].id);
    assert_eq!(group.comp_regions[0].start_tick, PPQ * 4);
    assert_eq!(group.comp_regions[0].end_tick, PPQ * 8);
    assert!(group.seams.is_empty());
    validate_take_lane_group(&group).expect("valid group");
}

#[test]
fn swipe_comping_handles_complex_overlapping_splits_coalescing_and_seams() {
    let (_project, track_id, asset_id) = make_test_project();
    let cycle_len = PPQ * 4;
    let mut recorder = CycleTakeRecorder::new(
        TakeLaneGroupId::new(200),
        track_id,
        NonEmptyString::new("吉他循环组").expect("name"),
        0,
        cycle_len,
        1,
        DEFAULT_MICRO_CROSSFADE_MS,
    )
    .expect("recorder");

    let mut group = recorder
        .split_recording_into_group(&CycleRecordingInput {
            asset_id,
            total_recorded_ticks: cycle_len * 3,
            total_recorded_frames: 96_000 * 3,
            sample_rate_hz: 48_000,
            bpm_milli: 120_000,
            base_source_offset_frames: 0,
        })
        .expect("group");

    let t1 = group.lanes[0].id;
    let t2 = group.lanes[1].id;
    let t3 = group.lanes[2].id;

    swipe_select_on_group(&mut group, t1, PPQ, PPQ * 3, 120_000).expect("middle split");
    assert_eq!(group.comp_regions.len(), 3);
    assert_eq!(
        (
            group.comp_regions[0].take_id,
            group.comp_regions[0].start_tick,
            group.comp_regions[0].end_tick
        ),
        (t3, 0, PPQ)
    );
    assert_eq!(
        (
            group.comp_regions[1].take_id,
            group.comp_regions[1].start_tick,
            group.comp_regions[1].end_tick
        ),
        (t1, PPQ, PPQ * 3)
    );
    assert_eq!(
        (
            group.comp_regions[2].take_id,
            group.comp_regions[2].start_tick,
            group.comp_regions[2].end_tick
        ),
        (t3, PPQ * 3, PPQ * 4)
    );
    assert_eq!(group.seams.len(), 2);
    assert_eq!(group.seams[0].seam_tick, PPQ);
    assert_eq!(group.seams[0].from_take_id, t3);
    assert_eq!(group.seams[0].to_take_id, t1);
    assert_eq!(group.seams[0].curve, AudioFadeCurve::EqualPower);
    assert!(group.seams[0].start_tick >= group.start_tick);
    assert!(group.seams[0].end_tick <= group.end_tick);
    assert_eq!(group.seams[1].seam_tick, PPQ * 3);

    swipe_select_on_group(&mut group, t2, PPQ * 2, PPQ * 3 + PPQ / 2, 120_000)
        .expect("partial overlap");
    assert_eq!(group.comp_regions.len(), 4);
    for pair in group.comp_regions.windows(2) {
        assert_eq!(pair[0].end_tick, pair[1].start_tick);
        assert_ne!(pair[0].take_id, pair[1].take_id);
    }
    assert_eq!(group.seams.len(), 3);

    swipe_select_on_group(&mut group, t3, 0, PPQ * 2, 120_000).expect("coalesce left");
    assert_eq!(group.comp_regions[0].take_id, t3);
    assert_eq!(group.comp_regions[0].start_tick, 0);
    assert_eq!(group.comp_regions[0].end_tick, PPQ * 2);
    assert_eq!(group.comp_regions.len(), 3);
    assert_eq!(group.seams.len(), 2);
    validate_take_lane_group(&group).expect("valid after complex swipes");
}

#[test]
fn flatten_comp_and_undo_redo_restore_project_and_audio_clips_losslessly() {
    let (mut project, track_id, asset_id) = make_test_project();
    let cycle_len = PPQ * 4;
    let group_id = TakeLaneGroupId::new(300);
    let mut recorder = CycleTakeRecorder::with_default_crossfade(
        group_id,
        track_id,
        NonEmptyString::new("人声主轨选轨").expect("name"),
        0,
        cycle_len,
        1,
    )
    .expect("recorder");

    let group = recorder
        .split_recording_into_group(&CycleRecordingInput {
            asset_id,
            total_recorded_ticks: cycle_len * 3,
            total_recorded_frames: 96_000 * 3,
            sample_rate_hz: 48_000,
            bpm_milli: 120_000,
            base_source_offset_frames: 0,
        })
        .expect("group");
    let t1 = group.lanes[0].id;

    let mut history = CompingHistory::default();

    let rec1 = apply_comping_command(&mut project, &CompingCommand::UpsertGroup { group })
        .expect("upsert");
    history.push(rec1);

    let rec2 = apply_comping_command(
        &mut project,
        &CompingCommand::SwipeSelect {
            group_id,
            take_id: t1,
            start_tick: 0,
            end_tick: PPQ * 2,
            bpm_milli: 120_000,
        },
    )
    .expect("swipe");
    history.push(rec2);

    let rec3 = apply_comping_command(
        &mut project,
        &CompingCommand::FlattenComp {
            group_id,
            cleanup_unused_takes: true,
            bpm_milli: 120_000,
        },
    )
    .expect("flatten");
    let flatten_res = rec3.flatten_result.clone().expect("flatten result");
    assert_eq!(flatten_res.clips.len(), 2);
    assert_eq!(flatten_res.created_audio_clip_ids.len(), 2);
    assert_eq!(flatten_res.removed_unused_take_ids.len(), 1);
    assert!(flatten_res.clips[0].fade_out_ticks > 0);
    assert!(flatten_res.clips[1].fade_in_ticks > 0);
    history.push(rec3);

    assert_eq!(project.tracks[&track_id].audio_clips.len(), 2);
    let state_after = load_project_comping(&project).expect("load");
    assert!(state_after.groups[&group_id].flattened);
    assert_eq!(state_after.groups[&group_id].lanes.len(), 2);

    let popped = history.pop_undo().expect("undo flatten");
    undo_comping_record(&mut project, &popped).expect("apply undo");
    history.push_redo(popped);

    assert_eq!(project.tracks[&track_id].audio_clips.len(), 0);
    let state_undone = load_project_comping(&project).expect("load undone");
    assert!(!state_undone.groups[&group_id].flattened);
    assert_eq!(state_undone.groups[&group_id].lanes.len(), 3);

    let redone = history.pop_redo().expect("redo flatten");
    redo_comping_record(&mut project, &redone).expect("apply redo");
    history.push_undo_without_clearing_redo(redone);

    assert_eq!(project.tracks[&track_id].audio_clips.len(), 2);
    let state_redone = load_project_comping(&project).expect("load redone");
    assert!(state_redone.groups[&group_id].flattened);
    assert_eq!(state_redone.groups[&group_id].lanes.len(), 2);
}

#[test]
fn schema_v1_backward_and_forward_compatibility_roundtrip() {
    let (mut project, track_id, asset_id) = make_test_project();
    assert!(
        !project
            .extra_fields
            .contains_key(MULTI_TAKE_COMPING_EXTENSION_KEY)
    );

    let empty_state = load_project_comping(&project).expect("load legacy v1 without key");
    assert!(empty_state.is_empty());

    let group_id = TakeLaneGroupId::new(400);
    let mut recorder = CycleTakeRecorder::with_default_crossfade(
        group_id,
        track_id,
        NonEmptyString::new("兼容性测试组").expect("name"),
        0,
        PPQ * 4,
        1,
    )
    .expect("recorder");
    let group = recorder
        .split_recording_into_group(&CycleRecordingInput {
            asset_id,
            total_recorded_ticks: PPQ * 8,
            total_recorded_frames: 96_000 * 2,
            sample_rate_hz: 48_000,
            bpm_milli: 120_000,
            base_source_offset_frames: 0,
        })
        .expect("group");

    let mut state = load_project_comping(&project).expect("load");
    state.groups.insert(group_id, group.clone());
    store_project_comping(&mut project, &state).expect("store");
    assert!(
        project
            .extra_fields
            .contains_key(MULTI_TAKE_COMPING_EXTENSION_KEY)
    );

    let json = encode_json(&project).expect("encode json");
    let reg = test_registry();
    let outcome = decode_json(&json, &reg).expect("decode json");
    let reloaded = load_project_comping(&outcome.project).expect("reload comping");
    assert_eq!(reloaded.groups.get(&group_id), Some(&group));

    let mut cleared = reloaded;
    cleared.groups.clear();
    store_project_comping(&mut project, &cleared).expect("clear store");
    assert!(
        !project
            .extra_fields
            .contains_key(MULTI_TAKE_COMPING_EXTENSION_KEY)
    );
}

#[test]
fn validation_rejects_invalid_ranges_crossfade_and_unknown_takes() {
    let (mut project, track_id, asset_id) = make_test_project();
    let err = CycleTakeRecorder::with_default_crossfade(
        TakeLaneGroupId::new(500),
        track_id,
        NonEmptyString::new("非法区间").expect("name"),
        PPQ * 4,
        PPQ * 4,
        1,
    )
    .unwrap_err();
    assert!(matches!(err, CompingError::InvalidCycleRange { .. }));

    let group_id = TakeLaneGroupId::new(501);
    let mut recorder = CycleTakeRecorder::with_default_crossfade(
        group_id,
        track_id,
        NonEmptyString::new("校验测试组").expect("name"),
        0,
        PPQ * 4,
        1,
    )
    .expect("recorder");
    let group = recorder
        .split_recording_into_group(&CycleRecordingInput {
            asset_id,
            total_recorded_ticks: PPQ * 4,
            total_recorded_frames: 96_000,
            sample_rate_hz: 48_000,
            bpm_milli: 120_000,
            base_source_offset_frames: 0,
        })
        .expect("group");
    apply_comping_command(&mut project, &CompingCommand::UpsertGroup { group }).expect("upsert");

    let bad_take = apply_comping_command(
        &mut project,
        &CompingCommand::SwipeSelect {
            group_id,
            take_id: TakeLaneId::new(9999),
            start_tick: 0,
            end_tick: PPQ,
            bpm_milli: 120_000,
        },
    )
    .unwrap_err();
    assert!(matches!(bad_take, CompingError::TakeNotFound { .. }));

    let bad_xfade = apply_comping_command(
        &mut project,
        &CompingCommand::SetMicroCrossfadeMs {
            group_id,
            duration_ms: 120.0,
            bpm_milli: 120_000,
        },
    )
    .unwrap_err();
    assert!(matches!(
        bad_xfade,
        CompingError::InvalidMicroCrossfadeMs { .. }
    ));

    let bad_rating = apply_comping_command(
        &mut project,
        &CompingCommand::SetTakeRating {
            group_id,
            take_id: TakeLaneId::new(1),
            rating: 9,
        },
    )
    .unwrap_err();
    assert!(matches!(bad_rating, CompingError::InvalidTakeRating { .. }));
}
