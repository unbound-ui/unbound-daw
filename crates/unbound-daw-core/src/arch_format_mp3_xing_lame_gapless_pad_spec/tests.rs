use super::*;

fn build_synthetic_frame(
    version_bits: u8,
    bitrate_index: u8,
    sample_rate_index: u8,
    channel_mode_bits: u8,
    tag: &[u8; 4],
    frame_count: Option<u32>,
    byte_count: Option<u32>,
    toc: Option<[u8; 100]>,
    quality: Option<u32>,
    lame_version: &[u8; 9],
    encoder_delay: u16,
    encoder_padding: u16,
    music_length: u32,
    corrupt_crc: bool,
) -> Vec<u8> {
    let mut buf = vec![0u8; 417];
    buf[0] = 0xFF;
    buf[1] = 0xE0 | ((version_bits & 0x03) << 3) | (0b01 << 1) | 0x01;
    buf[2] = ((bitrate_index & 0x0F) << 4) | ((sample_rate_index & 0x03) << 2);
    buf[3] = (channel_mode_bits & 0x03) << 6;

    let version = match version_bits {
        0b11 => MpegVersion::Mpeg1,
        0b10 => MpegVersion::Mpeg2,
        _ => MpegVersion::Mpeg25,
    };
    let mode = match channel_mode_bits {
        0 => ChannelMode::Stereo,
        1 => ChannelMode::JointStereo,
        2 => ChannelMode::DualChannel,
        _ => ChannelMode::Mono,
    };
    let xing_offset = version.xing_offset(mode);
    buf[xing_offset..xing_offset + 4].copy_from_slice(tag);
    let mut cursor = xing_offset + 4;
    let mut flags = 0u32;
    if frame_count.is_some() {
        flags |= 0x01;
    }
    if byte_count.is_some() {
        flags |= 0x02;
    }
    if toc.is_some() {
        flags |= 0x04;
    }
    if quality.is_some() {
        flags |= 0x08;
    }
    buf[cursor..cursor + 4].copy_from_slice(&flags.to_be_bytes());
    cursor += 4;
    if let Some(count) = frame_count {
        buf[cursor..cursor + 4].copy_from_slice(&count.to_be_bytes());
        cursor += 4;
    }
    if let Some(bytes_total) = byte_count {
        buf[cursor..cursor + 4].copy_from_slice(&bytes_total.to_be_bytes());
        cursor += 4;
    }
    if let Some(table) = toc {
        buf[cursor..cursor + 100].copy_from_slice(&table);
        cursor += 100;
    }
    if let Some(q) = quality {
        buf[cursor..cursor + 4].copy_from_slice(&q.to_be_bytes());
        cursor += 4;
    }
    let lame_offset = cursor;
    buf[lame_offset..lame_offset + 9].copy_from_slice(lame_version);
    buf[lame_offset + 9] = (0u8 << 4) | 4u8;
    buf[lame_offset + 10] = 195;
    let b0 = ((encoder_delay >> 4) & 0xFF) as u8;
    let b1 = (((encoder_delay & 0x0F) << 4) | ((encoder_padding >> 8) & 0x0F)) as u8;
    let b2 = (encoder_padding & 0xFF) as u8;
    buf[lame_offset + 21] = b0;
    buf[lame_offset + 22] = b1;
    buf[lame_offset + 23] = b2;
    buf[lame_offset + 24] = (-2i8) as u8;
    buf[lame_offset + 28..lame_offset + 32].copy_from_slice(&music_length.to_be_bytes());
    let crc = compute_crc16_ibm(&buf[..lame_offset + 34]);
    let stored_crc = if corrupt_crc { crc ^ 0x00FF } else { crc };
    buf[lame_offset + 34..lame_offset + 36].copy_from_slice(&stored_crc.to_be_bytes());
    buf
}

#[test]
fn parse_mpeg1_stereo_xing_and_lame_valid() {
    let mut toc = [0u8; 100];
    for (idx, item) in toc.iter_mut().enumerate() {
        *item = (idx * 2) as u8;
    }
    let frame = build_synthetic_frame(
        0b11,
        9,
        0,
        1,
        b"Xing",
        Some(101),
        Some(42_000),
        Some(toc),
        Some(80),
        b"LAME3.100",
        576,
        1344,
        41_583,
        false,
    );
    let hdr = match MpegFrameHeader::parse(&frame) {
        Ok(h) => h,
        Err(err) => {
            assert!(false, "帧头解析失败: {err}");
            return;
        }
    };
    assert_eq!(hdr.version, MpegVersion::Mpeg1);
    assert_eq!(hdr.bitrate_kbps, 128);
    assert_eq!(hdr.sample_rate_hz, 44_100);
    assert_eq!(hdr.channel_mode, ChannelMode::JointStereo);
    assert_eq!(hdr.frame_size_bytes(), 417);
    assert_eq!(hdr.xing_offset(), 36);

    let xing = match XingHeader::parse_from_frame(&frame, hdr) {
        Ok(x) => x,
        Err(err) => {
            assert!(false, "Xing 解析失败: {err}");
            return;
        }
    };
    assert_eq!(xing.kind, XingTagKind::XingVbr);
    assert_eq!(xing.frame_count, Some(101));
    assert_eq!(xing.byte_count, Some(42_000));
    assert_eq!(xing.vbr_quality, Some(80));

    let lame = match LameHeader::parse_from_frame(&frame, xing.lame_offset) {
        Ok(l) => l,
        Err(err) => {
            assert!(false, "LAME 解析失败: {err}");
            return;
        }
    };
    assert_eq!(lame.encoder_version, "LAME3.100");
    assert_eq!(lame.encoder_delay_samples, 576);
    assert_eq!(lame.encoder_padding_samples, 1344);
    assert_eq!(lame.lowpass_hz, 19_500);
    assert_eq!(lame.mp3_gain, -2);
    assert_eq!(lame.music_length_bytes, 41_583);
    assert!(lame.crc_valid);
}

#[test]
fn parse_mpeg2_mono_info_tag_offset() {
    let frame = build_synthetic_frame(
        0b10,
        8,
        1,
        3,
        b"Info",
        Some(51),
        Some(12_000),
        None,
        None,
        b"LAME3.99r",
        576,
        576,
        11_500,
        false,
    );
    let hdr = match MpegFrameHeader::parse(&frame) {
        Ok(h) => h,
        Err(err) => {
            assert!(false, "帧头解析失败: {err}");
            return;
        }
    };
    assert_eq!(hdr.version, MpegVersion::Mpeg2);
    assert_eq!(hdr.samples_per_frame(), 576);
    assert_eq!(hdr.sample_rate_hz, 24_000);
    assert_eq!(hdr.channel_mode.channel_count(), 1);
    assert_eq!(hdr.xing_offset(), 13);
    let plan = match build_gapless_trim_plan(&frame, GaplessTrimPolicy::standard(), None, None) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "计划构建失败: {err}");
            return;
        }
    };
    assert_eq!(plan.audio_frame_count, 50);
    assert_eq!(plan.raw_total_samples, 28_800);
    assert_eq!(plan.leading_trim_samples, 1105);
    assert_eq!(plan.trailing_trim_samples, 576);
    assert_eq!(plan.effective_samples, 27_119);
}

#[test]
fn crc_mismatch_strict_and_lenient() {
    let frame = build_synthetic_frame(
        0b11,
        9,
        0,
        0,
        b"Xing",
        Some(11),
        None,
        None,
        None,
        b"LAME3.100",
        576,
        800,
        0,
        true,
    );
    let strict_err = build_gapless_trim_plan(&frame, GaplessTrimPolicy::standard(), None, None);
    assert!(matches!(
        strict_err,
        Err(GaplessSpecError::InfoCrcMismatch { .. })
    ));
    let mut lenient = GaplessTrimPolicy::standard();
    lenient.require_info_crc_match = false;
    let plan = match build_gapless_trim_plan(&frame, lenient, None, None) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "宽松策略不应失败: {err}");
            return;
        }
    };
    assert!(!plan.crc_valid);
    assert_eq!(plan.warnings.len(), 1);
}

#[test]
fn reject_over_trimmed_and_stream_mismatch() {
    let frame = build_synthetic_frame(
        0b11,
        9,
        0,
        0,
        b"Xing",
        Some(2),
        None,
        None,
        None,
        b"LAME3.100",
        576,
        1000,
        5000,
        false,
    );
    let err = build_gapless_trim_plan(&frame, GaplessTrimPolicy::standard(), None, None);
    assert!(matches!(
        err,
        Err(GaplessSpecError::TrimExceedsTotalSamples { .. })
    ));
    let mismatch = build_gapless_trim_plan(&frame, GaplessTrimPolicy::standard(), None, Some(4999));
    assert!(matches!(
        mismatch,
        Err(GaplessSpecError::StreamLengthMismatch {
            declared: 5000,
            actual: 4999
        })
    ));
}

#[test]
fn reject_non_monotonic_toc_and_bad_headers() {
    let mut toc = [0u8; 100];
    toc[10] = 50;
    toc[11] = 49;
    let frame = build_synthetic_frame(
        0b11,
        9,
        0,
        0,
        b"Xing",
        Some(10),
        None,
        Some(toc),
        None,
        b"LAME3.100",
        576,
        576,
        0,
        false,
    );
    let hdr = match MpegFrameHeader::parse(&frame) {
        Ok(h) => h,
        Err(err) => {
            assert!(false, "帧头解析失败: {err}");
            return;
        }
    };
    assert!(matches!(
        XingHeader::parse_from_frame(&frame, hdr),
        Err(GaplessSpecError::TocNotMonotonic {
            index: 11,
            prev: 50,
            curr: 49
        })
    ));
    assert!(matches!(
        MpegFrameHeader::parse(&[0x00, 0x00, 0x00, 0x00]),
        Err(GaplessSpecError::InvalidSyncWord { .. })
    ));
}

#[test]
fn album_audit_and_compensation_mode() {
    let f1 = build_synthetic_frame(
        0b11,
        9,
        0,
        1,
        b"Xing",
        Some(101),
        None,
        None,
        None,
        b"LAME3.100",
        576,
        1000,
        0,
        false,
    );
    let f2 = build_synthetic_frame(
        0b11,
        9,
        0,
        1,
        b"Xing",
        Some(51),
        None,
        None,
        None,
        b"LAME3.100",
        576,
        600,
        0,
        true,
    );
    let mut policy = GaplessTrimPolicy::standard();
    policy.require_info_crc_match = false;
    policy.padding_mode = PaddingTrimMode::CompensateDecoderDelay;
    let inputs = [
        TrackTrimInput {
            track_id: "01".to_string(),
            xing_frame_bytes: &f1,
            fallback_audio_frames: None,
            actual_stream_bytes: None,
        },
        TrackTrimInput {
            track_id: "02".to_string(),
            xing_frame_bytes: &f2,
            fallback_audio_frames: None,
            actual_stream_bytes: None,
        },
    ];
    let audit = match audit_album_gapless(&inputs, policy) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "专辑审计失败: {err}");
            return;
        }
    };
    assert_eq!(audit.plans.len(), 2);
    assert!(audit.crc_failed_tracks.contains("02"));
    assert!(audit.warned_tracks.contains("02"));
    assert!(!audit.crc_failed_tracks.contains("01"));
    assert_eq!(audit.plans["01"].trailing_trim_samples, 471);
    assert_eq!(audit.plans["02"].trailing_trim_samples, 71);
    assert_eq!(audit.total_leading_trim, 2210);
    assert_eq!(audit.total_trailing_trim, 542);
    let dup = [
        TrackTrimInput {
            track_id: "01".to_string(),
            xing_frame_bytes: &f1,
            fallback_audio_frames: None,
            actual_stream_bytes: None,
        },
        TrackTrimInput {
            track_id: "01".to_string(),
            xing_frame_bytes: &f2,
            fallback_audio_frames: None,
            actual_stream_bytes: None,
        },
    ];
    assert!(matches!(
        audit_album_gapless(&dup, policy),
        Err(GaplessSpecError::DuplicateTrackId { .. })
    ));
}
