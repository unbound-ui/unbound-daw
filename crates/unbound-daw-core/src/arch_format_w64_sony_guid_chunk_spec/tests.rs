use super::*;

fn build_chunk(guid: W64Guid, payload: &[u8]) -> Vec<u8> {
    let chunk_size = 24u64 + payload.len() as u64;
    let padded = match align_up_8(chunk_size) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "align failed: {e}");
            0
        }
    };
    let mut out = Vec::with_capacity(padded as usize);
    out.extend_from_slice(guid.as_bytes());
    out.extend_from_slice(&chunk_size.to_le_bytes());
    out.extend_from_slice(payload);
    let pad = (padded - chunk_size) as usize;
    out.resize(out.len() + pad, 0);
    out
}

fn build_w64_image(chunks: &[Vec<u8>]) -> Vec<u8> {
    let payload_total: u64 = chunks.iter().map(|c| c.len() as u64).sum();
    let total_size = 40u64 + payload_total;
    let header = match W64ContainerHeader::new(total_size) {
        Ok(h) => h,
        Err(e) => {
            assert!(false, "header failed: {e}");
            return Vec::new();
        }
    };
    let header_bytes = match header.encode() {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "encode failed: {e}");
            return Vec::new();
        }
    };
    let mut out = Vec::with_capacity(total_size as usize);
    out.extend_from_slice(&header_bytes);
    for c in chunks {
        out.extend_from_slice(c);
    }
    out
}

#[test]
fn guid_canonical_roundtrip() {
    let pairs = [
        (W64Guid::riff(), "66666972-912E-11CF-A5D6-28DB04C10000"),
        (W64Guid::wave(), "65766177-ACF3-11D3-8CD1-00C04F8EDB8A"),
        (W64Guid::fmt_chunk(), "20746D66-ACF3-11D3-8CD1-00C04F8EDB8A"),
        (
            W64Guid::data_chunk(),
            "61746164-ACF3-11D3-8CD1-00C04F8EDB8A",
        ),
        (
            W64Guid::fact_chunk(),
            "74636166-ACF3-11D3-8CD1-00C04F8EDB8A",
        ),
        (
            W64Guid::list_chunk(),
            "7473696C-912F-11CF-A5D6-28DB04C10000",
        ),
        (
            W64Guid::junk_chunk(),
            "4B4E554A-ACF3-11D3-8CD1-00C04F8EDB8A",
        ),
        (
            W64Guid::mark_chunk(),
            "6B72616D-ACF3-11D3-8CD1-00C04F8EDB8A",
        ),
        (
            W64Guid::summ_chunk(),
            "6D6D7573-ACF3-11D3-8CD1-00C04F8EDB8A",
        ),
        (
            W64Guid::bext_chunk(),
            "74786562-ACF3-11D3-8CD1-00C04F8EDB8A",
        ),
    ];
    for (guid, text) in pairs {
        assert_eq!(guid.to_canonical_string(), text);
        let parsed = W64Guid::parse_canonical(text);
        assert_eq!(parsed, Ok(guid));
        let braced = format!("{{{text}}}");
        assert_eq!(W64Guid::parse_canonical(&braced), Ok(guid));
    }
    assert_eq!(W64Guid::riff().kind(), W64ChunkKind::Riff);
    assert_eq!(W64Guid::fmt_chunk().kind(), W64ChunkKind::Fmt);
    assert_eq!(W64Guid::data_chunk().kind(), W64ChunkKind::Data);
}

#[test]
fn guid_parse_rejects_bad_text() {
    assert!(W64Guid::parse_canonical("not-a-guid").is_err());
    assert!(W64Guid::parse_canonical("66666972-912E-11CF-A5D6-28DB04C1000Z").is_err());
    assert!(W64Guid::parse_canonical("66666972-912E-11CF-A5D6-28DB04C100").is_err());
}

#[test]
fn container_and_chunk_header_encode_decode() {
    let header = W64ContainerHeader::new(128);
    assert!(header.is_ok());
    if let Ok(h) = header {
        let encoded = h.encode();
        assert!(encoded.is_ok());
        if let Ok(bytes) = encoded {
            let decoded = W64ContainerHeader::decode(&bytes);
            assert_eq!(decoded, Ok(h));
        }
    }
    assert!(W64ContainerHeader::new(39).is_err());
    assert!(W64ContainerHeader::decode(&[0u8; 16]).is_err());

    let chunk = W64ChunkHeader::new(W64Guid::fmt_chunk(), 18);
    assert!(chunk.is_ok());
    if let Ok(c) = chunk {
        assert_eq!(c.chunk_size, 42);
        assert_eq!(c.payload_size(), Ok(18));
        assert_eq!(c.padded_size(), Ok(48));
        assert_eq!(c.padding_bytes(), Ok(6));
        let encoded = c.encode();
        assert!(encoded.is_ok());
        if let Ok(bytes) = encoded {
            assert_eq!(W64ChunkHeader::decode(&bytes), Ok(c));
        }
    }
}

#[test]
fn alignment_and_overflow_checks() {
    assert_eq!(align_up_8(24), Ok(24));
    assert_eq!(align_up_8(25), Ok(32));
    assert_eq!(align_up_8(31), Ok(32));
    assert_eq!(padding_for_8(24), 0);
    assert_eq!(padding_for_8(25), 7);
    assert_eq!(is_aligned_8(40), true);
    assert_eq!(is_aligned_8(41), false);
    assert!(matches!(
        align_up_8(u64::MAX),
        Err(W64SpecError::ArithmeticOverflow { .. })
    ));
}

#[test]
fn scan_valid_w64_with_padding_and_unknown_chunk() {
    let fmt_payload = [0u8; 18];
    let unknown_guid = W64Guid::from_bytes([0x11; 16]);
    let unknown_payload = [0xAAu8; 5];
    let data_payload = [0x22u8; 24];
    let image = build_w64_image(&[
        build_chunk(W64Guid::fmt_chunk(), &fmt_payload),
        build_chunk(unknown_guid, &unknown_payload),
        build_chunk(W64Guid::data_chunk(), &data_payload),
    ]);
    let policy = W64DataBoundaryPolicy::strict_pcm(8);
    let result = scan_chunks(&image, &policy);
    assert!(result.is_ok());
    if let Ok((_header, records, report)) = result {
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].offset, 40);
        assert_eq!(records[0].padding_bytes, 6);
        assert_eq!(records[1].offset, 88);
        assert_eq!(records[1].padding_bytes, 3);
        assert_eq!(records[2].offset, 120);
        assert_eq!(report.data_payload_size, 24);
        assert_eq!(report.data_frame_count, Some(3));
        assert_eq!(report.total_padding_bytes, 9);
        assert_eq!(report.unknown_chunk_counts.get(&unknown_guid), Some(&1));
        assert!(!report.is_over_4gb_container);
        assert!(!report.is_over_4gb_data);
    }
}

#[test]
fn validate_over_4gb_data_chunk_metadata() {
    let data_payload = (u32::MAX as u64) + 1 + 16;
    let fmt_size = 40u64;
    let data_size = 24u64 + data_payload;
    let total_size = 40u64 + fmt_size + data_size;
    let header = match W64ContainerHeader::new(total_size) {
        Ok(h) => h,
        Err(e) => {
            assert!(false, "header failed: {e}");
            return;
        }
    };
    let descriptors = [
        W64ChunkDescriptor {
            guid: W64Guid::fmt_chunk(),
            offset: 40,
            chunk_size: fmt_size,
        },
        W64ChunkDescriptor {
            guid: W64Guid::data_chunk(),
            offset: 80,
            chunk_size: data_size,
        },
    ];
    let strict_policy = W64DataBoundaryPolicy::strict_pcm(8);
    let report = validate_descriptors(&header, total_size, &descriptors, &strict_policy);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.is_over_4gb_container);
        assert!(r.is_over_4gb_data);
        assert_eq!(r.data_payload_size, data_payload);
        assert_eq!(r.data_frame_count, Some(data_payload / 8));
    }

    let mut disallow_policy = W64DataBoundaryPolicy::strict_pcm(8);
    disallow_policy.allow_over_4gb = false;
    assert!(matches!(
        validate_descriptors(&header, total_size, &descriptors, &disallow_policy),
        Err(W64SpecError::Over4GbDisallowed { .. })
    ));
}

#[test]
fn validate_rejects_boundary_and_ordering_errors() {
    let header = match W64ContainerHeader::new(40 + 40 + 40) {
        Ok(h) => h,
        Err(e) => {
            assert!(false, "header failed: {e}");
            return;
        }
    };
    let policy = W64DataBoundaryPolicy::strict_pcm(8);

    let data_first = [
        W64ChunkDescriptor {
            guid: W64Guid::data_chunk(),
            offset: 40,
            chunk_size: 40,
        },
        W64ChunkDescriptor {
            guid: W64Guid::fmt_chunk(),
            offset: 80,
            chunk_size: 40,
        },
    ];
    assert_eq!(
        validate_descriptors(&header, 120, &data_first, &policy),
        Err(W64SpecError::DataBeforeFmt)
    );

    let unaligned = [
        W64ChunkDescriptor {
            guid: W64Guid::fmt_chunk(),
            offset: 41,
            chunk_size: 40,
        },
        W64ChunkDescriptor {
            guid: W64Guid::data_chunk(),
            offset: 81,
            chunk_size: 39,
        },
    ];
    assert!(matches!(
        validate_descriptors(&header, 120, &unaligned, &policy),
        Err(W64SpecError::UnalignedChunkOffset { .. })
    ));

    let partial_frame_header = match W64ContainerHeader::new(40 + 40 + 29) {
        Ok(h) => h,
        Err(e) => {
            assert!(false, "header failed: {e}");
            return;
        }
    };
    let partial_frame = [
        W64ChunkDescriptor {
            guid: W64Guid::fmt_chunk(),
            offset: 40,
            chunk_size: 40,
        },
        W64ChunkDescriptor {
            guid: W64Guid::data_chunk(),
            offset: 80,
            chunk_size: 29,
        },
    ];
    assert!(matches!(
        validate_descriptors(&partial_frame_header, 109, &partial_frame, &policy),
        Err(W64SpecError::PartialAudioFrame {
            payload_size: 5,
            block_align: 8
        })
    ));

    let err_text = W64SpecError::DataBeforeFmt.to_string();
    assert!(err_text.contains("data"));
    assert!(err_text.contains("之前"));
}
