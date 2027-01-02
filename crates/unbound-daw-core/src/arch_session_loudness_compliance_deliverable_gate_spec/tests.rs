use super::*;

fn sample_sha256(seed: char) -> String {
    std::iter::repeat_n(seed, 64).collect()
}

fn sample_measurement(
    lufs: f64,
    tp: f64,
    lra: f64,
    sr: u32,
    bits: u8,
    ch: u16,
) -> LoudnessMeasurementSnapshot {
    LoudnessMeasurementSnapshot {
        integrated_lufs: lufs,
        short_term_max_lufs: lufs + 3.0,
        momentary_max_lufs: lufs + 5.0,
        loudness_range_lu: lra,
        true_peak_dbtp: tp,
        sample_peak_dbfs: tp - 0.1,
        rms_dbfs: lufs - 1.5,
        dialog_gated_lufs: None,
        phase_correlation_min: 0.35,
        phase_correlation_avg: 0.72,
        dc_offset_linear: 0.0001,
        leading_silence_ms: 120,
        trailing_silence_ms: 400,
        clipped_samples: 0,
        inter_sample_peaks: 0,
        duration_ms: 185_000,
        sample_rate_hz: sr,
        bit_depth: bits,
        channels: ch,
        measured_at_ms: 1_700_000_000_000,
    }
}

fn sample_artifact(
    id: &str,
    platform: DeliveryPlatform,
    format: DeliverableFormat,
    loudness: LoudnessMeasurementSnapshot,
) -> DeliverableArtifact {
    DeliverableArtifact {
        id: id.to_string(),
        title: format!("主交付母带 {}", id),
        format,
        platform,
        file_name: format!("{}.wav", id),
        file_size_bytes: 48_000_000,
        sha256_hex: sample_sha256('a'),
        isrc: Some("CN-A01-27-00001".to_string()),
        upc: Some("036000291452".to_string()),
        has_bwf_chunk: format.requires_bwf_chunk(),
        has_tags: true,
        has_cue_sheet: true,
        has_artwork: true,
        artwork_width_px: 3000,
        artwork_height_px: 3000,
        loudness,
        created_at_ms: 1_700_000_000_100,
    }
}

fn sample_checklist_item(id: &str, category: CheckCategory, deps: &[&str]) -> ChecklistItem {
    ChecklistItem {
        id: id.to_string(),
        title: format!("验收项 {}", id),
        category,
        platform: None,
        required: true,
        status: ChecklistStatus::Pending,
        owner: Some("母带组".to_string()),
        note: String::new(),
        depends_on: deps.iter().map(|s| (*s).to_string()).collect(),
        evidence_deliverable_id: None,
        updated_at_ms: 1_700_000_000_200,
    }
}

fn sample_sign_off(role: SignOffRole, revision: u64) -> SignOffRecord {
    SignOffRecord {
        role,
        signer_name: format!("签核人-{}", role.display_name()),
        statement: "已核验响度与发行检查单".to_string(),
        signed_at_ms: 1_700_000_001_000,
        revision,
        artifact_digest_hex: sample_sha256('b'),
    }
}

#[test]
fn test_delivery_platform_classification() {
    let all = DeliveryPlatform::all_standard_platforms();
    assert_eq!(all.len(), 13);
    assert!(DeliveryPlatform::Spotify.is_streaming());
    assert!(DeliveryPlatform::AppleMusic.is_streaming());
    assert!(!DeliveryPlatform::Spotify.is_broadcast());
    assert!(DeliveryPlatform::BroadcastEbuR128.is_broadcast());
    assert!(DeliveryPlatform::BroadcastAtscA85.is_broadcast());
    assert!(DeliveryPlatform::BroadcastArbTrB32.is_broadcast());
    assert!(DeliveryPlatform::PodcastMono.is_podcast());
    assert!(DeliveryPlatform::PodcastStereo.is_podcast());
    assert_eq!(DeliveryPlatform::Spotify.as_code(), "spotify");
    assert_eq!(
        DeliveryPlatform::BroadcastEbuR128.to_string(),
        "EBU R128 广播电视"
    );
}

#[test]
fn test_all_default_profiles_are_valid() {
    for platform in DeliveryPlatform::all_standard_platforms() {
        let profile = PlatformLoudnessProfile::default_for(platform);
        assert!(profile.validate().is_ok());
        assert!(profile.effective_min_lufs() <= profile.target_lufs);
        assert!(profile.effective_max_lufs() >= profile.target_lufs);
    }
    let custom = PlatformLoudnessProfile::default_for(DeliveryPlatform::Custom);
    assert!(custom.validate().is_ok());
}

#[test]
fn test_profile_validation_rejects_invalid_values() {
    let mut p = PlatformLoudnessProfile::default_for(DeliveryPlatform::Spotify);
    p.target_lufs = f64::NAN;
    assert!(matches!(
        p.validate(),
        Err(ComplianceError::NonFiniteMetric { .. })
    ));

    p.target_lufs = -14.0;
    p.min_sample_rate_hz = 22050;
    assert!(matches!(
        p.validate(),
        Err(ComplianceError::InvalidSampleRate { .. })
    ));

    p.min_sample_rate_hz = 44100;
    p.min_bit_depth = 8;
    assert!(matches!(
        p.validate(),
        Err(ComplianceError::InvalidBitDepth { .. })
    ));

    p.min_bit_depth = 16;
    p.required_channels = Some(3);
    assert!(matches!(
        p.validate(),
        Err(ComplianceError::InvalidChannelCount { .. })
    ));

    p.required_channels = Some(2);
    p.min_lra_lu = 18.0;
    p.max_lra_lu = 10.0;
    assert!(matches!(
        p.validate(),
        Err(ComplianceError::InvalidNumericRange { .. })
    ));
}

#[test]
fn test_isrc_validation() {
    assert!(validate_isrc("CN-A01-27-00001"));
    assert!(validate_isrc("USRC17607839"));
    assert!(!validate_isrc("CN-A01-27-0001"));
    assert!(!validate_isrc("12-A01-27-00001"));
    assert!(!validate_isrc("cn-a01-27-00001"));
    assert!(!validate_isrc(""));
}

#[test]
fn test_upc_ean_validation() {
    assert!(validate_upc_ean("036000291452"));
    assert!(validate_upc_ean("4006381333931"));
    assert!(!validate_upc_ean("036000291453"));
    assert!(!validate_upc_ean("4006381333932"));
    assert!(!validate_upc_ean("12345"));
    assert!(!validate_upc_ean("03600029145A"));
}

#[test]
fn test_sha256_and_canonical_digest() {
    assert!(validate_sha256_hex(&sample_sha256('f')));
    assert!(!validate_sha256_hex("abcd"));
    assert!(!validate_sha256_hex(
        &std::iter::repeat_n('g', 64).collect::<String>()
    ));

    let d1 = compute_canonical_digest("session-alpha");
    let d2 = compute_canonical_digest("session-alpha");
    let d3 = compute_canonical_digest("session-beta");
    assert_eq!(d1.len(), 16);
    assert_eq!(d1, d2);
    assert_ne!(d1, d3);
}

#[test]
fn test_gain_normalization_clamped_by_true_peak() {
    let (gain, clamped) = calculate_gain_normalization_db(-18.0, -14.0, -2.5, -1.0);
    assert!((gain - 1.5).abs() < 1e-9);
    assert!(clamped);

    let (gain2, clamped2) = calculate_gain_normalization_db(-16.0, -14.0, -4.0, -1.0);
    assert!((gain2 - 2.0).abs() < 1e-9);
    assert!(!clamped2);
}

#[test]
fn test_measurement_derived_metrics_and_validation() {
    let m = sample_measurement(-14.0, -1.2, 7.5, 48000, 24, 2);
    assert!(m.validate().is_ok());
    assert!((m.compute_plr_db() - 12.8).abs() < 1e-9);
    assert!((m.compute_psr_db() - 9.8).abs() < 1e-9);
    assert!((m.compute_crest_factor_db() - 14.2).abs() < 1e-9);

    let mut bad = m.clone();
    bad.duration_ms = 0;
    assert!(matches!(
        bad.validate(),
        Err(ComplianceError::InvalidNumericRange { .. })
    ));

    let mut bad_dc = m;
    bad_dc.dc_offset_linear = f64::INFINITY;
    assert!(matches!(
        bad_dc.validate(),
        Err(ComplianceError::NonFiniteMetric { .. })
    ));
}

#[test]
fn test_deliverable_validation_errors() {
    let m = sample_measurement(-14.0, -1.5, 6.0, 48000, 24, 2);
    let mut art = sample_artifact(
        "d1",
        DeliveryPlatform::Spotify,
        DeliverableFormat::Wav24Bit48k,
        m,
    );
    assert!(art.validate().is_ok());
    assert!(art.is_checksum_valid());
    assert!(art.matches_duration(185_050, 100));
    assert!(!art.matches_duration(185_500, 100));

    art.isrc = Some("BAD-ISRC".to_string());
    assert!(matches!(
        art.validate(),
        Err(ComplianceError::InvalidIsrc { .. })
    ));

    art.isrc = Some("CN-A01-27-00001".to_string());
    art.upc = Some("123456789013".to_string());
    assert!(matches!(
        art.validate(),
        Err(ComplianceError::InvalidUpc { .. })
    ));

    art.upc = Some("036000291452".to_string());
    art.sha256_hex = "invalid".to_string();
    assert!(matches!(
        art.validate(),
        Err(ComplianceError::InvalidChecksum { .. })
    ));
}

#[test]
fn test_checklist_status_transitions() {
    assert!(ChecklistStatus::Pending.can_transition_to(ChecklistStatus::Passed));
    assert!(ChecklistStatus::Pending.can_transition_to(ChecklistStatus::Failed));
    assert!(ChecklistStatus::Failed.can_transition_to(ChecklistStatus::Waived));
    assert!(!ChecklistStatus::Passed.can_transition_to(ChecklistStatus::Waived));
    assert!(ChecklistStatus::Passed.is_terminal_satisfied());
    assert!(ChecklistStatus::Waived.is_terminal_satisfied());
    assert!(ChecklistStatus::Skipped.is_terminal_satisfied());
    assert!(!ChecklistStatus::Failed.is_terminal_satisfied());
}

#[test]
fn test_checklist_cycle_detection_and_toposort() {
    let mut items = BTreeMap::new();
    items.insert(
        "a".to_string(),
        sample_checklist_item("a", CheckCategory::IntegratedLoudness, &[]),
    );
    items.insert(
        "b".to_string(),
        sample_checklist_item("b", CheckCategory::TruePeak, &["a"]),
    );
    items.insert(
        "c".to_string(),
        sample_checklist_item("c", CheckCategory::ChecksumIntegrity, &["b"]),
    );
    assert!(detect_checklist_cycles(&items).is_none());
    let order = topological_sort_checklist(&items);
    assert!(order.is_ok());
    if let Ok(list) = order {
        assert_eq!(
            list,
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
    }

    items.insert(
        "d".to_string(),
        sample_checklist_item("d", CheckCategory::DcOffset, &["e"]),
    );
    items.insert(
        "e".to_string(),
        sample_checklist_item("e", CheckCategory::DitherPolicy, &["d"]),
    );
    assert!(detect_checklist_cycles(&items).is_some());
    assert!(matches!(
        topological_sort_checklist(&items),
        Err(ComplianceError::CyclicDependency { .. })
    ));
}

#[test]
fn test_spec_full_approved_flow() {
    let spec_res =
        SessionLoudnessGateSpec::new("sess-001".to_string(), ReleaseStage::DistributionPackage);
    assert!(spec_res.is_ok());
    let Ok(mut spec) = spec_res else {
        return;
    };

    assert!(
        spec.add_default_profiles(&[
            DeliveryPlatform::Spotify,
            DeliveryPlatform::BroadcastEbuR128
        ])
        .is_ok()
    );

    let sp_m = sample_measurement(-14.0, -1.2, 7.0, 48000, 24, 2);
    let eb_m = sample_measurement(-23.0, -1.5, 8.0, 48000, 24, 2);
    assert!(
        spec.register_deliverable(
            sample_artifact(
                "sp-master",
                DeliveryPlatform::Spotify,
                DeliverableFormat::Wav24Bit48k,
                sp_m
            ),
            "母带工程师"
        )
        .is_ok()
    );
    assert!(
        spec.register_deliverable(
            sample_artifact(
                "eb-master",
                DeliveryPlatform::BroadcastEbuR128,
                DeliverableFormat::BwfBroadcast,
                eb_m
            ),
            "母带工程师"
        )
        .is_ok()
    );

    assert!(
        spec.add_checklist_item(sample_checklist_item(
            "chk-1",
            CheckCategory::IntegratedLoudness,
            &[]
        ))
        .is_ok()
    );
    assert!(
        spec.add_checklist_item(sample_checklist_item(
            "chk-2",
            CheckCategory::TruePeak,
            &["chk-1"]
        ))
        .is_ok()
    );
    assert!(
        spec.update_checklist_status(
            "chk-1",
            ChecklistStatus::Passed,
            "响度达标".to_string(),
            "QA",
            1_700_000_000_500
        )
        .is_ok()
    );
    assert!(
        spec.update_checklist_status(
            "chk-2",
            ChecklistStatus::Passed,
            "真峰值达标".to_string(),
            "QA",
            1_700_000_000_600
        )
        .is_ok()
    );

    let incomplete_report = spec.evaluate(1_700_000_002_000);
    assert_eq!(incomplete_report.decision, GateDecision::Incomplete);
    assert_eq!(incomplete_report.missing_sign_offs.len(), 4);

    for role in [
        SignOffRole::MasteringEngineer,
        SignOffRole::QualityAssurance,
        SignOffRole::ComplianceOfficer,
        SignOffRole::ReleaseProducer,
    ] {
        assert!(spec.record_sign_off(sample_sign_off(role, 1)).is_ok());
    }

    let approved_report = spec.evaluate(1_700_000_003_000);
    assert_eq!(approved_report.decision, GateDecision::Approved);
    assert!(approved_report.decision.is_releasable());
    assert_eq!(approved_report.total_blockers, 0);
    assert_eq!(approved_report.total_errors, 0);
    assert_eq!(approved_report.checklist_passed, 2);
    assert!(!spec.audit_trail().is_empty());

    let diff = compare_reports(&incomplete_report, &approved_report);
    assert!(diff.decision_improved);
    assert_eq!(diff.previous_decision, GateDecision::Incomplete);
    assert_eq!(diff.current_decision, GateDecision::Approved);
}

#[test]
fn test_spec_rejects_blocker_even_with_waiver() {
    let spec_res =
        SessionLoudnessGateSpec::new("sess-blocker".to_string(), ReleaseStage::MasterCandidate);
    assert!(spec_res.is_ok());
    let Ok(mut spec) = spec_res else {
        return;
    };
    assert!(
        spec.add_default_profiles(&[DeliveryPlatform::Spotify])
            .is_ok()
    );

    let mut m = sample_measurement(-14.0, 0.3, 6.0, 48000, 24, 2);
    m.clipped_samples = 4;
    assert!(
        spec.register_deliverable(
            sample_artifact(
                "sp-clip",
                DeliveryPlatform::Spotify,
                DeliverableFormat::Wav24Bit48k,
                m
            ),
            "母带工程师"
        )
        .is_ok()
    );

    let waiver = ComplianceWaiver {
        id: "w-all".to_string(),
        scope: WaiverScope::EntireRelease,
        platform: None,
        check_code: None,
        reason: "尝试豁免".to_string(),
        approved_by: "制作人".to_string(),
        role: SignOffRole::ReleaseProducer,
        created_at_ms: 1_000,
        expires_at_ms: 9_999_999_999_999,
        status: WaiverStatus::Active,
    };
    assert!(spec.add_waiver(waiver, "制作人").is_ok());

    let report = spec.evaluate(1_700_000_000_500);
    assert_eq!(report.decision, GateDecision::Rejected);
    assert!(report.total_blockers >= 2);
    let plan = spec.build_remediation_plan(&report);
    assert!(!plan.is_empty());
    assert_eq!(plan[0].priority, 1);
}

#[test]
fn test_waiver_allows_non_blocker_error() {
    let spec_res = SessionLoudnessGateSpec::new("sess-waive".to_string(), ReleaseStage::PreMaster);
    assert!(spec_res.is_ok());
    let Ok(mut spec) = spec_res else {
        return;
    };
    assert!(
        spec.add_default_profiles(&[DeliveryPlatform::Spotify])
            .is_ok()
    );

    let m = sample_measurement(-18.5, -2.0, 6.0, 48000, 24, 2);
    assert!(
        spec.register_deliverable(
            sample_artifact(
                "sp-quiet",
                DeliveryPlatform::Spotify,
                DeliverableFormat::Wav24Bit48k,
                m
            ),
            "混音师"
        )
        .is_ok()
    );

    let before = spec.evaluate(10_000);
    assert_eq!(before.decision, GateDecision::Rejected);
    assert_eq!(before.total_errors, 1);

    let waiver = ComplianceWaiver {
        id: "w-lufs".to_string(),
        scope: WaiverScope::SingleCheck,
        platform: Some(DeliveryPlatform::Spotify),
        check_code: Some("SPOTIFY_LUFS_OUT_OF_RANGE".to_string()),
        reason: "古典动态保留特批".to_string(),
        approved_by: "合规官".to_string(),
        role: SignOffRole::ComplianceOfficer,
        created_at_ms: 5_000,
        expires_at_ms: 20_000,
        status: WaiverStatus::Active,
    };
    assert!(spec.add_waiver(waiver, "合规官").is_ok());
    assert!(
        spec.record_sign_off(sample_sign_off(SignOffRole::MasteringEngineer, 1))
            .is_ok()
    );
    assert!(
        spec.record_sign_off(sample_sign_off(SignOffRole::QualityAssurance, 1))
            .is_ok()
    );

    let after = spec.evaluate(10_000);
    assert_eq!(after.decision, GateDecision::ApprovedWithWaivers);
    assert_eq!(after.active_waivers_applied, 1);

    let expired = spec.evaluate(25_000);
    assert_eq!(expired.decision, GateDecision::Rejected);

    assert!(spec.revoke_waiver("w-lufs", "合规官", 11_000).is_ok());
    let revoked = spec.evaluate(12_000);
    assert_eq!(revoked.decision, GateDecision::Rejected);
}

#[test]
fn test_checklist_dependency_enforcement() {
    let spec_res = SessionLoudnessGateSpec::new("sess-dep".to_string(), ReleaseStage::PreMaster);
    assert!(spec_res.is_ok());
    let Ok(mut spec) = spec_res else {
        return;
    };
    assert!(
        spec.add_checklist_item(sample_checklist_item(
            "step-1",
            CheckCategory::DcOffset,
            &[]
        ))
        .is_ok()
    );
    assert!(
        spec.add_checklist_item(sample_checklist_item(
            "step-2",
            CheckCategory::IntegratedLoudness,
            &["step-1"]
        ))
        .is_ok()
    );

    let err = spec.update_checklist_status(
        "step-2",
        ChecklistStatus::Passed,
        "跳过前置".to_string(),
        "QA",
        100,
    );
    assert!(matches!(err, Err(ComplianceError::DependencyNotMet { .. })));

    assert!(
        spec.update_checklist_status(
            "step-1",
            ChecklistStatus::Passed,
            "完成".to_string(),
            "QA",
            110
        )
        .is_ok()
    );
    assert!(
        spec.update_checklist_status(
            "step-2",
            ChecklistStatus::Passed,
            "完成".to_string(),
            "QA",
            120
        )
        .is_ok()
    );
}

#[test]
fn test_spec_guards_duplicates_and_revision_mismatch() {
    assert!(matches!(
        SessionLoudnessGateSpec::new("   ".to_string(), ReleaseStage::MixBounce),
        Err(ComplianceError::EmptyIdentifier { .. })
    ));

    let spec_res = SessionLoudnessGateSpec::new("sess-dup".to_string(), ReleaseStage::MixBounce);
    assert!(spec_res.is_ok());
    let Ok(mut spec) = spec_res else {
        return;
    };
    let m = sample_measurement(-14.0, -1.5, 6.0, 48000, 24, 2);
    let art = sample_artifact(
        "dup-1",
        DeliveryPlatform::Spotify,
        DeliverableFormat::Wav24Bit48k,
        m,
    );
    assert!(spec.register_deliverable(art.clone(), "QA").is_ok());
    assert!(matches!(
        spec.register_deliverable(art, "QA"),
        Err(ComplianceError::DuplicateDeliverable { .. })
    ));

    assert!(matches!(
        spec.record_sign_off(sample_sign_off(SignOffRole::MasteringEngineer, 99)),
        Err(ComplianceError::InvalidSessionRevision { .. })
    ));

    assert!(matches!(
        spec.set_duration_tolerance_ms(9999),
        Err(ComplianceError::InvalidNumericRange { .. })
    ));
}

#[test]
fn test_chinese_error_display_messages() {
    let errors = vec![
        ComplianceError::EmptyIdentifier {
            field: "id".to_string(),
        },
        ComplianceError::PlatformNotFound {
            platform_id: "x".to_string(),
        },
        ComplianceError::InvalidIsrc {
            isrc: "bad".to_string(),
        },
        ComplianceError::BlockerCannotBeWaived {
            check_code: "C1".to_string(),
        },
        ComplianceError::MissingRequiredSignOff {
            role: SignOffRole::MasteringEngineer,
        },
        ComplianceError::InvalidSampleRate {
            sample_rate_hz: 11025,
        },
        ComplianceError::InvalidBitDepth { bit_depth: 8 },
        ComplianceError::InvalidChannelCount { channels: 5 },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn test_lossy_format_rejected_on_lossless_platform() {
    let spec_res =
        SessionLoudnessGateSpec::new("sess-lossy".to_string(), ReleaseStage::MasterCandidate);
    assert!(spec_res.is_ok());
    let Ok(mut spec) = spec_res else {
        return;
    };
    assert!(
        spec.add_default_profiles(&[DeliveryPlatform::Tidal])
            .is_ok()
    );
    let m = sample_measurement(-14.0, -1.5, 6.0, 48000, 24, 2);
    let art = sample_artifact(
        "mp3-1",
        DeliveryPlatform::Tidal,
        DeliverableFormat::Mp3Cbr320,
        m,
    );
    assert!(spec.register_deliverable(art, "QA").is_ok());

    let report = spec.evaluate(50_000);
    assert_eq!(report.decision, GateDecision::Rejected);
    assert!(report.total_blockers >= 1);
}

#[test]
fn test_podcast_allows_lossy_format() {
    let spec_res = SessionLoudnessGateSpec::new("sess-pod".to_string(), ReleaseStage::PreMaster);
    assert!(spec_res.is_ok());
    let Ok(mut spec) = spec_res else {
        return;
    };
    assert!(
        spec.add_default_profiles(&[DeliveryPlatform::PodcastStereo])
            .is_ok()
    );
    let m = sample_measurement(-16.0, -1.5, 6.0, 44100, 16, 2);
    let art = sample_artifact(
        "pod-1",
        DeliveryPlatform::PodcastStereo,
        DeliverableFormat::Mp3Cbr320,
        m,
    );
    assert!(spec.register_deliverable(art, "制作人").is_ok());
    assert!(
        spec.record_sign_off(sample_sign_off(SignOffRole::MasteringEngineer, 1))
            .is_ok()
    );
    assert!(
        spec.record_sign_off(sample_sign_off(SignOffRole::QualityAssurance, 1))
            .is_ok()
    );

    let report = spec.evaluate(50_000);
    assert_eq!(report.decision, GateDecision::Approved);
}

#[test]
fn test_advance_revision_invalidates_prior_sign_offs() {
    let spec_res = SessionLoudnessGateSpec::new("sess-rev".to_string(), ReleaseStage::PreMaster);
    assert!(spec_res.is_ok());
    let Ok(mut spec) = spec_res else {
        return;
    };
    assert!(
        spec.add_default_profiles(&[DeliveryPlatform::YouTube])
            .is_ok()
    );
    let m = sample_measurement(-14.0, -1.5, 6.0, 48000, 24, 2);
    assert!(
        spec.register_deliverable(
            sample_artifact(
                "yt-1",
                DeliveryPlatform::YouTube,
                DeliverableFormat::Wav24Bit48k,
                m
            ),
            "QA"
        )
        .is_ok()
    );
    assert!(
        spec.record_sign_off(sample_sign_off(SignOffRole::MasteringEngineer, 1))
            .is_ok()
    );
    assert!(
        spec.record_sign_off(sample_sign_off(SignOffRole::QualityAssurance, 1))
            .is_ok()
    );
    assert_eq!(spec.evaluate(1000).decision, GateDecision::Approved);

    spec.advance_revision("制作人", 2000);
    assert_eq!(spec.revision(), 2);
    assert_eq!(spec.evaluate(2500).decision, GateDecision::Incomplete);
}

#[test]
fn test_missing_deliverable_triggers_error() {
    let spec_res = SessionLoudnessGateSpec::new("sess-empty".to_string(), ReleaseStage::PreMaster);
    assert!(spec_res.is_ok());
    let Ok(mut spec) = spec_res else {
        return;
    };
    assert!(
        spec.add_default_profiles(&[DeliveryPlatform::Deezer])
            .is_ok()
    );
    let report = spec.evaluate(1000);
    assert_eq!(report.decision, GateDecision::Rejected);
    assert_eq!(report.total_errors, 1);
}

#[test]
fn test_remediation_plan_includes_gain_adjustment() {
    let spec_res = SessionLoudnessGateSpec::new("sess-rem".to_string(), ReleaseStage::PreMaster);
    assert!(spec_res.is_ok());
    let Ok(mut spec) = spec_res else {
        return;
    };
    assert!(
        spec.add_default_profiles(&[DeliveryPlatform::AmazonMusic])
            .is_ok()
    );
    let m = sample_measurement(-17.0, -5.0, 6.0, 44100, 16, 2);
    assert!(
        spec.register_deliverable(
            sample_artifact(
                "amz-1",
                DeliveryPlatform::AmazonMusic,
                DeliverableFormat::Wav16Bit44k1,
                m
            ),
            "QA"
        )
        .is_ok()
    );
    let report = spec.evaluate(1000);
    let actions = spec.build_remediation_plan(&report);
    let gain_action = actions
        .iter()
        .find(|a| a.category == CheckCategory::IntegratedLoudness);
    assert!(gain_action.is_some());
    if let Some(a) = gain_action {
        assert!(a.gain_adjustment_db.is_some());
    }
}

#[test]
fn test_waiver_validation_constraints() {
    let bad_time = ComplianceWaiver {
        id: "w-1".to_string(),
        scope: WaiverScope::EntireRelease,
        platform: None,
        check_code: None,
        reason: "时间倒挂".to_string(),
        approved_by: "制作人".to_string(),
        role: SignOffRole::ReleaseProducer,
        created_at_ms: 2000,
        expires_at_ms: 1000,
        status: WaiverStatus::Active,
    };
    assert!(matches!(
        bad_time.validate(),
        Err(ComplianceError::InvalidTimestamp { .. })
    ));

    let missing_platform = ComplianceWaiver {
        id: "w-2".to_string(),
        scope: WaiverScope::SinglePlatform,
        platform: None,
        check_code: None,
        reason: "缺平台".to_string(),
        approved_by: "制作人".to_string(),
        role: SignOffRole::ReleaseProducer,
        created_at_ms: 1000,
        expires_at_ms: 2000,
        status: WaiverStatus::Active,
    };
    assert!(matches!(
        missing_platform.validate(),
        Err(ComplianceError::PolicyConflict { .. })
    ));

    let missing_code = ComplianceWaiver {
        id: "w-3".to_string(),
        scope: WaiverScope::SingleCheck,
        platform: Some(DeliveryPlatform::Spotify),
        check_code: None,
        reason: "缺编码".to_string(),
        approved_by: "制作人".to_string(),
        role: SignOffRole::ReleaseProducer,
        created_at_ms: 1000,
        expires_at_ms: 2000,
        status: WaiverStatus::Active,
    };
    assert!(matches!(
        missing_code.validate(),
        Err(ComplianceError::PolicyConflict { .. })
    ));
}
