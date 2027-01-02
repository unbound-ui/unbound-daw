use super::{
    ChannelDirection, ChannelRemapEntry, CoreAudioUidError, DeviceDescriptor, DeviceUidRegistry,
    FallbackPolicy, HotplugEvent, MatchTier, TransportKind, UidBindingRecord,
};

fn sample_device(
    uid: &str,
    model_uid: &str,
    transport: TransportKind,
    inputs: u16,
    outputs: u16,
    rate_hz: u32,
) -> DeviceDescriptor {
    DeviceDescriptor {
        uid: uid.to_string(),
        model_uid: model_uid.to_string(),
        display_name: "核心音频接口".to_string(),
        transport,
        input_channels: inputs,
        output_channels: outputs,
        nominal_sample_rate_hz: rate_hz,
        is_online: true,
        is_system_default_input: false,
        is_system_default_output: false,
    }
}

fn entry(logical_index: u16, physical_index: u16, label: &str) -> ChannelRemapEntry {
    ChannelRemapEntry {
        logical_index,
        physical_index,
        label: label.to_string(),
    }
}

#[test]
fn uid_validation_accepts_valid_and_rejects_invalid() {
    assert!(DeviceUidRegistry::validate_uid("AppleUSBAudioEngine:UAD:Apollo:1234").is_ok());
    assert_eq!(
        DeviceUidRegistry::validate_uid("   "),
        Err(CoreAudioUidError::EmptyUid)
    );
    assert!(matches!(
        DeviceUidRegistry::validate_uid("bad uid with space"),
        Err(CoreAudioUidError::InvalidUidChar { ch: ' ' })
    ));
    let long_uid = "A".repeat(161);
    assert!(matches!(
        DeviceUidRegistry::validate_uid(&long_uid),
        Err(CoreAudioUidError::UidTooLong {
            len: 161,
            limit: 160
        })
    ));
}

#[test]
fn register_and_resolve_exact_uid_match() -> Result<(), CoreAudioUidError> {
    let mut reg = DeviceUidRegistry::new();
    reg.register_device(sample_device(
        "ca:tb:apollo-01",
        "model:apollo-twin",
        TransportKind::Thunderbolt,
        2,
        4,
        48_000,
    ))?;
    reg.register_binding(UidBindingRecord {
        binding_id: "main-bus".to_string(),
        preferred_uid: "ca:tb:apollo-01".to_string(),
        preferred_model_uid: Some("model:apollo-twin".to_string()),
        preferred_transport: TransportKind::Thunderbolt,
        expected_sample_rate_hz: 48_000,
        fallback_policy: FallbackPolicy::ModelUidThenDefault,
        input_map: vec![entry(0, 0, "话筒1"), entry(1, 1, "话筒2")],
        output_map: vec![entry(0, 0, "主输出左"), entry(1, 1, "主输出右")],
        reconnect_backoff_ms: 250,
        max_reconnect_attempts: 4,
    })?;

    let resolved = reg.resolve_binding("main-bus")?;
    assert_eq!(resolved.matched_uid, "ca:tb:apollo-01");
    assert_eq!(resolved.match_tier, MatchTier::ExactUid);
    assert!(!resolved.sample_rate_mismatch);
    assert_eq!(resolved.degraded_channel_count, 0);
    assert_eq!(resolved.effective_input_map.len(), 2);
    assert_eq!(resolved.effective_output_map.len(), 2);
    assert_eq!(reg.active_binding_count(), 1);
    assert_eq!(reg.online_device_count(), 1);
    assert_eq!(reg.revision(), 2);
    Ok(())
}

#[test]
fn duplicate_binding_uid_and_id_rejected() -> Result<(), CoreAudioUidError> {
    let mut reg = DeviceUidRegistry::new();
    let base = UidBindingRecord {
        binding_id: "bind-a".to_string(),
        preferred_uid: "ca:usb:01".to_string(),
        preferred_model_uid: None,
        preferred_transport: TransportKind::Usb,
        expected_sample_rate_hz: 44_100,
        fallback_policy: FallbackPolicy::ExactUidOnly,
        input_map: vec![],
        output_map: vec![entry(0, 0, "左"), entry(1, 1, "右")],
        reconnect_backoff_ms: 100,
        max_reconnect_attempts: 2,
    };
    reg.register_binding(base.clone())?;
    assert_eq!(
        reg.register_binding(base.clone()),
        Err(CoreAudioUidError::DuplicateBindingId {
            binding_id: "bind-a".to_string()
        })
    );
    let mut dup_uid = base;
    dup_uid.binding_id = "bind-b".to_string();
    assert_eq!(
        reg.register_binding(dup_uid),
        Err(CoreAudioUidError::DuplicateBindingUid {
            uid: "ca:usb:01".to_string()
        })
    );
    Ok(())
}

#[test]
fn channel_map_validation_catches_duplicates_and_bounds() {
    let out_of_range = vec![entry(0, 0, "左"), entry(1, 2, "越界")];
    assert_eq!(
        DeviceUidRegistry::validate_channel_map(ChannelDirection::Output, &out_of_range, 2, true),
        Err(CoreAudioUidError::ChannelIndexOutOfRange {
            direction: ChannelDirection::Output,
            physical_index: 2,
            available: 2,
        })
    );
    let dup_logical = vec![entry(0, 0, "左"), entry(0, 1, "右")];
    assert_eq!(
        DeviceUidRegistry::validate_channel_map(ChannelDirection::Input, &dup_logical, 2, true),
        Err(CoreAudioUidError::DuplicateLogicalChannel {
            direction: ChannelDirection::Input,
            logical_index: 0,
        })
    );
    let dup_physical = vec![entry(0, 1, "左"), entry(1, 1, "右")];
    assert_eq!(
        DeviceUidRegistry::validate_channel_map(ChannelDirection::Input, &dup_physical, 2, true),
        Err(CoreAudioUidError::DuplicatePhysicalChannel {
            direction: ChannelDirection::Input,
            physical_index: 1,
        })
    );
    let partial = vec![entry(0, 0, "左")];
    assert_eq!(
        DeviceUidRegistry::validate_channel_map(ChannelDirection::Output, &partial, 2, false),
        Err(CoreAudioUidError::MissingChannelMap {
            direction: ChannelDirection::Output,
            required: 2,
            actual: 1,
        })
    );
}

#[test]
fn hotplug_removal_triggers_model_fallback_and_degrades_channels() -> Result<(), CoreAudioUidError>
{
    let mut reg = DeviceUidRegistry::new();
    reg.register_device(sample_device(
        "ca:tb:pro-01",
        "model:studio-x",
        TransportKind::Thunderbolt,
        4,
        4,
        96_000,
    ))?;
    reg.register_device(sample_device(
        "ca:tb:pro-02",
        "model:studio-x",
        TransportKind::Thunderbolt,
        2,
        2,
        48_000,
    ))?;
    reg.register_binding(UidBindingRecord {
        binding_id: "track-rec".to_string(),
        preferred_uid: "ca:tb:pro-01".to_string(),
        preferred_model_uid: Some("model:studio-x".to_string()),
        preferred_transport: TransportKind::Thunderbolt,
        expected_sample_rate_hz: 96_000,
        fallback_policy: FallbackPolicy::ModelUidThenDefault,
        input_map: vec![
            entry(0, 0, "一"),
            entry(1, 1, "二"),
            entry(2, 2, "三"),
            entry(3, 3, "四"),
        ],
        output_map: vec![entry(0, 0, "左"), entry(1, 1, "右")],
        reconnect_backoff_ms: 500,
        max_reconnect_attempts: 3,
    })?;

    let affected = reg.apply_hotplug_event(HotplugEvent::Removed {
        uid: "ca:tb:pro-01".to_string(),
    })?;
    assert_eq!(affected, vec!["track-rec".to_string()]);
    assert_eq!(reg.online_device_count(), 1);

    let resolved = reg.resolve_binding("track-rec")?;
    assert_eq!(resolved.matched_uid, "ca:tb:pro-02");
    assert_eq!(resolved.match_tier, MatchTier::ModelUidMatch);
    assert!(resolved.sample_rate_mismatch);
    assert_eq!(resolved.effective_input_map.len(), 2);
    assert_eq!(resolved.degraded_channel_count, 2);
    Ok(())
}

#[test]
fn hotplug_exact_uid_only_fails_when_offline_and_recovers_on_add() -> Result<(), CoreAudioUidError>
{
    let mut reg = DeviceUidRegistry::new();
    let dev = sample_device(
        "ca:usb:solo",
        "model:solo",
        TransportKind::Usb,
        2,
        2,
        48_000,
    );
    reg.register_device(dev.clone())?;
    reg.register_binding(UidBindingRecord {
        binding_id: "strict".to_string(),
        preferred_uid: "ca:usb:solo".to_string(),
        preferred_model_uid: None,
        preferred_transport: TransportKind::Usb,
        expected_sample_rate_hz: 48_000,
        fallback_policy: FallbackPolicy::ExactUidOnly,
        input_map: vec![entry(0, 0, "输入1")],
        output_map: vec![entry(0, 0, "输出1")],
        reconnect_backoff_ms: 150,
        max_reconnect_attempts: 5,
    })?;

    reg.apply_hotplug_event(HotplugEvent::Removed {
        uid: "ca:usb:solo".to_string(),
    })?;
    assert_eq!(
        reg.resolve_binding("strict"),
        Err(CoreAudioUidError::NoAvailableDevice {
            binding_id: "strict".to_string()
        })
    );

    let affected = reg.apply_hotplug_event(HotplugEvent::Added(dev))?;
    assert_eq!(affected, vec!["strict".to_string()]);
    let resolved = reg.resolve_binding("strict")?;
    assert_eq!(resolved.match_tier, MatchTier::ExactUid);
    assert_eq!(resolved.degraded_channel_count, 0);
    Ok(())
}

#[test]
fn hotplug_sample_rate_and_default_change_update_state() -> Result<(), CoreAudioUidError> {
    let mut reg = DeviceUidRegistry::new();
    reg.register_device(sample_device(
        "ca:builtin:spk",
        "model:builtin",
        TransportKind::BuiltIn,
        0,
        2,
        48_000,
    ))?;
    reg.register_device(sample_device(
        "ca:net:dante-01",
        "model:dante",
        TransportKind::Network,
        8,
        8,
        48_000,
    ))?;
    reg.register_binding(UidBindingRecord {
        binding_id: "monitor".to_string(),
        preferred_uid: "ca:missing:01".to_string(),
        preferred_model_uid: None,
        preferred_transport: TransportKind::Thunderbolt,
        expected_sample_rate_hz: 48_000,
        fallback_policy: FallbackPolicy::SystemDefaultFallback,
        input_map: vec![],
        output_map: vec![entry(0, 0, "左"), entry(1, 1, "右")],
        reconnect_backoff_ms: 200,
        max_reconnect_attempts: 2,
    })?;

    assert_eq!(
        reg.resolve_binding("monitor"),
        Err(CoreAudioUidError::NoAvailableDevice {
            binding_id: "monitor".to_string()
        })
    );

    let changed = reg.apply_hotplug_event(HotplugEvent::DefaultChanged {
        direction: ChannelDirection::Output,
        uid: "ca:builtin:spk".to_string(),
    })?;
    assert_eq!(changed, vec!["monitor".to_string()]);
    let resolved = reg.resolve_binding("monitor")?;
    assert_eq!(resolved.matched_uid, "ca:builtin:spk");
    assert_eq!(resolved.match_tier, MatchTier::SystemDefault);

    reg.apply_hotplug_event(HotplugEvent::SampleRateChanged {
        uid: "ca:builtin:spk".to_string(),
        new_rate_hz: 44_100,
    })?;
    let resolved_after_rate = reg.resolve_binding("monitor")?;
    assert!(resolved_after_rate.sample_rate_mismatch);
    let uids = reg.export_uid_index();
    assert!(uids.contains("ca:builtin:spk"));
    assert!(uids.contains("ca:net:dante-01"));
    assert_eq!(
        CoreAudioUidError::EmptyUid.to_string(),
        "设备唯一标识符不能为空"
    );
    Ok(())
}

#[test]
fn transport_fallback_selects_matching_transport() -> Result<(), CoreAudioUidError> {
    let mut reg = DeviceUidRegistry::new();
    reg.register_device(sample_device(
        "ca:usb:backup",
        "model:usb-b",
        TransportKind::Usb,
        2,
        2,
        48_000,
    ))?;
    reg.register_binding(UidBindingRecord {
        binding_id: "field-rig".to_string(),
        preferred_uid: "ca:usb:primary".to_string(),
        preferred_model_uid: None,
        preferred_transport: TransportKind::Usb,
        expected_sample_rate_hz: 48_000,
        fallback_policy: FallbackPolicy::SameTransportThenDefault,
        input_map: vec![entry(0, 0, "左"), entry(1, 1, "右")],
        output_map: vec![entry(0, 0, "左"), entry(1, 1, "右")],
        reconnect_backoff_ms: 100,
        max_reconnect_attempts: 3,
    })?;

    let resolved = reg.resolve_binding("field-rig")?;
    assert_eq!(resolved.matched_uid, "ca:usb:backup");
    assert_eq!(resolved.match_tier, MatchTier::TransportMatch);
    assert_eq!(resolved.degraded_channel_count, 0);
    Ok(())
}
