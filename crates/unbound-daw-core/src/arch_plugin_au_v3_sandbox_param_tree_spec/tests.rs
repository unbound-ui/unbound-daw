use super::*;

fn build_sample_tree() -> Result<AuParameterTree, AuParamTreeError> {
    let mut tree = AuParameterTree::new("com.unbound.daw.eq", AuParamTreePolicy::default())?;
    tree.add_group("", "master", "主通道")?;
    tree.add_group("master", "eq", "均衡器")?;
    tree.add_parameter(
        "master.eq",
        AuParamDefinition::new(
            0x0001_0000_0000_0001,
            "cutoff_hz",
            "截止频率",
            AuParamUnit::Hertz,
            20.0,
            20_000.0,
            1_000.0,
        ),
    )?;
    tree.add_parameter(
        "master.eq",
        AuParamDefinition::new(
            0x0001_0000_0000_0002,
            "gain_db",
            "增益",
            AuParamUnit::Decibels,
            -24.0,
            12.0,
            0.0,
        ),
    )?;
    tree.add_parameter(
        "master",
        AuParamDefinition::new(
            0x0001_0000_0000_0003,
            "mix_pct",
            "干湿比",
            AuParamUnit::Percent,
            0.0,
            100.0,
            50.0,
        ),
    )?;
    tree.add_parameter(
        "master",
        AuParamDefinition::new(
            0x0001_0000_0000_0004,
            "filter_mode",
            "滤波模式",
            AuParamUnit::Indexed,
            0.0,
            2.0,
            0.0,
        )
        .with_value_labels(vec![
            "低通".to_string(),
            "带通".to_string(),
            "高通".to_string(),
        ]),
    )?;
    tree.add_parameter(
        "master",
        AuParamDefinition::new(
            0x0001_0000_0000_0005,
            "bypass",
            "旁通开关",
            AuParamUnit::Boolean,
            0.0,
            1.0,
            0.0,
        ),
    )?;
    Ok(tree)
}

#[test]
fn tree_resolves_key_path_and_address_bidirectionally() -> Result<(), AuParamTreeError> {
    let tree = build_sample_tree()?;
    assert_eq!(tree.group_count(), 2);
    assert_eq!(tree.param_count(), 5);
    assert_eq!(tree.total_nodes(), 7);
    let by_path = tree.resolve_by_key_path("master.eq.cutoff_hz")?;
    let by_addr = tree.resolve_by_address(0x0001_0000_0000_0001)?;
    assert_eq!(by_path, by_addr);
    assert_eq!(by_path.depth, 3);
    assert_eq!(
        tree.key_path_for_address(0x0001_0000_0000_0002),
        Some("master.eq.gain_db")
    );
    let eq_params = tree.list_subtree_parameters("master.eq")?;
    assert_eq!(eq_params.len(), 2);
    assert_eq!(tree.group_display_name("master.eq"), Some("均衡器"));
    Ok(())
}

#[test]
fn tree_rejects_duplicate_address_and_sibling_identifier() -> Result<(), AuParamTreeError> {
    let mut tree = build_sample_tree()?;
    let dup_addr = tree.add_parameter(
        "master",
        AuParamDefinition::new(
            0x0001_0000_0000_0001,
            "other_gain",
            "额外增益",
            AuParamUnit::Decibels,
            -12.0,
            12.0,
            0.0,
        ),
    );
    assert!(matches!(
        dup_addr,
        Err(AuParamTreeError::DuplicateAddress(_))
    ));
    let dup_sibling = tree.add_group("master", "eq", "重复分组");
    assert!(matches!(
        dup_sibling,
        Err(AuParamTreeError::DuplicateSiblingIdentifier(_))
    ));
    Ok(())
}

#[test]
fn tree_enforces_depth_limit() -> Result<(), AuParamTreeError> {
    let policy = AuParamTreePolicy {
        max_depth: 2,
        ..AuParamTreePolicy::default()
    };
    let mut tree = AuParameterTree::new("com.unbound.daw.depth", policy)?;
    tree.add_group("", "a", "第一层")?;
    tree.add_group("a", "b", "第二层")?;
    let too_deep_group = tree.add_group("a.b", "c", "第三层");
    assert!(matches!(
        too_deep_group,
        Err(AuParamTreeError::DepthLimitExceeded { depth: 3, limit: 2 })
    ));
    let too_deep_param = tree.add_parameter(
        "a.b",
        AuParamDefinition::new(1, "gain", "增益", AuParamUnit::Decibels, -12.0, 12.0, 0.0),
    );
    assert!(matches!(
        too_deep_param,
        Err(AuParamTreeError::DepthLimitExceeded { depth: 3, limit: 2 })
    ));
    Ok(())
}

#[test]
fn unit_domain_validation_covers_all_five_units() -> Result<(), AuParamTreeError> {
    let tree = build_sample_tree()?;
    let policy = tree.policy();

    let hz = tree.resolve_by_key_path("master.eq.cutoff_hz")?;
    assert!(
        hz.definition
            .validate_value(&hz.key_path, 25_000.0, policy)
            .is_err()
    );
    assert!(
        hz.definition
            .validate_value(&hz.key_path, f32::NAN, policy)
            .is_err()
    );
    assert_eq!(hz.definition.clamp_value(&hz.key_path, 99_999.0)?, 20_000.0);

    let db = tree.resolve_by_key_path("master.eq.gain_db")?;
    assert!(
        db.definition
            .validate_value(&db.key_path, -30.0, policy)
            .is_err()
    );
    assert_eq!(
        db.definition.validate_value(&db.key_path, -6.5, policy)?,
        -6.5
    );

    let pct = tree.resolve_by_key_path("master.mix_pct")?;
    assert!(
        pct.definition
            .validate_value(&pct.key_path, 101.0, policy)
            .is_err()
    );
    assert_eq!(
        pct.definition.validate_value(&pct.key_path, 75.0, policy)?,
        75.0
    );

    let idx = tree.resolve_by_key_path("master.filter_mode")?;
    assert!(
        idx.definition
            .validate_value(&idx.key_path, 1.5, policy)
            .is_err()
    );
    assert_eq!(
        idx.definition.validate_value(&idx.key_path, 2.0, policy)?,
        2.0
    );
    assert_eq!(idx.definition.clamp_value(&idx.key_path, 1.8)?, 2.0);

    let flag = tree.resolve_by_key_path("master.bypass")?;
    assert!(
        flag.definition
            .validate_value(&flag.key_path, 0.5, policy)
            .is_err()
    );
    assert_eq!(
        flag.definition
            .validate_value(&flag.key_path, 1.0, policy)?,
        1.0
    );
    assert_eq!(flag.definition.clamp_value(&flag.key_path, 0.7)?, 1.0);

    Ok(())
}

#[test]
fn parameter_event_and_batch_round_trip() -> Result<(), AuParamTreeError> {
    let tree = build_sample_tree()?;
    let ev1 = AuParameterEvent::immediate(0x0001_0000_0000_0005, 0, 1.0);
    let ev2 = AuParameterEvent::ramp(0x0001_0000_0000_0001, 128, 64, 4_400.0);
    ev1.validate_against_tree(&tree)?;
    ev2.validate_against_tree(&tree)?;

    let wire = ev2.encode()?;
    let decoded = AuParameterEvent::decode(&wire)?;
    assert_eq!(decoded, ev2);

    let batch = encode_event_batch(&[ev1, ev2])?;
    let decoded_batch = decode_event_batch(&batch)?;
    assert_eq!(decoded_batch, vec![ev1, ev2]);

    let mut tampered = batch;
    let last = tampered.len() - 1;
    tampered[last] ^= 0x01;
    assert!(matches!(
        decode_event_batch(&tampered),
        Err(AuParamTreeError::ChecksumMismatch { .. })
    ));

    let bad_ramp = AuParameterEvent::ramp(0x0001_0000_0000_0001, 10, 0, 440.0);
    assert!(matches!(
        bad_ramp.encode(),
        Err(AuParamTreeError::InvalidEvent(_))
    ));
    Ok(())
}

#[test]
fn sandbox_disconnect_recovery_and_snapshot_replay() -> Result<(), AuParamTreeError> {
    let tree = build_sample_tree()?;
    let mut session = AuSandboxSession::new(tree);
    session.set_value("master.eq.cutoff_hz", 2_200.0)?;
    session.set_value("master.mix_pct", 80.0)?;

    let snapshot = session.capture_snapshot();
    let encoded_snap = snapshot.encode()?;
    let decoded_snap = AuFullStateSnapshot::decode(&encoded_snap)?;
    assert_eq!(decoded_snap, snapshot);

    session.begin_disconnect(AuSandboxDisconnectReason::XpcInterrupted)?;
    assert_eq!(
        session.connection_state(),
        AuSandboxConnectionState::Disconnected
    );

    session.apply_event(AuParameterEvent::ramp(0x0001_0000_0000_0002, 256, 32, -3.0))?;
    assert_eq!(session.pending_event_count(), 1);

    let attempt = session.begin_recovery()?;
    assert_eq!(attempt, 1);
    assert_eq!(
        session.connection_state(),
        AuSandboxConnectionState::Recovering
    );

    let report = session.replay_snapshot(&decoded_snap, true)?;
    assert_eq!(report.applied_param_count, 5);
    assert_eq!(report.replayed_event_count, 1);
    assert_eq!(report.attempt_count, 1);
    assert_eq!(
        session.connection_state(),
        AuSandboxConnectionState::Connected
    );
    assert_eq!(session.pending_event_count(), 0);
    assert_eq!(session.get_value("master.eq.cutoff_hz")?, 2_200.0);
    assert_eq!(session.get_value("master.eq.gain_db")?, -3.0);
    Ok(())
}

#[test]
fn snapshot_replay_is_atomic_and_exhaustion_faults_session() -> Result<(), AuParamTreeError> {
    let policy = AuParamTreePolicy {
        max_recovery_attempts: 1,
        ..AuParamTreePolicy::default()
    };
    let mut tree = AuParameterTree::new("com.unbound.daw.atomic", policy)?;
    tree.add_parameter(
        "",
        AuParamDefinition::new(10, "gain", "增益", AuParamUnit::Decibels, -12.0, 12.0, 0.0),
    )?;
    let mut session = AuSandboxSession::new(tree);
    session.set_value("gain", 3.0)?;
    let mut bad_snapshot = session.capture_snapshot();
    bad_snapshot.entries.insert("gain".to_string(), 99.0);
    bad_snapshot.checksum = AuFullStateSnapshot::compute_checksum(
        &bad_snapshot.component_id,
        bad_snapshot.snapshot_seq,
        bad_snapshot.sample_rate_hz,
        bad_snapshot.tree_digest,
        &bad_snapshot.entries,
    );

    session.begin_disconnect(AuSandboxDisconnectReason::HostTimeout)?;
    session.begin_recovery()?;
    let replay_err = session.replay_snapshot(&bad_snapshot, false);
    assert!(matches!(
        replay_err,
        Err(AuParamTreeError::ValueOutOfRange { .. })
    ));
    assert_eq!(session.get_value("gain")?, 3.0);

    session.begin_disconnect(AuSandboxDisconnectReason::XpcInvalidated)?;
    let exhausted = session.begin_recovery();
    assert!(matches!(
        exhausted,
        Err(AuParamTreeError::RecoveryExhausted {
            attempts: 2,
            limit: 1
        })
    ));
    assert_eq!(
        session.connection_state(),
        AuSandboxConnectionState::Faulted
    );
    Ok(())
}
