use super::*;

fn dft_magnitude(signal: &[f32], sample_rate: f64, target_hz: f64) -> f64 {
    let n = signal.len();
    let mut re = 0.0;
    let mut im = 0.0;
    let step = TWO_PI_F64 * target_hz / sample_rate;
    for (i, &s) in signal.iter().enumerate() {
        let angle = step * (i as f64);
        re += (s as f64) * cos_f64(angle);
        im -= (s as f64) * sin_f64(angle);
    }
    sqrt_f64(re * re + im * im) * 2.0 / (n as f64)
}

#[test]
fn validates_parameters_and_chinese_messages() {
    let base = ExciterParams::default();
    assert!(base.validate().is_ok());

    let bad_sr = ExciterParams {
        sample_rate: 100.0,
        ..base
    };
    assert_eq!(bad_sr.validate(), Err(ExciterError::InvalidSampleRate));
    assert!(ExciterError::InvalidSampleRate.message().contains("采样率"));

    let bad_fc = ExciterParams {
        crossover_hz: 24_000.0,
        ..base
    };
    assert_eq!(bad_fc.validate(), Err(ExciterError::InvalidCrossoverFreq));
    assert!(
        ExciterError::InvalidCrossoverFreq
            .message()
            .contains("分频频率")
    );

    let bad_drive = ExciterParams {
        drive: 12.0,
        ..base
    };
    assert_eq!(bad_drive.validate(), Err(ExciterError::InvalidDrive));

    let bad_even = ExciterParams {
        even_amount: -0.1,
        ..base
    };
    assert_eq!(
        bad_even.validate(),
        Err(ExciterError::InvalidHarmonicBalance)
    );

    let bad_odd = ExciterParams {
        odd_amount: 1.5,
        ..base
    };
    assert_eq!(
        bad_odd.validate(),
        Err(ExciterError::InvalidHarmonicBalance)
    );

    let bad_mix = ExciterParams { mix: 2.0, ..base };
    assert_eq!(bad_mix.validate(), Err(ExciterError::InvalidMix));

    let bad_trim = ExciterParams {
        output_trim_db: -30.0,
        ..base
    };
    assert_eq!(bad_trim.validate(), Err(ExciterError::InvalidOutputTrim));

    let bad_q = ExciterParams {
        harmonic_q: 0.1,
        ..base
    };
    assert_eq!(bad_q.validate(), Err(ExciterError::InvalidBandwidth));
}

#[test]
fn pure_core_math_accuracy() {
    assert!(abs_f64(sin_f64(0.0)) < 1e-12);
    assert!(abs_f64(sin_f64(HALF_PI_F64) - 1.0) < 1e-6);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1e-6);
    assert!(abs_f64(cos_f64(PI_F64) + 1.0) < 1e-6);
    assert!(abs_f64(sqrt_f64(9.0) - 3.0) < 1e-10);
    assert!(abs_f64(tanh_f64(0.0)) < 1e-12);
    assert!(abs_f64(tanh_f64(12.0) - 1.0) < 1e-12);
    let g = db_to_lin_f64(6.020_599_913_279_624);
    assert!(abs_f64(g - 2.0) < 1e-4);
    assert!(abs_f64(lin_to_db_f64(2.0) - 6.020_599_9) < 1e-3);
}

#[test]
fn dry_crossover_preserves_amplitude_and_splits_bands() {
    let params = ExciterParams {
        sample_rate: 48_000.0,
        crossover_hz: 2_000.0,
        mix: 0.0,
        ..ExciterParams::default()
    };
    let mut dsp = match HarmonicExciterAuralDsp::new(params) {
        Ok(d) => d,
        Err(_) => panic!("init failed"),
    };

    let n = 4096usize;
    let mut out = [0.0f32; 4096];
    let mut inp = [0.0f32; 4096];
    let freq = 200.0;
    for i in 0..n {
        inp[i] = (0.5 * sin_f64(TWO_PI_F64 * freq * (i as f64) / 48_000.0)) as f32;
    }
    assert!(dsp.process_mono_block(&inp, &mut out).is_ok());
    let snap = dsp.meter_snapshot();
    assert!(snap.low_peak > snap.high_peak * 10.0);
    let mag = dft_magnitude(&out[1024..], 48_000.0, freq);
    assert!(abs_f64(mag - 0.5) < 0.03);
}

#[test]
fn even_mode_generates_second_harmonic_and_suppresses_third() {
    let params = ExciterParams {
        sample_rate: 48_000.0,
        crossover_hz: 1_500.0,
        drive: 2.0,
        even_amount: 1.0,
        odd_amount: 0.0,
        mix: 1.0,
        dc_block_enabled: true,
        topology: HarmonicTopology::BalancedAural,
        ..ExciterParams::default()
    };
    let mut dsp = match HarmonicExciterAuralDsp::new(params) {
        Ok(d) => d,
        Err(_) => panic!("init failed"),
    };

    let f0 = 3_000.0;
    let mut inp = [0.0f32; 4096];
    let mut out = [0.0f32; 4096];
    for i in 0..4096 {
        inp[i] = (0.6 * sin_f64(TWO_PI_F64 * f0 * (i as f64) / 48_000.0)) as f32;
    }
    assert!(dsp.process_mono_block(&inp, &mut out).is_ok());

    let h2 = dft_magnitude(&out[2048..], 48_000.0, f0 * 2.0);
    let h3 = dft_magnitude(&out[2048..], 48_000.0, f0 * 3.0);
    assert!(h2 > 0.02);
    assert!(h2 > h3 * 5.0);

    let mut mean = 0.0;
    for &s in &out[2048..] {
        mean += s as f64;
    }
    mean /= 2048.0;
    assert!(abs_f64(mean) < 0.01);
}

#[test]
fn odd_mode_generates_third_harmonic_and_suppresses_second() {
    let params = ExciterParams {
        sample_rate: 48_000.0,
        crossover_hz: 1_500.0,
        drive: 2.5,
        even_amount: 0.0,
        odd_amount: 1.0,
        mix: 1.0,
        topology: HarmonicTopology::BalancedAural,
        ..ExciterParams::default()
    };
    let mut dsp = match HarmonicExciterAuralDsp::new(params) {
        Ok(d) => d,
        Err(_) => panic!("init failed"),
    };

    let f0 = 3_000.0;
    let mut inp = [0.0f32; 4096];
    let mut out = [0.0f32; 4096];
    for i in 0..4096 {
        inp[i] = (0.6 * sin_f64(TWO_PI_F64 * f0 * (i as f64) / 48_000.0)) as f32;
    }
    assert!(dsp.process_mono_block(&inp, &mut out).is_ok());

    let h2 = dft_magnitude(&out[2048..], 48_000.0, f0 * 2.0);
    let h3 = dft_magnitude(&out[2048..], 48_000.0, f0 * 3.0);
    assert!(h3 > 0.02);
    assert!(h3 > h2 * 10.0);
}

#[test]
fn stereo_processing_buffer_errors_and_reset_determinism() {
    let params = ExciterParams::default();
    let mut dsp = match HarmonicExciterAuralDsp::new(params) {
        Ok(d) => d,
        Err(_) => panic!("init failed"),
    };

    let l_in = [0.1f32, -0.2, 0.3, -0.4];
    let r_in = [0.5f32, 0.1, -0.1, 0.2];
    let mut l_out1 = [0.0f32; 4];
    let mut r_out1 = [0.0f32; 4];
    let mut l_out2 = [0.0f32; 4];
    let mut r_out2 = [0.0f32; 4];
    let mut short = [0.0f32; 3];

    assert_eq!(
        dsp.process_stereo_block(&l_in, &r_in, &mut short, &mut r_out1),
        Err(ExciterError::ChannelBufferMismatch)
    );
    assert_eq!(
        dsp.process_mono_block(&[0.0, f32::NAN], &mut [0.0, 0.0]),
        Err(ExciterError::NonFiniteInput)
    );

    assert!(
        dsp.process_stereo_block(&l_in, &r_in, &mut l_out1, &mut r_out1)
            .is_ok()
    );
    dsp.reset();
    assert!(
        dsp.process_stereo_block(&l_in, &r_in, &mut l_out2, &mut r_out2)
            .is_ok()
    );
    assert_eq!(l_out1, l_out2);
    assert_eq!(r_out1, r_out2);
    assert_ne!(l_out1, r_out1);
}

#[test]
fn polarity_invert_and_output_trim_and_topologies() {
    let base = ExciterParams {
        sample_rate: 48_000.0,
        crossover_hz: 1_500.0,
        drive: 2.0,
        even_amount: 0.6,
        odd_amount: 0.4,
        mix: 0.5,
        ..ExciterParams::default()
    };
    let mut d_norm = match HarmonicExciterAuralDsp::new(base) {
        Ok(d) => d,
        Err(_) => panic!("init failed"),
    };
    let mut d_inv = match HarmonicExciterAuralDsp::new(ExciterParams {
        wet_polarity_invert: true,
        ..base
    }) {
        Ok(d) => d,
        Err(_) => panic!("init failed"),
    };
    let mut d_trim = match HarmonicExciterAuralDsp::new(ExciterParams {
        output_trim_db: -6.0,
        ..base
    }) {
        Ok(d) => d,
        Err(_) => panic!("init failed"),
    };

    let mut diff_pol = 0.0f32;
    let mut s_norm = 0.0f32;
    let mut s_trim = 0.0f32;
    for i in 0..512 {
        let x = (0.5 * sin_f64(TWO_PI_F64 * 4_000.0 * (i as f64) / 48_000.0)) as f32;
        let yn = d_norm.process_mono_sample(x);
        let yi = d_inv.process_mono_sample(x);
        let yt = d_trim.process_mono_sample(x);
        diff_pol += abs_f64((yn - yi) as f64) as f32;
        s_norm += abs_f64(yn as f64) as f32;
        s_trim += abs_f64(yt as f64) as f32;
    }
    assert!(diff_pol > 0.1);
    assert!(s_trim < s_norm * 0.6);

    assert!(
        d_norm
            .set_params(ExciterParams {
                topology: HarmonicTopology::TubeAsymmetric,
                ..base
            })
            .is_ok()
    );
    assert!(
        d_norm
            .set_params(ExciterParams {
                topology: HarmonicTopology::TapeSymmetric,
                ..base
            })
            .is_ok()
    );
}
