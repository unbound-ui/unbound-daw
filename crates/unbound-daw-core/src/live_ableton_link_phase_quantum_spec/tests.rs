use super::*;
use std::collections::BTreeSet;

fn check_ok<T, E: fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    match res {
        Ok(val) => Ok(val),
        Err(err) => Err(format!("意外错误：{}", err)),
    }
}

fn check_err<T, E>(res: Result<T, E>) -> Result<E, String> {
    match res {
        Ok(_) => Err("预期返回错误但实际成功".to_string()),
        Err(err) => Ok(err),
    }
}

fn assert_close(actual: f64, target: f64, tol: f64) -> Result<(), String> {
    if (actual - target).abs() <= tol {
        Ok(())
    } else {
        Err(format!(
            "数值偏差过大：实际={}，目标={}，容差={}",
            actual, target, tol
        ))
    }
}

#[test]
fn test_timeline_bijection_beat_and_time() -> Result<(), String> {
    let timeline = check_ok(LinkTimeline::new(4.0, 1_000_000, 120.0))?;
    assert_close(timeline.micros_per_beat(), 500_000.0, 1e-9)?;
    assert_close(timeline.beat_at_time(1_000_000), 4.0, 1e-9)?;
    assert_close(timeline.beat_at_time(2_500_000), 7.0, 1e-9)?;
    assert_close(timeline.beat_at_time(0), 2.0, 1e-9)?;

    let t_at_10 = check_ok(timeline.time_at_beat(10.0))?;
    assert_eq!(t_at_10, 4_000_000);
    assert_close(timeline.beat_at_time(t_at_10), 10.0, 1e-9)?;

    let t_at_neg = check_ok(timeline.time_at_beat(-2.0))?;
    assert_eq!(t_at_neg, -2_000_000);
    assert_close(timeline.beat_at_time(t_at_neg), -2.0, 1e-9)?;
    Ok(())
}

#[test]
fn test_timeline_tempo_change_preserves_continuity() -> Result<(), String> {
    let mut timeline = check_ok(LinkTimeline::new(0.0, 0, 120.0))?;
    let beat_before = timeline.beat_at_time(2_000_000);
    assert_close(beat_before, 4.0, 1e-9)?;

    check_ok(timeline.set_tempo(60.0, 2_000_000))?;
    assert_close(timeline.beat_at_time(2_000_000), 4.0, 1e-9)?;
    assert_close(timeline.beat_at_time(4_000_000), 6.0, 1e-9)?;
    assert_eq!(timeline.time_origin_us(), 2_000_000);
    assert_close(timeline.beat_origin(), 4.0, 1e-9)?;
    Ok(())
}

#[test]
fn test_phase_and_quantum_calculations_across_meters() -> Result<(), String> {
    let timeline = check_ok(LinkTimeline::new(0.0, 0, 120.0))?;

    assert_close(check_ok(timeline.phase_at_time(2_500_000, 4.0))?, 1.0, 1e-9)?;
    assert_close(check_ok(timeline.phase_at_time(2_500_000, 3.0))?, 2.0, 1e-9)?;
    assert_close(check_ok(timeline.phase_at_time(2_500_000, 6.0))?, 5.0, 1e-9)?;

    assert_eq!(check_ok(timeline.quantum_index_at_time(2_500_000, 4.0))?, 1);
    assert_eq!(check_ok(timeline.quantum_index_at_time(2_500_000, 3.0))?, 1);
    assert_eq!(check_ok(timeline.quantum_index_at_time(2_500_000, 6.0))?, 0);

    let neg_phase = check_ok(timeline.phase_at_time(-250_000, 4.0))?;
    assert_close(neg_phase, 3.5, 1e-9)?;

    let next_q4 = check_ok(timeline.time_at_next_quantum_boundary(2_500_000, 4.0))?;
    assert_eq!(next_q4, 4_000_000);
    assert_close(check_ok(timeline.phase_at_time(next_q4, 4.0))?, 0.0, 1e-9)?;
    Ok(())
}

#[test]
fn test_request_beat_at_time_forward_and_anti_regression() -> Result<(), String> {
    let mut timeline_forward = check_ok(LinkTimeline::new(0.0, 0, 120.0))?;
    let report_forward = check_ok(timeline_forward.request_beat_at_time(0.0, 3_900_000, 4.0))?;
    assert_close(report_forward.previous_beat, 7.8, 1e-9)?;
    assert_close(report_forward.applied_beat, 8.0, 1e-9)?;
    assert_close(report_forward.phase_delta_beats, 0.2, 1e-9)?;
    assert!(!report_forward.prevented_backward_jump);
    assert!(!report_forward.forced);
    assert_close(
        check_ok(timeline_forward.phase_at_time(3_900_000, 4.0))?,
        0.0,
        1e-9,
    )?;

    let mut timeline_guard = check_ok(LinkTimeline::new(0.0, 0, 120.0))?;
    let report_guard = check_ok(timeline_guard.request_beat_at_time(0.0, 2_150_000, 4.0))?;
    assert_close(report_guard.previous_beat, 4.3, 1e-9)?;
    assert_close(report_guard.applied_beat, 8.0, 1e-9)?;
    assert!(report_guard.applied_beat >= report_guard.previous_beat);
    assert!(report_guard.prevented_backward_jump);
    assert!(!report_guard.forced);
    assert_close(
        check_ok(timeline_guard.phase_at_time(2_150_000, 4.0))?,
        0.0,
        1e-9,
    )?;
    Ok(())
}

#[test]
fn test_force_beat_at_time_allows_exact_jump() -> Result<(), String> {
    let mut timeline = check_ok(LinkTimeline::new(0.0, 0, 120.0))?;
    let report = check_ok(timeline.force_beat_at_time(1.5, 5_000_000, 4.0))?;
    assert_close(report.previous_beat, 10.0, 1e-9)?;
    assert_close(report.applied_beat, 1.5, 1e-9)?;
    assert_close(report.phase_delta_beats, -8.5, 1e-9)?;
    assert!(!report.prevented_backward_jump);
    assert!(report.forced);
    assert_close(timeline.beat_at_time(5_000_000), 1.5, 1e-9)?;
    assert_close(check_ok(timeline.phase_at_time(5_000_000, 4.0))?, 1.5, 1e-9)?;
    Ok(())
}

#[test]
fn test_start_stop_sync_negotiation_and_tie_breakers() -> Result<(), String> {
    let mut ctrl = check_ok(StartStopSyncController::new(true, "node-a", 1_000))?;
    let local_started = check_ok(ctrl.local_set_playing(true, 2_000, "node-a"))?;
    assert!(local_started.is_playing);
    assert_eq!(local_started.revision, 1);

    let stale = check_ok(ctrl.negotiate_remote_state(StartStopState {
        is_playing: false,
        time_us: 1_500,
        origin_peer_id: "node-b".to_string(),
        revision: 9,
    }))?;
    assert!(matches!(
        stale,
        TransportNegotiationResult::IgnoredStale { .. }
    ));
    assert!(ctrl.state().is_playing);

    let tie_higher_rev = check_ok(ctrl.negotiate_remote_state(StartStopState {
        is_playing: false,
        time_us: 2_000,
        origin_peer_id: "node-b".to_string(),
        revision: 2,
    }))?;
    assert!(matches!(
        tie_higher_rev,
        TransportNegotiationResult::Accepted(_)
    ));
    assert!(!ctrl.state().is_playing);

    let tie_peer_id = check_ok(ctrl.negotiate_remote_state(StartStopState {
        is_playing: true,
        time_us: 2_000,
        origin_peer_id: "node-z".to_string(),
        revision: 2,
    }))?;
    assert!(matches!(
        tie_peer_id,
        TransportNegotiationResult::Accepted(_)
    ));
    assert!(ctrl.state().is_playing);

    let strict_err = check_err(ctrl.apply_strict_remote_state(StartStopState {
        is_playing: false,
        time_us: 1_000,
        origin_peer_id: "node-c".to_string(),
        revision: 10,
    }))?;
    assert!(matches!(
        strict_err,
        LiveLinkError::StaleStateTimestamp { .. }
    ));

    ctrl.set_enabled(false);
    let disabled_err = check_err(ctrl.negotiate_remote_state(StartStopState {
        is_playing: false,
        time_us: 5_000,
        origin_peer_id: "node-c".to_string(),
        revision: 3,
    }))?;
    assert_eq!(disabled_err, LiveLinkError::StartStopSyncDisabled);
    Ok(())
}

#[test]
fn test_clock_drift_median_smoother_rejects_spikes() -> Result<(), String> {
    let mut smoother = check_ok(ClockDriftSmoother::new(5, 0.5, 50_000))?;

    let e1 = check_ok(smoother.record_sample(1_000_000, 1_010_000))?;
    assert_eq!(e1.raw_offset_us, 10_000);
    assert_close(e1.median_offset_us, 10_000.0, 1e-9)?;
    assert_close(e1.smoothed_offset_us, 10_000.0, 1e-9)?;

    let _ = check_ok(smoother.record_sample(2_000_000, 2_010_200))?;
    let e_spike = check_ok(smoother.record_sample(3_000_000, 3_900_000))?;
    assert_eq!(e_spike.raw_offset_us, 900_000);
    assert_close(e_spike.median_offset_us, 10_200.0, 1e-9)?;
    assert!(e_spike.smoothed_offset_us < 10_500.0);

    let _ = check_ok(smoother.record_sample(4_000_000, 4_010_400))?;
    let e5 = check_ok(smoother.record_sample(5_000_000, 5_010_600))?;
    assert_close(e5.median_offset_us, 10_400.0, 1e-9)?;
    assert_eq!(smoother.sample_count(), 5);

    let session_t = smoother.to_session_time(6_000_000);
    assert_eq!(smoother.to_local_time(session_t), 6_000_000);
    Ok(())
}

#[test]
fn test_session_multi_peer_heartbeat_timeout_and_snapshot() -> Result<(), String> {
    let config = LiveLinkConfig {
        initial_tempo_bpm: 120.0,
        quantum: 4.0,
        peer_timeout_us: 3_000_000,
        drift_window_size: 5,
        smoothing_alpha: 0.5,
        max_step_us: 100_000,
        max_peers: 4,
        start_stop_sync_enabled: true,
    };
    let mut session = check_ok(LiveLinkSession::new("daw-host", 0, config))?;

    let _ =
        check_ok(session.register_or_heartbeat_peer("peer-1", 1_000_000, 1_004_000, 120.0, true))?;
    let _ =
        check_ok(session.register_or_heartbeat_peer("peer-2", 1_000_000, 1_008_000, 120.0, true))?;
    let _ =
        check_ok(session.register_or_heartbeat_peer("peer-3", 2_000_000, 2_012_000, 120.0, true))?;

    assert_eq!(session.active_peer_count(2_500_000), 3);
    assert_eq!(session.session_clock_offset_us(2_500_000), 8_000);

    let timed_out = session.prune_timed_out_peers(4_500_000);
    let mut wanted_timed_out = BTreeSet::new();
    wanted_timed_out.insert("peer-1".to_string());
    wanted_timed_out.insert("peer-2".to_string());
    assert_eq!(timed_out, wanted_timed_out);
    assert_eq!(session.active_peer_count(4_500_000), 1);

    check_ok(session.apply_remote_timeline_tempo("peer-3", 128.0, 4_500_000))?;
    let peer3 = check_ok(session.peer("peer-3"))?;
    assert_close(peer3.last_reported_tempo_bpm, 128.0, 1e-9)?;

    let snap = check_ok(session.capture_snapshot(4_500_000))?;
    assert_eq!(snap.active_peer_count, 1);
    assert_eq!(snap.smoothed_offset_us, 12_000);
    assert_close(snap.tempo_bpm, 128.0, 1e-9)?;
    assert!(snap.phase >= 0.0 && snap.phase < 4.0);
    Ok(())
}

#[test]
fn test_validation_errors_and_chinese_messages() -> Result<(), String> {
    let bounds_tempo = tempo_bpm_bounds();
    let bounds_quantum = quantum_bounds();
    assert!(bounds_tempo.0 < bounds_tempo.1);
    assert!(bounds_quantum.0 < bounds_quantum.1);

    let err_tempo = check_err(LinkTimeline::new(0.0, 0, 10.0))?;
    let err_nan = check_err(LinkTimeline::new(f64::NAN, 0, 120.0))?;
    let err_quantum = check_err(validate_quantum(0.0))?;
    let err_peer = check_err(StartStopSyncController::new(true, "   ", 0))?;
    let err_win = check_err(ClockDriftSmoother::new(0, 0.2, 1_000))?;
    let err_alpha = check_err(ClockDriftSmoother::new(3, 1.5, 1_000))?;
    let err_step = check_err(ClockDriftSmoother::new(3, 0.2, 0))?;

    let empty_smoother = check_ok(ClockDriftSmoother::new(3, 0.2, 1_000))?;
    let err_empty = check_err(empty_smoother.median_offset_us())?;

    let all_errors = [
        err_tempo,
        err_nan,
        err_quantum,
        err_peer,
        err_win,
        err_alpha,
        err_step,
        err_empty,
    ];
    for err in all_errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        assert!(!msg.chars().any(|c| c.is_ascii_alphabetic()));
    }
    Ok(())
}
