use super::*;

fn sine_wave(index: usize, freq_hz: f64, sample_rate_hz: f64, amp: f64) -> f64 {
    let phase = (index as f64) * 2.0 * core::f64::consts::PI * freq_hz / sample_rate_hz;
    let wrapped = wrap_angle_pi(phase);
    sin_taylor(wrapped) * amp
}

fn wrap_angle_pi(x: f64) -> f64 {
    let two_pi = 2.0 * core::f64::consts::PI;
    let k = floor_f64((x + core::f64::consts::PI) / two_pi);
    x - k * two_pi
}

fn sin_taylor(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut i = 1.0;
    while i <= 9.0 {
        term *= -x2 / ((2.0 * i) * (2.0 * i + 1.0));
        sum += term;
        i += 1.0;
    }
    sum
}

#[test]
fn config_validation_rejects_invalid_values() {
    assert_eq!(
        BitcrusherConfig::default_for_rate(0.0),
        Err(BitcrusherError::InvalidSampleRate)
    );
    assert_eq!(
        BitcrusherConfig::default_for_rate(f64::NAN),
        Err(BitcrusherError::InvalidSampleRate)
    );
    assert_eq!(
        BitcrusherConfig::default_for_rate(900_000.0),
        Err(BitcrusherError::InvalidSampleRate)
    );

    let base = BitcrusherConfig::default_for_rate(48_000.0);
    assert!(base.is_ok());
    if let Ok(mut cfg) = base {
        cfg.bit_depth = 0.5;
        assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidBitDepth));
        cfg.bit_depth = 12.0;

        cfg.downsample_factor = 0.5;
        assert_eq!(
            cfg.validate(),
            Err(BitcrusherError::InvalidDownsampleFactor)
        );
        cfg.downsample_factor = 1.0;

        cfg.dither_level = 2.5;
        assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidDitherLevel));
        cfg.dither_level = 1.0;

        cfg.mix = 1.2;
        assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidMix));
        cfg.mix = 1.0;

        cfg.drive_db = 48.0;
        assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidDrive));
        cfg.drive_db = 0.0;

        cfg.output_trim_db = -40.0;
        assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidOutputTrim));
        cfg.output_trim_db = 0.0;

        cfg.clock_jitter = 0.8;
        assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidJitter));
        cfg.clock_jitter = 0.0;

        cfg.noise_shaping = 0.99;
        assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidNoiseShaping));
        cfg.noise_shaping = 0.0;

        cfg.gate_threshold = -0.1;
        assert_eq!(cfg.validate(), Err(BitcrusherError::InvalidThreshold));
    }
}

#[test]
fn target_rate_helper_computes_factor() {
    let base = BitcrusherConfig::default_for_rate(48_000.0);
    assert!(base.is_ok());
    if let Ok(cfg) = base {
        let updated = cfg.with_target_rate_hz(12_000.0);
        assert!(updated.is_ok());
        if let Ok(ok_cfg) = updated {
            assert!(abs_f64(ok_cfg.downsample_factor - 4.0) < 1.0e-9);
            assert!(abs_f64(ok_cfg.effective_sample_rate_hz() - 12_000.0) < 1.0e-6);
            assert!(abs_f64(ok_cfg.nyquist_fold_hz() - 6_000.0) < 1.0e-6);
        }
        assert_eq!(
            cfg.with_target_rate_hz(60_000.0),
            Err(BitcrusherError::InvalidTargetRate)
        );
    }
}

#[test]
fn presets_validate_at_standard_rates() {
    let presets = [
        PresetKind::LoFiTape,
        PresetKind::Classic12Bit,
        PresetKind::Arcade8Bit,
        PresetKind::Extreme4Bit,
        PresetKind::SubtleDither16,
        PresetKind::AliasedHold,
    ];
    let rates = [44_100.0, 48_000.0, 96_000.0];
    for rate in rates {
        for preset in presets {
            let res = preset.config_for_sample_rate(rate);
            assert!(res.is_ok());
            if let Ok(cfg) = res {
                let proc_res = BitcrusherProcessor::new(cfg);
                assert!(proc_res.is_ok());
            }
        }
    }
}

#[test]
fn theoretical_sqnr_matches_formula() {
    let r8 = theoretical_sqnr_for_bits(8.0);
    assert!(r8.is_ok());
    if let Ok(db) = r8 {
        assert!(abs_f64(db - 49.925_711_895) < 0.01);
    }

    let r16 = theoretical_sqnr_for_bits(16.0);
    assert!(r16.is_ok());
    if let Ok(db) = r16 {
        assert!(abs_f64(db - 98.090_511_199) < 0.01);
    }

    assert_eq!(
        theoretical_sqnr_for_bits(32.0),
        Err(BitcrusherError::InvalidBitDepth)
    );
}

#[test]
fn quantize_modes_behave_distinctly() {
    let sample = 0.13;
    let mid_tread = quantize_sample_static(sample, 4.0, QuantizeMode::MidTread);
    let mid_riser = quantize_sample_static(sample, 4.0, QuantizeMode::MidRiser);
    let truncate = quantize_sample_static(sample, 4.0, QuantizeMode::Truncate);

    assert!(mid_tread.is_ok() && mid_riser.is_ok() && truncate.is_ok());
    if let (Ok(mt), Ok(mr), Ok(tr)) = (mid_tread, mid_riser, truncate) {
        assert!(abs_f64(mt - 0.125) < 1.0e-9);
        assert!(abs_f64(mr - 0.1875) < 1.0e-9);
        assert!(abs_f64(tr - 0.125) < 1.0e-9);
    }

    let zero_mt = quantize_sample_static(0.0, 4.0, QuantizeMode::MidTread);
    let zero_mr = quantize_sample_static(0.0, 4.0, QuantizeMode::MidRiser);
    if let (Ok(mt), Ok(mr)) = (zero_mt, zero_mr) {
        assert!(abs_f64(mt) < 1.0e-9);
        assert!(abs_f64(mr) > 0.01);
    }
}

#[test]
fn zero_order_hold_freezes_between_updates() {
    let cfg_res = BitcrusherConfig::default_for_rate(48_000.0);
    assert!(cfg_res.is_ok());
    if let Ok(mut cfg) = cfg_res {
        cfg.bit_depth = 24.0;
        cfg.downsample_factor = 4.0;
        cfg.dither_mode = DitherMode::None;
        cfg.soft_clip_input = false;
        cfg.hold_mode = HoldMode::ZeroOrder;

        let proc_res = BitcrusherProcessor::new(cfg);
        assert!(proc_res.is_ok());
        if let Ok(mut proc_unit) = proc_res {
            let input = [0.25, 0.5, 0.75, 1.0, -0.5, -0.25, 0.0, 0.1];
            let mut out = input;
            proc_unit.process_block_mono(&mut out);

            assert!(abs_f64(out[0] - out[1]) < 1.0e-5);
            assert!(abs_f64(out[1] - out[2]) < 1.0e-5);
            assert!(abs_f64(out[2] - out[3]) < 1.0e-5);
            assert!(abs_f64(out[4] - out[5]) < 1.0e-5);
            assert!(abs_f64(out[5] - out[6]) < 1.0e-5);
            assert!(abs_f64(out[6] - out[7]) < 1.0e-5);
            assert!(abs_f64(out[0] - 0.25) < 1.0e-4);
            assert!(abs_f64(out[4] + 0.5) < 1.0e-4);
            assert_eq!(proc_unit.metrics().hold_updates, 2);
            assert_eq!(proc_unit.metrics().processed_frames, 8);
        }
    }
}

#[test]
fn fractional_zero_order_hold_updates_at_expected_rate() {
    let cfg_res = BitcrusherConfig::default_for_rate(48_000.0);
    assert!(cfg_res.is_ok());
    if let Ok(mut cfg) = cfg_res {
        cfg.downsample_factor = 2.5;
        cfg.hold_mode = HoldMode::FractionalZeroOrder;
        cfg.dither_mode = DitherMode::None;

        let proc_res = BitcrusherProcessor::new(cfg);
        assert!(proc_res.is_ok());
        if let Ok(mut proc_unit) = proc_res {
            let mut buf = [0.0f64; 250];
            for (i, s) in buf.iter_mut().enumerate() {
                *s = sine_wave(i, 440.0, 48_000.0, 0.8);
            }
            proc_unit.process_block_mono(&mut buf);
            let updates = proc_unit.metrics().hold_updates;
            assert!((98..=102).contains(&updates));
        }
    }
}

#[test]
fn jittered_zero_order_hold_stays_bounded_and_varies() {
    let cfg_res = BitcrusherConfig::default_for_rate(48_000.0);
    assert!(cfg_res.is_ok());
    if let Ok(mut cfg) = cfg_res {
        cfg.downsample_factor = 6.0;
        cfg.clock_jitter = 0.25;
        cfg.hold_mode = HoldMode::JitteredZeroOrder;
        cfg.dither_mode = DitherMode::Tpdf;
        cfg.bit_depth = 8.0;

        let proc_res = BitcrusherProcessor::new(cfg);
        assert!(proc_res.is_ok());
        if let Ok(mut proc_unit) = proc_res {
            let mut buf = [0.0f64; 600];
            for (i, s) in buf.iter_mut().enumerate() {
                *s = sine_wave(i, 1_000.0, 48_000.0, 0.9);
            }
            proc_unit.process_block_mono(&mut buf);
            for s in buf {
                assert!(s.is_finite() && abs_f64(s) <= 1.0);
            }
            let updates = proc_unit.metrics().hold_updates;
            assert!((70..=140).contains(&updates));
        }
    }
}

#[test]
fn dither_modes_and_noise_shaping_remain_finite() {
    let modes = [
        DitherMode::None,
        DitherMode::Rpdf,
        DitherMode::Tpdf,
        DitherMode::ShapedTpdf,
    ];
    for mode in modes {
        let cfg_res = BitcrusherConfig::default_for_rate(48_000.0);
        assert!(cfg_res.is_ok());
        if let Ok(mut cfg) = cfg_res {
            cfg.bit_depth = 8.0;
            cfg.dither_mode = mode;
            cfg.dither_level = 1.0;
            cfg.noise_shaping = 0.45;
            let proc_res = BitcrusherProcessor::new(cfg);
            assert!(proc_res.is_ok());
            if let Ok(mut proc_unit) = proc_res {
                proc_unit.reseed(42);
                let mut buf = [0.0f64; 512];
                for (i, s) in buf.iter_mut().enumerate() {
                    *s = sine_wave(i, 500.0, 48_000.0, 0.5);
                }
                proc_unit.process_block_mono(&mut buf);
                for s in buf {
                    assert!(s.is_finite() && abs_f64(s) <= 1.0);
                }
                let metrics = proc_unit.metrics();
                assert!(metrics.rms_quant_error().is_finite());
                assert!(metrics.measured_snr_db() > 25.0);
            }
        }
    }
}

#[test]
fn stereo_processing_checks_length_and_separates_channels() {
    let cfg_res = BitcrusherConfig::default_for_rate(48_000.0);
    assert!(cfg_res.is_ok());
    if let Ok(mut cfg) = cfg_res {
        cfg.bit_depth = 10.0;
        cfg.dither_mode = DitherMode::Tpdf;
        let proc_res = BitcrusherProcessor::new(cfg);
        assert!(proc_res.is_ok());
        if let Ok(mut proc_unit) = proc_res {
            let mut l = [0.2f64; 16];
            let mut r = [0.2f64; 12];
            assert_eq!(
                proc_unit.process_block_stereo(&mut l, &mut r),
                Err(BitcrusherError::MismatchedChannelLength)
            );

            let mut l2 = [0.5f64; 32];
            let mut r2 = [-0.5f64; 32];
            assert!(proc_unit.process_block_stereo(&mut l2, &mut r2).is_ok());
            assert!(l2[0] > 0.0 && r2[0] < 0.0);
        }
    }
}

#[test]
fn dry_mix_and_non_finite_input_are_safe() {
    let cfg_res = BitcrusherConfig::default_for_rate(48_000.0);
    assert!(cfg_res.is_ok());
    if let Ok(mut cfg) = cfg_res {
        cfg.mix = 0.0;
        cfg.bit_depth = 2.0;
        cfg.downsample_factor = 16.0;
        let proc_res = BitcrusherProcessor::new(cfg);
        assert!(proc_res.is_ok());
        if let Ok(mut proc_unit) = proc_res {
            let out = proc_unit.process_sample_mono(0.37);
            assert!(abs_f64(out - 0.37) < 1.0e-9);
            let nan_out = proc_unit.process_sample_mono(f64::NAN);
            assert!(nan_out.is_finite() && abs_f64(nan_out) < 1.0e-9);
            let inf_out = proc_unit.process_sample_mono(f64::INFINITY);
            assert!(inf_out.is_finite() && abs_f64(inf_out) < 1.0e-9);
        }
    }
}

#[test]
fn error_display_messages_are_non_empty_chinese() {
    let errs = [
        BitcrusherError::InvalidSampleRate,
        BitcrusherError::InvalidBitDepth,
        BitcrusherError::InvalidDownsampleFactor,
        BitcrusherError::InvalidTargetRate,
        BitcrusherError::InvalidDitherLevel,
        BitcrusherError::InvalidMix,
        BitcrusherError::InvalidDrive,
        BitcrusherError::InvalidOutputTrim,
        BitcrusherError::InvalidJitter,
        BitcrusherError::InvalidNoiseShaping,
        BitcrusherError::InvalidThreshold,
        BitcrusherError::MismatchedChannelLength,
        BitcrusherError::InvalidState,
    ];
    for e in errs {
        let mut buf = [0u8; 128];
        let mut written = 0usize;
        struct SliceWriter<'a> {
            buf: &'a mut [u8],
            pos: &'a mut usize,
        }
        impl core::fmt::Write for SliceWriter<'_> {
            fn write_str(&mut self, s: &str) -> core::fmt::Result {
                let bytes = s.as_bytes();
                let remain = self.buf.len().saturating_sub(*self.pos);
                let n = if bytes.len() < remain {
                    bytes.len()
                } else {
                    remain
                };
                self.buf[*self.pos..*self.pos + n].copy_from_slice(&bytes[..n]);
                *self.pos += n;
                Ok(())
            }
        }
        let mut w = SliceWriter {
            buf: &mut buf,
            pos: &mut written,
        };
        let res = core::fmt::write(&mut w, format_args!("{e}"));
        assert!(res.is_ok());
        assert!(written > 0);
        assert!(buf[..written].iter().any(|b| *b >= 0x80));
    }
}
