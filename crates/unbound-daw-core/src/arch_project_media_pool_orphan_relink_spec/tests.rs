use super::{
    AssetId, AudioFormatSignature, CandidateFileRecord, CandidateSourceKind, ContentHash64,
    MatchTier, MediaPoolState, OrphanAssetRecord, OrphanRelinkError, PlaceholderStrategy,
    RelinkDecision, RelinkPolicyConfig, normalize_media_path, plan_batch_relink,
    resolve_orphan_asset, validate_export_readiness,
};

fn sample_format(frames: u64) -> AudioFormatSignature {
    AudioFormatSignature {
        sample_rate_hz: 48_000,
        channels: 2,
        bit_depth: 24,
        frame_count: frames,
    }
}

fn sample_orphan(id: u64, name: &str, path: &str, full_hash: Option<u64>) -> OrphanAssetRecord {
    OrphanAssetRecord {
        asset_id: AssetId(id),
        logical_name: name.to_string(),
        original_path: path.to_string(),
        file_size_bytes: 2_048_000,
        partial_hash: ContentHash64(0x1111_2222_3333_4444),
        full_hash: full_hash.map(ContentHash64),
        format: sample_format(48_000),
        project_ref_count: 3,
        last_known_epoch_ms: 1_700_000_000_000,
    }
}

fn sample_candidate(
    id: u64,
    source_kind: CandidateSourceKind,
    path: &str,
    file_name: &str,
    partial: u64,
    full: Option<u64>,
) -> CandidateFileRecord {
    CandidateFileRecord {
        candidate_id: id,
        source_kind,
        normalized_path: path.to_string(),
        file_name: file_name.to_string(),
        file_size_bytes: 2_048_000,
        partial_hash: ContentHash64(partial),
        full_hash: full.map(ContentHash64),
        format: sample_format(48_000),
        modified_epoch_ms: 1_700_000_001_000,
        readable: true,
        is_symlink_escape: false,
    }
}

#[test]
fn hex_hash_roundtrip_and_invalid_rejected() {
    let computed = ContentHash64::from_bytes(b"unbound-daw-media");
    let hex = computed.to_hex();
    let parsed = ContentHash64::from_hex(&hex);
    assert_eq!(parsed, Ok(computed));
    let invalid = ContentHash64::from_hex("zzzz");
    assert!(matches!(invalid, Err(OrphanRelinkError::InvalidHexHash(_))));
}

#[test]
fn path_normalization_collapses_dots_and_separators() {
    let normalized = normalize_media_path(r"D:\Studio\Project\..\Project\Media\.\kick.wav");
    assert_eq!(
        normalized,
        Ok("D:/Studio/Project/Media/kick.wav".to_string())
    );
}

#[test]
fn exact_full_hash_auto_relinks_by_source_priority() {
    let orphan = sample_orphan(
        1,
        "主鼓",
        "/proj/media/kick.wav",
        Some(0xaaaa_bbbb_cccc_dddd),
    );
    let backup = sample_candidate(
        10,
        CandidateSourceKind::SiblingBackupFolder,
        "/backup/kick.wav",
        "kick.wav",
        0x1111_2222_3333_4444,
        Some(0xaaaa_bbbb_cccc_dddd),
    );
    let project = sample_candidate(
        11,
        CandidateSourceKind::ProjectMediaFolder,
        "/proj/media/kick.wav",
        "kick.wav",
        0x1111_2222_3333_4444,
        Some(0xaaaa_bbbb_cccc_dddd),
    );
    let policy = RelinkPolicyConfig::default();
    let result = resolve_orphan_asset(&orphan, &[backup, project], &policy);
    assert!(matches!(
        result,
        Ok(RelinkDecision::RelinkedAuto {
            candidate_id: 11,
            tier: MatchTier::ExactFullHash,
            source_kind: CandidateSourceKind::ProjectMediaFolder,
            ..
        })
    ));
}

#[test]
fn ambiguous_equal_priority_full_hash_requires_manual_review() {
    let orphan = sample_orphan(
        2,
        "军鼓",
        "/proj/media/snare.wav",
        Some(0x9999_8888_7777_6666),
    );
    let c1 = sample_candidate(
        20,
        CandidateSourceKind::UserSearchRoot,
        "/root_a/snare.wav",
        "snare.wav",
        0x1111_2222_3333_4444,
        Some(0x9999_8888_7777_6666),
    );
    let c2 = sample_candidate(
        21,
        CandidateSourceKind::UserSearchRoot,
        "/root_b/snare.wav",
        "snare.wav",
        0x1111_2222_3333_4444,
        Some(0x9999_8888_7777_6666),
    );
    let policy = RelinkPolicyConfig::default();
    let result = resolve_orphan_asset(&orphan, &[c1, c2], &policy);
    assert!(matches!(
        result,
        Ok(RelinkDecision::NeedsManualReview {
            ambiguous: true,
            ..
        })
    ));
}

#[test]
fn symlink_escape_and_unreadable_candidates_are_ignored() {
    let orphan = sample_orphan(
        3,
        "贝斯",
        "/proj/media/bass.wav",
        Some(0x1234_5678_9abc_def0),
    );
    let mut escaped = sample_candidate(
        30,
        CandidateSourceKind::ProjectMediaFolder,
        "/proj/media/bass.wav",
        "bass.wav",
        0x1111_2222_3333_4444,
        Some(0x1234_5678_9abc_def0),
    );
    escaped.is_symlink_escape = true;
    let mut unreadable = sample_candidate(
        31,
        CandidateSourceKind::SiblingBackupFolder,
        "/backup/bass.wav",
        "bass.wav",
        0x1111_2222_3333_4444,
        Some(0x1234_5678_9abc_def0),
    );
    unreadable.readable = false;
    let policy = RelinkPolicyConfig::default();
    let report = plan_batch_relink(&[orphan], &[escaped, unreadable], &policy);
    match report {
        Ok(rep) => {
            assert_eq!(rep.placeholder_count, 1);
            assert_eq!(rep.rejected_symlink_count, 1);
            assert_eq!(rep.rejected_unreadable_count, 1);
            if let Some(decision) = rep.decisions.get(&AssetId(3)) {
                assert_eq!(
                    decision.resulting_state(),
                    MediaPoolState::PlaceholderActive
                );
            } else {
                assert!(false);
            }
        }
        Err(_) => assert!(false),
    }
}

#[test]
fn missing_asset_block_export_policy_fails_fast() {
    let orphan = sample_orphan(4, "人声", "/proj/media/vocal.wav", None);
    let mut policy = RelinkPolicyConfig::default();
    policy.placeholder_fallback = PlaceholderStrategy::BlockExportFailFast;
    let report = plan_batch_relink(&[orphan], &[], &policy);
    match report {
        Ok(rep) => {
            let check = validate_export_readiness(&rep);
            assert!(matches!(
                check,
                Err(OrphanRelinkError::ExportBlockedByOfflineAssets(1))
            ));
        }
        Err(_) => assert!(false),
    }
}

#[test]
fn batch_relink_is_deterministic_regardless_of_input_order() {
    let o1 = sample_orphan(
        10,
        "吉他",
        "/proj/media/gtr.wav",
        Some(0x0101_0101_0101_0101),
    );
    let mut o2 = sample_orphan(20, "钢琴", "/proj/media/piano.wav", None);
    o2.partial_hash = ContentHash64(0xdead_beef_cafe_babe);
    let c1 = sample_candidate(
        100,
        CandidateSourceKind::ProjectMediaFolder,
        "/proj/media/gtr.wav",
        "gtr.wav",
        0x1111_2222_3333_4444,
        Some(0x0101_0101_0101_0101),
    );
    let policy = RelinkPolicyConfig::default();
    let r1 = plan_batch_relink(&[o1.clone(), o2.clone()], &[c1.clone()], &policy);
    let r2 = plan_batch_relink(&[o2, o1], &[c1], &policy);
    match (r1, r2) {
        (Ok(a), Ok(b)) => {
            assert_eq!(a.digest_hex, b.digest_hex);
            assert_eq!(a.auto_relinked_count, 1);
            assert_eq!(a.placeholder_count, 1);
        }
        _ => assert!(false),
    }
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = OrphanRelinkError::DuplicateAssetId(42);
    let msg = err.message_zh();
    assert!(msg.contains("重复"));
    assert!(msg.contains("42"));
    assert_eq!(err.to_string(), msg);
}
