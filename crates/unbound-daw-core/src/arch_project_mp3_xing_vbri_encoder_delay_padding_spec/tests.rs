use super::*;

fn build_mpeg1_l3_frame_header(bitrate_idx: u8, sr_idx: u8, ch_mode_bits: u8) -> [u8; 4] {
    let b0 = 0xFF;
    let b1 = 0xFB;
    let b2 = ((bitrate_idx & 0x0F) << 4) | ((sr_idx & 0x03) << 2);
    let b3 = (ch_mode_bits & 0x03) << 6;
    [b0, b1, b2, b3]
}

fn build_xing_lame_frame(
    tag: &[u8; 4],
    frames: u32,
    bytes: u32,
    quality: u32,
    delay: u32,
    padding: u32,
    encoder: &[u8; 9],
) -> Vec<u8> {
    let mut buf = Vec::new();
    buf.extend_from_slice(&build_mpeg1_l3_frame_header(9, 0, 0));
    buf.resize(4 + 32, 0);
    buf.extend_from_slice(tag);
    let flags: u32 = 0x000F;
    buf.extend_from_slice(&flags.to_be_bytes());
    buf.extend_from_slice(&frames.to_be_bytes());
    buf.extend_from_slice(&bytes.to_be_bytes());
    for i in 0u8..100u8 {
        let entry = ((u32::from(i) * 256) / 100) as u8;
        buf.push(entry);
    }
    buf.extend_from_slice(&quality.to_be_bytes());

    let mut lame = [0u8; 36];
    lame[0..9].copy_from_slice(encoder);
    lame[9] = 0x03;
    let dp = match encode_delay_padding_24bit(delay, padding) {
        Ok(arr) => arr,
        Err(err) => {
            assert!(false, "延迟填充编码失败：{err}");
            [0, 0, 0]
        }
    };
    lame[21..24].copy_from_slice(&dp);
    lame[28..32].copy_from_slice(&bytes.to_be_bytes());
    let mcrc: u16 = 0x1234;
    let tcrc = crc16_ibm(&lame[0..34]);
    lame[32..34].copy_from_slice(&mcrc.to_be_bytes());
    lame[34..36].copy_from_slice(&tcrc.to_be_bytes());
    buf.extend_from_slice(&lame);
    buf
}

fn build_vbri_frame(frames: u32, bytes: u32, delay: u16, entry_deltas: &[u16]) -> Vec<u8> {
    let mut buf = Vec::new();
    buf.extend_from_slice(&build_mpeg1_l3_frame_header(9, 1, 0));
    buf.resize(36, 0);
    buf.extend_from_slice(b"VBRI");
    buf.extend_from_slice(&1u16.to_be_bytes());
    buf.extend_from_slice(&delay.to_be_bytes());
    buf.extend_from_slice(&75u16.to_be_bytes());
    buf.extend_from_slice(&bytes.to_be_bytes());
    buf.extend_from_slice(&frames.to_be_bytes());
    buf.extend_from_slice(&(entry_deltas.len() as u16).to_be_bytes());
    buf.extend_from_slice(&2u16.to_be_bytes());
    buf.extend_from_slice(&2u16.to_be_bytes());
    buf.extend_from_slice(&10u16.to_be_bytes());
    for &delta in entry_deltas {
        buf.extend_from_slice(&delta.to_be_bytes());
    }
    buf
}

#[test]
fn parse_mpeg_header_and_reject_invalid() {
    let hdr_bytes = build_mpeg1_l3_frame_header(9, 0, 0);
    let hdr = match parse_mpeg_frame_header(&hdr_bytes) {
        Ok(h) => h,
        Err(err) => {
            assert!(false, "帧头解析失败：{err}");
            return;
        }
    };
    assert_eq!(hdr.version, MpegVersion::Mpeg1);
    assert_eq!(hdr.layer, MpegLayer::Layer3);
    assert_eq!(hdr.bitrate_kbps, 128);
    assert_eq!(hdr.sample_rate_hz, 44100);
    assert_eq!(hdr.samples_per_frame, 1152);
    assert_eq!(hdr.channel_mode, ChannelMode::Stereo);
    assert_eq!(hdr.xing_offset(), 36);
    assert_eq!(hdr.frame_byte_len, 417);

    let short = parse_mpeg_frame_header(&[0xFF, 0xFB]);
    assert!(matches!(short, Err(Mp3VbrSpecError::FrameTooShort { .. })));

    let bad_sync = parse_mpeg_frame_header(&[0x00, 0x00, 0x00, 0x00]);
    assert_eq!(bad_sync, Err(Mp3VbrSpecError::InvalidFrameSync));

    let bad_msg = format!("{}", Mp3VbrSpecError::InvalidFrameSync);
    assert!(bad_msg.contains("同步字"));
}

#[test]
fn delay_padding_24bit_roundtrip_and_bounds() {
    let samples = [(0u32, 0u32), (576, 1200), (1105, 1983), (4095, 4095)];
    for (d, p) in samples {
        let encoded = match encode_delay_padding_24bit(d, p) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "编码失败：{err}");
                return;
            }
        };
        assert_eq!(decode_delay_padding_24bit(encoded), (d, p));
    }
    let overflow = encode_delay_padding_24bit(4096, 10);
    assert!(matches!(
        overflow,
        Err(Mp3VbrSpecError::InvalidDelayValue { .. })
    ));
}

#[test]
fn parse_xing_lame_and_gapless_trim_plan() {
    let frame = build_xing_lame_frame(b"Xing", 100, 41700, 80, 576, 1200, b"LAME3.100");
    let policy = GaplessPolicy::default();
    let meta = match parse_mp3_vbr_metadata(&frame, &policy) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "解析 Xing/LAME 失败：{err}");
            return;
        }
    };
    assert_eq!(meta.kind, Mp3HeaderKind::XingVbr);
    let xing = match meta.xing.as_ref() {
        Some(x) => x,
        None => {
            assert!(false, "缺少 Xing 头");
            return;
        }
    };
    assert_eq!(xing.frames, Some(100));
    assert_eq!(xing.bytes, Some(41700));
    assert_eq!(xing.quality, Some(80));
    let lame = match xing.lame_tag.as_ref() {
        Some(l) => l,
        None => {
            assert!(false, "缺少 LAME 标签");
            return;
        }
    };
    assert_eq!(lame.encoder_string, "LAME3.100");
    assert_eq!(lame.encoder_delay_samples, 576);
    assert_eq!(lame.encoder_padding_samples, 1200);
    assert_eq!(lame.music_crc, 0x1234);

    let offset_mid = xing.seek_byte_offset(50.0, 0);
    assert_eq!(offset_mid, Some(20850));

    let plan = match meta.trim_plan.as_ref() {
        Some(p) => p,
        None => {
            assert!(false, "缺少无间隙裁剪计划");
            return;
        }
    };
    assert!(plan.is_gapless_certified);
    assert_eq!(plan.raw_decoded_samples, 115200);
    assert_eq!(plan.leading_trim_samples, 576 + 529);
    assert_eq!(plan.trailing_trim_samples, 1200 - 529);
    assert_eq!(
        plan.effective_pcm_samples,
        115200 - (576 + 529) - (1200 - 529)
    );

    let mapped = plan.map_pcm_sample_to_frame(0);
    assert_eq!(mapped, Ok((0, 1105)));
    let (drop_front, keep_len) = plan.trim_pcm_window(0, 1152);
    assert_eq!(drop_front, 1105);
    assert_eq!(keep_len, 47);

    let bad_seek = plan.map_pcm_sample_to_frame(plan.effective_pcm_samples);
    assert!(matches!(
        bad_seek,
        Err(Mp3VbrSpecError::SeekOutOfRange { .. })
    ));
}

#[test]
fn parse_info_cbr_header() {
    let frame = build_xing_lame_frame(b"Info", 20, 8340, 100, 576, 600, b"LAME3.99r");
    let meta = match parse_mp3_vbr_metadata(&frame, &GaplessPolicy::default()) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "解析 Info 失败：{err}");
            return;
        }
    };
    assert_eq!(meta.kind, Mp3HeaderKind::XingInfoCbr);
    assert_eq!(meta.kind.label_zh(), "Info CBR 帧头");
}

#[test]
fn parse_vbri_header_and_seek() {
    let frame = build_vbri_frame(40, 16000, 576, &[100, 200, 300, 400]);
    let meta = match parse_mp3_vbr_metadata(&frame, &GaplessPolicy::default()) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "解析 VBRI 失败：{err}");
            return;
        }
    };
    assert_eq!(meta.kind, Mp3HeaderKind::VbriVbr);
    let vbri = match meta.vbri.as_ref() {
        Some(v) => v,
        None => {
            assert!(false, "缺少 VBRI 头");
            return;
        }
    };
    assert_eq!(vbri.toc_offsets, vec![200, 600, 1200, 2000]);
    assert_eq!(vbri.seek_byte_offset(0), Ok(200));
    assert_eq!(vbri.seek_byte_offset(15), Ok(600));
    assert!(matches!(
        vbri.seek_byte_offset(40),
        Err(Mp3VbrSpecError::SeekFrameOutOfRange { .. })
    ));
}

#[test]
fn trim_exceeds_stream_rejected() {
    let policy = GaplessPolicy::default();
    let res = compute_gapless_trim_plan(44100, 1152, 1, 1000, 800, &policy);
    assert!(matches!(
        res,
        Err(Mp3VbrSpecError::TrimExceedsStream { .. })
    ));
}

#[test]
fn registry_deduplication_and_summary() {
    let policy = GaplessPolicy::default();
    let xing_frame = build_xing_lame_frame(b"Xing", 50, 20000, 70, 576, 800, b"LAME3.100");
    let vbri_frame = build_vbri_frame(30, 12000, 0, &[100, 200, 300]);
    let meta_xing = match parse_mp3_vbr_metadata(&xing_frame, &policy) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "解析 Xing 失败：{err}");
            return;
        }
    };
    let meta_vbri = match parse_mp3_vbr_metadata(&vbri_frame, &policy) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "解析 VBRI 失败：{err}");
            return;
        }
    };

    let mut reg = Mp3MetadataRegistry::new();
    assert!(reg.insert("track_a", meta_xing.clone()).is_ok());
    assert!(matches!(
        reg.insert("track_a", meta_xing),
        Err(Mp3VbrSpecError::DuplicateTrackRecord { .. })
    ));
    assert!(reg.insert("track_b", meta_vbri).is_ok());
    assert!(reg.is_gapless_certified("track_a"));
    assert!(!reg.is_gapless_certified("track_b"));
    assert_eq!(reg.len(), 2);

    let summary = reg.summary();
    assert_eq!(summary.total_tracks, 2);
    assert_eq!(summary.gapless_certified_count, 1);
    assert_eq!(summary.kind_counts.get(&Mp3HeaderKind::XingVbr), Some(&1));
    assert_eq!(summary.kind_counts.get(&Mp3HeaderKind::VbriVbr), Some(&1));
    assert!(summary.total_effective_duration_us > 0);
    assert_ne!(summary.fingerprint, 0);
}
