use super::{
    HuovilainenFilterConfig, HuovilainenFilterError, HuovilainenLadderFilter, LadderSlope,
};

const PI: f64 = 3.141_592_653_589_793;

fn sin_approx(x: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let mut t = x;
    while t > PI {
        t -= two_pi;
    }
    while t < -PI {
        t += two_pi;
    }
    let t2 = t * t;
    t * (1.0
        - t2 * (1.0 / 6.0
            - t2 * (1.0 / 120.0
                - t2 * (1.0 / 5_040.0 - t2 * (1.0 / 362_880.0 - t2 / 39_916_800.0)))))
}

fn measure_rms_sine(
    filter: &mut HuovilainenLadderFilter,
    freq_hz: f64,
    amplitude: f64,
    sample_rate_hz: f64,
    total_samples: usize,
    warmup_samples: usize,
) -> f64 {
    let mut sum_sq = 0.0;
    let mut counted = 0usize;
    let mut idx = 0usize;
    while idx < total_samples {
        let phase = 2.0 * PI * freq_hz * (idx as f64) / sample_rate_hz;
        let out = filter.process_sample(amplitude * sin_approx(phase));
        if idx >= warmup_samples {
            sum_sq += out * out;
            counted += 1;
        }
        idx += 1;
    }
    (sum_sq / (counted as f64)).sqrt()
}

#[test]
fn validation_rejects_invalid_parameters() {
    let base = HuovilainenFilterConfig::default();

    let mut bad = base;
    bad.sample_rate_hz = 1_000.0;
    assert_eq!(
        HuovilainenLadderFilter::new(bad).err(),
        Some(HuovilainenFilterError::InvalidSampleRate)
    );

    let mut bad = base;
    bad.cutoff_hz = 30_000.0;
    assert_eq!(
        HuovilainenLadderFilter::new(bad).err(),
        Some(HuovilainenFilterError::InvalidCutoff)
    );

    let mut bad = base;
    bad.resonance = 1.5;
    assert_eq!(
        HuovilainenLadderFilter::new(bad).err(),
        Some(HuovilainenFilterError::InvalidResonance)
    );

    let mut bad = base;
    bad.drive = 0.0;
    assert_eq!(
        HuovilainenLadderFilter::new(bad).err(),
        Some(HuovilainenFilterError::InvalidDrive)
    );

    let mut bad = base;
    bad.thermal_voltage = -0.2;
    assert_eq!(
        HuovilainenLadderFilter::new(bad).err(),
        Some(HuovilainenFilterError::InvalidThermalVoltage)
    );

    let mut bad = base;
    bad.passband_comp = 1.2;
    assert_eq!(
        HuovilainenLadderFilter::new(bad).err(),
        Some(HuovilainenFilterError::InvalidPassbandComp)
    );

    let mut bad = base;
    bad.oversampling = 3;
    assert_eq!(
        HuovilainenLadderFilter::new(bad).err(),
        Some(HuovilainenFilterError::InvalidOversampling)
    );
}

#[test]
fn dc_passband_compensation_tracks_theory() {
    let mut cfg = HuovilainenFilterConfig::default();
    cfg.cutoff_hz = 4_000.0;
    cfg.resonance = 0.75;
    cfg.thermal_voltage = 2.0;

    cfg.passband_comp = 0.0;
    let Ok(mut uncomp) = HuovilainenLadderFilter::new(cfg) else {
        assert!(false, "创建无补偿滤波器失败");
        return;
    };
    let mut y_uncomp = 0.0;
    for _ in 0..4_000 {
        y_uncomp = uncomp.process_sample(0.05);
    }
    let gain_uncomp = y_uncomp / 0.05;
    assert!((gain_uncomp - uncomp.theoretical_dc_gain()).abs() < 0.02);

    cfg.passband_comp = 1.0;
    let Ok(mut full_comp) = HuovilainenLadderFilter::new(cfg) else {
        assert!(false, "创建全补偿滤波器失败");
        return;
    };
    let mut y_full = 0.0;
    for _ in 0..4_000 {
        y_full = full_comp.process_sample(0.05);
    }
    let gain_full = y_full / 0.05;
    assert!((gain_full - 1.0).abs() < 0.02);
    assert!(gain_full > gain_uncomp * 3.0);
}

#[test]
fn lowpass_attenuates_high_frequencies() {
    let mut cfg = HuovilainenFilterConfig::default();
    cfg.cutoff_hz = 500.0;
    cfg.resonance = 0.0;
    cfg.oversampling = 4;

    let Ok(mut low_filter) = HuovilainenLadderFilter::new(cfg) else {
        assert!(false, "创建低频测试滤波器失败");
        return;
    };
    let low_rms = measure_rms_sine(
        &mut low_filter,
        100.0,
        0.05,
        cfg.sample_rate_hz,
        4_800,
        2_400,
    );

    let Ok(mut high_filter) = HuovilainenLadderFilter::new(cfg) else {
        assert!(false, "创建高频测试滤波器失败");
        return;
    };
    let high_rms = measure_rms_sine(
        &mut high_filter,
        8_000.0,
        0.05,
        cfg.sample_rate_hz,
        4_800,
        2_400,
    );

    assert!(low_rms > high_rms * 20.0);
}

#[test]
fn thermal_voltage_saturation_limits_large_input() {
    let mut cfg = HuovilainenFilterConfig::default();
    cfg.cutoff_hz = 8_000.0;
    cfg.resonance = 0.0;
    cfg.drive = 12.0;
    cfg.thermal_voltage = 0.25;

    let Ok(mut filter) = HuovilainenLadderFilter::new(cfg) else {
        assert!(false, "创建饱和测试滤波器失败");
        return;
    };
    let mut peak = 0.0;
    for _ in 0..500 {
        let y = filter.process_sample(1.0).abs();
        if y > peak {
            peak = y;
        }
    }
    assert!(peak.is_finite());
    assert!(peak < 0.51);
    assert!(peak > 0.35);
}

#[test]
fn slope_selection_and_reset_work() {
    let mut cfg = HuovilainenFilterConfig::default();
    cfg.cutoff_hz = 400.0;
    cfg.oversampling = 4;

    cfg.slope = LadderSlope::Pole1;
    let Ok(mut p1) = HuovilainenLadderFilter::new(cfg) else {
        assert!(false, "创建一极滤波器失败");
        return;
    };
    let rms_p1 = measure_rms_sine(&mut p1, 4_000.0, 0.05, cfg.sample_rate_hz, 2_400, 1_200);

    cfg.slope = LadderSlope::Pole4;
    let Ok(mut p4) = HuovilainenLadderFilter::new(cfg) else {
        assert!(false, "创建四极滤波器失败");
        return;
    };
    let rms_p4 = measure_rms_sine(&mut p4, 4_000.0, 0.05, cfg.sample_rate_hz, 2_400, 1_200);

    assert!(rms_p1 > rms_p4 * 10.0);

    p4.reset();
    assert_eq!(p4.stage_outputs(), [0.0; 4]);
}

#[test]
fn non_finite_inputs_stay_stable() {
    let Ok(mut filter) = HuovilainenLadderFilter::new(HuovilainenFilterConfig::default()) else {
        assert!(false, "创建稳定性测试滤波器失败");
        return;
    };
    let y_nan = filter.process_sample(f64::NAN);
    let y_inf = filter.process_sample(f64::INFINITY);
    let y_neg = filter.process_sample(f64::NEG_INFINITY);
    assert!(y_nan.is_finite());
    assert!(y_inf.is_finite());
    assert!(y_neg.is_finite());
    assert_eq!(y_nan, 0.0);
    assert_eq!(y_inf, 0.0);
    assert_eq!(y_neg, 0.0);
}
