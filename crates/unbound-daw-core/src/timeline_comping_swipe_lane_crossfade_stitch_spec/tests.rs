use super::{
    CompAlternativeId, CompGroupId, CompingStitchConfig, CompingStitchError, CompingSwipeEngine,
    CrossfadeCurveKind, PhaseLockMode, SeamAlignmentMode, SeamCrossfadePolicy, SliceEdge,
    SwipeRange, TakeLane, TakeLaneId, TakeMediaBounds, TrackId, evaluate_crossfade_gains,
    find_best_zero_crossing,
};
use core::f64::consts::TAU;
use std::collections::BTreeSet;

fn make_sine_wave(len: usize, freq_hz: f64, sample_rate_hz: f64, phase: f64) -> Vec<f64> {
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let t = (i as f64) / sample_rate_hz;
        out.push((TAU * freq_hz * t + phase).sin() * 0.5);
    }
    out
}

fn setup_two_take_engine(
    with_waveforms: bool,
) -> Result<(CompingSwipeEngine, TrackId, TakeLaneId, TakeLaneId), CompingStitchError> {
    let config = CompingStitchConfig::default();
    let mut engine = CompingSwipeEngine::new(config)?;
    let track_id = TrackId(1);
    engine.register_track(track_id, String::from("主唱轨"))?;

    let t1 = TakeLaneId(101);
    let t2 = TakeLaneId(102);
    let bounds = TakeMediaBounds::new(0, 48_000, 1_000, 1_000);

    let mut lane1 = TakeLane::new(t1, String::from("第一遍录音"), bounds.clone())?;
    let mut lane2 = TakeLane::new(t2, String::from("第二遍录音"), bounds)?;
    if with_waveforms {
        lane1 = lane1.with_waveform(make_sine_wave(50_000, 440.0, 48_000.0, 0.0))?;
        lane2 = lane2.with_waveform(make_sine_wave(50_000, 440.0, 48_000.0, 0.0))?;
    }
    engine.add_take_lane(track_id, lane1)?;
    engine.add_take_lane(track_id, lane2)?;
    Ok((engine, track_id, t1, t2))
}

#[test]
fn quick_swipe_creates_seams_and_merges_contiguous_same_take() {
    let Ok((mut engine, track_id, t1, t2)) = setup_two_take_engine(false) else {
        assert!(false);
        return;
    };

    let Ok(r_full) = SwipeRange::new(0, 48_000) else {
        assert!(false);
        return;
    };
    assert!(engine.apply_quick_swipe(track_id, t1, r_full).is_ok());

    let Ok(r_mid) = SwipeRange::new(12_000, 24_000) else {
        assert!(false);
        return;
    };
    assert!(engine.apply_quick_swipe(track_id, t2, r_mid).is_ok());

    let Some(track) = engine.tracks().get(&track_id) else {
        assert!(false);
        return;
    };
    let Some(alt) = track.active_alternative() else {
        assert!(false);
        return;
    };
    assert_eq!(alt.slices.len(), 3);
    assert_eq!(alt.seams.len(), 2);
    assert_eq!(alt.seams[0].boundary_sample, 12_000);
    assert_eq!(alt.seams[1].boundary_sample, 24_000);
    assert_eq!(alt.seams[0].effective_duration_samples, 480);

    assert!(engine.apply_quick_swipe(track_id, t1, r_mid).is_ok());
    let Some(track_after) = engine.tracks().get(&track_id) else {
        assert!(false);
        return;
    };
    let Some(alt_after) = track_after.active_alternative() else {
        assert!(false);
        return;
    };
    assert_eq!(alt_after.slices.len(), 1);
    assert_eq!(alt_after.slices[0].start_sample, 0);
    assert_eq!(alt_after.slices[0].end_sample, 48_000);
    assert!(alt_after.seams.is_empty());

    let audit = engine.audit_invariants();
    assert!(audit.is_clean());
    assert!(audit.format_summary_zh().contains("拼轨审计完成"));
}

#[test]
fn crossfade_curves_equal_power_linear_scurve_and_log_accuracy() {
    for step in 0..=100 {
        let p = (step as f64) / 100.0;
        let Ok((ep_out, ep_in)) = evaluate_crossfade_gains(CrossfadeCurveKind::EqualPower, p, 1.0)
        else {
            assert!(false);
            return;
        };
        let power_sum = ep_out * ep_out + ep_in * ep_in;
        assert!((power_sum - 1.0).abs() <= 1e-12);

        let Ok((lin_out, lin_in)) = evaluate_crossfade_gains(CrossfadeCurveKind::Linear, p, 1.0)
        else {
            assert!(false);
            return;
        };
        assert!((lin_out + lin_in - 1.0).abs() <= 1e-12);

        let Ok((sc_out, sc_in)) = evaluate_crossfade_gains(CrossfadeCurveKind::SCurve, p, 1.0)
        else {
            assert!(false);
            return;
        };
        assert!((sc_out + sc_in - 1.0).abs() <= 1e-12);

        let Ok((log_out, log_in)) =
            evaluate_crossfade_gains(CrossfadeCurveKind::Logarithmic, p, 1.5)
        else {
            assert!(false);
            return;
        };
        let log_power = log_out * log_out + log_in * log_in;
        assert!((log_power - 1.0).abs() <= 1e-12);
    }

    let err = evaluate_crossfade_gains(CrossfadeCurveKind::EqualPower, 1.2, 1.0);
    assert!(matches!(
        err,
        Err(CompingStitchError::CrossfadeGainInputOutOfRange { .. })
    ));
    let nan_err = evaluate_crossfade_gains(CrossfadeCurveKind::Linear, f64::NAN, 1.0);
    assert!(matches!(
        nan_err,
        Err(CompingStitchError::NonFiniteParameter)
    ));
}

#[test]
fn fifty_percent_slice_clamp_handle_clamp_and_neighbor_seam_non_overlap() {
    let mut cfg = CompingStitchConfig::default();
    cfg.default_policy.duration_ms = 50.0;
    cfg.default_policy.zero_cross_snap = false;
    cfg.min_slice_samples = 200;

    let Ok(mut engine) = CompingSwipeEngine::new(cfg) else {
        assert!(false);
        return;
    };
    let tid = TrackId(7);
    assert!(engine.register_track(tid, String::from("鼓组近场")).is_ok());

    let t1 = TakeLaneId(1);
    let t2 = TakeLaneId(2);
    let t3 = TakeLaneId(3);
    let tight_bounds = TakeMediaBounds::new(0, 10_000, 30, 30);

    let Ok(l1) = TakeLane::new(t1, String::from("遍次一"), tight_bounds.clone()) else {
        assert!(false);
        return;
    };
    let Ok(l2) = TakeLane::new(t2, String::from("遍次二"), tight_bounds.clone()) else {
        assert!(false);
        return;
    };
    let Ok(l3) = TakeLane::new(t3, String::from("遍次三"), tight_bounds) else {
        assert!(false);
        return;
    };
    assert!(engine.add_take_lane(tid, l1).is_ok());
    assert!(engine.add_take_lane(tid, l2).is_ok());
    assert!(engine.add_take_lane(tid, l3).is_ok());

    let Ok(r1) = SwipeRange::new(0, 10_000) else {
        assert!(false);
        return;
    };
    let Ok(r2) = SwipeRange::new(2_000, 2_400) else {
        assert!(false);
        return;
    };
    let Ok(r3) = SwipeRange::new(2_400, 3_000) else {
        assert!(false);
        return;
    };
    assert!(engine.apply_quick_swipe(tid, t1, r1).is_ok());
    assert!(engine.apply_quick_swipe(tid, t2, r2).is_ok());
    assert!(engine.apply_quick_swipe(tid, t3, r3).is_ok());

    let Some(track) = engine.tracks().get(&tid) else {
        assert!(false);
        return;
    };
    let Some(alt) = track.active_alternative() else {
        assert!(false);
        return;
    };
    assert_eq!(alt.seams.len(), 3);
    assert!(alt.seams[0].clamped_by_slice_half);
    assert!(alt.seams[0].effective_duration_samples <= 200);
    assert!(alt.seams[0].fade_end_sample <= alt.seams[1].fade_start_sample);
    assert!(alt.seams[1].fade_end_sample <= alt.seams[2].fade_start_sample);
    assert!(engine.audit_invariants().is_clean());
}

#[test]
fn zero_cross_snap_and_seamless_render_eliminate_click() {
    let Ok((mut engine, track_id, t1, t2)) = setup_two_take_engine(true) else {
        assert!(false);
        return;
    };

    let Ok(r1) = SwipeRange::new(0, 48_000) else {
        assert!(false);
        return;
    };
    let Ok(r2) = SwipeRange::new(10_013, 30_000) else {
        assert!(false);
        return;
    };
    assert!(engine.apply_quick_swipe(track_id, t1, r1).is_ok());
    assert!(engine.apply_quick_swipe(track_id, t2, r2).is_ok());

    let Some(track) = engine.tracks().get(&track_id) else {
        assert!(false);
        return;
    };
    let Some(alt) = track.active_alternative() else {
        assert!(false);
        return;
    };
    assert_eq!(alt.seams.len(), 2);
    assert!(alt.seams[0].zero_cross_snapped);

    let Some(l1) = track.take_lanes.get(&t1) else {
        assert!(false);
        return;
    };
    let Some(l2) = track.take_lanes.get(&t2) else {
        assert!(false);
        return;
    };
    let snapped = find_best_zero_crossing(l1, l2, 10_013, 240, 1, 47_999);
    assert!(snapped.is_some());

    let Ok(report) = engine.render_track_comp(track_id, 9_000, 11_000) else {
        assert!(false);
        return;
    };
    assert_eq!(report.samples.len(), 2_000);
    assert_eq!(report.seams_traversed, 1);
    assert!(report.peak_linear > 0.45 && report.peak_linear <= 0.72);
    assert!(report.max_seam_step_delta < 0.05);
}

#[test]
fn phase_locked_group_sync_and_skip_protected_behavior() {
    let Ok(mut engine) = CompingSwipeEngine::new(CompingStitchConfig::default()) else {
        assert!(false);
        return;
    };
    let kick = TrackId(10);
    let snare = TrackId(11);
    let oh = TrackId(12);
    assert!(engine.register_track(kick, String::from("底鼓")).is_ok());
    assert!(engine.register_track(snare, String::from("军鼓")).is_ok());
    assert!(engine.register_track(oh, String::from("吊顶麦")).is_ok());

    let bounds = TakeMediaBounds::new(0, 48_000, 512, 512);
    for &tid in &[kick, snare, oh] {
        let Ok(a) = TakeLane::new(TakeLaneId(1), String::from("遍次甲"), bounds.clone()) else {
            assert!(false);
            return;
        };
        let Ok(b) = TakeLane::new(TakeLaneId(2), String::from("遍次乙"), bounds.clone()) else {
            assert!(false);
            return;
        };
        assert!(engine.add_take_lane(tid, a).is_ok());
        assert!(engine.add_take_lane(tid, b).is_ok());
    }

    let mut members = BTreeSet::new();
    members.insert(kick);
    members.insert(snare);
    members.insert(oh);
    let gid = CompGroupId(1);
    assert!(
        engine
            .create_group(
                gid,
                String::from("鼓组相位锁定"),
                members,
                PhaseLockMode::PhaseLockedGroup
            )
            .is_ok()
    );

    assert!(engine.set_track_protection(oh, true, false).is_ok());
    let Ok(r_all) = SwipeRange::new(0, 48_000) else {
        assert!(false);
        return;
    };
    let strict_res = engine.apply_quick_swipe(kick, TakeLaneId(1), r_all);
    assert!(matches!(
        strict_res,
        Err(CompingStitchError::TrackProtected(TrackId(12)))
    ));

    assert!(engine.set_track_protection(oh, false, false).is_ok());
    let Ok(tx1) = engine.apply_quick_swipe(kick, TakeLaneId(1), r_all) else {
        assert!(false);
        return;
    };
    assert_eq!(tx1.affected_tracks.len(), 3);

    let Ok(r_mid) = SwipeRange::new(16_000, 32_000) else {
        assert!(false);
        return;
    };
    let Ok(tx2) = engine.apply_quick_swipe(snare, TakeLaneId(2), r_mid) else {
        assert!(false);
        return;
    };
    assert_eq!(tx2.affected_tracks.len(), 3);

    let audit = engine.audit_invariants();
    assert!(audit.is_clean());
    assert!(audit.phase_lock_drifts.is_empty());

    let Some(oh_seam_id) = engine
        .tracks()
        .get(&oh)
        .and_then(|t| t.active_alternative())
        .and_then(|a| a.seams.first())
        .map(|s| s.seam_id)
    else {
        assert!(false);
        return;
    };
    let Ok(tx3) = engine.slide_seam(oh, oh_seam_id, 18_000) else {
        assert!(false);
        return;
    };
    assert_eq!(tx3.affected_tracks.len(), 3);
    assert!(engine.audit_invariants().is_clean());
}

#[test]
fn undo_redo_roundtrip_and_alternative_protection() {
    let Ok((mut engine, track_id, t1, t2)) = setup_two_take_engine(false) else {
        assert!(false);
        return;
    };
    let initial_fp = engine.state_fingerprint();

    let Ok(r1) = SwipeRange::new(0, 48_000) else {
        assert!(false);
        return;
    };
    let Ok(r2) = SwipeRange::new(10_000, 20_000) else {
        assert!(false);
        return;
    };
    assert!(engine.apply_quick_swipe(track_id, t1, r1).is_ok());
    assert!(engine.apply_quick_swipe(track_id, t2, r2).is_ok());

    let Some(seam_id) = engine
        .tracks()
        .get(&track_id)
        .and_then(|t| t.active_alternative())
        .and_then(|a| a.seams.first())
        .map(|s| s.seam_id)
    else {
        assert!(false);
        return;
    };
    let custom_policy = SeamCrossfadePolicy {
        duration_ms: 18.0,
        curve: CrossfadeCurveKind::SCurve,
        alignment: SeamAlignmentMode::CustomBias,
        center_bias: 0.25,
        shape_tension: 1.2,
        zero_cross_snap: false,
        zero_cross_radius_ms: 3.0,
    };
    assert!(
        engine
            .set_seam_policy(track_id, seam_id, custom_policy)
            .is_ok()
    );
    let peak_fp = engine.state_fingerprint();
    assert_eq!(engine.undo_depth(), 3);

    assert!(engine.undo().is_ok());
    assert!(engine.undo().is_ok());
    assert!(engine.undo().is_ok());
    assert_eq!(engine.state_fingerprint(), initial_fp);
    assert!(matches!(
        engine.undo(),
        Err(CompingStitchError::NothingToUndo)
    ));

    assert!(engine.redo().is_ok());
    assert!(engine.redo().is_ok());
    assert!(engine.redo().is_ok());
    assert_eq!(engine.state_fingerprint(), peak_fp);
    assert!(matches!(
        engine.redo(),
        Err(CompingStitchError::NothingToRedo)
    ));

    let Ok(alt_b) = engine.create_alternative(track_id, String::from("拼轨方案乙"), true)
    else {
        assert!(false);
        return;
    };
    assert!(engine.set_alternative_pinned(track_id, alt_b, true).is_ok());
    assert!(matches!(
        engine.delete_alternative(track_id, alt_b),
        Err(CompingStitchError::CannotDeleteProtectedAlternative { .. })
    ));
    assert!(
        engine
            .set_alternative_pinned(track_id, alt_b, false)
            .is_ok()
    );
    assert!(engine.delete_alternative(track_id, alt_b).is_ok());
    assert!(matches!(
        engine.switch_alternative(track_id, CompAlternativeId(999)),
        Err(CompingStitchError::AlternativeNotFound { .. })
    ));
}

#[test]
fn split_trim_and_chinese_error_messages() {
    let Ok((mut engine, track_id, t1, _t2)) = setup_two_take_engine(false) else {
        assert!(false);
        return;
    };
    let Ok(r_full) = SwipeRange::new(0, 48_000) else {
        assert!(false);
        return;
    };
    assert!(engine.apply_quick_swipe(track_id, t1, r_full).is_ok());

    let Some(first_slice_id) = engine
        .tracks()
        .get(&track_id)
        .and_then(|t| t.active_alternative())
        .and_then(|a| a.slices.first())
        .map(|s| s.slice_id)
    else {
        assert!(false);
        return;
    };
    assert!(
        engine
            .split_slice_at(track_id, first_slice_id, 24_000)
            .is_ok()
    );

    let Ok(plan) = engine.compile_track_plan(track_id) else {
        assert!(false);
        return;
    };
    assert_eq!(plan.slices.len(), 2);
    assert!(plan.slice_at_sample(12_000).is_some());
    assert!(plan.slice_at_sample(36_000).is_some());

    assert!(
        engine
            .trim_slice_edge(track_id, first_slice_id, SliceEdge::Left, 4_000)
            .is_ok()
    );
    let Ok(plan2) = engine.compile_track_plan(track_id) else {
        assert!(false);
        return;
    };
    assert!(plan2.slice_at_sample(1_000).is_none());
    assert!(plan2.slice_at_sample(4_000).is_some());

    let bad_policy = SeamCrossfadePolicy {
        duration_ms: 80.0,
        ..SeamCrossfadePolicy::default()
    };
    let Err(err) = bad_policy.validate() else {
        assert!(false);
        return;
    };
    let msg = err.to_string();
    assert!(msg.contains("交叉淡变时长"));
    assert!(msg.contains("毫秒"));

    assert_eq!(CrossfadeCurveKind::EqualPower.label_zh(), "等功率交叉淡变");
    assert_eq!(SeamAlignmentMode::Centered.label_zh(), "边界居中对称");
    assert_eq!(
        PhaseLockMode::PhaseLockedGroup.label_zh(),
        "编组严格相位锁定"
    );
}
