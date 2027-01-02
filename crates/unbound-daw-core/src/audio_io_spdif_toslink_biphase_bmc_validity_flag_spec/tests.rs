use super::{
    ChannelStatusAudioMode, NonPcmMuteProtector, OutputProtectionState, ProtectionEventKind,
    SpdifProtectionConfig, SpdifSpecError, SpdifSubframe, SubframePreamble, ValidityFlagPolicy,
    audit_bmc_stream,
};

#[test]
fn bmc_roundtrip_all_preambles_and_polarities() -> Result<(), SpdifSpecError> {
    for prev_level in [false, true] {
        for (preamble, sample, validity) in [
            (SubframePreamble::BlockStartLeft, 0x05_A3C1, false),
            (SubframePreamble::Left, 0x00_0000, true),
            (SubframePreamble::Right, 0x0F_FFFF, false),
        ] {
            let frame = SpdifSubframe::build(preamble, 0x0A, sample, validity, true, false)?;
            let encoded = frame.encode_bmc(prev_level);
            let decoded = SpdifSubframe::decode_bmc(&encoded, prev_level)?;
            assert_eq!(decoded, frame);
            assert_eq!(SpdifSubframe::subframe_bit_count(), 32);
        }
    }
    Ok(())
}

#[test]
fn bmc_detects_missing_boundary_transition() -> Result<(), SpdifSpecError> {
    let frame = SpdifSubframe::build(SubframePreamble::Left, 0, 0x12345, false, false, false)?;
    let mut encoded = frame.encode_bmc(false);
    encoded[8] = encoded[7];
    let err = SpdifSubframe::decode_bmc(&encoded, false);
    assert!(matches!(
        err,
        Err(SpdifSpecError::MissingBoundaryTransition { bit_index: 4 })
    ));
    Ok(())
}

#[test]
fn bmc_detects_invalid_preamble_and_length() {
    let bad = [false; 10];
    assert!(matches!(
        SpdifSubframe::decode_bmc(&bad, false),
        Err(SpdifSpecError::InvalidSymbolLength {
            required: 64,
            actual: 10
        })
    ));

    let bad_preamble = [false; 64];
    assert!(matches!(
        SpdifSubframe::decode_bmc(&bad_preamble, false),
        Err(SpdifSpecError::InvalidPreamblePattern { prev_level: false })
    ));
}

#[test]
fn strict_mute_on_validity_flag_and_recovery_hysteresis() -> Result<(), SpdifSpecError> {
    let config = SpdifProtectionConfig {
        policy: ValidityFlagPolicy::StrictMuteOnInvalid,
        ramp_down_steps: 2,
        recovery_confirm_subframes: 2,
    };
    let mut protector = NonPcmMuteProtector::new(config)?;

    let valid_l = SpdifSubframe::build(SubframePreamble::Left, 0, 0x01000, false, false, false)?;
    let d0 = protector.process_subframe(valid_l)?;
    assert_eq!(d0.state, OutputProtectionState::NormalPcm);
    assert_eq!(d0.output_sample, 0x01000);
    assert!(!d0.muted);

    let invalid_l = SpdifSubframe::build(SubframePreamble::Left, 0, 0x0FFFF, true, false, false)?;
    let d1 = protector.process_subframe(invalid_l)?;
    assert_eq!(
        d1.state,
        OutputProtectionState::SoftRampingDown { remaining_steps: 1 }
    );
    assert_eq!(d1.output_sample, 0);
    assert_eq!(d1.output_gain, 0.5);

    let d2 = protector.process_subframe(invalid_l)?;
    assert_eq!(d2.state, OutputProtectionState::HardMuted);
    assert!(d2.muted);
    assert_eq!(d2.output_gain, 0.0);

    let r1 = protector.process_subframe(valid_l)?;
    assert_eq!(r1.state, OutputProtectionState::HardMuted);
    assert!(r1.muted);

    let r2 = protector.process_subframe(valid_l)?;
    assert_eq!(r2.state, OutputProtectionState::NormalPcm);
    assert!(!r2.muted);
    assert!(
        protector
            .events()
            .contains(&ProtectionEventKind::ValidityFlagRaised)
    );
    assert!(
        protector
            .events()
            .contains(&ProtectionEventKind::HardMuteEngaged)
    );
    assert!(
        protector
            .events()
            .contains(&ProtectionEventKind::RecoveryConfirmed)
    );
    Ok(())
}

#[test]
fn hold_last_sample_then_mute_on_limit() -> Result<(), SpdifSpecError> {
    let config = SpdifProtectionConfig {
        policy: ValidityFlagPolicy::HoldLastSample {
            max_hold_subframes: 1,
        },
        ramp_down_steps: 0,
        recovery_confirm_subframes: 1,
    };
    let mut protector = NonPcmMuteProtector::new(config)?;
    let valid = SpdifSubframe::build(SubframePreamble::Left, 0, 0x02222, false, false, false)?;
    let invalid = SpdifSubframe::build(SubframePreamble::Left, 0, 0x09999, true, false, false)?;

    let _ = protector.process_subframe(valid)?;
    let held = protector.process_subframe(invalid)?;
    assert_eq!(held.output_sample, 0x02222);
    assert!(!held.muted);

    let muted = protector.process_subframe(invalid)?;
    assert_eq!(muted.state, OutputProtectionState::HardMuted);
    assert_eq!(muted.output_sample, 0);
    assert!(muted.muted);
    assert!(
        protector
            .events()
            .contains(&ProtectionEventKind::HoldLimitExceeded)
    );
    Ok(())
}

#[test]
fn iec61937_burst_and_non_pcm_status_trigger_protection() -> Result<(), SpdifSpecError> {
    let config = SpdifProtectionConfig {
        policy: ValidityFlagPolicy::StrictMuteOnInvalid,
        ramp_down_steps: 0,
        recovery_confirm_subframes: 2,
    };
    let mut protector = NonPcmMuteProtector::new(config)?;
    let left_pa = SpdifSubframe::build(
        SubframePreamble::BlockStartLeft,
        0,
        0xF872 << 4,
        false,
        false,
        false,
    )?;
    let right_pb =
        SpdifSubframe::build(SubframePreamble::Right, 0, 0x4E1F << 4, false, false, false)?;

    let _ = protector.process_subframe(left_pa)?;
    let d_pb = protector.process_subframe(right_pb)?;
    assert!(protector.burst_detected());
    assert_eq!(d_pb.state, OutputProtectionState::HardMuted);
    assert!(
        protector
            .events()
            .contains(&ProtectionEventKind::Iec61937BurstDetected)
    );

    protector.set_channel_status_audio_mode(ChannelStatusAudioMode::NonLinearPcm);
    assert_eq!(protector.audio_mode(), ChannelStatusAudioMode::NonLinearPcm);
    assert!(
        protector
            .events()
            .contains(&ProtectionEventKind::NonPcmStatusDetected)
    );
    Ok(())
}

#[test]
fn passthrough_policy_and_stream_audit() -> Result<(), SpdifSpecError> {
    let f0 = SpdifSubframe::build(
        SubframePreamble::BlockStartLeft,
        0,
        0x01111,
        false,
        false,
        false,
    )?;
    let f1 = SpdifSubframe::build(SubframePreamble::Right, 0, 0x02222, true, false, true)?;
    let e0 = f0.encode_bmc(false);
    let e1 = f1.encode_bmc(e0[63]);

    let config = SpdifProtectionConfig {
        policy: ValidityFlagPolicy::AllowPassthrough,
        ramp_down_steps: 0,
        recovery_confirm_subframes: 1,
    };
    let report = audit_bmc_stream(&[e0, e1], false, config)?;
    assert_eq!(report.decoded_subframes, 2);
    assert_eq!(report.muted_subframes, 0);
    assert_eq!(report.passthrough_subframes, 1);
    assert_eq!(report.final_state, OutputProtectionState::NonPcmPassthrough);
    assert!(
        report
            .events
            .contains(&ProtectionEventKind::PassthroughEnabled)
    );
    Ok(())
}

#[test]
fn parity_and_config_validation_errors() -> Result<(), SpdifSpecError> {
    let mut frame = SpdifSubframe::build(SubframePreamble::Left, 0, 1, false, false, false)?;
    frame.parity = !frame.parity;
    assert!(matches!(
        frame.verify_parity(),
        Err(SpdifSpecError::ParityMismatch { .. })
    ));

    let bad_aux = SpdifSubframe::build(SubframePreamble::Left, 0x10, 0, false, false, false);
    assert!(matches!(
        bad_aux,
        Err(SpdifSpecError::AuxOutOfRange { value: 0x10 })
    ));

    let bad_sample =
        SpdifSubframe::build(SubframePreamble::Left, 0, 0x0010_0000, false, false, false);
    assert!(matches!(
        bad_sample,
        Err(SpdifSpecError::SampleOutOfRange { value: 0x0010_0000 })
    ));

    let bad_cfg = SpdifProtectionConfig {
        policy: ValidityFlagPolicy::HoldLastSample {
            max_hold_subframes: 0,
        },
        ramp_down_steps: 0,
        recovery_confirm_subframes: 1,
    };
    assert!(matches!(
        NonPcmMuteProtector::new(bad_cfg),
        Err(SpdifSpecError::InvalidHoldLimit { limit: 0 })
    ));

    let mut protector = NonPcmMuteProtector::new(SpdifProtectionConfig {
        policy: ValidityFlagPolicy::StrictMuteOnInvalid,
        ramp_down_steps: 0,
        recovery_confirm_subframes: 1,
    })?;
    protector.record_parity_error(0)?;
    protector.record_preamble_error(1)?;
    assert_eq!(protector.channel_stats(0)?.parity_errors, 1);
    assert_eq!(protector.channel_stats(1)?.preamble_errors, 1);
    assert!(matches!(
        protector.channel_stats(2),
        Err(SpdifSpecError::UnknownChannel { channel: 2 })
    ));
    Ok(())
}
