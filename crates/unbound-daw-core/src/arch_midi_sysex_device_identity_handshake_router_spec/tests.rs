use super::*;

fn sample_standard_reply(device_id: u8, manufacturer_byte: u8, family: u16) -> DeviceIdentityReply {
    let manufacturer = match ManufacturerId::from_standard(manufacturer_byte) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "意外的厂商 ID 错误: {}", err);
            ManufacturerId::Standard(0x41)
        }
    };
    match DeviceIdentityReply::new(device_id, manufacturer, family, 0x0123, [1, 2, 3, 4]) {
        Ok(reply) => reply,
        Err(err) => {
            assert!(false, "意外的应答构造错误: {}", err);
            DeviceIdentityReply {
                device_id: 0,
                manufacturer: ManufacturerId::Standard(0x41),
                family_code: 0,
                member_code: 0,
                software_revision: [0, 0, 0, 0],
            }
        }
    }
}

#[test]
fn manufacturer_id_standard_and_extended_roundtrip() {
    let std_id = ManufacturerId::from_standard(0x41);
    assert_eq!(std_id, Ok(ManufacturerId::Standard(0x41)));
    let mut buf = Vec::new();
    if let Ok(id) = std_id {
        id.encode_into(&mut buf);
        assert_eq!(buf, vec![0x41]);
        assert_eq!(ManufacturerId::parse_at(&buf), Ok((id, 1)));
        assert_eq!(format!("{}", id), "41");
    }

    let ext_id = ManufacturerId::from_extended(0x01, 0x77);
    assert_eq!(ext_id, Ok(ManufacturerId::Extended([0x00, 0x01, 0x77])));
    let mut ext_buf = Vec::new();
    if let Ok(id) = ext_id {
        id.encode_into(&mut ext_buf);
        assert_eq!(ext_buf, vec![0x00, 0x01, 0x77]);
        assert_eq!(ManufacturerId::parse_at(&ext_buf), Ok((id, 3)));
        assert_eq!(format!("{}", id), "00:01:77");
    }

    assert_eq!(
        ManufacturerId::from_extended(0x00, 0x00),
        Err(SysexRouterError::InvalidManufacturerId)
    );
    assert_eq!(
        ManufacturerId::from_standard(0x00),
        Err(SysexRouterError::InvalidManufacturerId)
    );
}

#[test]
fn identity_request_encode_decode_roundtrip() {
    let req = DeviceIdentityRequest::broadcast();
    let encoded = req.encode();
    assert_eq!(encoded, Ok(vec![0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF7]));
    if let Ok(bytes) = encoded {
        assert_eq!(DeviceIdentityRequest::decode(&bytes), Ok(req));
    }

    let bad_frame = vec![0xF0, 0x7F, 0x01, 0x06, 0x01, 0xF7];
    assert_eq!(
        DeviceIdentityRequest::decode(&bad_frame),
        Err(SysexRouterError::InvalidIdentityRequest)
    );
    assert_eq!(
        DeviceIdentityRequest::new(0x80),
        Err(SysexRouterError::InvalidDeviceId { value: 0x80 })
    );
}

#[test]
fn identity_reply_standard_and_extended_roundtrip() {
    let reply = sample_standard_reply(0x05, 0x41, 0x0246);
    let encoded = reply.encode();
    assert!(encoded.is_ok());
    if let Ok(frame) = encoded {
        assert_eq!(frame.len(), 15);
        assert_eq!(DeviceIdentityReply::decode(&frame), Ok(reply));
    }

    let ext = match ManufacturerId::from_extended(0x00, 0x55) {
        Ok(id) => id,
        Err(_) => ManufacturerId::Extended([0x00, 0x00, 0x55]),
    };
    let ext_reply = match DeviceIdentityReply::new(0x10, ext, 0x1020, 0x0033, [0, 1, 2, 3]) {
        Ok(r) => r,
        Err(_) => return,
    };
    let ext_encoded = ext_reply.encode();
    assert!(ext_encoded.is_ok());
    if let Ok(frame) = ext_encoded {
        assert_eq!(frame.len(), 17);
        assert_eq!(DeviceIdentityReply::decode(&frame), Ok(ext_reply));
    }

    let req_broadcast = DeviceIdentityRequest::broadcast();
    let req_exact = match DeviceIdentityRequest::new(0x05) {
        Ok(r) => r,
        Err(_) => return,
    };
    let req_other = match DeviceIdentityRequest::new(0x06) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(reply.matches_request(&req_broadcast));
    assert!(reply.matches_request(&req_exact));
    assert!(!reply.matches_request(&req_other));
}

#[test]
fn frame_envelope_and_checksum_validation() {
    let valid = vec![0xF0, 0x41, 0x10, 0x42, 0x12, 0xF7];
    assert!(validate_frame_envelope(&valid, 64).is_ok());
    assert_eq!(
        validate_frame_envelope(&[], 64),
        Err(SysexRouterError::EmptyFrame)
    );
    assert_eq!(
        validate_frame_envelope(&[0xF1, 0x00, 0xF7], 64),
        Err(SysexRouterError::InvalidStartByte { found: 0xF1 })
    );
    assert_eq!(
        validate_frame_envelope(&[0xF0, 0x00, 0xF6], 64),
        Err(SysexRouterError::InvalidEndByte { found: 0xF6 })
    );
    assert_eq!(
        validate_frame_envelope(&[0xF0, 0x80, 0xF7], 64),
        Err(SysexRouterError::NonDataByte {
            index: 1,
            value: 0x80
        })
    );

    let payload = [0x40u8, 0x00, 0x7F, 0x00];
    let checksum = match compute_sysex_checksum(&payload) {
        Ok(sum) => sum,
        Err(_) => return,
    };
    assert_eq!(checksum, 0x41);
    assert!(verify_sysex_checksum(&payload, checksum).is_ok());
    assert_eq!(
        verify_sysex_checksum(&payload, 0x10),
        Err(SysexRouterError::ChecksumMismatch {
            expected: 0x41,
            actual: 0x10
        })
    );
}

#[test]
fn packet_split_and_reassembly_roundtrip() {
    let mut frame = Vec::with_capacity(42);
    frame.push(0xF0);
    frame.push(0x41);
    for i in 0..39u8 {
        frame.push(i & 0x7F);
    }
    frame.push(0xF7);

    let cfg = match PacketConfig::new(10, 128) {
        Ok(c) => c,
        Err(_) => return,
    };
    let packets = match split_sysex_frame(7, &frame, cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(packets.len(), 5);

    let mut buffer = match ReassemblyBuffer::new(cfg) {
        Ok(b) => b,
        Err(_) => return,
    };
    for (idx, packet) in packets.into_iter().enumerate() {
        let status = match buffer.ingest(packet, 100 + idx as u64 * 10) {
            Ok(s) => s,
            Err(err) => {
                assert!(false, "分包重组失败: {}", err);
                return;
            }
        };
        if idx < 4 {
            assert_eq!(
                status,
                ReassemblyStatus::InProgress {
                    received: idx as u16 + 1,
                    total: 5
                }
            );
        } else {
            assert_eq!(status, ReassemblyStatus::Completed(frame.clone()));
        }
    }
    assert_eq!(buffer.active_sessions(), 0);
}

#[test]
fn packet_reassembly_rejects_corrupt_duplicate_and_out_of_order() {
    let frame = vec![0xF0, 0x41, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0xF7];
    let cfg = match PacketConfig::new(3, 64) {
        Ok(c) => c,
        Err(_) => return,
    };
    let packets = match split_sysex_frame(9, &frame, cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut buffer = match ReassemblyBuffer::new(cfg) {
        Ok(b) => b,
        Err(_) => return,
    };

    let mut corrupted = packets[0].clone();
    corrupted.checksum ^= 0x01;
    assert!(matches!(
        buffer.ingest(corrupted, 10),
        Err(SysexRouterError::ChecksumMismatch { .. })
    ));

    assert!(matches!(
        buffer.ingest(packets[1].clone(), 10),
        Err(SysexRouterError::OutOfOrderPacket {
            expected: 0,
            actual: 1
        })
    ));

    assert!(buffer.ingest(packets[0].clone(), 20).is_ok());
    assert_eq!(
        buffer.ingest(packets[0].clone(), 25),
        Err(SysexRouterError::DuplicatePacket { sequence: 0 })
    );
    assert_eq!(
        buffer.ingest(packets[2].clone(), 30),
        Err(SysexRouterError::OutOfOrderPacket {
            expected: 1,
            actual: 2
        })
    );

    let expired = buffer.prune_expired(5000, 1000);
    assert_eq!(expired, vec![9]);
    assert_eq!(buffer.active_sessions(), 0);
}

#[test]
fn handshake_probe_reply_and_retry_timeout() {
    let policy = HandshakePolicy {
        timeout_ms: 1000,
        max_retries: 2,
        max_sessions: 4,
    };
    let mut coord = HandshakeCoordinator::new(policy);
    let key = match HandshakeKey::new(1, 0x7F) {
        Ok(k) => k,
        Err(_) => return,
    };
    let probe = match coord.start_probe(key, 100) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(probe, vec![0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF7]);

    assert_eq!(
        coord.start_probe(key, 150),
        Err(SysexRouterError::InvalidStateTransition {
            from: HandshakeState::AwaitingReply,
            event: "发起探测"
        })
    );

    let reply = sample_standard_reply(0x03, 0x41, 0x0102);
    let reply_frame = match reply.encode() {
        Ok(f) => f,
        Err(_) => return,
    };
    let handled = coord.handle_reply(1, &reply_frame, 500);
    assert_eq!(handled, Ok((key, reply)));
    assert_eq!(coord.identified_devices().len(), 1);

    let retry_key = match HandshakeKey::new(2, 0x01) {
        Ok(k) => k,
        Err(_) => return,
    };
    assert!(coord.start_probe(retry_key, 1000).is_ok());
    let first_tick = coord.tick_timeouts(2000);
    assert_eq!(first_tick.len(), 1);
    assert!(matches!(
        first_tick[0],
        HandshakeAction::Retry {
            key: k,
            attempt: 2,
            ..
        } if k == retry_key
    ));
    let second_tick = coord.tick_timeouts(3000);
    assert_eq!(
        second_tick,
        vec![HandshakeAction::Expired { key: retry_key }]
    );
    assert_eq!(
        coord.record(retry_key).map(|r| r.state),
        Some(HandshakeState::TimedOut)
    );
}

#[test]
fn manufacturer_router_prefers_family_then_wildcard_and_respects_enable() {
    let mut router = ManufacturerRouter::new();
    let roland = ManufacturerId::Standard(0x41);
    let yamaha = ManufacturerId::Standard(0x43);

    assert!(
        router
            .register_rule(RouteRule {
                manufacturer: roland,
                device_family: None,
                target_handler: "roland_generic".to_string(),
                priority: 10,
                enabled: true,
            })
            .is_ok()
    );
    assert!(
        router
            .register_rule(RouteRule {
                manufacturer: roland,
                device_family: Some(0x0246),
                target_handler: "roland_synth".to_string(),
                priority: 50,
                enabled: true,
            })
            .is_ok()
    );
    assert_eq!(
        router.register_rule(RouteRule {
            manufacturer: roland,
            device_family: Some(0x0246),
            target_handler: "dup".to_string(),
            priority: 60,
            enabled: true,
        }),
        Err(SysexRouterError::DuplicateRouteRule {
            manufacturer: roland,
            device_family: Some(0x0246)
        })
    );
    assert_eq!(
        router.register_rule(RouteRule {
            manufacturer: yamaha,
            device_family: None,
            target_handler: "   ".to_string(),
            priority: 1,
            enabled: true,
        }),
        Err(SysexRouterError::RouteTargetEmpty)
    );

    let synth_reply = sample_standard_reply(0x01, 0x41, 0x0246);
    let other_reply = sample_standard_reply(0x01, 0x41, 0x0010);
    let yamaha_reply = sample_standard_reply(0x01, 0x43, 0x0010);

    assert_eq!(
        router
            .resolve_for_identity(&synth_reply)
            .map(|d| d.target_handler),
        Ok("roland_synth".to_string())
    );
    assert_eq!(
        router
            .resolve_for_identity(&other_reply)
            .map(|d| d.target_handler),
        Ok("roland_generic".to_string())
    );
    assert_eq!(
        router.resolve_for_identity(&yamaha_reply),
        Err(SysexRouterError::RouteNotFound {
            manufacturer: yamaha
        })
    );

    assert!(router.set_rule_enabled(roland, Some(0x0246), false).is_ok());
    assert_eq!(
        router
            .resolve_for_identity(&synth_reply)
            .map(|d| d.target_handler),
        Ok("roland_generic".to_string())
    );
    assert_eq!(
        router
            .resolve_for_frame(&[0xF0, 0x41, 0x10, 0x42, 0xF7])
            .map(|d| d.target_handler),
        Ok("roland_generic".to_string())
    );
    assert_eq!(router.rule_count(), 2);
    assert!(router.remove_rule(roland, Some(0x0246)));
    assert_eq!(router.rule_count(), 1);
    assert_eq!(router.list_handlers().len(), 1);
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = SysexRouterError::ChecksumMismatch {
        expected: 0x12,
        actual: 0x34,
    };
    let text = format!("{}", err);
    assert!(text.contains("校验和"));
    assert!(text.contains("0x12"));
    assert!(text.contains("0x34"));
}
