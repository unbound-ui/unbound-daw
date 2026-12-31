use super::{
    DitherConfig, DitherError, DitherKind, DitherNoiseShaper, MAX_CHANNELS, MAX_SHAPING_ORDER,
    NoiseShapingCurve, TargetBitDepth, analyze_quantization_error, band_error_energy,
};

#[test]
fn bit_depth_validation_and_bounds() {
    assert_eq!(TargetBitDepth::from_bits(8), Ok(TargetBitDepth::Bits8));
    assert_eq!(TargetBitDepth::from_bits(16), Ok(TargetBitDepth::Bits16));
    assert_eq!(TargetBitDepth::from_bits(20), Ok(TargetBitDepth::Bits20));
    assert_eq!(TargetBitDepth::from_bits(24), Ok(TargetBitDepth::Bits24));
    assert_eq!(
        TargetBitDepth::from_bits(12),
        Err(DitherError::InvalidBitDepth(12))
    );
    let err = DitherError::InvalidBitDepth(12);
    assert_eq!(TargetBitDepth::Bits16.bits(), 16);
    assert_eq!(TargetBitDepth::Bits24.max_i32(), 8_388_607);
    assert_eq!(TargetBitDepth::Bits24.min_i32(), -8_388_608);
    assert!(TargetBitDepth::Bits24.lsb_db() < TargetBitDepth::Bits16.lsb_db());
    assert_eq!(err, DitherError::InvalidBitDepth(12));
}

#[test]
fn config_validation_rejects_bad_parameters() {
    let bad_rate = DitherConfig {
        sample_rate_hz: 1_000,
        ..DitherConfig::default()
    };
    assert_eq!(
        DitherNoiseShaper::new(bad_rate).err(),
        Some(DitherError::InvalidSampleRate(1_000))
    );

    let bad_amp = DitherConfig {
        dither_amplitude_lsb: f64::NAN,
        ..DitherConfig::default()
    };
    assert_eq!(
        DitherNoiseShaper::new(bad_amp).err(),
        Some(DitherError::InvalidDitherAmplitude)
    );

    let bad_custom_order = DitherConfig {
        shaping_curve: NoiseShapingCurve::Custom,
        custom_order: MAX_SHAPING_ORDER + 1,
        ..DitherConfig::default()
    };
    assert_eq!(
        DitherNoiseShaper::new(bad_custom_order).err(),
        Some(DitherError::CustomCoefficientOutOfRange)
    );

    let mut coeffs = [0.0; MAX_SHAPING_ORDER];
    coeffs[0] = 9.0;
    let bad_custom_coeff = DitherConfig {
        shaping_curve: NoiseShapingCurve::Custom,
        custom_coeffs: coeffs,
        custom_order: 1,
        ..DitherConfig::default()
    };
    assert_eq!(
        DitherNoiseShaper::new(bad_custom_coeff).err(),
        Some(DitherError::CustomCoefficientOutOfRange)
    );
}

#[test]
fn tpdf_reduces_signal_error_correlation_on_quiet_sine() {
    const N: usize = 4_096;
    let mut input = [0.0_f32; N];
    let mut out_off = [0.0_f32; N];
    let mut out_tpdf = [0.0_f32; N];
    let tau = core::f64::consts::TAU;
    let mut i = 0;
    while i < N {
        let phase = tau * 997.0 * (i as f64) / 44_100.0;
        input[i] = (0.00012 * phase.sin()) as f32;
        i += 1;
    }

    let cfg_off = DitherConfig {
        bit_depth: TargetBitDepth::Bits16,
        dither_kind: DitherKind::Off,
        shaping_curve: NoiseShapingCurve::None,
        auto_blank_silence: false,
        ..DitherConfig::default()
    };
    let cfg_tpdf = DitherConfig {
        bit_depth: TargetBitDepth::Bits16,
        dither_kind: DitherKind::Tpdf,
        shaping_curve: NoiseShapingCurve::None,
        auto_blank_silence: false,
        seed: 0x1234_5678_9ABC_DEF0,
        ..DitherConfig::default()
    };

    let mut shaper_off = match DitherNoiseShaper::new(cfg_off) {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut shaper_tpdf = match DitherNoiseShaper::new(cfg_tpdf) {
        Ok(s) => s,
        Err(_) => return,
    };

    assert!(
        shaper_off
            .process_block_f32(0, &input, &mut out_off)
            .is_ok()
    );
    assert!(
        shaper_tpdf
            .process_block_f32(0, &input, &mut out_tpdf)
            .is_ok()
    );

    let stats_off = analyze_quantization_error(&input, &out_off);
    let stats_tpdf = analyze_quantization_error(&input, &out_tpdf);
    assert!(stats_tpdf.signal_error_correlation.abs() < stats_off.signal_error_correlation.abs());
    assert!(stats_tpdf.signal_error_correlation.abs() < 0.12);
    assert!(stats_tpdf.mean_error.abs() < 1.0e-5);
}

#[test]
fn psychoacoustic_noise_shaping_pushes_energy_to_high_frequencies() {
    const N: usize = 2_048;
    let mut input = [0.0_f32; N];
    let mut out_flat = [0.0_f32; N];
    let mut out_shaped = [0.0_f32; N];
    let tau = core::f64::consts::TAU;
    let mut i = 0;
    while i < N {
        let phase = tau * 1_000.0 * (i as f64) / 44_100.0;
        input[i] = (0.25 * phase.sin()) as f32;
        i += 1;
    }

    let cfg_flat = DitherConfig {
        bit_depth: TargetBitDepth::Bits16,
        dither_kind: DitherKind::Tpdf,
        shaping_curve: NoiseShapingCurve::None,
        auto_blank_silence: false,
        seed: 42,
        ..DitherConfig::default()
    };
    let cfg_shaped = DitherConfig {
        bit_depth: TargetBitDepth::Bits16,
        dither_kind: DitherKind::Tpdf,
        shaping_curve: NoiseShapingCurve::Wannamaker9,
        auto_blank_silence: false,
        seed: 42,
        ..DitherConfig::default()
    };

    let mut flat = match DitherNoiseShaper::new(cfg_flat) {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut shaped = match DitherNoiseShaper::new(cfg_shaped) {
        Ok(s) => s,
        Err(_) => return,
    };

    assert!(flat.process_block_f32(0, &input, &mut out_flat).is_ok());
    assert!(shaped.process_block_f32(0, &input, &mut out_shaped).is_ok());

    let flat_stats = analyze_quantization_error(&input, &out_flat);
    let shaped_stats = analyze_quantization_error(&input, &out_shaped);
    assert!(shaped_stats.high_freq_ratio > flat_stats.high_freq_ratio);

    let flat_mid_band = band_error_energy(&input, &out_flat, 44_100.0, 1_500.0, 5_000.0, 16);
    let shaped_mid_band = band_error_energy(&input, &out_shaped, 44_100.0, 1_500.0, 5_000.0, 16);
    assert!(shaped_mid_band < flat_mid_band * 0.5);
}

#[test]
fn non_finite_and_clipping_are_sanitized_safely() {
    let cfg = DitherConfig {
        bit_depth: TargetBitDepth::Bits16,
        dither_kind: DitherKind::Off,
        shaping_curve: NoiseShapingCurve::None,
        auto_blank_silence: false,
        ..DitherConfig::default()
    };
    let mut shaper = match DitherNoiseShaper::new(cfg) {
        Ok(s) => s,
        Err(_) => return,
    };
    let input = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 2.5, -2.5, -0.0];
    let mut output = [0_i32; 6];
    let stats = match shaper.process_block_pcm(0, &input, &mut output) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(output, [0, 0, 0, 32_767, -32_767, 0]);
    assert_eq!(stats.sanitized_non_finite, 3);
    assert_eq!(stats.frames_processed, 6);
}

#[test]
fn auto_blank_mutes_silence_run() {
    let cfg = DitherConfig {
        bit_depth: TargetBitDepth::Bits16,
        dither_kind: DitherKind::Tpdf,
        shaping_curve: NoiseShapingCurve::FirstOrder,
        auto_blank_silence: true,
        auto_blank_samples: 8,
        seed: 99,
        ..DitherConfig::default()
    };
    let mut shaper = match DitherNoiseShaper::new(cfg) {
        Ok(s) => s,
        Err(_) => return,
    };
    let silence = [0.0_f32; 32];
    let mut out = [0_i32; 32];
    let stats = match shaper.process_block_pcm(0, &silence, &mut out) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(stats.auto_blanked_samples, 24);
    let mut i = 8;
    while i < 32 {
        assert_eq!(out[i], 0);
        i += 1;
    }
}

#[test]
fn block_size_invariance_and_stereo_decorrelation() {
    const N: usize = 512;
    let mut in_l = [0.0_f32; N];
    let mut in_r = [0.0_f32; N];
    let mut i = 0;
    while i < N {
        let v = (((i as f64) * 0.07).sin() * 0.4) as f32;
        in_l[i] = v;
        in_r[i] = v;
        i += 1;
    }

    let cfg = DitherConfig {
        bit_depth: TargetBitDepth::Bits24,
        dither_kind: DitherKind::HighPassTpdf,
        shaping_curve: NoiseShapingCurve::Wannamaker5,
        auto_blank_silence: false,
        seed: 777,
        ..DitherConfig::default()
    };

    let mut whole = match DitherNoiseShaper::new(cfg) {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut chunked = match DitherNoiseShaper::new(cfg) {
        Ok(s) => s,
        Err(_) => return,
    };

    let mut out_wl = [0_i32; N];
    let mut out_wr = [0_i32; N];
    let mut out_cl = [0_i32; N];
    let mut out_cr = [0_i32; N];

    assert!(
        whole
            .process_stereo_pcm(&in_l, &in_r, &mut out_wl, &mut out_wr)
            .is_ok()
    );

    let mut pos = 0;
    let step = 37;
    while pos < N {
        let end = (pos + step).min(N);
        assert!(
            chunked
                .process_stereo_pcm(
                    &in_l[pos..end],
                    &in_r[pos..end],
                    &mut out_cl[pos..end],
                    &mut out_cr[pos..end],
                )
                .is_ok()
        );
        pos = end;
    }

    assert_eq!(out_wl, out_cl);
    assert_eq!(out_wr, out_cr);
    assert_ne!(out_wl, out_wr);
}

#[test]
fn multichannel_and_length_mismatch_errors() {
    let cfg = DitherConfig::default();
    let mut shaper = match DitherNoiseShaper::new(cfg) {
        Ok(s) => s,
        Err(_) => return,
    };
    let ch_in = [0.1_f32; 16];
    let mut ch_out_0 = [0.0_f32; 16];
    let mut ch_out_1 = [0.0_f32; 16];
    let mut ch_out_2 = [0.0_f32; 16];
    let mut ch_out_3 = [0.0_f32; 16];
    let res = shaper.process_multichannel_f32(
        [&ch_in, &ch_in, &ch_in, &ch_in],
        [&mut ch_out_0, &mut ch_out_1, &mut ch_out_2, &mut ch_out_3],
    );
    assert!(res.is_ok());

    let short = [0.0_f32; 8];
    let mut long = [0.0_f32; 16];
    assert_eq!(
        shaper.process_block_f32(0, &short, &mut long).err(),
        Some(DitherError::ChannelLengthMismatch)
    );
    assert_eq!(
        shaper.process_sample_pcm(MAX_CHANNELS, 0.0).err(),
        Some(DitherError::ChannelIndexOutOfRange(MAX_CHANNELS))
    );
}
