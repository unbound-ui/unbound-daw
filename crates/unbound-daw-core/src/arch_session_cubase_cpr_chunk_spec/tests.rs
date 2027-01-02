use super::*;

fn make_id(raw: [u8; 4]) -> FourCc {
    match FourCc::from_bytes(raw) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "构造 FourCc 失败: {err}");
            FourCc([b' ', b' ', b' ', b' '])
        }
    }
}

fn build_list_payload(
    byte_order: ByteOrder,
    form: FourCc,
    children: &[(FourCc, &[u8])],
) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&form.as_bytes());
    for (id, payload) in children {
        body.extend_from_slice(&id.as_bytes());
        body.extend_from_slice(&byte_order.write_u32(payload.len() as u32));
        body.extend_from_slice(payload);
        if (payload.len() & 1) == 1 {
            body.push(0);
        }
    }
    body
}

#[test]
fn inspect_valid_little_endian_cpr() {
    let form = make_id(*b"Cub2");
    let hdr = make_id(*b"HDR ");
    let trks = make_id(*b"TRKS");
    let data = build_minimal_cpr(
        ByteOrder::LittleEndian,
        form,
        &[(hdr, b"v1.0"), (trks, b"abc")],
    );
    let policy = CprValidationPolicy::default();
    let report = inspect_cpr_bytes(&data, &policy);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.byte_order, ByteOrder::LittleEndian);
        assert_eq!(rep.form_type, form);
        assert_eq!(rep.chunks.len(), 2);
        assert_eq!(rep.chunks[0].kind, CprChunkKind::ProjectHeader);
        assert_eq!(rep.chunks[1].kind, CprChunkKind::TrackTable);
        assert_eq!(
            rep.chunks[1].attributes.get("padded").map(String::as_str),
            Some("true")
        );
        assert!(rep.unknown_fourccs.is_empty());
        assert!(rep.warnings.is_empty());
    }
}

#[test]
fn inspect_valid_big_endian_rifx_cpr() {
    let form = make_id(*b"CPR1");
    let tmpo = make_id(*b"TMPO");
    let data = build_minimal_cpr(ByteOrder::BigEndian, form, &[(tmpo, &[0, 120])]);
    let policy = CprValidationPolicy::default();
    let report = inspect_cpr_bytes(&data, &policy);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.byte_order, ByteOrder::BigEndian);
        assert_eq!(rep.chunks.len(), 1);
        assert_eq!(rep.kind_counts.get(&CprChunkKind::TempoMap), Some(&1));
    }
}

#[test]
fn inspect_nested_list_container_and_unknown_chunk() {
    let form = make_id(*b"CUB3");
    let list_id = make_id(*b"LIST");
    let info_form = make_id(*b"INFO");
    let custom_id = make_id(*b"XUSR");
    let nested = build_list_payload(
        ByteOrder::LittleEndian,
        info_form,
        &[(custom_id, b"hello!")],
    );
    let data = build_minimal_cpr(ByteOrder::LittleEndian, form, &[(list_id, &nested)]);
    let policy = CprValidationPolicy::default();
    let report = inspect_cpr_bytes(&data, &policy);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.chunks.len(), 2);
        assert_eq!(rep.chunks[0].kind, CprChunkKind::ListContainer);
        assert_eq!(rep.chunks[0].form_type, Some(info_form));
        assert_eq!(rep.chunks[1].depth, 2);
        assert_eq!(rep.chunks[1].parent_offset, Some(12));
        assert!(rep.unknown_fourccs.contains(&custom_id));
    }
}

#[test]
fn reject_invalid_magic_and_short_buffer() {
    let policy = CprValidationPolicy::default();
    let short_err = inspect_cpr_bytes(b"RIFF12", &policy);
    assert!(matches!(
        short_err,
        Err(CprSpecError::BufferTooShort {
            expected: 12,
            actual: 6
        })
    ));

    let bad_magic = inspect_cpr_bytes(b"FORM\x04\x00\x00\x00Cub2", &policy);
    assert!(matches!(bad_magic, Err(CprSpecError::InvalidMagic { .. })));
    if let Err(err) = bad_magic {
        assert!(err.to_string().contains("无效的容器魔数"));
    }
}

#[test]
fn reject_unsupported_form_type() {
    let form = make_id(*b"WAVE");
    let data = build_minimal_cpr(ByteOrder::LittleEndian, form, &[]);
    let policy = CprValidationPolicy::default();
    let res = inspect_cpr_bytes(&data, &policy);
    assert!(matches!(res, Err(CprSpecError::UnsupportedFormType { .. })));
}

#[test]
fn reject_nonzero_and_missing_padding_byte() {
    let form = make_id(*b"Cub2");
    let hdr = make_id(*b"HDR ");
    let mut data = build_minimal_cpr(ByteOrder::LittleEndian, form, &[(hdr, b"abc")]);
    let last_idx = data.len() - 1;
    data[last_idx] = 0x55;
    let policy = CprValidationPolicy::default();
    let res = inspect_cpr_bytes(&data, &policy);
    assert!(matches!(
        res,
        Err(CprSpecError::NonZeroPaddingByte { value: 0x55, .. })
    ));

    let mut missing = build_minimal_cpr(ByteOrder::LittleEndian, form, &[(hdr, b"abc")]);
    missing.pop();
    let new_root_size = (missing.len() - 8) as u32;
    missing[4..8].copy_from_slice(&new_root_size.to_le_bytes());
    let missing_res = inspect_cpr_bytes(&missing, &policy);
    assert!(matches!(
        missing_res,
        Err(CprSpecError::MissingPaddingByte { .. })
    ));
}

#[test]
fn reject_duplicate_unique_chunk_and_missing_required() {
    let form = make_id(*b"Cub2");
    let hdr = make_id(*b"HDR ");
    let dup = build_minimal_cpr(ByteOrder::LittleEndian, form, &[(hdr, b"12"), (hdr, b"34")]);
    let policy = CprValidationPolicy::default();
    assert!(matches!(
        inspect_cpr_bytes(&dup, &policy),
        Err(CprSpecError::DuplicateUniqueChunk { .. })
    ));

    let mut req_policy = CprValidationPolicy::default();
    req_policy.required_chunks.insert(CprChunkKind::AudioPool);
    let single = build_minimal_cpr(ByteOrder::LittleEndian, form, &[(hdr, b"12")]);
    assert!(matches!(
        inspect_cpr_bytes(&single, &req_policy),
        Err(CprSpecError::MissingRequiredChunk { .. })
    ));
}

#[test]
fn enforce_depth_count_and_size_limits() {
    let form = make_id(*b"Cub2");
    let list_id = make_id(*b"LIST");
    let info_form = make_id(*b"INFO");
    let leaf = make_id(*b"MIDI");
    let inner = build_list_payload(ByteOrder::LittleEndian, info_form, &[(leaf, b"1234")]);
    let outer = build_list_payload(ByteOrder::LittleEndian, info_form, &[(list_id, &inner)]);
    let data = build_minimal_cpr(ByteOrder::LittleEndian, form, &[(list_id, &outer)]);

    let mut depth_policy = CprValidationPolicy::default();
    depth_policy.max_depth = 2;
    assert!(matches!(
        inspect_cpr_bytes(&data, &depth_policy),
        Err(CprSpecError::DepthLimitExceeded { .. })
    ));

    let mut count_policy = CprValidationPolicy::default();
    count_policy.max_chunk_count = 2;
    assert!(matches!(
        inspect_cpr_bytes(&data, &count_policy),
        Err(CprSpecError::ChunkCountLimitExceeded { .. })
    ));

    let mut size_policy = CprValidationPolicy::default();
    size_policy.max_chunk_size = 2;
    assert!(matches!(
        inspect_cpr_bytes(&data, &size_policy),
        Err(CprSpecError::ChunkSizeLimitExceeded { .. })
    ));

    let mut file_policy = CprValidationPolicy::default();
    file_policy.max_file_size = 16;
    assert!(matches!(
        inspect_cpr_bytes(&data, &file_policy),
        Err(CprSpecError::FileSizeLimitExceeded { .. })
    ));
}

#[test]
fn fourcc_validation_and_registry_classify() {
    assert!(FourCc::from_bytes([0x01, b'A', b'B', b'C']).is_err());
    assert!(FourCc::from_ascii("AB").is_err());
    let ok = FourCc::from_ascii("POOL");
    assert!(ok.is_ok());
    if let Ok(id) = ok {
        assert_eq!(classify_chunk(id), CprChunkKind::AudioPool);
        let mut reg = CprRegistry::default();
        assert!(reg.is_known(id));
        let custom = make_id(*b"MYCK");
        assert!(!reg.is_known(custom));
        reg.register(custom, CprChunkKind::AutomationCurve);
        assert_eq!(reg.classify(custom), CprChunkKind::AutomationCurve);
    }
}
