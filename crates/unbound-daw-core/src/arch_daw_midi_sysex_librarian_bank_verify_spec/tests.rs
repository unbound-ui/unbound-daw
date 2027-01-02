use super::*;

fn sample_identity() -> DeviceIdentity {
    DeviceIdentity {
        manufacturer_id: ManufacturerId::ThreeByte([0x00, 0x20, 0x33]),
        device_id: 0x10,
        family_id: 0x0102,
        model_id: 0x0304,
        firmware_revision: 0x0201,
    }
}

fn sample_bank(bank_id: u16, write_protected: bool) -> SoundBank {
    let mut bank = match SoundBank::new(
        bank_id,
        "主合成器音色库",
        sample_identity(),
        write_protected,
    ) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "创建测试音色库失败：{e}");
            unreachable_fallback_bank()
        }
    };
    let p0 = PatchRecord::new(
        0,
        "温暖模拟铺底",
        "铺底",
        vec![0x00, 0x7F, 0x80, 0xFF, 0x55, 0xAA, 0x12, 0x99],
    );
    let p1 = PatchRecord::new(1, "明亮主音锯齿", "主音", (0u8..=200).collect());
    assert!(p0.is_ok());
    assert!(p1.is_ok());
    if let Ok(patch) = p0 {
        assert!(bank.insert_patch(patch).is_ok());
    }
    if let Ok(patch) = p1 {
        assert!(bank.insert_patch(patch).is_ok());
    }
    bank
}

fn unreachable_fallback_bank() -> SoundBank {
    SoundBank {
        bank_id: 0,
        name: String::from("回退"),
        identity: sample_identity(),
        format_version: 1,
        write_protected: false,
        patches: BTreeMap::new(),
    }
}

#[test]
fn test_7bit_packing_and_checksum_algorithms() {
    let raw: Vec<u8> = (0u8..=255).collect();
    let packed = encode_7bit_packed(&raw);
    assert!(validate_7bit_data(&packed).is_ok());
    let decoded = decode_7bit_packed(&packed);
    assert_eq!(decoded, Ok(raw.clone()));

    let algos = [
        ChecksumAlgorithm::RolandSevenBit,
        ChecksumAlgorithm::YamahaTwosComplement,
        ChecksumAlgorithm::AdditiveSevenBit,
        ChecksumAlgorithm::XorSevenBit,
        ChecksumAlgorithm::Fnv1a32Fold7,
    ];
    for algo in algos {
        let code = algo.code();
        assert_eq!(ChecksumAlgorithm::from_code(code), Ok(algo));
        assert!(!algo.name_zh().is_empty());
        let sum = compute_checksum_byte(algo, &packed);
        assert!(sum <= 0x7F);
    }
    assert!(ChecksumAlgorithm::from_code(99).is_err());
    assert!(decode_7bit_packed(&[0x80, 0x01]).is_err());
    assert!(decode_7bit_packed(&[0x00]).is_err());
}

#[test]
fn test_manufacturer_and_identity_validation() {
    let one = ManufacturerId::OneByte(0x41);
    assert!(one.validate().is_ok());
    assert_eq!(one.label(), "41");
    assert_eq!(one.to_bytes(), vec![0x41]);

    let three = ManufacturerId::ThreeByte([0x00, 0x20, 0x33]);
    assert!(three.validate().is_ok());
    assert_eq!(three.label(), "00-20-33");
    assert_eq!(
        ManufacturerId::from_slice(&[0x00, 0x20, 0x33]),
        Ok((three, 3))
    );
    assert_eq!(ManufacturerId::from_slice(&[0x41, 0x10]), Ok((one, 1)));

    assert!(ManufacturerId::OneByte(0x00).validate().is_err());
    assert!(ManufacturerId::OneByte(0x80).validate().is_err());
    assert!(
        ManufacturerId::ThreeByte([0x01, 0x20, 0x33])
            .validate()
            .is_err()
    );
    assert!(
        ManufacturerId::ThreeByte([0x00, 0x80, 0x33])
            .validate()
            .is_err()
    );
    assert!(
        ManufacturerId::ThreeByte([0x00, 0x00, 0x00])
            .validate()
            .is_err()
    );
    assert!(ManufacturerId::from_slice(&[]).is_err());
    assert!(ManufacturerId::from_slice(&[0x00, 0x20]).is_err());

    let mut bad_id = sample_identity();
    bad_id.device_id = 0x81;
    assert!(bad_id.validate().is_err());
    assert!(sample_identity().matches_device_id(0x7F));
    assert!(sample_identity().matches_device_id(0x10));
    assert!(!sample_identity().matches_device_id(0x11));
}

#[test]
fn test_packetize_out_of_order_reassemble_and_snapshot() {
    let bank = sample_bank(3, false);
    let expected_fp = bank.fingerprint();
    assert!(expected_fp.is_ok());
    let expected_raw = bank.to_payload();
    assert!(expected_raw.is_ok());
    let raw_len = match &expected_raw {
        Ok(v) => v.len() as u32,
        Err(_) => 0,
    };

    let cfg = PacketizationConfig {
        chunk_payload_bytes: 32,
        max_packet_bytes: 256,
        max_packets_per_bank: 256,
        checksum_algorithm: ChecksumAlgorithm::RolandSevenBit,
        min_inter_packet_delay_ms: 10,
    };
    let packets = packetize_bank(&bank, 42, cfg);
    assert!(packets.is_ok());
    let packets = match packets {
        Ok(p) => p,
        Err(_) => Vec::new(),
    };
    assert!(packets.len() >= 3);

    let mut session = match BankReceiveSession::open(
        42,
        3,
        sample_identity(),
        packets.len() as u16,
        raw_len,
        2,
    ) {
        Ok(s) => s,
        Err(_) => return,
    };

    for packet in packets.iter().rev() {
        let res = session.ingest_wire_packet(&packet.wire_bytes);
        assert!(res.is_ok());
    }
    assert_eq!(session.received_count(), packets.len());
    assert!(session.missing_packets().is_empty());

    let dup_err = session.ingest_wire_packet(&packets[0].wire_bytes);
    assert!(matches!(dup_err, Err(SysexVerifyError::DuplicatePacket(0))));
    assert_eq!(session.duplicate_count, 1);

    let mut snapshot = session.export_snapshot();
    assert!(snapshot.verify_integrity().is_ok());
    snapshot.bytes[5] ^= 0xFF;
    assert_eq!(
        snapshot.verify_integrity(),
        Err(SysexVerifyError::SnapshotTampered)
    );

    let verified = session.finalize_and_verify(expected_raw.as_ref().ok().map(|v| fnv1a64(v)));
    assert!(verified.is_ok());
    assert_eq!(session.state, SessionState::Verified);

    if let Ok(payload) = verified {
        let receipt = verify_round_trip(&bank, &payload);
        assert!(receipt.is_ok());
        if let Ok(r) = receipt {
            assert!(!r.rollback_required);
            assert!(r.diffs.is_empty());
            let report = audit_librarian_transfers(
                &[r],
                session.checksum_error_count,
                session.duplicate_count,
            );
            assert_eq!(report.verified_banks, 1);
            assert_eq!(report.failed_banks, 0);
            assert!(report.summary_zh.contains("共核对 1 个音色库"));
        }
    }
}

#[test]
fn test_corrupted_packet_retransmit_and_retry_limit() {
    let bank = sample_bank(7, false);
    let cfg = PacketizationConfig::studio_default();
    let packets = match packetize_bank(&bank, 9, cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let raw_len = match bank.to_payload() {
        Ok(v) => v.len() as u32,
        Err(_) => return,
    };
    let mut session =
        match BankReceiveSession::open(9, 7, sample_identity(), packets.len() as u16, raw_len, 2) {
            Ok(s) => s,
            Err(_) => return,
        };

    let mut bad = packets[0].wire_bytes.clone();
    let last_payload_idx = bad.len() - 3;
    bad[last_payload_idx] ^= 0x01;
    let err1 = session.ingest_wire_packet(&bad);
    assert!(matches!(
        err1,
        Err(SysexVerifyError::ChecksumMismatch {
            packet_index: 0,
            ..
        })
    ));
    assert!(session.retransmit_request_indices().contains(&0));

    assert!(session.ingest_wire_packet(&packets[0].wire_bytes).is_ok());
    assert_eq!(session.checksum_error_count, 1);
    assert_eq!(session.total_retries(), 1);

    let mut session2 = match BankReceiveSession::open(
        10,
        7,
        sample_identity(),
        packets.len() as u16,
        raw_len,
        1,
    ) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(matches!(
        session2.ingest_wire_packet(&bad),
        Err(SysexVerifyError::ChecksumMismatch {
            packet_index: 0,
            ..
        })
    ));
    assert!(matches!(
        session2.ingest_wire_packet(&bad),
        Err(SysexVerifyError::RetryLimitExceeded {
            packet_index: 0,
            ..
        })
    ));
    assert_eq!(session2.state, SessionState::Failed);
}

#[test]
fn test_safe_return_plan_and_guards() {
    let factory = sample_bank(1, true);
    let cfg = PacketizationConfig::studio_default();
    let packets = match packetize_bank(&factory, 1, cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let profile = DeviceSafetyProfile::hardware_safe_default();

    assert_eq!(
        build_safe_return_plan(&factory, &packets, profile, 10, true),
        Err(SysexVerifyError::FactoryWriteProtected(1))
    );

    let user_bank = sample_bank(2, false);
    assert_eq!(
        build_safe_return_plan(&user_bank, &packets, profile, 10, false),
        Err(SysexVerifyError::BackupRequiredBeforeWrite)
    );
    assert!(matches!(
        build_safe_return_plan(&user_bank, &packets, profile, 2, true),
        Err(SysexVerifyError::UnsafeInterPacketDelay { .. })
    ));

    let plan = build_safe_return_plan(&user_bank, &packets, profile, 15, true);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.total_packets, packets.len());
        assert!(p.effective_bandwidth_bps <= profile.max_bandwidth_bps);
        assert!(p.backup_confirmed);
    }

    let mut modified = user_bank.clone();
    if let Some(patch) = modified.patches.get_mut(&0) {
        patch.data[0] ^= 0x7F;
    }
    let extra = PatchRecord::new(9, "新增音色", "特效", vec![1, 2, 3]);
    if let Ok(p) = extra {
        assert!(modified.insert_patch(p).is_ok());
    }
    let diffs = diff_sound_banks(&user_bank, &modified);
    assert_eq!(diffs.len(), 2);
    assert_eq!(diffs[0].kind, PatchDiffKind::DataChanged);
    assert_eq!(diffs[1].kind, PatchDiffKind::ExtraInReadback);
}

#[test]
fn test_frame_errors_and_abort_and_chinese_messages() {
    assert_eq!(
        SysexBankPacket::decode(&[]),
        Err(SysexVerifyError::EmptyMessage)
    );
    assert_eq!(
        SysexBankPacket::decode(&[0x00, 0xF7]),
        Err(SysexVerifyError::InvalidStartByte(0x00))
    );
    assert_eq!(
        SysexBankPacket::decode(&[0xF0, 0x00]),
        Err(SysexVerifyError::InvalidEndByte(0x00))
    );

    let bank = sample_bank(5, false);
    let raw_len = match bank.to_payload() {
        Ok(v) => v.len() as u32,
        Err(_) => return,
    };
    let mut session = match BankReceiveSession::open(5, 5, sample_identity(), 2, raw_len, 2) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(session.abort().is_ok());
    assert_eq!(session.state, SessionState::Aborted);
    assert_eq!(
        session.finalize_and_verify(None),
        Err(SysexVerifyError::SessionAborted)
    );

    let sample_errors = [
        SysexVerifyError::EmptyMessage,
        SysexVerifyError::EmptyBankPayload,
        SysexVerifyError::InvalidBankHeader,
        SysexVerifyError::SessionNotOpen,
        SysexVerifyError::SessionAlreadyComplete,
        SysexVerifyError::SessionAborted,
        SysexVerifyError::BackupRequiredBeforeWrite,
        SysexVerifyError::SnapshotTampered,
    ];
    for err in sample_errors {
        let msg = format!("{err}");
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
