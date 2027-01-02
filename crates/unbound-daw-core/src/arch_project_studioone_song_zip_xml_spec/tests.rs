use super::*;

fn sample_valid_archive() -> StudioOneSongArchive {
    StudioOneSongArchive {
        entries: vec![
            StudioOneZipEntry {
                path: "metainfo.xml".to_string(),
                compression: StudioOneZipCompression::Stored,
                compressed_bytes: 256,
                uncompressed_bytes: 256,
                crc32: 0x1122_3344,
            },
            StudioOneZipEntry {
                path: "Song/song.xml".to_string(),
                compression: StudioOneZipCompression::Deflated,
                compressed_bytes: 1_024,
                uncompressed_bytes: 4_096,
                crc32: 0x5566_7788,
            },
            StudioOneZipEntry {
                path: "Media/vocals_lead.wav".to_string(),
                compression: StudioOneZipCompression::Stored,
                compressed_bytes: 240_000,
                uncompressed_bytes: 240_000,
                crc32: 0xAABB_CCDD,
            },
            StudioOneZipEntry {
                path: "Media/peaks/vocals_lead.peak".to_string(),
                compression: StudioOneZipCompression::Deflated,
                compressed_bytes: 512,
                uncompressed_bytes: 2_048,
                crc32: 0x1234_5678,
            },
        ],
        song: StudioOneSongXml {
            xml_version: "1.0".to_string(),
            song_title: "测试工程".to_string(),
            sample_rate_hz: 48_000,
            tempo_bpm: 120.0,
            tracks: vec![
                StudioOneTrackRef {
                    id: "trk_folder_1".to_string(),
                    name: "人声组".to_string(),
                    kind: StudioOneTrackKind::Folder,
                    parent_folder_id: None,
                    output_target_id: None,
                    muted: false,
                    solo: false,
                },
                StudioOneTrackRef {
                    id: "trk_bus_main".to_string(),
                    name: "主总线".to_string(),
                    kind: StudioOneTrackKind::Bus,
                    parent_folder_id: None,
                    output_target_id: None,
                    muted: false,
                    solo: false,
                },
                StudioOneTrackRef {
                    id: "trk_fx_reverb".to_string(),
                    name: "混响通道".to_string(),
                    kind: StudioOneTrackKind::FxChannel,
                    parent_folder_id: None,
                    output_target_id: Some("trk_bus_main".to_string()),
                    muted: false,
                    solo: false,
                },
                StudioOneTrackRef {
                    id: "trk_vocal_1".to_string(),
                    name: "主唱".to_string(),
                    kind: StudioOneTrackKind::Audio,
                    parent_folder_id: Some("trk_folder_1".to_string()),
                    output_target_id: Some("trk_bus_main".to_string()),
                    muted: false,
                    solo: false,
                },
            ],
            sends: vec![StudioOneSendRef {
                source_track_id: "trk_vocal_1".to_string(),
                target_bus_id: "trk_fx_reverb".to_string(),
                gain_db: -6.0,
                pre_fader: false,
            }],
            clips: vec![StudioOneClipRef {
                id: "clip_1".to_string(),
                track_id: "trk_vocal_1".to_string(),
                media_id: Some("med_1".to_string()),
                start_samples: 0,
                length_samples: 96_000,
                offset_samples: 0,
            }],
            media_pool: vec![StudioOneMediaPoolItem {
                id: "med_1".to_string(),
                relative_path: "Media/vocals_lead.wav".to_string(),
                format: StudioOneMediaFormat::Wav,
                sample_rate_hz: 48_000,
                channels: 1,
                byte_len: 240_000,
            }],
        },
    }
}

#[test]
fn valid_song_archive_passes_strict_validation() {
    let archive = sample_valid_archive();
    let result = validate_studioone_archive_strict(&archive);
    assert!(result.is_ok());
    let report = match result {
        Ok(report) => report,
        Err(_) => return,
    };
    assert!(report.valid);
    assert_eq!(report.total_entries, 4);
    assert!(report.issues.is_empty());
    assert!(
        report
            .resolved_media_paths
            .contains("Media/vocals_lead.wav")
    );
    assert!(report.orphan_media_paths.is_empty());
    assert_eq!(
        report
            .entry_kind_counts
            .get(&StudioOneEntryKind::MediaCache),
        Some(&1)
    );
}

#[test]
fn rejects_missing_manifest_and_song_xml() {
    let mut archive = sample_valid_archive();
    archive
        .entries
        .retain(|entry| entry.path != "metainfo.xml" && entry.path != "Song/song.xml");
    let report = validate_studioone_archive(&archive, &default_limits());
    assert!(!report.valid);
    let codes: BTreeSet<StudioOneValidationCode> =
        report.issues.iter().map(|issue| issue.code).collect();
    assert!(codes.contains(&StudioOneValidationCode::MissingManifest));
    assert!(codes.contains(&StudioOneValidationCode::MissingSongXml));
}

#[test]
fn rejects_path_traversal_and_absolute_paths() {
    assert_eq!(
        validate_archive_entry_path("../secret.xml", 512)
            .err()
            .map(|e| e.code),
        Some(StudioOneValidationCode::PathTraversalDetected)
    );
    assert_eq!(
        validate_archive_entry_path("/etc/passwd", 512)
            .err()
            .map(|e| e.code),
        Some(StudioOneValidationCode::AbsolutePathForbidden)
    );
    assert_eq!(
        validate_archive_entry_path("C:/Audio/kick.wav", 512)
            .err()
            .map(|e| e.code),
        Some(StudioOneValidationCode::AbsolutePathForbidden)
    );
    assert_eq!(
        validate_archive_entry_path("Media\\kick.wav", 512)
            .err()
            .map(|e| e.code),
        Some(StudioOneValidationCode::BackslashSeparatorForbidden)
    );
}

#[test]
fn detects_compression_ratio_bomb_and_unsupported_method() {
    let mut archive = sample_valid_archive();
    archive.entries.push(StudioOneZipEntry {
        path: "Media/bomb.wav".to_string(),
        compression: StudioOneZipCompression::Deflated,
        compressed_bytes: 100,
        uncompressed_bytes: 500_000,
        crc32: 0,
    });
    archive.entries.push(StudioOneZipEntry {
        path: "Other/weird.bin".to_string(),
        compression: StudioOneZipCompression::Unsupported(99),
        compressed_bytes: 128,
        uncompressed_bytes: 128,
        crc32: 0,
    });
    let report = validate_studioone_archive(&archive, &default_limits());
    assert!(!report.valid);
    let codes: BTreeSet<StudioOneValidationCode> =
        report.issues.iter().map(|issue| issue.code).collect();
    assert!(codes.contains(&StudioOneValidationCode::CompressionRatioExceeded));
    assert!(codes.contains(&StudioOneValidationCode::UnsupportedCompression));
}

#[test]
fn detects_folder_cycle_and_missing_track_refs() {
    let mut archive = sample_valid_archive();
    archive.song.tracks.push(StudioOneTrackRef {
        id: "trk_folder_a".to_string(),
        name: "组A".to_string(),
        kind: StudioOneTrackKind::Folder,
        parent_folder_id: Some("trk_folder_b".to_string()),
        output_target_id: None,
        muted: false,
        solo: false,
    });
    archive.song.tracks.push(StudioOneTrackRef {
        id: "trk_folder_b".to_string(),
        name: "组B".to_string(),
        kind: StudioOneTrackKind::Folder,
        parent_folder_id: Some("trk_folder_a".to_string()),
        output_target_id: Some("trk_missing_out".to_string()),
        muted: false,
        solo: false,
    });
    archive.song.clips.push(StudioOneClipRef {
        id: "clip_bad".to_string(),
        track_id: "trk_nonexistent".to_string(),
        media_id: Some("med_missing".to_string()),
        start_samples: 0,
        length_samples: 0,
        offset_samples: 0,
    });
    let report = validate_studioone_archive(&archive, &default_limits());
    assert!(!report.valid);
    let codes: BTreeSet<StudioOneValidationCode> =
        report.issues.iter().map(|issue| issue.code).collect();
    assert!(codes.contains(&StudioOneValidationCode::FolderCycleDetected));
    assert!(codes.contains(&StudioOneValidationCode::MissingOutputTarget));
    assert!(codes.contains(&StudioOneValidationCode::MissingClipTrackRef));
    assert!(codes.contains(&StudioOneValidationCode::MissingMediaClipRef));
    assert!(codes.contains(&StudioOneValidationCode::InvalidClipTimeRange));
}

#[test]
fn validates_media_pool_paths_and_orphan_detection() {
    assert_eq!(
        normalize_media_relative_path("./Media/drums/snare.flac")
            .ok()
            .as_deref(),
        Some("Media/drums/snare.flac")
    );
    assert_eq!(
        normalize_media_relative_path("Audio/snare.wav")
            .err()
            .map(|e| e.code),
        Some(StudioOneValidationCode::MediaPathOutsidePool)
    );
    assert_eq!(
        normalize_media_relative_path("Media/../Song/song.xml")
            .err()
            .map(|e| e.code),
        Some(StudioOneValidationCode::PathTraversalDetected)
    );

    let mut archive = sample_valid_archive();
    archive.entries.push(StudioOneZipEntry {
        path: "Media/unused_take.wav".to_string(),
        compression: StudioOneZipCompression::Stored,
        compressed_bytes: 1_024,
        uncompressed_bytes: 1_024,
        crc32: 0x0102_0304,
    });
    let report = validate_studioone_archive(&archive, &default_limits());
    assert!(report.valid);
    assert!(report.orphan_media_paths.contains("Media/unused_take.wav"));
    assert!(report.issues.iter().any(|issue| {
        issue.code == StudioOneValidationCode::OrphanMediaArchiveEntry
            && issue.severity == StudioOneSeverity::Warning
    }));
}

#[test]
fn validates_send_target_and_gain_bounds() {
    let mut archive = sample_valid_archive();
    archive.song.sends.push(StudioOneSendRef {
        source_track_id: "trk_vocal_1".to_string(),
        target_bus_id: "trk_vocal_1".to_string(),
        gain_db: 24.0,
        pre_fader: true,
    });
    let report = validate_studioone_archive(&archive, &default_limits());
    assert!(!report.valid);
    let codes: BTreeSet<StudioOneValidationCode> =
        report.issues.iter().map(|issue| issue.code).collect();
    assert!(codes.contains(&StudioOneValidationCode::SendTargetNotRoutable));
    assert!(codes.contains(&StudioOneValidationCode::InvalidSendLevel));
}
