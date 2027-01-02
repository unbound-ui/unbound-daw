use super::{
    AttributeValue, ConnectionState, DisconnectReason, EndpointRole, FallbackAction, SyncConfig,
    SyncDirection, SyncSpecError, Vst3DualEndpointSession, Vst3Message, compute_message_digest,
    resolve_fallback_action, validate_endpoint_pair, validate_normalized_value,
    verify_snapshot_checksum,
};
use std::collections::BTreeMap;

fn sample_message(id: &str, sender: EndpointRole, target: EndpointRole, epoch: u64) -> Vst3Message {
    let mut attributes = BTreeMap::new();
    attributes.insert("mode".to_string(), AttributeValue::Text("sync".to_string()));
    attributes.insert("gain".to_string(), AttributeValue::Float(0.75));
    attributes.insert("tag".to_string(), AttributeValue::Int(42));
    attributes.insert("raw".to_string(), AttributeValue::Binary(vec![1, 2, 3, 4]));
    Vst3Message {
        id: id.to_string(),
        sender,
        target,
        sequence: 0,
        epoch,
        attributes,
    }
}

#[test]
fn test_session_init_validation() {
    let cfg = SyncConfig::default();
    assert_eq!(
        Vst3DualEndpointSession::new("  ".to_string(), cfg.clone()).err(),
        Some(SyncSpecError::EmptyInstanceId)
    );
    let mut bad_cfg = cfg;
    bad_cfg.max_queue_depth = 0;
    assert!(Vst3DualEndpointSession::new("inst-1".to_string(), bad_cfg).is_err());

    let session = match Vst3DualEndpointSession::new("inst-1".to_string(), SyncConfig::default()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化不应失败: {}", e);
            return;
        }
    };
    assert_eq!(session.instance_id(), "inst-1");
    assert_eq!(session.connection_state(), ConnectionState::Disconnected);
    assert_eq!(session.epoch(), 0);
}

#[test]
fn test_connect_and_bidirectional_param_sync() {
    let mut session =
        match Vst3DualEndpointSession::new("vst3-eq".to_string(), SyncConfig::default()) {
            Ok(s) => s,
            Err(_) => return,
        };
    assert!(session.connect(100).is_ok());
    assert_eq!(session.connection_state(), ConnectionState::Connected);
    assert!(session.set_component_param(1, 0.25, 110).is_ok());
    assert!(session.set_controller_param(2, 0.80, 120).is_ok());
    assert_eq!(session.component_param(1), Some(0.25));
    assert_eq!(session.controller_param(1), Some(0.25));
    assert_eq!(session.component_param(2), Some(0.80));
    assert_eq!(session.controller_param(2), Some(0.80));
    assert!(session.detect_drift().in_sync);
    assert_eq!(
        session.set_component_param(3, 1.5, 130).err(),
        Some(SyncSpecError::InvalidNormalizedValue { param_id: 3 })
    );
}

#[test]
fn test_message_routing_and_buffering() {
    let mut session =
        match Vst3DualEndpointSession::new("vst3-comp".to_string(), SyncConfig::default()) {
            Ok(s) => s,
            Err(_) => return,
        };
    let msg1 = sample_message("m1", EndpointRole::Processor, EndpointRole::Controller, 0);
    let digest = compute_message_digest(&msg1);
    assert_ne!(digest, 0);
    assert_eq!(session.route_message(msg1, 10), Ok(false));
    assert_eq!(session.pending_count(EndpointRole::Controller), 1);

    assert!(session.connect(20).is_ok());
    assert_eq!(session.pending_count(EndpointRole::Controller), 0);
    let delivered = session.drain_delivered_messages(EndpointRole::Controller);
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].id, "m1");
    assert_eq!(delivered[0].sequence, 1);

    let msg2 = sample_message(
        "m2",
        EndpointRole::Controller,
        EndpointRole::Processor,
        session.epoch(),
    );
    assert_eq!(session.route_message(msg2, 30), Ok(true));
    assert_eq!(
        session
            .drain_delivered_messages(EndpointRole::Processor)
            .len(),
        1
    );

    let invalid = sample_message(
        "m3",
        EndpointRole::Processor,
        EndpointRole::Processor,
        session.epoch(),
    );
    assert_eq!(
        session.route_message(invalid, 40),
        Err(SyncSpecError::InvalidEndpointPair)
    );
}

#[test]
fn test_heartbeat_timeout_and_reconnect_fallback() {
    let mut cfg = SyncConfig::default();
    cfg.heartbeat_timeout_ms = 500;
    cfg.max_reconnect_attempts = 2;
    let mut session = match Vst3DualEndpointSession::new("vst3-reverb".to_string(), cfg) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(session.connect(1000).is_ok());
    assert!(session.heartbeat(1200).is_ok());
    assert!(session.check_heartbeat_timeout(1600).is_none());

    let plan = match session.check_heartbeat_timeout(1800) {
        Some(p) => p,
        None => {
            assert!(false, "应当触发心跳超时兜底");
            return;
        }
    };
    assert_eq!(plan.action, FallbackAction::BufferOutOfBandChanges);
    assert!(plan.preserve_audio_processing);
    assert_eq!(session.connection_state(), ConnectionState::Degraded);
    assert!(session.last_known_good_snapshot().is_some());

    assert!(session.set_component_param(7, 0.6, 1850).is_ok());
    assert_eq!(session.buffered_param_count(), 1);
    assert!(session.detect_drift().processor_only_params.contains(&7));

    assert_eq!(
        session.attempt_reconnect(1900),
        Ok(ConnectionState::Connected)
    );
    assert_eq!(session.buffered_param_count(), 0);
    assert_eq!(session.controller_param(7), Some(0.6));
}

#[test]
fn test_disconnect_reasons_and_max_retry_isolation() {
    assert_eq!(
        resolve_fallback_action(DisconnectReason::PeerDropped),
        FallbackAction::TriggerControlledReconnect
    );
    assert_eq!(
        resolve_fallback_action(DisconnectReason::StateChecksumCorrupted),
        FallbackAction::FullResetFromSnapshot
    );
    assert_eq!(
        resolve_fallback_action(DisconnectReason::HostForcedDetach),
        FallbackAction::IsolateEditorOnly
    );
    assert_eq!(
        resolve_fallback_action(DisconnectReason::MessageQueueOverflow),
        FallbackAction::HoldLastKnownGood
    );
    assert_eq!(
        resolve_fallback_action(DisconnectReason::ProtocolViolation),
        FallbackAction::IsolateEditorOnly
    );

    let mut cfg = SyncConfig::default();
    cfg.max_reconnect_attempts = 1;
    let mut session = match Vst3DualEndpointSession::new("vst3-delay".to_string(), cfg) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(session.connect(10).is_ok());
    let _ = session.disconnect(DisconnectReason::PeerDropped, 20);
    assert_eq!(
        session.attempt_reconnect(30),
        Ok(ConnectionState::Connected)
    );
    let _ = session.disconnect(DisconnectReason::PeerDropped, 40);
    assert_eq!(
        session.attempt_reconnect(50),
        Err(SyncSpecError::MaxRetryExceeded {
            attempts: 2,
            limit: 1
        })
    );
    assert_eq!(session.connection_state(), ConnectionState::Isolated);
}

#[test]
fn test_state_snapshot_checksum_and_drift_reconcile() {
    let mut session =
        match Vst3DualEndpointSession::new("vst3-synth".to_string(), SyncConfig::default()) {
            Ok(s) => s,
            Err(_) => return,
        };
    assert!(session.connect(10).is_ok());
    let mut params = BTreeMap::new();
    params.insert(10, 0.2);
    params.insert(11, 0.9);
    assert_eq!(
        session.apply_set_component_state(vec![9, 8, 7], params, 20),
        Ok(2)
    );

    let snap = match session.capture_snapshot() {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(verify_snapshot_checksum(&snap));

    let mut tampered = snap.clone();
    tampered.checksum = tampered.checksum.wrapping_add(1);
    assert!(!verify_snapshot_checksum(&tampered));
    assert_eq!(
        session.restore_snapshot(&tampered, 30),
        Err(SyncSpecError::InvalidStateSnapshot)
    );

    let mut wrong_inst = snap.clone();
    wrong_inst.instance_id = "other".to_string();
    assert!(matches!(
        session.restore_snapshot(&wrong_inst, 35),
        Err(SyncSpecError::InstanceMismatch { .. })
    ));

    let _ = session.disconnect(DisconnectReason::MessageQueueOverflow, 40);
    assert!(session.set_component_param(10, 0.5, 50).is_ok());
    assert!(session.set_controller_param(12, 0.3, 55).is_ok());
    let report = session.detect_drift();
    assert!(!report.in_sync);
    assert!(report.mismatched_params.contains_key(&10));
    assert!(report.controller_only_params.contains(&12));
    assert_eq!(
        session.reconcile_drift(SyncDirection::Bidirectional, 60),
        Ok(2)
    );
    assert!(session.detect_drift().in_sync);
    assert!(session.restore_snapshot(&snap, 70).is_ok());
    assert_eq!(session.component_param(10), Some(0.2));
    assert!(session.component_param(12).is_none());
}

#[test]
fn test_helpers_and_error_display_chinese() {
    assert!(validate_endpoint_pair(EndpointRole::Processor, EndpointRole::Controller).is_ok());
    assert!(validate_normalized_value(1, 0.0).is_ok());
    assert!(validate_normalized_value(1, 1.0).is_ok());
    assert!(validate_normalized_value(1, f64::NAN).is_err());

    let msg = SyncSpecError::EmptyInstanceId.to_string();
    assert!(msg.contains("VST3"));
    let msg2 = SyncSpecError::EndpointNotConnected.to_string();
    assert!(msg2.contains("IConnectionPoint"));
    let msg3 = SyncSpecError::MessageQueueFull { capacity: 8 }.to_string();
    assert!(msg3.contains("8"));
    let msg4 = SyncSpecError::HeartbeatTimeout {
        elapsed_ms: 900,
        timeout_ms: 500,
    }
    .to_string();
    assert!(msg4.contains("900"));
    let msg5 = SyncSpecError::StateVersionMismatch {
        expected: 1,
        actual: 2,
    }
    .to_string();
    assert!(msg5.contains("2"));
}
