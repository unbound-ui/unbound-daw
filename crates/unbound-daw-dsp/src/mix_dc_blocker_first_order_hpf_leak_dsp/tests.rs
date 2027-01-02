use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    abs_f64(a - b) <= tol
}

#[test]
fn config_from_cutoff_round_trips() {
    let cfg = match DcBlockerConfig::from_cutoff_hz(48_000.0, 20.0, DcBlockerMode::Standard) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let eff = cfg.effective_cutoff_hz();
    assert!(approx_eq(eff, 20.0, 1.0e-6), "eff={}", eff);
    assert!(cfg.pole_r() > 0.997 && cfg.pole_r() < 0.998);
}

#[test]
fn config_rejects_invalid_inputs() {
    assert_eq!(
        DcBlockerConfig::from_pole_coefficient(0.0, 0.995, DcBlockerMode::Standard),
        Err(DcBlockerError::InvalidSampleRate)
    );
    assert_eq!(
        DcBlockerConfig::from_pole_coefficient(48_000.0, 1.0, DcBlockerMode::Standard),
        Err(DcBlockerError::InvalidPoleCoefficient)
    );
    assert_eq!(
        DcBlockerConfig::from_cutoff_hz(48_000.0, 24_000.0, DcBlockerMode::Standard),
        Err(DcBlockerError::InvalidCutoffFrequency)
    );
    assert_eq!(
        DcBlockerConfig::from_settling_time_ms(48_000.0, -5.0, 0.01, DcBlockerMode::Standard),
        Err(DcBlockerError::InvalidSettlingTime)
    );
    assert_eq!(
        DcBlockerConfig::from_settling_time_ms(48_000.0, 50.0, 1.0, DcBlockerMode::Standard),
        Err(DcBlockerError::InvalidResidualRatio)
    );
}

#[test]
fn step_response_matches_analytical_decay() {
    let cfg = match DcBlockerConfig::from_pole_coefficient(48_000.0, 0.995, DcBlockerMode::Standard)
    {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let mut state = DcBlockerState::new();
    let step = 0.75;
    for i in 0..500 {
        let y = state.process_sample(&cfg, step);
        let expected = cfg.step_response_sample(step, i);
        assert!(
            approx_eq(y, expected, 1.0e-12),
            "i={} y={} exp={}",
            i,
            y,
            expected
        );
    }
    assert_eq!(state.processed_samples(), 500);
}

#[test]
fn nyquist_normalized_mode_has_unit_gain_at_nyquist() {
    let cfg = match DcBlockerConfig::from_pole_coefficient(
        44_100.0,
        0.995,
        DcBlockerMode::NyquistNormalized,
    ) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let mag_nyq = cfg.magnitude_response(22_050.0);
    assert!(approx_eq(mag_nyq, 1.0, 1.0e-10), "mag_nyq={}", mag_nyq);
    let mag_dc = cfg.magnitude_response(0.0);
    assert!(approx_eq(mag_dc, 0.0, 1.0e-12), "mag_dc={}", mag_dc);
}

#[test]
fn settling_time_design_converges_as_specified() {
    let target_ms = 80.0;
    let target_ratio = 0.01;
    let cfg = match DcBlockerConfig::from_settling_time_ms(
        48_000.0,
        target_ms,
        target_ratio,
        DcBlockerMode::Standard,
    ) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let actual_ms = match cfg.settling_time_ms(target_ratio) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(
        actual_ms >= target_ms - 0.1 && actual_ms <= target_ms + 0.1,
        "actual={}",
        actual_ms
    );
    let n = match cfg.settling_samples(target_ratio) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let residual = cfg.residual_ratio_after(n);
    assert!(residual <= target_ratio, "residual={}", residual);
}

#[test]
fn processor_removes_dc_offset_from_sine_wave() {
    let sr = 48_000.0;
    let cfg = match DcBlockerConfig::from_cutoff_hz(sr, 15.0, DcBlockerMode::NyquistNormalized) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let mut proc = DcBlockerProcessor::new(cfg);
    let mut buf = [0.0; 4800];
    let dc = 0.4;
    for (i, sample) in buf.iter_mut().enumerate() {
        *sample = dc + 0.5 * sin_f64(TAU * 440.0 * (i as f64) / sr);
    }
    let res = proc.process_buffer_checked(&mut buf);
    assert!(res.is_ok());
    let tail_dc = match DcBlockerProcessor::measure_mean_dc(&buf[3800..4800]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(abs_f64(tail_dc) < 0.005, "tail_dc={}", tail_dc);
}

#[test]
fn processor_rejects_non_finite_and_empty_buffers() {
    let cfg = match DcBlockerConfig::from_pole_coefficient(48_000.0, 0.995, DcBlockerMode::Standard)
    {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let mut proc = DcBlockerProcessor::new(cfg);
    let mut empty: [f64; 0] = [];
    assert_eq!(
        proc.process_buffer_checked(&mut empty),
        Err(DcBlockerError::EmptyBuffer)
    );
    let mut bad = [0.1, f64::NAN, 0.2];
    assert_eq!(
        proc.process_buffer_checked(&mut bad),
        Err(DcBlockerError::NonFiniteSample)
    );
    assert_eq!(proc.state().processed_samples(), 0);
}

#[test]
fn stereo_blocker_processes_channels_independently() {
    let cfg = match DcBlockerConfig::from_pole_coefficient(48_000.0, 0.995, DcBlockerMode::Standard)
    {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let mut stereo = StereoDcBlocker::new(cfg);
    let mut left = [0.5; 1024];
    let mut right = [-0.5; 1024];
    assert!(stereo.process_planar(&mut left, &mut right).is_ok());
    assert!(approx_eq(left[1023], -right[1023], 1.0e-12));
    assert!(abs_f64(left[1023]) < 0.005);
}

#[test]
fn convergence_report_and_phase_response_are_consistent() {
    let cfg = match DcBlockerConfig::from_cutoff_hz(48_000.0, 10.0, DcBlockerMode::Standard) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let report = analyze_convergence(&cfg);
    assert!(report.settling_samples_60db > report.settling_samples_40db);
    assert!(report.residual_after_100ms < report.residual_after_10ms);
    let phase_low = cfg.phase_response_rad(5.0);
    let phase_high = cfg.phase_response_rad(10_000.0);
    assert!(phase_low > phase_high);
    assert!(abs_f64(phase_high) < 0.05);
}

#[test]
fn math_helpers_and_display_messages_hold() {
    assert!(approx_eq(exp_f64(0.0), 1.0, 1.0e-15));
    assert!(approx_eq(ln_f64(exp_f64(2.5)), 2.5, 1.0e-12));
    assert!(approx_eq(sqrt_f64(9.0), 3.0, 1.0e-14));
    assert!(approx_eq(sin_f64(PI * 0.5), 1.0, 1.0e-14));
    assert!(approx_eq(cos_f64(PI), -1.0, 1.0e-14));
    let msg = format!("{}", DcBlockerError::InvalidPoleCoefficient);
    assert!(msg.contains("极点泄漏系数"));
}
