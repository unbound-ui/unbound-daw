#[path = "mod.rs"]
mod subject;

use subject::{
    CriticallyDampedSmoother, ParameterSmoothingBank, SmoothingConfig, SmoothingLaw,
    SmoothingSpecError,
};

#[test]
fn validates_config_and_reports_chinese_errors() {
    let mut cfg = SmoothingConfig::default();
    cfg.sample_rate_hz = 0.0;
    let err = cfg.validate().err();
    assert!(matches!(
        err,
        Some(SmoothingSpecError::InvalidSampleRate { .. })
    ));
    let msg = err.map(|e| e.to_string()).unwrap_or_default();
    assert!(msg.contains("采样率"));

    let mut cfg2 = SmoothingConfig::default();
    cfg2.min_value = 1.0;
    cfg2.max_value = 0.5;
    assert!(matches!(
        cfg2.validate(),
        Err(SmoothingSpecError::InvalidRange { .. })
    ));
}

#[test]
fn critically_damped_spring_converges_without_zipper_jump() {
    let cfg = SmoothingConfig {
        sample_rate_hz: 48_000.0,
        law: SmoothingLaw::CriticallyDampedSpring,
        time_constant_ms: 10.0,
        damping_ratio: 1.0,
        max_slew_per_second: 200.0,
        min_value: 0.0,
        max_value: 1.0,
        settle_epsilon: 1.0e-4,
        sub_block_frames: 64,
    };
    let mut smoother = match CriticallyDampedSmoother::new(cfg, 0.0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(smoother.config().sub_block_frames, 64);
    assert!(smoother.set_target(1.0).is_ok());
    assert!((smoother.target() - 1.0).abs() < 1.0e-9);
    let mut block = vec![0.0_f64; 4_800];
    let metrics = smoother.render_block(&mut block);
    assert!(metrics.max_step_delta < 0.01);
    assert!(metrics.overshoot < 0.01);
    assert!(metrics.settle_sample.is_some());
    assert!((smoother.current() - 1.0).abs() <= 1.0e-4);
    assert!(smoother.velocity().abs() < 1.0);
    assert_eq!(metrics.sub_block_count, 75);
}

#[test]
fn step_one_pole_linear_ramp_and_slew_limit_behave_deterministically() {
    let step_cfg = SmoothingConfig {
        law: SmoothingLaw::Step,
        ..SmoothingConfig::default()
    };
    let mut step = match CriticallyDampedSmoother::new(step_cfg, 0.0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(step.set_target(0.75).is_ok());
    assert!((step.next_sample() - 0.75).abs() < 1.0e-9);

    let exp_cfg = SmoothingConfig {
        sample_rate_hz: 1_000.0,
        law: SmoothingLaw::OnePoleExponential,
        time_constant_ms: 5.0,
        ..SmoothingConfig::default()
    };
    let mut exp_s = match CriticallyDampedSmoother::new(exp_cfg, 0.0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(exp_s.set_target(1.0).is_ok());
    let first_exp = exp_s.next_sample();
    assert!(first_exp > 0.0 && first_exp < 1.0);

    let ramp_cfg = SmoothingConfig {
        sample_rate_hz: 1_000.0,
        law: SmoothingLaw::LinearRamp,
        time_constant_ms: 10.0,
        ..SmoothingConfig::default()
    };
    let mut ramp = match CriticallyDampedSmoother::new(ramp_cfg, 0.0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(ramp.set_target(1.0).is_ok());
    for _ in 0..9 {
        let v = ramp.next_sample();
        assert!(v > 0.0 && v < 1.0);
    }
    assert!((ramp.next_sample() - 1.0).abs() < 1.0e-9);

    let slew_cfg = SmoothingConfig {
        sample_rate_hz: 1_000.0,
        law: SmoothingLaw::SlewLimited,
        max_slew_per_second: 10.0,
        ..SmoothingConfig::default()
    };
    let mut slew = match CriticallyDampedSmoother::new(slew_cfg, 0.0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(slew.set_target(1.0).is_ok());
    let first = slew.next_sample();
    assert!((first - 0.01).abs() < 1.0e-9);
}

#[test]
fn bank_manages_multiple_parameters_deterministically() {
    let mut bank = ParameterSmoothingBank::new();
    assert!(bank.is_empty());
    assert!(
        bank.register("gain", SmoothingConfig::default(), 0.0)
            .is_ok()
    );
    assert!(
        bank.register("pan", SmoothingConfig::default(), 0.5)
            .is_ok()
    );
    assert!(matches!(
        bank.register("gain", SmoothingConfig::default(), 0.0),
        Err(SmoothingSpecError::DuplicateParamId { .. })
    ));
    assert!(matches!(
        bank.set_target("missing", 0.5),
        Err(SmoothingSpecError::UnknownParamId { .. })
    ));
    assert!(bank.set_target("gain", 1.0).is_ok());
    let snap = bank.advance_all();
    assert_eq!(snap.len(), 2);
    assert!(snap.get("gain").copied().unwrap_or(0.0) >= 0.0);
    assert_eq!(bank.len(), 2);
}

#[test]
fn snap_and_law_labels_are_valid() {
    let cfg = SmoothingConfig::default();
    let mut smoother = match CriticallyDampedSmoother::new(cfg, 0.2) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(smoother.snap_to(0.8).is_ok());
    assert!((smoother.current() - 0.8).abs() < 1.0e-9);
    assert!(smoother.is_settled());
    assert_eq!(
        SmoothingLaw::CriticallyDampedSpring.label_zh(),
        "临界阻尼弹簧"
    );
}
