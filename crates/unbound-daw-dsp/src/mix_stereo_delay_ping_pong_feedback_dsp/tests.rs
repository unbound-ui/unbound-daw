use super::{
    FeedbackMatrix, OnePoleDamping, PingPongDelay, PingPongDelayError, PingPongDelayParams,
    PingPongRouting, StabilityClamp, StereoFrame,
};

fn base_params() -> PingPongDelayParams {
    PingPongDelayParams {
        sample_rate: 48_000.0,
        delay_left_samples: 4,
        delay_right_samples: 4,
        feedback: 0.5,
        cross_feedback: 1.0,
        damping_cutoff_hz: 12_000.0,
        mix: 1.0,
        clamp_limit: 1.0,
        routing: PingPongRouting::StereoCross,
    }
}

#[test]
fn ping_pong_alternates_left_to_right_to_left() {
    let mut params = base_params();
    params.damping_cutoff_hz = 23_900.0;
    params.feedback = 0.6;
    params.cross_feedback = 1.0;
    let mut delay: PingPongDelay<16> = match PingPongDelay::new(params) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message_zh());
            return;
        }
    };

    let mut out = [StereoFrame::default(); 16];
    let mut input = [StereoFrame::default(); 16];
    input[0] = StereoFrame::new(0.5, 0.0);
    let written = delay.process_block(&input, &mut out);
    assert_eq!(written, 16);

    assert!((out[4].left - 0.5).abs() < 1.0e-5);
    assert!(out[4].right.abs() < 1.0e-5);
    assert!(out[8].left.abs() < 1.0e-3);
    assert!(out[8].right > 0.25);
    assert!(out[12].left > 0.12);
    assert!(out[12].right.abs() < 1.0e-3);
}

#[test]
fn dual_mono_when_cross_feedback_is_zero() {
    let mut params = base_params();
    params.cross_feedback = 0.0;
    params.damping_cutoff_hz = 23_900.0;
    let mut delay: PingPongDelay<16> = match PingPongDelay::new(params) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message_zh());
            return;
        }
    };

    let mut input = [StereoFrame::default(); 12];
    let mut out = [StereoFrame::default(); 12];
    input[0] = StereoFrame::new(0.4, 0.0);
    let _ = delay.process_block(&input, &mut out);

    assert!(out[4].left > 0.35);
    assert!(out[4].right.abs() < 1.0e-6);
    assert!(out[8].left > 0.15);
    assert!(out[8].right.abs() < 1.0e-6);
}

#[test]
fn mono_sum_routing_injects_first_channel() {
    let mut params = base_params();
    params.routing = PingPongRouting::MonoSumRightFirst;
    let mut delay: PingPongDelay<16> = match PingPongDelay::new(params) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message_zh());
            return;
        }
    };

    let mut input = [StereoFrame::default(); 10];
    let mut out = [StereoFrame::default(); 10];
    input[0] = StereoFrame::new(0.6, 0.2);
    let _ = delay.process_block(&input, &mut out);

    assert!(out[4].left.abs() < 1.0e-6);
    assert!((out[4].right - 0.4).abs() < 1.0e-5);
    assert!(out[8].left > 0.1);
}

#[test]
fn damping_attenuates_high_frequency_energy() {
    let mut low_damp = match OnePoleDamping::new(48_000.0, 1_000.0) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "阻尼创建失败: {}", e.message_zh());
            return;
        }
    };
    let mut high_damp = match OnePoleDamping::new(48_000.0, 18_000.0) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "阻尼创建失败: {}", e.message_zh());
            return;
        }
    };

    assert!(low_damp.coefficient() > high_damp.coefficient());

    let mut low_energy = 0.0f32;
    let mut high_energy = 0.0f32;
    let mut idx = 0;
    while idx < 64 {
        let val = if idx % 2 == 0 { 0.8 } else { -0.8 };
        let frame = StereoFrame::new(val, val);
        let l_out = low_damp.process_frame(frame);
        let h_out = high_damp.process_frame(frame);
        low_energy += l_out.left * l_out.left;
        high_energy += h_out.left * h_out.left;
        idx += 1;
    }

    assert!(low_energy < high_energy * 0.25);
}

#[test]
fn stability_clamp_bounds_overload_and_sanitizes_non_finite() {
    let mut clamp = match StabilityClamp::new(1.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "钳位创建失败: {}", e.message_zh());
            return;
        }
    };

    let clean = clamp.process_sample(0.5);
    assert!((clean - 0.5).abs() < 1.0e-6);
    assert_eq!(clamp.clamp_hits(), 0);

    let hot_pos = clamp.process_sample(10.0);
    let hot_neg = clamp.process_sample(-10.0);
    assert!(hot_pos <= 1.0 && hot_pos > 0.75);
    assert!(hot_neg >= -1.0 && hot_neg < -0.75);
    assert_eq!(clamp.clamp_hits(), 2);

    let nan_out = clamp.process_sample(f32::NAN);
    let inf_out = clamp.process_sample(f32::INFINITY);
    assert_eq!(nan_out, 0.0);
    assert_eq!(inf_out, 0.0);
    assert_eq!(clamp.clamp_hits(), 4);
}

#[test]
fn long_feedback_loop_remains_finite_and_bounded() {
    let mut params = base_params();
    params.feedback = 0.985;
    params.cross_feedback = 0.9;
    params.damping_cutoff_hz = 4_000.0;
    params.clamp_limit = 1.0;
    let mut delay: PingPongDelay<32> = match PingPongDelay::new(params) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message_zh());
            return;
        }
    };

    let mut idx = 0;
    while idx < 512 {
        let drive = if idx < 16 { 2.0 } else { 0.0 };
        let out = delay.process_frame(StereoFrame::new(drive, -drive));
        assert!(out.is_finite());
        assert!(out.peak() <= 2.0);
        idx += 1;
    }

    assert!(delay.clamp_hits() > 0);
    assert!(delay.last_feedback_peak() <= 1.0);
}

#[test]
fn matrix_spectral_radius_and_validation() {
    let mat = match FeedbackMatrix::new(0.7, 0.5) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "矩阵创建失败: {}", e.message_zh());
            return;
        }
    };
    assert!((mat.direct_gain() - 0.35).abs() < 1.0e-6);
    assert!((mat.cross_gain() - 0.35).abs() < 1.0e-6);
    assert!((mat.spectral_radius() - 0.7).abs() < 1.0e-6);

    assert_eq!(
        FeedbackMatrix::new(0.99, 0.5),
        Err(PingPongDelayError::InvalidFeedback)
    );
    assert_eq!(
        FeedbackMatrix::new(0.5, 1.2),
        Err(PingPongDelayError::InvalidCrossFeedback)
    );
    assert_eq!(
        OnePoleDamping::new(48_000.0, 24_000.0),
        Err(PingPongDelayError::InvalidDampingCutoff)
    );
    assert_eq!(
        StabilityClamp::new(0.0),
        Err(PingPongDelayError::InvalidStabilityClamp)
    );
}

#[test]
fn parameter_validation_and_chinese_messages() {
    let mut bad_cap = base_params();
    bad_cap.delay_left_samples = 1;
    bad_cap.delay_right_samples = 1;
    assert_eq!(
        PingPongDelay::<1>::new(bad_cap).err(),
        Some(PingPongDelayError::InvalidCapacity)
    );

    let mut bad_delay = base_params();
    bad_delay.delay_left_samples = 16;
    assert_eq!(
        PingPongDelay::<16>::new(bad_delay).err(),
        Some(PingPongDelayError::InvalidDelaySamples)
    );

    let mut bad_mix = base_params();
    bad_mix.mix = -0.1;
    assert_eq!(
        PingPongDelay::<16>::new(bad_mix).err(),
        Some(PingPongDelayError::InvalidMix)
    );

    let from_ms = PingPongDelayParams::with_delay_ms(48_000.0, 10.0, 20.0);
    assert!(matches!(
        from_ms,
        Ok(p) if p.delay_left_samples == 480 && p.delay_right_samples == 960
    ));

    let err_msg = PingPongDelayError::InvalidFeedback.message_zh();
    assert!(!err_msg.is_empty());
    assert!(err_msg.contains("反馈"));
}

#[test]
fn reset_clears_delay_lines_and_stats() {
    let params = base_params();
    let mut delay: PingPongDelay<16> = match PingPongDelay::new(params) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message_zh());
            return;
        }
    };

    let _ = delay.process_frame(StereoFrame::new(5.0, -5.0));
    assert!(delay.clamp_hits() > 0);
    delay.reset();
    assert_eq!(delay.clamp_hits(), 0);
    assert_eq!(delay.last_feedback_peak(), 0.0);

    let mut idx = 0;
    while idx < 16 {
        let out = delay.process_frame(StereoFrame::default());
        assert_eq!(out, StereoFrame::default());
        idx += 1;
    }
}
