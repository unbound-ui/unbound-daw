use std::collections::BTreeSet;

use super::{
    ArchiveMediaDependency, AudioFormatSpec, ConflictReason, HashAlgorithm, MediaDigest,
    RelinkMatchTier, RelinkOutcomeKind, RelinkPolicy, RelinkSpecError, ScannedMediaCandidate,
    TrackArchiveMediaIndex, compute_fnv1a_64_hex, compute_sha256_hex, execute_track_archive_relink,
    normalize_cross_platform_path, relative_path_similarity_bps,
};

fn require_ok<T, E: core::fmt::Display>(result: Result<T, E>) -> Result<T, String> {
    match result {
        Ok(val) => Ok(val),
        Err(err) => Err(format!("预期成功但返回错误：{err}")),
    }
}

fn require_err<T, E>(result: Result<T, E>) -> Result<E, String> {
    match result {
        Ok(_) => Err("预期返回错误但实际成功".to_string()),
        Err(err) => Ok(err),
    }
}

fn make_clips(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|s| (*s).to_string()).collect()
}

#[test]
fn test_sha256_and_fnv1a_reference_vectors() {
    assert_eq!(
        compute_sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        compute_sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(compute_fnv1a_64_hex(b""), "cbf29ce484222325");
    assert_eq!(compute_fnv1a_64_hex(b"foobar"), "85944171f73967e8");
}

#[test]
fn test_cross_platform_path_normalization_and_similarity() -> Result<(), String> {
    let win_path = require_ok(normalize_cross_platform_path(
        r"D:\Sessions\Album01\.\Audio\..\Audio\Vocals\Lead_01.WAV",
    ))?;
    assert!(win_path.was_absolute);
    assert_eq!(win_path.drive_prefix.as_deref(), Some("D:"));
    assert_eq!(
        win_path.normalized,
        "Sessions/Album01/Audio/Vocals/Lead_01.WAV"
    );
    assert_eq!(win_path.file_name, "Lead_01.WAV");
    assert_eq!(win_path.file_stem, "Lead_01");
    assert_eq!(win_path.extension, "wav");

    let posix_rel = require_ok(normalize_cross_platform_path(
        "../../Audio/Vocals/./Lead_01.wav",
    ))?;
    assert!(!posix_rel.was_absolute);
    assert_eq!(posix_rel.escaped_parent_depth, 2);
    assert_eq!(posix_rel.normalized, "../../Audio/Vocals/Lead_01.wav");

    let sim = relative_path_similarity_bps(&win_path, &posix_rel);
    assert_eq!(sim, 5_000);

    let err = require_err(normalize_cross_platform_path("   "))?;
    assert!(err.to_string().contains("无法归一化"));
    Ok(())
}

#[test]
fn test_index_validation_and_chinese_error_messages() -> Result<(), String> {
    let err_empty_archive = require_err(TrackArchiveMediaIndex::new(" ", "Audio"))?;
    assert!(
        err_empty_archive
            .to_string()
            .contains("归档清单标识不能为空")
    );

    let bad_digest = require_err(MediaDigest::new("m1", HashAlgorithm::Sha256, "1234", "v1"))?;
    assert!(bad_digest.to_string().contains("SHA-256"));
    assert!(bad_digest.to_string().contains("64 位"));

    let bad_hex = require_err(MediaDigest::new(
        "m1",
        HashAlgorithm::Fnv1a64,
        "zzzzzzzzzzzzzzzz",
        "v1",
    ))?;
    assert!(bad_hex.to_string().contains("非十六进制字符"));

    let mut index = require_ok(TrackArchiveMediaIndex::new("arch-01", "Project/Archive"))?;
    let format = AudioFormatSpec {
        sample_rate_hz: 48_000,
        channel_count: 2,
        frame_length: 480_000,
        bit_depth: Some(24),
    };
    let digest = require_ok(MediaDigest::new(
        "m1",
        HashAlgorithm::Sha256,
        &compute_sha256_hex(b"vocal-take-1"),
        "v1-original",
    ))?;
    let dep1 = require_ok(ArchiveMediaDependency::new(
        "m1",
        "track-vocal",
        make_clips(&["clip-1"]),
        "Audio/Vocals/Lead.wav",
        format,
        vec![digest.clone()],
        true,
    ))?;
    require_ok(index.insert_dependency(dep1))?;

    let dep_dup = require_ok(ArchiveMediaDependency::new(
        "m1",
        "track-vocal",
        make_clips(&["clip-2"]),
        "Audio/Vocals/Lead2.wav",
        format,
        vec![digest],
        true,
    ))?;
    let dup_err = require_err(index.insert_dependency(dep_dup))?;
    assert!(matches!(dup_err, RelinkSpecError::DuplicateMediaId(_)));
    assert!(dup_err.to_string().contains("重复的媒体标识"));

    let bad_rate = AudioFormatSpec {
        sample_rate_hz: 0,
        channel_count: 2,
        frame_length: 1000,
        bit_depth: None,
    };
    let rate_err = require_err(ArchiveMediaDependency::new(
        "m2",
        "track-bass",
        make_clips(&["clip-3"]),
        "Audio/Bass.wav",
        bad_rate,
        Vec::new(),
        false,
    ))?;
    assert!(rate_err.to_string().contains("采样率无效"));
    Ok(())
}

#[test]
fn test_relink_tier_priority_exact_hash_over_name_over_fuzzy() -> Result<(), String> {
    let mut index = require_ok(TrackArchiveMediaIndex::new("arch-priority", "ArchiveRoot"))?;
    let format = AudioFormatSpec {
        sample_rate_hz: 48_000,
        channel_count: 2,
        frame_length: 240_000,
        bit_depth: Some(24),
    };
    let sha_v2 = compute_sha256_hex(b"master-drum-stem-v2");
    let fnv_v1 = compute_fnv1a_64_hex(b"master-drum-stem-v1");

    let dep_hash = require_ok(ArchiveMediaDependency::new(
        "m-hash",
        "track-drums",
        make_clips(&["c1"]),
        r"Stems\Drums\Kick_Main.wav",
        format,
        vec![
            require_ok(MediaDigest::new(
                "m-hash",
                HashAlgorithm::Fnv1a64,
                &fnv_v1,
                "v1-legacy",
            ))?,
            require_ok(MediaDigest::new(
                "m-hash",
                HashAlgorithm::Sha256,
                &sha_v2,
                "v2-bounced",
            ))?,
        ],
        true,
    ))?;
    require_ok(index.insert_dependency(dep_hash))?;

    let dep_name = require_ok(ArchiveMediaDependency::new(
        "m-name",
        "track-guitar",
        make_clips(&["c2"]),
        "Stems/Guitar/Riff_Clean.wav",
        format,
        Vec::new(),
        true,
    ))?;
    require_ok(index.insert_dependency(dep_name))?;

    let dep_fuzzy = require_ok(ArchiveMediaDependency::new(
        "m-fuzzy",
        "track-synth",
        make_clips(&["c3"]),
        "Stems/Synth/Pad_Warm_01.wav",
        format,
        Vec::new(),
        false,
    ))?;
    require_ok(index.insert_dependency(dep_fuzzy))?;

    let candidates = vec![
        require_ok(ScannedMediaCandidate::new(
            "cand-name-same-as-hash",
            "Stems/Drums/Kick_Main.wav",
            format,
            Vec::new(),
            1_440_000,
            false,
        ))?,
        require_ok(ScannedMediaCandidate::new(
            "cand-fnv-only",
            "Moved/OldDrums/Kick_Renamed.wav",
            format,
            vec![require_ok(MediaDigest::new(
                "cand-fnv-only",
                HashAlgorithm::Fnv1a64,
                &fnv_v1,
                "scanned",
            ))?],
            1_440_000,
            false,
        ))?,
        require_ok(ScannedMediaCandidate::new(
            "cand-sha-renamed",
            "ArchiveBackup/CompletelyDifferentName.wav",
            format,
            vec![require_ok(MediaDigest::new(
                "cand-sha-renamed",
                HashAlgorithm::Sha256,
                &sha_v2,
                "scanned",
            ))?],
            1_440_000,
            false,
        ))?,
        require_ok(ScannedMediaCandidate::new(
            "cand-guitar-exact",
            "Recovery/Stems/Guitar/riff_clean.wav",
            format,
            Vec::new(),
            1_440_000,
            false,
        ))?,
        require_ok(ScannedMediaCandidate::new(
            "cand-synth-fuzzy",
            "Stems/Synth/Pad_Warm_02.wav",
            AudioFormatSpec {
                sample_rate_hz: 48_000,
                channel_count: 2,
                frame_length: 240_480,
                bit_depth: Some(24),
            },
            Vec::new(),
            1_442_880,
            false,
        ))?,
    ];

    let report = require_ok(execute_track_archive_relink(
        &index,
        &candidates,
        &RelinkPolicy::standard(),
    ))?;

    assert!(report.is_clean());
    assert!(!report.has_blocking_issues());
    assert_eq!(report.summary.total_dependencies, 3);
    assert_eq!(report.summary.relinked_count, 3);
    assert_eq!(report.summary.exact_hash_count, 1);
    assert_eq!(report.summary.exact_duration_and_name_count, 1);
    assert_eq!(report.summary.fuzzy_candidate_count, 1);

    let res_hash = match report.resolutions.get("m-hash") {
        Some(r) => r,
        None => return Err("缺少 m-hash 重链结果".to_string()),
    };
    assert_eq!(
        res_hash.selected_candidate_id.as_deref(),
        Some("cand-sha-renamed")
    );
    assert_eq!(res_hash.selected_tier, Some(RelinkMatchTier::ExactHash));

    let res_name = match report.resolutions.get("m-name") {
        Some(r) => r,
        None => return Err("缺少 m-name 重链结果".to_string()),
    };
    assert_eq!(
        res_name.selected_candidate_id.as_deref(),
        Some("cand-guitar-exact")
    );
    assert_eq!(
        res_name.selected_tier,
        Some(RelinkMatchTier::ExactDurationAndName)
    );

    let res_fuzzy = match report.resolutions.get("m-fuzzy") {
        Some(r) => r,
        None => return Err("缺少 m-fuzzy 重链结果".to_string()),
    };
    assert_eq!(
        res_fuzzy.selected_candidate_id.as_deref(),
        Some("cand-synth-fuzzy")
    );
    assert_eq!(
        res_fuzzy.selected_tier,
        Some(RelinkMatchTier::FuzzyCandidate)
    );
    Ok(())
}

#[test]
fn test_relink_conflict_and_missing_placeholder_audit_report() -> Result<(), String> {
    let mut index = require_ok(TrackArchiveMediaIndex::new("arch-audit", "Project"))?;
    let format = AudioFormatSpec {
        sample_rate_hz: 44_100,
        channel_count: 1,
        frame_length: 88_200,
        bit_depth: Some(16),
    };
    let shared_sha = compute_sha256_hex(b"duplicate-audio-bytes");

    let dep_conflict = require_ok(ArchiveMediaDependency::new(
        "m-conflict",
        "track-1",
        make_clips(&["clip-a", "clip-b"]),
        "Audio/FX/Riser.wav",
        format,
        vec![require_ok(MediaDigest::new(
            "m-conflict",
            HashAlgorithm::Sha256,
            &shared_sha,
            "v1",
        ))?],
        true,
    ))?;
    require_ok(index.insert_dependency(dep_conflict))?;

    let dep_missing = require_ok(ArchiveMediaDependency::new(
        "m-missing",
        "track-2",
        make_clips(&["clip-c"]),
        "Audio/Vox/MissingTake.wav",
        format,
        Vec::new(),
        true,
    ))?;
    require_ok(index.insert_dependency(dep_missing))?;

    let candidates = vec![
        require_ok(ScannedMediaCandidate::new(
            "dup-a",
            "DiskA/Audio/FX/Riser.wav",
            format,
            vec![require_ok(MediaDigest::new(
                "dup-a",
                HashAlgorithm::Sha256,
                &shared_sha,
                "scan",
            ))?],
            176_400,
            false,
        ))?,
        require_ok(ScannedMediaCandidate::new(
            "dup-b",
            "DiskB/Audio/FX/Riser.wav",
            format,
            vec![require_ok(MediaDigest::new(
                "dup-b",
                HashAlgorithm::Sha256,
                &shared_sha,
                "scan",
            ))?],
            176_400,
            false,
        ))?,
        require_ok(ScannedMediaCandidate::new(
            "stub-only",
            "Audio/Vox/MissingTake.wav",
            format,
            Vec::new(),
            0,
            true,
        ))?,
    ];

    let report = require_ok(execute_track_archive_relink(
        &index,
        &candidates,
        &RelinkPolicy::standard(),
    ))?;

    assert!(!report.is_clean());
    assert!(report.has_blocking_issues());
    assert_eq!(report.summary.conflict_count, 1);
    assert_eq!(report.summary.missing_count, 1);
    assert_eq!(report.summary.placeholder_count, 2);
    assert_eq!(report.summary.required_unresolved_count, 2);

    let conflict_res = match report.resolutions.get("m-conflict") {
        Some(r) => r,
        None => return Err("缺少 m-conflict 审计项".to_string()),
    };
    assert_eq!(conflict_res.outcome, RelinkOutcomeKind::Conflict);
    assert_eq!(
        conflict_res.conflict_reason,
        Some(ConflictReason::MultipleExactHashCandidates)
    );
    assert!(conflict_res.placeholder.is_some());

    let missing_res = match report.resolutions.get("m-missing") {
        Some(r) => r,
        None => return Err("缺少 m-missing 审计项".to_string()),
    };
    assert_eq!(missing_res.outcome, RelinkOutcomeKind::Missing);
    let placeholder = match &missing_res.placeholder {
        Some(p) => p,
        None => return Err("缺失媒体未生成占位符".to_string()),
    };
    assert_eq!(placeholder.placeholder_id, "offline-placeholder::m-missing");
    assert!(placeholder.affected_clip_ids.contains("clip-c"));

    let summary_text = report.render_audit_summary_zh();
    assert!(summary_text.contains("重链冲突 1"));
    assert!(summary_text.contains("缺失占位 1"));
    Ok(())
}

#[test]
fn test_strict_hash_only_policy_rejects_fuzzy_and_validates_thresholds() -> Result<(), String> {
    let mut bad_policy = RelinkPolicy::standard();
    bad_policy.fuzzy_min_score_bps = 0;
    let err = require_err(bad_policy.validate())?;
    assert!(err.to_string().contains("模糊匹配最低分阈值"));

    let mut index = require_ok(TrackArchiveMediaIndex::new("arch-strict", "Root"))?;
    let format = AudioFormatSpec {
        sample_rate_hz: 48_000,
        channel_count: 2,
        frame_length: 96_000,
        bit_depth: Some(24),
    };
    let dep = require_ok(ArchiveMediaDependency::new(
        "m-strict",
        "track-piano",
        make_clips(&["c-piano"]),
        "Audio/Piano_Take1.wav",
        format,
        Vec::new(),
        false,
    ))?;
    require_ok(index.insert_dependency(dep))?;

    let cand = require_ok(ScannedMediaCandidate::new(
        "cand-similar",
        "Audio/Piano_Take2.wav",
        format,
        Vec::new(),
        576_000,
        false,
    ))?;

    let report = require_ok(execute_track_archive_relink(
        &index,
        &[cand],
        &RelinkPolicy::strict_hash_only(),
    ))?;
    assert_eq!(report.summary.missing_count, 1);
    assert_eq!(report.summary.relinked_count, 0);
    assert!(!report.has_blocking_issues());
    Ok(())
}
