use super::*;

#[test]
fn default_spec_validates_cleanly() {
    let spec = BridgeSpec::default_live();
    assert!(spec.validate().is_ok());
    assert_eq!(
        spec.channel_address(TelemetryChannel::Heartbeat),
        "/unbound/live/heartbeat"
    );
    assert_eq!(
        spec.channel_address(TelemetryChannel::FailoverAlert),
        "/unbound/live/failover/alert"
    );
}

#[test]
fn invalid_heartbeat_thresholds_return_chinese_errors() {
    let mut bad_interval = HeartbeatSpec::default_live();
    bad_interval.interval_ms = 10;
    let err = bad_interval.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("心跳间隔"));
    }

    let mut bad_ratio = HeartbeatSpec::default_live();
    bad_ratio.degraded_after_missed = 4;
    bad_ratio.disconnect_after_missed = 4;
    let err2 = bad_ratio.validate().err();
    assert!(err2.is_some());
    if let Some(e) = err2 {
        assert!(e.to_string().contains("断线判定漏包次数"));
    }
}

#[test]
fn osc_packet_encode_and_decode_roundtrip() {
    let packet = OscPacket {
        address: String::from("/unbound/live/transport"),
        args: vec![
            OscValue::Bool(true),
            OscValue::Float(128.5),
            OscValue::Int(42),
            OscValue::Str(String::from("Intro")),
            OscValue::Bool(false),
        ],
        sequence: 7,
        timestamp_ms: 1000,
    };
    let encoded = match encode_osc_packet(&packet, 1024) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "编码不应失败: {e}");
            return;
        }
    };
    assert_eq!(encoded.len() % 4, 0);
    let decoded = match decode_osc_packet(&encoded) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "解码不应失败: {e}");
            return;
        }
    };
    assert_eq!(decoded.address, packet.address);
    assert_eq!(decoded.args, packet.args);
}

#[test]
fn osc_decoder_rejects_corrupt_or_oversized_packets() {
    assert!(decode_osc_packet(&[]).is_err());
    assert!(decode_osc_packet(b"/abc").is_err());
    assert!(decode_osc_packet(b"/a\0\0bad\0").is_err());

    let packet = OscPacket {
        address: String::from("/unbound/live/setlist/cue"),
        args: vec![OscValue::Str(String::from("A".repeat(120)))],
        sequence: 1,
        timestamp_ms: 1,
    };
    let err = encode_osc_packet(&packet, 64).err();
    assert!(matches!(
        err,
        Some(OscTelemetryError::PayloadTooLarge { .. })
    ));
}

#[test]
fn heartbeat_timeout_drives_degraded_and_reconnect_flow() {
    let spec = BridgeSpec::default_live();
    let mut bridge = match LiveOscTelemetryBridge::new(spec) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(
        bridge
            .register_endpoint("foh-1", "127.0.0.1", 9000, 1000)
            .is_ok()
    );

    let first_tick = bridge.on_tick(1000);
    assert_eq!(first_tick.len(), 1);
    assert!(matches!(
        first_tick[0],
        BridgeOutboundAction::SendHeartbeat { .. }
    ));

    assert!(bridge.on_heartbeat_ack("foh-1", 1, 1020).is_ok());
    let state = bridge.endpoint_state("foh-1");
    assert_eq!(state.and_then(|s| s.last_rtt_ms), Some(20));

    let degraded_actions = bridge.on_tick(2100);
    assert!(degraded_actions.iter().any(|a| matches!(
        a,
        BridgeOutboundAction::PhaseChanged {
            to: ConnectionPhase::Degraded,
            ..
        }
    )));

    let reconnect_actions = bridge.on_tick(3600);
    assert!(reconnect_actions.iter().any(|a| matches!(
        a,
        BridgeOutboundAction::PhaseChanged {
            to: ConnectionPhase::Reconnecting,
            ..
        }
    )));

    let retry_actions = bridge.on_tick(4500);
    assert!(
        retry_actions
            .iter()
            .any(|a| matches!(a, BridgeOutboundAction::AttemptReconnect { attempt: 1, .. }))
    );

    assert!(bridge.mark_connect_succeeded("foh-1", 4510).is_ok());
    assert_eq!(
        bridge.endpoint_state("foh-1").map(|s| s.phase),
        Some(ConnectionPhase::Connected)
    );
}

#[test]
fn reconnect_backoff_and_suspension_bounds() {
    let policy = ReconnectPolicy {
        initial_backoff_ms: 200,
        max_backoff_ms: 1000,
        backoff_multiplier_percent: 200,
        max_retries: 2,
        jitter_percent: 0,
        reset_after_stable_ms: 5000,
    };
    assert!(policy.validate().is_ok());
    assert_eq!(policy.backoff_delay_ms(0, 0), 200);
    assert_eq!(policy.backoff_delay_ms(1, 0), 400);
    assert_eq!(policy.backoff_delay_ms(2, 0), 800);
    assert_eq!(policy.backoff_delay_ms(5, 0), 1000);

    let mut spec = BridgeSpec::default_live();
    spec.reconnect = policy;
    let mut bridge = match LiveOscTelemetryBridge::new(spec) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(
        bridge
            .register_endpoint("mon-1", "10.0.0.2", 9001, 0)
            .is_ok()
    );
    assert!(bridge.mark_connect_failed("mon-1", 100).is_ok());
    assert_eq!(
        bridge.endpoint_state("mon-1").map(|s| s.phase),
        Some(ConnectionPhase::Reconnecting)
    );
    assert!(bridge.mark_connect_failed("mon-1", 300).is_ok());
    assert_eq!(
        bridge.endpoint_state("mon-1").map(|s| s.phase),
        Some(ConnectionPhase::Reconnecting)
    );
    assert!(bridge.mark_connect_failed("mon-1", 800).is_ok());
    assert_eq!(
        bridge.endpoint_state("mon-1").map(|s| s.phase),
        Some(ConnectionPhase::Suspended)
    );
}

#[test]
fn transport_and_meter_throttling_and_deduplication() {
    let mut bridge = match LiveOscTelemetryBridge::new(BridgeSpec::default_live()) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(
        bridge
            .register_endpoint("lights-1", "192.168.1.20", 8000, 0)
            .is_ok()
    );

    let snap = TransportSnapshot {
        is_playing: true,
        bpm: 124.0,
        bar: 1,
        beat: 1,
        beat_phase: 0.1,
        active_song_index: 0,
        active_song_title: String::from("Opening"),
        time_sig_num: 4,
        time_sig_den: 4,
    };
    let r1 = match bridge.submit_transport(&snap, 100) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "发送失败: {e}");
            return;
        }
    };
    assert_eq!(r1[0].decision, BroadcastDecision::Send);

    let r2 = match bridge.submit_transport(&snap, 110) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "发送失败: {e}");
            return;
        }
    };
    assert!(matches!(
        r2[0].decision,
        BroadcastDecision::Throttled { .. }
    ));

    let r3 = match bridge.submit_transport(&snap, 200) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "发送失败: {e}");
            return;
        }
    };
    assert_eq!(r3[0].decision, BroadcastDecision::SkippedUnchanged);

    let meter = TrackMeterSnapshot {
        track_id: 3,
        peak_db: -6.0,
        rms_db: -12.0,
        muted: false,
        clipped: false,
    };
    let m1 = bridge.submit_track_meter(&meter, 200).ok();
    assert_eq!(
        m1.as_ref().map(|v| v[0].decision.clone()),
        Some(BroadcastDecision::Send)
    );
    let m2 = bridge.submit_track_meter(&meter, 210).ok();
    assert!(matches!(
        m2.as_ref().map(|v| &v[0].decision),
        Some(BroadcastDecision::Throttled { .. })
    ));
    let m3 = bridge.submit_track_meter(&meter, 300).ok();
    assert_eq!(
        m3.as_ref().map(|v| v[0].decision.clone()),
        Some(BroadcastDecision::SkippedUnchanged)
    );
}

#[test]
fn failover_alert_and_summary_track_dropped_endpoints() {
    let mut bridge = match LiveOscTelemetryBridge::new(BridgeSpec::default_live()) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(
        bridge
            .register_endpoint("primary", "127.0.0.1", 9010, 0)
            .is_ok()
    );
    assert!(
        bridge
            .register_endpoint("standby", "127.0.0.1", 9011, 0)
            .is_ok()
    );
    assert!(bridge.mark_connect_failed("standby", 10).is_ok());

    let res = match bridge.submit_failover_alert("primary_heartbeat_lost", true, 20) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "告警广播失败: {e}");
            return;
        }
    };
    assert_eq!(res.len(), 2);
    assert_eq!(res[0].decision, BroadcastDecision::Send);
    assert_eq!(res[1].decision, BroadcastDecision::DroppedDisconnected);

    let summary = bridge.summary();
    assert_eq!(summary.total_endpoints, 2);
    assert_eq!(summary.connected_endpoints, 1);
    assert_eq!(summary.reconnecting_endpoints, 1);
    assert_eq!(summary.total_tx_packets, 1);
    assert_eq!(summary.total_dropped, 1);
}

#[test]
fn invalid_transport_and_meter_metrics_are_rejected() {
    let bad_snap = TransportSnapshot {
        is_playing: false,
        bpm: f64::NAN,
        bar: 1,
        beat: 1,
        beat_phase: 0.0,
        active_song_index: 0,
        active_song_title: String::from("X"),
        time_sig_num: 4,
        time_sig_den: 4,
    };
    assert!(matches!(
        bad_snap.validate(),
        Err(OscTelemetryError::InvalidTempo { .. })
    ));

    let bad_meter = TrackMeterSnapshot {
        track_id: 1,
        peak_db: f32::INFINITY,
        rms_db: -10.0,
        muted: false,
        clipped: false,
    };
    assert!(matches!(
        bad_meter.validate(),
        Err(OscTelemetryError::NonFiniteMetric { .. })
    ));
}
