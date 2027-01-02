use std::collections::{BTreeMap, BTreeSet};

use super::{
    BundleMetadata, ConsentScope, ExportBudget, PrivacyLevel, RedactionKind, RedactionPolicy,
    RedactionStrategy, SupportBundleExporter, TelemetryCategory, TelemetryExportError,
    TelemetryRecord, TelemetrySeverity, TruncationPolicy, build_audit_summary, decode_archive,
    encode_archive, redact_text, truncate_utf8_bytes, verify_archive_integrity,
};

fn sample_metadata(level: PrivacyLevel) -> BundleMetadata {
    BundleMetadata {
        bundle_id: "bundle-2027-001".to_string(),
        app_version: "1.4.2".to_string(),
        platform: "windows-x86_64".to_string(),
        created_at_ms: 1_767_300_000_000,
        privacy_level: level,
    }
}

fn sample_record(
    id: &str,
    category: TelemetryCategory,
    severity: TelemetrySeverity,
    ts: u64,
    payload: &str,
) -> TelemetryRecord {
    TelemetryRecord {
        record_id: id.to_string(),
        category,
        severity,
        timestamp_ms: ts,
        payload: payload.to_string(),
        tags: BTreeMap::new(),
    }
}

#[test]
fn redacts_all_sensitive_patterns_in_standard_mode() {
    let policy = RedactionPolicy::for_level(PrivacyLevel::Standard, 0x5eed_cafe_1234);
    let input = concat!(
        "win=C:\\Users\\Alice\\Documents\\song.udaw ",
        "posix=/home/bob/projects/mix.udaw ",
        "mac_os=/Users/charlie/Desktop/a.wav ",
        "mail=alice.smith@example.org ",
        "ip=192.168.10.25 local=127.0.0.1 ",
        "auth=Bearer eyJhbGciOiJIUzI1NiJ9.abc ",
        "api_key=sk_live_987654321 ",
        "lic=AB12-CD34-EF56-GH78 ",
        "mac=AA:BB:CC:DD:EE:FF"
    );
    let report = match redact_text(input, &policy) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(!report.sanitized.contains("Alice"));
    assert!(!report.sanitized.contains("bob"));
    assert!(!report.sanitized.contains("charlie"));
    assert!(!report.sanitized.contains("alice.smith@example.org"));
    assert!(!report.sanitized.contains("192.168.10.25"));
    assert!(report.sanitized.contains("127.0.0.1"));
    assert!(!report.sanitized.contains("eyJhbGciOiJIUzI1NiJ9"));
    assert!(!report.sanitized.contains("sk_live_987654321"));
    assert!(!report.sanitized.contains("AB12-CD34-EF56-GH78"));
    assert!(!report.sanitized.contains("AA:BB:CC:DD:EE:FF"));
    assert!(report.counts_by_kind.get(&RedactionKind::WindowsUserPath) == Some(&1));
    assert!(report.counts_by_kind.get(&RedactionKind::PosixUserPath) == Some(&2));
    assert!(report.counts_by_kind.get(&RedactionKind::EmailAddress) == Some(&1));
    assert!(report.counts_by_kind.get(&RedactionKind::Ipv4Address) == Some(&1));
    assert!(report.counts_by_kind.get(&RedactionKind::BearerToken) == Some(&1));
    assert!(report.counts_by_kind.get(&RedactionKind::SecretKeyValue) == Some(&1));
    assert!(report.counts_by_kind.get(&RedactionKind::LicenseKey) == Some(&1));
    assert!(report.counts_by_kind.get(&RedactionKind::MacAddress) == Some(&1));
}

#[test]
fn salted_hash_is_deterministic_and_custom_literals_work() {
    let mut custom = BTreeSet::new();
    custom.insert("内部代号-玄武".to_string());
    let policy = RedactionPolicy {
        strategy: RedactionStrategy::SaltedHash,
        hash_salt: 42,
        custom_literals: custom,
        ..RedactionPolicy::for_level(PrivacyLevel::Standard, 42)
    };
    let text = "工程包含 内部代号-玄武 与 user@domain.com";
    let r1 = match redact_text(text, &policy) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    let r2 = match redact_text(text, &policy) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(r1.sanitized, r2.sanitized);
    assert!(!r1.sanitized.contains("内部代号-玄武"));
    assert!(r1.sanitized.contains("custom_literal"));
}

#[test]
fn utf8_truncation_preserves_valid_boundaries() {
    let s = "音频引擎采样率切换失败：设备占用无法打开缓冲队列";
    let (head_only, t1) = truncate_utf8_bytes(s, 36, false);
    assert!(t1);
    assert!(head_only.len() <= 36);
    assert!(head_only.contains("已截断"));

    let (both, t2) = truncate_utf8_bytes(s, 42, true);
    assert!(t2);
    assert!(both.len() <= 42);
    assert!(both.contains("已截断"));
}

#[test]
fn consent_scope_filters_categories_and_exports_archive() {
    let level = PrivacyLevel::Strict;
    let consent = ConsentScope::for_level(level);
    let policy = RedactionPolicy::for_level(level, 99);
    let budget = ExportBudget::default_offline();
    let exporter = match SupportBundleExporter::new(sample_metadata(level), consent, policy, budget)
    {
        Ok(e) => e,
        Err(e) => return assert!(false, "{e}"),
    };

    let mut note = sample_record(
        "r-note",
        TelemetryCategory::UserNote,
        TelemetrySeverity::Info,
        10,
        "联系我 test@example.com",
    );
    note.tags
        .insert("owner".to_string(), "bob@example.com".to_string());

    let records = vec![
        sample_record(
            "r-crash",
            TelemetryCategory::CrashReport,
            TelemetrySeverity::Fatal,
            20,
            "路径 C:\\Users\\Owner\\mix.udaw 触发段错误",
        ),
        sample_record(
            "r-audio",
            TelemetryCategory::AudioEngine,
            TelemetrySeverity::Warn,
            30,
            "缓冲欠载 xrun=3",
        ),
        note,
    ];

    let archive = match exporter.export(&records) {
        Ok(a) => a,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(archive.manifest.entry_count, 2);
    assert_eq!(archive.manifest.dropped_by_consent, 1);
    assert!(archive.manifest.redaction_total >= 1);

    let encoded = encode_archive(&archive);
    let decoded = match decode_archive(&encoded) {
        Ok(d) => d,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(decoded, archive);

    let summary = build_audit_summary(&decoded);
    assert!(summary.contains("支持包编号：bundle-2027-001"));
    assert!(summary.contains("严格匿名"));
}

#[test]
fn budget_policy_rejects_or_drops_lowest_severity() {
    let level = PrivacyLevel::Standard;
    let consent = ConsentScope::for_level(level);
    let policy = RedactionPolicy::for_level(level, 7);
    let reject_budget = ExportBudget {
        max_total_bytes: 160,
        max_entry_bytes: 64,
        max_entries_per_category: 10,
        reserved_manifest_bytes: 128,
        truncation_policy: TruncationPolicy::RejectOnOverflow,
    };
    let reject_exporter = match SupportBundleExporter::new(
        sample_metadata(level),
        consent.clone(),
        policy.clone(),
        reject_budget,
    ) {
        Ok(e) => e,
        Err(e) => return assert!(false, "{e}"),
    };
    let records = vec![
        sample_record(
            "r1",
            TelemetryCategory::EventTrace,
            TelemetrySeverity::Debug,
            1,
            "abcdefghijklmnopqrstuvwx",
        ),
        sample_record(
            "r2",
            TelemetryCategory::CrashReport,
            TelemetrySeverity::Fatal,
            2,
            "fatal crash detail here!",
        ),
    ];
    let err = reject_exporter.export(&records).err();
    assert!(matches!(
        err,
        Some(TelemetryExportError::BudgetExceeded { .. })
    ));

    let drop_budget = ExportBudget {
        max_total_bytes: 160,
        max_entry_bytes: 64,
        max_entries_per_category: 10,
        reserved_manifest_bytes: 128,
        truncation_policy: TruncationPolicy::DropLowestSeverity,
    };
    let drop_exporter =
        match SupportBundleExporter::new(sample_metadata(level), consent, policy, drop_budget) {
            Ok(e) => e,
            Err(e) => return assert!(false, "{e}"),
        };
    let archive = match drop_exporter.export(&records) {
        Ok(a) => a,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(archive.manifest.entry_count, 1);
    assert_eq!(archive.manifest.dropped_by_budget, 1);
    assert_eq!(archive.entries[0].record_id, "r2");
}

#[test]
fn detects_archive_tampering_and_roundtrips_special_chars() {
    let level = PrivacyLevel::FullLocal;
    let consent = ConsentScope::for_level(level);
    let policy = RedactionPolicy::for_level(level, 123);
    let budget = ExportBudget::default_offline();
    let exporter = match SupportBundleExporter::new(sample_metadata(level), consent, policy, budget)
    {
        Ok(e) => e,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut rec = sample_record(
        "r-special",
        TelemetryCategory::UserNote,
        TelemetrySeverity::Info,
        100,
        "第一行|含竖线\n第二行\\含反斜杠\t含制表符",
    );
    rec.tags.insert("k|1".to_string(), "v\\2".to_string());

    let archive = match exporter.export(&[rec]) {
        Ok(a) => a,
        Err(e) => return assert!(false, "{e}"),
    };
    let encoded = encode_archive(&archive);
    let decoded = match decode_archive(&encoded) {
        Ok(d) => d,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(
        decoded.entries[0].payload,
        "第一行|含竖线\n第二行\\含反斜杠\t含制表符"
    );

    let mut tampered = decoded;
    tampered.entries[0].payload.push('!');
    let err = verify_archive_integrity(&tampered).err();
    assert!(matches!(
        err,
        Some(TelemetryExportError::ChecksumMismatch { .. })
    ));
}

#[test]
fn validates_policy_budget_and_metadata_in_chinese() {
    let mut bad_meta = sample_metadata(PrivacyLevel::Standard);
    bad_meta.bundle_id = "bad|id".to_string();
    let meta_err = bad_meta
        .validate()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(meta_err.contains("支持包编号"));

    let bad_policy = RedactionPolicy::for_level(PrivacyLevel::Standard, 0);
    let pol_err = bad_policy
        .validate()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(pol_err.contains("非零盐值"));

    let bad_budget = ExportBudget {
        max_total_bytes: 128,
        reserved_manifest_bytes: 128,
        ..ExportBudget::default_offline()
    };
    let bud_err = bad_budget
        .validate()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(bud_err.contains("总字节预算"));
}
