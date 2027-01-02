use super::*;

fn sample_fingerprint(tag: u8, duration_ms: u64, sample_rate_hz: u32) -> MediaFingerprint {
    let payload: Vec<u8> = (0u8..128u8).map(|i| i.wrapping_add(tag)).collect();
    match MediaFingerprint::from_bytes_and_meta(
        &payload,
        duration_ms,
        sample_rate_hz,
        2,
        MediaContainerFormat::Wav,
    ) {
        Ok(fp) => fp,
        Err(err) => fallback_fp(err),
    }
}

fn fallback_fp(_err: RelinkSpecError) -> MediaFingerprint {
    MediaFingerprint {
        size_bytes: 128,
        partial_head_hash: 0,
        partial_tail_hash: 0,
        duration_ms: 0,
        sample_rate_hz: 48000,
        channels: 2,
        format: MediaContainerFormat::Wav,
    }
}

#[test]
fn test_normalize_path_windows_and_segments() {
    assert_eq!(
        normalize_path(r"D:\Projects\\Song\.\Audio\..\Stems\kick.wav"),
        Ok("D:/Projects/Song/Stems/kick.wav".to_string())
    );
    assert_eq!(
        normalize_path("Audio/./Takes/vocal.flac"),
        Ok("Audio/Takes/vocal.flac".to_string())
    );
    assert_eq!(
        normalize_path("/root/../escape.wav"),
        Ok("/escape.wav".to_string())
    );
    assert!(matches!(
        normalize_path("/root/../../escape.wav"),
        Err(RelinkSpecError::PathTraversalDetected(_))
    ));
    assert_eq!(normalize_path("   "), Err(RelinkSpecError::EmptyPath));
}

#[test]
fn test_format_detection_and_name_split() {
    assert_eq!(
        detect_container_format("/a/b/c.WAV"),
        MediaContainerFormat::Wav
    );
    assert_eq!(
        detect_container_format("d:\\x\\track.flac"),
        MediaContainerFormat::Flac
    );
    assert_eq!(
        detect_container_format("song.aiff"),
        MediaContainerFormat::Aiff
    );
    assert_eq!(
        detect_container_format("voice.opus"),
        MediaContainerFormat::Ogg
    );
    assert_eq!(
        detect_container_format("demo.mp3"),
        MediaContainerFormat::Mp3
    );
    assert_eq!(
        detect_container_format("notes.txt"),
        MediaContainerFormat::Unknown
    );

    assert_eq!(
        split_stem_and_ext("bass_line.FLAC"),
        ("bass_line".to_string(), "flac".to_string())
    );
    assert_eq!(strip_copy_suffix("kick_01 (2)"), "kick_01");
    assert_eq!(strip_copy_suffix("snare_copy"), "snare");
}

#[test]
fn test_levenshtein_and_similarity() {
    assert_eq!(levenshtein_distance("kick", "kick"), 0);
    assert_eq!(levenshtein_distance("kick", "kicks"), 1);
    assert!(normalized_name_similarity("kick_01.wav", "kick_01 (1).wav") > 0.99);
    assert!(normalized_name_similarity("guitar_lead.wav", "guitar_led.wav") > 0.85);
    assert!(normalized_name_similarity("piano.wav", "drums.wav") < 0.5);
}

#[test]
fn test_path_suffix_overlap_and_substitution() {
    let overlap = compute_path_suffix_overlap(
        "/old/studio/session/Audio/kick.wav",
        "/new/disk/session/Audio/kick.wav",
    );
    assert!(overlap >= 0.6);

    let rules = vec![PathSubstitutionRule {
        old_prefix: "D:/OldStudio".to_string(),
        new_prefix: "/Volumes/NewStudio".to_string(),
        case_insensitive: true,
    }];
    let replaced = apply_substitution_rules("d:\\oldstudio\\Audio\\kick.wav", &rules);
    assert_eq!(
        replaced,
        Some("/Volumes/NewStudio/Audio/kick.wav".to_string())
    );
}

#[test]
fn test_exact_fingerprint_auto_relink() {
    let fp = sample_fingerprint(7, 4000, 48000);
    let entry = OfflineMediaEntry::new(
        "m-1",
        "D:/OldStudio/Session/Audio/kick.wav",
        Some("Audio/kick.wav".to_string()),
        fp.clone(),
        true,
    );
    assert!(entry.is_ok());
    let entry = match entry {
        Ok(e) => e,
        Err(_) => return,
    };

    let cand = CandidateMediaFile::new("/Volumes/New/Session/Audio/kick.wav", fp);
    assert!(cand.is_ok());
    let cand = match cand {
        Ok(c) => c,
        Err(_) => return,
    };

    let policy = RelinkPolicy::default();
    let decision = relink_single_entry(&entry, Some("/Volumes/New/Session"), &[cand], &policy);
    assert!(decision.is_ok());
    if let Ok(d) = decision {
        assert_eq!(d.status, RelinkStatus::Linked);
        assert_eq!(
            d.selected_path.as_deref(),
            Some("/Volumes/New/Session/Audio/kick.wav")
        );
        assert_eq!(d.strategy, Some(ResolutionStrategy::ProjectRelative));
        assert_eq!(
            d.top_candidates[0].confidence,
            MatchConfidence::ExactFingerprint
        );
    }
}

#[test]
fn test_ambiguity_detection_and_batch_summary() {
    let fp = sample_fingerprint(42, 3000, 48000);
    let entry = match OfflineMediaEntry::new(
        "m-amb",
        "/old/proj/Audio/snare.wav",
        None,
        fp.clone(),
        true,
    ) {
        Ok(e) => e,
        Err(_) => return,
    };
    let c1 = match CandidateMediaFile::new("/new/a/Audio/snare.wav", fp.clone()) {
        Ok(c) => c,
        Err(_) => return,
    };
    let c2 = match CandidateMediaFile::new("/new/b/Audio/snare.wav", fp) {
        Ok(c) => c,
        Err(_) => return,
    };

    let skip_policy = RelinkPolicy::default();
    let summary = relink_batch(
        &[entry.clone()],
        None,
        &[c1.clone(), c2.clone()],
        &skip_policy,
    );
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.total_entries, 1);
        assert_eq!(s.ambiguous_count, 1);
        assert_eq!(s.linked_count, 0);
        assert!(build_relink_map(&s).is_empty());
        assert!(compute_missing_required_ids(&[entry.clone()], &s).contains("m-amb"));
    }

    let keep_best_policy = RelinkPolicy {
        batch_policy: BatchFailurePolicy::KeepBestScore,
        ..RelinkPolicy::default()
    };
    let best_summary = relink_batch(&[entry], None, &[c1, c2], &keep_best_policy);
    assert!(best_summary.is_ok());
    if let Ok(s) = best_summary {
        assert_eq!(s.linked_count, 1);
        assert_eq!(s.ambiguous_count, 0);
    }
}

#[test]
fn test_policy_validation_and_chinese_errors() {
    let invalid = RelinkPolicy {
        auto_relink_threshold: 1.5,
        ..RelinkPolicy::default()
    };
    let err = invalid.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("匹配阈值"));
    }

    let zero_weights = FuzzyMatchWeights {
        fingerprint_hash_weight: 0.0,
        size_weight: 0.0,
        duration_weight: 0.0,
        name_similarity_weight: 0.0,
        path_suffix_weight: 0.0,
        metadata_weight: 0.0,
    };
    assert_eq!(
        zero_weights.normalized(),
        Err(RelinkSpecError::InvalidWeightSum)
    );
}

#[test]
fn test_search_roots_and_duplicate_checks() {
    assert_eq!(
        validate_search_roots(&[]),
        Err(RelinkSpecError::EmptySearchRoot)
    );
    let roots = validate_search_roots(&[r"D:\Audio\Pool\".to_string()]);
    assert_eq!(roots, Ok(vec!["D:/Audio/Pool".to_string()]));

    let fp = sample_fingerprint(9, 1200, 44100);
    let e1 = match OfflineMediaEntry::new("dup", "/a/x.wav", None, fp.clone(), false) {
        Ok(e) => e,
        Err(_) => return,
    };
    let e2 = match OfflineMediaEntry::new("dup", "/b/y.wav", None, fp, false) {
        Ok(e) => e,
        Err(_) => return,
    };
    let res = relink_batch(&[e1, e2], None, &[], &RelinkPolicy::default());
    assert!(matches!(res, Err(RelinkSpecError::DuplicateMediaId(_))));
}

#[test]
fn test_lookup_decision_missing_id() {
    let summary = RelinkBatchSummary {
        total_entries: 0,
        linked_count: 0,
        manual_confirm_count: 0,
        ambiguous_count: 0,
        missing_count: 0,
        decisions: BTreeMap::new(),
        used_target_paths: BTreeSet::new(),
    };
    assert!(matches!(
        lookup_decision(&summary, "non-existent"),
        Err(RelinkSpecError::MediaNotFound(_))
    ));
}
