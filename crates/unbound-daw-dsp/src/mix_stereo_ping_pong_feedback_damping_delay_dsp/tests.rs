use super::{
    FeedbackMatrix2x2, OnePoleDampingState, PingPongDelayConfig, PingPongDelayError,
    StereoPingPongDelayDsp, soft_saturate_tanh,
};

fn base_config() -> PingPongDelayConfig {
    PingPongDelayConfig {
        sample_rate_hz: 48_000.0,
        delay_left_ms: 1.0,
        delay_right_ms: 1.0,
        feedback_gain: 0.6,
        cross_feed: 1.0,
        feedback_polarity_invert: false,
        damping_cutoff_hz: 4_000.0,
        saturation_drive: 1.0,
        dry_wet_mix: 1.0,
        input_pan: -1.0,
        stereo_width: 1.0,
    }
}

#[test]
fn validate_rejects_invalid_parameters_with_zh_messages() {
    let mut cfg = base_config();
    cfg.sample_rate_hz = 100.0;
    let err = cfg.validate(128).err();
    assert_eq!(err, Some(PingPongDelayError::InvalidSampleRate));
    assert!(err.is_some_and(|e| e.message_zh().contains("采样率")));

    let mut cfg = base_config();
    cfg.delay_left_ms = 50.0;
    assert_eq!(cfg.validate(128), Err(PingPongDelayError::InvalidDelayTime));

    let mut cfg = base_config();
    cfg.feedback_gain = 1.5;
    assert_eq!(
        cfg.validate(128),
        Err(PingPongDelayError::InvalidFeedbackMatrix)
    );

    let mut cfg = base_config();
    cfg.damping_cutoff_hz = 25_000.0;
    assert_eq!(
        cfg.validate(128),
        Err(PingPongDelayError::InvalidDampingCutoff)
    );

    let mut cfg = base_config();
    cfg.saturation_drive = 0.0;
    assert_eq!(
        cfg.validate(128),
        Err(PingPongDelayError::InvalidSaturationDrive)
    );

    let mut cfg = base_config();
    cfg.dry_wet_mix = 1.2;
    assert_eq!(cfg.validate(128), Err(PingPongDelayError::InvalidMix));

    let mut cfg = base_config();
    cfg.input_pan = -1.5;
    assert_eq!(cfg.validate(128), Err(PingPongDelayError::InvalidInputPan));

    let mut cfg = base_config();
    cfg.stereo_width = -0.1;
    assert_eq!(
        cfg.validate(128),
        Err(PingPongDelayError::InvalidStereoWidth)
    );

    let cfg = base_config();
    assert_eq!(
        cfg.validate(1),
        Err(PingPongDelayError::InvalidBufferCapacity)
    );
}

#[test]
fn ping_pong_cross_feedback_alternates_channels() {
    let mut cfg = base_config();
    cfg.delay_left_ms = 0.5;
    cfg.delay_right_ms = 0.5;
    cfg.damping_cutoff_hz = 20_000.0;
    cfg.feedback_gain = 0.7;
    cfg.cross_feed = 1.0;
    cfg.input_pan = -1.0;
    cfg.dry_wet_mix = 1.0;

    let mut dsp = match StereoPingPongDelayDsp::<256>::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let mut out_l = [0.0f32; 120];
    let mut out_r = [0.0f32; 120];
    let mut idx = 0;
    while idx < 120 {
        let in_l = if idx == 0 { 1.0 } else { 0.0 };
        let (ol, or) = dsp.process_frame(in_l, 0.0);
        out_l[idx] = ol;
        out_r[idx] = or;
        idx += 1;
    }

    assert!(out_l[24].abs() > 0.5);
    assert!(out_r[24].abs() < 0.05);

    assert!(out_r[48].abs() > 0.25);
    assert!(out_l[48].abs() < 0.05);

    assert!(out_l[72].abs() > 0.1);
    assert!(out_r[72].abs() < 0.05);
}

#[test]
fn feedback_matrix_blends_dual_mono_and_polarity_inversion() {
    let pure_mono = FeedbackMatrix2x2::from_params(0.5, 0.0, false);
    assert_eq!(pure_mono.apply(1.0, -0.4), (0.5, -0.2));
    assert!((pure_mono.max_row_l1_norm() - 0.5).abs() < 1.0e-6);

    let inverted_cross = FeedbackMatrix2x2::from_params(0.8, 1.0, true);
    assert_eq!(inverted_cross.apply(1.0, 0.5), (-0.4, -0.8));
    assert!((inverted_cross.max_row_l1_norm() - 0.8).abs() < 1.0e-6);

    let blended = FeedbackMatrix2x2::from_params(0.8, 0.5, false);
    assert_eq!(blended.apply(1.0, 0.0), (0.4, 0.4));
    assert!((blended.max_row_l1_norm() - 0.8).abs() < 1.0e-6);
}

#[test]
fn one_pole_damping_attenuates_high_frequency_energy() {
    let mut low_cut = OnePoleDampingState::new(1_000.0, 48_000.0);
    let mut high_cut = OnePoleDampingState::new(18_000.0, 48_000.0);

    let mut energy_low = 0.0f32;
    let mut energy_high = 0.0f32;
    let mut idx = 0;
    while idx < 256 {
        let nyquist = if idx % 2 == 0 { 1.0 } else { -1.0 };
        let yl = low_cut.process_left(nyquist);
        let yh = high_cut.process_left(nyquist);
        if idx >= 64 {
            energy_low += yl * yl;
            energy_high += yh * yh;
        }
        idx += 1;
    }

    assert!(energy_low < energy_high * 0.2);
}

#[test]
fn soft_saturation_prevents_divergence_under_over_unity_feedback() {
    let mut cfg = base_config();
    cfg.delay_left_ms = 0.25;
    cfg.delay_right_ms = 0.25;
    cfg.feedback_gain = 1.25;
    cfg.cross_feed = 1.0;
    cfg.damping_cutoff_hz = 12_000.0;
    cfg.saturation_drive = 2.0;
    cfg.dry_wet_mix = 1.0;

    let mut dsp = match StereoPingPongDelayDsp::<256>::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let mut max_abs = 0.0f32;
    let mut idx = 0;
    while idx < 4_000 {
        let in_l = if idx < 16 { 1.0 } else { 0.0 };
        let (ol, or) = dsp.process_frame(in_l, -in_l);
        assert!(ol.is_finite());
        assert!(or.is_finite());
        if ol.abs() > max_abs {
            max_abs = ol.abs();
        }
        if or.abs() > max_abs {
            max_abs = or.abs();
        }
        idx += 1;
    }

    assert!(max_abs <= 0.6);
    assert!(dsp.telemetry().saturation_engaged_frames > 0);
}

#[test]
fn soft_saturate_tanh_is_odd_bounded_and_passive() {
    assert_eq!(soft_saturate_tanh(0.0), 0.0);
    assert_eq!(soft_saturate_tanh(f32::NAN), 0.0);
    assert_eq!(soft_saturate_tanh(f32::INFINITY), 0.0);
    assert_eq!(soft_saturate_tanh(10.0), 1.0);
    assert_eq!(soft_saturate_tanh(-10.0), -1.0);
    let y_pos = soft_saturate_tanh(0.75);
    let y_neg = soft_saturate_tanh(-0.75);
    assert!((y_pos + y_neg).abs() < 1.0e-6);
    assert!(y_pos > 0.0 && y_pos <= 0.75);
}

#[test]
fn sanitizes_non_finite_inputs_and_counts_telemetry() {
    let mut dsp = match StereoPingPongDelayDsp::<128>::new(base_config()) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let (ol, or) = dsp.process_frame(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());
    assert_eq!(dsp.telemetry().sanitized_non_finite_samples, 2);
    assert_eq!(dsp.telemetry().processed_frames, 1);

    dsp.reset();
    assert_eq!(dsp.telemetry().processed_frames, 0);
    assert_eq!(dsp.telemetry().sanitized_non_finite_samples, 0);
}

#[test]
fn block_and_in_place_processing_match_and_check_lengths() {
    let cfg = base_config();
    let mut dsp_block = match StereoPingPongDelayDsp::<128>::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let mut dsp_inplace = match StereoPingPongDelayDsp::<128>::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let in_l = [0.5f32, -0.25, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0];
    let in_r = [0.2f32, 0.3, -0.1, 0.0, 0.0, 0.0, 0.0, 0.0];
    let mut out_l = [0.0f32; 8];
    let mut out_r = [0.0f32; 8];
    assert!(
        dsp_block
            .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );

    let mut ip_l = in_l;
    let mut ip_r = in_r;
    assert!(dsp_inplace.process_in_place(&mut ip_l, &mut ip_r).is_ok());

    assert_eq!(out_l, ip_l);
    assert_eq!(out_r, ip_r);

    let mut short = [0.0f32; 4];
    assert_eq!(
        dsp_block.process_block(&in_l, &in_r, &mut short, &mut out_r),
        Err(PingPongDelayError::MismatchedBlockLengths)
    );
    assert_eq!(
        dsp_inplace.process_in_place(&mut ip_l, &mut short),
        Err(PingPongDelayError::MismatchedBlockLengths)
    );
}
