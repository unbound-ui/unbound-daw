use super::{
    MANIFEST_VERSION, MAX_PAYLOAD_BYTES, WatermarkIdentity, WatermarkPayloadError, WatermarkScheme,
    decode_identity_frames, deserialize_manifest_json, encode_identity_frames,
    serialize_manifest_json, verify_manifest_integrity,
};

fn sample_identity() -> WatermarkIdentity {
    WatermarkIdentity {
        isrc: "USRC17607839".to_string(),
        owner_id: "label-unbound-001".to_string(),
        license_id: "lic-2026-sync-9876".to_string(),
        issued_epoch_sec: 1_767_225_600,
    }
}

#[test]
fn roundtrip_encode_decode_matches_exact_identity_and_scheme() -> Result<(), WatermarkPayloadError>
{
    let identity = sample_identity();
    for scheme in [
        WatermarkScheme::SpreadSpectrum,
        WatermarkScheme::EchoHiding,
        WatermarkScheme::HybridDual,
    ] {
        let manifest = encode_identity_frames(&identity, scheme, 64)?;
        assert_eq!(manifest.version, MANIFEST_VERSION);
        assert_eq!(manifest.identity, identity);
        assert!(!manifest.frames.is_empty());

        verify_manifest_integrity(&manifest)?;
        let (decoded_id, decoded_scheme) = decode_identity_frames(&manifest)?;
        assert_eq!(decoded_id, identity);
        assert_eq!(decoded_scheme, scheme);
        assert_eq!(decoded_id.isrc.as_bytes(), identity.isrc.as_bytes());
        assert_eq!(decoded_id.owner_id.as_bytes(), identity.owner_id.as_bytes());
        assert_eq!(
            decoded_id.license_id.as_bytes(),
            identity.license_id.as_bytes()
        );
    }
    Ok(())
}

#[test]
fn flipping_any_single_bit_returns_checksum_mismatch() -> Result<(), WatermarkPayloadError> {
    let identity = sample_identity();
    let original = encode_identity_frames(&identity, WatermarkScheme::HybridDual, 48)?;
    let frame_indices: Vec<u32> = original.frames.keys().copied().collect();

    for idx in frame_indices {
        let bit_count = match original.frames.get(&idx) {
            Some(frame) => frame.payload_bits.len(),
            None => 0,
        };
        for bit_pos in 0..bit_count {
            let mut tampered = original.clone();
            if let Some(frame) = tampered.frames.get_mut(&idx)
                && let Some(bit) = frame.payload_bits.get_mut(bit_pos)
            {
                *bit ^= 1;
            }
            let err = verify_manifest_integrity(&tampered);
            assert!(
                matches!(err, Err(WatermarkPayloadError::ChecksumMismatch { .. })),
                "frame {idx} bit {bit_pos} flip must fail checksum"
            );
        }
    }
    Ok(())
}

#[test]
fn invalid_isrc_and_empty_owner_id_are_rejected() {
    let empty_owner = WatermarkIdentity {
        owner_id: "   ".to_string(),
        ..sample_identity()
    };
    assert_eq!(
        encode_identity_frames(&empty_owner, WatermarkScheme::SpreadSpectrum, 64),
        Err(WatermarkPayloadError::EmptyOwnerId)
    );

    let bad_isrcs = [
        "",
        "USRC1760783",
        "USRC176078390",
        "usrc17607839",
        "12RC17607839",
        "US-RC-17-60783",
    ];
    for bad in bad_isrcs {
        let identity = WatermarkIdentity {
            isrc: bad.to_string(),
            ..sample_identity()
        };
        assert_eq!(
            encode_identity_frames(&identity, WatermarkScheme::EchoHiding, 64),
            Err(WatermarkPayloadError::InvalidIsrcFormat)
        );
    }
}

#[test]
fn json_serialization_roundtrip_preserves_integrity() -> Result<(), WatermarkPayloadError> {
    let identity = sample_identity();
    let manifest = encode_identity_frames(&identity, WatermarkScheme::SpreadSpectrum, 32)?;
    let json = serialize_manifest_json(&manifest)?;
    let restored = deserialize_manifest_json(&json)?;
    assert_eq!(restored, manifest);
    verify_manifest_integrity(&restored)?;
    assert!(matches!(
        deserialize_manifest_json("{invalid-json"),
        Err(WatermarkPayloadError::SerdeError(_))
    ));
    Ok(())
}

#[test]
fn payload_too_large_and_zero_frame_size_are_rejected() {
    let oversized = WatermarkIdentity {
        owner_id: "a".repeat(MAX_PAYLOAD_BYTES),
        ..sample_identity()
    };
    assert!(matches!(
        encode_identity_frames(&oversized, WatermarkScheme::SpreadSpectrum, 64),
        Err(WatermarkPayloadError::PayloadTooLarge { .. })
    ));

    assert!(matches!(
        encode_identity_frames(&sample_identity(), WatermarkScheme::SpreadSpectrum, 0),
        Err(WatermarkPayloadError::PayloadTooLarge { .. })
    ));
}
