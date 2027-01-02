use super::{
    EllipticMonoMakerConfig, EllipticMonoMakerError, EllipticPreset, EllipticSlope, MsMatrixMode,
    StereoMidSideEllipticMonoMaker, abs_f64, cos_f64, db_to_linear, exp_f64, linear_to_db, ln_f64,
    sin_f64, sqrt_f64,
};
use core::f64::consts::PI;

fn build_default() -> StereoMidSideEllipticMonoMaker {
    let cfg = EllipticMonoMakerConfig::default_mastering(48_000.0);
    match StereoMidSideEllipticMonoMaker::new(cfg) {
        Ok(m) => m,
        Err(e) => {
            assert_eq!(e.as_str(), "");
            loop {}
        }
    }
}

fn make_sine(freq_hz: f64, sr: f64, frames: usize, phase_rad: f64) -> Vec<f64> {
    let mut out = Vec::with_capacity(frames);
    let mut i = 0;
    while i < frames {
        let t = (i as f64) / sr;
        out.push(sin_f64(2.0 * PI * freq_hz * t + phase_rad));
        i += 1;
    }
    out
}

fn rms_tail(samples: &[f64], skip: usize) -> f64 {
    let mut sum = 0.0;
    let mut count = 0usize;
    let mut i = skip;
    while i < samples.len() {
        sum += samples[i] * samples[i];
        count += 1;
        i += 1;
    }
    if count == 0 {
        return 0.0;
    }
    sqrt_f64(sum / (count as f64))
}

#[test]
fn math_helpers_accuracy() {
    assert!(abs_f64(sqrt_f64(2.0) - core::f64::consts::SQRT_2) < 1.0e-12);
    assert!(abs_f64(sqrt_f64(9.0) - 3.0) < 1.0e-12);
    assert_eq!(sqrt_f64(0.0), 0.0);
    assert_eq!(sqrt_f64(-4.0), 0.0);

    assert!(abs_f64(sin_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(sin_f64(PI * 0.5) - 1.0) < 1.0e-12);
    assert!(abs_f64(sin_f64(PI)) < 1.0e-12);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(cos_f64(PI) + 1.0) < 1.0e-12);

    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(ln_f64(exp_f64(1.5)) - 1.5) < 1.0e-11);
    assert!(abs_f64(db_to_linear(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(linear_to_db(db_to_linear(-12.0)) + 12.0) < 1.0e-9);
}

#[test]
fn config_validation_rejects_bad_params_in_chinese() {
    let mut cfg = EllipticMonoMakerConfig::default_mastering(48_000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(EllipticMonoMakerError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.as_str().contains("采样率"));
    }

    cfg = EllipticMonoMakerConfig::default_mastering(48_000.0);
    cfg.cutoff_hz = 5.0;
    assert_eq!(
        cfg.validate().err(),
        Some(EllipticMonoMakerError::InvalidCutoffHz)
    );

    cfg = EllipticMonoMakerConfig::default_mastering(48_000.0);
    cfg.filter_q = 0.0;
    assert_eq!(
        cfg.validate().err(),
        Some(EllipticMonoMakerError::InvalidFilterQ)
    );

    cfg = EllipticMonoMakerConfig::default_mastering(48_000.0);
    cfg.mono_amount = 1.5;
    assert_eq!(
        cfg.validate().err(),
        Some(EllipticMonoMakerError::InvalidMonoAmount)
    );

    cfg = EllipticMonoMakerConfig::default_mastering(48_000.0);
    cfg.side_gain_db = 20.0;
    assert_eq!(
        cfg.validate().err(),
        Some(EllipticMonoMakerError::InvalidGainDb)
    );

    cfg = EllipticMonoMakerConfig::default_mastering(48_000.0);
    cfg.smoothing_ms = -1.0;
    assert_eq!(
        cfg.validate().err(),
        Some(EllipticMonoMakerError::InvalidSmoothingMs)
    );
}

#[test]
fn mono_signal_passes_through_unchanged() {
    let mut dsp = build_default();
    let input = make_sine(55.0, 48_000.0, 2_048, 0.0);
    let mut max_err = 0.0;
    for &x in &input {
        let (l, r) = dsp.process_sample(x, x);
        let err = abs_f64(l - x) + abs_f64(r - x);
        if err > max_err {
            max_err = err;
        }
    }
    assert!(max_err < 1.0e-12);
    assert!(dsp.meters().stereo_correlation > 0.999);
}

#[test]
fn low_frequency_side_energy_is_attenuated_strongly() {
    let mut cfg = EllipticMonoMakerConfig::default_mastering(48_000.0);
    cfg.cutoff_hz = 120.0;
    cfg.slope = EllipticSlope::FourthOrder24dB;
    cfg.smoothing_ms = 0.0;
    let mut dsp = match StereoMidSideEllipticMonoMaker::new(cfg) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let frames = 16_384;
    let l_in = make_sine(40.0, 48_000.0, frames, 0.0);
    let mut diff_out = Vec::with_capacity(frames);
    let mut i = 0;
    while i < frames {
        let (l, r) = dsp.process_sample(l_in[i], -l_in[i]);
        diff_out.push((l - r) * 0.5);
        i += 1;
    }
    let out_side_rms = rms_tail(&diff_out, frames / 2);
    assert!(out_side_rms < 0.03);
    assert!(dsp.meters().side_attenuation_db < -20.0);
}

#[test]
fn high_frequency_stereo_content_is_preserved() {
    let mut cfg = EllipticMonoMakerConfig::default_mastering(48_000.0);
    cfg.cutoff_hz = 100.0;
    cfg.slope = EllipticSlope::FourthOrder24dB;
    cfg.smoothing_ms = 0.0;
    let mut dsp = match StereoMidSideEllipticMonoMaker::new(cfg) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let frames = 8_192;
    let l_in = make_sine(4_000.0, 48_000.0, frames, 0.0);
    let mut side_out = Vec::with_capacity(frames);
    let mut i = 0;
    while i < frames {
        let (l, r) = dsp.process_sample(l_in[i], -l_in[i]);
        side_out.push((l - r) * 0.5);
        i += 1;
    }
    let in_side_rms = rms_tail(&l_in, frames / 2);
    let out_side_rms = rms_tail(&side_out, frames / 2);
    assert!(abs_f64(out_side_rms - in_side_rms) < 0.005);
}

#[test]
fn unity_gain_matrix_and_zero_mono_amount_are_transparent() {
    let mut cfg = EllipticMonoMakerConfig::default_mastering(48_000.0);
    cfg.matrix_mode = MsMatrixMode::UnityGain;
    cfg.mono_amount = 0.0;
    cfg.smoothing_ms = 0.0;
    let mut dsp = match StereoMidSideEllipticMonoMaker::new(cfg) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let (l, r) = dsp.process_sample(0.65, -0.35);
    assert!(abs_f64(l - 0.65) < 1.0e-12);
    assert!(abs_f64(r + 0.35) < 1.0e-12);
}

#[test]
fn magnitude_response_monotonic_across_slopes() {
    let slopes = [
        EllipticSlope::FirstOrder6dB,
        EllipticSlope::SecondOrder12dB,
        EllipticSlope::ThirdOrder18dB,
        EllipticSlope::FourthOrder24dB,
    ];
    let mut prev_low_db = 0.0;
    for slope in slopes {
        let mut cfg = EllipticMonoMakerConfig::default_mastering(48_000.0);
        cfg.cutoff_hz = 120.0;
        cfg.slope = slope;
        let dsp = match StereoMidSideEllipticMonoMaker::new(cfg) {
            Ok(m) => m,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let low_db = dsp.magnitude_response_side_db(30.0);
        let high_db = dsp.magnitude_response_side_db(4_000.0);
        assert!(high_db > -0.2);
        assert!(low_db < prev_low_db);
        prev_low_db = low_db;
    }
}

#[test]
fn slice_and_interleaved_processing_validate_lengths() {
    let mut dsp = build_default();
    let mut left = [0.2f64, 0.4, 0.6];
    let mut right = [0.2f64, 0.4];
    assert_eq!(
        dsp.process_stereo_slice_f64(&mut left, &mut right).err(),
        Some(EllipticMonoMakerError::ChannelLengthMismatch)
    );

    let mut odd = [0.1f32, 0.2, 0.3];
    assert_eq!(
        dsp.process_interleaved_f32(&mut odd).err(),
        Some(EllipticMonoMakerError::OddInterleavedLength)
    );

    let mut left32 = [0.25f32, -0.25, 0.5, -0.5];
    let mut right32 = [0.25f32, -0.25, 0.5, -0.5];
    assert!(
        dsp.process_stereo_slice_f32(&mut left32, &mut right32)
            .is_ok()
    );

    let mut even = [0.1f32, -0.1, 0.2, -0.2];
    assert!(dsp.process_interleaved_f32(&mut even).is_ok());
}

#[test]
fn bypass_and_nan_sanitization_are_safe() {
    let mut cfg = EllipticMonoMakerConfig::default_mastering(48_000.0);
    cfg.bypass = true;
    cfg.smoothing_ms = 0.0;
    let mut dsp = match StereoMidSideEllipticMonoMaker::new(cfg) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let (l, r) = dsp.process_sample(0.42, -0.73);
    assert!(abs_f64(l - 0.42) < 1.0e-12);
    assert!(abs_f64(r + 0.73) < 1.0e-12);

    dsp.set_bypass(false);
    let (tail_l, tail_r) = dsp.process_sample(f64::NAN, f64::INFINITY);
    assert!(tail_l.is_finite());
    assert!(tail_r.is_finite());

    dsp.reset();
    let (nl, nr) = dsp.process_sample(f64::NAN, f64::INFINITY);
    assert_eq!(nl, 0.0);
    assert_eq!(nr, 0.0);
}

#[test]
fn presets_apply_and_stay_valid() {
    let mut dsp = build_default();
    let presets = [
        EllipticPreset::VinylCutting,
        EllipticPreset::ClubBassTight,
        EllipticPreset::GentleMaster,
        EllipticPreset::AcousticPreserve,
    ];
    for preset in presets {
        assert!(dsp.apply_preset(preset).is_ok());
        assert!(dsp.config().validate().is_ok());
    }
    dsp.set_slope(EllipticSlope::SecondOrder12dB);
    assert_eq!(dsp.config().slope, EllipticSlope::SecondOrder12dB);
    assert!(dsp.set_cutoff_hz(95.0).is_ok());
    assert!(dsp.set_mono_amount(0.75).is_ok());
    dsp.reset();
    assert_eq!(dsp.meters().peak_in_abs, 0.0);
}
