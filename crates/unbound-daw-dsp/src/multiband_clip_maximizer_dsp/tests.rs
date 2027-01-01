use super::*;

#[test]
fn config_validation_returns_chinese_errors() {
    let mut cfg = MultibandMaximizerConfig::default();
    cfg.sample_rate_hz = 1000.0;
    let err = MultibandClipMaximizer::new(cfg).err();
    assert_eq!(err, Some(MaximizerError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.message_zh().contains("采样率"));
        assert!(!e.to_string().is_empty());
    }

    let mut cfg2 = MultibandMaximizerConfig::default();
    cfg2.low_mid_hz = 4000.0;
    cfg2.mid_high_hz = 1000.0;
    assert_eq!(
        MultibandClipMaximizer::new(cfg2).err(),
        Some(MaximizerError::InvalidCrossoverFreq)
    );

    let mut cfg3 = MultibandMaximizerConfig::default();
    cfg3.ceiling_db = 2.0;
    assert_eq!(
        MultibandClipMaximizer::new(cfg3).err(),
        Some(MaximizerError::InvalidCeilingDb)
    );

    let mut cfg4 = MultibandMaximizerConfig::default();
    cfg4.mix = 1.5;
    assert_eq!(
        MultibandClipMaximizer::new(cfg4).err(),
        Some(MaximizerError::InvalidMix)
    );

    let mut cfg5 = MultibandMaximizerConfig::default();
    cfg5.coherence_warn_threshold = 0.2;
    cfg5.coherence_fail_threshold = 0.8;
    assert_eq!(
        MultibandClipMaximizer::new(cfg5).err(),
        Some(MaximizerError::InvalidCoherenceThreshold)
    );
}

#[test]
fn soft_clip_curves_are_odd_monotonic_and_bounded() {
    let thr = db_to_linear(-3.0);
    let curves = [
        SoftClipCurve::TanhSoft,
        SoftClipCurve::CubicSoft,
        SoftClipCurve::ArctanSoft,
        SoftClipCurve::HardKnee,
    ];
    for curve in curves {
        assert!(!curve.label_zh().is_empty());
        let mut prev = 0.0;
        let mut step = 0;
        while step <= 40 {
            let x = (step as f64) * 0.1;
            let pos = eval_soft_clip(x, thr, 6.0, curve);
            let neg = eval_soft_clip(-x, thr, 6.0, curve);
            assert!((pos + neg).abs() < 1.0e-12);
            assert!(pos >= prev - 1.0e-12);
            assert!(pos <= thr + 1.0e-12);
            prev = pos;
            step += 1;
        }
    }
}

#[test]
fn crossover_recombination_preserves_phase_coherence() {
    let mut cfg = MultibandMaximizerConfig::default();
    cfg.low_band.bypass = true;
    cfg.mid_band.bypass = true;
    cfg.high_band.bypass = true;
    cfg.ceiling_db = 0.0;
    let Ok(mut proc_unit) = MultibandClipMaximizer::new(cfg) else {
        assert!(false);
        return;
    };

    let sr = cfg.sample_rate_hz;
    let mut i = 0usize;
    let mut energy = 0.0;
    while i < 2048 {
        let t = (i as f64) / sr;
        let sig = 0.25 * sin_approx(TWO_PI * 100.0 * t)
            + 0.25 * sin_approx(TWO_PI * 1000.0 * t)
            + 0.25 * sin_approx(TWO_PI * 8000.0 * t);
        let (out_l, out_r) = proc_unit.process_frame(sig, sig);
        assert!(out_l.is_finite() && out_r.is_finite());
        assert!((out_l - out_r).abs() < 1.0e-12);
        if i >= 512 {
            energy += out_l * out_l;
        }
        i += 1;
    }
    assert!(energy > 10.0);
    let tel = proc_unit.telemetry();
    assert_eq!(tel.coherence_status, PhaseCoherenceStatus::Coherent);
    assert!(tel.phase_coherence > 0.99);
    assert!(tel.stereo_correlation > 0.99);
}

#[test]
fn per_band_drive_increases_loudness_and_respects_ceiling() {
    let mut cfg = MultibandMaximizerConfig::default();
    cfg.low_band.drive_db = 12.0;
    cfg.mid_band.drive_db = 9.0;
    cfg.high_band.drive_db = 6.0;
    cfg.ceiling_db = -1.0;
    let ceiling_lin = db_to_linear(-1.0);
    let Ok(mut proc_unit) = MultibandClipMaximizer::new(cfg) else {
        assert!(false);
        return;
    };

    let sr = cfg.sample_rate_hz;
    let mut i = 0usize;
    let mut max_out = 0.0f64;
    while i < 2048 {
        let t = (i as f64) / sr;
        let sig = 0.4 * sin_approx(TWO_PI * 120.0 * t)
            + 0.4 * sin_approx(TWO_PI * 1200.0 * t)
            + 0.4 * sin_approx(TWO_PI * 6000.0 * t);
        let (out_l, out_r) = proc_unit.process_frame(sig, sig * 0.95);
        max_out = max_out.max(out_l.abs().max(out_r.abs()));
        assert!(out_l.abs() <= ceiling_lin + 1.0e-9);
        assert!(out_r.abs() <= ceiling_lin + 1.0e-9);
        i += 1;
    }
    let tel = proc_unit.telemetry();
    assert!(max_out > 0.3);
    assert!(tel.output_peak <= ceiling_lin + 1.0e-9);
    assert!(tel.bands[0].max_gr_db > 0.0 || tel.limiter_max_gr_db > 0.0);
    assert_eq!(tel.processed_frames, 2048);
}

#[test]
fn denormal_and_non_finite_inputs_are_sanitized() {
    let cfg = MultibandMaximizerConfig::default();
    let Ok(mut proc_unit) = MultibandClipMaximizer::new(cfg) else {
        assert!(false);
        return;
    };
    let inputs = [
        (1.0e-30, -1.0e-30),
        (f64::NAN, f64::INFINITY),
        (f64::NEG_INFINITY, 1.0e-25),
    ];
    for (l, r) in inputs {
        let (ol, or) = proc_unit.process_frame(l, r);
        assert!(ol.is_finite() && or.is_finite());
    }
    let tel = proc_unit.telemetry();
    assert_eq!(tel.denormal_flushed_count, 6);
}

#[test]
fn block_processing_and_mismatch_error() {
    let cfg = MultibandMaximizerConfig::default();
    let Ok(mut proc_unit) = MultibandClipMaximizer::new(cfg) else {
        assert!(false);
        return;
    };
    let mut left = [0.1f64; 64];
    let mut right = [0.1f64; 63];
    assert_eq!(
        proc_unit.process_block(&mut left, &mut right),
        Err(MaximizerError::BufferLengthMismatch)
    );
    let mut right_ok = [0.1f64; 64];
    assert!(proc_unit.process_block(&mut left, &mut right_ok).is_ok());

    let mut left32 = [0.1f32; 32];
    let mut right32 = [0.1f32; 32];
    assert!(
        proc_unit
            .process_block_f32(&mut left32, &mut right32)
            .is_ok()
    );

    let mut right32_bad = [0.1f32; 31];
    assert_eq!(
        proc_unit.process_block_f32(&mut left32, &mut right32_bad),
        Err(MaximizerError::BufferLengthMismatch)
    );
    proc_unit.reset();
    assert_eq!(proc_unit.telemetry().processed_frames, 0);
}
