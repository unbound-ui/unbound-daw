use super::{
    ChannelPhase, CoalesceProcessor, CommitReason, DeviceCommitMode, DiscardReason, IncDecStepMode,
    MidiCcEvent, NrpnError, ParameterAddress, ParameterKind, TimeoutPolicy,
};

fn ev(channel: u8, cc: u8, value: u8, timestamp_us: u64) -> Result<MidiCcEvent, NrpnError> {
    MidiCcEvent::new(channel, cc, value, timestamp_us)
}

#[test]
fn nrpn_msb_lsb_full_coalesce_and_normalization() -> Result<(), NrpnError> {
    let mut proc = CoalesceProcessor::new(TimeoutPolicy::default_strict())?;
    let batch = [
        ev(2, 99, 10, 1_000)?,
        ev(2, 98, 25, 1_500)?,
        ev(2, 6, 64, 2_000)?,
        ev(2, 38, 0, 2_500)?,
    ];
    let out = proc.process_batch(&batch)?;
    assert_eq!(out.emitted.len(), 1);
    assert!(out.discarded.is_empty());
    let param = out.emitted[0];
    assert_eq!(param.channel, 2);
    assert_eq!(param.address.kind(), ParameterKind::Nrpn);
    assert_eq!(param.address.msb(), 10);
    assert_eq!(param.address.lsb(), 25);
    assert_eq!(param.value, 8192);
    assert_eq!(param.reason, CommitReason::CompleteMsbLsb);
    assert!((param.normalized - (8192.0 / 16383.0)).abs() < 1e-9);
    assert_eq!(proc.channel_phase(2)?, ChannelPhase::ActiveReady);
    Ok(())
}

#[test]
fn rpn_lsb_before_msb_coalesce_works() -> Result<(), NrpnError> {
    let mut proc = CoalesceProcessor::new(TimeoutPolicy::default_rpn_standard())?;
    let batch = [
        ev(0, 100, 0, 100)?,
        ev(0, 101, 0, 200)?,
        ev(0, 38, 42, 300)?,
        ev(0, 6, 12, 400)?,
    ];
    let out = proc.process_batch(&batch)?;
    assert_eq!(out.emitted.len(), 1);
    let param = out.emitted[0];
    assert_eq!(param.address.kind(), ParameterKind::Rpn);
    assert_eq!(param.address.to_u14(), 0);
    assert_eq!(param.value, (12 << 7) | 42);
    assert_eq!(param.reason, CommitReason::CompleteLsbMsb);
    Ok(())
}

#[test]
fn sixteen_channels_remain_isolated_when_interleaved() -> Result<(), NrpnError> {
    let mut proc = CoalesceProcessor::new(TimeoutPolicy::default_strict())?;
    let batch = [
        ev(0, 99, 1, 100)?,
        ev(15, 101, 0, 120)?,
        ev(0, 98, 2, 140)?,
        ev(15, 100, 1, 160)?,
        ev(0, 6, 50, 180)?,
        ev(15, 6, 80, 200)?,
        ev(0, 38, 3, 220)?,
        ev(15, 38, 7, 240)?,
    ];
    let out = proc.process_batch(&batch)?;
    assert_eq!(out.emitted.len(), 2);
    assert_eq!(out.emitted[0].channel, 0);
    assert_eq!(out.emitted[0].address.kind(), ParameterKind::Nrpn);
    assert_eq!(out.emitted[0].value, (50 << 7) | 3);
    assert_eq!(out.emitted[1].channel, 15);
    assert_eq!(out.emitted[1].address.kind(), ParameterKind::Rpn);
    assert_eq!(out.emitted[1].value, (80 << 7) | 7);
    assert_eq!(proc.known_active_channels().len(), 2);
    Ok(())
}

#[test]
fn msb_only_timeout_commit_and_strict_discard_policies() -> Result<(), NrpnError> {
    let mut msb_only_proc = CoalesceProcessor::new(TimeoutPolicy::default_msb_only_timeout())?;
    msb_only_proc.process_event(ev(1, 99, 3, 1_000)?)?;
    msb_only_proc.process_event(ev(1, 98, 4, 1_200)?)?;
    let pending = msb_only_proc.process_event(ev(1, 6, 100, 2_000)?)?;
    assert!(pending.emitted.is_empty());
    assert_eq!(
        msb_only_proc.channel_phase(1)?,
        ChannelPhase::AwaitingDataLsb
    );
    let flushed = msb_only_proc.flush_timeouts(30_000)?;
    assert_eq!(flushed.emitted.len(), 1);
    assert_eq!(flushed.emitted[0].value, 100 << 7);
    assert_eq!(flushed.emitted[0].reason, CommitReason::MsbOnlyTimeout);
    assert_eq!(msb_only_proc.channel_stats(1)?.timeout_commit_count, 1);

    let mut strict_proc = CoalesceProcessor::new(TimeoutPolicy::default_strict())?;
    strict_proc.process_event(ev(1, 99, 3, 1_000)?)?;
    strict_proc.process_event(ev(1, 98, 4, 1_200)?)?;
    strict_proc.process_event(ev(1, 6, 100, 2_000)?)?;
    let strict_flushed = strict_proc.flush_timeouts(60_000)?;
    assert!(strict_flushed.emitted.is_empty());
    assert_eq!(strict_flushed.discarded.len(), 1);
    assert_eq!(
        strict_flushed.discarded[0].reason,
        DiscardReason::IncompleteDataTimeout
    );
    Ok(())
}

#[test]
fn null_function_resets_address_and_blocks_accidental_data_entry() -> Result<(), NrpnError> {
    let mut proc = CoalesceProcessor::new(TimeoutPolicy::default_strict())?;
    proc.process_event(ev(4, 99, 5, 100)?)?;
    proc.process_event(ev(4, 98, 6, 200)?)?;
    proc.process_event(ev(4, 6, 90, 300)?)?;
    proc.process_event(ev(4, 99, 127, 400)?)?;
    let reset_out = proc.process_event(ev(4, 98, 127, 500)?)?;
    assert!(reset_out.null_reset_triggered);
    assert_eq!(reset_out.discarded.len(), 1);
    assert_eq!(
        reset_out.discarded[0].reason,
        DiscardReason::NullFunctionReset
    );
    assert_eq!(proc.active_address(4)?, None);
    assert_eq!(proc.channel_phase(4)?, ChannelPhase::Idle);

    let orphan_out = proc.process_event(ev(4, 6, 120, 600)?)?;
    assert!(orphan_out.emitted.is_empty());
    assert_eq!(orphan_out.discarded.len(), 1);
    assert_eq!(
        orphan_out.discarded[0].reason,
        DiscardReason::OrphanDataEntry
    );
    assert_eq!(proc.channel_stats(4)?.null_reset_count, 1);
    Ok(())
}

#[test]
fn inc_dec_modes_and_clamping_behave_deterministically() -> Result<(), NrpnError> {
    let mut policy = TimeoutPolicy::default_strict();
    policy.inc_dec_mode = IncDecStepMode::MultiplyByValue;
    let mut proc = CoalesceProcessor::new(policy)?;
    let addr = ParameterAddress::new(ParameterKind::Nrpn, 2, 1)?;
    proc.process_batch(&[
        ev(5, 99, 2, 10)?,
        ev(5, 98, 1, 20)?,
        ev(5, 6, 127, 30)?,
        ev(5, 38, 120, 40)?,
    ])?;
    let inc_out = proc.process_event(ev(5, 96, 20, 50)?)?;
    assert_eq!(inc_out.emitted.len(), 1);
    assert_eq!(inc_out.emitted[0].value, 16383);
    assert_eq!(inc_out.emitted[0].reason, CommitReason::DataIncrement);

    let dec_out = proc.process_event(ev(5, 97, 3, 60)?)?;
    assert_eq!(dec_out.emitted.len(), 1);
    assert_eq!(dec_out.emitted[0].value, 16380);
    assert_eq!(dec_out.emitted[0].reason, CommitReason::DataDecrement);
    assert_eq!(proc.last_value(5, addr)?, Some(16380));
    Ok(())
}

#[test]
fn address_override_msb_immediate_and_passthrough_cc() -> Result<(), NrpnError> {
    let mut proc = CoalesceProcessor::new(TimeoutPolicy::default_strict())?;
    let fast_addr = ParameterAddress::new(ParameterKind::Nrpn, 9, 9)?;
    proc.set_address_commit_mode(3, fast_addr, DeviceCommitMode::MsbOnlyImmediateCommit)?;
    assert_eq!(
        proc.effective_commit_mode_for(3, fast_addr)?,
        DeviceCommitMode::MsbOnlyImmediateCommit
    );
    proc.process_event(ev(3, 99, 9, 100)?)?;
    proc.process_event(ev(3, 98, 9, 200)?)?;
    let out = proc.process_event(ev(3, 6, 77, 300)?)?;
    assert_eq!(out.emitted.len(), 1);
    assert_eq!(out.emitted[0].value, 77 << 7);
    assert_eq!(out.emitted[0].reason, CommitReason::MsbOnlyImmediate);

    let ignored_lsb = proc.process_event(ev(3, 38, 15, 350)?)?;
    assert!(ignored_lsb.emitted.is_empty());
    assert_eq!(ignored_lsb.discarded.len(), 1);

    let pass = proc.process_event(ev(3, 7, 100, 400)?)?;
    assert_eq!(pass.passthrough, Some(ev(3, 7, 100, 400)?));
    assert_eq!(proc.channel_stats(3)?.passthrough_count, 1);
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let err_ch = MidiCcEvent::new(16, 6, 0, 0);
    assert!(matches!(err_ch, Err(NrpnError::InvalidChannel(16))));
    if let Err(err) = err_ch {
        assert!(err.to_string().contains("通道"));
    }

    let err_val = MidiCcEvent::new(0, 6, 128, 0);
    assert!(matches!(err_val, Err(NrpnError::InvalidDataByte(128))));
    if let Err(err) = err_val {
        assert!(err.to_string().contains("数据字节"));
    }

    let mut bad_policy = TimeoutPolicy::default_strict();
    bad_policy.data_entry_timeout_us = bad_policy.selection_timeout_us + 1;
    let err_policy = CoalesceProcessor::new(bad_policy);
    assert!(matches!(
        err_policy,
        Err(NrpnError::InvalidTimeoutConfig(_))
    ));
    if let Err(err) = err_policy {
        assert!(err.to_string().contains("超时"));
    }
}

#[test]
fn non_monotonic_timestamp_rejected_and_fingerprint_stable() -> Result<(), NrpnError> {
    let mut a = CoalesceProcessor::new(TimeoutPolicy::default_strict())?;
    let mut b = CoalesceProcessor::new(TimeoutPolicy::default_strict())?;
    let seq = [
        ev(7, 99, 1, 100)?,
        ev(7, 98, 2, 200)?,
        ev(7, 6, 33, 300)?,
        ev(7, 38, 44, 400)?,
    ];
    a.process_batch(&seq)?;
    b.process_batch(&seq)?;
    assert_eq!(a.snapshot_fingerprint(), b.snapshot_fingerprint());
    assert!(a.snapshot_fingerprint().starts_with("nrpn14-v1:"));

    let backward = a.process_event(ev(7, 6, 1, 350)?);
    assert!(matches!(
        backward,
        Err(NrpnError::NonMonotonicTimestamp {
            previous_us: 400,
            current_us: 350
        })
    ));
    Ok(())
}
