use crate::comping::types::{TakeLaneGroupId, TakeLaneId, TakeMediaRef};
use crate::id::{AudioAssetId, ClipId, TrackId};
use crate::patch::NonEmptyString;

use super::RecordingPipelineError;
use super::comping_v2::{
    CompCrossfadeCurve, CompPlaylistId, CompSeamConfig, CompingV2State, TakeLaneV2,
};
use super::latency_offset::RecordingLatencyConfig;
use super::persistence::{RecordingPipelineSnapshot, fnv1a_64};
use super::punch_machine::{PunchConfig, RecordingPhase, RecordingTransportFsm};
use super::take_pool::{TakePoolEntry, TakePoolRegistry};

#[test]
fn fsm_walks_all_eight_recording_phases_deterministically() {
    let cfg = PunchConfig {
        enabled: true,
        auto_punch_in: true,
        auto_punch_out: true,
        punch_in_tick: 1_920,
        punch_out_tick: 5_760,
        pre_roll_bars: 1,
        post_roll_bars: 1,
        count_in_bars: 1,
        handle_ms: 50.0,
    };
    let mut fsm = RecordingTransportFsm::new(cfg, 4, 120.0, 48_000).unwrap();
    assert_eq!(fsm.phase(), RecordingPhase::Idle);

    assert_eq!(fsm.arm().unwrap(), RecordingPhase::Armed);
    assert_eq!(
        fsm.start_transport(0).unwrap(),
        RecordingPhase::CountIn { remaining_beats: 4 }
    );
    assert_eq!(
        fsm.advance_count_in_beat(0).unwrap(),
        RecordingPhase::CountIn { remaining_beats: 3 }
    );
    assert_eq!(
        fsm.advance_count_in_beat(0).unwrap(),
        RecordingPhase::CountIn { remaining_beats: 2 }
    );
    assert_eq!(
        fsm.advance_count_in_beat(0).unwrap(),
        RecordingPhase::CountIn { remaining_beats: 1 }
    );
    assert_eq!(
        fsm.advance_count_in_beat(0).unwrap(),
        RecordingPhase::PreRoll {
            remaining_frames: 96_000
        }
    );
    assert_eq!(
        fsm.advance_frames(48_000, 960).unwrap(),
        RecordingPhase::PreRoll {
            remaining_frames: 48_000
        }
    );
    assert_eq!(
        fsm.advance_frames(48_000, 1_440).unwrap(),
        RecordingPhase::PunchWait
    );
    assert_eq!(
        fsm.advance_frames(512, 1_920).unwrap(),
        RecordingPhase::Recording {
            pass_index: 0,
            active_frames: 0
        }
    );
    assert_eq!(
        fsm.advance_frames(1_024, 2_400).unwrap(),
        RecordingPhase::Recording {
            pass_index: 0,
            active_frames: 1_024
        }
    );
    assert_eq!(
        fsm.advance_cycle_pass().unwrap(),
        RecordingPhase::Recording {
            pass_index: 1,
            active_frames: 0
        }
    );
    assert_eq!(
        fsm.advance_frames(2_048, 5_760).unwrap(),
        RecordingPhase::PostRoll {
            remaining_frames: 96_000
        }
    );
    assert_eq!(fsm.total_recorded_frames(), 3_072);
    assert_eq!(
        fsm.advance_frames(96_000, 6_720).unwrap(),
        RecordingPhase::Finalizing
    );
    assert_eq!(fsm.complete_finalizing().unwrap(), RecordingPhase::Idle);
}

#[test]
fn punch_config_rejects_invalid_range_and_handles() {
    let invalid_range = PunchConfig {
        enabled: true,
        punch_in_tick: 3_840,
        punch_out_tick: 3_840,
        ..PunchConfig::default()
    };
    assert!(matches!(
        invalid_range.validate(),
        Err(RecordingPipelineError::InvalidPunchRange { .. })
    ));

    let invalid_handle = PunchConfig {
        handle_ms: 600.0,
        ..PunchConfig::default()
    };
    assert!(matches!(
        invalid_handle.validate(),
        Err(RecordingPipelineError::InvalidHandleMs { .. })
    ));

    let valid = PunchConfig {
        handle_ms: 50.0,
        ..PunchConfig::default()
    };
    assert_eq!(valid.handle_frames(48_000).unwrap(), 2_400);
}

#[test]
fn latency_offset_computes_measured_manual_and_bounds() {
    let cfg = RecordingLatencyConfig {
        driver_round_trip_frames: 512,
        measured_round_trip_frames: Some(640),
        manual_offset_frames: -40,
        auto_compensate: true,
    };
    assert_eq!(cfg.compute_effective_offset_frames(), 600);
    let plan = cfg.build_compensation_plan(48_000).unwrap();
    assert_eq!(plan.trim_leading_frames, 600);
    assert_eq!(plan.prepend_silence_frames, 0);

    let negative = RecordingLatencyConfig {
        driver_round_trip_frames: 100,
        measured_round_trip_frames: None,
        manual_offset_frames: -250,
        auto_compensate: true,
    };
    let neg_plan = negative.build_compensation_plan(48_000).unwrap();
    assert_eq!(neg_plan.effective_offset_frames, -150);
    assert_eq!(neg_plan.prepend_silence_frames, 150);

    let disabled = RecordingLatencyConfig {
        auto_compensate: false,
        ..cfg
    };
    assert_eq!(disabled.compute_effective_offset_frames(), 0);

    let bad = RecordingLatencyConfig {
        manual_offset_frames: 9_999,
        ..cfg
    };
    assert!(matches!(
        bad.validate(),
        Err(RecordingPipelineError::InvalidManualOffset { .. })
    ));
}

#[test]
fn comping_v2_abc_alternatives_seam_slide_and_undo_redo() {
    let mut state = CompingV2State::new(
        TakeLaneGroupId::new(10),
        TrackId::new(1),
        "主唱拼轨".to_string(),
        0,
        7_680,
    );
    state.add_take(TakeLaneV2 {
        id: TakeLaneId::new(1),
        take_number: 1,
        name: NonEmptyString::new("Take 1".to_string()).unwrap(),
        media: TakeMediaRef::Audio {
            asset_id: AudioAssetId::new(101),
            source_offset_frames: 0,
            frame_count: 96_000,
            sample_rate_hz: 48_000,
        },
        recorded_start_tick: 0,
        recorded_end_tick: 7_680,
        pre_handle_frames: 2_400,
        post_handle_frames: 2_400,
        recorded_timestamp_ms: 1_700_000_001,
        complete: true,
        peak_dbfs: -3.2,
        clipped: false,
        rating: 4,
        favorite: false,
        color_index: 1,
        muted: false,
    });
    state.add_take(TakeLaneV2 {
        id: TakeLaneId::new(2),
        take_number: 2,
        name: NonEmptyString::new("Take 2".to_string()).unwrap(),
        media: TakeMediaRef::Midi {
            clip_id: ClipId::new(202),
        },
        recorded_start_tick: 0,
        recorded_end_tick: 7_680,
        pre_handle_frames: 0,
        post_handle_frames: 0,
        recorded_timestamp_ms: 1_700_000_002,
        complete: true,
        peak_dbfs: -1.5,
        clipped: false,
        rating: 5,
        favorite: true,
        color_index: 2,
        muted: false,
    });

    state
        .quick_swipe_select(TakeLaneId::new(1), 0, 3_840)
        .unwrap();
    state
        .quick_swipe_select(TakeLaneId::new(2), 3_840, 7_680)
        .unwrap();
    assert_eq!(state.active_comp().unwrap().regions.len(), 2);

    state.slide_seam(0, 4_200).unwrap();
    assert_eq!(state.active_comp().unwrap().regions[0].end_tick, 4_200);
    assert_eq!(state.active_comp().unwrap().regions[1].start_tick, 4_200);

    let custom_seam = CompSeamConfig {
        duration_ms: 18.0,
        offset_ratio: -0.25,
        curve: CompCrossfadeCurve::SCurve,
        zero_cross_snap: true,
    };
    state.set_seam_config(0, custom_seam).unwrap();
    assert_eq!(state.seam_config_for(0), custom_seam);

    let comp_b = CompPlaylistId::new(2);
    let comp_c = CompPlaylistId::new(3);
    state
        .create_alternative(comp_b, "Comp B".to_string(), true)
        .unwrap();
    state
        .create_alternative(comp_c, "Comp C".to_string(), false)
        .unwrap();
    state.switch_alternative(comp_c).unwrap();
    assert!(state.active_comp().unwrap().regions.is_empty());

    assert!(state.undo());
    assert_eq!(state.active_playlist, CompPlaylistId::new(1));
    assert!(state.redo());
    assert_eq!(state.active_playlist, comp_c);

    let legacy = state.to_take_lane_group().unwrap();
    let roundtrip = CompingV2State::from_take_lane_group(&legacy);
    assert_eq!(roundtrip.takes.len(), 2);
}

#[test]
fn take_pool_ref_count_trash_restore_and_purge_zero_leak() {
    let mut pool = TakePoolRegistry::new();
    let a1 = AudioAssetId::new(501);
    let a2 = AudioAssetId::new(502);
    pool.register_take(TakePoolEntry {
        asset_id: a1,
        track_id: TrackId::new(1),
        recorded_timestamp_ms: 100,
        channels: 2,
        sample_rate_hz: 48_000,
        frame_count: 48_000,
        peak_dbfs: -4.0,
        clipped: false,
        byte_size: 384_000,
        ref_count: 1,
        trashed: false,
    })
    .unwrap();
    pool.register_take(TakePoolEntry {
        asset_id: a2,
        track_id: TrackId::new(1),
        recorded_timestamp_ms: 200,
        channels: 2,
        sample_rate_hz: 48_000,
        frame_count: 48_000,
        peak_dbfs: -0.1,
        clipped: true,
        byte_size: 384_000,
        ref_count: 0,
        trashed: false,
    })
    .unwrap();

    assert!(matches!(
        pool.soft_delete_asset(a1),
        Err(RecordingPipelineError::PoolAssetStillReferenced { .. })
    ));

    let moved = pool.soft_delete_unused();
    assert_eq!(moved, vec![a2]);
    assert_eq!(pool.total_active_bytes(), 384_000);
    assert_eq!(pool.total_trashed_bytes(), 384_000);

    pool.restore_from_trash(a2).unwrap();
    assert_eq!(pool.total_trashed_bytes(), 0);

    pool.decrement_ref(a1).unwrap();
    let audit = pool.audit_orphan_assets();
    assert_eq!(audit.unreferenced_active_assets.len(), 2);

    pool.soft_delete_unused();
    let purged = pool.purge_trash();
    assert_eq!(purged.len(), 2);
    assert!(pool.is_empty());
}

#[test]
fn persistence_fnv1a_roundtrip_and_tamper_detection() {
    let mut snapshot = RecordingPipelineSnapshot::default();
    snapshot.punch_config.enabled = true;
    snapshot.punch_config.punch_in_tick = 960;
    snapshot.punch_config.punch_out_tick = 7_680;
    snapshot.latency_config.measured_round_trip_frames = Some(512);

    let encoded = snapshot.to_verified_json().unwrap();
    let decoded = RecordingPipelineSnapshot::from_verified_json(&encoded).unwrap();
    assert_eq!(decoded, snapshot);

    let tampered = encoded.replace("7680", "7681");
    assert!(matches!(
        RecordingPipelineSnapshot::from_verified_json(&tampered),
        Err(RecordingPipelineError::ChecksumMismatch { .. })
    ));
    assert_ne!(fnv1a_64(b"take-a"), fnv1a_64(b"take-b"));
}
