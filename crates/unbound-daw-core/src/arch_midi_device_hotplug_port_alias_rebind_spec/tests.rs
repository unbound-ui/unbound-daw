use super::{
    BindingState, ConflictStrategy, HardwareIdentity, HotplugBindError, MidiHotplugAliasRegistry,
    PhysicalMidiEndpoint, PortDirection, RebindConfig, ReconnectPolicy, TransportBus,
    normalize_text, validate_alias_name,
};
use std::collections::BTreeSet;

fn make_identity(
    vendor_id: u16,
    product_id: u16,
    serial: Option<&str>,
    unique_os_id: Option<&str>,
    topology: Option<&str>,
) -> HardwareIdentity {
    HardwareIdentity {
        vendor_id,
        product_id,
        serial_number: serial.map(str::to_string),
        manufacturer: "Unbound Labs".to_string(),
        model_name: "KeyMaster 61".to_string(),
        usb_topology_path: topology.map(str::to_string),
        driver_backend: "ALSA-Seq".to_string(),
        unique_os_id: unique_os_id.map(str::to_string),
    }
}

fn make_endpoint(
    id: &str,
    name: &str,
    direction: PortDirection,
    port_index: u16,
    identity: HardwareIdentity,
) -> Result<PhysicalMidiEndpoint, HotplugBindError> {
    PhysicalMidiEndpoint::new(
        id.to_string(),
        name.to_string(),
        direction,
        TransportBus::Usb,
        port_index,
        identity,
        false,
    )
}

#[test]
fn exact_unique_id_auto_rebinds_after_disconnect() -> Result<(), HotplugBindError> {
    let mut registry = MidiHotplugAliasRegistry::new(RebindConfig::default())?;
    let ep1 = make_endpoint(
        "ep-1",
        "KeyMaster 61 MIDI In",
        PortDirection::Input,
        0,
        make_identity(
            0x1234,
            0x5678,
            Some("SN-001"),
            Some("os-uid-1"),
            Some("1-2.1"),
        ),
    )?;
    registry.on_endpoint_connected(ep1)?;

    let mut tags = BTreeSet::new();
    tags.insert("主键盘".to_string());
    registry.register_alias_from_endpoint(
        "main_keys",
        "主控制键盘",
        "ep-1",
        Some(ReconnectPolicy::AutoRebindExact),
        false,
        tags,
    )?;

    let disc = registry.on_endpoint_disconnected("ep-1")?;
    assert_eq!(disc.disconnected_aliases, vec!["main_keys".to_string()]);
    assert_eq!(
        registry.get_alias("main_keys").map(|e| e.state),
        Some(BindingState::Disconnected)
    );

    let ep2 = make_endpoint(
        "ep-2",
        "KeyMaster 61 Port A",
        PortDirection::Input,
        3,
        make_identity(
            0x1234,
            0x5678,
            Some("SN-001"),
            Some("os-uid-1"),
            Some("2-1.4"),
        ),
    )?;
    let recon = registry.on_endpoint_connected(ep2)?;
    assert_eq!(recon.rebound_aliases, vec!["main_keys".to_string()]);
    let entry = registry
        .get_alias("main_keys")
        .ok_or_else(|| HotplugBindError::AliasNotFound {
            alias: "main_keys".to_string(),
        })?;
    assert_eq!(entry.state, BindingState::Active);
    assert_eq!(entry.active_endpoint_id.as_deref(), Some("ep-2"));
    assert_eq!(entry.reconnect_count, 1);
    assert_eq!(entry.disconnect_count, 1);
    Ok(())
}

#[test]
fn ambiguous_identical_devices_enter_pending_confirmation() -> Result<(), HotplugBindError> {
    let mut registry = MidiHotplugAliasRegistry::new(RebindConfig::default())?;
    let ep_a = make_endpoint(
        "ep-a",
        "KeyMaster 61 MIDI",
        PortDirection::Input,
        0,
        make_identity(0x2000, 0x0010, None, None, None),
    )?;
    registry.on_endpoint_connected(ep_a)?;
    registry.register_alias_from_endpoint(
        "pad_bank",
        "打击垫控制器",
        "ep-a",
        Some(ReconnectPolicy::AutoRebindStrong),
        true,
        BTreeSet::new(),
    )?;
    registry.on_endpoint_disconnected("ep-a")?;

    let ep_b = make_endpoint(
        "ep-b",
        "KeyMaster 61 MIDI",
        PortDirection::Input,
        0,
        make_identity(0x2000, 0x0010, None, None, None),
    )?;
    let ep_c = make_endpoint(
        "ep-c",
        "KeyMaster 61 MIDI",
        PortDirection::Input,
        0,
        make_identity(0x2000, 0x0010, None, None, None),
    )?;
    let mut cfg = RebindConfig::default();
    cfg.ambiguity_margin = 100;
    let mut reg2 = MidiHotplugAliasRegistry::new(cfg)?;
    reg2.on_endpoint_connected(ep_b)?;
    reg2.on_endpoint_connected(ep_c)?;
    let snap = registry.export_snapshot();
    let report = reg2.restore_snapshot(&snap)?;
    assert_eq!(report.pending_aliases, vec!["pad_bank".to_string()]);
    assert_eq!(
        reg2.get_alias("pad_bank").map(|e| e.state),
        Some(BindingState::PendingConfirm)
    );

    let confirmed = reg2.confirm_pending_rebind("pad_bank", "ep-c")?;
    assert_eq!(confirmed.state, BindingState::Active);
    assert_eq!(confirmed.active_endpoint_id.as_deref(), Some("ep-c"));
    Ok(())
}

#[test]
fn conflict_strategy_marks_conflict_and_allows_explicit_resolution() -> Result<(), HotplugBindError>
{
    let mut cfg = RebindConfig::default();
    cfg.conflict_strategy = ConflictStrategy::MarkConflict;
    let mut registry = MidiHotplugAliasRegistry::new(cfg)?;
    let ep1 = make_endpoint(
        "ep-1",
        "KeyMaster 61 In",
        PortDirection::Input,
        0,
        make_identity(0x1111, 0x2222, Some("S1"), Some("uid-same"), Some("1-1")),
    )?;
    registry.on_endpoint_connected(ep1)?;
    registry.register_alias_from_endpoint(
        "synth_in",
        "合成器输入",
        "ep-1",
        None,
        false,
        BTreeSet::new(),
    )?;

    let ep2 = make_endpoint(
        "ep-2",
        "KeyMaster 61 In",
        PortDirection::Input,
        1,
        make_identity(0x1111, 0x2222, Some("S1"), Some("uid-same"), Some("1-2")),
    )?;
    let report = registry.on_endpoint_connected(ep2)?;
    assert_eq!(report.conflict_aliases, vec!["synth_in".to_string()]);
    assert_eq!(
        registry.get_alias("synth_in").map(|e| e.state),
        Some(BindingState::Conflict)
    );

    let resolved = registry.resolve_conflict("synth_in", "ep-2")?;
    assert_eq!(resolved.state, BindingState::Active);
    assert_eq!(resolved.active_endpoint_id.as_deref(), Some("ep-2"));
    Ok(())
}

#[test]
fn snapshot_roundtrip_and_tamper_detection() -> Result<(), HotplugBindError> {
    let mut registry = MidiHotplugAliasRegistry::new(RebindConfig::default())?;
    let ep1 = make_endpoint(
        "ep-1",
        "Stage Piano Out",
        PortDirection::Output,
        0,
        make_identity(0x0582, 0x0123, Some("RL-99"), Some("uid-rl99"), Some("3-1")),
    )?;
    registry.on_endpoint_connected(ep1)?;
    registry.register_alias_from_endpoint(
        "stage_out",
        "舞台电钢输出",
        "ep-1",
        Some(ReconnectPolicy::AutoRebindExact),
        false,
        BTreeSet::new(),
    )?;

    let mut snap = registry.export_snapshot();
    snap.verify(1)?;

    let mut restored = MidiHotplugAliasRegistry::new(RebindConfig::default())?;
    let ep_new = make_endpoint(
        "ep-9",
        "Stage Piano Out Renamed",
        PortDirection::Output,
        2,
        make_identity(0x0582, 0x0123, Some("RL-99"), Some("uid-rl99"), Some("3-4")),
    )?;
    restored.on_endpoint_connected(ep_new)?;
    let report = restored.restore_snapshot(&snap)?;
    assert_eq!(report.rebound_aliases, vec!["stage_out".to_string()]);

    snap.checksum ^= 1;
    let err = restored.restore_snapshot(&snap);
    assert!(matches!(
        err,
        Err(HotplugBindError::ChecksumMismatch { .. })
    ));

    snap.checksum ^= 1;
    snap.schema_version = 99;
    let ver_err = restored.restore_snapshot(&snap);
    assert!(matches!(
        ver_err,
        Err(HotplugBindError::InvalidVersion {
            expected: 1,
            actual: 99
        })
    ));
    Ok(())
}

#[test]
fn locked_alias_blocks_remove_and_auto_rebind() -> Result<(), HotplugBindError> {
    let mut registry = MidiHotplugAliasRegistry::new(RebindConfig::default())?;
    let ep1 = make_endpoint(
        "ep-1",
        "Fader Bank",
        PortDirection::Bidirectional,
        0,
        make_identity(0x3000, 0x4000, Some("FB-1"), Some("uid-fb1"), None),
    )?;
    registry.on_endpoint_connected(ep1)?;
    registry.register_alias_from_endpoint(
        "faders",
        "推子控台",
        "ep-1",
        None,
        false,
        BTreeSet::new(),
    )?;
    registry.set_alias_locked("faders", true)?;

    let remove_err = registry.remove_alias("faders");
    assert!(matches!(
        remove_err,
        Err(HotplugBindError::PortLocked { .. })
    ));

    registry.on_endpoint_disconnected("ep-1")?;
    let ep2 = make_endpoint(
        "ep-2",
        "Fader Bank",
        PortDirection::Bidirectional,
        0,
        make_identity(0x3000, 0x4000, Some("FB-1"), Some("uid-fb1"), None),
    )?;
    let report = registry.on_endpoint_connected(ep2)?;
    assert!(report.rebound_aliases.is_empty());
    assert_eq!(
        registry.get_alias("faders").map(|e| e.state),
        Some(BindingState::Disconnected)
    );
    Ok(())
}

#[test]
fn direction_mismatch_and_chinese_error_messages() -> Result<(), HotplugBindError> {
    let mut registry = MidiHotplugAliasRegistry::new(RebindConfig::default())?;
    let ep_in = make_endpoint(
        "ep-in",
        "Controller In",
        PortDirection::Input,
        0,
        make_identity(0x0101, 0x0202, None, None, None),
    )?;
    let ep_out = make_endpoint(
        "ep-out",
        "Controller Out",
        PortDirection::Output,
        0,
        make_identity(0x0101, 0x0202, None, None, None),
    )?;
    registry.on_endpoint_connected(ep_in)?;
    registry.on_endpoint_connected(ep_out)?;
    registry.register_alias_from_endpoint(
        "ctrl_in",
        "控制器输入",
        "ep-in",
        None,
        false,
        BTreeSet::new(),
    )?;

    let err = registry.bind_endpoint_manually("ctrl_in", "ep-out");
    assert!(matches!(
        err,
        Err(HotplugBindError::DirectionMismatch {
            expected: PortDirection::Input,
            actual: PortDirection::Output,
            ..
        })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("方向不匹配"));
    }

    let bad_alias = validate_alias_name("invalid alias");
    assert!(matches!(
        bad_alias,
        Err(HotplugBindError::InvalidAlias { .. })
    ));
    assert_eq!(normalize_text("  USB--MIDI  Port_1 "), "usb midi port 1");
    Ok(())
}

#[test]
fn rename_port_index_update_and_health_summary() -> Result<(), HotplugBindError> {
    let mut registry = MidiHotplugAliasRegistry::new(RebindConfig::default())?;
    let ep1 = make_endpoint(
        "ep-1",
        "Synth One",
        PortDirection::Output,
        0,
        make_identity(0x5555, 0x6666, Some("SO-1"), None, Some("1-3")),
    )?;
    registry.on_endpoint_connected(ep1)?;
    registry.register_alias_from_endpoint(
        "lead_out",
        "主音合成器输出",
        "ep-1",
        None,
        false,
        BTreeSet::new(),
    )?;

    registry.on_endpoint_renamed("ep-1", "Synth One Studio")?;
    registry.on_endpoint_port_index_changed("ep-1", 4)?;
    let entry = registry
        .get_alias("lead_out")
        .ok_or_else(|| HotplugBindError::AliasNotFound {
            alias: "lead_out".to_string(),
        })?;
    assert_eq!(entry.bound_display_name, "Synth One Studio");
    assert_eq!(entry.bound_port_index, 4);

    let summary = registry.health_summary();
    assert_eq!(summary.total_aliases, 1);
    assert_eq!(summary.active_aliases, 1);
    assert_eq!(summary.health_bps, 10000);
    assert!(summary.render_summary_zh().contains("健康度 10000 bps"));

    registry.set_alias_suspended("lead_out", true)?;
    assert_eq!(
        registry.get_alias("lead_out").map(|e| e.state),
        Some(BindingState::Suspended)
    );
    registry.set_alias_disabled("lead_out", true)?;
    assert_eq!(
        registry.get_alias("lead_out").map(|e| e.state),
        Some(BindingState::Disabled)
    );
    Ok(())
}

#[test]
fn config_validation_and_strict_manual_policy() -> Result<(), HotplugBindError> {
    let mut bad_cfg = RebindConfig::default();
    bad_cfg.min_prompt_score = 900;
    bad_cfg.min_auto_rebind_score = 800;
    assert!(matches!(
        MidiHotplugAliasRegistry::new(bad_cfg),
        Err(HotplugBindError::InvalidConfig { .. })
    ));

    let mut registry = MidiHotplugAliasRegistry::new(RebindConfig::default())?;
    let ep1 = make_endpoint(
        "ep-1",
        "Drum Pad",
        PortDirection::Input,
        0,
        make_identity(0x9000, 0x9001, Some("DP-1"), Some("uid-dp1"), None),
    )?;
    registry.on_endpoint_connected(ep1)?;
    registry.register_alias_from_endpoint(
        "drums",
        "鼓垫",
        "ep-1",
        Some(ReconnectPolicy::StrictManualOnly),
        false,
        BTreeSet::new(),
    )?;
    registry.on_endpoint_disconnected("ep-1")?;
    let ep2 = make_endpoint(
        "ep-2",
        "Drum Pad",
        PortDirection::Input,
        0,
        make_identity(0x9000, 0x9001, Some("DP-1"), Some("uid-dp1"), None),
    )?;
    let report = registry.on_endpoint_connected(ep2)?;
    assert!(report.rebound_aliases.is_empty());
    assert_eq!(
        registry.get_alias("drums").map(|e| e.state),
        Some(BindingState::Disconnected)
    );
    registry.set_alias_policy("drums", ReconnectPolicy::AutoRebindExact)?;
    let after = registry.reconcile_all();
    assert_eq!(after.rebound_aliases, vec!["drums".to_string()]);
    Ok(())
}
