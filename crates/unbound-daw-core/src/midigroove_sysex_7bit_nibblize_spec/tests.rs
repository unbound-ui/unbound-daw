use super::{
    ChecksumKind, ManufacturerId, NibbleOrder, SysexFrame, SysexSpecError, audit_sysex_frames,
    compute_roland_checksum, compute_yamaha_checksum, decode_sysex_frame, denibblize_bytes,
    encode_sysex_frame, known_manufacturer_catalog, max_sysex_frame_bytes, nibblize_bytes,
    pack_8bit_to_7bit, sysex_end_byte, sysex_start_byte, unpack_7bit_to_8bit,
    validate_seven_bit_slice, verify_checksum,
};

#[test]
fn framing_constants_match_midi_spec() {
    assert_eq!(sysex_start_byte(), 0xF0);
    assert_eq!(sysex_end_byte(), 0xF7);
    assert_eq!(max_sysex_frame_bytes(), 65_536);
}

#[test]
fn manufacturer_id_one_and_three_byte_validation() {
    let roland = ManufacturerId::from_single(0x41);
    assert_eq!(roland, Ok(ManufacturerId::OneByte(0x41)));
    if let Ok(id) = roland {
        assert_eq!(id.encoded_len(), 1);
        assert_eq!(id.known_name(), Some("Roland"));
        assert!(!id.is_universal());
    }

    assert!(matches!(
        ManufacturerId::from_single(0x00),
        Err(SysexSpecError::InvalidManufacturerId { .. })
    ));
    assert!(matches!(
        ManufacturerId::from_single(0x80),
        Err(SysexSpecError::NonSevenBitByte {
            index: 0,
            value: 0x80
        })
    ));

    let arturia = ManufacturerId::from_extended(0x20, 0x6B);
    assert_eq!(arturia, Ok(ManufacturerId::ThreeByte([0x00, 0x20, 0x6B])));
    if let Ok(id) = arturia {
        assert_eq!(id.encoded_len(), 3);
        assert_eq!(id.known_name(), Some("Arturia"));
    }

    assert!(matches!(
        ManufacturerId::from_extended(0x00, 0x00),
        Err(SysexSpecError::InvalidManufacturerId { .. })
    ));
    assert!(matches!(
        ManufacturerId::from_extended(0x80, 0x01),
        Err(SysexSpecError::NonSevenBitByte {
            index: 1,
            value: 0x80
        })
    ));
    assert!(matches!(
        ManufacturerId::from_extended(0x01, 0xFF),
        Err(SysexSpecError::NonSevenBitByte {
            index: 2,
            value: 0xFF
        })
    ));
}

#[test]
fn nibble_roundtrip_high_first_and_low_first() {
    let raw = [0x00_u8, 0x0F, 0x5A, 0xA5, 0x7F, 0x80, 0xFF];
    let hi = nibblize_bytes(&raw, NibbleOrder::HighFirst);
    assert_eq!(
        hi,
        vec![
            0x0, 0x0, 0x0, 0xF, 0x5, 0xA, 0xA, 0x5, 0x7, 0xF, 0x8, 0x0, 0xF, 0xF
        ]
    );
    assert_eq!(
        denibblize_bytes(&hi, NibbleOrder::HighFirst),
        Ok(raw.to_vec())
    );

    let lo = nibblize_bytes(&raw, NibbleOrder::LowFirst);
    assert_eq!(
        lo,
        vec![
            0x0, 0x0, 0xF, 0x0, 0xA, 0x5, 0x5, 0xA, 0xF, 0x7, 0x0, 0x8, 0xF, 0xF
        ]
    );
    assert_eq!(
        denibblize_bytes(&lo, NibbleOrder::LowFirst),
        Ok(raw.to_vec())
    );

    assert!(matches!(
        denibblize_bytes(&[0x01, 0x02, 0x03], NibbleOrder::HighFirst),
        Err(SysexSpecError::OddNibbleLength { actual: 3 })
    ));
    assert!(matches!(
        denibblize_bytes(&[0x01, 0x10], NibbleOrder::HighFirst),
        Err(SysexSpecError::InvalidNibbleValue {
            index: 1,
            value: 0x10
        })
    ));
}

#[test]
fn packed_7bit_roundtrip_handles_full_and_partial_groups() {
    let samples: [&[u8]; 4] = [
        &[],
        &[0x80],
        &[0x00, 0x7F, 0x80, 0xFF, 0x55, 0xAA, 0x01],
        &[0xFF, 0x00, 0x81, 0x7E, 0x90, 0x40, 0xC0, 0xFE, 0x12, 0xAB],
    ];
    for raw in samples {
        let packed = pack_8bit_to_7bit(raw);
        assert_eq!(validate_seven_bit_slice(&packed), Ok(()));
        assert_eq!(unpack_7bit_to_8bit(&packed), Ok(raw.to_vec()));
    }
    assert!(matches!(
        unpack_7bit_to_8bit(&[0x00]),
        Err(SysexSpecError::InvalidPackedGroupTail { remaining: 1 })
    ));
}

#[test]
fn roland_and_yamaha_checksums_match_reference() {
    let roland_data = [0x40_u8, 0x00, 0x7F, 0x00];
    let rc = compute_roland_checksum(&roland_data);
    assert_eq!(rc, Ok(0x41));
    assert_eq!(
        verify_checksum(&roland_data, 0x41, ChecksumKind::Roland),
        Ok(())
    );
    assert!(matches!(
        verify_checksum(&roland_data, 0x42, ChecksumKind::Roland),
        Err(SysexSpecError::ChecksumMismatch {
            expected: 0x41,
            actual: 0x42,
        })
    ));

    let yamaha_data = [0x01_u8, 0x02, 0x03, 0x04];
    let yc = compute_yamaha_checksum(&yamaha_data);
    assert_eq!(yc, Ok(0x76));
    assert_eq!(
        verify_checksum(&yamaha_data, 0x76, ChecksumKind::Yamaha),
        Ok(())
    );

    assert_eq!(compute_roland_checksum(&[0x40, 0x40]), Ok(0x00));
    assert_eq!(compute_yamaha_checksum(&[0x40, 0x40]), Ok(0x00));
}

#[test]
fn sysex_frame_encode_decode_roundtrip_all_modes() {
    let roland_frame = SysexFrame {
        manufacturer: ManufacturerId::OneByte(0x41),
        payload: vec![0x10, 0x42, 0x12, 0x40, 0x00, 0x7F, 0x00],
        checksum_kind: ChecksumKind::Roland,
    };
    let encoded = encode_sysex_frame(&roland_frame);
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        assert_eq!(bytes[0], 0xF0);
        assert_eq!(bytes[bytes.len() - 1], 0xF7);
        assert_eq!(
            decode_sysex_frame(&bytes, ChecksumKind::Roland),
            Ok(roland_frame)
        );
    }

    let ext_frame = SysexFrame {
        manufacturer: ManufacturerId::ThreeByte([0x00, 0x20, 0x29]),
        payload: vec![0x02, 0x0D, 0x00, 0x7F],
        checksum_kind: ChecksumKind::None,
    };
    let encoded_ext = encode_sysex_frame(&ext_frame);
    assert!(encoded_ext.is_ok());
    if let Ok(bytes) = encoded_ext {
        assert_eq!(
            decode_sysex_frame(&bytes, ChecksumKind::None),
            Ok(ext_frame)
        );
    }

    let yamaha_frame = SysexFrame {
        manufacturer: ManufacturerId::OneByte(0x43),
        payload: vec![0x10, 0x4C, 0x00, 0x00, 0x7E, 0x00],
        checksum_kind: ChecksumKind::Yamaha,
    };
    let encoded_ym = encode_sysex_frame(&yamaha_frame);
    assert!(encoded_ym.is_ok());
    if let Ok(bytes) = encoded_ym {
        assert_eq!(
            decode_sysex_frame(&bytes, ChecksumKind::Yamaha),
            Ok(yamaha_frame)
        );
    }
}

#[test]
fn sysex_decode_rejects_invalid_frames_with_chinese_errors() {
    let cases = [
        decode_sysex_frame(&[0xF0, 0xF7], ChecksumKind::None),
        decode_sysex_frame(&[0xE0, 0x41, 0xF7], ChecksumKind::None),
        decode_sysex_frame(&[0xF0, 0x41, 0x00], ChecksumKind::None),
        decode_sysex_frame(&[0xF0, 0x41, 0xF7], ChecksumKind::Roland),
        decode_sysex_frame(&[0xF0, 0x00, 0x20, 0xF7], ChecksumKind::None),
    ];
    for result in cases {
        assert!(result.is_err());
        if let Err(err) = result {
            let msg = err.to_string();
            assert!(!msg.is_empty());
            assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        }
    }
}

#[test]
fn catalog_and_audit_summary_use_deterministic_ordered_collections() {
    let catalog = known_manufacturer_catalog();
    assert_eq!(catalog.len(), 8);
    assert_eq!(catalog.get(&0x41), Some(&"Roland"));
    assert_eq!(catalog.get(&0x43), Some(&"Yamaha"));

    let frames = vec![
        SysexFrame {
            manufacturer: ManufacturerId::OneByte(0x41),
            payload: vec![0x10, 0x20],
            checksum_kind: ChecksumKind::Roland,
        },
        SysexFrame {
            manufacturer: ManufacturerId::OneByte(0x41),
            payload: vec![0x30],
            checksum_kind: ChecksumKind::Roland,
        },
        SysexFrame {
            manufacturer: ManufacturerId::OneByte(0x43),
            payload: vec![0x01, 0x02, 0x03],
            checksum_kind: ChecksumKind::Yamaha,
        },
    ];
    let summary = audit_sysex_frames(&frames);
    assert_eq!(summary.total_frames, 3);
    assert_eq!(summary.total_payload_bytes, 6);
    assert_eq!(summary.manufacturer_counts.get(&0x41), Some(&2));
    assert_eq!(summary.manufacturer_counts.get(&0x43), Some(&1));
    assert_eq!(summary.checksum_kinds_seen.len(), 2);
}
