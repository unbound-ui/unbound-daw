use super::*;

fn build_id3v24_frame(id: &[u8; 4], flags: [u8; 2], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(id);
    let size = encode_synchsafe_u32(payload.len() as u32)
        .ok()
        .unwrap_or([0; 4]);
    out.extend_from_slice(&size);
    out.extend_from_slice(&flags);
    out.extend_from_slice(payload);
    out
}

fn build_id3v24_tag(flags: u8, body: &[u8], with_footer: bool) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"ID3");
    out.push(4);
    out.push(0);
    out.push(flags);
    let size = encode_synchsafe_u32(body.len() as u32)
        .ok()
        .unwrap_or([0; 4]);
    out.extend_from_slice(&size);
    out.extend_from_slice(body);
    if with_footer {
        out.extend_from_slice(b"3DI");
        out.push(4);
        out.push(0);
        out.push(flags);
        out.extend_from_slice(&size);
    }
    out
}

fn build_mpeg1_l3_frame_header(
    bitrate_index: u8,
    sample_rate_index: u8,
    padding: bool,
    channel_bits: u8,
) -> [u8; 4] {
    let mut h: u32 = 0x7FF << 21;
    h |= 3 << 19;
    h |= 1 << 17;
    h |= 1 << 16;
    h |= (bitrate_index as u32) << 12;
    h |= (sample_rate_index as u32) << 10;
    if padding {
        h |= 1 << 9;
    }
    h |= (channel_bits as u32) << 6;
    h.to_be_bytes()
}

fn build_lame_block(encoder: &[u8; 9], delay: u16, padding: u16, music_len: u32) -> [u8; 36] {
    let mut b = [0u8; 36];
    b[0..9].copy_from_slice(encoder);
    b[9] = 0x03;
    b[10] = 185;
    let peak: f32 = 0.95;
    b[11..15].copy_from_slice(&peak.to_be_bytes());
    let track_gain: u16 = (1u16 << 13) | (1u16 << 9) | 25;
    b[15..17].copy_from_slice(&track_gain.to_be_bytes());
    let album_gain: u16 = (2u16 << 13) | 12;
    b[17..19].copy_from_slice(&album_gain.to_be_bytes());
    b[20] = 0x40;
    b[21] = ((delay >> 4) & 0xFF) as u8;
    b[22] = (((delay & 0x0F) << 4) | ((padding >> 8) & 0x0F)) as u8;
    b[23] = (padding & 0xFF) as u8;
    b[28..32].copy_from_slice(&music_len.to_be_bytes());
    b[32..34].copy_from_slice(&0x1234u16.to_be_bytes());
    b[34..36].copy_from_slice(&0x5678u16.to_be_bytes());
    b
}

#[test]
fn synchsafe_roundtrip_and_rejection() {
    let cases = [0u32, 1, 127, 128, 0x3FFF, 0x1F_FFFF, 0x0FFF_FFFF];
    for val in cases {
        let encoded = encode_synchsafe_u32(val);
        assert!(encoded.is_ok());
        if let Ok(bytes) = encoded {
            assert!(is_valid_synchsafe_u32(bytes));
            assert_eq!(decode_synchsafe_u32(bytes), Ok(val));
        }
    }
    assert_eq!(
        encode_synchsafe_u32(0x1000_0000),
        Err(Mp3Id3LameSpecError::TagSizeOverflow)
    );
    assert!(!is_valid_synchsafe_u32([0, 0x80, 0, 0]));
    assert_eq!(
        decode_synchsafe_u32([0, 0x80, 0, 0]),
        Err(Mp3Id3LameSpecError::InvalidSynchsafeByte {
            index: 1,
            value: 0x80
        })
    );
}

#[test]
fn unsynchronisation_removal_rules() {
    let input = [0xFF, 0x00, 0xE0, 0x12, 0xFF, 0x00, 0x00, 0xFF, 0x00, 0x44];
    let out = remove_unsynchronisation(&input);
    assert_eq!(out, vec![0xFF, 0xE0, 0x12, 0xFF, 0x00, 0xFF, 0x00, 0x44]);
}

#[test]
fn parse_id3v24_with_text_encodings_extended_header_and_footer() {
    let mut body = Vec::new();
    let ext_size = encode_synchsafe_u32(6).ok().unwrap_or([0; 4]);
    body.extend_from_slice(&ext_size);
    body.extend_from_slice(&[0x01, 0x00]);

    let mut tit2_payload = vec![3u8];
    tit2_payload.extend_from_slice("测试音轨".as_bytes());
    tit2_payload.push(0);
    body.extend_from_slice(&build_id3v24_frame(b"TIT2", [0, 0], &tit2_payload));

    let mut tpe1_payload = vec![0u8];
    tpe1_payload.extend_from_slice(b"Artist\0");
    body.extend_from_slice(&build_id3v24_frame(b"TPE1", [0, 0], &tpe1_payload));

    let mut talb_payload = vec![1u8, 0xFE, 0xFF];
    for unit in "Album".encode_utf16() {
        talb_payload.extend_from_slice(&unit.to_be_bytes());
    }
    body.extend_from_slice(&build_id3v24_frame(b"TALB", [0, 0], &talb_payload));

    let mut tenc_payload = vec![2u8];
    for unit in "LAME".encode_utf16() {
        tenc_payload.extend_from_slice(&unit.to_be_bytes());
    }
    body.extend_from_slice(&build_id3v24_frame(b"TENC", [0, 0], &tenc_payload));

    let mut priv_payload = encode_synchsafe_u32(4).ok().unwrap_or([0; 4]).to_vec();
    priv_payload.extend_from_slice(b"DATA");
    body.extend_from_slice(&build_id3v24_frame(b"PRIV", [0, 0x01], &priv_payload));

    body.extend_from_slice(&[0; 12]);

    let tag_bytes = build_id3v24_tag(0x50, &body, true);
    let parsed = parse_id3v24_tag(&tag_bytes);
    assert!(parsed.is_ok());
    if let Ok(tag) = parsed {
        assert_eq!(tag.header.major_version, 4);
        assert!(tag.header.flags.extended_header);
        assert!(tag.header.footer_present);
        assert_eq!(tag.extended_header_size, 6);
        assert_eq!(tag.total_bytes, tag_bytes.len());
        assert_eq!(tag.audio_data_offset, tag_bytes.len());
        assert_eq!(
            tag.text_frames.get("TIT2"),
            Some(&vec!["测试音轨".to_string()])
        );
        assert_eq!(
            tag.text_frames.get("TPE1"),
            Some(&vec!["Artist".to_string()])
        );
        assert_eq!(
            tag.text_frames.get("TALB"),
            Some(&vec!["Album".to_string()])
        );
        assert_eq!(tag.text_frames.get("TENC"), Some(&vec!["LAME".to_string()]));
        assert_eq!(tag.frames.len(), 5);
        assert_eq!(tag.frames[4].payload, b"DATA".to_vec());
        assert!(tag.frames[4].header.data_length_indicator);
    }
}

#[test]
fn parse_id3v24_error_paths_are_chinese() {
    let cases = [
        parse_id3v24_header(&[0u8; 5]),
        parse_id3v24_header(b"XYZ\x04\x00\x00\x00\x00\x00\x00"),
        parse_id3v24_header(b"ID3\x03\x00\x00\x00\x00\x00\x00"),
    ];
    for err in cases {
        assert!(err.is_err());
        if let Err(e) = err {
            let msg = format!("{e}");
            assert!(!msg.is_empty());
            assert!(!msg.is_ascii());
        }
    }

    let enc_err = decode_id3v24_text("TIT2", &[9, 65]);
    assert_eq!(
        enc_err,
        Err(Mp3Id3LameSpecError::InvalidTextEncoding {
            frame_id: "TIT2".to_string(),
            encoding: 9
        })
    );
    let utf8_err = decode_id3v24_text("TIT2", &[3, 0xFF, 0xFE]);
    assert_eq!(
        utf8_err,
        Err(Mp3Id3LameSpecError::InvalidUtf8 {
            frame_id: "TIT2".to_string()
        })
    );
    let utf16_err = decode_id3v24_text("TIT2", &[1, 0x00, 0x01, 0x02]);
    assert_eq!(
        utf16_err,
        Err(Mp3Id3LameSpecError::InvalidUtf16 {
            frame_id: "TIT2".to_string()
        })
    );
}

#[test]
fn parse_mp3_container_with_id3_xing_lame_and_gapless() {
    let mut body = Vec::new();
    let mut tit2 = vec![3u8];
    tit2.extend_from_slice("Gapless".as_bytes());
    body.extend_from_slice(&build_id3v24_frame(b"TIT2", [0, 0], &tit2));
    let mut file = build_id3v24_tag(0x00, &body, false);

    let mpeg_hdr = build_mpeg1_l3_frame_header(9, 0, false, 0);
    let mut frame = Vec::new();
    frame.extend_from_slice(&mpeg_hdr);
    frame.extend_from_slice(&[0u8; 32]);
    frame.extend_from_slice(b"Xing");
    frame.extend_from_slice(&0x0000_000Fu32.to_be_bytes());
    frame.extend_from_slice(&100u32.to_be_bytes());
    frame.extend_from_slice(&41_700u32.to_be_bytes());
    frame.extend_from_slice(&[7u8; 100]);
    frame.extend_from_slice(&50u32.to_be_bytes());
    let lame = build_lame_block(b"LAME3.100", 576, 1152, 41_283);
    frame.extend_from_slice(&lame);
    while frame.len() < 417 {
        frame.push(0);
    }
    file.extend_from_slice(&frame);

    let audit = inspect_mp3_container(&file);
    assert!(audit.is_ok());
    if let Ok(a) = audit {
        assert!(a.id3_tag.is_some());
        assert_eq!(a.first_mpeg_header.version, MpegVersion::V1);
        assert_eq!(a.first_mpeg_header.layer, 3);
        assert_eq!(a.first_mpeg_header.bitrate_kbps, 128);
        assert_eq!(a.first_mpeg_header.sample_rate_hz, 44_100);
        assert_eq!(a.first_mpeg_header.channel_mode, ChannelMode::Stereo);
        assert_eq!(a.first_mpeg_header.samples_per_frame, 1152);
        assert_eq!(a.first_mpeg_header.frame_size_bytes, 417);
        assert!(a.payload_flags.contains("id3v24"));
        assert!(a.payload_flags.contains("xing_vbr"));
        assert!(a.payload_flags.contains("lame_gapless"));
        assert!(a.payload_flags.contains("gapless_span_ready"));

        if let Some(xing) = a.xing_header {
            assert_eq!(xing.kind, XingHeaderKind::Xing);
            assert_eq!(xing.frame_count, Some(100));
            assert_eq!(xing.byte_count, Some(41_700));
            assert_eq!(xing.quality, Some(50));
            assert!(xing.toc.is_some());
        } else {
            assert!(false);
        }

        if let Some(l) = a.lame_tag {
            assert_eq!(l.encoder_string, "LAME3.100");
            assert_eq!(l.encoder_delay, 576);
            assert_eq!(l.encoder_padding, 1152);
            assert_eq!(l.lowpass_hz, 18_500);
            assert_eq!(l.music_length_bytes, 41_283);
            assert_eq!(l.music_crc, 0x1234);
            assert_eq!(l.tag_crc, 0x5678);
            assert_eq!(l.replay_gain.track_gain_db, Some(-2.5));
            assert_eq!(l.replay_gain.album_gain_db, Some(1.2));
        } else {
            assert!(false);
        }

        if let Some(span) = a.gapless_span {
            assert_eq!(span.raw_total_samples, 115_200);
            assert_eq!(span.effective_start_sample, 576);
            assert_eq!(span.effective_end_sample, 114_048);
            assert_eq!(span.playable_samples, 113_472);
            let mapped = map_logical_to_encoded_sample(&span, 0);
            assert_eq!(
                mapped,
                Some(Mp3GaplessWindow {
                    sample_index: 576,
                    frame_index: 0,
                    in_frame_offset: 576
                })
            );
            let mapped_next = map_logical_to_encoded_sample(&span, 576);
            assert_eq!(
                mapped_next,
                Some(Mp3GaplessWindow {
                    sample_index: 1152,
                    frame_index: 1,
                    in_frame_offset: 0
                })
            );
            assert_eq!(map_logical_to_encoded_sample(&span, 113_472), None);
        } else {
            assert!(false);
        }
    }
}

#[test]
fn gapless_range_and_zero_sample_rate_rejected() {
    assert_eq!(
        compute_gapless_span(1, 1152, 0, 0, 0),
        Err(Mp3Id3LameSpecError::SampleRateZero)
    );
    assert_eq!(
        compute_gapless_span(1, 1152, 44_100, 600, 600),
        Err(Mp3Id3LameSpecError::InvalidGaplessRange {
            encoder_delay: 600,
            encoder_padding: 600,
            total_pcm_samples: 1152
        })
    );
}
