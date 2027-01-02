use super::*;

fn sample_entry(
    id: &str,
    category: StemCategory,
    path: &str,
    is_primary_master: bool,
    payload: &[u8],
    timecode_rate: Option<TimecodeRate>,
) -> Result<StemDeliveryEntry, String> {
    let mut tags = BTreeSet::new();
    tags.insert("release-2027".to_string());
    tags.insert(category.code().to_string());
    Ok(StemDeliveryEntry {
        stem_id: StemId::new(id).map_err(|e| e.to_string())?,
        category,
        title: format!("分轨-{id}"),
        relative_path: DeliveryPath::new(path).map_err(|e| e.to_string())?,
        format: AudioContainerFormat::WavBwf,
        sample_rate_hz: 48_000,
        bit_depth: BitDepth::Int24,
        channels: ChannelLayout::Stereo,
        frame_count: 48_000 * 180,
        byte_size: payload.len() as u64,
        sha256: Sha256Digest::compute(payload),
        crc32: Crc32Checksum::compute(payload),
        dither: DitherProfile::TriangularPdf,
        timecode_rate,
        start_offset_frames: 0,
        is_primary_master,
        tags,
        metadata: BTreeMap::new(),
    })
}

fn compliant_measurement(measured_at: u64) -> LoudnessMeasurement {
    LoudnessMeasurement {
        integrated_mlufs: -14_200,
        true_peak_mdb_tp: -1_150,
        sample_peak_mdb_fs: -1_200,
        short_term_max_mlufs: -9_500,
        momentary_max_mlufs: -6_400,
        loudness_range_mlu: 7_200,
        crest_factor_mdb: 10_500,
        dc_offset_ppm: 120,
        phase_correlation_milli: 650,
        clipped_samples: 0,
        silence_head_ms: 250,
        silence_tail_ms: 1_200,
        duration_ms: 180_000,
        measured_at_unix_sec: measured_at,
    }
}

fn build_demo_manifest() -> Result<(DeliveryManifest, Vec<ObservedFileDigest>), String> {
    let mut manifest = DeliveryManifest::new(
        ManifestId::new("mf_album_01").map_err(|e| e.to_string())?,
        ProjectId::new("proj_skyline_2027").map_err(|e| e.to_string())?,
        "天际线专辑母带",
        "林墨",
        "星海唱片",
        LoudnessStandard::StreamingSpotify,
        1_798_000_000,
    )
    .map_err(|e| e.to_string())?;

    let master_bytes = b"MASTER_PCM_BLOCK_V1_0001";
    let drums_bytes = b"DRUMS_STEM_PCM_BLOCK_0002";
    let vocals_bytes = b"VOCALS_STEM_PCM_BLOCK_0003";

    let e_master = sample_entry(
        "stem_master",
        StemCategory::MasterMix,
        "masters/01_skyline_master.wav",
        true,
        master_bytes,
        Some(TimecodeRate::Fps25),
    )?;
    let e_drums = sample_entry(
        "stem_drums",
        StemCategory::Drums,
        "stems/02_drums.wav",
        false,
        drums_bytes,
        Some(TimecodeRate::Fps25),
    )?;
    let e_vocals = sample_entry(
        "stem_vocals",
        StemCategory::Vocals,
        "stems/03_vocals.wav",
        false,
        vocals_bytes,
        Some(TimecodeRate::Fps25),
    )?;

    let observed = vec![
        ObservedFileDigest {
            relative_path: e_master.relative_path.clone(),
            byte_size: e_master.byte_size,
            sha256: e_master.sha256,
            crc32: e_master.crc32,
        },
        ObservedFileDigest {
            relative_path: e_drums.relative_path.clone(),
            byte_size: e_drums.byte_size,
            sha256: e_drums.sha256,
            crc32: e_drums.crc32,
        },
        ObservedFileDigest {
            relative_path: e_vocals.relative_path.clone(),
            byte_size: e_vocals.byte_size,
            sha256: e_vocals.sha256,
            crc32: e_vocals.crc32,
        },
    ];

    manifest
        .add_stem(e_master, 1_798_000_010)
        .map_err(|e| e.to_string())?;
    manifest
        .add_stem(e_drums, 1_798_000_020)
        .map_err(|e| e.to_string())?;
    manifest
        .add_stem(e_vocals, 1_798_000_030)
        .map_err(|e| e.to_string())?;
    manifest
        .set_note(
            "delivery_batch",
            "首版母带交付=正式|校验通过",
            1_798_000_040,
        )
        .map_err(|e| e.to_string())?;

    Ok((manifest, observed))
}

#[test]
fn sha256_and_crc32_match_standard_vectors() {
    let empty_sha = Sha256Digest::compute(b"").to_hex();
    assert_eq!(
        empty_sha,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    let abc_sha = Sha256Digest::compute(b"abc").to_hex();
    assert_eq!(
        abc_sha,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let crc = Crc32Checksum::compute(b"123456789").to_hex();
    assert_eq!(crc, "cbf43926");
    let mac = hmac_sha256(b"key", b"The quick brown fox jumps over the lazy dog").to_hex();
    assert_eq!(
        mac,
        "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
    );
}

#[test]
fn sha256_streaming_equals_single_shot_across_block_boundaries() {
    let mut data = Vec::new();
    for idx in 0..512u32 {
        data.push((idx.wrapping_mul(37).wrapping_add(13) & 0xff) as u8);
    }
    let single = Sha256Digest::compute(&data);
    let mut hasher = Sha256Hasher::new();
    hasher.update(&data[..17]);
    hasher.update(&data[17..81]);
    hasher.update(&data[81..255]);
    hasher.update(&data[255..]);
    let streamed = hasher.finalize();
    assert_eq!(single, streamed);
    assert!(single.verify_data(&data));
    assert!(!single.verify_data(&data[..511]));
}

#[test]
fn identifier_and_path_validation_rejects_unsafe_inputs() {
    assert!(ManifestId::new("").is_err());
    assert!(ManifestId::new("bad..id").is_err());
    assert!(ManifestId::new(".hidden").is_err());
    assert!(ManifestId::new("id with space").is_err());

    assert!(DeliveryPath::new("/abs/path.wav").is_err());
    assert!(DeliveryPath::new("../escape.wav").is_err());
    assert!(DeliveryPath::new("stems\\back.wav").is_err());
    assert!(DeliveryPath::new("stems/CON.wav").is_err());
    assert!(DeliveryPath::new("stems/dir/").is_err());
    let dup_sep = "/".repeat(2);
    assert!(DeliveryPath::new(format!("stems/a{dup_sep}b.wav")).is_err());

    let ok_path = DeliveryPath::new("stems/lead_vocal.wav");
    assert!(ok_path.is_ok());
    if let Ok(path) = ok_path {
        assert_eq!(path.file_name(), "lead_vocal.wav");
        assert_eq!(path.extension(), Some("wav"));
    }
}

#[test]
fn manifest_text_roundtrip_and_tamper_detection() -> Result<(), String> {
    let (mut manifest, _) = build_demo_manifest()?;
    manifest.freeze(1_798_000_050).map_err(|e| e.to_string())?;
    let exported = export_manifest_text(&manifest);
    let imported = import_manifest_text(&exported).map_err(|e| e.to_string())?;

    assert_eq!(imported.manifest_id, manifest.manifest_id);
    assert_eq!(imported.project_id, manifest.project_id);
    assert_eq!(imported.project_title, manifest.project_title);
    assert_eq!(imported.state, ManifestLifecycleState::Frozen);
    assert_eq!(imported.stems.len(), 3);
    assert_eq!(imported.canonical_sha256(), manifest.canonical_sha256());
    assert_eq!(
        imported.notes.get("delivery_batch").map(String::as_str),
        Some("首版母带交付=正式|校验通过")
    );

    let tampered = exported.replace("stem_drums", "stem_drums_x");
    let err = import_manifest_text(&tampered);
    assert!(err.is_err());
    if let Err(e) = err {
        assert_eq!(e.kind, DeliveryErrorKind::IntegrityMismatch);
    }
    Ok(())
}

#[test]
fn manifest_verification_detects_missing_extra_and_mismatches() -> Result<(), String> {
    let (manifest, mut observed) = build_demo_manifest()?;
    let clean = verify_manifest_against_observed(&manifest, &observed, false);
    assert!(clean.all_valid);
    assert_eq!(clean.matched_files, 3);
    assert!(clean.issues.is_empty());

    observed[1].byte_size += 4;
    observed[1].crc32 = Crc32Checksum::from_u32(0xdead_beef);
    observed[2].sha256 = Sha256Digest::compute(b"TAMPERED");
    observed.push(ObservedFileDigest {
        relative_path: DeliveryPath::new("stems/extra.wav").map_err(|e| e.to_string())?,
        byte_size: 128,
        sha256: Sha256Digest::compute(b"EXTRA"),
        crc32: Crc32Checksum::compute(b"EXTRA"),
    });
    let report = verify_manifest_against_observed(&manifest, &observed, false);
    assert!(!report.all_valid);
    assert_eq!(report.matched_files, 1);
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == VerificationIssueKind::SizeMismatch)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == VerificationIssueKind::Crc32Mismatch)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == VerificationIssueKind::Sha256Mismatch)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == VerificationIssueKind::UnexpectedFile)
    );

    let missing_report = verify_manifest_against_observed(&manifest, &observed[..1], true);
    assert!(!missing_report.all_valid);
    assert!(
        missing_report
            .issues
            .iter()
            .any(|i| i.kind == VerificationIssueKind::MissingFile)
    );
    Ok(())
}

#[test]
fn loudness_evaluation_and_report_cover_pass_warning_and_fail() -> Result<(), String> {
    let (manifest, _) = build_demo_manifest()?;
    let target = LoudnessStandard::StreamingSpotify.default_target();
    let mut measurements = BTreeMap::new();
    for id in manifest.stems.keys() {
        measurements.insert(id.clone(), compliant_measurement(1_798_000_100));
    }

    let ok_report = build_loudness_acceptance_report(
        ReportId::new("rpt_ok_01").map_err(|e| e.to_string())?,
        &manifest,
        &target,
        &measurements,
        1_798_000_120,
    )
    .map_err(|e| e.to_string())?;
    assert!(ok_report.compliant);
    assert_eq!(ok_report.overall_severity, AcceptanceSeverity::Pass);
    assert_eq!(ok_report.pass_count, 3);
    assert_eq!(ok_report.fail_count, 0);

    let mut bad = compliant_measurement(1_798_000_100);
    bad.integrated_mlufs = -10_000;
    bad.true_peak_mdb_tp = -200;
    bad.phase_correlation_milli = -450;
    bad.clipped_samples = 12;
    bad.dc_offset_ppm = 900;
    let stem_drums = StemId::new("stem_drums").map_err(|e| e.to_string())?;
    let stem_report =
        evaluate_stem_loudness(&stem_drums, &target, &bad).map_err(|e| e.to_string())?;
    assert!(!stem_report.compliant);
    assert_eq!(stem_report.severity, AcceptanceSeverity::Fail);
    assert!(
        stem_report
            .findings
            .iter()
            .any(|f| f.code == "TRUE_PEAK_EXCEEDED")
    );
    assert!(
        stem_report
            .findings
            .iter()
            .any(|f| f.code == "PHASE_CORRELATION_LOW")
    );
    assert!(
        stem_report
            .findings
            .iter()
            .any(|f| f.code == "CLIPPED_SAMPLES_DETECTED")
    );
    assert!(
        stem_report
            .findings
            .iter()
            .any(|f| f.code == "DC_OFFSET_HIGH")
    );
    assert_eq!(format_milli_db(-14_250), "-14.250");
    assert_eq!(format_milli_db(3_005), "3.005");
    Ok(())
}

#[test]
fn signing_keyring_rotation_and_revocation_flow() -> Result<(), String> {
    let (mut manifest, _) = build_demo_manifest()?;
    manifest.freeze(1_798_000_050).map_err(|e| e.to_string())?;
    manifest
        .mark_verified(1_798_000_060)
        .map_err(|e| e.to_string())?;

    let mut keyring = KeyRing::new();
    let k1 = KeyId::new("key_master_01").map_err(|e| e.to_string())?;
    let k2 = KeyId::new("key_master_02").map_err(|e| e.to_string())?;
    keyring
        .register_key(
            KeyRecord::new(
                k1.clone(),
                "张衡",
                "母带工程师",
                b"super-secret-master-key-01-abcdef".to_vec(),
                1_798_000_000,
                Some(1_800_000_000),
            )
            .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;

    let sig = sign_manifest_hmac(&mut manifest, &keyring, &k1, 1_798_000_070)
        .map_err(|e| e.to_string())?;
    assert_eq!(manifest.state, ManifestLifecycleState::Signed);
    assert!(verify_manifest_signature(&manifest, &keyring, &sig).is_ok());

    let replacement = KeyRecord::new(
        k2.clone(),
        "张衡",
        "母带工程师",
        b"rotated-secret-master-key-02-ghijkl".to_vec(),
        1_798_000_080,
        Some(1_810_000_000),
    )
    .map_err(|e| e.to_string())?;
    keyring
        .rotate_key(&k1, replacement)
        .map_err(|e| e.to_string())?;
    assert!(sign_manifest_hmac(&mut manifest, &keyring, &k1, 1_798_000_090).is_err());
    assert!(verify_manifest_signature(&manifest, &keyring, &sig).is_ok());

    keyring.revoke_key(&k1).map_err(|e| e.to_string())?;
    assert!(verify_manifest_signature(&manifest, &keyring, &sig).is_err());
    Ok(())
}

#[test]
fn archive_ledger_hash_chain_and_policy_readiness_gate() -> Result<(), String> {
    let (mut manifest, observed) = build_demo_manifest()?;
    let target = LoudnessStandard::StreamingSpotify.default_target();
    let mut measurements = BTreeMap::new();
    for id in manifest.stems.keys() {
        measurements.insert(id.clone(), compliant_measurement(1_798_000_100));
    }
    let loudness = build_loudness_acceptance_report(
        ReportId::new("rpt_final_01").map_err(|e| e.to_string())?,
        &manifest,
        &target,
        &measurements,
        1_798_000_110,
    )
    .map_err(|e| e.to_string())?;

    manifest.freeze(1_798_000_120).map_err(|e| e.to_string())?;
    manifest
        .mark_verified(1_798_000_130)
        .map_err(|e| e.to_string())?;

    let mut keyring = KeyRing::new();
    let k1 = KeyId::new("key_qc_01").map_err(|e| e.to_string())?;
    let k2 = KeyId::new("key_lead_02").map_err(|e| e.to_string())?;
    keyring
        .register_key(
            KeyRecord::new(
                k1.clone(),
                "陈默",
                "质检主管",
                b"qc-signing-secret-material-2027-01".to_vec(),
                1_798_000_000,
                None,
            )
            .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    keyring
        .register_key(
            KeyRecord::new(
                k2.clone(),
                "周明",
                "发行总监",
                b"lead-signing-secret-material-2027-02".to_vec(),
                1_798_000_000,
                None,
            )
            .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;

    sign_manifest_hmac(&mut manifest, &keyring, &k1, 1_798_000_140).map_err(|e| e.to_string())?;
    sign_manifest_hmac(&mut manifest, &keyring, &k2, 1_798_000_150).map_err(|e| e.to_string())?;

    let verification = verify_manifest_against_observed(&manifest, &observed, false);
    let mut policy = DeliveryPolicy::commercial_master_default();
    policy.min_signatures = 2;

    let check = evaluate_delivery_readiness(&manifest, &verification, &loudness, &keyring, &policy);
    assert!(check.ready_for_release);
    assert_eq!(check.valid_signatures, 2);
    assert!(check.violations_zh.is_empty());

    let mut ledger = ArchiveLedger::new();
    let rec1 = ledger
        .append_bundle(
            ArchiveId::new("arc_0001").map_err(|e| e.to_string())?,
            &mut manifest,
            &loudness,
            1_798_000_200,
            365,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(manifest.state, ManifestLifecycleState::Archived);
    assert!(ledger.verify_chain_integrity().is_ok());
    assert_eq!(ledger.latest_record(), Some(&rec1));
    assert!(ledger.find_by_manifest(&manifest.manifest_id).is_some());
    Ok(())
}

#[test]
fn manifest_diff_tracks_added_removed_and_modified_stems() -> Result<(), String> {
    let (before, _) = build_demo_manifest()?;
    let mut after = before.clone();
    let extra = sample_entry(
        "stem_bass",
        StemCategory::Bass,
        "stems/04_bass.wav",
        false,
        b"BASS_STEM_DATA_0004",
        Some(TimecodeRate::Fps25),
    )?;
    let drums_id = StemId::new("stem_drums").map_err(|e| e.to_string())?;
    let vocals_id = StemId::new("stem_vocals").map_err(|e| e.to_string())?;
    after
        .remove_stem(&drums_id, 1_798_000_100)
        .map_err(|e| e.to_string())?;
    after
        .add_stem(extra, 1_798_000_110)
        .map_err(|e| e.to_string())?;
    if let Some(vocals) = after.stems.get_mut(&vocals_id) {
        vocals.title = "主唱精修版".to_string();
    }

    let diff = diff_manifests(&before, &after);
    assert_eq!(diff.unchanged_count, 1);
    assert!(
        diff.added_stems
            .contains(&StemId::new("stem_bass").map_err(|e| e.to_string())?)
    );
    assert!(diff.removed_stems.contains(&drums_id));
    assert!(diff.modified_stems.contains(&vocals_id));
    Ok(())
}

#[test]
fn policy_flags_timecode_mismatch_and_revoked_manifest() -> Result<(), String> {
    let (mut manifest, observed) = build_demo_manifest()?;
    let bass = sample_entry(
        "stem_bass_tc",
        StemCategory::Bass,
        "stems/05_bass_tc.wav",
        false,
        b"BASS_TC_DIFF",
        Some(TimecodeRate::Fps30),
    )?;
    manifest
        .add_stem(bass, 1_798_000_045)
        .map_err(|e| e.to_string())?;
    let target = LoudnessStandard::StreamingSpotify.default_target();
    let mut measurements = BTreeMap::new();
    for id in manifest.stems.keys() {
        measurements.insert(id.clone(), compliant_measurement(1_798_000_060));
    }
    let loudness = build_loudness_acceptance_report(
        ReportId::new("rpt_tc_01").map_err(|e| e.to_string())?,
        &manifest,
        &target,
        &measurements,
        1_798_000_070,
    )
    .map_err(|e| e.to_string())?;
    manifest
        .revoke("发现帧率不一致", 1_798_000_080)
        .map_err(|e| e.to_string())?;
    let verification = verify_manifest_against_observed(&manifest, &observed, false);
    let keyring = KeyRing::new();
    let policy = DeliveryPolicy::commercial_master_default();
    let report =
        evaluate_delivery_readiness(&manifest, &verification, &loudness, &keyring, &policy);
    assert!(!report.ready_for_release);
    assert!(report.violations_zh.iter().any(|v| v.contains("吊销")));
    assert!(
        report
            .violations_zh
            .iter()
            .any(|v| v.contains("时间码帧率"))
    );
    Ok(())
}
