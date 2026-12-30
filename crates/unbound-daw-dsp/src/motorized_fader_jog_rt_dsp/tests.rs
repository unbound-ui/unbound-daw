use assert_no_alloc::assert_no_alloc;

use super::{
    FADER_14BIT_MAX, FaderFeedbackDecision, JogShuttleConfig, JogShuttleIntegratorDsp,
    MAX_FADER_CHANNELS, MotorizedFaderBankDsp, MotorizedFaderChannelConfig,
    MotorizedFaderJogError,
};

fn default_jog_config(sample_rate_hz: f32) -> JogShuttleConfig {
    JogShuttleConfig {
        sample_rate_hz,
        ticks_per_revolution: 24,
        base_scrub_seconds_per_tick: 0.005,
        max_shuttle_speed_ratio: 16.0,
        accel_gain: 2.0,
        decay_time_ms: 40.0,
    }
}

#[test]
fn invalid_parameters_return_expected_errors() {
    assert_eq!(
        MotorizedFaderBankDsp::new(0.0).err(),
        Some(MotorizedFaderJogError::InvalidSampleRate(0))
    );
    assert_eq!(
        MotorizedFaderBankDsp::new(f32::NAN).err(),
        Some(MotorizedFaderJogError::InvalidSampleRate(0))
    );
    assert_eq!(
        MotorizedFaderBankDsp::new(f32::INFINITY).err(),
        Some(MotorizedFaderJogError::InvalidSampleRate(0))
    );
    assert_eq!(
        MotorizedFaderBankDsp::new(-48_000.0).err(),
        Some(MotorizedFaderJogError::InvalidSampleRate(0))
    );

    let Ok(mut bank) = MotorizedFaderBankDsp::new(48_000.0) else {
        panic!("expected valid bank");
    };
    assert_eq!(
        bank.set_touch(MAX_FADER_CHANNELS, true),
        Err(MotorizedFaderJogError::InvalidChannelIndex(
            MAX_FADER_CHANNELS
        ))
    );
    assert_eq!(
        bank.current_smoothed_norm(MAX_FADER_CHANNELS),
        Err(MotorizedFaderJogError::InvalidChannelIndex(
            MAX_FADER_CHANNELS
        ))
    );
    assert_eq!(
        bank.process_feedback(MAX_FADER_CHANNELS, 0.5, 0, 128),
        Err(MotorizedFaderJogError::InvalidChannelIndex(
            MAX_FADER_CHANNELS
        ))
    );
    assert_eq!(
        bank.set_channel_config(
            0,
            MotorizedFaderChannelConfig {
                sample_rate_hz: 48_000.0,
                smoothing_time_ms: -1.0,
                deadzone_counts: 8,
                touch_release_hold_ms: 20.0,
            }
        ),
        Err(MotorizedFaderJogError::InvalidSmoothingTime)
    );
    assert_eq!(
        bank.set_channel_config(
            0,
            MotorizedFaderChannelConfig {
                sample_rate_hz: 48_000.0,
                smoothing_time_ms: f32::NAN,
                deadzone_counts: 8,
                touch_release_hold_ms: 20.0,
            }
        ),
        Err(MotorizedFaderJogError::InvalidSmoothingTime)
    );

    let mut bad_jog = default_jog_config(48_000.0);
    bad_jog.ticks_per_revolution = 0;
    assert_eq!(
        JogShuttleIntegratorDsp::new(bad_jog).err(),
        Some(MotorizedFaderJogError::InvalidTicksPerRevolution)
    );
}

#[test]
fn touch_lock_and_release_hold_prevent_feedback_loops() {
    let Ok(mut bank) = MotorizedFaderBankDsp::new(48_000.0) else {
        panic!("expected valid bank");
    };
    let cfg = MotorizedFaderChannelConfig {
        sample_rate_hz: 48_000.0,
        smoothing_time_ms: 10.0,
        deadzone_counts: 8,
        touch_release_hold_ms: 10.0,
    };
    assert_eq!(bank.set_channel_config(0, cfg), Ok(()));
    assert_eq!(bank.set_touch(0, true), Ok(()));

    for _ in 0..16 {
        let decision = bank.process_feedback(0, 1.0, 4096, 128);
        assert_eq!(decision, Ok(FaderFeedbackDecision::HoldTouchLocked));
    }
    let Ok(norm) = bank.current_smoothed_norm(0) else {
        panic!("expected smoothed norm");
    };
    assert!((norm - 4096.0 / FADER_14BIT_MAX as f32).abs() < 1.0e-5);

    assert_eq!(bank.set_touch(0, false), Ok(()));
    assert_eq!(
        bank.process_feedback(0, 1.0, 4096, 256),
        Ok(FaderFeedbackDecision::HoldTouchLocked)
    );
    assert_eq!(
        bank.process_feedback(0, 1.0, 4096, 256),
        Ok(FaderFeedbackDecision::HoldTouchLocked)
    );
    let post_hold = bank.process_feedback(0, 1.0, 4096, 256);
    assert!(matches!(
        post_hold,
        Ok(FaderFeedbackDecision::EmitMotorTarget { .. })
    ));
}

#[test]
fn deadzone_suppresses_jitter_within_threshold() {
    let Ok(mut bank) = MotorizedFaderBankDsp::new(48_000.0) else {
        panic!("expected valid bank");
    };
    let cfg = MotorizedFaderChannelConfig {
        sample_rate_hz: 48_000.0,
        smoothing_time_ms: 0.0,
        deadzone_counts: 24,
        touch_release_hold_ms: 0.0,
    };
    assert_eq!(bank.set_channel_config(1, cfg), Ok(()));
    let target_norm = 8000.0 / FADER_14BIT_MAX as f32;
    assert_eq!(
        bank.process_feedback(1, target_norm, 0, 128),
        Ok(FaderFeedbackDecision::EmitMotorTarget { target_14bit: 8000 })
    );

    for jitter in [7976u16, 7990, 8000, 8012, 8024] {
        assert_eq!(
            bank.process_feedback(1, target_norm, jitter, 128),
            Ok(FaderFeedbackDecision::SuppressWithinDeadzone)
        );
    }

    let moved_norm = 8100.0 / FADER_14BIT_MAX as f32;
    assert_eq!(
        bank.process_feedback(1, moved_norm, 8000, 128),
        Ok(FaderFeedbackDecision::EmitMotorTarget { target_14bit: 8100 })
    );
}

#[test]
fn smoothing_converges_at_48k_and_96k() {
    for sr in [48_000.0_f32, 96_000.0_f32] {
        let Ok(mut bank) = MotorizedFaderBankDsp::new(sr) else {
            panic!("expected valid bank");
        };
        let cfg = MotorizedFaderChannelConfig {
            sample_rate_hz: sr,
            smoothing_time_ms: 10.0,
            deadzone_counts: 4,
            touch_release_hold_ms: 0.0,
        };
        assert_eq!(bank.set_channel_config(0, cfg), Ok(()));
        let mut prev = 0.0_f32;
        for _ in 0..400 {
            let _ = bank.process_feedback(0, 0.75, 0, 128);
            let Ok(curr) = bank.current_smoothed_norm(0) else {
                panic!("expected smoothed norm");
            };
            assert!(curr >= prev);
            assert!(curr <= 0.75 + 1.0e-5);
            prev = curr;
        }
        assert!((prev - 0.75).abs() < 1.0e-4);
    }
}

#[test]
fn sanitizes_nan_inf_and_subnormals() {
    let Ok(mut bank) = MotorizedFaderBankDsp::new(48_000.0) else {
        panic!("expected valid bank");
    };
    let _ = bank.process_feedback(0, f32::NAN, 60_000, 128);
    assert_eq!(bank.current_smoothed_norm(0), Ok(0.0));
    let _ = bank.process_feedback(0, f32::INFINITY, 0, 128);
    assert_eq!(bank.current_smoothed_norm(0), Ok(0.0));
    let _ = bank.process_feedback(0, 1.0e-38, 0, 128);
    assert_eq!(bank.current_smoothed_norm(0), Ok(0.0));

    let Ok(mut jog) = JogShuttleIntegratorDsp::new(default_jog_config(48_000.0)) else {
        panic!("expected valid jog");
    };
    let out_nan = jog.set_shuttle_ring(f32::NAN);
    assert_eq!(out_nan.instantaneous_speed_ratio, 0.0);
    assert!(!out_nan.shuttle_active);

    let out_inf = jog.push_jog_delta(2, f32::INFINITY);
    assert!(out_inf.delta_frames.is_finite());
    assert!(out_inf.instantaneous_speed_ratio.is_finite());
}

#[test]
fn jog_acceleration_shuttle_and_decay_behave_accurately() {
    let Ok(mut jog) = JogShuttleIntegratorDsp::new(default_jog_config(48_000.0)) else {
        panic!("expected valid jog");
    };
    let slow = jog.push_jog_delta(1, 100.0);
    jog.reset();
    let fast = jog.push_jog_delta(1, 5.0);
    assert!(fast.delta_frames > slow.delta_frames);
    assert!(fast.shuttle_active);

    jog.reset();
    let rev = jog.push_jog_delta(-2, 20.0);
    assert!(rev.delta_frames < 0.0);
    assert!(rev.instantaneous_speed_ratio < 0.0);

    let shuttle = jog.set_shuttle_ring(0.5);
    assert!((shuttle.instantaneous_speed_ratio - 8.0).abs() < 1.0e-4);
    assert!(shuttle.shuttle_active);

    let mut last = shuttle;
    for _ in 0..400 {
        last = jog.tick_decay(256);
    }
    assert!(last.instantaneous_speed_ratio.abs() < 1.0e-4);
    assert!(!last.shuttle_active);
}

#[test]
fn rt_hot_paths_perform_zero_heap_allocations() {
    let Ok(mut bank) = MotorizedFaderBankDsp::new(48_000.0) else {
        panic!("expected valid bank");
    };
    let Ok(mut jog) = JogShuttleIntegratorDsp::new(default_jog_config(48_000.0)) else {
        panic!("expected valid jog");
    };

    assert_no_alloc(|| {
        for ch in 0..MAX_FADER_CHANNELS {
            let _ = bank.process_feedback(ch, 0.5, 4000, 128);
            let _ = bank.current_smoothed_norm(ch);
        }
        let _ = bank.set_touch(0, true);
        let _ = bank.process_feedback(0, 0.9, 4000, 128);
        let _ = bank.set_touch(0, false);
        let _ = bank.process_feedback(0, 0.9, 4000, 128);

        let _ = jog.push_jog_delta(3, 8.0);
        let _ = jog.set_shuttle_ring(-0.25);
        for _ in 0..16 {
            let _ = jog.tick_decay(128);
        }
    });
}
