use super::*;

#[test]
fn default_config_and_presets_validate() {
    let defaults = TriodeWaveshaperConfig::default();
    assert!(defaults.validate().is_ok());
    assert!(
        TriodeWaveshaperConfig::warm_mastering(48_000.0)
            .validate()
            .is_ok()
    );
    assert!(
        TriodeWaveshaperConfig::vocal_presence(96_000.0)
            .validate()
            .is_ok()
    );
    assert!(
        TriodeWaveshaperConfig::aggressive_drive(44_100.0)
            .validate()
            .is_ok()
    );
}

#[test]
fn invalid_parameters_return_chinese_errors() {
    let mut cfg = TriodeWaveshaperConfig::default();
    cfg.sample_rate = 1_000.0;
    let err = TriodeWaveshaperBiasDriftProcessor::new(cfg).err();
    assert_eq!(err, Some(TriodeDspError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.message().contains("采样率"));
    }

    let mut cfg2 = TriodeWaveshaperConfig::default();
    cfg2.drive_db = 99.0;
    assert_eq!(cfg2.validate(), Err(TriodeDspError::InvalidDriveDb));

    let mut cfg3 = TriodeWaveshaperConfig::default();
    cfg3.mix = f64::NAN;
    assert_eq!(cfg3.validate(), Err(TriodeDspError::NonFiniteParameter));

    let mut cfg4 = TriodeWaveshaperConfig::default();
    cfg4.dc_block_hz = 250.0;
    assert_eq!(cfg4.validate(), Err(TriodeDspError::InvalidDcBlockHz));

    let mut cfg5 = TriodeWaveshaperConfig::default();
    cfg5.miller_cutoff_hz = 100.0;
    assert_eq!(cfg5.validate(), Err(TriodeDspError::InvalidMillerCutoffHz));
}

#[test]
fn zero_input_stays_silent_and_finite() {
    let Ok(mut proc) = TriodeWaveshaperBiasDriftProcessor::new(TriodeWaveshaperConfig::default())
    else {
        return;
    };
    let mut i = 0;
    while i < 512 {
        let out = proc.process_sample_mono(0.0);
        assert!(out.is_finite());
        assert!(abs_f64(out) < 1.0e-12);
        i += 1;
    }
}

#[test]
fn triode_curve_exhibits_asymmetry_and_even_harmonics() {
    let cfg = TriodeWaveshaperConfig {
        drive_db: 12.0,
        asymmetry: 0.35,
        grid_bias: -0.15,
        model: TriodeModel::Triode12Ax7,
        ..TriodeWaveshaperConfig::default()
    };
    let Ok(proc) = TriodeWaveshaperBiasDriftProcessor::new(cfg) else {
        return;
    };
    let (even_proxy, odd_proxy) = proc.harmonic_asymmetry_probe(0.6);
    assert!(even_proxy > 0.005);
    assert!(odd_proxy > 0.05);
}

#[test]
fn bias_drift_shifts_under_sustained_signal() {
    let cfg = TriodeWaveshaperConfig {
        drift_mode: BiasDriftMode::CathodeSelfBias,
        bias_drift_depth: 0.8,
        drive_db: 14.0,
        cathode_attack_ms: 1.0,
        ..TriodeWaveshaperConfig::default()
    };
    let Ok(mut proc) = TriodeWaveshaperBiasDriftProcessor::new(cfg) else {
        return;
    };
    let mut i = 0;
    while i < 1_024 {
        let s = sin_f64((i as f64) * TAU * 440.0 / 48_000.0) * 0.75;
        let out = proc.process_sample_mono(s);
        assert!(out.is_finite());
        i += 1;
    }
    let tel = proc.telemetry();
    assert!(tel.bias_shift_last < cfg.grid_bias);
    assert!(tel.processed_frames == 1_024);
    assert!(tel.peak_in > 0.7);
}

#[test]
fn stereo_link_and_buffer_apis_work() {
    let cfg = TriodeWaveshaperConfig {
        stereo_link: 1.0,
        oversampling: OversamplingRatio::X2,
        ..TriodeWaveshaperConfig::default()
    };
    let Ok(mut proc) = TriodeWaveshaperBiasDriftProcessor::new(cfg) else {
        return;
    };
    let l_in = [0.2, 0.5, -0.3, 0.4];
    let r_in = [0.0, 0.0, 0.0, 0.0];
    let mut l_out = [0.0; 4];
    let mut r_out = [0.0; 4];
    assert_eq!(
        proc.process_buffer_stereo(&l_in, &r_in, &mut l_out, &mut r_out),
        Ok(4)
    );
    assert!(abs_f64(l_out[1]) > 0.01);
    assert!(abs_f64(r_out[1]) < 1.0e-12);

    let l_f32 = [0.1_f32, -0.2_f32];
    let r_f32 = [0.1_f32, -0.2_f32];
    let mut lo_f32 = [0.0_f32; 2];
    let mut ro_f32 = [0.0_f32; 2];
    assert_eq!(
        proc.process_buffer_f32_stereo(&l_f32, &r_f32, &mut lo_f32, &mut ro_f32),
        Ok(2)
    );

    let interleaved_in = [0.1, -0.1, 0.2, -0.2];
    let mut interleaved_out = [0.0; 4];
    assert_eq!(
        proc.process_interleaved_stereo(&interleaved_in, &mut interleaved_out),
        Ok(2)
    );
    assert_eq!(
        proc.process_interleaved_stereo(&[0.1, 0.2, 0.3], &mut [0.0; 3]),
        Err(TriodeDspError::OddInterleavedLength)
    );
}

#[test]
fn non_finite_input_is_sanitized() {
    let Ok(mut proc) = TriodeWaveshaperBiasDriftProcessor::new(TriodeWaveshaperConfig::default())
    else {
        return;
    };
    let a = proc.process_sample_mono(f64::NAN);
    let b = proc.process_sample_mono(f64::INFINITY);
    let c = proc.process_sample_mono(f64::NEG_INFINITY);
    assert!(a.is_finite());
    assert!(b.is_finite());
    assert!(c.is_finite());
}

#[test]
fn all_models_and_oversampling_ratios_run_cleanly() {
    let models = [
        TriodeModel::Triode12Ax7,
        TriodeModel::Triode12Au7,
        TriodeModel::Triode6Sn7,
        TriodeModel::TriodeEf86,
    ];
    let ratios = [
        OversamplingRatio::X1,
        OversamplingRatio::X2,
        OversamplingRatio::X4,
        OversamplingRatio::X8,
    ];
    for model in models {
        for os in ratios {
            let cfg = TriodeWaveshaperConfig {
                model,
                oversampling: os,
                drift_mode: BiasDriftMode::Hybrid,
                drive_db: 10.0,
                ..TriodeWaveshaperConfig::default()
            };
            let Ok(mut proc) = TriodeWaveshaperBiasDriftProcessor::new(cfg) else {
                return;
            };
            let input = [0.0, 0.25, 0.6, -0.45, 0.3, -0.2, 0.0, 0.1];
            let mut output = [0.0; 8];
            assert_eq!(proc.process_buffer_mono(&input, &mut output), Ok(8));
            for sample in output {
                assert!(sample.is_finite());
            }
        }
    }
}

#[test]
fn static_drift_mode_keeps_bias_fixed() {
    let cfg = TriodeWaveshaperConfig {
        drift_mode: BiasDriftMode::Static,
        grid_bias: -0.18,
        bias_drift_depth: 1.0,
        thermal_depth: 1.0,
        ..TriodeWaveshaperConfig::default()
    };
    let Ok(mut proc) = TriodeWaveshaperBiasDriftProcessor::new(cfg) else {
        return;
    };
    let mut i = 0;
    while i < 256 {
        let _ = proc.process_sample_mono(0.8);
        i += 1;
    }
    assert!(abs_f64(proc.telemetry().bias_shift_last - (-0.18)) < 1.0e-12);
}

#[test]
fn reset_clears_state_and_telemetry() {
    let Ok(mut proc) = TriodeWaveshaperBiasDriftProcessor::new(TriodeWaveshaperConfig::default())
    else {
        return;
    };
    let _ = proc.process_sample_stereo(0.9, -0.8);
    assert!(proc.telemetry().processed_frames > 0);
    proc.reset();
    let tel = proc.telemetry();
    assert_eq!(tel.processed_frames, 0);
    assert_eq!(tel.peak_in, 0.0);
    assert_eq!(tel.peak_out, 0.0);
}
