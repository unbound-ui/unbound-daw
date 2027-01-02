use super::*;

fn build_default_buffer(router: ManufacturerRouter) -> SysExChunkReassemblyBuffer {
    let config = SysExBufferConfig::default_spec();
    match SysExChunkReassemblyBuffer::new(config, router) {
        Ok(buf) => buf,
        Err(err) => {
            assert!(false, "初始化默认缓冲失败：{}", err);
            loop {}
        }
    }
}

fn pop_frame_or_fail(buf: &mut SysExChunkReassemblyBuffer) -> ReassembledSysExFrame {
    match buf.pop_completed_frame() {
        Some(frame) => frame,
        None => {
            assert!(false, "未能弹出已完成报文");
            loop {}
        }
    }
}

#[test]
fn config_validation_rejects_invalid_bounds() {
    let mut cfg = SysExBufferConfig::default_spec();
    assert!(cfg.validate().is_ok());

    cfg.ring_capacity_bytes = 0;
    assert!(matches!(
        cfg.validate(),
        Err(SysExSpecError::InvalidConfig(_))
    ));

    cfg = SysExBufferConfig::default_spec();
    cfg.max_frame_bytes = 0;
    assert!(matches!(
        cfg.validate(),
        Err(SysExSpecError::InvalidConfig(_))
    ));

    cfg = SysExBufferConfig::default_spec();
    cfg.max_frame_bytes = cfg.ring_capacity_bytes + 1;
    assert!(matches!(
        cfg.validate(),
        Err(SysExSpecError::InvalidConfig(_))
    ));

    cfg = SysExBufferConfig::default_spec();
    cfg.max_completed_frames = 0;
    assert!(matches!(
        cfg.validate(),
        Err(SysExSpecError::InvalidConfig(_))
    ));

    cfg = SysExBufferConfig::default_spec();
    cfg.high_watermark_percent = 101;
    assert!(matches!(
        cfg.validate(),
        Err(SysExSpecError::InvalidConfig(_))
    ));

    cfg = SysExBufferConfig::default_spec();
    cfg.idle_timeout_us = 0;
    assert!(matches!(
        cfg.validate(),
        Err(SysExSpecError::InvalidConfig(_))
    ));

    cfg = SysExBufferConfig::default_spec();
    cfg.idle_timeout_us = cfg.total_timeout_us + 1;
    assert!(matches!(
        cfg.validate(),
        Err(SysExSpecError::InvalidConfig(_))
    ));
}

#[test]
fn cross_block_reassembly_with_interleaved_realtime_passthrough() {
    let mut router = ManufacturerRouter::new();
    let target = RouteTarget::new("roland-synth-a", 10).with_fingerprint_requirement(true);
    assert!(
        router
            .register_route(ManufacturerId::Standard(0x41), target.clone())
            .is_none()
    );
    assert_eq!(router.route_count(), 1);

    let mut buf = build_default_buffer(router);
    assert_eq!(buf.config().ring_capacity_bytes, 65_536);

    let s1 = buf.ingest_chunk(AudioBlockChunk {
        block_index: 10,
        sample_offset: 0,
        timestamp_us: 1_000,
        bytes: &[0xF0, 0x41, 0x10, 0xF8, 0x42, 0x12],
    });
    assert_eq!(s1.bytes_processed, 6);
    assert_eq!(s1.frames_completed, 0);
    assert_eq!(s1.realtime_forwarded, 1);
    assert!(buf.is_assembling());

    let s2 = buf.ingest_chunk(AudioBlockChunk {
        block_index: 11,
        sample_offset: 32,
        timestamp_us: 12_000,
        bytes: &[0xFA, 0x40, 0x00, 0xFE, 0x7F, 0xF7],
    });
    assert_eq!(s2.bytes_processed, 6);
    assert_eq!(s2.frames_completed, 1);
    assert_eq!(s2.realtime_forwarded, 2);
    assert!(!buf.is_assembling());

    let rt_events = buf.drain_realtime_events();
    assert_eq!(rt_events.len(), 3);
    assert_eq!(rt_events[0].kind, RealtimeMessageKind::TimingClock);
    assert_eq!(rt_events[0].raw_byte, 0xF8);
    assert!(rt_events[0].interleaved_in_sysex);
    assert_eq!(rt_events[1].kind, RealtimeMessageKind::Start);
    assert_eq!(rt_events[2].kind, RealtimeMessageKind::ActiveSensing);
    assert_eq!(rt_events[2].kind.label_zh(), "主动传感心跳");

    let frame = pop_frame_or_fail(&mut buf);
    assert_eq!(frame.sequence_id, 1);
    assert_eq!(frame.manufacturer, ManufacturerId::Standard(0x41));
    assert_eq!(frame.routing, RoutingDecision::Matched { target });
    assert_eq!(
        frame.payload,
        vec![0x41, 0x10, 0x42, 0x12, 0x40, 0x00, 0x7F]
    );
    assert_eq!(frame.body(), &[0x10, 0x42, 0x12, 0x40, 0x00, 0x7F]);
    assert_eq!(frame.start_block_index, 10);
    assert_eq!(frame.end_block_index, 11);
    assert_eq!(frame.chunk_span_count, 2);
    assert_eq!(frame.interleaved_realtime_count, 3);
    assert_eq!(
        frame.to_wire_bytes(),
        vec![0xF0, 0x41, 0x10, 0x42, 0x12, 0x40, 0x00, 0x7F, 0xF7]
    );
    assert!(frame.verify_integrity().is_ok());

    let want64 = compute_fnv1a_64(&frame.payload);
    let want32 = compute_fnv1a_32(&frame.payload);
    assert!(verify_payload_fingerprint(&frame, want64).is_ok());
    assert!(verify_payload_checksum(&frame, want32).is_ok());
    assert!(matches!(
        verify_payload_fingerprint(&frame, want64 ^ 1),
        Err(SysExSpecError::FingerprintMismatch { .. })
    ));
    assert!(matches!(
        verify_payload_checksum(&frame, want32 ^ 1),
        Err(SysExSpecError::ChecksumMismatch { .. })
    ));

    assert!(buf.register_known_fingerprint(want64));
    assert!(buf.is_known_fingerprint(want64));
    assert_eq!(buf.known_fingerprint_count(), 1);
}

#[test]
fn manufacturer_routing_supports_extended_universal_fallback_and_blocklist() {
    let mut router = ManufacturerRouter::new();
    let ext_id = ManufacturerId::Extended([0x00, 0x20, 0x32]);
    let ext_target = RouteTarget::new("behringer-ext", 5);
    let fallback_target = RouteTarget::new("default-sysex-bus", 1);
    router.register_route(ext_id, ext_target.clone());
    router.block_manufacturer(ManufacturerId::Educational);
    router.set_fallback(Some(fallback_target.clone()));
    assert_eq!(router.blocked_count(), 1);

    let mut buf = build_default_buffer(router);

    buf.ingest_chunk(AudioBlockChunk {
        block_index: 1,
        sample_offset: 0,
        timestamp_us: 100,
        bytes: &[
            0xF0, 0x00, 0x20, 0x32, 0x01, 0x02, 0xF7, 0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF7, 0xF0,
            0x7D, 0x01, 0x02, 0xF7, 0xF0, 0x00, 0x21, 0xF7,
        ],
    });

    let f1 = pop_frame_or_fail(&mut buf);
    assert_eq!(f1.manufacturer, ext_id);
    assert_eq!(f1.manufacturer.header_len(), 3);
    assert_eq!(f1.manufacturer.as_bytes(), vec![0x00, 0x20, 0x32]);
    assert_eq!(f1.manufacturer.category_zh(), "扩展三字节制造商");
    assert_eq!(f1.body(), &[0x01, 0x02]);
    assert_eq!(f1.routing, RoutingDecision::Matched { target: ext_target });

    let f2 = pop_frame_or_fail(&mut buf);
    assert_eq!(f2.manufacturer, ManufacturerId::UniversalNonRealtime);
    assert_eq!(f2.manufacturer.header_len(), 1);
    assert_eq!(f2.manufacturer.as_bytes(), vec![0x7E]);
    assert_eq!(f2.manufacturer.category_zh(), "通用非实时系统专属");
    assert_eq!(
        f2.routing,
        RoutingDecision::Fallback {
            target: fallback_target
        }
    );

    assert!(buf.pop_completed_frame().is_none());

    let tel = buf.telemetry();
    assert_eq!(tel.blocked_manufacturer_frames, 1);
    assert_eq!(tel.malformed_manufacturer_frames, 1);

    let diags = buf.drain_diagnostics();
    assert_eq!(diags.len(), 2);
    assert_eq!(
        diags[0].kind,
        SysExDiagnosticKind::BlockedManufacturerDiscarded
    );
    assert_eq!(
        diags[1].kind,
        SysExDiagnosticKind::MalformedManufacturerDiscarded
    );

    assert!(
        buf.router_mut()
            .unblock_manufacturer(ManufacturerId::Educational)
    );
    assert!(buf.router_mut().remove_route(ext_id).is_some());
    buf.router_mut().set_fallback(None);
    assert_eq!(
        buf.router_mut().resolve(ManufacturerId::UniversalRealtime),
        RoutingDecision::Unrouted
    );
    assert_eq!(
        ManufacturerId::UniversalRealtime.category_zh(),
        "通用实时系统专属"
    );
    assert_eq!(ManufacturerId::UniversalRealtime.as_bytes(), vec![0x7F]);
    assert_eq!(ManufacturerId::Educational.category_zh(), "教育与研发专用");
    assert_eq!(ManufacturerId::Educational.as_bytes(), vec![0x7D]);
    assert_eq!(
        ManufacturerId::Standard(0x43).category_zh(),
        "标准单字节制造商"
    );
    assert_eq!(ManufacturerId::Standard(0x43).as_bytes(), vec![0x43]);
}

#[test]
fn timeout_reclaims_incomplete_frame_for_idle_and_total_deadlines() {
    let config = SysExBufferConfig {
        ring_capacity_bytes: 256,
        max_frame_bytes: 128,
        max_completed_frames: 8,
        high_watermark_percent: 75,
        idle_timeout_us: 100_000,
        total_timeout_us: 250_000,
        backpressure_policy: BackpressurePolicy::DropOldestCompleted,
    };
    let mut buf = match SysExChunkReassemblyBuffer::new(config, ManufacturerRouter::new()) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "初始化缓冲失败：{}", err);
            loop {}
        }
    };

    let empty_report = buf.reap_expired(500);
    assert!(!empty_report.reclaimed);

    buf.ingest_chunk(AudioBlockChunk {
        block_index: 1,
        sample_offset: 0,
        timestamp_us: 10_000,
        bytes: &[0xF0, 0x43, 0x01, 0x02, 0x03],
    });
    assert!(buf.is_assembling());

    let still_valid = buf.reap_expired(50_000);
    assert!(!still_valid.reclaimed);

    let idle_reclaimed = buf.reap_expired(120_000);
    assert!(idle_reclaimed.reclaimed);
    assert_eq!(idle_reclaimed.discarded_bytes, 4);
    assert!(!buf.is_assembling());
    assert_eq!(buf.telemetry().timeout_reclaimed_frames, 1);
    assert_eq!(buf.telemetry().timeout_reclaimed_bytes, 4);

    buf.ingest_chunk(AudioBlockChunk {
        block_index: 2,
        sample_offset: 0,
        timestamp_us: 200_000,
        bytes: &[0xF0, 0x43, 0x10],
    });
    buf.ingest_chunk(AudioBlockChunk {
        block_index: 3,
        sample_offset: 0,
        timestamp_us: 280_000,
        bytes: &[0x11],
    });
    buf.ingest_chunk(AudioBlockChunk {
        block_index: 4,
        sample_offset: 0,
        timestamp_us: 360_000,
        bytes: &[0x12],
    });
    buf.ingest_chunk(AudioBlockChunk {
        block_index: 5,
        sample_offset: 0,
        timestamp_us: 440_000,
        bytes: &[0x13],
    });

    let total_reclaimed = buf.reap_expired(460_000);
    assert!(total_reclaimed.reclaimed);
    assert_eq!(total_reclaimed.discarded_bytes, 5);
    assert_eq!(buf.telemetry().timeout_reclaimed_frames, 2);

    let diags = buf.drain_diagnostics();
    assert_eq!(diags.len(), 2);
    assert_eq!(diags[0].kind, SysExDiagnosticKind::TimeoutReclaimedIdle);
    assert_eq!(diags[1].kind, SysExDiagnosticKind::TimeoutReclaimedTotal);
}

#[test]
fn backpressure_drop_oldest_reject_and_abort_policies() {
    let drop_cfg = SysExBufferConfig {
        ring_capacity_bytes: 10,
        max_frame_bytes: 8,
        max_completed_frames: 2,
        high_watermark_percent: 60,
        idle_timeout_us: 100_000,
        total_timeout_us: 500_000,
        backpressure_policy: BackpressurePolicy::DropOldestCompleted,
    };
    let mut buf = match SysExChunkReassemblyBuffer::new(drop_cfg, ManufacturerRouter::new()) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            loop {}
        }
    };

    buf.ingest_chunk(AudioBlockChunk {
        block_index: 1,
        sample_offset: 0,
        timestamp_us: 100,
        bytes: &[0xF0, 0x41, 0x01, 0x02, 0x03, 0xF7],
    });
    assert_eq!(buf.pressure_level(), PressureLevel::Normal);

    buf.ingest_chunk(AudioBlockChunk {
        block_index: 2,
        sample_offset: 0,
        timestamp_us: 200,
        bytes: &[0xF0, 0x42, 0x04, 0x05, 0x06, 0xF7],
    });
    assert_eq!(buf.pressure_level(), PressureLevel::Saturated);

    buf.ingest_chunk(AudioBlockChunk {
        block_index: 3,
        sample_offset: 0,
        timestamp_us: 300,
        bytes: &[0xF0, 0x43, 0x07, 0x08, 0x09, 0xF7],
    });

    assert_eq!(buf.telemetry().dropped_oldest_frames, 1);
    assert!(buf.telemetry().backpressure_events >= 1);
    let kept_first = pop_frame_or_fail(&mut buf);
    assert_eq!(kept_first.sequence_id, 2);
    let kept_second = pop_frame_or_fail(&mut buf);
    assert_eq!(kept_second.sequence_id, 3);

    let reject_cfg = SysExBufferConfig {
        ring_capacity_bytes: 6,
        max_frame_bytes: 6,
        max_completed_frames: 4,
        high_watermark_percent: 50,
        idle_timeout_us: 100_000,
        total_timeout_us: 500_000,
        backpressure_policy: BackpressurePolicy::RejectIncoming,
    };
    let mut reject_buf =
        match SysExChunkReassemblyBuffer::new(reject_cfg, ManufacturerRouter::new()) {
            Ok(b) => b,
            Err(err) => {
                assert!(false, "初始化拒绝策略失败：{}", err);
                loop {}
            }
        };
    reject_buf.ingest_chunk(AudioBlockChunk {
        block_index: 1,
        sample_offset: 0,
        timestamp_us: 10,
        bytes: &[0xF0, 0x41, 0x01, 0x02, 0x03, 0xF7],
    });
    assert_eq!(reject_buf.pressure_level(), PressureLevel::HighWatermark);
    reject_buf.ingest_chunk(AudioBlockChunk {
        block_index: 2,
        sample_offset: 0,
        timestamp_us: 20,
        bytes: &[0xF0, 0x42, 0x01, 0x02, 0x03, 0xF7],
    });
    assert!(reject_buf.telemetry().rejected_bytes >= 1);

    let abort_cfg = SysExBufferConfig {
        ring_capacity_bytes: 6,
        max_frame_bytes: 6,
        max_completed_frames: 1,
        high_watermark_percent: 50,
        idle_timeout_us: 100_000,
        total_timeout_us: 500_000,
        backpressure_policy: BackpressurePolicy::AbortActiveFrame,
    };
    let mut abort_buf = match SysExChunkReassemblyBuffer::new(abort_cfg, ManufacturerRouter::new())
    {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "初始化中止策略失败：{}", err);
            loop {}
        }
    };
    abort_buf.ingest_chunk(AudioBlockChunk {
        block_index: 1,
        sample_offset: 0,
        timestamp_us: 10,
        bytes: &[0xF0, 0x41, 0x01, 0xF7, 0xF0, 0x42, 0x02, 0xF7],
    });
    assert_eq!(abort_buf.telemetry().aborted_frames, 1);
}

#[test]
fn framing_anomalies_and_ring_buffer_primitives() {
    let mut buf = build_default_buffer(ManufacturerRouter::new());
    buf.ingest_chunk(AudioBlockChunk {
        block_index: 1,
        sample_offset: 4,
        timestamp_us: 100,
        bytes: &[
            0x22, 0xF7, 0xF0, 0x41, 0x10, 0xF0, 0x42, 0x20, 0x90, 0xF0, 0x43, 0x30, 0xF7,
        ],
    });

    let frame = pop_frame_or_fail(&mut buf);
    assert_eq!(frame.manufacturer, ManufacturerId::Standard(0x43));
    assert_eq!(frame.payload, vec![0x43, 0x30]);

    let tel = buf.telemetry();
    assert_eq!(tel.stray_data_bytes, 1);
    assert_eq!(tel.orphan_eox_count, 1);
    assert_eq!(tel.aborted_frames, 2);

    let diags = buf.drain_diagnostics();
    assert_eq!(diags.len(), 4);
    assert_eq!(diags[0].kind, SysExDiagnosticKind::StrayDataByteIgnored);
    assert_eq!(diags[1].kind, SysExDiagnosticKind::OrphanEndOfExclusive);
    assert_eq!(
        diags[2].kind,
        SysExDiagnosticKind::NestedStartAbortedPrevious
    );
    assert_eq!(diags[3].kind, SysExDiagnosticKind::InterruptedByStatusByte);

    assert!(ByteRingBuffer::new(0).is_err());
    let mut ring = match ByteRingBuffer::new(4) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "创建环形缓冲失败：{}", err);
            loop {}
        }
    };
    assert!(ring.is_empty());
    assert_eq!(ring.capacity(), 4);
    assert!(ring.push_byte(1).is_ok());
    assert!(ring.push_byte(2).is_ok());
    assert!(ring.push_byte(3).is_ok());
    assert_eq!(ring.len(), 3);
    assert_eq!(ring.discard_head(1), 1);
    assert!(ring.push_byte(4).is_ok());
    assert!(ring.push_byte(5).is_ok());
    assert!(ring.push_byte(6).is_err());
    assert_eq!(ring.copy_tail(2), vec![4, 5]);
    assert_eq!(ring.discard_tail(1), 1);
    assert_eq!(ring.pop_exact(3), Ok(vec![2, 3, 4]));
    assert!(ring.pop_exact(1).is_err());

    for byte in 0xF8u8..=0xFFu8 {
        let kind = match RealtimeMessageKind::from_status_byte(byte) {
            Some(k) => k,
            None => {
                assert!(false, "实时字节解析失败");
                loop {}
            }
        };
        assert_eq!(kind.as_byte(), byte);
        assert!(!kind.label_zh().is_empty());
    }
    assert!(RealtimeMessageKind::from_status_byte(0xF7).is_none());

    let err_samples = [
        SysExSpecError::InvalidConfig("测试".to_string()),
        SysExSpecError::RingCapacityExhausted {
            required: 4,
            available: 2,
        },
        SysExSpecError::FrameSizeExceeded {
            limit: 8,
            attempted: 9,
        },
        SysExSpecError::CompletedQueueFull { limit: 2 },
        SysExSpecError::MalformedManufacturerId { payload_len: 0 },
        SysExSpecError::NonRealtimeStatusInFrame {
            status: 0x90,
            active_bytes: 3,
        },
        SysExSpecError::OrphanEndOfExclusive {
            block_index: 1,
            sample_offset: 0,
        },
        SysExSpecError::ActiveFrameTimedOut {
            reason_zh: "分片空闲超时",
            elapsed_us: 100,
            discarded_bytes: 2,
        },
        SysExSpecError::FingerprintMismatch {
            wanted_fnv64: 1,
            actual_fnv64: 2,
        },
        SysExSpecError::ChecksumMismatch {
            wanted_fnv32: 1,
            actual_fnv32: 2,
        },
    ];
    for err in &err_samples {
        assert!(!err.to_string().is_empty());
    }
}
