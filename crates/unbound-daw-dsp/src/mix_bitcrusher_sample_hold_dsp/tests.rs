use super::{
    BitcrusherError, BitcrusherParams, BitcrusherProcessor, DitherMode, QuantizeMode,
    compute_hold_phase_increment, compute_quantization_step,
};

#[test]
fn rejects_invalid_parameters_with_chinese_messages() {
    let base = BitcrusherParams::default();

    let err_sr = BitcrusherProcessor::new(1_000.0, base).err();
    assert_eq!(err_sr, Some(BitcrusherError::InvalidSampleRate));
    if let Some(err) = err_sr {
        assert!(err.as_str().contains("采样率"));
    }

    let mut bad_bits = base;
    bad_bits.bit_depth = 0.5;
    let err_bits = BitcrusherProcessor::new(48_000.0, bad_bits).err();
    assert_eq!(err_bits, Some(BitcrusherError::InvalidBitDepth));
    if let Some(err) = err_bits {
        assert!(err.as_str().contains("位深"));
    }

    let mut bad_hold = base;
    bad_hold.hold_rate_hz = 96_000.0;
    let err_hold = BitcrusherProcessor::new(48_000.0, bad_hold).err();
    assert_eq!(err_hold, Some(BitcrusherError::InvalidHoldRate));
    if let Some(err) = err_hold {
        assert!(err.as_str().contains("保持频率"));
    }

    let mut bad_mix = base;
    bad_mix.mix = 1.5;
    let err_mix = BitcrusherProcessor::new(48_000.0, bad_mix).err();
    assert_eq!(err_mix, Some(BitcrusherError::InvalidMix));
    if let Some(err) = err_mix {
        assert!(err.as_str().contains("干湿混合"));
    }

    let mut bad_drive = base;
    bad_drive.drive = 0.0;
    assert_eq!(
        BitcrusherProcessor::new(48_000.0, bad_drive).err(),
        Some(BitcrusherError::InvalidDrive)
    );

    let mut bad_trim = base;
    bad_trim.output_trim = -0.1;
    assert_eq!(
        BitcrusherProcessor::new(48_000.0, bad_trim).err(),
        Some(BitcrusherError::InvalidOutputTrim)
    );

    let mut bad_dither = base;
    bad_dither.dither_amount = 3.0;
    assert_eq!(
        BitcrusherProcessor::new(48_000.0, bad_dither).err(),
        Some(BitcrusherError::InvalidDitherAmount)
    );
}

#[test]
fn quantization_step_matches_bit_depth() {
    assert!((compute_quantization_step(1.0) - 1.0).abs() < 1e-6);
    assert!((compute_quantization_step(2.0) - 0.5).abs() < 1e-6);
    assert!((compute_quantization_step(3.0) - 0.25).abs() < 1e-6);
    assert!((compute_quantization_step(8.0) - (1.0 / 128.0)).abs() < 1e-6);
    let step_16 = compute_quantization_step(16.0);
    assert!((step_16 - (1.0 / 32_768.0)).abs() < 1e-8);
    let step_frac = compute_quantization_step(4.5);
    assert!(step_frac < compute_quantization_step(4.0));
    assert!(step_frac > compute_quantization_step(5.0));
}

#[test]
fn quantize_modes_behave_as_expected_without_dither() {
    let mut params = BitcrusherParams {
        bit_depth: 2.0,
        hold_rate_hz: 48_000.0,
        mix: 1.0,
        drive: 1.0,
        output_trim: 1.0,
        dither_amount: 0.0,
        quantize_mode: QuantizeMode::MidTread,
        dither_mode: DitherMode::Off,
    };

    let mut proc_mt = match BitcrusherProcessor::new(48_000.0, params) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!((proc_mt.process_mono_sample(0.0)).abs() < 1e-6);
    assert!((proc_mt.process_mono_sample(0.3) - 0.5).abs() < 1e-6);
    assert!((proc_mt.process_mono_sample(-0.3) + 0.5).abs() < 1e-6);

    params.quantize_mode = QuantizeMode::TruncateTowardZero;
    let mut proc_tr = match BitcrusherProcessor::new(48_000.0, params) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!((proc_tr.process_mono_sample(0.49)).abs() < 1e-6);
    assert!((proc_tr.process_mono_sample(-0.49)).abs() < 1e-6);
    assert!((proc_tr.process_mono_sample(0.75) - 0.5).abs() < 1e-6);

    params.quantize_mode = QuantizeMode::MidRise;
    let mut proc_mr = match BitcrusherProcessor::new(48_000.0, params) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!((proc_mr.process_mono_sample(0.1) - 0.25).abs() < 1e-6);
    assert!((proc_mr.process_mono_sample(-0.1) + 0.25).abs() < 1e-6);
}

#[test]
fn sample_and_hold_repeats_held_value() {
    let params = BitcrusherParams {
        bit_depth: 16.0,
        hold_rate_hz: 12_000.0,
        mix: 1.0,
        drive: 1.0,
        output_trim: 1.0,
        dither_amount: 0.0,
        quantize_mode: QuantizeMode::MidTread,
        dither_mode: DitherMode::Off,
    };
    let mut proc_sh = match BitcrusherProcessor::new(48_000.0, params) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!((compute_hold_phase_increment(12_000.0, 48_000.0) - 0.25).abs() < 1e-6);

    let mut buffer = [0.2, 0.9, -0.4, 0.7, -0.6, 0.1, 0.3, -0.8];
    proc_sh.process_mono_block(&mut buffer);

    assert!((buffer[0] - buffer[1]).abs() < 1e-6);
    assert!((buffer[0] - buffer[2]).abs() < 1e-6);
    assert!((buffer[0] - buffer[3]).abs() < 1e-6);
    assert!((buffer[4] - buffer[5]).abs() < 1e-6);
    assert!((buffer[4] - buffer[6]).abs() < 1e-6);
    assert!((buffer[4] - buffer[7]).abs() < 1e-6);
    assert!((buffer[0] - buffer[4]).abs() > 0.5);
}

#[test]
fn tpdf_dither_produces_bounded_zero_mean_variation_and_is_deterministic() {
    let params = BitcrusherParams {
        bit_depth: 4.0,
        hold_rate_hz: 48_000.0,
        mix: 1.0,
        drive: 1.0,
        output_trim: 1.0,
        dither_amount: 1.0,
        quantize_mode: QuantizeMode::MidTread,
        dither_mode: DitherMode::Tpdf,
    };
    let mut p1 = match BitcrusherProcessor::with_seeds(48_000.0, params, 42, 99) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let mut p2 = match BitcrusherProcessor::with_seeds(48_000.0, params, 42, 99) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let step = p1.quantization_step();
    let mut sum = 0.0_f64;
    let mut non_zero_count = 0usize;
    let count = 2048usize;
    for _ in 0..count {
        let s1 = p1.process_mono_sample(0.0);
        let s2 = p2.process_mono_sample(0.0);
        assert_eq!(s1, s2);
        assert!(s1.abs() <= step + 1e-6);
        if s1.abs() > 0.0 {
            non_zero_count += 1;
        }
        sum += s1 as f64;
    }

    let mean = sum / (count as f64);
    assert!(non_zero_count > 100);
    assert!(mean.abs() < (step as f64) * 0.2);

    p1.reset();
    p2.reset();
    assert_eq!(p1.process_mono_sample(0.0), p2.process_mono_sample(0.0));
}

#[test]
fn dry_wet_mix_bypass_and_non_finite_safety() {
    let mut params = BitcrusherParams {
        bit_depth: 2.0,
        hold_rate_hz: 12_000.0,
        mix: 0.0,
        drive: 1.0,
        output_trim: 1.0,
        dither_amount: 0.0,
        quantize_mode: QuantizeMode::MidTread,
        dither_mode: DitherMode::Off,
    };
    let mut proc_mix = match BitcrusherProcessor::new(48_000.0, params) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!((proc_mix.process_mono_sample(0.37) - 0.37).abs() < 1e-6);
    assert_eq!(proc_mix.process_mono_sample(f32::NAN), 0.0);
    assert_eq!(proc_mix.process_mono_sample(f32::INFINITY), 0.0);

    params.mix = 0.5;
    assert_eq!(proc_mix.set_params(params), Ok(()));
    proc_mix.reset();
    let mixed = proc_mix.process_mono_sample(0.3);
    assert!((mixed - 0.4).abs() < 1e-5);

    proc_mix.set_bypass(true);
    assert!(proc_mix.is_bypassed());
    assert!((proc_mix.process_mono_sample(0.37) - 0.37).abs() < 1e-6);
}

#[test]
fn stereo_processing_checks_lengths_and_decorrelates_dither() {
    let params = BitcrusherParams {
        bit_depth: 4.0,
        hold_rate_hz: 48_000.0,
        mix: 1.0,
        drive: 1.0,
        output_trim: 1.0,
        dither_amount: 1.0,
        quantize_mode: QuantizeMode::MidTread,
        dither_mode: DitherMode::Tpdf,
    };
    let mut proc_st = match BitcrusherProcessor::new(48_000.0, params) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let mut short_l = [0.0; 2];
    let mut long_r = [0.0; 3];
    assert_eq!(
        proc_st.process_stereo_block(&mut short_l, &mut long_r),
        Err(BitcrusherError::MismatchedStereoBuffers)
    );

    let mut left = [0.0; 64];
    let mut right = [0.0; 64];
    assert_eq!(proc_st.process_stereo_block(&mut left, &mut right), Ok(()));
    let mut diff_count = 0usize;
    for (l, r) in left.iter().zip(right.iter()) {
        if (l - r).abs() > 0.0 {
            diff_count += 1;
        }
    }
    assert!(diff_count > 5);
}

#[test]
fn clamped_params_and_sample_rate_update_keep_valid_state() {
    let extreme = BitcrusherParams {
        bit_depth: f32::NAN,
        hold_rate_hz: 1_000_000.0,
        mix: 2.0,
        drive: -3.0,
        output_trim: 99.0,
        dither_amount: -1.0,
        quantize_mode: QuantizeMode::MidTread,
        dither_mode: DitherMode::Tpdf,
    };
    let safe = extreme.clamped(44_100.0);
    assert_eq!(safe.validate(44_100.0), Ok(()));

    let mut proc_sr = match BitcrusherProcessor::new(48_000.0, safe) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert_eq!(proc_sr.sample_rate_hz(), 48_000.0);
    assert_eq!(proc_sr.set_sample_rate(96_000.0), Ok(()));
    assert_eq!(proc_sr.sample_rate_hz(), 96_000.0);
    assert_eq!(
        proc_sr.set_sample_rate(4_000.0),
        Err(BitcrusherError::InvalidSampleRate)
    );
}
