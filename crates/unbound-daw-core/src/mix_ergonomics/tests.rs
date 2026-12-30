use std::collections::{BTreeMap, BTreeSet};

use crate::id::{BusId, TrackId};
use crate::midi_record::TrackRecordArm;
use crate::model::{
    BusKind, BusTarget, GainDb, MAX_TRACK_GAIN_DB, MixerBus, Pan, Project, SendTap, Track,
};
use crate::patch::{FiniteF64, NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    LinkAttributes, MAX_LINK_GROUPS, MixErgonomicsCommand, MixErgonomicsError,
    MixErgonomicsHistory, PanLinkMode, ProjectMixErgonomicsState, RecallScope,
    apply_mix_ergonomics_command, compute_click_free_ramp, compute_loudness_compensation_db,
    load_project_mix_ergonomics, redo_mix_ergonomics, store_project_mix_ergonomics,
    undo_mix_ergonomics,
};

fn make_pass_graph(project: &mut Project) -> PatchGraph {
    let node_id = project
        .id_allocator
        .allocate_patch_node()
        .expect("patch node id");
    PatchGraph::new(PatchNode {
        id: node_id,
        kind: NodeKindId::new("audio.pass").expect("node kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn build_test_project(track_gains: &[f64]) -> (Project, Vec<TrackId>, BusId, BusId) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("time sig"),
    );
    let mut project = Project::new(
        NonEmptyString::new("混音测试工程").expect("project name"),
        timebase,
    );
    let mut track_ids = Vec::with_capacity(track_gains.len());
    for (idx, gain) in track_gains.iter().enumerate() {
        let track_id = project.id_allocator.allocate_track().expect("track id");
        let patch = make_pass_graph(&mut project);
        project.tracks.insert(
            track_id,
            Track {
                id: track_id,
                name: NonEmptyString::new(format!("音轨 {}", idx + 1)).expect("track name"),
                mute: false,
                solo: false,
                gain_db: GainDb::new(*gain).expect("gain"),
                pan: Pan::new(0.0).expect("pan"),
                color_index: (idx % 12) as u8,
                output_target: BusTarget::Master,
                sends: BTreeMap::new(),
                record_arm: TrackRecordArm::default(),
                patch,
                clips: BTreeMap::new(),
                audio_clips: BTreeMap::new(),
                freeze_state: Default::default(),
                extra_fields: BTreeMap::new(),
            },
        );
        track_ids.push(track_id);
    }

    let group_bus = project.id_allocator.allocate_bus().expect("group bus id");
    let group_fx = make_pass_graph(&mut project);
    project.buses.insert(
        group_bus,
        MixerBus {
            id: group_bus,
            name: NonEmptyString::new("鼓组总线").expect("bus name"),
            kind: BusKind::Group,
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("bus gain"),
            pan: Pan::new(0.0).expect("bus pan"),
            output_target: BusTarget::Master,
            fx_chain: group_fx,
            extra_fields: BTreeMap::new(),
        },
    );

    let return_bus = project.id_allocator.allocate_bus().expect("return bus id");
    let return_fx = make_pass_graph(&mut project);
    project.buses.insert(
        return_bus,
        MixerBus {
            id: return_bus,
            name: NonEmptyString::new("板式混响").expect("return bus name"),
            kind: BusKind::Return,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-6.0).expect("return gain"),
            pan: Pan::new(0.0).expect("return pan"),
            output_target: BusTarget::Master,
            fx_chain: return_fx,
            extra_fields: BTreeMap::new(),
        },
    );

    (project, track_ids, group_bus, return_bus)
}

#[test]
fn linked_fader_preserves_relative_db_and_alt_clutch_isolates_target() {
    let initial = [-12.0, -6.0, 0.0, 2.0, -3.0];
    let (mut project, tracks, _, _) = build_test_project(&initial);
    let mut state = ProjectMixErgonomicsState::new_for_project(&project);
    let members: BTreeSet<TrackId> = tracks.iter().copied().collect();

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::CreateLinkGroup {
            name: NonEmptyString::new("鼓组联组").expect("group name"),
            color_index: 2,
            temporary: false,
            attributes: LinkAttributes::all_mix(),
            members,
        },
        None,
    )
    .expect("create link group");

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::BeginLinkedFaderDrag {
            anchor_track_id: tracks[0],
        },
        None,
    )
    .expect("begin drag");

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ApplyLinkedFaderDelta {
            anchor_track_id: tracks[0],
            delta_db: 3.0,
        },
        None,
    )
    .expect("apply +3 dB");

    for (idx, track_id) in tracks.iter().enumerate() {
        let actual = project.tracks[track_id].gain_db.get();
        let expected = initial[idx] + 3.0;
        assert!(
            (actual - expected).abs() < 1e-6,
            "track {idx}: actual={actual}, expected={expected}"
        );
    }

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ApplyLinkedFaderDelta {
            anchor_track_id: tracks[0],
            delta_db: 12.0,
        },
        None,
    )
    .expect("push into ceiling clamp");
    assert!((project.tracks[&tracks[3]].gain_db.get() - MAX_TRACK_GAIN_DB).abs() < 1e-6);

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ApplyLinkedFaderDelta {
            anchor_track_id: tracks[0],
            delta_db: -12.0,
        },
        None,
    )
    .expect("pull back restores uncollapsed offsets");
    for (idx, track_id) in tracks.iter().enumerate() {
        let actual = project.tracks[track_id].gain_db.get();
        let expected = initial[idx] + 3.0;
        assert!(
            (actual - expected).abs() < 1e-6,
            "reverse restore failed on track {idx}: actual={actual}, expected={expected}"
        );
    }

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::EndLinkedFaderDrag,
        None,
    )
    .expect("end drag");

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::SetClutchActive { active: true },
        None,
    )
    .expect("enable clutch");

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ApplyLinkedFaderDelta {
            anchor_track_id: tracks[1],
            delta_db: -4.5,
        },
        None,
    )
    .expect("clutch single-track trim");

    assert!((project.tracks[&tracks[1]].gain_db.get() - (-7.5)).abs() < 1e-6);
    assert!((project.tracks[&tracks[0]].gain_db.get() - (-9.0)).abs() < 1e-6);
    assert!((project.tracks[&tracks[2]].gain_db.get() - 3.0).abs() < 1e-6);
}

#[test]
fn linked_mirrored_pan_mute_solo_record_arm_and_sends() {
    let (mut project, tracks, _, return_bus) = build_test_project(&[-4.0, -4.0]);
    let mut state = ProjectMixErgonomicsState::new_for_project(&project);

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::BatchAddOrUpdateSend {
            track_ids: tracks.clone(),
            target_bus: return_bus,
            gain_db: GainDb::new(-12.0).expect("send gain"),
            tap: SendTap::PostFader,
        },
        None,
    )
    .expect("batch add send");

    let mut attrs = LinkAttributes::mirrored_stereo_pair();
    attrs.record_arm = true;
    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::CreateLinkGroup {
            name: NonEmptyString::new("立体声和声").expect("name"),
            color_index: 4,
            temporary: false,
            attributes: attrs,
            members: tracks.iter().copied().collect(),
        },
        None,
    )
    .expect("create stereo link group");

    assert_eq!(attrs.pan_mode, PanLinkMode::Mirrored);
    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ApplyLinkedPanDelta {
            anchor_track_id: tracks[0],
            delta_pan: -0.45,
        },
        None,
    )
    .expect("mirrored pan");
    assert!((project.tracks[&tracks[0]].pan.get() - (-0.45)).abs() < 1e-6);
    assert!((project.tracks[&tracks[1]].pan.get() - 0.45).abs() < 1e-6);

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ApplyLinkedMute {
            anchor_track_id: tracks[0],
            mute: true,
        },
        None,
    )
    .expect("linked mute");
    assert!(project.tracks[&tracks[0]].mute && project.tracks[&tracks[1]].mute);

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ApplyLinkedSolo {
            anchor_track_id: tracks[1],
            solo: true,
        },
        None,
    )
    .expect("linked solo");
    assert!(project.tracks[&tracks[0]].solo && project.tracks[&tracks[1]].solo);

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ApplyLinkedRecordArm {
            anchor_track_id: tracks[0],
            armed: true,
        },
        None,
    )
    .expect("linked record arm");
    assert!(
        project.tracks[&tracks[0]].record_arm.armed && project.tracks[&tracks[1]].record_arm.armed
    );

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ApplyLinkedSendDelta {
            anchor_track_id: tracks[0],
            target_bus: return_bus,
            delta_db: 2.5,
        },
        None,
    )
    .expect("linked send delta");
    for track_id in &tracks {
        let send = project.tracks[track_id]
            .sends
            .values()
            .next()
            .expect("send");
        assert!((send.gain_db.get() - (-9.5)).abs() < 1e-6);
    }
}

#[test]
fn channel_strip_drag_and_drop_reorder_and_single_step_undo() {
    let (mut project, tracks, _, _) = build_test_project(&[0.0, -2.0, -4.0, -6.0, -8.0]);
    let mut state = ProjectMixErgonomicsState::new_for_project(&project);
    let mut history = MixErgonomicsHistory::new();
    assert_eq!(state.strip_order, tracks);

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ReorderChannelStrip {
            track_id: tracks[3],
            target_index: 1,
        },
        Some(&mut history),
    )
    .expect("reorder single strip");
    assert_eq!(
        state.strip_order,
        vec![tracks[0], tracks[3], tracks[1], tracks[2], tracks[4]]
    );

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ReorderChannelStripsBatch {
            track_ids: vec![tracks[0], tracks[4]],
            target_index: 3,
        },
        Some(&mut history),
    )
    .expect("reorder batch strips");
    assert_eq!(
        state.strip_order,
        vec![tracks[3], tracks[1], tracks[0], tracks[4], tracks[2]]
    );

    assert!(undo_mix_ergonomics(&mut project, &mut state, &mut history));
    assert_eq!(
        state.strip_order,
        vec![tracks[0], tracks[3], tracks[1], tracks[2], tracks[4]]
    );
    assert!(undo_mix_ergonomics(&mut project, &mut state, &mut history));
    assert_eq!(state.strip_order, tracks);
    assert!(redo_mix_ergonomics(&mut project, &mut state, &mut history));
    assert_eq!(
        state.strip_order,
        vec![tracks[0], tracks[3], tracks[1], tracks[2], tracks[4]]
    );
}

#[test]
fn mix_snapshots_ab_20_tracks_zero_drift_loudness_match_and_click_free_ramp() {
    let initial_gains: Vec<f64> = (0..20).map(|i| -18.0 + (i as f64) * 0.75).collect();
    let (mut project, tracks, _, return_bus) = build_test_project(&initial_gains);
    let mut state = ProjectMixErgonomicsState::new_for_project(&project);
    let mut history = MixErgonomicsHistory::new();

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::BatchAddOrUpdateSend {
            track_ids: tracks.clone(),
            target_bus: return_bus,
            gain_db: GainDb::new(-14.0).expect("send"),
            tap: SendTap::PostFader,
        },
        None,
    )
    .expect("init sends");

    let snap_a_project = project.clone();
    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::CaptureSnapshot {
            slot: 0,
            label: NonEmptyString::new("快照 A · 原始平衡").expect("label"),
            reference_lufs: Some(FiniteF64::new(-14.0).expect("lufs")),
        },
        Some(&mut history),
    )
    .expect("capture A");

    for (idx, track_id) in tracks.iter().enumerate() {
        let track = project.tracks.get_mut(track_id).expect("track");
        track.gain_db = GainDb::new(-6.0 + (idx as f64) * 0.5).expect("gain");
        track.pan = Pan::new(((idx as f64) - 10.0) / 10.0).expect("pan");
        track.mute = idx % 3 == 0;
        for send in track.sends.values_mut() {
            send.gain_db = GainDb::new(-8.0).expect("send");
        }
    }
    let snap_b_project = project.clone();

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::CaptureSnapshot {
            slot: 1,
            label: NonEmptyString::new("快照 B · 响度增强").expect("label"),
            reference_lufs: Some(FiniteF64::new(-11.5).expect("lufs")),
        },
        Some(&mut history),
    )
    .expect("capture B");

    let expected_comp_b_to_a = compute_loudness_compensation_db(
        Some(FiniteF64::new(-11.5).expect("b")),
        Some(FiniteF64::new(-14.0).expect("a")),
        true,
    );
    assert!((expected_comp_b_to_a - 2.5).abs() < 1e-9);

    for step in 0..10 {
        let outcome = apply_mix_ergonomics_command(
            &mut project,
            &mut state,
            MixErgonomicsCommand::ToggleAbSnapshot,
            Some(&mut history),
        )
        .expect("toggle A/B");
        if step % 2 == 0 {
            assert_eq!(state.active_snapshot_slot, Some(0));
            assert!((outcome.compensation_db - 2.5).abs() < 1e-9);
            assert_eq!(project.tracks, snap_a_project.tracks);
        } else {
            assert_eq!(state.active_snapshot_slot, Some(1));
            assert!((outcome.compensation_db - (-2.5)).abs() < 1e-9);
            assert_eq!(project.tracks, snap_b_project.tracks);
        }
        assert!(!outcome.transitions.is_empty());
        let ramp = compute_click_free_ramp(&outcome.transitions[0], 48_000);
        assert!(ramp.len() >= 100);
        assert!((ramp.first().expect("first").progress - 0.0).abs() < 1e-9);
        assert!((ramp.last().expect("last").progress - 1.0).abs() < 1e-9);
        for window in ramp.windows(2) {
            assert!(window[1].progress >= window[0].progress);
            assert!((window[1].gain_db - window[0].gain_db).abs() < 0.5);
        }
    }

    let before_undo = project.clone();
    assert!(undo_mix_ergonomics(&mut project, &mut state, &mut history));
    assert_eq!(project.tracks, snap_a_project.tracks);
    assert!(redo_mix_ergonomics(&mut project, &mut state, &mut history));
    assert_eq!(project.tracks, before_undo.tracks);

    let mut subset = BTreeSet::new();
    subset.insert(tracks[0]);
    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::RecallSnapshot {
            slot: 0,
            scope: RecallScope::SelectedTracksOnly(subset),
        },
        None,
    )
    .expect("partial recall");
    assert_eq!(
        project.tracks[&tracks[0]],
        snap_a_project.tracks[&tracks[0]]
    );
    assert_eq!(
        project.tracks[&tracks[1]],
        snap_b_project.tracks[&tracks[1]]
    );
}

#[test]
fn batch_routing_cycle_guard_group_bus_creation_and_clear_restore_solo_mute() {
    let (mut project, tracks, group_bus, return_bus) = build_test_project(&[0.0, -3.0, -6.0]);
    let mut state = ProjectMixErgonomicsState::new_for_project(&project);

    let created = apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::CreateGroupBusAndRoute {
            name: NonEmptyString::new("人声编组").expect("name"),
            track_ids: vec![tracks[0], tracks[1]],
        },
        None,
    )
    .expect("create group bus and route");
    let vocal_bus = created.created_bus.expect("created bus");
    assert_eq!(
        project.tracks[&tracks[0]].output_target,
        BusTarget::Bus(vocal_bus)
    );
    assert_eq!(
        project.tracks[&tracks[1]].output_target,
        BusTarget::Bus(vocal_bus)
    );

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::BatchAssignOutputBus {
            track_ids: vec![],
            bus_ids: vec![vocal_bus],
            target: BusTarget::Bus(group_bus),
        },
        None,
    )
    .expect("route vocal bus to group bus");

    let cycle_err = apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::BatchAssignOutputBus {
            track_ids: vec![],
            bus_ids: vec![group_bus],
            target: BusTarget::Bus(vocal_bus),
        },
        None,
    )
    .expect_err("cycle must be rejected");
    assert!(matches!(
        cycle_err,
        MixErgonomicsError::BusCycleDetected { .. }
    ));

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::BatchAddOrUpdateSend {
            track_ids: tracks.clone(),
            target_bus: return_bus,
            gain_db: GainDb::new(-10.0).expect("send"),
            tap: SendTap::PostFader,
        },
        None,
    )
    .expect("batch add send");
    assert_eq!(project.tracks[&tracks[2]].sends.len(), 1);

    apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::BatchRemoveSend {
            track_ids: vec![tracks[2]],
            target_bus: return_bus,
        },
        None,
    )
    .expect("batch remove send");
    assert!(project.tracks[&tracks[2]].sends.is_empty());

    project.tracks.get_mut(&tracks[0]).expect("t0").solo = true;
    project.tracks.get_mut(&tracks[2]).expect("t2").solo = true;
    let clear_solo = apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ToggleClearAllSolo,
        None,
    )
    .expect("clear all solo");
    assert!(!clear_solo.restored_from_memory);
    assert!(project.tracks.values().all(|t| !t.solo));

    let restore_solo = apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ToggleClearAllSolo,
        None,
    )
    .expect("restore solo");
    assert!(restore_solo.restored_from_memory);
    assert!(project.tracks[&tracks[0]].solo);
    assert!(!project.tracks[&tracks[1]].solo);
    assert!(project.tracks[&tracks[2]].solo);

    project.tracks.get_mut(&tracks[1]).expect("t1").mute = true;
    let clear_mute = apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ToggleClearAllMute,
        None,
    )
    .expect("clear all mute");
    assert!(!clear_mute.restored_from_memory);
    assert!(project.tracks.values().all(|t| !t.mute));

    let restore_mute = apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::ToggleClearAllMute,
        None,
    )
    .expect("restore mute");
    assert!(restore_mute.restored_from_memory);
    assert!(project.tracks[&tracks[1]].mute);
}

#[test]
fn persistence_roundtrip_and_link_group_limit_enforced() {
    let (mut project, tracks, _, _) = build_test_project(&[0.0, -3.0]);
    let mut state = ProjectMixErgonomicsState::new_for_project(&project);

    for idx in 0..MAX_LINK_GROUPS {
        apply_mix_ergonomics_command(
            &mut project,
            &mut state,
            MixErgonomicsCommand::CreateLinkGroup {
                name: NonEmptyString::new(format!("联组 {}", idx + 1)).expect("name"),
                color_index: (idx % 12) as u8,
                temporary: false,
                attributes: LinkAttributes::fader_only(),
                members: tracks.iter().copied().collect(),
            },
            None,
        )
        .expect("create group");
    }

    let limit_err = apply_mix_ergonomics_command(
        &mut project,
        &mut state,
        MixErgonomicsCommand::CreateLinkGroup {
            name: NonEmptyString::new("超限联组").expect("name"),
            color_index: 0,
            temporary: false,
            attributes: LinkAttributes::fader_only(),
            members: tracks.iter().copied().collect(),
        },
        None,
    )
    .expect_err("must reject 17th group");
    assert!(matches!(
        limit_err,
        MixErgonomicsError::MaxLinkGroupsReached
    ));

    store_project_mix_ergonomics(&mut project, &state).expect("store");
    let loaded = load_project_mix_ergonomics(&project).expect("load");
    assert_eq!(loaded, state);
}
