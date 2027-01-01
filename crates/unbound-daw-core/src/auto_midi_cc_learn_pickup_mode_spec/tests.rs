use super::{
    BindingId, CcResolutionMode, ConflictArbitrationPolicy, ConflictResolutionOutcome,
    ControllerSourceKey, CurveType, LearnSessionState, MidiCcLearnError, MidiCcLearnRegistry,
    MidiCcMessage, MidiCcNumber, MidiChannel, ParameterTargetId, ProcessCcResult, RangeMappingSpec,
    RelativeEncoding, TakeoverMode, TakeoverState,
};

fn source(device: &str, ch: u8, cc: u8) -> Result<ControllerSourceKey, String> {
    let channel = MidiChannel::new(ch).map_err(|e| e.to_string())?;
    let cc_num = MidiCcNumber::new(cc).map_err(|e| e.to_string())?;
    ControllerSourceKey::new(device, channel, cc_num).map_err(|e| e.to_string())
}

fn target(name: &str) -> Result<ParameterTargetId, String> {
    ParameterTargetId::new(name).map_err(|e| e.to_string())
}

fn cc_msg(device: &str, ch: u8, cc: u8, value: u8, ts: u64) -> Result<MidiCcMessage, String> {
    let key = source(device, ch, cc)?;
    MidiCcMessage::new(key, value, ts).map_err(|e| e.to_string())
}

#[test]
fn test_validation_and_chinese_error_messages() -> Result<(), String> {
    let errors = [
        MidiCcLearnError::InvalidChannel { channel: 16 },
        MidiCcLearnError::InvalidCcNumber { cc: 128 },
        MidiCcLearnError::InvalidDataByte { value: 200 },
        MidiCcLearnError::InvalidHighResMsbCc { cc: 40 },
        MidiCcLearnError::InvalidRange,
        MidiCcLearnError::InvalidTolerance,
        MidiCcLearnError::InvalidCurveExponent,
        MidiCcLearnError::InvalidDeadzone,
        MidiCcLearnError::InvalidScaleStrength,
        MidiCcLearnError::InvalidEncoderStep,
        MidiCcLearnError::EmptyTargetId,
        MidiCcLearnError::EmptyDeviceId,
        MidiCcLearnError::BindingAlreadyExists,
        MidiCcLearnError::BindingNotFound { binding_id: 99 },
        MidiCcLearnError::LearnSessionNotArmed,
        MidiCcLearnError::InvalidNormalizedValue,
        MidiCcLearnError::InvalidMaxTargets,
        MidiCcLearnError::MultiTargetLimitReached { max_targets: 2 },
    ];

    for err in &errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        let dyn_err: &dyn std::error::Error = err;
        assert!(!dyn_err.to_string().is_empty());
    }

    assert!(MidiChannel::new(16).is_err());
    assert!(MidiCcNumber::new(128).is_err());
    assert!(
        MidiCcNumber::new(32)
            .map_err(|e| e.to_string())?
            .high_res_lsb_pair()
            .is_err()
    );
    assert!(ParameterTargetId::new("   ").is_err());
    assert!(
        ControllerSourceKey::new(
            "",
            MidiChannel::new(0).map_err(|e| e.to_string())?,
            MidiCcNumber::new(1).map_err(|e| e.to_string())?,
        )
        .is_err()
    );
    assert!(MidiCcMessage::new(source("ctrl", 0, 1)?, 128, 0).is_err());
    assert!(
        ConflictArbitrationPolicy::MultiTargetFanout { max_targets: 0 }
            .validate()
            .is_err()
    );
    assert!(
        TakeoverMode::Pickup {
            catch_tolerance: 0.05,
            hysteresis: 0.02,
        }
        .validate()
        .is_err()
    );
    assert!(
        TakeoverMode::ValueScaling {
            convergence_gain: 0.0,
            snap_threshold: 0.01,
        }
        .validate()
        .is_err()
    );
    assert!(
        CcResolutionMode::RelativeEncoder {
            encoding: RelativeEncoding::TwosComplement,
            step_size: 0.0,
            acceleration: 0.1,
        }
        .validate(MidiCcNumber::new(10).map_err(|e| e.to_string())?)
        .is_err()
    );

    Ok(())
}

#[test]
fn test_relative_encoder_three_encodings() -> Result<(), String> {
    assert_eq!(
        RelativeEncoding::TwosComplement
            .decode_steps(1)
            .map_err(|e| e.to_string())?,
        1
    );
    assert_eq!(
        RelativeEncoding::TwosComplement
            .decode_steps(63)
            .map_err(|e| e.to_string())?,
        63
    );
    assert_eq!(
        RelativeEncoding::TwosComplement
            .decode_steps(127)
            .map_err(|e| e.to_string())?,
        -1
    );
    assert_eq!(
        RelativeEncoding::TwosComplement
            .decode_steps(120)
            .map_err(|e| e.to_string())?,
        -8
    );
    assert_eq!(
        RelativeEncoding::TwosComplement
            .decode_steps(0)
            .map_err(|e| e.to_string())?,
        0
    );

    assert_eq!(
        RelativeEncoding::BinaryOffset
            .decode_steps(64)
            .map_err(|e| e.to_string())?,
        0
    );
    assert_eq!(
        RelativeEncoding::BinaryOffset
            .decode_steps(67)
            .map_err(|e| e.to_string())?,
        3
    );
    assert_eq!(
        RelativeEncoding::BinaryOffset
            .decode_steps(60)
            .map_err(|e| e.to_string())?,
        -4
    );

    assert_eq!(
        RelativeEncoding::SignMagnitude
            .decode_steps(5)
            .map_err(|e| e.to_string())?,
        5
    );
    assert_eq!(
        RelativeEncoding::SignMagnitude
            .decode_steps(64)
            .map_err(|e| e.to_string())?,
        0
    );
    assert_eq!(
        RelativeEncoding::SignMagnitude
            .decode_steps(69)
            .map_err(|e| e.to_string())?,
        -5
    );

    assert!(RelativeEncoding::TwosComplement.decode_steps(128).is_err());

    let mut reg = MidiCcLearnRegistry::new();
    let src = source("encoder-a", 2, 16)?;
    let tgt = target("synth.filter.cutoff")?;
    reg.register_binding(
        src,
        tgt.clone(),
        CcResolutionMode::RelativeEncoder {
            encoding: RelativeEncoding::TwosComplement,
            step_size: 0.02,
            acceleration: 0.5,
        },
        TakeoverMode::Immediate,
        RangeMappingSpec {
            output_min: 20.0,
            output_max: 20000.0,
            inverted: false,
            low_deadzone: 0.0,
            high_deadzone: 0.0,
            curve: CurveType::Linear,
        },
        ConflictArbitrationPolicy::ExclusiveOverwrite,
    )
    .map_err(|e| e.to_string())?;

    reg.set_parameter_external(&tgt, 0.5)
        .map_err(|e| e.to_string())?;

    let msg_up = cc_msg("encoder-a", 2, 16, 3, 10)?;
    let res = reg.process_midi_cc(&msg_up).map_err(|e| e.to_string())?;
    let ProcessCcResult::Dispatched(evals) = res else {
        return Err(String::from("预期返回 Dispatched"));
    };
    assert_eq!(evals.len(), 1);
    assert!(evals[0].applied);
    assert!((evals[0].new_normalized - 0.62).abs() < 1e-6);

    let msg_down = cc_msg("encoder-a", 2, 16, 127, 20)?;
    let res_down = reg.process_midi_cc(&msg_down).map_err(|e| e.to_string())?;
    let ProcessCcResult::Dispatched(evals_down) = res_down else {
        return Err(String::from("预期返回 Dispatched"));
    };
    assert!((evals_down[0].new_normalized - 0.60).abs() < 1e-6);

    Ok(())
}

#[test]
fn test_14bit_msb_lsb_decoding_and_commit_mode() -> Result<(), String> {
    let mut reg = MidiCcLearnRegistry::new();
    let msb_src = source("fader-bank", 0, 7)?;
    let lsb_cc = msb_src
        .cc()
        .high_res_lsb_pair()
        .map_err(|e| e.to_string())?;
    assert_eq!(lsb_cc.value(), 39);
    let tgt = target("mixer.ch1.volume")?;

    reg.register_binding(
        msb_src,
        tgt.clone(),
        CcResolutionMode::Bit14MsbLsb {
            lsb_cc,
            require_lsb_commit: true,
        },
        TakeoverMode::Immediate,
        RangeMappingSpec::unit_linear(),
        ConflictArbitrationPolicy::ExclusiveOverwrite,
    )
    .map_err(|e| e.to_string())?;

    let msb_msg = cc_msg("fader-bank", 0, 7, 64, 100)?;
    let pending = reg.process_midi_cc(&msb_msg).map_err(|e| e.to_string())?;
    assert_eq!(pending, ProcessCcResult::PendingHighResLsb);

    let lsb_msg = cc_msg("fader-bank", 0, 39, 64, 101)?;
    let committed = reg.process_midi_cc(&lsb_msg).map_err(|e| e.to_string())?;
    let ProcessCcResult::Dispatched(evals) = committed else {
        return Err(String::from("预期 14 位 LSB 提交后返回 Dispatched"));
    };
    assert_eq!(evals.len(), 1);
    let expected = f64::from((64u16 << 7) | 64u16) / 16383.0;
    assert!((evals[0].new_normalized - expected).abs() < 1e-6);
    assert!((evals[0].hardware_normalized - expected).abs() < 1e-6);
    assert_eq!(
        reg.parameter_value(&tgt)
            .ok_or_else(|| String::from("缺少目标参数值"))?,
        evals[0].new_normalized
    );

    Ok(())
}

#[test]
fn test_range_mapping_curves_deadzone_inversion_and_roundtrip() -> Result<(), String> {
    let spec = RangeMappingSpec {
        output_min: -60.0,
        output_max: 12.0,
        inverted: true,
        low_deadzone: 0.1,
        high_deadzone: 0.1,
        curve: CurveType::Logarithmic { exponent: 2.0 },
    };

    assert!((spec.map_to_output(0.05).map_err(|e| e.to_string())? - 12.0).abs() < 1e-6);
    assert!((spec.map_to_output(0.95).map_err(|e| e.to_string())? - (-60.0)).abs() < 1e-6);

    let mid_out = spec.map_to_output(0.5).map_err(|e| e.to_string())?;
    assert!((mid_out - (-42.0)).abs() < 1e-6);
    let roundtrip_raw = spec
        .invert_output_to_raw(mid_out)
        .map_err(|e| e.to_string())?;
    assert!((roundtrip_raw - 0.5).abs() < 1e-6);

    let exp_spec = RangeMappingSpec {
        output_min: 100.0,
        output_max: 1000.0,
        inverted: false,
        low_deadzone: 0.0,
        high_deadzone: 0.0,
        curve: CurveType::Exponential { steepness: 3.0 },
    };
    let exp_val = exp_spec.map_to_output(0.4).map_err(|e| e.to_string())?;
    let exp_back = exp_spec
        .invert_output_to_raw(exp_val)
        .map_err(|e| e.to_string())?;
    assert!((exp_back - 0.4).abs() < 1e-6);

    let bad_range = RangeMappingSpec {
        output_min: 10.0,
        output_max: 5.0,
        inverted: false,
        low_deadzone: 0.0,
        high_deadzone: 0.0,
        curve: CurveType::Linear,
    };
    assert!(bad_range.validate().is_err());

    let bad_deadzone = RangeMappingSpec {
        output_min: 0.0,
        output_max: 1.0,
        inverted: false,
        low_deadzone: 0.6,
        high_deadzone: 0.4,
        curve: CurveType::Linear,
    };
    assert!(bad_deadzone.validate().is_err());

    let bad_curve = RangeMappingSpec {
        output_min: 0.0,
        output_max: 1.0,
        inverted: false,
        low_deadzone: 0.0,
        high_deadzone: 0.0,
        curve: CurveType::Logarithmic { exponent: 0.0 },
    };
    assert!(bad_curve.validate().is_err());

    Ok(())
}

#[test]
fn test_pickup_mode_crossing_catch_and_hysteresis() -> Result<(), String> {
    let mut reg = MidiCcLearnRegistry::new();
    let src = source("knob-1", 1, 21)?;
    let tgt = target("track.1.pan")?;

    reg.register_binding(
        src,
        tgt.clone(),
        CcResolutionMode::Bit7,
        TakeoverMode::Pickup {
            catch_tolerance: 0.02,
            hysteresis: 0.08,
        },
        RangeMappingSpec::unit_linear(),
        ConflictArbitrationPolicy::ExclusiveOverwrite,
    )
    .map_err(|e| e.to_string())?;

    reg.set_parameter_external(&tgt, 0.5)
        .map_err(|e| e.to_string())?;

    let m1 = cc_msg("knob-1", 1, 21, 20, 1)?;
    let ProcessCcResult::Dispatched(e1) = reg.process_midi_cc(&m1).map_err(|e| e.to_string())?
    else {
        return Err(String::from("预期返回 Dispatched"));
    };
    assert!(!e1[0].applied);
    assert_eq!(e1[0].state, TakeoverState::WaitingPickup);
    assert!((e1[0].new_normalized - 0.5).abs() < 1e-6);

    let m2 = cc_msg("knob-1", 1, 21, 50, 2)?;
    let ProcessCcResult::Dispatched(e2) = reg.process_midi_cc(&m2).map_err(|e| e.to_string())?
    else {
        return Err(String::from("预期返回 Dispatched"));
    };
    assert!(!e2[0].applied);
    assert_eq!(e2[0].state, TakeoverState::WaitingPickup);

    let m3 = cc_msg("knob-1", 1, 21, 75, 3)?;
    let ProcessCcResult::Dispatched(e3) = reg.process_midi_cc(&m3).map_err(|e| e.to_string())?
    else {
        return Err(String::from("预期返回 Dispatched"));
    };
    assert!(e3[0].applied);
    assert_eq!(e3[0].state, TakeoverState::Engaged);
    assert!((e3[0].new_normalized - (75.0 / 127.0)).abs() < 1e-6);

    let disengaged_small = reg
        .set_parameter_external(&tgt, (75.0 / 127.0) + 0.03)
        .map_err(|e| e.to_string())?;
    assert_eq!(disengaged_small, 0);

    let disengaged_large = reg
        .set_parameter_external(&tgt, 0.2)
        .map_err(|e| e.to_string())?;
    assert_eq!(disengaged_large, 1);

    let m4 = cc_msg("knob-1", 1, 21, 80, 4)?;
    let ProcessCcResult::Dispatched(e4) = reg.process_midi_cc(&m4).map_err(|e| e.to_string())?
    else {
        return Err(String::from("预期返回 Dispatched"));
    };
    assert!(!e4[0].applied);
    assert_eq!(e4[0].state, TakeoverState::WaitingPickup);

    Ok(())
}

#[test]
fn test_value_scaling_gradual_convergence_without_jump() -> Result<(), String> {
    let mut reg = MidiCcLearnRegistry::new();
    let src = source("fader-s", 0, 11)?;
    let tgt = target("reverb.mix")?;

    reg.register_binding(
        src,
        tgt.clone(),
        CcResolutionMode::Bit7,
        TakeoverMode::ValueScaling {
            convergence_gain: 1.0,
            snap_threshold: 0.015,
        },
        RangeMappingSpec::unit_linear(),
        ConflictArbitrationPolicy::ExclusiveOverwrite,
    )
    .map_err(|e| e.to_string())?;

    reg.set_parameter_external(&tgt, 0.8)
        .map_err(|e| e.to_string())?;

    let m1 = cc_msg("fader-s", 0, 11, 0, 10)?;
    let ProcessCcResult::Dispatched(e1) = reg.process_midi_cc(&m1).map_err(|e| e.to_string())?
    else {
        return Err(String::from("预期返回 Dispatched"));
    };
    assert!(!e1[0].applied);
    assert_eq!(e1[0].state, TakeoverState::ScalingConvergence);
    assert!((e1[0].new_normalized - 0.8).abs() < 1e-6);

    let m2 = cc_msg("fader-s", 0, 11, 64, 20)?;
    let ProcessCcResult::Dispatched(e2) = reg.process_midi_cc(&m2).map_err(|e| e.to_string())?
    else {
        return Err(String::from("预期返回 Dispatched"));
    };
    assert!(e2[0].applied);
    assert_eq!(e2[0].state, TakeoverState::ScalingConvergence);
    assert!(e2[0].new_normalized > 0.85 && e2[0].new_normalized < 0.95);

    let m3 = cc_msg("fader-s", 0, 11, 127, 30)?;
    let ProcessCcResult::Dispatched(e3) = reg.process_midi_cc(&m3).map_err(|e| e.to_string())?
    else {
        return Err(String::from("预期返回 Dispatched"));
    };
    assert!(e3[0].applied);
    assert_eq!(e3[0].state, TakeoverState::Engaged);
    assert!((e3[0].new_normalized - 1.0).abs() < 1e-6);

    Ok(())
}

#[test]
fn test_conflict_arbitration_and_learn_workflow() -> Result<(), String> {
    let mut reg = MidiCcLearnRegistry::new();
    let src = source("pad-ctrl", 3, 74)?;
    let t1 = target("synth.a.cutoff")?;
    let t2 = target("synth.b.cutoff")?;
    let t3 = target("synth.c.cutoff")?;

    assert!(reg.cancel_learn().is_err());

    reg.arm_learn(
        t1.clone(),
        CcResolutionMode::Bit7,
        TakeoverMode::Immediate,
        RangeMappingSpec::unit_linear(),
        ConflictArbitrationPolicy::RejectOnConflict,
        1000,
        500,
    )
    .map_err(|e| e.to_string())?;
    assert!(matches!(reg.learn_state(), LearnSessionState::Armed { .. }));

    let msg_learn = cc_msg("pad-ctrl", 3, 74, 64, 1200)?;
    let learned = reg.process_midi_cc(&msg_learn).map_err(|e| e.to_string())?;
    let ProcessCcResult::Learned(ConflictResolutionOutcome::Created {
        binding_id: b1,
        replaced_bindings,
    }) = learned
    else {
        return Err(String::from("预期 MIDI Learn 成功创建绑定"));
    };
    assert!(replaced_bindings.is_empty());
    assert_eq!(reg.learn_state(), &LearnSessionState::Idle);
    assert_eq!(reg.binding_count(), 1);

    let reject = reg.register_binding(
        src.clone(),
        t2.clone(),
        CcResolutionMode::Bit7,
        TakeoverMode::Immediate,
        RangeMappingSpec::unit_linear(),
        ConflictArbitrationPolicy::RejectOnConflict,
    );
    assert_eq!(reject, Err(MidiCcLearnError::BindingAlreadyExists));

    let fanout = reg
        .register_binding(
            src.clone(),
            t2.clone(),
            CcResolutionMode::Bit7,
            TakeoverMode::Immediate,
            RangeMappingSpec::unit_linear(),
            ConflictArbitrationPolicy::MultiTargetFanout { max_targets: 2 },
        )
        .map_err(|e| e.to_string())?;
    let ConflictResolutionOutcome::Created { binding_id: b2, .. } = fanout else {
        return Err(String::from("预期扇出模式新增第二个目标"));
    };
    assert_ne!(b1, b2);
    assert_eq!(reg.bindings_for_source(&src).len(), 2);

    let fanout_update = reg
        .register_binding(
            src.clone(),
            t2.clone(),
            CcResolutionMode::Bit7,
            TakeoverMode::Immediate,
            RangeMappingSpec::unit_linear(),
            ConflictArbitrationPolicy::MultiTargetFanout { max_targets: 2 },
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(
        fanout_update,
        ConflictResolutionOutcome::UpdatedExisting { binding_id: b2 }
    );

    let fanout_overflow = reg.register_binding(
        src.clone(),
        t3.clone(),
        CcResolutionMode::Bit7,
        TakeoverMode::Immediate,
        RangeMappingSpec::unit_linear(),
        ConflictArbitrationPolicy::MultiTargetFanout { max_targets: 2 },
    );
    assert_eq!(
        fanout_overflow,
        Err(MidiCcLearnError::MultiTargetLimitReached { max_targets: 2 })
    );

    let overwrite = reg
        .register_binding(
            src.clone(),
            t3.clone(),
            CcResolutionMode::Bit7,
            TakeoverMode::Immediate,
            RangeMappingSpec::unit_linear(),
            ConflictArbitrationPolicy::ExclusiveOverwrite,
        )
        .map_err(|e| e.to_string())?;
    let ConflictResolutionOutcome::Created {
        binding_id: b3,
        replaced_bindings: replaced,
    } = overwrite
    else {
        return Err(String::from("预期独占覆写模式替换旧绑定"));
    };
    assert_eq!(replaced.len(), 2);
    assert_eq!(reg.bindings_for_source(&src).len(), 1);
    assert_eq!(reg.bindings_for_target(&t3).len(), 1);

    let removed = reg.unbind(b3).map_err(|e| e.to_string())?;
    assert_eq!(removed.binding_id, b3);
    assert!(
        reg.unbind(
            BindingId::raw(b3)
                .eq(&b3.raw())
                .then_some(b3)
                .ok_or_else(|| String::from("无效编号"))?
        )
        .is_err()
    );

    let unmapped = reg
        .process_midi_cc(&cc_msg("pad-ctrl", 3, 74, 100, 1300)?)
        .map_err(|e| e.to_string())?;
    assert_eq!(unmapped, ProcessCcResult::Unmapped);

    reg.arm_learn(
        t1.clone(),
        CcResolutionMode::Bit7,
        TakeoverMode::Immediate,
        RangeMappingSpec::unit_linear(),
        ConflictArbitrationPolicy::ExclusiveOverwrite,
        2000,
        100,
    )
    .map_err(|e| e.to_string())?;
    let timed_out = reg
        .process_midi_cc(&cc_msg("pad-ctrl", 3, 74, 50, 2200)?)
        .map_err(|e| e.to_string())?;
    assert_eq!(timed_out, ProcessCcResult::Unmapped);
    assert_eq!(reg.learn_state(), &LearnSessionState::Idle);

    reg.arm_learn(
        t1.clone(),
        CcResolutionMode::Bit7,
        TakeoverMode::Immediate,
        RangeMappingSpec::unit_linear(),
        ConflictArbitrationPolicy::ExclusiveOverwrite,
        3000,
        500,
    )
    .map_err(|e| e.to_string())?;
    reg.cancel_learn().map_err(|e| e.to_string())?;
    assert_eq!(reg.learn_state(), &LearnSessionState::Idle);

    reg.register_binding(
        src,
        t1.clone(),
        CcResolutionMode::Bit7,
        TakeoverMode::Immediate,
        RangeMappingSpec::unit_linear(),
        ConflictArbitrationPolicy::ExclusiveOverwrite,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(reg.unbind_by_target(&t1), 1);
    assert_eq!(reg.binding_count(), 0);

    Ok(())
}
