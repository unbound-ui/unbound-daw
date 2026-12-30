#[allow(unused_imports)]
#[path = "../../unbound-daw-dsp/src/headphone_eq_compensation_dsp/mod.rs"]
mod headphone_eq_compensation_dsp;

use core::f32::consts::TAU;

use headphone_eq_compensation_dsp::{
    AcousticCalibrationEngine, CalibrationBandSpec, CalibrationDspError, CalibrationEngineConfig,
    CalibrationFilterKind, ChannelAlignmentParams, DENORMAL_FLOOR, FractionalDelayLine,
    HeadphoneEqCompensationEngine, MAX_CASCADE_BANDS, MAX_DELAY_SAMPLES, MAX_GAIN_DB, MAX_Q,
    MAX_SAMPLE_RATE_HZ, MIN_FREQ_HZ, MIN_GAIN_DB, MIN_Q, MIN_SAMPLE_RATE_HZ, SAFETY_CEILING_LINEAR,
    compute_safe_preamp_db, db_to_linear, design_biquad_coeffs, linear_to_db, sample_magnitude_db,
    sample_phase_rad, sanitize_f32, validate_sample_rate,
};

fn build_peak_band(freq_hz: f32, gain_db: f32, q: f32) -> CalibrationBandSpec {
    CalibrationBandSpec {
        kind: CalibrationFilterKind::Peak,
        freq_hz,
        gain_db,
        q,
        enabled: true,
    }
}

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate_hz: f32, amp: f32) {
    for (idx, sample) in buf.iter_mut().enumerate() {
        let phase = TAU * freq_hz * (idx as f32) / sample_rate_hz;
        *sample = amp * phase.sin();
    }
}

fn measure_peak(samples: &[f32]) -> f32 {
    let mut peak = 0.0_f32;
    for &s in samples {
        let abs = s.abs();
        if abs > peak {
            peak = abs;
        }
    }
    peak
}

fn measure_steady_peak(samples: &[f32], skip: usize) -> f32 {
    let slice = if skip < samples.len() {
        &samples[skip..]
    } else {
        samples
    };
    measure_peak(slice)
}

fn make_prng_step(state: &mut u64) -> f32 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1);
    let bits = ((*state >> 32) as u32) & 0x00FF_FFFF;
    let unit = (bits as f32) / 16_777_215.0;
    unit * 2.0 - 1.0
}

fn is_clean_sample(value: f32) -> bool {
    value.is_finite() && (value == 0.0 || value.abs() >= DENORMAL_FLOOR)
}

#[test]
fn phase_invert_independent_channels_and_cancellation() -> Result<(), CalibrationDspError> {
    let sr = 48_000.0;
    let mut cfg = CalibrationEngineConfig::flat(sr);
    cfg.left_alignment = ChannelAlignmentParams {
        delay_samples: 0.0,
        phase_invert: true,
        trim_linear: 1.0,
    };
    cfg.right_alignment = ChannelAlignmentParams {
        delay_samples: 0.0,
        phase_invert: false,
        trim_linear: 1.0,
    };

    let mut engine = HeadphoneEqCompensationEngine::try_new(&cfg)?;
    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];
    fill_sine(&mut left, 1_000.0, sr, 0.5);
    right.copy_from_slice(&left);

    let telemetry = engine.process_stereo_block(&mut left, &mut right)?;
    assert_eq!(telemetry.sanitized_count, 0);
    assert_eq!(telemetry.limited_samples, 0);
    for (l, r) in left.iter().zip(right.iter()) {
        assert_eq!(l.to_bits(), (-*r).to_bits());
        assert!((l + r).abs() <= 1.0e-7);
    }

    let mut both_inv_cfg = CalibrationEngineConfig::flat(sr);
    both_inv_cfg.band_count = 1;
    both_inv_cfg.bands[0] = build_peak_band(1_200.0, 4.5, 1.4);
    both_inv_cfg.left_alignment = ChannelAlignmentParams {
        delay_samples: 2.25,
        phase_invert: true,
        trim_linear: 0.75,
    };
    both_inv_cfg.right_alignment = ChannelAlignmentParams {
        delay_samples: 0.5,
        phase_invert: true,
        trim_linear: 0.4,
    };

    let mut ref_cfg = both_inv_cfg.clone();
    ref_cfg.left_alignment.phase_invert = false;
    ref_cfg.right_alignment.phase_invert = false;

    let mut inv_engine = HeadphoneEqCompensationEngine::try_new(&both_inv_cfg)?;
    let mut ref_engine = HeadphoneEqCompensationEngine::try_new(&ref_cfg)?;

    let mut l_inv = [0.0_f32; 256];
    let mut r_inv = [0.0_f32; 256];
    fill_sine(&mut l_inv, 440.0, sr, 0.3);
    fill_sine(&mut r_inv, 880.0, sr, 0.35);
    let mut l_ref = l_inv;
    let mut r_ref = r_inv;

    inv_engine.process_stereo_block(&mut l_inv, &mut r_inv)?;
    ref_engine.process_stereo_block(&mut l_ref, &mut r_ref)?;

    for idx in 0..l_inv.len() {
        assert!((l_inv[idx] + l_ref[idx]).abs() <= 1.0e-6);
        assert!((r_inv[idx] + r_ref[idx]).abs() <= 1.0e-6);
    }
    Ok(())
}

#[test]
fn phase_invert_hot_reload_and_rollback_on_error() -> Result<(), CalibrationDspError> {
    let sr = 48_000.0;
    let mut cfg = CalibrationEngineConfig::flat(sr);
    cfg.left_alignment = ChannelAlignmentParams::unity();
    cfg.right_alignment = ChannelAlignmentParams::unity();

    let mut engine = HeadphoneEqCompensationEngine::try_new(&cfg)?;
    let (l0, r0, s0, lim0) = engine.process_sample_pair(0.4, -0.25);
    assert!(!s0 && !lim0);
    assert!((l0 - 0.4).abs() <= 1.0e-7);
    assert!((r0 + 0.25).abs() <= 1.0e-7);

    cfg.left_alignment.phase_invert = true;
    cfg.left_alignment.trim_linear = 0.5;
    engine.apply_config(&cfg)?;

    let (l1, r1, s1, lim1) = engine.process_sample_pair(0.4, -0.25);
    assert!(!s1 && !lim1);
    assert!((l1 + 0.2).abs() <= 1.0e-7);
    assert!((r1 + 0.25).abs() <= 1.0e-7);

    let mut bad_cfg = cfg.clone();
    bad_cfg.left_alignment.delay_samples = MAX_DELAY_SAMPLES as f32;
    let err = engine.apply_config(&bad_cfg);
    assert!(matches!(
        err,
        Err(CalibrationDspError::DelayOutOfRange { .. })
    ));

    let (l2, r2, s2, lim2) = engine.process_sample_pair(0.4, -0.25);
    assert!(!s2 && !lim2);
    assert!((l2 + 0.2).abs() <= 1.0e-7);
    assert!((r2 + 0.25).abs() <= 1.0e-7);
    Ok(())
}

#[test]
fn safe_preamp_headroom_prevents_limiter_clipping() -> Result<(), CalibrationDspError> {
    let sr = 48_000.0;
    let bands = [
        CalibrationBandSpec {
            kind: CalibrationFilterKind::LowShelf,
            freq_hz: 120.0,
            gain_db: 6.0,
            q: 0.707_106_77,
            enabled: true,
        },
        build_peak_band(1_000.0, 9.0, 1.5),
        CalibrationBandSpec {
            kind: CalibrationFilterKind::HighShelf,
            freq_hz: 8_000.0,
            gain_db: 4.0,
            q: 0.707_106_77,
            enabled: true,
        },
    ];

    let preamp_db = compute_safe_preamp_db(&bands, sr)?;
    assert!(preamp_db <= -8.5);
    assert!(preamp_db >= -24.0);
    assert_eq!(compute_safe_preamp_db(&[], sr)?, 0.0);

    let cut_only = [build_peak_band(1_000.0, -6.0, 1.0)];
    assert_eq!(compute_safe_preamp_db(&cut_only, sr)?, 0.0);

    let too_many = [CalibrationBandSpec::bypass(); MAX_CASCADE_BANDS + 1];
    assert_eq!(
        compute_safe_preamp_db(&too_many, sr),
        Err(CalibrationDspError::InvalidBandCount(MAX_CASCADE_BANDS + 1))
    );

    let mut cfg_hot = CalibrationEngineConfig::flat(sr);
    cfg_hot.band_count = bands.len();
    for (idx, spec) in bands.iter().copied().enumerate() {
        cfg_hot.bands[idx] = spec;
    }
    cfg_hot.preamp_linear = 1.0;

    let mut engine_hot = HeadphoneEqCompensationEngine::try_new(&cfg_hot)?;
    let mut left_hot = [0.0_f32; 1_024];
    let mut right_hot = [0.0_f32; 1_024];
    fill_sine(&mut left_hot, 1_000.0, sr, 0.95);
    right_hot.copy_from_slice(&left_hot);
    let tel_hot = engine_hot.process_stereo_block(&mut left_hot, &mut right_hot)?;
    assert!(tel_hot.limited_samples > 0);
    assert!(tel_hot.peak_out <= SAFETY_CEILING_LINEAR + 1.0e-6);

    let mut cfg_safe = cfg_hot;
    cfg_safe.preamp_linear = db_to_linear(preamp_db);
    let mut engine_safe = HeadphoneEqCompensationEngine::try_new(&cfg_safe)?;
    let mut left_safe = [0.0_f32; 1_024];
    let mut right_safe = [0.0_f32; 1_024];
    fill_sine(&mut left_safe, 1_000.0, sr, 0.95);
    right_safe.copy_from_slice(&left_safe);
    let tel_safe = engine_safe.process_stereo_block(&mut left_safe, &mut right_safe)?;
    assert_eq!(tel_safe.limited_samples, 0);
    assert!(tel_safe.peak_out <= SAFETY_CEILING_LINEAR);
    assert!(tel_safe.peak_out > 0.5);
    Ok(())
}

#[test]
fn safety_limiter_clamps_both_polarities_and_respects_disable() -> Result<(), CalibrationDspError> {
    let sr = 48_000.0;
    let mut cfg = CalibrationEngineConfig::flat(sr);
    cfg.preamp_linear = 2.0;
    cfg.safety_limiter_enabled = true;

    let mut engine = HeadphoneEqCompensationEngine::try_new(&cfg)?;
    let mut left = [0.0, 0.4, 0.6, -0.6, 2.5, -2.5, 0.499, -0.499];
    let mut right = [0.0, -0.4, -0.6, 0.6, -2.5, 2.5, -0.499, 0.499];
    let tel = engine.process_stereo_block(&mut left, &mut right)?;
    assert_eq!(tel.limited_samples, 4);
    assert_eq!(tel.peak_out, SAFETY_CEILING_LINEAR);
    assert_eq!(left[2], SAFETY_CEILING_LINEAR);
    assert_eq!(left[3], -SAFETY_CEILING_LINEAR);
    assert_eq!(left[4], SAFETY_CEILING_LINEAR);
    assert_eq!(left[5], -SAFETY_CEILING_LINEAR);
    assert!((left[6] - 0.998).abs() <= 1.0e-6);
    assert!((left[7] + 0.998).abs() <= 1.0e-6);
    assert_eq!(right[2], -SAFETY_CEILING_LINEAR);
    assert_eq!(right[3], SAFETY_CEILING_LINEAR);

    cfg.safety_limiter_enabled = false;
    engine.apply_config(&cfg)?;
    let mut left_unlim = [1.5, -1.5];
    let mut right_unlim = [-1.5, 1.5];
    let tel_unlim = engine.process_stereo_block(&mut left_unlim, &mut right_unlim)?;
    assert_eq!(tel_unlim.limited_samples, 0);
    assert!((tel_unlim.peak_out - 3.0).abs() <= 1.0e-6);
    assert!((left_unlim[0] - 3.0).abs() <= 1.0e-6);
    assert!((left_unlim[1] + 3.0).abs() <= 1.0e-6);

    cfg.safety_limiter_enabled = true;
    cfg.preamp_linear = 1.0;
    cfg.left_alignment.phase_invert = true;
    cfg.left_alignment.trim_linear = 2.0;
    engine.apply_config(&cfg)?;
    let (out_l, out_r, san, lim) = engine.process_sample_pair(0.8, 0.8);
    assert!(!san && lim);
    assert_eq!(out_l, -SAFETY_CEILING_LINEAR);
    assert!((out_r - 0.8).abs() <= 1.0e-6);
    Ok(())
}

#[test]
fn nan_inf_and_denormal_sanitization_recovers_cleanly() -> Result<(), CalibrationDspError> {
    let sr = 48_000.0;
    let mut cfg = CalibrationEngineConfig::flat(sr);
    cfg.band_count = 2;
    cfg.bands[0] = build_peak_band(1_000.0, 3.0, 1.2);
    cfg.bands[1] = CalibrationBandSpec {
        kind: CalibrationFilterKind::HighShelf,
        freq_hz: 6_000.0,
        gain_db: 2.0,
        q: 0.707_106_77,
        enabled: true,
    };
    cfg.left_alignment.delay_samples = 4.5;
    cfg.right_alignment.delay_samples = 2.25;

    let mut engine = HeadphoneEqCompensationEngine::try_new(&cfg)?;
    let denorm = f32::MIN_POSITIVE * 0.25;
    let mut left = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        denorm,
        DENORMAL_FLOOR * 0.5,
        -0.0,
        0.25,
        0.5,
    ];
    let mut right = [
        0.2,
        f32::NAN,
        0.1,
        f32::INFINITY,
        f32::NEG_INFINITY,
        denorm,
        0.25,
        0.5,
    ];

    let tel = engine.process_stereo_block(&mut left, &mut right)?;
    assert!(tel.sanitized_count >= 5);
    assert!((tel.peak_in - 0.5).abs() <= 1.0e-6);
    for idx in 0..left.len() {
        assert!(is_clean_sample(left[idx]));
        assert!(is_clean_sample(right[idx]));
    }

    let mut clean_l = [0.0_f32; 512];
    let mut clean_r = [0.0_f32; 512];
    fill_sine(&mut clean_l, 1_000.0, sr, 0.25);
    clean_r.copy_from_slice(&clean_l);
    let rec_tel = engine.process_stereo_block(&mut clean_l, &mut clean_r)?;
    assert!(rec_tel.peak_out > 0.2);
    for idx in 0..clean_l.len() {
        assert!(is_clean_sample(clean_l[idx]));
        assert!(is_clean_sample(clean_r[idx]));
    }
    Ok(())
}

#[test]
fn non_finite_rejection_in_config_and_helpers() -> Result<(), CalibrationDspError> {
    let sr = 48_000.0;
    let mut bad_sr = CalibrationEngineConfig::flat(f32::NAN);
    assert!(matches!(
        HeadphoneEqCompensationEngine::try_new(&bad_sr),
        Err(CalibrationDspError::InvalidSampleRate(_))
    ));
    bad_sr.sample_rate_hz = MIN_SAMPLE_RATE_HZ - 1.0;
    assert!(matches!(
        HeadphoneEqCompensationEngine::try_new(&bad_sr),
        Err(CalibrationDspError::InvalidSampleRate(_))
    ));
    bad_sr.sample_rate_hz = MAX_SAMPLE_RATE_HZ + 1.0;
    assert!(matches!(
        HeadphoneEqCompensationEngine::try_new(&bad_sr),
        Err(CalibrationDspError::InvalidSampleRate(_))
    ));
    assert_eq!(validate_sample_rate(sr)?, sr);

    let mut bad_preamp = CalibrationEngineConfig::flat(sr);
    bad_preamp.preamp_linear = f32::INFINITY;
    assert_eq!(
        HeadphoneEqCompensationEngine::try_new(&bad_preamp).err(),
        Some(CalibrationDspError::NonFiniteParameter)
    );

    let mut bad_trim = CalibrationEngineConfig::flat(sr);
    bad_trim.right_alignment.trim_linear = f32::NEG_INFINITY;
    assert_eq!(
        HeadphoneEqCompensationEngine::try_new(&bad_trim).err(),
        Some(CalibrationDspError::NonFiniteParameter)
    );

    let mut bad_delay = CalibrationEngineConfig::flat(sr);
    bad_delay.left_alignment.delay_samples = f32::NAN;
    assert_eq!(
        HeadphoneEqCompensationEngine::try_new(&bad_delay).err(),
        Some(CalibrationDspError::NonFiniteParameter)
    );

    let mut bad_band = CalibrationEngineConfig::flat(sr);
    bad_band.band_count = 3;
    bad_band.bands[2] = build_peak_band(MIN_FREQ_HZ - 1.0, 0.0, 1.0);
    assert_eq!(
        HeadphoneEqCompensationEngine::try_new(&bad_band).err(),
        Some(CalibrationDspError::InvalidFilterSpec(2))
    );

    bad_band.bands[2] = build_peak_band(1_000.0, MAX_GAIN_DB + 0.5, 1.0);
    assert_eq!(
        HeadphoneEqCompensationEngine::try_new(&bad_band).err(),
        Some(CalibrationDspError::InvalidFilterSpec(2))
    );

    bad_band.bands[2] = build_peak_band(1_000.0, MIN_GAIN_DB - 0.5, 1.0);
    assert_eq!(
        HeadphoneEqCompensationEngine::try_new(&bad_band).err(),
        Some(CalibrationDspError::InvalidFilterSpec(2))
    );

    bad_band.bands[2] = build_peak_band(1_000.0, 0.0, MIN_Q - 0.05);
    assert_eq!(
        HeadphoneEqCompensationEngine::try_new(&bad_band).err(),
        Some(CalibrationDspError::InvalidFilterSpec(2))
    );

    bad_band.bands[2] = build_peak_band(1_000.0, 0.0, MAX_Q + 1.0);
    assert_eq!(
        HeadphoneEqCompensationEngine::try_new(&bad_band).err(),
        Some(CalibrationDspError::InvalidFilterSpec(2))
    );

    assert_eq!(sanitize_f32(f32::NAN), (0.0, true));
    assert_eq!(sanitize_f32(f32::INFINITY), (0.0, true));
    assert_eq!(sanitize_f32(f32::NEG_INFINITY), (0.0, true));
    assert_eq!(sanitize_f32(DENORMAL_FLOOR * 0.1), (0.0, true));
    assert_eq!(sanitize_f32(0.0), (0.0, false));
    assert_eq!(db_to_linear(f32::NAN), 0.0);
    assert_eq!(linear_to_db(f32::NAN), -240.0);
    assert_eq!(linear_to_db(0.0), -240.0);
    assert_eq!(sample_magnitude_db(&[], f32::NAN, sr), -240.0);
    assert_eq!(sample_phase_rad(&[], f32::NAN, sr), 0.0);

    let mut delay = FractionalDelayLine::new();
    let (dy, dsan) = delay.process_sample(f32::NAN, f32::INFINITY);
    assert_eq!(dy, 0.0);
    assert!(dsan);
    Ok(())
}

#[test]
fn global_bypass_passes_clean_audio_and_sanitizes_poison() -> Result<(), CalibrationDspError> {
    let sr = 48_000.0;
    let mut cfg = CalibrationEngineConfig::flat(sr);
    cfg.global_bypass = true;
    cfg.preamp_linear = 4.0;
    cfg.safety_limiter_enabled = true;
    cfg.band_count = 1;
    cfg.bands[0] = build_peak_band(1_000.0, 12.0, 1.0);
    cfg.left_alignment = ChannelAlignmentParams {
        delay_samples: 12.5,
        phase_invert: true,
        trim_linear: 3.0,
    };
    cfg.right_alignment = ChannelAlignmentParams {
        delay_samples: 3.0,
        phase_invert: true,
        trim_linear: 2.5,
    };

    let mut engine = HeadphoneEqCompensationEngine::try_new(&cfg)?;
    assert_eq!(engine.sample_response_db(1_000.0), 0.0);
    assert_eq!(engine.sample_response_db(100.0), 0.0);

    let orig_l = [0.0_f32, 0.25, -0.5, 1.5, -1.5, 0.75];
    let orig_r = [0.1_f32, -0.25, 0.5, -1.5, 1.5, -0.75];
    let mut left = orig_l;
    let mut right = orig_r;
    let tel = engine.process_stereo_block(&mut left, &mut right)?;
    assert_eq!(tel.sanitized_count, 0);
    assert_eq!(tel.limited_samples, 0);
    for idx in 0..orig_l.len() {
        assert_eq!(left[idx].to_bits(), orig_l[idx].to_bits());
        assert_eq!(right[idx].to_bits(), orig_r[idx].to_bits());
    }

    let (pl, pr, psan, plim) = engine.process_sample_pair(f32::NAN, f32::INFINITY);
    assert_eq!(pl, 0.0);
    assert_eq!(pr, 0.0);
    assert!(psan);
    assert!(!plim);

    cfg.global_bypass = false;
    engine.apply_config(&cfg)?;
    assert!(engine.sample_response_db(1_000.0) > 11.5);
    Ok(())
}

#[test]
fn block_vs_sample_determinism_reset_and_length_mismatch() -> Result<(), CalibrationDspError> {
    let sr = 48_000.0;
    let mut cfg = CalibrationEngineConfig::flat(sr);
    cfg.band_count = 2;
    cfg.bands[0] = build_peak_band(800.0, 5.0, 1.2);
    cfg.bands[1] = build_peak_band(4_000.0, -3.5, 2.0);
    cfg.preamp_linear = db_to_linear(-4.0);
    cfg.left_alignment = ChannelAlignmentParams {
        delay_samples: 3.75,
        phase_invert: true,
        trim_linear: 0.9,
    };
    cfg.right_alignment = ChannelAlignmentParams {
        delay_samples: 1.5,
        phase_invert: false,
        trim_linear: 1.1,
    };

    let mut whole_engine = AcousticCalibrationEngine::try_new(&cfg)?;
    let mut chunk_engine = HeadphoneEqCompensationEngine::try_new(&cfg)?;
    let mut sample_engine = HeadphoneEqCompensationEngine::try_new(&cfg)?;

    let mut src_l = [0.0_f32; 256];
    let mut src_r = [0.0_f32; 256];
    fill_sine(&mut src_l, 500.0, sr, 0.7);
    fill_sine(&mut src_r, 1_500.0, sr, 0.6);

    let mut whole_l = src_l;
    let mut whole_r = src_r;
    whole_engine.process_stereo_block(&mut whole_l, &mut whole_r)?;

    let mut chunk_l = src_l;
    let mut chunk_r = src_r;
    for start in (0..256).step_by(32) {
        chunk_engine.process_stereo_block(
            &mut chunk_l[start..start + 32],
            &mut chunk_r[start..start + 32],
        )?;
    }

    let mut samp_l = [0.0_f32; 256];
    let mut samp_r = [0.0_f32; 256];
    for idx in 0..256 {
        let (ol, or, _, _) = sample_engine.process_sample_pair(src_l[idx], src_r[idx]);
        samp_l[idx] = ol;
        samp_r[idx] = or;
    }

    for idx in 0..256 {
        assert_eq!(whole_l[idx].to_bits(), chunk_l[idx].to_bits());
        assert_eq!(whole_r[idx].to_bits(), chunk_r[idx].to_bits());
        assert_eq!(whole_l[idx].to_bits(), samp_l[idx].to_bits());
        assert_eq!(whole_r[idx].to_bits(), samp_r[idx].to_bits());
    }

    let mismatch = whole_engine.process_stereo_block(&mut whole_l[..16], &mut whole_r[..15]);
    assert_eq!(
        mismatch,
        Err(CalibrationDspError::BlockLengthMismatch {
            left: 16,
            right: 15,
        })
    );

    let _ = whole_engine.process_sample_pair(f32::NAN, f32::INFINITY);
    whole_engine.reset_state();
    let mut replay_l = src_l;
    let mut replay_r = src_r;
    whole_engine.process_stereo_block(&mut replay_l, &mut replay_r)?;
    for idx in 0..256 {
        assert_eq!(replay_l[idx].to_bits(), samp_l[idx].to_bits());
        assert_eq!(replay_r[idx].to_bits(), samp_r[idx].to_bits());
    }
    Ok(())
}

#[test]
fn multi_band_response_and_fractional_delay_alignment() -> Result<(), CalibrationDspError> {
    let sr = 48_000.0;
    let specs = [
        CalibrationBandSpec::bypass(),
        build_peak_band(1_000.0, 6.0, 2.0),
        CalibrationBandSpec {
            kind: CalibrationFilterKind::LowShelf,
            freq_hz: 150.0,
            gain_db: 3.0,
            q: 0.707_106_77,
            enabled: true,
        },
        CalibrationBandSpec {
            kind: CalibrationFilterKind::HighShelf,
            freq_hz: 8_000.0,
            gain_db: -3.0,
            q: 0.707_106_77,
            enabled: true,
        },
        CalibrationBandSpec {
            kind: CalibrationFilterKind::LowPass,
            freq_hz: 12_000.0,
            gain_db: 0.0,
            q: 0.707_106_77,
            enabled: true,
        },
        CalibrationBandSpec {
            kind: CalibrationFilterKind::HighPass,
            freq_hz: 40.0,
            gain_db: 0.0,
            q: 0.707_106_77,
            enabled: true,
        },
    ];

    for spec in specs {
        let coeffs = design_biquad_coeffs(spec, sr)?;
        assert!(coeffs.is_finite());
        let mag = sample_magnitude_db(&[coeffs], 1_000.0, sr);
        let phase = sample_phase_rad(&[coeffs], 1_000.0, sr);
        assert!(mag.is_finite());
        assert!(phase.is_finite());
    }

    let mut eq_cfg = CalibrationEngineConfig::flat(sr);
    eq_cfg.band_count = 1;
    eq_cfg.bands[0] = build_peak_band(1_000.0, -6.0, 1.0);
    let mut eq_engine = HeadphoneEqCompensationEngine::try_new(&eq_cfg)?;
    let expected_db = eq_engine.sample_response_db(1_000.0);
    assert!((expected_db + 6.0).abs() <= 0.15);

    let mut sine_l = [0.0_f32; 2_048];
    let mut sine_r = [0.0_f32; 2_048];
    fill_sine(&mut sine_l, 1_000.0, sr, 0.5);
    sine_r.copy_from_slice(&sine_l);
    eq_engine.process_stereo_block(&mut sine_l, &mut sine_r)?;
    let measured_peak = measure_steady_peak(&sine_l, 1_024);
    let measured_db = linear_to_db(measured_peak / 0.5);
    assert!((measured_db - expected_db).abs() <= 0.2);

    let mut del_cfg = CalibrationEngineConfig::flat(sr);
    del_cfg.safety_limiter_enabled = false;
    del_cfg.left_alignment.delay_samples = 2.25;
    del_cfg.right_alignment.delay_samples = 5.0;
    let mut del_engine = HeadphoneEqCompensationEngine::try_new(&del_cfg)?;
    let mut imp_l = [0.0_f32; 16];
    let mut imp_r = [0.0_f32; 16];
    imp_l[0] = 1.0;
    imp_r[0] = 1.0;
    del_engine.process_stereo_block(&mut imp_l, &mut imp_r)?;
    assert!((imp_l[2] - 0.75).abs() <= 1.0e-6);
    assert!((imp_l[3] - 0.25).abs() <= 1.0e-6);
    assert!((imp_r[5] - 1.0).abs() <= 1.0e-6);
    Ok(())
}

#[test]
fn soak_stability_and_send_sync_bounds() -> Result<(), CalibrationDspError> {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<HeadphoneEqCompensationEngine>();
    assert_send_sync::<CalibrationEngineConfig>();
    assert_send_sync::<FractionalDelayLine>();

    let sr = 96_000.0;
    let mut cfg = CalibrationEngineConfig::flat(sr);
    cfg.band_count = 3;
    cfg.bands[0] = build_peak_band(120.0, 6.0, 1.0);
    cfg.bands[1] = build_peak_band(2_400.0, 8.0, 2.5);
    cfg.bands[2] = build_peak_band(10_000.0, -4.0, 1.2);
    let safe_db = compute_safe_preamp_db(&cfg.bands[..3], sr)?;
    cfg.preamp_linear = db_to_linear(safe_db);
    cfg.left_alignment = ChannelAlignmentParams {
        delay_samples: 1.5,
        phase_invert: false,
        trim_linear: 1.0,
    };
    cfg.right_alignment = ChannelAlignmentParams {
        delay_samples: 3.25,
        phase_invert: true,
        trim_linear: 1.2,
    };

    let mut engine = HeadphoneEqCompensationEngine::try_new(&cfg)?;
    let mut rng = 0x5EED_CAFE_BABE_1234_u64;
    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];

    for block_idx in 0..64 {
        for idx in 0..256 {
            left[idx] = make_prng_step(&mut rng) * 1.4;
            right[idx] = make_prng_step(&mut rng) * 1.4;
        }
        if block_idx % 8 == 3 {
            left[17] = f32::NAN;
            right[42] = f32::INFINITY;
            left[99] = f32::NEG_INFINITY;
        }
        if block_idx % 16 == 0 {
            cfg.global_bypass = !cfg.global_bypass;
            cfg.left_alignment.phase_invert = !cfg.left_alignment.phase_invert;
            engine.apply_config(&cfg)?;
        }
        let tel = engine.process_stereo_block(&mut left, &mut right)?;
        assert!(tel.peak_out.is_finite());
        for idx in 0..256 {
            assert!(is_clean_sample(left[idx]));
            assert!(is_clean_sample(right[idx]));
            if !cfg.global_bypass {
                assert!(left[idx].abs() <= SAFETY_CEILING_LINEAR);
                assert!(right[idx].abs() <= SAFETY_CEILING_LINEAR);
            }
        }
    }
    Ok(())
}
