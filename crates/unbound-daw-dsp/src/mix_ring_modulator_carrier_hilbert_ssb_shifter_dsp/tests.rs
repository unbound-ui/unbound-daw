use super::{
    HILBERT_COEFF_DELAY, HILBERT_COEFF_DIRECT, HilbertSsbConfig, HilbertSsbError,
    HilbertSsbShifter, ModulationMode, TAU, sin_cos_core,
};

fn dft_magnitude(signal: &[f32], sample_rate_hz: f64, target_hz: f64) -> f64 {
    let n = signal.len() as f64;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for (idx, sample) in signal.iter().enumerate() {
        let angle = TAU * target_hz * (idx as f64) / sample_rate_hz;
        let (s, c) = sin_cos_core(angle);
        let x = *sample as f64;
        re += x * c;
        im -= x * s;
    }
    let mag_sq = re * re + im * im;
    mag_sq.sqrt() * (2.0 / n)
}

fn c_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn c_div(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let denom = b.0 * b.0 + b.1 * b.1;
    (
        (a.0 * b.0 + a.1 * b.1) / denom,
        (a.1 * b.0 - a.0 * b.1) / denom,
    )
}

fn hilbert_phase_error_deg(sample_rate_hz: f64, freq_hz: f64) -> f64 {
    let w = TAU * freq_hz / sample_rate_hz;
    let (s1, c1) = sin_cos_core(-w);
    let (s2, c2) = sin_cos_core(-2.0 * w);
    let zm1 = (c1, s1);
    let zm2 = (c2, s2);

    let mut ha = zm1;
    for &coeff in &HILBERT_COEFF_DELAY {
        let num = (coeff - zm2.0, -zm2.1);
        let den = (1.0 - coeff * zm2.0, -coeff * zm2.1);
        ha = c_mul(ha, c_div(num, den));
    }

    let mut hb = (1.0, 0.0);
    for &coeff in &HILBERT_COEFF_DIRECT {
        let num = (coeff - zm2.0, -zm2.1);
        let den = (1.0 - coeff * zm2.0, -coeff * zm2.1);
        hb = c_mul(hb, c_div(num, den));
    }

    let ratio = c_div(hb, ha);
    let phase_deg = ratio.1.atan2(ratio.0).to_degrees();
    (phase_deg - 90.0).abs()
}

#[test]
fn config_validation_rejects_invalid_inputs_with_chinese_messages() {
    let bad_sr = HilbertSsbConfig::new(500.0, 100.0, 1.0, 0.0, ModulationMode::UpperSideband);
    assert_eq!(bad_sr.validate(), Err(HilbertSsbError::InvalidSampleRate));
    assert!(
        bad_sr
            .validate()
            .err()
            .is_some_and(|e| e.message().contains("采样率"))
    );

    let bad_shift =
        HilbertSsbConfig::new(48_000.0, 24_000.0, 1.0, 0.0, ModulationMode::UpperSideband);
    assert_eq!(
        bad_shift.validate(),
        Err(HilbertSsbError::InvalidShiftFrequency)
    );
    assert!(
        bad_shift
            .validate()
            .err()
            .is_some_and(|e| e.message().contains("频移"))
    );

    let bad_mix = HilbertSsbConfig::new(48_000.0, 100.0, 1.5, 0.0, ModulationMode::UpperSideband);
    assert_eq!(bad_mix.validate(), Err(HilbertSsbError::InvalidMix));
    assert!(
        bad_mix
            .validate()
            .err()
            .is_some_and(|e| e.message().contains("干湿"))
    );

    let bad_spread =
        HilbertSsbConfig::new(48_000.0, 100.0, 1.0, -1.2, ModulationMode::UpperSideband);
    assert_eq!(
        bad_spread.validate(),
        Err(HilbertSsbError::InvalidStereoSpread)
    );
    assert!(
        bad_spread
            .validate()
            .err()
            .is_some_and(|e| e.message().contains("立体声"))
    );
}

#[test]
fn quadrature_oscillator_polynomial_accuracy_matches_core_trig() {
    let steps = 360;
    for i in 0..=steps {
        let angle = -TAU + (2.0 * TAU) * (i as f64) / (steps as f64);
        let (s, c) = sin_cos_core(angle);
        assert!((s - angle.sin()).abs() < 1e-10);
        assert!((c - angle.cos()).abs() < 1e-10);
        assert!((s * s + c * c - 1.0).abs() < 1e-10);
    }
}

#[test]
fn hilbert_network_maintains_near_90_degree_quadrature_across_audio_band() {
    let freqs = [
        20.0, 30.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 15_000.0,
        18_000.0, 20_000.0,
    ];
    for &sr in &[44_100.0, 48_000.0] {
        for &f in &freqs {
            let err = hilbert_phase_error_deg(sr, f);
            assert!(err < 0.2);
        }
    }
}

#[test]
fn usb_mode_shifts_up_and_suppresses_lower_sideband() {
    let sr = 48_000.0;
    let f_in = 1000.0;
    let f_shift = 250.0;
    let warmup = 2048;
    let measure = 4800;

    let cfg = HilbertSsbConfig::new(sr, f_shift, 1.0, 0.0, ModulationMode::UpperSideband);
    let shifter_res = HilbertSsbShifter::new(cfg);
    assert!(shifter_res.is_ok());
    let Ok(mut shifter) = shifter_res else {
        return;
    };

    let mut out = [0.0_f32; 4800];
    for i in 0..(warmup + measure) {
        let (s, _) = sin_cos_core(TAU * f_in * (i as f64) / sr);
        let y = shifter.process_sample_mono(s as f32);
        if i >= warmup {
            out[i - warmup] = y;
        }
    }

    let mag_usb = dft_magnitude(&out, sr, f_in + f_shift);
    let mag_lsb = dft_magnitude(&out, sr, f_in - f_shift);
    assert!(mag_usb > 0.90);
    assert!(mag_lsb < 0.005);
}

#[test]
fn lsb_mode_shifts_down_and_suppresses_upper_sideband() {
    let sr = 48_000.0;
    let f_in = 1000.0;
    let f_shift = 250.0;
    let warmup = 2048;
    let measure = 4800;

    let cfg = HilbertSsbConfig::new(sr, f_shift, 1.0, 0.0, ModulationMode::LowerSideband);
    let Ok(mut shifter) = HilbertSsbShifter::new(cfg) else {
        return;
    };

    let mut out = [0.0_f32; 4800];
    for i in 0..(warmup + measure) {
        let (s, _) = sin_cos_core(TAU * f_in * (i as f64) / sr);
        let y = shifter.process_sample_mono(s as f32);
        if i >= warmup {
            out[i - warmup] = y;
        }
    }

    let mag_usb = dft_magnitude(&out, sr, f_in + f_shift);
    let mag_lsb = dft_magnitude(&out, sr, f_in - f_shift);
    assert!(mag_lsb > 0.90);
    assert!(mag_usb < 0.005);
}

#[test]
fn ring_modulation_produces_both_sum_and_difference_sidebands() {
    let sr = 48_000.0;
    let f_in = 1000.0;
    let f_shift = 250.0;
    let warmup = 2048;
    let measure = 4800;

    let cfg = HilbertSsbConfig::new(sr, f_shift, 1.0, 0.0, ModulationMode::RingModulation);
    let Ok(mut shifter) = HilbertSsbShifter::new(cfg) else {
        return;
    };

    let mut out = [0.0_f32; 4800];
    for i in 0..(warmup + measure) {
        let (s, _) = sin_cos_core(TAU * f_in * (i as f64) / sr);
        let y = shifter.process_sample_mono(s as f32);
        if i >= warmup {
            out[i - warmup] = y;
        }
    }

    let mag_usb = dft_magnitude(&out, sr, f_in + f_shift);
    let mag_lsb = dft_magnitude(&out, sr, f_in - f_shift);
    assert!(mag_usb > 0.45);
    assert!(mag_lsb > 0.45);
}

#[test]
fn stereo_counter_shift_widening_and_dry_mix_work() {
    let sr = 48_000.0;
    let f_in = 1000.0;
    let f_shift = 250.0;
    let warmup = 2048;
    let measure = 4800;

    let cfg = HilbertSsbConfig::new(sr, f_shift, 1.0, 1.0, ModulationMode::UpperSideband);
    let Ok(mut shifter) = HilbertSsbShifter::new(cfg) else {
        return;
    };

    let mut out_l = [0.0_f32; 4800];
    let mut out_r = [0.0_f32; 4800];
    for i in 0..(warmup + measure) {
        let (s, _) = sin_cos_core(TAU * f_in * (i as f64) / sr);
        let x = s as f32;
        let (yl, yr) = shifter.process_sample_stereo(x, x);
        if i >= warmup {
            out_l[i - warmup] = yl;
            out_r[i - warmup] = yr;
        }
    }

    assert!(dft_magnitude(&out_l, sr, f_in + f_shift) > 0.90);
    assert!(dft_magnitude(&out_r, sr, f_in - f_shift) > 0.90);

    assert_eq!(shifter.set_mix(0.0), Ok(()));
    let mut dry_l = [0.25_f32; 16];
    let mut dry_r = [-0.5_f32; 16];
    assert_eq!(
        shifter.process_block_stereo_in_place(&mut dry_l, &mut dry_r),
        Ok(())
    );
    for &sample in &dry_l {
        assert!((sample - 0.25).abs() < 1e-6);
    }
    for &sample in &dry_r {
        assert!((sample + 0.5).abs() < 1e-6);
    }
}

#[test]
fn non_finite_inputs_are_zeroed_and_do_not_poison_state() {
    let cfg = HilbertSsbConfig::new(48_000.0, 120.0, 1.0, 1.0, ModulationMode::UpperSideband);
    let Ok(mut shifter) = HilbertSsbShifter::new(cfg) else {
        return;
    };

    let in_l = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.5, -0.25, 0.1];
    let in_r = [f32::NEG_INFINITY, f32::NAN, 0.2, f32::INFINITY, 0.3, -0.4];
    let mut out_l = [0.0_f32; 6];
    let mut out_r = [0.0_f32; 6];

    assert_eq!(
        shifter.process_block_stereo(&in_l, &in_r, &mut out_l, &mut out_r),
        Ok(())
    );
    for &sample in out_l.iter().chain(out_r.iter()) {
        assert!(sample.is_finite());
    }

    let mut short_out = [0.0_f32; 2];
    assert_eq!(
        shifter.process_block_mono(&in_l, &mut short_out),
        Err(HilbertSsbError::BufferLengthMismatch)
    );
}
