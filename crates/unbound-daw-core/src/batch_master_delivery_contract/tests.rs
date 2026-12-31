use std::collections::BTreeMap;

use super::{
    ALL_ALBUM_COMPLIANCE_PLATFORMS, ALL_DELIVERY_TARGET_PROFILES, ALL_SIGN_OFF_STATES,
    ALL_STREAMING_PLATFORM_TARGETS, AlbumCompliancePlatform,
    BATCH_MASTER_DELIVERY_CONTRACT_VERSION, BatchDeliveryTrackBinding, ComplianceVerdictKind,
    DDP_FILE_CDTEXT, DDP_FILE_ID, DDP_FILE_IMAGE, DDP_FILE_MS, DDP_FILE_PQ, DDP_VERSION_200,
    DdpFileDigestEntry, DdpManifestSnapshot, DeliveryContractError, GateVerdictKind,
    QcIssueSeverityKind, REQUIRED_DDP_FILES, SignOffStateKind, SignOffTransitionDecision,
    StreamingPlatformTargetKind, aggregate_verdict_from_severities, album_platform_for_target,
    build_sealed_record, can_seal_delivery_package, compliance_to_gate, compliance_to_severity,
    compute_fnv1a64, count_severities, delivery_profile_for_target, evaluate_sign_off_transition,
    fnv1a64_hex, from_canonical_json, gate_to_compliance, gate_to_severity,
    primary_target_for_album_platform, severity_to_compliance, severity_to_gate, sha256_hex,
    targets_for_album_platform, to_canonical_json, validate_ddp_manifest, validate_seal_record,
};

fn sample_ddp_manifest(with_md5_sidecar: bool) -> DdpManifestSnapshot {
    let mut entries = BTreeMap::new();
    for file_name in REQUIRED_DDP_FILES {
        let sha = sha256_hex(file_name.as_bytes());
        let crc = format!(
            "{:08x}",
            (compute_fnv1a64(file_name.as_bytes()) & 0xffff_ffff) as u32
        );
        let md5 = if with_md5_sidecar {
            Some("d41d8cd98f00b204e9800998ecf8427e".to_owned())
        } else {
            None
        };
        entries.insert(
            file_name.to_owned(),
            DdpFileDigestEntry {
                file_name: file_name.to_owned(),
                size_bytes: 128,
                crc32_hex: crc,
                sha256_hex: sha,
                md5_sidecar_hex: md5,
            },
        );
    }
    DdpManifestSnapshot {
        ddp_version: DDP_VERSION_200.to_owned(),
        entries,
        manifest_sha256: sha256_hex(b"ddp-manifest-root"),
    }
}

fn sample_binding(
    slot_id: u64,
    track_number: u8,
    title: &str,
    severity: QcIssueSeverityKind,
) -> BatchDeliveryTrackBinding {
    let mut verdicts = BTreeMap::new();
    verdicts.insert(
        StreamingPlatformTargetKind::SpotifyStandard
            .code()
            .to_owned(),
        severity_to_compliance(severity).code().to_owned(),
    );
    verdicts.insert(
        StreamingPlatformTargetKind::AppleMusicSoundCheck
            .code()
            .to_owned(),
        ComplianceVerdictKind::Pass.code().to_owned(),
    );
    BatchDeliveryTrackBinding {
        queue_slot_id: slot_id,
        track_number,
        title: title.to_owned(),
        isrc: Some(format!("CNA0126{track_number:05}")),
        target_verdicts: verdicts,
        highest_severity: severity,
    }
}

#[test]
fn platform_mapping_covers_all_5_to_8_targets_without_loss() {
    assert_eq!(ALL_ALBUM_COMPLIANCE_PLATFORMS.len(), 5);
    assert_eq!(ALL_STREAMING_PLATFORM_TARGETS.len(), 8);
    assert_eq!(ALL_DELIVERY_TARGET_PROFILES.len(), 8);

    let mut total_mapped = 0_usize;
    for platform in ALL_ALBUM_COMPLIANCE_PLATFORMS {
        let code_roundtrip = AlbumCompliancePlatform::from_code(platform.code());
        assert_eq!(code_roundtrip, Ok(platform));
        assert!(!platform.display_name_zh().is_empty());

        let primary = primary_target_for_album_platform(platform);
        assert_eq!(album_platform_for_target(primary), platform);
        assert!(delivery_profile_for_target(primary).is_primary_for_album_platform);

        let targets = targets_for_album_platform(platform);
        assert!(!targets.is_empty());
        assert!(targets.contains(&primary));
        for &target in targets {
            assert_eq!(album_platform_for_target(target), platform);
            total_mapped += 1;
        }
    }
    assert_eq!(total_mapped, 8);

    for target in ALL_STREAMING_PLATFORM_TARGETS {
        let profile = delivery_profile_for_target(target);
        assert_eq!(profile.target, target);
        assert_eq!(
            StreamingPlatformTargetKind::from_code(target.code()),
            Ok(target)
        );
        assert!(!target.label_zh().is_empty());
        assert!(profile.target_lufs_f32() < 0.0);
        assert!(profile.max_true_peak_dbtp_f32() < 0.0);
        assert!(profile.max_lra_lu_f32() > 0.0);
    }

    assert_eq!(
        delivery_profile_for_target(StreamingPlatformTargetKind::SpotifyStandard).target_lufs_tenth,
        -140
    );
    assert_eq!(
        delivery_profile_for_target(StreamingPlatformTargetKind::SpotifyLoud).target_lufs_tenth,
        -110
    );
    assert_eq!(
        delivery_profile_for_target(StreamingPlatformTargetKind::AppleMusicSoundCheck)
            .target_lufs_tenth,
        -160
    );
    assert_eq!(
        delivery_profile_for_target(StreamingPlatformTargetKind::AmazonMusic)
            .max_true_peak_tenth_dbtp,
        -20
    );
    assert_eq!(
        delivery_profile_for_target(StreamingPlatformTargetKind::EbuR128Broadcast)
            .target_lufs_tenth,
        -230
    );
    assert_eq!(
        delivery_profile_for_target(StreamingPlatformTargetKind::AtscA85Broadcast)
            .target_lufs_tenth,
        -240
    );
}

#[test]
fn verdict_gate_severity_bidirectional_roundtrip_and_merge() {
    let triples = [
        (
            ComplianceVerdictKind::Pass,
            GateVerdictKind::Pass,
            QcIssueSeverityKind::Info,
        ),
        (
            ComplianceVerdictKind::Warn,
            GateVerdictKind::Warning,
            QcIssueSeverityKind::Warning,
        ),
        (
            ComplianceVerdictKind::Fail,
            GateVerdictKind::Reject,
            QcIssueSeverityKind::Blocker,
        ),
    ];

    for (compliance, gate, severity) in triples {
        assert_eq!(compliance_to_gate(compliance), gate);
        assert_eq!(gate_to_compliance(gate), compliance);
        assert_eq!(compliance_to_severity(compliance), severity);
        assert_eq!(severity_to_compliance(severity), compliance);
        assert_eq!(gate_to_severity(gate), severity);
        assert_eq!(severity_to_gate(severity), gate);
        assert_eq!(
            ComplianceVerdictKind::from_code(compliance.code()),
            Ok(compliance)
        );
        assert_eq!(
            QcIssueSeverityKind::from_code(severity.code()),
            Ok(severity)
        );
    }

    assert_eq!(
        ComplianceVerdictKind::Pass.merge(ComplianceVerdictKind::Warn),
        ComplianceVerdictKind::Warn
    );
    assert_eq!(
        ComplianceVerdictKind::Warn.merge(ComplianceVerdictKind::Fail),
        ComplianceVerdictKind::Fail
    );
    assert_eq!(
        GateVerdictKind::Warning.merge(GateVerdictKind::Reject),
        GateVerdictKind::Reject
    );
    assert_eq!(
        QcIssueSeverityKind::Info.merge(QcIssueSeverityKind::Blocker),
        QcIssueSeverityKind::Blocker
    );
}

#[test]
fn sign_off_transition_and_blocker_hard_block_rules() {
    for state in ALL_SIGN_OFF_STATES {
        assert_eq!(SignOffStateKind::from_code(state.code()), Ok(state));
        assert!(!state.display_name_zh().is_empty());
    }

    assert_eq!(
        evaluate_sign_off_transition(SignOffStateKind::Draft, SignOffStateKind::PendingQc, 0),
        SignOffTransitionDecision::Allowed
    );
    assert_eq!(
        evaluate_sign_off_transition(
            SignOffStateKind::PendingQc,
            SignOffStateKind::ApprovedForRelease,
            0
        ),
        SignOffTransitionDecision::Allowed
    );
    assert_eq!(
        evaluate_sign_off_transition(
            SignOffStateKind::PendingQc,
            SignOffStateKind::ApprovedForRelease,
            2
        ),
        SignOffTransitionDecision::RejectedByBlockers { blocker_count: 2 }
    );
    assert_eq!(
        evaluate_sign_off_transition(
            SignOffStateKind::Draft,
            SignOffStateKind::ApprovedForRelease,
            0
        ),
        SignOffTransitionDecision::InvalidTransition {
            from: SignOffStateKind::Draft,
            to: SignOffStateKind::ApprovedForRelease
        }
    );

    let warn_only = [QcIssueSeverityKind::Info, QcIssueSeverityKind::Warning];
    assert_eq!(count_severities(&warn_only), (1, 1, 0));
    assert_eq!(
        aggregate_verdict_from_severities(&warn_only),
        ComplianceVerdictKind::Warn
    );
    assert_eq!(
        can_seal_delivery_package(SignOffStateKind::ApprovedForRelease, &warn_only),
        Ok(())
    );
    assert!(matches!(
        can_seal_delivery_package(SignOffStateKind::PendingQc, &warn_only),
        Err(DeliveryContractError::SignOffRequired { .. })
    ));

    let with_blocker = [
        QcIssueSeverityKind::Info,
        QcIssueSeverityKind::Warning,
        QcIssueSeverityKind::Blocker,
    ];
    assert!(matches!(
        can_seal_delivery_package(SignOffStateKind::ApprovedForRelease, &with_blocker),
        Err(DeliveryContractError::BlockedByQcIssues { blocker_count: 1 })
    ));
}

#[test]
fn sha256_and_fnv1a64_match_standard_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(fnv1a64_hex(b""), "cbf29ce484222325");
    assert_eq!(fnv1a64_hex(b"foobar"), "85944171f73967e8");
}

#[test]
fn ddp_manifest_validation_enforces_required_files_and_digests() {
    assert_eq!(
        REQUIRED_DDP_FILES,
        [
            DDP_FILE_ID,
            DDP_FILE_MS,
            DDP_FILE_PQ,
            DDP_FILE_CDTEXT,
            DDP_FILE_IMAGE,
        ]
    );
    assert_eq!(validate_ddp_manifest(&sample_ddp_manifest(false)), Ok(()));
    assert_eq!(validate_ddp_manifest(&sample_ddp_manifest(true)), Ok(()));

    let mut missing = sample_ddp_manifest(false);
    missing.entries.remove(DDP_FILE_PQ);
    assert!(matches!(
        validate_ddp_manifest(&missing),
        Err(DeliveryContractError::MissingRequiredDdpFile {
            file_name: DDP_FILE_PQ
        })
    ));

    let mut bad_md5 = sample_ddp_manifest(true);
    if let Some(entry) = bad_md5.entries.get_mut(DDP_FILE_IMAGE) {
        entry.md5_sidecar_hex = Some("not-md5".to_owned());
    }
    assert!(matches!(
        validate_ddp_manifest(&bad_md5),
        Err(DeliveryContractError::InvalidDigestFormat {
            field: "md5_sidecar_hex",
            expected_hex_len: 32
        })
    ));
}

#[test]
fn sealed_record_json_roundtrip_and_tamper_detection() {
    let bindings = vec![
        sample_binding(2, 2, "潮汐灯塔 \"混音版\"", QcIssueSeverityKind::Warning),
        sample_binding(1, 1, "序曲\\晨雾", QcIssueSeverityKind::Info),
    ];
    let record = match build_sealed_record(
        "batch-2027-01".to_owned(),
        "星河漫游发行母带".to_owned(),
        SignOffStateKind::ApprovedForRelease,
        bindings,
        sample_ddp_manifest(true),
    ) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "构建封印记录失败：{err}");
            return;
        }
    };

    assert_eq!(
        record.contract_version,
        BATCH_MASTER_DELIVERY_CONTRACT_VERSION
    );
    assert_eq!(record.overall_verdict, ComplianceVerdictKind::Warn);
    assert_eq!(record.track_bindings[0].track_number, 1);
    assert_eq!(record.track_bindings[1].track_number, 2);

    let json = to_canonical_json(&record);
    let parsed = match from_canonical_json(&json) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "规范化 JSON 往返失败：{err}");
            return;
        }
    };
    assert_eq!(parsed, record);
    assert_eq!(to_canonical_json(&parsed), json);

    let mut tampered = parsed;
    tampered.album_title = "被篡改标题".to_owned();
    assert!(matches!(
        validate_seal_record(&tampered),
        Err(DeliveryContractError::DigestMismatch {
            field: "payload_fnv1a64_hex",
            ..
        })
    ));

    let blocked = build_sealed_record(
        "batch-blocked".to_owned(),
        "含阻断项专辑".to_owned(),
        SignOffStateKind::ApprovedForRelease,
        vec![sample_binding(
            1,
            1,
            "削波曲目",
            QcIssueSeverityKind::Blocker,
        )],
        sample_ddp_manifest(false),
    );
    assert!(matches!(
        blocked,
        Err(DeliveryContractError::BlockedByQcIssues { blocker_count: 1 })
    ));

    let dup_slot = build_sealed_record(
        "batch-dup".to_owned(),
        "重复槽位专辑".to_owned(),
        SignOffStateKind::PendingQc,
        vec![
            sample_binding(7, 1, "甲", QcIssueSeverityKind::Info),
            sample_binding(7, 2, "乙", QcIssueSeverityKind::Info),
        ],
        sample_ddp_manifest(false),
    );
    assert!(matches!(
        dup_slot,
        Err(DeliveryContractError::DuplicateTrackSlotId { slot_id: 7 })
    ));
}
