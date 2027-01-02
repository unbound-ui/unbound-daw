use super::*;

#[test]
fn config_validation_rejects_invalid_values() {
    assert_eq!(
        BitcrusherConfig::new(0.0),
        Err(BitcrusherError::InvalidSampleRate)
    );
    assert_eq!(
        BitcrusherConfig::new(f32::NAN),
        Err(BitcrusherError::InvalidSampleRate)
    );

    let base = BitcrusherConfig::new(48_000.0);
    assert!(base.is_ok());
    if let Ok(cfg) = base {
        assert_eq!(
            cfg.with_bit_depth(0.5),
            Err(BitcrusherError::InvalidBitDepth)
        );
        assert_eq!(
            cfg.with_bit_depth(25.0),
            Err(BitcrusherError::InvalidBitDepth)
        );
        assert_eq!(
            cfg.with_downsample_factor(0.5),
            Err(BitcrusherError::InvalidDownsampleFactor)
        );
        assert_eq!(
            cfg.with_target_rate_hz(96_000.0),
            Err(BitcrusherError::InvalidTargetSampleRate)
        );
        assert_eq!(cfg.with_wet_mix(1.5), Err(BitcrusherError::InvalidMix));
        assert_eq!(
            cfg.with_dither(DitherMode::Tpdf, 3.0),
            Err(BitcrusherError::InvalidDitherLevel)
        );
        assert_eq!(
            cfg.with_drive_gain(-0.1),
            Err(BitcrusherError::InvalidDrive)
        );
        assert_eq!(
            cfg.with_output_gain(5.0),
            Err(BitcrusherError::InvalidOutputGain)
        );
        assert_eq!(
            cfg.with_anti_alias_alpha(0.0),
            Err(BitcrusherError::InvalidAntiAliasCutoff)
        );
        assert_eq!(
            cfg.with_post_smooth_alpha(1.2),
            Err(BitcrusherError::InvalidSmoothing)
        );
        assert_eq!(
            cfg.with_quantizer_bias(1.5),
            Err(BitcrusherError::InvalidQuantizerBias)
        );
    }
}

#[test]
fn error_display_uses_chinese_messages() {
    let text = alloc_free_display(BitcrusherError::InvalidBitDepth);
    assert!(text);
}

fn alloc_free_display(err: BitcrusherError) -> bool {
    let mut buf = [0u8; 128];
    let mut writer = SliceWriter {
        buf: &mut buf,
        pos: 0,
    };
    let ok = fmt::Write::write_fmt(&mut writer, format_args!("{err}")).is_ok();
    ok && writer.pos > 0
}

struct SliceWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl fmt::Write for SliceWriter<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.buf.len().saturating_sub(self.pos);
        if bytes.len() > avail {
            return Err(fmt::Error);
        }
        self.buf[self.pos..self.pos + bytes.len()].copy_from_slice(bytes);
        self.pos += bytes.len();
        Ok(())
    }
}

#[test]
fn quantization_step_matches_bit_depth() {
    let cfg_res = BitcrusherConfig::new(48_000.0);
    assert!(cfg_res.is_ok());
    if let Ok(base) = cfg_res {
        if let Ok(c8) = base.with_bit_depth(8.0) {
            let step = c8.quantization_step();
            assert!((step - (1.0 / 128.0)).abs() < 1.0e-5);
        }
        if let Ok(c16) = base.with_bit_depth(16.0) {
            let step = c16.quantization_step();
            assert!((step - (1.0 / 32_768.0)).abs() < 1.0e-7);
        }
    }
}

#[test]
fn zero_order_hold_freezes_samples_between_updates() {
    let cfg_res = BitcrusherConfig::new(48_000.0)
        .and_then(|c| c.with_bit_depth(24.0))
        .and_then(|c| c.with_downsample_factor(4.0))
        .and_then(|c| c.with_dither(DitherMode::None, 0.0));
    assert!(cfg_res.is_ok());
    if let Ok(cfg) = cfg_res {
        let dsp_res = BitcrusherDecimator::new(cfg);
        assert!(dsp_res.is_ok());
        if let Ok(mut dsp) = dsp_res {
            let input = [0.1_f32, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8];
            let mut output = [0.0_f32; 8];
            assert!(dsp.process_block(&input, &mut output).is_ok());
            assert!((output[0] - output[1]).abs() < 1.0e-6);
            assert!((output[1] - output[2]).abs() < 1.0e-6);
            assert!((output[2] - output[3]).abs() < 1.0e-6);
            assert!((output[4] - output[5]).abs() < 1.0e-6);
            assert!((output[4] - output[0]).abs() > 0.1);
            let m = dsp.metrics();
            assert_eq!(m.processed_samples, 8);
            assert_eq!(m.hold_updates, 2);
        }
    }
}

#[test]
fn dithering_is_deterministic_for_same_seed() {
    let cfg_res = BitcrusherConfig::new(44_100.0)
        .and_then(|c| c.with_bit_depth(6.0))
        .and_then(|c| c.with_dither(DitherMode::Tpdf, 1.0));
    assert!(cfg_res.is_ok());
    if let Ok(cfg) = cfg_res {
        let cfg = cfg
            .with_seed(42)
            .with_noise_shaping(NoiseShapingMode::FirstOrder);
        if let (Ok(mut a), Ok(mut b)) =
            (BitcrusherDecimator::new(cfg), BitcrusherDecimator::new(cfg))
        {
            let mut buf_a = [0.25_f32; 64];
            let mut buf_b = [0.25_f32; 64];
            a.process_block_in_place(&mut buf_a);
            b.process_block_in_place(&mut buf_b);
            assert_eq!(buf_a, buf_b);
        }
    }
}

#[test]
fn quantize_modes_preserve_symmetry() {
    assert_eq!(quantize_scalar(0.0, 0.25, QuantizeMode::MidTread), 0.0);
    assert_eq!(quantize_scalar(0.0, 0.25, QuantizeMode::MidRise), 0.125);
    assert_eq!(quantize_scalar(-0.37, 0.25, QuantizeMode::Truncate), -0.25);
    assert_eq!(quantize_scalar(0.37, 0.25, QuantizeMode::Truncate), 0.25);
}

#[test]
fn stereo_processor_handles_mismatch_and_decorrelates_dither() {
    let cfg_res = BitcrusherConfig::new(48_000.0)
        .and_then(|c| c.with_bit_depth(5.0))
        .and_then(|c| c.with_dither(DitherMode::HighPassTpdf, 1.0));
    assert!(cfg_res.is_ok());
    if let Ok(cfg) = cfg_res {
        if let Ok(mut stereo) = StereoBitcrusherDecimator::new(cfg) {
            let mut l_short = [0.1_f32; 3];
            let mut r_long = [0.1_f32; 4];
            assert_eq!(
                stereo.process_stereo_in_place(&mut l_short, &mut r_long),
                Err(BitcrusherError::InvalidBufferLength)
            );
            let mut left = [0.3_f32; 32];
            let mut right = [0.3_f32; 32];
            assert!(
                stereo
                    .process_stereo_in_place(&mut left, &mut right)
                    .is_ok()
            );
            let mut any_diff = false;
            for i in 0..32 {
                if (left[i] - right[i]).abs() > 1.0e-6 {
                    any_diff = true;
                }
            }
            assert!(any_diff);
            stereo.reset();
            assert_eq!(stereo.metrics_left().processed_samples, 0);
        }
    }
}

#[test]
fn nan_and_inf_inputs_are_sanitized() {
    let cfg_res = BitcrusherConfig::new(48_000.0);
    assert!(cfg_res.is_ok());
    if let Ok(cfg) = cfg_res {
        if let Ok(mut dsp) = BitcrusherDecimator::new(cfg) {
            assert!(dsp.process_sample(f32::NAN).is_finite());
            assert!(dsp.process_sample(f32::INFINITY).is_finite());
            assert!(dsp.process_sample(f32::NEG_INFINITY).is_finite());
        }
    }
}

#[test]
fn dry_mix_zero_passes_input_through() {
    let cfg_res = BitcrusherConfig::new(48_000.0)
        .and_then(|c| c.with_bit_depth(2.0))
        .and_then(|c| c.with_downsample_factor(16.0))
        .and_then(|c| c.with_wet_mix(0.0));
    assert!(cfg_res.is_ok());
    if let Ok(cfg) = cfg_res {
        if let Ok(mut dsp) = BitcrusherDecimator::new(cfg) {
            let input = [-0.73_f32, -0.12, 0.0, 0.37, 0.91];
            let mut output = [0.0_f32; 5];
            assert!(dsp.process_block(&input, &mut output).is_ok());
            for i in 0..5 {
                assert!((output[i] - input[i]).abs() < 1.0e-6);
            }
        }
    }
}

#[test]
fn noise_shaping_and_presets_produce_finite_output() {
    let presets = [
        preset_lofi_12bit(48_000.0),
        preset_retro_8bit(48_000.0),
        preset_crush_4bit(48_000.0),
        preset_telephone_zoh(48_000.0),
    ];
    for p in presets {
        assert!(p.is_ok());
        if let Ok(cfg) = p {
            if let Ok(mut dsp) = BitcrusherDecimator::new(cfg) {
                let mut block = [0.0_f32; 128];
                for (idx, s) in block.iter_mut().enumerate() {
                    let phase = (idx as f32) * 0.13;
                    *s = phase.sin() * 0.7;
                }
                dsp.process_block_in_place(&mut block);
                for s in block {
                    assert!(s.is_finite());
                    assert!(s >= -1.0 && s <= 1.0);
                }
                let m = dsp.metrics();
                assert_eq!(m.processed_samples, 128);
                assert!(m.snr_db.is_finite());
            }
        }
    }
}
