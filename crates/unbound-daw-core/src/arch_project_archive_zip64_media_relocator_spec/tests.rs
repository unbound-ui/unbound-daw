use super::*;

#[test]
fn crc32_and_fnv1a_deterministic_vectors() -> Result<(), String> {
    let vector = b"123456789";
    assert_eq!(crc32_ieee(vector), 0xCBF4_3926);

    let mut streaming = Crc32Hasher::new();
    streaming.update(b"1234");
    streaming.update(b"56789");
    assert_eq!(streaming.finalize(), 0xCBF4_3926);

    let h1 = fnv1a_64(b"unbound-daw-zip64");
    let h2 = fnv1a_64(b"unbound-daw-zip64");
    let h3 = fnv1a_64(b"unbound-daw-zip32");
    assert_eq!(h1, h2);
    assert_ne!(h1, h3);
    Ok(())
}

#[test]
fn dos_datetime_pack_unpack_and_validation() -> Result<(), String> {
    let dt = DosDateTime::new(2024, 2, 29, 14, 35, 42).map_err(|e| e.to_string())?;
    let (time_u16, date_u16) = dt.pack();
    let unpacked = DosDateTime::unpack(time_u16, date_u16).map_err(|e| e.to_string())?;
    assert_eq!(unpacked, dt);

    let err = match DosDateTime::new(2026, 2, 29, 10, 0, 0) {
        Ok(_) => return Err(String::from("非法闰日应当报错")),
        Err(e) => e,
    };
    assert!(err.to_string().contains("有效天数"));

    let err_year = match DosDateTime::new(1979, 12, 31, 0, 0, 0) {
        Ok(_) => return Err(String::from("1979 年份应当报错")),
        Err(e) => e,
    };
    assert!(err_year.to_string().contains("1980..=2107"));
    Ok(())
}

#[test]
fn zip32_streaming_roundtrip_and_binary_verification() -> Result<(), String> {
    let mut cfg = Zip64StreamConfig::default();
    cfg.use_data_descriptor = true;
    cfg.force_zip64 = false;

    let mut ledger = Zip64StreamLedger::new(cfg).map_err(|e| e.to_string())?;

    let mut proj_spec =
        ArchiveEntrySpec::new("project/session.udaw.json", MediaAssetKind::ProjectDocument);
    proj_spec.compression = Some(CompressionMethod::Store);
    ledger.begin_entry(proj_spec).map_err(|e| e.to_string())?;
    let proj_bytes = b"{\"tempo\":128,\"tracks\":24}";
    ledger
        .write_entry_chunk(proj_bytes, proj_bytes)
        .map_err(|e| e.to_string())?;
    let m1 = ledger.finish_entry().map_err(|e| e.to_string())?;
    assert_eq!(m1.crc32, crc32_ieee(proj_bytes));
    assert!(!m1.uses_zip64_entry);

    let mut wav_spec =
        ArchiveEntrySpec::new("media/audio/vox_take1.wav", MediaAssetKind::AudioWave);
    wav_spec.compression = Some(CompressionMethod::Store);
    wav_spec.declared_uncompressed_size = Some(16);
    ledger.begin_entry(wav_spec).map_err(|e| e.to_string())?;
    ledger
        .write_entry_chunk(b"RIFF0123", b"RIFF0123")
        .map_err(|e| e.to_string())?;
    ledger
        .write_entry_chunk(b"WAVEfmt ", b"WAVEfmt ")
        .map_err(|e| e.to_string())?;
    let m2 = ledger.finish_entry().map_err(|e| e.to_string())?;
    assert_eq!(m2.uncompressed_size, 16);

    let summary = ledger
        .finalize_archive("unbound-daw-archive-v1")
        .map_err(|e| e.to_string())?;
    assert!(!summary.is_zip64);
    assert_eq!(summary.entry_count, 2);
    assert_eq!(
        summary.total_archive_bytes,
        ledger.encoded_bytes().len() as u64
    );

    let report = verify_zip64_archive_bytes(ledger.encoded_bytes()).map_err(|e| e.to_string())?;
    assert!(!report.is_zip64);
    assert_eq!(report.entry_count, 2);
    assert_eq!(report.comment, "unbound-daw-archive-v1");
    assert!(report.entries[0].crc_verified_on_payload);
    assert!(report.entries[1].crc_verified_on_payload);
    Ok(())
}

#[test]
fn zip64_forced_binary_roundtrip_and_tamper_detection() -> Result<(), String> {
    let mut cfg = Zip64StreamConfig::default();
    cfg.force_zip64 = true;
    cfg.use_data_descriptor = true;

    let mut ledger = Zip64StreamLedger::new(cfg).map_err(|e| e.to_string())?;
    let mut spec = ArchiveEntrySpec::new("media/audio/master_stem.flac", MediaAssetKind::AudioFlac);
    spec.compression = Some(CompressionMethod::Store);
    ledger.begin_entry(spec).map_err(|e| e.to_string())?;
    let payload = b"fLaC_streaming_audio_payload_2026";
    ledger
        .write_entry_chunk(payload, payload)
        .map_err(|e| e.to_string())?;
    let meta = ledger.finish_entry().map_err(|e| e.to_string())?;
    assert!(meta.uses_zip64_entry);
    assert_eq!(meta.data_descriptor_bytes, 24);

    let summary = ledger
        .finalize_archive("zip64-forced")
        .map_err(|e| e.to_string())?;
    assert!(summary.is_zip64);
    assert!(
        summary
            .zip64_triggers
            .contains(&Zip64TriggerReason::PolicyForcedZip64)
    );

    let mut bytes = ledger.encoded_bytes().to_vec();
    let report = verify_zip64_archive_bytes(&bytes).map_err(|e| e.to_string())?;
    assert!(report.is_zip64);
    assert_eq!(report.entry_count, 1);
    assert!(report.entries[0].uses_zip64);
    assert!(report.entries[0].crc_verified_on_payload);

    let payload_offset = (meta.local_header_offset + meta.local_header_bytes) as usize;
    bytes[payload_offset] ^= 0xFF;
    let err = match verify_zip64_archive_bytes(&bytes) {
        Ok(_) => return Err(String::from("篡改载荷字节后应当触发 CRC32 失败")),
        Err(e) => e,
    };
    assert!(err.to_string().contains("CRC32 校验失败"));
    Ok(())
}

#[test]
fn zip64_virtual_over_4gib_offset_and_size_triggers() -> Result<(), String> {
    let mut cfg = Zip64StreamConfig::default();
    cfg.force_zip64 = false;
    cfg.use_data_descriptor = true;

    let mut ledger = Zip64StreamLedger::new(cfg).map_err(|e| e.to_string())?;
    let five_gib: u64 = 5 * 1024 * 1024 * 1024;

    let mut huge_spec = ArchiveEntrySpec::new(
        "media/audio/concert_multitrack.wav",
        MediaAssetKind::AudioWave,
    );
    huge_spec.declared_uncompressed_size = Some(five_gib);
    ledger.begin_entry(huge_spec).map_err(|e| e.to_string())?;
    ledger
        .record_virtual_entry_span(five_gib, five_gib, 0xA1B2_C3D4)
        .map_err(|e| e.to_string())?;
    let m1 = ledger.finish_entry().map_err(|e| e.to_string())?;
    assert!(m1.uses_zip64_entry);
    assert_eq!(m1.compression, CompressionMethod::Store);
    assert_eq!(m1.uncompressed_size, five_gib);

    let mut tail_spec =
        ArchiveEntrySpec::new("project/mix_notes.json", MediaAssetKind::ProjectDocument);
    tail_spec.declared_uncompressed_size = Some(2048);
    let second_offset = ledger.begin_entry(tail_spec).map_err(|e| e.to_string())?;
    assert!(second_offset > 0xFFFF_FFFF);
    ledger
        .record_virtual_entry_span(2048, 512, 0x1122_3344)
        .map_err(|e| e.to_string())?;
    let m2 = ledger.finish_entry().map_err(|e| e.to_string())?;
    assert!(m2.uses_zip64_entry);
    assert_eq!(m2.compression, CompressionMethod::Deflate);

    let summary = ledger.finalize_archive("").map_err(|e| e.to_string())?;
    assert!(summary.is_zip64);
    assert!(summary.has_virtual_spans);
    assert!(
        summary
            .zip64_triggers
            .contains(&Zip64TriggerReason::EntryUncompressedExceeds4GiB)
    );
    assert!(
        summary
            .zip64_triggers
            .contains(&Zip64TriggerReason::EntryCompressedExceeds4GiB)
    );
    assert!(
        summary
            .zip64_triggers
            .contains(&Zip64TriggerReason::LocalHeaderOffsetExceeds4GiB)
    );
    assert!(
        summary
            .zip64_triggers
            .contains(&Zip64TriggerReason::CentralDirectoryOffsetExceeds4GiB)
    );
    assert!(summary.central_directory_offset > five_gib);
    assert!(summary.total_archive_bytes > summary.central_directory_offset);
    Ok(())
}

#[test]
fn zip64_split_volume_and_state_machine_guards() -> Result<(), String> {
    let mut bad_cfg = Zip64StreamConfig::default();
    bad_cfg.max_volume_bytes = Some(1024);
    let err_vol = match Zip64StreamLedger::new(bad_cfg) {
        Ok(_) => return Err(String::from("过小分卷预算应当报错")),
        Err(e) => e,
    };
    assert!(err_vol.to_string().contains("分卷体积上限"));

    let mut cfg = Zip64StreamConfig::default();
    cfg.max_volume_bytes = Some(100_000);
    let mut ledger = Zip64StreamLedger::new(cfg).map_err(|e| e.to_string())?;

    let mut s1 = ArchiveEntrySpec::new("media/audio/part1.wav", MediaAssetKind::AudioWave);
    s1.declared_uncompressed_size = Some(70_000);
    s1.compression = Some(CompressionMethod::Store);
    ledger.begin_entry(s1).map_err(|e| e.to_string())?;
    ledger
        .record_virtual_entry_span(70_000, 70_000, 0x01)
        .map_err(|e| e.to_string())?;
    let m1 = ledger.finish_entry().map_err(|e| e.to_string())?;
    assert_eq!(m1.volume_index, 0);

    let mut s2 = ArchiveEntrySpec::new("media/audio/part2.wav", MediaAssetKind::AudioWave);
    s2.declared_uncompressed_size = Some(70_000);
    s2.compression = Some(CompressionMethod::Store);
    ledger.begin_entry(s2).map_err(|e| e.to_string())?;
    ledger
        .record_virtual_entry_span(70_000, 70_000, 0x02)
        .map_err(|e| e.to_string())?;
    let m2 = ledger.finish_entry().map_err(|e| e.to_string())?;
    assert_eq!(m2.volume_index, 1);

    let dup_err = match ledger.begin_entry(ArchiveEntrySpec::new(
        "media/audio/part1.wav",
        MediaAssetKind::AudioWave,
    )) {
        Ok(_) => return Err(String::from("重复路径应当报错")),
        Err(e) => e,
    };
    assert!(dup_err.to_string().contains("重复条目路径"));

    let slip_err = match ledger.begin_entry(ArchiveEntrySpec::new(
        "media/../../evil.wav",
        MediaAssetKind::AudioWave,
    )) {
        Ok(_) => return Err(String::from("越界目录遍历应当被拒绝")),
        Err(e) => e,
    };
    assert!(slip_err.to_string().contains("越界目录遍历"));

    let summary = ledger.finalize_archive("").map_err(|e| e.to_string())?;
    assert_eq!(summary.volumes.len(), 2);

    let after_seal = match ledger.begin_entry(ArchiveEntrySpec::new(
        "media/audio/late.wav",
        MediaAssetKind::AudioWave,
    )) {
        Ok(_) => return Err(String::from("封口后继续写入应当报错")),
        Err(e) => e,
    };
    assert!(after_seal.to_string().contains("流式封装状态冲突"));
    Ok(())
}

#[test]
fn cross_platform_path_normalization_and_zip_slip_rejection() -> Result<(), String> {
    let win =
        normalize_media_path(r"d:\Studio\ProjA\..\Audio\Kick.WAV").map_err(|e| e.to_string())?;
    assert_eq!(win.platform, PathPlatform::WindowsDrive);
    assert_eq!(win.canonical_posix, "D:/Studio/Audio/Kick.WAV");
    assert_eq!(win.extension_lower(), Some(String::from("wav")));

    let unc =
        normalize_media_path(r"\\nas01\AudioPool\Drums\snare.flac").map_err(|e| e.to_string())?;
    assert_eq!(unc.platform, PathPlatform::WindowsUnc);
    assert_eq!(unc.root_prefix, r"\\nas01\AudioPool");
    assert_eq!(unc.canonical_posix, r"\\nas01\AudioPool/Drums/snare.flac");

    let mac =
        normalize_media_path("/Volumes/SoundSSD/IR/ConcertHall.wav").map_err(|e| e.to_string())?;
    assert_eq!(mac.platform, PathPlatform::MacVolume);
    assert_eq!(mac.root_prefix, "/Volumes/SoundSSD");

    let rel_err = match sanitize_archive_relative_path("/etc/passwd") {
        Ok(_) => return Err(String::from("绝对路径不应允许进入归档")),
        Err(e) => e,
    };
    assert!(rel_err.to_string().contains("越界目录遍历"));

    let win_drive_err = match sanitize_archive_relative_path("C:/audio/test.wav") {
        Ok(_) => return Err(String::from("带盘符路径不应允许进入归档")),
        Err(e) => e,
    };
    assert!(win_drive_err.to_string().contains("越界目录遍历"));
    Ok(())
}

#[test]
fn relocation_rules_priority_longest_prefix_and_archive_dedup() -> Result<(), String> {
    let policy = RelocationPolicy {
        archive_media_root: String::from("media"),
        preserve_subfolder_depth: 1,
        deduplicate_by_content_hash: true,
        rules: vec![
            RelocationRule {
                rule_id: String::from("r_broad"),
                priority: 10,
                source_prefix: String::from("D:/Studio"),
                target_prefix: String::from("/mnt/backup_studio"),
                case_insensitive: true,
                enabled: true,
            },
            RelocationRule {
                rule_id: String::from("r_specific"),
                priority: 10,
                source_prefix: String::from("D:/Studio/Vocals"),
                target_prefix: String::from("/Volumes/FastNVMe/Vocals"),
                case_insensitive: true,
                enabled: true,
            },
        ],
    };

    let mut relocator = MediaPathRelocator::new(policy).map_err(|e| e.to_string())?;
    let outcome = relocator
        .relocate_external_path(r"d:\studio\vocals\lead_take3.wav")
        .map_err(|e| e.to_string())?;
    assert!(outcome.was_relocated);
    assert_eq!(outcome.matched_rule_id, Some(String::from("r_specific")));
    assert_eq!(
        outcome.relocated_canonical,
        "/Volumes/FastNVMe/Vocals/lead_take3.wav"
    );

    let m1 = relocator
        .map_to_archive_path(
            "id_1",
            "/diskA/drums/kick.wav",
            MediaAssetKind::AudioWave,
            Some(0xAA01),
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(m1.archive_relative_path, "media/audio/drums/kick.wav");
    assert!(!m1.collision_suffix_applied);

    let m2 = relocator
        .map_to_archive_path(
            "id_2",
            "/diskB/drums/kick.wav",
            MediaAssetKind::AudioWave,
            Some(0xAA01),
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(m2.archive_relative_path, "media/audio/drums/kick.wav");
    assert_eq!(
        m2.deduplicated_against,
        Some(String::from("media/audio/drums/kick.wav"))
    );

    let m3 = relocator
        .map_to_archive_path(
            "id_3",
            "/diskC/drums/kick.wav",
            MediaAssetKind::AudioWave,
            Some(0xBB02),
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(m3.archive_relative_path, "media/audio/drums/kick_2.wav");
    assert!(m3.collision_suffix_applied);
    Ok(())
}

#[test]
fn broken_link_repair_auto_relink_and_hash_conflict_exclusion() -> Result<(), String> {
    let relocator =
        MediaPathRelocator::new(RelocationPolicy::default()).map_err(|e| e.to_string())?;
    let engine = BrokenLinkRepairEngine::new(BrokenLinkRepairConfig::default(), relocator);

    let sig = AudioTechnicalSignature {
        sample_rate_hz: 48_000,
        channels: 2,
        frame_count: 960_000,
        bit_depth: 24,
    };

    let refs = vec![ExternalMediaReference {
        link_id: String::from("clip_vox_01"),
        track_name: String::from("Lead Vocal"),
        clip_name: String::from("Chorus_Take4"),
        original_path: String::from("D:/OldRig/Vox/Chorus_Take4.wav"),
        asset_kind: MediaAssetKind::AudioWave,
        byte_size: 5_760_044,
        crc32: Some(0xDEAD_BEEF),
        content_fnv64: Some(0x1234_5678_9ABC_DEF0),
        audio_signature: Some(sig),
        critical: true,
    }];

    let pool = vec![
        SearchCandidateFile {
            candidate_path: String::from("D:/OldRig/Vox/Chorus_Take4.wav"),
            byte_size: 5_760_044,
            crc32: Some(0x0000_1111),
            content_fnv64: Some(0x9999_8888_7777_6666),
            audio_signature: Some(sig),
            search_root_rank: 0,
        },
        SearchCandidateFile {
            candidate_path: String::from("/Volumes/Backup/Sessions/Vox/Chorus_Take4.wav"),
            byte_size: 5_760_044,
            crc32: Some(0xDEAD_BEEF),
            content_fnv64: Some(0x1234_5678_9ABC_DEF0),
            audio_signature: Some(sig),
            search_root_rank: 1,
        },
    ];

    let plan = engine
        .plan_repairs(&refs, &pool)
        .map_err(|e| e.to_string())?;
    assert_eq!(plan.auto_relinked_count, 1);
    assert_eq!(plan.rollback_records.len(), 1);
    let dec = match plan.decisions.get("clip_vox_01") {
        Some(d) => d,
        None => return Err(String::from("缺少 clip_vox_01 决策")),
    };
    match &dec.action {
        RepairAction::AutoRelink {
            new_path,
            matched_signals,
            ..
        } => {
            assert_eq!(new_path, "/Volumes/Backup/Sessions/Vox/Chorus_Take4.wav");
            assert!(matched_signals.contains(&MatchSignal::ExactFnv64));
            assert!(matched_signals.contains(&MatchSignal::ExactCrc32));
        }
        _ => return Err(String::from("应当自动重连至哈希匹配的备份文件")),
    }
    Ok(())
}

#[test]
fn broken_link_ambiguity_margin_and_manual_override() -> Result<(), String> {
    let relocator =
        MediaPathRelocator::new(RelocationPolicy::default()).map_err(|e| e.to_string())?;
    let engine = BrokenLinkRepairEngine::new(BrokenLinkRepairConfig::default(), relocator);

    let refs = vec![ExternalMediaReference {
        link_id: String::from("clip_bass_02"),
        track_name: String::from("Bass"),
        clip_name: String::from("SubBass"),
        original_path: String::from("/old/stems/sub_bass.wav"),
        asset_kind: MediaAssetKind::AudioWave,
        byte_size: 2_000_000,
        crc32: Some(0x5566_7788),
        content_fnv64: None,
        audio_signature: None,
        critical: true,
    }];

    let pool = vec![
        SearchCandidateFile {
            candidate_path: String::from("/mirror_a/stems/sub_bass.wav"),
            byte_size: 2_000_000,
            crc32: Some(0x5566_7788),
            content_fnv64: None,
            audio_signature: None,
            search_root_rank: 0,
        },
        SearchCandidateFile {
            candidate_path: String::from("/mirror_b/stems/sub_bass.wav"),
            byte_size: 2_000_000,
            crc32: Some(0x5566_7788),
            content_fnv64: None,
            audio_signature: None,
            search_root_rank: 1,
        },
    ];

    let mut plan = engine
        .plan_repairs(&refs, &pool)
        .map_err(|e| e.to_string())?;
    assert_eq!(plan.manual_review_count, 1);
    let dec = match plan.decisions.get("clip_bass_02") {
        Some(d) => d,
        None => return Err(String::from("缺少 clip_bass_02 决策")),
    };
    assert_eq!(dec.status, LinkHealthStatus::AmbiguousCandidates);

    let old_digest = plan.plan_fnv64;
    engine
        .apply_manual_override(&mut plan, "clip_bass_02", "/mirror_a/stems/sub_bass.wav")
        .map_err(|e| e.to_string())?;
    assert_eq!(plan.manual_review_count, 0);
    assert_eq!(plan.auto_relinked_count, 1);
    assert_ne!(plan.plan_fnv64, old_digest);
    Ok(())
}

#[test]
fn broken_link_offline_placeholder_and_non_critical_skip() -> Result<(), String> {
    let relocator =
        MediaPathRelocator::new(RelocationPolicy::default()).map_err(|e| e.to_string())?;
    let engine = BrokenLinkRepairEngine::new(BrokenLinkRepairConfig::default(), relocator);

    let refs = vec![
        ExternalMediaReference {
            link_id: String::from("crit_missing"),
            track_name: String::from("Master"),
            clip_name: String::from("Print"),
            original_path: String::from("/missing/print.wav"),
            asset_kind: MediaAssetKind::AudioWave,
            byte_size: 1000,
            crc32: None,
            content_fnv64: None,
            audio_signature: None,
            critical: true,
        },
        ExternalMediaReference {
            link_id: String::from("opt_missing"),
            track_name: String::from("Reference"),
            clip_name: String::from("RefMix"),
            original_path: String::from("/missing/ref.mp3"),
            asset_kind: MediaAssetKind::AudioCompressed,
            byte_size: 1000,
            crc32: None,
            content_fnv64: None,
            audio_signature: None,
            critical: false,
        },
    ];

    let plan = engine.plan_repairs(&refs, &[]).map_err(|e| e.to_string())?;
    assert_eq!(plan.offline_placeholder_count, 1);
    assert_eq!(plan.skipped_count, 1);
    Ok(())
}

#[test]
fn project_archive_manifest_blocking_seal_and_tamper_detection() -> Result<(), String> {
    let mut ledger =
        Zip64StreamLedger::new(Zip64StreamConfig::default()).map_err(|e| e.to_string())?;
    let mut spec = ArchiveEntrySpec::new("project/song.udaw", MediaAssetKind::ProjectDocument);
    spec.compression = Some(CompressionMethod::Store);
    ledger.begin_entry(spec).map_err(|e| e.to_string())?;
    ledger
        .write_entry_chunk(b"song-data", b"song-data")
        .map_err(|e| e.to_string())?;
    ledger.finish_entry().map_err(|e| e.to_string())?;
    let summary = ledger.finalize_archive("").map_err(|e| e.to_string())?;

    let relocator =
        MediaPathRelocator::new(RelocationPolicy::default()).map_err(|e| e.to_string())?;
    let engine = BrokenLinkRepairEngine::new(
        BrokenLinkRepairConfig {
            allow_offline_placeholder: false,
            ..BrokenLinkRepairConfig::default()
        },
        relocator,
    );
    let refs = vec![ExternalMediaReference {
        link_id: String::from("blocked_clip"),
        track_name: String::from("Piano"),
        clip_name: String::from("Take1"),
        original_path: String::from("/missing/piano.wav"),
        asset_kind: MediaAssetKind::AudioWave,
        byte_size: 4096,
        crc32: None,
        content_fnv64: None,
        audio_signature: None,
        critical: true,
    }];
    let mut plan = engine.plan_repairs(&refs, &[]).map_err(|e| e.to_string())?;

    let blocked = match ProjectArchiveManifest::build("AlbumTrack01", &summary, &plan, Vec::new()) {
        Ok(_) => return Err(String::from("存在待人工确认断链时应当阻止签发清单")),
        Err(e) => e,
    };
    assert!(blocked.to_string().contains("待人工确认"));

    engine
        .apply_manual_override(&mut plan, "blocked_clip", "/recovered/piano.wav")
        .map_err(|e| e.to_string())?;
    let mut manifest = ProjectArchiveManifest::build("AlbumTrack01", &summary, &plan, Vec::new())
        .map_err(|e| e.to_string())?;
    manifest.verify_seal().map_err(|e| e.to_string())?;

    manifest.total_archive_bytes = manifest.total_archive_bytes.wrapping_add(1);
    manifest.project_name = String::from("TamperedTrack");
    let tamper_err = match manifest.verify_seal() {
        Ok(_) => return Err(String::from("篡改清单字段后应当校验失败")),
        Err(e) => e,
    };
    assert!(tamper_err.to_string().contains("清单签名不一致"));
    Ok(())
}
