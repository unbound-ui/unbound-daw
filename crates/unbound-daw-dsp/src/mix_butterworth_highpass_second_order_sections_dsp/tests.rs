use super::*;

fn abs_diff(a: f64, b: f64) -> f64 {
    let d = a - b;
    if d < 0.0 { -d } else { d }
}

fn sine_wave(freq_hz: f64, sample_rate_hz: f64, frame: usize) -> f64 {
    sin_f64(TAU * freq_hz * (frame as f64) / sample_rate_hz)
}

#[test]
fn validates_config_and_chinese_errors() {
    let mut cfg = ButterworthHpConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(ButterworthHpError::InvalidSampleRate));
    assert!(
        ButterworthHpError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = ButterworthHpConfig::default();
    cfg.cutoff_hz = 24_000.0;
    assert_eq!(cfg.validate(), Err(ButterworthHpError::InvalidCutoffHz));
    assert!(
        ButterworthHpError::InvalidCutoffHz
            .message_zh()
            .contains("截止频率")
    );

    cfg = ButterworthHpConfig::default();
    cfg.order = 0;
    assert_eq!(cfg.validate(), Err(ButterworthHpError::InvalidOrder));
    cfg.order = 17;
    assert_eq!(cfg.validate(), Err(ButterworthHpError::InvalidOrder));
    assert!(
        ButterworthHpError::InvalidOrder
            .message_zh()
            .contains("阶数")
    );

    cfg = ButterworthHpConfig::default();
    cfg.channels = 0;
    assert_eq!(cfg.validate(), Err(ButterworthHpError::InvalidChannelCount));
    cfg.channels = 9;
    assert_eq!(cfg.validate(), Err(ButterworthHpError::InvalidChannelCount));

    cfg = ButterworthHpConfig::default();
    cfg.smoothing_ms = -1.0;
    assert_eq!(cfg.validate(), Err(ButterworthHpError::InvalidSmoothingMs));
}

#[test]
fn cutoff_hits_minus_3db_across_orders() {
    let sr = 48_000.0;
    let fc = 120.0;
    let expected = 1.0 / SQRT_2;

    let mut order = 1u8;
    while order <= 16 {
        let spec_res = SosCascadeSpec::design(sr, fc, order);
        assert!(spec_res.is_ok());
        if let Ok(spec) = spec_res {
            assert!(spec.is_all_stable());
            let mag_res = spec.magnitude_at(fc);
            assert!(mag_res.is_ok());
            if let Ok(mag) = mag_res {
                assert!(abs_diff(mag, expected) < 1.0e-5);
            }
            let db_res = spec.magnitude_db_at(fc);
            assert!(db_res.is_ok());
            if let Ok(db) = db_res {
                assert!(abs_diff(db, -3.010299956639812) < 1.0e-3);
            }
        }
        order += 1;
    }
}

#[test]
fn dc_rejected_and_nyquist_passed() {
    let sr = 48_000.0;
    let mut order = 1u8;
    while order <= 16 {
        if let Ok(spec) = SosCascadeSpec::design(sr, 200.0, order) {
            if let Ok(dc_mag) = spec.magnitude_at(0.0) {
                assert!(dc_mag < 1.0e-12);
            }
            if let Ok(nyq_mag) = spec.magnitude_at(sr * 0.5) {
                assert!(abs_diff(nyq_mag, 1.0) < 1.0e-6);
            }
        }
        order += 1;
    }
}

#[test]
fn stopband_slope_matches_order() {
    let sr = 96_000.0;
    let fc = 1_000.0;
    let probe = 100.0;

    let mut order = 1u8;
    while order <= 8 {
        if let Ok(spec) = SosCascadeSpec::design(sr, fc, order)
            && let Ok(mag_db) = spec.magnitude_db_at(probe)
        {
            let theoretical = linear_to_db(butterworth_magnitude_theoretical(probe, fc, order));
            assert!(abs_diff(mag_db, theoretical) < 0.15);
        }
        order += 1;
    }
}

#[test]
fn section_counts_and_slopes_are_consistent() {
    let slopes = [
        ButterworthHpSlope::Slope6Db,
        ButterworthHpSlope::Slope12Db,
        ButterworthHpSlope::Slope18Db,
        ButterworthHpSlope::Slope24Db,
        ButterworthHpSlope::Slope36Db,
        ButterworthHpSlope::Slope48Db,
        ButterworthHpSlope::Slope72Db,
        ButterworthHpSlope::Slope96Db,
    ];
    let mut i = 0usize;
    while i < slopes.len() {
        let slope = slopes[i];
        let order = slope.to_order();
        assert_eq!(order.section_count(), (order.value() as usize).div_ceil(2));
        assert!(slope.label_zh().contains("倍频程"));
        assert!(slope.db_per_oct() > 0.0);
        i += 1;
    }
}

#[test]
fn dsp_attenuates_low_tone_and_passes_high_tone() {
    let sr = 48_000.0;
    let cfg = ButterworthHpConfig {
        sample_rate_hz: sr,
        cutoff_hz: 500.0,
        order: 4,
        channels: 2,
        smoothing_ms: 0.0,
        bypassed: false,
    };
    let dsp_res = ButterworthHighpassSosDsp::new(cfg);
    assert!(dsp_res.is_ok());
    let Ok(mut dsp) = dsp_res else {
        return;
    };

    let mut low_peak = 0.0;
    let mut frame_idx = 0usize;
    while frame_idx < 4_000 {
        let s = sine_wave(50.0, sr, frame_idx);
        let y = dsp.process_sample(0, s);
        if frame_idx >= 2_500 {
            let a = abs_f64(y);
            if a > low_peak {
                low_peak = a;
            }
        }
        frame_idx += 1;
    }
    assert!(low_peak < 0.002);

    dsp.reset_state();
    let mut high_peak = 0.0;
    frame_idx = 0;
    while frame_idx < 4_000 {
        let s = sine_wave(5_000.0, sr, frame_idx);
        let y = dsp.process_sample(0, s);
        if frame_idx >= 2_500 {
            let a = abs_f64(y);
            if a > high_peak {
                high_peak = a;
            }
        }
        frame_idx += 1;
    }
    assert!(abs_diff(high_peak, 1.0) < 0.02);
}

#[test]
fn dsp_nan_guard_bypass_and_smoothing() {
    let cfg = ButterworthHpConfig {
        sample_rate_hz: 48_000.0,
        cutoff_hz: 100.0,
        order: 4,
        channels: 2,
        smoothing_ms: 5.0,
        bypassed: false,
    };
    let Ok(mut dsp) = ButterworthHighpassSosDsp::new(cfg) else {
        return;
    };

    let out_nan = dsp.process_sample(0, f64::NAN);
    assert_eq!(out_nan, 0.0);
    let out_inf = dsp.process_sample(0, f64::INFINITY);
    assert_eq!(out_inf, 0.0);
    assert_eq!(dsp.telemetry().nan_guard_triggers, 2);

    dsp.set_bypassed(true);
    let bypassed_val = dsp.process_sample(1, 0.37);
    assert!(abs_diff(bypassed_val, 0.37) < 1.0e-12);

    dsp.set_bypassed(false);
    assert!(dsp.set_cutoff_hz(1_000.0).is_ok());
    let start_fc = dsp.current_cutoff_hz();
    assert!(start_fc < 1_000.0);

    let mut i = 0usize;
    while i < 50 {
        let mut frame = [0.0, 0.0];
        dsp.process_frame(&mut frame);
        i += 1;
    }
    let mid_fc = dsp.current_cutoff_hz();
    assert!(mid_fc > start_fc && mid_fc < 1_000.0);

    while i < 5_000 {
        let mut frame = [0.0, 0.0];
        dsp.process_frame(&mut frame);
        i += 1;
    }
    assert!(abs_diff(dsp.current_cutoff_hz(), 1_000.0) < 0.1);
}

#[test]
fn dsp_interleaved_and_planar_match() {
    let sr = 48_000.0;
    let cfg = ButterworthHpConfig {
        sample_rate_hz: sr,
        cutoff_hz: 180.0,
        order: 6,
        channels: 2,
        smoothing_ms: 0.0,
        bypassed: false,
    };
    let Ok(mut dsp_a) = ButterworthHighpassSosDsp::new(cfg) else {
        return;
    };
    let Ok(mut dsp_b) = ButterworthHighpassSosDsp::new(cfg) else {
        return;
    };

    let frames = 256usize;
    let mut interleaved = [0.0f64; 512];
    let mut ch0 = [0.0f64; 256];
    let mut ch1 = [0.0f64; 256];

    let mut i = 0usize;
    while i < frames {
        let l = sine_wave(120.0, sr, i) * 0.5 + sine_wave(2_400.0, sr, i) * 0.3;
        let r = sine_wave(60.0, sr, i) * 0.4 + sine_wave(4_000.0, sr, i) * 0.25;
        interleaved[i * 2] = l;
        interleaved[i * 2 + 1] = r;
        ch0[i] = l;
        ch1[i] = r;
        i += 1;
    }

    assert!(dsp_a.process_block_interleaved(&mut interleaved, 2).is_ok());
    let mut planar: [&mut [f64]; 2] = [&mut ch0, &mut ch1];
    assert!(dsp_b.process_block_planar(&mut planar).is_ok());

    i = 0;
    while i < frames {
        assert!(abs_diff(interleaved[i * 2], ch0[i]) < 1.0e-12);
        assert!(abs_diff(interleaved[i * 2 + 1], ch1[i]) < 1.0e-12);
        i += 1;
    }
}

#[test]
fn phase_response_is_finite_and_bounded() {
    let sr = 48_000.0;
    let Ok(spec) = SosCascadeSpec::design(sr, 250.0, 4) else {
        return;
    };
    let freqs = [10.0, 100.0, 250.0, 1_000.0, 10_000.0, 20_000.0];
    let mut i = 0usize;
    while i < freqs.len() {
        let res = spec.phase_rad_at(freqs[i]);
        assert!(res.is_ok());
        if let Ok(phase) = res {
            assert!(phase.is_finite());
            assert!(abs_f64(phase) <= PI + 1.0e-6);
        }
        i += 1;
    }
}
