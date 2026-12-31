use super::*;

fn approx_sin(phase_rad: f32) -> f32 {
    let two_pi = 2.0 * PI_F32;
    let mut x = phase_rad % two_pi;
    if x > PI_F32 {
        x -= two_pi;
    } else if x < -PI_F32 {
        x += two_pi;
    }
    let y = (4.0 / PI_F32) * x - (4.0 / (PI_F32 * PI_F32)) * x * x.abs();
    0.225 * (y * y.abs() - y) + y
}

fn approx_cos(phase_rad: f32) -> f32 {
    approx_sin(phase_rad + 0.5 * PI_F32)
}

fn dft_harmonic_mag(samples: &[f32], sample_rate: f32, freq_hz: f32) -> f32 {
    let mut re = 0.0_f32;
    let mut im = 0.0_f32;
    let n = samples.len() as f32;
    let omega = 2.0 * PI_F32 * freq_hz / sample_rate;
    for (idx, &s) in samples.iter().enumerate() {
        let p = omega * (idx as f32);
        re += s * approx_cos(p);
        im -= s * approx_sin(p);
    }
    let mag2 = re * re + im * im;
    sqrt_f32(mag2) * (2.0 / n)
}

fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = x.max(1.0);
    for _ in 0..10 {
        g = 0.5 * (g + x / g);
    }
    g
}

#[test]
fn config_validation_accepts_default_and_rejects_invalid() {
    let cfg = TriodePreampConfig::default();
    assert!(cfg.validate().is_ok());

    let mut bad = cfg;
    bad.sample_rate_hz = 1_000.0;
    assert_eq!(bad.validate(), Err(TriodePreampError::InvalidSampleRate));

    let mut bad_os = cfg;
    bad_os.oversample_factor = 3;
    assert_eq!(
        bad_os.validate(),
        Err(TriodePreampError::InvalidOversampleFactor)
    );

    let mut bad_drive = cfg;
    bad_drive.drive_db = f32::NAN;
    assert_eq!(bad_drive.validate(), Err(TriodePreampError::InvalidDriveDb));

    let mut bad_bias = cfg;
    bad_bias.bias_offset = 1.5;
    assert_eq!(
        bad_bias.validate(),
        Err(TriodePreampError::InvalidBiasOffset)
    );

    let mut bad_asym = cfg;
    bad_asym.asymmetry = -0.1;
    assert_eq!(
        bad_asym.validate(),
        Err(TriodePreampError::InvalidAsymmetry)
    );

    let mut bad_h2 = cfg;
    bad_h2.second_harmonic_amount = 1.2;
    assert_eq!(
        bad_h2.validate(),
        Err(TriodePreampError::InvalidSecondHarmonic)
    );

    let mut bad_dc = cfg;
    bad_dc.dc_block_hz = 0.5;
    assert_eq!(bad_dc.validate(), Err(TriodePreampError::InvalidDcBlockHz));

    let mut bad_miller = cfg;
    bad_miller.miller_cutoff_hz = 500.0;
    assert_eq!(
        bad_miller.validate(),
        Err(TriodePreampError::InvalidMillerCutoffHz)
    );

    let mut bad_mix = cfg;
    bad_mix.mix = 1.1;
    assert_eq!(bad_mix.validate(), Err(TriodePreampError::InvalidDryWetMix));
}

#[test]
fn error_messages_and_model_labels_are_chinese() {
    let errors = [
        TriodePreampError::InvalidSampleRate,
        TriodePreampError::InvalidDriveDb,
        TriodePreampError::InvalidBiasOffset,
        TriodePreampError::InvalidAsymmetry,
        TriodePreampError::InvalidSecondHarmonic,
        TriodePreampError::InvalidCathodeSag,
        TriodePreampError::InvalidMillerCutoffHz,
        TriodePreampError::InvalidDcBlockHz,
        TriodePreampError::InvalidOutputTrimDb,
        TriodePreampError::InvalidDryWetMix,
        TriodePreampError::InvalidOversampleFactor,
        TriodePreampError::InvalidChannelLink,
        TriodePreampError::BufferLengthMismatch,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }

    let models = [
        TriodeModel::Ecc83,
        TriodeModel::Ecc82,
        TriodeModel::Triode6Sn7,
        TriodeModel::Ef86Triode,
    ];
    for model in models {
        let label = model.label_zh();
        assert!(
            label
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
}

#[test]
fn static_transfer_curve_is_zero_at_origin_and_asymmetric() {
    let cfg = TriodePreampConfig {
        drive_db: 12.0,
        bias_offset: 0.25,
        asymmetry: 0.75,
        second_harmonic_amount: 0.4,
        ..TriodePreampConfig::default()
    };
    let dsp = TriodePreampDsp::new(cfg).ok();
    assert!(dsp.is_some());
    if let Some(dsp) = dsp {
        let zero = dsp.transfer_curve_point(0.0);
        assert!(zero.abs() < 1.0e-5);

        let pos = dsp.transfer_curve_point(0.6);
        let neg = dsp.transfer_curve_point(-0.6);
        assert!(pos.is_finite() && neg.is_finite());
        assert!(pos > 0.0 && neg < 0.0);
        assert!((pos.abs() - neg.abs()).abs() > 0.02);
    }
}

#[test]
fn second_harmonic_increases_with_bias_and_h2_amount() {
    let sr = 48_000.0;
    let freq = 1_000.0;
    let len = 960;

    let sym_cfg = TriodePreampConfig {
        sample_rate_hz: sr,
        drive_db: 10.0,
        bias_offset: 0.0,
        asymmetry: 0.0,
        second_harmonic_amount: 0.0,
        cathode_sag: 0.0,
        oversample_factor: 4,
        ..TriodePreampConfig::default()
    };
    let warm_cfg = TriodePreampConfig {
        bias_offset: 0.35,
        asymmetry: 0.7,
        second_harmonic_amount: 0.65,
        ..sym_cfg
    };

    let mut sym_dsp = match TriodePreampDsp::new(sym_cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut warm_dsp = match TriodePreampDsp::new(warm_cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut sym_buf = [0.0_f32; 960];
    let mut warm_buf = [0.0_f32; 960];
    for i in 0..len {
        let s = 0.55 * approx_sin(2.0 * PI_F32 * freq * (i as f32) / sr);
        sym_buf[i] = sym_dsp.process_sample(s);
        warm_buf[i] = warm_dsp.process_sample(s);
    }

    let sym_h2 = dft_harmonic_mag(&sym_buf[240..], sr, 2.0 * freq);
    let warm_h2 = dft_harmonic_mag(&warm_buf[240..], sr, 2.0 * freq);
    assert!(warm_h2 > sym_h2 * 3.0 + 0.01);
}

#[test]
fn non_finite_inputs_are_sanitized_and_bypass_passes_clean() {
    let mut dsp = match TriodePreampDsp::with_sample_rate(48_000.0) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let out_nan = dsp.process_sample(f32::NAN);
    let out_inf = dsp.process_sample(f32::INFINITY);
    assert!(out_nan.is_finite());
    assert!(out_inf.is_finite());
    assert_eq!(dsp.telemetry().non_finite_sanitized, 2);

    let bypass_cfg = TriodePreampConfig {
        bypass: true,
        ..TriodePreampConfig::default()
    };
    assert!(dsp.set_config(bypass_cfg).is_ok());
    let passed = dsp.process_sample(0.42);
    assert!((passed - 0.42).abs() < 1.0e-6);
}

#[test]
fn dc_blocker_attenuates_sustained_offset_and_reset_clears_state() {
    let cfg = TriodePreampConfig {
        sample_rate_hz: 48_000.0,
        dc_block_hz: 30.0,
        oversample_factor: 1,
        ..TriodePreampConfig::default()
    };
    let mut dsp = match TriodePreampDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut last = 0.0_f32;
    for _ in 0..4000 {
        last = dsp.process_sample(0.5);
    }
    assert!(last.abs() < 0.02);
    assert!(dsp.telemetry().processed_samples == 4000);

    dsp.reset();
    let tel = dsp.telemetry();
    assert_eq!(tel.processed_samples, 0);
    assert_eq!(tel.input_peak, 0.0);
    assert_eq!(tel.output_peak, 0.0);
}

#[test]
fn stereo_wrapper_processes_matching_buffers_and_rejects_mismatch() {
    let cfg = TriodePreampConfig::default();
    let mut stereo = match StereoTriodePreampDsp::new(cfg, 0.5) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut left = [0.2_f32, 0.5, -0.3, 0.1];
    let mut right = [0.1_f32, -0.4, 0.6, -0.2];
    assert!(
        stereo
            .process_stereo_in_place(&mut left, &mut right)
            .is_ok()
    );
    assert!(left.iter().all(|v| v.is_finite()));
    assert!(right.iter().all(|v| v.is_finite()));
    assert_eq!(stereo.telemetry_left().processed_samples, 4);
    assert_eq!(stereo.telemetry_right().processed_samples, 4);

    let mut short = [0.1_f32, 0.2];
    assert_eq!(
        stereo.process_stereo_in_place(&mut left, &mut short),
        Err(TriodePreampError::BufferLengthMismatch)
    );
}
