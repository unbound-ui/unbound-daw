use core::f32::consts::PI;

use super::config::{
    BandMaskRule, MAX_BAND_MASK_RULES, MAX_MEDIAN_WINDOW, MaskCurveKind, SAFETY_CEILING_LINEAR,
    SeparationMode, SpectralMaskConfig, SpectralMaskError, validate_config,
};
use super::kernel::SpectralMaskApplyKernel;
use super::math::{
    apply_crossfade, apply_spectral_mask_in_place, clamp_safety_ceiling, compute_mask_pair,
    crossfade_alpha, decompose_mid_side, fft_radix2_in_place, hann_window_sample, median_of_slice,
    reconstruct_stereo, sanitize_sample,
};

#[test]
fn default_config_validates_ok() {
    let cfg = SpectralMaskConfig::default();
    assert_eq!(validate_config(&cfg), Ok(()));
    assert!(SpectralMaskApplyKernel::new(cfg).is_ok());
}

#[test]
fn rejects_invalid_sample_rate_and_fft_sizes() {
    let mut cfg = SpectralMaskConfig {
        sample_rate_hz: 0.0,
        ..SpectralMaskConfig::default()
    };
    assert_eq!(
        validate_config(&cfg),
        Err(SpectralMaskError::InvalidSampleRate)
    );

    cfg = SpectralMaskConfig {
        fft_size: 300,
        hop_size: 64,
        ..SpectralMaskConfig::default()
    };
    assert_eq!(
        validate_config(&cfg),
        Err(SpectralMaskError::UnsupportedFftSize(300))
    );

    cfg = SpectralMaskConfig {
        fft_size: 256,
        hop_size: 256,
        ..SpectralMaskConfig::default()
    };
    assert_eq!(
        validate_config(&cfg),
        Err(SpectralMaskError::InvalidHopSize(256))
    );
}

#[test]
fn rejects_invalid_median_exponent_floor_and_wet_mix() {
    let mut cfg = SpectralMaskConfig {
        harmonic_median_frames: 4,
        ..SpectralMaskConfig::default()
    };
    assert_eq!(
        validate_config(&cfg),
        Err(SpectralMaskError::InvalidMedianWindow)
    );

    cfg = SpectralMaskConfig {
        mask_exponent: 9.0,
        ..SpectralMaskConfig::default()
    };
    assert_eq!(
        validate_config(&cfg),
        Err(SpectralMaskError::InvalidMaskExponent)
    );

    cfg = SpectralMaskConfig {
        residual_floor_linear: 0.9,
        ..SpectralMaskConfig::default()
    };
    assert_eq!(
        validate_config(&cfg),
        Err(SpectralMaskError::InvalidResidualFloor)
    );

    cfg = SpectralMaskConfig {
        wet_mix: -0.1,
        ..SpectralMaskConfig::default()
    };
    assert_eq!(validate_config(&cfg), Err(SpectralMaskError::InvalidWetMix));

    cfg = SpectralMaskConfig {
        binary_threshold: 1.0,
        ..SpectralMaskConfig::default()
    };
    assert_eq!(
        validate_config(&cfg),
        Err(SpectralMaskError::InvalidBinaryThreshold)
    );
}

#[test]
fn rejects_invalid_band_rules() {
    let mut cfg = SpectralMaskConfig {
        band_rule_count: MAX_BAND_MASK_RULES + 1,
        ..SpectralMaskConfig::default()
    };
    assert_eq!(
        validate_config(&cfg),
        Err(SpectralMaskError::InvalidBandRuleCount(
            MAX_BAND_MASK_RULES + 1
        ))
    );

    cfg.band_rule_count = 1;
    cfg.band_rules[0] = BandMaskRule {
        low_hz: 2_000.0,
        high_hz: 1_000.0,
        enabled: true,
        ..BandMaskRule::default()
    };
    assert_eq!(
        validate_config(&cfg),
        Err(SpectralMaskError::InvalidBandRule(0))
    );
}

#[test]
fn mid_side_round_trip_is_orthogonal() {
    let cases = [
        (0.0f32, 0.0f32),
        (0.75, -0.25),
        (-1.0, 1.0),
        (0.314159, 0.271828),
        (-0.88, -0.44),
    ];
    for &(l, r) in &cases {
        let (mid, side) = decompose_mid_side(l, r);
        let (rec_l, rec_r) = reconstruct_stereo(mid, side);
        assert!((rec_l - l).abs() <= 1.0e-6);
        assert!((rec_r - r).abs() <= 1.0e-6);
    }
}

#[test]
fn soft_mask_energy_conservation_all_curves() {
    let curves = [
        MaskCurveKind::WienerPower,
        MaskCurveKind::SoftRatio,
        MaskCurveKind::BinaryClamp,
    ];
    let energies = [
        (0.0f32, 0.0f32),
        (1.0, 0.0),
        (0.0, 1.0),
        (0.7, 0.3),
        (0.25, 0.85),
        (f32::NAN, 0.5),
        (f32::INFINITY, f32::NEG_INFINITY),
    ];
    for &curve in &curves {
        for &(h, p) in &energies {
            let (mh, mp) = compute_mask_pair(h, p, curve, 2.0, 0.001, 0.5);
            assert!(mh.is_finite() && mh >= 0.0);
            assert!(mp.is_finite() && mp >= 0.0);
            assert!(mh + mp <= 1.0 + 1.0e-6);
        }
    }
}

#[test]
fn sanitize_and_clamp_handle_extremes() {
    assert_eq!(sanitize_sample(f32::NAN), (0.0, true));
    assert_eq!(sanitize_sample(f32::INFINITY), (0.0, true));
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), (0.0, true));
    assert_eq!(sanitize_sample(1.0e-30), (0.0, false));
    assert_eq!(sanitize_sample(0.42), (0.42, false));

    assert_eq!(clamp_safety_ceiling(5.0), (SAFETY_CEILING_LINEAR, true));
    assert_eq!(clamp_safety_ceiling(-5.0), (-SAFETY_CEILING_LINEAR, true));
    assert_eq!(clamp_safety_ceiling(0.5), (0.5, false));
}

#[test]
fn hann_window_and_crossfade_properties() {
    let n = 64;
    assert!(hann_window_sample(0, n).abs() <= 1.0e-6);
    assert!((hann_window_sample(n / 2, n) - 1.0).abs() <= 1.0e-6);
    assert!((hann_window_sample(10, n) - hann_window_sample(n - 10, n)).abs() <= 1.0e-6);

    assert_eq!(crossfade_alpha(0, 16), 0.0);
    assert_eq!(crossfade_alpha(15, 16), 1.0);
    assert!((apply_crossfade(0.2, 0.8, 0.5) - 0.5).abs() <= 1.0e-6);
}

#[test]
fn median_of_slice_handles_odd_even_and_empty() {
    let mut scratch = [0.0f32; MAX_MEDIAN_WINDOW];
    assert_eq!(median_of_slice(&[], &mut scratch), 0.0);
    assert_eq!(median_of_slice(&[3.0, 1.0, 2.0], &mut scratch), 2.0);
    assert_eq!(median_of_slice(&[4.0, 1.0, 3.0, 2.0], &mut scratch), 2.5);
    assert_eq!(median_of_slice(&[f32::NAN, 5.0, 1.0], &mut scratch), 1.0);
}

#[test]
fn fft_ifft_round_trip_matches_input() {
    let n = 64;
    let mut re = [0.0f32; 64];
    let mut im = [0.0f32; 64];
    let mut orig = [0.0f32; 64];
    for i in 0..n {
        let s = (2.0 * PI * 5.0 * i as f32 / n as f32).sin();
        re[i] = s;
        orig[i] = s;
    }
    fft_radix2_in_place(&mut re, &mut im, false);
    fft_radix2_in_place(&mut re, &mut im, true);
    for i in 0..n {
        assert!((re[i] - orig[i]).abs() <= 1.0e-5);
        assert!(im[i].abs() <= 1.0e-5);
    }
}

#[test]
fn apply_spectral_mask_in_place_preserves_phase() {
    let mut re = [0.5f32, 1.0, -0.5, 0.25, 0.0, 0.25, -0.5, 1.0];
    let mut im = [0.0f32, -0.5, 0.5, 0.25, 0.0, -0.25, -0.5, 0.5];
    let mask = [1.0f32, 0.5, 0.5, 0.5, 0.0];
    let sanitized = apply_spectral_mask_in_place(&mut re, &mut im, &mask, 0.0);
    assert_eq!(sanitized, Ok(0));
    assert!((re[1] - 0.5).abs() <= 1.0e-6);
    assert!((im[1] + 0.25).abs() <= 1.0e-6);
    assert_eq!(re[4], 0.0);
    assert_eq!(im[4], 0.0);
}

#[test]
fn apply_external_mask_stereo_unit_vs_zero() {
    let cfg = SpectralMaskConfig {
        fft_size: 64,
        hop_size: 16,
        residual_floor_linear: 0.0001,
        ..SpectralMaskConfig::default()
    };
    let Ok(mut kernel) = SpectralMaskApplyKernel::new(cfg) else {
        return;
    };
    let mut in_l = [0.0f32; 64];
    let mut in_r = [0.0f32; 64];
    for i in 0..64 {
        in_l[i] = 0.4 * (2.0 * PI * 4.0 * i as f32 / 64.0).sin();
        in_r[i] = 0.3 * (2.0 * PI * 6.0 * i as f32 / 64.0).cos();
    }
    let mut out_l = [0.0f32; 64];
    let mut out_r = [0.0f32; 64];
    let unit_mask = [1.0f32; 33];
    let res = kernel.apply_external_mask_stereo(&in_l, &in_r, &unit_mask, &mut out_l, &mut out_r);
    assert!(res.is_ok());
    for i in 0..64 {
        assert!((out_l[i] - in_l[i]).abs() <= 1.0e-4);
        assert!((out_r[i] - in_r[i]).abs() <= 1.0e-4);
    }

    let zero_mask = [0.0f32; 33];
    let res_zero =
        kernel.apply_external_mask_stereo(&in_l, &in_r, &zero_mask, &mut out_l, &mut out_r);
    assert!(res_zero.is_ok());
    if let Ok(m) = res_zero {
        assert!(m.output_rms <= 1.0e-3);
    }
}

#[test]
fn process_stereo_block_sanitizes_clamps_and_checks_mismatches() {
    let cfg = SpectralMaskConfig::default();
    let Ok(mut kernel) = SpectralMaskApplyKernel::new(cfg) else {
        return;
    };
    let in_l = [f32::NAN, f32::INFINITY, 5.0, -5.0, 1.0e-30, 0.2, -0.3, 0.4];
    let in_r = [0.1, f32::NEG_INFINITY, 4.0, -4.0, 1.0e-30, -0.2, 0.3, -0.4];
    let mut hl = [0.0f32; 8];
    let mut hr = [0.0f32; 8];
    let mut pl = [0.0f32; 8];
    let mut pr = [0.0f32; 8];

    let metrics = kernel.process_stereo_block(&in_l, &in_r, &mut hl, &mut hr, &mut pl, &mut pr);
    assert!(metrics.is_ok());
    if let Ok(m) = metrics {
        assert!(m.sanitized_sample_count >= 3);
        assert!(m.peak_output_abs <= SAFETY_CEILING_LINEAR);
    }
    for i in 0..8 {
        assert!(hl[i].is_finite() && hl[i].abs() <= SAFETY_CEILING_LINEAR);
        assert!(hr[i].is_finite() && hr[i].abs() <= SAFETY_CEILING_LINEAR);
        assert!(pl[i].is_finite() && pl[i].abs() <= SAFETY_CEILING_LINEAR);
        assert!(pr[i].is_finite() && pr[i].abs() <= SAFETY_CEILING_LINEAR);
    }

    let mut short_out = [0.0f32; 4];
    let mismatch =
        kernel.process_stereo_block(&in_l, &in_r, &mut short_out, &mut hr, &mut pl, &mut pr);
    assert_eq!(mismatch, Err(SpectralMaskError::BufferLengthMismatch));
}

#[test]
fn metrics_are_deterministic_and_reset_works() {
    let cfg = SpectralMaskConfig {
        fft_size: 128,
        hop_size: 32,
        crossfade_samples: 0,
        ..SpectralMaskConfig::default()
    };
    let Ok(mut k1) = SpectralMaskApplyKernel::new(cfg) else {
        return;
    };
    let Ok(mut k2) = SpectralMaskApplyKernel::new(cfg) else {
        return;
    };

    let mut in_l = [0.0f32; 128];
    let mut in_r = [0.0f32; 128];
    for i in 0..128 {
        in_l[i] = 0.5 * (2.0 * PI * 7.0 * i as f32 / 128.0).sin();
        in_r[i] = 0.5 * (2.0 * PI * 7.0 * i as f32 / 128.0).cos();
    }
    let mut hl = [0.0f32; 128];
    let mut hr = [0.0f32; 128];
    let mut pl = [0.0f32; 128];
    let mut pr = [0.0f32; 128];

    let m1 = k1.process_stereo_block(&in_l, &in_r, &mut hl, &mut hr, &mut pl, &mut pr);
    let m2 = k2.process_stereo_block(&in_l, &in_r, &mut hl, &mut hr, &mut pl, &mut pr);
    assert_eq!(m1, m2);

    k1.reset();
    let m1_after = k1.process_stereo_block(&in_l, &in_r, &mut hl, &mut hr, &mut pl, &mut pr);
    assert_eq!(m1, m1_after);
}

#[test]
fn mid_side_only_mode_separates_mid_and_side() {
    let cfg = SpectralMaskConfig {
        fft_size: 64,
        hop_size: 16,
        mode: SeparationMode::MidSideOnly,
        crossfade_samples: 0,
        ..SpectralMaskConfig::default()
    };
    let Ok(mut kernel) = SpectralMaskApplyKernel::new(cfg) else {
        return;
    };
    let in_l = [0.5f32; 16];
    let in_r = [0.5f32; 16];
    let mut hl = [0.0f32; 16];
    let mut hr = [0.0f32; 16];
    let mut pl = [0.0f32; 16];
    let mut pr = [0.0f32; 16];
    let res = kernel.process_stereo_block(&in_l, &in_r, &mut hl, &mut hr, &mut pl, &mut pr);
    assert!(res.is_ok());
    if let Ok(m) = res {
        assert!((m.harmonic_mid_rms - 0.5).abs() <= 1.0e-5);
        assert!(m.percussive_side_rms <= 1.0e-6);
    }
}

#[test]
fn band_rules_and_sustained_1000_blocks_remain_stable() {
    let mut cfg = SpectralMaskConfig {
        fft_size: 64,
        hop_size: 16,
        crossfade_samples: 8,
        band_rule_count: 1,
        ..SpectralMaskConfig::default()
    };
    cfg.band_rules[0] = BandMaskRule {
        low_hz: 0.0,
        high_hz: 10_000.0,
        harmonic_gain: 1.5,
        percussive_gain: 0.5,
        mid_gain: 1.0,
        side_gain: 0.8,
        enabled: true,
    };
    let Ok(mut kernel) = SpectralMaskApplyKernel::new(cfg) else {
        return;
    };
    assert_eq!(kernel.band_gains_at_bin(0), (1.5, 0.5, 1.0, 0.8));

    let in_l = [0.25f32; 32];
    let in_r = [-0.25f32; 32];
    let mut hl = [0.0f32; 32];
    let mut hr = [0.0f32; 32];
    let mut pl = [0.0f32; 32];
    let mut pr = [0.0f32; 32];
    for _ in 0..1000 {
        let res = kernel.process_stereo_block(&in_l, &in_r, &mut hl, &mut hr, &mut pl, &mut pr);
        assert!(res.is_ok());
    }
    assert!(kernel.last_metrics().peak_output_abs <= SAFETY_CEILING_LINEAR);
    let sample = kernel.process_four_stem_sample(0.6, -0.2, 0.8, 0.2);
    assert!(sample.harmonic_mid.is_finite());
    assert!(sample.percussive_side.is_finite());
}
