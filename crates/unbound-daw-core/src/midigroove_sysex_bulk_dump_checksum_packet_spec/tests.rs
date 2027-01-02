use super::*;

#[test]
fn parse_short_and_extended_manufacturer_ids() {
    let short_raw = [0xF0, 0x41, 0x10, 0x42, 0x12, 0xF7];
    let frame = match SysexFrame::parse(&short_raw) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "解析短厂商 ID 失败：{e}");
            return;
        }
    };
    assert_eq!(frame.manufacturer_id(), ManufacturerId::roland());
    assert_eq!(frame.payload(), &[0x10, 0x42, 0x12]);
    assert_eq!(frame.encode(), Ok(short_raw.to_vec()));

    let ext_raw = [0xF0, 0x00, 0x20, 0x33, 0x01, 0x02, 0xF7];
    let ext_frame = match SysexFrame::parse(&ext_raw) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "解析扩展厂商 ID 失败：{e}");
            return;
        }
    };
    assert_eq!(
        ext_frame.manufacturer_id(),
        ManufacturerId::Extended([0x00, 0x20, 0x33])
    );
    assert_eq!(ext_frame.payload(), &[0x01, 0x02]);
    assert_eq!(ext_frame.encode(), Ok(ext_raw.to_vec()));
}

#[test]
fn reject_invalid_frame_boundaries_and_non_7bit_bytes() {
    assert_eq!(SysexFrame::parse(&[]), Err(SysexBulkDumpError::EmptyFrame));
    assert_eq!(
        SysexFrame::parse(&[0x41, 0x01, 0xF7]),
        Err(SysexBulkDumpError::MissingStartByte { found: 0x41 })
    );
    assert_eq!(
        SysexFrame::parse(&[0xF0, 0x41, 0x01]),
        Err(SysexBulkDumpError::MissingEndByte { found: 0x01 })
    );
    assert_eq!(
        SysexFrame::parse(&[0xF0, 0x41, 0xF7, 0x01, 0xF7]),
        Err(SysexBulkDumpError::PrematureEndByte { index: 2 })
    );
    assert_eq!(
        SysexFrame::parse(&[0xF0, 0x41, 0x80, 0xF7]),
        Err(SysexBulkDumpError::InvalidDataByte {
            index: 2,
            value: 0x80
        })
    );
    assert_eq!(
        SysexFrame::parse(&[0xF0, 0x00, 0x20, 0xF7]),
        Err(SysexBulkDumpError::TruncatedManufacturerId)
    );
}

#[test]
fn roland_and_yamaha_checksums_match_spec() {
    let roland_data = [0x40, 0x00, 0x7F, 0x00];
    let roland_cs = match ChecksumAlgorithm::RolandTwosComplement.compute(&roland_data) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "计算 Roland 校验和失败：{e}");
            return;
        }
    };
    assert_eq!(roland_cs, 0x41);
    assert_eq!(
        ChecksumAlgorithm::RolandTwosComplement.verify(&roland_data, roland_cs),
        Ok(())
    );
    assert_eq!(
        ChecksumAlgorithm::verify_roland_zero_sum(&roland_data, roland_cs),
        Ok(())
    );
    assert!(matches!(
        ChecksumAlgorithm::verify_roland_zero_sum(&roland_data, 0x40),
        Err(SysexBulkDumpError::ChecksumMismatch {
            target: 0x41,
            actual: 0x40
        })
    ));

    let yamaha_data = [0x10, 0x20, 0x30, 0x40];
    let yamaha_sum = match ChecksumAlgorithm::YamahaSum7Bit.compute(&yamaha_data) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "计算 Yamaha 7-bit 和校验失败：{e}");
            return;
        }
    };
    assert_eq!(yamaha_sum, 0x20);
    assert_eq!(
        ChecksumAlgorithm::YamahaSum7Bit.verify(&yamaha_data, 0x20),
        Ok(())
    );

    let yamaha_twos = match ChecksumAlgorithm::YamahaTwosComplement.compute(&yamaha_data) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "计算 Yamaha 补码校验失败：{e}");
            return;
        }
    };
    assert_eq!(yamaha_twos, 0x60);
    assert_eq!(
        ChecksumAlgorithm::YamahaSum7Bit.compute(&[]),
        Err(SysexBulkDumpError::ChecksumRangeEmpty)
    );
}

#[test]
fn build_and_verify_throttled_bulk_dump_plan() {
    let profile = HardwareThrottleProfile::vintage_synth();
    let payload: Vec<u8> = (0u8..130).map(|i| i & 0x7F).collect();
    let plan = match BulkDumpPlan::build(
        ManufacturerId::roland(),
        0x10,
        ChecksumAlgorithm::RolandTwosComplement,
        &payload,
        &profile,
    ) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "构建分包计划失败：{e}");
            return;
        }
    };
    assert_eq!(plan.packet_count(), 3);
    assert_eq!(plan.total_payload_bytes(), 130);
    assert_eq!(plan.verify_all(), Ok(()));

    let p0 = match plan.packet(0) {
        Some(p) => p,
        None => {
            assert!(false, "缺少第 0 包");
            return;
        }
    };
    let p2 = match plan.packet(2) {
        Some(p) => p,
        None => {
            assert!(false, "缺少第 2 包");
            return;
        }
    };
    assert_eq!(p0.scheduled_delay_ms(), 50);
    assert_eq!(p0.data().len(), 64);
    assert_eq!(p2.scheduled_delay_ms(), 0);
    assert_eq!(p2.data().len(), 2);
    assert!(plan.total_estimated_duration_ms() >= 100);
}

#[test]
fn handshake_signal_roundtrip_and_errors() {
    let signals = [
        HandshakeSignal::Ack {
            device_id: 0x05,
            packet_number: 0x01,
        },
        HandshakeSignal::Nak {
            device_id: 0x05,
            packet_number: 0x02,
        },
        HandshakeSignal::Cancel {
            device_id: 0x05,
            packet_number: 0x03,
        },
        HandshakeSignal::Wait {
            device_id: 0x05,
            packet_number: 0x04,
        },
        HandshakeSignal::Eof {
            device_id: 0x05,
            packet_number: 0x05,
        },
    ];
    for sig in signals {
        let encoded = match sig.encode() {
            Ok(b) => b,
            Err(e) => {
                assert!(false, "编码握手信号失败：{e}");
                return;
            }
        };
        assert_eq!(HandshakeSignal::parse(&encoded), Ok(sig));
    }
    let bad = [0xF0, 0x7E, 0x01, 0x22, 0x00, 0xF7];
    assert_eq!(
        HandshakeSignal::parse(&bad),
        Err(SysexBulkDumpError::InvalidHandshakeOpcode { value: 0x22 })
    );
}

#[test]
fn handshake_session_handles_ack_nak_wait_timeout_and_cancel() {
    let profile = match HardwareThrottleProfile::new(String::from("测试节流"), 64, 25, 400, 2) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "创建测试配置失败：{e}");
            return;
        }
    };

    let mut session = match BulkDumpSession::new(0x01, 2, &profile) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建会话失败：{e}");
            return;
        }
    };
    assert_eq!(
        session.start(),
        Ok(TransferAction::SendPacket {
            packet_index: 0,
            packet_number: 0,
            attempt: 1,
            delay_before_ms: 0
        })
    );
    assert_eq!(
        session.on_signal(HandshakeSignal::Wait {
            device_id: 0x01,
            packet_number: 0
        }),
        Ok(TransferAction::HoldForWait {
            packet_number: 0,
            extra_delay_ms: 200
        })
    );
    assert_eq!(
        session.on_signal(HandshakeSignal::Nak {
            device_id: 0x01,
            packet_number: 0
        }),
        Ok(TransferAction::SendPacket {
            packet_index: 0,
            packet_number: 0,
            attempt: 2,
            delay_before_ms: 25
        })
    );
    assert_eq!(session.retry_count(0), 1);
    assert_eq!(
        session.on_signal(HandshakeSignal::Ack {
            device_id: 0x01,
            packet_number: 0
        }),
        Ok(TransferAction::SendPacket {
            packet_index: 1,
            packet_number: 1,
            attempt: 1,
            delay_before_ms: 25
        })
    );
    assert_eq!(
        session.on_signal(HandshakeSignal::Ack {
            device_id: 0x01,
            packet_number: 1
        }),
        Ok(TransferAction::Complete {
            packets_acknowledged: 2
        })
    );
    assert!(session.is_finished());
    assert_eq!(session.acknowledged_count(), 2);

    let mut cancel_session = match BulkDumpSession::new(0x02, 2, &profile) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建取消测试会话失败：{e}");
            return;
        }
    };
    let _ = cancel_session.start();
    assert!(matches!(
        cancel_session.on_signal(HandshakeSignal::Cancel {
            device_id: 0x02,
            packet_number: 0
        }),
        Ok(TransferAction::Abort { .. })
    ));
    assert!(matches!(
        cancel_session.state(),
        TransferState::Cancelled {
            at_packet_number: 0,
            ..
        }
    ));

    let mut timeout_session = match BulkDumpSession::new(0x03, 1, &profile) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建超时测试会话失败：{e}");
            return;
        }
    };
    let _ = timeout_session.start();
    assert!(matches!(
        timeout_session.on_timeout(),
        Ok(TransferAction::SendPacket { attempt: 2, .. })
    ));
    assert!(matches!(
        timeout_session.on_timeout(),
        Ok(TransferAction::SendPacket { attempt: 3, .. })
    ));
    assert!(matches!(
        timeout_session.on_timeout(),
        Ok(TransferAction::Abort { .. })
    ));
    assert!(matches!(
        timeout_session.state(),
        TransferState::Failed {
            at_packet_number: 0,
            ..
        }
    ));
}
