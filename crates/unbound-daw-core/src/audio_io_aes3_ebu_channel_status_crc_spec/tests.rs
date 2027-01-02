use super::{
    Aes3Error, AlignmentLevel, AudioSignalType, AuditSeverity, AuxSampleBitsUse, BaseSampleRate,
    BlockAccumulator, ChannelMode, ChannelSlot, ChannelStatusBlock, ChannelStatusSessionTracker,
    ChannelStatusUse, EmphasisMode, ExtendedSampleRate, LockIndication, MultiChannelSpec,
    ReferenceSignal, ReliabilityFlags, SourceWordLength, SubframeBits, SubframePreamble,
    UserBitsManagement, bit_reverse_u8, build_single_bit_syndrome_table, compute_even_parity,
    correct_single_bit_error, crc8_aes3_lsb_first, crc8_aes3_msb_first, locate_single_bit_error,
};

#[test]
fn professional_default_round_trip_and_validation() {
    let mut block = ChannelStatusBlock::new_professional_default();
    assert_eq!(block.use_mode(), ChannelStatusUse::Professional);
    assert_eq!(block.audio_signal_type(), AudioSignalType::LinearPcm);
    assert_eq!(block.emphasis(), Ok(EmphasisMode::None));
    assert_eq!(block.lock(), LockIndication::Locked);
    assert_eq!(block.base_sample_rate(), Ok(BaseSampleRate::Rate48000));
    assert_eq!(block.channel_mode(), Ok(ChannelMode::Stereophonic));
    assert_eq!(
        block.user_bits_management(),
        Ok(UserBitsManagement::NotIndicated)
    );
    assert_eq!(
        block.aux_sample_bits_use(),
        Ok(AuxSampleBitsUse::Max24BitsMainAudio)
    );
    assert_eq!(block.source_word_length(), Ok(SourceWordLength::Bits24Or20));
    assert_eq!(
        block
            .source_word_length()
            .ok()
            .and_then(|wl| wl.effective_bits(AuxSampleBitsUse::Max24BitsMainAudio)),
        Some(24)
    );
    assert_eq!(block.alignment_level(), Ok(AlignmentLevel::Minus20Dbfs));
    assert_eq!(block.reference_signal(), Ok(ReferenceSignal::NotReference));
    assert!(block.set_origin_id("DAW1").is_ok());
    assert!(block.set_destination_id("MIX2").is_ok());
    block.set_local_sample_address(0x0102_0304);
    block.set_time_of_day_address(0x0A0B_0C0D);
    block.recompute_crc();
    assert!(block.validate_professional().is_ok());
    assert_eq!(block.origin_id().ok().as_deref(), Some("DAW1"));
    assert_eq!(block.destination_id().ok().as_deref(), Some("MIX2"));
    assert_eq!(block.local_sample_address(), 0x0102_0304);
    assert_eq!(block.time_of_day_address(), 0x0A0B_0C0D);
    let hex = block.to_hex_string();
    assert_eq!(hex.len(), 48);
    let parsed = ChannelStatusBlock::from_hex_string(&hex);
    assert_eq!(parsed, Ok(block));
}

#[test]
fn crc8_detects_and_corrects_every_single_bit_flip() {
    let mut base = ChannelStatusBlock::new_professional_default();
    assert!(base.set_origin_id("SRC1").is_ok());
    assert!(base.set_destination_id("DST2").is_ok());
    base.recompute_crc();
    assert!(base.verify_crc().is_ok());

    let table = build_single_bit_syndrome_table();
    assert_eq!(table.len(), 192);

    for bit_pos in 0..192usize {
        let mut raw = *base.as_bytes();
        raw[bit_pos / 8] ^= 1u8 << (bit_pos % 8);
        assert_eq!(locate_single_bit_error(&raw), Some(bit_pos));
        let repaired = correct_single_bit_error(&mut raw);
        assert_eq!(repaired, Ok(Some(bit_pos)));
        assert_eq!(&raw, base.as_bytes());
    }

    assert_ne!(crc8_aes3_lsb_first(&[0x01, 0x02, 0x03]), 0);
    assert_ne!(crc8_aes3_msb_first(&[0x01, 0x02, 0x03]), 0);
    assert_eq!(bit_reverse_u8(0b1011_0001), 0b1000_1101);
}

#[test]
fn sample_rate_resolution_and_conflict_detection() {
    let mut block = ChannelStatusBlock::new_professional_default();
    block.set_base_sample_rate(BaseSampleRate::Rate48000);
    block.set_extended_sample_rate(ExtendedSampleRate::Rate96000);
    assert_eq!(block.resolved_sample_rate_hz(), Ok(Some(96_000.0)));

    block.set_pull_down_scaling(true);
    let pulled = block
        .resolved_sample_rate_hz()
        .ok()
        .flatten()
        .unwrap_or(0.0);
    assert!((pulled - 95_904.0959).abs() < 0.01);

    block.set_pull_down_scaling(false);
    block.set_base_sample_rate(BaseSampleRate::Rate44100);
    block.set_extended_sample_rate(ExtendedSampleRate::Rate96000);
    let err = block.resolved_sample_rate_hz();
    assert!(matches!(err, Err(Aes3Error::SampleRateConflict { .. })));
    if let Err(e) = err {
        assert!(e.message_zh().contains("冲突"));
    }
}

#[test]
fn subframe_parity_and_block_accumulator() {
    let mut expected = ChannelStatusBlock::new_professional_default();
    assert!(expected.set_origin_id("CH0A").is_ok());
    expected.set_local_sample_address(48_000);
    expected.recompute_crc();

    let mut acc = BlockAccumulator::new(ChannelSlot::A);
    let mut collected = None;
    for bit_idx in 0..192usize {
        let preamble = if bit_idx == 0 {
            SubframePreamble::Z
        } else {
            SubframePreamble::X
        };
        let c_bit = expected.get_bit(bit_idx).unwrap_or(false);
        let sf = SubframeBits::new(preamble, 0x0012_3456, false, false, c_bit);
        assert!(sf.is_ok());
        if let Ok(frame) = sf {
            assert!(frame.verify_parity());
            collected = acc.push_subframe(&frame).ok().flatten();
        }
    }
    assert_eq!(collected, Some(expected));
    assert_eq!(acc.completed_blocks(), 1);
    assert_eq!(acc.parity_errors(), 0);
    assert_eq!(acc.sync_loss_events(), 0);

    let mut bad_sf = SubframeBits {
        preamble: SubframePreamble::Z,
        audio_sample_24: 0x0000_0001,
        validity: false,
        user: false,
        channel_status: false,
        parity: !compute_even_parity(0x0000_0001, false, false, false),
    };
    assert!(matches!(
        acc.push_subframe(&bad_sf),
        Err(Aes3Error::SubframeParityMismatch { .. })
    ));
    bad_sf.parity = !bad_sf.parity;
    assert!(bad_sf.verify_parity());
}

#[test]
fn diff_audit_and_reliability_flags() {
    let mut a = ChannelStatusBlock::new_professional_default();
    a.recompute_crc();
    let mut b = a.clone();
    b.set_alignment_level(AlignmentLevel::Minus18Dbfs);
    b.set_lock(LockIndication::Unlocked);
    b.set_reliability_flags(ReliabilityFlags {
        bytes_0_to_5_unreliable: true,
        bytes_6_to_13_unreliable: false,
        bytes_14_to_17_unreliable: false,
        bytes_18_to_21_unreliable: false,
    });
    assert!(
        b.set_multi_channel_spec(MultiChannelSpec {
            defined: true,
            mode: 2,
            channel_number: 5,
        })
        .is_ok()
    );
    b.recompute_crc();

    let diff = a.diff(&b);
    assert!(!diff.is_empty());
    assert!(diff.changed_fields.contains("字长与校准电平"));
    assert!(diff.changed_fields.contains("可靠性标志"));

    let report = b.audit();
    assert!(report.valid);
    assert!(report.crc_ok);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.severity == AuditSeverity::Warning && f.code == "AES3-REL-001")
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.severity == AuditSeverity::Warning && f.code == "AES3-LOCK-001")
    );
    assert!(b.summary_zh().contains("校验通过"));
}

#[test]
fn session_tracker_repair_and_manifest_export() {
    let mut tracker = ChannelStatusSessionTracker::new();
    assert!(tracker.register_stream(7).is_ok());
    assert!(matches!(
        tracker.register_stream(7),
        Err(Aes3Error::StreamAlreadyRegistered { stream_id: 7 })
    ));

    let mut blk1 = ChannelStatusBlock::new_professional_default();
    blk1.recompute_crc();
    let mut corrupted = blk1.clone();
    assert!(
        corrupted
            .set_bit(12, !corrupted.get_bit(12).unwrap_or(false))
            .is_ok()
    );

    let rep1 = tracker.ingest_block(7, &mut corrupted, true);
    assert!(rep1.is_ok());
    assert_eq!(corrupted, blk1);

    let mut blk2 = ChannelStatusBlock::new_professional_default();
    blk2.set_base_sample_rate(BaseSampleRate::Rate44100);
    blk2.recompute_crc();
    let rep2 = tracker.ingest_block(7, &mut blk2, false);
    assert!(rep2.is_ok());

    let st = tracker.stream_state(7);
    assert!(st.is_some());
    if let Some(state) = st {
        assert_eq!(state.total_blocks, 2);
        assert_eq!(state.valid_blocks, 2);
        assert_eq!(state.crc_error_blocks, 1);
        assert_eq!(state.corrected_single_bit_blocks, 1);
        assert_eq!(state.rate_change_events, 1);
    }

    let manifest = tracker.export_manifest();
    assert!(manifest.starts_with("AUDIO_IO_AES3_EBU_CHANNEL_STATUS_CRC_SPEC_V1\n"));
    assert!(manifest.contains("stream=7"));
    assert!(manifest.contains("checksum=0x"));
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let cases = vec![
        ChannelStatusBlock::from_slice(&[0u8; 10]).err(),
        ChannelStatusBlock::from_hex_string("ZZZZ").err(),
        {
            let mut b = ChannelStatusBlock::new_professional_default();
            b.set_origin_id("TOOLONG").err()
        },
        {
            let mut b = ChannelStatusBlock::new_professional_default();
            b.set_origin_id("A\x01B").err()
        },
        {
            let b = ChannelStatusBlock::new_professional_default();
            b.get_byte(99).err()
        },
        {
            let b = ChannelStatusBlock::new_professional_default();
            b.get_bit(200).err()
        },
        {
            let mut b = ChannelStatusBlock::new_professional_default();
            b.set_use_mode(ChannelStatusUse::Consumer);
            b.validate_professional().err()
        },
    ];
    for opt in cases {
        assert!(opt.is_some());
        if let Some(err) = opt {
            let msg = err.to_string();
            assert!(!msg.is_empty());
            assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        }
    }
}
