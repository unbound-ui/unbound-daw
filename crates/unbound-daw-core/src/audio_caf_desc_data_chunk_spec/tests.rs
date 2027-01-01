use super::{
    CafAudioDescription, CafAudioFormatId, CafChunkHeader, CafChunkKind, CafDataChunkHeader,
    CafDataLengthMode, CafFileHeader, CafLinearPcmFlags, CafSpecError, caf_chunk_header_bytes,
    caf_data_edit_count_bytes, caf_desc_payload_bytes, caf_file_header_bytes,
    compute_free_chunk_payload_for_alignment, encode_caf_container, encode_free_chunk,
    iterate_caf_chunks, parse_caf_container,
};

#[test]
fn file_header_encode_decode_roundtrip() -> Result<(), String> {
    assert_eq!(caf_file_header_bytes(), 8);
    assert_eq!(caf_chunk_header_bytes(), 12);
    assert_eq!(caf_desc_payload_bytes(), 32);
    assert_eq!(caf_data_edit_count_bytes(), 4);

    let header = CafFileHeader::v1();
    let encoded = header.encode().map_err(|e| e.to_string())?;
    assert_eq!(encoded, [b'c', b'a', b'f', b'f', 0x00, 0x01, 0x00, 0x00]);
    let decoded = CafFileHeader::decode(&encoded).map_err(|e| e.to_string())?;
    assert_eq!(decoded, header);
    Ok(())
}

#[test]
fn file_header_rejects_invalid_magic_version_flags_and_short_buffer() {
    assert!(matches!(
        CafFileHeader::decode(&[b'c', b'a', b'f']),
        Err(CafSpecError::BufferTooShort {
            expected: 8,
            actual: 3,
            ..
        })
    ));
    assert!(matches!(
        CafFileHeader::decode(&[b'R', b'I', b'F', b'F', 0, 1, 0, 0]),
        Err(CafSpecError::InvalidFileMagic {
            found: [b'R', b'I', b'F', b'F']
        })
    ));
    assert!(matches!(
        CafFileHeader::decode(&[b'c', b'a', b'f', b'f', 0, 2, 0, 0]),
        Err(CafSpecError::UnsupportedFileVersion { version: 2 })
    ));
    assert!(matches!(
        CafFileHeader::decode(&[b'c', b'a', b'f', b'f', 0, 1, 0, 3]),
        Err(CafSpecError::NonZeroFileFlags { flags: 3 })
    ));
}

#[test]
fn desc_chunk_lpcm_roundtrip_and_flag_validation() -> Result<(), String> {
    let flags = CafLinearPcmFlags {
        is_float: true,
        is_little_endian: true,
    };
    assert_eq!(flags.to_raw(), 0x03);
    let parsed_flags = CafLinearPcmFlags::from_raw(0x03).map_err(|e| e.to_string())?;
    assert_eq!(parsed_flags, flags);

    let desc =
        CafAudioDescription::new_linear_pcm(96_000.0, 2, 32, flags).map_err(|e| e.to_string())?;
    assert_eq!(desc.bytes_per_packet, 8);
    assert_eq!(desc.frames_per_packet, 1);
    assert!(!desc.is_variable_bitrate());
    assert!(!desc.is_variable_frame_size());
    assert_eq!(
        desc.format_kind().map_err(|e| e.to_string())?,
        CafAudioFormatId::LinearPcm
    );
    assert_eq!(desc.lpcm_flags().map_err(|e| e.to_string())?, Some(flags));

    let payload = desc.encode_payload().map_err(|e| e.to_string())?;
    assert_eq!(payload.len(), 32);
    assert_eq!(&payload[0..8], &96_000.0f64.to_be_bytes());
    assert_eq!(&payload[8..12], b"lpcm");
    assert_eq!(&payload[12..16], &3u32.to_be_bytes());
    assert_eq!(&payload[16..20], &8u32.to_be_bytes());
    assert_eq!(&payload[20..24], &1u32.to_be_bytes());
    assert_eq!(&payload[24..28], &2u32.to_be_bytes());
    assert_eq!(&payload[28..32], &32u32.to_be_bytes());

    let decoded = CafAudioDescription::decode_payload(&payload).map_err(|e| e.to_string())?;
    assert_eq!(decoded, desc);
    Ok(())
}

#[test]
fn desc_chunk_rejects_invalid_fields() {
    let invalid_sr = CafAudioDescription {
        sample_rate: f64::NAN,
        format_id: *b"lpcm",
        format_flags: 0,
        bytes_per_packet: 4,
        frames_per_packet: 1,
        channels_per_frame: 2,
        bits_per_channel: 16,
    };
    assert!(matches!(
        invalid_sr.validate(),
        Err(CafSpecError::InvalidSampleRate { .. })
    ));

    let empty_id = CafAudioDescription {
        sample_rate: 48_000.0,
        format_id: [0, 0, 0, 0],
        format_flags: 0,
        bytes_per_packet: 4,
        frames_per_packet: 1,
        channels_per_frame: 2,
        bits_per_channel: 16,
    };
    assert!(matches!(
        empty_id.validate(),
        Err(CafSpecError::EmptyFormatId)
    ));

    let zero_ch = CafAudioDescription {
        sample_rate: 48_000.0,
        format_id: *b"lpcm",
        format_flags: 0,
        bytes_per_packet: 4,
        frames_per_packet: 1,
        channels_per_frame: 0,
        bits_per_channel: 16,
    };
    assert!(matches!(
        zero_ch.validate(),
        Err(CafSpecError::InvalidChannelCount { channels: 0 })
    ));

    let bad_float_bits = CafAudioDescription {
        sample_rate: 48_000.0,
        format_id: *b"lpcm",
        format_flags: 1,
        bytes_per_packet: 6,
        frames_per_packet: 1,
        channels_per_frame: 2,
        bits_per_channel: 24,
    };
    assert!(matches!(
        bad_float_bits.validate(),
        Err(CafSpecError::InvalidLpcmDescriptor { .. })
    ));

    let bad_fpp = CafAudioDescription {
        sample_rate: 48_000.0,
        format_id: *b"lpcm",
        format_flags: 0,
        bytes_per_packet: 4,
        frames_per_packet: 2,
        channels_per_frame: 2,
        bits_per_channel: 16,
    };
    assert!(matches!(
        bad_fpp.validate(),
        Err(CafSpecError::InvalidLpcmDescriptor { .. })
    ));
}

#[test]
fn desc_chunk_supports_compressed_vbr_formats() -> Result<(), String> {
    let alac = CafAudioDescription {
        sample_rate: 44_100.0,
        format_id: CafAudioFormatId::Alac.to_fourcc(),
        format_flags: 0,
        bytes_per_packet: 0,
        frames_per_packet: 4096,
        channels_per_frame: 2,
        bits_per_channel: 0,
    };
    alac.validate().map_err(|e| e.to_string())?;
    assert!(alac.is_variable_bitrate());
    assert!(!alac.is_variable_frame_size());
    assert_eq!(alac.lpcm_flags().map_err(|e| e.to_string())?, None);
    let encoded = alac.encode_payload().map_err(|e| e.to_string())?;
    let decoded = CafAudioDescription::decode_payload(&encoded).map_err(|e| e.to_string())?;
    assert_eq!(decoded, alac);
    Ok(())
}

#[test]
fn data_chunk_fixed_and_streaming_semantics() -> Result<(), String> {
    let fixed = CafDataChunkHeader::new_fixed(7, 256).map_err(|e| e.to_string())?;
    let fixed_prefix = fixed
        .encode_header_and_edit_count()
        .map_err(|e| e.to_string())?;
    let mut fixed_chunk = Vec::from(fixed_prefix);
    fixed_chunk.extend_from_slice(&vec![0x5Au8; 256]);
    let (decoded_fixed, resolved_len) =
        CafDataChunkHeader::decode_from_chunk_slice(&fixed_chunk).map_err(|e| e.to_string())?;
    assert_eq!(decoded_fixed, fixed);
    assert_eq!(resolved_len, 256);

    let streaming = CafDataChunkHeader::new_streaming(42);
    let streaming_prefix = streaming
        .encode_header_and_edit_count()
        .map_err(|e| e.to_string())?;
    assert_eq!(&streaming_prefix[4..12], &(-1i64).to_be_bytes());
    let mut streaming_chunk = Vec::from(streaming_prefix);
    streaming_chunk.extend_from_slice(&vec![0xA5u8; 96]);
    let (decoded_stream, stream_len) =
        CafDataChunkHeader::decode_from_chunk_slice(&streaming_chunk).map_err(|e| e.to_string())?;
    assert_eq!(decoded_stream, streaming);
    assert_eq!(
        decoded_stream.length_mode,
        CafDataLengthMode::UndeterminedStreaming
    );
    assert_eq!(stream_len, 96);

    let invalid_non_data_stream = CafChunkHeader::new(*b"free", -1);
    assert!(matches!(
        invalid_non_data_stream,
        Err(CafSpecError::StreamingLengthNotAllowedForChunk {
            chunk_type: [b'f', b'r', b'e', b'e']
        })
    ));
    let invalid_negative = CafChunkHeader::new(*b"data", -2);
    assert!(matches!(
        invalid_negative,
        Err(CafSpecError::InvalidChunkSize {
            declared_size: -2,
            ..
        })
    ));
    Ok(())
}

#[test]
fn container_encode_parse_and_4096_page_alignment() -> Result<(), String> {
    let desc = CafAudioDescription::new_linear_pcm(
        48_000.0,
        2,
        24,
        CafLinearPcmFlags {
            is_float: false,
            is_little_endian: false,
        },
    )
    .map_err(|e| e.to_string())?;
    let audio_bytes = vec![0x11u8; 6 * 128];
    let caf_bytes = encode_caf_container(&desc, 3, &audio_bytes, false, Some(4096))
        .map_err(|e| e.to_string())?;

    let parsed = parse_caf_container(&caf_bytes).map_err(|e| e.to_string())?;
    assert_eq!(parsed.file_header, CafFileHeader::v1());
    assert_eq!(parsed.description, desc);
    assert_eq!(parsed.data_info.edit_count, 3);
    assert_eq!(parsed.data_info.resolved_audio_bytes, 768);
    assert_eq!(parsed.data_info.audio_data_offset, 4096);
    assert_eq!(parsed.chunks.len(), 3);
    assert_eq!(parsed.chunks[0].header.kind(), CafChunkKind::Desc);
    assert_eq!(parsed.chunks[1].header.kind(), CafChunkKind::Free);
    assert_eq!(parsed.chunks[2].header.kind(), CafChunkKind::Data);

    let audit = parsed
        .verify_strict_alignment(4096)
        .map_err(|e| e.to_string())?;
    assert!(audit.is_offset_aligned);
    assert!(audit.is_packet_aligned);
    assert_eq!(audit.total_packets, Some(128));
    assert_eq!(audit.total_frames, Some(128));
    Ok(())
}

#[test]
fn container_streaming_mode_and_misalignment_diagnostics() -> Result<(), String> {
    let desc = CafAudioDescription::new_linear_pcm(
        44_100.0,
        2,
        16,
        CafLinearPcmFlags {
            is_float: false,
            is_little_endian: true,
        },
    )
    .map_err(|e| e.to_string())?;
    let misaligned_payload = vec![0x22u8; 10];
    let caf_bytes = encode_caf_container(&desc, 1, &misaligned_payload, true, None)
        .map_err(|e| e.to_string())?;

    let parsed = parse_caf_container(&caf_bytes).map_err(|e| e.to_string())?;
    assert_eq!(
        parsed.data_info.length_mode,
        CafDataLengthMode::UndeterminedStreaming
    );
    assert_eq!(parsed.data_info.resolved_audio_bytes, 10);
    assert_eq!(parsed.data_info.audio_data_offset, 68);

    let audit_4 = parsed.audit_alignment(4).map_err(|e| e.to_string())?;
    assert!(audit_4.is_offset_aligned);
    assert!(!audit_4.is_packet_aligned);
    assert_eq!(audit_4.packet_remainder, 2);
    assert_eq!(audit_4.total_packets, None);

    assert!(matches!(
        parsed.verify_strict_alignment(4),
        Err(CafSpecError::AudioLengthPacketMisaligned {
            audio_bytes: 10,
            bytes_per_packet: 4,
            remainder: 2
        })
    ));
    assert!(matches!(
        parsed.verify_strict_alignment(16),
        Err(CafSpecError::DataPayloadUnaligned {
            audio_offset: 68,
            alignment: 16,
            remainder: 4
        })
    ));
    assert!(matches!(
        parsed.audit_alignment(3),
        Err(CafSpecError::InvalidAlignmentBoundary { alignment: 3 })
    ));
    Ok(())
}

#[test]
fn container_traversal_rejects_structural_violations() -> Result<(), String> {
    let mut only_header = Vec::from(CafFileHeader::v1().encode().map_err(|e| e.to_string())?);
    assert!(matches!(
        parse_caf_container(&only_header),
        Err(CafSpecError::MissingDescChunk)
    ));

    let free_first = encode_free_chunk(8).map_err(|e| e.to_string())?;
    only_header.extend_from_slice(&free_first);
    assert!(matches!(
        parse_caf_container(&only_header),
        Err(CafSpecError::FirstChunkNotDesc {
            found: [b'f', b'r', b'e', b'e']
        })
    ));

    let desc = CafAudioDescription::new_linear_pcm(
        48_000.0,
        1,
        16,
        CafLinearPcmFlags {
            is_float: false,
            is_little_endian: false,
        },
    )
    .map_err(|e| e.to_string())?;
    let mut dup_desc = Vec::from(CafFileHeader::v1().encode().map_err(|e| e.to_string())?);
    let desc_chunk = desc.encode_chunk().map_err(|e| e.to_string())?;
    dup_desc.extend_from_slice(&desc_chunk);
    dup_desc.extend_from_slice(&desc_chunk);
    assert!(matches!(
        parse_caf_container(&dup_desc),
        Err(CafSpecError::DuplicateChunk {
            chunk_type: [b'd', b'e', b's', b'c']
        })
    ));

    let mut truncated_data =
        encode_caf_container(&desc, 0, &[1, 2, 3, 4], false, None).map_err(|e| e.to_string())?;
    truncated_data.pop();
    assert!(matches!(
        iterate_caf_chunks(&truncated_data),
        Err(CafSpecError::ChunkPayloadOutOfBounds {
            chunk_type: [b'd', b'a', b't', b'a'],
            ..
        })
    ));

    assert_eq!(
        compute_free_chunk_payload_for_alignment(52, 4).map_err(|e| e.to_string())?,
        None
    );
    assert_eq!(
        compute_free_chunk_payload_for_alignment(52, 4096).map_err(|e| e.to_string())?,
        Some(4016)
    );
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let sample_errors = [
        CafSpecError::MissingDescChunk,
        CafSpecError::MissingDataChunk,
        CafSpecError::EmptyFormatId,
        CafSpecError::InvalidFileMagic { found: *b"RIFF" },
        CafSpecError::UnsupportedFileVersion { version: 2 },
        CafSpecError::NonZeroFileFlags { flags: 1 },
        CafSpecError::InvalidAlignmentBoundary { alignment: 6 },
    ];
    for err in sample_errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}
