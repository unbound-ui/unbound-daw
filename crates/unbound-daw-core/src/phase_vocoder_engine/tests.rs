use super::*;

#[test]
fn window_validation_accepts_power_of_two_bounds() -> Result<(), PhaseVocoderError> {
    let min_cfg = WindowConfig {
        window_type: WindowFunction::Hann,
        window_size: MIN_WINDOW_SIZE,
        periodic: true,
        normalize_cola: true,
    };
    assert_eq!(min_cfg.num_bins()?, MIN_WINDOW_SIZE / 2 + 1);

    let max_cfg = WindowConfig {
        window_type: WindowFunction::Blackman,
        window_size: MAX_WINDOW_SIZE,
        periodic: false,
        normalize_cola: false,
    };
    assert_eq!(max_cfg.num_bins()?, MAX_WINDOW_SIZE / 2 + 1);
    Ok(())
}

#[test]
fn window_validation_rejects_invalid_sizes_with_chinese_errors() {
    let too_small = WindowConfig {
        window_size: 32,
        ..WindowConfig::default()
    };
    let err_small = too_small.validate().err();
    assert!(matches!(
        err_small,
        Some(PhaseVocoderError::InvalidWindowSize { size: 32 })
    ));
    if let Some(err) = err_small {
        assert!(err.to_string().contains("窗长度"));
    }

    let non_pow2 = WindowConfig {
        window_size: 300,
        ..WindowConfig::default()
    };
    let err_pow2 = non_pow2.validate().err();
    assert!(matches!(
        err_pow2,
        Some(PhaseVocoderError::WindowSizeNotPowerOfTwo { size: 300 })
    ));
    if let Some(err) = err_pow2 {
        assert!(err.to_string().contains("2 的整数次幂"));
    }
}

#[test]
fn window_weights_match_known_endpoints() -> Result<(), PhaseVocoderError> {
    let hann = compute_window_weights(&WindowConfig {
        window_type: WindowFunction::Hann,
        window_size: 64,
        periodic: false,
        normalize_cola: false,
    })?;
    assert!(hann[0].abs() < 1.0e-12);
    assert!(hann[63].abs() < 1.0e-12);
    assert!((hann[32] - 1.0).abs() < 0.01);

    let hamming = compute_window_weights(&WindowConfig {
        window_type: WindowFunction::Hamming,
        window_size: 64,
        periodic: false,
        normalize_cola: false,
    })?;
    assert!((hamming[0] - 0.08).abs() < 1.0e-12);
    assert!((hamming[63] - 0.08).abs() < 1.0e-12);

    let blackman = compute_window_weights(&WindowConfig {
        window_type: WindowFunction::Blackman,
        window_size: 64,
        periodic: false,
        normalize_cola: false,
    })?;
    assert!(blackman[0].abs() < 1.0e-12);
    assert!(blackman[63].abs() < 1.0e-12);
    assert!((blackman[32] - 1.0).abs() < 0.01);
    Ok(())
}

#[test]
fn cola_gain_is_uniform_for_quarter_hop_hann() -> Result<(), PhaseVocoderError> {
    let cfg = WindowConfig {
        window_type: WindowFunction::Hann,
        window_size: 1_024,
        periodic: true,
        normalize_cola: true,
    };
    let report = validate_cola_gain(&cfg, 256)?;
    assert!(report.is_uniform);
    assert!((report.mean_gain - 1.5).abs() < 1.0e-9);
    assert!(report.ripple_db < 1.0e-9);

    let normalized = compute_normalized_window_weights(&cfg, 256)?;
    assert_eq!(normalized.len(), 1_024);
    assert!(normalized.iter().all(|v| v.is_finite()));
    Ok(())
}

#[test]
fn hop_mapping_and_stretch_ratio_bounds() -> Result<(), PhaseVocoderError> {
    let cfg_slow = PhaseVocoderConfig {
        stretch_ratio: MIN_STRETCH_RATIO,
        analysis_hop: 256,
        window: WindowConfig {
            window_size: 1_024,
            ..WindowConfig::default()
        },
        ..PhaseVocoderConfig::default()
    };
    let map_slow = cfg_slow.hop_mapping()?;
    assert_eq!(map_slow.synthesis_hop, 64);
    assert!((map_slow.overlap_percent - 75.0).abs() < 1.0e-9);
    assert_eq!(map_slow.estimate_output_samples(4_000), 1_000);

    let cfg_fast = PhaseVocoderConfig {
        stretch_ratio: MAX_STRETCH_RATIO,
        analysis_hop: 256,
        window: WindowConfig {
            window_size: 1_024,
            ..WindowConfig::default()
        },
        ..PhaseVocoderConfig::default()
    };
    let map_fast = cfg_fast.hop_mapping()?;
    assert_eq!(map_fast.synthesis_hop, 1_024);
    assert_eq!(map_fast.estimate_output_samples(1_000), 4_000);

    assert!(matches!(
        validate_stretch_ratio(0.24),
        Err(PhaseVocoderError::InvalidStretchRatio { .. })
    ));
    assert!(matches!(
        validate_stretch_ratio(4.01),
        Err(PhaseVocoderError::InvalidStretchRatio { .. })
    ));
    assert!(matches!(
        validate_stretch_ratio(f64::NAN),
        Err(PhaseVocoderError::InvalidStretchRatio { .. })
    ));
    assert!(matches!(
        validate_analysis_hop(8, 1_024),
        Err(PhaseVocoderError::InvalidAnalysisHop { .. })
    ));
    assert!(matches!(
        validate_analysis_hop(513, 1_024),
        Err(PhaseVocoderError::InvalidAnalysisHop { .. })
    ));
    Ok(())
}

#[test]
fn frame_scheduler_keeps_fractional_drift_bounded() -> Result<(), PhaseVocoderError> {
    let cfg = PhaseVocoderConfig {
        window: WindowConfig {
            window_size: 1_024,
            ..WindowConfig::default()
        },
        analysis_hop: 256,
        stretch_ratio: 1.333_333_3,
        ..PhaseVocoderConfig::default()
    };
    let mut scheduler = FrameScheduler::new(&cfg)?;
    let frames = scheduler.schedule_for_input_length(25_600)?;
    assert!(!frames.is_empty());
    assert_eq!(frames[0].frame_index, 0);
    assert_eq!(frames[0].analysis_start_sample, 0);
    assert_eq!(frames[0].synthesis_start_rounded, 0);
    for entry in &frames {
        assert!(entry.fractional_residual.abs() <= 0.500_001);
    }
    let last = &frames[frames.len() - 1];
    let expected = (last.frame_index as f64) * 256.0 * 1.333_333_3;
    assert!((last.synthesis_start_f64 - expected).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn phase_vocoder_determinism_and_checksums() -> Result<(), PhaseVocoderError> {
    let cfg = PhaseVocoderConfig {
        window: WindowConfig {
            window_size: 64,
            ..WindowConfig::default()
        },
        analysis_hop: 16,
        stretch_ratio: 1.5,
        phase_lock_mode: PhaseLockMode::IdentityLock,
        peak_threshold_ratio: 0.05,
        ..PhaseVocoderConfig::default()
    };
    let mut e1 = PhaseVocoderEngine::new(cfg)?;
    let mut e2 = PhaseVocoderEngine::new(cfg)?;
    let num_bins = cfg.num_bins()?;

    let mut mags = vec![0.0_f64; num_bins];
    mags[8] = 1.0;
    mags[7] = 0.4;
    mags[9] = 0.35;
    mags[20] = 0.8;

    let mut phases_a = vec![0.0_f64; num_bins];
    let mut phases_b = vec![0.0_f64; num_bins];
    for k in 0..num_bins {
        phases_a[k] = wrap_phase((k as f64) * 0.2);
        phases_b[k] = wrap_phase(phases_a[k] + 2.0 * PI * (k as f64) * 16.0 / 64.0 + 0.05);
    }

    let f1a = e1.process_frame(&mags, &phases_a)?;
    let f1b = e1.process_frame(&mags, &phases_b)?;
    let f2a = e2.process_frame(&mags, &phases_a)?;
    let f2b = e2.process_frame(&mags, &phases_b)?;

    assert_eq!(f1a.frame_fnv1a_64, f2a.frame_fnv1a_64);
    assert_eq!(f1b.frame_fnv1a_64, f2b.frame_fnv1a_64);
    assert_eq!(f1b.peak_bins, vec![8, 20]);
    assert_eq!(f1b.locked_peak_map.get(&7), Some(&8));
    assert_eq!(f1b.locked_peak_map.get(&9), Some(&8));
    assert_eq!(e1.compute_checksum(), e2.compute_checksum());
    assert_eq!(e1.state(), EngineState::Processing);

    let flushed = e1.flush()?;
    assert_eq!(e1.state(), EngineState::Flushed);
    assert_eq!(flushed.frames_processed, 2);
    Ok(())
}

#[test]
fn sha256_matches_standard_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(fnv1a_64_bytes(b"foobar"), 0x8594_4171_f739_67e8);
}

#[test]
fn process_frame_rejects_invalid_inputs() -> Result<(), PhaseVocoderError> {
    let mut idle = PhaseVocoderEngine::idle();
    assert!(matches!(
        idle.process_frame(&[], &[]),
        Err(PhaseVocoderError::InvalidStateTransition { .. })
    ));

    let cfg = PhaseVocoderConfig {
        window: WindowConfig {
            window_size: 64,
            ..WindowConfig::default()
        },
        analysis_hop: 16,
        ..PhaseVocoderConfig::default()
    };
    let mut engine = PhaseVocoderEngine::new(cfg)?;
    let num_bins = cfg.num_bins()?;
    let zeros = vec![0.0_f64; num_bins];

    assert!(matches!(
        engine.process_frame(&zeros[..num_bins - 1], &zeros),
        Err(PhaseVocoderError::SpectrumLengthMismatch { .. })
    ));

    let mut neg = zeros.clone();
    neg[2] = -0.1;
    assert!(matches!(
        engine.process_frame(&neg, &zeros),
        Err(PhaseVocoderError::NegativeMagnitude { index: 2, .. })
    ));

    let mut nan_phase = zeros.clone();
    nan_phase[4] = f64::NAN;
    assert!(matches!(
        engine.process_frame(&zeros, &nan_phase),
        Err(PhaseVocoderError::NonFiniteValue { index: 4, .. })
    ));
    Ok(())
}

#[test]
fn command_history_undo_redo_roundtrip() -> Result<(), PhaseVocoderError> {
    let cfg = PhaseVocoderConfig::default();
    let mut engine = PhaseVocoderEngine::new(cfg)?;
    let initial_checksum = engine.compute_checksum();
    let mut history = CommandHistory::with_max_depth(8)?;

    assert!(matches!(
        history.undo(&mut engine),
        Err(PhaseVocoderError::EmptyUndoStack)
    ));
    assert!(matches!(
        history.redo(&mut engine),
        Err(PhaseVocoderError::EmptyRedoStack)
    ));

    let r1 = history.apply(&mut engine, EngineCommand::SetStretchRatio(2.0))?;
    assert_eq!(r1.description, "更新时间伸缩比");
    assert_eq!(engine.config().stretch_ratio, 2.0);
    assert!(history.can_undo());
    assert!(!history.can_redo());

    let r2 = history.apply(
        &mut engine,
        EngineCommand::SetPhaseLockMode(PhaseLockMode::ScaledIdentityLock),
    )?;
    assert_eq!(r2.description, "更新相位锁定模式");
    assert_eq!(
        engine.config().phase_lock_mode,
        PhaseLockMode::ScaledIdentityLock
    );

    history.undo(&mut engine)?;
    assert_eq!(engine.config().phase_lock_mode, PhaseLockMode::IdentityLock);
    assert!(history.can_redo());

    history.undo(&mut engine)?;
    assert_eq!(engine.compute_checksum(), initial_checksum);
    assert!(!history.can_undo());

    history.redo(&mut engine)?;
    assert_eq!(engine.config().stretch_ratio, 2.0);
    history.redo(&mut engine)?;
    assert_eq!(
        engine.config().phase_lock_mode,
        PhaseLockMode::ScaledIdentityLock
    );
    Ok(())
}

#[test]
fn scaled_identity_lock_and_disabled_mode_work() -> Result<(), PhaseVocoderError> {
    let base_cfg = PhaseVocoderConfig {
        window: WindowConfig {
            window_size: 64,
            ..WindowConfig::default()
        },
        analysis_hop: 16,
        stretch_ratio: 2.0,
        phase_lock_mode: PhaseLockMode::Disabled,
        ..PhaseVocoderConfig::default()
    };
    let mut disabled = PhaseVocoderEngine::new(base_cfg)?;
    let mut scaled = PhaseVocoderEngine::new(PhaseVocoderConfig {
        phase_lock_mode: PhaseLockMode::ScaledIdentityLock,
        ..base_cfg
    })?;
    let num_bins = base_cfg.num_bins()?;
    let mut mags = vec![0.0_f64; num_bins];
    mags[10] = 1.0;
    mags[11] = 0.5;
    let phases: Vec<f64> = (0..num_bins)
        .map(|k| wrap_phase((k as f64) * 0.3))
        .collect();

    let f_dis = disabled.process_frame(&mags, &phases)?;
    let f_scl = scaled.process_frame(&mags, &phases)?;
    assert!(f_dis.locked_peak_map.is_empty());
    assert_eq!(f_scl.locked_peak_map.get(&11), Some(&10));
    assert_ne!(f_dis.frame_fnv1a_64, f_scl.frame_fnv1a_64);
    Ok(())
}
