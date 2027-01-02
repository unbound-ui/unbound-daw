use super::*;

#[test]
fn presets_and_validation_work_with_chinese_errors() {
    let models = [
        TriodeModel::Model12ax7,
        TriodeModel::Model12au7,
        TriodeModel::Model6sn7,
        TriodeModel::ModelEcc88,
    ];
    for model in models {
        let cfg = TriodeConfig::preset(model, 48_000.0);
        assert!(cfg.validate().is_ok());
        assert!(!model.label_zh().is_empty());
        assert!(AsymmetricBiasTriodeDsp::new(cfg).is_ok());
    }

    let mut bad = TriodeConfig::preset(TriodeModel::Model12ax7, 48_000.0);
    bad.sample_rate = 4_000.0;
    assert_eq!(bad.validate(), Err(TriodeError::InvalidSampleRate));
    assert!(
        TriodeError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    bad = TriodeConfig::preset(TriodeModel::Model12ax7, 48_000.0);
    bad.dc_bias = 0.99;
    assert_eq!(bad.validate(), Err(TriodeError::InvalidBias));
    assert!(TriodeError::InvalidBias.message_zh().contains("偏置"));

    bad = TriodeConfig::preset(TriodeModel::Model12ax7, 48_000.0);
    bad.asymmetry = -0.95;
    assert_eq!(bad.validate(), Err(TriodeError::InvalidAsymmetry));

    bad = TriodeConfig::preset(TriodeModel::Model12ax7, 48_000.0);
    bad.mix = f64::NAN;
    assert_eq!(bad.validate(), Err(TriodeError::NonFiniteParameter));
    assert!(
        TriodeError::NonFiniteParameter
            .message_zh()
            .contains("非有限")
    );

    bad = TriodeConfig::preset(TriodeModel::Model12ax7, 48_000.0);
    bad.miller_cutoff_hz = 25_000.0;
    assert_eq!(bad.validate(), Err(TriodeError::InvalidMillerCutoff));
}

#[test]
fn asymmetric_dc_bias_boosts_even_harmonics() {
    let mut sym_cfg = TriodeConfig::preset(TriodeModel::Model12ax7, 48_000.0);
    sym_cfg.dc_bias = 0.0;
    sym_cfg.asymmetry = 0.0;
    sym_cfg.cathode_drift = 0.0;
    sym_cfg.operating_class = OperatingClass::ClassA;
    sym_cfg.drive_db = 9.0;
    sym_cfg.antialias = AntialiasMode::Direct;

    let mut asym_cfg = sym_cfg;
    asym_cfg.dc_bias = 0.42;
    asym_cfg.asymmetry = 0.45;
    asym_cfg.cathode_drift = 0.25;

    let sym_dsp = match AsymmetricBiasTriodeDsp::new(sym_cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let asym_dsp = match AsymmetricBiasTriodeDsp::new(asym_cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };

    let sym_report = match sym_dsp.analyze_harmonic_profile(1_000.0, 0.5, 4_800, 4_800) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    let asym_report = match asym_dsp.analyze_harmonic_profile(1_000.0, 0.5, 4_800, 4_800) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };

    assert!(asym_report.h2_db > sym_report.h2_db + 3.0);
    assert!(asym_report.thd_percent > 1.0);
    assert!(asym_report.dc_offset.abs() < 0.02);
}

#[test]
fn dc_blocker_removes_quiescent_and_signal_dc_offset() {
    let mut cfg = TriodeConfig::preset(TriodeModel::Model6sn7, 48_000.0);
    cfg.dc_bias = 0.55;
    cfg.asymmetry = 0.40;
    cfg.enable_dc_blocker = true;
    cfg.dc_blocker_hz = 20.0;
    cfg.antialias = AntialiasMode::Direct;

    let mut dsp = match AsymmetricBiasTriodeDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let mut sum = 0.0;
    let total = 24_000;
    let measure_start = 19_200;
    let mut i = 0;
    while i < total {
        let x = 0.45 * math::sin(math::two_pi() * 250.0 * (i as f64) / 48_000.0);
        let y = match dsp.process_sample(0, x) {
            Ok(v) => v,
            Err(_) => return assert!(false),
        };
        assert!(y.is_finite());
        if i >= measure_start {
            sum += y;
        }
        i += 1;
    }
    let mean = sum / ((total - measure_start) as f64);
    assert!(mean.abs() < 0.01);
}

#[test]
fn all_antialias_modes_produce_finite_continuous_output() {
    let modes = [
        AntialiasMode::Direct,
        AntialiasMode::Adaa1,
        AntialiasMode::Oversampled2x,
        AntialiasMode::Oversampled4x,
    ];
    for mode in modes {
        let mut cfg = TriodeConfig::preset(TriodeModel::Model12au7, 48_000.0);
        cfg.antialias = mode;
        cfg.drive_db = 12.0;
        let mut dsp = match AsymmetricBiasTriodeDsp::new(cfg) {
            Ok(d) => d,
            Err(_) => return assert!(false),
        };
        let mut peak = 0.0_f64;
        let mut i = 0;
        while i < 2_048 {
            let x = if i % 256 == 0 {
                0.0
            } else {
                0.6 * math::sin(math::two_pi() * 880.0 * (i as f64) / 48_000.0)
            };
            let y = match dsp.process_sample(0, x) {
                Ok(v) => v,
                Err(_) => return assert!(false),
            };
            assert!(y.is_finite());
            if y.abs() > peak {
                peak = y.abs();
            }
            i += 1;
        }
        assert!(peak > 0.05);
        assert!(peak < 4.0);
    }
}

#[test]
fn stereo_and_interleaved_channels_remain_independent() {
    let cfg = TriodeConfig::preset(TriodeModel::ModelEcc88, 48_000.0);
    let mut dsp = match AsymmetricBiasTriodeDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let mut left = [0.25_f64; 128];
    let mut right = [0.0_f64; 128];
    assert!(dsp.process_stereo(&mut left, &mut right).is_ok());
    let right_energy: f64 = right.iter().map(|v| v * v).sum();
    let left_energy: f64 = left.iter().map(|v| v * v).sum();
    assert!(left_energy > 0.1);
    assert!(right_energy < 1.0e-12);

    let mut short_right = [0.0_f64; 64];
    assert_eq!(
        dsp.process_stereo(&mut left, &mut short_right),
        Err(TriodeError::InvalidBlockLayout)
    );

    let mut interleaved = [0.0_f64; 12];
    interleaved[0] = 0.4;
    interleaved[3] = -0.3;
    assert!(dsp.process_interleaved(&mut interleaved, 3).is_ok());
    assert_eq!(
        dsp.process_interleaved(&mut interleaved, 5),
        Err(TriodeError::InvalidBlockLayout)
    );
    assert_eq!(
        dsp.process_interleaved(&mut interleaved, 0),
        Err(TriodeError::InvalidChannelCount)
    );
}

#[test]
fn plate_sag_and_cathode_drift_track_high_drive_transients() {
    let mut cfg = TriodeConfig::preset(TriodeModel::Model12ax7, 48_000.0);
    cfg.operating_class = OperatingClass::StarvedPlate;
    cfg.plate_sag = 0.75;
    cfg.cathode_drift = 0.80;
    cfg.drive_db = 18.0;
    let mut dsp = match AsymmetricBiasTriodeDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let mut i = 0;
    while i < 4_096 {
        let x = 0.8 * math::sin(math::two_pi() * 120.0 * (i as f64) / 48_000.0);
        let _ = dsp.process_sample(0, x);
        i += 1;
    }
    let tel = dsp.telemetry();
    assert!(tel.min_plate_headroom < 0.75);
    assert!(tel.max_cathode_shift > 0.05);
    assert!(tel.saturated_samples > 100);
    assert_eq!(tel.processed_samples, 4_096);
}

#[test]
fn sanitizes_non_finite_and_denormal_inputs() {
    let cfg = TriodeConfig::preset(TriodeModel::Model12ax7, 48_000.0);
    let mut dsp = match AsymmetricBiasTriodeDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let bad_inputs = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1.0e-308];
    for x in bad_inputs {
        let y = match dsp.process_sample(0, x) {
            Ok(v) => v,
            Err(_) => return assert!(false),
        };
        assert!(y.is_finite());
    }
    let tel = dsp.telemetry();
    assert_eq!(tel.sanitized_samples, 3);
}

#[test]
fn determinism_and_fnv1a_checksum_match_after_reset() {
    let cfg = TriodeConfig::preset(TriodeModel::Model6sn7, 44_100.0);
    let mut dsp = match AsymmetricBiasTriodeDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let mut out1 = [0.0_f64; 256];
    let mut out2 = [0.0_f64; 256];
    let mut i = 0;
    while i < 256 {
        let x = 0.5 * math::sin(math::two_pi() * 440.0 * (i as f64) / 44_100.0);
        out1[i] = match dsp.process_sample(0, x) {
            Ok(v) => v,
            Err(_) => return assert!(false),
        };
        i += 1;
    }
    let hash1 = dsp.compute_state_checksum();
    dsp.reset();
    let mut j = 0;
    while j < 256 {
        let x = 0.5 * math::sin(math::two_pi() * 440.0 * (j as f64) / 44_100.0);
        out2[j] = match dsp.process_sample(0, x) {
            Ok(v) => v,
            Err(_) => return assert!(false),
        };
        j += 1;
    }
    let hash2 = dsp.compute_state_checksum();
    assert_eq!(hash1, hash2);
    assert_eq!(out1, out2);
}

#[test]
fn set_config_updates_parameters_and_rejects_invalid_state() {
    let cfg = TriodeConfig::preset(TriodeModel::Model12au7, 48_000.0);
    let mut dsp = match AsymmetricBiasTriodeDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let mut bad = cfg;
    bad.output_gain_db = 48.0;
    assert_eq!(dsp.set_config(bad), Err(TriodeError::InvalidOutputGain));
    assert_eq!(dsp.config().output_gain_db, cfg.output_gain_db);

    let mut next = cfg;
    next.drive_db = 14.0;
    next.dc_bias = -0.35;
    next.antialias = AntialiasMode::Adaa1;
    assert!(dsp.set_config(next).is_ok());
    assert_eq!(dsp.config().drive_db, 14.0);
    assert_eq!(dsp.config().dc_bias, -0.35);
    assert_eq!(
        dsp.process_sample(MAX_CHANNELS, 0.0),
        Err(TriodeError::InvalidChannelCount)
    );
}
