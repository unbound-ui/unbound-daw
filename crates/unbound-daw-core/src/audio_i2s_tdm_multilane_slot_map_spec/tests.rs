use std::collections::BTreeMap;

use super::{
    AudioBusConfig, BitOrder, ClockEdge, DataDelayMode, DiagnosticCode, DiagnosticSeverity,
    FsyncPolarity, FsyncPulseSpec, LaneSlotAddress, MultiLaneInterleaveMode, MultiLaneSlotMap,
    PackingOverflowPolicy, SampleBitWidth, SerialAudioProtocol, SilenceFillPolicy, SlotAssignment,
    SlotBitWidth, SlotMapError, clamp_or_validate_sample, compute_bclk_hz, compute_frame_bits,
    pack_slot_word, resolve_data_delay_bclks, sign_extend_sample, unpack_slot_word,
    validate_bus_config,
};

fn base_i2s_config() -> AudioBusConfig {
    AudioBusConfig {
        protocol: SerialAudioProtocol::StandardI2s,
        sample_rate_hz: 48_000,
        lane_count: 2,
        sample_bits: SampleBitWidth::Bits24,
        slot_bits: SlotBitWidth::Bits32,
        bit_order: BitOrder::MsbFirst,
        data_delay: DataDelayMode::ProtocolDefault,
        bclk_sample_edge: ClockEdge::Rising,
        fsync_polarity: FsyncPolarity::ActiveLowLeft,
        fsync_pulse: FsyncPulseSpec::HalfFrameDuty,
        max_bclk_hz: Some(24_576_000),
        mclk_hz: Some(12_288_000),
        silence_fill: SilenceFillPolicy::Zero,
    }
}

fn base_tdm_config(protocol: SerialAudioProtocol, lane_count: u8) -> AudioBusConfig {
    AudioBusConfig {
        protocol,
        sample_rate_hz: 48_000,
        lane_count,
        sample_bits: SampleBitWidth::Bits24,
        slot_bits: SlotBitWidth::Bits32,
        bit_order: BitOrder::MsbFirst,
        data_delay: DataDelayMode::ProtocolDefault,
        bclk_sample_edge: ClockEdge::Falling,
        fsync_polarity: FsyncPolarity::ActiveHighStart,
        fsync_pulse: FsyncPulseSpec::SingleBclkPulse,
        max_bclk_hz: Some(50_000_000),
        mclk_hz: Some(24_576_000),
        silence_fill: SilenceFillPolicy::Zero,
    }
}

#[test]
fn protocol_slot_counts_and_labels() {
    let cases = [
        (SerialAudioProtocol::StandardI2s, 2, false, "标准 I2S"),
        (
            SerialAudioProtocol::LeftJustified,
            2,
            false,
            "左对齐（Left-Justified）",
        ),
        (
            SerialAudioProtocol::RightJustified,
            2,
            false,
            "右对齐（Right-Justified）",
        ),
        (SerialAudioProtocol::Tdm4, 4, true, "TDM-4"),
        (SerialAudioProtocol::Tdm8, 8, true, "TDM-8"),
        (SerialAudioProtocol::Tdm16, 16, true, "TDM-16"),
        (SerialAudioProtocol::Tdm32, 32, true, "TDM-32"),
    ];

    for (protocol, slots, is_tdm, label) in cases {
        assert_eq!(protocol.slots_per_frame(), slots);
        assert_eq!(protocol.is_tdm(), is_tdm);
        assert_eq!(protocol.label_zh(), label);
    }
}

#[test]
fn bit_width_pack_unpack_and_sign_extension_roundtrip() -> Result<(), SlotMapError> {
    assert_eq!(
        sign_extend_sample(0x0000_8000, SampleBitWidth::Bits16),
        -32768
    );
    assert_eq!(
        sign_extend_sample(0x0000_7fff, SampleBitWidth::Bits16),
        32767
    );
    assert_eq!(
        sign_extend_sample(0x0080_0000, SampleBitWidth::Bits24),
        -8_388_608
    );
    assert_eq!(
        sign_extend_sample(0x007f_ffff, SampleBitWidth::Bits24),
        8_388_607
    );
    assert_eq!(sign_extend_sample(0xffff_ffff, SampleBitWidth::Bits24), -1);
    assert_eq!(
        sign_extend_sample(0x8000_0000, SampleBitWidth::Bits32),
        i32::MIN
    );

    let protocols = [
        SerialAudioProtocol::StandardI2s,
        SerialAudioProtocol::LeftJustified,
        SerialAudioProtocol::RightJustified,
        SerialAudioProtocol::Tdm8,
    ];
    let orders = [BitOrder::MsbFirst, BitOrder::LsbFirst];
    let widths = [
        (SampleBitWidth::Bits16, SlotBitWidth::Bits16),
        (SampleBitWidth::Bits16, SlotBitWidth::Bits24),
        (SampleBitWidth::Bits16, SlotBitWidth::Bits32),
        (SampleBitWidth::Bits24, SlotBitWidth::Bits24),
        (SampleBitWidth::Bits24, SlotBitWidth::Bits32),
        (SampleBitWidth::Bits32, SlotBitWidth::Bits32),
    ];

    for protocol in protocols {
        for bit_order in orders {
            for (sample_bits, slot_bits) in widths {
                let test_samples = [sample_bits.min_signed(), -1, 0, 1, sample_bits.max_signed()];
                for sample in test_samples {
                    let word = pack_slot_word(
                        sample,
                        sample_bits,
                        slot_bits,
                        protocol,
                        bit_order,
                        PackingOverflowPolicy::StrictReject,
                    )?;
                    let decoded =
                        unpack_slot_word(word, sample_bits, slot_bits, protocol, bit_order)?;
                    assert_eq!(decoded, sample);
                }
            }
        }
    }

    let lj_word = pack_slot_word(
        0x123456,
        SampleBitWidth::Bits24,
        SlotBitWidth::Bits32,
        SerialAudioProtocol::LeftJustified,
        BitOrder::MsbFirst,
        PackingOverflowPolicy::StrictReject,
    )?;
    assert_eq!(lj_word, 0x1234_5600);

    let rj_word = pack_slot_word(
        0x123456,
        SampleBitWidth::Bits24,
        SlotBitWidth::Bits32,
        SerialAudioProtocol::RightJustified,
        BitOrder::MsbFirst,
        PackingOverflowPolicy::StrictReject,
    )?;
    assert_eq!(rj_word, 0x0012_3456);

    Ok(())
}

#[test]
fn overflow_saturation_and_strict_rejection() -> Result<(), SlotMapError> {
    let sat_hi = clamp_or_validate_sample(
        100_000,
        SampleBitWidth::Bits16,
        PackingOverflowPolicy::Saturate,
    )?;
    assert_eq!(sat_hi, 32767);

    let sat_lo = clamp_or_validate_sample(
        -100_000,
        SampleBitWidth::Bits16,
        PackingOverflowPolicy::Saturate,
    )?;
    assert_eq!(sat_lo, -32768);

    let strict_err = clamp_or_validate_sample(
        9_000_000,
        SampleBitWidth::Bits24,
        PackingOverflowPolicy::StrictReject,
    );
    assert!(matches!(
        strict_err,
        Err(SlotMapError::SampleOutOfRange {
            sample: 9_000_000,
            sample_bits: 24,
            ..
        })
    ));
    if let Err(err) = strict_err {
        assert!(err.to_string().contains("采样值"));
    }

    let width_err = pack_slot_word(
        0,
        SampleBitWidth::Bits32,
        SlotBitWidth::Bits24,
        SerialAudioProtocol::StandardI2s,
        BitOrder::MsbFirst,
        PackingOverflowPolicy::Saturate,
    );
    assert!(matches!(
        width_err,
        Err(SlotMapError::SampleWidthExceedsSlot {
            sample_bits: 32,
            slot_bits: 24
        })
    ));

    let unpack_width_err = unpack_slot_word(
        0,
        SampleBitWidth::Bits24,
        SlotBitWidth::Bits16,
        SerialAudioProtocol::Tdm4,
        BitOrder::MsbFirst,
    );
    assert!(matches!(
        unpack_width_err,
        Err(SlotMapError::SampleWidthExceedsSlot {
            sample_bits: 24,
            slot_bits: 16
        })
    ));

    Ok(())
}

#[test]
fn fsync_and_clock_validation_rules() -> Result<(), SlotMapError> {
    let mut cfg = base_i2s_config();
    validate_bus_config(&cfg)?;
    assert_eq!(resolve_data_delay_bclks(&cfg)?, 1);

    cfg.fsync_pulse = FsyncPulseSpec::SingleBclkPulse;
    let i2s_pulse_err = validate_bus_config(&cfg);
    assert!(matches!(
        i2s_pulse_err,
        Err(SlotMapError::InvalidFsyncPulseWidth { .. })
    ));

    let mut tdm = base_tdm_config(SerialAudioProtocol::Tdm8, 4);
    tdm.fsync_pulse = FsyncPulseSpec::SingleSlotPulse;
    validate_bus_config(&tdm)?;

    tdm.fsync_pulse = FsyncPulseSpec::CustomBclks(256);
    assert!(matches!(
        validate_bus_config(&tdm),
        Err(SlotMapError::InvalidFsyncPulseWidth {
            pulse_bclks: 256,
            frame_bits: 256,
            ..
        })
    ));

    tdm.fsync_pulse = FsyncPulseSpec::CustomBclks(0);
    assert!(matches!(
        validate_bus_config(&tdm),
        Err(SlotMapError::InvalidFsyncPulseWidth { pulse_bclks: 0, .. })
    ));

    let mut rj = base_i2s_config();
    rj.protocol = SerialAudioProtocol::RightJustified;
    rj.data_delay = DataDelayMode::ProtocolDefault;
    assert_eq!(resolve_data_delay_bclks(&rj)?, 8);
    rj.data_delay = DataDelayMode::ExplicitBclks(8);
    assert_eq!(resolve_data_delay_bclks(&rj)?, 8);
    rj.data_delay = DataDelayMode::ExplicitBclks(1);
    assert!(matches!(
        validate_bus_config(&rj),
        Err(SlotMapError::InvalidDataDelay {
            delay_bclks: 1,
            max_allowed: 8,
            ..
        })
    ));

    let mut bad_delay = base_tdm_config(SerialAudioProtocol::Tdm4, 1);
    bad_delay.data_delay = DataDelayMode::ExplicitBclks(3);
    assert!(matches!(
        validate_bus_config(&bad_delay),
        Err(SlotMapError::InvalidDataDelay {
            delay_bclks: 3,
            max_allowed: 2,
            ..
        })
    ));

    let mut bad_sr = base_i2s_config();
    bad_sr.sample_rate_hz = 4_000;
    assert!(matches!(
        validate_bus_config(&bad_sr),
        Err(SlotMapError::InvalidSampleRate {
            sample_rate_hz: 4_000
        })
    ));

    let mut bad_lanes = base_i2s_config();
    bad_lanes.lane_count = 0;
    assert!(matches!(
        validate_bus_config(&bad_lanes),
        Err(SlotMapError::InvalidLaneCount { lane_count: 0 })
    ));

    let mut bad_mclk = base_i2s_config();
    bad_mclk.mclk_hz = Some(1_000_000);
    assert!(matches!(
        validate_bus_config(&bad_mclk),
        Err(SlotMapError::InvalidMclkFrequency { .. })
    ));

    let mut bclk_over = base_tdm_config(SerialAudioProtocol::Tdm32, 2);
    bclk_over.sample_rate_hz = 96_000;
    bclk_over.max_bclk_hz = Some(50_000_000);
    assert!(matches!(
        validate_bus_config(&bclk_over),
        Err(SlotMapError::BclkExceedsLimit {
            bclk_hz: 98_304_000,
            max_bclk_hz: 50_000_000
        })
    ));

    Ok(())
}

#[test]
fn multilane_interleave_mapping_conflicts_and_bounds() -> Result<(), SlotMapError> {
    let slot_major = MultiLaneSlotMap::build_interleaved(
        base_tdm_config(SerialAudioProtocol::Tdm4, 2),
        6,
        MultiLaneInterleaveMode::SlotMajor,
    )?;
    assert_eq!(slot_major.total_slot_capacity(), 8);
    assert_eq!(slot_major.active_slot_count(), 6);
    assert_eq!(
        slot_major.address_for_channel(0),
        Some(LaneSlotAddress::new(0, 0))
    );
    assert_eq!(
        slot_major.address_for_channel(3),
        Some(LaneSlotAddress::new(0, 3))
    );
    assert_eq!(
        slot_major.address_for_channel(4),
        Some(LaneSlotAddress::new(1, 0))
    );
    assert_eq!(slot_major.unmapped_addresses().len(), 2);

    let lane_major = MultiLaneSlotMap::build_interleaved(
        base_tdm_config(SerialAudioProtocol::Tdm4, 2),
        6,
        MultiLaneInterleaveMode::LaneMajor,
    )?;
    assert_eq!(
        lane_major.address_for_channel(0),
        Some(LaneSlotAddress::new(0, 0))
    );
    assert_eq!(
        lane_major.address_for_channel(1),
        Some(LaneSlotAddress::new(1, 0))
    );
    assert_eq!(
        lane_major.address_for_channel(2),
        Some(LaneSlotAddress::new(0, 1))
    );
    assert_eq!(
        lane_major.address_for_channel(5),
        Some(LaneSlotAddress::new(1, 2))
    );

    let cap_err = MultiLaneSlotMap::build_interleaved(
        base_tdm_config(SerialAudioProtocol::Tdm4, 2),
        9,
        MultiLaneInterleaveMode::SlotMajor,
    );
    assert!(matches!(
        cap_err,
        Err(SlotMapError::ChannelCapacityExceeded {
            requested_channels: 9,
            total_capacity: 8
        })
    ));

    let mut map = MultiLaneSlotMap::new(base_tdm_config(SerialAudioProtocol::Tdm4, 2))?;
    assert_eq!(map.config().lane_count, 2);

    let lane_oob = map.assign_slot(SlotAssignment {
        address: LaneSlotAddress::new(2, 0),
        logical_channel: 0,
        muted: false,
        label: String::from("越界线"),
    });
    assert!(matches!(
        lane_oob,
        Err(SlotMapError::LaneOutOfBounds {
            lane: 2,
            lane_count: 2
        })
    ));

    let slot_oob = map.assign_slot(SlotAssignment {
        address: LaneSlotAddress::new(0, 4),
        logical_channel: 0,
        muted: false,
        label: String::from("越界槽"),
    });
    assert!(matches!(
        slot_oob,
        Err(SlotMapError::SlotOutOfBounds {
            slot: 4,
            slots_per_frame: 4
        })
    ));

    let empty_label = map.assign_slot(SlotAssignment {
        address: LaneSlotAddress::new(0, 0),
        logical_channel: 0,
        muted: false,
        label: String::from("   "),
    });
    assert!(matches!(
        empty_label,
        Err(SlotMapError::EmptySlotLabel { .. })
    ));

    map.assign_slot(SlotAssignment {
        address: LaneSlotAddress::new(0, 0),
        logical_channel: 10,
        muted: false,
        label: String::from("主左声道"),
    })?;

    let addr_conflict = map.assign_slot(SlotAssignment {
        address: LaneSlotAddress::new(0, 0),
        logical_channel: 11,
        muted: false,
        label: String::from("冲突槽"),
    });
    assert!(matches!(
        addr_conflict,
        Err(SlotMapError::SlotAddressConflict {
            existing_channel: 10,
            incoming_channel: 11,
            ..
        })
    ));

    let ch_conflict = map.assign_slot(SlotAssignment {
        address: LaneSlotAddress::new(0, 1),
        logical_channel: 10,
        muted: false,
        label: String::from("冲突通道"),
    });
    assert!(matches!(
        ch_conflict,
        Err(SlotMapError::LogicalChannelConflict {
            logical_channel: 10,
            ..
        })
    ));

    assert!(map.assignment_at(LaneSlotAddress::new(0, 0)).is_some());
    assert_eq!(map.assignments().len(), 1);
    let removed = map.unassign_slot(LaneSlotAddress::new(0, 0));
    assert!(removed.is_some());
    assert_eq!(map.active_slot_count(), 0);

    Ok(())
}

#[test]
fn multilane_frame_pack_unpack_mute_and_silence_fill() -> Result<(), SlotMapError> {
    let mut cfg = base_tdm_config(SerialAudioProtocol::Tdm4, 2);
    cfg.silence_fill = SilenceFillPolicy::CustomSample(-1);

    let mut map = MultiLaneSlotMap::build_interleaved(cfg, 6, MultiLaneInterleaveMode::LaneMajor)?;
    map.set_channel_muted(1, true)?;
    assert!(matches!(
        map.set_channel_muted(99, true),
        Err(SlotMapError::UnknownLogicalChannel {
            logical_channel: 99
        })
    ));

    let mut samples = BTreeMap::new();
    samples.insert(0, 1_000_000);
    samples.insert(1, 500_000);
    samples.insert(2, -2_500_000);
    samples.insert(3, 8_388_607);
    samples.insert(4, -8_388_608);

    let frame = map.pack_multilane_frame(&samples, PackingOverflowPolicy::StrictReject)?;
    assert_eq!(frame.lane_words.len(), 2);
    assert_eq!(frame.lane_bytes.len(), 2);
    if let Some(lane0_bytes) = frame.lane_bytes.get(&0) {
        assert_eq!(lane0_bytes.len(), 16);
    }

    assert!(frame.muted_slots.contains(&LaneSlotAddress::new(1, 0)));
    assert!(
        frame
            .filled_silence_slots
            .contains(&LaneSlotAddress::new(1, 0))
    );
    assert!(
        frame
            .filled_silence_slots
            .contains(&LaneSlotAddress::new(1, 2))
    );
    assert!(
        frame
            .filled_silence_slots
            .contains(&LaneSlotAddress::new(0, 3))
    );
    assert!(
        frame
            .filled_silence_slots
            .contains(&LaneSlotAddress::new(1, 3))
    );

    let decoded = map.unpack_multilane_frame(&frame)?;
    assert_eq!(decoded.get(&0), Some(&1_000_000));
    assert_eq!(decoded.get(&1), Some(&-1));
    assert_eq!(decoded.get(&2), Some(&-2_500_000));
    assert_eq!(decoded.get(&3), Some(&8_388_607));
    assert_eq!(decoded.get(&4), Some(&-8_388_608));
    assert_eq!(decoded.get(&5), Some(&-1));

    let mut unknown_samples = samples.clone();
    unknown_samples.insert(42, 123);
    assert!(matches!(
        map.pack_multilane_frame(&unknown_samples, PackingOverflowPolicy::Saturate),
        Err(SlotMapError::UnknownLogicalChannel {
            logical_channel: 42
        })
    ));

    let mut bad_lane_frame = frame.clone();
    bad_lane_frame.lane_words.remove(&1);
    assert!(matches!(
        map.unpack_multilane_frame(&bad_lane_frame),
        Err(SlotMapError::FrameLaneMismatch {
            required_lanes: 2,
            actual_lanes: 1
        })
    ));

    let mut bad_slot_frame = frame;
    if let Some(words) = bad_slot_frame.lane_words.get_mut(&0) {
        words.pop();
    }
    assert!(matches!(
        map.unpack_multilane_frame(&bad_slot_frame),
        Err(SlotMapError::FrameSlotCountMismatch {
            lane: 0,
            required_slots: 4,
            actual_slots: 3
        })
    ));

    Ok(())
}

#[test]
fn clock_budget_diagnostics_and_deterministic_snapshot() -> Result<(), SlotMapError> {
    assert_eq!(
        compute_frame_bits(SerialAudioProtocol::Tdm8, SlotBitWidth::Bits32),
        256
    );
    assert_eq!(
        compute_bclk_hz(48_000, SerialAudioProtocol::Tdm8, SlotBitWidth::Bits32),
        12_288_000
    );

    let mut cfg = base_i2s_config();
    cfg.fsync_polarity = FsyncPolarity::ActiveHighStart;
    cfg.mclk_hz = Some(10_000_000);
    cfg.max_bclk_hz = Some(3_200_000);

    let mut map = MultiLaneSlotMap::build_interleaved(cfg, 3, MultiLaneInterleaveMode::SlotMajor)?;
    map.set_channel_muted(2, true)?;

    let budget = map.clock_budget();
    assert_eq!(budget.frame_bits, 64);
    assert_eq!(budget.bclk_hz, 3_072_000);
    assert_eq!(budget.mclk_to_bclk_ratio, None);
    assert_eq!(budget.frame_period_ns, 20_833);
    assert_eq!(budget.fsync_pulse_bclks, 32);
    assert_eq!(budget.active_slots, 3);
    assert_eq!(budget.total_slot_capacity, 4);
    assert_eq!(budget.slot_utilization_ppm, 750_000);
    assert_eq!(budget.bit_efficiency_ppm, 750_000);
    assert_eq!(budget.active_payload_bps, 2 * 48_000 * 24);
    assert_eq!(budget.total_wire_bps, 3_072_000 * 2);
    assert!(!budget.exceeds_max_bclk);

    let diag = map.diagnose();
    assert!(diag.has_warnings);
    assert!(!diag.has_errors);
    assert!(diag.summary_zh.contains("诊断完成"));
    assert!(
        diag.entries
            .iter()
            .any(|e| e.code == DiagnosticCode::UnmappedSlotsPresent)
    );
    assert!(
        diag.entries
            .iter()
            .any(|e| e.code == DiagnosticCode::MutedChannelsPresent)
    );
    assert!(
        diag.entries
            .iter()
            .any(|e| e.code == DiagnosticCode::MclkNonIntegerRatio
                && e.severity == DiagnosticSeverity::Warning)
    );
    assert!(
        diag.entries
            .iter()
            .any(|e| e.code == DiagnosticCode::PaddingBitsOverhead)
    );
    assert!(
        diag.entries
            .iter()
            .any(|e| e.code == DiagnosticCode::FsyncNonStandardPolarityForI2s)
    );
    assert!(
        diag.entries
            .iter()
            .any(|e| e.code == DiagnosticCode::TightBclkHeadroom)
    );

    let snap_a = map.snapshot();
    let snap_b = map.snapshot();
    assert_eq!(snap_a, snap_b);
    assert_eq!(snap_a.fingerprint, snap_b.fingerprint);
    assert_eq!(snap_a.active_slot_count, 3);
    assert_eq!(snap_a.muted_slot_count, 1);
    assert_eq!(snap_a.unmapped_slot_count, 1);
    assert_eq!(snap_a.slot_table.len(), 3);
    assert_eq!(snap_a.channel_table.len(), 3);

    map.set_channel_muted(2, false)?;
    let snap_c = map.snapshot();
    assert_ne!(snap_a.fingerprint, snap_c.fingerprint);

    let clean_cfg = AudioBusConfig {
        protocol: SerialAudioProtocol::Tdm16,
        sample_rate_hz: 48_000,
        lane_count: 1,
        sample_bits: SampleBitWidth::Bits32,
        slot_bits: SlotBitWidth::Bits32,
        bit_order: BitOrder::MsbFirst,
        data_delay: DataDelayMode::ProtocolDefault,
        bclk_sample_edge: ClockEdge::Rising,
        fsync_polarity: FsyncPolarity::ActiveHighStart,
        fsync_pulse: FsyncPulseSpec::SingleBclkPulse,
        max_bclk_hz: Some(50_000_000),
        mclk_hz: Some(49_152_000),
        silence_fill: SilenceFillPolicy::Zero,
    };
    let clean_map =
        MultiLaneSlotMap::build_interleaved(clean_cfg, 16, MultiLaneInterleaveMode::SlotMajor)?;
    let clean_budget = clean_map.clock_budget();
    assert_eq!(clean_budget.mclk_to_bclk_ratio, Some(2));
    assert_eq!(clean_budget.slot_utilization_ppm, 1_000_000);
    assert_eq!(clean_budget.bit_efficiency_ppm, 1_000_000);

    let clean_diag = clean_map.diagnose();
    assert!(!clean_diag.has_warnings);
    assert!(!clean_diag.has_errors);
    assert_eq!(clean_diag.entries.len(), 1);
    assert_eq!(clean_diag.entries[0].code, DiagnosticCode::ConfigValid);

    Ok(())
}

#[test]
fn byte_serialization_for_16_24_32_slot_widths() -> Result<(), SlotMapError> {
    let cases = [
        (SampleBitWidth::Bits16, SlotBitWidth::Bits16, 4_usize),
        (SampleBitWidth::Bits24, SlotBitWidth::Bits24, 6_usize),
        (SampleBitWidth::Bits32, SlotBitWidth::Bits32, 8_usize),
    ];

    for (sample_bits, slot_bits, target_bytes) in cases {
        let cfg = AudioBusConfig {
            protocol: SerialAudioProtocol::StandardI2s,
            sample_rate_hz: 48_000,
            lane_count: 1,
            sample_bits,
            slot_bits,
            bit_order: BitOrder::MsbFirst,
            data_delay: DataDelayMode::ProtocolDefault,
            bclk_sample_edge: ClockEdge::Rising,
            fsync_polarity: FsyncPolarity::ActiveLowLeft,
            fsync_pulse: FsyncPulseSpec::HalfFrameDuty,
            max_bclk_hz: None,
            mclk_hz: None,
            silence_fill: SilenceFillPolicy::Zero,
        };
        let map = MultiLaneSlotMap::build_interleaved(cfg, 2, MultiLaneInterleaveMode::SlotMajor)?;
        let mut samples = BTreeMap::new();
        samples.insert(0, 1234);
        samples.insert(1, -1234);
        let frame = map.pack_multilane_frame(&samples, PackingOverflowPolicy::StrictReject)?;
        assert_eq!(frame.lane_bytes.get(&0).map(Vec::len), Some(target_bytes));
        let unpacked = map.unpack_multilane_frame(&frame)?;
        assert_eq!(unpacked, samples);
    }

    Ok(())
}
