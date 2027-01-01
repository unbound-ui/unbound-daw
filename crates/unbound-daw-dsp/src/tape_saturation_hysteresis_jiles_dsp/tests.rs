use super::{
    BiasModWaveform, IntegratorMode, TapeFormulation, TapeHysteresisConfig, TapeHysteresisError,
    TapeHysteresisProcessor, TapePreset, TapeSpeedPreset,
};

#[test]
fn config_validation_returns_chinese_errors() {
    let err_sr = TapeHysteresisConfig::default_with_sample_rate(1_000.0);
    assert_eq!(err_sr, Err(TapeHysteresisError::InvalidSampleRate));
    if let Err(e) = err_sr {
        assert!(!e.message_zh().is_empty());
        assert!(e.message_zh().contains("采样率"));
    }

    let mut cfg = match TapeHysteresisConfig::default_with_sample_rate(48_000.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    cfg.wet_mix = 1.5;
    assert_eq!(cfg.validate(), Err(TapeHysteresisError::InvalidWetMix));

    cfg.wet_mix = 0.5;
    cfg.substeps = 0;
    assert_eq!(cfg.validate(), Err(TapeHysteresisError::InvalidSubsteps));

    cfg.substeps = 2;
    cfg.bias_mod_rate_hz = 100.0;
    assert_eq!(
        cfg.validate(),
        Err(TapeHysteresisError::InvalidBiasModRateHz)
    );

    cfg.bias_mod_rate_hz = 2.0;
    cfg.head_corner_freq_hz = 23_900.0;
    assert_eq!(
        cfg.validate(),
        Err(TapeHysteresisError::InvalidHeadCornerFreqHz)
    );
}

#[test]
fn enums_expose_chinese_labels() {
    assert!(TapeSpeedPreset::Ips15.label_zh().contains("录音室"));
    assert!(
        TapeFormulation::StudioMasterHalfInch
            .label_zh()
            .contains("母带")
    );
    assert!(IntegratorMode::RungeKutta4.label_zh().contains("龙格"));
    assert!(BiasModWaveform::Triangle.label_zh().contains("三角"));
    assert!(TapePreset::LoFiCassette.label_zh().contains("卡带"));
}

#[test]
fn presets_validate_and_process_finite_audio() {
    let presets = [
        TapePreset::WarmMixBus,
        TapePreset::AggressiveDrumTape,
        TapePreset::CleanMaster15Ips,
        TapePreset::LoFiCassette,
        TapePreset::PunchyVocalTape,
    ];
    for preset in presets {
        let cfg = match TapeHysteresisConfig::from_preset(preset, 48_000.0) {
            Ok(c) => c,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        let mut proc = match TapeHysteresisProcessor::new(cfg) {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        let mut max_abs = 0.0_f64;
        for i in 0..512 {
            let phase = (i as f64) * 2.0 * core::f64::consts::PI * 220.0 / 48_000.0;
            let sample = 0.7 * phase.sin();
            let (l, r) = proc.process_sample_stereo(sample, -sample);
            assert!(l.is_finite());
            assert!(r.is_finite());
            if l.abs() > max_abs {
                max_abs = l.abs();
            }
        }
        assert!(max_abs > 0.05);
        assert!(proc.telemetry().processed_frames == 512);
    }
}

#[test]
fn hysteresis_loop_exhibits_memory_and_nonlinearity() {
    let mut cfg = match TapeHysteresisConfig::default_with_sample_rate(48_000.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    cfg.drive = 4.0;
    cfg.bias_level = 0.0;
    cfg.bias_mod_depth = 0.0;
    cfg.hysteresis_depth = 1.0;
    cfg.head_pre_emphasis_db = 0.0;
    cfg.head_de_emphasis_db = 0.0;
    cfg.integrator_mode = IntegratorMode::RungeKutta4;
    cfg.substeps = 4;

    let mut proc = match TapeHysteresisProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    proc.snap_smoothing();

    for i in 0..120 {
        let x = (i as f64) / 120.0;
        let _ = proc.process_sample_mono(x);
    }
    for i in (0..=120).rev() {
        let x = (i as f64) / 120.0;
        let _ = proc.process_sample_mono(x);
    }
    let remanence = proc.telemetry().last_magnetization_left;
    assert!(remanence > 0.01);
}

#[test]
fn bias_modulation_changes_instantaneous_bias_current() {
    let mut cfg = match TapeHysteresisConfig::default_with_sample_rate(48_000.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    cfg.bias_level = 0.2;
    cfg.bias_mod_depth = 0.6;
    cfg.bias_mod_rate_hz = 25.0;
    cfg.bias_mod_waveform = BiasModWaveform::Sine;

    let mut proc = match TapeHysteresisProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    proc.snap_smoothing();

    let mut min_bias = f64::INFINITY;
    let mut max_bias = f64::NEG_INFINITY;
    for _ in 0..2_000 {
        let _ = proc.process_sample_mono(0.1);
        let b = proc.telemetry().last_bias_current;
        if b < min_bias {
            min_bias = b;
        }
        if b > max_bias {
            max_bias = b;
        }
    }
    assert!(max_bias - min_bias > 0.2);
}

#[test]
fn dc_blocker_attenuates_constant_offset_and_dry_mix_passes_through() {
    let mut cfg = match TapeHysteresisConfig::default_with_sample_rate(48_000.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    cfg.wet_mix = 0.0;
    let mut dry_proc = match TapeHysteresisProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    dry_proc.snap_smoothing();
    let y_dry = dry_proc.process_sample_mono(0.42);
    assert!((y_dry - 0.42).abs() < 1.0e-9);

    cfg.wet_mix = 1.0;
    cfg.bias_level = 0.5;
    cfg.bias_mod_depth = 0.0;
    cfg.dc_block_cutoff_hz = 40.0;
    let mut dc_proc = match TapeHysteresisProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    dc_proc.snap_smoothing();
    let mut last = 0.0_f64;
    for _ in 0..12_000 {
        last = dc_proc.process_sample_mono(0.3);
    }
    assert!(last.abs() < 0.02);
}

#[test]
fn sanitize_non_finite_denormals_and_deterministic_reset() {
    let cfg = match TapeHysteresisConfig::default_with_sample_rate(48_000.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut proc = match TapeHysteresisProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let (l1, r1) = proc.process_sample_stereo(f64::NAN, f64::INFINITY);
    assert!(l1.is_finite());
    assert!(r1.is_finite());
    assert!(proc.telemetry().non_finite_sanitized >= 2);

    let (_, _) = proc.process_sample_stereo(1.0e-25, -1.0e-25);
    assert!(proc.telemetry().denormals_flushed >= 2);

    let fp_before = proc.state_fingerprint();
    proc.reset();
    let _ = proc.process_sample_stereo(0.25, -0.25);
    let fp_first = proc.state_fingerprint();
    proc.reset();
    let _ = proc.process_sample_stereo(0.25, -0.25);
    let fp_second = proc.state_fingerprint();
    assert_eq!(fp_first, fp_second);
    assert_ne!(fp_before, fp_first);
}

#[test]
fn block_and_interleaved_processing_validate_lengths() {
    let cfg = match TapeHysteresisConfig::default_with_sample_rate(48_000.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut proc = match TapeHysteresisProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut out = [0.0; 3];
    assert_eq!(
        proc.process_block_mono(&[0.1, 0.2], &mut out),
        Err(TapeHysteresisError::BufferLengthMismatch)
    );
    let mut odd = [0.1, 0.2, 0.3];
    assert_eq!(
        proc.process_interleaved_stereo(&mut odd),
        Err(TapeHysteresisError::ChannelCountMismatch)
    );
    let mut even = [0.1, -0.1, 0.2, -0.2];
    assert_eq!(proc.process_interleaved_stereo(&mut even), Ok(()));
    for sample in even {
        assert!(sample.is_finite());
    }
}
