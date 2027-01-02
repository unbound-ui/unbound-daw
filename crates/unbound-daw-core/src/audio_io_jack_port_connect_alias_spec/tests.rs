use super::*;

#[test]
fn register_valid_ports_and_check_counts() {
    let mut spec = JackPortConnectAliasSpec::with_standard_limits();
    let src = JackPortDescriptor::new(
        "unbound_daw",
        "track_1_in",
        JackPortDirection::Input,
        JackPortType::Audio,
    )
    .with_aliases(["main_in_l", "daw_in_1"]);
    let dst = JackPortDescriptor::new(
        "system",
        "playback_1",
        JackPortDirection::Output,
        JackPortType::Audio,
    )
    .with_aliases(["monitor_l"]);

    assert_eq!(
        spec.register_port(src),
        Ok("unbound_daw:track_1_in".to_string())
    );
    assert_eq!(spec.register_port(dst), Ok("system:playback_1".to_string()));
    assert_eq!(spec.port_count(), 2);
    assert_eq!(spec.alias_count(), 3);
    assert_eq!(
        spec.resolve_port_name("main_in_l"),
        Some("unbound_daw:track_1_in")
    );
    assert_eq!(
        spec.resolve_port_name("monitor_l"),
        Some("system:playback_1")
    );
}

#[test]
fn reject_invalid_port_name_lengths_and_chars() {
    let mut spec = JackPortConnectAliasSpec::with_standard_limits();

    let empty_client =
        JackPortDescriptor::new("   ", "in_1", JackPortDirection::Input, JackPortType::Audio);
    assert_eq!(
        spec.register_port(empty_client),
        Err(JackPortSpecError::EmptyClientName)
    );

    let colon_client = JackPortDescriptor::new(
        "bad:client",
        "in_1",
        JackPortDirection::Input,
        JackPortType::Audio,
    );
    assert!(matches!(
        spec.register_port(colon_client),
        Err(JackPortSpecError::InvalidClientNameChar { ch: ':', .. })
    ));

    let long_client_name = "c".repeat(65);
    let long_client = JackPortDescriptor::new(
        long_client_name,
        "in_1",
        JackPortDirection::Input,
        JackPortType::Audio,
    );
    assert!(matches!(
        spec.register_port(long_client),
        Err(JackPortSpecError::ClientNameTooLong {
            len: 65,
            max: 64,
            ..
        })
    ));

    let long_short_name = "p".repeat(257);
    let long_short = JackPortDescriptor::new(
        "daw",
        long_short_name,
        JackPortDirection::Input,
        JackPortType::Audio,
    );
    assert!(matches!(
        spec.register_port(long_short),
        Err(JackPortSpecError::PortShortNameTooLong {
            len: 257,
            max: 256,
            ..
        })
    ));

    let exact_limits = JackPortLimits {
        max_client_name_bytes: 10,
        max_port_short_name_bytes: 10,
        max_full_name_bytes: 15,
        max_alias_bytes: 12,
        max_aliases_per_port: 2,
        max_ports: 8,
        max_edges: 8,
    };
    let mut strict = match JackPortConnectAliasSpec::new(exact_limits) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let full_overflow = JackPortDescriptor::new(
        "client123",
        "port123",
        JackPortDirection::Input,
        JackPortType::Audio,
    );
    assert!(matches!(
        strict.register_port(full_overflow),
        Err(JackPortSpecError::FullPortNameTooLong {
            len: 17,
            max: 15,
            ..
        })
    ));
}

#[test]
fn enforce_alias_uniqueness_and_limit() {
    let mut spec = JackPortConnectAliasSpec::with_standard_limits();

    let too_many =
        JackPortDescriptor::new("daw", "in_1", JackPortDirection::Input, JackPortType::Audio)
            .with_aliases(["a1", "a2", "a3"]);
    assert!(matches!(
        spec.register_port(too_many),
        Err(JackPortSpecError::TooManyAliases {
            count: 3,
            max: 2,
            ..
        })
    ));

    let dup_in_port =
        JackPortDescriptor::new("daw", "in_1", JackPortDirection::Input, JackPortType::Audio)
            .with_aliases(["same_alias", "same_alias"]);
    assert!(matches!(
        spec.register_port(dup_in_port),
        Err(JackPortSpecError::DuplicateAliasInPort { .. })
    ));

    let p1 = JackPortDescriptor::new("daw", "in_1", JackPortDirection::Input, JackPortType::Audio)
        .with_aliases(["shared_alias"]);
    assert!(spec.register_port(p1).is_ok());

    let p2 = JackPortDescriptor::new(
        "daw",
        "out_1",
        JackPortDirection::Output,
        JackPortType::Audio,
    )
    .with_aliases(["shared_alias"]);
    assert!(matches!(
        spec.register_port(p2),
        Err(JackPortSpecError::DuplicateAliasGlobal { .. })
    ));

    let collide = JackPortDescriptor::new(
        "daw",
        "out_2",
        JackPortDirection::Output,
        JackPortType::Audio,
    )
    .with_aliases(["daw:in_1"]);
    assert!(matches!(
        spec.register_port(collide),
        Err(JackPortSpecError::AliasCollidesWithPortName { .. })
    ));

    assert!(spec.add_alias("daw:in_1", "backup_alias").is_ok());
    assert!(matches!(
        spec.add_alias("daw:in_1", "third_alias"),
        Err(JackPortSpecError::TooManyAliases {
            count: 3,
            max: 2,
            ..
        })
    ));
}

#[test]
fn enforce_direction_in_to_out_and_port_type() {
    let mut spec = JackPortConnectAliasSpec::with_standard_limits();
    assert!(
        spec.register_port(JackPortDescriptor::new(
            "daw",
            "in_a",
            JackPortDirection::Input,
            JackPortType::Audio,
        ))
        .is_ok()
    );
    assert!(
        spec.register_port(JackPortDescriptor::new(
            "daw",
            "in_b",
            JackPortDirection::Input,
            JackPortType::Audio,
        ))
        .is_ok()
    );
    assert!(
        spec.register_port(JackPortDescriptor::new(
            "sys",
            "out_audio",
            JackPortDirection::Output,
            JackPortType::Audio,
        ))
        .is_ok()
    );
    assert!(
        spec.register_port(JackPortDescriptor::new(
            "sys",
            "out_midi",
            JackPortDirection::Output,
            JackPortType::Midi,
        ))
        .is_ok()
    );

    assert!(matches!(
        spec.connect_idempotent("sys:out_audio", "daw:in_a"),
        Err(JackPortSpecError::DirectionMismatch {
            source_dir: JackPortDirection::Output,
            target_dir: JackPortDirection::Input,
            ..
        })
    ));
    assert!(matches!(
        spec.connect_idempotent("daw:in_a", "daw:in_b"),
        Err(JackPortSpecError::DirectionMismatch {
            source_dir: JackPortDirection::Input,
            target_dir: JackPortDirection::Input,
            ..
        })
    ));
    assert!(matches!(
        spec.connect_idempotent("daw:in_a", "daw:in_a"),
        Err(JackPortSpecError::SelfConnection { .. })
    ));
    assert!(matches!(
        spec.connect_idempotent("daw:in_a", "sys:out_midi"),
        Err(JackPortSpecError::PortTypeMismatch {
            source_type: JackPortType::Audio,
            target_type: JackPortType::Midi,
            ..
        })
    ));
    assert_eq!(
        spec.connect_idempotent("daw:in_a", "sys:out_audio"),
        Ok(JackEdgeOpOutcome::Applied)
    );
}

#[test]
fn connect_and_disconnect_are_idempotent_across_aliases_and_batches() {
    let mut spec = JackPortConnectAliasSpec::with_standard_limits();
    assert!(
        spec.register_port(
            JackPortDescriptor::new("daw", "in_1", JackPortDirection::Input, JackPortType::Audio,)
                .with_aliases(["in_alias"])
        )
        .is_ok()
    );
    assert!(
        spec.register_port(
            JackPortDescriptor::new(
                "sys",
                "out_1",
                JackPortDirection::Output,
                JackPortType::Audio,
            )
            .with_aliases(["out_alias"])
        )
        .is_ok()
    );

    assert_eq!(
        spec.connect_idempotent("daw:in_1", "sys:out_1"),
        Ok(JackEdgeOpOutcome::Applied)
    );
    let snap_first = spec.validate_graph();
    assert!(snap_first.is_ok());

    assert_eq!(
        spec.connect_idempotent("in_alias", "out_alias"),
        Ok(JackEdgeOpOutcome::AlreadyConnected)
    );
    assert_eq!(spec.edge_count(), 1);
    assert!(spec.is_connected("in_alias", "sys:out_1"));

    let batch = vec![
        JackPortEdge::new("daw:in_1", "sys:out_1"),
        JackPortEdge::new("in_alias", "out_alias"),
    ];
    assert_eq!(
        spec.apply_connections_idempotent(&batch),
        Ok(JackBatchReport {
            applied: 0,
            already_connected: 2,
            total_edges: 1,
        })
    );
    assert_eq!(spec.validate_graph(), snap_first);

    assert_eq!(
        spec.disconnect_idempotent("in_alias", "out_alias"),
        Ok(JackEdgeOpOutcome::Applied)
    );
    assert_eq!(
        spec.disconnect_idempotent("daw:in_1", "sys:out_1"),
        Ok(JackEdgeOpOutcome::NotConnected)
    );
    assert_eq!(spec.edge_count(), 0);
}

#[test]
fn invalid_limits_and_chinese_error_messages() {
    let bad = JackPortLimits {
        max_client_name_bytes: 0,
        ..JackPortLimits::standard()
    };
    let err = JackPortConnectAliasSpec::new(bad);
    assert!(err.is_err());
    if let Err(detail) = err {
        let msg = detail.to_string();
        assert!(msg.contains("客户端名称最大字节数"));
    }
}

#[test]
fn batch_apply_is_atomic_on_error() {
    let mut spec = JackPortConnectAliasSpec::with_standard_limits();
    assert!(
        spec.register_port(JackPortDescriptor::new(
            "daw",
            "in_1",
            JackPortDirection::Input,
            JackPortType::Audio,
        ))
        .is_ok()
    );
    assert!(
        spec.register_port(JackPortDescriptor::new(
            "sys",
            "out_1",
            JackPortDirection::Output,
            JackPortType::Audio,
        ))
        .is_ok()
    );

    let batch = vec![
        JackPortEdge::new("daw:in_1", "sys:out_1"),
        JackPortEdge::new("daw:in_1", "missing:port"),
    ];
    assert!(matches!(
        spec.apply_connections_idempotent(&batch),
        Err(JackPortSpecError::UnknownPort { .. })
    ));
    assert_eq!(spec.edge_count(), 0);
}
