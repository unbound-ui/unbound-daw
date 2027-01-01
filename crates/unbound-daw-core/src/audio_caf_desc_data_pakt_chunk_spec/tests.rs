use super::{
    CafAudioDescription, CafAudioFormatId, CafChannelDescription, CafChannelLayout,
    CafChannelLayoutTag, CafChunkDirectory, CafChunkHeader, CafChunkType, CafContainer,
    CafDataChunk, CafFileHeader, CafFrameLocation, CafInfoChunk, CafLpcmFlags, CafPacketEntry,
    CafPacketTable, CafSpecError, decode_vlq, encode_vlq,
};

fn build_raw_chunk(fourcc: [u8; 4], declared_size: i64, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + payload.len());
    out.extend_from_slice(&fourcc);
    out.extend_from_slice(&declared_size.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

#[test]
fn file_header_roundtrip_and_validation() -> Result<(), CafSpecError> {
    let header = CafFileHeader::new_v1();
    assert_eq!(CafFileHeader::magic_bytes(), *b"caff");
    assert_eq!(CafFileHeader::header_len(), 8);

    let bytes = header.to_bytes()?;
    assert_eq!(&bytes, b"caff\x00\x01\x00\x00");

    let parsed = CafFileHeader::parse(&bytes)?;
    assert_eq!(parsed, header);

    assert_eq!(
        CafFileHeader::parse(b"caff\x00\x01"),
        Err(CafSpecError::InputTooShort {
            context: "CAF 文件头",
            expected_min: 8,
            actual: 6,
        })
    );
    assert_eq!(
        CafFileHeader::parse(b"RIFF\x00\x01\x00\x00"),
        Err(CafSpecError::InvalidFileMagic(*b"RIFF"))
    );
    assert_eq!(
        CafFileHeader::parse(b"caff\x00\x02\x00\x00"),
        Err(CafSpecError::UnsupportedFileVersion(2))
    );
    assert_eq!(
        CafFileHeader::parse(b"caff\x00\x01\x00\x04"),
        Err(CafSpecError::NonZeroFileFlags(4))
    );
    Ok(())
}

#[test]
fn chunk_header_and_fourcc_mapping() -> Result<(), CafSpecError> {
    assert_eq!(CafChunkHeader::header_len(), 12);
    assert_eq!(CafChunkHeader::unknown_size_sentinel(), -1);

    let h = CafChunkHeader {
        chunk_type: CafChunkType::Data,
        chunk_size: -1,
    };
    assert!(h.is_unknown_size());
    let raw = h.to_bytes()?;
    assert_eq!(&raw[0..4], b"data");
    assert_eq!(&raw[4..12], &(-1i64).to_be_bytes());
    let parsed = CafChunkHeader::parse(&raw)?;
    assert_eq!(parsed, h);

    let mut invalid_raw = Vec::new();
    invalid_raw.extend_from_slice(b"data");
    invalid_raw.extend_from_slice(&(-2i64).to_be_bytes());
    assert_eq!(
        CafChunkHeader::parse(&invalid_raw),
        Err(CafSpecError::InvalidChunkSize {
            chunk_type: *b"data",
            size: -2,
        })
    );

    assert_eq!(CafChunkType::Desc.display_name_zh(), "音频描述块 (desc)");
    assert_eq!(CafChunkType::Pakt.display_name_zh(), "包表块 (pakt)");
    assert_eq!(CafChunkType::Chan.display_name_zh(), "声道布局块 (chan)");
    assert_eq!(CafChunkType::Info.display_name_zh(), "元数据信息块 (info)");
    assert_eq!(CafChunkType::Free.display_name_zh(), "空闲填充块 (free)");
    assert_eq!(
        CafChunkType::from_fourcc(*b"midi").display_name_zh(),
        "未知扩展块"
    );
    Ok(())
}

#[test]
fn desc_chunk_lpcm_alac_aac_and_errors() -> Result<(), CafSpecError> {
    assert_eq!(CafAudioDescription::payload_len(), 32);

    let lpcm = CafAudioDescription::new_lpcm(48_000.0, 2, 24, false, true)?;
    assert!(lpcm.is_constant_bitrate());
    assert!(!lpcm.requires_packet_table());
    assert_eq!(lpcm.bytes_per_packet, 6);
    assert_eq!(lpcm.frames_per_packet, 1);
    assert_eq!(
        lpcm.lpcm_flags()?,
        Some(CafLpcmFlags {
            is_float: false,
            is_little_endian: true,
        })
    );

    let mut payload = Vec::new();
    lpcm.encode_payload(&mut payload)?;
    assert_eq!(payload.len(), 32);
    let decoded = CafAudioDescription::parse(&payload)?;
    assert_eq!(decoded, lpcm);

    let float_lpcm = CafAudioDescription::new_lpcm(96_000.0, 2, 32, true, false)?;
    assert_eq!(
        float_lpcm.lpcm_flags()?,
        Some(CafLpcmFlags {
            is_float: true,
            is_little_endian: false,
        })
    );

    assert_eq!(
        CafAudioDescription::new_lpcm(48_000.0, 2, 24, true, false),
        Err(CafSpecError::InvalidLpcmFloatBitDepth(24))
    );
    assert_eq!(
        CafAudioDescription::new_lpcm(0.0, 2, 16, false, false),
        Err(CafSpecError::InvalidSampleRate)
    );
    assert_eq!(
        CafAudioDescription::new_lpcm(48_000.0, 0, 16, false, false),
        Err(CafSpecError::InvalidChannelCount(0))
    );
    assert_eq!(
        CafAudioDescription::new_lpcm(48_000.0, 2, 0, false, false),
        Err(CafSpecError::InvalidBitsPerChannel(0))
    );

    let alac = CafAudioDescription::new_alac(44_100.0, 2, 4096, 16)?;
    assert!(!alac.is_constant_bitrate());
    assert!(alac.requires_packet_table());
    assert_eq!(alac.format_flags, 1);
    assert_eq!(alac.lpcm_flags()?, None);
    assert_eq!(
        alac.format_id.display_name_zh(),
        "苹果无损音频编解码 (alac)"
    );

    let aac = CafAudioDescription::new_aac(48_000.0, 2, 1024)?;
    assert!(aac.requires_packet_table());
    assert_eq!(aac.format_id.to_fourcc(), *b"aac ");
    assert_eq!(aac.format_id.display_name_zh(), "高级音频编码 (aac )");

    assert_eq!(
        CafAudioDescription::parse(&[0u8; 31]),
        Err(CafSpecError::InvalidDescPayloadLength(31))
    );

    let bad_flags_desc = CafAudioDescription {
        sample_rate: 48_000.0,
        format_id: CafAudioFormatId::Lpcm,
        format_flags: 0x0000_0004,
        bytes_per_packet: 4,
        frames_per_packet: 1,
        channels_per_frame: 2,
        bits_per_channel: 16,
    };
    assert_eq!(
        bad_flags_desc.validate(),
        Err(CafSpecError::InvalidLpcmFormatFlags(0x0000_0004))
    );
    Ok(())
}

#[test]
fn vlq_encode_decode_boundaries_and_errors() -> Result<(), CafSpecError> {
    let samples = [
        0u64,
        1,
        127,
        128,
        16_383,
        16_384,
        2_097_151,
        2_097_152,
        u32::MAX as u64,
        u64::MAX,
    ];
    for val in samples {
        let mut encoded = Vec::new();
        encode_vlq(val, &mut encoded);
        let (decoded, consumed) = decode_vlq(&encoded)?;
        assert_eq!(decoded, val);
        assert_eq!(consumed, encoded.len());
    }

    let mut buf_128 = Vec::new();
    encode_vlq(128, &mut buf_128);
    assert_eq!(buf_128, vec![0x81, 0x00]);

    assert_eq!(decode_vlq(&[]), Err(CafSpecError::VlqTruncated));
    assert_eq!(decode_vlq(&[0x81]), Err(CafSpecError::VlqTruncated));
    assert_eq!(
        decode_vlq(&[0x80, 0x01]),
        Err(CafSpecError::VlqNonCanonicalLeadingZero)
    );
    assert_eq!(
        decode_vlq(&[0x82, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00]),
        Err(CafSpecError::VlqOverflow)
    );
    Ok(())
}

#[test]
fn pakt_vbr_roundtrip_priming_remainder_and_frame_seek() -> Result<(), CafSpecError> {
    let aac = CafAudioDescription::new_aac(48_000.0, 2, 1024)?;
    let table = CafPacketTable {
        number_packets: 3,
        number_valid_frames: 2_500,
        priming_frames: 211,
        remainder_frames: 361,
        entries: vec![
            CafPacketEntry {
                packet_bytes: 312,
                packet_frames: 1024,
            },
            CafPacketEntry {
                packet_bytes: 289,
                packet_frames: 1024,
            },
            CafPacketEntry {
                packet_bytes: 199,
                packet_frames: 1024,
            },
        ],
    };

    let mut payload = Vec::new();
    table.encode_payload(&aac, &mut payload)?;
    let parsed = CafPacketTable::parse(&payload, &aac)?;
    assert_eq!(parsed, table);
    assert_eq!(parsed.total_encoded_bytes()?, 800);
    assert_eq!(parsed.total_encoded_frames()?, 3072);
    assert_eq!(parsed.packet_byte_offset(0)?, Some(0));
    assert_eq!(parsed.packet_byte_offset(1)?, Some(312));
    assert_eq!(parsed.packet_byte_offset(2)?, Some(601));
    assert_eq!(parsed.packet_byte_offset(3)?, None);

    assert_eq!(
        parsed.locate_valid_frame(0)?,
        Some(CafFrameLocation {
            packet_index: 0,
            packet_byte_offset: 0,
            packet_bytes: 312,
            frame_offset_in_packet: 211,
        })
    );
    assert_eq!(
        parsed.locate_valid_frame(813)?,
        Some(CafFrameLocation {
            packet_index: 1,
            packet_byte_offset: 312,
            packet_bytes: 289,
            frame_offset_in_packet: 0,
        })
    );
    assert_eq!(parsed.locate_valid_frame(2500)?, None);

    assert_eq!(
        parsed.validate(&aac, Some(799)),
        Err(CafSpecError::PacketBytesExceedData {
            table_total_bytes: 800,
            data_audio_bytes: 799,
        })
    );
    Ok(())
}

#[test]
fn pakt_variable_bytes_and_variable_frames_dual_vlq() -> Result<(), CafSpecError> {
    let custom_desc = CafAudioDescription {
        sample_rate: 48_000.0,
        format_id: CafAudioFormatId::Custom(*b"opus"),
        format_flags: 0,
        bytes_per_packet: 0,
        frames_per_packet: 0,
        channels_per_frame: 2,
        bits_per_channel: 0,
    };
    let table = CafPacketTable {
        number_packets: 2,
        number_valid_frames: 1_200,
        priming_frames: 120,
        remainder_frames: 120,
        entries: vec![
            CafPacketEntry {
                packet_bytes: 150,
                packet_frames: 960,
            },
            CafPacketEntry {
                packet_bytes: 95,
                packet_frames: 480,
            },
        ],
    };

    let mut payload = Vec::new();
    table.encode_payload(&custom_desc, &mut payload)?;
    let parsed = CafPacketTable::parse(&payload, &custom_desc)?;
    assert_eq!(parsed, table);

    let mut trailing = payload.clone();
    trailing.push(0x00);
    assert_eq!(
        CafPacketTable::parse(&trailing, &custom_desc),
        Err(CafSpecError::PacketTableTrailingBytes(1))
    );
    Ok(())
}

#[test]
fn chan_chunk_tag_bitmap_and_descriptions() -> Result<(), CafSpecError> {
    let stereo_desc = CafAudioDescription::new_lpcm(48_000.0, 2, 16, false, false)?;
    let tag_layout = CafChannelLayout::from_tag(CafChannelLayoutTag::Stereo);
    assert_eq!(tag_layout.declared_channel_count()?, Some(2));
    tag_layout.validate_against_desc(&stereo_desc)?;

    let mut tag_payload = Vec::new();
    tag_layout.encode_payload(&mut tag_payload)?;
    assert_eq!(tag_payload.len(), 12);
    assert_eq!(CafChannelLayout::parse(&tag_payload)?, tag_layout);

    let bitmap_layout = CafChannelLayout::from_bitmap(0b0000_0011)?;
    assert_eq!(bitmap_layout.declared_channel_count()?, Some(2));
    bitmap_layout.validate_against_desc(&stereo_desc)?;

    assert_eq!(
        CafChannelLayout::from_bitmap(0),
        Err(CafSpecError::InvalidChannelBitmapZero)
    );

    let desc_layout = CafChannelLayout::from_descriptions(vec![
        CafChannelDescription {
            channel_label: 1,
            channel_flags: 0,
            coordinates: [-1.0, 0.0, 0.0],
        },
        CafChannelDescription {
            channel_label: 2,
            channel_flags: 0,
            coordinates: [1.0, 0.0, 0.0],
        },
    ]);
    let mut desc_payload = Vec::new();
    desc_layout.encode_payload(&mut desc_payload)?;
    assert_eq!(desc_payload.len(), 12 + 40);
    assert_eq!(CafChannelLayout::parse(&desc_payload)?, desc_layout);

    let surround_layout = CafChannelLayout::from_tag(CafChannelLayoutTag::Surround51);
    assert_eq!(
        surround_layout.validate_against_desc(&stereo_desc),
        Err(CafSpecError::ChannelCountMismatch {
            desc_channels: 2,
            chan_channels: 6,
        })
    );
    Ok(())
}

#[test]
fn info_chunk_roundtrip_and_error_cases() -> Result<(), CafSpecError> {
    let mut info = CafInfoChunk::new();
    info.insert(CafInfoChunk::key_title().to_owned(), "夜航信号".to_owned())?;
    info.insert(CafInfoChunk::key_artist().to_owned(), "无界音轨".to_owned())?;
    info.insert(CafInfoChunk::key_tempo().to_owned(), "124.0".to_owned())?;
    info.insert(
        CafInfoChunk::key_encoding_application().to_owned(),
        "Unbound DAW".to_owned(),
    )?;
    assert_eq!(info.len(), 4);
    assert!(!info.is_empty());

    let mut payload = Vec::new();
    info.encode_payload(&mut payload)?;
    let parsed = CafInfoChunk::parse(&payload)?;
    assert_eq!(parsed, info);
    assert_eq!(parsed.get("title"), Some("夜航信号"));

    let mut dup_payload = Vec::new();
    dup_payload.extend_from_slice(&2u32.to_be_bytes());
    dup_payload.extend_from_slice(b"title\0A\0title\0B\0");
    assert_eq!(
        CafInfoChunk::parse(&dup_payload),
        Err(CafSpecError::InfoDuplicateKey("title".to_owned()))
    );

    let mut no_nul = Vec::new();
    no_nul.extend_from_slice(&1u32.to_be_bytes());
    no_nul.extend_from_slice(b"title\0unterminated");
    assert_eq!(
        CafInfoChunk::parse(&no_nul),
        Err(CafSpecError::InfoMissingNullTerminator { entry_index: 0 })
    );

    let mut empty_key = Vec::new();
    empty_key.extend_from_slice(&1u32.to_be_bytes());
    empty_key.extend_from_slice(b"\0val\0");
    assert_eq!(
        CafInfoChunk::parse(&empty_key),
        Err(CafSpecError::InfoEmptyKey { entry_index: 0 })
    );

    let mut trailing = payload.clone();
    trailing.push(0x20);
    assert_eq!(
        CafInfoChunk::parse(&trailing),
        Err(CafSpecError::InfoTrailingBytes(1))
    );
    Ok(())
}

#[test]
fn container_full_roundtrip_streaming_data_and_directory_rules() -> Result<(), CafSpecError> {
    let desc = CafAudioDescription::new_lpcm(48_000.0, 2, 16, false, false)?;
    let mut info = CafInfoChunk::new();
    info.insert(CafInfoChunk::key_album().to_owned(), "测试专辑".to_owned())?;
    info.insert(
        CafInfoChunk::key_key_signature().to_owned(),
        "C Major".to_owned(),
    )?;
    info.insert(
        CafInfoChunk::key_time_signature().to_owned(),
        "4/4".to_owned(),
    )?;

    let container = CafContainer {
        header: CafFileHeader::new_v1(),
        desc,
        data: CafDataChunk::new(3, vec![0x11; 48_000 * 4], true),
        pakt: None,
        chan: Some(CafChannelLayout::from_tag(CafChannelLayoutTag::Stereo)),
        info: Some(info),
        extra_chunks: vec![(CafChunkType::Free, vec![0u8; 16])],
    };

    let bytes = container.encode()?;
    let directory = CafChunkDirectory::parse(&bytes)?;
    assert_eq!(directory.entries.len(), 5);
    assert_eq!(directory.all_by_type(CafChunkType::Free).len(), 1);
    let data_entry = directory
        .first_by_type(CafChunkType::Data)
        .ok_or(CafSpecError::MissingDataChunk)?;
    assert!(data_entry.is_streaming_unknown_size);
    assert_eq!(data_entry.declared_size, -1);

    let parsed = CafContainer::parse(&bytes)?;
    assert_eq!(parsed, container);
    assert_eq!(parsed.effective_valid_frames()?, 48_000);
    assert!((parsed.duration_seconds()? - 1.0).abs() < 1e-9);

    let mut invalid_order = CafFileHeader::new_v1().to_bytes()?.to_vec();
    invalid_order.extend_from_slice(&build_raw_chunk(*b"free", 4, &[0u8; 4]));
    let mut desc_payload = Vec::new();
    desc.encode_payload(&mut desc_payload)?;
    invalid_order.extend_from_slice(&build_raw_chunk(*b"desc", 32, &desc_payload));
    invalid_order.extend_from_slice(&build_raw_chunk(*b"data", 8, &[0u8; 8]));
    assert_eq!(
        CafChunkDirectory::parse(&invalid_order),
        Err(CafSpecError::DescChunkNotFirst {
            first_chunk: *b"free",
        })
    );

    let mut bad_unknown_pos = CafFileHeader::new_v1().to_bytes()?.to_vec();
    bad_unknown_pos.extend_from_slice(&build_raw_chunk(*b"desc", 32, &desc_payload));
    bad_unknown_pos.extend_from_slice(&build_raw_chunk(*b"free", -1, &[0u8; 4]));
    assert_eq!(
        CafChunkDirectory::parse(&bad_unknown_pos),
        Err(CafSpecError::UnknownSizeNotAllowedForChunk(*b"free"))
    );

    let aac_desc = CafAudioDescription::new_aac(48_000.0, 2, 1024)?;
    let missing_pakt = CafContainer {
        header: CafFileHeader::new_v1(),
        desc: aac_desc,
        data: CafDataChunk::new(0, vec![0u8; 64], false),
        pakt: None,
        chan: None,
        info: None,
        extra_chunks: Vec::new(),
    };
    assert_eq!(
        missing_pakt.validate(),
        Err(CafSpecError::PacketTableRequired)
    );
    Ok(())
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let errors = [
        CafSpecError::MissingDescChunk,
        CafSpecError::MissingDataChunk,
        CafSpecError::PacketTableRequired,
        CafSpecError::VlqTruncated,
        CafSpecError::VlqOverflow,
        CafSpecError::VlqNonCanonicalLeadingZero,
        CafSpecError::InvalidSampleRate,
        CafSpecError::InvalidChannelBitmapZero,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
