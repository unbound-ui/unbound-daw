use super::{
    OutlierPolicy, PhaseAlignPolicy, TapSyncConfig, TapSyncError, TapSyncState, TimeoutResetPolicy,
    compute_ols_bpm, compute_phase_offset_beats, estimate_tap_tempo, reject_interval_outliers,
};

fn assert_close(actual: f64, target: f64, eps: f64) {
    assert!(
        (actual - target).abs() <= eps,
        "actual={actual}, target={target}, eps={eps}"
    );
}

#[test]
fn steady_taps_estimate_exact_bpm() {
    let config = TapSyncConfig::default();
    let taps = [100.0, 600.0, 1100.0, 1600.0, 2100.0];
    let estimate = match estimate_tap_tempo(&config, &taps) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_close(estimate.bpm, 120.0, 1e-6);
    assert_close(estimate.period_ms, 500.0, 1e-6);
    assert_close(estimate.r_squared, 1.0, 1e-9);
    assert_close(estimate.residual_rms_ms, 0.0, 1e-9);
    assert_eq!(estimate.valid_interval_count, 4);
    assert_eq!(estimate.rejected_interval_count, 0);
}

#[test]
fn outlier_rejection_drops_double_tap_and_missed_beat() {
    let config = TapSyncConfig::default();
    let taps = [
        0.0, 500.0, 1000.0, 1080.0, 1580.0, 2080.0, 3280.0, 3780.0, 4280.0,
    ];
    let estimate = match estimate_tap_tempo(&config, &taps) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(estimate.rejected_interval_count, 2);
    assert_eq!(estimate.valid_interval_count, 6);
    assert_close(estimate.bpm, 120.0, 1e-6);
}

#[test]
fn jittered_taps_converge_via_ols() {
    let config = TapSyncConfig::default();
    let taps = [0.0, 495.0, 1008.0, 1498.0, 2004.0, 2497.0, 3001.0];
    let estimate = match estimate_tap_tempo(&config, &taps) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_close(estimate.bpm, 120.0, 0.6);
    assert!(estimate.r_squared > 0.999);
    assert!(estimate.residual_rms_ms < 8.0);
}

#[test]
fn bpm_bounds_validation_and_clamping() {
    let config = TapSyncConfig {
        min_bpm: 60.0,
        max_bpm: 180.0,
        ..TapSyncConfig::default()
    };
    assert!(config.validate_bpm(120.0).is_ok());
    let low_err = config.validate_bpm(50.0);
    assert!(matches!(
        low_err,
        Err(TapSyncError::InvalidBpmEstimate { .. })
    ));
    let high_err = config.validate_bpm(200.0);
    assert!(matches!(
        high_err,
        Err(TapSyncError::InvalidBpmEstimate { .. })
    ));
    assert_eq!(config.clamp_bpm(30.0), Ok(60.0));
    assert_eq!(config.clamp_bpm(250.0), Ok(180.0));
}

#[test]
fn timeout_reset_clears_window_and_respects_policy() {
    let config = TapSyncConfig {
        timeout: TimeoutResetPolicy {
            timeout_ms: 1500.0,
            preserve_last_bpm: true,
            reset_phase_offset: true,
        },
        ..TapSyncConfig::default()
    };
    let mut state = TapSyncState::new(0.0);
    let _ = state.record_tap(&config, 0.0);
    let _ = state.record_tap(&config, 500.0);
    let first = match state.record_tap(&config, 1000.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(!first.timed_out_reset);
    assert!(first.estimate.is_some());
    assert!(state.last_bpm.is_some());

    let after_timeout = match state.record_tap(&config, 3000.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(after_timeout.timed_out_reset);
    assert!(after_timeout.estimate.is_none());
    assert_eq!(state.reset_count, 1);
    assert_eq!(state.taps_ms.len(), 1);
    assert!(state.last_bpm.is_some());
    assert_close(state.phase_offset_beats, 0.0, 1e-9);
}

#[test]
fn phase_alignment_offset_converges_over_steps() {
    let config = TapSyncConfig {
        phase: PhaseAlignPolicy {
            gain: 0.5,
            max_step_beats: 0.125,
            tolerance_beats: 0.01,
            grid_subdivision: 1,
        },
        ..TapSyncConfig::default()
    };
    let mut state = TapSyncState::new(0.0);
    let mut offset = 0.25;
    let mut steps = 0usize;
    while !state.converged && steps < 10 {
        let step = match state.step_phase_align(&config, offset) {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        assert!(step.applied_step_beats.abs() <= config.phase.max_step_beats + 1e-9);
        offset = step.remaining_offset_beats;
        steps += 1;
    }
    assert!(state.converged);
    assert!(steps >= 2);
}

#[test]
fn grid_phase_offset_wraps_to_half_beat() {
    let positive = match compute_phase_offset_beats(1100.0, 0.0, 120.0, 1) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_close(positive, 0.2, 1e-9);

    let negative = match compute_phase_offset_beats(1400.0, 0.0, 120.0, 1) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_close(negative, -0.2, 1e-9);
}

#[test]
fn invalid_inputs_return_simplified_chinese_errors() {
    let config = TapSyncConfig::default();
    let err = estimate_tap_tempo(&config, &[0.0, 500.0, 400.0]);
    match err {
        Err(detail) => {
            let msg = detail.to_string();
            assert!(msg.contains("未严格递增"));
            assert!(!msg.is_ascii());
        }
        Ok(_) => assert!(false, "应当返回单调性错误"),
    }

    let invalid_policy = OutlierPolicy {
        mad_scale: -1.0,
        ..OutlierPolicy::default()
    };
    assert!(matches!(
        reject_interval_outliers(&[500.0, 500.0], &invalid_policy),
        Err(TapSyncError::InvalidOutlierConfig { .. })
    ));

    let zero_var = compute_ols_bpm(&[(0.0, 100.0), (0.0, 200.0)], 40.0, 240.0);
    assert!(matches!(
        zero_var,
        Err(TapSyncError::ZeroVarianceRegression)
    ));
}
