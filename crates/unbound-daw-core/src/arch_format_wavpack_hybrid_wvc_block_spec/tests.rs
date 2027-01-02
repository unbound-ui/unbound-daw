use super::*;

fn sample_header(
    version: u16,
    flags: u32,
    block_index: u32,
    block_samples: u32,
) -> WavpackBlockHeader {
    WavpackBlockHeader {
        ck_id: *b"wvpk",
        ck_size: 24 + 64,
        version,
        block_index_u8: 0,
        total_samples_u8: 0,
        total_samples_low: 48000,
        block_index_low: block_index,
        block_samples,
        flags: WavpackFlags::from_raw(flags),
        crc: 0x1234_5678,
    }
}

fn standard_stereo_flags() -> u32 {
    0x0000_0001
        | FLAG_INITIAL_BLOCK
        | FLAG_FINAL_BLOCK
        | (10u32 << FLAG_SRATE_SHIFT)
        | FLAG_JOINT_STEREO
}

#[test]
fn header_roundtrip_encode_parse() -> Result<(), String> {
    let header = sample_header(0x0410, standard_stereo_flags(), 12, 1024);
    let encoded = header.encode().map_err(|e| e.to_string())?;
    let parsed = WavpackBlockHeader::parse(&encoded).map_err(|e| e.to_string())?;
    assert_eq!(parsed, header);
    assert_eq!(parsed.payload_len(), 64);
    assert_eq!(parsed.total_block_len(), Some(96));
    assert_eq!(parsed.flags.bytes_per_sample(), 2);
    assert_eq!(parsed.flags.standard_sample_rate(), Some(48000));
    Ok(())
}

#[test]
fn header_rejects_short_buffer_and_bad_magic() {
    let short = [0u8; 16];
    let err = WavpackBlockHeader::parse(&short);
    assert!(matches!(
        err,
        Err(WavpackSpecError::BufferTooShort {
            expected: 32,
            actual: 16
        })
    ));

    let mut bad_magic = [0u8; 32];
    bad_magic[0..4].copy_from_slice(b"RIFF");
    bad_magic[4..8].copy_from_slice(&24u32.to_le_bytes());
    bad_magic[8..10].copy_from_slice(&0x0410u16.to_le_bytes());
    let err = WavpackBlockHeader::parse(&bad_magic);
    assert!(matches!(err, Err(WavpackSpecError::InvalidMagic { .. })));
}

#[test]
fn header_rejects_small_ck_size_and_reserved_bits() {
    let mut h = sample_header(0x0410, standard_stereo_flags(), 0, 512);
    h.ck_size = 20;
    assert!(matches!(
        h.validate(),
        Err(WavpackSpecError::InvalidCkSize {
            ck_size: 20,
            minimum: 24
        })
    ));

    let h2 = sample_header(0x0410, standard_stereo_flags() | 0x1000_0000, 0, 512);
    assert!(matches!(
        h2.validate(),
        Err(WavpackSpecError::ReservedFlagsSet { bits: 0x1000_0000 })
    ));
}

#[test]
fn header_validates_flag_combinations() {
    let mono_joint = sample_header(
        0x0410,
        FLAG_MONO | FLAG_JOINT_STEREO | FLAG_INITIAL_BLOCK | FLAG_FINAL_BLOCK,
        0,
        256,
    );
    assert!(matches!(
        mono_joint.validate(),
        Err(WavpackSpecError::InvalidFlagCombination { .. })
    ));

    let non_hybrid_shape = sample_header(
        0x0410,
        FLAG_HYBRID_SHAPE | FLAG_INITIAL_BLOCK | FLAG_FINAL_BLOCK,
        0,
        256,
    );
    assert!(matches!(
        non_hybrid_shape.validate(),
        Err(WavpackSpecError::InvalidFlagCombination { .. })
    ));

    let dsd_hybrid = sample_header(
        0x0410,
        FLAG_DSD | FLAG_HYBRID | FLAG_INITIAL_BLOCK | FLAG_FINAL_BLOCK,
        0,
        256,
    );
    assert!(matches!(
        dsd_hybrid.validate(),
        Err(WavpackSpecError::InvalidFlagCombination { .. })
    ));

    let float_2byte = sample_header(
        0x0410,
        FLAG_FLOAT_DATA | 0x01 | FLAG_INITIAL_BLOCK | FLAG_FINAL_BLOCK,
        0,
        256,
    );
    assert!(matches!(
        float_2byte.validate(),
        Err(WavpackSpecError::InvalidFlagCombination { .. })
    ));
}

#[test]
fn extended_40bit_and_unknown_samples() -> Result<(), String> {
    let mut h = sample_header(0x0410, standard_stereo_flags(), 0x0000_0010, 4096);
    h.block_index_u8 = 0x02;
    h.total_samples_u8 = 0x01;
    h.total_samples_low = 0x0000_0500;
    h.validate().map_err(|e| e.to_string())?;
    assert_eq!(h.full_block_index(), 0x0002_0000_0010);
    assert_eq!(h.full_total_samples(), Some(0x0001_0000_0500));

    h.total_samples_u8 = 0xFF;
    h.total_samples_low = u32::MAX;
    assert_eq!(h.full_total_samples(), None);
    Ok(())
}

#[test]
fn version_compatibility_matrix() -> Result<(), String> {
    let mut legacy = sample_header(0x0405, standard_stereo_flags(), 0, 1024);
    let report = evaluate_version_compat(&legacy).map_err(|e| e.to_string())?;
    assert_eq!(report.tier, WavpackVersionTier::V4Legacy);
    assert_eq!(report.minimum_decoder_version, 0x0402);

    legacy.flags = WavpackFlags::from_raw(standard_stereo_flags() | FLAG_USE_IIR);
    assert!(matches!(
        legacy.validate(),
        Err(WavpackSpecError::VersionFeatureMismatch { .. })
    ));

    let mut v4_dsd = sample_header(
        0x040F,
        FLAG_DSD | FLAG_INITIAL_BLOCK | FLAG_FINAL_BLOCK,
        0,
        1024,
    );
    assert!(matches!(
        v4_dsd.validate(),
        Err(WavpackSpecError::VersionFeatureMismatch { .. })
    ));
    v4_dsd.version = 0x0410;
    let r_dsd = evaluate_version_compat(&v4_dsd).map_err(|e| e.to_string())?;
    assert_eq!(r_dsd.minimum_decoder_version, 0x0410);
    assert!(r_dsd.uses_dsd);

    let mut v4_ext = sample_header(0x0407, standard_stereo_flags(), 0, 1024);
    v4_ext.block_index_u8 = 1;
    assert!(matches!(
        v4_ext.validate(),
        Err(WavpackSpecError::VersionFeatureMismatch { .. })
    ));

    let bad_ver = sample_header(0x0401, standard_stereo_flags(), 0, 1024);
    assert!(matches!(
        bad_ver.validate(),
        Err(WavpackSpecError::UnsupportedVersion { version: 0x0401 })
    ));
    Ok(())
}

#[test]
fn hybrid_pair_validation_success_and_failures() -> Result<(), String> {
    let wv_flags = standard_stereo_flags() | FLAG_HYBRID | FLAG_HYBRID_BITRATE | FLAG_HYBRID_SHAPE;
    let wv = sample_header(0x0410, wv_flags, 100, 2048);
    let mut wvc = sample_header(0x0410, wv_flags, 100, 2048);
    wvc.crc = 0xCAFE_BABE;

    let pair = validate_hybrid_pair(&wv, &wvc).map_err(|e| e.to_string())?;
    assert!(pair.restores_lossless);
    assert_eq!(pair.block_index, 100);
    assert_eq!(pair.wv_crc, 0x1234_5678);
    assert_eq!(pair.wvc_crc, 0xCAFE_BABE);

    let lossless = sample_header(0x0410, standard_stereo_flags(), 100, 2048);
    assert!(matches!(
        validate_hybrid_pair(&lossless, &wvc),
        Err(WavpackSpecError::HybridPairMismatch { .. })
    ));

    let mut bad_idx = wvc.clone();
    bad_idx.block_index_low = 101;
    assert!(matches!(
        validate_hybrid_pair(&wv, &bad_idx),
        Err(WavpackSpecError::HybridPairMismatch { .. })
    ));

    let mut bad_samples = wvc.clone();
    bad_samples.block_samples = 1024;
    assert!(matches!(
        validate_hybrid_pair(&wv, &bad_samples),
        Err(WavpackSpecError::HybridPairMismatch { .. })
    ));

    let mut bad_rate = wvc;
    bad_rate.flags =
        WavpackFlags::from_raw((wv_flags & !FLAG_SRATE_MASK) | (9u32 << FLAG_SRATE_SHIFT));
    assert!(matches!(
        validate_hybrid_pair(&wv, &bad_rate),
        Err(WavpackSpecError::HybridPairMismatch { .. })
    ));
    Ok(())
}

#[test]
fn multichannel_assembly_surround_5_1_and_errors() -> Result<(), String> {
    let base_rate = 10u32 << FLAG_SRATE_SHIFT;
    let b0 = sample_header(0x0410, 0x01 | FLAG_INITIAL_BLOCK | base_rate, 0, 1024);
    let b1 = sample_header(0x0410, 0x01 | FLAG_MONO | base_rate, 0, 1024);
    let b2 = sample_header(0x0410, 0x01 | FLAG_MONO | base_rate, 0, 1024);
    let b3 = sample_header(
        0x0410,
        0x01 | FLAG_FINAL_BLOCK | FLAG_FALSE_STEREO | base_rate,
        0,
        1024,
    );

    let group = assemble_multichannel_group(&[b0.clone(), b1.clone(), b2.clone(), b3])
        .map_err(|e| e.to_string())?;
    assert_eq!(group.total_logical_channels, 6);
    assert_eq!(group.total_physical_channels, 5);
    assert_eq!(group.entries.len(), 4);
    assert_eq!(group.assigned_channels.len(), 6);

    assert!(matches!(
        assemble_multichannel_group(&[]),
        Err(WavpackSpecError::MultichannelSequence { .. })
    ));
    assert!(matches!(
        assemble_multichannel_group(&[b1.clone(), b0.clone()]),
        Err(WavpackSpecError::MultichannelSequence { .. })
    ));
    assert!(matches!(
        assemble_multichannel_group(&[b0.clone(), b1]),
        Err(WavpackSpecError::MultichannelSequence { .. })
    ));

    let dup_init = sample_header(
        0x0410,
        0x01 | FLAG_INITIAL_BLOCK | FLAG_FINAL_BLOCK | base_rate,
        0,
        1024,
    );
    assert!(matches!(
        assemble_multichannel_group(&[b0, dup_init]),
        Err(WavpackSpecError::MultichannelSequence { .. })
    ));
    Ok(())
}

#[test]
fn sub_block_header_small_large_and_truncated() -> Result<(), String> {
    let small = [0x0D, 0x02, 1, 2, 3, 4];
    let s = WavpackSubBlockHeader::parse(&small).map_err(|e| e.to_string())?;
    assert_eq!(s.function_id, 0x0D);
    assert!(!s.non_decoder);
    assert!(!s.large);
    assert_eq!(s.payload_bytes, 4);
    assert_eq!(s.header_len, 2);

    let mut large = vec![0xC2, 0x03, 0x00, 0x00];
    large.extend_from_slice(&[0u8; 6]);
    let l = WavpackSubBlockHeader::parse(&large).map_err(|e| e.to_string())?;
    assert_eq!(l.function_id, 0x02);
    assert!(l.non_decoder);
    assert!(l.large);
    assert_eq!(l.word_count, 3);
    assert_eq!(l.payload_bytes, 6);

    let truncated = [0x0D, 0x04, 1, 2];
    assert!(matches!(
        WavpackSubBlockHeader::parse(&truncated),
        Err(WavpackSpecError::InvalidSubBlock { .. })
    ));
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let msg = WavpackSpecError::UnsupportedVersion { version: 0x0399 }.to_string();
    assert!(msg.contains("不支持"));
    assert!(msg.contains("版本"));
    let msg2 = WavpackSpecError::HybridPairMismatch {
        detail: String::from("测试"),
    }
    .to_string();
    assert!(msg2.contains("校正文件"));
}
