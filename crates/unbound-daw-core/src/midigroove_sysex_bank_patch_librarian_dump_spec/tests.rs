use std::collections::BTreeSet;

use super::{
    ChecksumAlgorithm, ManufacturerId, ManufacturerKind, PatchAddress, PatchRecord,
    SysexBankSnapshot, SysexError, SysexFrame, ThrottleConfig, append_checksum, compute_checksum,
    compute_roland_checksum, compute_wire_time_us, compute_xor_checksum, compute_yamaha_checksum,
    decode_7bit_packed, diff_patches, encode_7bit_packed, plan_bulk_transfer,
    recommend_packet_delay_us, simulate_receiver_buffer, verify_frame_checksum,
};

fn sample_patch(bank: u8, slot: u8, name: &str, data: Vec<u8>, version: u32) -> PatchRecord {
    let mut tags = BTreeSet::new();
    tags.insert("主音".to_string());
    PatchRecord {
        address: PatchAddress::new(bank, slot),
        name: name.to_string(),
        manufacturer: ManufacturerId::OneByte(0x41),
        model_id: vec![0x42, 0x12],
        version,
        tags,
        data,
        checksum_algorithm: ChecksumAlgorithm::Roland,
    }
}

#[test]
fn manufacturer_id_one_and_three_byte_recognition() {
    let (roland, len1) = match ManufacturerId::parse(&[0x41, 0x10]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(len1, 1);
    assert_eq!(roland.kind(), ManufacturerKind::Roland);
    assert_eq!(roland.display_name_zh(), "Roland");

    let (yamaha, _) = match ManufacturerId::parse(&[0x43, 0x00]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(yamaha.kind(), ManufacturerKind::Yamaha);

    let (novation, len3) = match ManufacturerId::parse(&[0x00, 0x20, 0x29, 0x01]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(len3, 3);
    assert_eq!(novation.kind(), ManufacturerKind::Novation);
    assert_eq!(novation.display_name_zh(), "Novation");

    let (elektron, _) = match ManufacturerId::parse(&[0x00, 0x20, 0x3C]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(elektron.kind(), ManufacturerKind::Elektron);

    assert_eq!(
        ManufacturerId::parse(&[0x00, 0x20]),
        Err(SysexError::TruncatedManufacturerId)
    );
    assert_eq!(
        ManufacturerId::parse(&[]),
        Err(SysexError::TruncatedManufacturerId)
    );
}

#[test]
fn sysex_frame_boundary_and_stream_parsing() {
    let raw = vec![0xF0, 0x41, 0x10, 0x42, 0x12, 0x01, 0x02, 0xF7];
    let frame = match SysexFrame::parse(&raw) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(frame.manufacturer(), ManufacturerId::OneByte(0x41));
    assert_eq!(frame.payload(), &[0x10, 0x42, 0x12, 0x01, 0x02]);
    assert_eq!(frame.total_bytes(), raw.len());

    assert_eq!(
        SysexFrame::parse(&[0xF0, 0xF7]),
        Err(SysexError::FrameTooShort {
            actual: 2,
            min_required: 3
        })
    );
    assert_eq!(
        SysexFrame::parse(&[0x90, 0x41, 0xF7]),
        Err(SysexError::MissingStartByte { actual: 0x90 })
    );
    assert_eq!(
        SysexFrame::parse(&[0xF0, 0x41, 0x01]),
        Err(SysexError::MissingEndByte { actual: 0x01 })
    );
    assert_eq!(
        SysexFrame::parse(&[0xF0, 0x41, 0x80, 0xF7]),
        Err(SysexError::InvalidDataByte {
            offset: 2,
            byte: 0x80
        })
    );

    let stream = vec![0xF0, 0x41, 0x01, 0xF8, 0x02, 0xF7, 0xF0, 0x43, 0x05, 0xF7];
    let frames = match SysexFrame::parse_stream(&stream, true) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].payload(), &[0x01, 0x02]);
    assert_eq!(frames[1].manufacturer().kind(), ManufacturerKind::Yamaha);

    let nested = vec![0xF0, 0x41, 0xF0, 0x42, 0xF7];
    assert_eq!(
        SysexFrame::parse_stream(&nested, true),
        Err(SysexError::NestedStartByte { offset: 2 })
    );

    let unterminated = vec![0xF0, 0x41, 0x02, 0x03];
    assert_eq!(
        SysexFrame::parse_stream(&unterminated, true),
        Err(SysexError::UnterminatedFrame { start_offset: 0 })
    );
}

#[test]
fn roland_yamaha_xor_checksums_and_frame_verify() {
    let data = [0x40u8, 0x00, 0x7F, 0x00];
    let roland = compute_roland_checksum(&data);
    let yamaha = compute_yamaha_checksum(&data);
    assert_eq!(roland, 0x41);
    assert_eq!(yamaha, 0x41);
    assert_eq!(
        compute_xor_checksum(&[0x12, 0x34, 0x56]),
        0x12 ^ 0x34 ^ 0x56
    );

    assert_eq!(compute_roland_checksum(&[0x00, 0x00]), 0x00);
    assert_eq!(compute_yamaha_checksum(&[0x00, 0x00]), 0x00);
    assert_eq!(compute_checksum(ChecksumAlgorithm::None, &data), Ok(None));

    let payload = match append_checksum(ChecksumAlgorithm::Roland, &data) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let frame = match SysexFrame::build(ManufacturerId::OneByte(0x41), &payload) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        verify_frame_checksum(&frame, ChecksumAlgorithm::Roland, 0, 1),
        Ok(true)
    );

    let mut bad_payload = payload.clone();
    if let Some(last) = bad_payload.last_mut() {
        *last = (*last + 1) & 0x7F;
    }
    let bad_frame = match SysexFrame::build(ManufacturerId::OneByte(0x41), &bad_payload) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(matches!(
        verify_frame_checksum(&bad_frame, ChecksumAlgorithm::Roland, 0, 1),
        Err(SysexError::ChecksumMismatch { .. })
    ));
}

#[test]
fn seven_bit_packed_roundtrip() {
    let original = vec![0x00, 0x7F, 0x80, 0xFF, 0x55, 0xAA, 0x12, 0x34, 0x99, 0xFE];
    let packed = encode_7bit_packed(&original);
    assert!(packed.iter().all(|&b| b <= 0x7F));
    let decoded = match decode_7bit_packed(&packed) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(decoded, original);

    assert!(matches!(
        decode_7bit_packed(&[0x00]),
        Err(SysexError::InvalidPackedLength { actual: 1 })
    ));
    assert!(matches!(
        decode_7bit_packed(&[0x00, 0x81]),
        Err(SysexError::InvalidDataByte {
            offset: 1,
            byte: 0x81
        })
    ));
}

#[test]
fn throttle_plan_and_buffer_simulation() {
    let config = ThrottleConfig::default_midi1();
    let wire_us = match compute_wire_time_us(256, config.drain_rate_bytes_per_sec) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(wire_us >= 81_920);
    let delay_us = match recommend_packet_delay_us(256, &config) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(delay_us >= config.min_inter_packet_delay_us);

    let big_payload = vec![0x15u8; 600];
    let frame = match SysexFrame::build(ManufacturerId::OneByte(0x43), &big_payload) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let plan = match plan_bulk_transfer(&[frame], &config) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(plan.packets.len(), 3);
    assert_eq!(plan.total_bytes, 603);
    assert!(!plan.overflow_risk);

    let tight = ThrottleConfig {
        max_packet_bytes: 128,
        min_inter_packet_delay_us: 1_000,
        hardware_buffer_bytes: 64,
        safety_margin_percent: 0,
        drain_rate_bytes_per_sec: 3_125,
        high_watermark_percent: 80,
    };
    let report = match simulate_receiver_buffer(&plan, &tight) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(report.overflow_events > 0);
    assert!(report.recommended_extra_delay_us > 0);
}

#[test]
fn bank_librarian_and_version_diffing() {
    let mut bank_v1 = SysexBankSnapshot::new("主合成器音色库".to_string(), 1);
    let p1 = sample_patch(0, 0, "钢琴 A", vec![0x01, 0x02, 0x03, 0x04], 1);
    let p2 = sample_patch(0, 1, "弦乐 B", vec![0x10, 0x20, 0x30], 1);
    assert_eq!(bank_v1.insert_patch(p1.clone()), Ok(()));
    assert_eq!(bank_v1.insert_patch(p2.clone()), Ok(()));
    assert_eq!(
        bank_v1.insert_patch(p1.clone()),
        Err(SysexError::PatchAddressConflict { bank: 0, slot: 0 })
    );
    assert_eq!(bank_v1.verify_all_frames(), Ok(2));
    assert_eq!(
        bank_v1
            .filter_by_manufacturer(ManufacturerKind::Roland)
            .len(),
        2
    );
    assert_eq!(bank_v1.filter_by_tag("主音").len(), 2);

    let mut bank_v2 = bank_v1.clone();
    bank_v2.revision = 2;
    let mut p1_mod = p1.clone();
    p1_mod.name = "钢琴 A 改进".to_string();
    p1_mod.version = 2;
    p1_mod.data = vec![0x01, 0x09, 0x0A, 0x04, 0x05];
    p1_mod.tags.insert("明亮".to_string());
    bank_v2.upsert_patch(p1_mod.clone());
    assert!(bank_v2.remove_patch(PatchAddress::new(0, 1)).is_ok());
    let p3 = sample_patch(1, 0, "贝斯 C", vec![0x22, 0x33], 1);
    assert_eq!(bank_v2.insert_patch(p3), Ok(()));

    let single_diff = diff_patches(&p1, &p1_mod);
    assert!(!single_diff.is_empty());
    assert_eq!(single_diff.changes.len(), 2);
    assert_eq!(single_diff.spans.len(), 2);
    assert!(single_diff.tags_added.contains("明亮"));

    let bank_diff = bank_v1.diff_against(&bank_v2);
    assert!(!bank_diff.is_empty());
    assert_eq!(bank_diff.added.len(), 1);
    assert_eq!(bank_diff.removed.len(), 1);
    assert_eq!(bank_diff.modified.len(), 1);
    assert_eq!(bank_diff.unchanged_count, 0);

    let plan = match bank_v2.plan_bulk_dump(&ThrottleConfig::default_midi1()) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(plan.packets.len(), 2);
    assert!(plan.total_duration_us > 0);
}
