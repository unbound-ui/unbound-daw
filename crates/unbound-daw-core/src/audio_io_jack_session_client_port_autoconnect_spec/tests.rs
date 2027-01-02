use super::{
    AliasMatchMode, AutoConnectMode, AutoconnectConfig, JackAutoconnectError, JackConnectionEdge,
    JackPortDescriptor, JackPortDirection, JackPortFlags, JackPortKind,
    JackSessionRecoveryController, JackSessionState, MatchSource, PhysicalPairRule, RecoveryAction,
    jack_port_autoconnect_graph, normalize_alias, parse_full_port_name, validate_connection_pair,
};

fn default_config() -> AutoconnectConfig {
    AutoconnectConfig {
        client_name: "unbound-daw".to_string(),
        mode: AutoConnectMode::PreferSavedThenPhysical,
        alias_match_priority: vec![
            AliasMatchMode::ExactFullName,
            AliasMatchMode::ExactAlias,
            AliasMatchMode::NormalizedAlias,
            AliasMatchMode::PrefixOrChannel,
        ],
        allow_non_physical_fallback: false,
        max_connections: 32,
        reconnect_max_retries: 3,
        reconnect_base_backoff_ms: 100,
        reconnect_max_backoff_ms: 500,
    }
}

fn make_port(
    client: &str,
    port: &str,
    direction: JackPortDirection,
    kind: JackPortKind,
    is_physical: bool,
    aliases: &[&str],
    channel_index: Option<u16>,
) -> JackPortDescriptor {
    JackPortDescriptor {
        client_name: client.to_string(),
        port_name: port.to_string(),
        direction,
        kind,
        flags: JackPortFlags {
            is_physical,
            can_monitor: false,
            is_terminal: is_physical,
        },
        aliases: aliases.iter().map(|s| (*s).to_string()).collect(),
        channel_index,
    }
}

#[test]
fn parse_and_validate_port_names() {
    assert_eq!(
        parse_full_port_name("system:playback_1"),
        Ok(("system", "playback_1"))
    );
    assert!(matches!(
        parse_full_port_name("invalid_no_colon"),
        Err(JackAutoconnectError::InvalidFullPortName(_))
    ));
    assert!(matches!(
        parse_full_port_name(":playback_1"),
        Err(JackAutoconnectError::InvalidFullPortName(_))
    ));
    assert_eq!(normalize_alias("Scarlett_2i2 - Out 1"), "scarlett2i2out1");
}

#[test]
fn validation_rejects_mismatched_direction_type_and_self_loop() {
    let out_audio = make_port(
        "unbound-daw",
        "out_1",
        JackPortDirection::Output,
        JackPortKind::AudioFloat32,
        false,
        &[],
        Some(0),
    );
    let out_other = make_port(
        "system",
        "capture_1",
        JackPortDirection::Output,
        JackPortKind::AudioFloat32,
        true,
        &[],
        Some(0),
    );
    let in_midi = make_port(
        "system",
        "midi_playback_1",
        JackPortDirection::Input,
        JackPortKind::MidiRaw,
        true,
        &[],
        Some(0),
    );

    let self_err = validate_connection_pair(&out_audio, &out_audio);
    assert!(matches!(
        self_err,
        Err(JackAutoconnectError::SelfConnectionForbidden(_))
    ));
    if let Err(err) = self_err {
        assert!(err.to_string().contains("禁止端口自连接"));
    }

    let dir_err = validate_connection_pair(&out_audio, &out_other);
    assert!(matches!(
        dir_err,
        Err(JackAutoconnectError::DirectionMismatch { .. })
    ));

    let type_err = validate_connection_pair(&out_audio, &in_midi);
    assert!(matches!(
        type_err,
        Err(JackAutoconnectError::PortTypeMismatch { .. })
    ));
}

#[test]
fn autoconnect_by_physical_channel_order_and_rules() {
    let ports = vec![
        make_port(
            "unbound-daw",
            "master_l",
            JackPortDirection::Output,
            JackPortKind::AudioFloat32,
            false,
            &[],
            Some(0),
        ),
        make_port(
            "unbound-daw",
            "master_r",
            JackPortDirection::Output,
            JackPortKind::AudioFloat32,
            false,
            &[],
            Some(1),
        ),
        make_port(
            "system",
            "playback_1",
            JackPortDirection::Input,
            JackPortKind::AudioFloat32,
            true,
            &["main_monitor_left"],
            Some(0),
        ),
        make_port(
            "system",
            "playback_2",
            JackPortDirection::Input,
            JackPortKind::AudioFloat32,
            true,
            &["main_monitor_right"],
            Some(1),
        ),
    ];

    let rules = vec![PhysicalPairRule {
        client_port_pattern: "master_*".to_string(),
        direction: JackPortDirection::Output,
        kind: JackPortKind::AudioFloat32,
        preferred_target_aliases: vec!["main_monitor_left".to_string()],
        fallback_to_physical_order: true,
    }];

    let config = AutoconnectConfig {
        mode: AutoConnectMode::PhysicalOnly,
        ..default_config()
    };

    let plan = jack_port_autoconnect_graph(&config, &ports, &rules, None);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.connections.len(), 2);
        assert_eq!(plan.conflict_count, 0);
        assert_eq!(plan.connections[0].source, "unbound-daw:master_l");
        assert_eq!(plan.connections[0].target, "system:playback_1");
        assert_eq!(
            plan.connections[0].match_source,
            MatchSource::RulePreferredAlias
        );
        assert_eq!(plan.connections[1].source, "unbound-daw:master_r");
        assert_eq!(plan.connections[1].target, "system:playback_1");
    }
}

#[test]
fn reconnect_recovery_remaps_renamed_port_via_normalized_alias() {
    let initial_ports = vec![
        make_port(
            "unbound-daw",
            "out_l",
            JackPortDirection::Output,
            JackPortKind::AudioFloat32,
            false,
            &["daw_main_l"],
            Some(0),
        ),
        make_port(
            "system",
            "playback_1",
            JackPortDirection::Input,
            JackPortKind::AudioFloat32,
            true,
            &["usb_dac_main_l"],
            Some(0),
        ),
    ];
    let initial_edges = vec![JackConnectionEdge::new(
        "unbound-daw:out_l",
        "system:playback_1",
    )];

    let controller_res = JackSessionRecoveryController::new(default_config());
    assert!(controller_res.is_ok());
    if let Ok(mut controller) = controller_res {
        let snap_res = controller.snapshot_topology(1, &initial_ports, &initial_edges);
        assert!(snap_res.is_ok());
        if let Ok(snap) = snap_res {
            assert_ne!(snap.fingerprint_fnv1a64(), 0);
        }

        let shutdown_action = controller.on_server_shutdown();
        assert_eq!(
            shutdown_action,
            RecoveryAction::CaptureSnapshotAndWait { backoff_ms: 100 }
        );
        assert_eq!(controller.state(), &JackSessionState::Disconnected);

        let r1 = controller.next_retry();
        assert_eq!(
            r1,
            RecoveryAction::RetryReconnect {
                attempt: 1,
                backoff_ms: 100
            }
        );
        let r2 = controller.next_retry();
        assert_eq!(
            r2,
            RecoveryAction::RetryReconnect {
                attempt: 2,
                backoff_ms: 200
            }
        );

        let restarted_ports = vec![
            make_port(
                "unbound-daw",
                "out_l",
                JackPortDirection::Output,
                JackPortKind::AudioFloat32,
                false,
                &["daw_main_l"],
                Some(0),
            ),
            make_port(
                "pipewire",
                "hw_out_0",
                JackPortDirection::Input,
                JackPortKind::AudioFloat32,
                true,
                &["USB-DAC Main L"],
                Some(0),
            ),
        ];

        let report_res = controller.on_server_restarted(&restarted_ports, &[]);
        assert!(report_res.is_ok());
        if let Ok(report) = report_res {
            assert_eq!(report.state, JackSessionState::Restored);
            assert_eq!(report.recovery_ratio_permille, 1000);
            assert_eq!(report.restored_edges.len(), 1);
            assert_eq!(report.restored_edges[0].target, "pipewire:hw_out_0");
            assert_eq!(
                report.remapped_by_alias.get("system:playback_1"),
                Some(&"pipewire:hw_out_0".to_string())
            );
        }
    }
}

#[test]
fn reconnect_retry_exhaustion_aborts_cleanly() {
    let config = AutoconnectConfig {
        reconnect_max_retries: 2,
        reconnect_base_backoff_ms: 50,
        reconnect_max_backoff_ms: 150,
        ..default_config()
    };
    let controller_res = JackSessionRecoveryController::new(config);
    assert!(controller_res.is_ok());
    if let Ok(mut controller) = controller_res {
        let _ = controller.on_server_shutdown();
        let _ = controller.next_retry();
        let _ = controller.next_retry();
        let abort = controller.next_retry();
        assert!(matches!(abort, RecoveryAction::AbortRecovery { .. }));
        assert_eq!(controller.state(), &JackSessionState::Failed);
    }
}

#[test]
fn disabled_mode_and_invalid_config_handling() {
    let mut cfg = default_config();
    cfg.mode = AutoConnectMode::Disabled;
    let plan = jack_port_autoconnect_graph(&cfg, &[], &[], None);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert!(plan.connections.is_empty());
        assert_eq!(plan.conflict_count, 0);
    }

    let bad_cfg = AutoconnectConfig {
        reconnect_max_backoff_ms: 50,
        reconnect_base_backoff_ms: 100,
        ..default_config()
    };
    let err = JackSessionRecoveryController::new(bad_cfg);
    assert!(matches!(
        err,
        Err(JackAutoconnectError::InvalidReconnectPolicy(_))
    ));
}
