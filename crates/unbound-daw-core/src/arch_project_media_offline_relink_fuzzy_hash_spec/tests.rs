use super::{
    DiskCandidate, FuzzyFingerprint, MatchPolicy, MatchTier, MediaKind, MediaRef, NormalizedPath,
    PathRemapRule, RelinkError, RelinkRegistry, RelinkStatus, compute_hex_digest, compute_shingles,
    compute_simhash64, hamming_distance_u64, jaccard_similarity, normalized_levenshtein,
};
use std::collections::BTreeSet;

fn make_fp(
    seed_bytes: &[u8],
    sr: u32,
    ch: u16,
    dur_ms: u64,
) -> Result<FuzzyFingerprint, RelinkError> {
    FuzzyFingerprint::from_bytes(seed_bytes, sr, ch, dur_ms, 8, 64)
}

#[test]
fn path_normalizer_handles_windows_and_unix_paths() -> Result<(), RelinkError> {
    let win = NormalizedPath::parse(r" d:\Audio\Stems\.\Drums\..\Kick_01.WAV ", "path")?;
    assert_eq!(win.canonical(), "D:/Audio/Stems/Kick_01.WAV");
    assert_eq!(win.file_name(), "Kick_01.WAV");
    assert_eq!(win.stem(), "Kick_01");
    assert_eq!(win.extension(), "wav");

    let unix = NormalizedPath::parse("/Volumes/Studio/Audio/Stems/Kick_01.wav", "path")?;
    assert_eq!(win.trailing_folder_overlap(&unix), 2);
    Ok(())
}

#[test]
fn remap_rules_prefer_longest_prefix_and_respect_boundary() -> Result<(), RelinkError> {
    let mut reg = RelinkRegistry::new(MatchPolicy::default_strict())?;
    let short_rule = PathRemapRule::new("r_short", "D:/Audio", "/mnt/audio_short", 10, true)?;
    let long_rule = PathRemapRule::new("r_long", "D:/Audio/Stems", "/mnt/studio/stems", 5, true)?;
    let trap_rule = PathRemapRule::new("r_trap", "D:/Aud", "/mnt/wrong", 99, true)?;
    reg.add_rule(short_rule)?;
    reg.add_rule(long_rule)?;
    reg.add_rule(trap_rule)?;

    let path = NormalizedPath::parse(r"d:\audio\stems\bass\sub.wav", "original_path")?;
    let mapped = reg.resolve_remapped_paths(&path);
    assert_eq!(mapped.len(), 2);
    assert_eq!(mapped[0].0, "r_long");
    assert_eq!(mapped[0].1, "/mnt/studio/stems/bass/sub.wav");
    assert_eq!(mapped[1].0, "r_short");
    assert_eq!(mapped[1].1, "/mnt/audio_short/stems/bass/sub.wav");

    reg.set_rule_enabled("r_long", false)?;
    let after_disable = reg.resolve_remapped_paths(&path);
    assert_eq!(after_disable.len(), 1);
    assert_eq!(after_disable[0].0, "r_short");
    Ok(())
}

#[test]
fn validation_errors_emit_chinese_messages() {
    let err_empty = MediaRef::new(
        "  ",
        "/tmp/a.wav",
        MediaKind::Audio,
        FuzzyFingerprint::new(
            compute_hex_digest(b"abc"),
            1,
            BTreeSet::new(),
            3,
            48000,
            2,
            1000,
        )
        .unwrap_or_else(|e| {
            let msg = e.to_string();
            assert!(!msg.is_empty());
            FuzzyFingerprint {
                exact_digest_hex: "0".repeat(64),
                simhash64: 0,
                shingles: BTreeSet::new(),
                byte_size: 0,
                sample_rate_hz: 48000,
                channels: 2,
                duration_ms: 1000,
            }
        }),
    );
    assert!(matches!(err_empty, Err(RelinkError::EmptyMediaId)));
    if let Err(e) = err_empty {
        assert!(e.to_string().contains("媒体标识"));
    }

    let bad_len = FuzzyFingerprint::new("abcd", 0, BTreeSet::new(), 10, 48000, 2, 1000);
    assert!(matches!(
        bad_len,
        Err(RelinkError::InvalidHashLength { actual: 4 })
    ));

    let bad_char = FuzzyFingerprint::new("z".repeat(64), 0, BTreeSet::new(), 10, 48000, 2, 1000);
    assert!(matches!(
        bad_char,
        Err(RelinkError::InvalidHashChar { ch: 'z' })
    ));

    let bad_win = compute_shingles(b"sample audio bytes", 0, 8);
    assert!(matches!(
        bad_win,
        Err(RelinkError::InvalidWindowSize { window: 0 })
    ));
}

#[test]
fn policy_validation_rejects_out_of_range_thresholds() {
    let mut p = MatchPolicy::default_strict();
    p.min_jaccard_ratio = 1.2;
    assert!(matches!(
        RelinkRegistry::new(p),
        Err(RelinkError::InvalidThreshold {
            name: "min_jaccard_ratio",
            ..
        })
    ));

    let mut p2 = MatchPolicy::default_strict();
    p2.max_hamming_distance = 65;
    assert!(matches!(
        RelinkRegistry::new(p2),
        Err(RelinkError::InvalidThreshold {
            name: "max_hamming_distance",
            ..
        })
    ));
}

#[test]
fn exact_digest_outranks_fuzzy_and_remapped_candidates() -> Result<(), RelinkError> {
    let mut reg = RelinkRegistry::new(MatchPolicy::default_strict())?;
    reg.add_rule(PathRemapRule::new(
        "win_to_linux",
        "D:/Proj/Audio",
        "/mnt/proj/audio",
        10,
        true,
    )?)?;

    let payload = b"unbound-daw-exact-pcm-frame-sequence-0123456789";
    let media_fp = make_fp(payload, 48000, 2, 5000)?;
    reg.add_media_ref(MediaRef::new(
        "m1",
        "D:/Proj/Audio/vocal_lead.wav",
        MediaKind::Audio,
        media_fp.clone(),
    )?)?;

    let remapped_diff_fp = make_fp(b"completely-different-content-9876543210", 48000, 2, 5000)?;
    reg.add_candidate(DiskCandidate::new(
        "c_remap",
        "/mnt/proj/audio/vocal_lead.wav",
        MediaKind::Audio,
        remapped_diff_fp,
    )?)?;

    reg.add_candidate(DiskCandidate::new(
        "c_exact",
        "/archive/moved/renamed_vox.wav",
        MediaKind::Audio,
        media_fp,
    )?)?;

    let plan = reg.build_plan();
    let dec = plan.decisions.get("m1").ok_or(RelinkError::MediaNotFound {
        media_id: "m1".to_string(),
    })?;
    assert_eq!(dec.status, RelinkStatus::Matched);
    assert_eq!(dec.selected_candidate_id.as_deref(), Some("c_exact"));
    assert_eq!(dec.selected_tier, Some(MatchTier::ExactDigest));
    assert_eq!(plan.summary.exact_hits, 1);
    Ok(())
}

#[test]
fn fuzzy_hash_matches_slightly_modified_media() -> Result<(), RelinkError> {
    let mut reg = RelinkRegistry::new(MatchPolicy::default_strict())?;
    let mut original = Vec::new();
    for i in 0_u8..200 {
        original.push(i.wrapping_mul(3).wrapping_add(7));
    }
    let mut modified = original.clone();
    modified[198] = modified[198].wrapping_add(1);
    modified[199] = modified[199].wrapping_add(2);

    let fp_orig = FuzzyFingerprint::from_bytes(&original, 48000, 2, 3200, 8, 128)?;
    let fp_mod = FuzzyFingerprint::from_bytes(&modified, 48000, 2, 3200, 8, 128)?;
    assert_ne!(fp_orig.exact_digest_hex, fp_mod.exact_digest_hex);
    assert!(hamming_distance_u64(fp_orig.simhash64, fp_mod.simhash64) <= 12);
    assert!(jaccard_similarity(&fp_orig.shingles, &fp_mod.shingles) >= 0.45);

    reg.add_media_ref(MediaRef::new(
        "m_fuzzy",
        "D:/Proj/guitar_take1.wav",
        MediaKind::Audio,
        fp_orig,
    )?)?;
    reg.add_candidate(DiskCandidate::new(
        "c_fuzzy",
        "/new/disk/guitar_take1_retagged.wav",
        MediaKind::Audio,
        fp_mod,
    )?)?;

    let plan = reg.build_plan();
    let dec = plan
        .decisions
        .get("m_fuzzy")
        .ok_or(RelinkError::MediaNotFound {
            media_id: "m_fuzzy".to_string(),
        })?;
    assert_eq!(dec.status, RelinkStatus::Matched);
    assert_eq!(dec.selected_tier, Some(MatchTier::FuzzyContent));
    assert_eq!(plan.summary.fuzzy_hits, 1);
    Ok(())
}

#[test]
fn ambiguous_candidates_require_manual_override() -> Result<(), RelinkError> {
    let mut reg = RelinkRegistry::new(MatchPolicy::default_strict())?;
    let fp = make_fp(
        b"identical-audio-stem-payload-for-ambiguity",
        44100,
        2,
        4000,
    )?;
    reg.add_media_ref(MediaRef::new(
        "m_amb",
        "/old/mix/snare.wav",
        MediaKind::Audio,
        fp.clone(),
    )?)?;
    reg.add_candidate(DiskCandidate::new(
        "c1",
        "/disk1/backup/snare.wav",
        MediaKind::Audio,
        fp.clone(),
    )?)?;
    reg.add_candidate(DiskCandidate::new(
        "c2",
        "/disk2/backup/snare.wav",
        MediaKind::Audio,
        fp,
    )?)?;

    let mut plan = reg.build_plan();
    let dec = plan
        .decisions
        .get("m_amb")
        .ok_or(RelinkError::MediaNotFound {
            media_id: "m_amb".to_string(),
        })?;
    assert_eq!(dec.status, RelinkStatus::Ambiguous);
    assert_eq!(plan.summary.ambiguous, 1);
    assert!(dec.selected_candidate_id.is_none());

    reg.apply_manual_override(&mut plan, "m_amb", "c2")?;
    let after = plan
        .decisions
        .get("m_amb")
        .ok_or(RelinkError::MediaNotFound {
            media_id: "m_amb".to_string(),
        })?;
    assert_eq!(after.status, RelinkStatus::Matched);
    assert_eq!(after.selected_candidate_id.as_deref(), Some("c2"));
    assert_eq!(plan.summary.ambiguous, 0);
    assert_eq!(plan.summary.matched, 1);
    Ok(())
}

#[test]
fn rejected_candidate_sets_status_to_rejected() -> Result<(), RelinkError> {
    let mut reg = RelinkRegistry::new(MatchPolicy::default_strict())?;
    let fp = make_fp(b"audio-to-reject-candidate-bytes", 48000, 1, 2000)?;
    reg.add_media_ref(MediaRef::new(
        "m_rej",
        "/proj/bass.wav",
        MediaKind::Audio,
        fp.clone(),
    )?)?;
    reg.add_candidate(DiskCandidate::new(
        "c_rej",
        "/scan/bass.wav",
        MediaKind::Audio,
        fp,
    )?)?;

    reg.reject_candidate("m_rej", "c_rej")?;
    let plan = reg.build_plan();
    let dec = plan
        .decisions
        .get("m_rej")
        .ok_or(RelinkError::MediaNotFound {
            media_id: "m_rej".to_string(),
        })?;
    assert_eq!(dec.status, RelinkStatus::Rejected);
    assert_eq!(plan.summary.rejected, 1);
    Ok(())
}

#[test]
fn kind_and_extension_filters_work_and_manifest_is_deterministic() -> Result<(), RelinkError> {
    let mut policy = MatchPolicy::default_strict();
    policy.require_same_extension = true;
    let mut reg = RelinkRegistry::new(policy)?;

    let fp = make_fp(b"shared-bytes-between-midi-and-audio", 48000, 2, 1500)?;
    reg.add_media_ref(MediaRef::new(
        "m_a",
        "/proj/lead.wav",
        MediaKind::Audio,
        fp.clone(),
    )?)?;
    reg.add_candidate(DiskCandidate::new(
        "c_wrong_kind",
        "/scan/lead.wav",
        MediaKind::Midi,
        fp.clone(),
    )?)?;
    reg.add_candidate(DiskCandidate::new(
        "c_wrong_ext",
        "/scan/lead.flac",
        MediaKind::Audio,
        fp,
    )?)?;

    let plan = reg.build_plan();
    assert_eq!(plan.summary.missing, 1);
    let lines = plan.canonical_manifest_lines();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains("m_a|未找到|无|/proj/lead.wav|0.0000|-"));
    Ok(())
}

#[test]
fn similarity_helpers_behave_as_expected() {
    assert!((normalized_levenshtein("Kick_01", "kick_01") - 1.0).abs() < f64::EPSILON);
    assert!(normalized_levenshtein("VocalLead", "Vocal_Lead") > 0.85);
    assert_eq!(compute_simhash64(&[(0x5555_u64, 5)]), 0x5555_u64);
    assert_eq!(hamming_distance_u64(0b1010, 0b1111), 2);
}
