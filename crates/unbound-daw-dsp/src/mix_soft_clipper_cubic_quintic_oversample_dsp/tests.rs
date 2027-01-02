use super::{
    ClipCurve, OversampleFactor, SoftClipperConfig, SoftClipperError, SoftClipperProcessor,
    StereoSoftClipper, apply_curve, db_to_linear, linear_to_db_approx, log2_approx, pow2_approx,
    shape_with_bias, soft_clip_cubic, soft_clip_quintic,
};

fn build_processor(config: SoftClipperConfig) -> SoftClipperProcessor {
    match SoftClipperProcessor::new(config) {
        Ok(proc) => proc,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            loop {}
        }
    }
}

#[test]
fn cubic_curve_is_odd_symmetric_and_bounded() {
    assert!((soft_clip_cubic(0.0)).abs() < 1.0e-6);
    assert!((soft_clip_cubic(1.5) - 1.0).abs() < 1.0e-5);
    assert!((soft_clip_cubic(-1.5) + 1.0).abs() < 1.0e-5);
    assert!((soft_clip_cubic(10.0) - 1.0).abs() < 1.0e-5);
    assert!((soft_clip_cubic(-10.0) + 1.0).abs() < 1.0e-5);

    let samples = [0.05_f32, 0.25, 0.5, 0.9, 1.2, 1.5, 3.0];
    for x in samples {
        let pos = soft_clip_cubic(x);
        let neg = soft_clip_cubic(-x);
        assert!((pos + neg).abs() < 1.0e-6);
        assert!(pos >= 0.0 && pos <= 1.0);
    }

    let eps = 1.0e-4_f32;
    let slope_zero = (soft_clip_cubic(eps) - soft_clip_cubic(-eps)) / (2.0 * eps);
    assert!((slope_zero - 1.0).abs() < 1.0e-2);
}

#[test]
fn quintic_curve_is_c2_smooth_odd_and_bounded() {
    assert!((soft_clip_quintic(0.0)).abs() < 1.0e-6);
    assert!((soft_clip_quintic(1.875) - 1.0).abs() < 1.0e-5);
    assert!((soft_clip_quintic(-1.875) + 1.0).abs() < 1.0e-5);
    assert!((soft_clip_quintic(12.0) - 1.0).abs() < 1.0e-5);
    assert!((soft_clip_quintic(-12.0) + 1.0).abs() < 1.0e-5);

    let samples = [0.05_f32, 0.3, 0.7, 1.1, 1.6, 1.875, 4.0];
    for x in samples {
        let pos = soft_clip_quintic(x);
        let neg = soft_clip_quintic(-x);
        assert!((pos + neg).abs() < 1.0e-6);
        assert!(pos >= 0.0 && pos <= 1.0);
    }

    let eps = 1.0e-4_f32;
    let slope_zero = (soft_clip_quintic(eps) - soft_clip_quintic(-eps)) / (2.0 * eps);
    assert!((slope_zero - 1.0).abs() < 1.0e-2);
}

#[test]
fn hybrid_curve_blends_between_cubic_and_quintic() {
    let x = 0.85_f32;
    let c = apply_curve(x, ClipCurve::Cubic, 0.5);
    let q = apply_curve(x, ClipCurve::Quintic, 0.5);
    let h0 = apply_curve(x, ClipCurve::Hybrid, 0.0);
    let h1 = apply_curve(x, ClipCurve::Hybrid, 1.0);
    let hmid = apply_curve(x, ClipCurve::Hybrid, 0.5);

    assert!((h0 - c).abs() < 1.0e-6);
    assert!((h1 - q).abs() < 1.0e-6);
    assert!((hmid - 0.5 * (c + q)).abs() < 1.0e-6);
}

#[test]
fn asymmetric_bias_keeps_zero_at_zero_and_breaks_symmetry() {
    let zero_out = shape_with_bias(0.0, 1.0, 0.25, ClipCurve::Cubic, 0.5);
    assert!(zero_out.abs() < 1.0e-6);

    let pos = shape_with_bias(0.6, 1.0, 0.25, ClipCurve::Cubic, 0.5);
    let neg = shape_with_bias(-0.6, 1.0, 0.25, ClipCurve::Cubic, 0.5);
    assert!((pos + neg).abs() > 1.0e-3);
}

#[test]
fn math_approximations_are_accurate() {
    assert!((pow2_approx(0.0) - 1.0).abs() < 1.0e-5);
    assert!((pow2_approx(1.0) - 2.0).abs() < 1.0e-4);
    assert!((pow2_approx(-1.0) - 0.5).abs() < 1.0e-4);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-4);
    assert!((db_to_linear(6.020_6) - 2.0).abs() < 5.0e-3);
    assert!((db_to_linear(-6.020_6) - 0.5).abs() < 5.0e-3);
    assert!((log2_approx(2.0) - 1.0).abs() < 1.0e-3);
    assert!((linear_to_db_approx(1.0)).abs() < 1.0e-3);
    assert!((linear_to_db_approx(2.0) - 6.020_6).abs() < 0.05);
}

#[test]
fn config_validation_reports_chinese_errors() {
    let mut cfg = SoftClipperConfig::default();
    cfg.sample_rate_hz = 100.0;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidSampleRate));
    assert!(!SoftClipperError::InvalidSampleRate.to_string().is_empty());

    let mut cfg = SoftClipperConfig::default();
    cfg.drive_db = 99.0;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidDrive));

    let mut cfg = SoftClipperConfig::default();
    cfg.threshold = 0.0;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidThreshold));

    let mut cfg = SoftClipperConfig::default();
    cfg.asymmetry_bias = 0.9;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidBias));

    let mut cfg = SoftClipperConfig::default();
    cfg.mix = 1.5;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidMix));

    let mut cfg = SoftClipperConfig::default();
    cfg.output_gain_db = -60.0;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidOutputGain));

    let mut cfg = SoftClipperConfig::default();
    cfg.quintic_blend = -0.1;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidQuinticBlend));

    let mut cfg = SoftClipperConfig::default();
    cfg.dc_block_cutoff_hz = 500.0;
    assert_eq!(cfg.validate(), Err(SoftClipperError::InvalidDcCutoff));

    assert_eq!(
        OversampleFactor::from_usize(3),
        Err(SoftClipperError::UnsupportedOversampleFactor)
    );
    assert_eq!(OversampleFactor::from_usize(4), Ok(OversampleFactor::X4));
}

#[test]
fn oversampling_x1_x2_x4_remain_finite_and_bounded() {
    let factors = [
        OversampleFactor::X1,
        OversampleFactor::X2,
        OversampleFactor::X4,
    ];
    for factor in factors {
        let mut cfg = SoftClipperConfig::default();
        cfg.oversample = factor;
        cfg.drive_db = 12.0;
        cfg.threshold = 0.8;
        cfg.asymmetry_bias = 0.15;
        cfg.curve = ClipCurve::Hybrid;
        let mut proc = build_processor(cfg);
        let mut max_abs = 0.0_f32;
        for n in 0..256 {
            let phase = (n as f32) * 0.23;
            let sample = phase.sin() * 1.2;
            let out = proc.process_sample(sample);
            assert!(out.is_finite());
            if out.abs() > max_abs {
                max_abs = out.abs();
            }
        }
        assert!(max_abs > 0.1);
        assert!(max_abs < 1.2);
    }
}

#[test]
fn dc_blocker_attenuates_static_offset_from_biased_clipping() {
    let mut cfg = SoftClipperConfig::default();
    cfg.oversample = OversampleFactor::X1;
    cfg.drive_db = 14.0;
    cfg.asymmetry_bias = 0.35;
    cfg.dc_block_enabled = true;
    cfg.dc_block_cutoff_hz = 40.0;
    let mut proc = build_processor(cfg);

    let mut sum = 0.0_f32;
    let total = 4000usize;
    let warmup = 2000usize;
    for n in 0..total {
        let phase = (n as f32) * 0.15;
        let sample = phase.sin() * 0.9;
        let out = proc.process_sample(sample);
        if n >= warmup {
            sum += out;
        }
    }
    let avg = sum / ((total - warmup) as f32);
    assert!(avg.abs() < 0.02);
}

#[test]
fn dry_mix_passes_signal_unchanged_and_updates_telemetry() {
    let mut cfg = SoftClipperConfig::default();
    cfg.oversample = OversampleFactor::X2;
    cfg.drive_db = 18.0;
    cfg.mix = 0.0;
    let mut proc = build_processor(cfg);

    let input = [0.0_f32, 0.25, -0.5, 0.75, -1.0];
    let mut output = [0.0_f32; 5];
    assert_eq!(proc.process_block(&input, &mut output), Ok(()));
    for i in 0..input.len() {
        assert!((input[i] - output[i]).abs() < 1.0e-6);
    }
    let tel = proc.telemetry();
    assert_eq!(tel.processed_samples, 5);
    assert!((tel.input_peak - 1.0).abs() < 1.0e-5);
    assert!(tel.clipped_sample_count > 0);
}

#[test]
fn block_mismatch_and_non_finite_inputs_are_safe() {
    let mut proc = build_processor(SoftClipperConfig::default());
    let input = [0.1_f32, 0.2];
    let mut short_out = [0.0_f32; 1];
    assert_eq!(
        proc.process_block(&input, &mut short_out),
        Err(SoftClipperError::BufferLengthMismatch)
    );

    let mut data = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.3];
    proc.process_in_place(&mut data);
    for sample in data {
        assert!(sample.is_finite());
    }
}

#[test]
fn stereo_clipper_processes_independent_channels() {
    let cfg = SoftClipperConfig::default();
    let stereo_res = StereoSoftClipper::new(cfg);
    assert!(stereo_res.is_ok());
    let mut stereo = match stereo_res {
        Ok(s) => s,
        Err(_) => return,
    };

    let l_in = [0.2_f32, 0.4, -0.3, 0.8];
    let r_in = [-0.2_f32, -0.4, 0.3, -0.8];
    let mut l_out = [0.0_f32; 4];
    let mut r_out = [0.0_f32; 4];
    assert_eq!(
        stereo.process_stereo_blocks(&l_in, &r_in, &mut l_out, &mut r_out),
        Ok(())
    );
    for i in 0..4 {
        assert!((l_out[i] + r_out[i]).abs() < 1.0e-5);
    }
    assert_eq!(stereo.left_telemetry().processed_samples, 4);
    assert_eq!(stereo.right_telemetry().processed_samples, 4);
    assert!(stereo.latency_samples() > 0);
}
