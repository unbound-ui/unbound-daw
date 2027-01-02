use super::{
    CcMessage, CoalescerConfig, CoalescerError, EmitReason, NrpnRpnCoalescer, ParamAddress,
    ParamKind, SanitizeEventKind, combine_14bit, split_14bit,
};

fn cc(channel: u8, num: u8, value: u8, timestamp_ns: u64) -> CcMessage {
    CcMessage {
        channel,
        cc: num,
        value,
        timestamp_ns,
    }
}

#[test]
fn test_combine_and_split_14bit_boundaries() {
    assert_eq!(combine_14bit(0, 0), 0);
    assert_eq!(split_14bit(0), (0, 0));
    assert_eq!(combine_14bit(64, 0), 8192);
    assert_eq!(split_14bit(8192), (64, 0));
    assert_eq!(combine_14bit(127, 127), 16383);
    assert_eq!(split_14bit(16383), (127, 127));
    assert_eq!(split_14bit(20000), (127, 127));
}

#[test]
fn test_config_validation_rejects_invalid_values() {
    let mut cfg = CoalescerConfig::default_strict();
    cfg.addr_timeout_ns = 0;
    assert!(matches!(
        NrpnRpnCoalescer::new(cfg),
        Err(CoalescerError::InvalidConfig { .. })
    ));

    let mut cfg = CoalescerConfig::default_strict();
    cfg.data_timeout_ns = 0;
    assert!(matches!(
        NrpnRpnCoalescer::new(cfg),
        Err(CoalescerError::InvalidConfig { .. })
    ));

    let mut cfg = CoalescerConfig::default_strict();
    cfg.step_size = 0;
    assert!(matches!(
        NrpnRpnCoalescer::new(cfg),
        Err(CoalescerError::InvalidConfig { .. })
    ));

    let mut cfg = CoalescerConfig::default_strict();
    cfg.max_pending_channels = 17;
    assert!(matches!(
        NrpnRpnCoalescer::new(cfg),
        Err(CoalescerError::InvalidConfig { .. })
    ));
}

#[test]
fn test_nrpn_full_pair_coalescing() -> Result<(), CoalescerError> {
    let mut c = NrpnRpnCoalescer::new(CoalescerConfig::default_strict())?;
    let batch = [
        cc(0, 99, 1, 100),
        cc(0, 98, 32, 200),
        cc(0, 6, 64, 300),
        cc(0, 38, 12, 400),
    ];
    let out = c.process_batch(&batch)?;
    assert_eq!(out.emitted.len(), 1);
    let ev = out.emitted[0];
    assert_eq!(ev.channel, 0);
    assert_eq!(ev.address.kind, ParamKind::Nrpn);
    assert_eq!(ev.address.msb, 1);
    assert_eq!(ev.address.lsb, 32);
    assert_eq!(ev.value_14bit, combine_14bit(64, 12));
    assert_eq!(ev.msb, 64);
    assert_eq!(ev.lsb, 12);
    assert_eq!(ev.reason, EmitReason::FullPair);
    assert_eq!(c.last_value(0, ev.address), Some(combine_14bit(64, 12)));
    Ok(())
}

#[test]
fn test_rpn_reversed_lsb_then_msb_address() -> Result<(), CoalescerError> {
    let mut c = NrpnRpnCoalescer::new(CoalescerConfig::default_strict())?;
    let _ = c.process_cc(cc(2, 100, 5, 10))?;
    let _ = c.process_cc(cc(2, 101, 0, 20))?;
    let _ = c.process_cc(cc(2, 6, 10, 30))?;
    let out = c.process_cc(cc(2, 38, 99, 40))?;
    assert_eq!(out.emitted.len(), 1);
    let ev = out.emitted[0];
    assert_eq!(ev.address.kind, ParamKind::Rpn);
    assert_eq!(ev.address.msb, 0);
    assert_eq!(ev.address.lsb, 5);
    assert_eq!(ev.value_14bit, combine_14bit(10, 99));
    Ok(())
}

#[test]
fn test_null_param_reset_deselects_active_address() -> Result<(), CoalescerError> {
    let mut c = NrpnRpnCoalescer::new(CoalescerConfig::default_strict())?;
    let _ = c.process_cc(cc(1, 101, 0, 10))?;
    let _ = c.process_cc(cc(1, 100, 0, 20))?;
    assert!(c.active_address(1).is_some());

    let _ = c.process_cc(cc(1, 101, 127, 30))?;
    let out = c.process_cc(cc(1, 100, 127, 40))?;
    assert!(c.active_address(1).is_none());
    assert_eq!(out.emitted.len(), 1);
    assert_eq!(out.emitted[0].reason, EmitReason::NullReset);
    assert_eq!(c.stats().null_resets, 1);
    assert!(
        out.sanitized
            .iter()
            .any(|s| s.kind == SanitizeEventKind::NullParamDeselect)
    );

    let orphan = c.process_cc(cc(1, 6, 50, 50))?;
    assert!(orphan.emitted.is_empty());
    assert!(
        orphan
            .sanitized
            .iter()
            .any(|s| s.kind == SanitizeEventKind::OrphanDataEntry)
    );
    Ok(())
}

#[test]
fn test_data_inc_dec_stepping_and_clamping() -> Result<(), CoalescerError> {
    let mut cfg = CoalescerConfig::default_strict();
    cfg.step_size = 100;
    let mut c = NrpnRpnCoalescer::new(cfg)?;

    let _ = c.process_cc(cc(0, 99, 2, 10))?;
    let _ = c.process_cc(cc(0, 98, 3, 20))?;
    let _ = c.process_cc(cc(0, 6, 127, 30))?;
    let _ = c.process_cc(cc(0, 38, 100, 40))?;

    let inc_out = c.process_cc(cc(0, 96, 0, 50))?;
    assert_eq!(inc_out.emitted.len(), 1);
    assert_eq!(inc_out.emitted[0].reason, EmitReason::DataIncrement);
    assert_eq!(inc_out.emitted[0].value_14bit, 16383);

    let dec_out = c.process_cc(cc(0, 97, 50, 60))?;
    assert_eq!(dec_out.emitted.len(), 1);
    assert_eq!(dec_out.emitted[0].reason, EmitReason::DataDecrement);
    assert_eq!(dec_out.emitted[0].value_14bit, 16333);

    let dec_step = c.process_cc(cc(0, 97, 127, 70))?;
    assert_eq!(dec_step.emitted[0].value_14bit, 16206);
    assert_eq!(c.stats().increments, 1);
    assert_eq!(c.stats().decrements, 2);
    Ok(())
}

#[test]
fn test_data_step_without_active_address_is_ignored() -> Result<(), CoalescerError> {
    let mut c = NrpnRpnCoalescer::new(CoalescerConfig::default_strict())?;
    let out = c.process_cc(cc(3, 96, 1, 10))?;
    assert!(out.emitted.is_empty());
    assert_eq!(c.stats().dropped_orphans, 1);
    assert_eq!(out.sanitized[0].kind, SanitizeEventKind::InvalidStepIgnored);
    Ok(())
}

#[test]
fn test_address_timeout_drops_half_pair() -> Result<(), CoalescerError> {
    let mut cfg = CoalescerConfig::default_strict();
    cfg.addr_timeout_ns = 1_000;
    let mut c = NrpnRpnCoalescer::new(cfg)?;

    let _ = c.process_cc(cc(0, 99, 7, 100))?;
    let flush = c.flush_timeouts(2_000);
    assert!(flush.emitted.is_empty());
    assert_eq!(c.stats().address_timeouts, 1);
    assert_eq!(flush.sanitized[0].kind, SanitizeEventKind::AddressTimeout);
    assert!(c.active_address(0).is_none());
    Ok(())
}

#[test]
fn test_data_timeout_flushes_coarse_msb() -> Result<(), CoalescerError> {
    let mut cfg = CoalescerConfig::default_strict();
    cfg.data_timeout_ns = 500;
    let mut c = NrpnRpnCoalescer::new(cfg)?;

    let _ = c.process_cc(cc(0, 99, 1, 100))?;
    let _ = c.process_cc(cc(0, 98, 2, 150))?;
    let _ = c.process_cc(cc(0, 6, 32, 200))?;

    let flush = c.flush_timeouts(1_000);
    assert_eq!(flush.emitted.len(), 1);
    assert_eq!(flush.emitted[0].reason, EmitReason::MsbOnlyFlush);
    assert_eq!(flush.emitted[0].value_14bit, 32 * 128);
    assert_eq!(c.stats().data_timeouts, 1);
    assert!(
        flush
            .sanitized
            .iter()
            .any(|s| s.kind == SanitizeEventKind::DataTimeout)
    );
    Ok(())
}

#[test]
fn test_out_of_order_data_lsb_and_timestamp() -> Result<(), CoalescerError> {
    let mut c = NrpnRpnCoalescer::new(CoalescerConfig::default_strict())?;
    let _ = c.process_cc(cc(0, 99, 4, 100))?;
    let _ = c.process_cc(cc(0, 98, 5, 200))?;

    let bad_lsb = c.process_cc(cc(0, 38, 11, 250))?;
    assert!(bad_lsb.emitted.is_empty());
    assert_eq!(
        bad_lsb.sanitized[0].kind,
        SanitizeEventKind::OutOfOrderDataLsb
    );

    let bad_ts = c.process_cc(cc(0, 6, 10, 150))?;
    assert!(bad_ts.emitted.is_empty());
    assert_eq!(
        bad_ts.sanitized[0].kind,
        SanitizeEventKind::OutOfOrderTimestamp
    );
    assert_eq!(c.stats().out_of_order_events, 2);
    Ok(())
}

#[test]
fn test_reject_non_monotonic_timestamp_when_strict() -> Result<(), CoalescerError> {
    let mut cfg = CoalescerConfig::default_strict();
    cfg.reject_non_monotonic = true;
    let mut c = NrpnRpnCoalescer::new(cfg)?;
    let _ = c.process_cc(cc(0, 99, 1, 500))?;
    assert!(matches!(
        c.process_cc(cc(0, 98, 1, 400)),
        Err(CoalescerError::NonMonotonicTimestamp {
            previous_ns: 500,
            current_ns: 400,
        })
    ));
    Ok(())
}

#[test]
fn test_interleaved_address_kind_overwrites_incomplete() -> Result<(), CoalescerError> {
    let mut c = NrpnRpnCoalescer::new(CoalescerConfig::default_strict())?;
    let _ = c.process_cc(cc(0, 99, 10, 100))?;
    let out = c.process_cc(cc(0, 101, 0, 200))?;
    assert!(
        out.sanitized
            .iter()
            .any(|s| s.kind == SanitizeEventKind::IncompleteAddressOverwritten)
    );
    let _ = c.process_cc(cc(0, 100, 1, 300))?;
    assert_eq!(
        c.active_address(0),
        Some(ParamAddress {
            kind: ParamKind::Rpn,
            msb: 0,
            lsb: 1,
        })
    );
    Ok(())
}

#[test]
fn test_multi_channel_isolation_and_passthrough() -> Result<(), CoalescerError> {
    let mut c = NrpnRpnCoalescer::new(CoalescerConfig::default_strict())?;
    let _ = c.process_cc(cc(0, 99, 1, 10))?;
    let _ = c.process_cc(cc(1, 99, 2, 20))?;
    let pt = c.process_cc(cc(0, 7, 100, 30))?;
    assert_eq!(pt.passthrough.len(), 1);
    assert_eq!(pt.passthrough[0].cc, 7);
    assert_eq!(c.stats().passthrough_cc, 1);

    let _ = c.process_cc(cc(0, 98, 10, 40))?;
    let _ = c.process_cc(cc(1, 98, 20, 50))?;
    assert_eq!(c.tracked_channels().len(), 2);
    assert_eq!(
        c.active_address(0).map(|a| a.to_u16()),
        Some(combine_14bit(1, 10))
    );
    assert_eq!(
        c.active_address(1).map(|a| a.to_u16()),
        Some(combine_14bit(2, 20))
    );
    Ok(())
}

#[test]
fn test_active_param_timeout_and_emit_on_msb_only() -> Result<(), CoalescerError> {
    let mut cfg = CoalescerConfig::default_strict();
    cfg.active_timeout_ns = 1_000;
    cfg.emit_on_msb_only = true;
    let mut c = NrpnRpnCoalescer::new(cfg)?;

    let _ = c.process_cc(cc(0, 99, 3, 100))?;
    let _ = c.process_cc(cc(0, 98, 4, 200))?;
    let msb_out = c.process_cc(cc(0, 6, 40, 300))?;
    assert_eq!(msb_out.emitted.len(), 1);
    assert_eq!(msb_out.emitted[0].reason, EmitReason::MsbOnlyFlush);
    assert_eq!(msb_out.emitted[0].value_14bit, 40 * 128);

    let lsb_out = c.process_cc(cc(0, 38, 15, 350))?;
    assert_eq!(lsb_out.emitted.len(), 1);
    assert_eq!(lsb_out.emitted[0].reason, EmitReason::FullPair);
    assert_eq!(lsb_out.emitted[0].value_14bit, combine_14bit(40, 15));

    let exp = c.flush_timeouts(2_000);
    assert!(c.active_address(0).is_none());
    assert!(
        exp.sanitized
            .iter()
            .any(|s| s.kind == SanitizeEventKind::ActiveParamExpired)
    );
    Ok(())
}

#[test]
fn test_error_messages_are_chinese_and_validation() -> Result<(), CoalescerError> {
    let mut c = NrpnRpnCoalescer::new(CoalescerConfig::default_strict())?;
    let err_ch = c.process_cc(cc(16, 99, 0, 10));
    assert!(matches!(
        err_ch,
        Err(CoalescerError::InvalidChannel { channel: 16 })
    ));
    if let Err(err) = err_ch {
        assert!(err.to_string().contains("无效的 MIDI 通道编号"));
    }

    let err_val = c.process_cc(cc(0, 6, 128, 20));
    assert!(matches!(
        err_val,
        Err(CoalescerError::InvalidSevenBitValue { cc: 6, value: 128 })
    ));
    if let Err(err) = err_val {
        assert!(err.to_string().contains("超出 7-bit 有效范围"));
    }
    Ok(())
}
