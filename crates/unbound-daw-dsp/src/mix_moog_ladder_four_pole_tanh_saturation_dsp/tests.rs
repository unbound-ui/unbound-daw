use super::*;
use core::f64::consts::PI;

fn sin_core(angle: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let mut x = angle;
    while x > PI {
        x -= two_pi;
    }
    while x < -PI {
        x += two_pi;
    }
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1i32;
    while n <= 12 {
        let denom = ((2 * n) * (2 * n + 1)) as f64;
        term = -term * x2 / denom;
        sum += term;
        n += 1;
    }
    sum
}

fn measure_sine_rms(
    dsp: &mut MoogLadderSaturationDsp,
    freq_hz: f64,
    sample_rate_hz: f64,
    amp: f64,
    warmup: usize,
    measure: usize,
) -> f64 {
    let mut i = 0usize;
    while i < warmup {
        let phase = 2.0 * PI * freq_hz * (i as f64) / sample_rate_hz;
        let _ = dsp.process_sample(amp * sin_core(phase));
        i += 1;
    }
    let mut sum_sq = 0.0;
    let mut j = 0usize;
    while j < measure {
        let idx = warmup + j;
        let phase = 2.0 * PI * freq_hz * (idx as f64) / sample_rate_hz;
        let out = dsp.process_sample(amp * sin_core(phase));
        sum_sq += out * out;
        j += 1;
    }
    sqrt_core(sum_sq / (measure as f64))
}

#[test]
fn test_param_validation_and_chinese_errors() {
    let base = match LadderParams::default_for_sample_rate(48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert_eq!(e.message_zh(), "");
            return;
        }
    };
    assert_eq!(base.oversample, 2);
    assert_eq!(base.slope, LadderSlope::FourPole);

    let err_sr = LadderParams::default_for_sample_rate(1_000.0);
    assert_eq!(err_sr, Err(LadderError::InvalidSampleRate));
    assert!(
        LadderError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut bad_cut = base;
    bad_cut.cutoff_hz = 25_000.0;
    assert_eq!(bad_cut.validate(), Err(LadderError::InvalidCutoffHz));
    assert!(
        LadderError::InvalidCutoffHz
            .message_zh()
            .contains("截止频率")
    );

    let mut bad_res = base;
    bad_res.resonance = 4.5;
    assert_eq!(bad_res.validate(), Err(LadderError::InvalidResonance));
    assert!(LadderError::InvalidResonance.message_zh().contains("共振"));

    let mut bad_drive = base;
    bad_drive.drive = 0.05;
    assert_eq!(bad_drive.validate(), Err(LadderError::InvalidDrive));
    assert!(LadderError::InvalidDrive.message_zh().contains("驱动"));

    let mut bad_trim = base;
    bad_trim.output_trim = -0.1;
    assert_eq!(bad_trim.validate(), Err(LadderError::InvalidOutputTrim));
    assert!(
        LadderError::InvalidOutputTrim
            .message_zh()
            .contains("输出补偿")
    );

    let mut bad_mix = base;
    bad_mix.mix = 1.2;
    assert_eq!(bad_mix.validate(), Err(LadderError::InvalidMix));
    assert!(LadderError::InvalidMix.message_zh().contains("干湿比"));

    let mut bad_os = base;
    bad_os.oversample = 3;
    assert_eq!(bad_os.validate(), Err(LadderError::InvalidOversample));
    assert!(
        LadderError::InvalidOversample
            .message_zh()
            .contains("过采样")
    );

    assert_eq!(LadderSlope::from_poles(0), Err(LadderError::InvalidSlope));
    assert_eq!(LadderSlope::from_poles(4), Ok(LadderSlope::FourPole));
    assert!(LadderSlope::FourPole.label_zh().contains("四阶"));
}

#[test]
fn test_tanh_core_properties() {
    assert!(abs_f64(tanh_core(0.0)) < 1.0e-12);
    assert!(tanh_core(10.0) > 0.999_999);
    assert!(tanh_core(-10.0) < -0.999_999);
    assert!(abs_f64(tanh_core(1.5) + tanh_core(-1.5)) < 1.0e-12);
    assert!(tanh_core(0.5) < tanh_core(1.0));
    assert!(tanh_core(1.0) < tanh_core(2.0));
    assert_eq!(tanh_core(f64::NAN), 0.0);
    assert_eq!(tanh_core(f64::INFINITY), 1.0);
    assert_eq!(tanh_core(f64::NEG_INFINITY), -1.0);
    assert!(abs_f64(tanh_core(1.0) - 0.761_594_155_955_764_9) < 1.0e-5);
}

#[test]
fn test_lowpass_four_pole_attenuation() {
    let params = LadderParams {
        sample_rate_hz: 48_000.0,
        cutoff_hz: 1_000.0,
        resonance: 0.0,
        drive: 1.0,
        output_trim: 1.0,
        mix: 1.0,
        oversample: 4,
        passband_compensation: false,
        slope: LadderSlope::FourPole,
    };
    let mut dsp_low = match MoogLadderSaturationDsp::new(params) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut dsp_high = match MoogLadderSaturationDsp::new(params) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let rms_pass = measure_sine_rms(&mut dsp_low, 150.0, 48_000.0, 0.2, 2_000, 4_000);
    let rms_stop = measure_sine_rms(&mut dsp_high, 4_000.0, 48_000.0, 0.2, 2_000, 4_000);
    assert!(rms_pass > 0.1);
    assert!(rms_stop < rms_pass * 0.05);
}

#[test]
fn test_slope_comparison_steeper_rolloff() {
    let mut p1 = match LadderParams::default_for_sample_rate(48_000.0) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    p1.cutoff_hz = 800.0;
    p1.resonance = 0.0;
    p1.drive = 1.0;
    p1.oversample = 4;
    p1.passband_compensation = false;
    p1.slope = LadderSlope::OnePole;

    let mut p4 = p1;
    p4.slope = LadderSlope::FourPole;

    let mut d1 = match MoogLadderSaturationDsp::new(p1) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut d4 = match MoogLadderSaturationDsp::new(p4) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let r1 = measure_sine_rms(&mut d1, 3_200.0, 48_000.0, 0.2, 2_000, 4_000);
    let r4 = measure_sine_rms(&mut d4, 3_200.0, 48_000.0, 0.2, 2_000, 4_000);
    assert!(r4 < r1 * 0.25);
}

#[test]
fn test_high_resonance_stability_and_non_finite_guard() {
    let params = LadderParams {
        sample_rate_hz: 48_000.0,
        cutoff_hz: 1_500.0,
        resonance: 4.0,
        drive: 8.0,
        output_trim: 1.0,
        mix: 1.0,
        oversample: 2,
        passband_compensation: true,
        slope: LadderSlope::FourPole,
    };
    let mut dsp = match MoogLadderSaturationDsp::new(params) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let first = dsp.process_sample(1.0);
    assert!(first.is_finite());
    let mut i = 0usize;
    let mut max_abs = 0.0;
    while i < 4_096 {
        let out = dsp.process_sample(0.0);
        assert!(out.is_finite());
        let mag = abs_f64(out);
        if mag > max_abs {
            max_abs = mag;
        }
        i += 1;
    }
    assert!(max_abs <= 1.05);
    assert!(max_abs > 0.01);

    let safe_nan = dsp.process_sample(f64::NAN);
    assert!(safe_nan.is_finite());
    let safe_inf = dsp.process_sample(f64::INFINITY);
    assert!(safe_inf.is_finite());
}

#[test]
fn test_dry_wet_mix_and_block_processing() {
    let mut params = match LadderParams::default_for_sample_rate(48_000.0) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    params.mix = 0.0;
    let mut dsp = match MoogLadderSaturationDsp::new(params) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input = [0.1, -0.25, 0.5, -0.75, 0.3];
    let mut output = [0.0; 5];
    let tel = match dsp.process_block(&input, &mut output) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(tel.processed_frames, 5);
    let mut idx = 0usize;
    while idx < input.len() {
        assert!(abs_f64(output[idx] - input[idx]) < 1.0e-12);
        idx += 1;
    }

    let mut short_out = [0.0; 2];
    assert_eq!(
        dsp.process_block(&input, &mut short_out),
        Err(LadderError::InvalidBufferLength)
    );

    let bad_in = [0.1, f64::NAN, 0.2, 0.3, 0.4];
    assert_eq!(
        dsp.process_block(&bad_in, &mut output),
        Err(LadderError::NonFiniteInput)
    );

    let mut in_place = [0.2, -0.2, 0.4, -0.4];
    assert!(dsp.set_mix(1.0).is_ok());
    let tel_ip = match dsp.process_block_in_place(&mut in_place) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(tel_ip.rms > 0.0);
    assert!(tel_ip.peak_abs <= 1.2);
}

#[test]
fn test_stereo_wrapper_and_reset() {
    let params = match LadderParams::default_for_sample_rate(44_100.0) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut stereo = match StereoMoogLadderSaturationDsp::new(params) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let l_in = [0.4, 0.3, -0.2, 0.1];
    let r_in = [-0.4, -0.3, 0.2, -0.1];
    let mut l_out = [0.0; 4];
    let mut r_out = [0.0; 4];
    let (lt, rt) = match stereo.process_stereo_block(&l_in, &r_in, &mut l_out, &mut r_out) {
        Ok(pair) => pair,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(lt.processed_frames, 4);
    assert_eq!(rt.processed_frames, 4);
    let mut idx = 0usize;
    while idx < 4 {
        assert!(abs_f64(l_out[idx] + r_out[idx]) < 1.0e-12);
        idx += 1;
    }
    stereo.reset();
    let (l0, r0) = stereo.process_frame(0.0, 0.0);
    assert_eq!(l0, 0.0);
    assert_eq!(r0, 0.0);
}

#[test]
fn test_f32_block_and_dynamic_setters() {
    let params = match LadderParams::default_for_sample_rate(48_000.0) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut dsp = match MoogLadderSaturationDsp::new(params) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(dsp.set_cutoff_hz(2_400.0).is_ok());
    assert!(dsp.set_resonance(1.8).is_ok());
    assert!(dsp.set_drive(3.0).is_ok());
    assert!(dsp.set_output_trim(0.9).is_ok());
    assert!(dsp.set_oversample(4).is_ok());
    dsp.set_passband_compensation(false);
    dsp.set_slope(LadderSlope::TwoPole);
    let g = dsp.effective_integrator_gain();
    assert!(g > 0.0 && g <= 0.85);

    let input = [0.5f32, -0.5, 0.25, -0.25];
    let mut output = [0.0f32; 4];
    let tel = match dsp.process_block_f32(&input, &mut output) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(tel.processed_frames, 4);
    assert!(dsp.last_output().is_finite());
    let snap = dsp.state_snapshot();
    assert!(snap[0].is_finite());
}
