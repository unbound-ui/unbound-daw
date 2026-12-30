#[path = "../src/aux_send_matrix_dsp/mod.rs"]
mod aux_send_matrix_dsp;

use aux_send_matrix_dsp::{
    AuxSendMatrix, AuxSendMatrixConfig, CONVERGENCE_EPSILON, ChannelStripConfig,
    DEFAULT_CHANNELS, DEFAULT_SAFETY_CEILING, DEFAULT_SAMPLE_RATE, DEFAULT_SENDS,
    DEFAULT_SMOOTHING_MS, DENORMAL_THRESHOLD, DeterminismReport, MAX_GAIN_LINEAR,
    MAX_SAFETY_CEILING, MAX_SAMPLE_RATE, MAX_SMOOTHING_MS, MIN_GAIN_LINEAR, MIN_SAFETY_CEILING,
    MIN_SAMPLE_RATE, MIN_SMOOTHING_MS, MatrixError, OnePoleSmoother, SanitizeStats,
    SendRouteConfig, SendTapMode, audit_output_block, canonical_f32_bits, compute_frame_checksum,
    exp_neg_deterministic, fnv1a_update_u32, sanitize_and_clamp, sanitize_sample,
    sanitize_sample_tracked, smoothing_coeff,
};

const EPS: f32 = 1.0e-5;
const FNV_OFFSET_BASIS_EXPECTED: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_EXPECTED: u64 = 0x0100_0000_01b3;

fn assert_copy_send_sync<T: Copy + Clone + Send + Sync>() {}

fn manual_fnv1a_u32(mut hash: u64, value: u32) -> u64 {
    let bytes = value.to_le_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(FNV_PRIME_EXPECTED);
        i += 1;
    }
    hash
}

#[test]
fn type_traits_and_default_constants_hold() {
    assert_copy_send_sync::<AuxSendMatrix<DEFAULT_CHANNELS, DEFAULT_SENDS>>();
    assert_copy_send_sync::<AuxSendMatrixConfig>();
    assert_copy_send_sync::<ChannelStripConfig>();
    assert_copy_send_sync::<SendRouteConfig>();
    assert_copy_send_sync::<SendTapMode>();
    assert_copy_send_sync::<SanitizeStats>();
    assert_copy_send_sync::<DeterminismReport>();
    assert_copy_send_sync::<MatrixError>();
    assert_copy_send_sync::<OnePoleSmoother>();

    let cfg = AuxSendMatrixConfig::default();
    assert_eq!(cfg.sample_rate, DEFAULT_SAMPLE_RATE);
    assert_eq!(cfg.smoothing_ms, DEFAULT_SMOOTHING_MS);
    assert_eq!(cfg.safety_ceiling, DEFAULT_SAFETY_CEILING);
    assert!(!cfg.bypass);
    assert_eq!(SendTapMode::default(), SendTapMode::PostFader);
    assert_eq!(SendTapMode::PreFader.target_blend(), 0.0);
    assert_eq!(SendTapMode::PostFader.target_blend(), 1.0);

    let Ok(matrix) = AuxSendMatrix::<DEFAULT_CHANNELS, DEFAULT_SENDS>::new(cfg) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(matrix.config(), cfg);
    assert_eq!(matrix.stats(), SanitizeStats::new());
    assert!(matrix.is_settled());
}

#[test]
fn sanitize_helpers_clean_nan_inf_subnormal_and_preserve_boundaries() {
    assert_eq!(sanitize_sample(f32::NAN).to_bits(), 0.0f32.to_bits());
    assert_eq!(sanitize_sample(-f32::NAN).to_bits(), 0.0f32.to_bits());
    assert_eq!(sanitize_sample(f32::INFINITY).to_bits(), 0.0f32.to_bits());
    assert_eq!(
        sanitize_sample(f32::NEG_INFINITY).to_bits(),
        0.0f32.to_bits()
    );
    assert_eq!(sanitize_sample(0.0).to_bits(), 0.0f32.to_bits());
    assert_eq!(sanitize_sample(-0.0).to_bits(), 0.0f32.to_bits());

    let tiny_subnormal = f32::from_bits(1);
    assert!(tiny_subnormal.is_subnormal());
    assert_eq!(sanitize_sample(tiny_subnormal).to_bits(), 0.0f32.to_bits());
    assert_eq!(
        sanitize_sample(-tiny_subnormal).to_bits(),
        0.0f32.to_bits()
    );
    assert_eq!(
        sanitize_sample(DENORMAL_THRESHOLD * 0.99).to_bits(),
        0.0f32.to_bits()
    );
    assert_eq!(
        sanitize_sample(-DENORMAL_THRESHOLD * 0.99).to_bits(),
        0.0f32.to_bits()
    );
    assert_eq!(sanitize_sample(DENORMAL_THRESHOLD), DENORMAL_THRESHOLD);
    assert_eq!(sanitize_sample(-DENORMAL_THRESHOLD), -DENORMAL_THRESHOLD);
    assert_eq!(sanitize_sample(0.75), 0.75);
    assert_eq!(sanitize_sample(-0.75), -0.75);

    let mut stats = SanitizeStats::new();
    assert_eq!(sanitize_sample_tracked(f32::NAN, &mut stats), 0.0);
    assert_eq!(sanitize_sample_tracked(f32::INFINITY, &mut stats), 0.0);
    assert_eq!(sanitize_sample_tracked(f32::NEG_INFINITY, &mut stats), 0.0);
    assert_eq!(sanitize_sample_tracked(tiny_subnormal, &mut stats), 0.0);
    assert_eq!(sanitize_sample_tracked(-1.0e-35, &mut stats), 0.0);
    assert_eq!(sanitize_sample_tracked(0.0, &mut stats), 0.0);
    assert_eq!(sanitize_sample_tracked(-0.0, &mut stats).to_bits(), 0.0f32.to_bits());
    assert_eq!(sanitize_sample_tracked(0.5, &mut stats), 0.5);

    assert_eq!(stats.nan_count, 1);
    assert_eq!(stats.inf_count, 2);
    assert_eq!(stats.subnormal_count, 2);
    assert_eq!(stats.clamp_count, 0);
    assert_eq!(stats.total_sanitized(), 5);

    let mut extra = SanitizeStats {
        nan_count: u64::MAX,
        inf_count: 3,
        subnormal_count: 4,
        clamp_count: 5,
    };
    extra.merge_from(stats);
    assert_eq!(extra.nan_count, u64::MAX);
    assert_eq!(extra.inf_count, 5);
    assert_eq!(extra.subnormal_count, 6);
    assert_eq!(extra.clamp_count, 5);

    extra.reset();
    assert_eq!(extra, SanitizeStats::new());
}

#[test]
fn safety_ceiling_clamps_positive_negative_and_handles_invalid_ceiling() {
    let mut stats = SanitizeStats::new();
    assert_eq!(sanitize_and_clamp(2.0, 2.0, &mut stats), 2.0);
    assert_eq!(sanitize_and_clamp(-2.0, 2.0, &mut stats), -2.0);
    assert_eq!(stats.clamp_count, 0);

    assert_eq!(sanitize_and_clamp(2.001, 2.0, &mut stats), 2.0);
    assert_eq!(sanitize_and_clamp(-2.001, 2.0, &mut stats), -2.0);
    assert_eq!(stats.clamp_count, 2);

    assert_eq!(
        sanitize_and_clamp(DEFAULT_SAFETY_CEILING + 5.0, 0.0, &mut stats),
        DEFAULT_SAFETY_CEILING
    );
    assert_eq!(
        sanitize_and_clamp(-(DEFAULT_SAFETY_CEILING + 5.0), -1.0, &mut stats),
        -DEFAULT_SAFETY_CEILING
    );
    assert_eq!(
        sanitize_and_clamp(DEFAULT_SAFETY_CEILING + 1.0, f32::NAN, &mut stats),
        DEFAULT_SAFETY_CEILING
    );
    assert_eq!(
        sanitize_and_clamp(-(DEFAULT_SAFETY_CEILING + 1.0), f32::INFINITY, &mut stats),
        -DEFAULT_SAFETY_CEILING
    );
    assert_eq!(stats.clamp_count, 6);

    assert_eq!(sanitize_and_clamp(f32::NAN, 1.0, &mut stats), 0.0);
    assert_eq!(sanitize_and_clamp(f32::INFINITY, 1.0, &mut stats), 0.0);
    assert_eq!(sanitize_and_clamp(1.0e-38, 1.0, &mut stats), 0.0);
    assert_eq!(stats.nan_count, 1);
    assert_eq!(stats.inf_count, 1);
    assert_eq!(stats.subnormal_count, 1);
    assert_eq!(stats.clamp_count, 6);

    let Ok(mut matrix) = AuxSendMatrix::<4, 2>::new(AuxSendMatrixConfig {
        smoothing_ms: 0.0,
        safety_ceiling: MIN_SAFETY_CEILING,
        ..AuxSendMatrixConfig::default()
    }) else {
        assert_eq!(0, 1);
        return;
    };

    let mut ch = 0usize;
    while ch < 4 {
        assert!(matrix.set_send_gain(ch, 0, MAX_GAIN_LINEAR).is_ok());
        assert!(matrix.set_send_gain(ch, 1, 0.5).is_ok());
        ch += 1;
    }
    assert!(matrix.set_send_master_gain(0, 2.0).is_ok());
    assert!(matrix.set_send_master_gain(1, 1.0).is_ok());
    matrix.snap_all();

    let pos_out = matrix.process_frame(&[1.0, 1.0, 1.0, 1.0]);
    assert_eq!(pos_out[0], MIN_SAFETY_CEILING);
    assert_eq!(pos_out[1], MIN_SAFETY_CEILING);

    let neg_out = matrix.process_frame(&[-1.0, -1.0, -1.0, -1.0]);
    assert_eq!(neg_out[0], -MIN_SAFETY_CEILING);
    assert_eq!(neg_out[1], -MIN_SAFETY_CEILING);
    assert_eq!(matrix.stats().clamp_count, 4);

    let Ok(mut high_ceiling) = AuxSendMatrix::<2, 1>::new(AuxSendMatrixConfig {
        smoothing_ms: 0.0,
        safety_ceiling: MAX_SAFETY_CEILING,
        ..AuxSendMatrixConfig::default()
    }) else {
        assert_eq!(0, 1);
        return;
    };
    assert!(high_ceiling.set_send_gain(0, 0, MAX_GAIN_LINEAR).is_ok());
    assert!(high_ceiling.set_send_gain(1, 0, MAX_GAIN_LINEAR).is_ok());
    assert!(high_ceiling.set_send_master_gain(0, 2.0).is_ok());
    high_ceiling.snap_all();

    let out = high_ceiling.process_frame(&[2.0, 2.0]);
    assert_eq!(out[0], MAX_SAFETY_CEILING);
    assert_eq!(high_ceiling.stats().clamp_count, 1);
}

#[test]
fn matrix_sanitization_and_bypass_track_dirty_inputs() {
    let Ok(mut matrix) = AuxSendMatrix::<4, 2>::new(AuxSendMatrixConfig {
        smoothing_ms: 0.0,
        safety_ceiling: 1.25,
        bypass: false,
        ..AuxSendMatrixConfig::default()
    }) else {
        assert_eq!(0, 1);
        return;
    };

    let mut ch = 0usize;
    while ch < 4 {
        assert!(matrix.set_send_gain(ch, 0, 1.0).is_ok());
        assert!(matrix.set_send_gain(ch, 1, 0.5).is_ok());
        ch += 1;
    }
    matrix.snap_all();

    let dirty_block: [[f32; 4]; 3] = [
        [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-38],
        [f32::from_bits(2), -1.0e-35, 0.5, -0.5],
        [2.0, 2.0, 0.0, 0.0],
    ];
    let mut outputs = [[0.0f32; 2]; 3];
    let written = matrix.process_block(&dirty_block, &mut outputs);
    assert_eq!(written, 3);
    assert_eq!(outputs[0], [0.0, 0.0]);
    assert_eq!(outputs[1], [0.0, 0.0]);
    assert_eq!(outputs[2][0], 1.25);
    assert_eq!(outputs[2][1], 1.25);

    let report = audit_output_block(&outputs);
    assert!(report.is_clean());
    assert_eq!(report.frames_processed, 3);
    assert_eq!(report.peak_abs, 1.25);

    let stats = matrix.stats();
    assert_eq!(stats.nan_count, 1);
    assert_eq!(stats.inf_count, 2);
    assert_eq!(stats.subnormal_count, 3);
    assert_eq!(stats.clamp_count, 2);
    assert_eq!(stats.total_sanitized(), 6);

    matrix.set_bypass(true);
    let bypass_out = matrix.process_frame(&[f32::NAN, f32::INFINITY, 1.0e-39, 10.0]);
    assert_eq!(bypass_out, [0.0, 0.0]);
    let after_bypass = matrix.stats();
    assert_eq!(after_bypass.nan_count, 2);
    assert_eq!(after_bypass.inf_count, 3);
    assert_eq!(after_bypass.subnormal_count, 4);
    assert_eq!(after_bypass.clamp_count, 2);

    matrix.reset_state();
    assert_eq!(matrix.stats(), SanitizeStats::new());
}

#[test]
fn fnv1a_determinism_checksum_and_audit_report() {
    assert_eq!(canonical_f32_bits(0.0), 0.0f32.to_bits());
    assert_eq!(canonical_f32_bits(-0.0), 0.0f32.to_bits());
    assert_ne!(canonical_f32_bits(1.0), canonical_f32_bits(-1.0));

    let empty: [[f32; 2]; 0] = [];
    assert_eq!(compute_frame_checksum(&empty), FNV_OFFSET_BASIS_EXPECTED);
    let empty_report = audit_output_block(&empty);
    assert!(empty_report.is_clean());
    assert_eq!(empty_report.checksum, FNV_OFFSET_BASIS_EXPECTED);
    assert_eq!(empty_report.frames_processed, 0);
    assert_eq!(empty_report.peak_abs, 0.0);

    let mut expected = FNV_OFFSET_BASIS_EXPECTED;
    expected = manual_fnv1a_u32(expected, canonical_f32_bits(0.25));
    expected = manual_fnv1a_u32(expected, canonical_f32_bits(-0.0));
    expected = manual_fnv1a_u32(expected, canonical_f32_bits(-0.5));
    expected = manual_fnv1a_u32(expected, canonical_f32_bits(1.0));
    assert_eq!(
        fnv1a_update_u32(
            fnv1a_update_u32(
                fnv1a_update_u32(
                    fnv1a_update_u32(FNV_OFFSET_BASIS_EXPECTED, canonical_f32_bits(0.25)),
                    canonical_f32_bits(-0.0)
                ),
                canonical_f32_bits(-0.5)
            ),
            canonical_f32_bits(1.0)
        ),
        expected
    );

    let frames_neg_zero: [[f32; 2]; 2] = [[0.25, -0.0], [-0.5, 1.0]];
    let frames_pos_zero: [[f32; 2]; 2] = [[0.25, 0.0], [-0.5, 1.0]];
    let frames_reordered: [[f32; 2]; 2] = [[-0.5, 1.0], [0.25, 0.0]];

    assert_eq!(compute_frame_checksum(&frames_neg_zero), expected);
    assert_eq!(
        compute_frame_checksum(&frames_neg_zero),
        compute_frame_checksum(&frames_pos_zero)
    );
    assert_ne!(
        compute_frame_checksum(&frames_pos_zero),
        compute_frame_checksum(&frames_reordered)
    );

    let dirty_output: [[f32; 2]; 2] = [[f32::NAN, f32::INFINITY], [1.0e-35, -0.75]];
    let dirty_report = audit_output_block(&dirty_output);
    assert!(!dirty_report.is_clean());
    assert_eq!(dirty_report.frames_processed, 2);
    assert_eq!(dirty_report.non_finite_outputs, 2);
    assert_eq!(dirty_report.subnormal_outputs, 1);
    assert_eq!(dirty_report.peak_abs, 0.75);

    let inputs: [[f32; 4]; 12] = [
        [0.125, -0.25, 0.5, -0.75],
        [0.8, 0.4, -0.2, 0.1],
        [-0.0, 0.0, 0.3, -0.3],
        [f32::NAN, 0.6, -0.6, 0.2],
        [0.9, f32::NEG_INFINITY, 1.0e-36, -0.4],
        [0.5, -0.5, 0.5, -0.5],
        [0.2, 0.3, 0.4, 0.5],
        [-0.1, -0.2, -0.3, -0.4],
        [0.7, 0.1, -0.8, 0.2],
        [1.5, 1.5, 1.5, 1.5],
        [-2.0, -2.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 0.0],
    ];

    let cfg = AuxSendMatrixConfig {
        sample_rate: 44_100.0,
        smoothing_ms: 3.5,
        safety_ceiling: 2.5,
        bypass: false,
    };
    let Ok(mut m_whole) = AuxSendMatrix::<4, 3>::new(cfg) else {
        assert_eq!(0, 1);
        return;
    };
    let Ok(mut m_chunked) = AuxSendMatrix::<4, 3>::new(cfg) else {
        assert_eq!(0, 1);
        return;
    };

    for m in [&mut m_whole, &mut m_chunked] {
        assert!(m.set_channel_fader(0, 0.9).is_ok());
        assert!(m.set_channel_fader(1, 0.45).is_ok());
        assert!(m.set_channel_fader(2, 0.0).is_ok());
        assert!(m.set_send_gain(0, 0, 0.8).is_ok());
        assert!(m.set_send_gain(1, 1, 0.7).is_ok());
        assert!(m.set_send_gain(2, 2, 0.6).is_ok());
        assert!(m.set_send_gain(3, 0, 0.5).is_ok());
        assert!(m.set_send_tap_mode(2, 2, SendTapMode::PreFader).is_ok());
        assert!(m.set_send_master_gain(0, 1.5).is_ok());
        assert!(m.set_send_master_gain(1, 0.9).is_ok());
    }

    let mut out_whole = [[0.0f32; 3]; 12];
    assert_eq!(m_whole.process_block(&inputs, &mut out_whole), 12);

    let mut out_chunked = [[0.0f32; 3]; 12];
    assert_eq!(
        m_chunked.process_block(&inputs[..5], &mut out_chunked[..5]),
        5
    );
    assert_eq!(
        m_chunked.process_block(&inputs[5..], &mut out_chunked[5..]),
        7
    );

    let r_whole = audit_output_block(&out_whole);
    let r_chunked = audit_output_block(&out_chunked);
    assert!(r_whole.is_clean());
    assert_eq!(r_whole, r_chunked);
    assert_eq!(m_whole.stats(), m_chunked.stats());
}

#[test]
fn config_and_setter_validation_rejects_out_of_bounds_and_invalid_values() {
    let min_cfg = AuxSendMatrixConfig {
        sample_rate: MIN_SAMPLE_RATE,
        smoothing_ms: MIN_SMOOTHING_MS,
        safety_ceiling: MIN_SAFETY_CEILING,
        bypass: false,
    };
    let max_cfg = AuxSendMatrixConfig {
        sample_rate: MAX_SAMPLE_RATE,
        smoothing_ms: MAX_SMOOTHING_MS,
        safety_ceiling: MAX_SAFETY_CEILING,
        bypass: true,
    };
    assert!(min_cfg.validated().is_ok());
    assert!(max_cfg.validated().is_ok());

    let bad_sample_rates = [
        MIN_SAMPLE_RATE - 0.1,
        MAX_SAMPLE_RATE + 0.1,
        0.0,
        -48_000.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];
    for sr in bad_sample_rates {
        let res = AuxSendMatrix::<2, 2>::new(AuxSendMatrixConfig {
            sample_rate: sr,
            ..AuxSendMatrixConfig::default()
        });
        assert!(matches!(res, Err(MatrixError::InvalidSampleRate(_))));
    }

    let bad_smoothings = [
        MIN_SMOOTHING_MS - 0.01,
        MAX_SMOOTHING_MS + 0.01,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];
    for ms in bad_smoothings {
        let res = AuxSendMatrix::<2, 2>::new(AuxSendMatrixConfig {
            smoothing_ms: ms,
            ..AuxSendMatrixConfig::default()
        });
        assert!(matches!(res, Err(MatrixError::InvalidSmoothingMs(_))));
    }

    let bad_ceilings = [
        MIN_SAFETY_CEILING - 0.001,
        MAX_SAFETY_CEILING + 0.001,
        0.0,
        -1.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];
    for c in bad_ceilings {
        let res = AuxSendMatrix::<2, 2>::new(AuxSendMatrixConfig {
            safety_ceiling: c,
            ..AuxSendMatrixConfig::default()
        });
        assert!(matches!(res, Err(MatrixError::InvalidSafetyCeiling(_))));
    }

    let Ok(mut matrix) = AuxSendMatrix::<3, 2>::new(AuxSendMatrixConfig::default()) else {
        assert_eq!(0, 1);
        return;
    };

    for ms in bad_smoothings {
        assert!(matches!(
            matrix.set_smoothing_ms(ms),
            Err(MatrixError::InvalidSmoothingMs(_))
        ));
    }
    assert_eq!(matrix.config().smoothing_ms, DEFAULT_SMOOTHING_MS);

    let bad_gains = [
        MIN_GAIN_LINEAR - 0.001,
        MAX_GAIN_LINEAR + 0.001,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];
    for g in bad_gains {
        assert!(matches!(
            matrix.set_channel_fader(0, g),
            Err(MatrixError::InvalidGain(_))
        ));
        assert!(matches!(
            matrix.set_channel_config(
                0,
                ChannelStripConfig {
                    fader_gain: g,
                    muted: false,
                }
            ),
            Err(MatrixError::InvalidGain(_))
        ));
        assert!(matches!(
            matrix.set_send_master_gain(0, g),
            Err(MatrixError::InvalidGain(_))
        ));
        assert!(matches!(
            matrix.set_send_gain(0, 0, g),
            Err(MatrixError::InvalidGain(_))
        ));
        assert!(matches!(
            matrix.configure_route(
                0,
                0,
                SendRouteConfig {
                    gain: g,
                    muted: false,
                    tap_mode: SendTapMode::PostFader,
                }
            ),
            Err(MatrixError::InvalidGain(_))
        ));
    }

    assert!(matches!(
        matrix.set_channel_fader(99, f32::NAN),
        Err(MatrixError::InvalidGain(_))
    ));
    assert_eq!(
        matrix.set_channel_fader(3, 1.0),
        Err(MatrixError::ChannelOutOfBounds { index: 3, max: 3 })
    );
    assert_eq!(
        matrix.set_channel_mute(3, true),
        Err(MatrixError::ChannelOutOfBounds { index: 3, max: 3 })
    );
    assert_eq!(
        matrix.set_channel_config(3, ChannelStripConfig::default()),
        Err(MatrixError::ChannelOutOfBounds { index: 3, max: 3 })
    );
    assert_eq!(
        matrix.set_send_master_gain(2, 1.0),
        Err(MatrixError::SendOutOfBounds { index: 2, max: 2 })
    );
    assert_eq!(
        matrix.set_send_master_mute(2, true),
        Err(MatrixError::SendOutOfBounds { index: 2, max: 2 })
    );
    assert_eq!(
        matrix.set_send_gain(3, 0, 0.5),
        Err(MatrixError::ChannelOutOfBounds { index: 3, max: 3 })
    );
    assert_eq!(
        matrix.set_send_gain(0, 2, 0.5),
        Err(MatrixError::SendOutOfBounds { index: 2, max: 2 })
    );
    assert_eq!(
        matrix.set_send_mute(3, 0, true),
        Err(MatrixError::ChannelOutOfBounds { index: 3, max: 3 })
    );
    assert_eq!(
        matrix.set_send_mute(0, 2, true),
        Err(MatrixError::SendOutOfBounds { index: 2, max: 2 })
    );
    assert_eq!(
        matrix.set_send_tap_mode(3, 0, SendTapMode::PreFader),
        Err(MatrixError::ChannelOutOfBounds { index: 3, max: 3 })
    );
    assert_eq!(
        matrix.set_send_tap_mode(0, 2, SendTapMode::PreFader),
        Err(MatrixError::SendOutOfBounds { index: 2, max: 2 })
    );
    assert_eq!(
        matrix.configure_route(3, 0, SendRouteConfig::default()),
        Err(MatrixError::ChannelOutOfBounds { index: 3, max: 3 })
    );
    assert_eq!(
        matrix.configure_route(0, 2, SendRouteConfig::default()),
        Err(MatrixError::SendOutOfBounds { index: 2, max: 2 })
    );

    assert_eq!(matrix.channel_fader_value(3), None);
    assert_eq!(matrix.send_master_value(2), None);
    assert_eq!(matrix.route_gain_value(3, 0), None);
    assert_eq!(matrix.route_gain_value(0, 2), None);
    assert_eq!(matrix.route_tap_blend(3, 0), None);
    assert_eq!(matrix.route_tap_blend(0, 2), None);
    assert_eq!(matrix.route_tap_mode(3, 0), None);
    assert_eq!(matrix.route_tap_mode(0, 2), None);

    let Ok(mut empty) = AuxSendMatrix::<0, 0>::new(AuxSendMatrixConfig::default()) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(empty.process_frame(&[]), []);
    assert_eq!(
        empty.set_channel_fader(0, 0.5),
        Err(MatrixError::ChannelOutOfBounds { index: 0, max: 0 })
    );
    assert_eq!(
        empty.set_send_master_gain(0, 0.5),
        Err(MatrixError::SendOutOfBounds { index: 0, max: 0 })
    );
}

#[test]
fn routing_smoothing_block_truncation_and_smoother_edge_cases() {
    assert_eq!(exp_neg_deterministic(-5.0), 1.0);
    assert_eq!(exp_neg_deterministic(f32::NEG_INFINITY), 1.0);
    assert_eq!(exp_neg_deterministic(f32::INFINITY), 0.0);
    assert_eq!(exp_neg_deterministic(f32::NAN), 1.0);
    assert!(exp_neg_deterministic(100.0) >= 0.0);
    assert!(exp_neg_deterministic(100.0) < 1.0e-6);

    assert_eq!(smoothing_coeff(0.0, 10.0), 0.0);
    assert_eq!(smoothing_coeff(f32::NAN, 10.0), 0.0);
    assert_eq!(smoothing_coeff(48_000.0, -1.0), 0.0);
    assert_eq!(smoothing_coeff(48_000.0, f32::INFINITY), 0.0);

    let mut s = OnePoleSmoother::with_coeff(0.25, 0.5);
    s.set_target(f32::INFINITY);
    assert_eq!(s.target(), 0.25);
    s.snap_to(f32::NAN);
    assert_eq!(s.current(), 0.25);
    s.set_target(1.0);
    let step1 = s.next_sample();
    assert!((step1 - 0.625).abs() < EPS);
    s.snap_to_target();
    assert!((s.current() - 1.0).abs() <= CONVERGENCE_EPSILON);
    assert!(s.is_settled());

    let Ok(mut matrix) = AuxSendMatrix::<2, 2>::new(AuxSendMatrixConfig {
        sample_rate: 48_000.0,
        smoothing_ms: 10.0,
        safety_ceiling: 4.0,
        bypass: false,
    }) else {
        assert_eq!(0, 1);
        return;
    };
    assert!(matrix.set_smoothing_ms(0.0).is_ok());
    assert!(matrix.set_channel_fader(0, 0.5).is_ok());
    assert!(matrix.set_send_gain(0, 0, 1.0).is_ok());
    assert!(matrix.set_send_tap_mode(0, 0, SendTapMode::PostFader).is_ok());
    assert!(matrix.set_send_gain(0, 1, 1.0).is_ok());
    assert!(matrix.set_send_tap_mode(0, 1, SendTapMode::PreFader).is_ok());
    matrix.snap_all();

    let inputs = [[1.0f32, 0.0]; 5];
    let mut short_out = [[0.0f32; 2]; 2];
    assert_eq!(matrix.process_block(&inputs, &mut short_out), 2);
    assert!((short_out[0][0] - 0.5).abs() < EPS);
    assert!((short_out[0][1] - 1.0).abs() < EPS);
    assert_eq!(matrix.channel_fader_value(0), Some(0.5));
    assert_eq!(matrix.send_master_value(0), Some(1.0));
    assert_eq!(matrix.route_gain_value(0, 0), Some(1.0));
}
