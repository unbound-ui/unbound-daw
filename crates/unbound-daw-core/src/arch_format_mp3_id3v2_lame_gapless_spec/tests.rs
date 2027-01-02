use super::*;

fn build_synthetic_mp3_header(
    with_id3v2: bool,
    with_footer: bool,
    tag_bytes: [u8; 4],
    total_frames: u32,
    total_bytes: u32,
    encoder_name: &[u8; 9],
    delay: u16,
    padding: u16,
) -> Vec<u8> {
    let mut buf = Vec::new();
    if with_id3v2 {
        let body = [0x41u8; 16];
        buf.extend_from_slice(b"ID3");
        buf.push(4);
        buf.push(0);
        buf.push(if with_footer { 0x10 } else { 0x00 });
        buf.extend_from_slice(&[0, 0, 0, body.len() as u8]);
        buf.extend_from_slice(&body);
        if with_footer {
            buf.extend_from_slice(b"3DI");
            buf.push(4);
            buf.push(0);
            buf.push(0x10);
            buf.extend_from_slice(&[0, 0, 0, body.len() as u8]);
        }
    }
    buf.extend_from_slice(&[0xFF, 0xFB, 0x90, 0x64]);
    buf.extend_from_slice(&[0u8; 32]);
    buf.extend_from_slice(&tag_bytes);
    let flags: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0008;
    buf.extend_from_slice(&flags.to_be_bytes());
    buf.extend_from_slice(&total_frames.to_be_bytes());
    buf.extend_from_slice(&total_bytes.to_be_bytes());
    buf.extend_from_slice(&[0u8; 100]);
    buf.extend_from_slice(&0u32.to_be_bytes());
    let mut lame = [0u8; 24];
    lame[0..9].copy_from_slice(encoder_name);
    let packed = match encode_lame_delay_padding(delay, padding) {
        Ok(p) => p,
        Err(_) => [0, 0, 0],
    };
    lame[21..24].copy_from_slice(&packed);
    buf.extend_from_slice(&lame);
    buf
}

#[test]
fn syncsafe_integer_roundtrip_and_reject_msb() {
    let ok = decode_id3v2_syncsafe_u32([0x00, 0x00, 0x02, 0x01], 6);
    assert_eq!(ok, Ok(257));
    let bad = decode_id3v2_syncsafe_u32([0x00, 0x80, 0x00, 0x01], 6);
    assert_eq!(
        bad,
        Err(GaplessTrimError::InvalidSyncsafeInteger { offset: 7 })
    );
}

#[test]
fn lame_delay_padding_12bit_roundtrip_and_bounds() {
    let packed = encode_lame_delay_padding(576, 1152);
    assert!(packed.is_ok());
    if let Ok(bytes) = packed {
        assert_eq!(decode_lame_delay_padding(bytes), (576, 1152));
    }
    assert_eq!(
        encode_lame_delay_padding(4096, 100),
        Err(GaplessTrimError::InvalidLameDelayField { value: 4096 })
    );
    assert_eq!(
        encode_lame_delay_padding(100, 5000),
        Err(GaplessTrimError::InvalidLameDelayField { value: 5000 })
    );
}

#[test]
fn parse_id3v2_skip_with_and_without_footer() {
    let raw_no_id3 = [0xFF, 0xFB, 0x90, 0x64];
    let skip0 = parse_id3v2_offset(&raw_no_id3);
    assert_eq!(
        skip0,
        Ok(Id3v2SkipResult {
            tag_version_major: 0,
            tag_version_minor: 0,
            header_flags: 0,
            body_size: 0,
            has_footer: false,
            audio_offset: 0,
        })
    );

    let with_footer =
        build_synthetic_mp3_header(true, true, *b"Xing", 10, 4096, b"LAME3.100", 576, 1152);
    let skip1 = parse_id3v2_offset(&with_footer);
    assert!(skip1.is_ok());
    if let Ok(res) = skip1 {
        assert_eq!(res.tag_version_major, 4);
        assert!(res.has_footer);
        assert_eq!(res.body_size, 16);
        assert_eq!(res.audio_offset, 36);
    }
}

#[test]
fn parse_xing_and_info_lame_gapless_headers() {
    let xing = build_synthetic_mp3_header(true, false, *b"Xing", 10, 8192, b"LAME3.100", 576, 1152);
    let parsed = parse_xing_lame_gapless_header(&xing, MpegAudioVersion::Mpeg1, 48_000, true);
    assert!(parsed.is_ok());
    if let Ok(meta) = parsed {
        assert_eq!(meta.header_kind, XingHeaderKind::XingVbr);
        assert_eq!(meta.encoder_short_name, "LAME3.100");
        assert_eq!(meta.encoder_delay_samples, 576);
        assert_eq!(meta.encoder_padding_samples, 1152);
        assert_eq!(meta.decoder_delay_samples, 529);
        assert_eq!(meta.total_encoded_samples, 11_520);
        assert_eq!(meta.valid_audio_samples, 11_520 - (576 + 529) - 1152);
    }

    let info = build_synthetic_mp3_header(false, false, *b"Info", 8, 4096, b"LAME3.99r", 576, 288);
    let parsed_info = parse_xing_lame_gapless_header(&info, MpegAudioVersion::Mpeg2, 24_000, false);
    assert!(parsed_info.is_ok());
    if let Ok(meta) = parsed_info {
        assert_eq!(meta.header_kind, XingHeaderKind::InfoCbr);
        assert_eq!(meta.total_encoded_samples, 8 * 576);
        assert_eq!(meta.valid_audio_samples, 8 * 576 - 576 - 288);
    }
}

#[test]
fn parse_errors_are_simplified_chinese() {
    let err = GaplessTrimError::MissingLameTag;
    assert!(err.to_string().contains("LAME"));
    assert!(err.to_string().contains("未检测到"));

    let no_tag = [0xFFu8; 40];
    let parsed = parse_xing_lame_gapless_header(&no_tag, MpegAudioVersion::Mpeg1, 44_100, true);
    assert_eq!(parsed, Err(GaplessTrimError::MissingXingOrInfoTag));
}

#[test]
fn trim_pcm_and_loop_crossfade_behave_deterministically() {
    let xing = build_synthetic_mp3_header(false, false, *b"Xing", 4, 2048, b"LAME3.100", 576, 576);
    let meta = parse_xing_lame_gapless_header(&xing, MpegAudioVersion::Mpeg1, 48_000, false);
    assert!(meta.is_ok());
    if let Ok(m) = meta {
        let plan_res = build_gapless_trim_plan(&m, false);
        assert!(plan_res.is_ok());
        if let Ok(plan) = plan_res {
            assert_eq!(plan.head_trim_samples, 576);
            assert_eq!(plan.tail_trim_samples, 576);
            assert_eq!(plan.valid_length_samples, 4 * 1152 - 1152);
            let mut raw = Vec::with_capacity(m.total_encoded_samples as usize * 2);
            for idx in 0..m.total_encoded_samples {
                let val = idx as f32;
                raw.push(val);
                raw.push(-val);
            }
            let trimmed = trim_pcm_frames_to_gapless(&raw, 2, &plan);
            assert!(trimmed.is_ok());
            if let Ok(valid) = trimmed {
                assert_eq!(valid.len(), plan.valid_length_samples as usize * 2);
                assert_eq!(valid[0], 576.0);
                let lp_res = compute_loop_boundary_plan(&plan, Some(100), Some(1100), 10);
                assert!(lp_res.is_ok());
                if let Ok(lp) = lp_res {
                    assert_eq!(lp.loop_length_samples, 1000);
                    let window = slice_gapless_loop_window(&valid, 2, &lp, 995, 10);
                    assert!(window.is_ok());
                    if let Ok(w) = window {
                        assert_eq!(w.len(), 20);
                    }
                }
            }
        }
    }
}

#[test]
fn trim_batch_summary_aggregates_with_btreemap_and_btreeset() {
    let mut map = BTreeMap::new();
    map.insert(
        "track_a".to_string(),
        GaplessTrimPlan {
            head_trim_samples: 100,
            tail_trim_samples: 200,
            raw_total_samples: 10_000,
            valid_start_sample: 100,
            valid_end_sample: 9_800,
            valid_length_samples: 9_700,
            sample_rate_hz: 44_100,
            duration_seconds: 9_700.0 / 44_100.0,
        },
    );
    map.insert(
        "track_b".to_string(),
        GaplessTrimPlan {
            head_trim_samples: 50,
            tail_trim_samples: 50,
            raw_total_samples: 5_000,
            valid_start_sample: 50,
            valid_end_sample: 4_950,
            valid_length_samples: 4_900,
            sample_rate_hz: 48_000,
            duration_seconds: 4_900.0 / 48_000.0,
        },
    );
    let summary = summarize_trim_batch(&map);
    assert_eq!(summary.entries.len(), 2);
    assert_eq!(summary.unique_sample_rates.len(), 2);
    assert_eq!(summary.total_valid_samples, 14_600);
    assert_eq!(summary.total_trimmed_samples, 400);
}
