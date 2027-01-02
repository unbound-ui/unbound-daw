use super::*;

fn wr(
    path: &str,
    value: OscScalarValue,
    origin: UpdateOrigin,
    base_version: Option<u64>,
    client_timestamp_ms: u64,
    touch_active: bool,
) -> ParamWriteRequest {
    ParamWriteRequest {
        path: path.into(),
        value,
        origin,
        base_version,
        client_timestamp_ms,
        touch_active,
    }
}

fn param_meta(
    path: &str,
    tag: OscTypeTag,
    access: OscAccessMode,
    unit: OscParamUnit,
    clip_mode: OscClipMode,
    range: Option<OscRangeConstraint>,
    critical: bool,
    default_value: Option<OscScalarValue>,
) -> OscParamNodeMeta {
    OscParamNodeMeta {
        full_path: path.into(),
        type_tag: Some(tag),
        access,
        range,
        unit,
        clip_mode,
        critical,
        default_value,
    }
}

fn build_demo(policy: ConflictResolutionPolicy) -> OscQueryParamTreeSyncEngine {
    let host = OscHostInfo::standard_daw("Unbound-DAW 主机", "127.0.0.1", 9000, 9001);
    let throttle = OscThrottleConfig {
        min_emit_interval_ms: 20,
        max_burst_per_client: 16,
        float_deadband: 0.001,
        echo_window_ms: 100,
        max_pending_coalesced: 64,
    };
    let reconnect = ReconnectSnapshotConfig {
        max_subscriptions_per_client: 8,
        max_entries_per_chunk: 2,
        max_buffered_deltas_during_sync: 16,
        delta_journal_capacity: 8,
        heartbeat_timeout_ms: 500,
        touch_lease_ms: 300,
    };
    let mut engine = match OscQueryParamTreeSyncEngine::new(host, policy, throttle, reconnect) {
        Ok(e) => e,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            loop {}
        }
    };
    let specs = [
        param_meta(
            "/track/1/volume",
            OscTypeTag::Float32,
            OscAccessMode::ReadWrite,
            OscParamUnit::Decibel,
            OscClipMode::Both,
            Some(OscRangeConstraint::Numeric(
                Some(-60.0),
                Some(6.0),
                Some(0.1),
            )),
            false,
            Some(OscScalarValue::Float32(0.0)),
        ),
        param_meta(
            "/track/1/pan",
            OscTypeTag::Float32,
            OscAccessMode::ReadWrite,
            OscParamUnit::Pan,
            OscClipMode::Both,
            Some(OscRangeConstraint::Numeric(Some(-1.0), Some(1.0), None)),
            false,
            Some(OscScalarValue::Float32(0.0)),
        ),
        param_meta(
            "/track/1/mute",
            OscTypeTag::Bool,
            OscAccessMode::ReadWrite,
            OscParamUnit::Custom("bool".into()),
            OscClipMode::None,
            None,
            true,
            Some(OscScalarValue::Bool(false)),
        ),
        param_meta(
            "/track/1/auto_mode",
            OscTypeTag::String,
            OscAccessMode::ReadWrite,
            OscParamUnit::Custom("mode".into()),
            OscClipMode::None,
            Some(OscRangeConstraint::DiscreteValues(vec![
                "Off".into(),
                "Read".into(),
                "Touch".into(),
            ])),
            false,
            Some(OscScalarValue::Text("Read".into())),
        ),
        param_meta(
            "/track/1/meter_peak",
            OscTypeTag::Float32,
            OscAccessMode::ReadOnly,
            OscParamUnit::Decibel,
            OscClipMode::High,
            Some(OscRangeConstraint::Numeric(Some(-96.0), Some(12.0), None)),
            false,
            Some(OscScalarValue::Float32(-48.0)),
        ),
    ];
    for m in specs {
        assert!(engine.register_parameter(m, None, 10).is_ok());
    }
    engine
}

#[test]
fn test_path_validation() {
    assert!(validate_osc_path("/").is_ok());
    assert!(validate_osc_path("/track/1/volume").is_ok());
    assert!(matches!(
        validate_osc_path(""),
        Err(OscQuerySyncError::InvalidPath(_))
    ));
    assert!(matches!(
        validate_osc_path("track/1"),
        Err(OscQuerySyncError::InvalidPath(_))
    ));
    assert!(matches!(
        validate_osc_path("/track/1/"),
        Err(OscQuerySyncError::InvalidPath(_))
    ));
}

#[test]
fn test_oscquery_discovery_and_attributes() {
    let engine = build_demo(ConflictResolutionPolicy::DawAuthoritative);
    assert_eq!(engine.host_info.osc_port, 9000);
    assert!(matches!(
        engine.handle_discovery(&OscQueryDiscoveryRequest::HostInfo),
        Ok(OscQueryDiscoveryResponse::HostInfo(ref h)) if h.extensions.contains("LISTEN") && h.extensions.contains("CLIPMODE")
    ));
    assert!(matches!(
        engine.handle_discovery(&OscQueryDiscoveryRequest::Tree("/track/1".into())),
        Ok(OscQueryDiscoveryResponse::TreeSnapshot { ref nodes, .. }) if nodes.contains_key("/track/1/volume") && nodes.len() == 6
    ));
    assert!(matches!(
        engine.handle_discovery(&OscQueryDiscoveryRequest::Tree("/".into())),
        Ok(OscQueryDiscoveryResponse::TreeSnapshot { ref root_path, .. }) if root_path == "/"
    ));
    assert!(matches!(
        engine.handle_discovery(&OscQueryDiscoveryRequest::Attribute {
            path: "/track/1/volume".into(),
            attribute: OscQueryAttributeKind::Unit,
        }),
        Ok(OscQueryDiscoveryResponse::SingleAttribute { value: OscQueryAttributeValue::Text(ref u), .. }) if u == "dB"
    ));
    assert!(matches!(
        engine.handle_discovery(&OscQueryDiscoveryRequest::Attribute {
            path: "/track/1/volume".into(),
            attribute: OscQueryAttributeKind::Clipmode,
        }),
        Ok(OscQueryDiscoveryResponse::SingleAttribute { value: OscQueryAttributeValue::Text(ref c), .. }) if c == "both"
    ));
    assert!(matches!(
        engine.handle_discovery(&OscQueryDiscoveryRequest::Attribute {
            path: "/track/1".into(),
            attribute: OscQueryAttributeKind::Value,
        }),
        Err(OscQuerySyncError::NodeError(_))
    ));
}

#[test]
fn test_listen_ignore_subscriptions_and_limit() {
    let mut engine = build_demo(ConflictResolutionPolicy::DawAuthoritative);
    assert!(engine.connect_client("ipad_ctrl", 100).is_ok());
    assert!(
        engine
            .update_subscription("ipad_ctrl", "/track/1", SubscriptionOp::ListenPrefix)
            .is_ok()
    );
    assert!(
        engine
            .update_subscription(
                "ipad_ctrl",
                "/track/1/meter_peak",
                SubscriptionOp::IgnorePath
            )
            .is_ok()
    );
    assert!(engine.is_subscribed("ipad_ctrl", "/track/1/volume"));
    assert!(!engine.is_subscribed("ipad_ctrl", "/track/1/meter_peak"));
    assert!(
        engine
            .update_subscription(
                "ipad_ctrl",
                "/track/1/meter_peak",
                SubscriptionOp::ListenPath
            )
            .is_ok()
    );
    assert!(engine.is_subscribed("ipad_ctrl", "/track/1/meter_peak"));
    for i in 0..6 {
        assert!(
            engine
                .update_subscription(
                    "ipad_ctrl",
                    &format!("/extra/{i}"),
                    SubscriptionOp::ListenPath
                )
                .is_ok()
        );
    }
    assert!(matches!(
        engine.update_subscription("ipad_ctrl", "/extra/overflow", SubscriptionOp::ListenPath),
        Err(OscQuerySyncError::ClientError(_))
    ));
}

#[test]
fn test_throttling_coalescing_echo_deadband_and_critical() {
    let mut engine = build_demo(ConflictResolutionPolicy::DawAuthoritative);
    assert!(engine.connect_client("surface_a", 100).is_ok());
    assert!(engine.connect_client("surface_b", 100).is_ok());
    assert!(
        engine
            .update_subscription("surface_a", "/track/1", SubscriptionOp::ListenPrefix)
            .is_ok()
    );
    assert!(
        engine
            .update_subscription("surface_b", "/track/1", SubscriptionOp::ListenPrefix)
            .is_ok()
    );

    let r1 = engine.apply_write(
        wr(
            "/track/1/volume",
            OscScalarValue::Float32(-12.0),
            UpdateOrigin::RemoteClient("surface_a".into()),
            Some(1),
            100,
            false,
        ),
        100,
    );
    assert!(matches!(
        r1,
        Ok(ConflictArbitrationOutcome::Accepted { new_version: 2, .. })
    ));
    let f0 = engine.flush_outbound(100);
    assert_eq!(f0.len(), 1);
    assert_eq!(f0[0].target_client_id, "surface_b");

    for step in 1..=5 {
        let ts = 100 + (step as u64) * 3;
        let _ = engine.apply_write(
            wr(
                "/track/1/volume",
                OscScalarValue::Float32(-12.0 + step as f32),
                UpdateOrigin::LocalDaw,
                None,
                ts,
                false,
            ),
            ts,
        );
    }
    assert_eq!(engine.flush_outbound(115).len(), 1);
    let due = engine.flush_outbound(125);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].value, OscScalarValue::Float32(-7.0));
    assert!(due[0].coalesced_count >= 4);

    let _ = engine.apply_write(
        wr(
            "/track/1/pan",
            OscScalarValue::Float32(0.5),
            UpdateOrigin::LocalDaw,
            None,
            130,
            false,
        ),
        130,
    );
    let _ = engine.flush_outbound(130);
    let _ = engine.apply_write(
        wr(
            "/track/1/pan",
            OscScalarValue::Float32(0.5004),
            UpdateOrigin::LocalDaw,
            None,
            160,
            false,
        ),
        160,
    );
    assert_eq!(engine.flush_outbound(160).len(), 0);

    let _ = engine.apply_write(
        wr(
            "/track/1/mute",
            OscScalarValue::Bool(true),
            UpdateOrigin::LocalDaw,
            None,
            161,
            false,
        ),
        161,
    );
    let _ = engine.flush_outbound(161);
    let _ = engine.apply_write(
        wr(
            "/track/1/mute",
            OscScalarValue::Bool(false),
            UpdateOrigin::LocalDaw,
            None,
            162,
            false,
        ),
        162,
    );
    let crit = engine.flush_outbound(162);
    assert_eq!(crit.len(), 2);
    assert!(crit[0].critical);

    let diag = engine.diagnostics();
    assert!(diag.counters.echo_suppressed >= 1);
    assert!(diag.counters.deadband_dropped >= 1);
}

#[test]
fn test_version_conflict_arbitration_and_clip_guards() {
    let mut engine = build_demo(ConflictResolutionPolicy::OptimisticVersionRequired);
    assert!(engine.connect_client("c1", 100).is_ok());
    assert!(engine.connect_client("c2", 100).is_ok());

    let stale = engine.apply_write(
        wr(
            "/track/1/volume",
            OscScalarValue::Float32(-6.0),
            UpdateOrigin::RemoteClient("c1".into()),
            Some(99),
            110,
            false,
        ),
        110,
    );
    assert!(matches!(
        stale,
        Ok(ConflictArbitrationOutcome::RejectedStaleVersion {
            server_version: 1,
            ..
        })
    ));

    engine.set_policy(ConflictResolutionPolicy::TouchPriority);
    let clipped = engine.apply_write(
        wr(
            "/track/1/volume",
            OscScalarValue::Float32(25.0),
            UpdateOrigin::RemoteClient("c1".into()),
            Some(1),
            120,
            true,
        ),
        120,
    );
    assert!(matches!(
        clipped,
        Ok(ConflictArbitrationOutcome::Accepted { applied_value: OscScalarValue::Float32(v), clipped: true, .. }) if (v - 6.0).abs() < 0.001
    ));

    let blocked = engine.apply_write(
        wr(
            "/track/1/volume",
            OscScalarValue::Float32(-18.0),
            UpdateOrigin::RemoteClient("c2".into()),
            Some(2),
            150,
            false,
        ),
        150,
    );
    assert!(matches!(
        blocked,
        Ok(ConflictArbitrationOutcome::RejectedTouchLocked { .. })
    ));
    assert_eq!(
        engine.release_touch("/track/1/volume", &UpdateOrigin::RemoteClient("c1".into())),
        Ok(true)
    );

    engine.set_policy(ConflictResolutionPolicy::LastWriteWinsByTimestamp);
    let old = engine.apply_write(
        wr(
            "/track/1/volume",
            OscScalarValue::Float32(-2.0),
            UpdateOrigin::RemoteClient("c2".into()),
            None,
            50,
            false,
        ),
        200,
    );
    assert!(matches!(
        old,
        Ok(ConflictArbitrationOutcome::RejectedPolicySuperseded { .. })
    ));
    assert!(matches!(
        engine.apply_write(
            wr(
                "/track/1/meter_peak",
                OscScalarValue::Float32(-12.0),
                UpdateOrigin::RemoteClient("c1".into()),
                Some(1),
                210,
                false,
            ),
            210,
        ),
        Err(OscQuerySyncError::AccessDenied(_, OscAccessMode::ReadOnly))
    ));
    assert!(matches!(
        engine.apply_write(
            wr(
                "/track/1/volume",
                OscScalarValue::Float32(f32::NAN),
                UpdateOrigin::LocalDaw,
                None,
                220,
                false,
            ),
            220,
        ),
        Err(OscQuerySyncError::InvalidValue(_))
    ));
}

#[test]
fn test_reconnect_incremental_and_full_snapshot_backfill() {
    let mut engine = build_demo(ConflictResolutionPolicy::DawAuthoritative);
    assert!(engine.connect_client("tablet", 100).is_ok());
    assert!(
        engine
            .update_subscription("tablet", "/track/1", SubscriptionOp::ListenPrefix)
            .is_ok()
    );
    let ep0 = engine.tree_epoch();

    assert!(engine.mark_client_disconnected("tablet", 200).is_ok());
    let _ = engine.apply_write(
        wr(
            "/track/1/volume",
            OscScalarValue::Float32(-10.0),
            UpdateOrigin::LocalDaw,
            None,
            210,
            false,
        ),
        210,
    );
    assert!(matches!(
        engine.reconnect_client("tablet", ep0, 0, false, 220),
        Ok(ReconnectPlan::IncrementalCatchup { ref frames, .. }) if frames.len() == 1
    ));

    assert_eq!(
        engine.sweep_stale_heartbeats(800),
        vec![String::from("tablet")]
    );

    let aux = param_meta(
        "/track/1/send_a",
        OscTypeTag::Float32,
        OscAccessMode::ReadWrite,
        OscParamUnit::Normalized,
        OscClipMode::Both,
        Some(OscRangeConstraint::Numeric(Some(0.0), Some(1.0), None)),
        false,
        Some(OscScalarValue::Float32(0.25)),
    );
    assert!(engine.register_parameter(aux, None, 810).is_ok());

    let (sid, n_chunks) = match engine.reconnect_client("tablet", ep0, 1, false, 820) {
        Ok(ReconnectPlan::FullSnapshotRequired {
            session_id,
            chunks,
            total_entries,
            ..
        }) => {
            assert_eq!(total_entries, 6);
            assert_eq!(chunks.len(), 3);
            for ch in &chunks {
                assert_eq!(
                    ch.checksum_fnv64,
                    compute_snapshot_chunk_checksum(
                        ch.session_id,
                        ch.chunk_index,
                        ch.tree_epoch,
                        ch.snapshot_global_seq,
                        &ch.entries,
                    )
                );
            }
            (session_id, chunks.len())
        }
        _ => {
            assert!(false);
            (0, 0)
        }
    };

    let _ = engine.apply_write(
        wr(
            "/track/1/pan",
            OscScalarValue::Float32(-0.75),
            UpdateOrigin::LocalDaw,
            None,
            830,
            false,
        ),
        830,
    );
    assert!(matches!(
        engine.ack_snapshot_chunk("tablet", sid, 1, 840),
        Err(OscQuerySyncError::SnapshotError(_))
    ));
    for idx in 0..n_chunks {
        let res = engine.ack_snapshot_chunk("tablet", sid, idx, 850 + idx as u64);
        assert!(res.is_ok());
        if idx + 1 < n_chunks {
            assert_eq!(res, Ok(None));
        } else if let Ok(Some(deltas)) = res {
            assert_eq!(deltas.len(), 1);
            assert_eq!(deltas[0].path, "/track/1/pan");
        }
    }

    assert!(matches!(
        engine.client_link_state("tablet"),
        Some(ClientLinkState::Connected(..))
    ));
    let diag = engine.diagnostics();
    assert_eq!(diag.counters.reconnects_incremental, 1);
    assert_eq!(diag.counters.reconnects_full_snapshot, 1);
    assert_eq!(diag.counters.snapshot_chunks_acked, 3);
    assert_eq!(diag.counters.heartbeat_timeouts, 1);
    assert!(diag.state_checksum_fnv64 != 0 && diag.global_seq >= 2);
    assert!(
        OscQuerySyncError::NodeError("缺失".into())
            .to_string()
            .contains("参数树节点错误")
    );
}
