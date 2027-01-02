use std::collections::{BTreeMap, BTreeSet};

use super::{
    AutoGainAction, BusId, ChannelId, ChannelMeters, ClipWarningLevel, ClipWarningPolicy,
    GainLinkGroup, GainLinkMode, InputConnectorKind, LinkGroupId, MicrophoneKind, PhantomBusSpec,
    PhantomFaultKind, PhantomGuardVerdict, PhantomState, PhantomTransitionRequest, PreampBank,
    PreampChannel, PreampGuardError, PreampHardwareSpec, SafetyInterlockState,
    build_gain_ramp_plan, decode_bank_snapshot, encode_bank_snapshot,
    evaluate_channel_clip_warning, update_meter_ballistics,
};

fn make_channel(
    id: u16,
    label: &str,
    bus: u8,
    mic_kind: MicrophoneKind,
    gain_db_x100: i32,
    muted: bool,
) -> PreampChannel {
    PreampChannel {
        id: ChannelId(id),
        label: label.to_string(),
        bus_id: BusId(bus),
        spec: PreampHardwareSpec::studio_default_xlr(),
        mic_kind,
        gain_db_x100,
        trim_db_x100: 0,
        pad_engaged: false,
        hpf_enabled: false,
        hpf_freq_hz: 80,
        phase_inverted: false,
        muted,
        phantom_state: PhantomState::Off,
        phantom_fault: PhantomFaultKind::None,
        operator_confirmed_phantom: false,
        phantom_current_ma_x10: 0,
        interlock: SafetyInterlockState::Unlocked,
        link_group_id: None,
        meters: ChannelMeters::default(),
        last_updated_ms: 0,
    }
}

fn setup_bank() -> Result<PreampBank, PreampGuardError> {
    let mut bank = PreampBank::new();
    let bus = PhantomBusSpec::iec61938_default(BusId(1), 160)?;
    bank.add_bus(bus)?;
    bank.add_channel(make_channel(
        1,
        "主唱电容",
        1,
        MicrophoneKind::Condenser48V,
        3000,
        true,
    ))?;
    bank.add_channel(make_channel(
        2,
        "铝带麦",
        1,
        MicrophoneKind::PassiveRibbon,
        4000,
        true,
    ))?;
    bank.add_channel(make_channel(
        3,
        "鼓顶左",
        1,
        MicrophoneKind::Condenser48V,
        2500,
        true,
    ))?;
    bank.add_channel(make_channel(
        4,
        "鼓顶右",
        1,
        MicrophoneKind::Condenser48V,
        3500,
        true,
    ))?;
    Ok(bank)
}

#[test]
fn phantom_allows_condenser_when_muted_and_blocks_ribbon() -> Result<(), PreampGuardError> {
    let mut bank = setup_bank()?;
    let req_ok = PhantomTransitionRequest {
        channel_id: ChannelId(1),
        enable_48v: true,
        operator_confirmed: true,
        force_emergency_off: false,
        measured_voltage_mv: 48000,
        estimated_draw_ma_x10: 70,
        timestamp_ms: 100,
    };
    let decision = bank.transition_phantom(&req_ok)?;
    assert_eq!(decision.verdict, PhantomGuardVerdict::Allowed);
    assert_eq!(decision.projected_bus_current_ma_x10, 70);

    let req_ribbon = PhantomTransitionRequest {
        channel_id: ChannelId(2),
        enable_48v: true,
        operator_confirmed: true,
        force_emergency_off: false,
        measured_voltage_mv: 48000,
        estimated_draw_ma_x10: 50,
        timestamp_ms: 120,
    };
    let err = bank.transition_phantom(&req_ribbon);
    assert!(matches!(err, Err(PreampGuardError::PhantomBlocked(_, _))));
    Ok(())
}

#[test]
fn phantom_blocks_unmuted_and_allows_emergency_off() -> Result<(), PreampGuardError> {
    let mut bank = setup_bank()?;
    if let Some(ch) = bank.channels.get_mut(&ChannelId(1)) {
        ch.muted = false;
    }
    let req_unmuted = PhantomTransitionRequest {
        channel_id: ChannelId(1),
        enable_48v: true,
        operator_confirmed: true,
        force_emergency_off: false,
        measured_voltage_mv: 48000,
        estimated_draw_ma_x10: 70,
        timestamp_ms: 200,
    };
    assert!(matches!(
        bank.transition_phantom(&req_unmuted),
        Err(PreampGuardError::PhantomBlocked(_, _))
    ));

    let req_emergency = PhantomTransitionRequest {
        channel_id: ChannelId(1),
        enable_48v: false,
        operator_confirmed: false,
        force_emergency_off: true,
        measured_voltage_mv: 0,
        estimated_draw_ma_x10: 0,
        timestamp_ms: 210,
    };
    let decision = bank.transition_phantom(&req_emergency)?;
    assert_eq!(decision.verdict, PhantomGuardVerdict::Allowed);
    Ok(())
}

#[test]
fn phantom_bus_over_budget_is_blocked() -> Result<(), PreampGuardError> {
    let mut bank = setup_bank()?;
    let req1 = PhantomTransitionRequest {
        channel_id: ChannelId(1),
        enable_48v: true,
        operator_confirmed: true,
        force_emergency_off: false,
        measured_voltage_mv: 48000,
        estimated_draw_ma_x10: 100,
        timestamp_ms: 10,
    };
    bank.transition_phantom(&req1)?;

    let req2 = PhantomTransitionRequest {
        channel_id: ChannelId(3),
        enable_48v: true,
        operator_confirmed: true,
        force_emergency_off: false,
        measured_voltage_mv: 48000,
        estimated_draw_ma_x10: 80,
        timestamp_ms: 20,
    };
    assert!(matches!(
        bank.transition_phantom(&req2),
        Err(PreampGuardError::PhantomBlocked(_, _))
    ));
    Ok(())
}

#[test]
fn hot_swap_to_passive_ribbon_triggers_emergency_shutoff() -> Result<(), PreampGuardError> {
    let mut bank = setup_bank()?;
    let req_on = PhantomTransitionRequest {
        channel_id: ChannelId(1),
        enable_48v: true,
        operator_confirmed: true,
        force_emergency_off: false,
        measured_voltage_mv: 48000,
        estimated_draw_ma_x10: 70,
        timestamp_ms: 50,
    };
    bank.transition_phantom(&req_on)?;

    let shutoff = bank.update_microphone_kind(ChannelId(1), MicrophoneKind::PassiveRibbon, 80)?;
    assert!(shutoff);
    let ch = bank
        .channels
        .get(&ChannelId(1))
        .ok_or(PreampGuardError::ChannelNotFound(ChannelId(1)))?;
    assert_eq!(ch.phantom_state, PhantomState::Off);
    let bus = bank
        .buses
        .get(&BusId(1))
        .ok_or(PreampGuardError::BusNotFound(BusId(1)))?;
    assert_eq!(bus.active_draw_ma_x10, 0);
    Ok(())
}

#[test]
fn phantom_fault_trip_latches_and_blocks_restart() -> Result<(), PreampGuardError> {
    let mut bank = setup_bank()?;
    let req_on = PhantomTransitionRequest {
        channel_id: ChannelId(1),
        enable_48v: true,
        operator_confirmed: true,
        force_emergency_off: false,
        measured_voltage_mv: 48000,
        estimated_draw_ma_x10: 70,
        timestamp_ms: 10,
    };
    bank.transition_phantom(&req_on)?;
    bank.trigger_phantom_fault(ChannelId(1), PhantomFaultKind::ShortCircuit, true, 20)?;

    let req_retry = PhantomTransitionRequest {
        channel_id: ChannelId(3),
        enable_48v: true,
        operator_confirmed: true,
        force_emergency_off: false,
        measured_voltage_mv: 48000,
        estimated_draw_ma_x10: 50,
        timestamp_ms: 30,
    };
    assert!(matches!(
        bank.transition_phantom(&req_retry),
        Err(PreampGuardError::PhantomBlocked(_, _))
    ));
    Ok(())
}

#[test]
fn phantom_blocks_line_connector_and_warns_dynamic_mic() -> Result<(), PreampGuardError> {
    let mut bank = setup_bank()?;
    let mut line_ch = make_channel(5, "线路", 1, MicrophoneKind::Dynamic, 1000, true);
    line_ch.spec.connector = InputConnectorKind::TrsLine;
    bank.add_channel(line_ch)?;

    let req_line = PhantomTransitionRequest {
        channel_id: ChannelId(5),
        enable_48v: true,
        operator_confirmed: true,
        force_emergency_off: false,
        measured_voltage_mv: 48000,
        estimated_draw_ma_x10: 50,
        timestamp_ms: 10,
    };
    assert!(matches!(
        bank.transition_phantom(&req_line),
        Err(PreampGuardError::PhantomBlocked(_, _))
    ));

    let dyn_ch = make_channel(6, "动圈", 1, MicrophoneKind::Dynamic, 4000, true);
    bank.add_channel(dyn_ch)?;
    let req_dyn = PhantomTransitionRequest {
        channel_id: ChannelId(6),
        enable_48v: true,
        operator_confirmed: true,
        force_emergency_off: false,
        measured_voltage_mv: 48000,
        estimated_draw_ma_x10: 40,
        timestamp_ms: 20,
    };
    let decision = bank.transition_phantom(&req_dyn)?;
    assert_eq!(decision.verdict, PhantomGuardVerdict::AllowedWithWarning);
    Ok(())
}

#[test]
fn relative_gain_link_preserves_stereo_balance_on_limit() -> Result<(), PreampGuardError> {
    let mut bank = setup_bank()?;
    let mut members = BTreeSet::new();
    members.insert(ChannelId(3));
    members.insert(ChannelId(4));
    let group = GainLinkGroup {
        group_id: LinkGroupId(1),
        name: "鼓顶立体声".to_string(),
        mode: GainLinkMode::RelativeDelta,
        primary_channel: ChannelId(3),
        members,
        member_offsets_db_x100: BTreeMap::new(),
        link_pad: true,
        link_phantom: false,
        link_phase: false,
        link_hpf: false,
        link_mute: true,
        clamp_preserving_relative_span: true,
    };
    bank.create_link_group(group)?;

    let updated = bank.apply_channel_gain(ChannelId(3), 6500, 100)?;
    assert_eq!(updated.get(&ChannelId(3)).copied(), Some(6000));
    assert_eq!(updated.get(&ChannelId(4)).copied(), Some(7000));
    Ok(())
}

#[test]
fn gain_ramp_plan_reaches_exact_target() -> Result<(), PreampGuardError> {
    let steps = build_gain_ramp_plan(1000, 2600, 500, 10)?;
    assert_eq!(steps.len(), 4);
    assert_eq!(steps.last().map(|s| s.gain_db_x100), Some(2600));
    Ok(())
}

#[test]
fn clip_warning_escalates_and_recommends_pad_or_trim() -> Result<(), PreampGuardError> {
    let mut ch = make_channel(1, "主唱", 1, MicrophoneKind::Condenser48V, 3500, false);
    let policy = ClipWarningPolicy::default();

    update_meter_ballistics(&mut ch.meters, -400, -350, -1400, 10, &policy);
    let r_warn = evaluate_channel_clip_warning(&ch, &policy);
    assert_eq!(r_warn.level, ClipWarningLevel::PreClipWarning);
    assert_eq!(r_warn.suggested_action, AutoGainAction::SuggestTrimDown);

    for _ in 0..3 {
        update_meter_ballistics(&mut ch.meters, 200, 300, -900, 10, &policy);
    }
    let r_clip = evaluate_channel_clip_warning(&ch, &policy);
    assert_eq!(r_clip.level, ClipWarningLevel::HardClipped);
    assert_eq!(r_clip.suggested_action, AutoGainAction::EmergencyPadAndTrim);
    assert!(r_clip.recommended_pad);
    Ok(())
}

#[test]
fn snapshot_roundtrip_and_tamper_detection() -> Result<(), PreampGuardError> {
    let mut bank = setup_bank()?;
    let mut members = BTreeSet::new();
    members.insert(ChannelId(3));
    members.insert(ChannelId(4));
    bank.create_link_group(GainLinkGroup {
        group_id: LinkGroupId(10),
        name: "OH".to_string(),
        mode: GainLinkMode::RelativeDelta,
        primary_channel: ChannelId(3),
        members,
        member_offsets_db_x100: BTreeMap::new(),
        link_pad: true,
        link_phantom: false,
        link_phase: false,
        link_hpf: false,
        link_mute: true,
        clamp_preserving_relative_span: true,
    })?;

    let encoded = encode_bank_snapshot(&bank)?;
    let decoded = decode_bank_snapshot(&encoded)?;
    assert_eq!(decoded.channels.len(), 4);
    assert_eq!(decoded.link_groups.len(), 1);

    let tampered = encoded.replace("主唱电容", "篡改名称");
    assert!(matches!(
        decode_bank_snapshot(&tampered),
        Err(PreampGuardError::ChecksumMismatch(_, _))
    ));
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_summary_counts_match() -> Result<(), PreampGuardError> {
    let bank = setup_bank()?;
    let summary = bank.health_summary();
    assert_eq!(summary.total_channels, 4);
    assert_eq!(summary.phantom_active_count, 0);
    assert_eq!(summary.fault_tripped_count, 0);

    let err = PreampGuardError::ChannelNotFound(ChannelId(99)).to_string();
    assert!(err.contains("未找到话放通道"));
    Ok(())
}
