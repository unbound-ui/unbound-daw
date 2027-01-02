use super::{GateConfig, GateError, GateState, MultiChannelGateBank, NoiseGateEnvelope};

#[test]
fn config_validation_rejects_invalid_ranges() -> Result<(), GateError> {
    assert_eq!(
        GateConfig::new_default(1000.0).err(),
        Some(GateError::InvalidSampleRate)
    );
    assert_eq!(
        GateConfig::new_default(f64::NAN).err(),
        Some(GateError::InvalidSampleRate)
    );

    let mut cfg = GateConfig::new_default(48_000.0)?;
    cfg.open_threshold_db = -40.0;
    cfg.close_threshold_db = -30.0;
    assert_eq!(cfg.validate().err(), Some(GateError::InvalidThresholdOrder));

    let mut cfg_db = GateConfig::new_default(48_000.0)?;
    cfg_db.open_threshold_db = 3.0;
    assert_eq!(cfg_db.validate().err(), Some(GateError::InvalidThresholdDb));

    let mut cfg_floor = GateConfig::new_default(48_000.0)?;
    cfg_floor.range_floor_db = -130.0;
    assert_eq!(
        cfg_floor.validate().err(),
        Some(GateError::InvalidRangeFloorDb)
    );

    let mut cfg_time = GateConfig::new_default(48_000.0)?;
    cfg_time.hold_ms = -1.0;
    assert_eq!(cfg_time.validate().err(), Some(GateError::InvalidTimeMs));

    let msg = GateError::InvalidThresholdOrder.to_string();
    assert!(msg.contains("关门阈值"));
    Ok(())
}

#[test]
fn hysteresis_prevents_chatter_between_thresholds() -> Result<(), GateError> {
    let mut cfg = GateConfig::new_default(48_000.0)?;
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -30.0;
    cfg.range_floor_db = -40.0;
    cfg.attack_ms = 0.0;
    cfg.hold_ms = 0.0;
    cfg.release_ms = 0.0;
    cfg.detector_attack_ms = 0.0;
    cfg.detector_release_ms = 0.0;

    assert!((cfg.hysteresis_width_db() - 10.0).abs() < 1e-9);
    let mut gate = NoiseGateEnvelope::new(cfg)?;
    assert_eq!(gate.state(), GateState::Closed);

    let mid_level = 0.0562;
    let out_mid_closed = gate.process_sample(1.0, mid_level)?;
    assert_eq!(out_mid_closed.state, GateState::Closed);
    assert!((out_mid_closed.gain_linear - gate.floor_linear()).abs() < 1e-9);

    let high_level = 0.2;
    let out_open = gate.process_sample(1.0, high_level)?;
    assert_eq!(out_open.state, GateState::Open);
    assert!((out_open.gain_linear - 1.0).abs() < 1e-9);

    let out_mid_open = gate.process_sample(1.0, mid_level)?;
    assert_eq!(out_mid_open.state, GateState::Open);
    assert!((out_mid_open.gain_linear - 1.0).abs() < 1e-9);

    let low_level = 0.01;
    let out_closed = gate.process_sample(1.0, low_level)?;
    assert_eq!(out_closed.state, GateState::Closed);
    assert!((out_closed.gain_linear - gate.floor_linear()).abs() < 1e-9);

    let tel = gate.telemetry();
    assert_eq!(tel.open_transitions, 1);
    assert_eq!(tel.close_transitions, 1);
    assert!((tel.gain_reduction_db - -40.0).abs() < 0.05);
    Ok(())
}

#[test]
fn hold_time_keeps_gate_open_before_release() -> Result<(), GateError> {
    let mut cfg = GateConfig::new_default(48_000.0)?;
    cfg.open_threshold_db = -24.0;
    cfg.close_threshold_db = -30.0;
    cfg.range_floor_db = -36.0;
    cfg.attack_ms = 0.0;
    cfg.hold_ms = 1.0;
    cfg.release_ms = 0.0;
    cfg.detector_attack_ms = 0.0;
    cfg.detector_release_ms = 0.0;

    let mut gate = NoiseGateEnvelope::new(cfg)?;
    let _ = gate.process_sample(0.5, 0.5)?;
    assert_eq!(gate.state(), GateState::Open);

    let first_hold = gate.process_sample(0.5, 0.0)?;
    assert_eq!(first_hold.state, GateState::Hold);
    assert!((first_hold.gain_linear - 1.0).abs() < 1e-9);
    assert_eq!(gate.telemetry().hold_remaining_samples, 48);

    let mut last_state = GateState::Hold;
    for _ in 0..48 {
        let out = gate.process_sample(0.5, 0.0)?;
        last_state = out.state;
        assert!((out.gain_linear - 1.0).abs() < 1e-9);
    }
    assert_eq!(last_state, GateState::Hold);

    let after_hold = gate.process_sample(0.5, 0.0)?;
    assert_eq!(after_hold.state, GateState::Closed);
    assert!((after_hold.gain_linear - gate.floor_linear()).abs() < 1e-9);
    Ok(())
}

#[test]
fn attack_and_release_smooth_towards_range_floor() -> Result<(), GateError> {
    let mut cfg = GateConfig::new_default(48_000.0)?;
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -26.0;
    cfg.range_floor_db = -20.0;
    cfg.attack_ms = 2.0;
    cfg.hold_ms = 0.0;
    cfg.release_ms = 5.0;
    cfg.detector_attack_ms = 0.0;
    cfg.detector_release_ms = 0.0;

    let mut gate = NoiseGateEnvelope::new(cfg)?;
    let floor = gate.floor_linear();
    assert!((floor - 0.1).abs() < 1e-4);

    let first_atk = gate.process_sample(1.0, 0.5)?;
    assert_eq!(first_atk.state, GateState::Attack);
    assert!(first_atk.gain_linear > floor);
    assert!(first_atk.gain_linear < 1.0);

    for _ in 0..2000 {
        let _ = gate.process_sample(1.0, 0.5)?;
    }
    assert_eq!(gate.state(), GateState::Open);
    assert!((gate.current_gain() - 1.0).abs() < 1e-9);

    let first_rel = gate.process_sample(1.0, 0.0)?;
    assert_eq!(first_rel.state, GateState::Release);
    assert!(first_rel.gain_linear < 1.0);
    assert!(first_rel.gain_linear > floor);

    for _ in 0..6000 {
        let _ = gate.process_sample(1.0, 0.0)?;
    }
    assert_eq!(gate.state(), GateState::Closed);
    assert!((gate.current_gain() - floor).abs() < 1e-9);
    Ok(())
}

#[test]
fn block_stereo_and_multichannel_linked_processing() -> Result<(), GateError> {
    let mut cfg = GateConfig::new_default(48_000.0)?;
    cfg.open_threshold_db = -20.0;
    cfg.close_threshold_db = -30.0;
    cfg.range_floor_db = -24.0;
    cfg.attack_ms = 0.0;
    cfg.hold_ms = 2.0;
    cfg.release_ms = 0.0;
    cfg.detector_attack_ms = 0.0;
    cfg.detector_release_ms = 0.0;

    let mut gate = NoiseGateEnvelope::new(cfg)?;
    assert_eq!(
        gate.process_sample(f64::INFINITY, 0.1).err(),
        Some(GateError::NonFiniteInput)
    );

    let mut audio = [1.0, 1.0, 1.0];
    let sc = [0.0, 0.5, 0.0];
    assert_eq!(
        gate.process_block_in_place(&mut audio[..2], &sc).err(),
        Some(GateError::SliceLengthMismatch)
    );
    gate.process_block_in_place(&mut audio, &sc)?;
    assert!((audio[0] - gate.floor_linear()).abs() < 1e-9);
    assert!((audio[1] - 1.0).abs() < 1e-9);
    assert!((audio[2] - 1.0).abs() < 1e-9);

    gate.reset();
    let mut left = [0.0, 0.5];
    let mut right = [0.0, 0.01];
    gate.process_stereo_linked_in_place(&mut left, &mut right)?;
    assert!((right[1] - 0.01).abs() < 1e-9);
    assert_eq!(gate.config().sample_rate_hz, 48_000.0);

    let mut new_cfg = cfg;
    new_cfg.range_floor_db = -12.0;
    gate.reconfigure(new_cfg)?;
    assert!((gate.floor_linear() - 0.251188).abs() < 1e-4);

    assert_eq!(
        MultiChannelGateBank::new(cfg, 0).err(),
        Some(GateError::InvalidChannelCount)
    );
    assert_eq!(
        MultiChannelGateBank::new(cfg, 17).err(),
        Some(GateError::InvalidChannelCount)
    );

    let mut bank = MultiChannelGateBank::new(cfg, 4)?;
    assert_eq!(bank.channel_count(), 4);
    assert_eq!(
        bank.channel_telemetry(4).err(),
        Some(GateError::ChannelIndexOutOfBounds)
    );

    let mut frame = [0.0, 0.5, 0.01, -0.02];
    let linked_gain = bank.process_frame_linked(&mut frame)?;
    assert!((linked_gain - 1.0).abs() < 1e-9);
    assert!((frame[2] - 0.01).abs() < 1e-9);
    assert_eq!(bank.channel_telemetry(3)?.state, GateState::Open);

    bank.reconfigure(new_cfg)?;
    bank.reset();
    assert_eq!(bank.channel_telemetry(0)?.state, GateState::Closed);
    Ok(())
}
