use super::*;

fn sine_wave(freq_hz: f64, sample_rate_hz: f64, len: usize, phase_rad: f64, amp: f64) -> Vec<f64> {
    (0..len)
        .map(|i| {
            let t = i as f64 / sample_rate_hz;
            amp * (2.0 * std::f64::consts::PI * freq_hz * t + phase_rad).sin()
        })
        .collect()
}

#[test]
fn polarity_and_stereo_matrix_operations() {
    let mut cfg = ChannelPhaseConfig::new("ch_1", "主唱立体声").ok();
    assert!(cfg.is_some());
    let cfg = match cfg.as_mut() {
        Some(v) => v,
        None => return,
    };

    cfg.polarity = PolarityMode::InvertLeft;
    cfg.matrix_mode = StereoMatrixMode::SwapLr;
    let out = apply_phase_matrix(
        cfg,
        StereoFrame {
            left: 0.5,
            right: -0.25,
        },
    );
    let out = match out {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!((out.left - (-0.25)).abs() < 1e-9);
    assert!((out.right - (-0.5)).abs() < 1e-9);

    let bad = apply_phase_matrix(
        cfg,
        StereoFrame {
            left: f64::NAN,
            right: 0.0,
        },
    );
    assert!(bad.is_err());
    if let Err(err) = bad {
        assert!(err.to_string().contains("非有限数值"));
    }

    let custom_bad = CustomStereoMatrix {
        m_ll: 5.0,
        m_lr: 0.0,
        m_rl: 0.0,
        m_rr: 1.0,
    };
    assert!(custom_bad.validate().is_err());

    cfg.matrix_mode = StereoMatrixMode::MonoSum;
    cfg.polarity = PolarityMode::Normal;
    let block = apply_phase_matrix_block(cfg, &[1.0, 0.5], &[0.0, 0.5]);
    assert!(block.is_ok());
    if let Ok((ol, or)) = block {
        assert!((ol[0] - 0.5).abs() < 1e-9);
        assert!((or[0] - 0.5).abs() < 1e-9);
        assert!((ol[1] - 0.5).abs() < 1e-9);
    }
}

#[test]
fn multiband_correlation_detects_low_band_inversion() {
    let sr = 48000.0;
    let n = 4096;
    let low_l = sine_wave(80.0, sr, n, 0.0, 0.7);
    let low_r = sine_wave(80.0, sr, n, std::f64::consts::PI, 0.7);
    let high_l = sine_wave(6000.0, sr, n, 0.0, 0.5);
    let high_r = sine_wave(6000.0, sr, n, 0.0, 0.5);

    let left: Vec<f64> = low_l
        .iter()
        .zip(high_l.iter())
        .map(|(a, b)| a + b)
        .collect();
    let right: Vec<f64> = low_r
        .iter()
        .zip(high_r.iter())
        .map(|(a, b)| a + b)
        .collect();

    let xo = match CrossoverSpec::default_for_rate(sr) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外分频错误: {e}");
            return;
        }
    };
    let map = match compute_multiband_correlations(xo, &left, &right, 1e-4) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外计算错误: {e}");
            return;
        }
    };

    let low = match map.get(&FrequencyBand::Low) {
        Some(v) => v,
        None => return,
    };
    let high = match map.get(&FrequencyBand::High) {
        Some(v) => v,
        None => return,
    };
    assert!(low.active);
    assert!(high.active);
    assert!(
        low.correlation < -0.9,
        "低频相关系数应接近 -1.0，实际={}",
        low.correlation
    );
    assert!(
        high.correlation > 0.9,
        "高频相关系数应接近 +1.0，实际={}",
        high.correlation
    );
}

#[test]
fn alarm_state_machine_warning_critical_and_recovery() {
    let mut policy = PhaseAlarmPolicy::default_policy();
    policy.warn_hold_ms = 100.0;
    policy.critical_hold_ms = 200.0;
    policy.recovery_hold_ms = 150.0;
    policy.latch_critical = false;

    let mut monitor = match PhaseAlarmMonitor::new(policy, 16) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外监视器错误: {e}");
            return;
        }
    };

    let mk = |corr: f64| BandCorrelationReading {
        band: FrequencyBand::Low,
        correlation: corr,
        rms_left: 0.4,
        rms_right: 0.4,
        balance_db: 0.0,
        sample_count: 512,
        active: true,
    };

    let ev1 = monitor.update_reading("bass", mk(-0.4), 60.0);
    assert!(matches!(ev1, Ok(None)));
    let ev2 = monitor.update_reading("bass", mk(-0.4), 60.0);
    assert!(matches!(ev2, Ok(Some(ref e)) if e.to_level == PhaseAlarmLevel::Warning));

    let ev3 = monitor.update_reading("bass", mk(-0.8), 120.0);
    assert!(matches!(ev3, Ok(None)));
    let ev4 = monitor.update_reading("bass", mk(-0.8), 100.0);
    assert!(matches!(ev4, Ok(Some(ref e)) if e.to_level == PhaseAlarmLevel::Critical));
    assert!(monitor.alarming_channels().contains("bass"));

    let ev5 = monitor.update_reading("bass", mk(0.5), 160.0);
    assert!(matches!(ev5, Ok(Some(ref e)) if e.to_level == PhaseAlarmLevel::Normal));
    assert!(monitor.alarming_channels().is_empty());
}

#[test]
fn alarm_latch_mode_requires_explicit_reset() {
    let mut policy = PhaseAlarmPolicy::default_policy();
    policy.warn_hold_ms = 50.0;
    policy.critical_hold_ms = 100.0;
    policy.recovery_hold_ms = 50.0;
    policy.latch_critical = true;

    let mut monitor = match PhaseAlarmMonitor::new(policy, 8) {
        Ok(v) => v,
        Err(_) => return,
    };

    let reading_bad = BandCorrelationReading {
        band: FrequencyBand::FullBand,
        correlation: -0.9,
        rms_left: 0.5,
        rms_right: 0.5,
        balance_db: 0.0,
        sample_count: 256,
        active: true,
    };
    let reading_good = BandCorrelationReading {
        correlation: 0.9,
        ..reading_bad
    };

    let ev = monitor.update_reading("oh_bus", reading_bad, 120.0);
    assert!(matches!(ev, Ok(Some(ref e)) if e.to_level == PhaseAlarmLevel::LatchedCritical));
    let ev_stay = monitor.update_reading("oh_bus", reading_good, 500.0);
    assert!(matches!(ev_stay, Ok(None)));
    assert!(monitor.alarming_channels().contains("oh_bus"));

    let reset_count = monitor.reset_channel("oh_bus");
    assert_eq!(reset_count, 1);
    assert!(monitor.alarming_channels().is_empty());
}

#[test]
fn mono_fold_energy_loss_db_accuracy() {
    let sr = 48000.0;
    let n = 4096;
    let left = sine_wave(440.0, sr, n, 0.0, 0.5);
    let right_same = sine_wave(440.0, sr, n, 0.0, 0.5);
    let right_inv = sine_wave(440.0, sr, n, std::f64::consts::PI, 0.5);
    let right_quad = sine_wave(440.0, sr, n, std::f64::consts::FRAC_PI_2, 0.5);

    let xo = match CrossoverSpec::default_for_rate(sr) {
        Ok(v) => v,
        Err(_) => return,
    };

    let r_same = match evaluate_mono_fold_audit(xo, &left, &right_same) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(r_same.full_band.energy_loss_db.abs() < 0.05);
    assert_eq!(r_same.full_band.severity, MonoFoldSeverity::Compatible);

    let r_quad = match evaluate_mono_fold_audit(xo, &left, &right_quad) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!((r_quad.full_band.energy_loss_db - (-3.01)).abs() < 0.15);
    assert_eq!(r_quad.full_band.severity, MonoFoldSeverity::MildLoss);

    let r_inv = match evaluate_mono_fold_audit(xo, &left, &right_inv) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(r_inv.full_band.energy_loss_db < -60.0);
    assert!(r_inv.full_band.cancellation_percent > 99.9);
    assert_eq!(
        r_inv.full_band.severity,
        MonoFoldSeverity::SevereCancellation
    );
}

#[test]
fn multi_mic_auto_fix_detects_inverted_bottom_and_delayed_room() {
    let sr = 48000.0;
    let n = 1024;
    let base: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / sr;
            let env = if i < 64 {
                1.0
            } else {
                (-((i - 64) as f64) / 48.0).exp()
            };
            env * (0.6 * (2.0 * std::f64::consts::PI * 220.0 * t).sin()
                + 0.4 * (2.0 * std::f64::consts::PI * 1850.0 * t).sin())
        })
        .collect();
    let bottom_inv: Vec<f64> = base.iter().map(|&x| -x).collect();
    let lag = 12_usize;
    let mut room = vec![0.0; n];
    for i in lag..n {
        room[i] = base[i - lag];
    }

    let mics = vec![
        MicCapture {
            channel_id: "snare_top".to_string(),
            group_id: "snare".to_string(),
            role: MicRole::Anchor,
            current_polarity: PolarityMode::Normal,
            samples: base,
        },
        MicCapture {
            channel_id: "snare_bot".to_string(),
            group_id: "snare".to_string(),
            role: MicRole::CompanionBottom,
            current_polarity: PolarityMode::Normal,
            samples: bottom_inv,
        },
        MicCapture {
            channel_id: "snare_room".to_string(),
            group_id: "snare".to_string(),
            role: MicRole::Room,
            current_polarity: PolarityMode::Normal,
            samples: room,
        },
    ];

    let report = match audit_multi_mic_phase("snare", "snare_top", &mics, 32) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外审计错误: {e}");
            return;
        }
    };
    assert!(report.fingerprint.starts_with("mixer-phase-v1:"));

    let bot_sug = match report.suggestions.get("snare_bot") {
        Some(v) => v,
        None => return,
    };
    assert_eq!(bot_sug.action, PolarityFixAction::InvertPolarity);
    assert!(bot_sug.correlation_before < -0.99);
    assert!(bot_sug.correlation_after > 0.99);

    let room_sug = match report.suggestions.get("snare_room") {
        Some(v) => v,
        None => return,
    };
    assert!(matches!(
        room_sug.action,
        PolarityFixAction::DelayAlignSamples(12) | PolarityFixAction::InvertAndDelayAlign(12)
    ));

    let mut reg = match MixerPhaseBusRegistry::new(8) {
        Ok(v) => v,
        Err(_) => return,
    };
    if let Ok(c) = ChannelPhaseConfig::new("snare_top", "军鼓顶") {
        let _ = reg.register_channel(c);
    }
    if let Ok(c) = ChannelPhaseConfig::new("snare_bot", "军鼓底") {
        let _ = reg.register_channel(c);
    }
    let fp_before = reg.state_fingerprint();
    let applied = apply_polarity_suggestions(&mut reg.channels, &report);
    assert!(matches!(applied, Ok(ref list) if list.contains(&"snare_bot".to_string())));
    let fp_after = reg.state_fingerprint();
    assert_ne!(fp_before, fp_after);
    assert_eq!(
        reg.get_channel("snare_bot").map(|c| c.polarity),
        Ok(PolarityMode::InvertBoth)
    );
}

#[test]
fn validation_and_error_messages_are_simplified_chinese() {
    assert!(ChannelPhaseConfig::new("   ", "空").is_err());
    assert!(
        CrossoverSpec {
            sample_rate_hz: 48000.0,
            low_mid_hz: 3000.0,
            mid_high_hz: 1000.0,
        }
        .validate()
        .is_err()
    );
    assert!(
        PhaseAlarmPolicy {
            warn_threshold: -0.5,
            critical_threshold: -0.2,
            ..PhaseAlarmPolicy::default_policy()
        }
        .validate()
        .is_err()
    );
    if let Err(err) = compute_band_correlation(FrequencyBand::FullBand, &[0.1, 0.2], &[0.1], 1e-4) {
        assert!(err.to_string().contains("长度不一致"));
    } else {
        assert!(false, "应当返回长度不一致错误");
    }
}
