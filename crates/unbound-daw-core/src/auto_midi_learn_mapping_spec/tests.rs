use super::*;

fn ch(v: u8) -> MidiChannel {
    match MidiChannel::new(v) {
        Ok(c) => c,
        Err(_) => std::process::abort(),
    }
}

fn cc(v: u8) -> CcNumber {
    match CcNumber::new(v) {
        Ok(c) => c,
        Err(_) => std::process::abort(),
    }
}

fn target(id: &str, name: &str, min_v: f64, max_v: f64) -> ParameterTarget {
    match ParameterTarget::new(id.to_string(), name.to_string(), min_v, max_v) {
        Ok(t) => t,
        Err(_) => std::process::abort(),
    }
}

#[test]
fn channel_and_cc_validation() {
    assert!(MidiChannel::new(0).is_ok());
    assert!(MidiChannel::new(15).is_ok());
    assert_eq!(
        MidiChannel::new(16),
        Err(MidiLearnError::InvalidChannel(16))
    );
    assert!(CcNumber::new(0).is_ok());
    assert!(CcNumber::new(127).is_ok());
    assert_eq!(
        CcNumber::new(128),
        Err(MidiLearnError::InvalidCcNumber(128))
    );
    assert!(CcSource::new_14bit(ch(0), cc(7)).is_ok());
    assert_eq!(
        CcSource::new_14bit(ch(0), cc(32)),
        Err(MidiLearnError::InvalidHighResMsb(32))
    );
}

#[test]
fn chinese_error_messages_are_present() {
    let err = MidiLearnError::InvalidChannel(99);
    assert!(err.to_string().contains("无效的 MIDI 通道"));
    let lock_err = MidiLearnError::MappingLocked("ml-1".to_string());
    assert!(lock_err.to_string().contains("已锁定"));
    let conflict_err = MidiLearnError::UnresolvedConflict;
    assert!(conflict_err.to_string().contains("冲突"));
}

#[test]
fn learn_state_machine_and_locking_lifecycle() {
    let mut engine = MidiLearnEngine::new();
    assert_eq!(engine.state(), &LearnState::Idle);
    assert!(engine.begin_learn("track1.gain").is_ok());
    assert!(matches!(
        engine.state(),
        LearnState::WaitingForLearn { target_param_id } if target_param_id == "track1.gain"
    ));

    let src = CcSource::new_7bit(ch(0), cc(7));
    assert!(engine.capture_source(src).is_ok());
    assert!(matches!(engine.state(), LearnState::Captured { .. }));

    let mapping_id = engine
        .commit_captured(
            target("track1.gain", "轨一增益", -60.0, 12.0),
            ControlMode::Absolute,
            MappingRange::full(false),
            TakeoverMode::Immediate,
            0.5,
        )
        .ok();
    assert!(mapping_id.is_some());
    let mapping_id = match mapping_id {
        Some(v) => v,
        None => return,
    };
    assert_eq!(engine.state(), &LearnState::Idle);
    assert_eq!(engine.mappings().len(), 1);

    assert!(engine.lock_mapping(&mapping_id).is_ok());
    assert!(matches!(engine.state(), LearnState::Locked { .. }));
    assert_eq!(
        engine.remove_mapping(&mapping_id),
        Err(MidiLearnError::MappingLocked(mapping_id.clone()))
    );
    assert!(matches!(
        engine.begin_learn("track2.pan"),
        Err(MidiLearnError::InvalidStateTransition { .. })
    ));

    assert!(engine.unlock_mapping(&mapping_id).is_ok());
    assert_eq!(engine.state(), &LearnState::Idle);
    assert!(engine.remove_mapping(&mapping_id).is_ok());
    assert!(engine.mappings().is_empty());
}

#[test]
fn conflict_detection_and_resolution_policies() {
    let mut engine = MidiLearnEngine::new();
    let src7 = CcSource::new_7bit(ch(1), cc(10));
    assert!(engine.begin_learn("p1").is_ok());
    assert!(engine.capture_source(src7).is_ok());
    let first = engine
        .commit_captured(
            target("p1", "参数一", 0.0, 1.0),
            ControlMode::Absolute,
            MappingRange::full(false),
            TakeoverMode::Immediate,
            0.0,
        )
        .ok();
    assert!(first.is_some());

    assert!(engine.begin_learn("p2").is_ok());
    assert!(engine.capture_source(src7).is_ok());
    assert!(matches!(engine.state(), LearnState::Conflict { .. }));

    let kept = engine
        .resolve_conflict(
            ConflictResolution::KeepExisting,
            target("p2", "参数二", 0.0, 1.0),
            ControlMode::Absolute,
            MappingRange::full(false),
            TakeoverMode::Immediate,
            0.0,
        )
        .ok();
    assert_eq!(kept, Some(None));
    assert_eq!(engine.mappings().len(), 1);

    assert!(engine.begin_learn("p2").is_ok());
    assert!(engine.capture_source(src7).is_ok());
    let replaced = engine
        .resolve_conflict(
            ConflictResolution::ReplaceExisting,
            target("p2", "参数二", 0.0, 1.0),
            ControlMode::Absolute,
            MappingRange::full(false),
            TakeoverMode::Immediate,
            0.0,
        )
        .ok();
    assert!(matches!(replaced, Some(Some(_))));
    assert_eq!(engine.mappings().len(), 1);
    assert_eq!(engine.mappings()[0].target.param_id, "p2");

    assert!(engine.begin_learn("p3").is_ok());
    assert!(engine.capture_source(src7).is_ok());
    let shared = engine
        .resolve_conflict(
            ConflictResolution::AllowShared,
            target("p3", "参数三", 0.0, 1.0),
            ControlMode::Absolute,
            MappingRange::full(false),
            TakeoverMode::Immediate,
            0.0,
        )
        .ok();
    assert!(matches!(shared, Some(Some(_))));
    assert_eq!(engine.mappings().len(), 2);
}

#[test]
fn conflict_detects_7bit_vs_14bit_overlap() {
    let std_lsb = CcSource::new_7bit(ch(0), cc(39));
    let hi_res = match CcSource::new_14bit(ch(0), cc(7)) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(std_lsb.overlaps(&hi_res));
    assert!(hi_res.overlaps(&std_lsb));
    let other_ch = CcSource::new_7bit(ch(2), cc(39));
    assert!(!other_ch.overlaps(&hi_res));
}

#[test]
fn seven_bit_and_fourteen_bit_cc_mapping() {
    let mut engine = MidiLearnEngine::new();
    let src14 = match CcSource::new_14bit(ch(0), cc(1)) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(engine.begin_learn("filter.cutoff").is_ok());
    assert!(engine.capture_source(src14).is_ok());
    let range = match MappingRange::new(0.2, 0.8, false) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(
        engine
            .commit_captured(
                target("filter.cutoff", "截止频率", 20.0, 20_000.0),
                ControlMode::Absolute,
                range,
                TakeoverMode::Immediate,
                0.2,
            )
            .is_ok()
    );

    let r_msb = engine.handle_cc_7bit(ch(0), cc(1), 64).ok();
    assert_eq!(r_msb, Some(Vec::new()));
    let r_pair = engine.handle_cc_7bit(ch(0), cc(33), 0).ok();
    let Some(events) = r_pair else {
        return;
    };
    assert_eq!(events.len(), 1);
    let norm = events[0].normalized_value;
    assert!((norm - (0.2 + 0.6 * (8192.0 / 16383.0))).abs() < 1e-6);

    let direct = engine.handle_cc_14bit(ch(0), cc(1), 16_383).ok();
    let Some(direct_events) = direct else {
        return;
    };
    assert_eq!(direct_events.len(), 1);
    assert!((direct_events[0].normalized_value - 0.8).abs() < 1e-6);
}

#[test]
fn relative_encoder_twos_complement_and_offset_binary() {
    assert_eq!(
        decode_relative_delta(RelativeEncoding::TwosComplement, 0),
        Ok(0)
    );
    assert_eq!(
        decode_relative_delta(RelativeEncoding::TwosComplement, 1),
        Ok(1)
    );
    assert_eq!(
        decode_relative_delta(RelativeEncoding::TwosComplement, 63),
        Ok(63)
    );
    assert_eq!(
        decode_relative_delta(RelativeEncoding::TwosComplement, 64),
        Ok(0)
    );
    assert_eq!(
        decode_relative_delta(RelativeEncoding::TwosComplement, 127),
        Ok(-1)
    );
    assert_eq!(
        decode_relative_delta(RelativeEncoding::TwosComplement, 65),
        Ok(-63)
    );

    assert_eq!(
        decode_relative_delta(RelativeEncoding::OffsetBinary, 64),
        Ok(0)
    );
    assert_eq!(
        decode_relative_delta(RelativeEncoding::OffsetBinary, 65),
        Ok(1)
    );
    assert_eq!(
        decode_relative_delta(RelativeEncoding::OffsetBinary, 63),
        Ok(-1)
    );
    assert_eq!(
        decode_relative_delta(RelativeEncoding::OffsetBinary, 127),
        Ok(63)
    );
    assert_eq!(
        decode_relative_delta(RelativeEncoding::OffsetBinary, 0),
        Ok(-64)
    );

    assert_eq!(
        decode_relative_delta(RelativeEncoding::TwosComplement, 128),
        Err(MidiLearnError::InvalidDataByte(128))
    );
}

#[test]
fn relative_encoder_with_range_inversion() {
    let mut engine = MidiLearnEngine::new();
    let src = CcSource::new_7bit(ch(0), cc(20));
    let mode = match ControlMode::relative(RelativeEncoding::TwosComplement, 0.05) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(engine.begin_learn("send.a").is_ok());
    assert!(engine.capture_source(src).is_ok());
    assert!(
        engine
            .commit_captured(
                target("send.a", "发送量 A", 0.0, 100.0),
                mode,
                MappingRange::full(true),
                TakeoverMode::Immediate,
                0.5,
            )
            .is_ok()
    );
    let res = engine.handle_cc_7bit(ch(0), cc(20), 2).ok();
    let Some(events) = res else {
        return;
    };
    assert_eq!(events.len(), 1);
    assert!((events[0].normalized_value - 0.4).abs() < 1e-9);
    assert!((events[0].mapped_value - 40.0).abs() < 1e-6);
}

#[test]
fn pickup_soft_takeover_prevents_jump_and_engages_on_crossing() {
    let mode = match TakeoverMode::pickup(0.02) {
        Ok(m) => m,
        Err(_) => return,
    };
    let mut tracker = PickupTracker::new(0.7);
    assert!(!tracker.is_engaged());
    assert_eq!(tracker.process_absolute(0.2, mode), None);
    assert!(!tracker.is_engaged());
    assert_eq!(tracker.process_absolute(0.5, mode), None);
    let crossed = tracker.process_absolute(0.85, mode);
    assert_eq!(crossed, Some(0.85));
    assert!(tracker.is_engaged());
    assert_eq!(tracker.process_absolute(0.6, mode), Some(0.6));

    tracker.sync_target(0.2);
    assert!(!tracker.is_engaged());
    assert!((tracker.last_target_norm() - 0.2).abs() < 1e-9);
    assert_eq!(tracker.process_absolute(0.9, mode), None);
    assert_eq!(tracker.process_absolute(0.21, mode), Some(0.21));
    assert!(tracker.is_engaged());
}

#[test]
fn engine_sync_parameter_and_inverted_absolute_range() {
    let mut engine = MidiLearnEngine::new();
    let src = CcSource::new_7bit(ch(3), cc(74));
    let takeover = match TakeoverMode::pickup(0.03) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert!(engine.begin_learn("dry_wet").is_ok());
    assert!(engine.capture_source(src).is_ok());
    assert!(
        engine
            .commit_captured(
                target("dry_wet", "干湿比", 0.0, 100.0),
                ControlMode::Absolute,
                MappingRange::full(true),
                takeover,
                0.8,
            )
            .is_ok()
    );
    let blocked = engine.handle_cc_7bit(ch(3), cc(74), 127).ok();
    assert_eq!(blocked, Some(Vec::new()));
    engine.sync_parameter_normalized("dry_wet", 0.0);
    let engaged = engine.handle_cc_7bit(ch(3), cc(74), 127).ok();
    let Some(events) = engaged else {
        return;
    };
    assert_eq!(events.len(), 1);
    assert!((events[0].normalized_value - 0.0).abs() < 1e-9);
    assert!((events[0].mapped_value - 0.0).abs() < 1e-9);
    engine.cancel_learn();
    assert_eq!(engine.state(), &LearnState::Idle);
}
