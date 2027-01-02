use super::{
    BankId, CatchMode, ChannelId, ControlId, DivergenceSource, EngineSnapshot, FaderBinding,
    InputResolution, LedHintPattern, LockState, ParameterId, PickupDirection, PresetId, ScaleCurve,
    TakeoverBank, TakeoverConfig, TakeoverEngine, TakeoverError, TakeoverEventKind, TakeoverPreset,
    apply_scale_curve, clamp_jump_step, compute_led_hint, compute_pickup_crossed,
    compute_relative_output, compute_scale_output, fnv1a_hash, normalize_raw_input,
    quantize_to_resolution,
};

fn build_binding(
    control_raw: u64,
    channel_raw: u64,
    param_raw: u64,
    label: &str,
    hw: f64,
    param: f64,
    config: TakeoverConfig,
) -> Result<FaderBinding, TakeoverError> {
    FaderBinding::new(
        ControlId::new(control_raw)?,
        ChannelId::new(channel_raw)?,
        ParameterId::new(param_raw)?,
        String::from(label),
        hw,
        param,
        config,
    )
}

fn build_engine_with_two_banks() -> Result<(TakeoverEngine, BankId, BankId), TakeoverError> {
    let mut engine = TakeoverEngine::new(64);
    let b1_id = BankId::new(1)?;
    let b2_id = BankId::new(2)?;
    let b1 = TakeoverBank::new(b1_id, String::from("主混音推子库"), 16)?;
    let b2 = TakeoverBank::new(b2_id, String::from("辅助发送推子库"), 16)?;
    engine.add_bank(b1)?;
    engine.add_bank(b2)?;

    let f1 = build_binding(
        1,
        1,
        101,
        "主唱音量",
        0.2,
        0.7,
        TakeoverConfig::default_pickup(),
    )?;
    let f2 = build_binding(
        2,
        2,
        102,
        "贝斯音量",
        0.8,
        0.3,
        TakeoverConfig::default_scale(),
    )?;
    let f3 = build_binding(
        3,
        3,
        201,
        "混响发送",
        0.1,
        0.6,
        TakeoverConfig::default_pickup(),
    )?;

    engine.register_binding(b1_id, f1, 10)?;
    engine.register_binding(b1_id, f2, 20)?;
    engine.register_binding(b2_id, f3, 30)?;
    Ok((engine, b1_id, b2_id))
}

#[test]
fn ids_and_config_validation_report_chinese_errors() {
    assert_eq!(ControlId::new(0), Err(TakeoverError::InvalidControlId));
    assert_eq!(ChannelId::new(0), Err(TakeoverError::InvalidChannelId));
    assert_eq!(ParameterId::new(0), Err(TakeoverError::InvalidParameterId));
    assert_eq!(BankId::new(0), Err(TakeoverError::InvalidBankId));
    assert_eq!(PresetId::new(0), Err(TakeoverError::InvalidPresetId));

    let err_text = TakeoverError::InvalidControlId.to_string();
    assert!(err_text.contains("控制端标识符"));

    let mut bad = TakeoverConfig::default_pickup();
    bad.pickup_tolerance = 0.0;
    assert_eq!(bad.validate(), Err(TakeoverError::InvalidTolerance));

    bad = TakeoverConfig::default_pickup();
    bad.hysteresis_band = 0.05;
    bad.pickup_tolerance = 0.02;
    assert_eq!(
        bad.validate(),
        Err(TakeoverError::HysteresisExceedsTolerance)
    );

    bad = TakeoverConfig::default_pickup();
    bad.relative_sensitivity = 9.0;
    assert_eq!(
        bad.validate(),
        Err(TakeoverError::InvalidRelativeSensitivity)
    );

    bad = TakeoverConfig::default_pickup();
    bad.max_jump_delta_per_event = f64::NAN;
    assert_eq!(
        bad.validate(),
        Err(TakeoverError::NonFiniteValue {
            field: "max_jump_delta_per_event"
        })
    );

    bad = TakeoverConfig::default_pickup();
    bad.input_resolution = InputResolution::CustomSteps(0);
    assert_eq!(
        bad.validate(),
        Err(TakeoverError::InvalidResolutionSteps(0))
    );
}

#[test]
fn raw_input_normalization_and_quantization_roundtrip() -> Result<(), TakeoverError> {
    let n7 = normalize_raw_input(127, InputResolution::Midi7Bit, false)?;
    assert!((n7 - 1.0).abs() < 1e-12);
    assert_eq!(quantize_to_resolution(n7, InputResolution::Midi7Bit), 127);

    let inv7 = normalize_raw_input(0, InputResolution::Midi7Bit, true)?;
    assert!((inv7 - 1.0).abs() < 1e-12);

    let mid14 = normalize_raw_input(8192, InputResolution::Midi14Bit, false)?;
    assert!((mid14 - 0.5).abs() < 0.001);
    assert!((quantize_to_resolution(mid14, InputResolution::Midi14Bit) as i32 - 8192).abs() <= 1);

    let hi16 = normalize_raw_input(65_535, InputResolution::HighRes16Bit, false)?;
    assert!((hi16 - 1.0).abs() < 1e-12);

    let osc = normalize_raw_input(250_000, InputResolution::OscFloat, false)?;
    assert!((osc - 0.25).abs() < 1e-9);

    assert_eq!(
        normalize_raw_input(128, InputResolution::Midi7Bit, false),
        Err(TakeoverError::RawValueOutOfRange { raw: 128, max: 127 })
    );
    Ok(())
}

#[test]
fn pickup_mode_blocks_jumps_and_catches_on_crossover() -> Result<(), TakeoverError> {
    let mut binding = build_binding(
        1,
        1,
        10,
        "鼓组总轨",
        0.2,
        0.7,
        TakeoverConfig::default_pickup(),
    )?;
    assert_eq!(binding.state, LockState::WaitingPickup);
    assert_eq!(binding.pickup_direction, PickupDirection::FromBelow);

    let d1 = binding.process_hardware_input(0.35, 100)?;
    assert_eq!(d1.applied_parameter_value, None);
    assert_eq!(d1.state_after, LockState::WaitingPickup);
    assert_eq!(d1.event_kind, TakeoverEventKind::InputRejectedJump);
    assert_eq!(d1.led_hint, LedHintPattern::BlinkUpFast);
    assert!((binding.param_value - 0.7).abs() < 1e-12);

    let d2 = binding.process_hardware_input(0.62, 120)?;
    assert_eq!(d2.applied_parameter_value, None);
    assert_eq!(d2.led_hint, LedHintPattern::BlinkUpSlow);

    let d3 = binding.process_hardware_input(0.71, 140)?;
    assert!(d3.crossed_target);
    assert_eq!(d3.state_after, LockState::Caught);
    assert_eq!(d3.event_kind, TakeoverEventKind::Caught);
    assert_eq!(d3.led_hint, LedHintPattern::SolidMatch);
    assert!(d3.applied_parameter_value.is_some());

    let d4 = binding.process_hardware_input(0.75, 160)?;
    assert_eq!(d4.state_after, LockState::Synced);
    assert_eq!(d4.applied_parameter_value, Some(0.75));
    assert!((binding.param_value - 0.75).abs() < 1e-12);
    assert_eq!(binding.crossover_count, 1);
    Ok(())
}

#[test]
fn scale_mode_converges_monotonically_without_overshoot() -> Result<(), TakeoverError> {
    let cfg = TakeoverConfig::default_scale();
    let mut binding = build_binding(2, 1, 11, "合成器音量", 0.2, 0.8, cfg)?;
    assert_eq!(binding.state, LockState::WaitingPickup);

    let steps = [0.3, 0.45, 0.6, 0.75, 0.9, 1.0];
    let mut prev_param = binding.param_value;
    let mut ts = 100u64;
    for hw in steps {
        let decision = binding.process_hardware_input(hw, ts)?;
        ts += 20;
        let current = decision.applied_parameter_value.unwrap_or(prev_param);
        assert!(current >= prev_param - 1e-12);
        assert!(current <= 1.0 + 1e-12);
        prev_param = current;
    }
    assert_eq!(binding.state, LockState::Caught);
    assert!(binding.param_value >= 0.9);
    Ok(())
}

#[test]
fn scale_curves_and_relative_math_are_bounded() {
    for curve in [
        ScaleCurve::Linear,
        ScaleCurve::QuadraticEase,
        ScaleCurve::Logarithmic,
        ScaleCurve::PiecewiseAnchor,
    ] {
        let start = apply_scale_curve(0.0, curve);
        let mid = apply_scale_curve(0.5, curve);
        let end = apply_scale_curve(1.0, curve);
        assert!(start.abs() < 1e-9);
        assert!((0.0..=1.0).contains(&mid));
        assert!((end - 1.0).abs() < 1e-9);
    }

    let up = compute_scale_output(0.2, 0.7, 0.6, ScaleCurve::Linear);
    assert!((up - 0.85).abs() < 1e-9);
    let down = compute_scale_output(0.8, 0.3, 0.4, ScaleCurve::Linear);
    assert!((down - 0.15).abs() < 1e-9);

    assert!(compute_pickup_crossed(0.2, 0.8, 0.5, 0.01));
    assert!(compute_pickup_crossed(0.8, 0.2, 0.5, 0.01));
    assert!(!compute_pickup_crossed(0.2, 0.4, 0.5, 0.01));

    let rel_hi = compute_relative_output(0.9, 0.5, 1.0);
    assert!((rel_hi - 1.0).abs() < 1e-12);
    let rel_lo = compute_relative_output(0.1, -0.5, 1.0);
    assert!(rel_lo.abs() < 1e-12);
}

#[test]
fn relative_mode_tracks_deltas_and_clamps_jumps() -> Result<(), TakeoverError> {
    let mut cfg = TakeoverConfig::default_relative();
    cfg.max_jump_delta_per_event = 0.08;
    let mut binding = build_binding(3, 1, 12, "滤波截止", 0.5, 0.5, cfg)?;

    let d1 = binding.process_hardware_input(0.6, 50)?;
    assert!(d1.jump_clamped);
    assert_eq!(d1.applied_parameter_value, Some(0.58));

    let d2 = binding.process_hardware_input(0.55, 80)?;
    assert!(!d2.jump_clamped);
    assert!((d2.applied_parameter_value.unwrap_or(0.0) - 0.53).abs() < 1e-9);

    let (clamped, did_clamp) = clamp_jump_step(0.2, 0.9, 0.1);
    assert!(did_clamp);
    assert!((clamped - 0.3).abs() < 1e-12);
    Ok(())
}

#[test]
fn smart_takeover_switches_from_scaling_to_caught() -> Result<(), TakeoverError> {
    let mut binding = build_binding(
        4,
        2,
        20,
        "人声压限",
        0.1,
        0.75,
        TakeoverConfig::default_smart(),
    )?;
    let d1 = binding.process_hardware_input(0.25, 100)?;
    assert_eq!(d1.state_after, LockState::Scaling);
    assert_eq!(d1.event_kind, TakeoverEventKind::ScaleProgress);
    assert!(binding.param_value > 0.75);

    let target = binding.param_value;
    let d2 = binding.process_hardware_input(target, 140)?;
    assert_eq!(d2.state_after, LockState::Caught);
    assert!(d2.crossed_target);
    Ok(())
}

#[test]
fn external_divergence_noise_filter_and_soft_ramp_work() -> Result<(), TakeoverError> {
    let mut cfg = TakeoverConfig::default_pickup();
    cfg.debounce_min_delta = 0.005;
    cfg.debounce_interval_ms = 20;
    let mut binding = build_binding(5, 1, 30, "电吉他", 0.5, 0.5, cfg)?;

    let first = binding.process_hardware_input(0.52, 100)?;
    assert_eq!(first.state_after, LockState::Synced);

    let noise = binding.process_hardware_input(0.522, 105)?;
    assert!(noise.filtered_as_noise);
    assert_eq!(noise.event_kind, TakeoverEventKind::InputFilteredNoise);
    assert_eq!(binding.filtered_noise_events, 1);

    binding.apply_external_parameter_change(0.85, DivergenceSource::AutomationPlayback, 200)?;
    assert_eq!(binding.state, LockState::DivergedByAutomation);
    assert_eq!(binding.pickup_direction, PickupDirection::FromBelow);

    let mut imm = build_binding(6, 1, 31, "即时推子", 0.1, 0.1, {
        let mut c = TakeoverConfig::default_pickup();
        c.mode = CatchMode::Immediate;
        c.max_jump_delta_per_event = 0.1;
        c.soft_ramp_step_limit = 0.1;
        c
    })?;
    let d = imm.process_hardware_input(0.5, 10)?;
    assert!(d.jump_clamped);
    assert!((imm.param_value - 0.2).abs() < 1e-12);
    let r1 = imm.tick_soft_ramp(20);
    assert!((r1.unwrap_or(0.0) - 0.3).abs() < 1e-12);
    Ok(())
}

#[test]
fn offline_locked_timeout_and_resync_guards() -> Result<(), TakeoverError> {
    let mut cfg = TakeoverConfig::default_pickup();
    cfg.pickup_timeout_ms = 1000;
    let mut binding = build_binding(7, 1, 40, "键盘轨", 0.2, 0.8, cfg)?;
    binding.apply_external_parameter_change(0.82, DivergenceSource::PresetRecall, 100)?;
    assert_eq!(binding.state, LockState::DivergedByPreset);
    assert!(binding.check_pickup_timeout(1200));
    assert_eq!(binding.state, LockState::Suspended);

    let resynced = binding.force_resync_to_hardware(1300)?;
    assert!((resynced - 0.2).abs() < 1e-12);
    assert_eq!(binding.state, LockState::Synced);

    binding.set_online(false, 1400);
    assert_eq!(binding.state, LockState::HardwareOffline);
    assert_eq!(
        binding.visual_feedback().led_hint,
        LedHintPattern::AlertLocked
    );
    assert_eq!(
        binding.process_hardware_input(0.3, 1500),
        Err(TakeoverError::HardwareOffline(ControlId::new(7)?))
    );

    binding.set_online(true, 1600);
    binding.set_mode(CatchMode::Locked, 1650)?;
    assert_eq!(
        binding.process_hardware_input(0.4, 1700),
        Err(TakeoverError::ControlLocked(ControlId::new(7)?))
    );
    assert_eq!(
        compute_led_hint(LockState::Synced, 0.5, 0.5, 0.01, false),
        LedHintPattern::Off
    );
    Ok(())
}

#[test]
fn engine_bank_switch_automation_sync_and_presets() -> Result<(), TakeoverError> {
    let (mut engine, b1, b2) = build_engine_with_two_banks()?;
    assert_eq!(engine.active_bank_id(), Some(b1));
    assert_eq!(engine.presets().len(), 6);

    let switched = engine.switch_bank(b2, 500)?;
    assert_eq!(switched, 1);
    assert_eq!(engine.active_bank_id(), Some(b2));

    let synced_bank = engine.bank(b2)?;
    assert_eq!(
        synced_bank.binding(ControlId::new(3)?)?.state,
        LockState::DivergedByBankSwitch
    );

    let diverged = engine.sync_automation_frame(b1, &[(ControlId::new(1)?, 0.9)], 600)?;
    assert_eq!(diverged, 1);

    let preset_applied = engine.apply_preset_to_bank(b1, PresetId::new(3)?, 700)?;
    assert_eq!(preset_applied, 2);

    let custom_preset = TakeoverPreset::new(
        PresetId::new(99)?,
        String::from("自定义直播模式"),
        String::from("适用于播客与直播推子"),
        TakeoverConfig::default_strict_live(),
    )?;
    engine.register_preset(custom_preset)?;
    assert_eq!(engine.presets().len(), 7);

    let report = engine.health_report();
    assert_eq!(report.total_banks, 2);
    assert_eq!(report.total_bindings, 3);
    assert!(!engine.export_summary_lines().is_empty());
    Ok(())
}

#[test]
fn snapshot_restore_and_checksum_tamper_detection() -> Result<(), TakeoverError> {
    let (mut engine, b1, _b2) = build_engine_with_two_banks()?;
    let snap = engine.capture_snapshot(1000);
    snap.verify()?;
    assert_eq!(snap.entries.len(), 3);

    engine.process_input(b1, ControlId::new(1)?, 0.72, 1100)?;
    assert_eq!(
        engine.bank(b1)?.binding(ControlId::new(1)?)?.state,
        LockState::Caught
    );

    let restored = engine.restore_snapshot(&snap, 1200)?;
    assert_eq!(restored, 3);
    assert_eq!(
        engine.bank(b1)?.binding(ControlId::new(1)?)?.state,
        LockState::WaitingPickup
    );

    let mut tampered: EngineSnapshot = snap.clone();
    tampered.checksum ^= 0x1;
    assert!(matches!(
        tampered.verify(),
        Err(TakeoverError::SnapshotChecksumMismatch { .. })
    ));

    let mut bad_ver = snap;
    bad_ver.schema_version = 99;
    assert!(matches!(
        bad_ver.verify(),
        Err(TakeoverError::SnapshotVersionMismatch { .. })
    ));

    assert_eq!(fnv1a_hash(b"pickup"), fnv1a_hash(b"pickup"));
    assert_ne!(fnv1a_hash(b"pickup"), fnv1a_hash(b"scale"));
    Ok(())
}

#[test]
fn bank_capacity_and_duplicate_control_guards() -> Result<(), TakeoverError> {
    let bank_id = BankId::new(10)?;
    let mut bank = TakeoverBank::new(bank_id, String::from("紧凑控制库"), 2)?;
    let f1 = build_binding(
        10,
        1,
        100,
        "通道一",
        0.3,
        0.8,
        TakeoverConfig::default_pickup(),
    )?;
    let f1_dup = build_binding(
        10,
        2,
        101,
        "重复控制端",
        0.4,
        0.6,
        TakeoverConfig::default_pickup(),
    )?;
    let f2 = build_binding(
        11,
        2,
        102,
        "通道二",
        0.5,
        0.5,
        TakeoverConfig::default_pickup(),
    )?;
    let f3 = build_binding(
        12,
        3,
        103,
        "通道三",
        0.1,
        0.9,
        TakeoverConfig::default_pickup(),
    )?;

    bank.register_binding(f1)?;
    assert_eq!(
        bank.register_binding(f1_dup),
        Err(TakeoverError::DuplicateControl(ControlId::new(10)?))
    );
    bank.register_binding(f2)?;
    assert_eq!(
        bank.register_binding(f3),
        Err(TakeoverError::BankCapacityExceeded { bank_id, limit: 2 })
    );

    let locked = bank.locked_controls();
    assert!(locked.contains(&ControlId::new(10)?));
    assert!(!locked.contains(&ControlId::new(11)?));
    Ok(())
}

#[test]
fn batch_input_and_audit_log_eviction_limit() -> Result<(), TakeoverError> {
    let mut engine = TakeoverEngine::new(16);
    let bank_id = BankId::new(1)?;
    let bank = TakeoverBank::new(bank_id, String::from("批处理库"), 8)?;
    engine.add_bank(bank)?;
    let binding = build_binding(
        1,
        1,
        50,
        "主总线推子",
        0.5,
        0.5,
        TakeoverConfig::default_pickup(),
    )?;
    engine.register_binding(bank_id, binding, 1)?;

    let mut batch = Vec::new();
    for i in 0..24u64 {
        let val = 0.5 + (i as f64) * 0.01;
        batch.push((ControlId::new(1)?, val.min(1.0), 10 + i * 10));
    }
    let decisions = engine.process_input_batch(bank_id, &batch)?;
    assert_eq!(decisions.len(), 24);
    assert!(engine.events().len() <= 16);

    let last = engine.events().back().map(|e| e.sequence).unwrap_or(0);
    assert!(last >= 25);
    Ok(())
}

#[test]
fn pickup_from_above_and_inverted_polarity_raw_input() -> Result<(), TakeoverError> {
    let mut cfg = TakeoverConfig::default_pickup();
    cfg.invert_polarity = true;
    cfg.input_resolution = InputResolution::Midi7Bit;
    let mut binding = build_binding(8, 4, 80, "反向推子", 0.9, 0.3, cfg)?;
    assert_eq!(binding.pickup_direction, PickupDirection::FromAbove);

    let d1 = binding.process_raw_input(38, 100)?;
    assert_eq!(d1.applied_parameter_value, None);
    assert_eq!(d1.led_hint, LedHintPattern::BlinkDownFast);

    let d2 = binding.process_raw_input(89, 130)?;
    assert!(d2.crossed_target);
    assert_eq!(d2.state_after, LockState::Caught);
    assert_eq!(d2.event_kind, TakeoverEventKind::Caught);
    assert!(binding.param_value <= 0.45);
    assert_eq!(
        binding.process_raw_input(90, 120),
        Err(TakeoverError::TimestampRegression {
            previous: 130,
            current: 120,
        })
    );
    Ok(())
}
