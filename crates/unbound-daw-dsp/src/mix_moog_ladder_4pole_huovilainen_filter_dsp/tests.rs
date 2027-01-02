use super::{
    LadderMode, MoogLadderConfig, MoogLadderError, MoogLadderFilter, StereoMoogLadderFilter,
    huovilainen_sin_approx,
};
use core::f64::consts::TAU;

fn measure_rms_for_sine(
    filter: &mut MoogLadderFilter,
    sample_rate: f64,
    freq_hz: f64,
    amp: f64,
    warmup: usize,
    measure: usize,
) -> Result<f64, MoogLadderError> {
    filter.reset();
    let total = warmup + measure;
    let mut sum_sq = 0.0;
    for i in 0..total {
        let phase = TAU * freq_hz * (i as f64) / sample_rate;
        let x = amp * huovilainen_sin_approx(phase);
        let y = filter.process_sample(x)?;
        if i >= warmup {
            sum_sq += y * y;
        }
    }
    Ok(super::sqrt_approx(sum_sq / (measure as f64)))
}

#[test]
fn config_validation_rejects_invalid_params_with_chinese_messages() {
    let mut cfg = MoogLadderConfig::default();
    assert_eq!(cfg.validate(), Ok(()));

    cfg.sample_rate = 1000.0;
    assert_eq!(cfg.validate(), Err(MoogLadderError::InvalidSampleRate));
    assert!(
        MoogLadderError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    cfg = MoogLadderConfig::default();
    cfg.cutoff_hz = 30_000.0;
    assert_eq!(cfg.validate(), Err(MoogLadderError::InvalidCutoff));
    assert!(
        MoogLadderError::InvalidCutoff
            .message()
            .contains("截止频率")
    );

    cfg = MoogLadderConfig::default();
    cfg.resonance = 5.0;
    assert_eq!(cfg.validate(), Err(MoogLadderError::InvalidResonance));
    assert!(MoogLadderError::InvalidResonance.message().contains("谐振"));

    cfg = MoogLadderConfig::default();
    cfg.drive = 0.0;
    assert_eq!(cfg.validate(), Err(MoogLadderError::InvalidDrive));

    cfg = MoogLadderConfig::default();
    cfg.thermal_voltage = -1.0;
    assert_eq!(cfg.validate(), Err(MoogLadderError::InvalidThermalVoltage));

    cfg = MoogLadderConfig::default();
    cfg.resonance_compensation = 1.5;
    assert_eq!(cfg.validate(), Err(MoogLadderError::InvalidCompensation));

    cfg = MoogLadderConfig::default();
    cfg.oversampling = 3;
    assert_eq!(cfg.validate(), Err(MoogLadderError::InvalidOversampling));

    cfg = MoogLadderConfig::default();
    cfg.wet_mix = 1.2;
    assert_eq!(cfg.validate(), Err(MoogLadderError::InvalidOutputMix));
}

#[test]
fn non_finite_input_returns_error() {
    let filter_res = MoogLadderFilter::from_sample_rate(48_000.0);
    assert!(filter_res.is_ok());
    if let Ok(mut filter) = filter_res {
        assert_eq!(
            filter.process_sample(f64::NAN),
            Err(MoogLadderError::NonFiniteInput)
        );
        assert_eq!(
            filter.process_sample(f64::INFINITY),
            Err(MoogLadderError::NonFiniteInput)
        );
    }
}

#[test]
fn lowpass_4pole_attenuates_high_frequencies_more_than_low() {
    let cfg = MoogLadderConfig {
        sample_rate: 48_000.0,
        cutoff_hz: 1_000.0,
        resonance: 0.0,
        drive: 1.0,
        thermal_voltage: 1.22,
        resonance_compensation: 0.5,
        oversampling: 2,
        wet_mix: 1.0,
        mode: LadderMode::LowPass4Pole,
    };
    let filter_res = MoogLadderFilter::new(cfg);
    assert!(filter_res.is_ok());
    if let Ok(mut filter) = filter_res {
        let low = measure_rms_for_sine(&mut filter, 48_000.0, 120.0, 0.2, 2000, 4000);
        let high = measure_rms_for_sine(&mut filter, 48_000.0, 8_000.0, 0.2, 2000, 4000);
        assert!(low.is_ok() && high.is_ok());
        if let (Ok(low_rms), Ok(high_rms)) = (low, high) {
            assert!(low_rms > 0.12);
            assert!(high_rms < low_rms * 0.01);
        }
    }
}

#[test]
fn resonance_compensation_preserves_dc_passband_gain() {
    let uncomp_cfg = MoogLadderConfig {
        sample_rate: 48_000.0,
        cutoff_hz: 2_000.0,
        resonance: 3.0,
        drive: 1.0,
        thermal_voltage: 1.22,
        resonance_compensation: 0.0,
        oversampling: 4,
        wet_mix: 1.0,
        mode: LadderMode::LowPass4Pole,
    };
    let comp_cfg = MoogLadderConfig {
        resonance_compensation: 1.0,
        ..uncomp_cfg
    };
    if let (Ok(mut uncomp), Ok(mut comp)) = (
        MoogLadderFilter::new(uncomp_cfg),
        MoogLadderFilter::new(comp_cfg),
    ) {
        let mut out_u = 0.0;
        let mut out_c = 0.0;
        for _ in 0..8000 {
            if let Ok(v) = uncomp.process_sample(0.1) {
                out_u = v;
            }
            if let Ok(v) = comp.process_sample(0.1) {
                out_c = v;
            }
        }
        assert!(out_c > out_u * 2.5);
        assert!((out_c - 0.1).abs() < 0.02);
        assert!(uncomp.diagnostics().passband_dc_gain < comp.diagnostics().passband_dc_gain);
    } else {
        assert!(false);
    }
}

#[test]
fn thermal_voltage_saturation_bounds_high_drive_and_reports_diagnostics() {
    let cfg = MoogLadderConfig {
        sample_rate: 48_000.0,
        cutoff_hz: 2_500.0,
        resonance: 2.0,
        drive: 12.0,
        thermal_voltage: 0.25,
        resonance_compensation: 0.5,
        oversampling: 4,
        wet_mix: 1.0,
        mode: LadderMode::LowPass4Pole,
    };
    if let Ok(mut filter) = MoogLadderFilter::new(cfg) {
        let mut max_abs = 0.0_f64;
        for i in 0..4000 {
            let x = huovilainen_sin_approx(TAU * 440.0 * (i as f64) / 48_000.0);
            if let Ok(y) = filter.process_sample(x) {
                assert!(y.is_finite());
                if y.abs() > max_abs {
                    max_abs = y.abs();
                }
            } else {
                assert!(false);
            }
        }
        let diag = filter.diagnostics();
        assert!(max_abs < 2.0);
        assert!(diag.saturation_ratio > 0.1);
        assert!(diag.peak_stage_abs > 0.1);
        assert!(!diag.self_oscillating);
    } else {
        assert!(false);
    }
}

#[test]
fn high_resonance_stays_stable_and_self_oscillates_with_flag() {
    let cfg = MoogLadderConfig {
        sample_rate: 48_000.0,
        cutoff_hz: 1_200.0,
        resonance: 4.1,
        drive: 1.0,
        thermal_voltage: 1.22,
        resonance_compensation: 0.5,
        oversampling: 4,
        wet_mix: 1.0,
        mode: LadderMode::LowPass4Pole,
    };
    if let Ok(mut filter) = MoogLadderFilter::new(cfg) {
        assert!(filter.diagnostics().self_oscillating);
        let mut max_abs = 0.0_f64;
        for i in 0..6000 {
            let impulse = if i == 0 { 0.5 } else { 0.0 };
            if let Ok(y) = filter.process_sample(impulse) {
                assert!(y.is_finite());
                if i > 1000 && y.abs() > max_abs {
                    max_abs = y.abs();
                }
            } else {
                assert!(false);
            }
        }
        assert!(max_abs > 0.01);
        assert!(max_abs < 10.0);
    } else {
        assert!(false);
    }
}

#[test]
fn pole_modes_and_linear_magnitude_behave_monotonically() {
    let cfg = MoogLadderConfig {
        sample_rate: 48_000.0,
        cutoff_hz: 1_000.0,
        resonance: 0.0,
        drive: 1.0,
        thermal_voltage: 1.22,
        resonance_compensation: 0.5,
        oversampling: 2,
        wet_mix: 1.0,
        mode: LadderMode::LowPass1Pole,
    };
    if let Ok(mut filter) = MoogLadderFilter::new(cfg) {
        let mut prev_rms = f64::MAX;
        let modes = [
            LadderMode::LowPass1Pole,
            LadderMode::LowPass2Pole,
            LadderMode::LowPass3Pole,
            LadderMode::LowPass4Pole,
        ];
        for mode in modes {
            filter.set_mode(mode);
            if let Ok(rms) = measure_rms_for_sine(&mut filter, 48_000.0, 4_000.0, 0.1, 1500, 3000) {
                assert!(rms < prev_rms);
                prev_rms = rms;
            } else {
                assert!(false);
            }
        }
        let mag_low = filter.estimate_linear_magnitude(100.0);
        let mag_high = filter.estimate_linear_magnitude(10_000.0);
        assert!((mag_low - 0.980296).abs() < 0.001);
        assert!(mag_high < 0.001);
    } else {
        assert!(false);
    }
}

#[test]
fn stereo_and_block_processing_match_and_check_lengths() {
    let cfg = MoogLadderConfig::default();
    if let (Ok(mut mono), Ok(mut stereo)) =
        (MoogLadderFilter::new(cfg), StereoMoogLadderFilter::new(cfg))
    {
        let src = [0.1, -0.2, 0.3, -0.1, 0.0, 0.25];
        let mut out_a = [0.0; 6];
        let mut out_b = src;
        assert_eq!(mono.process_block_into(&src, &mut out_a), Ok(()));
        mono.reset();
        assert_eq!(mono.process_block(&mut out_b), Ok(()));
        for (a, b) in out_a.iter().zip(out_b.iter()) {
            assert!((a - b).abs() < 1.0e-12);
        }

        let mut short_out = [0.0; 3];
        assert_eq!(
            mono.process_block_into(&src, &mut short_out),
            Err(MoogLadderError::BufferLengthMismatch)
        );

        let mut left = src;
        let mut right = src;
        assert_eq!(stereo.process_stereo_block(&mut left, &mut right), Ok(()));
        for (l, r) in left.iter().zip(right.iter()) {
            assert!((l - r).abs() < 1.0e-12);
        }
        let mut bad_right = [0.0; 2];
        assert_eq!(
            stereo.process_stereo_block(&mut left, &mut bad_right),
            Err(MoogLadderError::BufferLengthMismatch)
        );
    } else {
        assert!(false);
    }
}

#[test]
fn dry_wet_mix_zero_passes_signal_unchanged() {
    let cfg = MoogLadderConfig {
        wet_mix: 0.0,
        ..MoogLadderConfig::default()
    };
    if let Ok(mut filter) = MoogLadderFilter::new(cfg) {
        let x = 0.42;
        assert_eq!(filter.process_sample(x), Ok(x));
        let f32_out = filter.process_sample_f32(0.25_f32);
        assert!(f32_out.is_ok());
        if let Ok(v) = f32_out {
            assert!((v - 0.25_f32).abs() < 1.0e-6);
        }
    } else {
        assert!(false);
    }
}

#[test]
fn math_helpers_are_accurate() {
    let s_zero = huovilainen_sin_approx(0.0);
    let s_half = huovilainen_sin_approx(core::f64::consts::FRAC_PI_2);
    let s_neg = huovilainen_sin_approx(-core::f64::consts::FRAC_PI_6);
    assert!(s_zero.abs() < 1.0e-12);
    assert!((s_half - 1.0).abs() < 1.0e-10);
    assert!((s_neg + 0.5).abs() < 1.0e-10);
}
