use super::{
    FailoverPolicy, MadiBankRoutingPlan, MadiChannelFormat, MadiHealthThresholds,
    MadiLinkHealthState, MadiLinkRole, MadiLinkTelemetry, MadiPortEndpoint, MadiRedundancyPair,
    MadiRoutingError, MadiSampleRate, MadiTransportMedium, channels_per_bank,
    default_max_cable_meters, max_banks_for, max_channels_for, max_madi_channels_1x,
};

fn build_pair(
    format: MadiChannelFormat,
    sample_rate: MadiSampleRate,
    policy: FailoverPolicy,
    thresholds: MadiHealthThresholds,
) -> Result<MadiRedundancyPair, MadiRoutingError> {
    let primary = MadiPortEndpoint::new(
        "madi-pri-opt",
        MadiTransportMedium::OpticalMultimode,
        MadiLinkRole::Primary,
        format,
        sample_rate,
        500,
    )?;
    let secondary = MadiPortEndpoint::new(
        "madi-sec-coax",
        MadiTransportMedium::CoaxialBnc75Ohm,
        MadiLinkRole::Secondary,
        format,
        sample_rate,
        50,
    )?;
    MadiRedundancyPair::new("stage-pair-a", primary, secondary, policy, thresholds)
}

fn healthy_telemetry() -> MadiLinkTelemetry {
    MadiLinkTelemetry {
        lock_valid: true,
        crc_error_count: 0,
        slip_count: 0,
        signal_level_dbm: -12.0,
        jitter_ns: 4.5,
        word_clock_locked: true,
    }
}

fn degraded_telemetry() -> MadiLinkTelemetry {
    MadiLinkTelemetry {
        lock_valid: true,
        crc_error_count: 3,
        slip_count: 0,
        signal_level_dbm: -15.0,
        jitter_ns: 8.0,
        word_clock_locked: true,
    }
}

fn lost_telemetry() -> MadiLinkTelemetry {
    MadiLinkTelemetry {
        lock_valid: false,
        crc_error_count: 42,
        slip_count: 5,
        signal_level_dbm: -40.0,
        jitter_ns: 95.0,
        word_clock_locked: false,
    }
}

#[test]
fn test_capacity_and_bank_limits() {
    assert_eq!(channels_per_bank(), 8);
    assert_eq!(max_madi_channels_1x(), 64);
    assert_eq!(
        max_channels_for(MadiChannelFormat::Channels64, MadiSampleRate::Hz48000),
        64
    );
    assert_eq!(
        max_banks_for(MadiChannelFormat::Channels64, MadiSampleRate::Hz48000),
        8
    );
    assert_eq!(
        max_channels_for(MadiChannelFormat::Channels64, MadiSampleRate::Hz96000),
        32
    );
    assert_eq!(
        max_banks_for(MadiChannelFormat::Channels64, MadiSampleRate::Hz96000),
        4
    );
    assert_eq!(
        max_channels_for(MadiChannelFormat::Channels64, MadiSampleRate::Hz192000),
        16
    );
    assert_eq!(
        max_banks_for(MadiChannelFormat::Channels64, MadiSampleRate::Hz192000),
        2
    );
    assert_eq!(
        max_channels_for(MadiChannelFormat::Channels56, MadiSampleRate::Hz48000),
        56
    );
    assert_eq!(
        max_banks_for(MadiChannelFormat::Channels56, MadiSampleRate::Hz48000),
        7
    );
    assert_eq!(
        default_max_cable_meters(MadiTransportMedium::OpticalSinglemode),
        10_000
    );
    assert_eq!(
        default_max_cable_meters(MadiTransportMedium::CoaxialBnc75Ohm),
        100
    );
}

#[test]
fn test_port_validation_errors_in_chinese() {
    let empty_id = MadiPortEndpoint::new(
        "   ",
        MadiTransportMedium::OpticalMultimode,
        MadiLinkRole::Primary,
        MadiChannelFormat::Channels64,
        MadiSampleRate::Hz48000,
        100,
    );
    assert!(matches!(
        empty_id,
        Err(MadiRoutingError::EmptyIdentifier { field: "port_id" })
    ));
    if let Err(err) = empty_id {
        assert!(err.to_string().contains("不能为空"));
    }

    let coax_too_long = MadiPortEndpoint::new(
        "coax-1",
        MadiTransportMedium::CoaxialBnc75Ohm,
        MadiLinkRole::Secondary,
        MadiChannelFormat::Channels64,
        MadiSampleRate::Hz48000,
        150,
    );
    assert!(matches!(
        coax_too_long,
        Err(MadiRoutingError::InvalidCableLength {
            meters: 150,
            limit: 100
        })
    ));
    if let Err(err) = coax_too_long {
        assert!(err.to_string().contains("超出介质上限"));
    }
}

#[test]
fn test_pair_rate_and_format_mismatch() {
    let pri = MadiPortEndpoint::new(
        "p1",
        MadiTransportMedium::OpticalMultimode,
        MadiLinkRole::Primary,
        MadiChannelFormat::Channels64,
        MadiSampleRate::Hz48000,
        100,
    );
    let sec_rate = MadiPortEndpoint::new(
        "s1",
        MadiTransportMedium::CoaxialBnc75Ohm,
        MadiLinkRole::Secondary,
        MadiChannelFormat::Channels64,
        MadiSampleRate::Hz96000,
        20,
    );
    let (Ok(p), Ok(s)) = (pri, sec_rate) else {
        assert!(false);
        return;
    };
    let err = MadiRedundancyPair::new(
        "pair-err",
        p.clone(),
        s,
        FailoverPolicy::AutoRevertive,
        MadiHealthThresholds::default_spec(),
    );
    assert!(matches!(
        err,
        Err(MadiRoutingError::RateMismatch {
            primary_hz: 48_000,
            secondary_hz: 96_000
        })
    ));

    let sec_fmt = MadiPortEndpoint::new(
        "s2",
        MadiTransportMedium::CoaxialBnc75Ohm,
        MadiLinkRole::Secondary,
        MadiChannelFormat::Channels56,
        MadiSampleRate::Hz48000,
        20,
    );
    let Ok(sf) = sec_fmt else {
        assert!(false);
        return;
    };
    let err_fmt = MadiRedundancyPair::new(
        "pair-fmt",
        p,
        sf,
        FailoverPolicy::AutoRevertive,
        MadiHealthThresholds::default_spec(),
    );
    assert!(matches!(err_fmt, Err(MadiRoutingError::FormatMismatch)));
}

#[test]
fn test_auto_revertive_failover_and_cooldown() {
    let thresholds = MadiHealthThresholds {
        max_crc_errors: 0,
        max_slips: 0,
        min_signal_dbm: -24.0,
        max_jitter_ns: 20.0,
        recovery_hold_frames: 3,
        failover_cooldown_frames: 2,
    };
    let Ok(mut pair) = build_pair(
        MadiChannelFormat::Channels64,
        MadiSampleRate::Hz48000,
        FailoverPolicy::AutoRevertive,
        thresholds,
    ) else {
        assert!(false);
        return;
    };

    let healthy = healthy_telemetry();
    let degraded = degraded_telemetry();
    let lost = lost_telemetry();

    let ev_fail = pair.evaluate_and_switch(&degraded, &healthy);
    assert!(matches!(ev_fail, Ok(Some(_))));
    assert_eq!(pair.active_role, MadiLinkRole::Secondary);
    assert_eq!(pair.switchover_count, 1);

    let cooldown_err = pair.evaluate_and_switch(&healthy, &lost);
    assert!(matches!(
        cooldown_err,
        Err(MadiRoutingError::FailoverCooldownActive {
            remaining_frames: 2
        })
    ));

    pair.tick_cooldown(2);
    assert_eq!(pair.evaluate_and_switch(&healthy, &healthy), Ok(None));
    let ev_revert = pair.evaluate_and_switch(&healthy, &healthy);
    assert!(matches!(ev_revert, Ok(Some(_))));
    assert_eq!(pair.active_role, MadiLinkRole::Primary);
    assert_eq!(pair.switchover_count, 2);
}

#[test]
fn test_auto_non_revertive_and_dual_loss() {
    let thresholds = MadiHealthThresholds {
        recovery_hold_frames: 1,
        failover_cooldown_frames: 0,
        ..MadiHealthThresholds::default_spec()
    };
    let Ok(mut pair) = build_pair(
        MadiChannelFormat::Channels64,
        MadiSampleRate::Hz48000,
        FailoverPolicy::AutoNonRevertive,
        thresholds,
    ) else {
        assert!(false);
        return;
    };
    let healthy = healthy_telemetry();
    let lost = lost_telemetry();

    let ev = pair.evaluate_and_switch(&lost, &healthy);
    assert!(matches!(ev, Ok(Some(_))));
    assert_eq!(pair.active_role, MadiLinkRole::Secondary);

    assert_eq!(pair.evaluate_and_switch(&healthy, &healthy), Ok(None));
    assert_eq!(pair.active_role, MadiLinkRole::Secondary);

    let both_lost = pair.evaluate_and_switch(&lost, &lost);
    assert!(matches!(
        both_lost,
        Err(MadiRoutingError::ActiveLinkUnavailable)
    ));
    assert_eq!(pair.primary_state, MadiLinkHealthState::Lost);
    assert_eq!(pair.secondary_state, MadiLinkHealthState::Lost);
}

#[test]
fn test_bank_routing_plan_full_64ch_and_controls() {
    let Ok(pair) = build_pair(
        MadiChannelFormat::Channels64,
        MadiSampleRate::Hz48000,
        FailoverPolicy::AutoRevertive,
        MadiHealthThresholds::default_spec(),
    ) else {
        assert!(false);
        return;
    };
    let Ok(mut plan) = MadiBankRoutingPlan::new("foh-64ch", pair) else {
        assert!(false);
        return;
    };

    for idx in 0..8u8 {
        let label = format!("组-{}", idx.saturating_add(1));
        assert!(
            plan.register_bank(idx, &label, MadiLinkRole::Primary)
                .is_ok()
        );
    }
    assert!(matches!(
        plan.register_bank(8, "越界组", MadiLinkRole::Primary),
        Err(MadiRoutingError::InvalidBankIndex {
            bank_index: 8,
            max_banks: 8
        })
    ));

    for idx in 0..8u8 {
        let first_logical = u16::from(idx).saturating_mul(8).saturating_add(1);
        let prefix = format!("bank{}", idx);
        assert_eq!(plan.route_bank_linear(idx, first_logical, &prefix), Ok(8));
    }

    assert!(plan.validate_plan().is_ok());
    assert!(plan.set_channel_mute(1, true).is_ok());
    assert!(plan.set_channel_phase_invert(2, true).is_ok());

    let Ok(chans) = plan.active_bank_channels(0) else {
        assert!(false);
        return;
    };
    assert_eq!(chans, vec![1, 2, 3, 4, 5, 6, 7]);

    let summary = plan.summary();
    assert_eq!(summary.effective_channels, 64);
    assert_eq!(summary.enabled_banks, 8);
    assert_eq!(summary.mapped_channels, 64);
    assert_eq!(summary.muted_channels, 1);
    assert_eq!(summary.active_medium, MadiTransportMedium::OpticalMultimode);

    let table = plan.export_route_table();
    assert_eq!(table.len(), 64);
    assert_eq!(table.get(&0).map(String::as_str), Some("bank0-ch1"));
    assert_eq!(table.get(&63).map(String::as_str), Some("bank7-ch8"));

    assert!(plan.unmap_channel(64).is_ok());
    assert!(matches!(
        plan.unmap_channel(64),
        Err(MadiRoutingError::ChannelNotFound {
            logical_channel: 64
        })
    ));
}

#[test]
fn test_manual_switchover_and_disabled_bank_guards() {
    let Ok(pair) = build_pair(
        MadiChannelFormat::Channels64,
        MadiSampleRate::Hz96000,
        FailoverPolicy::Manual,
        MadiHealthThresholds::default_spec(),
    ) else {
        assert!(false);
        return;
    };
    let Ok(mut plan) = MadiBankRoutingPlan::new("studio-96k", pair) else {
        assert!(false);
        return;
    };
    assert!(plan.register_bank(0, "鼓组", MadiLinkRole::Primary).is_ok());
    assert!(plan.set_bank_enabled(0, false).is_ok());
    assert!(matches!(
        plan.map_channel(1, 0, 0, "kick", 0.0),
        Err(MadiRoutingError::BankDisabled { bank_index: 0 })
    ));
    assert!(plan.set_bank_enabled(0, true).is_ok());
    assert!(plan.map_channel(1, 0, 0, "kick", -3.5).is_ok());
    assert!(matches!(
        plan.map_channel(2, 0, 0, "snare", 0.0),
        Err(MadiRoutingError::DuplicatePhysicalChannel {
            physical_channel: 0
        })
    ));
    assert!(matches!(
        plan.map_channel(2, 0, 1, "kick", 0.0),
        Err(MadiRoutingError::DuplicateDestinationBus { .. })
    ));
    assert!(matches!(
        plan.map_channel(2, 0, 1, "snare", 30.0),
        Err(MadiRoutingError::InvalidGainDb { .. })
    ));

    let ev = plan
        .pair
        .force_switchover(MadiLinkRole::Secondary, "例行同轴备链演练");
    assert!(matches!(ev, Ok(_)));
    assert_eq!(plan.pair.active_role, MadiLinkRole::Secondary);
}
