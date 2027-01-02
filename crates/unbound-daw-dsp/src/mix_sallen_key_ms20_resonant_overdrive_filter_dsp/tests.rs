use super::{
    FilterError, FilterMode, SallenKeyConfig, SallenKeyFilter, SaturationCurve,
    StereoSallenKeyFilter, cos_approx, db_to_linear, exp_approx, sanitize_sample, sin_approx,
    tan_approx, tanh_approx,
};
use core::f64::consts::{FRAC_PI_4, PI, TAU};

fn abs_val(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    abs_val(a - b) <= tol
}

fn measure_rms_sine(filter: &mut SallenKeyFilter, freq_hz: f64, amp: f64) -> f64 {
    filter.reset();
    let sr = filter.sample_rate_hz();
    let total = 4_096_usize;
    let skip = 2_048_usize;
    let mut sum_sq = 0.0_f64;
    let mut count = 0_usize;
    for n in 0..total {
        let phase = TAU * freq_hz * (n as f64) / sr;
        let x = amp * sin_approx(phase);
        let y = filter.process_sample(x);
        if n >= skip {
            sum_sq += y * y;
            count += 1;
        }
    }
    let mean_sq = sum_sq / (count as f64);
    mean_sq.sqrt()
}

#[test]
fn pure_core_trig_and_hyperbolic_accuracy() {
    assert!(approx_eq(sin_approx(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(sin_approx(PI * 0.5), 1.0, 1.0e-8));
    assert!(approx_eq(sin_approx(-PI * 0.5), -1.0, 1.0e-8));
    assert!(approx_eq(sin_approx(PI), 0.0, 1.0e-8));
    assert!(approx_eq(cos_approx(0.0), 1.0, 1.0e-8));
    assert!(approx_eq(cos_approx(PI * 0.5), 0.0, 1.0e-8));
    assert!(approx_eq(cos_approx(PI), -1.0, 1.0e-8));
    assert!(approx_eq(tan_approx(FRAC_PI_4), 1.0, 1.0e-7));
    assert!(approx_eq(tan_approx(-FRAC_PI_4), -1.0, 1.0e-7));
    assert!(approx_eq(exp_approx(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(exp_approx(1.0), core::f64::consts::E, 1.0e-9));
    assert!(approx_eq(tanh_approx(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(tanh_approx(50.0), 1.0, 1.0e-12));
    assert!(approx_eq(tanh_approx(-50.0), -1.0, 1.0e-12));
    assert!(approx_eq(tanh_approx(1.0e-6), 1.0e-6, 1.0e-12));
    assert!(approx_eq(db_to_linear(0.0), 1.0, 1.0e-10));
    assert!(approx_eq(db_to_linear(20.0), 10.0, 1.0e-7));
    assert!(approx_eq(db_to_linear(-20.0), 0.1, 1.0e-7));
}

#[test]
fn validation_returns_chinese_errors() {
    let cfg = SallenKeyConfig::default();
    assert_eq!(
        SallenKeyFilter::new(1_000.0, cfg).err(),
        Some(FilterError::InvalidSampleRate)
    );
    assert!(FilterError::InvalidSampleRate.message().contains("采样率"));

    let mut bad_cutoff = cfg;
    bad_cutoff.cutoff_hz = 30_000.0;
    assert_eq!(
        SallenKeyFilter::new(48_000.0, bad_cutoff).err(),
        Some(FilterError::InvalidCutoff)
    );
    assert!(FilterError::InvalidCutoff.message().contains("截止频率"));

    let mut bad_res = cfg;
    bad_res.resonance = 4.5;
    assert_eq!(
        SallenKeyFilter::new(48_000.0, bad_res).err(),
        Some(FilterError::InvalidResonance)
    );
    assert!(FilterError::InvalidResonance.message().contains("谐振"));

    let mut bad_drive = cfg;
    bad_drive.drive_db = 48.0;
    assert_eq!(
        SallenKeyFilter::new(48_000.0, bad_drive).err(),
        Some(FilterError::InvalidDrive)
    );
    assert!(FilterError::InvalidDrive.message().contains("过载"));

    let mut bad_asym = cfg;
    bad_asym.asymmetry = 1.5;
    assert_eq!(
        SallenKeyFilter::new(48_000.0, bad_asym).err(),
        Some(FilterError::InvalidAsymmetry)
    );
    assert!(FilterError::InvalidAsymmetry.message().contains("非对称"));

    let mut bad_mix = cfg;
    bad_mix.wet_mix = -0.1;
    assert_eq!(
        SallenKeyFilter::new(48_000.0, bad_mix).err(),
        Some(FilterError::InvalidMix)
    );
    assert!(FilterError::InvalidMix.message().contains("干湿比"));

    let mut stereo = match StereoSallenKeyFilter::new(48_000.0, cfg) {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut left = [0.0; 4];
    let mut right = [0.0; 3];
    assert_eq!(
        stereo.process_stereo_block(&mut left, &mut right).err(),
        Some(FilterError::InvalidStereoLength)
    );
    let mut interleaved = [0.0; 6];
    assert_eq!(
        stereo.process_interleaved(&mut interleaved, 3).err(),
        Some(FilterError::InvalidChannels)
    );
}

#[test]
fn low_pass_attenuates_high_frequencies() {
    let cfg = SallenKeyConfig {
        mode: FilterMode::LowPass,
        curve: SaturationCurve::SymmetricTanh,
        cutoff_hz: 800.0,
        resonance: 0.586,
        drive_db: 0.0,
        asymmetry: 0.0,
        output_gain_db: 0.0,
        wet_mix: 1.0,
    };
    let mut filter = match SallenKeyFilter::new(48_000.0, cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let pass_rms = measure_rms_sine(&mut filter, 100.0, 0.05);
    let stop_rms = measure_rms_sine(&mut filter, 8_000.0, 0.05);
    assert!(pass_rms > 0.03);
    assert!(stop_rms < pass_rms * 0.05);
}

#[test]
fn high_pass_attenuates_low_frequencies() {
    let cfg = SallenKeyConfig {
        mode: FilterMode::HighPass,
        curve: SaturationCurve::SymmetricTanh,
        cutoff_hz: 2_000.0,
        resonance: 0.586,
        drive_db: 0.0,
        asymmetry: 0.0,
        output_gain_db: 0.0,
        wet_mix: 1.0,
    };
    let mut filter = match SallenKeyFilter::new(48_000.0, cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let stop_rms = measure_rms_sine(&mut filter, 100.0, 0.05);
    let pass_rms = measure_rms_sine(&mut filter, 10_000.0, 0.05);
    assert!(pass_rms > 0.03);
    assert!(stop_rms < pass_rms * 0.05);
}

#[test]
fn band_pass_peaks_at_cutoff() {
    let cfg = SallenKeyConfig {
        mode: FilterMode::BandPass,
        curve: SaturationCurve::SymmetricTanh,
        cutoff_hz: 1_500.0,
        resonance: 1.5,
        drive_db: 0.0,
        asymmetry: 0.0,
        output_gain_db: 0.0,
        wet_mix: 1.0,
    };
    let mut filter = match SallenKeyFilter::new(48_000.0, cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let low_rms = measure_rms_sine(&mut filter, 120.0, 0.02);
    let mid_rms = measure_rms_sine(&mut filter, 1_500.0, 0.02);
    let high_rms = measure_rms_sine(&mut filter, 12_000.0, 0.02);
    assert!(mid_rms > low_rms * 4.0);
    assert!(mid_rms > high_rms * 4.0);
}

#[test]
fn self_oscillation_is_amplitude_stabilized() {
    let cfg = SallenKeyConfig {
        mode: FilterMode::LowPass,
        curve: SaturationCurve::AsymmetricDiode,
        cutoff_hz: 1_000.0,
        resonance: 2.85,
        drive_db: 6.0,
        asymmetry: 0.4,
        output_gain_db: 0.0,
        wet_mix: 1.0,
    };
    let mut filter = match SallenKeyFilter::new(48_000.0, cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(filter.is_self_oscillating());
    let mut max_abs = 0.0_f64;
    let mut tail_energy = 0.0_f64;
    for n in 0..8_192_usize {
        let impulse = if n == 0 { 0.5 } else { 0.0 };
        let y = filter.process_sample(impulse);
        assert!(y.is_finite());
        let ay = abs_val(y);
        if ay > max_abs {
            max_abs = ay;
        }
        if n >= 6_000 {
            tail_energy += y * y;
        }
    }
    assert!(max_abs < 6.0);
    assert!(tail_energy > 1.0);
}

#[test]
fn asymmetric_diode_creates_even_harmonics_on_symmetric_input() {
    let cfg = SallenKeyConfig {
        mode: FilterMode::LowPass,
        curve: SaturationCurve::AsymmetricDiode,
        cutoff_hz: 3_000.0,
        resonance: 1.4,
        drive_db: 18.0,
        asymmetry: 0.9,
        output_gain_db: 0.0,
        wet_mix: 1.0,
    };
    let mut filter = match SallenKeyFilter::new(48_000.0, cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let sr = 48_000.0_f64;
    let f0 = 400.0_f64;
    let mut pos_peak = 0.0_f64;
    let mut neg_peak = 0.0_f64;
    for n in 0..2_400_usize {
        let x = 0.8 * sin_approx(TAU * f0 * (n as f64) / sr);
        let y = filter.process_sample(x);
        if n >= 1_200 {
            if y > pos_peak {
                pos_peak = y;
            }
            if y < neg_peak {
                neg_peak = y;
            }
        }
    }
    assert!(abs_val(pos_peak + neg_peak) > 0.01);
}

#[test]
fn non_finite_inputs_are_sanitized_and_state_recovers() {
    let cfg = SallenKeyConfig {
        mode: FilterMode::LowPass,
        curve: SaturationCurve::SoftFold,
        cutoff_hz: 1_200.0,
        resonance: 1.2,
        drive_db: 3.0,
        asymmetry: 0.5,
        output_gain_db: 0.0,
        wet_mix: 1.0,
    };
    let mut filter = match SallenKeyFilter::new(48_000.0, cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.2, 0.0, -0.2];
    for &sample in &bad {
        let out = filter.process_sample(sample);
        assert!(out.is_finite());
    }
    assert_eq!(filter.telemetry().non_finite_count, 3);
    assert_eq!(sanitize_sample(f64::NAN), 0.0);
    assert_eq!(sanitize_sample(f64::INFINITY), 0.0);
    assert_eq!(sanitize_sample(1.0e-30), 0.0);
}

#[test]
fn stereo_processing_preserves_independent_channels() {
    let cfg = SallenKeyConfig {
        mode: FilterMode::LowPass,
        curve: SaturationCurve::SymmetricTanh,
        cutoff_hz: 1_000.0,
        resonance: 1.1,
        drive_db: 0.0,
        asymmetry: 0.0,
        output_gain_db: 0.0,
        wet_mix: 1.0,
    };
    let mut stereo = match StereoSallenKeyFilter::new(48_000.0, cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (l, r) = stereo.process_frame(0.5, 0.0);
    assert!(abs_val(l) > 0.0);
    assert_eq!(r, 0.0);

    let mut interleaved = [0.25, -0.25, 0.1, -0.1, 0.0, 0.0];
    assert!(stereo.process_interleaved(&mut interleaved, 2).is_ok());
    let (tl, tr) = stereo.telemetry();
    assert_eq!(tl.total_samples, 4);
    assert_eq!(tr.total_samples, 4);
}
