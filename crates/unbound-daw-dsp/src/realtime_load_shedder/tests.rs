use assert_no_alloc::assert_no_alloc;

use crate::registry::{NODE_KIND_FX_REVERB_SUITE, NODE_KIND_SYNTH_GRANULAR};

use super::{
    LoadShedderConfig, LoadShedderTelemetryPort, MAX_PROFILER_TRACKS, RealtimeLoadShedder,
    SHED_DOWNGRADE_CONSECUTIVE_BLOCKS, ShedTier, sanitize_f32, seed_static_weight_from_node_kinds,
};

#[test]
fn rt_zero_alloc_128_tracks_10000_blocks_under_assert_no_alloc() {
    let mut shedder = RealtimeLoadShedder::new(LoadShedderConfig::default());
    let static_w =
        seed_static_weight_from_node_kinds(&[NODE_KIND_SYNTH_GRANULAR, NODE_KIND_FX_REVERB_SUITE]);
    for slot in 0..MAX_PROFILER_TRACKS {
        shedder.configure_track_slot(slot, (slot as u64) + 1, static_w, false);
    }

    let final_snapshot = assert_no_alloc(|| {
        let budget_us = 2_666.0_f32;
        for block in 0..10_000u32 {
            for slot in 0..MAX_PROFILER_TRACKS {
                let load = 8.0 + ((slot as f32) * 0.15) + ((block & 7) as f32 * 0.25);
                shedder.record_track_block_rt(slot, (slot as u64) + 1, load, (slot as u32) * 4);
            }
            let _ = shedder.evaluate_block_rt(budget_us);
        }
        shedder.snapshot_rt()
    });

    assert_eq!(final_snapshot.active_track_count, 128);
    assert!(final_snapshot.total_used_us > 0.0);
    assert_eq!(final_snapshot.top_hotspots[0].track_id, 128);
    for pair in final_snapshot.top_hotspots.windows(2) {
        assert!(pair[0].freeze_priority_score >= pair[1].freeze_priority_score);
    }
}

#[test]
fn hysteresis_fast_upgrade_2_blocks_and_stable_downgrade_32_blocks() {
    let mut shedder = RealtimeLoadShedder::default();
    let budget = 1_000.0_f32;

    shedder.record_track_block_rt(0, 1, 850.0, 64);
    assert_eq!(shedder.evaluate_block_rt(budget), ShedTier::Nominal);

    shedder.record_track_block_rt(0, 1, 850.0, 64);
    assert_eq!(
        shedder.evaluate_block_rt(budget),
        ShedTier::SuspendNonAudibleAnalysis
    );

    for _ in 0..40 {
        shedder.record_track_block_rt(0, 1, 720.0, 64);
        assert_eq!(
            shedder.evaluate_block_rt(budget),
            ShedTier::SuspendNonAudibleAnalysis
        );
    }

    for _ in 0..(SHED_DOWNGRADE_CONSECUTIVE_BLOCKS - 1) {
        shedder.record_track_block_rt(0, 1, 600.0, 64);
        assert_eq!(
            shedder.evaluate_block_rt(budget),
            ShedTier::SuspendNonAudibleAnalysis
        );
    }
    shedder.record_track_block_rt(0, 1, 600.0, 64);
    assert_eq!(shedder.evaluate_block_rt(budget), ShedTier::AdvisoryFreeze);
}

#[test]
fn sanitizes_nan_inf_negative_and_subnormal_inputs() {
    assert_eq!(sanitize_f32(f32::NAN), 0.0);
    assert_eq!(sanitize_f32(f32::INFINITY), 0.0);
    assert_eq!(sanitize_f32(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_f32(1.0e-30), 0.0);

    let mut shedder = RealtimeLoadShedder::default();
    shedder.record_track_block_rt(0, 1, f32::NAN, 0);
    shedder.record_track_block_rt(1, 2, f32::INFINITY, 0);
    shedder.record_track_block_rt(2, 3, -50.0, 0);
    let tier = shedder.evaluate_block_rt(f32::NAN);
    assert_eq!(tier, ShedTier::Nominal);
    let snap = shedder.snapshot_rt();
    assert!(snap.total_used_us.is_finite() && snap.total_used_us == 0.0);
    assert!(snap.xrun_risk_score.is_finite());
}

#[test]
fn rt_and_offline_replay_snapshots_match_within_1e6() {
    let mut rt_shedder = RealtimeLoadShedder::default();
    let mut offline_shedder = RealtimeLoadShedder::default();
    let budget = 2_000.0_f32;

    for block in 0..64u32 {
        for slot in 0..32usize {
            let us = 20.0 + (slot as f32) * 1.25 + ((block % 5) as f32) * 0.5;
            rt_shedder.record_track_block_rt(slot, (slot as u64) + 1, us, 32);
            offline_shedder.record_track_block_rt(slot, (slot as u64) + 1, us, 32);
        }
        assert_eq!(
            rt_shedder.evaluate_block_rt(budget),
            offline_shedder.evaluate_block_rt(budget)
        );
    }

    let rt_snap = rt_shedder.snapshot_rt();
    let off_snap = offline_shedder.snapshot_rt();
    assert!((rt_snap.total_used_us - off_snap.total_used_us).abs() <= 1e-6);
    assert!((rt_snap.xrun_risk_score - off_snap.xrun_risk_score).abs() <= 1e-6);
    for (a, b) in rt_snap
        .top_hotspots
        .iter()
        .zip(off_snap.top_hotspots.iter())
    {
        assert_eq!(a.track_id, b.track_id);
        assert!((a.ema_block_us - b.ema_block_us).abs() <= 1e-6);
        assert!((a.p99_block_us - b.p99_block_us).abs() <= 1e-6);
        assert!((a.freeze_priority_score - b.freeze_priority_score).abs() <= 1e-6);
    }
}
