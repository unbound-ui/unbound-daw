use super::{
    DeviceFamilyCode, DeviceProbeTracker, FirmwareVersion, IdentityReply, IdentityRequest,
    ManufacturerId, ManufacturerRegistry, ProbeError, encode_identity_reply,
    encode_identity_request, parse_identity_reply, parse_identity_request,
};
use core::cmp::Ordering;

#[test]
fn identity_request_roundtrip_and_all_call() {
    let req = IdentityRequest::all_call();
    assert!(req.is_all_call());
    let encoded = encode_identity_request(&req);
    assert!(encoded.is_ok());
    let bytes = encoded.unwrap_or_default();
    assert_eq!(bytes, vec![0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF7]);
    let parsed = parse_identity_request(&bytes);
    assert_eq!(parsed, Ok(req));

    let specific = IdentityRequest::for_device(0x0A);
    assert!(specific.is_ok());
    let specific_req = specific.unwrap_or(req);
    assert!(!specific_req.is_all_call());
    let specific_bytes = encode_identity_request(&specific_req).unwrap_or_default();
    assert_eq!(parse_identity_request(&specific_bytes), Ok(specific_req));
}

#[test]
fn identity_request_rejects_malformed_frames() {
    assert_eq!(parse_identity_request(&[]), Err(ProbeError::EmptyFrame));
    assert_eq!(
        parse_identity_request(&[0xF1, 0x7E, 0x7F, 0x06, 0x01, 0xF7]),
        Err(ProbeError::MissingStartByte { found: 0xF1 })
    );
    assert_eq!(
        parse_identity_request(&[0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF6]),
        Err(ProbeError::MissingEndByte { found: 0xF6 })
    );
    assert_eq!(
        parse_identity_request(&[0xF0, 0x7E, 0x7F, 0x06, 0x02, 0xF7]),
        Err(ProbeError::UnexpectedSubId2 {
            expected: 0x01,
            found: 0x02
        })
    );
    assert_eq!(
        parse_identity_request(&[0xF0, 0x7E, 0x80, 0x06, 0x01, 0xF7]),
        Err(ProbeError::NonSevenBitByte {
            index: 2,
            value: 0x80
        })
    );
}

#[test]
fn standard_manufacturer_reply_roundtrip() {
    let mfr = ManufacturerId::standard(0x41);
    assert!(mfr.is_ok());
    let family = DeviceFamilyCode::new(0x01, 0x02, 0x03, 0x04);
    assert!(family.is_ok());
    let firmware = FirmwareVersion::new([0x01, 0x02, 0x03, 0x00]);
    assert!(firmware.is_ok());
    let reply = IdentityReply::new(
        0x10,
        mfr.unwrap_or(ManufacturerId::Standard(0x7D)),
        family.unwrap_or(DeviceFamilyCode {
            family_lsb: 0,
            family_msb: 0,
            member_lsb: 0,
            member_msb: 0,
        }),
        firmware.unwrap_or(FirmwareVersion { raw: [0, 0, 0, 0] }),
    );
    assert!(reply.is_ok());
    let reply_val = reply.unwrap_or(IdentityReply {
        device_id: 0,
        manufacturer: ManufacturerId::Standard(0x7D),
        family_code: DeviceFamilyCode {
            family_lsb: 0,
            family_msb: 0,
            member_lsb: 0,
            member_msb: 0,
        },
        firmware: FirmwareVersion { raw: [0, 0, 0, 0] },
    });
    let frame = encode_identity_reply(&reply_val).unwrap_or_default();
    assert_eq!(frame.len(), 15);
    let parsed = parse_identity_reply(&frame);
    assert_eq!(parsed, Ok(reply_val.clone()));
    assert_eq!(reply_val.family_code.family_u14(), (0x02 << 7) | 0x01);
    assert_eq!(reply_val.family_code.member_u14(), (0x04 << 7) | 0x03);
    assert_eq!(reply_val.manufacturer.canonical_code(), "0x41");
    assert_eq!(reply_val.firmware.as_numeric_dotted(), "1.2.3.0");
}

#[test]
fn extended_manufacturer_reply_roundtrip_and_errors() {
    let mfr = ManufacturerId::extended(0x00, 0x20, 0x29);
    assert!(mfr.is_ok());
    assert_eq!(
        ManufacturerId::extended(0x01, 0x20, 0x29),
        Err(ProbeError::ExtendedManufacturerPrefixMismatch)
    );
    assert_eq!(
        ManufacturerId::standard(0x00),
        Err(ProbeError::InvalidStandardManufacturerId { value: 0x00 })
    );
    let frame = [
        0xF0, 0x7E, 0x05, 0x06, 0x02, 0x00, 0x20, 0x29, 0x10, 0x00, 0x20, 0x01, b'1', b'.', b'0',
        b'2', 0xF7,
    ];
    let parsed = parse_identity_reply(&frame);
    assert!(parsed.is_ok());
    if let Ok(reply) = parsed {
        assert_eq!(reply.manufacturer.canonical_code(), "0x00-0x20-0x29");
        assert!(reply.manufacturer.is_extended());
        assert_eq!(reply.firmware.as_ascii_lossy(), "1.02");
        assert_eq!(encode_identity_reply(&reply), Ok(frame.to_vec()));
    }

    let truncated = [
        0xF0, 0x7E, 0x05, 0x06, 0x02, 0x00, 0x20, 0x29, 0x10, 0x00, 0x20, 0x01, 0x01, 0x02, 0xF7,
    ];
    assert_eq!(
        parse_identity_reply(&truncated),
        Err(ProbeError::InvalidReplyLength { found: 15 })
    );
}

#[test]
fn firmware_comparison_and_tracker_workflow() {
    let v1 = FirmwareVersion::new([1, 2, 0, 0]).unwrap_or(FirmwareVersion { raw: [0, 0, 0, 0] });
    let v2 = FirmwareVersion::new([1, 3, 0, 0]).unwrap_or(FirmwareVersion { raw: [0, 0, 0, 0] });
    assert_eq!(v1.compare_numeric(&v2), Ordering::Less);
    assert!(v2.is_at_least(&v1));
    assert!(!v1.is_at_least(&v2));
    assert!(v2.packed_u28() > v1.packed_u28());

    let mut reg = ManufacturerRegistry::with_defaults();
    assert!(reg.register(ManufacturerId::Standard(0x7D), "  ").is_err());
    assert_eq!(reg.lookup(&ManufacturerId::Standard(0x41)), Some("Roland"));
    assert_eq!(
        reg.lookup(&ManufacturerId::Extended([0x00, 0x20, 0x29])),
        Some("Novation")
    );

    let mut tracker = DeviceProbeTracker::new(reg);
    let q = tracker.queue_probe(&IdentityRequest::all_call());
    assert!(q.is_ok());
    let novation_frame = [
        0xF0, 0x7E, 0x02, 0x06, 0x02, 0x00, 0x20, 0x29, 0x01, 0x00, 0x01, 0x00, 0x01, 0x03, 0x00,
        0x00, 0xF7,
    ];
    let r1 = tracker.ingest_reply_frame(&novation_frame, Some(0x7F));
    assert!(r1.is_ok());
    assert_eq!(tracker.resolve_vendor_name(0x02), Some("Novation"));
    assert_eq!(
        tracker.ingest_reply_frame(&novation_frame, Some(0x02)),
        Err(ProbeError::DuplicateDeviceReply { device_id: 0x02 })
    );
    let unknown_frame = [
        0xF0, 0x7E, 0x03, 0x06, 0x02, 0x55, 0x01, 0x00, 0x01, 0x00, 0x01, 0x01, 0x00, 0x00, 0xF7,
    ];
    assert_eq!(
        tracker.ingest_reply_frame(&unknown_frame, Some(0x04)),
        Err(ProbeError::UnexpectedReplyDeviceId {
            expected: 0x04,
            actual: 0x03
        })
    );
    assert!(tracker.ingest_reply_frame(&unknown_frame, None).is_ok());
    assert_eq!(tracker.devices_meeting_firmware(&v2), vec![0x02]);
    let summary = tracker.summary();
    assert!(summary.pending_device_ids.is_empty());
    assert_eq!(summary.discovered_count, 2);
    assert_eq!(summary.extended_vendor_count, 1);
    assert_eq!(summary.unknown_vendor_count, 1);
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = ProbeError::InvalidReplyLength { found: 10 };
    let msg = err.to_string();
    assert!(msg.contains("设备身份应答帧长度非法"));
    assert!(msg.contains("10"));
}
