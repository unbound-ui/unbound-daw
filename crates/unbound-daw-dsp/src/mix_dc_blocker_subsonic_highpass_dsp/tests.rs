use super::{
    BiquadCoeffs, DcBlockerSubsonicHighpass, FilterConfig, FilterError, FilterMode,
    compute_dc_blocker_pole, compute_subsonic_butterworth_coeffs, exp_neg_f64, sin_cos_f64,
};
use core::f64::consts::TAU;

fn default_config(mode: FilterMode) -> FilterConfig {
    FilterConfig::new(48_000.0, mode, 20.0, 0.0, 2, true)
}

fn sample_or_zero(res: Result<f32, FilterError>) -> f32 {
    match res {
        Ok(v) => v,
        Err(_) => 0.0,
    }
}

fn measure_sine_rms(
    proc: &mut DcBlockerSubsonicHighpass,
    freq_hz: f64,
    settle_frames: usize,
    measure_frames: usize,
) -> f64 {
    let sr = proc.sample_rate_hz();
    let mut phase: f64 = 0.0;
    let inc = TAU * freq_hz / sr;
    let mut idx = 0;
    while idx < settle_frames {
        let s = phase.sin();
        let _ = proc.process_sample(0, s as f32);
        phase += inc;
        idx += 1;
    }
    let mut sum_sq = 0.0;
    let mut count = 0;
    while count < measure_frames {
        let s = phase.sin();
        let y = sample_or_zero(proc.process_sample(0, s as f32));
        let yf = f64::from(y);
        sum_sq += yf * yf;
        phase += inc;
        count += 1;
    }
    (sum_sq / (measure_frames as f64)).sqrt()
}

fn biquad_mag_at_hz(c: BiquadCoeffs, freq_hz: f64, sr_hz: f64) -> f64 {
    let w = TAU * freq_hz / sr_hz;
    let (s1, c1) = sin_cos_f64(w);
    let (s2, c2) = sin_cos_f64(2.0 * w);
    let num_re = c.b0 + c.b1 * c1 + c.b2 * c2;
    let num_im = -(c.b1 * s1 + c.b2 * s2);
    let den_re = 1.0 + c.a1 * c1 + c.a2 * c2;
    let den_im = -(c.a1 * s1 + c.a2 * s2);
    let num_sq = num_re * num_re + num_im * num_im;
    let den_sq = den_re * den_re + den_im * den_im;
    (num_sq / den_sq).sqrt()
}

#[test]
fn pure_core_math_accuracy() {
    let exact_exp = (-0.375_f64).exp();
    let got_exp = exp_neg_f64(0.375);
    assert!((exact_exp - got_exp).abs() < 1.0e-14);

    let angles = [0.0005, 0.01, 0.25, 1.0, 2.2, 4.7];
    let mut i = 0;
    while i < angles.len() {
        let a = angles[i];
        let (s, c) = sin_cos_f64(a);
        assert!((s - a.sin()).abs() < 1.0e-14);
        assert!((c - a.cos()).abs() < 1.0e-14);
        i += 1;
    }
}

#[test]
fn validation_rejects_invalid_configs_with_chinese_messages() {
    let cases = [
        (
            FilterConfig::new(0.0, FilterMode::DcBlocker, 20.0, 5.0, 2, true),
            FilterError::InvalidSampleRate,
        ),
        (
            FilterConfig::new(48_000.0, FilterMode::SubsonicHighpass, 9.5, 5.0, 2, true),
            FilterError::InvalidCutoffHz,
        ),
        (
            FilterConfig::new(48_000.0, FilterMode::SubsonicHighpass, 30.5, 5.0, 2, true),
            FilterError::InvalidCutoffHz,
        ),
        (
            FilterConfig::new(48_000.0, FilterMode::DcBlocker, 20.0, -1.0, 2, true),
            FilterError::InvalidSmoothingMs,
        ),
        (
            FilterConfig::new(48_000.0, FilterMode::DcBlocker, 20.0, 5.0, 0, true),
            FilterError::InvalidChannels,
        ),
        (
            FilterConfig::new(48_000.0, FilterMode::DcBlocker, 20.0, 5.0, 17, true),
            FilterError::InvalidChannels,
        ),
    ];

    let mut i = 0;
    while i < cases.len() {
        let (cfg, target_err) = cases[i];
        let err = DcBlockerSubsonicHighpass::new(cfg).err();
        assert_eq!(err, Some(target_err));
        let text = target_err.to_string();
        assert!(text.chars().any(|ch| ch >= '\u{4e00}' && ch <= '\u{9fff}'));
        i += 1;
    }
}

#[test]
fn dc_blocker_eliminates_constant_offset_and_preserves_passband() {
    let mut proc = match DcBlockerSubsonicHighpass::new(default_config(FilterMode::DcBlocker)) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let mut i = 0;
    let mut last = 1.0_f32;
    while i < 48_000 {
        last = sample_or_zero(proc.process_sample(0, 0.75));
        i += 1;
    }
    assert!(last.abs() < 1.0e-5);

    proc.reset();
    let rms_1khz = measure_sine_rms(&mut proc, 1_000.0, 4_800, 4_800);
    let unity_rms = 0.5_f64.sqrt();
    let db = 20.0 * (rms_1khz / unity_rms).log10();
    assert!(db.abs() < 0.05);
}

#[test]
fn subsonic_butterworth_response_matches_theoretical_curve() {
    let sr = 48_000.0;
    let fc = 20.0;
    let coeffs = compute_subsonic_butterworth_coeffs(sr, fc);

    let dc_mag = biquad_mag_at_hz(coeffs, 0.0, sr);
    assert!(dc_mag < 1.0e-12);

    let fc_mag = biquad_mag_at_hz(coeffs, fc, sr);
    let fc_db = 20.0 * fc_mag.log10();
    assert!((fc_db + 3.0103).abs() < 0.05);

    let oct_below_mag = biquad_mag_at_hz(coeffs, 10.0, sr);
    let oct_below_db = 20.0 * oct_below_mag.log10();
    assert!((oct_below_db + 12.30).abs() < 0.25);

    let pass_mag = biquad_mag_at_hz(coeffs, 1_000.0, sr);
    let pass_db = 20.0 * pass_mag.log10();
    assert!(pass_db.abs() < 0.01);

    let mut proc = match DcBlockerSubsonicHighpass::new(FilterConfig::new(
        sr,
        FilterMode::SubsonicHighpass,
        fc,
        0.0,
        1,
        true,
    )) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let rms_fc = measure_sine_rms(&mut proc, fc, 24_000, 24_000);
    let unity_rms = 0.5_f64.sqrt();
    let measured_db = 20.0 * (rms_fc / unity_rms).log10();
    assert!((measured_db + 3.01).abs() < 0.15);
}

#[test]
fn multi_channel_states_are_independent_interleaved_and_planar() {
    let mut proc_interleaved =
        match DcBlockerSubsonicHighpass::new(default_config(FilterMode::DcBlocker)) {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
    let mut proc_planar =
        match DcBlockerSubsonicHighpass::new(default_config(FilterMode::DcBlocker)) {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };

    let mut interleaved = [0.5_f32, 0.0, 0.5, 0.0, 0.5, 0.0, 0.5, 0.0];
    assert_eq!(
        proc_interleaved.process_interleaved(&mut interleaved),
        Ok(())
    );
    assert!(interleaved[1].abs() == 0.0);
    assert!(interleaved[3].abs() == 0.0);
    assert!(interleaved[0] > 0.4);

    let mut ch0 = [0.5_f32, 0.5, 0.5, 0.5];
    let mut ch1 = [0.0_f32, 0.0, 0.0, 0.0];
    let mut planar: [&mut [f32]; 2] = [&mut ch0, &mut ch1];
    assert_eq!(proc_planar.process_planar(&mut planar), Ok(()));

    let mut i = 0;
    while i < 4 {
        assert!((interleaved[i * 2] - planar[0][i]).abs() < 1.0e-7);
        assert!((interleaved[i * 2 + 1] - planar[1][i]).abs() < 1.0e-7);
        i += 1;
    }

    let mut bad = [0.0_f32; 3];
    assert_eq!(
        proc_interleaved.process_interleaved(&mut bad),
        Err(FilterError::BufferLengthMismatch)
    );
}

#[test]
fn non_finite_and_subnormal_values_are_suppressed() {
    let mut proc =
        match DcBlockerSubsonicHighpass::new(default_config(FilterMode::SubsonicHighpass)) {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };

    let y_nan = sample_or_zero(proc.process_sample(0, f32::NAN));
    let y_inf = sample_or_zero(proc.process_sample(0, f32::INFINITY));
    let y_ninf = sample_or_zero(proc.process_sample(0, f32::NEG_INFINITY));
    assert_eq!(y_nan, 0.0);
    assert_eq!(y_inf, 0.0);
    assert_eq!(y_ninf, 0.0);
    assert!(proc.sanitized_event_count() >= 3);

    let mut subnormal_block = [1.0e-30_f64, -5.0e-28_f64, 1.0e-320_f64, 0.0];
    assert_eq!(proc.process_block_f64(1, &mut subnormal_block), Ok(()));
    let mut i = 0;
    while i < subnormal_block.len() {
        assert!(subnormal_block[i].is_finite());
        assert_eq!(subnormal_block[i], 0.0);
        i += 1;
    }
}

#[test]
fn smooth_parameter_and_mode_switching_converges_without_clicks() {
    let cfg = FilterConfig::new(48_000.0, FilterMode::DcBlocker, 12.0, 20.0, 1, true);
    let mut proc = match DcBlockerSubsonicHighpass::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let _ = proc.process_sample(0, 0.25);
    assert_eq!(proc.set_cutoff_hz(28.0), Ok(()));
    proc.set_mode(FilterMode::SubsonicHighpass);
    assert!(!proc.is_settled());

    let mut prev = sample_or_zero(proc.process_sample(0, 0.25));
    let mut max_step = 0.0_f32;
    let mut i = 0;
    while i < 32_000 {
        let cur = sample_or_zero(proc.process_sample(0, 0.25));
        let step = (cur - prev).abs();
        if step > max_step {
            max_step = step;
        }
        prev = cur;
        i += 1;
    }
    assert!(max_step < 0.05);
    assert!(proc.is_settled());

    proc.set_enabled(false);
    assert!(!proc.is_settled());
    let mut j = 0;
    let mut bypass_out = 0.0_f32;
    while j < 32_000 {
        bypass_out = sample_or_zero(proc.process_sample(0, 0.5));
        j += 1;
    }
    assert!(proc.is_settled());
    assert!((bypass_out - 0.5).abs() < 1.0e-5);
}

#[test]
fn dc_blocker_pole_tracks_cutoff_and_sample_rate() {
    let p_10 = compute_dc_blocker_pole(48_000.0, 10.0);
    let p_30 = compute_dc_blocker_pole(48_000.0, 30.0);
    let p_96k = compute_dc_blocker_pole(96_000.0, 10.0);
    assert!(p_10 > p_30);
    assert!(p_96k > p_10);
    assert!(p_10 < 1.0);
    assert!(p_30 > 0.99);
}
