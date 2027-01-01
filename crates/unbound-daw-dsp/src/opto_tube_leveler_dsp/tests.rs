use super::*;

#[test]
fn test_default_config_valid_and_labels_zh() {
    let cfg = OptoTubeConfig::default();
    assert!(cfg.validate().is_ok());
    assert!(!LevelerMode::Compress.label_zh().is_empty());
    assert!(!LevelerMode::Limit.label_zh().is_empty());
    assert!(!TubeStageMode::Clean.label_zh().is_empty());
    assert!(!TubeStageMode::TriodeEven.label_zh().is_empty());
    assert!(!TubeStageMode::PushPullWarm.label_zh().is_empty());
}

#[test]
fn test_invalid_config_errors_are_chinese() {
    let mut cfg = OptoTubeConfig::default();
    cfg.sample_rate_hz = 100.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(OptoTubeError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(!e.message_zh().is_empty());
        assert!(!e.message_zh().is_ascii());
    }

    cfg = OptoTubeConfig::default();
    cfg.peak_reduction = 1.5;
    assert_eq!(cfg.validate(), Err(OptoTubeError::InvalidPeakReduction));

    cfg = OptoTubeConfig::default();
    cfg.knee_width_db = -1.0;
    assert_eq!(cfg.validate(), Err(OptoTubeError::InvalidKneeWidthDb));

    cfg = OptoTubeConfig::default();
    cfg.memory_decay_ms = 50.0;
    assert_eq!(cfg.validate(), Err(OptoTubeError::InvalidMemoryDecayMs));
}

#[test]
fn test_dual_stage_memory_release_is_program_dependent() {
    let mut cfg = OptoTubeConfig::default();
    cfg.peak_reduction = 0.7;
    cfg.tube_drive = 0.0;
    cfg.even_harmonic_bias = 0.0;
    cfg.sidechain_hpf_hz = 0.0;
    cfg.fast_release_ms = 40.0;
    cfg.slow_release_ms = 1_500.0;
    cfg.memory_charge_rate = 0.9;

    let mut short_burst = match OptoTubeLeveler::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    for _ in 0..480 {
        let _ = short_burst.process_stereo_frame(0.9, 0.9);
    }
    let short_charge = short_burst.telemetry().memory_charge;
    for _ in 0..4_800 {
        let _ = short_burst.process_stereo_frame(0.0, 0.0);
    }
    let short_tail_gr = short_burst.telemetry().gain_reduction_db;

    let mut long_burst = match OptoTubeLeveler::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    for _ in 0..24_000 {
        let _ = long_burst.process_stereo_frame(0.9, 0.9);
    }
    let long_charge = long_burst.telemetry().memory_charge;
    for _ in 0..4_800 {
        let _ = long_burst.process_stereo_frame(0.0, 0.0);
    }
    let long_tail_gr = long_burst.telemetry().gain_reduction_db;

    assert!(long_charge > short_charge);
    assert!(long_tail_gr > short_tail_gr);
}

#[test]
fn test_even_harmonic_coloration_asymmetry() {
    let mut cfg = OptoTubeConfig::default();
    cfg.peak_reduction = 0.0;
    cfg.tube_mode = TubeStageMode::TriodeEven;
    cfg.tube_drive = 0.85;
    cfg.even_harmonic_bias = 0.9;

    let mut proc_pos = match OptoTubeLeveler::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let mut pos_sum = 0.0_f32;
    let mut neg_sum = 0.0_f32;
    for i in 0..256 {
        let x = if i % 2 == 0 { 0.5 } else { -0.5 };
        let (y, _) = proc_pos.process_stereo_frame(x, x);
        if i % 2 == 0 {
            pos_sum += y;
        } else {
            neg_sum += y;
        }
    }
    assert!(abs_f32(pos_sum + neg_sum) > 0.1);
}

#[test]
fn test_soft_knee_monotonic_and_limit_firmer() {
    let mut comp_cfg = OptoTubeConfig::default();
    comp_cfg.mode = LevelerMode::Compress;
    comp_cfg.peak_reduction = 0.6;
    comp_cfg.knee_width_db = 8.0;

    let mut limit_cfg = comp_cfg;
    limit_cfg.mode = LevelerMode::Limit;

    let gr_low = compute_knee_gr_db(-40.0, &comp_cfg);
    let gr_mid = compute_knee_gr_db(-20.0, &comp_cfg);
    let gr_high = compute_knee_gr_db(-6.0, &comp_cfg);
    let gr_limit_high = compute_knee_gr_db(-6.0, &limit_cfg);

    assert!(gr_low <= gr_mid);
    assert!(gr_mid < gr_high);
    assert!(gr_limit_high > gr_high);
}

#[test]
fn test_non_finite_sanitization_and_reset() {
    let mut leveler = match OptoTubeLeveler::new(OptoTubeConfig::default()) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let (l, r) = leveler.process_stereo_frame(f32::NAN, f32::INFINITY);
    assert!(l.is_finite());
    assert!(r.is_finite());
    assert_eq!(leveler.telemetry().non_finite_sanitized_count, 2);
    leveler.reset();
    assert_eq!(leveler.telemetry().non_finite_sanitized_count, 0);
    assert_eq!(leveler.telemetry().gain_reduction_db, 0.0);
}

#[test]
fn test_buffer_length_mismatch_error() {
    let mut leveler = match OptoTubeLeveler::new(OptoTubeConfig::default()) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let mut left = [0.1_f32; 4];
    let mut right = [0.1_f32; 3];
    assert_eq!(
        leveler.process_stereo_block(&mut left, &mut right),
        Err(OptoTubeError::BufferLengthMismatch)
    );
}
