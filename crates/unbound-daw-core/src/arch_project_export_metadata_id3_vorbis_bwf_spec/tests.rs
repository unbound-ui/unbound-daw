use super::*;

fn sample_full_project_metadata() -> CanonicalProjectMetadata {
    let mut custom_fields = BTreeMap::new();
    custom_fields.insert(
        "DAW_SESSION_ID".to_string(),
        vec!["UBD-2027-0102-A".to_string()],
    );
    custom_fields.insert(
        "STEM_GROUP".to_string(),
        vec!["Master".to_string(), "Print".to_string()],
    );

    CanonicalProjectMetadata {
        title: Some("Midnight Skyline".to_string()),
        subtitle: Some("Master Mix".to_string()),
        album: Some("Neon Horizons".to_string()),
        album_artist: Some("Unbound Collective".to_string()),
        artists: vec!["Lin Yue".to_string(), "Chen Kai".to_string()],
        composers: vec!["Lin Yue".to_string()],
        conductors: vec!["Zhao Ming".to_string()],
        lyricists: vec!["Su Qing".to_string()],
        producers: vec!["Han Yu".to_string()],
        engineers: vec!["Zhou Lin".to_string()],
        genres: vec!["Electronic".to_string(), "Synthwave".to_string()],
        track_number: Some(3),
        track_total: Some(12),
        disc_number: Some(1),
        disc_total: Some(2),
        release_date: Some(MetadataDate::new_ymdhms(2027, 1, 2, 14, 30, 45)),
        bpm_hundredths: Some(12450),
        initial_key: Some("F#m".to_string()),
        isrc: Some("CN-A12-27-00042".to_string()),
        upc_ean: Some("036000291452".to_string()),
        copyright: Some("2027 Unbound Studio".to_string()),
        publisher: Some("Unbound Records".to_string()),
        encoder: Some("Unbound-DAW 1.0".to_string()),
        comment: Some("Broadcast and streaming master".to_string()),
        language_iso639_2: Some("zho".to_string()),
        broadcast: Some(BroadcastTechnicalMetadata {
            originator: "Unbound Mastering Lab".to_string(),
            originator_reference: "UBDAW202701020000000000000000042".to_string(),
            time_reference_samples: 48_000 * 3600,
            sample_rate_hz: 48_000,
            bwf_version: 2,
            umid_hex: Some(
                "060A2B340101010501010D4313000000123456789ABCDEF00011223344556677".to_string(),
            ),
            loudness: Some(LoudnessMetadata {
                integrated_lufs_centi: -1400,
                loudness_range_lu_centi: 650,
                max_true_peak_dbtp_centi: -100,
                max_momentary_lufs_centi: -1050,
                max_short_term_lufs_centi: -1180,
            }),
            coding_history: vec![CodingHistoryEntry {
                algorithm: "PCM".to_string(),
                sample_rate_hz: 48_000,
                bit_rate_kbps: None,
                word_length_bits: 24,
                channel_mode: "stereo".to_string(),
                free_text: "Unbound-DAW Export".to_string(),
            }],
            cue_markers: vec![
                CueMarkerMetadata {
                    marker_id: 1,
                    sample_offset: 0,
                    label: "Intro".to_string(),
                    note: Some("Start of song".to_string()),
                },
                CueMarkerMetadata {
                    marker_id: 2,
                    sample_offset: 48_000 * 32,
                    label: "Chorus".to_string(),
                    note: None,
                },
            ],
        }),
        replay_gain: Some(ReplayGainMetadata {
            track_gain_centi_db: -642,
            track_peak_micro: 981_234,
            album_gain_centi_db: Some(-580),
            album_peak_micro: Some(995_000),
        }),
        artworks: vec![ArtworkDescriptor {
            mime_type: "image/jpeg".to_string(),
            role: PictureRole::FrontCover,
            description: "Front Cover".to_string(),
            width_px: 3000,
            height_px: 3000,
            byte_size: 245_000,
            sha256_prefix_hex: "a1b2c3d4e5f60708".to_string(),
        }],
        custom_fields,
    }
}

#[test]
fn test_mapping_matrix_completeness_and_determinism() {
    let matrix = build_mapping_matrix();
    assert_eq!(
        matrix.len(),
        CanonicalField::all().len() * MetadataTargetFormat::all().len()
    );

    let title_v24 = matrix.get(&(CanonicalField::Title, MetadataTargetFormat::Id3v24));
    assert!(title_v24.is_some());
    if let Some(rule) = title_v24 {
        assert_eq!(rule.primary_key, "TIT2");
        assert_eq!(rule.container, MetadataContainerKind::Id3TextFrame);
    }

    let artist_vorbis = matrix.get(&(CanonicalField::Artists, MetadataTargetFormat::VorbisComment));
    assert!(artist_vorbis.is_some());
    if let Some(rule) = artist_vorbis {
        assert_eq!(rule.primary_key, "ARTIST");
        assert_eq!(rule.multi_value, MultiValueJoinStrategy::RepeatedEntries);
    }

    let loudness_bwf = matrix.get(&(CanonicalField::Loudness, MetadataTargetFormat::BwfWav));
    assert!(loudness_bwf.is_some());
    if let Some(rule) = loudness_bwf {
        assert_eq!(rule.primary_key, "bext.LoudnessValue");
        assert_eq!(rule.secondary_keys.len(), 4);
    }
}

#[test]
fn test_synchsafe_u28_roundtrip_and_error_guards() -> Result<(), MetadataMappingError> {
    for value in [0u32, 1, 127, 128, 16_384, 1_048_575, 0x0FFF_FFFF] {
        let encoded = encode_synchsafe_u28(value)?;
        assert!(encoded.iter().all(|b| *b < 0x80));
        let decoded = decode_synchsafe_u28(encoded)?;
        assert_eq!(decoded, value);
    }

    let overflow_err = encode_synchsafe_u28(0x1000_0000);
    assert!(overflow_err.is_err());
    if let Err(err) = overflow_err {
        assert!(err.message_zh().contains("同步安全整数"));
    }

    let invalid_bytes_err = decode_synchsafe_u28([0x80, 0x00, 0x00, 0x01]);
    assert!(invalid_bytes_err.is_err());
    if let Err(err) = invalid_bytes_err {
        assert!(err.message_zh().contains("最高位必须为 0"));
    }
    Ok(())
}

#[test]
fn test_isrc_upc_date_key_and_umid_validation() -> Result<(), MetadataMappingError> {
    assert_eq!(
        normalize_and_validate_isrc("cn-a12-27-00042")?,
        "CNA122700042"
    );
    assert!(normalize_and_validate_isrc("12-A12-27-00042").is_err());
    assert!(normalize_and_validate_isrc("CNA1227").is_err());

    assert_eq!(validate_upc_ean("036000-291452")?, "036000291452");
    assert_eq!(validate_upc_ean("4006381333931")?, "4006381333931");
    assert!(validate_upc_ean("036000291453").is_err());

    assert!(MetadataDate::new_ymd(2024, 2, 29).validate().is_ok());
    assert!(MetadataDate::new_ymd(2025, 2, 29).validate().is_err());
    assert!(
        MetadataDate::new_ymdhms(2027, 1, 2, 24, 0, 0)
            .validate()
            .is_err()
    );

    assert_eq!(validate_initial_key("F#m")?, "F#m");
    assert_eq!(validate_initial_key("Bb")?, "Bb");
    assert!(validate_initial_key("Hm").is_err());

    let umid = parse_umid_hex_to_64_bytes(
        "060A2B340101010501010D4313000000123456789ABCDEF00011223344556677",
    )?;
    assert_eq!(umid[0], 0x06);
    assert_eq!(umid[31], 0x77);
    assert_eq!(umid[32], 0x00);
    assert!(parse_umid_hex_to_64_bytes("060A2B").is_err());
    Ok(())
}

#[test]
fn test_id3v23_vs_id3v24_compilation_and_roundtrip() -> Result<(), MetadataMappingError> {
    let meta = sample_full_project_metadata();

    let v24_cfg = ExportMappingConfig::streaming_master_id3v24();
    let v24_art = compile_metadata_for_format(&meta, &v24_cfg)?;
    let CompiledMetadataArtifact::Id3(v24_tag) = v24_art else {
        return Err(MetadataMappingError::InvalidDate {
            reason: "预期返回 ID3v2.4 编译产物".to_string(),
        });
    };
    assert_eq!(v24_tag.version_major, 4);
    assert!(v24_tag.frames.iter().any(|f| f.frame_id == "TDRC"));
    assert!(!v24_tag.frames.iter().any(|f| f.frame_id == "TYER"));
    assert_eq!(
        decode_synchsafe_u28(v24_tag.synchsafe_size_header)?,
        v24_tag.total_body_bytes
    );

    let v24_roundtrip = reconstruct_canonical_from_id3(&v24_tag)?;
    assert_eq!(v24_roundtrip.title.as_deref(), Some("Midnight Skyline"));
    assert_eq!(v24_roundtrip.artists, vec!["Lin Yue", "Chen Kai"]);
    assert_eq!(v24_roundtrip.track_number, Some(3));
    assert_eq!(v24_roundtrip.track_total, Some(12));
    assert_eq!(v24_roundtrip.isrc.as_deref(), Some("CNA122700042"));

    let v23_cfg = ExportMappingConfig::legacy_compat_id3v23();
    let v23_art = compile_metadata_for_format(&meta, &v23_cfg)?;
    let CompiledMetadataArtifact::Id3(v23_tag) = v23_art else {
        return Err(MetadataMappingError::InvalidDate {
            reason: "预期返回 ID3v2.3 编译产物".to_string(),
        });
    };
    assert_eq!(v23_tag.version_major, 3);
    assert!(
        v23_tag
            .frames
            .iter()
            .any(|f| f.frame_id == "TYER" && f.values == vec!["2027"])
    );
    assert!(
        v23_tag
            .frames
            .iter()
            .any(|f| f.frame_id == "TDAT" && f.values == vec!["0201"])
    );
    assert!(
        v23_tag
            .frames
            .iter()
            .any(|f| f.frame_id == "TIME" && f.values == vec!["1430"])
    );
    assert!(
        v23_tag
            .frames
            .iter()
            .any(|f| f.frame_id == "TPE1" && f.values == vec!["Lin Yue/Chen Kai"])
    );

    let v23_roundtrip = reconstruct_canonical_from_id3(&v23_tag)?;
    assert_eq!(v23_roundtrip.artists, vec!["Lin Yue", "Chen Kai"]);
    assert_eq!(
        v23_roundtrip.release_date,
        Some(MetadataDate {
            year: 2027,
            month: Some(1),
            day: Some(2),
            hour: Some(14),
            minute: Some(30),
            second: None,
        })
    );
    Ok(())
}

#[test]
fn test_vorbis_comment_repeated_keys_and_lossless_roundtrip() -> Result<(), MetadataMappingError> {
    let meta = sample_full_project_metadata();
    let cfg = ExportMappingConfig::archival_flac_vorbis();
    let artifact = compile_metadata_for_format(&meta, &cfg)?;
    let CompiledMetadataArtifact::Vorbis(block) = artifact else {
        return Err(MetadataMappingError::InvalidDate {
            reason: "预期返回 Vorbis Comment 编译产物".to_string(),
        });
    };

    let artist_entries: Vec<&str> = block
        .entries
        .iter()
        .filter(|e| e.key == "ARTIST")
        .map(|e| e.value.as_str())
        .collect();
    assert_eq!(artist_entries, vec!["Lin Yue", "Chen Kai"]);
    assert!(
        block
            .entries
            .iter()
            .any(|e| e.key == "BPM" && e.value == "124.50")
    );
    assert!(
        block
            .entries
            .iter()
            .any(|e| e.key == "REPLAYGAIN_TRACK_GAIN" && e.value == "-6.42 dB")
    );
    assert_eq!(block.pictures.len(), 1);
    assert!(block.comment_block_bytes > 100);

    let restored = reconstruct_canonical_from_vorbis(&block)?;
    assert_eq!(restored.title, meta.title);
    assert_eq!(restored.artists, meta.artists);
    assert_eq!(restored.genres, meta.genres);
    assert_eq!(restored.bpm_hundredths, meta.bpm_hundredths);
    assert_eq!(restored.release_date, meta.release_date);
    assert_eq!(restored.replay_gain, meta.replay_gain);
    assert_eq!(restored.isrc.as_deref(), Some("CNA122700042"));
    assert_eq!(restored.upc_ean.as_deref(), Some("036000291452"));
    Ok(())
}

#[test]
fn test_bwf_wav_bext_loudness_riff_info_and_truncation() -> Result<(), MetadataMappingError> {
    let mut meta = sample_full_project_metadata();
    let long_title = "A".repeat(300);
    meta.title = Some(long_title);

    let cfg = ExportMappingConfig::broadcast_ebu_r128_bwf();
    let artifact = compile_metadata_for_format(&meta, &cfg)?;
    let CompiledMetadataArtifact::Bwf(pkg) = artifact else {
        return Err(MetadataMappingError::InvalidDate {
            reason: "预期返回 BWF 编译产物".to_string(),
        });
    };

    assert_eq!(pkg.bext.description.len(), 256);
    assert_eq!(pkg.bext.origination_date, "2027-01-02");
    assert_eq!(pkg.bext.origination_time, "14:30:45");
    assert_eq!(pkg.bext.version, 2);
    assert_eq!(pkg.bext.loudness_value, -1400);
    assert_eq!(pkg.bext.loudness_range, 650);
    assert_eq!(pkg.bext.max_true_peak_level, -100);
    assert_eq!(pkg.bext.coding_history_lines.len(), 1);
    assert_eq!(
        pkg.bext.coding_history_lines[0],
        "A=PCM,F=48000,W=24,M=stereo,T=Unbound-DAW Export"
    );
    assert!(pkg.bext.total_chunk_bytes > 602);
    assert_eq!(
        pkg.riff_info.get("ISRC").map(|s| s.as_str()),
        Some("CNA122700042")
    );
    assert_eq!(
        pkg.ixml_fields.get("BPM").map(|s| s.as_str()),
        Some("124.50")
    );
    assert_eq!(pkg.cue_markers.len(), 2);

    assert!(pkg.diagnostics.iter().any(|d| {
        d.field == CanonicalField::Title && d.disposition == FieldDisposition::Truncated
    }));

    let restored = reconstruct_canonical_from_bwf(&pkg)?;
    assert_eq!(restored.isrc.as_deref(), Some("CNA122700042"));
    assert_eq!(restored.track_number, Some(3));
    Ok(())
}

#[test]
fn test_strict_reject_policy_for_bwf_overflow_and_non_ascii() {
    let mut meta = sample_full_project_metadata();
    meta.title = Some("中文标题测试".to_string());

    let mut strict_cfg = ExportMappingConfig::broadcast_ebu_r128_bwf();
    strict_cfg.overflow_policy = OverflowPolicy::StrictReject;
    let non_ascii_err = compile_metadata_for_format(&meta, &strict_cfg);
    assert!(non_ascii_err.is_err());
    if let Err(err) = non_ascii_err {
        assert!(err.message_zh().contains("纯 ASCII"));
    }

    meta.title = Some("B".repeat(260));
    let overflow_err = compile_metadata_for_format(&meta, &strict_cfg);
    assert!(overflow_err.is_err());
    if let Err(err) = overflow_err {
        assert!(err.message_zh().contains("字节长度超限"));
    }
}

#[test]
fn test_config_encoding_compatibility_and_duplicate_cue_rejection() {
    let mut bad_v23 = ExportMappingConfig::legacy_compat_id3v23();
    bad_v23.text_encoding = TextEncodingMode::Utf8;
    assert!(bad_v23.validate().is_err());

    let mut bad_vorbis = ExportMappingConfig::archival_flac_vorbis();
    bad_vorbis.text_encoding = TextEncodingMode::Utf16Bom;
    assert!(bad_vorbis.validate().is_err());

    let mut meta = sample_full_project_metadata();
    if let Some(bwf) = &mut meta.broadcast {
        bwf.cue_markers.push(CueMarkerMetadata {
            marker_id: 1,
            sample_offset: 96_000,
            label: "Duplicate".to_string(),
            note: None,
        });
    }
    let dup_err = validate_canonical_metadata(&meta);
    assert!(dup_err.is_err());
    if let Err(err) = dup_err {
        assert!(err.message_zh().contains("重复"));
    }
}

#[test]
fn test_multi_format_bundle_fidelity_and_diff_report() -> Result<(), MetadataMappingError> {
    let meta = sample_full_project_metadata();
    let configs = [
        ExportMappingConfig::streaming_master_id3v24(),
        ExportMappingConfig::legacy_compat_id3v23(),
        ExportMappingConfig::archival_flac_vorbis(),
        ExportMappingConfig::broadcast_ebu_r128_bwf(),
    ];

    let bundle_a = compile_multi_format_bundle(&meta, &configs)?;
    let bundle_b = compile_multi_format_bundle(&meta, &configs)?;
    assert_eq!(
        bundle_a.bundle_checksum_fnv1a64,
        bundle_b.bundle_checksum_fnv1a64
    );
    assert_eq!(bundle_a.artifacts.len(), 4);

    let vorbis_summary = bundle_a.summaries.get(&MetadataTargetFormat::VorbisComment);
    let bwf_summary = bundle_a.summaries.get(&MetadataTargetFormat::BwfWav);
    assert!(vorbis_summary.is_some());
    assert!(bwf_summary.is_some());
    if let (Some(vs), Some(bs)) = (vorbis_summary, bwf_summary) {
        assert!(vs.fidelity_bps > bs.fidelity_bps);
        assert!(bs.dropped_count >= 2);
    }

    let mut updated_meta = meta.clone();
    updated_meta.title = Some("Midnight Skyline (Extended)".to_string());
    updated_meta.custom_fields.insert(
        "MASTERING_HOUSE".to_string(),
        vec!["Unbound Lab".to_string()],
    );
    let vorbis_before =
        compile_metadata_for_format(&meta, &ExportMappingConfig::archival_flac_vorbis())?;
    let vorbis_after =
        compile_metadata_for_format(&updated_meta, &ExportMappingConfig::archival_flac_vorbis())?;
    let diff = diff_compiled_artifacts(&vorbis_before, &vorbis_after)?;
    assert!(diff.added_keys.contains("MASTERING_HOUSE"));
    assert!(diff.changed_keys.contains_key("TITLE"));
    assert!(diff.removed_keys.is_empty());
    Ok(())
}
