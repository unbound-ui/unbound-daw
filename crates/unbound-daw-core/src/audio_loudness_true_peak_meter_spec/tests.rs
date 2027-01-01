use super::*;
use std::f64::consts::PI;

fn make_sine_wave(sample_rate: u32, duration_sec: f64, freq_hz: f64, amp: f64) -> Vec<f64> {
    let count = ((sample_rate as f64) * duration_sec).round() as usize;
    (0..count)
        .map(|i| amp * (2.0 * PI * freq_hz * (i as f64) / (sample_rate as f64)).sin())
        .collect()
}

#[test]
fn test_window_config_and_validation() {
    let cfg = IntegrationWindowConfig::bs1770_default(48_000);
    assert_eq!(cfg.momentary_samples().ok(), Some(19_200));
    assert_eq!(cfg.short_term_samples().ok(), Some(144_000));
    assert_eq!(cfg.hop_samples().ok(), Some(4_800));
    let overlap = cfg.overlap_ratio().ok().unwrap_or(0.0);
    assert!((overlap - 0.75).abs() < 1.0e-9);

    let mut bad_rate = cfg;
    bad_rate.sample_rate_hz = 4_000;
    assert_eq!(
        bad_rate.validate(),
        Err(LoudnessMeterError::InvalidSampleRate)
    );
    assert!(
        bad_rate
            .validate()
            .err()
            .map(|e| e.to_string().contains("采样率"))
            .unwrap_or(false)
    );

    let mut bad_win = cfg;
    bad_win.short_term_window_ms = 200.0;
    assert_eq!(
        bad_win.validate(),
        Err(LoudnessMeterError::InvalidWindowDuration)
    );

    let mut bad_hop = cfg;
    bad_hop.hop_ms = 500.0;
    assert_eq!(
        bad_hop.validate(),
        Err(LoudnessMeterError::InvalidHopDuration)
    );

    let mut bad_gate = cfg;
    bad_gate.absolute_gate_lufs = -130.0;
    assert_eq!(
        bad_gate.validate(),
        Err(LoudnessMeterError::InvalidGateThreshold)
    );

    let mut bad_pct = cfg;
    bad_pct.lra_low_percentile = 95.0;
    bad_pct.lra_high_percentile = 10.0;
    assert_eq!(
        bad_pct.validate(),
        Err(LoudnessMeterError::InvalidPercentileRange)
    );
}

#[test]
fn test_channel_layouts_and_calibration() {
    assert_eq!(ChannelLayout::Mono.channel_count(), 1);
    assert_eq!(ChannelLayout::Stereo.channel_count(), 2);
    assert_eq!(ChannelLayout::Surround51.channel_count(), 6);
    let w51 = ChannelLayout::Surround51.weights();
    assert_eq!(w51[3].label, "LFE");
    assert_eq!(w51[3].gain, 0.0);
    assert!((w51[4].gain - 1.412_537_544_6).abs() < 1.0e-9);

    let cal = CalibrationProfile::default_broadcast();
    assert_eq!(cal.validate(), Ok(()));
    assert_eq!(cal.apply_offset(-23.0), -23.0);

    let mut bad_cal = cal;
    bad_cal.reference_level_dbfs = 5.0;
    assert_eq!(
        bad_cal.validate(),
        Err(LoudnessMeterError::InvalidCalibrationValue)
    );

    let mut bad_os = cal;
    bad_os.oversample_factor = 2;
    assert_eq!(
        bad_os.validate(),
        Err(LoudnessMeterError::InvalidOversampleFactor)
    );
}

#[test]
fn test_true_peak_4x_inter_sample_detection_and_alarms() {
    let mut wave = vec![0.0_f64; 16];
    wave[4] = 0.8;
    wave[5] = 0.8;
    wave[6] = -0.8;
    wave[7] = -0.8;

    let tp_cfg = TruePeakConfig::new(-1.0, 2.5);
    let report = measure_true_peak_4x(&wave, &tp_cfg);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.oversample_factor, 4);
        assert!(rep.true_peak_linear > rep.sample_peak_linear);
        assert!(rep.inter_sample_gain_db > 0.0);
        assert_eq!(rep.alarm_level, TruePeakAlarmLevel::Critical);
        assert!(rep.critical_count > 0);
        assert_eq!(rep.alarm_level.label_zh(), "超限告警");
    }

    let quiet = make_sine_wave(48_000, 0.05, 1_000.0, 0.2);
    let normal_rep = measure_true_peak_4x(&quiet, &TruePeakConfig::new(-1.0, 1.0));
    assert!(normal_rep.is_ok());
    if let Ok(rep) = normal_rep {
        assert_eq!(rep.alarm_level, TruePeakAlarmLevel::Normal);
        assert_eq!(rep.alarm_level.label_zh(), "正常");
    }

    let warn_wave = vec![0.0, 0.85, 0.0, -0.85];
    let warn_rep = measure_true_peak_4x(&warn_wave, &TruePeakConfig::new(-1.0, 1.0));
    assert!(warn_rep.is_ok());
    if let Ok(rep) = warn_rep {
        assert_eq!(rep.alarm_level, TruePeakAlarmLevel::Warning);
        assert_eq!(rep.alarm_level.label_zh(), "预警");
    }

    assert_eq!(
        measure_true_peak_4x(&[], &tp_cfg),
        Err(LoudnessMeterError::EmptySignal)
    );
    assert_eq!(
        measure_true_peak_4x(&[0.0, f64::NAN], &tp_cfg),
        Err(LoudnessMeterError::NonFiniteSample)
    );
    let bad_cfg = TruePeakConfig {
        oversample_factor: 8,
        ceiling_dbtp: -1.0,
        warning_margin_db: 1.0,
    };
    assert_eq!(
        measure_true_peak_4x(&quiet, &bad_cfg),
        Err(LoudnessMeterError::InvalidOversampleFactor)
    );
    let bad_order = TruePeakConfig::new(-1.0, -0.5);
    assert_eq!(
        measure_true_peak_4x(&quiet, &bad_order),
        Err(LoudnessMeterError::InvalidThresholdOrder)
    );
}

#[test]
fn test_integrated_loudness_gating_and_errors() {
    let sr = 8_000;
    let cfg = IntegrationWindowConfig::bs1770_default(sr);
    let mut left = make_sine_wave(sr, 3.5, 1_000.0, 0.1);
    let mut right = left.clone();
    left.extend(vec![0.0_f64; 8_000]);
    right.extend(vec![0.0_f64; 8_000]);

    let rep = compute_integrated_loudness(&[&left, &right], ChannelLayout::Stereo, &cfg);
    assert!(rep.is_ok());
    if let Ok(data) = rep {
        assert!(data.total_blocks > data.relative_gated_blocks);
        assert!(data.absolute_gated_blocks >= data.relative_gated_blocks);
        assert!(data.integrated_lufs > -25.0 && data.integrated_lufs < -15.0);
        assert!(data.momentary_max_lufs >= data.integrated_lufs - 1.0);
        assert!(data.short_term_max_lufs > -30.0);
        assert!(!data.short_term_values_lufs.is_empty());
        assert!(data.relative_threshold_lufs < data.integrated_lufs);
    }

    let silent = vec![0.0_f64; 16_000];
    assert_eq!(
        compute_integrated_loudness(&[&silent], ChannelLayout::Mono, &cfg),
        Err(LoudnessMeterError::AllBlocksSilent)
    );
    assert_eq!(
        compute_integrated_loudness(&[&left], ChannelLayout::Stereo, &cfg),
        Err(LoudnessMeterError::InvalidChannelCount)
    );
    assert_eq!(
        compute_integrated_loudness(&[&[0.1; 100]], ChannelLayout::Mono, &cfg),
        Err(LoudnessMeterError::InsufficientBlocks)
    );
}

#[test]
fn test_lra_percentiles_and_determinism() {
    let cfg = IntegrationWindowConfig::bs1770_default(48_000);
    let sorted = vec![
        -30.0, -28.0, -26.0, -24.0, -22.0, -20.0, -18.0, -16.0, -14.0,
    ];
    let unsorted = vec![
        -18.0, -30.0, -14.0, -24.0, -26.0, -20.0, -28.0, -16.0, -22.0,
    ];

    let r1 = compute_lra(&sorted, &cfg);
    let r2 = compute_lra(&unsorted, &cfg);
    assert_eq!(r1, r2);
    if let Ok(rep) = r1 {
        assert!(rep.lra_lu > 0.0);
        assert!(rep.high_percentile_lufs > rep.low_percentile_lufs);
        assert_eq!(rep.low_percentile, 10.0);
        assert_eq!(rep.high_percentile, 95.0);
        assert!(rep.accepted_block_count >= 2);
        assert!(rep.relative_threshold_lufs < -30.0);
    }

    assert_eq!(
        compute_lra(&[], &cfg),
        Err(LoudnessMeterError::InsufficientBlocks)
    );
    assert_eq!(
        compute_lra(&[-90.0, -85.0], &cfg),
        Err(LoudnessMeterError::AllBlocksSilent)
    );
    assert_eq!(
        compute_lra(&[-23.0], &cfg),
        Err(LoudnessMeterError::InsufficientBlocks)
    );
}

#[test]
fn test_broadcast_compliance_all_standards_and_checksum() {
    let standards = [
        BroadcastStandard::EbuR128,
        BroadcastStandard::AtscA85,
        BroadcastStandard::ItuBs1770,
        BroadcastStandard::StreamingMusic,
        BroadcastStandard::PodcastStereo,
        BroadcastStandard::Custom,
    ];
    for std_kind in standards {
        let target = std_kind.default_target();
        assert_eq!(target.validate(), Ok(()));
        assert!(!std_kind.name_zh().is_empty());
    }

    let cal = CalibrationProfile::default_broadcast();
    let target = BroadcastStandard::EbuR128.default_target();
    let tp_ok = TruePeakReport {
        sample_peak_linear: 0.7,
        sample_peak_dbfs: -3.1,
        true_peak_linear: 0.75,
        true_peak_dbtp: -2.5,
        inter_sample_gain_db: 0.6,
        warning_count: 0,
        critical_count: 0,
        alarm_level: TruePeakAlarmLevel::Normal,
        oversample_factor: 4,
    };
    let lra_ok = LraReport {
        lra_lu: 8.5,
        low_percentile_lufs: -28.0,
        high_percentile_lufs: -19.5,
        low_percentile: 10.0,
        high_percentile: 95.0,
        relative_threshold_lufs: -43.0,
        accepted_block_count: 20,
    };

    let pass_rep = evaluate_broadcast_compliance(&target, &cal, -23.2, &tp_ok, &lra_ok);
    assert!(pass_rep.is_ok());
    let pass_rep2 = evaluate_broadcast_compliance(&target, &cal, -23.2, &tp_ok, &lra_ok);
    assert_eq!(pass_rep, pass_rep2);
    if let Ok(rep) = pass_rep {
        assert_eq!(rep.standard, BroadcastStandard::EbuR128);
        assert!(rep.is_compliant);
        assert!(rep.integrated_pass && rep.true_peak_pass && rep.lra_pass);
        assert_eq!(rep.checks.len(), 3);
        assert_eq!(rep.findings_zh.len(), 3);
        assert_ne!(rep.checksum_fnv1a64, 0);
        assert!(rep.true_peak_margin_db > 0.0);
        assert!(rep.lra_margin_lu > 0.0);
    }

    let tp_fail = TruePeakReport {
        true_peak_dbtp: 0.2,
        alarm_level: TruePeakAlarmLevel::Critical,
        critical_count: 2,
        ..tp_ok
    };
    let lra_fail = LraReport {
        lra_lu: 25.0,
        ..lra_ok
    };
    let fail_rep = evaluate_broadcast_compliance(&target, &cal, -18.0, &tp_fail, &lra_fail);
    assert!(fail_rep.is_ok());
    if let Ok(rep) = fail_rep {
        assert!(!rep.is_compliant);
        assert!(!rep.integrated_pass && !rep.true_peak_pass && !rep.lra_pass);
        assert_eq!(rep.alarm_level, TruePeakAlarmLevel::Critical);
        assert!(rep.integrated_deviation_lu > 0.0);
        assert!(rep.findings_zh.iter().any(|s| s.contains("偏离")));
        assert!(rep.findings_zh.iter().any(|s| s.contains("超出")));
    }

    assert_eq!(linear_to_db(0.0), SILENCE_FLOOR_DB);
    assert_eq!(energy_to_lufs(0.0), SILENCE_FLOOR_DB);
    assert_eq!(lufs_to_energy(-120.0), 0.0);
    assert_eq!(compute_fnv1a64(b"abc"), compute_fnv1a64(b"abc"));
    assert_ne!(compute_fnv1a64(b"abc"), compute_fnv1a64(b"abd"));
}
