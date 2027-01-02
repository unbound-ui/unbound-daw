use super::{
    BundleAssetKind, BundleCompressionPolicy, BundleFlacError, BundleVerifyVerdict,
    ChannelAssignment, CompressionProfile, FlacBlockingStrategy, FlacFrameHeader, FlacFramePacket,
    FlacStreamInfo, IssueSeverity, PcmAssetBuffer, ProjectFlacArchiveBuilder, SampleDepth,
    SeekPoint, crc8_flac, crc16_flac, decode_utf8_coded_u64, diff_bundle_manifests,
    encode_utf8_coded_u64, md5_digest, verify_pcm_bit_exact, verify_project_bundle,
};
use std::collections::BTreeMap;

fn make_test_pcm(sample_rate_hz: u32, channels: u8, bits: u8, frames: usize) -> PcmAssetBuffer {
    let mut samples = Vec::with_capacity(frames * usize::from(channels));
    for f in 0..frames {
        for c in 0..usize::from(channels) {
            let val = ((f as i32 * 137 + c as i32 * 53) % 16_000) - 8_000;
            samples.push(val);
        }
    }
    PcmAssetBuffer {
        sample_rate_hz,
        channels,
        bits_per_sample: bits,
        interleaved_samples: samples,
    }
}

fn build_valid_frames(
    stream_info: &FlacStreamInfo,
    block_sizes: &[u16],
    strategy: FlacBlockingStrategy,
    assignment: ChannelAssignment,
) -> Result<Vec<FlacFramePacket>, BundleFlacError> {
    let mut frames = Vec::with_capacity(block_sizes.len());
    let mut sample_cursor = 0u64;
    for (idx, &bs) in block_sizes.iter().enumerate() {
        let num = match strategy {
            FlacBlockingStrategy::FixedBlockSize => idx as u64,
            FlacBlockingStrategy::VariableBlockSize => sample_cursor,
        };
        let header = FlacFrameHeader::build(
            strategy,
            bs,
            stream_info.sample_rate_hz,
            assignment,
            stream_info.bits_per_sample,
            num,
        )?;
        let payload = vec![0xA5, (idx & 0xFF) as u8, (bs & 0xFF) as u8, 0x5A];
        frames.push(FlacFramePacket::build_verified(header, payload)?);
        sample_cursor += u64::from(bs);
    }
    Ok(frames)
}

#[test]
fn test_md5_rfc1321_and_crc_vectors() -> Result<(), BundleFlacError> {
    let empty_md5 = md5_digest(b"");
    assert_eq!(
        empty_md5,
        [
            0xd4, 0x1d, 0x8c, 0xd9, 0x8f, 0x00, 0xb2, 0x04, 0xe9, 0x80, 0x09, 0x98, 0xec, 0xf8,
            0x42, 0x7e
        ]
    );

    let abc_md5 = md5_digest(b"abc");
    assert_eq!(
        abc_md5,
        [
            0x90, 0x01, 0x50, 0x98, 0x3c, 0xd2, 0x4f, 0xb0, 0xd6, 0x96, 0x3f, 0x7d, 0x28, 0xe1,
            0x7f, 0x72
        ]
    );

    let check_crc8 = crc8_flac(b"123456789");
    assert_eq!(check_crc8, 0xF4);

    let check_crc16 = crc16_flac(b"123456789");
    assert_eq!(check_crc16, 0xFEE8);

    for value in [
        0u64,
        127,
        128,
        2047,
        2048,
        65_535,
        1_048_576,
        0x000F_FFFF_FFFF,
    ] {
        let encoded = encode_utf8_coded_u64(value)?;
        let (decoded, len) = decode_utf8_coded_u64(&encoded)?;
        assert_eq!(decoded, value);
        assert_eq!(len, encoded.len());
    }
    Ok(())
}

#[test]
fn test_streaminfo_roundtrip_and_validation() -> Result<(), BundleFlacError> {
    let pcm = make_test_pcm(48_000, 2, 24, 4096);
    let md5 = pcm.compute_pcm_md5()?;
    let info = FlacStreamInfo {
        min_block_size: 4096,
        max_block_size: 4096,
        min_frame_size: 128,
        max_frame_size: 8192,
        sample_rate_hz: 48_000,
        channels: 2,
        bits_per_sample: 24,
        total_samples: 4096,
        pcm_md5: md5,
    };

    let bytes = info.encode_streaminfo_bytes()?;
    let decoded = FlacStreamInfo::decode_streaminfo_bytes(&bytes)?;
    assert_eq!(decoded, info);
    assert_eq!(info.uncompressed_pcm_bytes()?, 4096 * 2 * 3);

    let bad_len = FlacStreamInfo::decode_streaminfo_bytes(&[0u8; 10]);
    assert!(matches!(
        bad_len,
        Err(BundleFlacError::InvalidStreamInfoLength { actual_len: 10 })
    ));

    let bad_depth = SampleDepth::from_bits(12);
    assert!(matches!(
        bad_depth,
        Err(BundleFlacError::UnsupportedBitDepth { bits: 12 })
    ));
    Ok(())
}

#[test]
fn test_frame_header_crc8_and_footer_crc16_tamper_detection() -> Result<(), BundleFlacError> {
    let pcm = make_test_pcm(48_000, 2, 24, 4096);
    let info = FlacStreamInfo {
        min_block_size: 4096,
        max_block_size: 4096,
        min_frame_size: 16,
        max_frame_size: 1024,
        sample_rate_hz: 48_000,
        channels: 2,
        bits_per_sample: 24,
        total_samples: 4096,
        pcm_md5: pcm.compute_pcm_md5()?,
    };

    let header = FlacFrameHeader::build(
        FlacBlockingStrategy::FixedBlockSize,
        4096,
        48_000,
        ChannelAssignment::MidSide,
        24,
        0,
    )?;
    let packet = FlacFramePacket::build_verified(header, vec![1, 2, 3, 4, 5, 6])?;
    let wire_len = packet.verify_frame_integrity(0, &info, true)?;
    assert!(wire_len > 8);

    let mut bad_crc8 = packet.clone();
    bad_crc8.header.header_crc8 ^= 0xFF;
    assert!(matches!(
        bad_crc8.verify_frame_integrity(0, &info, true),
        Err(BundleFlacError::FrameHeaderCrc8Mismatch { .. })
    ));

    let mut bad_crc16 = packet.clone();
    bad_crc16.footer_crc16 ^= 0x0001;
    assert!(matches!(
        bad_crc16.verify_frame_integrity(0, &info, true),
        Err(BundleFlacError::FrameFooterCrc16Mismatch { .. })
    ));

    let mut bad_payload = packet;
    bad_payload.payload[0] ^= 0x80;
    assert!(matches!(
        bad_payload.verify_frame_integrity(0, &info, true),
        Err(BundleFlacError::FrameFooterCrc16Mismatch { .. })
    ));
    Ok(())
}

#[test]
fn test_pcm_bit_exact_comparison() -> Result<(), BundleFlacError> {
    let source = make_test_pcm(96_000, 2, 24, 512);
    let cloned = source.clone();
    let exact = verify_pcm_bit_exact(&source, &cloned)?;
    assert!(exact.is_bit_exact);
    assert_eq!(exact.mismatch_count, 0);
    assert_eq!(exact.max_abs_diff, 0);
    assert_eq!(exact.first_mismatch_frame, None);

    let mut altered = source.clone();
    altered.interleaved_samples[11] += 3;
    let diff = verify_pcm_bit_exact(&source, &altered)?;
    assert!(!diff.is_bit_exact);
    assert_eq!(diff.mismatch_count, 1);
    assert_eq!(diff.max_abs_diff, 3);
    assert_eq!(diff.first_mismatch_frame, Some(5));
    assert_eq!(diff.first_mismatch_channel, Some(1));
    assert_ne!(diff.source_md5, diff.decoded_md5);
    Ok(())
}

#[test]
fn test_bundle_build_and_full_verification_pass() -> Result<(), BundleFlacError> {
    let pcm_vocal = make_test_pcm(48_000, 2, 24, 6144);
    let info_vocal = FlacStreamInfo {
        min_block_size: 4096,
        max_block_size: 4096,
        min_frame_size: 10,
        max_frame_size: 512,
        sample_rate_hz: 48_000,
        channels: 2,
        bits_per_sample: 24,
        total_samples: 6144,
        pcm_md5: pcm_vocal.compute_pcm_md5()?,
    };
    let frames_vocal = build_valid_frames(
        &info_vocal,
        &[4096, 2048],
        FlacBlockingStrategy::FixedBlockSize,
        ChannelAssignment::LeftSide,
    )?;

    let mut tags = BTreeMap::new();
    tags.insert("TITLE".to_string(), "主唱干声".to_string());
    tags.insert("TRACKNUMBER".to_string(), "01".to_string());

    let seek_table = vec![
        SeekPoint {
            sample_number: 0,
            stream_offset: 0,
            frame_samples: 4096,
        },
        SeekPoint {
            sample_number: 4096,
            stream_offset: 24,
            frame_samples: 2048,
        },
        SeekPoint {
            sample_number: u64::MAX,
            stream_offset: 0,
            frame_samples: 0,
        },
    ];

    let policy = BundleCompressionPolicy::studio_archival_default();
    let mut builder = ProjectFlacArchiveBuilder::new(
        "bundle-2027-001".to_string(),
        "交响弦乐母带工程".to_string(),
        1_798_867_200_000,
        48_000,
        policy,
    )?;

    builder.add_flac_asset(
        "stem-vocal".to_string(),
        "audio/stems/vocal_lead.flac".to_string(),
        BundleAssetKind::AudioStemFlac,
        info_vocal,
        tags,
        seek_table,
        frames_vocal,
    )?;
    builder.add_auxiliary_file(
        "proj-doc".to_string(),
        "project.udaw.json".to_string(),
        BundleAssetKind::ProjectDocumentJson,
        b"{\"version\":1,\"bpm\":120}",
    )?;

    let manifest = builder.seal()?;
    let mut decoded_map = BTreeMap::new();
    decoded_map.insert("stem-vocal".to_string(), pcm_vocal);

    let report = verify_project_bundle(&manifest, &decoded_map)?;
    assert_eq!(report.verdict, BundleVerifyVerdict::Passed);
    assert_eq!(report.total_flac_assets, 1);
    assert_eq!(report.total_auxiliary_files, 1);
    assert_eq!(report.total_frames_verified, 2);
    assert_eq!(report.total_samples_verified, 6144);
    assert!(report.issues.is_empty());

    let summary = report.asset_summaries.get("stem-vocal");
    assert!(summary.is_some());
    if let Some(s) = summary {
        assert!(s.pcm_bit_exact_checked);
        assert!(s.pcm_bit_exact_passed);
        assert_eq!(s.frames_verified, 2);
    }
    Ok(())
}

#[test]
fn test_bundle_rejects_unsafe_paths_and_policy_violations() -> Result<(), BundleFlacError> {
    let policy = BundleCompressionPolicy::studio_archival_default();
    let mut builder = ProjectFlacArchiveBuilder::new(
        "bundle-bad-01".to_string(),
        "异常测试工程".to_string(),
        1_798_867_200_000,
        48_000,
        policy,
    )?;

    let traversal = builder.add_auxiliary_file(
        "bad-path".to_string(),
        "../escape/project.json".to_string(),
        BundleAssetKind::ProjectDocumentJson,
        b"{}",
    );
    assert!(matches!(
        traversal,
        Err(BundleFlacError::InvalidRelativePath { .. })
    ));

    let pcm = make_test_pcm(48_000, 2, 16, 4096);
    let info_zero_md5 = FlacStreamInfo {
        min_block_size: 4096,
        max_block_size: 4096,
        min_frame_size: 0,
        max_frame_size: 0,
        sample_rate_hz: 48_000,
        channels: 2,
        bits_per_sample: 16,
        total_samples: 4096,
        pcm_md5: [0u8; 16],
    };
    let frames = build_valid_frames(
        &info_zero_md5,
        &[4096],
        FlacBlockingStrategy::FixedBlockSize,
        ChannelAssignment::Independent(2),
    )?;
    let missing_md5 = builder.add_flac_asset(
        "zero-md5".to_string(),
        "audio/zero.flac".to_string(),
        BundleAssetKind::AudioClipFlac,
        info_zero_md5,
        BTreeMap::new(),
        Vec::new(),
        frames,
    );
    assert!(matches!(
        missing_md5,
        Err(BundleFlacError::MissingPcmMd5 { .. })
    ));

    let info_vbr = FlacStreamInfo {
        min_block_size: 1024,
        max_block_size: 4096,
        min_frame_size: 0,
        max_frame_size: 0,
        sample_rate_hz: 48_000,
        channels: 2,
        bits_per_sample: 16,
        total_samples: 4096,
        pcm_md5: pcm.compute_pcm_md5()?,
    };
    let vbr_frames = build_valid_frames(
        &info_vbr,
        &[2048, 2048],
        FlacBlockingStrategy::VariableBlockSize,
        ChannelAssignment::MidSide,
    )?;
    let vbr_err = builder.add_flac_asset(
        "vbr-track".to_string(),
        "audio/vbr.flac".to_string(),
        BundleAssetKind::AudioStemFlac,
        info_vbr,
        BTreeMap::new(),
        Vec::new(),
        vbr_frames,
    );
    assert!(matches!(
        vbr_err,
        Err(BundleFlacError::VariableBlockSizeDisallowed { .. })
    ));
    Ok(())
}

#[test]
fn test_verify_detects_manifest_tamper_and_sample_rate_warning() -> Result<(), BundleFlacError> {
    let pcm = make_test_pcm(44_100, 1, 16, 2048);
    let info = FlacStreamInfo {
        min_block_size: 2048,
        max_block_size: 2048,
        min_frame_size: 0,
        max_frame_size: 0,
        sample_rate_hz: 44_100,
        channels: 1,
        bits_per_sample: 16,
        total_samples: 2048,
        pcm_md5: pcm.compute_pcm_md5()?,
    };
    let frames = build_valid_frames(
        &info,
        &[2048],
        FlacBlockingStrategy::FixedBlockSize,
        ChannelAssignment::Independent(1),
    )?;

    let policy = BundleCompressionPolicy::fast_transfer_preset();
    let mut builder = ProjectFlacArchiveBuilder::new(
        "bundle-warn-01".to_string(),
        "混音警告测试".to_string(),
        1_798_867_200_000,
        48_000,
        policy,
    )?;
    builder.add_flac_asset(
        "mono-click".to_string(),
        "audio/click.flac".to_string(),
        BundleAssetKind::AudioClipFlac,
        info,
        BTreeMap::new(),
        Vec::new(),
        frames,
    )?;
    let manifest = builder.seal()?;

    let mut decoded_map = BTreeMap::new();
    decoded_map.insert("mono-click".to_string(), pcm.clone());
    let report = verify_project_bundle(&manifest, &decoded_map)?;
    assert_eq!(report.verdict, BundleVerifyVerdict::PassedWithWarnings);
    assert_eq!(report.issues.len(), 1);
    assert_eq!(report.issues[0].severity, IssueSeverity::Warning);

    let mut tampered_pcm = pcm;
    tampered_pcm.interleaved_samples[0] ^= 0x0001;
    let mut bad_decoded_map = BTreeMap::new();
    bad_decoded_map.insert("mono-click".to_string(), tampered_pcm);
    let failed_report = verify_project_bundle(&manifest, &bad_decoded_map)?;
    assert_eq!(failed_report.verdict, BundleVerifyVerdict::Failed);

    let mut tampered_manifest = manifest;
    tampered_manifest.project_name = "被篡改工程名".to_string();
    let tamper_err = verify_project_bundle(&tampered_manifest, &BTreeMap::new());
    assert!(matches!(
        tamper_err,
        Err(BundleFlacError::ManifestFingerprintMismatch { .. })
    ));
    Ok(())
}

#[test]
fn test_diff_manifests_and_compression_profiles() -> Result<(), BundleFlacError> {
    assert_eq!(CompressionProfile::FastArchive.level()?, 1);
    assert_eq!(
        CompressionProfile::BalancedArchive.recommended_block_size()?,
        4096
    );
    assert_eq!(CompressionProfile::MaxArchive.max_lpc_order()?, 12);
    assert!(matches!(
        CompressionProfile::Custom(9).level(),
        Err(BundleFlacError::InvalidCompressionLevel { level: 9 })
    ));

    let pcm_a = make_test_pcm(48_000, 2, 24, 2048);
    let info_a = FlacStreamInfo {
        min_block_size: 2048,
        max_block_size: 2048,
        min_frame_size: 0,
        max_frame_size: 0,
        sample_rate_hz: 48_000,
        channels: 2,
        bits_per_sample: 24,
        total_samples: 2048,
        pcm_md5: pcm_a.compute_pcm_md5()?,
    };
    let frames_a = build_valid_frames(
        &info_a,
        &[2048],
        FlacBlockingStrategy::FixedBlockSize,
        ChannelAssignment::MidSide,
    )?;

    let mut b1 = ProjectFlacArchiveBuilder::new(
        "bundle-v1".to_string(),
        "差异对比工程".to_string(),
        1_798_867_200_000,
        48_000,
        BundleCompressionPolicy::studio_archival_default(),
    )?;
    b1.add_flac_asset(
        "track-a".to_string(),
        "audio/a.flac".to_string(),
        BundleAssetKind::AudioStemFlac,
        info_a.clone(),
        BTreeMap::new(),
        Vec::new(),
        frames_a.clone(),
    )?;
    b1.add_auxiliary_file(
        "meta-1".to_string(),
        "meta/project.json".to_string(),
        BundleAssetKind::ProjectDocumentJson,
        b"{\"rev\":1}",
    )?;
    let m1 = b1.seal()?;

    let pcm_b = make_test_pcm(48_000, 2, 24, 4096);
    let info_b = FlacStreamInfo {
        min_block_size: 4096,
        max_block_size: 4096,
        min_frame_size: 0,
        max_frame_size: 0,
        sample_rate_hz: 48_000,
        channels: 2,
        bits_per_sample: 24,
        total_samples: 4096,
        pcm_md5: pcm_b.compute_pcm_md5()?,
    };
    let frames_b = build_valid_frames(
        &info_b,
        &[4096],
        FlacBlockingStrategy::FixedBlockSize,
        ChannelAssignment::RightSide,
    )?;

    let mut b2 = ProjectFlacArchiveBuilder::new(
        "bundle-v2".to_string(),
        "差异对比工程".to_string(),
        1_798_867_260_000,
        48_000,
        BundleCompressionPolicy::studio_archival_default(),
    )?;
    b2.add_flac_asset(
        "track-a".to_string(),
        "audio/a.flac".to_string(),
        BundleAssetKind::AudioStemFlac,
        info_a,
        BTreeMap::new(),
        Vec::new(),
        frames_a,
    )?;
    b2.add_flac_asset(
        "track-b".to_string(),
        "audio/b.flac".to_string(),
        BundleAssetKind::FreezeTrackFlac,
        info_b,
        BTreeMap::new(),
        Vec::new(),
        frames_b,
    )?;
    b2.add_auxiliary_file(
        "meta-1".to_string(),
        "meta/project.json".to_string(),
        BundleAssetKind::ProjectDocumentJson,
        b"{\"rev\":2,\"extra\":true}",
    )?;
    let m2 = b2.seal()?;

    let diff = diff_bundle_manifests(&m1, &m2);
    assert!(diff.added_flac_assets.contains("track-b"));
    assert!(diff.removed_flac_assets.is_empty());
    assert!(diff.modified_flac_assets.is_empty());
    assert!(diff.modified_auxiliary_files.contains("meta-1"));
    assert!(diff.archive_bytes_delta > 0);
    assert!(diff.fingerprint_changed);
    Ok(())
}
