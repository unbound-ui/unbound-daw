use super::*;

fn base_config() -> AsrcConfig {
    AsrcConfig {
        input_rate_hz: 44_100,
        output_rate_hz: 48_000,
        block_frames: 128,
        ring_capacity_frames: 2_048,
        low_watermark_frames: 512,
        target_fill_frames: 1_024,
        high_watermark_frames: 1_536,
        max_drift_ppm: 500.0,
        max_ratio_step_ppm: 40.0,
        loop_gain_kp: 1.0,
        filter_taps: 15,
        phase_mode: PhaseMode::LinearOdd,
        max_phase_error_deg: 0.5,
        max_group_delay_ripple_samples: 0.1,
    }
}

#[test]
fn config_validation_and_derived_metrics() {
    let cfg = base_config();
    assert!(cfg.validate().is_ok());
    let ratio = cfg.nominal_ratio();
    assert!(ratio.is_ok());
    if let Ok(r) = ratio {
        assert!((r - 44_100.0 / 48_000.0).abs() < 1e-12);
    }
    assert_eq!(cfg.expected_group_delay_samples(), Ok(7.0));
    let dur = cfg.block_duration_ms();
    assert!(dur.is_ok());
    if let Ok(ms) = dur {
        assert!((ms - (128.0 / 48_000.0) * 1_000.0).abs() < 1e-9);
    }
}

#[test]
fn invalid_configs_return_chinese_errors() {
    let mut cfg = base_config();
    cfg.input_rate_hz = 1_000;
    let err = cfg.validate().err();
    assert!(matches!(err, Some(AsrcError::InvalidSampleRate { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let mut cfg = base_config();
    cfg.ring_capacity_frames = 256;
    let err = cfg.validate().err();
    assert!(matches!(err, Some(AsrcError::InvalidBufferCapacity { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("容量"));
    }

    let mut cfg = base_config();
    cfg.target_fill_frames = 200;
    let err = cfg.validate().err();
    assert!(matches!(err, Some(AsrcError::InvalidTargetFill { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("水位"));
    }

    let mut cfg = base_config();
    cfg.filter_taps = 14;
    let err = cfg.validate().err();
    assert!(matches!(err, Some(AsrcError::InvalidFilterTaps { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("抽头"));
    }

    let mut cfg = base_config();
    cfg.max_drift_ppm = f64::NAN;
    let err = cfg.validate().err();
    assert!(matches!(err, Some(AsrcError::InvalidDriftLimit { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("漂移"));
    }
}

#[test]
fn scheduler_tracks_zones_and_slew_limits() {
    let mut sched = match AsrcScheduler::new(base_config()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    assert_eq!(sched.fill_frames(), 1_024);
    assert!((sched.fill_ratio() - 0.5).abs() < 1e-12);
    assert_eq!(sched.classify_zone(100), BufferZone::UnderrunRisk);
    assert_eq!(sched.classify_zone(400), BufferZone::Low);
    assert_eq!(sched.classify_zone(1_024), BufferZone::Nominal);
    assert_eq!(sched.classify_zone(1_600), BufferZone::High);
    assert_eq!(sched.classify_zone(1_900), BufferZone::OverrunRisk);

    let push_res = sched.push_input_frames(600);
    assert_eq!(push_res, Ok(1_624));
    let step = sched.plan_block(128);
    assert!(step.is_ok());
    if let Ok(s) = step {
        assert_eq!(s.zone, BufferZone::High);
        assert_eq!(s.action, ScheduleAction::CatchUp);
        assert!(s.clamped_drift_ppm > 0.0);
        assert!(s.clamped_drift_ppm <= 40.0 + 1e-12);
        assert!(s.digest_fnv64 != 0);
    }

    sched.reset();
    assert_eq!(sched.fill_frames(), 1_024);
    assert_eq!(sched.overrun_count(), 0);
    assert_eq!(sched.underrun_count(), 0);
}

#[test]
fn scheduler_detects_overflow_and_underflow() {
    let mut sched = match AsrcScheduler::new(base_config()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let ovf = sched.push_input_frames(1_200);
    assert!(matches!(ovf, Err(AsrcError::BufferOverflow { .. })));
    assert_eq!(sched.overrun_count(), 1);
    if let Err(e) = ovf {
        assert!(e.to_string().contains("上溢"));
    }

    let udf = sched.pop_output_frames(1_200, 128);
    assert!(matches!(udf, Err(AsrcError::BufferUnderflow { .. })));
    assert_eq!(sched.underrun_count(), 1);
    if let Err(e) = udf {
        assert!(e.to_string().contains("下溢"));
    }
}

#[test]
fn scheduler_timeline_is_deterministic() {
    let inputs = [118_usize, 118, 117, 118, 118, 117];
    let outputs = [128_usize; 6];
    let mut a = match AsrcScheduler::new(base_config()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let mut b = match AsrcScheduler::new(base_config()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let ra = a.schedule_timeline(&inputs, &outputs);
    let rb = b.schedule_timeline(&inputs, &outputs);
    assert_eq!(ra, rb);
    if let Ok(steps) = ra {
        assert_eq!(steps.len(), 6);
        assert!(steps.iter().all(|s| s.zone == BufferZone::Nominal));
        assert!(steps.iter().all(|s| s.action == ScheduleAction::Hold));
    }
}

#[test]
fn phase_linearity_passes_for_symmetric_linear_phase_fir() {
    let cfg = base_config();
    let delay = 7.0_f64;
    let points: Vec<PhasePoint> = (0..=8)
        .map(|i| {
            let f = i as f64 * 0.1;
            PhasePoint {
                freq_norm: f,
                phase_rad: -std::f64::consts::PI * f * delay,
            }
        })
        .collect();
    let taps = [
        0.01, 0.02, 0.04, 0.06, 0.08, 0.10, 0.12, 0.14, 0.12, 0.10, 0.08, 0.06, 0.04, 0.02, 0.01,
    ];
    let report = evaluate_phase_linearity(&cfg, &points, Some(&taps));
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.is_linear_phase);
        assert_eq!(r.fir_symmetric, Some(true));
        assert!(r.max_phase_error_deg < 1e-9);
        assert!(r.max_group_delay_ripple_samples < 1e-9);
        assert_eq!(r.point_count, 9);
        assert_eq!(r.band_summary.len(), 4);
        assert!(r.digest_fnv64 != 0);
    }
}

#[test]
fn phase_linearity_rejects_asymmetric_taps_and_bad_frequencies() {
    let cfg = base_config();
    let delay = 7.0_f64;
    let points = [
        PhasePoint {
            freq_norm: 0.1,
            phase_rad: -std::f64::consts::PI * 0.1 * delay,
        },
        PhasePoint {
            freq_norm: 0.3,
            phase_rad: -std::f64::consts::PI * 0.3 * delay,
        },
    ];
    let mut bad_taps = [
        0.01, 0.02, 0.04, 0.06, 0.08, 0.10, 0.12, 0.14, 0.12, 0.10, 0.08, 0.06, 0.04, 0.02, 0.01,
    ];
    bad_taps[0] = 0.09;
    let report = evaluate_phase_linearity(&cfg, &points, Some(&bad_taps));
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.fir_symmetric, Some(false));
        assert!(!r.is_linear_phase);
    }

    let non_mono = [
        PhasePoint {
            freq_norm: 0.4,
            phase_rad: 0.0,
        },
        PhasePoint {
            freq_norm: 0.4,
            phase_rad: 0.0,
        },
    ];
    let err = evaluate_phase_linearity(&cfg, &non_mono, None);
    assert!(matches!(err, Err(AsrcError::NonMonotonicFrequency { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("严格递增"));
    }

    let empty = evaluate_phase_linearity(&cfg, &[], None);
    assert!(matches!(empty, Err(AsrcError::EmptyPhaseResponse)));
    if let Err(e) = empty {
        assert!(e.to_string().contains("为空"));
    }

    let mismatch = evaluate_phase_linearity(&cfg, &points, Some(&[0.5, 0.5]));
    assert!(matches!(mismatch, Err(AsrcError::TapCountMismatch { .. })));
}
