use super::{
    AmbiguousPolicy, AssetKind, AssetReference, CanonicalStrategy, ChecksumRecord, DedupPolicy,
    DiskAssetCandidate, LinkHealth, MatchConfidence, RelinkPolicy, RelinkStatus, RelinkerError,
    Sha256Digest, apply_deduplication, apply_relink, audit_pool_invariants, build_media_pool,
    compute_quick_fingerprint, format_audit_summary_zh, is_within_root, name_similarity_permille,
    normalize_asset_path, plan_deduplication, plan_relink, rollback_dedup, rollback_relink,
    run_asset_health_audit, sha256_bytes,
};

fn make_disk_asset(
    path: &str,
    payload: &[u8],
    kind: AssetKind,
    sample_rate_hz: Option<u32>,
    channels: Option<u16>,
    modified_epoch_secs: u64,
) -> DiskAssetCandidate {
    let rec = ChecksumRecord::from_bytes(payload);
    DiskAssetCandidate {
        path: path.to_owned(),
        size_bytes: rec.size_bytes,
        quick_hash: rec.quick_hash,
        sha256: rec.sha256,
        kind,
        sample_rate_hz,
        channels,
        frame_count: Some((payload.len() / 4) as u64),
        modified_epoch_secs,
        readable: true,
    }
}

fn make_ref(
    ref_id: &str,
    track_id: &str,
    declared_path: &str,
    payload: &[u8],
    kind: AssetKind,
    sample_rate_hz: Option<u32>,
    channels: Option<u16>,
) -> AssetReference {
    let rec = ChecksumRecord::from_bytes(payload);
    AssetReference {
        ref_id: ref_id.to_owned(),
        track_id: track_id.to_owned(),
        clip_id: format!("clip-{ref_id}"),
        kind,
        declared_path: declared_path.to_owned(),
        expected_size_bytes: rec.size_bytes,
        expected_quick_hash: Some(rec.quick_hash),
        expected_sha256: Some(rec.sha256),
        sample_rate_hz,
        channels,
        frame_count: Some((payload.len() / 4) as u64),
        required: true,
    }
}

#[test]
fn sha256_known_vectors_and_hex_roundtrip() {
    let empty_digest = sha256_bytes(b"");
    assert_eq!(
        empty_digest.to_hex(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );

    let abc_digest = sha256_bytes(b"abc");
    assert_eq!(
        abc_digest.to_hex(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    let parsed = Sha256Digest::from_hex(&abc_digest.to_hex().to_ascii_uppercase());
    assert_eq!(parsed, Ok(abc_digest));
    assert!(matches!(
        Sha256Digest::from_hex("1234"),
        Err(RelinkerError::InvalidSha256Hex { .. })
    ));

    let quick_a = compute_quick_fingerprint(b"unbound-daw-audio-sample");
    let quick_b = compute_quick_fingerprint(b"unbound-daw-audio-sample");
    assert_eq!(quick_a, quick_b);
}

#[test]
fn path_normalization_and_root_boundary() {
    assert_eq!(
        normalize_asset_path("media\\drums\\.\\kick.wav"),
        Ok("media/drums/kick.wav".to_owned())
    );
    assert_eq!(
        normalize_asset_path("/proj/media/raw/../pool/snare.wav"),
        Ok("/proj/media/pool/snare.wav".to_owned())
    );
    assert!(matches!(
        normalize_asset_path("media/../../secret.wav"),
        Err(RelinkerError::InvalidPathEscape { .. })
    ));
    assert!(matches!(
        normalize_asset_path("media/bad\0name.wav"),
        Err(RelinkerError::InvalidPathControlChar { .. })
    ));
    assert!(is_within_root("/proj/media/kick.wav", "/proj/media"));
    assert!(!is_within_root("/proj/media2/kick.wav", "/proj/media"));
}

#[test]
fn deduplication_prefers_pool_root_and_avoids_quick_hash_collision() {
    let kick_bytes = b"kick-drum-pcm-bytes-0123456789abcdef";
    let snare_bytes = b"snare-drum-pcm-bytes-0123456789abcde";

    let mut fake_collision = make_disk_asset(
        "media/other/collision.wav",
        snare_bytes,
        AssetKind::AudioWav,
        Some(48_000),
        Some(2),
        10,
    );
    fake_collision.size_bytes = kick_bytes.len() as u64;
    fake_collision.quick_hash = compute_quick_fingerprint(kick_bytes);

    let disk = vec![
        make_disk_asset(
            "imports/take1/kick.wav",
            kick_bytes,
            AssetKind::AudioWav,
            Some(48_000),
            Some(2),
            100,
        ),
        make_disk_asset(
            "media/pool/kick_canon.wav",
            kick_bytes,
            AssetKind::AudioWav,
            Some(48_000),
            Some(2),
            200,
        ),
        make_disk_asset(
            "media/pool/kick_peak.peak",
            kick_bytes,
            AssetKind::PeakCache,
            None,
            None,
            200,
        ),
        fake_collision,
    ];

    let refs = vec![
        make_ref(
            "r1",
            "t1",
            "imports/take1/kick.wav",
            kick_bytes,
            AssetKind::AudioWav,
            Some(48_000),
            Some(2),
        ),
        make_ref(
            "r2",
            "t2",
            "media/pool/kick_canon.wav",
            kick_bytes,
            AssetKind::AudioWav,
            Some(48_000),
            Some(2),
        ),
    ];

    let policy = DedupPolicy {
        pool_root: "media/pool".to_owned(),
        strategy: CanonicalStrategy::PreferPoolRoot,
        require_same_kind: true,
        min_file_size_bytes: 1,
        exclude_peak_cache: true,
    };

    let plan = match plan_deduplication(&refs, &disk, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.to_string().is_empty(), "去重规划失败：{err}");
            return;
        }
    };

    assert_eq!(plan.groups.len(), 1);
    assert_eq!(plan.groups[0].canonical_path, "media/pool/kick_canon.wav");
    assert_eq!(
        plan.groups[0].duplicate_paths,
        vec!["imports/take1/kick.wav".to_owned()]
    );
    assert_eq!(plan.total_reclaimable_bytes, kick_bytes.len() as u64);
    assert_eq!(plan.skipped_peak_caches, 1);
    assert_eq!(plan.quick_collision_avoided, 1);

    let pool = match build_media_pool(&refs, &disk) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.to_string().is_empty(), "构建资产池失败：{err}");
            return;
        }
    };
    let applied = match apply_deduplication(&refs, &disk, &pool, &plan) {
        Ok(a) => a,
        Err(err) => {
            assert!(err.to_string().is_empty(), "应用去重失败：{err}");
            return;
        }
    };
    assert_eq!(applied.rewritten_count, 1);
    assert_eq!(
        applied.updated_refs[0].declared_path,
        "media/pool/kick_canon.wav"
    );
    assert!(audit_pool_invariants(&applied.updated_refs, &applied.pool_entries).is_ok());

    let (restored_refs, restored_pool) =
        match rollback_dedup(&applied.updated_refs, &applied.journal) {
            Ok(v) => v,
            Err(err) => {
                assert!(err.to_string().is_empty(), "回滚去重失败：{err}");
                return;
            }
        };
    assert_eq!(restored_refs[0].declared_path, "imports/take1/kick.wav");
    assert!(audit_pool_invariants(&restored_refs, &restored_pool).is_ok());
}

#[test]
fn relink_exact_checksum_and_rollback() {
    let vocal_bytes = b"lead-vocal-comp-take-07-audio-payload";
    let refs = vec![make_ref(
        "ref-vocal",
        "track-vocal",
        "media/vocals/old_lead.wav",
        vocal_bytes,
        AssetKind::AudioWav,
        Some(48_000),
        Some(1),
    )];
    let disk = vec![make_disk_asset(
        "archive/moved/renamed_take.wav",
        vocal_bytes,
        AssetKind::AudioWav,
        Some(48_000),
        Some(1),
        500,
    )];

    let policy = RelinkPolicy {
        allowed_roots: vec!["archive".to_owned()],
        enforce_allowed_roots: true,
        ..RelinkPolicy::default()
    };

    let plan = match plan_relink(&refs, &disk, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.to_string().is_empty(), "重连规划失败：{err}");
            return;
        }
    };
    assert_eq!(plan.summary.broken_refs, 1);
    assert_eq!(plan.summary.auto_relinked, 1);
    assert_eq!(plan.decisions[0].health, LinkHealth::Missing);
    assert_eq!(plan.decisions[0].status, RelinkStatus::AutoRelinked);
    assert_eq!(
        plan.decisions[0].chosen_confidence,
        Some(MatchConfidence::ExactChecksum)
    );
    assert_eq!(
        plan.decisions[0].target_path.as_deref(),
        Some("archive/moved/renamed_take.wav")
    );

    let applied = match apply_relink(&refs, &disk, &plan, &policy) {
        Ok(a) => a,
        Err(err) => {
            assert!(err.to_string().is_empty(), "应用重连失败：{err}");
            return;
        }
    };
    assert_eq!(applied.applied_count, 1);
    assert_eq!(
        applied.updated_refs[0].declared_path,
        "archive/moved/renamed_take.wav"
    );

    let restored = match rollback_relink(&applied.updated_refs, &applied.journal) {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty(), "回滚重连失败：{err}");
            return;
        }
    };
    assert_eq!(restored[0].declared_path, "media/vocals/old_lead.wav");
}

#[test]
fn relink_flags_ambiguity_and_enforces_allowed_roots() {
    let bass_bytes = b"bass-line-di-recording-frame-data-1234";
    let refs = vec![make_ref(
        "ref-bass",
        "track-bass",
        "media/bass/line_a.wav",
        bass_bytes,
        AssetKind::AudioWav,
        Some(48_000),
        Some(1),
    )];
    let disk = vec![
        make_disk_asset(
            "copy1/bass/line_a.wav",
            bass_bytes,
            AssetKind::AudioWav,
            Some(48_000),
            Some(1),
            100,
        ),
        make_disk_asset(
            "copy2/bass/line_a.wav",
            bass_bytes,
            AssetKind::AudioWav,
            Some(48_000),
            Some(1),
            200,
        ),
        make_disk_asset(
            "blocked/bass/line_a.wav",
            bass_bytes,
            AssetKind::AudioWav,
            Some(48_000),
            Some(1),
            999,
        ),
    ];

    let review_policy = RelinkPolicy {
        allowed_roots: vec!["copy1".to_owned(), "copy2".to_owned()],
        enforce_allowed_roots: true,
        ambiguous_policy: AmbiguousPolicy::FlagForReview,
        ..RelinkPolicy::default()
    };
    let review_plan = match plan_relink(&refs, &disk, &review_policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.to_string().is_empty(), "歧义重连规划失败：{err}");
            return;
        }
    };
    assert_eq!(review_plan.summary.ambiguous_conflicts, 1);
    assert_eq!(review_plan.decisions[0].candidates.len(), 2);

    let newest_policy = RelinkPolicy {
        allowed_roots: vec!["copy1".to_owned(), "copy2".to_owned()],
        enforce_allowed_roots: true,
        ambiguous_policy: AmbiguousPolicy::PreferNewest,
        ..RelinkPolicy::default()
    };
    let newest_plan = match plan_relink(&refs, &disk, &newest_policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.to_string().is_empty(), "最新候选重连规划失败：{err}");
            return;
        }
    };
    assert_eq!(newest_plan.summary.auto_relinked, 1);
    assert_eq!(
        newest_plan.decisions[0].target_path.as_deref(),
        Some("copy2/bass/line_a.wav")
    );
}

#[test]
fn fuzzy_matching_detects_missing_asset_for_manual_review() {
    assert!(name_similarity_permille("synth_pad_warm", "synth_pad_warms") >= 900);

    let ref_item = AssetReference {
        ref_id: "ref-pad".to_owned(),
        track_id: "t-pad".to_owned(),
        clip_id: "c-pad".to_owned(),
        kind: AssetKind::AudioWav,
        declared_path: "media/synth/synth_pad_warm.wav".to_owned(),
        expected_size_bytes: 0,
        expected_quick_hash: None,
        expected_sha256: None,
        sample_rate_hz: Some(48_000),
        channels: Some(2),
        frame_count: None,
        required: true,
    };
    let disk = vec![make_disk_asset(
        "media/synth/synth_pad_warms.wav",
        b"warm-pad-payload-data",
        AssetKind::AudioWav,
        Some(48_000),
        Some(2),
        10,
    )];

    let policy = RelinkPolicy {
        min_auto_relink_score: 720,
        fuzzy_min_similarity_permille: 650,
        ..RelinkPolicy::default()
    };
    let plan = match plan_relink(&[ref_item], &disk, &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.to_string().is_empty(), "模糊匹配规划失败：{err}");
            return;
        }
    };
    assert_eq!(plan.summary.manual_review, 1);
    assert_eq!(plan.decisions[0].status, RelinkStatus::NeedsManualReview);
    assert_eq!(
        plan.decisions[0].chosen_confidence,
        Some(MatchConfidence::FuzzyName)
    );
}

#[test]
fn checksum_mismatch_and_audit_summary_zh() {
    let original = b"original-guitar-riff-pcm-bytes";
    let corrupted = b"corrupt!-guitar-riff-pcm-bytes";
    let orphan = b"unused-foley-recording-payload";

    let refs = vec![
        make_ref(
            "r-ok",
            "t1",
            "media/guitar/riff.wav",
            original,
            AssetKind::AudioWav,
            Some(48_000),
            Some(2),
        ),
        make_ref(
            "r-miss",
            "t2",
            "media/fx/boom.wav",
            b"missing-fx",
            AssetKind::AudioWav,
            Some(48_000),
            Some(2),
        ),
    ];
    let disk = vec![
        make_disk_asset(
            "media/guitar/riff.wav",
            corrupted,
            AssetKind::AudioWav,
            Some(48_000),
            Some(2),
            50,
        ),
        make_disk_asset(
            "media/unused/foley.wav",
            orphan,
            AssetKind::AudioWav,
            Some(48_000),
            Some(2),
            50,
        ),
    ];

    let report = match run_asset_health_audit(
        &refs,
        &disk,
        &DedupPolicy::default(),
        &RelinkPolicy::default(),
    ) {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty(), "健康审计失败：{err}");
            return;
        }
    };
    assert_eq!(report.relink_plan.decisions[0].health, LinkHealth::Missing);
    assert_eq!(
        report.relink_plan.decisions[1].health,
        LinkHealth::ChecksumMismatch
    );
    assert_eq!(report.orphan_disk_paths.len(), 1);
    assert!(report.orphan_disk_paths.contains("media/unused/foley.wav"));
    assert_eq!(
        report.missing_required_refs,
        vec!["r-miss".to_owned(), "r-ok".to_owned()]
    );
    assert!(report.pool_valid);

    let summary = format_audit_summary_zh(&report);
    assert!(summary.contains("工程资产健康审计报告"));
    assert!(summary.contains("孤立磁盘资产：1 个"));
}
