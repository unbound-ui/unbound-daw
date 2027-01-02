use super::{
    AlacBitDepth, AlacChannelLayoutTag, AlacCookieEncoding, AlacMagicCookie, CafAlacError,
    CafAudioDescription, CafChannelDescription, CafChannelLayout, ChannelReorderMap,
    SpeakerPosition, build_caf_container, extract_caf_chunk_index, extract_caf_chunk_payload,
    inspect_caf_alac, upsert_caf_kuki_chunk, validate_caf_alac_consistency,
};

#[test]
fn cookie_roundtrip_all_three_encodings() {
    let cookie = AlacMagicCookie::new_default(96_000, AlacBitDepth::Bit24, 6);
    assert!(cookie.is_ok());
    let cookie = match cookie {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };

    for enc in [
        AlacCookieEncoding::Raw24,
        AlacCookieEncoding::WrappedAtom36,
        AlacCookieEncoding::RawWithLayout48,
    ] {
        let encoded = match cookie.encode(enc) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "编码失败：{e}");
                return;
            }
        };
        let (decoded, decoded_enc) = match AlacMagicCookie::decode(&encoded) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "解码失败：{e}");
                return;
            }
        };
        assert_eq!(decoded_enc, enc);
        assert_eq!(decoded.frame_length, 4096);
        assert_eq!(decoded.bit_depth, AlacBitDepth::Bit24);
        assert_eq!(decoded.num_channels, 6);
        assert_eq!(decoded.sample_rate, 96_000);
        if enc == AlacCookieEncoding::RawWithLayout48 {
            assert_eq!(
                decoded.embedded_layout_tag,
                Some(AlacChannelLayoutTag::Mpeg51D)
            );
        } else {
            assert_eq!(decoded.embedded_layout_tag, None);
        }
    }
}

#[test]
fn bit_depth_and_format_flags_mapping() {
    let cases = [
        (16u8, 1u32, 2usize, AlacBitDepth::Bit16),
        (20u8, 2u32, 3usize, AlacBitDepth::Bit20),
        (24u8, 3u32, 3usize, AlacBitDepth::Bit24),
        (32u8, 4u32, 4usize, AlacBitDepth::Bit32),
    ];
    for (bits, flags, container_bytes, expected) in cases {
        assert_eq!(AlacBitDepth::from_bits(bits), Ok(expected));
        assert_eq!(AlacBitDepth::from_format_flags(flags), Ok(expected));
        assert_eq!(expected.bits(), bits);
        assert_eq!(expected.format_flags(), flags);
        assert_eq!(expected.pcm_container_bytes(), container_bytes);
    }
    assert_eq!(
        AlacBitDepth::from_bits(8),
        Err(CafAlacError::UnsupportedBitDepth(8))
    );
    assert_eq!(
        AlacBitDepth::from_format_flags(9),
        Err(CafAlacError::InvalidFormatFlags(9))
    );
}

#[test]
fn channel_layout_reorder_bijection_all_counts() {
    for ch in 1u8..=8u8 {
        let tag = match AlacChannelLayoutTag::default_for_channels(ch) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "获取布局失败：{e}");
                return;
            }
        };
        assert_eq!(tag.channel_count(), ch);
        assert_eq!(AlacChannelLayoutTag::from_tag_code(tag.tag_code()), Ok(tag));
        let map = match ChannelReorderMap::build(tag) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "构建重排表失败：{e}");
                return;
            }
        };
        let alac_src: Vec<u8> = (0..ch).collect();
        let daw = match map.reorder_alac_to_daw(&alac_src) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "ALAC 转 DAW 失败：{e}");
                return;
            }
        };
        let restored = match map.reorder_daw_to_alac(&daw) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "DAW 转 ALAC 失败：{e}");
                return;
            }
        };
        assert_eq!(restored, alac_src);
        if tag == AlacChannelLayoutTag::Mpeg51D {
            assert_eq!(daw, vec![1, 2, 0, 5, 3, 4]);
        }
    }
}

#[test]
fn caf_channel_layout_codec_and_descriptions() {
    let layout = CafChannelLayout::from_alac_tag(AlacChannelLayoutTag::Mpeg71B);
    let encoded = match layout.encode() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "布局编码失败：{e}");
            return;
        }
    };
    assert_eq!(encoded.len(), 12);
    let decoded = match CafChannelLayout::decode(&encoded) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "布局解码失败：{e}");
            return;
        }
    };
    assert_eq!(
        decoded.resolve_alac_tag(),
        Ok(AlacChannelLayoutTag::Mpeg71B)
    );

    let desc_layout = CafChannelLayout {
        layout_tag: 0,
        channel_bitmap: 0,
        descriptions: vec![
            CafChannelDescription {
                channel_label: SpeakerPosition::Center.to_caf_label(),
                channel_flags: 0,
                coordinates: [0, 0, 0],
            },
            CafChannelDescription {
                channel_label: SpeakerPosition::Left.to_caf_label(),
                channel_flags: 0,
                coordinates: [0, 0, 0],
            },
            CafChannelDescription {
                channel_label: SpeakerPosition::Right.to_caf_label(),
                channel_flags: 0,
                coordinates: [0, 0, 0],
            },
        ],
    };
    let enc_desc = match desc_layout.encode() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "描述布局编码失败：{e}");
            return;
        }
    };
    let dec_desc = match CafChannelLayout::decode(&enc_desc) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "描述布局解码失败：{e}");
            return;
        }
    };
    assert_eq!(
        dec_desc.resolve_alac_tag(),
        Ok(AlacChannelLayoutTag::Mpeg30B)
    );
}

#[test]
fn caf_container_inspect_and_upsert_kuki() {
    let desc = match CafAudioDescription::new_alac(48_000, AlacBitDepth::Bit24, 2, 4096) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "创建 desc 失败：{e}");
            return;
        }
    };
    let desc_bytes = match desc.encode() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "编码 desc 失败：{e}");
            return;
        }
    };
    let cookie = match AlacMagicCookie::new_default(48_000, AlacBitDepth::Bit24, 2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "创建 kuki 失败：{e}");
            return;
        }
    };
    let kuki_raw = match cookie.encode(AlacCookieEncoding::Raw24) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "编码 kuki 失败：{e}");
            return;
        }
    };
    let chan_bytes = match CafChannelLayout::from_alac_tag(AlacChannelLayoutTag::Stereo).encode() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "编码 chan 失败：{e}");
            return;
        }
    };
    let dummy_data = [0u8, 1, 2, 3, 4, 5, 6, 7];
    let caf = match build_caf_container(&[
        (*b"desc", &desc_bytes),
        (*b"kuki", &kuki_raw),
        (*b"chan", &chan_bytes),
        (*b"data", &dummy_data),
    ]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构建 CAF 失败：{e}");
            return;
        }
    };

    let report = match inspect_caf_alac(&caf) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "检查 CAF 失败：{e}");
            return;
        }
    };
    assert_eq!(report.cookie_encoding, AlacCookieEncoding::Raw24);
    assert_eq!(report.resolved_layout, AlacChannelLayoutTag::Stereo);
    assert_eq!(report.frame_duration_micros, 85_333);
    assert_eq!(report.nominal_frame_pcm_bytes, 4096 * 2 * 3);
    assert_eq!(report.nominal_pcm_bps, 48_000 * 2 * 24);
    assert_eq!(report.chunk_counts.get(b"data"), Some(&1));

    let kuki_48 = match cookie.encode(AlacCookieEncoding::RawWithLayout48) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "编码 48 字节 kuki 失败：{e}");
            return;
        }
    };
    let updated_caf = match upsert_caf_kuki_chunk(&caf, &kuki_48) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "更新 kuki 失败：{e}");
            return;
        }
    };
    let updated_report = match inspect_caf_alac(&updated_caf) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "复检更新后 CAF 失败：{e}");
            return;
        }
    };
    assert_eq!(
        updated_report.cookie_encoding,
        AlacCookieEncoding::RawWithLayout48
    );
    assert_eq!(
        updated_report.fingerprint_fnv1a64,
        report.fingerprint_fnv1a64
    );
    let idx = match extract_caf_chunk_index(&updated_caf) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "索引提取失败：{e}");
            return;
        }
    };
    assert_eq!(
        extract_caf_chunk_payload(&updated_caf, &idx, *b"data"),
        Some(&dummy_data[..])
    );
}

#[test]
fn consistency_and_error_messages_are_chinese() {
    let desc = match CafAudioDescription::new_alac(44_100, AlacBitDepth::Bit16, 2, 4096) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "创建 desc 失败：{e}");
            return;
        }
    };
    let cookie = match AlacMagicCookie::new_default(48_000, AlacBitDepth::Bit16, 2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "创建 kuki 失败：{e}");
            return;
        }
    };
    let err = match validate_caf_alac_consistency(&desc, &cookie, None) {
        Ok(_) => {
            assert!(false, "应检出采样率不一致");
            return;
        }
        Err(e) => e,
    };
    let msg = err.to_string();
    assert!(msg.contains("采样率"));
    assert!(msg.contains("不一致"));
}

#[test]
fn reject_unknown_size_non_data_chunk() {
    let mut raw = Vec::new();
    raw.extend_from_slice(b"caff");
    raw.extend_from_slice(&1u16.to_be_bytes());
    raw.extend_from_slice(&0u16.to_be_bytes());
    raw.extend_from_slice(b"kuki");
    raw.extend_from_slice(&(-1i64).to_be_bytes());
    let res = extract_caf_chunk_index(&raw);
    assert_eq!(res, Err(CafAlacError::InvalidUnknownSizeChunk(*b"kuki")));
}
