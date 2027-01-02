use super::*;

fn synth_capture(
    reference: &[f64],
    lag: usize,
    total_len: usize,
    gain: f64,
    inverted: bool,
) -> Vec<f64> {
    let mut out = vec![0.0_f64; total_len];
    let sign = if inverted { -1.0 } else { 1.0 };
    for (i, sample) in reference.iter().enumerate() {
        let pos = lag + i;
        if pos < total_len {
            out[pos] += sample * gain * sign;
        }
    }
    out
}

fn synth_fractional_capture(reference: &[f64], lag: f64, total_len: usize, gain: f64) -> Vec<f64> {
    let mut out = vec![0.0_f64; total_len];
    let base = lag.floor() as usize;
    let frac = lag - (base as f64);
    for (i, sample) in reference.iter().enumerate() {
        let p0 = base + i;
        let p1 = p0 + 1;
        if p0 < total_len {
            out[p0] += sample * gain * (1.0 - frac);
        }
        if p1 < total_len {
            out[p1] += sample * gain * frac;
        }
    }
    out
}

fn make_request() -> InsertCalibrationRequest {
    InsertCalibrationRequest {
        insert_id: "hw-comp-a".to_string(),
        device_name: "Studio Interface 16".to_string(),
        channel_pair: HardwareChannelPair {
            insert_id: "hw-comp-a".to_string(),
            send_channel: 3,
            return_channel: 3,
            label: "总线压缩外接回路".to_string(),
        },
        signal_config: PingSignalConfig::default_for(48_000, 128),
        thresholds: CalibrationThresholds::default(),
        driver_reported_roundtrip_samples: 256,
        manual_trim_samples: 0,
    }
}

#[test]
fn ping_config_validation_rules() {
    let mut cfg = PingSignalConfig::default_for(48_000, 128);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 4_000;
    assert!(matches!(
        cfg.validate(),
        Err(CalError::InvalidSampleRate(4_000))
    ));

    cfg.sample_rate_hz = 48_000;
    cfg.buffer_frames = 8;
    assert!(matches!(
        cfg.validate(),
        Err(CalError::InvalidBufferSize(8))
    ));

    cfg.buffer_frames = 128;
    cfg.amplitude_dbfs = 0.0;
    assert!(matches!(
        cfg.validate(),
        Err(CalError::InvalidPulseConfig(_))
    ));

    cfg.amplitude_dbfs = -6.0;
    cfg.waveform = PingWaveform::LogarithmicChirp;
    cfg.chirp_start_hz = 10_000.0;
    cfg.chirp_end_hz = 5_000.0;
    assert!(matches!(
        cfg.validate(),
        Err(CalError::InvalidPulseConfig(_))
    ));
}

#[test]
fn generate_all_waveforms_are_finite_and_bounded() {
    let waveforms = [
        PingWaveform::DiracImpulse,
        PingWaveform::BandLimitedSinc,
        PingWaveform::LogarithmicChirp,
        PingWaveform::WindowedBurst,
    ];
    for wf in waveforms {
        let mut cfg = PingSignalConfig::default_for(48_000, 128);
        cfg.waveform = wf;
        cfg.pulse_width_samples = 64;
        let sig = generate_ping_signal(&cfg);
        assert!(sig.is_ok());
        if let Ok(samples) = sig {
            assert!(samples.len() > cfg.pre_roll_samples);
            assert!(validate_finite(&samples).is_ok());
            let expected_peak = db_to_linear(cfg.amplitude_dbfs);
            let (_, peak) = compute_peak(&samples).unwrap_or((0, 0.0));
            assert!((peak.abs() - expected_peak).abs() < 1.0e-6);
        }
    }
}

#[test]
fn channel_pair_rejects_zero_index() {
    let pair = HardwareChannelPair {
        insert_id: "eq-1".to_string(),
        send_channel: 0,
        return_channel: 2,
        label: "无效发送".to_string(),
    };
    assert!(matches!(
        pair.validate(),
        Err(CalError::InvalidChannelPair { send: 0, ret: 2 })
    ));
}

#[test]
fn parabolic_subsample_estimation_accuracy() {
    assert!((parabolic_subsample_offset(0.5, 1.0, 0.5)).abs() < 1.0e-9);
    let offset_pos = parabolic_subsample_offset(0.2, 0.9, 0.6);
    assert!(offset_pos > 0.0 && offset_pos <= 0.5);
    let offset_neg = parabolic_subsample_offset(0.6, 0.9, 0.2);
    assert!(offset_neg < 0.0 && offset_neg >= -0.5);
    assert_eq!(parabolic_subsample_offset(1.0, 1.0, 1.0), 0.0);
}

#[test]
fn cross_correlation_finds_exact_integer_lag() {
    let mut cfg = PingSignalConfig::default_for(48_000, 128);
    cfg.waveform = PingWaveform::LogarithmicChirp;
    cfg.pulse_width_samples = 64;
    let reference = generate_ping_signal(&cfg).unwrap_or_default();
    let captured = synth_capture(&reference, 312, 1_024, 0.85, false);
    let estimate = estimate_roundtrip_peak(
        &reference,
        &captured,
        &cfg,
        &CalibrationThresholds::default(),
    );
    assert!(estimate.is_ok());
    if let Ok(est) = estimate {
        assert_eq!(est.coarse_index, 312);
        assert!(!est.polarity_inverted);
        assert!(est.confidence > 0.8);
    }
}

#[test]
fn polarity_detection_handles_inverted_and_strict_modes() {
    let cfg_auto = PingSignalConfig::default_for(48_000, 128);
    let reference = generate_ping_signal(&cfg_auto).unwrap_or_default();
    let captured = synth_capture(&reference, 200, 1_024, 0.9, true);

    let est_auto = estimate_roundtrip_peak(
        &reference,
        &captured,
        &cfg_auto,
        &CalibrationThresholds::default(),
    );
    assert!(est_auto.is_ok());
    if let Ok(est) = est_auto {
        assert_eq!(est.coarse_index, 200);
        assert!(est.polarity_inverted);
    }

    let mut cfg_pos = cfg_auto;
    cfg_pos.polarity_mode = PolarityMode::Positive;
    let est_pos = estimate_roundtrip_peak(
        &reference,
        &captured,
        &cfg_pos,
        &CalibrationThresholds::default(),
    );
    assert!(matches!(est_pos, Err(CalError::LoopbackPolarityMismatch)));
}

#[test]
fn safety_check_detects_clipping_and_weak_signal() {
    let cfg = PingSignalConfig::default_for(48_000, 128);
    let reference = generate_ping_signal(&cfg).unwrap_or_default();
    let thresholds = CalibrationThresholds::default();

    let clipped = vec![1.05_f64; 256];
    assert!(matches!(
        estimate_roundtrip_peak(&reference, &clipped, &cfg, &thresholds),
        Err(CalError::SignalClipped { .. })
    ));

    let weak = vec![0.0001_f64; 256];
    assert!(matches!(
        estimate_roundtrip_peak(&reference, &weak, &cfg, &thresholds),
        Err(CalError::SignalTooWeak { .. })
    ));
}

#[test]
fn outlier_detection_flags_spurious_spike() {
    let values = [312.0, 312.2, 311.9, 312.1, 312.0, 420.0];
    let outliers = detect_outlier_indices(&values, 3.0);
    assert!(outliers.contains(&5));
    assert!(!outliers.contains(&0));
}

#[test]
fn compensation_breakdown_and_phase_error() {
    let bd = compute_compensation_breakdown(312.25, 256, 2, 48_000, 16_384);
    assert!(bd.is_ok());
    if let Ok(b) = bd {
        assert!((b.excess_hardware_samples - 56.25).abs() < 1.0e-9);
        assert_eq!(b.final_integer_offset, 58);
        assert!((b.residual_fractional_samples - 0.25).abs() < 1.0e-9);
        assert!(b.within_budget);
        assert!(
            (b.effective_roundtrip_ms - samples_to_ms(312.25, 48_000).unwrap_or(0.0)).abs()
                < 1.0e-9
        );
        assert!(b.phase_error_deg_at_1khz > 0.0);
    }
}

#[test]
fn unit_conversion_roundtrip() {
    let ms = samples_to_ms(480.0, 48_000).unwrap_or(0.0);
    assert!((ms - 10.0).abs() < 1.0e-9);
    let smp = ms_to_samples(ms, 48_000).unwrap_or(0.0);
    assert!((smp - 480.0).abs() < 1.0e-9);
}

#[test]
fn end_to_end_calibration_converges_cleanly() {
    let mut req = make_request();
    req.signal_config.waveform = PingWaveform::BandLimitedSinc;
    req.signal_config.pulse_width_samples = 49;
    let reference = generate_ping_signal(&req.signal_config).unwrap_or_default();

    let captures = vec![
        synth_capture(&reference, 300, 1_024, 0.9, false),
        synth_capture(&reference, 300, 1_024, 0.88, false),
        synth_capture(&reference, 301, 1_024, 0.91, false),
        synth_capture(&reference, 300, 1_024, 0.89, false),
        synth_capture(&reference, 300, 1_024, 0.9, false),
    ];

    let result = run_insert_calibration(&req, &captures, 1_700_000_000_000);
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert_eq!(res.status, CalibrationStatus::Converged);
        assert_eq!(res.statistics.accepted_count, 5);
        assert_eq!(res.statistics.rejected_count, 0);
        assert!((res.statistics.median_samples - 300.0).abs() < 0.2);
        assert!(res.compensation.within_budget);
    }
}

#[test]
fn end_to_end_calibration_rejects_bad_trials_and_warns_on_jitter() {
    let mut req = make_request();
    req.signal_config.waveform = PingWaveform::DiracImpulse;
    req.thresholds.max_jitter_samples = 1.0;
    let reference = generate_ping_signal(&req.signal_config).unwrap_or_default();

    let mut clipped = synth_capture(&reference, 280, 1_024, 0.9, false);
    clipped[10] = 1.2;

    let captures = vec![
        synth_capture(&reference, 280, 1_024, 0.9, false),
        clipped,
        synth_capture(&reference, 285, 1_024, 0.9, false),
        synth_capture(&reference, 280, 1_024, 0.9, false),
        synth_capture(&reference, 281, 1_024, 0.9, false),
    ];

    let result = run_insert_calibration(&req, &captures, 1_700_000_001_000);
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert_eq!(res.status, CalibrationStatus::Warning);
        assert_eq!(res.statistics.accepted_count, 4);
        assert_eq!(res.statistics.rejected_count, 1);
        assert!(!res.notes.is_empty());
    }
}

#[test]
fn fractional_capture_subsamples_near_target() {
    let mut cfg = PingSignalConfig::default_for(48_000, 128);
    cfg.waveform = PingWaveform::BandLimitedSinc;
    cfg.pulse_width_samples = 33;
    let reference = generate_ping_signal(&cfg).unwrap_or_default();
    let captured = synth_fractional_capture(&reference, 240.35, 1_024, 0.85);
    let estimate = estimate_roundtrip_peak(
        &reference,
        &captured,
        &cfg,
        &CalibrationThresholds::default(),
    );
    assert!(estimate.is_ok());
    if let Ok(est) = estimate {
        assert!((est.total_samples - 240.35).abs() < 0.25);
    }
}

#[test]
fn session_tracker_enforces_state_machine() {
    let mut tracker = CalibrationSessionTracker::new(100);
    assert_eq!(tracker.state(), CalibrationStatus::Idle);
    assert!(
        tracker
            .transition(CalibrationStatus::Converged, 110)
            .is_err()
    );
    assert!(
        tracker
            .transition(CalibrationStatus::Measuring, 120)
            .is_ok()
    );
    assert!(
        tracker
            .transition(CalibrationStatus::Converged, 130)
            .is_ok()
    );
    assert!(tracker.transition(CalibrationStatus::Idle, 140).is_ok());
    assert_eq!(tracker.history().len(), 4);
}

#[test]
fn registry_crud_and_sample_rate_validation() {
    let req = make_request();
    let reference = generate_ping_signal(&req.signal_config).unwrap_or_default();
    let captures = vec![
        synth_capture(&reference, 290, 1_024, 0.9, false),
        synth_capture(&reference, 290, 1_024, 0.9, false),
        synth_capture(&reference, 290, 1_024, 0.9, false),
        synth_capture(&reference, 290, 1_024, 0.9, false),
        synth_capture(&reference, 290, 1_024, 0.9, false),
    ];
    let res = run_insert_calibration(&req, &captures, 1_700_000_002_000);
    assert!(res.is_ok());
    let res = res.unwrap_or_else(|_| empty_result_fallback());
    let mut tags = BTreeSet::new();
    tags.insert("mastering".to_string());
    let profile = profile_from_result("prof-1", "Studio Interface 16", &res, tags);

    let mut reg = CalibrationRegistry::new();
    assert!(reg.is_empty());
    assert!(reg.register(profile.clone()).is_ok());
    assert!(matches!(
        reg.register(profile.clone()),
        Err(CalError::DuplicateProfileId(_))
    ));
    assert_eq!(reg.len(), 1);
    assert_eq!(reg.list_by_sample_rate(48_000).len(), 1);
    assert_eq!(reg.list_by_device("Studio Interface 16").len(), 1);
    assert!(reg.validate_session_sample_rate(48_000).is_ok());
    assert!(matches!(
        reg.validate_session_sample_rate(96_000),
        Err(CalError::SampleRateMismatch {
            expected: 96_000,
            actual: 48_000
        })
    ));
    let total = reg.total_compensation_samples(&["prof-1"]);
    assert!(total.is_ok());
    assert_eq!(reg.export_summary_lines().len(), 1);
    assert!(reg.remove("prof-1").is_ok());
    assert!(reg.is_empty());
}

fn empty_result_fallback() -> InsertCalibrationResult {
    InsertCalibrationResult {
        insert_id: String::new(),
        channel_pair: HardwareChannelPair {
            insert_id: String::new(),
            send_channel: 1,
            return_channel: 1,
            label: String::new(),
        },
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        status: CalibrationStatus::Failed,
        trials: Vec::new(),
        statistics: RoundtripStatistics {
            accepted_count: 0,
            rejected_count: 0,
            median_samples: 0.0,
            mean_samples: 0.0,
            trimmed_mean_samples: 0.0,
            std_dev_samples: 0.0,
            min_samples: 0.0,
            max_samples: 0.0,
            jitter_p2p_samples: 0.0,
            iqr_samples: 0.0,
            mad_samples: 0.0,
            drift_slope_samples_per_trial: 0.0,
            consensus_polarity_inverted: false,
            mean_snr_db: 0.0,
            mean_confidence: 0.0,
        },
        compensation: CompensationBreakdown {
            measured_total_samples: 0.0,
            driver_reported_samples: 0,
            excess_hardware_samples: 0.0,
            manual_trim_samples: 0,
            final_integer_offset: 0,
            residual_fractional_samples: 0.0,
            effective_roundtrip_ms: 0.0,
            sample_rate_hz: 48_000,
            phase_error_deg_at_1khz: 0.0,
            within_budget: false,
        },
        calibrated_at_unix_ms: 1,
        notes: Vec::new(),
    }
}
