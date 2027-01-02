use super::{
    StereoSvfTptFilter, SvfOutputMode, SvfTptCoeffs, SvfTptConfig, SvfTptError, SvfTptFilter,
    compute_block_metrics, sin_cos_small, sqrt_core, tan_core,
};
use core::f64::consts::PI;

fn sin_unit(phase_rad: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let mut p = phase_rad % two_pi;
    if p < 0.0 {
        p += two_pi;
    }
    let mut sign = 1.0_f64;
    if p > PI {
        p -= PI;
        sign = -1.0;
    }
    if p > PI * 0.5 {
        p = PI - p;
    }
    let (s, c) = sin_cos_small(if p > PI * 0.25 { PI * 0.5 - p } else { p });
    sign * if p > PI * 0.25 { c } else { s }
}

fn measure_sine_rms(
    sample_rate_hz: f64,
    cutoff_hz: f64,
    q: f64,
    freq_hz: f64,
    mode: SvfOutputMode,
    warmup: usize,
    measure: usize,
) -> f64 {
    let cfg = SvfTptConfig {
        sample_rate_hz,
        cutoff_hz,
        q,
        output_mode: mode,
    };
    let mut flt = match SvfTptFilter::new(cfg) {
        Ok(v) => v,
        Err(_) => return -1.0,
    };
    let mut sum_sq = 0.0_f64;
    let total = warmup + measure;
    let w = 2.0 * PI * freq_hz / sample_rate_hz;
    for n in 0..total {
        let x = sin_unit(w * (n as f64));
        let y = match flt.process_sample(x) {
            Ok(v) => v,
            Err(_) => return -1.0,
        };
        if n >= warmup {
            sum_sq += y * y;
        }
    }
    sqrt_core(sum_sq / (measure as f64))
}

#[test]
fn config_validation_rejects_invalid_params_with_chinese_errors() {
    let bad_sr = SvfTptConfig {
        sample_rate_hz: 0.0,
        ..SvfTptConfig::default()
    };
    assert_eq!(bad_sr.validate(), Err(SvfTptError::InvalidSampleRate));
    assert!(
        SvfTptError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let bad_fc_low = SvfTptConfig {
        cutoff_hz: 0.5,
        ..SvfTptConfig::default()
    };
    assert_eq!(bad_fc_low.validate(), Err(SvfTptError::InvalidCutoff));
    assert!(SvfTptError::InvalidCutoff.message_zh().contains("截止频率"));

    let bad_fc_high = SvfTptConfig {
        sample_rate_hz: 48_000.0,
        cutoff_hz: 24_000.0,
        ..SvfTptConfig::default()
    };
    assert_eq!(bad_fc_high.validate(), Err(SvfTptError::InvalidCutoff));

    let bad_q = SvfTptConfig {
        q: 0.01,
        ..SvfTptConfig::default()
    };
    assert_eq!(bad_q.validate(), Err(SvfTptError::InvalidQ));
    assert!(SvfTptError::InvalidQ.message_zh().contains("品质因数"));
}

#[test]
fn tan_core_matches_known_angles() {
    let t_pi_4 = tan_core(PI * 0.25);
    assert!((t_pi_4 - 1.0).abs() < 1.0e-12);
    let t_pi_6 = tan_core(PI / 6.0);
    assert!((t_pi_6 - 1.0 / sqrt_core(3.0)).abs() < 1.0e-12);
    let t_pi_3 = tan_core(PI / 3.0);
    assert!((t_pi_3 - sqrt_core(3.0)).abs() < 1.0e-12);
}

#[test]
fn multi_output_algebraic_identities_hold_per_sample() {
    let cfg = SvfTptConfig {
        sample_rate_hz: 48_000.0,
        cutoff_hz: 2_400.0,
        q: 1.8,
        output_mode: SvfOutputMode::Lowpass,
    };
    let mut flt = match SvfTptFilter::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let k = flt.coeffs().k();
    for i in 0..128 {
        let x = sin_unit(0.17 * (i as f64)) * 0.75;
        let out = match flt.process_sample_multi(x) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!((out.lowpass + out.highpass - out.notch).abs() < 1.0e-12);
        assert!((out.notch + k * out.bandpass - x).abs() < 1.0e-12);
        assert!((out.bandpass_unit_peak - k * out.bandpass).abs() < 1.0e-12);
        assert!((out.allpass - (out.notch - k * out.bandpass)).abs() < 1.0e-12);
        assert!((out.peak - (out.lowpass - out.highpass)).abs() < 1.0e-12);
    }
    assert_eq!(flt.processed_samples(), 128);
}

#[test]
fn frequency_responses_match_lp_hp_bp_notch_characteristics() {
    let sr = 48_000.0;
    let fc = 1_000.0;
    let q = 2.0;

    let lp_low = measure_sine_rms(sr, fc, q, 60.0, SvfOutputMode::Lowpass, 4000, 4000);
    let lp_high = measure_sine_rms(sr, fc, q, 12_000.0, SvfOutputMode::Lowpass, 4000, 4000);
    assert!(lp_low > 0.68 && lp_high < 0.02);

    let hp_low = measure_sine_rms(sr, fc, q, 60.0, SvfOutputMode::Highpass, 4000, 4000);
    let hp_high = measure_sine_rms(sr, fc, q, 12_000.0, SvfOutputMode::Highpass, 4000, 4000);
    assert!(hp_low < 0.02 && hp_high > 0.68);

    let bp0_fc = measure_sine_rms(sr, fc, q, fc, SvfOutputMode::BandpassNormalized, 4000, 4000);
    let ref_rms = 1.0 / sqrt_core(2.0);
    assert!((bp0_fc - ref_rms).abs() < 0.015);

    let notch_fc = measure_sine_rms(sr, fc, q, fc, SvfOutputMode::Notch, 4000, 4000);
    let notch_low = measure_sine_rms(sr, fc, q, 60.0, SvfOutputMode::Notch, 4000, 4000);
    assert!(notch_fc < 0.01 && notch_low > 0.68);

    let ap_fc = measure_sine_rms(sr, fc, q, fc, SvfOutputMode::Allpass, 4000, 4000);
    assert!((ap_fc - ref_rms).abs() < 0.015);
}

#[test]
fn non_finite_input_and_mismatched_buffers_error_cleanly() {
    let mut flt = match SvfTptFilter::new(SvfTptConfig::default()) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        flt.process_sample(f64::NAN),
        Err(SvfTptError::NonFiniteInput)
    );
    assert_eq!(
        flt.process_sample(f64::INFINITY),
        Err(SvfTptError::NonFiniteInput)
    );
    let input = [0.1, 0.2, 0.3];
    let mut out = [0.0; 2];
    assert_eq!(
        flt.process_block(&input, &mut out),
        Err(SvfTptError::InvalidBufferLength)
    );
}

#[test]
fn reset_and_denormal_flushing_restore_clean_state() {
    let mut flt = match SvfTptFilter::new(SvfTptConfig::default()) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let _ = flt.process_sample(1.0);
    let (s1, s2) = flt.state();
    assert!(s1 != 0.0 || s2 != 0.0);
    flt.reset();
    assert_eq!(flt.state(), (0.0, 0.0));
    assert_eq!(flt.processed_samples(), 0);
}

#[test]
fn fast_cutoff_modulation_remains_finite_and_bounded() {
    let mut flt = match SvfTptFilter::new(SvfTptConfig {
        sample_rate_hz: 48_000.0,
        cutoff_hz: 500.0,
        q: 8.0,
        output_mode: SvfOutputMode::Lowpass,
    }) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut buf = [0.0_f64; 512];
    for (i, dst) in buf.iter_mut().enumerate() {
        let fc = 200.0 + ((i % 64) as f64) * 180.0;
        let ok = flt.set_params(fc, 6.0).is_ok();
        assert!(ok);
        let x = if i == 0 {
            1.0
        } else {
            sin_unit(0.1 * (i as f64)) * 0.5
        };
        *dst = match flt.process_sample(x) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
    }
    let metrics = match compute_block_metrics(&buf) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(metrics.sample_count, 512);
    assert!(metrics.peak_abs.is_finite() && metrics.peak_abs < 8.0);
    assert!(metrics.rms.is_finite() && metrics.rms > 0.0);
}

#[test]
fn stereo_and_multi_block_processing_and_coeffs_accessor() {
    let cfg = SvfTptConfig {
        sample_rate_hz: 48_000.0,
        cutoff_hz: 1_500.0,
        q: 0.707,
        output_mode: SvfOutputMode::Bandpass,
    };
    let coeffs = match SvfTptCoeffs::from_params(cfg.sample_rate_hz, cfg.cutoff_hz, cfg.q) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(coeffs.g() > 0.0 && coeffs.a1() > 0.0 && coeffs.a2() > 0.0 && coeffs.a3() > 0.0);

    let mut stereo = match StereoSvfTptFilter::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let left_in = [1.0, 0.0, 0.0, 0.0];
    let right_in = [1.0, 0.0, 0.0, 0.0];
    let mut left_out = [0.0; 4];
    let mut right_out = [0.0; 4];
    assert!(
        stereo
            .process_stereo_block(&left_in, &right_in, &mut left_out, &mut right_out)
            .is_ok()
    );
    assert_eq!(left_out, right_out);

    let mut flt = match SvfTptFilter::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut lp = [0.0; 4];
    let mut hp = [0.0; 4];
    let mut bp = [0.0; 4];
    let mut notch = [0.0; 4];
    assert!(
        flt.process_block_multi(&left_in, &mut lp, &mut hp, &mut bp, &mut notch)
            .is_ok()
    );
    assert_eq!(bp, left_out);

    let mut in_place = left_in;
    flt.reset();
    assert!(flt.process_block_in_place(&mut in_place).is_ok());
    assert_eq!(in_place, left_out);

    let f32_in = [1.0_f32, 0.0, 0.0, 0.0];
    let mut f32_out = [0.0_f32; 4];
    flt.reset();
    assert!(flt.process_block_f32(&f32_in, &mut f32_out).is_ok());
    for i in 0..4 {
        assert!((f64::from(f32_out[i]) - left_out[i]).abs() < 1.0e-6);
    }
}
