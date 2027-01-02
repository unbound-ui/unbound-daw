use super::{
    AdatChannelMapEntry, AdatPortDescriptor, ChannelFoldingNegotiationRequest, ClockAlarmCode,
    ClockAlarmThresholds, ClockHealthSeverity, ClockRole, ClockSignalTelemetry, ClockSourceConfig,
    ClockSourceKind, ClockSyncCoordinator, FallbackPolicy, HotSwitchRequest, HotSwitchState,
    LockStatus, MuteGateState, MuteProtectionController, MuteProtectionPolicy, NominalSampleRate,
    SmuxMode, SyncSpecError, TerminationMode, TerminationTelemetry, adat_base_channels_per_port,
    gain_unity_basis_points, negotiate_adat_channel_folding, nominal_termination_ohms_x10,
    spdif_channels_per_port, validate_adat_channel_map,
};
use std::collections::BTreeMap;

fn ok_or_fail<T, E: std::fmt::Display>(r: Result<T, E>) -> T {
    match r {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "预期成功但返回错误：{e}");
            loop {}
        }
    }
}

fn make_source(
    id: &str,
    kind: ClockSourceKind,
    rank: u16,
    reclaim: bool,
    term: TerminationMode,
    max_rate: NominalSampleRate,
    max_smux: SmuxMode,
) -> ClockSourceConfig {
    ClockSourceConfig {
        source_id: id.to_string(),
        kind,
        priority_rank: rank,
        enabled: true,
        allow_auto_fallback: true,
        allow_auto_reclaim: reclaim,
        termination_mode: term,
        max_sample_rate: max_rate,
        max_smux,
    }
}

fn build_studio_coordinator(initial_rate: NominalSampleRate) -> ClockSyncCoordinator {
    let mut coord = ok_or_fail(ClockSyncCoordinator::new(
        "internal-tcxo".to_string(),
        initial_rate,
        ClockAlarmThresholds::default_studio(),
        MuteProtectionPolicy::default_studio(),
        FallbackPolicy::default_studio(),
    ));

    let sources = [
        make_source(
            "wc-bnc-master",
            ClockSourceKind::WordClockBnc,
            1,
            true,
            TerminationMode::Terminated75Ohm,
            NominalSampleRate::Hz192000,
            SmuxMode::Smux4,
        ),
        make_source(
            "adat-opt-a",
            ClockSourceKind::AdatOptical,
            2,
            true,
            TerminationMode::HighImpedancePassThrough,
            NominalSampleRate::Hz192000,
            SmuxMode::Smux4,
        ),
        make_source(
            "spdif-coax-1",
            ClockSourceKind::SpdifCoax,
            3,
            true,
            TerminationMode::Terminated75Ohm,
            NominalSampleRate::Hz192000,
            SmuxMode::Native1x,
        ),
        make_source(
            "spdif-toslink-1",
            ClockSourceKind::SpdifOptical,
            4,
            false,
            TerminationMode::HighImpedancePassThrough,
            NominalSampleRate::Hz96000,
            SmuxMode::Native1x,
        ),
    ];
    for cfg in sources {
        assert!(coord.register_source(cfg).is_ok());
    }
    for (port_id, label) in [("adat-port-a", "光纤输入 A"), ("adat-port-b", "光纤输入 B")] {
        assert!(
            coord
                .register_adat_port(AdatPortDescriptor {
                    port_id: port_id.to_string(),
                    label: label.to_string(),
                    max_smux: SmuxMode::Smux4,
                    enabled: true,
                    optical_link_ok: true,
                })
                .is_ok()
        );
    }
    coord
}

fn healthy_bnc(rate: NominalSampleRate, ts: u64) -> ClockSignalTelemetry {
    ClockSignalTelemetry::healthy_locked(
        rate,
        None,
        Some(TerminationTelemetry {
            measured_ohms_x10: nominal_termination_ohms_x10(),
            bnc_vpp_mv: 3300,
            mode: TerminationMode::Terminated75Ohm,
        }),
        ts,
    )
}

#[test]
fn test_adat_smux_channel_folding_48k_96k_192k() {
    assert_eq!(adat_base_channels_per_port(), 8);
    assert_eq!(spdif_channels_per_port(), 2);
    let mut ports = BTreeMap::new();
    ports.insert(
        "adat-1".to_string(),
        AdatPortDescriptor {
            port_id: "adat-1".to_string(),
            label: "主光纤口".to_string(),
            max_smux: SmuxMode::Smux4,
            enabled: true,
            optical_link_ok: true,
        },
    );

    let r = ok_or_fail(negotiate_adat_channel_folding(
        &ports,
        ChannelFoldingNegotiationRequest {
            target_rate: NominalSampleRate::Hz48000,
            requested_channels: 8,
            allow_partial_folding: false,
        },
    ));
    assert_eq!(r.negotiated_smux, SmuxMode::Native1x);
    assert_eq!(r.active_channel_count, 8);
    assert_eq!(
        r.channel_map.get(&7).map(|e| e.optical_slots.clone()),
        Some(vec![7])
    );

    let r = ok_or_fail(negotiate_adat_channel_folding(
        &ports,
        ChannelFoldingNegotiationRequest {
            target_rate: NominalSampleRate::Hz96000,
            requested_channels: 4,
            allow_partial_folding: false,
        },
    ));
    assert_eq!(r.negotiated_smux, SmuxMode::Smux2);
    assert_eq!(r.active_channel_count, 4);
    assert_eq!(
        r.channel_map.get(&3).map(|e| e.optical_slots.clone()),
        Some(vec![6, 7])
    );

    let r = ok_or_fail(negotiate_adat_channel_folding(
        &ports,
        ChannelFoldingNegotiationRequest {
            target_rate: NominalSampleRate::Hz192000,
            requested_channels: 2,
            allow_partial_folding: false,
        },
    ));
    assert_eq!(r.negotiated_smux, SmuxMode::Smux4);
    assert_eq!(r.active_channel_count, 2);
    assert_eq!(
        r.channel_map.get(&1).map(|e| e.optical_slots.clone()),
        Some(vec![4, 5, 6, 7])
    );

    assert_eq!(
        negotiate_adat_channel_folding(
            &ports,
            ChannelFoldingNegotiationRequest {
                target_rate: NominalSampleRate::Hz192000,
                requested_channels: 4,
                allow_partial_folding: false,
            },
        ),
        Err(SyncSpecError::InsufficientFoldedChannels {
            requested: 4,
            available: 2,
            rate_hz: 192_000,
        })
    );

    let r = ok_or_fail(negotiate_adat_channel_folding(
        &ports,
        ChannelFoldingNegotiationRequest {
            target_rate: NominalSampleRate::Hz192000,
            requested_channels: 4,
            allow_partial_folding: true,
        },
    ));
    assert_eq!(r.active_channel_count, 2);
    assert!(!r.warnings_zh.is_empty());
}

#[test]
fn test_adat_channel_map_validation_rejects_overlap_and_bad_slots() {
    let mut bad_overlap = BTreeMap::new();
    bad_overlap.insert(
        0,
        AdatChannelMapEntry {
            logical_channel: 0,
            port_id: "adat-1".to_string(),
            port_channel_index: 0,
            optical_slots: vec![0, 1],
            smux_mode: SmuxMode::Smux2,
        },
    );
    bad_overlap.insert(
        1,
        AdatChannelMapEntry {
            logical_channel: 1,
            port_id: "adat-1".to_string(),
            port_channel_index: 1,
            optical_slots: vec![1, 2],
            smux_mode: SmuxMode::Smux2,
        },
    );
    assert!(matches!(
        validate_adat_channel_map(NominalSampleRate::Hz96000, &bad_overlap),
        Err(SyncSpecError::ChannelMapInvalid {
            logical_channel: 1,
            ..
        })
    ));

    let mut bad_slots = BTreeMap::new();
    bad_slots.insert(
        0,
        AdatChannelMapEntry {
            logical_channel: 0,
            port_id: "adat-1".to_string(),
            port_channel_index: 0,
            optical_slots: vec![0, 1],
            smux_mode: SmuxMode::Smux4,
        },
    );
    assert!(matches!(
        validate_adat_channel_map(NominalSampleRate::Hz192000, &bad_slots),
        Err(SyncSpecError::ChannelMapInvalid {
            logical_channel: 0,
            ..
        })
    ));
}

#[test]
fn test_75_ohm_termination_and_ppm_jitter_alarms() {
    let mut coord = build_studio_coordinator(NominalSampleRate::Hz48000);
    let double_term = ClockSignalTelemetry {
        carrier_present: true,
        pll_locked: true,
        detected_rate: Some(NominalSampleRate::Hz48000),
        detected_smux: None,
        ppm_offset_x100: 12_500,
        rms_jitter_ps: 2_400,
        pk_pk_jitter_ps: 9_000,
        spdif_parity_errors: 0,
        adat_frame_slips: 0,
        termination: Some(TerminationTelemetry {
            measured_ohms_x10: 375,
            bnc_vpp_mv: 1200,
            mode: TerminationMode::Terminated75Ohm,
        }),
        timestamp_us: 1000,
    };
    let list = ok_or_fail(coord.ingest_telemetry("wc-bnc-master", double_term, 20));
    let codes: Vec<ClockAlarmCode> = list.iter().map(|a| a.code).collect();
    assert!(codes.contains(&ClockAlarmCode::PpmDriftOutOfRange));
    assert!(codes.contains(&ClockAlarmCode::JitterOutOfRange));
    assert!(codes.contains(&ClockAlarmCode::TerminationDoubleLoaded));
    assert!(codes.contains(&ClockAlarmCode::BncVoltageOutOfRange));

    let unterminated = ClockSignalTelemetry {
        carrier_present: true,
        pll_locked: true,
        detected_rate: Some(NominalSampleRate::Hz48000),
        detected_smux: None,
        ppm_offset_x100: 3_000,
        rms_jitter_ps: 650,
        pk_pk_jitter_ps: 1_800,
        spdif_parity_errors: 0,
        adat_frame_slips: 0,
        termination: Some(TerminationTelemetry {
            measured_ohms_x10: 1_500,
            bnc_vpp_mv: 3_300,
            mode: TerminationMode::AutoDetect,
        }),
        timestamp_us: 2000,
    };
    let list = ok_or_fail(coord.ingest_telemetry("wc-bnc-master", unterminated, 20));
    let codes: Vec<ClockAlarmCode> = list.iter().map(|a| a.code).collect();
    assert!(codes.contains(&ClockAlarmCode::PpmDriftWarning));
    assert!(codes.contains(&ClockAlarmCode::JitterWarning));
    assert!(codes.contains(&ClockAlarmCode::TerminationUnterminated));
}

#[test]
fn test_spdif_parity_and_adat_smux_mismatch_alarms() {
    let mut coord = build_studio_coordinator(NominalSampleRate::Hz96000);
    let spdif_bad = ClockSignalTelemetry {
        carrier_present: true,
        pll_locked: true,
        detected_rate: Some(NominalSampleRate::Hz48000),
        detected_smux: None,
        ppm_offset_x100: 100,
        rms_jitter_ps: 200,
        pk_pk_jitter_ps: 500,
        spdif_parity_errors: 12,
        adat_frame_slips: 0,
        termination: Some(TerminationTelemetry {
            measured_ohms_x10: 750,
            bnc_vpp_mv: 0,
            mode: TerminationMode::Terminated75Ohm,
        }),
        timestamp_us: 3000,
    };
    let list = ok_or_fail(coord.ingest_telemetry("spdif-coax-1", spdif_bad, 10));
    let codes: Vec<ClockAlarmCode> = list.iter().map(|a| a.code).collect();
    assert!(codes.contains(&ClockAlarmCode::SpdifParityBurst));
    assert!(codes.contains(&ClockAlarmCode::SampleRateMismatch));

    let adat_bad = ClockSignalTelemetry {
        carrier_present: true,
        pll_locked: true,
        detected_rate: Some(NominalSampleRate::Hz96000),
        detected_smux: Some(SmuxMode::Native1x),
        ppm_offset_x100: 0,
        rms_jitter_ps: 150,
        pk_pk_jitter_ps: 400,
        spdif_parity_errors: 0,
        adat_frame_slips: 5,
        termination: None,
        timestamp_us: 4000,
    };
    let list = ok_or_fail(coord.ingest_telemetry("adat-opt-a", adat_bad, 10));
    let codes: Vec<ClockAlarmCode> = list.iter().map(|a| a.code).collect();
    assert!(codes.contains(&ClockAlarmCode::AdatFrameSlip));
    assert!(codes.contains(&ClockAlarmCode::SmuxModeIncompatible));
}

#[test]
fn test_unlock_mute_protection_window_and_instability_reset() {
    let policy = MuteProtectionPolicy {
        fade_out_samples: 48,
        hold_mute_window_ms: 100,
        stable_relock_window_ms: 200,
        fade_in_samples: 96,
        max_unmute_ppm_x100: 2500,
        max_unmute_jitter_ps: 500,
    };
    let mut ctrl = ok_or_fail(MuteProtectionController::new(policy));
    assert_eq!(ctrl.gain_basis_points(), gain_unity_basis_points());
    ctrl.trigger_unlock_mute();
    assert_eq!(ctrl.unlock_count(), 1);
    ctrl.step(2, NominalSampleRate::Hz48000, false, 0, 0);
    assert!(ctrl.is_audio_muted());
    assert_eq!(ctrl.gain_basis_points(), 0);
    ctrl.step(100, NominalSampleRate::Hz48000, true, 0, 100);
    ctrl.step(150, NominalSampleRate::Hz48000, true, 100, 150);
    ctrl.step(20, NominalSampleRate::Hz48000, true, 5000, 150);
    assert!(matches!(
        ctrl.state(),
        MuteGateState::AwaitingStableRelock { stable_ms: 0, .. }
    ));
    ctrl.step(200, NominalSampleRate::Hz48000, true, 100, 150);
    assert!(matches!(ctrl.state(), MuteGateState::FadingIn { .. }));
    ctrl.step(5, NominalSampleRate::Hz48000, true, 100, 150);
    assert_eq!(ctrl.state(), MuteGateState::Open);
}

#[test]
fn test_priority_fallback_chain_and_hysteresis_reclaim() {
    let mut coord = build_studio_coordinator(NominalSampleRate::Hz48000);
    let bnc_ok = healthy_bnc(NominalSampleRate::Hz48000, 1000);
    let adat_ok = ClockSignalTelemetry::healthy_locked(
        NominalSampleRate::Hz48000,
        Some(SmuxMode::Native1x),
        None,
        1000,
    );
    assert!(coord.ingest_telemetry("wc-bnc-master", bnc_ok, 100).is_ok());
    assert!(coord.ingest_telemetry("adat-opt-a", adat_ok, 100).is_ok());
    let dec = ok_or_fail(coord.evaluate_fallback());
    assert_eq!(dec.selected_source_id, "internal-tcxo");
    assert!(!dec.switch_required);
    assert!(
        coord
            .ingest_telemetry("wc-bnc-master", bnc_ok, 3000)
            .is_ok()
    );
    let dec = ok_or_fail(coord.evaluate_fallback());
    assert_eq!(dec.selected_source_id, "wc-bnc-master");
    assert_eq!(dec.selected_role, ClockRole::Slave);
    assert!(dec.switch_required);
    let lost = ClockSignalTelemetry {
        carrier_present: false,
        pll_locked: false,
        detected_rate: None,
        detected_smux: None,
        ppm_offset_x100: 0,
        rms_jitter_ps: 0,
        pk_pk_jitter_ps: 0,
        spdif_parity_errors: 0,
        adat_frame_slips: 0,
        termination: None,
        timestamp_us: 5000,
    };
    assert!(coord.ingest_telemetry("wc-bnc-master", lost, 600).is_ok());
    assert!(coord.ingest_telemetry("adat-opt-a", adat_ok, 3000).is_ok());
    let dec = ok_or_fail(coord.evaluate_fallback());
    assert_eq!(dec.selected_source_id, "adat-opt-a");
    assert!(dec.switch_required);
}

#[test]
fn test_hot_switch_transaction_commit_and_rollback() {
    let mut coord = build_studio_coordinator(NominalSampleRate::Hz48000);
    assert!(
        coord
            .apply_channel_negotiation(ChannelFoldingNegotiationRequest {
                target_rate: NominalSampleRate::Hz48000,
                requested_channels: 16,
                allow_partial_folding: false,
            })
            .is_ok()
    );
    let req = HotSwitchRequest::new(
        101,
        "wc-bnc-master".to_string(),
        ClockRole::Slave,
        NominalSampleRate::Hz96000,
        8,
        10_000,
    );
    assert!(coord.begin_hot_switch(req).is_ok());
    assert_eq!(
        coord.advance_hot_switch(11_000, 10),
        Ok(HotSwitchState::NegotiatingChannels)
    );
    assert_eq!(
        coord.advance_hot_switch(12_000, 10),
        Ok(HotSwitchState::EngagingMute)
    );
    assert_eq!(
        coord.advance_hot_switch(13_000, 10),
        Ok(HotSwitchState::SwitchingClockDomain)
    );
    assert_eq!(
        coord.advance_hot_switch(14_000, 10),
        Ok(HotSwitchState::AwaitingTargetLock)
    );
    assert!(
        coord
            .ingest_telemetry(
                "wc-bnc-master",
                healthy_bnc(NominalSampleRate::Hz96000, 15_000),
                20
            )
            .is_ok()
    );
    assert_eq!(
        coord.advance_hot_switch(16_000, 20),
        Ok(HotSwitchState::VerifyingStability)
    );
    assert_eq!(
        coord.advance_hot_switch(200_000, 150),
        Ok(HotSwitchState::VerifyingStability)
    );
    assert_eq!(
        coord.advance_hot_switch(500_000, 300),
        Ok(HotSwitchState::FadingInAudio)
    );
    assert_eq!(
        coord.advance_hot_switch(520_000, 20),
        Ok(HotSwitchState::Committed)
    );
    assert_eq!(coord.active_source_id(), "wc-bnc-master");
    assert_eq!(coord.active_sample_rate(), NominalSampleRate::Hz96000);
    assert_eq!(coord.active_channel_map().len(), 8);

    let report = coord.diagnostics_report(600_000);
    assert_eq!(report.active_smux_mode, SmuxMode::Smux2);
    assert_eq!(report.overall_severity, ClockHealthSeverity::Normal);
    assert_eq!(
        report.source_statuses.get("wc-bnc-master"),
        Some(&LockStatus::Locked)
    );

    let mut req_timeout = HotSwitchRequest::new(
        201,
        "adat-opt-a".to_string(),
        ClockRole::Slave,
        NominalSampleRate::Hz192000,
        4,
        700_000,
    );
    req_timeout.lock_timeout_ms = 200;
    assert!(coord.begin_hot_switch(req_timeout).is_ok());
    assert_eq!(
        coord.advance_hot_switch(701_000, 10),
        Ok(HotSwitchState::NegotiatingChannels)
    );
    assert_eq!(
        coord.advance_hot_switch(702_000, 10),
        Ok(HotSwitchState::EngagingMute)
    );
    assert_eq!(
        coord.advance_hot_switch(703_000, 10),
        Ok(HotSwitchState::SwitchingClockDomain)
    );
    assert_eq!(
        coord.advance_hot_switch(704_000, 10),
        Ok(HotSwitchState::AwaitingTargetLock)
    );
    assert_eq!(
        coord.advance_hot_switch(950_000, 250),
        Ok(HotSwitchState::RolledBack)
    );
    assert_eq!(coord.active_source_id(), "wc-bnc-master");
    assert_eq!(coord.active_sample_rate(), NominalSampleRate::Hz96000);
    assert_eq!(coord.active_channel_map().len(), 8);
}

#[test]
fn test_error_messages_and_spdif_optical_rate_limit() {
    let mut coord = build_studio_coordinator(NominalSampleRate::Hz48000);
    let err = coord.begin_hot_switch(HotSwitchRequest::new(
        301,
        "spdif-toslink-1".to_string(),
        ClockRole::Slave,
        NominalSampleRate::Hz192000,
        0,
        1000,
    ));
    assert_eq!(
        err,
        Err(SyncSpecError::RateLimitExceeded {
            source_id: "spdif-toslink-1".to_string(),
            rate_hz: 192_000,
            max_rate_hz: 96_000,
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("超过接口上限"));
    }
    let role_err = coord.begin_hot_switch(HotSwitchRequest::new(
        302,
        "internal-tcxo".to_string(),
        ClockRole::Slave,
        NominalSampleRate::Hz48000,
        0,
        2000,
    ));
    assert_eq!(
        role_err,
        Err(SyncSpecError::InvalidRoleForSource {
            source_id: "internal-tcxo".to_string(),
            role: ClockRole::Slave,
        })
    );
}
