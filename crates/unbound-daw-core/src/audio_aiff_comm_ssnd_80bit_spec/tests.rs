use super::{
    AiffChunkKind, AiffCommChunk, AiffCompressionKind, AiffFormType, AiffSpecError,
    AiffSsndChunkHeader, Extended80, aifc_default_timestamp, audit_aiff_container,
    build_aiff_container, standard_sample_rates,
};

#[test]
fn extended80_standard_sample_rates_roundtrip() {
    for rate in standard_sample_rates() {
        let enc = Extended80::encode_sample_rate(rate);
        assert!(enc.is_ok(), "encode failed for {rate}");
        if let Ok(ext) = enc {
            let dec = ext.decode_sample_rate();
            assert_eq!(dec, Ok(rate), "roundtrip mismatch for {rate}");
        }
    }

    let known_44100 = [0x40, 0x0E, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let ext_44100 = Extended80::from_be_bytes(known_44100);
    assert_eq!(ext_44100.decode_sample_rate(), Ok(44_100.0));
    assert_eq!(
        Extended80::encode_sample_rate(44_100.0).map(Extended80::to_be_bytes),
        Ok(known_44100)
    );

    let known_48000 = [0x40, 0x0E, 0xBB, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let ext_48000 = Extended80::from_be_bytes(known_48000);
    assert_eq!(ext_48000.decode_sample_rate(), Ok(48_000.0));
    assert_eq!(
        Extended80::encode_sample_rate(48_000.0).map(Extended80::to_be_bytes),
        Ok(known_48000)
    );
}

#[test]
fn extended80_rejects_special_and_invalid_encodings() {
    let inf_bytes = [0x7F, 0xFF, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let nan_bytes = [0x7F, 0xFF, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let bad_norm = [0x40, 0x0E, 0x2C, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];

    assert!(matches!(
        Extended80::from_be_bytes(inf_bytes).decode_f64(),
        Err(AiffSpecError::InvalidExtendedFloat(_))
    ));
    assert!(matches!(
        Extended80::from_be_bytes(nan_bytes).decode_f64(),
        Err(AiffSpecError::InvalidExtendedFloat(_))
    ));
    assert!(matches!(
        Extended80::from_be_bytes(bad_norm).decode_f64(),
        Err(AiffSpecError::InvalidExtendedFloat(_))
    ));
    assert!(matches!(
        Extended80::encode_sample_rate(0.0),
        Err(AiffSpecError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        Extended80::encode_sample_rate(f64::NAN),
        Err(AiffSpecError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        Extended80::encode_sample_rate(900_000.0),
        Err(AiffSpecError::InvalidSampleRate(_))
    ));
}

#[test]
fn aiff_container_roundtrip_and_audit() {
    let comm_res = AiffCommChunk::new_aiff(2, 4, 24, 48_000.0);
    assert!(comm_res.is_ok());
    let Ok(comm) = comm_res else {
        return;
    };
    let ssnd_header = AiffSsndChunkHeader {
        offset: 0,
        block_size: 0,
    };
    let audio_data = vec![0x11u8; 24];

    let built = build_aiff_container(AiffFormType::Aiff, &comm, &ssnd_header, &audio_data);
    assert!(built.is_ok());
    let Ok(bytes) = built else {
        return;
    };

    let audit_res = audit_aiff_container(&bytes);
    assert!(audit_res.is_ok());
    let Ok(audit) = audit_res else {
        return;
    };

    assert_eq!(audit.form_header.form_type, AiffFormType::Aiff);
    assert_eq!(audit.comm.num_channels, 2);
    assert_eq!(audit.comm.num_sample_frames, 4);
    assert_eq!(audit.comm.sample_size_bits, 24);
    assert_eq!(audit.comm.sample_rate_hz, 48_000.0);
    assert_eq!(audit.comm.bytes_per_sample(), 3);
    assert_eq!(audit.comm.frame_align_bytes(), Ok(6));
    assert_eq!(audit.comm.expected_pcm_bytes(), Ok(24));
    assert_eq!(audit.ssnd_audio_len, 24);
    assert_eq!(audit.chunks.len(), 2);
    assert_eq!(audit.chunks[0].header.kind(), AiffChunkKind::Comm);
    assert_eq!(audit.chunks[1].header.kind(), AiffChunkKind::Ssnd);
    assert!(!audit.has_fver);
    assert_eq!(audit.fver_timestamp, None);
    assert_ne!(audit.digest_fnv1a64, 0);
}

#[test]
fn aifc_container_with_fver_and_compression_roundtrip() {
    let comm_res = AiffCommChunk::new_aifc(
        2,
        8,
        32,
        96_000.0,
        AiffCompressionKind::Float32,
        Some("IEEE 32-bit float".to_string()),
    );
    assert!(comm_res.is_ok());
    let Ok(comm) = comm_res else {
        return;
    };
    let ssnd_header = AiffSsndChunkHeader {
        offset: 4,
        block_size: 4096,
    };
    let audio_data = vec![0x00u8; 64];

    let built = build_aiff_container(AiffFormType::Aifc, &comm, &ssnd_header, &audio_data);
    assert!(built.is_ok());
    let Ok(bytes) = built else {
        return;
    };

    let audit_res = audit_aiff_container(&bytes);
    assert!(audit_res.is_ok());
    let Ok(audit) = audit_res else {
        return;
    };

    assert_eq!(audit.form_header.form_type, AiffFormType::Aifc);
    assert!(audit.has_fver);
    assert_eq!(audit.fver_timestamp, Some(aifc_default_timestamp()));
    assert_eq!(audit.comm.compression, Some(AiffCompressionKind::Float32));
    assert_eq!(
        audit.comm.compression_name.as_deref(),
        Some("IEEE 32-bit float")
    );
    assert_eq!(audit.ssnd_header.offset, 4);
    assert_eq!(audit.ssnd_header.block_size, 4096);
    assert_eq!(audit.ssnd_audio_len, 64);
    assert_eq!(audit.chunks.len(), 3);
}

#[test]
fn odd_length_ssnd_payload_is_even_padded() {
    let comm_res = AiffCommChunk::new_aiff(1, 3, 8, 22_050.0);
    assert!(comm_res.is_ok());
    let Ok(comm) = comm_res else {
        return;
    };
    let ssnd_header = AiffSsndChunkHeader {
        offset: 0,
        block_size: 0,
    };
    let audio_data = vec![1u8, 2u8, 3u8];

    let built = build_aiff_container(AiffFormType::Aiff, &comm, &ssnd_header, &audio_data);
    assert!(built.is_ok());
    let Ok(mut bytes) = built else {
        return;
    };
    assert_eq!(bytes.len() % 2, 0);
    assert!(audit_aiff_container(&bytes).is_ok());

    let last_idx = bytes.len() - 1;
    bytes[last_idx] = 0x7F;
    assert!(matches!(
        audit_aiff_container(&bytes),
        Err(AiffSpecError::NonZeroPadByte(_))
    ));
}

#[test]
fn audit_detects_missing_and_invalid_chunks() {
    let empty: [u8; 4] = [0; 4];
    assert!(matches!(
        audit_aiff_container(&empty),
        Err(AiffSpecError::BufferTooShort { .. })
    ));

    let bad_magic = b"RIFF\x00\x00\x00\x04WAVE";
    assert!(matches!(
        audit_aiff_container(bad_magic),
        Err(AiffSpecError::InvalidFormMagic(_))
    ));

    let bad_form = b"FORM\x00\x00\x00\x04WAVE";
    assert!(matches!(
        audit_aiff_container(bad_form),
        Err(AiffSpecError::UnsupportedFormType(_))
    ));

    let only_form = b"FORM\x00\x00\x00\x04AIFF";
    assert!(matches!(
        audit_aiff_container(only_form),
        Err(AiffSpecError::MissingCommChunk)
    ));
}

#[test]
fn comm_and_error_messages_are_simplified_chinese() {
    let err_ch = AiffCommChunk::new_aiff(0, 10, 16, 44_100.0);
    assert!(matches!(err_ch, Err(AiffSpecError::InvalidChannels(0))));
    if let Err(e) = err_ch {
        assert!(e.message_zh().contains("声道数"));
        assert!(!e.to_string().is_empty());
    }

    let err_bits = AiffCommChunk::new_aiff(2, 10, 0, 44_100.0);
    assert!(matches!(err_bits, Err(AiffSpecError::InvalidBitDepth(0))));
    if let Err(e) = err_bits {
        assert!(e.message_zh().contains("采样位深"));
    }

    assert!(AiffFormType::Aiff.label_zh().contains("AIFF"));
    assert!(AiffFormType::Aifc.label_zh().contains("AIFF-C"));
    assert!(AiffCompressionKind::NonePcm.label_zh().contains("PCM"));
    assert!(AiffChunkKind::Comm.label_zh().contains("COMM"));
    assert!(AiffChunkKind::Ssnd.label_zh().contains("SSND"));
}
