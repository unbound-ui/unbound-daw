use super::*;

fn sine_sample(sample_rate: f64, freq_hz: f64, frame: usize) -> f32 {
    let phase = TWO_PI * freq_hz * (frame as f64) / sample_rate;
    let (s, _) = sin_cos_f64(phase);
    s as f32
}

fn harmonic_amplitude(buffer: &[f32], sample_rate: f64, freq_hz: f64) -> f64 {
    let n = buffer.len();
    if n == 0 {
        return 0.0;
    }
    let mut sum_sin = 0.0;
    let mut sum_cos = 0.0;
    for (i, &sample) in buffer.iter().enumerate() {
        let phase = TWO_PI * freq_hz * (i as f64) / sample_rate;
        let (s, c) = sin_cos_f64(phase);
        sum_sin += (sample as f64) * s;
        sum_cos += (sample as f64) * c;
    }
    let inv = 2.0 / (n as f64);
    let re = sum_cos * inv;
    let im = sum_sin * inv;
    sqrt_local(re * re + im * im)
}

fn sqrt_local(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 16 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn rms_f32(buffer: &[f32]) -> f64 {
    if buffer.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0;
    for &sample in buffer {
        let s = sample as f64;
        sum_sq += s * s;
    }
    sqrt_local(sum_sq / (buffer.len() as f64))
}

#[test]
fn validates_parameter_bounds_in_chinese() {
    let mut params = ExciterParams::default();
    assert!(params.validate().is_ok());

    params.sample_rate = 1_000.0;
    let err = params.validate();
    assert_eq!(err, Err(ExciterError::InvalidSampleRate));
    assert!(
        ExciterError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    params = ExciterParams::default();
    params.crossover_hz = 100.0;
    assert_eq!(params.validate(), Err(ExciterError::InvalidCrossoverFreq));

    params = ExciterParams::default();
    params.crossover_hz = 20_000.0;
    assert_eq!(params.validate(), Err(ExciterError::InvalidCrossoverFreq));

    params = ExciterParams::default();
    params.drive_db = 40.0;
    assert_eq!(params.validate(), Err(ExciterError::InvalidDriveDb));

    params = ExciterParams::default();
    params.even_amount = 1.5;
    assert_eq!(params.validate(), Err(ExciterError::InvalidHarmonicBalance));

    params = ExciterParams::default();
    params.harmonic_mix = -0.1;
    assert_eq!(params.validate(), Err(ExciterError::InvalidMix));

    params = ExciterParams::default();
    params.output_trim_db = -30.0;
    assert_eq!(params.validate(), Err(ExciterError::InvalidOutputTrimDb));
}

#[test]
fn shape_harmonics_separates_even_and_odd_symmetry() {
    let drive = 3.0;
    let x = 0.4;
    let even_pos = shape_harmonics(x, drive, 1.0, 0.0);
    let even_neg = shape_harmonics(-x, drive, 1.0, 0.0);
    assert!((even_pos - even_neg).abs() < 1.0e-12);
    assert!(shape_harmonics(0.0, drive, 1.0, 0.0).abs() < 1.0e-12);

    let odd_pos = shape_harmonics(x, drive, 0.0, 1.0);
    let odd_neg = shape_harmonics(-x, drive, 0.0, 1.0);
    assert!((odd_pos + odd_neg).abs() < 1.0e-12);
    assert!(shape_harmonics(0.0, drive, 0.0, 1.0).abs() < 1.0e-12);
}

#[test]
fn highpass_crossover_suppresses_low_frequency_excitation() {
    let sr = 48_000.0;
    let mut exciter = match HighHarmonicsExciter::new(ExciterParams {
        sample_rate: sr as f32,
        crossover_hz: 4_000.0,
        drive_db: 24.0,
        even_amount: 0.8,
        odd_amount: 0.8,
        harmonic_mix: 1.0,
        output_trim_db: 0.0,
        topology: HarmonicTopology::Balanced,
        phase_align: PhaseAlignMode::AllPassAligned,
    }) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    for i in 0..4_800 {
        let _ = exciter.process_sample_mono(sine_sample(sr, 120.0, i) * 0.5);
    }
    let low_band_peak = exciter.snapshot().high_band_peak;

    exciter.reset();
    for i in 0..4_800 {
        let _ = exciter.process_sample_mono(sine_sample(sr, 8_000.0, i) * 0.5);
    }
    let high_band_peak = exciter.snapshot().high_band_peak;

    assert!(low_band_peak < 0.005);
    assert!(high_band_peak > 0.35);
}

#[test]
fn even_and_odd_topologies_produce_expected_harmonic_series() {
    let sr = 48_000.0;
    let f0 = 3_000.0;
    let settle = 2_400;
    let capture = 4_800;

    let mut even_exc = match HighHarmonicsExciter::new(ExciterParams {
        sample_rate: sr as f32,
        crossover_hz: 1_500.0,
        drive_db: 18.0,
        even_amount: 1.0,
        odd_amount: 0.0,
        harmonic_mix: 1.0,
        output_trim_db: 0.0,
        topology: HarmonicTopology::EvenFocused,
        phase_align: PhaseAlignMode::AllPassAligned,
    }) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut odd_exc = match HighHarmonicsExciter::new(ExciterParams {
        sample_rate: sr as f32,
        crossover_hz: 1_500.0,
        drive_db: 18.0,
        even_amount: 0.0,
        odd_amount: 1.0,
        harmonic_mix: 1.0,
        output_trim_db: 0.0,
        topology: HarmonicTopology::OddFocused,
        phase_align: PhaseAlignMode::AllPassAligned,
    }) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut even_buf = [0.0_f32; 4_800];
    let mut odd_buf = [0.0_f32; 4_800];

    for i in 0..(settle + capture) {
        let x = sine_sample(sr, f0, i) * 0.4;
        let ye = even_exc.process_sample_mono(x);
        let yo = odd_exc.process_sample_mono(x);
        if i >= settle {
            even_buf[i - settle] = ye;
            odd_buf[i - settle] = yo;
        }
    }

    let even_h2 = harmonic_amplitude(&even_buf, sr, 2.0 * f0);
    let even_h3 = harmonic_amplitude(&even_buf, sr, 3.0 * f0);
    let odd_h2 = harmonic_amplitude(&odd_buf, sr, 2.0 * f0);
    let odd_h3 = harmonic_amplitude(&odd_buf, sr, 3.0 * f0);

    assert!(even_h2 > even_h3 * 4.0);
    assert!(odd_h3 > odd_h2 * 4.0);
}

#[test]
fn phase_aligned_allpass_preserves_unity_magnitude_when_mix_zero() {
    let sr = 48_000.0;
    let fc = 3_200.0;
    let mut exciter = match HighHarmonicsExciter::new(ExciterParams {
        sample_rate: sr as f32,
        crossover_hz: fc as f32,
        drive_db: 12.0,
        even_amount: 0.5,
        odd_amount: 0.5,
        harmonic_mix: 0.0,
        output_trim_db: 0.0,
        topology: HarmonicTopology::Balanced,
        phase_align: PhaseAlignMode::AllPassAligned,
    }) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut dry_buf = [0.0_f32; 2_400];
    let mut wet_buf = [0.0_f32; 2_400];
    for i in 0..4_800 {
        let x = sine_sample(sr, fc, i) * 0.5;
        let y = exciter.process_sample_mono(x);
        if i >= 2_400 {
            dry_buf[i - 2_400] = x;
            wet_buf[i - 2_400] = y;
        }
    }
    let ratio = rms_f32(&wet_buf) / rms_f32(&dry_buf);
    assert!((ratio - 1.0).abs() < 0.01);
}

#[test]
fn polarity_inversion_and_bypass_and_dc_block_behave_correctly() {
    let sr = 48_000.0;
    let base = ExciterParams {
        sample_rate: sr as f32,
        crossover_hz: 2_500.0,
        drive_db: 20.0,
        even_amount: 1.0,
        odd_amount: 0.0,
        harmonic_mix: 0.8,
        output_trim_db: 0.0,
        topology: HarmonicTopology::EvenFocused,
        phase_align: PhaseAlignMode::AllPassAligned,
    };
    let mut normal = match HighHarmonicsExciter::new(base) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut inv_params = base;
    inv_params.phase_align = PhaseAlignMode::PolarityInverted;
    let mut inverted = match HighHarmonicsExciter::new(inv_params) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut dry_only_params = base;
    dry_only_params.harmonic_mix = 0.0;
    let mut dry_ref = match HighHarmonicsExciter::new(dry_only_params) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    for i in 0..4_800 {
        let x = sine_sample(sr, 5_000.0, i) * 0.4;
        let yn = normal.process_sample_mono(x);
        let yi = inverted.process_sample_mono(x);
        let yd = dry_ref.process_sample_mono(x);
        assert!(((yn + yi) * 0.5 - yd).abs() < 1.0e-5);
    }

    assert!(normal.snapshot().dc_offset_estimate.abs() < 0.02);

    normal.set_bypass(true);
    assert!(normal.is_bypassed());
    let bypassed_out = normal.process_sample_mono(0.321);
    assert!((bypassed_out - 0.321).abs() < 1.0e-6);
}

#[test]
fn stereo_processing_rejects_mismatched_buffers_and_keeps_symmetry() {
    let mut exciter = match HighHarmonicsExciter::new(ExciterParams::default()) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut left = [0.2_f32; 64];
    let mut right_short = [0.2_f32; 32];
    assert_eq!(
        exciter.process_stereo_in_place(&mut left, &mut right_short),
        Err(ExciterError::InvalidChannelLayout)
    );

    let mut odd_interleaved = [0.1_f32; 5];
    assert_eq!(
        exciter.process_interleaved_stereo(&mut odd_interleaved),
        Err(ExciterError::InvalidChannelLayout)
    );

    let mut right = left;
    for i in 0..left.len() {
        let s = sine_sample(48_000.0, 6_000.0, i) * 0.3;
        left[i] = s;
        right[i] = s;
    }
    assert!(
        exciter
            .process_stereo_in_place(&mut left, &mut right)
            .is_ok()
    );
    for i in 0..left.len() {
        assert!((left[i] - right[i]).abs() < 1.0e-6);
        assert!(left[i].is_finite());
    }
}

#[test]
fn sanitizes_non_finite_inputs_and_stays_bounded() {
    let mut exciter = match HighHarmonicsExciter::new(ExciterParams::default()) {
        Ok(e) => e,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let y_nan = exciter.process_sample_mono(f32::NAN);
    let y_inf = exciter.process_sample_mono(f32::INFINITY);
    let y_ninf = exciter.process_sample_mono(f32::NEG_INFINITY);
    assert!(y_nan.is_finite());
    assert!(y_inf.is_finite());
    assert!(y_ninf.is_finite());
    assert_eq!(exciter.snapshot().processed_frames, 3);
}
