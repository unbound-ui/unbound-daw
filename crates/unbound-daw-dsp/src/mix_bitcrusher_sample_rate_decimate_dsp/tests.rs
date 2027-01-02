use super::{BitcrusherConfig, BitcrusherError, BitcrusherProcessor, DitherMode, QuantizeMode};

#[test]
fn config_validation_rejects_out_of_range_and_non_finite() {
    let base = BitcrusherConfig::default();
    assert_eq!(base.validate(), Ok(()));

    let mut bad = base;
    bad.sample_rate_hz = 100.0;
    assert_eq!(bad.validate(), Err(BitcrusherError::InvalidSampleRate));

    bad = base;
    bad.sample_rate_hz = f32::NAN;
    assert_eq!(bad.validate(), Err(BitcrusherError::InvalidSampleRate));

    bad = base;
    bad.bit_depth = 0.5;
    assert_eq!(bad.validate(), Err(BitcrusherError::InvalidBitDepth));

    bad = base;
    bad.bit_depth = 32.0;
    assert_eq!(bad.validate(), Err(BitcrusherError::InvalidBitDepth));

    bad = base;
    bad.downsample_factor = 0.5;
    assert_eq!(
        bad.validate(),
        Err(BitcrusherError::InvalidDownsampleFactor)
    );

    bad = base;
    bad.drive_db = 48.0;
    assert_eq!(bad.validate(), Err(BitcrusherError::InvalidDriveDb));

    bad = base;
    bad.output_gain_db = -30.0;
    assert_eq!(bad.validate(), Err(BitcrusherError::InvalidOutputGainDb));

    bad = base;
    bad.mix = 1.2;
    assert_eq!(bad.validate(), Err(BitcrusherError::InvalidMix));

    bad = base;
    bad.dither_amount = 3.0;
    assert_eq!(bad.validate(), Err(BitcrusherError::InvalidDitherAmount));

    bad = base;
    bad.noise_shaping_coeff = 0.99;
    assert_eq!(
        bad.validate(),
        Err(BitcrusherError::InvalidNoiseShapingCoeff)
    );
}

#[test]
fn error_messages_and_enum_labels_are_chinese() {
    let errors = [
        BitcrusherError::InvalidSampleRate,
        BitcrusherError::InvalidBitDepth,
        BitcrusherError::InvalidDownsampleFactor,
        BitcrusherError::InvalidDriveDb,
        BitcrusherError::InvalidOutputGainDb,
        BitcrusherError::InvalidMix,
        BitcrusherError::InvalidDitherAmount,
        BitcrusherError::InvalidNoiseShapingCoeff,
        BitcrusherError::InvalidBufferLength,
    ];
    for err in errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
    assert!(!DitherMode::Off.label_zh().is_ascii());
    assert!(!DitherMode::Rpdf.label_zh().is_ascii());
    assert!(!DitherMode::Tpdf.label_zh().is_ascii());
    assert!(!DitherMode::NoiseShapedTpdf.label_zh().is_ascii());
    assert!(!QuantizeMode::MidTread.label_zh().is_ascii());
    assert!(!QuantizeMode::MidRiser.label_zh().is_ascii());
    assert!(!QuantizeMode::SymmetricTruncate.label_zh().is_ascii());
}

#[test]
fn zoh_decimation_holds_samples_deterministically() {
    let cfg = BitcrusherConfig {
        bit_depth: 24.0,
        downsample_factor: 4.0,
        dither_mode: DitherMode::Off,
        soft_clip_pre: false,
        ..BitcrusherConfig::default()
    };
    let Ok(mut proc) = BitcrusherProcessor::new(cfg) else {
        report_fail("初始化处理器失败");
        return;
    };

    let input = [0.1f32, 0.4, 0.7, 0.9, -0.5, -0.2, 0.0, 0.3];
    let mut out = [0.0f32; 8];
    for (i, sample) in input.iter().enumerate() {
        out[i] = proc.process_mono_sample(*sample);
    }

    assert!((out[0] - out[1]).abs() < 1e-6);
    assert!((out[1] - out[2]).abs() < 1e-6);
    assert!((out[2] - out[3]).abs() < 1e-6);
    assert!((out[4] - out[5]).abs() < 1e-6);
    assert!((out[5] - out[6]).abs() < 1e-6);
    assert!((out[6] - out[7]).abs() < 1e-6);
    assert!((out[0] - out[4]).abs() > 0.2);
    assert_eq!(proc.telemetry().hold_updates, 2);
    assert_eq!(proc.telemetry().processed_samples, 8);
}

#[test]
fn quantization_modes_reduce_resolution() {
    let cfg_mid = BitcrusherConfig {
        bit_depth: 2.0,
        downsample_factor: 1.0,
        dither_mode: DitherMode::Off,
        quantize_mode: QuantizeMode::MidTread,
        soft_clip_pre: false,
        ..BitcrusherConfig::default()
    };
    let Ok(mut mid) = BitcrusherProcessor::new(cfg_mid) else {
        report_fail("初始化中踏步处理器失败");
        return;
    };
    assert!((mid.process_mono_sample(0.24) - 0.0).abs() < 1e-5);
    assert!((mid.process_mono_sample(0.26) - 0.5).abs() < 1e-5);

    let cfg_riser = BitcrusherConfig {
        quantize_mode: QuantizeMode::MidRiser,
        ..cfg_mid
    };
    let Ok(mut riser) = BitcrusherProcessor::new(cfg_riser) else {
        report_fail("初始化中升沿处理器失败");
        return;
    };
    assert!((riser.process_mono_sample(0.01) - 0.25).abs() < 1e-5);
    assert!((riser.process_mono_sample(-0.01) - (-0.25)).abs() < 1e-5);

    let cfg_trunc = BitcrusherConfig {
        quantize_mode: QuantizeMode::SymmetricTruncate,
        ..cfg_mid
    };
    let Ok(mut trunc) = BitcrusherProcessor::new(cfg_trunc) else {
        report_fail("初始化截断处理器失败");
        return;
    };
    assert!((trunc.process_mono_sample(0.49) - 0.0).abs() < 1e-5);
    assert!((trunc.process_mono_sample(-0.49) - 0.0).abs() < 1e-5);
    assert!((trunc.process_mono_sample(0.51) - 0.5).abs() < 1e-5);
}

#[test]
fn dither_modes_are_reproducible_and_finite() {
    let modes = [
        DitherMode::Off,
        DitherMode::Rpdf,
        DitherMode::Tpdf,
        DitherMode::NoiseShapedTpdf,
    ];
    for mode in modes {
        let cfg = BitcrusherConfig {
            bit_depth: 4.0,
            downsample_factor: 1.0,
            dither_mode: mode,
            dither_amount: 1.0,
            noise_shaping_coeff: 0.6,
            seed: 42,
            ..BitcrusherConfig::default()
        };
        let Ok(mut a) = BitcrusherProcessor::new(cfg) else {
            report_fail("初始化抖动处理器A失败");
            return;
        };
        let Ok(mut b) = BitcrusherProcessor::new(cfg) else {
            report_fail("初始化抖动处理器B失败");
            return;
        };
        let mut diff_from_dry = false;
        for i in 0..64 {
            let x = ((i as f32) - 32.0) * 0.01;
            let (al, ar) = a.process_sample(x, -x);
            let (bl, br) = b.process_sample(x, -x);
            assert!(al.is_finite() && ar.is_finite());
            assert_eq!(al, bl);
            assert_eq!(ar, br);
            if (al - x).abs() > 1e-4 {
                diff_from_dry = true;
            }
        }
        assert!(diff_from_dry);
    }
}

#[test]
fn dry_mix_zero_passes_through_input_and_sanitizes_nan() {
    let cfg = BitcrusherConfig {
        mix: 0.0,
        bit_depth: 1.0,
        downsample_factor: 16.0,
        ..BitcrusherConfig::default()
    };
    let Ok(mut proc) = BitcrusherProcessor::new(cfg) else {
        report_fail("初始化干湿比处理器失败");
        return;
    };
    let (l, r) = proc.process_sample(0.37, -0.62);
    assert!((l - 0.37).abs() < 1e-6);
    assert!((r - (-0.62)).abs() < 1e-6);

    let (nl, nr) = proc.process_sample(f32::NAN, f32::INFINITY);
    assert_eq!(nl, 0.0);
    assert_eq!(nr, 0.0);
}

#[test]
fn buffer_apis_validate_lengths_and_process_stereo() {
    let cfg = BitcrusherConfig {
        bit_depth: 8.0,
        downsample_factor: 2.0,
        ..BitcrusherConfig::default()
    };
    let Ok(mut proc) = BitcrusherProcessor::new(cfg) else {
        report_fail("初始化缓冲处理器失败");
        return;
    };

    let mut left = [0.2f32, -0.3, 0.4, -0.5];
    let mut short_right = [0.1f32, -0.1];
    assert_eq!(
        proc.process_stereo_buffers(&mut left, &mut short_right),
        Err(BitcrusherError::InvalidBufferLength)
    );

    let mut right = [0.1f32, -0.2, 0.3, -0.4];
    assert_eq!(proc.process_stereo_buffers(&mut left, &mut right), Ok(()));
    assert!(left.iter().all(|v| v.is_finite()));
    assert!(right.iter().all(|v| v.is_finite()));

    let mut odd = [0.1f32, 0.2, 0.3];
    assert_eq!(
        proc.process_interleaved_stereo(&mut odd),
        Err(BitcrusherError::InvalidBufferLength)
    );

    let mut interleaved = [0.2f32, -0.2, 0.4, -0.4, 0.6, -0.6];
    assert_eq!(proc.process_interleaved_stereo(&mut interleaved), Ok(()));
    assert!(interleaved.iter().all(|v| v.is_finite()));
}

#[test]
fn reset_and_set_config_restore_state() {
    let cfg = BitcrusherConfig {
        bit_depth: 6.0,
        downsample_factor: 3.0,
        ..BitcrusherConfig::default()
    };
    let Ok(mut proc) = BitcrusherProcessor::new(cfg) else {
        report_fail("初始化重置测试处理器失败");
        return;
    };
    let first = proc.process_sample(0.5, -0.5);
    assert_eq!(proc.telemetry().processed_samples, 1);

    proc.reset();
    assert_eq!(proc.telemetry().processed_samples, 0);
    assert_eq!(proc.telemetry().hold_updates, 0);
    assert_eq!(proc.process_sample(0.5, -0.5), first);

    let mut bad = cfg;
    bad.bit_depth = 0.0;
    assert_eq!(proc.set_config(bad), Err(BitcrusherError::InvalidBitDepth));
    assert_eq!(proc.config(), cfg);
}

fn report_fail(msg: &str) {
    assert!(msg.is_empty(), "{msg}");
}
