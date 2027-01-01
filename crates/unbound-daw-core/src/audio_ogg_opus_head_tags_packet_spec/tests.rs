use super::{
    OggHeaderTypeFlags, OggOpusHeaderStreamSpec, OggOpusPacketSpecError, OggOpusSpecConstants,
    OggPage, OggPageHeader, OpusChannelMappingFamily, OpusChannelMappingTable, OpusHead,
    OpusR128LoudnessTags, OpusTags, build_segment_table_for_packets, compute_ogg_crc32,
    compute_ogg_page_crc32, decode_lacing_values, extract_packets_from_pages,
    pack_packet_into_pages,
};

#[test]
fn test_ogg_spec_constants_and_crc32_known_vectors() {
    assert_eq!(OggOpusSpecConstants::ogg_capture_pattern(), *b"OggS");
    assert_eq!(OggOpusSpecConstants::ogg_stream_structure_version(), 0);
    assert_eq!(OggOpusSpecConstants::ogg_page_header_fixed_len(), 27);
    assert_eq!(OggOpusSpecConstants::ogg_max_segments_per_page(), 255);
    assert_eq!(
        OggOpusSpecConstants::ogg_max_payload_bytes_per_page(),
        65_025
    );
    assert_eq!(OggOpusSpecConstants::ogg_crc32_polynomial(), 0x04C1_1DB7);
    assert_eq!(OggOpusSpecConstants::ogg_granule_unset(), u64::MAX);
    assert_eq!(OggOpusSpecConstants::opus_head_magic(), *b"OpusHead");
    assert_eq!(OggOpusSpecConstants::opus_tags_magic(), *b"OpusTags");
    assert_eq!(OggOpusSpecConstants::opus_internal_sample_rate_hz(), 48_000);
    assert_eq!(OggOpusSpecConstants::opus_silent_channel_index(), 255);
    assert!((OggOpusSpecConstants::r128_reference_lufs() - (-23.0)).abs() < 1e-9);

    assert_eq!(compute_ogg_crc32(&[]), 0x0000_0000);
    assert_eq!(compute_ogg_crc32(b"123456789"), 0x89A1_897F);
    assert_eq!(compute_ogg_crc32(b"OggS"), 0x5FB0_A94F);
}

#[test]
fn test_ogg_header_type_flags_roundtrip_and_reserved_bits() {
    for raw in 0u8..=7u8 {
        let parsed = OggHeaderTypeFlags::from_byte(raw);
        assert!(parsed.is_ok());
        if let Ok(flags) = parsed {
            assert_eq!(flags.to_byte(), raw);
        }
    }
    let bad = OggHeaderTypeFlags::from_byte(0x08);
    assert_eq!(
        bad,
        Err(OggOpusPacketSpecError::InvalidOggHeaderTypeFlags { flags: 0x08 })
    );
    if let Err(err) = bad {
        assert!(err.to_string().contains("保留位"));
    }
}

#[test]
fn test_ogg_segment_table_boundary_255_and_multi_packet_lacing() {
    let exact_255 = vec![0xAAu8; 255];
    let exact_510 = vec![0xBBu8; 510];
    let small = vec![0xCCu8; 12];
    let empty: Vec<u8> = Vec::new();

    let table_res = build_segment_table_for_packets(&[&exact_255, &exact_510, &small, &empty]);
    assert!(table_res.is_ok());
    if let Ok(table) = table_res {
        assert_eq!(table, vec![255, 0, 255, 255, 0, 12, 0]);
        let spans = decode_lacing_values(&table);
        assert_eq!(
            spans,
            vec![
                (0, 255, true),
                (255, 510, true),
                (765, 12, true),
                (777, 0, true),
            ]
        );
    }

    let continued_spans = decode_lacing_values(&[255, 255]);
    assert_eq!(continued_spans, vec![(0, 510, false)]);
}

#[test]
fn test_ogg_page_encode_decode_and_crc_tamper_detection() {
    let payload = b"OpusHead\x01\x02\x38\x01\x80\xBB\x00\x00\x00\x00\x00";
    let flags = OggHeaderTypeFlags {
        continued_packet: false,
        beginning_of_stream: true,
        end_of_stream: false,
    };
    let page_res = OggPage::from_single_packet(0x1122_3344, 0, 0, flags, payload);
    assert!(page_res.is_ok());
    if let Ok(page) = page_res {
        assert!(!page.header.is_granule_unset());
        assert_eq!(page.header.payload_len(), payload.len());
        assert_eq!(page.header.total_page_len(), 27 + 1 + payload.len());

        let encoded_res = page.encode();
        assert!(encoded_res.is_ok());
        if let Ok(mut encoded) = encoded_res {
            let computed = compute_ogg_page_crc32(&encoded);
            assert_eq!(computed, Ok(page.header.crc_checksum));

            let decoded_res = OggPage::decode(&encoded);
            assert!(decoded_res.is_ok());
            if let Ok((decoded, consumed)) = decoded_res {
                assert_eq!(consumed, encoded.len());
                assert_eq!(decoded, page);
            }

            let last_idx = encoded.len() - 1;
            encoded[last_idx] ^= 0x01;
            let tampered = OggPage::decode(&encoded);
            assert!(matches!(
                tampered,
                Err(OggOpusPacketSpecError::OggCrc32Mismatch { .. })
            ));
            if let Err(err) = tampered {
                assert!(err.to_string().contains("CRC-32"));
            }
        }
    }
}

#[test]
fn test_ogg_page_decode_error_variants() {
    assert_eq!(
        OggPage::decode(&[0u8; 10]),
        Err(OggOpusPacketSpecError::PageBufferTooShort {
            actual: 10,
            minimum: 27,
        })
    );
    assert_eq!(
        compute_ogg_page_crc32(&[0u8; 12]),
        Err(OggOpusPacketSpecError::PageBufferTooShort {
            actual: 12,
            minimum: 27,
        })
    );

    let mut bad_magic = vec![0u8; 27];
    bad_magic[0..4].copy_from_slice(b"NOgg");
    assert_eq!(
        OggPage::decode(&bad_magic),
        Err(OggOpusPacketSpecError::InvalidOggCapturePattern { actual: *b"NOgg" })
    );

    let mut bad_ver = vec![0u8; 27];
    bad_ver[0..4].copy_from_slice(b"OggS");
    bad_ver[4] = 1;
    assert_eq!(
        OggPage::decode(&bad_ver),
        Err(OggOpusPacketSpecError::UnsupportedOggStreamStructureVersion { version: 1 })
    );

    let mut trunc_seg = vec![0u8; 28];
    trunc_seg[0..4].copy_from_slice(b"OggS");
    trunc_seg[26] = 5;
    assert_eq!(
        OggPage::decode(&trunc_seg),
        Err(OggOpusPacketSpecError::TruncatedSegmentTable {
            expected: 5,
            actual: 1,
        })
    );

    let mut trunc_payload = vec![0u8; 28];
    trunc_payload[0..4].copy_from_slice(b"OggS");
    trunc_payload[26] = 1;
    trunc_payload[27] = 10;
    assert_eq!(
        OggPage::decode(&trunc_payload),
        Err(OggOpusPacketSpecError::TruncatedPagePayload {
            expected: 10,
            actual: 0,
        })
    );
}

#[test]
fn test_ogg_multi_page_packet_spanning_and_extraction() {
    let big_packet: Vec<u8> = (0..70_000usize).map(|i| (i % 251) as u8).collect();
    let pages_res = pack_packet_into_pages(0xCAFE_BABE, 1, 0, false, true, &big_packet);
    assert!(pages_res.is_ok());
    if let Ok(pages) = pages_res {
        assert_eq!(pages.len(), 2);
        assert!(!pages[0].header.flags.continued_packet);
        assert!(!pages[0].header.flags.end_of_stream);
        assert!(pages[0].header.is_granule_unset());
        assert_eq!(pages[0].header.page_sequence_number, 1);

        assert!(pages[1].header.flags.continued_packet);
        assert!(pages[1].header.flags.end_of_stream);
        assert_eq!(pages[1].header.granule_position, 0);
        assert_eq!(pages[1].header.page_sequence_number, 2);

        let extracted_res = extract_packets_from_pages(&pages);
        assert!(extracted_res.is_ok());
        if let Ok(extracted) = extracted_res {
            assert_eq!(extracted.len(), 1);
            assert_eq!(extracted[0], big_packet);
        }

        let mut bad_seq_pages = pages.clone();
        bad_seq_pages[1].header.page_sequence_number = 9;
        assert_eq!(
            extract_packets_from_pages(&bad_seq_pages),
            Err(OggOpusPacketSpecError::PageSequenceMismatch {
                expected: 2,
                actual: 9,
            })
        );

        let mut bad_serial_pages = pages.clone();
        bad_serial_pages[1].header.bitstream_serial_number = 0xDEAD_BEEF;
        assert_eq!(
            extract_packets_from_pages(&bad_serial_pages),
            Err(OggOpusPacketSpecError::BitstreamSerialMismatch {
                expected: 0xCAFE_BABE,
                actual: 0xDEAD_BEEF,
            })
        );

        let orphan_cont = vec![pages[1].clone()];
        assert_eq!(
            extract_packets_from_pages(&orphan_cont),
            Err(OggOpusPacketSpecError::PacketContinuationWithoutOpenPacket)
        );

        let unterminated = vec![pages[0].clone()];
        assert_eq!(
            extract_packets_from_pages(&unterminated),
            Err(OggOpusPacketSpecError::UnterminatedPacketAtEndOfPages)
        );

        let mut missing_cont_flag = pages;
        missing_cont_flag[1].header.flags.continued_packet = false;
        assert_eq!(
            extract_packets_from_pages(&missing_cont_flag),
            Err(OggOpusPacketSpecError::UnexpectedPacketStartWhileContinuing)
        );
    }
}

#[test]
fn test_opus_head_family_0_1_255_roundtrip_and_gain_math() {
    let stereo_res = OpusHead::new_mono_or_stereo(2, 312, 48_000, -512);
    assert!(stereo_res.is_ok());
    if let Ok(stereo) = stereo_res {
        assert!((stereo.output_gain_db() - (-2.0)).abs() < 1e-9);
        assert!((stereo.output_gain_linear() - 10.0_f64.powf(-2.0 / 20.0)).abs() < 1e-9);
        assert!((stereo.pre_skip_duration_ms() - 6.5).abs() < 1e-9);
        assert_eq!(stereo.vorbis_channel_layout_zh(), None);

        let encoded = stereo.encode();
        assert!(encoded.is_ok());
        if let Ok(bytes) = encoded {
            assert_eq!(bytes.len(), 19);
            assert_eq!(OpusHead::decode(&bytes), Ok(stereo));
        }
    }

    let surround_table = OpusChannelMappingTable {
        stream_count: 4,
        coupled_count: 2,
        channel_mapping: vec![0, 4, 1, 2, 3, 5],
    };
    let surround_res = OpusHead::new_with_mapping(
        6,
        3840,
        44_100,
        256,
        OpusChannelMappingFamily::VorbisSurround,
        surround_table,
    );
    assert!(surround_res.is_ok());
    if let Ok(surround) = surround_res {
        assert_eq!(
            surround.vorbis_channel_layout_zh(),
            Some("5.1 环绕声（前左、中置、前右、后左、后右、低频效果）")
        );
        assert!((surround.output_gain_db() - 1.0).abs() < 1e-9);
        let encoded = surround.encode();
        assert!(encoded.is_ok());
        if let Ok(bytes) = encoded {
            assert_eq!(bytes.len(), 27);
            assert_eq!(OpusHead::decode(&bytes), Ok(surround));
        }
    }

    let discrete_table = OpusChannelMappingTable {
        stream_count: 10,
        coupled_count: 0,
        channel_mapping: vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 255],
    };
    assert_eq!(discrete_table.total_decoded_channels(), 10);
    assert_eq!(discrete_table.silent_channel_count(), 1);
    let discrete_res = OpusHead::new_with_mapping(
        10,
        312,
        96_000,
        0,
        OpusChannelMappingFamily::Discrete,
        discrete_table,
    );
    assert!(discrete_res.is_ok());
    if let Ok(discrete) = discrete_res {
        let encoded = discrete.encode();
        assert!(encoded.is_ok());
        if let Ok(bytes) = encoded {
            assert_eq!(bytes.len(), 31);
            assert_eq!(OpusHead::decode(&bytes), Ok(discrete));
        }
    }
}

#[test]
fn test_opus_head_validation_rejections() {
    assert_eq!(
        OpusHead::new_mono_or_stereo(0, 312, 48_000, 0),
        Err(OggOpusPacketSpecError::InvalidOpusChannelCount { channels: 0 })
    );
    assert_eq!(
        OpusHead::new_mono_or_stereo(3, 312, 48_000, 0),
        Err(OggOpusPacketSpecError::InvalidChannelMappingFamily {
            family: 0,
            channels: 3,
        })
    );
    assert_eq!(
        OpusHead::decode(&[0u8; 10]),
        Err(OggOpusPacketSpecError::OpusHeadTooShort {
            actual: 10,
            minimum: 19,
        })
    );

    let mut bad_ver = vec![0u8; 19];
    bad_ver[0..8].copy_from_slice(b"OpusHead");
    bad_ver[8] = 16;
    bad_ver[9] = 2;
    assert_eq!(
        OpusHead::decode(&bad_ver),
        Err(OggOpusPacketSpecError::UnsupportedOpusHeadVersion { version: 16 })
    );

    let mut bad_family = vec![0u8; 19];
    bad_family[0..8].copy_from_slice(b"OpusHead");
    bad_family[8] = 1;
    bad_family[9] = 2;
    bad_family[18] = 2;
    assert_eq!(
        OpusHead::decode(&bad_family),
        Err(OggOpusPacketSpecError::InvalidChannelMappingFamily {
            family: 2,
            channels: 2,
        })
    );

    let invalid_table = OpusChannelMappingTable {
        stream_count: 2,
        coupled_count: 3,
        channel_mapping: vec![0, 1, 2, 3],
    };
    let res = OpusHead::new_with_mapping(
        4,
        312,
        48_000,
        0,
        OpusChannelMappingFamily::VorbisSurround,
        invalid_table,
    );
    assert!(matches!(
        res,
        Err(OggOpusPacketSpecError::InvalidChannelMappingTable { .. })
    ));

    let oob_table = OpusChannelMappingTable {
        stream_count: 2,
        coupled_count: 1,
        channel_mapping: vec![0, 1, 3],
    };
    let res_oob = OpusHead::new_with_mapping(
        3,
        312,
        48_000,
        0,
        OpusChannelMappingFamily::VorbisSurround,
        oob_table,
    );
    assert!(matches!(
        res_oob,
        Err(OggOpusPacketSpecError::InvalidChannelMappingTable { .. })
    ));
}

#[test]
fn test_opus_tags_roundtrip_grouped_comments_and_r128_loudness() {
    let mut tags = OpusTags::new("unbound-daw-opus-encoder 1.0");
    assert!(tags.add_comment("TITLE", "夜航母带测试").is_ok());
    assert!(tags.add_comment("artist", "音频实验室").is_ok());
    assert!(tags.add_comment("ARTIST", "特邀编曲").is_ok());
    assert!(
        tags.add_comment("COMMENT", "包含=等号=的值也必须完整保留")
            .is_ok()
    );
    tags.set_r128_track_gain_q7_8(-768);
    tags.set_r128_album_gain_q7_8(-256);

    let encoded = tags.encode();
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        let decoded = OpusTags::decode(&bytes);
        assert_eq!(decoded, Ok(tags.clone()));
    }

    let grouped = tags.grouped_comments();
    assert_eq!(
        grouped.get("ARTIST"),
        Some(&vec![String::from("音频实验室"), String::from("特邀编曲"),])
    );
    assert_eq!(
        tags.get_first_case_insensitive("comment"),
        Some("包含=等号=的值也必须完整保留")
    );
    let names = tags.unique_field_names();
    assert!(names.contains("R128_TRACK_GAIN"));
    assert!(names.contains("R128_ALBUM_GAIN"));

    let r128_res = tags.parse_r128_loudness();
    assert_eq!(
        r128_res,
        Ok(OpusR128LoudnessTags {
            track_gain_q7_8: Some(-768),
            album_gain_q7_8: Some(-256),
        })
    );
    if let Ok(r128) = r128_res {
        assert_eq!(r128.track_gain_db(), Some(-3.0));
        assert_eq!(r128.album_gain_db(), Some(-1.0));
        assert!((OpusR128LoudnessTags::target_reference_lufs() - (-23.0)).abs() < 1e-9);

        if let Ok(head) = OpusHead::new_mono_or_stereo(2, 312, 48_000, 512) {
            assert!((r128.effective_track_gain_db(&head) - (-1.0)).abs() < 1e-9);
            assert!((r128.effective_album_gain_db(&head) - 1.0).abs() < 1e-9);
        }
    }
}

#[test]
fn test_opus_tags_error_cases() {
    let mut tags = OpusTags::new("unbound-daw");
    assert_eq!(
        tags.add_comment("BAD=KEY", "1"),
        Err(OggOpusPacketSpecError::InvalidCommentFieldName {
            field: String::from("BAD=KEY"),
        })
    );
    assert_eq!(
        tags.add_comment("", "1"),
        Err(OggOpusPacketSpecError::InvalidCommentFieldName {
            field: String::new(),
        })
    );

    assert!(tags.add_comment("R128_TRACK_GAIN", " -128").is_ok());
    assert!(matches!(
        tags.parse_r128_loudness(),
        Err(OggOpusPacketSpecError::InvalidR128GainTag { .. })
    ));

    let mut overflow_tags = OpusTags::new("unbound-daw");
    assert!(
        overflow_tags
            .add_comment("R128_ALBUM_GAIN", "40000")
            .is_ok()
    );
    assert!(matches!(
        overflow_tags.parse_r128_loudness(),
        Err(OggOpusPacketSpecError::InvalidR128GainTag { .. })
    ));

    assert_eq!(
        OpusTags::decode(b"OpusTags"),
        Err(OggOpusPacketSpecError::OpusTagsTooShort {
            actual: 8,
            minimum: 16,
        })
    );

    let mut bad_magic = vec![0u8; 16];
    bad_magic[0..8].copy_from_slice(b"VorbisTg");
    assert_eq!(
        OpusTags::decode(&bad_magic),
        Err(OggOpusPacketSpecError::InvalidOpusTagsMagic {
            actual: *b"VorbisTg",
        })
    );

    let mut missing_eq = Vec::new();
    missing_eq.extend_from_slice(b"OpusTags");
    missing_eq.extend_from_slice(&0u32.to_le_bytes());
    missing_eq.extend_from_slice(&1u32.to_le_bytes());
    missing_eq.extend_from_slice(&4u32.to_le_bytes());
    missing_eq.extend_from_slice(b"NOEQ");
    assert_eq!(
        OpusTags::decode(&missing_eq),
        Err(OggOpusPacketSpecError::InvalidCommentFormat { index: 0 })
    );
}

#[test]
fn test_ogg_opus_header_stream_spec_end_to_end_and_constraints() {
    let head_res = OpusHead::new_mono_or_stereo(2, 312, 48_000, -256);
    assert!(head_res.is_ok());
    let mut tags = OpusTags::new("unbound-daw-opus 1.0");
    assert!(tags.add_comment("TITLE", "多页超大标签封装测试").is_ok());
    assert!(tags.add_comment("BIG_LYRICS", "声".repeat(25_000)).is_ok());
    tags.set_r128_track_gain_q7_8(-512);

    if let Ok(head) = head_res {
        let pages_res = OggOpusHeaderStreamSpec::encode_header_pages(0x2027_0054, &head, &tags);
        assert!(pages_res.is_ok());
        if let Ok(pages) = pages_res {
            assert!(pages.len() >= 3);
            let mut raw_stream = Vec::new();
            for page in &pages {
                let encoded = page.encode();
                assert!(encoded.is_ok());
                if let Ok(chunk) = encoded {
                    raw_stream.extend_from_slice(&chunk);
                }
            }

            let mut decoded_pages = Vec::new();
            let mut cursor = 0usize;
            while cursor < raw_stream.len() {
                let decoded = OggPage::decode(&raw_stream[cursor..]);
                assert!(decoded.is_ok());
                if let Ok((page, consumed)) = decoded {
                    decoded_pages.push(page);
                    cursor += consumed;
                }
            }
            assert_eq!(decoded_pages.len(), pages.len());

            let bundle_res =
                OggOpusHeaderStreamSpec::decode_and_verify_header_pages(&decoded_pages);
            assert!(bundle_res.is_ok());
            if let Ok(bundle) = bundle_res {
                assert_eq!(bundle.head, head);
                assert_eq!(bundle.tags, tags);
                assert_eq!(bundle.r128.track_gain_q7_8, Some(-512));

                let summary = OggOpusHeaderStreamSpec::format_summary_zh(&bundle);
                assert!(summary.contains("Opus v1"));
                assert!(summary.contains("预跳过 312 采样"));
                assert!(summary.contains("R128 单曲增益：-2.00 dB"));
            }

            let mut bad_bos = decoded_pages.clone();
            bad_bos[0].header.flags.beginning_of_stream = false;
            assert!(matches!(
                OggOpusHeaderStreamSpec::decode_and_verify_header_pages(&bad_bos),
                Err(OggOpusPacketSpecError::OpusHeaderPageConstraintViolation { .. })
            ));

            let mut bad_granule = decoded_pages;
            bad_granule[0].header.granule_position = 960;
            assert!(matches!(
                OggOpusHeaderStreamSpec::decode_and_verify_header_pages(&bad_granule),
                Err(OggOpusPacketSpecError::OpusHeaderPageConstraintViolation { .. })
            ));
        }
    }

    let bad_page = OggPage {
        header: OggPageHeader {
            version: 0,
            flags: OggHeaderTypeFlags::default(),
            granule_position: 0,
            bitstream_serial_number: 1,
            page_sequence_number: 0,
            crc_checksum: 0,
            segment_table: vec![4],
        },
        payload: vec![1, 2],
    };
    assert_eq!(
        bad_page.encode(),
        Err(OggOpusPacketSpecError::TruncatedPagePayload {
            expected: 4,
            actual: 2,
        })
    );
}
