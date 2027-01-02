use super::*;

#[test]
fn immediate_mode_applies_directly_without_locking_wait() {
    let key = BindingKey::new(0, 74, 1001).ok();
    assert!(key.is_some());
    let key = match key {
        Some(v) => v,
        None => return,
    };
    let mut cfg = TakeoverConfig::default_for_mode(TakeoverMode::Immediate);
    cfg.range_min = 20.0;
    cfg.range_max = 20_000.0;

    let binding = TakeoverBinding::new(1, key, cfg, 5_000.0);
    assert!(binding.is_ok());
    let mut binding = match binding {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(binding.state, TakeoverState::Locked);

    let res = binding.process_raw_midi(127);
    assert!(res.is_ok());
    let dec = match res {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(dec.applied);
    assert!(!dec.jump_prevented);
    assert!((dec.domain_value - 20_000.0).abs() < 1e-6);
    assert_eq!(dec.direction, PickupDirection::None);
}

#[test]
fn pickup_mode_prevents_jump_until_tolerance_or_crossover() {
    let key = match BindingKey::new(1, 10, 2002) {
        Ok(v) => v,
        Err(_) => return,
    };
    let cfg = TakeoverConfig::default_for_mode(TakeoverMode::Pickup);
    let mut binding = match TakeoverBinding::new(2, key, cfg, 0.70) {
        Ok(v) => v,
        Err(_) => return,
    };

    let d1 = match binding.process_normalized_midi(0.20) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(!d1.applied);
    assert!(d1.jump_prevented);
    assert_eq!(d1.state, TakeoverState::Catching);
    assert_eq!(d1.direction, PickupDirection::MoveUp);
    assert!((d1.normalized_value - 0.70).abs() < 1e-6);

    let d2 = match binding.process_normalized_midi(0.75) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(d2.applied);
    assert!(!d2.jump_prevented);
    assert_eq!(d2.state, TakeoverState::Locked);
    assert!((d2.normalized_value - 0.75).abs() < 1e-6);
    assert_eq!(binding.takeovers_completed, 1);

    let d3 = match binding.process_normalized_midi(0.40) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(d3.applied);
    assert!((d3.normalized_value - 0.40).abs() < 1e-6);
}

#[test]
fn pickup_mode_rearms_after_external_param_change() {
    let key = match BindingKey::new(0, 7, 3003) {
        Ok(v) => v,
        Err(_) => return,
    };
    let cfg = TakeoverConfig::default_for_mode(TakeoverMode::Pickup);
    let mut binding = match TakeoverBinding::new(3, key, cfg, 0.50) {
        Ok(v) => v,
        Err(_) => return,
    };

    let lock = binding.process_normalized_midi(0.50);
    assert!(lock.is_ok());
    assert_eq!(binding.state, TakeoverState::Locked);

    assert!(binding.notify_external_param_change(0.20).is_ok());
    assert_eq!(binding.state, TakeoverState::Armed);

    let blocked = match binding.process_normalized_midi(0.60) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(!blocked.applied);
    assert!(blocked.jump_prevented);
    assert_eq!(blocked.direction, PickupDirection::MoveDown);
    assert!((blocked.normalized_value - 0.20).abs() < 1e-6);
}

#[test]
fn value_scaling_mode_interpolates_smoothly_to_bounds_and_locks() {
    let key = match BindingKey::new(2, 71, 4004) {
        Ok(v) => v,
        Err(_) => return,
    };
    let cfg = TakeoverConfig::default_for_mode(TakeoverMode::ValueScaling);
    let mut binding = match TakeoverBinding::new(4, key, cfg, 0.80) {
        Ok(v) => v,
        Err(_) => return,
    };

    let anchor = match binding.process_normalized_midi(0.20) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(!anchor.applied);
    assert!(anchor.jump_prevented);
    assert_eq!(anchor.state, TakeoverState::Catching);
    assert_eq!(anchor.direction, PickupDirection::MoveUp);

    let mid = match binding.process_normalized_midi(0.60) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(mid.applied);
    assert_eq!(mid.state, TakeoverState::Catching);
    assert!((mid.normalized_value - 0.90).abs() < 1e-6);

    let end = match binding.process_normalized_midi(1.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(end.applied);
    assert_eq!(end.state, TakeoverState::Locked);
    assert!((end.normalized_value - 1.0).abs() < 1e-6);
    assert_eq!(binding.takeovers_completed, 1);
}

#[test]
fn fourteen_bit_resolution_and_invert_mapping_work() {
    let key = match BindingKey::new(3, 1, 5005) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut cfg = TakeoverConfig::default_for_mode(TakeoverMode::Immediate);
    cfg.resolution = MidiResolution::FourteenBit;
    cfg.range_min = -96.0;
    cfg.range_max = 12.0;
    cfg.invert = true;

    let mut binding = match TakeoverBinding::new(5, key, cfg, 12.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!((binding.param_norm - 0.0).abs() < 1e-6);

    let res = binding.process_raw_midi(16_384);
    assert!(matches!(
        res,
        Err(TakeoverSpecError::MidiValueOutOfRange {
            raw: 16_384,
            max: 16_383
        })
    ));

    let ok_dec = match binding.process_raw_midi(16_383) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!((ok_dec.domain_value - (-96.0)).abs() < 1e-6);
}

#[test]
fn registry_routes_cc_and_audits_deterministically() {
    let mut reg = TakeoverRegistry::new(2);
    let k1 = match BindingKey::new(0, 74, 1) {
        Ok(v) => v,
        Err(_) => return,
    };
    let k2 = match BindingKey::new(0, 74, 2) {
        Ok(v) => v,
        Err(_) => return,
    };
    let k3 = match BindingKey::new(0, 75, 3) {
        Ok(v) => v,
        Err(_) => return,
    };

    let b1 = match TakeoverBinding::new(
        10,
        k1,
        TakeoverConfig::default_for_mode(TakeoverMode::Pickup),
        0.8,
    ) {
        Ok(v) => v,
        Err(_) => return,
    };
    let b2 = match TakeoverBinding::new(
        20,
        k2,
        TakeoverConfig::default_for_mode(TakeoverMode::Immediate),
        0.2,
    ) {
        Ok(v) => v,
        Err(_) => return,
    };
    let b3 = match TakeoverBinding::new(
        30,
        k3,
        TakeoverConfig::default_for_mode(TakeoverMode::Pickup),
        0.5,
    ) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert!(reg.register(b1).is_ok());
    assert!(reg.register(b2).is_ok());
    assert!(matches!(
        reg.register(b3),
        Err(TakeoverSpecError::MaxBindingsExceeded { limit: 2 })
    ));

    let decisions = match reg.route_cc(0, 74, 20) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(decisions.len(), 2);
    assert!(!decisions[0].applied);
    assert!(decisions[1].applied);

    let summary = reg.audit_summary();
    assert_eq!(summary.total_bindings, 2);
    assert_eq!(summary.catching_bindings, 1);
    assert_eq!(summary.locked_bindings, 1);
    assert_eq!(summary.total_events, 2);
    assert_eq!(summary.total_jumps_prevented, 1);

    assert!(reg.unregister(10).is_ok());
    assert!(matches!(
        reg.unregister(10),
        Err(TakeoverSpecError::BindingNotFound { binding_id: 10 })
    ));
}

#[test]
fn error_messages_are_simplified_chinese_and_validation_rejects_bad_config() {
    let mut cfg = TakeoverConfig::default_for_mode(TakeoverMode::Pickup);
    cfg.range_min = 10.0;
    cfg.range_max = 10.0;
    let err = cfg.validate();
    assert!(matches!(err, Err(TakeoverSpecError::InvalidRange { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("参数范围无效"));
    }

    let mut cfg2 = TakeoverConfig::default_for_mode(TakeoverMode::Pickup);
    cfg2.pickup_tolerance = 0.5;
    let err2 = cfg2.validate();
    assert!(matches!(
        err2,
        Err(TakeoverSpecError::InvalidTolerance { .. })
    ));
    if let Err(e) = err2 {
        assert!(e.to_string().contains("拾取容差无效"));
    }

    let bad_ch = BindingKey::new(16, 1, 9);
    assert!(matches!(
        bad_ch,
        Err(TakeoverSpecError::ChannelOutOfRange { channel: 16 })
    ));
    assert_eq!(TakeoverMode::Immediate.label_zh(), "瞬跳");
    assert_eq!(TakeoverMode::Pickup.label_zh(), "拾取");
    assert_eq!(TakeoverMode::ValueScaling.label_zh(), "比例缩放");
}
