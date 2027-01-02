use super::{
    CallbackSample, FadePhase, JackCallbackBudgetConfig, JackRecoveryError,
    JackXrunRecoveryController, RecoveryState, TripReason, XrunSlidingWindow,
};

fn build_controller(config: JackCallbackBudgetConfig) -> JackXrunRecoveryController {
    match JackXrunRecoveryController::new(config) {
        Ok(controller) => controller,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            loop {}
        }
    }
}

fn step_ok(
    controller: &mut JackXrunRecoveryController,
    sample: CallbackSample,
) -> super::CallbackAction {
    match controller.process_callback(sample) {
        Ok(action) => action,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            loop {}
        }
    }
}

#[test]
fn config_validation_rejects_invalid_parameters() {
    let mut cfg = JackCallbackBudgetConfig::default();
    assert_eq!(cfg.block_deadline_ns(), 2_666_666);

    cfg.sample_rate_hz = 1_000;
    assert!(matches!(
        cfg.validate(),
        Err(JackRecoveryError::InvalidSampleRate { .. })
    ));

    cfg = JackCallbackBudgetConfig::default();
    cfg.buffer_frames = 100;
    assert!(matches!(
        cfg.validate(),
        Err(JackRecoveryError::InvalidBufferFrames { .. })
    ));

    cfg = JackCallbackBudgetConfig::default();
    cfg.xrun_window_callbacks = 0;
    assert!(matches!(
        cfg.validate(),
        Err(JackRecoveryError::InvalidXrunWindow { .. })
    ));

    cfg = JackCallbackBudgetConfig::default();
    cfg.xrun_warn_threshold = 5;
    cfg.xrun_trip_threshold = 4;
    assert!(matches!(
        cfg.validate(),
        Err(JackRecoveryError::InvalidXrunThresholds { .. })
    ));

    cfg = JackCallbackBudgetConfig::default();
    cfg.dsp_load_warn_ppm = 950_000;
    cfg.dsp_load_trip_ppm = 900_000;
    assert!(matches!(
        cfg.validate(),
        Err(JackRecoveryError::InvalidDspLoadThresholds { .. })
    ));

    cfg = JackCallbackBudgetConfig::default();
    cfg.sustained_overload_callbacks = 0;
    assert!(matches!(
        cfg.validate(),
        Err(JackRecoveryError::InvalidOverloadCount { .. })
    ));

    cfg = JackCallbackBudgetConfig::default();
    cfg.max_recovery_attempts = 0;
    assert!(matches!(
        cfg.validate(),
        Err(JackRecoveryError::InvalidRecoveryParameters { .. })
    ));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        JackRecoveryError::InvalidSampleRate { sample_rate_hz: 1 },
        JackRecoveryError::InvalidBufferFrames { buffer_frames: 3 },
        JackRecoveryError::InvalidXrunWindow {
            window_callbacks: 0,
        },
        JackRecoveryError::InvalidXrunThresholds {
            warn: 4,
            trip: 2,
            window_callbacks: 8,
        },
        JackRecoveryError::InvalidDspLoadThresholds {
            warn_ppm: 900_000,
            trip_ppm: 800_000,
        },
        JackRecoveryError::InvalidOverloadCount {
            sustained_overload_callbacks: 0,
        },
        JackRecoveryError::InvalidRecoveryParameters {
            stable_callbacks: 0,
            max_attempts: 1,
        },
        JackRecoveryError::NonMonotonicSequence {
            expected_after: 10,
            got: 10,
        },
        JackRecoveryError::InvalidJackLoad {
            load_ppm: 1_100_000,
        },
        JackRecoveryError::ResetNotAllowed {
            state: RecoveryState::Normal,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn sliding_window_counts_and_expires_old_xruns() {
    let mut win = XrunSlidingWindow::new(4);
    assert_eq!(win.record(1, true), 1);
    assert_eq!(win.record(2, false), 1);
    assert_eq!(win.record(3, true), 2);
    assert_eq!(win.record(4, false), 2);
    assert_eq!(win.record(5, false), 1);
    assert_eq!(win.record(7, false), 0);
    assert_eq!(win.active_count(), 0);
}

#[test]
fn xrun_window_triggers_degraded_then_safe_mute_and_recovery() {
    let cfg = JackCallbackBudgetConfig {
        xrun_window_callbacks: 8,
        xrun_warn_threshold: 1,
        xrun_trip_threshold: 2,
        safe_mute_fade_out_callbacks: 2,
        recovery_fade_in_callbacks: 2,
        recovery_cooldown_callbacks: 2,
        stable_callbacks_for_recovery: 2,
        max_recovery_attempts: 2,
        ..JackCallbackBudgetConfig::default()
    };
    let mut ctrl = build_controller(cfg);
    assert_eq!(ctrl.config().sample_rate_hz, 48_000);
    assert_eq!(ctrl.state(), RecoveryState::Normal);

    let a1 = step_ok(
        &mut ctrl,
        CallbackSample {
            seq: 1,
            exec_time_ns: 500_000,
            xrun_occurred: true,
            jack_reported_load_ppm: None,
        },
    );
    assert_eq!(a1.state, RecoveryState::Degraded);
    assert_eq!(a1.window_xrun_count, 1);
    assert!(a1.state_changed);

    let a2 = step_ok(
        &mut ctrl,
        CallbackSample {
            seq: 2,
            exec_time_ns: 500_000,
            xrun_occurred: true,
            jack_reported_load_ppm: None,
        },
    );
    assert_eq!(a2.state, RecoveryState::SafeMuteTripped);
    assert_eq!(a2.active_trip_reason, Some(TripReason::XrunWindowExceeded));
    assert_eq!(a2.fade_phase, FadePhase::FadingOut);
    assert_eq!(a2.target_gain_ppm, 1_000_000);

    let mut samples = [0.5_f32, -0.5, f32::NAN, 1.0e-25];
    assert_eq!(ctrl.apply_fade_gain_f32(&mut samples), 4);
    assert_eq!(samples[2], 0.0);
    assert_eq!(samples[3], 0.0);

    let a3 = step_ok(
        &mut ctrl,
        CallbackSample {
            seq: 3,
            exec_time_ns: 200_000,
            xrun_occurred: false,
            jack_reported_load_ppm: None,
        },
    );
    assert_eq!(a3.state, RecoveryState::SafeMuteTripped);
    assert_eq!(a3.target_gain_ppm, 500_000);

    let a4 = step_ok(
        &mut ctrl,
        CallbackSample {
            seq: 4,
            exec_time_ns: 200_000,
            xrun_occurred: false,
            jack_reported_load_ppm: None,
        },
    );
    assert_eq!(a4.state, RecoveryState::RecoveryFadeIn);
    assert_eq!(a4.fade_phase, FadePhase::FadingIn);
    assert_eq!(a4.target_gain_ppm, 500_000);

    let a5 = step_ok(
        &mut ctrl,
        CallbackSample {
            seq: 5,
            exec_time_ns: 200_000,
            xrun_occurred: false,
            jack_reported_load_ppm: None,
        },
    );
    assert_eq!(a5.state, RecoveryState::Normal);
    assert_eq!(a5.fade_phase, FadePhase::Unity);
    assert_eq!(a5.target_gain_ppm, 1_000_000);

    let snap = ctrl.snapshot();
    assert_eq!(snap.total_callbacks, 5);
    assert_eq!(snap.total_xruns, 2);
    assert_eq!(snap.total_trips, 1);
    assert_eq!(snap.recovery_attempts, 1);
    assert_eq!(snap.successful_recoveries, 1);
    assert_eq!(
        snap.trip_counts_by_reason
            .get(&TripReason::XrunWindowExceeded)
            .copied(),
        Some(1)
    );
}

#[test]
fn sustained_dsp_overload_and_combined_trip_and_latch() {
    let cfg = JackCallbackBudgetConfig {
        xrun_window_callbacks: 8,
        xrun_warn_threshold: 2,
        xrun_trip_threshold: 2,
        dsp_load_warn_ppm: 700_000,
        dsp_load_trip_ppm: 900_000,
        sustained_overload_callbacks: 2,
        safe_mute_fade_out_callbacks: 0,
        recovery_fade_in_callbacks: 2,
        recovery_cooldown_callbacks: 1,
        stable_callbacks_for_recovery: 1,
        max_recovery_attempts: 1,
        ..JackCallbackBudgetConfig::default()
    };
    let mut ctrl = build_controller(cfg);
    let batch = [
        CallbackSample {
            seq: 1,
            exec_time_ns: 2_500_000,
            xrun_occurred: false,
            jack_reported_load_ppm: Some(950_000),
        },
        CallbackSample {
            seq: 2,
            exec_time_ns: 2_500_000,
            xrun_occurred: false,
            jack_reported_load_ppm: Some(950_000),
        },
        CallbackSample {
            seq: 3,
            exec_time_ns: 200_000,
            xrun_occurred: false,
            jack_reported_load_ppm: None,
        },
        CallbackSample {
            seq: 4,
            exec_time_ns: 200_000,
            xrun_occurred: true,
            jack_reported_load_ppm: None,
        },
    ];
    let actions = match ctrl.evaluate_batch(&batch) {
        Ok(list) => list,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            loop {}
        }
    };
    assert_eq!(actions[0].state, RecoveryState::Degraded);
    assert_eq!(actions[1].state, RecoveryState::SafeMuteTripped);
    assert_eq!(
        actions[1].active_trip_reason,
        Some(TripReason::DspLoadOverload)
    );
    assert_eq!(actions[1].target_gain_ppm, 0);
    assert_eq!(actions[2].state, RecoveryState::RecoveryFadeIn);
    assert_eq!(actions[3].state, RecoveryState::FaultLatched);
    assert_eq!(
        actions[3].active_trip_reason,
        Some(TripReason::RecoveryProbeFailed)
    );

    let latched_action = step_ok(
        &mut ctrl,
        CallbackSample {
            seq: 5,
            exec_time_ns: 100_000,
            xrun_occurred: false,
            jack_reported_load_ppm: None,
        },
    );
    assert_eq!(latched_action.state, RecoveryState::FaultLatched);
    assert_eq!(latched_action.target_gain_ppm, 0);

    let reset = match ctrl.manual_reset() {
        Ok(action) => action,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            loop {}
        }
    };
    assert_eq!(reset.state, RecoveryState::Normal);
    assert!(matches!(
        ctrl.manual_reset(),
        Err(JackRecoveryError::ResetNotAllowed { .. })
    ));

    let combined = [
        CallbackSample {
            seq: 6,
            exec_time_ns: 2_600_000,
            xrun_occurred: true,
            jack_reported_load_ppm: None,
        },
        CallbackSample {
            seq: 7,
            exec_time_ns: 2_600_000,
            xrun_occurred: true,
            jack_reported_load_ppm: None,
        },
    ];
    let c_actions = match ctrl.evaluate_batch(&combined) {
        Ok(list) => list,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            loop {}
        }
    };
    assert_eq!(
        c_actions[1].active_trip_reason,
        Some(TripReason::CombinedXrunAndLoad)
    );
}

#[test]
fn sequence_and_load_guards_and_force_mute() {
    let mut ctrl = build_controller(JackCallbackBudgetConfig::default());
    let _ = step_ok(
        &mut ctrl,
        CallbackSample {
            seq: 10,
            exec_time_ns: 500_000,
            xrun_occurred: false,
            jack_reported_load_ppm: Some(300_000),
        },
    );
    assert!(matches!(
        ctrl.process_callback(CallbackSample {
            seq: 10,
            exec_time_ns: 100_000,
            xrun_occurred: false,
            jack_reported_load_ppm: None,
        }),
        Err(JackRecoveryError::NonMonotonicSequence { .. })
    ));
    assert!(matches!(
        ctrl.process_callback(CallbackSample {
            seq: 11,
            exec_time_ns: 100_000,
            xrun_occurred: false,
            jack_reported_load_ppm: Some(1_000_001),
        }),
        Err(JackRecoveryError::InvalidJackLoad { .. })
    ));

    let forced = ctrl.force_safe_mute();
    assert_eq!(forced.state, RecoveryState::SafeMuteTripped);
    assert_eq!(forced.active_trip_reason, Some(TripReason::ManualMute));
    assert!(forced.state_changed);
}
