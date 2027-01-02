use super::{
    CandidateFileRecord, MediaAssetKind, MediaFingerprint, MediaPoolRelinkPlanner,
    MissingMediaEntry, RelinkCandidateStatus, RelinkError, RelinkMatchStrategy,
    RelinkOperationStatus, RelinkPolicy, extract_filename_lower, normalize_media_path,
};

fn make_fp(
    sha_char: char,
    head_char: char,
    tail_char: char,
    size: u64,
    dur: u64,
) -> MediaFingerprint {
    MediaFingerprint {
        byte_size: size,
        full_sha256_hex: std::iter::repeat_n(sha_char, 64).collect(),
        head_hash_hex: std::iter::repeat_n(head_char, 16).collect(),
        tail_hash_hex: std::iter::repeat_n(tail_char, 16).collect(),
        duration_ms: dur,
        sample_rate_hz: 48_000,
        channel_count: 2,
    }
}

#[test]
fn normalize_and_reject_traversal() {
    let ok = normalize_media_path("D:\\Samples\\Kick_01.wav", true);
    assert_eq!(ok.as_deref(), Ok("D:/Samples/Kick_01.wav"));
    assert_eq!(
        extract_filename_lower("D:/Samples/Kick_01.wav"),
        "kick_01.wav"
    );

    let bad = normalize_media_path("D:/Samples/../Secret/Kick_01.wav", false);
    assert!(matches!(bad, Err(RelinkError::PathTraversalRejected(_))));
}

#[test]
fn exact_fingerprint_relinks_even_when_renamed() -> Result<(), RelinkError> {
    let mut planner = MediaPoolRelinkPlanner::new(RelinkPolicy::default_strict())?;
    planner.add_search_root("/audio/archive")?;

    let entry = MissingMediaEntry::new(
        "asset-01",
        "主底鼓",
        MediaAssetKind::Audio,
        "/old/drums/kick_old.wav",
        make_fp('a', '1', '2', 4096, 1200),
        5,
    )?;
    planner.register_missing_entry(entry)?;

    let cand = CandidateFileRecord::new(
        "/audio/archive/drums/kick_renamed.wav",
        MediaAssetKind::Audio,
        make_fp('a', '1', '2', 4096, 1200),
        1_700_000_000,
    )?;
    planner.index_candidate(cand)?;

    let (decisions, summary) = planner.build_plan()?;
    assert_eq!(decisions.len(), 1);
    assert_eq!(decisions[0].status, RelinkOperationStatus::Linked);
    assert_eq!(
        decisions[0].selected_strategy,
        Some(RelinkMatchStrategy::ExactFingerprint)
    );
    assert_eq!(decisions[0].confidence_score, Some(100));
    assert_eq!(summary.exact_match_count, 1);
    assert_eq!(summary.total_references_recovered, 5);
    assert_eq!(summary.total_references_unresolved, 0);
    Ok(())
}

#[test]
fn partial_hash_and_filename_duration_balanced_policy() -> Result<(), RelinkError> {
    let mut planner = MediaPoolRelinkPlanner::new(RelinkPolicy::default_balanced())?;
    planner.add_search_root("/pool")?;

    let e1 = MissingMediaEntry::new(
        "asset-partial",
        "军鼓",
        MediaAssetKind::Audio,
        "/old/snare.wav",
        make_fp('b', '3', '4', 8192, 800),
        2,
    )?;
    let e2 = MissingMediaEntry::new(
        "asset-meta",
        "贝斯循环",
        MediaAssetKind::Audio,
        "/old/bass_loop.wav",
        make_fp('c', '5', '6', 16384, 4000),
        3,
    )?;
    planner.register_missing_entry(e1)?;
    planner.register_missing_entry(e2)?;

    let c1 = CandidateFileRecord::new(
        "/pool/snare_copy.wav",
        MediaAssetKind::Audio,
        make_fp('d', '3', '4', 8192, 800),
        1_700_000_100,
    )?;
    let c2 = CandidateFileRecord::new(
        "/pool/BASS_LOOP.WAV",
        MediaAssetKind::Audio,
        make_fp('e', '7', '8', 16999, 4020),
        1_700_000_200,
    )?;
    planner.index_candidate(c1)?;
    planner.index_candidate(c2)?;

    let (decisions, summary) = planner.build_plan()?;
    assert_eq!(decisions.len(), 2);
    assert_eq!(summary.linked_count, 2);
    assert_eq!(summary.probable_match_count, 2);
    assert_eq!(summary.total_references_recovered, 5);
    Ok(())
}

#[test]
fn ambiguous_candidates_produce_conflict_and_allow_manual_override() -> Result<(), RelinkError> {
    let mut planner = MediaPoolRelinkPlanner::new(RelinkPolicy::default_balanced())?;
    planner.add_search_root("/library")?;

    let entry = MissingMediaEntry::new(
        "asset-dup",
        "人声干声",
        MediaAssetKind::Audio,
        "/old/vocal.wav",
        make_fp('9', 'a', 'b', 5000, 3000),
        4,
    )?;
    planner.register_missing_entry(entry)?;

    let c1 = CandidateFileRecord::new(
        "/library/disk1/vocal.wav",
        MediaAssetKind::Audio,
        make_fp('9', 'a', 'b', 5000, 3000),
        10,
    )?;
    let c2 = CandidateFileRecord::new(
        "/library/disk2/vocal.wav",
        MediaAssetKind::Audio,
        make_fp('9', 'a', 'b', 5000, 3000),
        20,
    )?;
    planner.index_candidate(c1)?;
    planner.index_candidate(c2)?;

    let (decisions, summary) = planner.build_plan()?;
    assert_eq!(decisions[0].status, RelinkOperationStatus::Conflict);
    assert_eq!(
        decisions[0].candidates[0].status,
        RelinkCandidateStatus::AmbiguousMatch
    );
    assert_eq!(summary.conflict_count, 1);

    planner.apply_manual_override("asset-dup", "/library/disk2/vocal.wav")?;
    let (after, after_summary) = planner.build_plan()?;
    assert_eq!(after[0].status, RelinkOperationStatus::Linked);
    assert_eq!(
        after[0].selected_path.as_deref(),
        Some("/library/disk2/vocal.wav")
    );
    assert_eq!(after_summary.linked_count, 1);
    assert_eq!(after_summary.conflict_count, 0);
    Ok(())
}

#[test]
fn validation_and_skip_and_outside_root_guards() -> Result<(), RelinkError> {
    let mut bad_policy = RelinkPolicy::default_strict();
    bad_policy.min_confidence_score = 101;
    assert_eq!(bad_policy.validate(), Err(RelinkError::InvalidThreshold));

    let mut planner = MediaPoolRelinkPlanner::new(RelinkPolicy::default_strict())?;
    planner.add_search_root("/safe/root")?;
    let outside = CandidateFileRecord::new(
        "/other/place/a.wav",
        MediaAssetKind::Audio,
        make_fp('f', '1', '2', 100, 100),
        1,
    )?;
    assert!(matches!(
        planner.index_candidate(outside),
        Err(RelinkError::CandidateOutsideSearchRoots(_))
    ));

    let entry = MissingMediaEntry::new(
        "asset-skip",
        "环境音效",
        MediaAssetKind::Audio,
        "/old/amb.wav",
        make_fp('f', '9', '8', 2048, 2500),
        1,
    )?;
    planner.register_missing_entry(entry)?;
    planner.skip_asset("asset-skip", "暂不需要该轨道")?;
    let (_d, s) = planner.build_plan()?;
    assert_eq!(s.skipped_count, 1);
    assert_eq!(s.total_references_unresolved, 1);
    Ok(())
}
