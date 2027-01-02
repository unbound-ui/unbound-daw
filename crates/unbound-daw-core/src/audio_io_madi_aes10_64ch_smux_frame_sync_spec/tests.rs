use super::*;

fn healthy_telemetry(link: MadiPhysicalLink) -> MadiLinkTelemetry {
    MadiLinkTelemetry {
        link,
        present: true,
        sync_state: MadiSyncState::Locked,
        consecutive_missed_syncs: 0,
        consecutive_error_frames: 0,
        crc_error_count: 0,
        signal_margin_db_tenths: 80,
    }
}

#[test]
fn channel_folding_covers_56_and_64_across_smux_modes() {
    for format in [MadiFrameFormat::Ch56, MadiFrameFormat::Ch64] {
        for smux in [
            MadiSmuxMode::Normal1x,
            MadiSmuxMode::Smux2,
            MadiSmuxMode::Smux4,
        ] {
            let result = verify_fold_table_bijection(format, smux);
            assert!(result.is_ok());
            let table = build_channel_fold_table(format, smux);
            assert_eq!(table.len(), usize::from(smux.effective_channels(format)));
        }
    }

    assert_eq!(
        MadiSmuxMode::Normal1x.effective_channels(MadiFrameFormat::Ch64),
        64
    );
    assert_eq!(
        MadiSmuxMode::Smux2.effective_channels(MadiFrameFormat::Ch64),
        32
    );
    assert_eq!(
        MadiSmuxMode::Smux4.effective_channels(MadiFrameFormat::Ch64),
        16
    );
    assert_eq!(
        MadiSmuxMode::Normal1x.effective_channels(MadiFrameFormat::Ch56),
        56
    );
    assert_eq!(
        MadiSmuxMode::Smux2.effective_channels(MadiFrameFormat::Ch56),
        28
    );
    assert_eq!(
        MadiSmuxMode::Smux4.effective_channels(MadiFrameFormat::Ch56),
        14
    );

    let m = map_logical_to_subframes(MadiFrameFormat::Ch64, MadiSmuxMode::Smux2, 5);
    assert!(m.is_ok());
    if let Ok(mapping) = m {
        assert_eq!(mapping.subframes, vec![10, 11]);
    }
    let err = map_logical_to_subframes(MadiFrameFormat::Ch64, MadiSmuxMode::Smux2, 32);
    assert!(err.is_err());
}

#[test]
fn subframe_word_pack_unpack_and_even_parity() {
    let original = MadiSubframeWord {
        channel_zero: true,
        active_audio: true,
        audio_bit_mode: 0b10,
        audio_sample_24: 0x00AB_CDEF,
        validity: false,
        user_bit: true,
        channel_status: true,
    };
    let packed = original.pack();
    assert!(MadiSubframeWord::check_even_parity(packed));
    assert_eq!(MadiSubframeWord::unpack(packed), original);
    assert!(!MadiSubframeWord::check_even_parity(packed ^ (1 << 5)));
}

#[test]
fn codec_4b5b_round_trip_and_sync_symbols() {
    for nibble in 0u8..=0xF {
        let code = MadiSymbol4b5b::encode_4b(nibble);
        assert!(code.is_ok());
        if let Ok(c) = code {
            assert_eq!(MadiSymbol4b5b::decode_5b(c), MadiSymbol4b5b::Data(nibble));
        }
    }
    assert!(MadiSymbol4b5b::encode_4b(0x10).is_err());
    assert_eq!(MadiSymbol4b5b::decode_5b(0b11000), MadiSymbol4b5b::SyncJ);
    assert_eq!(MadiSymbol4b5b::decode_5b(0b10001), MadiSymbol4b5b::SyncK);
    assert!(MadiSymbol4b5b::SyncJ.is_sync_code());
    assert!(MadiSymbol4b5b::SyncK.is_sync_code());
    assert!(!MadiSymbol4b5b::decode_5b(0b00001).is_valid());
}

#[test]
fn sync_monitor_tracks_lock_holdover_and_loss_counts() {
    let policy = MadiSyncPolicy {
        lock_acquire_frames: 3,
        loss_of_lock_threshold: 2,
        max_invalid_symbols_per_window: 1,
        window_frames: 16,
    };
    let monitor_res = MadiSyncMonitor::new(policy);
    assert!(monitor_res.is_ok());
    let mut monitor = match monitor_res {
        Ok(m) => m,
        Err(_) => return,
    };

    assert_eq!(
        monitor.observe_symbol_pair(0b11000, 0b10001),
        MadiSyncState::Acquiring
    );
    assert_eq!(
        monitor.observe_symbol_pair(0b11000, 0b10001),
        MadiSyncState::Acquiring
    );
    assert_eq!(
        monitor.observe_symbol_pair(0b11000, 0b10001),
        MadiSyncState::Locked
    );

    assert_eq!(
        monitor.observe_symbol_pair(0b00001, 0b10001),
        MadiSyncState::Holdover
    );
    assert_eq!(
        monitor.observe_symbol_pair(0b00001, 0b00001),
        MadiSyncState::Unlocked
    );

    let snap = monitor.snapshot();
    assert_eq!(snap.total_sync_losses, 1);
    assert_eq!(snap.total_invalid_symbols, 3);
    assert_eq!(snap.total_frames, 5);
}

#[test]
fn varispeed_bandwidth_compliance_checks_56_and_64_channels() {
    let policy = MadiBandwidthPolicy::default();
    let rate48 = MadiSampleRateSpec::from_hz(48_000);
    assert!(rate48.is_ok());
    let rate48 = match rate48 {
        Ok(r) => r,
        Err(_) => return,
    };

    let ch56_plus = evaluate_varispeed_bandwidth(MadiFrameFormat::Ch56, rate48, 125_000, &policy);
    assert!(ch56_plus.is_ok());
    if let Ok(report) = ch56_plus {
        assert!(report.varispeed_in_range);
        assert!(report.compliant);
    }

    let ch64_nom = evaluate_varispeed_bandwidth(MadiFrameFormat::Ch64, rate48, 0, &policy);
    assert!(ch64_nom.is_ok());
    if let Ok(report) = ch64_nom {
        assert!(report.compliant);
    }

    let ch64_plus = evaluate_varispeed_bandwidth(MadiFrameFormat::Ch64, rate48, 125_000, &policy);
    assert!(ch64_plus.is_ok());
    if let Ok(report) = ch64_plus {
        assert!(report.varispeed_in_range);
        assert!(!report.compliant);
    }

    let ch64_over = evaluate_varispeed_bandwidth(MadiFrameFormat::Ch64, rate48, 130_000, &policy);
    assert!(ch64_over.is_ok());
    if let Ok(report) = ch64_over {
        assert!(!report.varispeed_in_range);
        assert!(!report.compliant);
    }
}

#[test]
fn redundancy_arbiter_handles_failover_failback_and_dual_failure() {
    let policy = MadiRedundancyPolicy {
        failback_stable_frames: 2,
        ..MadiRedundancyPolicy::default()
    };
    let mut arbiter = MadiRedundancyArbiter::new(policy);

    let opt_ok = healthy_telemetry(MadiPhysicalLink::Optical);
    let coax_ok = healthy_telemetry(MadiPhysicalLink::Coax);
    assert_eq!(
        arbiter.arbitrate(1, &opt_ok, &coax_ok),
        Ok(MadiPhysicalLink::Optical)
    );

    let opt_lost = MadiLinkTelemetry {
        sync_state: MadiSyncState::Unlocked,
        consecutive_missed_syncs: 3,
        ..opt_ok
    };
    assert_eq!(
        arbiter.arbitrate(2, &opt_lost, &coax_ok),
        Ok(MadiPhysicalLink::Coax)
    );
    assert_eq!(arbiter.switchover_log().len(), 1);
    assert!(
        arbiter
            .degraded_links()
            .contains(&MadiPhysicalLink::Optical)
    );

    assert_eq!(
        arbiter.arbitrate(3, &opt_ok, &coax_ok),
        Ok(MadiPhysicalLink::Coax)
    );
    assert_eq!(
        arbiter.arbitrate(4, &opt_ok, &coax_ok),
        Ok(MadiPhysicalLink::Optical)
    );
    assert_eq!(arbiter.switchover_log().len(), 2);

    let coax_lost = MadiLinkTelemetry {
        present: false,
        ..coax_ok
    };
    assert_eq!(
        arbiter.arbitrate(5, &opt_lost, &coax_lost),
        Err(MadiSpecError::NoHealthyLinkAvailable)
    );
    assert!(arbiter.is_dual_link_failure());
}

#[test]
fn session_evaluation_aggregates_96k_smux2_and_chinese_errors() {
    let spec = MadiSessionSpec {
        format: MadiFrameFormat::Ch64,
        sample_rate_hz: 96_000,
        varispeed_ppm: -125_000,
        bandwidth_policy: MadiBandwidthPolicy::default(),
        sync_policy: MadiSyncPolicy::default(),
    };
    let summary = evaluate_madi_session(&spec);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert!(s.fold_table_ok);
        assert_eq!(s.smux_mode, MadiSmuxMode::Smux2);
        assert_eq!(s.effective_channels, 32);
        assert!(s.bandwidth.compliant);
    }

    let bad_rate = MadiSpecError::InvalidSampleRate { rate_hz: 123_456 };
    assert!(bad_rate.to_string().contains("采样率"));
}
