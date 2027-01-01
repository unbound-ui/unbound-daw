use super::*;

#[test]
fn test_presets_and_validation() {
    let presets = [
        BitcrusherParams::default(),
        BitcrusherParams::preset_warm_lofi(48_000.0),
        BitcrusherParams::preset_retro_12bit(44_100.0),
        BitcrusherParams::preset_arcade_8bit(48_000.0),
        BitcrusherParams::preset_subtle_dither(96_000.0),
    ];
    for p in presets {
        assert!(p.validate().is_ok());
        assert!(BitcrusherProcessor::new(p).is_ok());
    }

    let mut bad = BitcrusherParams::default();
    bad.sample_rate_hz = 1_000.0;
    assert_eq!(bad.validate(), Err(BitcrusherError::InvalidSampleRate));

    let mut bad_bits = BitcrusherParams::default();
    bad_bits.bit_depth = 32.0;
    assert_eq!(bad_bits.validate(), Err(BitcrusherError::InvalidBitDepth));

    let mut bad_factor = BitcrusherParams::default();
    bad_factor.downsample_factor = 0.5;
    assert_eq!(
        bad_factor.validate(),
        Err(BitcrusherError::InvalidDownsampleFactor)
    );

    let mut bad_fc = BitcrusherParams::default();
    bad_fc.anti_alias_cutoff_hz = 25_000.0;
    assert_eq!(
        bad_fc.validate(),
        Err(BitcrusherError::InvalidPreFilterCutoff)
    );

    let mut bad_mix = BitcrusherParams::default();
    bad_mix.mix = 1.5;
    assert_eq!(bad_mix.validate(), Err(BitcrusherError::InvalidMix));

    let target = BitcrusherParams::default().with_target_sample_rate(8_000.0);
    assert!(target.is_ok());
    if let Ok(t) = target {
        assert!((t.downsample_factor - 6.0).abs() < 1.0e-4);
    }
    assert_eq!(
        BitcrusherParams::default().with_target_sample_rate(64_000.0),
        Err(BitcrusherError::InvalidTargetSampleRate)
    );
}

#[test]
fn test_chinese_labels_and_error_messages() {
    assert!(!QuantizeMode::MidTread.label_zh().is_empty());
    assert!(!QuantizeMode::MidRiser.label_zh().is_empty());
    assert!(!QuantizeMode::Truncate.label_zh().is_empty());
    assert!(!DriveCurve::Clean.label_zh().is_empty());
    assert!(!DriveCurve::SoftTanh.label_zh().is_empty());
    assert!(!DriveCurve::CubicSoft.label_zh().is_empty());
    assert!(!DriveCurve::ArctanSoft.label_zh().is_empty());
    assert!(!DitherMode::Off.label_zh().is_empty());
    assert!(!DitherMode::Tpdf.label_zh().is_empty());
    assert!(!DitherMode::HighPassTpdf.label_zh().is_empty());
    assert!(!AntiAliasSlope::Off.label_zh().is_empty());
    assert!(!AntiAliasSlope::OnePole.label_zh().is_empty());
    assert!(!AntiAliasSlope::TwoPoleCascade.label_zh().is_empty());

    let errs = [
        BitcrusherError::InvalidSampleRate,
        BitcrusherError::InvalidBitDepth,
        BitcrusherError::InvalidDownsampleFactor,
        BitcrusherError::InvalidTargetSampleRate,
        BitcrusherError::InvalidPreFilterCutoff,
        BitcrusherError::InvalidDriveDb,
        BitcrusherError::InvalidDitherLsb,
        BitcrusherError::InvalidMix,
        BitcrusherError::InvalidOutputGainDb,
        BitcrusherError::InvalidSmoothTimeMs,
        BitcrusherError::ChannelLengthMismatch,
    ];
    for e in errs {
        let msg = e.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn test_bypass_and_channel_mismatch() {
    let mut p = BitcrusherParams::default();
    p.bypass = true;
    let proc_res = BitcrusherProcessor::new(p);
    assert!(proc_res.is_ok());
    if let Ok(mut proc_dsp) = proc_res {
        let mut l = [0.25, -0.5, 0.75];
        let mut r = [-0.25, 0.5, -0.75];
        let orig_l = l;
        let orig_r = r;
        let res = proc_dsp.process_block(&mut l, &mut r);
        assert!(res.is_ok());
        assert_eq!(l, orig_l);
        assert_eq!(r, orig_r);

        let mut short_r = [0.0, 0.0];
        assert_eq!(
            proc_dsp.process_block(&mut l, &mut short_r),
            Err(BitcrusherError::ChannelLengthMismatch)
        );
    }
}

#[test]
fn test_zoh_downsample_holds_samples() {
    let mut p = BitcrusherParams::default();
    p.bit_depth = 24.0;
    p.downsample_factor = 4.0;
    p.anti_alias_slope = AntiAliasSlope::Off;
    p.drive_db = 0.0;
    p.drive_curve = DriveCurve::Clean;
    p.dither_mode = DitherMode::Off;
    p.dither_amplitude_lsb = 0.0;
    p.dc_block_enabled = false;
    p.mix = 1.0;
    p.smooth_time_ms = 0.0;

    let proc_res = BitcrusherProcessor::new(p);
    assert!(proc_res.is_ok());
    if let Ok(mut proc_dsp) = proc_res {
        let mut l = [0.1, 0.2, 0.3, 0.4, 0.8, 0.9, 0.95, 1.0];
        let mut r = l;
        let res = proc_dsp.process_block(&mut l, &mut r);
        assert!(res.is_ok());
        assert!((l[0] - l[1]).abs() < 1.0e-5);
        assert!((l[1] - l[2]).abs() < 1.0e-5);
        assert!((l[2] - l[3]).abs() < 1.0e-5);
        assert!((l[4] - l[0]).abs() > 0.5);
        assert!((l[4] - l[5]).abs() < 1.0e-5);
        assert_eq!(proc_dsp.stats().held_frames, 6);
    }
}

#[test]
fn test_dither_determinism_and_reset() {
    let p = BitcrusherParams::preset_warm_lofi(48_000.0);
    let proc_res = BitcrusherProcessor::new(p);
    assert!(proc_res.is_ok());
    if let Ok(mut proc_dsp) = proc_res {
        let mut l1 = [0.0f32; 64];
        let mut r1 = [0.0f32; 64];
        let mut idx = 0usize;
        while idx < 64 {
            let t = (idx as f32) * 0.05;
            l1[idx] = tanh_f32(t - 1.5) * 0.6;
            r1[idx] = tanh_f32(1.5 - t) * 0.6;
            idx += 1;
        }
        let mut l2 = l1;
        let mut r2 = r1;

        assert!(proc_dsp.process_block(&mut l1, &mut r1).is_ok());
        let fp1 = proc_dsp.stats().fingerprint_fnv1a;

        proc_dsp.reset();
        assert!(proc_dsp.process_block(&mut l2, &mut r2).is_ok());
        let fp2 = proc_dsp.stats().fingerprint_fnv1a;

        assert_eq!(fp1, fp2);
        assert_eq!(l1, l2);
        assert_eq!(r1, r2);
    }
}

#[test]
fn test_non_finite_and_denormal_sanitization() {
    let p = BitcrusherParams::preset_retro_12bit(48_000.0);
    let proc_res = BitcrusherProcessor::new(p);
    assert!(proc_res.is_ok());
    if let Ok(mut proc_dsp) = proc_res {
        let (ol, or) = proc_dsp.process_sample(f32::NAN, f32::INFINITY);
        assert!(ol.is_finite());
        assert!(or.is_finite());
        assert_eq!(proc_dsp.stats().non_finite_sanitized, 2);

        let (dl, dr) = proc_dsp.process_sample(1.0e-30, -1.0e-30);
        assert!(dl.is_finite());
        assert!(dr.is_finite());
    }
}

#[test]
fn test_anti_alias_and_drive_curves() {
    let curves = [
        DriveCurve::Clean,
        DriveCurve::SoftTanh,
        DriveCurve::CubicSoft,
        DriveCurve::ArctanSoft,
    ];
    for c in curves {
        let mut p = BitcrusherParams::default();
        p.drive_curve = c;
        p.drive_db = 18.0;
        p.anti_alias_slope = AntiAliasSlope::TwoPoleCascade;
        p.smooth_time_ms = 0.0;
        let proc_res = BitcrusherProcessor::new(p);
        assert!(proc_res.is_ok());
        if let Ok(mut proc_dsp) = proc_res {
            let (ol, or) = proc_dsp.process_sample(0.9, -0.9);
            assert!(ol.is_finite() && ol >= -1.0 && ol <= 1.0);
            assert!(or.is_finite() && or >= -1.0 && or <= 1.0);
        }
    }
}

#[test]
fn test_parameter_smoothing_and_stats_rms() {
    let mut p = BitcrusherParams::default();
    p.bit_depth = 4.0;
    p.dither_mode = DitherMode::Tpdf;
    p.smooth_time_ms = 50.0;
    let proc_res = BitcrusherProcessor::new(p);
    assert!(proc_res.is_ok());
    if let Ok(mut proc_dsp) = proc_res {
        let mut mono = [0.25f32; 128];
        assert!(proc_dsp.process_mono_block(&mut mono).is_ok());
        assert_eq!(proc_dsp.stats().frames_processed, 128);
        assert!(proc_dsp.stats().quant_error_rms() >= 0.0);
        assert!(proc_dsp.stats().quant_error_rms().is_finite());

        let mut next = p;
        next.bit_depth = 16.0;
        next.mix = 0.25;
        assert!(proc_dsp.set_params(next).is_ok());
        assert!(proc_dsp.set_sample_rate(96_000.0).is_ok());
        let (ol, or) = proc_dsp.process_sample(0.3, -0.3);
        assert!(ol.is_finite() && or.is_finite());
        proc_dsp.reset_stats();
        assert_eq!(proc_dsp.stats().frames_processed, 0);
    }
}
