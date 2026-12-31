use super::*;

fn sine_sample(sample_rate_hz: u32, freq_hz: f64, frame: usize, phase_rad: f64) -> f32 {
    let t = (frame as f64) / f64::from(sample_rate_hz);
    (2.0 * PI * freq_hz * t + phase_rad).sin() as f32
}

#[test]
fn config_validation_rejects_invalid_parameters_with_zh_errors() {
    let err_sr = match PhaseMonoConfig::with_sample_rate(4_000) {
        Err(e) => e,
        Ok(_) => return,
    };
    assert!(err_sr.to_string().contains("采样率无效"));

    let mut cfg = PhaseMonoConfig::default();
    cfg.window_ms = 5;
    let err_win = match PhaseMonoDetector::new(cfg) {
        Err(e) => e,
        Ok(_) => return,
    };
    assert!(err_win.to_string().contains("统计窗口时长无效"));

    let mut cfg_xo = PhaseMonoConfig::default();
    cfg_xo.low_crossover_hz = 2_500.0;
    cfg_xo.high_crossover_hz = 2_000.0;
    let err_xo = match PhaseMonoDetector::new(cfg_xo) {
        Err(e) => e,
        Ok(_) => return,
    };
    assert!(err_xo.to_string().contains("分频点无效"));

    let mut cfg_corr = PhaseMonoConfig::default();
    cfg_corr.global_warn_corr = 1.5;
    let err_corr = match PhaseMonoDetector::new(cfg_corr) {
        Err(e) => e,
        Ok(_) => return,
    };
    assert!(err_corr.to_string().contains("相位相关性阈值无效"));

    let mut cfg_side = PhaseMonoConfig::default();
    cfg_side.side_ratio_warn = -0.1;
    let err_side = match PhaseMonoDetector::new(cfg_side) {
        Err(e) => e,
        Ok(_) => return,
    };
    assert!(err_side.to_string().contains("侧声场能量比阈值无效"));

    let mut cfg_bal = PhaseMonoConfig::default();
    cfg_bal.lr_balance_warn = 0.0;
    let err_bal = match PhaseMonoDetector::new(cfg_bal) {
        Err(e) => e,
        Ok(_) => return,
    };
    assert!(err_bal.to_string().contains("左右声道失衡阈值无效"));

    let mut cfg_floor = PhaseMonoConfig::default();
    cfg_floor.energy_floor_db = 1.0;
    let err_floor = match PhaseMonoDetector::new(cfg_floor) {
        Err(e) => e,
        Ok(_) => return,
    };
    assert!(err_floor.to_string().contains("有效能量门限无效"));
}

#[test]
fn pure_mono_signal_has_plus_one_correlation_and_zero_side_energy() {
    let cfg = PhaseMonoConfig::with_sample_rate(48_000);
    assert!(cfg.is_ok());
    let Ok(cfg) = cfg else { return };
    let det = PhaseMonoDetector::new(cfg);
    assert!(det.is_ok());
    let Ok(mut det) = det else { return };

    for i in 0..48_000usize {
        let s = sine_sample(48_000, 440.0, i, 0.0) * 0.5;
        let _ = det.push_frame(s, s);
    }

    let report = det.report();
    assert_eq!(report.verdict, CompatVerdict::Pass);
    assert!((report.correlation - 1.0).abs() < 1.0e-5);
    assert!(report.side_energy < 1.0e-12);
    assert!(report.side_ratio < 1.0e-9);
    assert!(report.mono_loss_db.abs() < 1.0e-5);
    assert!(!report.low_band_phase_warning);
    assert!(!report.wide_stereo_imbalance);
    assert!(!report.anti_phase_detected);
    assert_eq!(report.alerts.count, 0);
}

#[test]
fn anti_phase_signal_triggers_fail_and_full_cancellation() {
    let Ok(cfg) = PhaseMonoConfig::with_sample_rate(48_000) else {
        abort_case();
        return;
    };
    let Ok(mut det) = PhaseMonoDetector::new(cfg) else {
        abort_case();
        return;
    };

    for i in 0..48_000usize {
        let s = sine_sample(48_000, 1_000.0, i, 0.0) * 0.5;
        let _ = det.push_frame(s, -s);
    }

    let report = det.report();
    assert_eq!(report.verdict, CompatVerdict::Fail);
    assert!(report.verdict.is_blocking());
    assert!((report.correlation + 1.0).abs() < 1.0e-5);
    assert!(report.side_ratio > 0.999);
    assert!(report.cancellation_ratio > 0.999);
    assert!(report.mono_loss_db <= MIN_DB_FLOOR + 1.0e-3);
    assert!(report.anti_phase_detected);
    assert!(report.wide_stereo_imbalance);
    assert!(report.alerts.contains(CompatAlertKind::GlobalAntiPhase));
    assert!(report.alerts.contains(CompatAlertKind::WideStereoImbalance));
}

#[test]
fn low_frequency_phase_inversion_triggers_low_band_warning() {
    let Ok(cfg) = PhaseMonoConfig::with_sample_rate(48_000) else {
        abort_case();
        return;
    };
    let Ok(mut det) = PhaseMonoDetector::new(cfg) else {
        abort_case();
        return;
    };

    for i in 0..48_000usize {
        let bass = sine_sample(48_000, 60.0, i, 0.0) * 0.3;
        let vocal = sine_sample(48_000, 1_000.0, i, 0.0) * 0.5;
        let _ = det.push_frame(bass + vocal, -bass + vocal);
    }

    let report = det.report();
    let low = report.bands[BandId::Low.index()];
    assert!(low.active);
    assert!(low.correlation < -0.5);
    assert!(report.low_band_phase_warning);
    assert!(report.alerts.contains(CompatAlertKind::LowBandPhaseWarning));
    assert!(
        report
            .alerts
            .contains(CompatAlertKind::LowBandMonoCancellation)
    );
    assert_eq!(report.verdict, CompatVerdict::Fail);
}

#[test]
fn lr_imbalance_triggers_wide_stereo_imbalance_flag() {
    let Ok(cfg) = PhaseMonoConfig::with_sample_rate(48_000) else {
        abort_case();
        return;
    };
    let Ok(mut det) = PhaseMonoDetector::new(cfg) else {
        abort_case();
        return;
    };

    for i in 0..24_000usize {
        let s = sine_sample(48_000, 500.0, i, 0.0) * 0.5;
        let _ = det.push_frame(s, s * 0.1);
    }

    let report = det.report();
    assert!(report.lr_balance < -0.5);
    assert!(report.wide_stereo_imbalance);
    assert!(report.alerts.contains(CompatAlertKind::WideStereoImbalance));
    assert_eq!(report.verdict, CompatVerdict::Warn);
}

#[test]
fn quadrature_signal_yields_near_zero_correlation_and_3db_mono_loss() {
    let Ok(cfg) = PhaseMonoConfig::with_sample_rate(48_000) else {
        abort_case();
        return;
    };
    let Ok(mut det) = PhaseMonoDetector::new(cfg) else {
        abort_case();
        return;
    };

    for i in 0..48_000usize {
        let l = sine_sample(48_000, 1_000.0, i, 0.0) * 0.5;
        let r = sine_sample(48_000, 1_000.0, i, PI * 0.5) * 0.5;
        let _ = det.push_frame(l, r);
    }

    let report = det.report();
    assert!(report.correlation.abs() < 1.0e-3);
    assert!((report.side_ratio - 0.5).abs() < 1.0e-3);
    assert!((report.mono_loss_db + 3.0103).abs() < 0.05);
}

#[test]
fn sanitize_flushes_nan_inf_and_denormals() {
    let Ok(cfg) = PhaseMonoConfig::with_sample_rate(48_000) else {
        abort_case();
        return;
    };
    let Ok(mut det) = PhaseMonoDetector::new(cfg) else {
        abort_case();
        return;
    };

    let _ = det.push_frame(f32::NAN, f32::INFINITY);
    let _ = det.push_frame(f32::NEG_INFINITY, 1.0e-38_f32);
    let _ = det.push_frame(-0.0_f32, -1.0e-35_f32);

    let stats = det.sanitize_stats();
    assert_eq!(stats.nan_count, 1);
    assert_eq!(stats.inf_count, 2);
    assert_eq!(stats.denormal_count, 2);
    assert_eq!(stats.total_events(), 5);

    let report = det.report();
    assert!(report.correlation.is_finite());
    assert!(report.mid_energy.is_finite());
    assert!(report.side_energy.is_finite());
    assert_eq!(report.correlation, 0.0);
    assert_eq!(report.verdict, CompatVerdict::Pass);
}

#[test]
fn block_size_invariance_and_digest_determinism() {
    let Ok(cfg) = PhaseMonoConfig::with_sample_rate(48_000) else {
        abort_case();
        return;
    };
    let Ok(mut det_single) = PhaseMonoDetector::new(cfg) else {
        abort_case();
        return;
    };
    let Ok(mut det_interleaved) = PhaseMonoDetector::new(cfg) else {
        abort_case();
        return;
    };
    let Ok(mut det_planar) = PhaseMonoDetector::new(cfg) else {
        abort_case();
        return;
    };

    let total = 20_000usize;
    let mut left = Vec::with_capacity(total);
    let mut right = Vec::with_capacity(total);
    let mut interleaved = Vec::with_capacity(total * 2);
    for i in 0..total {
        let l =
            sine_sample(48_000, 90.0, i, 0.0) * 0.25 + sine_sample(48_000, 880.0, i, 0.3) * 0.35;
        let r =
            sine_sample(48_000, 90.0, i, 0.4) * 0.25 + sine_sample(48_000, 880.0, i, 0.1) * 0.35;
        left.push(l);
        right.push(r);
        interleaved.push(l);
        interleaved.push(r);
        let _ = det_single.push_frame(l, r);
    }

    assert!(det_interleaved.process_interleaved(&interleaved).is_ok());
    assert!(det_planar.process_planar(&left, &right).is_ok());

    let r1 = det_single.report();
    let r2 = det_interleaved.report();
    let r3 = det_planar.report();
    assert_eq!(r1.fnv1a64_digest, r2.fnv1a64_digest);
    assert_eq!(r1.fnv1a64_digest, r3.fnv1a64_digest);
    assert_eq!(r1.fnv1a64_digest, r1.compute_digest());
}

#[test]
fn multi_sample_rate_window_counts_are_deterministic() {
    for rate in [44_100u32, 48_000u32, 96_000u32] {
        let Ok(cfg) = PhaseMonoConfig::with_sample_rate(rate) else {
            abort_case();
            return;
        };
        let Ok(mut det) = PhaseMonoDetector::new(cfg) else {
            abort_case();
            return;
        };
        let expected_win = u64::from(rate) * 300 / 1_000;
        assert_eq!(det.window_frames(), expected_win);
        let frames = (expected_win * 2) as usize;
        for i in 0..frames {
            let s = sine_sample(rate, 440.0, i, 0.0) * 0.4;
            let _ = det.push_frame(s, s);
        }
        let report = det.report();
        assert_eq!(report.completed_windows, 2);
        assert_eq!(report.warning_windows, 0);
        assert_eq!(report.failing_windows, 0);
        assert!(det.last_window().is_some());
    }
}

#[test]
fn planar_and_interleaved_reject_bad_lengths_with_zh_errors() {
    let Ok(cfg) = PhaseMonoConfig::with_sample_rate(48_000) else {
        abort_case();
        return;
    };
    let Ok(mut det) = PhaseMonoDetector::new(cfg) else {
        abort_case();
        return;
    };

    let err_planar = det.process_planar(&[0.0; 4], &[0.0; 3]);
    assert!(matches!(
        err_planar,
        Err(PhaseMonoError::ChannelLengthMismatch {
            left_len: 4,
            right_len: 3
        })
    ));
    if let Err(e) = err_planar {
        assert!(e.to_string().contains("左右声道缓冲长度不一致"));
    }

    let err_interleaved = det.process_interleaved(&[0.0; 5]);
    assert!(matches!(
        err_interleaved,
        Err(PhaseMonoError::OddInterleavedLength { len: 5 })
    ));
    if let Err(e) = err_interleaved {
        assert!(e.to_string().contains("交错立体声缓冲长度必须为偶数"));
    }
}

#[test]
fn reset_clears_accumulators_and_digest_matches_fresh_detector() {
    let Ok(cfg) = PhaseMonoConfig::with_sample_rate(48_000) else {
        abort_case();
        return;
    };
    let Ok(mut det) = PhaseMonoDetector::new(cfg) else {
        abort_case();
        return;
    };
    let Ok(fresh) = PhaseMonoDetector::new(cfg) else {
        abort_case();
        return;
    };

    let _ = det.push_frame(0.5, -0.5);
    let _ = det.push_frame(f32::NAN, 0.2);
    det.reset();

    assert_eq!(det.report().fnv1a64_digest, fresh.report().fnv1a64_digest);
    assert_eq!(det.sanitize_stats().total_events(), 0);
    assert_eq!(det.report().total_frames, 0);
    assert_eq!(det.report().completed_windows, 0);
}

#[inline]
fn abort_case() {
    assert_eq!(0, 1);
}
