use super::{BitcrusherConfig, BitcrusherError, BitcrusherResampler, QuantizeMode};

#[test]
fn default_config_is_valid_and_transparent() {
    let cfg = BitcrusherConfig::default();
    assert!(cfg.validate().is_ok());
    let mut proc = match BitcrusherResampler::new(cfg) {
        Ok(p) => p,
        Err(e) => panic!("默认配置初始化失败: {e}"),
    };
    assert!((proc.effective_sample_rate_hz() - 48_000.0).abs() < 1.0e-3);
    let out = proc.process_sample_mono(0.0);
    assert_eq!(out, 0.0);
    assert_eq!(proc.stats().frames_processed, 1);
    assert_eq!(proc.stats().hold_updates, 1);
}

#[test]
fn validation_rejects_out_of_range_parameters() {
    assert_eq!(
        BitcrusherConfig::new(500.0).err(),
        Some(BitcrusherError::InvalidSampleRate)
    );
    assert_eq!(
        BitcrusherConfig::new(f32::NAN).err(),
        Some(BitcrusherError::InvalidSampleRate)
    );
    let base = BitcrusherConfig::default();
    assert_eq!(
        base.with_bit_depth(0.5).err(),
        Some(BitcrusherError::InvalidBitDepth)
    );
    assert_eq!(
        base.with_bit_depth(32.0).err(),
        Some(BitcrusherError::InvalidBitDepth)
    );
    assert_eq!(
        base.with_hold_samples(0.5).err(),
        Some(BitcrusherError::InvalidHoldSamples)
    );
    assert_eq!(
        base.with_hold_samples(2_048.0).err(),
        Some(BitcrusherError::InvalidHoldSamples)
    );
    assert_eq!(
        base.with_target_sample_rate(96_000.0).err(),
        Some(BitcrusherError::InvalidTargetRate)
    );
    assert_eq!(
        base.with_wet_mix(1.2).err(),
        Some(BitcrusherError::InvalidWetMix)
    );
    assert_eq!(
        base.with_dither(-0.1).err(),
        Some(BitcrusherError::InvalidDitherAmount)
    );
    assert_eq!(
        base.with_soft_clip_drive(-1.0).err(),
        Some(BitcrusherError::InvalidDrive)
    );
    assert_eq!(
        base.with_gains(-0.5, 1.0).err(),
        Some(BitcrusherError::InvalidInputGain)
    );
    assert_eq!(
        base.with_gains(1.0, 20.0).err(),
        Some(BitcrusherError::InvalidOutputGain)
    );
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let errors = [
        BitcrusherError::InvalidSampleRate,
        BitcrusherError::InvalidBitDepth,
        BitcrusherError::InvalidHoldSamples,
        BitcrusherError::InvalidTargetRate,
        BitcrusherError::InvalidInputGain,
        BitcrusherError::InvalidOutputGain,
        BitcrusherError::InvalidWetMix,
        BitcrusherError::InvalidDitherAmount,
        BitcrusherError::InvalidDrive,
        BitcrusherError::InvalidChannelCount,
        BitcrusherError::BufferLengthMismatch,
    ];
    let mut buf = [0u8; 160];
    for err in errors {
        struct SliceWriter<'a> {
            buf: &'a mut [u8],
            pos: usize,
        }
        impl core::fmt::Write for SliceWriter<'_> {
            fn write_str(&mut self, s: &str) -> core::fmt::Result {
                let bytes = s.as_bytes();
                let end = self.pos + bytes.len();
                if end > self.buf.len() {
                    return Err(core::fmt::Error);
                }
                self.buf[self.pos..end].copy_from_slice(bytes);
                self.pos = end;
                Ok(())
            }
        }
        let mut writer = SliceWriter {
            buf: &mut buf,
            pos: 0,
        };
        assert!(core::fmt::Write::write_fmt(&mut writer, format_args!("{err}")).is_ok());
        assert!(writer.pos > 0);
        assert!(core::str::from_utf8(&writer.buf[..writer.pos]).is_ok());
    }
}

#[test]
fn mid_tread_quantization_steps_match_bit_depth() {
    let cfg = BitcrusherConfig::default()
        .with_bit_depth(3.0)
        .unwrap_or_default();
    let mut proc = match BitcrusherResampler::new(cfg) {
        Ok(p) => p,
        Err(e) => panic!("初始化失败: {e}"),
    };
    assert!((proc.quantization_levels() - 4.0).abs() < 1.0e-5);
    assert!((proc.quantization_step() - 0.25).abs() < 1.0e-5);
    assert!((proc.process_sample_mono(0.0) - 0.0).abs() < 1.0e-6);
    assert!((proc.process_sample_mono(0.12) - 0.0).abs() < 1.0e-6);
    assert!((proc.process_sample_mono(0.13) - 0.25).abs() < 1.0e-6);
    assert!((proc.process_sample_mono(-0.62) - (-0.5)).abs() < 1.0e-6);
    assert!((proc.process_sample_mono(-0.63) - (-0.75)).abs() < 1.0e-6);
}

#[test]
fn mid_riser_and_truncate_modes_behave_distinctly() {
    let cfg_riser = BitcrusherConfig::default()
        .with_bit_depth(3.0)
        .unwrap_or_default()
        .with_mode(QuantizeMode::MidRiser);
    let mut riser = match BitcrusherResampler::new(cfg_riser) {
        Ok(p) => p,
        Err(e) => panic!("初始化失败: {e}"),
    };
    assert!((riser.process_sample_mono(0.0) - 0.125).abs() < 1.0e-6);
    assert!((riser.process_sample_mono(-0.01) - (-0.125)).abs() < 1.0e-6);

    let cfg_trunc = BitcrusherConfig::default()
        .with_bit_depth(3.0)
        .unwrap_or_default()
        .with_mode(QuantizeMode::Truncate);
    let mut trunc = match BitcrusherResampler::new(cfg_trunc) {
        Ok(p) => p,
        Err(e) => panic!("初始化失败: {e}"),
    };
    assert!((trunc.process_sample_mono(0.24) - 0.0).abs() < 1.0e-6);
    assert!((trunc.process_sample_mono(-0.24) - 0.0).abs() < 1.0e-6);
    assert!((trunc.process_sample_mono(0.49) - 0.25).abs() < 1.0e-6);
    assert!((trunc.process_sample_mono(-0.49) - (-0.25)).abs() < 1.0e-6);
}

#[test]
fn zero_order_hold_integer_factor_holds_samples() {
    let cfg = BitcrusherConfig::default()
        .with_bit_depth(16.0)
        .unwrap_or_default()
        .with_hold_samples(4.0)
        .unwrap_or_default();
    let mut proc = match BitcrusherResampler::new(cfg) {
        Ok(p) => p,
        Err(e) => panic!("初始化失败: {e}"),
    };
    let input = [0.25_f32, 0.5, 0.75, 1.0, -0.5, -0.25, 0.0, 0.1];
    let mut output = [0.0_f32; 8];
    assert!(proc.process_mono_slice(&input, &mut output).is_ok());
    assert!((output[0] - output[1]).abs() < 1.0e-4);
    assert!((output[0] - output[2]).abs() < 1.0e-4);
    assert!((output[0] - output[3]).abs() < 1.0e-4);
    assert!((output[4] - output[5]).abs() < 1.0e-4);
    assert!((output[4] - output[6]).abs() < 1.0e-4);
    assert!((output[4] - output[7]).abs() < 1.0e-4);
    assert!((output[0] - 0.25).abs() < 1.0e-3);
    assert!((output[4] - (-0.5)).abs() < 1.0e-3);
    assert_eq!(proc.stats().hold_updates, 2);
}

#[test]
fn target_sample_rate_configures_hold_factor() {
    let cfg = BitcrusherConfig::new(48_000.0)
        .unwrap_or_default()
        .with_target_sample_rate(6_000.0)
        .unwrap_or_default();
    let proc = match BitcrusherResampler::new(cfg) {
        Ok(p) => p,
        Err(e) => panic!("初始化失败: {e}"),
    };
    assert!((proc.config().hold_samples - 8.0).abs() < 1.0e-5);
    assert!((proc.effective_sample_rate_hz() - 6_000.0).abs() < 1.0e-3);
}

#[test]
fn fractional_bit_depth_and_hold_produce_finite_bounded_output() {
    let cfg = BitcrusherConfig::default()
        .with_bit_depth(4.5)
        .unwrap_or_default()
        .with_hold_samples(2.5)
        .unwrap_or_default()
        .with_dither(0.5)
        .unwrap_or_default()
        .with_soft_clip_drive(2.0)
        .unwrap_or_default()
        .with_dc_block(true);
    let mut proc = match BitcrusherResampler::new(cfg) {
        Ok(p) => p,
        Err(e) => panic!("初始化失败: {e}"),
    };
    for i in 0..256 {
        let phase = (i as f32) * 0.13;
        let x = core::f32::consts::FRAC_1_SQRT_2 * phase.sin();
        let y = proc.process_sample_mono(x);
        assert!(y.is_finite());
        assert!(y >= -1.0 && y <= 1.0);
    }
    assert!(proc.stats().hold_updates > 80 && proc.stats().hold_updates < 120);
}

#[test]
fn stereo_processing_and_mismatch_errors() {
    let cfg = BitcrusherConfig::default()
        .with_bit_depth(4.0)
        .unwrap_or_default()
        .with_hold_samples(2.0)
        .unwrap_or_default();
    let mut proc = match BitcrusherResampler::new(cfg) {
        Ok(p) => p,
        Err(e) => panic!("初始化失败: {e}"),
    };

    let mut odd = [0.1_f32, 0.2, 0.3];
    assert_eq!(
        proc.process_stereo_interleaved_in_place(&mut odd),
        Err(BitcrusherError::BufferLengthMismatch)
    );
    assert_eq!(
        proc.process_block(3, &[0.0], &mut [0.0]),
        Err(BitcrusherError::InvalidChannelCount)
    );
    assert_eq!(
        proc.process_stereo_planar_in_place(&mut [0.0, 0.0], &mut [0.0]),
        Err(BitcrusherError::BufferLengthMismatch)
    );

    let mut interleaved = [0.5_f32, -0.5, 0.9, -0.9, 0.25, -0.25];
    assert!(
        proc.process_stereo_interleaved_in_place(&mut interleaved)
            .is_ok()
    );
    assert!((interleaved[0] - interleaved[2]).abs() < 1.0e-5);
    assert!((interleaved[1] - interleaved[3]).abs() < 1.0e-5);
    assert!((interleaved[4] - 0.25).abs() < 1.0e-1);
    assert!((interleaved[5] - (-0.25)).abs() < 1.0e-1);
}

#[test]
fn bypass_and_wet_mix_zero_pass_dry_signal() {
    let cfg = BitcrusherConfig::default()
        .with_bit_depth(2.0)
        .unwrap_or_default()
        .with_hold_samples(16.0)
        .unwrap_or_default()
        .with_wet_mix(0.0)
        .unwrap_or_default();
    let mut proc = match BitcrusherResampler::new(cfg) {
        Ok(p) => p,
        Err(e) => panic!("初始化失败: {e}"),
    };
    let sample = 0.371_f32;
    assert!((proc.process_sample_mono(sample) - sample).abs() < 1.0e-6);

    assert!(proc.set_wet_mix(1.0).is_ok());
    proc.set_bypass(true);
    assert!(proc.is_bypassed());
    assert!((proc.process_sample_mono(sample) - sample).abs() < 1.0e-6);
}

#[test]
fn non_finite_inputs_are_sanitized_to_zero() {
    let mut proc = match BitcrusherResampler::new(BitcrusherConfig::default()) {
        Ok(p) => p,
        Err(e) => panic!("初始化失败: {e}"),
    };
    assert_eq!(proc.process_sample_mono(f32::NAN), 0.0);
    assert_eq!(proc.process_sample_mono(f32::INFINITY), 0.0);
    assert_eq!(proc.process_sample_mono(f32::NEG_INFINITY), 0.0);
}

#[test]
fn reset_clears_hold_state_and_stats() {
    let cfg = BitcrusherConfig::default()
        .with_hold_samples(8.0)
        .unwrap_or_default();
    let mut proc = match BitcrusherResampler::new(cfg) {
        Ok(p) => p,
        Err(e) => panic!("初始化失败: {e}"),
    };
    let _ = proc.process_sample_mono(0.8);
    let _ = proc.process_sample_mono(0.2);
    assert_eq!(proc.stats().frames_processed, 2);
    proc.reset();
    assert_eq!(proc.stats().frames_processed, 0);
    assert_eq!(proc.stats().hold_updates, 0);
    let fresh = proc.process_sample_mono(-0.5);
    assert!((fresh - (-0.5)).abs() < 1.0e-3);
}
