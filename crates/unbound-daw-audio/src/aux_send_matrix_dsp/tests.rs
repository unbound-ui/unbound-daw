use super::{
    AuxSendMatrix, AuxSendMatrixConfig, ChannelStripConfig, DENORMAL_THRESHOLD, MAX_GAIN_LINEAR,
    MAX_SAFETY_CEILING, MAX_SAMPLE_RATE, MAX_SMOOTHING_MS, MatrixError, OnePoleSmoother,
    SanitizeStats, SendRouteConfig, SendTapMode, audit_output_block, canonical_f32_bits,
    compute_frame_checksum, exp_neg_deterministic, sanitize_and_clamp, sanitize_sample,
    sanitize_sample_tracked, smoothing_coeff,
};

const EPS: f32 = 1.0e-5;

#[test]
fn config_and_index_validation_rejects_bad_inputs() {
    assert_eq!(
        AuxSendMatrix::<4, 2>::new(AuxSendMatrixConfig {
            sample_rate: 0.0,
            ..AuxSendMatrixConfig::default()
        })
        .err(),
        Some(MatrixError::InvalidSampleRate(0.0))
    );
    assert!(matches!(
        AuxSendMatrix::<4, 2>::new(AuxSendMatrixConfig {
            sample_rate: f32::NAN,
            ..AuxSendMatrixConfig::default()
        }),
        Err(MatrixError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        AuxSendMatrix::<4, 2>::new(AuxSendMatrixConfig {
            sample_rate: MAX_SAMPLE_RATE + 1.0,
            ..AuxSendMatrixConfig::default()
        }),
        Err(MatrixError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        AuxSendMatrix::<4, 2>::new(AuxSendMatrixConfig {
            smoothing_ms: -1.0,
            ..AuxSendMatrixConfig::default()
        }),
        Err(MatrixError::InvalidSmoothingMs(_))
    ));
    assert!(matches!(
        AuxSendMatrix::<4, 2>::new(AuxSendMatrixConfig {
            smoothing_ms: MAX_SMOOTHING_MS + 10.0,
            ..AuxSendMatrixConfig::default()
        }),
        Err(MatrixError::InvalidSmoothingMs(_))
    ));
    assert!(matches!(
        AuxSendMatrix::<4, 2>::new(AuxSendMatrixConfig {
            safety_ceiling: 0.0,
            ..AuxSendMatrixConfig::default()
        }),
        Err(MatrixError::InvalidSafetyCeiling(_))
    ));
    assert!(matches!(
        AuxSendMatrix::<4, 2>::new(AuxSendMatrixConfig {
            safety_ceiling: MAX_SAFETY_CEILING + 1.0,
            ..AuxSendMatrixConfig::default()
        }),
        Err(MatrixError::InvalidSafetyCeiling(_))
    ));

    let Ok(mut matrix) = AuxSendMatrix::<2, 2>::new(AuxSendMatrixConfig::default()) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(
        matrix.set_channel_fader(2, 1.0),
        Err(MatrixError::ChannelOutOfBounds { index: 2, max: 2 })
    );
    assert_eq!(
        matrix.set_send_gain(0, 2, 0.5),
        Err(MatrixError::SendOutOfBounds { index: 2, max: 2 })
    );
    assert_eq!(
        matrix.set_send_master_gain(2, 0.5),
        Err(MatrixError::SendOutOfBounds { index: 2, max: 2 })
    );
    assert!(matches!(
        matrix.set_send_gain(0, 0, MAX_GAIN_LINEAR + 0.5),
        Err(MatrixError::InvalidGain(_))
    ));
    assert!(matches!(
        matrix.set_channel_fader(0, -0.1),
        Err(MatrixError::InvalidGain(_))
    ));
    assert!(matches!(
        matrix.set_send_gain(0, 0, f32::INFINITY),
        Err(MatrixError::InvalidGain(_))
    ));
}

#[test]
fn pre_and_post_fader_routing_behavior() {
    let Ok(mut matrix) = AuxSendMatrix::<2, 2>::new(AuxSendMatrixConfig {
        smoothing_ms: 0.0,
        ..AuxSendMatrixConfig::default()
    }) else {
        assert_eq!(0, 1);
        return;
    };

    assert!(matrix.set_channel_fader(0, 0.25).is_ok());
    assert!(matrix.set_channel_fader(1, 0.5).is_ok());
    assert!(
        matrix
            .configure_route(
                0,
                0,
                SendRouteConfig {
                    gain: 0.8,
                    muted: false,
                    tap_mode: SendTapMode::PreFader,
                }
            )
            .is_ok()
    );
    assert!(
        matrix
            .configure_route(
                0,
                1,
                SendRouteConfig {
                    gain: 0.8,
                    muted: false,
                    tap_mode: SendTapMode::PostFader,
                }
            )
            .is_ok()
    );
    assert!(matrix.set_channel_mute(1, true).is_ok());
    assert!(
        matrix
            .configure_route(
                1,
                0,
                SendRouteConfig {
                    gain: 0.5,
                    muted: false,
                    tap_mode: SendTapMode::PreFader,
                }
            )
            .is_ok()
    );
    assert!(
        matrix
            .configure_route(
                1,
                1,
                SendRouteConfig {
                    gain: 0.5,
                    muted: false,
                    tap_mode: SendTapMode::PostFader,
                }
            )
            .is_ok()
    );
    matrix.snap_all();

    let out = matrix.process_frame(&[1.0, 2.0]);
    assert!((out[0] - (1.0 * 0.8 + 2.0 * 0.5)).abs() < EPS);
    assert!((out[1] - (1.0 * 0.25 * 0.8)).abs() < EPS);
}

#[test]
fn smooth_gain_transition_is_monotonic_and_converges() {
    let Ok(mut matrix) = AuxSendMatrix::<1, 1>::new(AuxSendMatrixConfig {
        sample_rate: 48_000.0,
        smoothing_ms: 5.0,
        ..AuxSendMatrixConfig::default()
    }) else {
        assert_eq!(0, 1);
        return;
    };

    assert!(matrix.set_send_gain(0, 0, 1.0).is_ok());
    let mut prev = 0.0f32;
    let mut i = 0usize;
    while i < 1_600 {
        let out = matrix.process_frame(&[1.0])[0];
        assert!(out >= prev);
        assert!(out <= 1.0 + EPS);
        prev = out;
        i += 1;
    }
    assert!((prev - 1.0).abs() < 1.0e-2);

    let mut j = 0usize;
    while j < 4_000 {
        let _ = matrix.process_frame(&[1.0]);
        j += 1;
    }
    assert!(matrix.is_settled());
    assert!((matrix.process_frame(&[1.0])[0] - 1.0).abs() < EPS);
}

#[test]
fn pre_post_tap_mode_crossfade_avoids_step_jump() {
    let Ok(mut matrix) = AuxSendMatrix::<1, 1>::new(AuxSendMatrixConfig {
        sample_rate: 48_000.0,
        smoothing_ms: 4.0,
        ..AuxSendMatrixConfig::default()
    }) else {
        assert_eq!(0, 1);
        return;
    };

    assert!(matrix.set_channel_fader(0, 0.0).is_ok());
    assert!(
        matrix
            .configure_route(
                0,
                0,
                SendRouteConfig {
                    gain: 1.0,
                    muted: false,
                    tap_mode: SendTapMode::PostFader,
                }
            )
            .is_ok()
    );
    matrix.snap_all();
    assert!(matrix.process_frame(&[1.0])[0].abs() < EPS);

    assert!(matrix.set_send_tap_mode(0, 0, SendTapMode::PreFader).is_ok());
    let first = matrix.process_frame(&[1.0])[0];
    assert!(first > 0.0);
    assert!(first < 0.1);

    let mut i = 0usize;
    while i < 3_000 {
        let _ = matrix.process_frame(&[1.0]);
        i += 1;
    }
    let settled = matrix.process_frame(&[1.0])[0];
    assert!((settled - 1.0).abs() < EPS);
    assert_eq!(matrix.route_tap_mode(0, 0), Some(SendTapMode::PreFader));
    let Some(blend) = matrix.route_tap_blend(0, 0) else {
        assert_eq!(0, 1);
        return;
    };
    assert!(blend.abs() < EPS);
}

#[test]
fn sanitize_helpers_and_matrix_clean_nan_inf_subnormal_and_clamp() {
    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(1.0e-35), 0.0);
    assert_eq!(sanitize_sample(DENORMAL_THRESHOLD * 0.5), 0.0);
    assert_eq!(sanitize_sample(0.25), 0.25);

    let mut stats = SanitizeStats::new();
    assert_eq!(sanitize_sample_tracked(f32::NAN, &mut stats), 0.0);
    assert_eq!(sanitize_sample_tracked(f32::INFINITY, &mut stats), 0.0);
    assert_eq!(sanitize_sample_tracked(1.0e-40, &mut stats), 0.0);
    assert_eq!(sanitize_and_clamp(10.0, 2.0, &mut stats), 2.0);
    assert_eq!(sanitize_and_clamp(-10.0, 2.0, &mut stats), -2.0);
    assert_eq!(stats.nan_count, 1);
    assert_eq!(stats.inf_count, 1);
    assert_eq!(stats.subnormal_count, 1);
    assert_eq!(stats.clamp_count, 2);
    assert_eq!(stats.total_sanitized(), 3);

    let Ok(mut matrix) = AuxSendMatrix::<3, 1>::new(AuxSendMatrixConfig {
        smoothing_ms: 0.0,
        safety_ceiling: 1.5,
        ..AuxSendMatrixConfig::default()
    }) else {
        assert_eq!(0, 1);
        return;
    };
    assert!(matrix.set_send_gain(0, 0, 1.0).is_ok());
    assert!(matrix.set_send_gain(1, 0, 1.0).is_ok());
    assert!(matrix.set_send_gain(2, 0, 1.0).is_ok());
    assert!(matrix.set_send_master_gain(0, 1.0).is_ok());
    matrix.snap_all();

    let out = matrix.process_frame(&[f32::NAN, f32::NEG_INFINITY, 1.0e-38]);
    assert_eq!(out[0], 0.0);
    let mstats = matrix.stats();
    assert_eq!(mstats.nan_count, 1);
    assert_eq!(mstats.inf_count, 1);
    assert_eq!(mstats.subnormal_count, 1);

    let clamped = matrix.process_frame(&[1.0, 1.0, 1.0]);
    assert_eq!(clamped[0], 1.5);
    assert_eq!(matrix.stats().clamp_count, 1);
}

#[test]
fn send_master_and_route_mutes_operate_independently() {
    let Ok(mut matrix) = AuxSendMatrix::<2, 2>::new(AuxSendMatrixConfig {
        smoothing_ms: 0.0,
        ..AuxSendMatrixConfig::default()
    }) else {
        assert_eq!(0, 1);
        return;
    };
    assert!(
        matrix
            .set_channel_config(
                0,
                ChannelStripConfig {
                    fader_gain: 1.0,
                    muted: false,
                }
            )
            .is_ok()
    );
    assert!(matrix.set_send_gain(0, 0, 0.5).is_ok());
    assert!(matrix.set_send_gain(1, 0, 0.5).is_ok());
    assert!(matrix.set_send_gain(0, 1, 1.0).is_ok());
    assert!(matrix.set_send_mute(0, 0, true).is_ok());
    assert!(matrix.set_send_master_gain(0, 2.0).is_ok());
    assert!(matrix.set_send_master_mute(1, true).is_ok());
    matrix.snap_all();

    let out = matrix.process_frame(&[1.0, 0.5]);
    assert!((out[0] - 0.5).abs() < EPS);
    assert_eq!(out[1], 0.0);
}

#[test]
fn bypass_outputs_silence_while_tracking_bad_inputs() {
    let Ok(mut matrix) = AuxSendMatrix::<2, 2>::new(AuxSendMatrixConfig {
        smoothing_ms: 0.0,
        bypass: true,
        ..AuxSendMatrixConfig::default()
    }) else {
        assert_eq!(0, 1);
        return;
    };
    assert!(matrix.set_send_gain(0, 0, 1.0).is_ok());
    matrix.snap_all();

    let out = matrix.process_frame(&[f32::NAN, 0.8]);
    assert_eq!(out, [0.0, 0.0]);
    assert_eq!(matrix.stats().nan_count, 1);

    matrix.set_bypass(false);
    let out_active = matrix.process_frame(&[0.5, 0.8]);
    assert!((out_active[0] - 0.5).abs() < EPS);
}

#[test]
fn deterministic_checksum_and_audit_match_across_runs() {
    let inputs: [[f32; 4]; 16] = [
        [0.1, -0.2, 0.3, -0.4],
        [0.5, 0.25, -0.75, 0.125],
        [0.0, -0.0, 0.9, -0.9],
        [0.33, 0.44, -0.55, 0.66],
        [f32::NAN, 0.2, 0.1, -0.1],
        [0.4, f32::INFINITY, -0.3, 0.2],
        [0.2, 0.2, 0.2, 0.2],
        [-0.5, 0.5, -0.5, 0.5],
        [0.15, -0.35, 0.45, -0.25],
        [0.8, -0.6, 0.4, -0.2],
        [0.05, 0.15, 0.25, 0.35],
        [-0.1, -0.2, -0.3, -0.4],
        [1.0e-35, 0.5, -0.5, 0.0],
        [0.7, -0.7, 0.3, -0.3],
        [0.6, 0.3, -0.6, -0.3],
        [0.0, 0.0, 0.0, 0.0],
    ];

    let mut out_a = [[0.0f32; 2]; 16];
    let mut out_b = [[0.0f32; 2]; 16];

    let cfg = AuxSendMatrixConfig {
        sample_rate: 48_000.0,
        smoothing_ms: 2.0,
        safety_ceiling: 2.0,
        bypass: false,
    };

    let Ok(mut m_a) = AuxSendMatrix::<4, 2>::new(cfg) else {
        assert_eq!(0, 1);
        return;
    };
    let Ok(mut m_b) = AuxSendMatrix::<4, 2>::new(cfg) else {
        assert_eq!(0, 1);
        return;
    };

    for m in [&mut m_a, &mut m_b] {
        assert!(m.set_channel_fader(0, 0.8).is_ok());
        assert!(m.set_channel_fader(1, 0.4).is_ok());
        assert!(m.set_send_gain(0, 0, 0.7).is_ok());
        assert!(m.set_send_gain(1, 0, 0.6).is_ok());
        assert!(m.set_send_gain(2, 1, 0.9).is_ok());
        assert!(m.set_send_gain(3, 1, 0.3).is_ok());
        assert!(m.set_send_tap_mode(0, 0, SendTapMode::PreFader).is_ok());
    }

    assert_eq!(m_a.process_block(&inputs, &mut out_a), 16);
    assert_eq!(m_b.process_block(&inputs, &mut out_b), 16);

    let report_a = audit_output_block(&out_a);
    let report_b = audit_output_block(&out_b);
    assert!(report_a.is_clean());
    assert_eq!(report_a, report_b);
    assert_eq!(report_a.checksum, compute_frame_checksum(&out_a));
    assert_eq!(canonical_f32_bits(0.0), canonical_f32_bits(-0.0));
}

#[test]
fn smoother_and_exp_neg_helper_behave_safely() {
    assert!((exp_neg_deterministic(0.0) - 1.0).abs() < EPS);
    let approx = exp_neg_deterministic(1.0);
    assert!((approx - 0.367_879_45).abs() < 1.0e-5);
    assert_eq!(exp_neg_deterministic(f32::INFINITY), 0.0);
    assert_eq!(exp_neg_deterministic(f32::NAN), 1.0);
    assert_eq!(smoothing_coeff(48_000.0, 0.0), 0.0);

    let mut smoother = OnePoleSmoother::new(0.0, 48_000.0, 2.0);
    smoother.set_target(f32::NAN);
    assert_eq!(smoother.target(), 0.0);
    smoother.set_target(1.0);
    let first = smoother.next_sample();
    assert!(first > 0.0 && first < 1.0);
    smoother.snap_to(0.5);
    assert_eq!(smoother.current(), 0.5);
    assert!(smoother.is_settled());
}
