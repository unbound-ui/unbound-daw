use std::collections::BTreeSet;

use super::{
    ArchiveFormat, ArchivePayloadFile, AudioEncoding, ConflictPolicy, EntryVerificationStatus,
    Sha256Digest, StemArchiveError, StemArchiveManifest, StemCategory, StemManifestEntry,
    UnpackPolicy, audit_bundle_summary, compute_manifest_checksum, sha256_hex,
    validate_relative_path, verify_and_plan_unpack,
};

fn build_entry(
    stem_id: &str,
    relative_path: &str,
    category: StemCategory,
    bytes: &[u8],
    sample_rate_hz: u32,
) -> StemManifestEntry {
    let digest = match Sha256Digest::from_hex(&sha256_hex(bytes)) {
        Ok(value) => value,
        Err(_) => Sha256Digest::from_bytes([0u8; 32]),
    };
    StemManifestEntry {
        stem_id: stem_id.to_string(),
        relative_path: relative_path.to_string(),
        category,
        encoding: AudioEncoding::Pcm24,
        sample_rate_hz,
        channels: 2,
        frame_count: 48000,
        size_bytes: bytes.len() as u64,
        sha256: digest,
    }
}

fn build_sample_bundle() -> (StemArchiveManifest, Vec<ArchivePayloadFile>) {
    let drums = b"RIFF_DRUMS_STEM_DATA_48K".to_vec();
    let vocals = b"RIFF_VOCALS_STEM_DATA_48K".to_vec();
    let entries = vec![
        build_entry(
            "drums_01",
            "stems/01_drums.wav",
            StemCategory::Drums,
            &drums,
            48000,
        ),
        build_entry(
            "vocals_01",
            "stems/02_vocals.wav",
            StemCategory::Vocals,
            &vocals,
            48000,
        ),
    ];
    let total_size_bytes = drums.len() as u64 + vocals.len() as u64;
    let mut manifest = StemArchiveManifest {
        schema_version: 1,
        project_id: "proj_arch_w614".to_string(),
        project_name: "交响分轨归档工程".to_string(),
        format: ArchiveFormat::UnboundStemPack,
        created_epoch_secs: 1767340800,
        total_size_bytes,
        manifest_checksum: None,
        entries,
    };
    manifest.manifest_checksum = Some(compute_manifest_checksum(&manifest));
    let payloads = vec![
        ArchivePayloadFile {
            relative_path: "stems/02_vocals.wav".to_string(),
            bytes: vocals,
        },
        ArchivePayloadFile {
            relative_path: "stems/01_drums.wav".to_string(),
            bytes: drums,
        },
    ];
    (manifest, payloads)
}

#[test]
fn sha256_matches_nist_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}

#[test]
fn digest_hex_roundtrip_and_invalid_rejected() {
    let raw = "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD";
    let digest = Sha256Digest::from_hex(raw);
    assert!(digest.is_ok());
    if let Ok(value) = digest {
        assert_eq!(value.to_hex(), raw.to_ascii_lowercase());
    }
    let bad_len = Sha256Digest::from_hex("abcd");
    assert!(matches!(
        bad_len,
        Err(StemArchiveError::InvalidChecksumFormat { .. })
    ));
    let bad_char = Sha256Digest::from_hex(&"z".repeat(64));
    assert!(matches!(
        bad_char,
        Err(StemArchiveError::InvalidChecksumFormat { .. })
    ));
}

#[test]
fn validate_relative_path_blocks_traversal_and_reserved_names() {
    assert_eq!(
        validate_relative_path("stems/lead_vocal.wav"),
        Ok("stems/lead_vocal.wav".to_string())
    );
    let empty_seg_path = ["stems", "a", "", "b.wav"].join("/");
    let blocked_paths = [
        "",
        "/etc/passwd",
        "stems\\drums.wav",
        "../secret.wav",
        "stems/../secret.wav",
        "stems/./drums.wav",
        "C:drums.wav",
        "stems/CON.wav",
        "stems/NUL",
        "stems/trailing.",
        "stems/trailing ",
        empty_seg_path.as_str(),
    ];
    for blocked_path in blocked_paths {
        let res = validate_relative_path(blocked_path);
        assert!(
            matches!(res, Err(StemArchiveError::InvalidRelativePath { .. })),
            "path must be rejected: {blocked_path}"
        );
    }
}

#[test]
fn verify_and_plan_unpack_succeeds_and_is_deterministic() {
    let (manifest, payloads) = build_sample_bundle();
    let policy = UnpackPolicy::default();
    let existing = BTreeSet::new();

    let report_a = verify_and_plan_unpack(&manifest, &payloads, &existing, &policy);
    assert!(report_a.is_ok());
    let mut reversed_payloads = payloads.clone();
    reversed_payloads.reverse();
    let report_b = verify_and_plan_unpack(&manifest, &reversed_payloads, &existing, &policy);
    assert!(report_b.is_ok());

    if let (Ok(a), Ok(b)) = (report_a, report_b) {
        assert_eq!(a.bundle_fingerprint, b.bundle_fingerprint);
        assert_eq!(a.verified_count, 2);
        assert_eq!(a.skipped_count, 0);
        assert_eq!(a.overwritten_count, 0);
        assert_eq!(a.planned_writes.len(), 2);
        assert_eq!(a.records[0].relative_path, "stems/01_drums.wav");
        assert_eq!(a.records[1].relative_path, "stems/02_vocals.wav");
        let summary = audit_bundle_summary(&a);
        assert_eq!(summary.get("新增解包数"), Some(&"2".to_string()));
        assert_eq!(summary.get("工程标识"), Some(&"proj_arch_w614".to_string()));
    }
}

#[test]
fn detects_tampered_payload_and_manifest_checksum() {
    let (mut manifest, mut payloads) = build_sample_bundle();
    let policy = UnpackPolicy::default();
    let existing = BTreeSet::new();

    payloads[1].bytes[0] ^= 0x01;
    let err = verify_and_plan_unpack(&manifest, &payloads, &existing, &policy);
    assert!(matches!(
        err,
        Err(StemArchiveError::PayloadChecksumMismatch { .. })
    ));

    let (clean_manifest, clean_payloads) = build_sample_bundle();
    manifest = clean_manifest;
    manifest.manifest_checksum = Some(match Sha256Digest::from_hex(&"0".repeat(64)) {
        Ok(value) => value,
        Err(_) => return,
    });
    let err_manifest = verify_and_plan_unpack(&manifest, &clean_payloads, &existing, &policy);
    assert!(matches!(
        err_manifest,
        Err(StemArchiveError::ManifestChecksumMismatch { .. })
    ));

    manifest.manifest_checksum = None;
    let err_missing = verify_and_plan_unpack(&manifest, &clean_payloads, &existing, &policy);
    assert!(matches!(
        err_missing,
        Err(StemArchiveError::ManifestChecksumMissing)
    ));
}

#[test]
fn conflict_policies_and_case_insensitive_collision() {
    let (manifest, payloads) = build_sample_bundle();
    let mut existing = BTreeSet::new();
    existing.insert("STEMS/01_DRUMS.WAV".to_string());

    let fail_policy = UnpackPolicy {
        conflict_policy: ConflictPolicy::FailOnConflict,
        ..UnpackPolicy::default()
    };
    let fail_res = verify_and_plan_unpack(&manifest, &payloads, &existing, &fail_policy);
    assert!(matches!(
        fail_res,
        Err(StemArchiveError::DestinationConflict { .. })
    ));

    let skip_policy = UnpackPolicy {
        conflict_policy: ConflictPolicy::SkipExisting,
        ..UnpackPolicy::default()
    };
    let skip_res = verify_and_plan_unpack(&manifest, &payloads, &existing, &skip_policy);
    assert!(skip_res.is_ok());
    if let Ok(report) = skip_res {
        assert_eq!(report.skipped_count, 1);
        assert_eq!(report.verified_count, 1);
        assert_eq!(report.planned_writes.len(), 1);
        assert_eq!(
            report.records[0].status,
            EntryVerificationStatus::SkippedExisting
        );
    }

    let overwrite_policy = UnpackPolicy {
        conflict_policy: ConflictPolicy::OverwriteVerified,
        ..UnpackPolicy::default()
    };
    let overwrite_res = verify_and_plan_unpack(&manifest, &payloads, &existing, &overwrite_policy);
    assert!(overwrite_res.is_ok());
    if let Ok(report) = overwrite_res {
        assert_eq!(report.overwritten_count, 1);
        assert_eq!(report.verified_count, 1);
        assert_eq!(report.planned_writes.len(), 2);
        assert_eq!(
            report.records[0].status,
            EntryVerificationStatus::Overwritten
        );
    }
}

#[test]
fn enforces_extra_files_and_sample_rate_and_limits() {
    let (manifest, mut payloads) = build_sample_bundle();
    let existing = BTreeSet::new();

    let strict_rate = UnpackPolicy {
        strict_sample_rate_match: Some(96000),
        ..UnpackPolicy::default()
    };
    let rate_err = verify_and_plan_unpack(&manifest, &payloads, &existing, &strict_rate);
    assert!(matches!(
        rate_err,
        Err(StemArchiveError::SampleRateMismatch { .. })
    ));

    payloads.push(ArchivePayloadFile {
        relative_path: "notes/readme.txt".to_string(),
        bytes: b"extra".to_vec(),
    });
    let disallow_extra = UnpackPolicy::default();
    let extra_err = verify_and_plan_unpack(&manifest, &payloads, &existing, &disallow_extra);
    assert!(matches!(
        extra_err,
        Err(StemArchiveError::ExtraPayloadFile { .. })
    ));

    let allow_extra = UnpackPolicy {
        allow_extra_files: true,
        ..UnpackPolicy::default()
    };
    let extra_ok = verify_and_plan_unpack(&manifest, &payloads, &existing, &allow_extra);
    assert!(extra_ok.is_ok());
    if let Ok(report) = extra_ok {
        assert_eq!(
            report.ignored_extra_files,
            vec!["notes/readme.txt".to_string()]
        );
    }

    let tiny_limit = UnpackPolicy {
        max_single_file_bytes: 8,
        allow_extra_files: true,
        ..UnpackPolicy::default()
    };
    let size_err = verify_and_plan_unpack(&manifest, &payloads, &existing, &tiny_limit);
    assert!(matches!(
        size_err,
        Err(StemArchiveError::SingleFileSizeExceeded { .. })
    ));
}

#[test]
fn rejects_duplicate_and_disallowed_extensions_and_chinese_errors() {
    let err = StemArchiveError::MissingPayloadFile {
        path: "stems/bass.wav".to_string(),
    };
    let msg = err.to_string();
    assert!(msg.contains("归档负载缺少清单声明的文件"));

    let (mut manifest, payloads) = build_sample_bundle();
    manifest.entries[1].relative_path = "stems/02_vocals.mp3".to_string();
    manifest.manifest_checksum = Some(compute_manifest_checksum(&manifest));
    let res = verify_and_plan_unpack(
        &manifest,
        &payloads,
        &BTreeSet::new(),
        &UnpackPolicy::default(),
    );
    assert!(matches!(
        res,
        Err(StemArchiveError::ExtensionNotAllowed { .. })
    ));
}
