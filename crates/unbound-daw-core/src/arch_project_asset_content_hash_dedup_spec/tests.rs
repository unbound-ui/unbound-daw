use std::collections::BTreeSet;

use super::*;

fn sample_format(frames: u64) -> AudioAssetFormat {
    AudioAssetFormat {
        sample_rate_hz: 48_000,
        channels: 2,
        bit_depth: 24,
        frame_count: frames,
        encoding: AudioSampleEncoding::Pcm24Le,
    }
}

fn make_payload(seed: u8, len: usize) -> Vec<u8> {
    let mut buf = Vec::with_capacity(len);
    for idx in 0..len {
        let mixed = seed.wrapping_add((idx % 251) as u8);
        buf.push(mixed);
    }
    buf
}

#[test]
fn sha256_matches_standard_vectors_and_hex_roundtrip() {
    let empty_digest = ContentDigest::compute_sha256(b"");
    assert_eq!(
        empty_digest.to_hex(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(empty_digest.short_hex(), "e3b0c44298fc");

    let abc_digest = ContentDigest::compute_sha256(b"abc");
    assert_eq!(
        abc_digest.to_hex(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(format!("{}", abc_digest), abc_digest.to_hex());

    let parsed = ContentDigest::from_hex(&abc_digest.to_hex().to_uppercase());
    assert_eq!(parsed, Ok(abc_digest));
    assert_eq!(
        ContentDigest::from_bytes(*abc_digest.as_bytes()),
        abc_digest
    );

    let bad_len = ContentDigest::from_hex("abcd");
    assert!(matches!(
        bad_len,
        Err(AssetDedupError::InvalidDigestHex { .. })
    ));
    if let Err(err) = bad_len {
        assert!(err.to_string().contains("无效的 SHA-256 十六进制摘要"));
    }

    let bad_char =
        ContentDigest::from_hex("zzzz16bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert!(matches!(
        bad_char,
        Err(AssetDedupError::InvalidDigestHex { .. })
    ));
}

#[test]
fn audio_format_validation_and_encoding_labels() {
    let encodings = [
        AudioSampleEncoding::Pcm16Le,
        AudioSampleEncoding::Pcm24Le,
        AudioSampleEncoding::Float32Le,
        AudioSampleEncoding::FlacLossless,
        AudioSampleEncoding::OggVorbis,
    ];
    for enc in encodings {
        assert!(!enc.display_label_zh().is_empty());
        assert!(enc.tag_byte() >= 1);
    }

    let mut invalid_rate = sample_format(1024);
    invalid_rate.sample_rate_hz = 0;
    assert!(matches!(
        invalid_rate.validate(),
        Err(AssetDedupError::InvalidAudioFormat { .. })
    ));

    let mut invalid_channels = sample_format(1024);
    invalid_channels.channels = 65;
    assert!(matches!(
        invalid_channels.validate(),
        Err(AssetDedupError::InvalidAudioFormat { .. })
    ));

    let mut invalid_depth = sample_format(1024);
    invalid_depth.bit_depth = 12;
    assert!(matches!(
        invalid_depth.validate(),
        Err(AssetDedupError::InvalidAudioFormat { .. })
    ));

    let invalid_frames = sample_format(0);
    if let Err(err) = invalid_frames.validate() {
        assert!(err.to_string().contains("音频总帧数不能为 0"));
    } else {
        assert!(false);
    }
}

#[test]
fn ingest_deduplicates_identical_audio_assets_and_tracks_aliases() {
    let mut store = ContentAddressedAssetStore::new(CollisionCheckPolicy::StrictByteSampleMatch);
    assert_eq!(
        store.collision_policy(),
        CollisionCheckPolicy::StrictByteSampleMatch
    );

    let payload = make_payload(17, 4096);
    let fmt = sample_format(2048);

    let first = store.ingest_audio_asset("stems/drum_loop_a.wav", &payload, fmt.clone(), 1);
    let digest = match first {
        Ok(AssetIngestOutcome::InsertedNew { digest, byte_size }) => {
            assert_eq!(byte_size, 4096);
            digest
        }
        _ => {
            assert!(false);
            ContentDigest::default()
        }
    };
    assert_eq!(store.asset_count(), 1);
    assert_eq!(store.mutation_revision(), 1);

    let second = store.ingest_audio_asset("stems/drum_loop_copy.wav", &payload, fmt, 2);
    assert_eq!(
        second,
        Ok(AssetIngestOutcome::DeduplicatedExisting {
            digest,
            saved_bytes: 4096,
            alias_count: 2,
        })
    );
    assert_eq!(store.asset_count(), 1);
    if let Some(blob) = store.get_blob(&digest) {
        assert_eq!(blob.logical_aliases.len(), 2);
        assert_eq!(blob.registered_epoch, 1);
        assert_eq!(blob.last_referenced_epoch, 2);
    } else {
        assert!(false);
    }

    let empty_path = store.ingest_audio_asset("   ", &payload, sample_format(2048), 3);
    assert_eq!(empty_path, Err(AssetDedupError::EmptyLogicalPath));
}

#[test]
fn collision_policies_detect_size_format_and_byte_mismatches() {
    let fixed_digest = ContentDigest::compute_sha256(b"collision-test-anchor");
    let base_payload = make_payload(1, 256);
    let diff_payload = make_payload(99, 256);
    let shorter_payload = make_payload(1, 128);
    let base_fmt = sample_format(512);
    let mut diff_fmt = sample_format(512);
    diff_fmt.sample_rate_hz = 96_000;

    let mut strict_store =
        ContentAddressedAssetStore::new(CollisionCheckPolicy::StrictByteSampleMatch);
    assert!(
        strict_store
            .ingest_with_explicit_digest(
                fixed_digest,
                "vocal/take1.wav",
                &base_payload,
                base_fmt.clone(),
                1,
            )
            .is_ok()
    );

    let byte_collision = strict_store.ingest_with_explicit_digest(
        fixed_digest,
        "vocal/take2_corrupt.wav",
        &diff_payload,
        base_fmt.clone(),
        2,
    );
    assert!(matches!(
        byte_collision,
        Err(AssetDedupError::HashCollisionDetected { .. })
    ));
    if let Err(err) = byte_collision {
        assert!(err.to_string().contains("检测到内容摘要哈希碰撞"));
    }

    let audit_ok = strict_store.verify_collision_integrity(&fixed_digest, &base_payload, &base_fmt);
    assert!(matches!(audit_ok, Ok(report) if report.passed));

    let audit_fail =
        strict_store.verify_collision_integrity(&fixed_digest, &shorter_payload, &base_fmt);
    assert!(matches!(audit_fail, Ok(report) if !report.passed));

    let missing_audit = strict_store.verify_collision_integrity(
        &ContentDigest::compute_sha256(b"missing"),
        &base_payload,
        &base_fmt,
    );
    assert!(matches!(
        missing_audit,
        Err(AssetDedupError::AssetNotFound { .. })
    ));

    let mut meta_store = ContentAddressedAssetStore::new(CollisionCheckPolicy::SizeAndFormatMatch);
    assert!(
        meta_store
            .ingest_with_explicit_digest(
                fixed_digest,
                "bass/line1.wav",
                &base_payload,
                base_fmt.clone(),
                1,
            )
            .is_ok()
    );
    let fmt_collision = meta_store.ingest_with_explicit_digest(
        fixed_digest,
        "bass/line2.wav",
        &base_payload,
        diff_fmt,
        2,
    );
    assert!(matches!(
        fmt_collision,
        Err(AssetDedupError::HashCollisionDetected { .. })
    ));

    let mut digest_only_store = ContentAddressedAssetStore::new(CollisionCheckPolicy::DigestOnly);
    assert!(
        digest_only_store
            .ingest_with_explicit_digest(
                fixed_digest,
                "fx/hit1.wav",
                &base_payload,
                base_fmt.clone(),
                1,
            )
            .is_ok()
    );
    assert!(
        digest_only_store
            .ingest_with_explicit_digest(fixed_digest, "fx/hit2.wav", &diff_payload, base_fmt, 2,)
            .is_ok()
    );
}

#[test]
fn reference_counting_snapshot_pinning_and_retention_states() {
    let mut store = ContentAddressedAssetStore::new(CollisionCheckPolicy::StrictByteSampleMatch);
    let payload = make_payload(42, 2048);
    let digest = match store.ingest_audio_asset("synth/pad.wav", &payload, sample_format(1024), 10)
    {
        Ok(AssetIngestOutcome::InsertedNew { digest, .. }) => digest,
        _ => {
            assert!(false);
            ContentDigest::default()
        }
    };

    let c1 = ClipReference {
        clip_id: ClipRefId("clip-01".to_string()),
        track_id: "track-synth".to_string(),
        digest,
        start_frame: 0,
        length_frames: 1024,
    };
    let c2 = ClipReference {
        clip_id: ClipRefId("clip-02".to_string()),
        track_id: "track-synth-double".to_string(),
        digest,
        start_frame: 1024,
        length_frames: 1024,
    };
    assert_eq!(store.bind_clip_reference(c1.clone(), 11), Ok(1));
    assert_eq!(store.bind_clip_reference(c2, 12), Ok(2));
    assert_eq!(
        store.bind_clip_reference(c1, 13),
        Err(AssetDedupError::ClipAlreadyBound {
            clip_id: ClipRefId("clip-01".to_string()),
        })
    );

    let mut pinned = BTreeSet::new();
    pinned.insert(digest);
    let pin = SnapshotPin {
        pin_id: SnapshotPinId("snap-mix-v1".to_string()),
        label: "初版混音快照".to_string(),
        pinned_digests: pinned,
        created_epoch: 12,
        expires_at_epoch: Some(20),
    };
    assert_eq!(store.create_snapshot_pin(pin.clone()), Ok(()));
    assert_eq!(
        store.create_snapshot_pin(pin),
        Err(AssetDedupError::SnapshotPinAlreadyExists {
            pin_id: SnapshotPinId("snap-mix-v1".to_string()),
        })
    );

    assert_eq!(
        store.retention_state(&digest, 13, 3),
        Some(AssetRetentionState::ActiveReferenced {
            clip_ref_count: 2,
            active_pin_count: 1,
        })
    );

    assert_eq!(
        store.unbind_clip_reference(&ClipRefId("clip-01".to_string()), 14),
        Ok(1)
    );
    assert_eq!(
        store.unbind_clip_reference(&ClipRefId("clip-02".to_string()), 15),
        Ok(0)
    );
    assert_eq!(
        store.unbind_clip_reference(&ClipRefId("clip-99".to_string()), 15),
        Err(AssetDedupError::ClipNotFound {
            clip_id: ClipRefId("clip-99".to_string()),
        })
    );

    assert_eq!(
        store.retention_state(&digest, 18, 3),
        Some(AssetRetentionState::PinnedOnly {
            active_pin_count: 1,
        })
    );

    let purged = store.purge_expired_pins(20);
    assert_eq!(purged, vec![SnapshotPinId("snap-mix-v1".to_string())]);
    assert_eq!(
        store.retention_state(&digest, 21, 3),
        Some(AssetRetentionState::GracePeriodProtected {
            unreferenced_since_epoch: 20,
            remaining_epochs: 2,
        })
    );
    assert_eq!(
        store.retention_state(&digest, 23, 3),
        Some(AssetRetentionState::ReclaimableOrphan {
            unreferenced_since_epoch: 20,
        })
    );
}

#[test]
fn two_phase_mark_and_sweep_respects_grace_pin_budget_and_revision_guard() {
    let mut store = ContentAddressedAssetStore::new(CollisionCheckPolicy::StrictByteSampleMatch);

    let d_live = match store.ingest_audio_asset(
        "live/kick.wav",
        &make_payload(1, 1000),
        sample_format(500),
        1,
    ) {
        Ok(AssetIngestOutcome::InsertedNew { digest, .. }) => digest,
        _ => {
            assert!(false);
            ContentDigest::default()
        }
    };
    let d_pinned = match store.ingest_audio_asset(
        "pinned/snare.wav",
        &make_payload(2, 2000),
        sample_format(500),
        1,
    ) {
        Ok(AssetIngestOutcome::InsertedNew { digest, .. }) => digest,
        _ => {
            assert!(false);
            ContentDigest::default()
        }
    };
    let d_grace = match store.ingest_audio_asset(
        "grace/hihat.wav",
        &make_payload(3, 1500),
        sample_format(500),
        9,
    ) {
        Ok(AssetIngestOutcome::InsertedNew { digest, .. }) => digest,
        _ => {
            assert!(false);
            ContentDigest::default()
        }
    };
    let d_orphan_old = match store.ingest_audio_asset(
        "orphan/old.wav",
        &make_payload(4, 3000),
        sample_format(500),
        2,
    ) {
        Ok(AssetIngestOutcome::InsertedNew { digest, .. }) => digest,
        _ => {
            assert!(false);
            ContentDigest::default()
        }
    };
    let d_orphan_mid = match store.ingest_audio_asset(
        "orphan/mid.wav",
        &make_payload(5, 2500),
        sample_format(500),
        4,
    ) {
        Ok(AssetIngestOutcome::InsertedNew { digest, .. }) => digest,
        _ => {
            assert!(false);
            ContentDigest::default()
        }
    };

    assert!(
        store
            .bind_clip_reference(
                ClipReference {
                    clip_id: ClipRefId("c-live".to_string()),
                    track_id: "t-drums".to_string(),
                    digest: d_live,
                    start_frame: 0,
                    length_frames: 500,
                },
                5,
            )
            .is_ok()
    );

    let mut pinned_set = BTreeSet::new();
    pinned_set.insert(d_pinned);
    assert!(
        store
            .create_snapshot_pin(SnapshotPin {
                pin_id: SnapshotPinId("pin-forever".to_string()),
                label: "母带归档固定".to_string(),
                pinned_digests: pinned_set,
                created_epoch: 2,
                expires_at_epoch: None,
            })
            .is_ok()
    );

    let policy = GcPolicy {
        grace_period_epochs: 3,
        respect_active_pins: true,
        max_reclaim_bytes_per_pass: Some(3500),
        max_reclaim_objects_per_pass: None,
    };

    let mark_report = store.build_mark_report(10, &policy);
    assert!(mark_report.marked_live.contains(&d_live));
    assert!(mark_report.marked_live.contains(&d_pinned));
    assert!(mark_report.marked_grace.contains(&d_grace));
    assert!(mark_report.marked_reclaimable.contains(&d_orphan_old));
    assert!(mark_report.marked_reclaimable.contains(&d_orphan_mid));

    let plan = match store.plan_sweep(&mark_report, &policy) {
        Ok(plan) => plan,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(plan.planned_removals, vec![d_orphan_old]);
    assert_eq!(plan.deferred_removals, vec![d_orphan_mid]);
    assert_eq!(plan.estimated_reclaim_bytes, 3000);
    assert!(plan.summary_zh.contains("清扫计划已生成"));

    let exec = match store.execute_sweep(&plan) {
        Ok(rep) => rep,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(exec.removed_digests, vec![d_orphan_old]);
    assert_eq!(exec.reclaimed_bytes, 3000);
    assert_eq!(exec.remaining_asset_count, 4);
    assert!(exec.summary_zh.contains("清扫阶段执行完成"));

    let stale_plan = store.plan_sweep(&mark_report, &policy);
    assert!(matches!(
        stale_plan,
        Err(AssetDedupError::StaleGcMarkRevision { .. })
    ));
    if let Err(err) = stale_plan {
        assert!(err.to_string().contains("垃圾回收标记代次已过期"));
    }

    let stale_exec = store.execute_sweep(&plan);
    assert!(matches!(
        stale_exec,
        Err(AssetDedupError::StaleGcMarkRevision { .. })
    ));

    let forged_plan = GcSweepPlan {
        plan_epoch: 10,
        plan_revision: store.mutation_revision(),
        planned_removals: vec![d_live],
        deferred_removals: Vec::new(),
        estimated_reclaim_bytes: 1000,
        summary_zh: "测试安全复核拦截".to_string(),
    };
    let blocked = store.execute_sweep(&forged_plan);
    assert!(matches!(
        blocked,
        Err(AssetDedupError::UnsafeSweepTarget { .. })
    ));
    if let Err(err) = blocked {
        assert!(err.to_string().contains("清扫阶段安全复核拦截"));
    }
}

#[test]
fn project_package_dedup_assessment_calculates_compression_ratio_and_ranking() {
    let mut store = ContentAddressedAssetStore::new(CollisionCheckPolicy::StrictByteSampleMatch);
    let d_chorus = match store.ingest_audio_asset(
        "vocals/chorus_main.wav",
        &make_payload(7, 10_000),
        AudioAssetFormat {
            sample_rate_hz: 48_000,
            channels: 2,
            bit_depth: 24,
            frame_count: 4000,
            encoding: AudioSampleEncoding::FlacLossless,
        },
        1,
    ) {
        Ok(AssetIngestOutcome::InsertedNew { digest, .. }) => digest,
        _ => {
            assert!(false);
            ContentDigest::default()
        }
    };
    let d_riser = match store.ingest_audio_asset(
        "fx/riser.wav",
        &make_payload(8, 2_000),
        sample_format(1000),
        1,
    ) {
        Ok(AssetIngestOutcome::InsertedNew { digest, .. }) => digest,
        _ => {
            assert!(false);
            ContentDigest::default()
        }
    };
    let _d_orphan = store.ingest_audio_asset(
        "unused/draft.wav",
        &make_payload(9, 5_000),
        sample_format(1000),
        1,
    );

    for idx in 0..4u64 {
        assert!(
            store
                .bind_clip_reference(
                    ClipReference {
                        clip_id: ClipRefId(format!("chorus-{}", idx)),
                        track_id: "track-vocal".to_string(),
                        digest: d_chorus,
                        start_frame: idx * 4000,
                        length_frames: 4000,
                    },
                    2,
                )
                .is_ok()
        );
    }
    assert!(
        store
            .bind_clip_reference(
                ClipReference {
                    clip_id: ClipRefId("riser-1".to_string()),
                    track_id: "track-fx".to_string(),
                    digest: d_riser,
                    start_frame: 0,
                    length_frames: 1000,
                },
                2,
            )
            .is_ok()
    );

    let report = store.assess_project_package_dedup();
    assert_eq!(report.logical_clip_count, 5);
    assert_eq!(report.logical_total_bytes, 42_000);
    assert_eq!(report.unique_referenced_asset_count, 2);
    assert_eq!(report.unique_referenced_bytes, 12_000);
    assert_eq!(report.total_stored_asset_count, 3);
    assert_eq!(report.total_stored_bytes, 17_000);
    assert_eq!(report.unreferenced_stored_bytes, 5_000);
    assert_eq!(report.saved_bytes, 30_000);
    assert_eq!(report.dedup_savings_bps, 7142);
    assert_eq!(report.dedup_ratio_permille, 285);
    assert_eq!(report.top_shared_assets.len(), 1);
    assert_eq!(report.top_shared_assets[0].digest, d_chorus);
    assert_eq!(report.top_shared_assets[0].clip_ref_count, 4);
    assert_eq!(report.top_shared_assets[0].saved_bytes, 30_000);
    assert_eq!(
        report.top_shared_assets[0].encoding_label_zh,
        "FLAC无损压缩"
    );
    assert!(report.summary_zh.contains("工程打包去重评估"));
    assert!(report.summary_zh.contains("71.42%"));
}

#[test]
fn error_display_messages_are_chinese_and_cover_identifier_validation() {
    let mut store = ContentAddressedAssetStore::new(CollisionCheckPolicy::StrictByteSampleMatch);
    let default_policy = GcPolicy::default();
    assert_eq!(default_policy.grace_period_epochs, 3);
    assert!(default_policy.respect_active_pins);

    let empty_assessment = store.assess_project_package_dedup();
    assert_eq!(empty_assessment.dedup_savings_bps, 0);
    assert_eq!(empty_assessment.dedup_ratio_permille, 1000);

    let missing_digest = ContentDigest::compute_sha256(b"none");
    let bad_clip = store.bind_clip_reference(
        ClipReference {
            clip_id: ClipRefId("".to_string()),
            track_id: "t1".to_string(),
            digest: missing_digest,
            start_frame: 0,
            length_frames: 100,
        },
        1,
    );
    assert!(matches!(
        bad_clip,
        Err(AssetDedupError::EmptyIdentifier { .. })
    ));
    if let Err(err) = bad_clip {
        assert!(err.to_string().contains("必填标识符字段不能为空"));
    }

    let bad_track = store.bind_clip_reference(
        ClipReference {
            clip_id: ClipRefId("c1".to_string()),
            track_id: " ".to_string(),
            digest: missing_digest,
            start_frame: 0,
            length_frames: 100,
        },
        1,
    );
    assert!(matches!(
        bad_track,
        Err(AssetDedupError::EmptyIdentifier { .. })
    ));

    let missing_pin = store.release_snapshot_pin(&SnapshotPinId("no-such-pin".to_string()), 1);
    assert!(matches!(
        missing_pin,
        Err(AssetDedupError::SnapshotPinNotFound { .. })
    ));
    if let Err(err) = missing_pin {
        assert!(err.to_string().contains("未找到指定的快照固定记录"));
    }
}
