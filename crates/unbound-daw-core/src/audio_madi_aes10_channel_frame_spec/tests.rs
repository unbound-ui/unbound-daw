use super::*;

fn default_sync_config() -> WordClockSyncConfig {
    WordClockSyncConfig {
        source: ClockSource::WordClockBnc,
        nominal_rate_hz: 48_000,
        max_ppm_tolerance: 10.0,
        max_jitter_ns: 20.0,
        lock_acquire_frames: 3,
        holdover_trigger_frames: 2,
        max_holdover_frames: 3,
    }
}

fn default_redundancy_policy() -> RedundancyPolicy {
    RedundancyPolicy {
        auto_failover_enabled: true,
        optical_min_rx_dbm: -24.0,
        coax_min_vpp_mv: 300.0,
        max_parity_errors: 0,
        max_slips_per_step: 0,
        failover_confirm_frames: 2,
        revertive_switchback: true,
        switchback_stable_frames: 3,
        hitless_phase_window_ns: 500.0,
    }
}

fn default_slip_config() -> SlipAlarmConfig {
    SlipAlarmConfig {
        window_ns: 60_000_000_000,
        warning_threshold_in_window: 2,
        critical_threshold_in_window: 4,
        max_retained_events: 8,
    }
}

fn healthy_optical(phase_offset_ns: f64) -> LinkTelemetrySample {
    LinkTelemetrySample {
        medium: MadiTransportMedium::OpticalMultimode,
        optical_rx_dbm: Some(-12.5),
        coax_vpp_mv: None,
        signal_lock: true,
        frame_sync_ok: true,
        parity_errors: 0,
        slip_events: 0,
        phase_offset_ns,
    }
}

fn healthy_coax(phase_offset_ns: f64) -> LinkTelemetrySample {
    LinkTelemetrySample {
        medium: MadiTransportMedium::CoaxialBnc75Ohm,
        optical_rx_dbm: None,
        coax_vpp_mv: Some(480.0),
        signal_lock: true,
        frame_sync_ok: true,
        parity_errors: 0,
        slip_events: 0,
        phase_offset_ns,
    }
}

#[test]
fn test_madi_format_modes_and_slot_mapping_bijection() -> Result<(), String> {
    let f64_1x = MadiLinkFormat::new(
        MadiChannelMode::Extended64,
        BaseSampleRateFamily::Rate48000,
        SpeedMultiplier::Single1x,
        HighSpeedFraming::Standard1x,
        SlotGroupingOrder::InterleavedAdjacent,
        0,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(f64_1x.audio_sample_rate_hz(), 48_000);
    assert_eq!(f64_1x.frame_rate_hz(), 48_000);
    assert_eq!(f64_1x.wire_slots_per_frame(), 64);
    assert_eq!(f64_1x.logical_channel_count(), 64);
    assert!((f64_1x.effective_audio_sample_rate_hz() - 48_000.0).abs() < 1e-6);
    assert!((f64_1x.line_baud_rate_mbps() - 125.0).abs() < 1e-6);
    assert!(f64_1x.sync_overhead_ratio() > 0.0);
    assert!(f64_1x.nominal_frame_period_ns() > 20_000.0);

    let f56_smux2 = MadiLinkFormat::new(
        MadiChannelMode::Legacy56,
        BaseSampleRateFamily::Rate44100,
        SpeedMultiplier::Double2x,
        HighSpeedFraming::SmuxLegacy,
        SlotGroupingOrder::SplitBank,
        1_000,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(f56_smux2.audio_sample_rate_hz(), 88_200);
    assert_eq!(f56_smux2.frame_rate_hz(), 44_100);
    assert_eq!(f56_smux2.wire_slots_per_frame(), 56);
    assert_eq!(f56_smux2.logical_channel_count(), 28);
    assert_eq!(f56_smux2.slots_per_logical_channel(), 2);
    assert!(f56_smux2.channel_mode.label_zh().contains("56"));

    let map_split = MadiSlotMap::build(f56_smux2).map_err(|e| e.to_string())?;
    assert!(map_split.verify_bijection());
    assert_eq!(map_split.format(), f56_smux2);
    let ch3 = map_split.logical_binding(3).map_err(|e| e.to_string())?;
    assert_eq!(ch3.wire_slots, vec![3, 31]);
    let target31 = map_split.wire_target(31).map_err(|e| e.to_string())?;
    assert_eq!(
        target31,
        WireSlotTarget {
            logical_channel: 3,
            subsample_phase: 1,
        }
    );

    let f64_96k = MadiLinkFormat::new(
        MadiChannelMode::Extended64,
        BaseSampleRateFamily::Rate48000,
        SpeedMultiplier::Double2x,
        HighSpeedFraming::Frame96k,
        SlotGroupingOrder::InterleavedAdjacent,
        0,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(f64_96k.audio_sample_rate_hz(), 96_000);
    assert_eq!(f64_96k.frame_rate_hz(), 96_000);
    assert_eq!(f64_96k.wire_slots_per_frame(), 32);
    assert_eq!(f64_96k.logical_channel_count(), 32);
    assert_eq!(f64_96k.slots_per_logical_channel(), 1);

    let f64_smux4 = MadiLinkFormat::new(
        MadiChannelMode::Extended64,
        BaseSampleRateFamily::Rate48000,
        SpeedMultiplier::Quad4x,
        HighSpeedFraming::SmuxLegacy,
        SlotGroupingOrder::InterleavedAdjacent,
        0,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(f64_smux4.logical_channel_count(), 16);
    let map_smux4 = MadiSlotMap::build(f64_smux4).map_err(|e| e.to_string())?;
    assert!(map_smux4.verify_bijection());
    assert_eq!(
        map_smux4
            .logical_binding(2)
            .map_err(|e| e.to_string())?
            .wire_slots,
        vec![8, 9, 10, 11]
    );

    let invalid_combo = MadiLinkFormat::new(
        MadiChannelMode::Extended64,
        BaseSampleRateFamily::Rate48000,
        SpeedMultiplier::Quad4x,
        HighSpeedFraming::Frame96k,
        SlotGroupingOrder::InterleavedAdjacent,
        0,
    );
    assert!(matches!(
        invalid_combo,
        Err(MadiSpecError::UnsupportedFramingCombination { .. })
    ));

    let invalid_vari = MadiLinkFormat::new(
        MadiChannelMode::Extended64,
        BaseSampleRateFamily::Rate48000,
        SpeedMultiplier::Single1x,
        HighSpeedFraming::Standard1x,
        SlotGroupingOrder::InterleavedAdjacent,
        200_000,
    );
    assert!(matches!(
        invalid_vari,
        Err(MadiSpecError::VarispeedOutOfRange { .. })
    ));
    if let Err(err) = invalid_vari {
        assert!(err.to_string().contains("变速偏移"));
    }

    assert!(matches!(
        map_smux4.logical_binding(16),
        Err(MadiSpecError::ChannelOutOfRange { .. })
    ));
    assert!(matches!(
        map_smux4.wire_target(64),
        Err(MadiSpecError::WireSlotOutOfRange { .. })
    ));
    Ok(())
}

#[test]
fn test_subframe_pack_unpack_and_channel_status_crc() -> Result<(), String> {
    let format = MadiLinkFormat::new(
        MadiChannelMode::Extended64,
        BaseSampleRateFamily::Rate48000,
        SpeedMultiplier::Double2x,
        HighSpeedFraming::SmuxLegacy,
        SlotGroupingOrder::InterleavedAdjacent,
        0,
    )
    .map_err(|e| e.to_string())?;
    let slot_map = MadiSlotMap::build(format).map_err(|e| e.to_string())?;

    let phase0: Vec<i32> = (0..32).map(|i| (i * 10_000) - 160_000).collect();
    let phase1: Vec<i32> = (0..32).map(|i| 8_388_607 - (i * 1_000)).collect();
    let status = SubframeStatusBits {
        channel_active: true,
        frame_marker_b: false,
        block_start: true,
        reserved_bit: false,
        validity_invalid: false,
        user_data: true,
        channel_status: true,
    };
    let words = slot_map
        .pack_logical_samples(&[phase0.clone(), phase1.clone()], status)
        .map_err(|e| e.to_string())?;
    assert_eq!(words.len(), 64);
    for word in &words {
        assert!(word.verify_parity());
    }

    let unpacked = slot_map
        .unpack_wire_words(&words)
        .map_err(|e| e.to_string())?;
    assert_eq!(unpacked[0], phase0);
    assert_eq!(unpacked[1], phase1);

    let corrupted = MadiSubframeWord::from_raw(words[0].raw() ^ (1 << 31));
    assert!(!corrupted.verify_parity());
    assert!(matches!(
        corrupted.decode(),
        Err(MadiSpecError::ParityMismatch { .. })
    ));

    assert!(matches!(
        MadiSubframeWord::encode(8_388_608, status),
        Err(MadiSpecError::SampleOutOf24BitRange { .. })
    ));
    assert!(matches!(
        slot_map.pack_logical_samples(&[phase0], status),
        Err(MadiSpecError::SampleCountMismatch { .. })
    ));
    assert!(matches!(
        slot_map.unpack_wire_words(&words[0..10]),
        Err(MadiSpecError::SampleCountMismatch { .. })
    ));

    let mut payload_23 = [0_u8; 23];
    payload_23[0] = 0x85;
    payload_23[1] = 0x02;
    payload_23[2] = 0x2C;
    let crc = compute_aes3_channel_status_crc8(&payload_23);
    let mut full_block = [0_u8; 24];
    full_block[0..23].copy_from_slice(&payload_23);
    full_block[23] = crc;

    let mut acc = ChannelStatusBlockAccumulator::default();
    let mut completed = None;
    for bit_index in 0..192_u16 {
        let byte_val = full_block[usize::from(bit_index / 8)];
        let bit_val = ((byte_val >> (bit_index % 8)) & 1) != 0;
        if let Some(res) = acc.push_bit(bit_index == 0, bit_val) {
            completed = Some(res);
        }
    }
    let Some(Ok(decoded_block)) = completed else {
        return Err(String::from("通道状态块未在 192 位后正确完成"));
    };
    assert_eq!(decoded_block, full_block);
    assert_eq!(acc.completed_blocks(), 1);
    assert_eq!(acc.crc_error_count(), 0);
    assert_eq!(acc.collected_bits(), 0);
    assert!(matches!(
        acc.finalize_strict(),
        Err(MadiSpecError::ChannelStatusIncomplete { .. })
    ));

    let mut bad_block = full_block;
    bad_block[23] ^= 0x01;
    let mut bad_res = None;
    for bit_index in 0..192_u16 {
        let byte_val = bad_block[usize::from(bit_index / 8)];
        let bit_val = ((byte_val >> (bit_index % 8)) & 1) != 0;
        if let Some(res) = acc.push_bit(bit_index == 0, bit_val) {
            bad_res = Some(res);
        }
    }
    assert!(matches!(
        bad_res,
        Some(Err(MadiSpecError::ChannelStatusCrcMismatch { .. }))
    ));
    assert_eq!(acc.crc_error_count(), 1);
    Ok(())
}

#[test]
fn test_word_clock_sync_state_machine_lifecycle() -> Result<(), String> {
    let cfg = default_sync_config();
    let mut monitor = WordClockSyncMonitor::new(cfg).map_err(|e| e.to_string())?;
    assert_eq!(monitor.config(), cfg);
    assert_eq!(monitor.snapshot().state, SyncLockState::Unlocked);

    let s1 = monitor
        .observe(WordClockObservation {
            timestamp_ns: 1_000,
            measured_ppm_offset: 2.0,
            phase_jitter_ns: 5.0,
            signal_present: true,
            parity_error_count: 0,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(s1.state, SyncLockState::Acquiring);

    let _ = monitor
        .observe(WordClockObservation {
            timestamp_ns: 2_000,
            measured_ppm_offset: -3.0,
            phase_jitter_ns: 7.0,
            signal_present: true,
            parity_error_count: 0,
        })
        .map_err(|e| e.to_string())?;
    let s3 = monitor
        .observe(WordClockObservation {
            timestamp_ns: 3_000,
            measured_ppm_offset: 1.5,
            phase_jitter_ns: 4.0,
            signal_present: true,
            parity_error_count: 0,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(s3.state, SyncLockState::Locked);
    assert_eq!(s3.total_lock_acquisitions, 1);

    let _ = monitor
        .observe(WordClockObservation {
            timestamp_ns: 4_000,
            measured_ppm_offset: 25.0,
            phase_jitter_ns: 30.0,
            signal_present: true,
            parity_error_count: 1,
        })
        .map_err(|e| e.to_string())?;
    let s_hold = monitor
        .observe(WordClockObservation {
            timestamp_ns: 5_000,
            measured_ppm_offset: 30.0,
            phase_jitter_ns: 35.0,
            signal_present: true,
            parity_error_count: 1,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(s_hold.state, SyncLockState::Holdover);
    assert_eq!(s_hold.holdover_frames_used, 1);

    for step in 0..3_u64 {
        let _ = monitor
            .observe(WordClockObservation {
                timestamp_ns: 6_000 + step * 1_000,
                measured_ppm_offset: 40.0,
                phase_jitter_ns: 40.0,
                signal_present: true,
                parity_error_count: 2,
            })
            .map_err(|e| e.to_string())?;
    }
    let after_fault = monitor.snapshot();
    assert_eq!(after_fault.state, SyncLockState::Faulted);
    assert_eq!(after_fault.total_lock_losses, 1);
    assert!(after_fault.peak_abs_ppm_offset >= 40.0);
    assert!(after_fault.peak_jitter_ns >= 40.0);

    let non_mono = monitor.observe(WordClockObservation {
        timestamp_ns: 100,
        measured_ppm_offset: 0.0,
        phase_jitter_ns: 1.0,
        signal_present: true,
        parity_error_count: 0,
    });
    assert!(matches!(
        non_mono,
        Err(MadiSpecError::NonMonotonicTimestamp { .. })
    ));

    let bad_cfg = WordClockSyncConfig {
        nominal_rate_hz: 0,
        ..cfg
    };
    assert!(matches!(
        WordClockSyncMonitor::new(bad_cfg),
        Err(MadiSpecError::InvalidSyncConfig { .. })
    ));
    Ok(())
}

#[test]
fn test_redundant_link_failover_switchback_and_forced_path() -> Result<(), String> {
    let policy = default_redundancy_policy();
    let mut ctrl =
        RedundantLinkController::new(policy, LinkPathId::Primary).map_err(|e| e.to_string())?;
    assert_eq!(ctrl.active_path(), LinkPathId::Primary);

    let ok_step = ctrl
        .evaluate_step(1, healthy_optical(100.0), healthy_coax(250.0))
        .map_err(|e| e.to_string())?;
    assert!(!ok_step.switched);
    assert!(ok_step.primary_healthy);
    assert!(ok_step.secondary_healthy);
    assert_eq!(ok_step.primary_score, 100);
    assert_eq!(ok_step.secondary_score, 100);

    let mut failed_optical = healthy_optical(100.0);
    failed_optical.optical_rx_dbm = Some(-35.0);
    failed_optical.signal_lock = false;

    let d1 = ctrl
        .evaluate_step(2, failed_optical, healthy_coax(250.0))
        .map_err(|e| e.to_string())?;
    assert!(!d1.switched);
    assert_eq!(d1.active_path, LinkPathId::Primary);

    let d2 = ctrl
        .evaluate_step(3, failed_optical, healthy_coax(250.0))
        .map_err(|e| e.to_string())?;
    assert!(d2.switched);
    assert!(d2.hitless);
    assert_eq!(d2.active_path, LinkPathId::Secondary);
    assert_eq!(ctrl.total_switches(), 1);
    assert_eq!(ctrl.hitless_switches(), 1);

    for idx in 4..=6_u64 {
        let dec = ctrl
            .evaluate_step(idx, healthy_optical(100.0), healthy_coax(250.0))
            .map_err(|e| e.to_string())?;
        if idx == 6 {
            assert!(dec.switched);
            assert_eq!(dec.active_path, LinkPathId::Primary);
        }
    }
    assert_eq!(ctrl.total_switches(), 2);
    assert_eq!(ctrl.history().len(), 2);

    let mut failed_coax = healthy_coax(250.0);
    failed_coax.coax_vpp_mv = Some(50.0);
    let dual = ctrl
        .evaluate_step(7, failed_optical, failed_coax)
        .map_err(|e| e.to_string())?;
    assert!(dual.dual_link_failed);
    assert!(dual.reason_zh.contains("同时异常"));

    ctrl.set_forced_path(Some(LinkPathId::Secondary));
    let forced_dec = ctrl
        .evaluate_step(8, healthy_optical(100.0), healthy_coax(250.0))
        .map_err(|e| e.to_string())?;
    assert_eq!(forced_dec.active_path, LinkPathId::Secondary);
    assert!(forced_dec.reason_zh.contains("人工锁定"));
    ctrl.set_forced_path(None);

    let invalid_policy = RedundancyPolicy {
        optical_min_rx_dbm: 5.0,
        ..policy
    };
    assert!(matches!(
        RedundantLinkController::new(invalid_policy, LinkPathId::Primary),
        Err(MadiSpecError::InvalidRedundancyPolicy { .. })
    ));
    Ok(())
}

#[test]
fn test_frame_slip_alarm_window_and_end_to_end_session() -> Result<(), String> {
    let format = MadiLinkFormat::new(
        MadiChannelMode::Extended64,
        BaseSampleRateFamily::Rate48000,
        SpeedMultiplier::Double2x,
        HighSpeedFraming::Frame96k,
        SlotGroupingOrder::InterleavedAdjacent,
        0,
    )
    .map_err(|e| e.to_string())?;

    let mut session = MadiAes10Session::new(
        format,
        default_sync_config(),
        default_redundancy_policy(),
        LinkPathId::Primary,
        default_slip_config(),
    )
    .map_err(|e| e.to_string())?;
    assert!(session.slot_map().verify_bijection());
    assert_eq!(
        session.sync_monitor().snapshot().state,
        SyncLockState::Unlocked
    );
    assert_eq!(session.redundancy().active_path(), LinkPathId::Primary);

    let mut last_fp = 0_u64;
    let slip_kinds = [
        Some((SlipDirection::DropFrame, -1)),
        Some((SlipDirection::DuplicateFrame, 1)),
        Some((SlipDirection::SyncBoundaryJump, 4)),
        Some((SlipDirection::DropFrame, -2)),
    ];
    for (idx, slip_item) in slip_kinds.iter().enumerate() {
        let frame_idx = (idx as u64) + 1;
        let ts = frame_idx * 1_000_000_000;
        let out = session
            .process_frame_tick(MadiSessionTickInput {
                frame_index: frame_idx,
                timestamp_ns: ts,
                word_clock: WordClockObservation {
                    timestamp_ns: ts,
                    measured_ppm_offset: 1.0,
                    phase_jitter_ns: 4.0,
                    signal_present: true,
                    parity_error_count: 0,
                },
                primary_link: healthy_optical(100.0),
                secondary_link: healthy_coax(200.0),
                detected_slip: *slip_item,
            })
            .map_err(|e| e.to_string())?;
        last_fp = out.state_fingerprint;
        if frame_idx == 2 {
            assert_eq!(out.slips.severity, SlipSeverity::Warning);
        }
        if frame_idx == 4 {
            assert_eq!(out.slips.severity, SlipSeverity::Critical);
            assert_eq!(out.slips.drop_count, 2);
            assert_eq!(out.slips.duplicate_count, 1);
            assert_eq!(out.slips.sync_jump_count, 1);
            assert_eq!(out.slips.max_abs_phase_delta_samples, 4);
            assert_eq!(out.sync.state, SyncLockState::Locked);
        }
    }
    assert_ne!(last_fp, 0);
    assert_eq!(session.processed_frames(), 4);
    assert_eq!(session.slip_tracker().recent_events().len(), 4);

    let after_window = session
        .process_frame_tick(MadiSessionTickInput {
            frame_index: 5,
            timestamp_ns: 70_000_000_000,
            word_clock: WordClockObservation {
                timestamp_ns: 70_000_000_000,
                measured_ppm_offset: 0.5,
                phase_jitter_ns: 3.0,
                signal_present: true,
                parity_error_count: 0,
            },
            primary_link: healthy_optical(100.0),
            secondary_link: healthy_coax(200.0),
            detected_slip: None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(after_window.slips.slips_in_window, 0);
    assert_eq!(after_window.slips.severity, SlipSeverity::Normal);

    let report = session.diagnostic_report(70_000_000_000);
    assert!(report.contains("MADI（AES10）诊断报告"));
    assert!(report.contains("正常"));

    let bit_res = session
        .ingest_channel_status_bit(0, true, true)
        .map_err(|e| e.to_string())?;
    assert!(bit_res.is_none());
    assert!(matches!(
        session.ingest_channel_status_bit(63, false, false),
        Err(MadiSpecError::ChannelOutOfRange { .. })
    ));

    session
        .redundancy_mut()
        .set_forced_path(Some(LinkPathId::Secondary));
    assert_eq!(session.redundancy().active_path(), LinkPathId::Secondary);

    let bad_slip_cfg = SlipAlarmConfig {
        window_ns: 1_000,
        warning_threshold_in_window: 5,
        critical_threshold_in_window: 2,
        max_retained_events: 4,
    };
    assert!(matches!(
        FrameSlipTracker::new(bad_slip_cfg),
        Err(MadiSpecError::InvalidSlipAlarmConfig { .. })
    ));
    Ok(())
}
