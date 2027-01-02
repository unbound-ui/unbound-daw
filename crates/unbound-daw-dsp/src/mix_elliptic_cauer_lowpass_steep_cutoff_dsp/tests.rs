use super::{
    EllipticCauerLowpassDsp, EllipticError, EllipticFilterConfig, EllipticGainMode,
    StereoEllipticCauerLowpassDsp,
};

#[test]
fn rejects_invalid_parameters_with_chinese_errors() {
    let bad_sr = EllipticFilterConfig {
        sample_rate_hz: 1000.0,
        ..EllipticFilterConfig::default()
    };
    let err = EllipticCauerLowpassDsp::new(bad_sr).err();
    assert_eq!(
        err,
        Some(EllipticError::InvalidSampleRate { value_hz: 1000.0 })
    );
    if let Some(e) = err {
        let msg = format!("{e}");
        assert!(msg.contains("采样率"));
    }

    let bad_fc = EllipticFilterConfig {
        cutoff_hz: 24_000.0,
        ..EllipticFilterConfig::default()
    };
    assert!(matches!(
        EllipticCauerLowpassDsp::new(bad_fc).err(),
        Some(EllipticError::InvalidCutoffFrequency { .. })
    ));

    let bad_order = EllipticFilterConfig {
        order: 12,
        ..EllipticFilterConfig::default()
    };
    assert_eq!(
        EllipticCauerLowpassDsp::new(bad_order).err(),
        Some(EllipticError::InvalidOrder { value: 12 })
    );

    let bad_ripple = EllipticFilterConfig {
        passband_ripple_db: 0.001,
        ..EllipticFilterConfig::default()
    };
    assert!(matches!(
        EllipticCauerLowpassDsp::new(bad_ripple).err(),
        Some(EllipticError::InvalidPassbandRipple { .. })
    ));

    let bad_stop = EllipticFilterConfig {
        stopband_attenuation_db: 150.0,
        ..EllipticFilterConfig::default()
    };
    assert!(matches!(
        EllipticCauerLowpassDsp::new(bad_stop).err(),
        Some(EllipticError::InvalidStopbandAttenuation { .. })
    ));

    let bad_mix = EllipticFilterConfig {
        mix: 1.5,
        ..EllipticFilterConfig::default()
    };
    assert!(matches!(
        EllipticCauerLowpassDsp::new(bad_mix).err(),
        Some(EllipticError::InvalidMix { .. })
    ));
}

#[test]
fn even_and_odd_orders_satisfy_equiripple_passband_and_stopband() -> Result<(), EllipticError> {
    for order in 2..=10 {
        let cfg = EllipticFilterConfig {
            sample_rate_hz: 48_000.0,
            cutoff_hz: 4_000.0,
            order,
            passband_ripple_db: 0.5,
            stopband_attenuation_db: 50.0,
            gain_mode: EllipticGainMode::PassbandPeakZeroDb,
            mix: 1.0,
            bypassed: false,
            denormal_guard: true,
        };
        let dsp = EllipticCauerLowpassDsp::new(cfg)?;
        let summary = dsp.summary();
        assert!(summary.is_stable);
        assert!(summary.max_pole_radius < 1.0);
        assert_eq!(summary.section_count, order.div_ceil(2));
        assert!(summary.stopband_edge_hz > cfg.cutoff_hz);
        assert!(summary.selectivity_k > 0.0 && summary.selectivity_k < 1.0);

        for i in 0..=80 {
            let f = cfg.cutoff_hz * (i as f64) / 80.0;
            let db = dsp.magnitude_response_db_at_hz(f);
            assert!(
                db <= 0.05 && db >= -(cfg.passband_ripple_db + 0.08),
                "阶数 {order} 通带频率 {f} Hz 增益越界: {db} dB"
            );
        }

        let stop_start = summary.stopband_edge_hz * 1.002;
        let nyquist_limit = cfg.sample_rate_hz * 0.495;
        if stop_start < nyquist_limit {
            for i in 0..=80 {
                let t = (i as f64) / 80.0;
                let f = stop_start + (nyquist_limit - stop_start) * t;
                let db = dsp.magnitude_response_db_at_hz(f);
                assert!(
                    db <= -(cfg.stopband_attenuation_db - 0.15),
                    "阶数 {order} 阻带频率 {f} Hz 衰减不足: {db} dB"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn dc_unity_gain_mode_locks_zero_hz_at_zero_db() -> Result<(), EllipticError> {
    let cfg = EllipticFilterConfig {
        order: 6,
        passband_ripple_db: 1.5,
        gain_mode: EllipticGainMode::DcUnity,
        ..EllipticFilterConfig::default()
    };
    let dsp = EllipticCauerLowpassDsp::new(cfg)?;
    let dc_db = dsp.magnitude_response_db_at_hz(0.0);
    assert!(dc_db.abs() < 1.0e-9, "直流增益应为 0 dB，实得 {dc_db}");
    Ok(())
}

#[test]
fn higher_order_yields_steeper_transition_band() -> Result<(), EllipticError> {
    let cfg_low = EllipticFilterConfig {
        order: 3,
        passband_ripple_db: 0.5,
        stopband_attenuation_db: 60.0,
        ..EllipticFilterConfig::default()
    };
    let cfg_high = EllipticFilterConfig {
        order: 8,
        ..cfg_low
    };
    let dsp_low = EllipticCauerLowpassDsp::new(cfg_low)?;
    let dsp_high = EllipticCauerLowpassDsp::new(cfg_high)?;
    assert!(
        dsp_high.summary().transition_width_hz < dsp_low.summary().transition_width_hz,
        "高阶过渡带应窄于低阶"
    );
    Ok(())
}

#[test]
fn impulse_response_decays_and_remains_finite() -> Result<(), EllipticError> {
    let mut dsp = EllipticCauerLowpassDsp::new(EllipticFilterConfig::default())?;
    let mut energy_tail = 0.0;
    for i in 0..4096 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let y = dsp.process_sample(x);
        assert!(y.is_finite());
        if i >= 2048 {
            energy_tail += y * y;
        }
    }
    assert!(energy_tail < 1.0e-12, "尾部脉冲能量过大: {energy_tail}");
    Ok(())
}

#[test]
fn bypass_and_mix_and_non_finite_input_guard() -> Result<(), EllipticError> {
    let mut dsp = EllipticCauerLowpassDsp::new(EllipticFilterConfig::default())?;
    dsp.set_bypassed(true);
    assert_eq!(dsp.process_sample(0.75), 0.75);
    assert_eq!(dsp.process_sample(f64::NAN), 0.0);
    assert_eq!(dsp.process_sample(f64::INFINITY), 0.0);

    dsp.set_bypassed(false);
    dsp.set_mix(0.0)?;
    assert_eq!(dsp.process_sample(0.42), 0.42);
    assert!(dsp.set_mix(-0.1).is_err());

    let mut out = [0.0f64; 3];
    let inp = [0.1f64; 4];
    assert_eq!(
        dsp.process_block(&inp, &mut out).err(),
        Some(EllipticError::BufferLengthMismatch {
            input_len: 4,
            output_len: 3
        })
    );
    Ok(())
}

#[test]
fn stereo_processor_matches_mono_and_handles_mismatch() -> Result<(), EllipticError> {
    let cfg = EllipticFilterConfig::default();
    let mut stereo = StereoEllipticCauerLowpassDsp::new(cfg)?;
    let mut mono = EllipticCauerLowpassDsp::new(cfg)?;
    let mut left = [0.5, -0.3, 0.2, 0.0, -0.1, 0.4];
    let mut right = left;
    assert_eq!(stereo.process_stereo_block(&mut left, &mut right), Ok(6));
    let mut expected = [0.5, -0.3, 0.2, 0.0, -0.1, 0.4];
    mono.process_block_in_place(&mut expected);
    for i in 0..6 {
        assert!((left[i] - expected[i]).abs() < 1.0e-12);
        assert!((right[i] - expected[i]).abs() < 1.0e-12);
    }

    let mut short_r = [0.0f64; 2];
    assert_eq!(
        stereo.process_stereo_block(&mut left, &mut short_r).err(),
        Some(EllipticError::BufferLengthMismatch {
            input_len: 6,
            output_len: 2
        })
    );
    Ok(())
}

#[test]
fn group_delay_is_positive_and_finite_in_passband() -> Result<(), EllipticError> {
    let dsp = EllipticCauerLowpassDsp::new(EllipticFilterConfig::default())?;
    let gd = dsp.group_delay_samples_at_hz(1_000.0);
    assert!(gd.is_finite() && gd > 0.0, "通带群延迟异常: {gd}");
    Ok(())
}
