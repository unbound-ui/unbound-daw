use super::*;

fn sample_sin(phase: f64) -> f64 {
    let two_pi = 2.0 * core::f64::consts::PI;
    let mut a = phase;
    if a >= two_pi {
        let k = (a / two_pi) as u64;
        a -= (k as f64) * two_pi;
    }
    let x = a - core::f64::consts::PI;
    let mut s = x;
    let mut t = x;
    let x2 = x * x;
    for k in 1..=10 {
        let n = (2 * k) as f64;
        let m = (2 * k + 1) as f64;
        t *= -x2 / (n * m);
        s += t;
    }
    -s
}

#[test]
fn validates_config_boundaries() {
    assert_eq!(
        DcBlockerConfig::new(500.0, 20.0),
        Err(DcBlockerError::InvalidSampleRate)
    );
    assert_eq!(
        DcBlockerConfig::new(f64::NAN, 20.0),
        Err(DcBlockerError::InvalidSampleRate)
    );
    assert_eq!(
        DcBlockerConfig::new(48_000.0, 0.1),
        Err(DcBlockerError::InvalidCutoffHz)
    );
    assert_eq!(
        DcBlockerConfig::new(48_000.0, 24_000.0),
        Err(DcBlockerError::InvalidCutoffHz)
    );
    let ok = DcBlockerConfig::new(48_000.0, 20.0);
    assert!(ok.is_ok());
    if let Ok(cfg) = ok {
        assert_eq!(
            cfg.with_convergence_rate(0.0),
            Err(DcBlockerError::InvalidConvergenceRate)
        );
        assert_eq!(
            cfg.with_convergence_rate(1.5),
            Err(DcBlockerError::InvalidConvergenceRate)
        );
    }
    assert_eq!(
        OnePoleDcBlocker::from_pole_radius(48_000.0, 1.0),
        Err(DcBlockerError::InvalidPoleRadius)
    );
    assert_eq!(
        OnePoleDcBlocker::from_pole_radius(48_000.0, 0.2),
        Err(DcBlockerError::InvalidPoleRadius)
    );
}

#[test]
fn removes_pure_dc_offset_monotonically_without_overshoot() {
    let cfg = match DcBlockerConfig::new(48_000.0, 20.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut blocker = match OnePoleDcBlocker::new(cfg) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    let step = 0.75;
    let mut prev = f64::INFINITY;
    let mut final_out = 0.0;
    for _ in 0..8000 {
        let y = blocker.process_sample(step);
        assert!(y >= 0.0);
        assert!(y <= step + 1.0e-12);
        assert!(y <= prev + 1.0e-12);
        prev = y;
        final_out = y;
    }
    assert!(final_out < 1.0e-6);
    assert!(abs_f64(blocker.dc_estimate() - step) < 1.0e-6);
}

#[test]
fn seed_first_sample_eliminates_turn_on_transient() {
    let base = match DcBlockerConfig::new(48_000.0, 20.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let cfg = base.with_seed_first_sample(true);
    let mut blocker = match OnePoleDcBlocker::new(cfg) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    for _ in 0..2000 {
        let y = blocker.process_sample(0.65);
        assert!(abs_f64(y) < 1.0e-12);
    }
}

#[test]
fn pole_converges_smoothly_on_sample_rate_change() {
    let base = match DcBlockerConfig::new(48_000.0, 25.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let cfg = match base.with_convergence_rate(0.1) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut blocker = match OnePoleDcBlocker::new(cfg) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    let initial_pole = blocker.telemetry().current_pole;
    assert!(blocker.set_sample_rate(96_000.0).is_ok());
    let mid_target = blocker.telemetry().target_pole;
    assert!(mid_target > initial_pole);
    let mut prev_err = blocker.telemetry().pole_error;
    for _ in 0..300 {
        let _ = blocker.process_sample(0.1);
        let cur_err = blocker.telemetry().pole_error;
        assert!(cur_err <= prev_err + 1.0e-12);
        prev_err = cur_err;
    }
    let tel = blocker.telemetry();
    assert!(tel.is_converged);
    assert!(abs_f64(tel.current_pole - mid_target) <= 1.0e-7);
}

#[test]
fn preserves_passband_sine_and_attenuates_dc() {
    let sr = 48_000.0;
    let freq = 1000.0;
    let dc = 0.4;
    let amp = 0.5;
    let cfg = match DcBlockerConfig::new(sr, 15.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut blocker = match OnePoleDcBlocker::new(cfg) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    let total = 16_800;
    let skip = 12_000;
    let mut sum = 0.0;
    let mut sum_sq = 0.0;
    for n in 0..total {
        let phase = 2.0 * core::f64::consts::PI * freq * (n as f64) / sr;
        let x = dc + amp * sample_sin(phase);
        let y = blocker.process_sample(x);
        if n >= skip {
            sum += y;
            sum_sq += y * y;
        }
    }
    let count = (total - skip) as f64;
    let mean = sum / count;
    let rms = sqrt_approx(sum_sq / count);
    let expected_rms = amp / sqrt_approx(2.0);
    assert!(abs_f64(mean) < 1.0e-4);
    assert!(abs_f64(rms - expected_rms) < 0.01);
}

#[test]
fn sample_rate_adaptive_response_stays_consistent() {
    let cfg_48 = match DcBlockerConfig::new(48_000.0, 20.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let cfg_96 = match DcBlockerConfig::new(96_000.0, 20.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let b48 = match OnePoleDcBlocker::new(cfg_48) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    let b96 = match OnePoleDcBlocker::new(cfg_96) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    let m48 = b48.magnitude_response_at(20.0);
    let m96 = b96.magnitude_response_at(20.0);
    assert!(abs_f64(m48 - m96) < 0.005);
    assert!(b48.magnitude_response_at(0.0) == 0.0);
    assert!(abs_f64(b48.magnitude_response_at(24_000.0) - 1.0) < 1.0e-9);
    assert!(m48 > 0.65 && m48 < 0.76);
}

#[test]
fn sanitizes_non_finite_samples_and_reports_checked_error() {
    let cfg = DcBlockerConfig::standard_48khz();
    let mut blocker = match OnePoleDcBlocker::new(cfg) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    assert_eq!(
        blocker.process_sample_checked(f64::NAN),
        Err(DcBlockerError::NonFiniteSample)
    );
    assert_eq!(
        blocker.process_sample_checked(f64::INFINITY),
        Err(DcBlockerError::NonFiniteSample)
    );
    let y1 = blocker.process_sample(f64::NAN);
    let y2 = blocker.process_sample(f64::NEG_INFINITY);
    assert!(y1.is_finite());
    assert!(y2.is_finite());
    assert_eq!(blocker.telemetry().non_finite_sanitized, 2);
}

#[test]
fn handles_block_and_multichannel_bank_operations() {
    let cfg = DcBlockerConfig::standard_48khz();
    let mut blocker = match OnePoleDcBlocker::new(cfg) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    let src = [0.5; 4];
    let mut dst = [0.0; 3];
    assert_eq!(
        blocker.process_block(&src, &mut dst),
        Err(DcBlockerError::InvalidBlockLength)
    );

    let mut bank: DcBlockerBank<2> = match DcBlockerBank::new(cfg) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    let mut odd_buf = [0.1, 0.2, 0.3];
    assert_eq!(
        bank.process_interleaved_in_place(&mut odd_buf),
        Err(DcBlockerError::InvalidBlockLength)
    );
    let mut stereo = [0.5, -0.5, 0.5, -0.5, 0.5, -0.5];
    assert!(bank.process_interleaved_in_place(&mut stereo).is_ok());
    assert!(stereo[0] > 0.0);
    assert!(stereo[1] < 0.0);
    assert!(bank.channel(2).is_err());
    assert!(bank.channel_mut(0).is_ok());
}

#[test]
fn bypass_and_reset_work_as_expected() {
    let cfg = DcBlockerConfig::standard_48khz().with_bypass(true);
    let mut blocker = match OnePoleDcBlocker::new(cfg) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    assert_eq!(blocker.process_sample(0.42), 0.42);
    blocker.set_bypass(false);
    let _ = blocker.process_sample(0.8);
    assert!(blocker.telemetry().samples_processed == 2);
    blocker.reset();
    let tel = blocker.telemetry();
    assert_eq!(tel.samples_processed, 0);
    assert_eq!(tel.peak_abs_output, 0.0);
    assert_eq!(tel.non_finite_sanitized, 0);
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errs = [
        DcBlockerError::InvalidSampleRate,
        DcBlockerError::InvalidCutoffHz,
        DcBlockerError::InvalidPoleRadius,
        DcBlockerError::InvalidConvergenceRate,
        DcBlockerError::InvalidBlockLength,
        DcBlockerError::InvalidChannelIndex,
        DcBlockerError::NonFiniteSample,
    ];
    for e in errs {
        let msg = e.as_str();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}
