use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::freeze_rollback::{
    FreezeRollbackAction, FreezeRollbackTab, FreezeRollbackViewState,
    FreezeRollbackViewportMetrics, KEY_FR_AB_LOUDNESS_BTN, KEY_FR_AB_TOGGLE_BTN,
    KEY_FR_APPLY_PARTIAL_BTN, KEY_FR_BATCH_FREEZE_BTN, KEY_FR_BATCH_UNFREEZE_BTN,
    KEY_FR_CACHE_CLEANUP_BTN, KEY_FR_CACHE_CONFIRM_YES_BTN, KEY_FR_ROLLBACK_CONFIRM_NO_BTN,
    KEY_FR_ROLLBACK_CONFIRM_YES_BTN, KEY_FR_SLOT_BTN_BASE, KEY_FR_STACK_DERIVE_BTN_BASE,
    KEY_FR_STACK_ROLLBACK_BTN_BASE, KEY_FR_TAB_BATCH_BTN, KEY_FR_TAB_PARTIAL_BTN,
    KEY_FR_UNFREEZE_PARTIAL_BTN, UI_COPY_CATALOG, apply_freeze_rollback_action,
    build_ab_meter_comparison_commands, build_cache_usage_bar_commands,
    build_freeze_rollback_panel, build_slot_freeze_chain_commands, indexed_freeze_rollback_key,
};
use unbound_daw_core::audio_clip::AudioAssetRef;
use unbound_daw_core::automation::{
    AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget,
};
use unbound_daw_core::freeze::{FreezeAssetMeta, TrackFreezeState};
use unbound_daw_core::freeze_rollback::{
    AbListenSource, BatchFreezeOperation, BatchFreezeQueue, BatchQueueItemStatus,
    BounceInPlaceSnapshotRequest, FreezeCacheFileEntry, FreezeRollbackError,
    LoudnessMatchedAbState, PartialFreezeBlockReason, ProjectFreezeRollbackState, TrackWriteTarget,
    WriteGuardDecision, apply_partial_slot_freeze, audit_freeze_cache,
    check_partial_freeze_write_guard, clean_orphan_cache_files, compute_track_fingerprint,
    derive_comparison_track_from_snapshot, enqueue_batch_freeze_tracks, execute_batch_freeze_queue,
    execute_bounce_in_place_with_snapshot, extract_ordered_fx_slots, load_project_freeze_rollback,
    rollback_track_to_snapshot, store_project_freeze_rollback, unfreeze_partial_slot,
};
use unbound_daw_core::id::{AudioAssetId, BusId, PatchNodeId, TrackId};
use unbound_daw_core::model::{
    BusKind, BusSend, BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, MixerBus,
    Pan, Project, SendTap, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

static M9_FREEZE_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let seq = M9_FREEZE_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("unbound_daw_m9_freeze_{label}_{pid}_{seq}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_chain_patch(project: &mut Project, kinds: &[&str]) -> (PatchGraph, Vec<PatchNodeId>) {
    let mut nodes = BTreeMap::new();
    let mut edges = BTreeMap::new();
    let mut node_ids = Vec::with_capacity(kinds.len());

    for (idx, kind) in kinds.iter().enumerate() {
        let node_id = project.id_allocator.allocate_patch_node().unwrap();
        let mut params = BTreeMap::new();
        params.insert(
            ParamKey::new("mix".to_owned()).unwrap(),
            ParamValue::Float(FiniteF64::new(0.25 + idx as f64 * 0.15).unwrap()),
        );
        let node = PatchNode {
            id: node_id,
            kind: NodeKindId::new((*kind).to_owned()).unwrap(),
            bypass: false,
            params,
            extra_fields: BTreeMap::new(),
        };
        nodes.insert(node_id, node);
        node_ids.push(node_id);
    }

    for pair in node_ids.windows(2) {
        let edge_id = project.id_allocator.allocate_patch_edge().unwrap();
        edges.insert(
            edge_id,
            PatchEdge {
                id: edge_id,
                from: PortRef {
                    node_id: pair[0],
                    port: PortName::new("out".to_owned()).unwrap(),
                },
                to: PortRef {
                    node_id: pair[1],
                    port: PortName::new("in".to_owned()).unwrap(),
                },
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let output_node = *node_ids.last().unwrap();
    (
        PatchGraph {
            output_node,
            nodes,
            edges,
            extra_fields: BTreeMap::new(),
        },
        node_ids,
    )
}

fn register_asset(
    project: &mut Project,
    name: &str,
    rel_path: &str,
    frames: u64,
) -> (AudioAssetId, FreezeAssetMeta) {
    let asset_id = project.id_allocator.allocate_audio_asset().unwrap();
    let asset = AudioAssetRef {
        id: asset_id,
        name: NonEmptyString::new(name.to_owned()).unwrap(),
        relative_path: rel_path.to_owned(),
        sample_rate_hz: 48_000,
        channels: 2,
        frame_count: frames,
        content_fnv1a_64: 0x1234_5678_9abc_def0 ^ asset_id.get(),
        extra_fields: BTreeMap::new(),
    };
    project.audio_assets.insert(asset_id, asset);
    let meta = FreezeAssetMeta {
        asset_id,
        sha256_hex: format!("{:064x}", asset_id.get()),
        sample_rate: 48_000,
        channels: 2,
        frame_count: frames,
        tail_frames: 4_800.min(frames),
        source_revision: 1,
    };
    (asset_id, meta)
}

fn build_fixture_project() -> (Project, TrackId, BusId, Vec<PatchNodeId>) {
    let timebase = Timebase::new(
        BpmMilli::new(124_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(
        NonEmptyString::new("冻结回滚测试工程".to_owned()).unwrap(),
        timebase,
    );

    let bus_id = project.id_allocator.allocate_bus().unwrap();
    let (bus_fx, _) = make_chain_patch(&mut project, &["reverb.hall"]);
    project.buses.insert(
        bus_id,
        MixerBus {
            id: bus_id,
            name: NonEmptyString::new("混响返送总线".to_owned()).unwrap(),
            kind: BusKind::Return,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-6.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            output_target: BusTarget::Master,
            fx_chain: bus_fx,
            extra_fields: BTreeMap::new(),
        },
    );

    let track_id = project.id_allocator.allocate_track().unwrap();
    let (patch, node_ids) = make_chain_patch(
        &mut project,
        &[
            "synth.flagship_wavetable",
            "fx.tape_saturator",
            "fx.parametric_eq",
            "fx.bus_compressor",
        ],
    );

    let clip_id = project.id_allocator.allocate_clip().unwrap();
    let note_id = project.id_allocator.allocate_note().unwrap();
    let mut notes = BTreeMap::new();
    notes.insert(
        note_id,
        MidiNote {
            id: note_id,
            start_offset: Tick::new(0),
            duration: TickDuration::new(960).unwrap(),
            pitch: MidiPitch::new(60).unwrap(),
            velocity: MidiVelocity::new(108).unwrap(),
            extra_fields: BTreeMap::new(),
        },
    );
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("主旋律 A".to_owned()).unwrap(),
            start: Tick::new(0),
            duration: TickDuration::new(3840).unwrap(),
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    let send_id = project.id_allocator.allocate_send().unwrap();
    let mut sends = BTreeMap::new();
    sends.insert(
        send_id,
        BusSend {
            id: send_id,
            target_bus: bus_id,
            gain_db: GainDb::new(-12.0).unwrap(),
            tap: SendTap::PostFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    let track = Track {
        id: track_id,
        name: NonEmptyString::new("主合成器轨".to_owned()).unwrap(),
        mute: false,
        solo: false,
        gain_db: GainDb::new(-3.0).unwrap(),
        pan: Pan::new(-0.15).unwrap(),
        color_index: 3,
        output_target: BusTarget::Master,
        sends,
        record_arm: Default::default(),
        patch,
        clips,
        audio_clips: BTreeMap::new(),
        freeze_state: TrackFreezeState::Unfrozen,
        extra_fields: BTreeMap::new(),
    };
    project.tracks.insert(track_id, track);

    let lane_id = project.id_allocator.allocate_automation_lane().unwrap();
    let pt_id = project.id_allocator.allocate_automation_point().unwrap();
    let mut points = BTreeMap::new();
    points.insert(
        pt_id,
        AutomationPoint {
            id: pt_id,
            tick: Tick::new(480),
            value: FiniteF64::new(-4.5).unwrap(),
            curve: AutomationCurve::Linear,
            extra_fields: BTreeMap::new(),
        },
    );
    project.automation_lanes.insert(
        lane_id,
        AutomationLane {
            id: lane_id,
            target: AutomationTarget::TrackGainDb { track_id },
            enabled: true,
            points,
            extra_fields: BTreeMap::new(),
        },
    );

    (project, track_id, bus_id, node_ids)
}

#[test]
fn multi_bounce_rollback_stack_restores_exact_hashes_and_persists_across_sessions() {
    let (mut project, track_id, _bus_id, node_ids) = build_fixture_project();
    let mut state = ProjectFreezeRollbackState::default();

    let fp_v1 = compute_track_fingerprint(&project, track_id).unwrap();
    let (bounce_asset_1, _) =
        register_asset(&mut project, "并轨_v1.wav", "freeze/bounce_v1.wav", 96_000);
    let out_1 = execute_bounce_in_place_with_snapshot(
        &mut project,
        &mut state,
        &BounceInPlaceSnapshotRequest {
            track_id,
            bounced_asset_id: bounce_asset_1,
            clip_name: "主合成器_并轨1".to_owned(),
            start_tick: Tick::new(0),
            duration_ticks: TickDuration::new(3840).unwrap(),
            label: "初版编曲并轨".to_owned(),
            note: "保留原始主旋律与滤波扫频".to_owned(),
            created_at_unix_secs: 1_767_000_100,
        },
    )
    .unwrap();
    assert_eq!(out_1.version_number, 1);
    assert_eq!(out_1.fingerprint, fp_v1);
    assert!(project.tracks[&track_id].clips.is_empty());
    assert_eq!(project.tracks[&track_id].audio_clips.len(), 1);

    let clip2_id = project.id_allocator.allocate_clip().unwrap();
    let note2_id = project.id_allocator.allocate_note().unwrap();
    let mut notes2 = BTreeMap::new();
    notes2.insert(
        note2_id,
        MidiNote {
            id: note2_id,
            start_offset: Tick::new(480),
            duration: TickDuration::new(480).unwrap(),
            pitch: MidiPitch::new(67).unwrap(),
            velocity: MidiVelocity::new(115).unwrap(),
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.get_mut(&track_id).unwrap().clips.insert(
        clip2_id,
        MidiClip {
            id: clip2_id,
            name: NonEmptyString::new("副歌变奏 B".to_owned()).unwrap(),
            start: Tick::new(0),
            duration: TickDuration::new(3840).unwrap(),
            notes: notes2,
            extra_fields: BTreeMap::new(),
        },
    );
    project
        .tracks
        .get_mut(&track_id)
        .unwrap()
        .patch
        .nodes
        .get_mut(&node_ids[1])
        .unwrap()
        .params
        .insert(
            ParamKey::new("drive".to_owned()).unwrap(),
            ParamValue::Float(FiniteF64::new(0.82).unwrap()),
        );
    project.tracks.get_mut(&track_id).unwrap().gain_db = GainDb::new(-1.5).unwrap();

    let fp_v2 = compute_track_fingerprint(&project, track_id).unwrap();
    assert_ne!(fp_v2, fp_v1);

    let (bounce_asset_2, _) =
        register_asset(&mut project, "并轨_v2.wav", "freeze/bounce_v2.wav", 96_000);
    let out_2 = execute_bounce_in_place_with_snapshot(
        &mut project,
        &mut state,
        &BounceInPlaceSnapshotRequest {
            track_id,
            bounced_asset_id: bounce_asset_2,
            clip_name: "主合成器_并轨2".to_owned(),
            start_tick: Tick::new(0),
            duration_ticks: TickDuration::new(3840).unwrap(),
            label: "副歌强化并轨".to_owned(),
            note: "增加磁带饱和与副歌高八度音符".to_owned(),
            created_at_unix_secs: 1_767_000_200,
        },
    )
    .unwrap();
    assert_eq!(out_2.version_number, 2);
    assert_eq!(out_2.fingerprint, fp_v2);

    store_project_freeze_rollback(&mut project, &state).unwrap();
    let encoded = serde_json::to_string(&project).unwrap();
    let mut reloaded_project: Project = serde_json::from_str(&encoded).unwrap();
    let mut reloaded_state = load_project_freeze_rollback(&reloaded_project).unwrap();
    assert_eq!(reloaded_state.stack_for_track(track_id).unwrap().len(), 2);

    let rollback_v1 = rollback_track_to_snapshot(
        &mut reloaded_project,
        &mut reloaded_state,
        track_id,
        out_1.snapshot_id,
    )
    .unwrap();
    assert_eq!(rollback_v1.restored_version_number, 1);
    assert_eq!(rollback_v1.verified_fingerprint, fp_v1);
    assert_eq!(
        compute_track_fingerprint(&reloaded_project, track_id).unwrap(),
        fp_v1
    );

    let derived_track_id = derive_comparison_track_from_snapshot(
        &mut reloaded_project,
        &reloaded_state,
        track_id,
        out_2.snapshot_id,
        "主合成器（第2版对照轨）".to_owned(),
    )
    .unwrap();
    assert_ne!(derived_track_id, track_id);
    assert!(reloaded_project.tracks.contains_key(&derived_track_id));
    assert_eq!(reloaded_project.tracks[&derived_track_id].clips.len(), 1);

    let rollback_v2 = rollback_track_to_snapshot(
        &mut reloaded_project,
        &mut reloaded_state,
        track_id,
        out_2.snapshot_id,
    )
    .unwrap();
    assert_eq!(rollback_v2.restored_version_number, 2);
    assert_eq!(rollback_v2.verified_fingerprint, fp_v2);
}

#[test]
fn partial_slot_freeze_guards_prefix_slots_and_allows_post_freeze_fx_and_sends() {
    let (mut project, track_id, _bus_id, node_ids) = build_fixture_project();
    let mut state = ProjectFreezeRollbackState::default();

    let slots = extract_ordered_fx_slots(&project.tracks[&track_id]);
    assert_eq!(slots.len(), 4);
    assert_eq!(slots[0].node_id, node_ids[0]);
    assert_eq!(slots[1].node_id, node_ids[1]);
    assert_eq!(slots[2].node_id, node_ids[2]);
    assert_eq!(slots[3].node_id, node_ids[3]);

    let (_asset_id, meta) = register_asset(
        &mut project,
        "局部冻结_槽位2.wav",
        "freeze/partial_1.wav",
        48_000,
    );
    let partial = apply_partial_slot_freeze(&mut project, &mut state, track_id, 1, meta).unwrap();
    assert_eq!(partial.frozen_slot_count(), 2);
    assert_eq!(partial.live_slot_count(), 2);

    assert_eq!(
        check_partial_freeze_write_guard(&project, &state, track_id, TrackWriteTarget::MidiClips),
        WriteGuardDecision::Blocked {
            reason: PartialFreezeBlockReason::MidiLockedByPartialFreeze {
                frozen_up_to_slot: 1,
            },
        }
    );
    assert!(
        !check_partial_freeze_write_guard(
            &project,
            &state,
            track_id,
            TrackWriteTarget::FxSlot { slot_index: 0 }
        )
        .is_allowed()
    );
    assert!(
        !check_partial_freeze_write_guard(
            &project,
            &state,
            track_id,
            TrackWriteTarget::FxSlot { slot_index: 1 }
        )
        .is_allowed()
    );
    assert!(
        !check_partial_freeze_write_guard(
            &project,
            &state,
            track_id,
            TrackWriteTarget::PatchNode(node_ids[1])
        )
        .is_allowed()
    );

    assert_eq!(
        check_partial_freeze_write_guard(
            &project,
            &state,
            track_id,
            TrackWriteTarget::FxSlot { slot_index: 2 }
        ),
        WriteGuardDecision::Allowed
    );
    assert_eq!(
        check_partial_freeze_write_guard(
            &project,
            &state,
            track_id,
            TrackWriteTarget::PatchNode(node_ids[2])
        ),
        WriteGuardDecision::Allowed
    );
    assert_eq!(
        check_partial_freeze_write_guard(
            &project,
            &state,
            track_id,
            TrackWriteTarget::PatchNode(node_ids[3])
        ),
        WriteGuardDecision::Allowed
    );
    assert_eq!(
        check_partial_freeze_write_guard(&project, &state, track_id, TrackWriteTarget::SendRouting),
        WriteGuardDecision::Allowed
    );
    assert_eq!(
        check_partial_freeze_write_guard(
            &project,
            &state,
            track_id,
            TrackWriteTarget::TrackMixerControls
        ),
        WriteGuardDecision::Allowed
    );

    assert!(unfreeze_partial_slot(&mut project, &mut state, track_id).unwrap());
    assert_eq!(
        check_partial_freeze_write_guard(&project, &state, track_id, TrackWriteTarget::MidiClips),
        WriteGuardDecision::Allowed
    );
    assert_eq!(
        check_partial_freeze_write_guard(
            &project,
            &state,
            track_id,
            TrackWriteTarget::PatchNode(node_ids[0])
        ),
        WriteGuardDecision::Allowed
    );
}

#[test]
fn loudness_matched_ab_compare_computes_compensation_and_warnings() {
    let mut ab = LoudnessMatchedAbState::new(TrackId::new(1), -16.5, -14.0, -0.05, -1.8, 900, 1400);
    assert_eq!(ab.active_source, AbListenSource::FrozenAudio);
    let summary = ab.difference_summary();
    assert!((summary.loudness_delta_lu - (-2.5)).abs() < 1e-4);
    assert!((summary.compensation_gain_db - 2.5).abs() < 1e-4);
    assert!(summary.peak_warning);
    assert!(summary.tail_truncated_warning);
    assert_eq!(summary.tail_delta_ms, -500);

    assert_eq!(ab.toggle_source(), AbListenSource::LiveSource);
    ab.set_loudness_match(false);
    assert!((ab.compensation_gain_db() - 0.0).abs() < 1e-6);
}

#[test]
fn batch_freeze_queue_and_orphan_cache_cleaner_never_deletes_referenced_assets() {
    let (mut project, track_a, _bus_id, _) = build_fixture_project();
    let track_b = project.id_allocator.allocate_track().unwrap();
    let (patch_b, _) = make_chain_patch(&mut project, &["synth.bass", "fx.eq"]);
    project.tracks.insert(
        track_b,
        Track {
            id: track_b,
            name: NonEmptyString::new("低音贝斯轨".to_owned()).unwrap(),
            mute: false,
            solo: false,
            gain_db: GainDb::new(-2.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            color_index: 5,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: Default::default(),
            patch: patch_b,
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::Unfrozen,
            extra_fields: BTreeMap::new(),
        },
    );

    let mut state = ProjectFreezeRollbackState::default();

    let (snap_asset, _) = register_asset(&mut project, "历史并轨.wav", "freeze/snap_1.wav", 48_000);
    execute_bounce_in_place_with_snapshot(
        &mut project,
        &mut state,
        &BounceInPlaceSnapshotRequest {
            track_id: track_a,
            bounced_asset_id: snap_asset,
            clip_name: "并轨片段".to_owned(),
            start_tick: Tick::new(0),
            duration_ticks: TickDuration::new(1920).unwrap(),
            label: "安全快照".to_owned(),
            note: String::new(),
            created_at_unix_secs: 1_767_000_500,
        },
    )
    .unwrap();

    let (partial_asset, partial_meta) =
        register_asset(&mut project, "局部冻结.wav", "freeze/partial_a.wav", 48_000);
    apply_partial_slot_freeze(&mut project, &mut state, track_a, 0, partial_meta).unwrap();

    let (full_asset, full_meta) =
        register_asset(&mut project, "全轨冻结.wav", "freeze/full_b.wav", 64_000);
    let mut queue = BatchFreezeQueue::default();
    enqueue_batch_freeze_tracks(
        &project,
        &mut queue,
        &[track_b],
        BatchFreezeOperation::FreezeFull,
    );
    execute_batch_freeze_queue(&mut project, &mut state, &mut queue, |_, _, _| {
        Ok(full_meta.clone())
    });
    assert_eq!(queue.completed_count(), 1);
    assert_eq!(queue.items[0].status, BatchQueueItemStatus::Completed);
    assert!(project.tracks[&track_b].freeze_state.is_frozen());

    let root = temp_dir("orphan_cache");
    fs::create_dir_all(root.join("freeze")).unwrap();
    let files = [
        (
            "freeze/snap_1.wav",
            Some(snap_asset),
            Some(track_a),
            2048_u64,
        ),
        (
            "freeze/partial_a.wav",
            Some(partial_asset),
            Some(track_a),
            4096_u64,
        ),
        (
            "freeze/full_b.wav",
            Some(full_asset),
            Some(track_b),
            8192_u64,
        ),
        ("freeze/orphan_old_1.wav", None, None, 3072_u64),
        (
            "freeze/orphan_old_2.wav",
            Some(AudioAssetId::new(99_999)),
            None,
            5120_u64,
        ),
    ];
    let mut entries = Vec::new();
    for (rel, asset_id, owner, size) in files {
        fs::write(root.join(rel), vec![0_u8; size as usize]).unwrap();
        entries.push(FreezeCacheFileEntry {
            relative_path: rel.to_owned(),
            asset_id,
            byte_size: size,
            owner_track_id: owner,
        });
    }

    let audit = audit_freeze_cache(&project, &state, &entries);
    assert_eq!(audit.orphan_entries.len(), 2);
    assert_eq!(audit.reclaimable_orphan_bytes, 3072 + 5120);

    let report = clean_orphan_cache_files(&root, &project, &state, &entries).unwrap();
    assert_eq!(report.removed_paths.len(), 2);
    assert_eq!(report.kept_referenced_paths.len(), 3);
    assert_eq!(report.reclaimed_bytes, 3072 + 5120);

    assert!(root.join("freeze/snap_1.wav").exists());
    assert!(root.join("freeze/partial_a.wav").exists());
    assert!(root.join("freeze/full_b.wav").exists());
    assert!(!root.join("freeze/orphan_old_1.wav").exists());
    assert!(!root.join("freeze/orphan_old_2.wav").exists());

    let unsafe_entries = vec![FreezeCacheFileEntry {
        relative_path: "../outside.wav".to_owned(),
        asset_id: None,
        byte_size: 100,
        owner_track_id: None,
    }];
    let err = clean_orphan_cache_files(&root, &project, &state, &unsafe_entries).unwrap_err();
    assert!(matches!(err, FreezeRollbackError::UnsafeCachePath(_)));

    let _ = fs::remove_dir_all(&root);
}

struct FreezeRollbackHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
    viewport_height: f32,
    scale_factor: f32,
    initial_tab: FreezeRollbackTab,
}

impl FreezeRollbackHarnessApp {
    fn new(
        theme: ThemeKind,
        width: f32,
        height: f32,
        scale_factor: f32,
        tab: FreezeRollbackTab,
    ) -> Self {
        Self {
            initial_theme: theme,
            viewport_width: width,
            viewport_height: height,
            scale_factor,
            initial_tab: tab,
        }
    }
}

impl Application for FreezeRollbackHarnessApp {
    type State = FreezeRollbackViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let (mut project, track_id, _bus_id, _) = build_fixture_project();
        let mut core_state = ProjectFreezeRollbackState::default();
        let (asset_1, _) = register_asset(&mut project, "并轨_1.wav", "freeze/b1.wav", 48_000);
        execute_bounce_in_place_with_snapshot(
            &mut project,
            &mut core_state,
            &BounceInPlaceSnapshotRequest {
                track_id,
                bounced_asset_id: asset_1,
                clip_name: "主旋律并轨".to_owned(),
                start_tick: Tick::new(0),
                duration_ticks: TickDuration::new(3840).unwrap(),
                label: "初版编曲快照".to_owned(),
                note: "保留原始音符与合成器".to_owned(),
                created_at_unix_secs: 1_767_001_000,
            },
        )
        .unwrap();
        let (partial_asset, partial_meta) =
            register_asset(&mut project, "局部冻结.wav", "freeze/p1.wav", 48_000);
        apply_partial_slot_freeze(&mut project, &mut core_state, track_id, 1, partial_meta)
            .unwrap();
        core_state.ab_states.insert(
            track_id,
            LoudnessMatchedAbState::new(track_id, -14.4, -14.0, -1.1, -1.0, 1200, 1220),
        );
        let entries = vec![
            FreezeCacheFileEntry {
                relative_path: "freeze/b1.wav".to_owned(),
                asset_id: Some(asset_1),
                byte_size: 2_621_440,
                owner_track_id: Some(track_id),
            },
            FreezeCacheFileEntry {
                relative_path: "freeze/p1.wav".to_owned(),
                asset_id: Some(partial_asset),
                byte_size: 4_194_304,
                owner_track_id: Some(track_id),
            },
            FreezeCacheFileEntry {
                relative_path: "freeze/stale_orphan.wav".to_owned(),
                asset_id: None,
                byte_size: 1_572_864,
                owner_track_id: None,
            },
        ];
        let audit = audit_freeze_cache(&project, &core_state, &entries);

        let mut ui = FreezeRollbackViewState {
            active_tab: self.initial_tab,
            theme: self.initial_theme,
            ..FreezeRollbackViewState::default()
        };
        ui.sync_from_core(&project, &core_state, track_id, Some(&audit));
        ui.active_tab = self.initial_tab;
        ui
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<FreezeRollbackAction>(ctx)
            && apply_freeze_rollback_action(state, &action)
        {
            return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let metrics = FreezeRollbackViewportMetrics::from_viewport(
            self.viewport_width,
            self.viewport_height,
            self.scale_factor,
        );
        build_freeze_rollback_panel(state, metrics, view);
    }
}

#[test]
fn freeze_rollback_ui_renders_dark_light_narrow_and_dispatches_confirmation_guards() {
    for tab in [
        FreezeRollbackTab::RollbackStack,
        FreezeRollbackTab::PartialSlotFreeze,
        FreezeRollbackTab::BatchAndCache,
    ] {
        let mut runtime = AppRuntime::new(
            FreezeRollbackHarnessApp::new(ThemeKind::Dark, 1280.0, 800.0, 1.0, tab),
            Vec2::new(1280.0, 800.0),
        );
        let dark_report = runtime.frame(1.0 / 60.0);
        assert!(dark_report.primitives > 0);

        runtime.set_theme(ThemeKind::Light);
        let light_report = runtime.frame(1.0 / 60.0);
        assert!(light_report.primitives > 0);

        let mut narrow = AppRuntime::new(
            FreezeRollbackHarnessApp::new(ThemeKind::Light, 960.0, 680.0, 1.5, tab),
            Vec2::new(960.0, 680.0),
        );
        let narrow_report = narrow.frame(1.0 / 60.0);
        assert!(narrow_report.primitives > 0);
    }

    let mut runtime = AppRuntime::new(
        FreezeRollbackHarnessApp::new(
            ThemeKind::Dark,
            1280.0,
            800.0,
            1.0,
            FreezeRollbackTab::RollbackStack,
        ),
        Vec2::new(1280.0, 800.0),
    );
    let _ = runtime.frame(1.0 / 60.0);

    for key in [
        KEY_FR_AB_TOGGLE_BTN,
        KEY_FR_AB_LOUDNESS_BTN,
        indexed_freeze_rollback_key(KEY_FR_STACK_ROLLBACK_BTN_BASE, 0),
        KEY_FR_ROLLBACK_CONFIRM_NO_BTN,
        indexed_freeze_rollback_key(KEY_FR_STACK_ROLLBACK_BTN_BASE, 0),
        KEY_FR_ROLLBACK_CONFIRM_YES_BTN,
        indexed_freeze_rollback_key(KEY_FR_STACK_DERIVE_BTN_BASE, 0),
        KEY_FR_TAB_PARTIAL_BTN,
        indexed_freeze_rollback_key(KEY_FR_SLOT_BTN_BASE, 2),
        KEY_FR_APPLY_PARTIAL_BTN,
        KEY_FR_UNFREEZE_PARTIAL_BTN,
        KEY_FR_TAB_BATCH_BTN,
        KEY_FR_BATCH_FREEZE_BTN,
        KEY_FR_BATCH_UNFREEZE_BTN,
        KEY_FR_CACHE_CLEANUP_BTN,
        KEY_FR_CACHE_CONFIRM_YES_BTN,
    ] {
        runtime.dispatch(AppEvent::Click {
            node: key,
            pos: Vec2::ZERO,
            count: 1,
        });
        let _ = runtime.frame(1.0 / 60.0);
    }

    let state = runtime.state();
    assert_eq!(state.ab_state.active_source, AbListenSource::LiveSource);
    assert!(!state.ab_state.loudness_match_enabled);
    assert!(state.confirmed_rollback_request.is_some());
    assert!(state.derive_track_request.is_some());
    assert!(state.partial_freeze_requested);
    assert!(state.unfreeze_requested);
    assert!(state.batch_freeze_requested);
    assert!(state.batch_unfreeze_requested);
    assert!(state.orphan_cleanup_requested);
    assert_eq!(state.active_tab, FreezeRollbackTab::BatchAndCache);

    let dark_state = state.clone();
    let mut light_state = state.clone();
    light_state.theme = ThemeKind::Light;
    assert_ne!(
        build_ab_meter_comparison_commands(&dark_state, 400.0, 26.0),
        build_ab_meter_comparison_commands(&light_state, 400.0, 26.0)
    );
    assert_ne!(
        build_slot_freeze_chain_commands(&dark_state, 400.0, 30.0),
        build_slot_freeze_chain_commands(&light_state, 400.0, 30.0)
    );
    assert_ne!(
        build_cache_usage_bar_commands(&dark_state, 400.0, 20.0),
        build_cache_usage_bar_commands(&light_state, 400.0, 20.0)
    );

    if let Ok(out_dir) = std::env::var("UNBOUND_DAW_M9_FREEZE_SNAPSHOT_DIR") {
        let dir = PathBuf::from(out_dir);
        fs::create_dir_all(&dir).unwrap();
        for (name, theme, tab) in [
            (
                "freeze_rollback_stack_dark",
                ThemeKind::Dark,
                FreezeRollbackTab::RollbackStack,
            ),
            (
                "freeze_rollback_partial_light",
                ThemeKind::Light,
                FreezeRollbackTab::PartialSlotFreeze,
            ),
            (
                "freeze_rollback_batch_dark",
                ThemeKind::Dark,
                FreezeRollbackTab::BatchAndCache,
            ),
        ] {
            let app = FreezeRollbackHarnessApp::new(theme, 1280.0, 800.0, 1.0, tab);
            if let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) {
                let img = harness
                    .render_frame(1.0 / 60.0)
                    .expect("render freeze rollback frame");
                img.save_png(dir.join(format!("{name}.png")))
                    .expect("save freeze rollback screenshot");
            }
        }
    }
}

#[test]
fn freeze_rollback_ui_copy_has_zero_forbidden_jargon() {
    let banned_terms = [
        "ADR",
        "MCP",
        "RPC",
        "SHA-256",
        "SHA256",
        "DSP",
        "Epoch",
        "Wave",
        "Bridge",
        "Issue",
        "PR",
        "DTO",
        "PPQ",
        "Vulkan",
        "FFI",
        "unbound-ui",
        "Revision",
        "TransactionBus",
        "LockFree",
        "JSON",
        "Manifest",
        "Bundle",
    ];
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for term in banned_terms {
            assert!(
                !entry.contains(term),
                "forbidden engineering term '{term}' found in ui copy '{entry}'"
            );
        }
    }
}
