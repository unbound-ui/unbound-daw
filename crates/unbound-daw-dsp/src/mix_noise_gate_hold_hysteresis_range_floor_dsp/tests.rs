use super::*;

fn base_config() -> NoiseGateConfig {
    NoiseGateConfig {
        sample_rate_hz: 48_000.0,
        open_threshold_db: -20.0,
        close_threshold_db: -30.0,
        range_floor_db: -24.0,
        attack_ms: 0.0,
        hold_ms: 0.0,
        release_ms: 0.0,
        stereo_link: StereoLinkMode::LinkedPeak,
        detector_window_samples: 4,
        bypass: false,
    }
}

#[test]
fn db_and_linear_round_trip_accuracy() {
    let cases = [-96.0f32, -60.0, -40.0, -24.0, -12.0, -6.0, -0.5, 0.0];
    for db in cases {
        let lin = db_to_linear(db);
        assert!((0.0..=1.0001).contains(&lin));
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 0.05);
    }
    assert_eq!(db_to_linear(-140.0), 0.0);
    assert_eq!(db_to_linear(-200.0), 0.0);
    assert_eq!(db_to_linear(f32::NAN), 0.0);
    assert_eq!(linear_to_db(0.0), -140.0);
    assert_eq!(linear_to_db(-1.0), -140.0);
    assert_eq!(linear_to_db(f32::NAN), -140.0);
}

#[test]
fn config_validation_rejects_invalid_params_with_chinese_errors() {
    let mut cfg = base_config();
    cfg.sample_rate_hz = 1_000.0;
    let err = NoiseGateProcessor::new(cfg).err();
    assert_eq!(err, Some(GateError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(format!("{e}").contains("采样率"));
    }

    let mut cfg = base_config();
    cfg.open_threshold_db = -40.0;
    cfg.close_threshold_db = -20.0;
    assert_eq!(
        NoiseGateProcessor::new(cfg).err(),
        Some(GateError::HysteresisOrderInvalid)
    );

    let mut cfg = base_config();
    cfg.open_threshold_db = 3.0;
    assert_eq!(
        NoiseGateProcessor::new(cfg).err(),
        Some(GateError::InvalidOpenThreshold)
    );

    let mut cfg = base_config();
    cfg.close_threshold_db = -100.0;
    assert_eq!(
        NoiseGateProcessor::new(cfg).err(),
        Some(GateError::InvalidCloseThreshold)
    );

    let mut cfg = base_config();
    cfg.range_floor_db = -120.0;
    assert_eq!(
        NoiseGateProcessor::new(cfg).err(),
        Some(GateError::InvalidRangeFloor)
    );

    let mut cfg = base_config();
    cfg.attack_ms = -1.0;
    assert_eq!(
        NoiseGateProcessor::new(cfg).err(),
        Some(GateError::InvalidAttackTime)
    );

    let mut cfg = base_config();
    cfg.hold_ms = 6_000.0;
    assert_eq!(
        NoiseGateProcessor::new(cfg).err(),
        Some(GateError::InvalidHoldTime)
    );

    let mut cfg = base_config();
    cfg.release_ms = f32::INFINITY;
    assert_eq!(
        NoiseGateProcessor::new(cfg).err(),
        Some(GateError::InvalidReleaseTime)
    );

    let mut cfg = base_config();
    cfg.detector_window_samples = 0;
    assert_eq!(
        NoiseGateProcessor::new(cfg).err(),
        Some(GateError::InvalidDetectorWindow)
    );

    let mut cfg = base_config();
    cfg.detector_window_samples = 65;
    assert_eq!(
        NoiseGateProcessor::new(cfg).err(),
        Some(GateError::InvalidDetectorWindow)
    );
}

#[test]
fn dual_threshold_hysteresis_prevents_chatter() -> Result<(), GateError> {
    let cfg = base_config();
    assert!((cfg.hysteresis_db() - 10.0).abs() < 1.0e-5);
    let mut gate = NoiseGateProcessor::new(cfg)?;
    let open_lin = gate.open_threshold_linear();
    let close_lin = gate.close_threshold_linear();
    let mid_lin = 0.5 * (open_lin + close_lin);
    let floor = gate.floor_gain_linear();

    let (out_l, out_r) = gate.process_frame(mid_lin, mid_lin);
    assert_eq!(gate.telemetry().left.stage, GateStage::Closed);
    assert!((out_l - mid_lin * floor).abs() < 1.0e-5);
    assert!((out_r - mid_lin * floor).abs() < 1.0e-5);

    let (out_l, _) = gate.process_frame(open_lin * 1.1, 0.0);
    assert_eq!(gate.telemetry().left.stage, GateStage::Open);
    assert!((out_l - open_lin * 1.1).abs() < 1.0e-5);
    assert_eq!(gate.telemetry().left.open_count, 1);

    let (out_l, _) = gate.process_frame(mid_lin, 0.0);
    assert_eq!(gate.telemetry().left.stage, GateStage::Open);
    assert!((out_l - mid_lin).abs() < 1.0e-5);

    let (out_l, _) = gate.process_frame(close_lin * 0.5, 0.0);
    assert_eq!(gate.telemetry().left.stage, GateStage::Closed);
    assert!((out_l - close_lin * 0.5 * floor).abs() < 1.0e-5);
    assert_eq!(gate.telemetry().left.close_count, 1);
    Ok(())
}

#[test]
fn attack_hold_release_envelope_full_lifecycle() -> Result<(), GateError> {
    let cfg = NoiseGateConfig {
        sample_rate_hz: 48_000.0,
        open_threshold_db: -20.0,
        close_threshold_db: -26.0,
        range_floor_db: -20.0,
        attack_ms: 1.0,
        hold_ms: 0.25,
        release_ms: 2.0,
        stereo_link: StereoLinkMode::LinkedPeak,
        detector_window_samples: 1,
        bypass: false,
    };
    let mut gate = NoiseGateProcessor::new(cfg)?;
    assert_eq!(gate.hold_samples(), 12);

    let loud = 0.5;
    let _ = gate.process_frame(loud, loud);
    assert_eq!(gate.telemetry().left.stage, GateStage::Attack);
    let gain_after_first = gate.telemetry().left.gain_linear;
    assert!(gain_after_first > gate.floor_gain_linear());
    assert!(gain_after_first < 1.0);

    for _ in 0..800 {
        let _ = gate.process_frame(loud, loud);
    }
    assert_eq!(gate.telemetry().left.stage, GateStage::Open);
    assert!((gate.telemetry().left.gain_linear - 1.0).abs() < 1.0e-5);

    for step in 0..12 {
        let _ = gate.process_frame(0.0, 0.0);
        assert_eq!(gate.telemetry().left.stage, GateStage::Hold);
        assert!((gate.telemetry().left.gain_linear - 1.0).abs() < 1.0e-5);
        assert_eq!(gate.telemetry().left.hold_remaining_samples, 12 - step);
    }

    let _ = gate.process_frame(0.0, 0.0);
    assert_eq!(gate.telemetry().left.stage, GateStage::Release);
    let gain_rel = gate.telemetry().left.gain_linear;
    assert!(gain_rel < 1.0 && gain_rel > gate.floor_gain_linear());

    let _ = gate.process_frame(loud, loud);
    assert_eq!(gate.telemetry().left.stage, GateStage::Attack);

    for _ in 0..800 {
        let _ = gate.process_frame(loud, loud);
    }
    assert_eq!(gate.telemetry().left.stage, GateStage::Open);

    let _ = gate.process_frame(0.0, 0.0);
    assert_eq!(gate.telemetry().left.stage, GateStage::Hold);
    let _ = gate.process_frame(loud, loud);
    assert_eq!(gate.telemetry().left.stage, GateStage::Open);
    assert_eq!(gate.telemetry().left.hold_remaining_samples, 0);

    for _ in 0..2_000 {
        let _ = gate.process_frame(0.0, 0.0);
    }
    assert_eq!(gate.telemetry().left.stage, GateStage::Closed);
    assert!((gate.telemetry().left.gain_linear - gate.floor_gain_linear()).abs() < 1.0e-5);
    Ok(())
}

#[test]
fn range_floor_prevents_full_mute() -> Result<(), GateError> {
    let cfg = NoiseGateConfig {
        range_floor_db: -12.0,
        ..base_config()
    };
    let mut gate = NoiseGateProcessor::new(cfg)?;
    let floor = gate.floor_gain_linear();
    assert!((floor - db_to_linear(-12.0)).abs() < 1.0e-5);
    let (l, r) = gate.process_frame(0.01, -0.01);
    assert!((l - 0.01 * floor).abs() < 1.0e-5);
    assert!((r + 0.01 * floor).abs() < 1.0e-5);
    assert!((gate.telemetry().left.gain_reduction_db - (-12.0)).abs() < 0.05);
    Ok(())
}

#[test]
fn stereo_linked_peak_and_rms_and_dual_mono_modes() -> Result<(), GateError> {
    let peak_cfg = NoiseGateConfig {
        stereo_link: StereoLinkMode::LinkedPeak,
        ..base_config()
    };
    let mut peak_gate = NoiseGateProcessor::new(peak_cfg)?;
    let (l, r) = peak_gate.process_frame(0.5, 0.02);
    assert!((l - 0.5).abs() < 1.0e-5);
    assert!((r - 0.02).abs() < 1.0e-5);
    assert!(peak_gate.telemetry().linked);
    assert_eq!(peak_gate.telemetry().right.stage, GateStage::Open);

    let rms_cfg = NoiseGateConfig {
        stereo_link: StereoLinkMode::LinkedRms,
        detector_window_samples: 4,
        ..base_config()
    };
    let mut rms_gate = NoiseGateProcessor::new(rms_cfg)?;
    for _ in 0..4 {
        let _ = rms_gate.process_frame(0.4, 0.0);
    }
    assert_eq!(rms_gate.telemetry().left.stage, GateStage::Open);
    assert_eq!(rms_gate.telemetry().right.stage, GateStage::Open);

    let mono_cfg = NoiseGateConfig {
        stereo_link: StereoLinkMode::DualMono,
        detector_window_samples: 1,
        ..base_config()
    };
    let mut mono_gate = NoiseGateProcessor::new(mono_cfg)?;
    let floor = mono_gate.floor_gain_linear();
    let (l, r) = mono_gate.process_frame(0.5, 0.01);
    assert!(!mono_gate.telemetry().linked);
    assert_eq!(mono_gate.telemetry().left.stage, GateStage::Open);
    assert_eq!(mono_gate.telemetry().right.stage, GateStage::Closed);
    assert!((l - 0.5).abs() < 1.0e-5);
    assert!((r - 0.01 * floor).abs() < 1.0e-5);
    Ok(())
}

#[test]
fn sidechain_bypass_block_mismatch_and_non_finite_safety() -> Result<(), GateError> {
    let mut gate = NoiseGateProcessor::new(base_config())?;

    let (l, r) = gate.process_frame_with_sidechain(0.01, -0.01, 0.5, 0.0);
    assert!((l - 0.01).abs() < 1.0e-5);
    assert!((r + 0.01).abs() < 1.0e-5);

    let (l, r) = gate.process_frame(f32::NAN, f32::INFINITY);
    assert_eq!(l, 0.0);
    assert_eq!(r, 0.0);

    let mut left_buf = [0.0f32; 4];
    let mut right_buf = [0.0f32; 3];
    assert_eq!(
        gate.process_block(&mut left_buf, &mut right_buf).err(),
        Some(GateError::BufferLengthMismatch)
    );

    let mut bypass_cfg = base_config();
    bypass_cfg.bypass = true;
    gate.update_config(bypass_cfg)?;
    assert!(gate.is_bypassed());
    let (l, r) = gate.process_frame(0.01, -0.02);
    assert_eq!(l, 0.01);
    assert_eq!(r, -0.02);

    gate.reset();
    assert_eq!(gate.telemetry().frames_processed, 0);
    assert_eq!(gate.telemetry().left.stage, GateStage::Closed);
    assert_eq!(gate.telemetry().right.stage, GateStage::Closed);
    Ok(())
}

#[test]
fn update_config_clamps_gain_to_new_floor() -> Result<(), GateError> {
    let mut gate = NoiseGateProcessor::new(base_config())?;
    assert_eq!(gate.telemetry().left.stage, GateStage::Closed);
    let mut louder_floor = base_config();
    louder_floor.range_floor_db = -6.0;
    gate.update_config(louder_floor)?;
    assert!((gate.telemetry().left.gain_linear - db_to_linear(-6.0)).abs() < 1.0e-5);
    Ok(())
}

#[test]
fn block_processing_matches_frame_processing() -> Result<(), GateError> {
    let cfg = NoiseGateConfig {
        attack_ms: 0.5,
        hold_ms: 0.2,
        release_ms: 1.0,
        ..base_config()
    };
    let mut block_gate = NoiseGateProcessor::new(cfg)?;
    let mut frame_gate = NoiseGateProcessor::new(cfg)?;
    let mut left = [0.0, 0.01, 0.4, 0.5, 0.2, 0.005, 0.0, 0.0];
    let mut right = [0.0, -0.01, 0.3, -0.2, 0.05, 0.0, 0.0, 0.0];
    let mut exp_l = left;
    let mut exp_r = right;
    for i in 0..left.len() {
        let (ol, or) = frame_gate.process_frame(exp_l[i], exp_r[i]);
        exp_l[i] = ol;
        exp_r[i] = or;
    }
    block_gate.process_block(&mut left, &mut right)?;
    for i in 0..left.len() {
        assert!((left[i] - exp_l[i]).abs() < 1.0e-6);
        assert!((right[i] - exp_r[i]).abs() < 1.0e-6);
    }
    assert_eq!(block_gate.telemetry().frames_processed, 8);
    Ok(())
}
