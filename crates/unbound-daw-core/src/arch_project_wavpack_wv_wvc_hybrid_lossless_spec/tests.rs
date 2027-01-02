use super::{
    Md5IntegrityStatus, PairMismatchKind, PairStatus, WavPackBlock, WavPackBlockHeader,
    WavPackFlags, WavPackSpecError, WavPackSubBlock, WavPackSubBlockId, audit_hybrid_pair,
    compute_md5, format_md5_hex, parse_block_header, parse_stream, parse_sub_blocks,
    verify_md5_digest,
};

fn build_hybrid_flags(srate_index: u32, initial: bool, final_blk: bool) -> WavPackFlags {
    let mut bits = 2u32;
    bits |= 0x0000_0008;
    bits |= srate_index << 23;
    if initial {
        bits |= 0x0000_0800;
    }
    if final_blk {
        bits |= 0x0000_1000;
    }
    WavPackFlags::from_bits(bits)
}

fn make_wv_block(
    block_index: u32,
    block_samples: u32,
    total_samples: u32,
    crc: u32,
    initial: bool,
    final_blk: bool,
    md5: Option<[u8; 16]>,
) -> WavPackBlock {
    let mut sub_blocks = vec![WavPackSubBlock {
        id: WavPackSubBlockId::WvBitstream,
        odd_size: false,
        large_size: false,
        data: vec![0xAA, 0xBB, 0xCC, 0xDD],
    }];
    if let Some(digest) = md5 {
        sub_blocks.push(WavPackSubBlock {
            id: WavPackSubBlockId::Md5Checksum,
            odd_size: false,
            large_size: false,
            data: digest.to_vec(),
        });
    }
    WavPackBlock {
        header: WavPackBlockHeader {
            ck_id: *b"wvpk",
            ck_size: 24,
            version: 0x0410,
            track_no: 0,
            index_no: 0,
            total_samples,
            block_index,
            block_samples,
            flags: build_hybrid_flags(10, initial, final_blk),
            crc,
        },
        sub_blocks,
    }
}

fn make_wvc_block(
    block_index: u32,
    block_samples: u32,
    total_samples: u32,
    crc: u32,
    initial: bool,
    final_blk: bool,
) -> WavPackBlock {
    WavPackBlock {
        header: WavPackBlockHeader {
            ck_id: *b"wvpk",
            ck_size: 24,
            version: 0x0410,
            track_no: 0,
            index_no: 0,
            total_samples,
            block_index,
            block_samples,
            flags: build_hybrid_flags(10, initial, final_blk),
            crc,
        },
        sub_blocks: vec![WavPackSubBlock {
            id: WavPackSubBlockId::WvcBitstream,
            odd_size: false,
            large_size: false,
            data: vec![0x11, 0x22, 0x33, 0x44],
        }],
    }
}

#[test]
fn md5_rfc1321_vectors() {
    assert_eq!(
        format_md5_hex(&compute_md5(b"")),
        "d41d8cd98f00b204e9800998ecf8427e"
    );
    assert_eq!(
        format_md5_hex(&compute_md5(b"abc")),
        "900150983cd24fb0d6963f7d28e17f72"
    );
    assert_eq!(
        format_md5_hex(&compute_md5(b"message digest")),
        "f96b697d7cb7938d525a2f31aaf161d0"
    );
}

#[test]
fn block_header_roundtrip_and_errors() {
    let blk = make_wv_block(0, 1024, 1024, 0x1234_5678, true, true, None);
    let encoded = blk.encode();
    let parsed = parse_block_header(&encoded);
    assert!(parsed.is_ok());
    if let Ok(hdr) = parsed {
        assert_eq!(hdr.ck_id, *b"wvpk");
        assert_eq!(hdr.version, 0x0410);
        assert_eq!(hdr.block_samples, 1024);
        assert_eq!(hdr.crc, 0x1234_5678);
        assert_eq!(hdr.flags.bits_per_sample(), 24);
        assert_eq!(hdr.flags.standard_sample_rate(), Some(48000));
        assert!(hdr.flags.is_hybrid());
        assert!(hdr.flags.is_initial_block());
        assert!(hdr.flags.is_final_block());
    }

    let bad_magic = b"RIFF0000000000000000000000000000";
    assert!(matches!(
        parse_block_header(bad_magic),
        Err(WavPackSpecError::InvalidMagic { .. })
    ));

    let short = [0u8; 12];
    assert!(matches!(
        parse_block_header(&short),
        Err(WavPackSpecError::BufferTooShort { .. })
    ));

    let mut reserved_bytes = encoded.clone();
    reserved_bytes[24..28].copy_from_slice(&(0x8000_0000u32).to_le_bytes());
    assert!(matches!(
        parse_block_header(&reserved_bytes),
        Err(WavPackSpecError::ReservedFlagSet { .. })
    ));
}

#[test]
fn sub_block_odd_size_and_custom_srate() {
    let custom_sr = WavPackSubBlock {
        id: WavPackSubBlockId::SampleRate,
        odd_size: true,
        large_size: false,
        data: vec![0x44, 0xAC, 0x00],
    };
    let encoded = custom_sr.encode();
    let parsed = parse_sub_blocks(&encoded);
    assert!(parsed.is_ok());
    if let Ok(list) = parsed {
        assert_eq!(list.len(), 1);
        assert!(list[0].odd_size);
        assert_eq!(list[0].data, vec![0x44, 0xAC, 0x00]);
    }
}

#[test]
fn hybrid_pair_matched_lossless_and_md5() {
    let pcm = b"unbound-daw-hybrid-lossless-pcm-fixture";
    let digest = compute_md5(pcm);
    let wv = vec![
        make_wv_block(0, 512, 1024, 0xDEAD_BEEF, true, false, Some(digest)),
        make_wv_block(512, 512, 1024, 0xCAFE_BABE, false, true, None),
    ];
    let wvc = vec![
        make_wvc_block(0, 512, 1024, 0xDEAD_BEEF, true, false),
        make_wvc_block(512, 512, 1024, 0xCAFE_BABE, false, true),
    ];

    let mut wv_bytes = Vec::new();
    for b in &wv {
        wv_bytes.extend_from_slice(&b.encode());
    }
    let parsed_wv = parse_stream(&wv_bytes);
    assert!(parsed_wv.is_ok());

    let report = audit_hybrid_pair(&wv, Some(&wvc), Some(pcm));
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.status, PairStatus::MatchedLossless);
        assert_eq!(r.paired_block_count, 2);
        assert!(r.mismatches.is_empty());
        assert_eq!(r.md5_status, Md5IntegrityStatus::Verified { digest });
    }
}

#[test]
fn hybrid_pair_lossy_only_without_wvc() {
    let pcm = b"lossy-only-stream";
    let digest = compute_md5(pcm);
    let wv = vec![make_wv_block(
        0,
        256,
        256,
        0x0102_0304,
        true,
        true,
        Some(digest),
    )];
    let report = audit_hybrid_pair(&wv, None, Some(pcm));
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.status, PairStatus::LossyOnlyNoCorrection);
        assert_eq!(r.missing_wvc_indices.len(), 1);
        assert!(r.missing_wvc_indices.contains(&0));
    }
}

#[test]
fn hybrid_pair_detects_crc_and_md5_mismatch() {
    let pcm = b"original-audio";
    let bad_pcm = b"corrupted-audio";
    let digest = compute_md5(pcm);
    let wv = vec![make_wv_block(
        0,
        512,
        512,
        0x1111_2222,
        true,
        true,
        Some(digest),
    )];
    let wvc = vec![make_wvc_block(0, 512, 512, 0x3333_4444, true, true)];

    assert!(matches!(
        verify_md5_digest(digest, bad_pcm),
        Err(WavPackSpecError::Md5Mismatch { .. })
    ));

    let report = audit_hybrid_pair(&wv, Some(&wvc), Some(bad_pcm));
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.status, PairStatus::MismatchDetected);
        assert!(
            r.mismatches
                .iter()
                .any(|m| m.kind == PairMismatchKind::CrcMismatch)
        );
        assert!(matches!(r.md5_status, Md5IntegrityStatus::Mismatch { .. }));
    }
}

#[test]
fn stream_continuity_error_reported_in_chinese() {
    let wv = vec![
        make_wv_block(0, 512, 1024, 0x1, true, false, None),
        make_wv_block(600, 424, 1024, 0x2, false, true, None),
    ];
    let err = audit_hybrid_pair(&wv, None, None);
    assert!(matches!(
        err,
        Err(WavPackSpecError::SequenceDiscontinuity { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("采样索引不连续"));
    }
}
