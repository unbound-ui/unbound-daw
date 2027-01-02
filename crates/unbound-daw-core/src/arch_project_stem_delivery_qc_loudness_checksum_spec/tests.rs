use super::{
    DeliveryPackage, DeliveryTarget, PackageReleaseStatus, QcError, QcRuleId, QcSeverity, QcWaiver,
    StemAsset, StemRole, WaiverStatus, sha256_hex, validate_stem_file_name,
};

fn make_master_stem(target: DeliveryTarget) -> StemAsset {
    let profile = target.default_profile();
    let sample_rate_hz = match target {
        DeliveryTarget::Streaming | DeliveryTarget::Broadcast => 48_000,
        DeliveryTarget::Cinema | DeliveryTarget::MasterArchive => 96_000,
    };
    let checksum = sha256_hex(b"master-audio-payload");
    StemAsset {
        stem_id: "stem-01-master".to_string(),
        stem_index: 1,
        role: StemRole::MasterMix,
        file_name: format!("night-drive_v1.0_01_master_{sample_rate_hz}hz_24bit.wav"),
        sample_rate_hz,
        bit_depth: 24,
        channels: 2,
        duration_ms: 180_000,
        integrated_lufs: profile.target_lufs,
        true_peak_dbtp: profile.max_true_peak_dbtp - 0.3,
        head_silence_ms: 100,
        tail_silence_ms: 400,
        clipped_samples: 0,
        dc_offset: 0.0001,
        byte_size: 40_960_000,
        expected_checksum: Some(checksum.clone()),
        actual_checksum: checksum,
    }
}

fn make_vocal_stem(target: DeliveryTarget) -> StemAsset {
    let profile = target.default_profile();
    let sample_rate_hz = match target {
        DeliveryTarget::Streaming | DeliveryTarget::Broadcast => 48_000,
        DeliveryTarget::Cinema | DeliveryTarget::MasterArchive => 96_000,
    };
    let checksum = sha256_hex(b"vocal-audio-payload");
    StemAsset {
        stem_id: "stem-02-vocals".to_string(),
        stem_index: 2,
        role: StemRole::Vocals,
        file_name: format!("night-drive_v1.0_02_vocals_{sample_rate_hz}hz_24bit.wav"),
        sample_rate_hz,
        bit_depth: 24,
        channels: 2,
        duration_ms: 180_020,
        integrated_lufs: profile.target_lufs - 0.2,
        true_peak_dbtp: profile.max_true_peak_dbtp - 0.8,
        head_silence_ms: 120,
        tail_silence_ms: 450,
        clipped_samples: 0,
        dc_offset: 0.0,
        byte_size: 40_960_000,
        expected_checksum: Some(checksum.clone()),
        actual_checksum: checksum,
    }
}

#[test]
fn sha256_matches_known_vector() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn delivery_profiles_match_platform_targets() {
    let streaming = DeliveryTarget::Streaming.default_profile();
    let broadcast = DeliveryTarget::Broadcast.default_profile();
    let cinema = DeliveryTarget::Cinema.default_profile();
    let archive = DeliveryTarget::MasterArchive.default_profile();

    assert_eq!(streaming.target_lufs, -14.0);
    assert_eq!(broadcast.target_lufs, -23.0);
    assert_eq!(broadcast.max_true_peak_dbtp, -2.0);
    assert_eq!(cinema.target_lufs, -24.0);
    assert_eq!(archive.target_lufs, -16.0);
    assert!(archive.allowed_bit_depths.contains(&32));
}

#[test]
fn valid_package_passes_and_seals_deterministically() {
    let target = DeliveryTarget::Streaming;
    let mut pkg_a = DeliveryPackage::new(
        "night-drive".to_string(),
        "v1.0".to_string(),
        target.default_profile(),
    )
    .ok();
    let mut pkg_b = DeliveryPackage::new(
        "night-drive".to_string(),
        "v1.0".to_string(),
        target.default_profile(),
    )
    .ok();

    let Some(mut a) = pkg_a.take() else {
        assert!(false);
        return;
    };
    let Some(mut b) = pkg_b.take() else {
        assert!(false);
        return;
    };

    assert!(a.add_stem(make_master_stem(target)).is_ok());
    assert!(a.add_stem(make_vocal_stem(target)).is_ok());

    assert!(b.add_stem(make_vocal_stem(target)).is_ok());
    assert!(b.add_stem(make_master_stem(target)).is_ok());

    let Ok(report_a) = a.seal(1_700_000_000) else {
        assert!(false);
        return;
    };
    let Ok(report_b) = b.seal(1_700_000_000) else {
        assert!(false);
        return;
    };

    assert_eq!(report_a.release_status, PackageReleaseStatus::Sealed);
    assert_eq!(a.release_status(), PackageReleaseStatus::Sealed);
    assert_eq!(
        report_a.manifest.package_sha256_hex,
        report_b.manifest.package_sha256_hex
    );
    assert_eq!(
        report_a.export_deterministic_report(),
        report_b.export_deterministic_report()
    );
    assert_eq!(
        a.add_stem(make_vocal_stem(target)),
        Err(QcError::PackageAlreadySealed)
    );
}

#[test]
fn detects_loudness_peak_silence_clipping_dc_and_consistency_issues() {
    let target = DeliveryTarget::Broadcast;
    let Ok(mut pkg) = DeliveryPackage::new(
        "night-drive".to_string(),
        "v1.0".to_string(),
        target.default_profile(),
    ) else {
        assert!(false);
        return;
    };

    let mut master = make_master_stem(target);
    master.integrated_lufs = -19.5;
    master.true_peak_dbtp = -0.5;
    master.head_silence_ms = 600;
    master.tail_silence_ms = 1_500;
    master.clipped_samples = 7;
    master.dc_offset = 0.01;

    let mut vocal = make_vocal_stem(target);
    vocal.sample_rate_hz = 44_100;
    vocal.bit_depth = 16;
    vocal.duration_ms = 180_500;
    vocal.file_name = "bad-name.wav".to_string();
    vocal.expected_checksum = Some(sha256_hex(b"different"));

    assert!(pkg.add_stem(master).is_ok());
    assert!(pkg.add_stem(vocal).is_ok());

    let Ok(report) = pkg.evaluate(1_700_000_000) else {
        assert!(false);
        return;
    };
    assert_eq!(report.release_status, PackageReleaseStatus::QcBlocked);

    let rules: Vec<QcRuleId> = report.findings.iter().map(|item| item.rule_id).collect();
    assert!(rules.contains(&QcRuleId::LoudnessOutOfRange));
    assert!(rules.contains(&QcRuleId::TruePeakExceeded));
    assert!(rules.contains(&QcRuleId::HeadSilenceExceeded));
    assert!(rules.contains(&QcRuleId::TailSilenceExceeded));
    assert!(rules.contains(&QcRuleId::ClippingDetected));
    assert!(rules.contains(&QcRuleId::DcOffsetExceeded));
    assert!(rules.contains(&QcRuleId::UnsupportedSampleRate));
    assert!(rules.contains(&QcRuleId::UnsupportedBitDepth));
    assert!(rules.contains(&QcRuleId::SampleRateMismatch));
    assert!(rules.contains(&QcRuleId::BitDepthMismatch));
    assert!(rules.contains(&QcRuleId::DurationMismatch));
    assert!(rules.contains(&QcRuleId::InvalidStemNaming));
    assert!(rules.contains(&QcRuleId::ChecksumMismatch));
    assert!(matches!(
        pkg.seal(1_700_000_000),
        Err(QcError::PackageBlockedByFindings { .. })
    ));
}

#[test]
fn waiver_state_machine_allows_approved_unexpired_waiver_and_blocks_revoked_or_expired() {
    let target = DeliveryTarget::Streaming;
    let Ok(mut pkg) = DeliveryPackage::new(
        "night-drive".to_string(),
        "v1.0".to_string(),
        target.default_profile(),
    ) else {
        assert!(false);
        return;
    };

    let mut master = make_master_stem(target);
    master.integrated_lufs = -12.0;
    assert!(pkg.add_stem(master).is_ok());

    assert!(matches!(
        QcWaiver::new(
            "w-hard".to_string(),
            QcRuleId::ChecksumMismatch,
            "stem-01-master".to_string(),
            "engineer".to_string(),
            "尝试豁免校验和".to_string(),
            1_700_001_000,
        ),
        Err(QcError::NonWaivableRule(QcRuleId::ChecksumMismatch))
    ));

    let Ok(waiver) = QcWaiver::new(
        "w-lufs-1".to_string(),
        QcRuleId::LoudnessOutOfRange,
        "stem-01-master".to_string(),
        "mix-engineer".to_string(),
        "客户指定响度偏好".to_string(),
        1_700_001_000,
    ) else {
        assert!(false);
        return;
    };
    assert_eq!(waiver.status, WaiverStatus::Pending);
    assert!(pkg.submit_waiver(waiver).is_ok());

    let Ok(blocked) = pkg.evaluate(1_700_000_100) else {
        assert!(false);
        return;
    };
    assert_eq!(blocked.release_status, PackageReleaseStatus::QcBlocked);

    assert!(
        pkg.approve_waiver(
            "w-lufs-1",
            "mastering-lead".to_string(),
            "已确认客户签核邮件".to_string(),
        )
        .is_ok()
    );
    let Ok(passed) = pkg.evaluate(1_700_000_200) else {
        assert!(false);
        return;
    };
    assert_eq!(
        passed.release_status,
        PackageReleaseStatus::PassedWithWaivers
    );
    assert_eq!(passed.waived_blocker_count(), 1);
    assert_eq!(passed.active_blocker_count(), 0);
    assert_eq!(passed.applied_waivers, vec!["w-lufs-1".to_string()]);

    let Ok(expired) = pkg.evaluate(1_700_001_500) else {
        assert!(false);
        return;
    };
    assert_eq!(expired.release_status, PackageReleaseStatus::QcBlocked);
    assert_eq!(expired.active_blocker_count(), 1);

    assert!(matches!(
        pkg.revoke_waiver("w-lufs-1", "lead".to_string(), "撤销".to_string()),
        Err(QcError::InvalidWaiverTransition {
            from: WaiverStatus::Expired,
            to: WaiverStatus::Revoked,
        })
    ));
}

#[test]
fn validates_naming_and_rejects_path_traversal() {
    assert!(validate_stem_file_name(
        "night-drive",
        "v1.0",
        1,
        StemRole::MasterMix,
        48_000,
        24,
        "night-drive_v1.0_01_master_48000hz_24bit.wav"
    ));
    assert!(!validate_stem_file_name(
        "night-drive",
        "v1.0",
        1,
        StemRole::MasterMix,
        48_000,
        24,
        "../night-drive_v1.0_01_master_48000hz_24bit.wav"
    ));
    assert!(!validate_stem_file_name(
        "night-drive",
        "v1.0",
        1,
        StemRole::MasterMix,
        48_000,
        24,
        "night-drive_v1.0_01_master_48000hz_24bit.mp3"
    ));
}

#[test]
fn rejects_non_finite_metrics_and_invalid_checksum() {
    let target = DeliveryTarget::Streaming;
    let Ok(mut pkg) = DeliveryPackage::new(
        "night-drive".to_string(),
        "v1.0".to_string(),
        target.default_profile(),
    ) else {
        assert!(false);
        return;
    };

    let mut bad = make_master_stem(target);
    bad.integrated_lufs = f64::NAN;
    assert_eq!(
        pkg.add_stem(bad),
        Err(QcError::InvalidMetric {
            stem_id: "stem-01-master".to_string(),
            field: "integrated_lufs",
        })
    );

    let mut bad_sum = make_master_stem(target);
    bad_sum.actual_checksum = "not-a-sha256".to_string();
    assert_eq!(
        pkg.add_stem(bad_sum),
        Err(QcError::ChecksumFormatInvalid {
            stem_id: "stem-01-master".to_string(),
        })
    );
}

#[test]
fn empty_package_reports_missing_stems_blocker() {
    let Ok(mut pkg) = DeliveryPackage::new(
        "empty-proj".to_string(),
        "v1.0".to_string(),
        DeliveryTarget::Cinema.default_profile(),
    ) else {
        assert!(false);
        return;
    };

    let Ok(report) = pkg.evaluate(1_700_000_000) else {
        assert!(false);
        return;
    };
    assert_eq!(report.release_status, PackageReleaseStatus::QcBlocked);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].rule_id, QcRuleId::EmptyPackage);
    assert_eq!(report.findings[0].severity, QcSeverity::Blocker);
}
