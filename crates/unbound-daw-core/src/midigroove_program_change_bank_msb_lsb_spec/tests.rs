use super::{
    AtomicBankTriplet, BankAddress, BankSelectError, BankSelectSequencer, BankSelectStage,
    DelayBufferPolicy, MidiBankEvent, MidiBankEventKind, apply_settle_delay, cc_bank_lsb,
    cc_bank_msb, compute_settle_frame, max_combined_bank, max_midi_channel, max_midi_data,
    max_settle_delay_frames, sort_events_atomically, validate_channel, validate_data_byte,
};

#[test]
fn test_constants_and_accessors() {
    assert_eq!(cc_bank_msb(), 0);
    assert_eq!(cc_bank_lsb(), 32);
    assert_eq!(max_midi_channel(), 15);
    assert_eq!(max_midi_data(), 127);
    assert_eq!(max_combined_bank(), 16383);
    assert_eq!(max_settle_delay_frames(), 48_000);
}

#[test]
fn test_stage_ordering_and_labels() {
    assert!(BankSelectStage::BankMsb < BankSelectStage::BankLsb);
    assert!(BankSelectStage::BankLsb < BankSelectStage::ProgramChange);
    assert!(BankSelectStage::ProgramChange < BankSelectStage::OtherEvent);
    assert_eq!(BankSelectStage::BankMsb.priority(), 0);
    assert_eq!(BankSelectStage::BankLsb.priority(), 1);
    assert_eq!(BankSelectStage::ProgramChange.priority(), 2);
    assert_eq!(BankSelectStage::OtherEvent.priority(), 3);
    assert!(!BankSelectStage::BankMsb.label_zh().is_empty());
    assert!(!BankSelectStage::BankLsb.label_zh().is_empty());
    assert!(!BankSelectStage::ProgramChange.label_zh().is_empty());
    assert!(!BankSelectStage::OtherEvent.label_zh().is_empty());
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    assert!(validate_channel(0).is_ok());
    assert!(validate_channel(15).is_ok());
    let err_ch = validate_channel(16);
    assert!(matches!(
        err_ch,
        Err(BankSelectError::InvalidChannel { channel: 16 })
    ));
    if let Err(e) = err_ch {
        assert!(e.to_string().contains("通道越界"));
    }

    assert!(validate_data_byte("msb", 127).is_ok());
    let err_data = validate_data_byte("lsb", 128);
    assert!(matches!(
        err_data,
        Err(BankSelectError::InvalidDataByte {
            field: "lsb",
            value: 128
        })
    ));
    if let Err(e) = err_data {
        assert!(e.to_string().contains("数据字节越界"));
    }

    let err_bank = BankAddress::from_combined_bank(16384, 0);
    assert!(matches!(
        err_bank,
        Err(BankSelectError::InvalidCombinedBank { bank: 16384 })
    ));
    if let Err(e) = err_bank {
        assert!(e.to_string().contains("音色库编号越界"));
    }

    let err_delay = compute_settle_frame(100, 48_001);
    assert!(matches!(
        err_delay,
        Err(BankSelectError::InvalidSettleDelay {
            frames: 48_001,
            max_frames: 48_000
        })
    ));
    if let Err(e) = err_delay {
        assert!(e.to_string().contains("延迟缓冲帧数越界"));
    }
}

#[test]
fn test_bank_address_roundtrip() -> Result<(), BankSelectError> {
    let addr = BankAddress::new(3, 45, 72)?;
    assert_eq!(addr.msb(), 3);
    assert_eq!(addr.lsb(), 45);
    assert_eq!(addr.program(), 72);
    let combined = addr.combined_bank();
    assert_eq!(combined, (3u16 << 7) | 45u16);

    let decoded = BankAddress::from_combined_bank(combined, 72)?;
    assert_eq!(decoded, addr);
    Ok(())
}

#[test]
fn test_atomic_sort_reorders_triplet_and_notes() -> Result<(), BankSelectError> {
    let events = vec![
        MidiBankEvent::new(
            100,
            2,
            0,
            MidiBankEventKind::NoteOn {
                note: 60,
                velocity: 100,
            },
        )?,
        MidiBankEvent::program_change(100, 2, 1, 14)?,
        MidiBankEvent::cc32_bank_lsb(100, 2, 2, 5)?,
        MidiBankEvent::cc0_bank_msb(100, 2, 3, 1)?,
    ];

    let sorted = sort_events_atomically(&events)?;
    assert_eq!(sorted.len(), 4);
    assert_eq!(sorted[0].kind.stage(), BankSelectStage::BankMsb);
    assert_eq!(sorted[1].kind.stage(), BankSelectStage::BankLsb);
    assert_eq!(sorted[2].kind.stage(), BankSelectStage::ProgramChange);
    assert_eq!(sorted[3].kind.stage(), BankSelectStage::OtherEvent);
    Ok(())
}

#[test]
fn test_empty_batch_rejected() {
    let err = sort_events_atomically(&[]);
    assert!(matches!(err, Err(BankSelectError::EmptyEventBatch)));
}

#[test]
fn test_strict_incomplete_triplet_rejected() -> Result<(), BankSelectError> {
    let policy = DelayBufferPolicy::default_policy();
    let mut seq = BankSelectSequencer::new(policy)?;
    seq.push_event(MidiBankEvent::program_change(10, 0, 0, 5)?)?;
    let err = seq.flush_channel(0, 100);
    assert!(matches!(
        err,
        Err(BankSelectError::IncompleteTriplet {
            channel: 0,
            missing_msb: true,
            missing_lsb: true,
            missing_program: false
        })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("三元组不完整"));
    }
    Ok(())
}

#[test]
fn test_triplet_enqueue_and_deduplication() -> Result<(), BankSelectError> {
    let policy = DelayBufferPolicy {
        settle_delay_frames: 128,
        max_pending_per_channel: 64,
        strict_complete_triplet: true,
        deduplicate_same_address: true,
    };
    let mut seq = BankSelectSequencer::new(policy)?;
    let addr = BankAddress::new(2, 10, 33)?;
    let t1 = AtomicBankTriplet::new(100, 1, addr)?;
    assert!(seq.enqueue_triplet(t1)?);
    assert_eq!(seq.pending_count(1), 3);

    let report1 = seq.flush_channel(1, 200)?;
    assert_eq!(report1.emitted_events.len(), 3);
    assert_eq!(report1.emitted_triplets.len(), 1);
    assert_eq!(report1.emitted_triplets[0], t1);

    let t2 = AtomicBankTriplet::new(300, 1, addr)?;
    assert!(!seq.enqueue_triplet(t2)?);
    assert_eq!(seq.pending_count(1), 0);
    if let Some(state) = seq.channel_state(1) {
        assert_eq!(state.switch_count, 1);
        assert_eq!(state.deduplicated_count, 1);
        assert_eq!(state.active_address, Some(addr));
    } else {
        return Err(BankSelectError::EmptyEventBatch);
    }
    Ok(())
}

#[test]
fn test_settle_delay_shifts_only_same_channel_events() -> Result<(), BankSelectError> {
    let events = vec![
        MidiBankEvent::cc0_bank_msb(100, 0, 0, 1)?,
        MidiBankEvent::cc32_bank_lsb(100, 0, 1, 2)?,
        MidiBankEvent::program_change(100, 0, 2, 3)?,
        MidiBankEvent::new(
            120,
            0,
            3,
            MidiBankEventKind::NoteOn {
                note: 64,
                velocity: 90,
            },
        )?,
        MidiBankEvent::new(
            110,
            1,
            4,
            MidiBankEventKind::NoteOn {
                note: 67,
                velocity: 80,
            },
        )?,
    ];

    let report = apply_settle_delay(&events, 256)?;
    assert_eq!(report.delayed_event_count, 1);
    assert_eq!(report.emitted_events.len(), 5);
    assert!(report.active_channels.contains(&0));
    assert!(report.active_channels.contains(&1));

    let mut ch0_note_frame = None;
    let mut ch1_note_frame = None;
    for ev in &report.emitted_events {
        if let MidiBankEventKind::NoteOn { note: 64, .. } = ev.kind {
            ch0_note_frame = Some(ev.frame);
        }
        if let MidiBankEventKind::NoteOn { note: 67, .. } = ev.kind {
            ch1_note_frame = Some(ev.frame);
        }
    }
    assert_eq!(ch0_note_frame, Some(356));
    assert_eq!(ch1_note_frame, Some(110));
    Ok(())
}

#[test]
fn test_timestamp_regression_and_buffer_overflow() -> Result<(), BankSelectError> {
    let policy = DelayBufferPolicy {
        settle_delay_frames: 0,
        max_pending_per_channel: 2,
        strict_complete_triplet: false,
        deduplicate_same_address: false,
    };
    let mut seq = BankSelectSequencer::new(policy)?;
    seq.push_event(MidiBankEvent::cc0_bank_msb(50, 0, 0, 1)?)?;
    let err_reg = seq.push_event(MidiBankEvent::cc32_bank_lsb(49, 0, 1, 2)?);
    assert!(matches!(
        err_reg,
        Err(BankSelectError::TimestampRegression {
            channel: 0,
            previous: 50,
            current: 49
        })
    ));

    seq.push_event(MidiBankEvent::cc32_bank_lsb(50, 0, 1, 2)?)?;
    let err_ovf = seq.push_event(MidiBankEvent::program_change(50, 0, 2, 3)?);
    assert!(matches!(
        err_ovf,
        Err(BankSelectError::BufferOverflow {
            channel: 0,
            capacity: 2
        })
    ));
    Ok(())
}

#[test]
fn test_deferred_flush_holds_future_events() -> Result<(), BankSelectError> {
    let policy = DelayBufferPolicy {
        settle_delay_frames: 200,
        max_pending_per_channel: 16,
        strict_complete_triplet: true,
        deduplicate_same_address: false,
    };
    let mut seq = BankSelectSequencer::new(policy)?;
    seq.push_event(MidiBankEvent::cc0_bank_msb(100, 3, 0, 4)?)?;
    seq.push_event(MidiBankEvent::cc32_bank_lsb(100, 3, 1, 5)?)?;
    seq.push_event(MidiBankEvent::program_change(100, 3, 2, 6)?)?;
    seq.push_event(MidiBankEvent::new(
        150,
        3,
        3,
        MidiBankEventKind::NoteOn {
            note: 48,
            velocity: 110,
        },
    )?)?;

    let early = seq.flush_all(200)?;
    assert_eq!(early.emitted_events.len(), 3);
    assert_eq!(early.delayed_event_count, 1);
    assert_eq!(seq.total_pending_count(), 1);

    let late = seq.flush_all(300)?;
    assert_eq!(late.emitted_events.len(), 1);
    assert_eq!(late.emitted_events[0].frame, 300);
    assert_eq!(seq.total_pending_count(), 0);
    Ok(())
}

#[test]
fn test_reset_and_reset_channel() -> Result<(), BankSelectError> {
    let mut seq = BankSelectSequencer::new(DelayBufferPolicy::default_policy())?;
    seq.enqueue_triplet(AtomicBankTriplet::new(0, 0, BankAddress::new(0, 0, 1)?)?)?;
    seq.enqueue_triplet(AtomicBankTriplet::new(0, 1, BankAddress::new(0, 0, 2)?)?)?;
    assert_eq!(seq.active_channels().len(), 2);

    seq.reset_channel(0);
    assert_eq!(seq.active_channels().len(), 1);
    assert_eq!(seq.pending_count(0), 0);
    assert_eq!(seq.pending_count(1), 3);

    seq.reset();
    assert!(seq.active_channels().is_empty());
    assert_eq!(seq.total_pending_count(), 0);
    Ok(())
}
