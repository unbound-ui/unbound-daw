use super::*;

fn sample_metrics_under_4gib() -> AudioWriteMetrics {
    let block_align = 6_u64;
    let frames = 100_000_u64;
    let data = frames * block_align;
    AudioWriteMetrics {
        total_file_bytes: data + 128,
        data_payload_bytes: data,
        total_sample_frames: frames,
        extra_chunks: BTreeMap::new(),
    }
}

fn sample_metrics_over_4gib() -> AudioWriteMetrics {
    let block_align = 8_u64;
    let frames = 600_000_000_u64;
    let data = frames * block_align;
    AudioWriteMetrics {
        total_file_bytes: data + 256,
        data_payload_bytes: data,
        total_sample_frames: frames,
        extra_chunks: BTreeMap::new(),
    }
}

#[test]
fn fallback_to_standard_riff_when_below_4gib_and_keep_junk() {
    let mut sm = match Rf64UpgradeStateMachine::new(UpgradePolicy::PreferRf64, 52, 6) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let begin = match sm.begin_recording() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "开始写入失败: {}", e);
            return;
        }
    };
    assert_eq!(begin.container_id, *b"RIFF");
    assert_eq!(begin.second_chunk_id, *b"JUNK");
    assert_eq!(begin.second_chunk_size_field, 52);
    assert_eq!(sm.state(), UpgradeState::RecordingRiffJunk);

    let metrics = sample_metrics_under_4gib();
    let plan = match sm.finalize(&metrics) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "回退封口失败: {}", e);
            return;
        }
    };
    assert_eq!(plan.target_variant, ContainerVariant::Riff);
    assert_eq!(plan.state, UpgradeState::FallbackStandardRiff);
    assert_eq!(plan.kept_junk_payload_len, Some(52));
    assert!(plan.ds64_chunk.is_none());
    assert_eq!(plan.header_frame.container_id, *b"RIFF");
    assert_eq!(plan.header_frame.second_chunk_id, *b"JUNK");
    assert_eq!(
        plan.header_frame.riff_size_field as u64,
        metrics.total_file_bytes - 8
    );

    let validated =
        validate_header_with_ds64(&plan.header_frame, None, metrics.total_file_bytes, 6);
    assert_eq!(validated, Ok(ContainerVariant::Riff));
}

#[test]
fn upgrade_inplace_to_rf64_above_4gib() {
    let mut sm = match Rf64UpgradeStateMachine::new(UpgradePolicy::PreferRf64, 52, 8) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(sm.begin_recording().is_ok());
    let metrics = sample_metrics_over_4gib();
    let plan = match sm.finalize(&metrics) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "RF64升级失败: {}", e);
            return;
        }
    };
    assert_eq!(plan.target_variant, ContainerVariant::Rf64);
    assert_eq!(plan.state, UpgradeState::FinalizedRf64);
    assert_eq!(plan.header_frame.container_id, *b"RF64");
    assert_eq!(plan.header_frame.second_chunk_id, *b"ds64");
    assert_eq!(plan.header_frame.riff_size_field, u32::MAX);
    assert_eq!(plan.header_frame.data_chunk_size_field, u32::MAX);
    assert_eq!(plan.kept_junk_payload_len, None);
    let ds64 = match plan.ds64_chunk {
        Some(v) => v,
        None => {
            assert!(false, "缺少ds64块");
            return;
        }
    };
    let decoded = verify_roundtrip_ds64(&ds64, metrics.total_file_bytes, 8);
    assert_eq!(decoded, Ok(ds64.clone()));
    let validated =
        validate_header_with_ds64(&plan.header_frame, Some(&ds64), metrics.total_file_bytes, 8);
    assert_eq!(validated, Ok(ContainerVariant::Rf64));
}

#[test]
fn upgrade_inplace_to_bw64_with_table_entries() {
    let mut sm = match Rf64UpgradeStateMachine::new(UpgradePolicy::PreferBw64, 64, 8) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(sm.begin_recording().is_ok());
    let axml = match ChunkId::from_bytes(*b"axml") {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "块ID失败: {}", e);
            return;
        }
    };
    let chna = match ChunkId::from_bytes(*b"chna") {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "块ID失败: {}", e);
            return;
        }
    };
    let small_meta = match ChunkId::from_bytes(*b"bext") {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "块ID失败: {}", e);
            return;
        }
    };
    let mut extra = BTreeMap::new();
    let axml_len = four_gib_threshold() + 1024;
    extra.insert(axml, axml_len);
    extra.insert(chna, 65_536);
    extra.insert(small_meta, 512);

    let data_bytes = 500_000_u64 * 8;
    let metrics = AudioWriteMetrics {
        total_file_bytes: axml_len + data_bytes + 4096,
        data_payload_bytes: data_bytes,
        total_sample_frames: 500_000,
        extra_chunks: extra,
    };
    let plan = match sm.finalize(&metrics) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "BW64升级失败: {}", e);
            return;
        }
    };
    assert_eq!(plan.target_variant, ContainerVariant::Bw64);
    assert_eq!(plan.state, UpgradeState::FinalizedBw64);
    assert_eq!(plan.used_64bit_table_entries, 1);
    assert_eq!(plan.header_frame.container_id, *b"BW64");
    assert_eq!(plan.header_frame.riff_size_field, u32::MAX);
    assert_eq!(plan.header_frame.data_chunk_size_field as u64, data_bytes);
    let ds64 = match plan.ds64_chunk {
        Some(v) => v,
        None => {
            assert!(false, "缺少ds64块");
            return;
        }
    };
    assert_eq!(ds64.table.len(), 1);
    assert_eq!(ds64.table[0].chunk_id, axml);
    assert_eq!(ds64.table[0].chunk_size, axml_len);
    assert!(verify_roundtrip_ds64(&ds64, metrics.total_file_bytes, 8).is_ok());
}

#[test]
fn junk_capacity_insufficient_for_table_fails_safely() {
    let mut sm = match Rf64UpgradeStateMachine::new(UpgradePolicy::PreferRf64, 28, 8) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(sm.begin_recording().is_ok());
    let custom = match ChunkId::from_bytes(*b"cue ") {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "块ID失败: {}", e);
            return;
        }
    };
    let mut extra = BTreeMap::new();
    extra.insert(custom, four_gib_threshold() + 64);
    let metrics = AudioWriteMetrics {
        total_file_bytes: four_gib_threshold() + 8192,
        data_payload_bytes: 800,
        total_sample_frames: 100,
        extra_chunks: extra,
    };
    let err = sm.finalize(&metrics);
    assert!(matches!(
        err,
        Err(Ds64ValidationError::TableCapacityInsufficient {
            needed: 40,
            available: 28
        })
    ));
    assert_eq!(sm.state(), UpgradeState::RecordingRiffJunk);
}

#[test]
fn rejects_duplicate_and_reserved_and_small_table_entries() {
    let custom = match ChunkId::from_bytes(*b"fact") {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "块ID失败: {}", e);
            return;
        }
    };
    let dup = Ds64Chunk {
        riff_size: four_gib_threshold() + 5000,
        data_size: 800,
        sample_count: 100,
        table: vec![
            ChunkSize64Entry {
                chunk_id: custom,
                chunk_size: four_gib_threshold() + 1,
            },
            ChunkSize64Entry {
                chunk_id: custom,
                chunk_size: four_gib_threshold() + 2,
            },
        ],
    };
    assert!(matches!(
        validate_ds64_chunk(&dup, four_gib_threshold() + 5008, 8),
        Err(Ds64ValidationError::DuplicateTableEntry { .. })
    ));

    let reserved_id = match ChunkId::from_bytes(*b"data") {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "块ID失败: {}", e);
            return;
        }
    };
    let reserved = Ds64Chunk {
        riff_size: four_gib_threshold() + 5000,
        data_size: 800,
        sample_count: 100,
        table: vec![ChunkSize64Entry {
            chunk_id: reserved_id,
            chunk_size: four_gib_threshold() + 1,
        }],
    };
    assert!(matches!(
        validate_ds64_chunk(&reserved, four_gib_threshold() + 5008, 8),
        Err(Ds64ValidationError::ForbiddenTableEntry { .. })
    ));

    let too_small = Ds64Chunk {
        riff_size: four_gib_threshold() + 5000,
        data_size: 800,
        sample_count: 100,
        table: vec![ChunkSize64Entry {
            chunk_id: custom,
            chunk_size: riff_max_u32_size(),
        }],
    };
    assert!(matches!(
        validate_ds64_chunk(&too_small, four_gib_threshold() + 5008, 8),
        Err(Ds64ValidationError::TableEntryBelowThreshold { .. })
    ));
}

#[test]
fn overflow_protection_and_frame_alignment_and_chinese_errors() {
    let overflow_metrics = AudioWriteMetrics {
        total_file_bytes: u64::MAX,
        data_payload_bytes: 800,
        total_sample_frames: 100,
        extra_chunks: BTreeMap::new(),
    };
    let err = Rf64UpgradeStateMachine::should_upgrade_to_64bit(&overflow_metrics);
    assert!(matches!(
        err,
        Err(Ds64ValidationError::ContainerSizeOverflow { .. })
    ));

    let mut sm = match Rf64UpgradeStateMachine::new(UpgradePolicy::PreferRf64, 40, 4) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(sm.begin_recording().is_ok());
    let bad_align = AudioWriteMetrics {
        total_file_bytes: 1024,
        data_payload_bytes: 102,
        total_sample_frames: 25,
        extra_chunks: BTreeMap::new(),
    };
    let align_err = sm.finalize(&bad_align);
    assert!(matches!(
        align_err,
        Err(Ds64ValidationError::DataSizeNotFrameAligned { .. })
    ));
    if let Err(e) = align_err {
        let msg = e.to_string();
        assert!(msg.contains("无法被帧对齐字节数"));
    }

    assert!(sm.reset_for_rewrite().is_ok());
    assert_eq!(sm.state(), UpgradeState::Initialized);
}

#[test]
fn decode_malformed_and_boundary_threshold_checks() {
    assert!(!needs_64bit_chunk_size(riff_max_u32_size()));
    assert!(needs_64bit_chunk_size(four_gib_threshold()));

    let short = [0_u8; 16];
    assert!(matches!(
        Ds64Chunk::decode_le(&short),
        Err(Ds64ValidationError::MalformedDs64Bytes { .. })
    ));

    let valid_ds64 = Ds64Chunk {
        riff_size: four_gib_threshold() + 200,
        data_size: four_gib_threshold(),
        sample_count: four_gib_threshold() / 8,
        table: Vec::new(),
    };
    let mut raw = match valid_ds64.encode_le() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "编码失败: {}", e);
            return;
        }
    };
    raw[4] = 99;
    assert!(matches!(
        Ds64Chunk::decode_le(&raw),
        Err(Ds64ValidationError::Ds64PayloadSizeMismatch { .. })
    ));

    let bad_header = WavHeaderFrame {
        container_id: *b"RF64",
        riff_size_field: 123,
        form_type: *b"WAVE",
        second_chunk_id: *b"ds64",
        second_chunk_size_field: 28,
        data_chunk_size_field: u32::MAX,
    };
    let hdr_err = validate_header_with_ds64(
        &bad_header,
        Some(&valid_ds64),
        four_gib_threshold() + 208,
        8,
    );
    assert!(matches!(
        hdr_err,
        Err(Ds64ValidationError::ExtendedHeaderMissingPlaceholder { .. })
    ));
}
