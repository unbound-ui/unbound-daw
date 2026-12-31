use super::*;

fn sample_digest(ch: char) -> String {
    std::iter::repeat_n(ch, 64).collect()
}

fn sample_snapshot() -> ProjectSnapshotHeader {
    ProjectSnapshotHeader {
        schema_version: 2,
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        track_count: 64,
        plugin_slot_count: 128,
        is_realtime_active: true,
        checksum_hex: sample_digest('a'),
        computed_checksum_hex: Some(sample_digest('a')),
        payload_bytes: 512 * 1024,
    }
}

fn sample_manifest() -> CrashBundleManifest {
    let mut header_fields = BTreeMap::new();
    header_fields.insert("crash_code".to_string(), "E_DSP_NAN".to_string());
    header_fields.insert("os".to_string(), "linux".to_string());

    let mut device_fields = BTreeMap::new();
    device_fields.insert("sample_rate".to_string(), "48000".to_string());
    device_fields.insert("buffer_size".to_string(), "128".to_string());

    let mut snapshot_fields = BTreeMap::new();
    snapshot_fields.insert("track_count".to_string(), "64".to_string());

    let mut sys_fields = BTreeMap::new();
    sys_fields.insert("arch".to_string(), "x86_64".to_string());

    CrashBundleManifest {
        bundle_id: "bundle-2027-01-01_001".to_string(),
        app_version: "1.0.0".to_string(),
        created_at_epoch_ms: 1_798_753_000_000,
        snapshot: sample_snapshot(),
        sections: vec![
            BundleSection {
                kind: BundleSectionKind::CrashHeader,
                id: "sec-header".to_string(),
                byte_size: 4_096,
                fields: header_fields,
                checksum_hex: Some(sample_digest('1')),
            },
            BundleSection {
                kind: BundleSectionKind::AudioDeviceState,
                id: "sec-audio".to_string(),
                byte_size: 8_192,
                fields: device_fields,
                checksum_hex: None,
            },
            BundleSection {
                kind: BundleSectionKind::ProjectSnapshot,
                id: "sec-snap".to_string(),
                byte_size: 128 * 1024,
                fields: snapshot_fields,
                checksum_hex: Some(sample_digest('2')),
            },
            BundleSection {
                kind: BundleSectionKind::SystemInfo,
                id: "sec-sys".to_string(),
                byte_size: 4_096,
                fields: sys_fields,
                checksum_hex: None,
            },
        ],
    }
}

#[test]
fn valid_bundle_passes_full_audit() -> Result<(), CrashBundleSpecError> {
    let manifest = sample_manifest();
    let policy = SizeBudgetPolicy::default();
    let report = audit_crash_bundle(&manifest, &policy)?;
    assert!(report.passed);
    assert!(report.snapshot_valid);
    assert!(report.leaked_keys.is_empty());
    assert_eq!(report.redaction_summary.kept_count, 6);
    assert!(report.size_audit.within_budget);
    Ok(())
}

#[test]
fn plugin_inventory_section_is_audited_as_metadata() -> Result<(), CrashBundleSpecError> {
    let mut manifest = sample_manifest();
    let mut plugin_fields = BTreeMap::new();
    plugin_fields.insert("plugin_count".to_string(), "12".to_string());
    manifest.sections.push(BundleSection {
        kind: BundleSectionKind::PluginInventory,
        id: "sec-plugins".to_string(),
        byte_size: 2_048,
        fields: plugin_fields,
        checksum_hex: None,
    });
    let report = audit_crash_bundle(&manifest, &SizeBudgetPolicy::default())?;
    assert!(report.passed);
    assert_eq!(
        report
            .size_audit
            .section_bytes
            .get(&BundleSectionKind::PluginInventory)
            .copied(),
        Some(2_048)
    );
    Ok(())
}

#[test]
fn sanitize_fields_drops_masks_and_truncates() -> Result<(), CrashBundleSpecError> {
    let mut fields = BTreeMap::new();
    fields.insert("api_key".to_string(), "sk-secret-value".to_string());
    fields.insert("raw_audio_dump".to_string(), "00ff00ff".to_string());
    fields.insert("email".to_string(), "artist@example.com".to_string());
    fields.insert("project_note".to_string(), "正常工程备注".to_string());
    fields.insert(
        "long_trace".to_string(),
        std::iter::repeat_n('x', 5000).collect(),
    );
    fields.insert(
        "driver_path".to_string(),
        format!("{}{}", "/home/", "producer/session.daw"),
    );

    let (clean, summary) = sanitize_fields(&fields)?;

    assert!(!clean.contains_key("api_key"));
    assert!(!clean.contains_key("raw_audio_dump"));
    assert_eq!(
        clean.get("email").map(String::as_str),
        Some(REDACTED_MARKER)
    );
    assert_eq!(
        clean.get("driver_path").map(String::as_str),
        Some(REDACTED_MARKER)
    );
    assert_eq!(
        clean.get("project_note").map(String::as_str),
        Some("正常工程备注")
    );
    assert_eq!(summary.dropped_count, 2);
    assert_eq!(summary.masked_count, 2);
    assert_eq!(summary.truncated_count, 1);
    assert_eq!(summary.kept_count, 1);
    verify_no_forbidden_leak(&clean)?;
    Ok(())
}

#[test]
fn audit_detects_unredacted_sensitive_fields() -> Result<(), CrashBundleSpecError> {
    let mut manifest = sample_manifest();
    if let Some(sec) = manifest.sections.first_mut() {
        sec.fields
            .insert("auth_token".to_string(), "abc123".to_string());
        sec.fields
            .insert("user_email".to_string(), "a@b.com".to_string());
        sec.fields.insert(
            "note".to_string(),
            "联系 ops@unbound.audio 排查".to_string(),
        );
    }
    let report = audit_crash_bundle(&manifest, &SizeBudgetPolicy::default())?;
    assert!(!report.passed);
    assert_eq!(report.leaked_keys.len(), 3);
    assert!(!report.findings.is_empty());
    Ok(())
}

#[test]
fn sanitize_and_audit_cleans_dirty_bundle() -> Result<(), CrashBundleSpecError> {
    let mut manifest = sample_manifest();
    if let Some(sec) = manifest.sections.first_mut() {
        sec.fields
            .insert("secret_key".to_string(), "topsecret".to_string());
        sec.fields
            .insert("phone".to_string(), "13800138000".to_string());
    }
    let (clean_manifest, report) =
        sanitize_and_audit_bundle(&manifest, &SizeBudgetPolicy::default())?;
    assert!(report.passed);
    assert!(report.leaked_keys.is_empty());
    assert_eq!(report.redaction_summary.dropped_count, 1);
    assert_eq!(report.redaction_summary.masked_count, 1);
    let audit_after = audit_crash_bundle(&clean_manifest, &SizeBudgetPolicy::default())?;
    assert!(audit_after.passed);
    Ok(())
}

#[test]
fn snapshot_validation_rejects_bad_params_and_checksum() {
    let mut bad_ver = sample_snapshot();
    bad_ver.schema_version = 99;
    assert!(matches!(
        validate_project_snapshot(&bad_ver),
        Err(CrashBundleSpecError::InvalidSchemaVersion { .. })
    ));

    let mut bad_sr = sample_snapshot();
    bad_sr.sample_rate_hz = 44_000;
    assert!(matches!(
        validate_project_snapshot(&bad_sr),
        Err(CrashBundleSpecError::InvalidAudioParam {
            field: "sample_rate_hz",
            ..
        })
    ));

    let mut bad_buf = sample_snapshot();
    bad_buf.buffer_frames = 100;
    assert!(matches!(
        validate_project_snapshot(&bad_buf),
        Err(CrashBundleSpecError::InvalidAudioParam {
            field: "buffer_frames",
            ..
        })
    ));

    let mut bad_sum = sample_snapshot();
    bad_sum.computed_checksum_hex = Some(sample_digest('b'));
    assert!(matches!(
        validate_project_snapshot(&bad_sum),
        Err(CrashBundleSpecError::ChecksumMismatch { .. })
    ));

    let mut bad_fmt = sample_snapshot();
    bad_fmt.checksum_hex = "not-hex".to_string();
    assert!(matches!(
        validate_project_snapshot(&bad_fmt),
        Err(CrashBundleSpecError::InvalidChecksumFormat(_))
    ));
}

#[test]
fn size_audit_enforces_limits_and_emits_warning() -> Result<(), CrashBundleSpecError> {
    let mut manifest = sample_manifest();
    manifest.snapshot.payload_bytes = 200_000;
    let tight_policy = SizeBudgetPolicy {
        max_total_bytes: 360_000,
        max_snapshot_bytes: 250_000,
        max_log_section_bytes: 200_000,
        max_metadata_section_bytes: 64_000,
        max_entry_count: 100,
    };
    let report = audit_bundle_size(&manifest, &tight_policy)?;
    assert!(report.within_budget);
    assert!(report.utilization_bps >= WARN_UTILIZATION_BPS);
    assert_eq!(report.warnings.len(), 1);

    let over_policy = SizeBudgetPolicy {
        max_total_bytes: 100_000,
        max_snapshot_bytes: 100_000,
        max_log_section_bytes: 100_000,
        max_metadata_section_bytes: 64_000,
        max_entry_count: 100,
    };
    assert!(matches!(
        audit_bundle_size(&manifest, &over_policy),
        Err(CrashBundleSpecError::SizeLimitExceeded { .. })
    ));
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = CrashBundleSpecError::MissingRequiredSection(BundleSectionKind::ProjectSnapshot);
    let text = err.to_string();
    assert!(text.contains("工程快照"));
    assert!(text.contains("缺少必选分段"));
}

#[test]
fn duplicate_and_missing_sections_are_rejected() {
    let mut dup = sample_manifest();
    dup.sections.push(BundleSection {
        kind: BundleSectionKind::RecentLogs,
        id: "sec-header".to_string(),
        byte_size: 1024,
        fields: BTreeMap::new(),
        checksum_hex: None,
    });
    assert!(matches!(
        audit_crash_bundle(&dup, &SizeBudgetPolicy::default()),
        Err(CrashBundleSpecError::DuplicateSectionId(_))
    ));

    let mut missing = sample_manifest();
    missing
        .sections
        .retain(|s| s.kind != BundleSectionKind::SystemInfo);
    assert!(matches!(
        audit_crash_bundle(&missing, &SizeBudgetPolicy::default()),
        Err(CrashBundleSpecError::MissingRequiredSection(
            BundleSectionKind::SystemInfo
        ))
    ));
}

#[test]
fn control_chars_and_bad_bundle_id_are_rejected() {
    let mut bad_id = sample_manifest();
    bad_id.bundle_id = "bad id/with slash".to_string();
    assert!(matches!(
        audit_crash_bundle(&bad_id, &SizeBudgetPolicy::default()),
        Err(CrashBundleSpecError::InvalidBundleId(_))
    ));

    let mut fields = BTreeMap::new();
    fields.insert("note".to_string(), "ok\0bad".to_string());
    assert!(matches!(
        sanitize_fields(&fields),
        Err(CrashBundleSpecError::ControlCharDetected { .. })
    ));
}
