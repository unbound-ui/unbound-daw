use super::*;

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn approx_eq(a: f32, b: f32, tol: f32) -> bool {
    abs_f32(a - b) <= tol
}

fn sine_sample(freq_hz: f64, sample_rate_hz: f64, frame: usize) -> f32 {
    let phase = core::f64::consts::TAU * freq_hz * (frame as f64) / sample_rate_hz;
    sin_cos_f64(phase).0 as f32
}

fn measure_rms_mid_side(
    proc_: &mut MidSideMatrixEqProcessor,
    sample_rate_hz: f64,
    frames: usize,
    skip_frames: usize,
    mut source: impl FnMut(usize) -> (f32, f32),
) -> (f64, f64) {
    let mut mid_sq = 0.0;
    let mut side_sq = 0.0;
    let mut count = 0usize;
    for i in 0..frames {
        let (il, ir) = source(i);
        let (ol, or) = proc_.process_frame(il, ir);
        if i >= skip_frames {
            let (m, s) = encode_ms(ol, or, proc_.config().mode);
            mid_sq += (m as f64) * (m as f64);
            side_sq += (s as f64) * (s as f64);
            count += 1;
        }
    }
    let _ = sample_rate_hz;
    let inv = 1.0 / (count as f64);
    (sqrt_f64(mid_sq * inv), sqrt_f64(side_sq * inv))
}

#[test]
fn config_validation_rejects_invalid_values() {
    let base = MidSideMatrixEqConfig::default();
    assert!(base.validate().is_ok());

    let mut bad = base;
    bad.sample_rate_hz = 4_000.0;
    let err = bad.validate().err();
    assert_eq!(err, Some(MidSideEqError::InvalidSampleRate));
    assert!(
        MidSideEqError::InvalidSampleRate
            .as_str()
            .contains("采样率")
    );

    let mut bad = base;
    bad.mid_gain_db = 30.0;
    assert_eq!(
        bad.validate().err(),
        Some(MidSideEqError::InvalidMatrixGainDb)
    );

    let mut bad = base;
    bad.side_gain_db = f32::NAN;
    assert_eq!(
        bad.validate().err(),
        Some(MidSideEqError::InvalidMatrixGainDb)
    );

    let mut bad = base;
    bad.stereo_width = 2.5;
    assert_eq!(
        bad.validate().err(),
        Some(MidSideEqError::InvalidStereoWidth)
    );

    let mut bad = base;
    bad.side_bass_mono_hz = 25_000.0;
    assert_eq!(
        bad.validate().err(),
        Some(MidSideEqError::InvalidBassMonoFreq)
    );

    let mut bad = base;
    bad.mid_eq.low_cut_hz = 2.0;
    assert_eq!(
        bad.validate().err(),
        Some(MidSideEqError::InvalidLowCutFreq)
    );

    let mut bad = base;
    bad.side_eq.high_shelf_hz = 24_000.0;
    assert_eq!(
        bad.validate().err(),
        Some(MidSideEqError::InvalidHighShelfFreq)
    );

    let mut bad = base;
    bad.mid_eq.high_shelf_gain_db = -24.0;
    assert_eq!(
        bad.validate().err(),
        Some(MidSideEqError::InvalidHighShelfGainDb)
    );

    let mut bad = base;
    bad.side_eq.high_shelf_q = 0.1;
    assert_eq!(bad.validate().err(), Some(MidSideEqError::InvalidShelfQ));
}

#[test]
fn encode_decode_round_trip_both_modes() {
    let pairs = [
        (0.0_f32, 0.0_f32),
        (1.0, 1.0),
        (1.0, -1.0),
        (0.75, -0.25),
        (-0.4, 0.9),
    ];
    for mode in [MidSideMode::Standard, MidSideMode::HalfSumDiff] {
        for (l, r) in pairs {
            let (m, s) = encode_ms(l, r, mode);
            let (rl, rr) = decode_ms(m, s, mode);
            assert!(approx_eq(l, rl, 1.0e-5));
            assert!(approx_eq(r, rr, 1.0e-5));
        }
    }
}

#[test]
fn mono_and_antiphase_matrix_separation() {
    let mut cfg = MidSideMatrixEqConfig::default();
    cfg.mode = MidSideMode::Standard;
    let Ok(mut proc_mono) = MidSideMatrixEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let (m_rms, s_rms) = measure_rms_mid_side(&mut proc_mono, 48_000.0, 2048, 0, |i| {
        let v = sine_sample(440.0, 48_000.0, i);
        (v, v)
    });
    assert!(m_rms > 0.9);
    assert!(s_rms < 1.0e-6);
    assert!(approx_eq(proc_mono.telemetry().correlation, 1.0, 1.0e-5));

    let Ok(mut proc_anti) = MidSideMatrixEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let (m_rms, s_rms) = measure_rms_mid_side(&mut proc_anti, 48_000.0, 2048, 0, |i| {
        let v = sine_sample(440.0, 48_000.0, i);
        (v, -v)
    });
    assert!(m_rms < 1.0e-6);
    assert!(s_rms > 0.9);
    assert!(approx_eq(proc_anti.telemetry().correlation, -1.0, 1.0e-5));
}

#[test]
fn stereo_width_and_bypass_behave_correctly() {
    let mut cfg = MidSideMatrixEqConfig::default();
    cfg.stereo_width = 0.0;
    let Ok(mut proc_mono) = MidSideMatrixEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let (ol, or) = proc_mono.process_frame(0.8, -0.2);
    assert!(approx_eq(ol, or, 1.0e-6));
    assert!(approx_eq(ol, 0.3, 1.0e-5));

    let mut cfg_wide = MidSideMatrixEqConfig::default();
    cfg_wide.stereo_width = 2.0;
    let Ok(mut proc_wide) = MidSideMatrixEqProcessor::new(cfg_wide) else {
        assert!(false);
        return;
    };
    let (ol, or) = proc_wide.process_frame(0.5, -0.5);
    assert!(approx_eq(ol, 1.0, 1.0e-5));
    assert!(approx_eq(or, -1.0, 1.0e-5));

    cfg_wide.bypass = true;
    assert!(proc_wide.update_config(cfg_wide).is_ok());
    let (bl, br) = proc_wide.process_frame(0.5, -0.5);
    assert!(approx_eq(bl, 0.5, 1.0e-6));
    assert!(approx_eq(br, -0.5, 1.0e-6));
}

#[test]
fn independent_low_cut_slopes_attenuate_sub_bass() {
    let sr = 48_000.0;
    let mut cfg_12 = MidSideMatrixEqConfig::default();
    cfg_12.mid_eq.low_cut_slope = LowCutSlope::Slope12DbPerOct;
    cfg_12.mid_eq.low_cut_hz = 200.0;
    let Ok(mut proc_12) = MidSideMatrixEqProcessor::new(cfg_12) else {
        assert!(false);
        return;
    };
    let (mid_12, side_12) = measure_rms_mid_side(&mut proc_12, sr, 8192, 4096, |i| {
        let sub = sine_sample(40.0, sr, i);
        let side_hi = sine_sample(1_000.0, sr, i) * 0.5;
        (sub + side_hi, sub - side_hi)
    });

    let mut cfg_24 = cfg_12;
    cfg_24.mid_eq.low_cut_slope = LowCutSlope::Slope24DbPerOct;
    let Ok(mut proc_24) = MidSideMatrixEqProcessor::new(cfg_24) else {
        assert!(false);
        return;
    };
    let (mid_24, side_24) = measure_rms_mid_side(&mut proc_24, sr, 8192, 4096, |i| {
        let sub = sine_sample(40.0, sr, i);
        let side_hi = sine_sample(1_000.0, sr, i) * 0.5;
        (sub + side_hi, sub - side_hi)
    });

    assert!(mid_12 < 0.08);
    assert!(mid_24 < mid_12 * 0.25);
    assert!(approx_eq(side_12 as f32, side_24 as f32, 1.0e-4));
    assert!(side_12 > 0.45);
}

#[test]
fn side_bass_mono_removes_side_low_end_without_affecting_mid() {
    let sr = 48_000.0;
    let mut cfg = MidSideMatrixEqConfig::default();
    cfg.side_bass_mono_enabled = true;
    cfg.side_bass_mono_hz = 180.0;
    let Ok(mut proc_) = MidSideMatrixEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let (m_rms, s_rms) = measure_rms_mid_side(&mut proc_, sr, 8192, 4096, |i| {
        let sub = sine_sample(45.0, sr, i);
        (sub, 0.0)
    });
    assert!(m_rms > 0.48);
    assert!(s_rms < 0.05);
}

#[test]
fn high_shelf_shapes_high_band_independently() {
    let sr = 48_000.0;
    let mut cfg = MidSideMatrixEqConfig::default();
    cfg.side_eq.high_shelf_enabled = true;
    cfg.side_eq.high_shelf_hz = 4_000.0;
    cfg.side_eq.high_shelf_gain_db = 6.0;
    let Ok(mut proc_hi) = MidSideMatrixEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let (m_hi, s_hi) = measure_rms_mid_side(&mut proc_hi, sr, 6144, 2048, |i| {
        let v = sine_sample(12_000.0, sr, i) * 0.25;
        (v, -v)
    });
    let expected_side_in = 0.25 * sqrt_f64(2.0) * 0.707_106_78;
    let gain_ratio = s_hi / expected_side_in;
    assert!(m_hi < 1.0e-5);
    assert!(gain_ratio > 1.85 && gain_ratio < 2.15);

    let Ok(mut proc_lo) = MidSideMatrixEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let (_, s_lo) = measure_rms_mid_side(&mut proc_lo, sr, 6144, 2048, |i| {
        let v = sine_sample(150.0, sr, i) * 0.25;
        (v, -v)
    });
    let lo_ratio = s_lo / expected_side_in;
    assert!(lo_ratio > 0.96 && lo_ratio < 1.04);
}

#[test]
fn non_finite_inputs_are_sanitized() {
    let Ok(mut proc_) = MidSideMatrixEqProcessor::new(MidSideMatrixEqConfig::default()) else {
        assert!(false);
        return;
    };
    let (ol, or) = proc_.process_frame(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());
    assert_eq!(ol, 0.0);
    assert_eq!(or, 0.0);
    assert_eq!(proc_.telemetry().sanitized_non_finite_count, 2);
}

#[test]
fn block_interleaved_and_reset_consistency() {
    let mut cfg = MidSideMatrixEqConfig::default();
    cfg.mid_gain_db = 3.0;
    cfg.side_gain_db = -2.0;
    cfg.mid_eq.low_cut_slope = LowCutSlope::Slope12DbPerOct;
    cfg.mid_eq.low_cut_hz = 80.0;
    cfg.side_eq.high_shelf_enabled = true;
    cfg.side_eq.high_shelf_gain_db = 4.0;

    let Ok(mut p1) = MidSideMatrixEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut p2) = MidSideMatrixEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut p3) = MidSideMatrixEqProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut l = [0.1_f32, -0.3, 0.4, 0.2];
    let mut r = [-0.2_f32, 0.5, -0.1, 0.3];
    let mut ol = [0.0_f32; 4];
    let mut or = [0.0_f32; 4];
    let mut inter = [0.1_f32, -0.2, -0.3, 0.5, 0.4, -0.1, 0.2, 0.3];

    assert!(p1.process_block_into(&l, &r, &mut ol, &mut or).is_ok());
    assert!(p2.process_block(&mut l, &mut r).is_ok());
    assert!(p3.process_interleaved(&mut inter).is_ok());

    for i in 0..4 {
        assert!(approx_eq(ol[i], l[i], 1.0e-6));
        assert!(approx_eq(or[i], r[i], 1.0e-6));
        assert!(approx_eq(ol[i], inter[i * 2], 1.0e-6));
        assert!(approx_eq(or[i], inter[i * 2 + 1], 1.0e-6));
    }

    assert_eq!(
        p1.process_block(&mut [0.0; 2], &mut [0.0; 3]).err(),
        Some(MidSideEqError::BufferLengthMismatch)
    );
    assert_eq!(
        p1.process_interleaved(&mut [0.0; 3]).err(),
        Some(MidSideEqError::OddInterleavedLength)
    );

    assert_eq!(p1.telemetry().processed_frames, 4);
    p1.reset();
    assert_eq!(p1.telemetry().processed_frames, 0);
    assert_eq!(p1.telemetry().sanitized_non_finite_count, 0);
}
