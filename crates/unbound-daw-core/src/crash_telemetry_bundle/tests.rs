use std::collections::BTreeMap;

use crate::crash_telemetry_bundle::{
    BreadcrumbRing, CRASH_TELEMETRY_SCHEMA_KEY, MAX_BREADCRUMBS, RedactionAuditReport,
    RedactionPolicy, TelemetryBundleError, TelemetryConsentState, crc32c, decode_bundle_json,
    encode_bundle_json, export_offline_diagnostic_bundle, fnv1a_64, load_crash_telemetry_bundle,
    remove_crash_telemetry_bundle, save_crash_telemetry_bundle, scrub_text,
    verify_bundle_integrity,
};
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_test_project() -> Result<Project, Box<dyn std::error::Error>> {
    let bpm = BpmMilli::new(120_000)?;
    let ts = TimeSignature::new(4, BeatUnit::Quarter)?;
    let name = NonEmptyString::new("诊断包测试工程")?;
    Ok(Project::new(name, Timebase::new(bpm, ts)))
}

fn test_policy() -> RedactionPolicy {
    RedactionPolicy {
        home_dir_tokens: vec!["/custom/studio/alice".to_string()],
        username_tokens: vec!["alice_smith".to_string(), "alice".to_string()],
        secret_prefixes: vec!["Bearer ".to_string(), "sk-".to_string(), "ghp_".to_string()],
        redact_audio_filenames: true,
    }
}

fn sample_digests() -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let mut dsp = BTreeMap::new();
    dsp.insert("sample_rate_hz".to_string(), "48000".to_string());
    dsp.insert(
        "active_stem".to_string(),
        "/Users/bob/Music/secret_mix.wav".to_string(),
    );
    let mut ui = BTreeMap::new();
    ui.insert("theme".to_string(), "Dark".to_string());
    ui.insert(
        "token_hint".to_string(),
        "Bearer eyJhbGciOiJIUzI1NiJ9".to_string(),
    );
    (dsp, ui)
}

#[test]
fn scrub_windows_home_dir_removes_path_and_user() {
    let policy = RedactionPolicy::default_strict();
    let mut audit = RedactionAuditReport::default();
    let raw = r"Failed opening C:\Users\Alice\Documents\session.udaw";
    let cleaned = scrub_text(raw, &policy, &mut audit);
    assert!(!cleaned.contains(r"C:\Users\Alice"));
    assert!(!cleaned.contains("Alice"));
    assert!(!cleaned.contains("session.udaw"));
    assert_eq!(audit.paths_scrubbed, 1);
    assert_eq!(audit.media_names_scrubbed, 1);
}

#[test]
fn scrub_windows_forward_slash_home_dir() {
    let policy = RedactionPolicy::default_strict();
    let mut audit = RedactionAuditReport::default();
    let raw = "path=D:/Users/studio_user/AppData/log.txt";
    let cleaned = scrub_text(raw, &policy, &mut audit);
    assert!(!cleaned.contains("D:/Users/studio_user"));
    assert!(!cleaned.contains("studio_user"));
    assert_eq!(audit.paths_scrubbed, 1);
}

#[test]
fn scrub_macos_home_dir() {
    let policy = RedactionPolicy::default_strict();
    let mut audit = RedactionAuditReport::default();
    let raw = "Reading /Users/bob/Music/vocal_take_03.flac";
    let cleaned = scrub_text(raw, &policy, &mut audit);
    assert!(!cleaned.contains("/Users/bob"));
    assert!(!cleaned.contains("bob"));
    assert!(!cleaned.contains("vocal_take_03.flac"));
    assert_eq!(audit.paths_scrubbed, 1);
    assert_eq!(audit.media_names_scrubbed, 1);
}

#[test]
fn scrub_linux_home_dir() {
    let policy = RedactionPolicy::default_strict();
    let mut audit = RedactionAuditReport::default();
    let raw = "Cache miss at /home/charlie/.cache/unbound/master_final.mp3";
    let cleaned = scrub_text(raw, &policy, &mut audit);
    assert!(!cleaned.contains("/home/charlie"));
    assert!(!cleaned.contains("charlie"));
    assert!(!cleaned.contains("master_final.mp3"));
    assert_eq!(audit.paths_scrubbed, 1);
    assert_eq!(audit.media_names_scrubbed, 1);
}

#[test]
fn scrub_custom_home_dir_tokens_slash_normalized() {
    let policy = test_policy();
    let mut audit = RedactionAuditReport::default();
    let raw = r"p1=/custom/studio/alice/a p2=\custom\studio\alice\b";
    let cleaned = scrub_text(raw, &policy, &mut audit);
    assert!(!cleaned.contains("/custom/studio/alice"));
    assert!(!cleaned.contains(r"\custom\studio\alice"));
    assert_eq!(audit.paths_scrubbed, 2);
}

#[test]
fn scrub_usernames_longest_first_zero_leak() {
    let policy = test_policy();
    let mut audit = RedactionAuditReport::default();
    let raw = "owner=alice_smith reviewer=alice";
    let cleaned = scrub_text(raw, &policy, &mut audit);
    assert!(!cleaned.contains("alice_smith"));
    assert!(!cleaned.contains("alice"));
    assert_eq!(audit.usernames_scrubbed, 2);
}

#[test]
fn scrub_secret_prefixes_bearer_sk_ghp_api_key_password() {
    let policy = test_policy();
    let mut audit = RedactionAuditReport::default();
    let raw = "auth='Bearer super-secret-jwt' openai=sk-proj123456789 gh=ghp_abcdef999 api_key=key42 password=pw!99";
    let cleaned = scrub_text(raw, &policy, &mut audit);
    assert!(!cleaned.contains("super-secret-jwt"));
    assert!(!cleaned.contains("sk-proj123456789"));
    assert!(!cleaned.contains("ghp_abcdef999"));
    assert!(!cleaned.contains("key42"));
    assert!(!cleaned.contains("pw!99"));
    assert_eq!(audit.secrets_scrubbed, 5);
}

#[test]
fn scrub_audio_and_project_extensions_case_insensitive() {
    let policy = RedactionPolicy::default_strict();
    let mut audit = RedactionAuditReport::default();
    let raw = "files: Song.WAV, Loop.Mid, Demo.UDAW, Stem.aiff, Track.OGG, Master.m4a";
    let cleaned = scrub_text(raw, &policy, &mut audit);
    for forbidden in [
        "Song.WAV",
        "Loop.Mid",
        "Demo.UDAW",
        "Stem.aiff",
        "Track.OGG",
        "Master.m4a",
    ] {
        assert!(!cleaned.contains(forbidden));
    }
    assert_eq!(audit.media_names_scrubbed, 6);
}

#[test]
fn scrub_audio_filenames_respects_disabled_flag() {
    let mut policy = RedactionPolicy::default_strict();
    policy.redact_audio_filenames = false;
    let mut audit = RedactionAuditReport::default();
    let raw = "playing track_demo.wav";
    let cleaned = scrub_text(raw, &policy, &mut audit);
    assert!(cleaned.contains("track_demo.wav"));
    assert_eq!(audit.media_names_scrubbed, 0);
}

#[test]
fn scrub_multibyte_utf8_preserves_char_boundaries() {
    let policy = test_policy();
    let mut audit = RedactionAuditReport::default();
    let raw =
        "中文日志：用户 alice_smith 打开 /home/bob/工程文件.udaw，凭证 Bearer secret_中文_token。";
    let cleaned = scrub_text(raw, &policy, &mut audit);
    assert!(cleaned.contains("中文日志"));
    assert!(!cleaned.contains("alice_smith"));
    assert!(!cleaned.contains("/home/bob"));
    assert!(!cleaned.contains("工程文件.udaw"));
    assert!(!cleaned.contains("secret_中文_token"));
}

#[test]
fn export_denied_consent_fails_closed() {
    let ring = BreadcrumbRing::new();
    let policy = test_policy();
    let (dsp, ui) = sample_digests();
    let result = export_offline_diagnostic_bundle(
        TelemetryConsentState::Denied,
        &ring,
        &policy,
        dsp,
        ui,
        "dsp_underrun",
    );
    assert_eq!(result, Err(TelemetryBundleError::ConsentDenied));
}

#[test]
fn export_empty_error_class_rejected() {
    let ring = BreadcrumbRing::new();
    let policy = test_policy();
    let result = export_offline_diagnostic_bundle(
        TelemetryConsentState::LocalExportOnly,
        &ring,
        &policy,
        BTreeMap::new(),
        BTreeMap::new(),
        "   ",
    );
    assert_eq!(result, Err(TelemetryBundleError::EmptyErrorClass));
}

#[test]
fn breadcrumb_ring_1000_events_retains_latest_256_monotonic() {
    let mut ring = BreadcrumbRing::new();
    for i in 0_u64..1000 {
        let seq = ring.push(i * 10, "audio", "tick", format!("ev-{i}"));
        assert_eq!(seq, i + 1);
    }
    assert_eq!(ring.len(), MAX_BREADCRUMBS);
    let snap = ring.snapshot();
    assert_eq!(snap.len(), 256);
    assert_eq!(snap[0].seq, 745);
    assert_eq!(snap[255].seq, 1000);
    for pair in snap.windows(2) {
        assert!(pair[0].seq < pair[1].seq);
    }
}

#[test]
fn export_bundle_scrubs_all_fields_and_passes_integrity() -> Result<(), Box<dyn std::error::Error>>
{
    let mut ring = BreadcrumbRing::new();
    ring.push(
        10,
        "io",
        "open_project",
        r"C:\Users\alice\Music\private_album.udaw Bearer tok_12345",
    );
    ring.push(20, "auth", "sync", "user=alice_smith key=sk-live999999");
    let policy = test_policy();
    let (dsp, ui) = sample_digests();
    let bundle = export_offline_diagnostic_bundle(
        TelemetryConsentState::LocalExportOnly,
        &ring,
        &policy,
        dsp,
        ui,
        "fatal_dsp_alice_error",
    )?;
    assert!(verify_bundle_integrity(&bundle));
    assert!(bundle.bundle_id.starts_with("ctb-"));
    assert!(!bundle.error_class.contains("alice"));
    assert_eq!(bundle.breadcrumbs.len(), 2);
    for ev in &bundle.breadcrumbs {
        assert!(!ev.detail_redacted.contains("alice"));
        assert!(!ev.detail_redacted.contains("private_album.udaw"));
        assert!(!ev.detail_redacted.contains("tok_12345"));
        assert!(!ev.detail_redacted.contains("sk-live999999"));
    }
    assert!(
        bundle
            .dsp_digest
            .values()
            .all(|v| !v.contains("/Users/bob") && !v.contains("secret_mix.wav"))
    );
    assert!(
        bundle
            .ui_digest
            .values()
            .all(|v| !v.contains("eyJhbGciOiJIUzI1NiJ9"))
    );
    assert!(bundle.redaction_audit.paths_scrubbed >= 2);
    assert!(bundle.redaction_audit.secrets_scrubbed >= 3);
    assert!(bundle.redaction_audit.media_names_scrubbed >= 2);
    assert!(bundle.redaction_audit.usernames_scrubbed >= 1);
    Ok(())
}

#[test]
fn tamper_breadcrumb_byte_fails_integrity() -> Result<(), Box<dyn std::error::Error>> {
    let mut ring = BreadcrumbRing::new();
    ring.push(1, "dsp", "render", "block_ok");
    let policy = test_policy();
    let mut bundle = export_offline_diagnostic_bundle(
        TelemetryConsentState::LocalExportOnly,
        &ring,
        &policy,
        BTreeMap::new(),
        BTreeMap::new(),
        "dsp_fault",
    )?;
    assert!(verify_bundle_integrity(&bundle));
    bundle.breadcrumbs[0].detail_redacted = "block_oK".to_string();
    assert!(!verify_bundle_integrity(&bundle));
    Ok(())
}

#[test]
fn tamper_dsp_digest_byte_fails_integrity() -> Result<(), Box<dyn std::error::Error>> {
    let ring = BreadcrumbRing::new();
    let mut dsp = BTreeMap::new();
    dsp.insert("sr".to_string(), "48000".to_string());
    let policy = test_policy();
    let mut bundle = export_offline_diagnostic_bundle(
        TelemetryConsentState::LocalExportOnly,
        &ring,
        &policy,
        dsp,
        BTreeMap::new(),
        "dsp_fault",
    )?;
    bundle
        .dsp_digest
        .insert("sr".to_string(), "48001".to_string());
    assert!(!verify_bundle_integrity(&bundle));
    Ok(())
}

#[test]
fn tamper_ui_digest_bundle_id_and_audit_fail_integrity() -> Result<(), Box<dyn std::error::Error>> {
    let ring = BreadcrumbRing::new();
    let mut ui = BTreeMap::new();
    ui.insert("view".to_string(), "mixer".to_string());
    let policy = test_policy();
    let base = export_offline_diagnostic_bundle(
        TelemetryConsentState::LocalExportOnly,
        &ring,
        &policy,
        BTreeMap::new(),
        ui,
        "ui_fault",
    )?;

    let mut b1 = base.clone();
    b1.ui_digest.insert("view".to_string(), "mixes".to_string());
    assert!(!verify_bundle_integrity(&b1));

    let mut b2 = base.clone();
    b2.bundle_id.push('x');
    assert!(!verify_bundle_integrity(&b2));

    let mut b3 = base;
    b3.redaction_audit.secrets_scrubbed += 1;
    assert!(!verify_bundle_integrity(&b3));
    Ok(())
}

#[test]
fn export_bundle_is_deterministic_across_repeated_calls() -> Result<(), Box<dyn std::error::Error>>
{
    let mut ring = BreadcrumbRing::new();
    ring.push(5, "audio", "buf", "xrun=1");
    let policy = test_policy();
    let (dsp, ui) = sample_digests();
    let first = export_offline_diagnostic_bundle(
        TelemetryConsentState::LocalExportOnly,
        &ring,
        &policy,
        dsp.clone(),
        ui.clone(),
        "xrun",
    )?;
    let second = export_offline_diagnostic_bundle(
        TelemetryConsentState::LocalExportOnly,
        &ring,
        &policy,
        dsp,
        ui,
        "xrun",
    )?;
    assert_eq!(first, second);
    Ok(())
}

#[test]
fn project_extra_fields_round_trip_and_remove() -> Result<(), Box<dyn std::error::Error>> {
    let mut project = make_test_project()?;
    let mut ring = BreadcrumbRing::new();
    ring.push(12, "ui", "click", "export_diag");
    let policy = test_policy();
    let (dsp, ui) = sample_digests();
    let bundle = export_offline_diagnostic_bundle(
        TelemetryConsentState::LocalExportOnly,
        &ring,
        &policy,
        dsp,
        ui,
        "manual_report",
    )?;
    assert_eq!(save_crash_telemetry_bundle(&mut project, &bundle), Ok(()));
    assert!(
        project
            .extra_fields
            .contains_key(CRASH_TELEMETRY_SCHEMA_KEY)
    );
    assert_eq!(load_crash_telemetry_bundle(&project), Ok(Some(bundle)));
    assert!(remove_crash_telemetry_bundle(&mut project));
    assert_eq!(load_crash_telemetry_bundle(&project), Ok(None));
    assert!(!remove_crash_telemetry_bundle(&mut project));
    Ok(())
}

#[test]
fn project_extra_fields_detects_corrupted_bundle() -> Result<(), Box<dyn std::error::Error>> {
    let mut project = make_test_project()?;
    let ring = BreadcrumbRing::new();
    let policy = test_policy();
    let bundle = export_offline_diagnostic_bundle(
        TelemetryConsentState::LocalExportOnly,
        &ring,
        &policy,
        BTreeMap::new(),
        BTreeMap::new(),
        "corrupt_test",
    )?;
    assert_eq!(save_crash_telemetry_bundle(&mut project, &bundle), Ok(()));
    if let Some(serde_json::Value::Object(map)) =
        project.extra_fields.get_mut(CRASH_TELEMETRY_SCHEMA_KEY)
    {
        map.insert("crc32c".to_string(), serde_json::json!(0));
    }
    assert_eq!(
        load_crash_telemetry_bundle(&project),
        Err(TelemetryBundleError::IntegrityMismatch)
    );
    Ok(())
}

#[test]
fn json_codec_round_trip_and_rejects_unsupported_schema_version()
-> Result<(), Box<dyn std::error::Error>> {
    let ring = BreadcrumbRing::new();
    let policy = test_policy();
    let bundle = export_offline_diagnostic_bundle(
        TelemetryConsentState::LocalExportOnly,
        &ring,
        &policy,
        BTreeMap::new(),
        BTreeMap::new(),
        "codec_test",
    )?;
    let json = encode_bundle_json(&bundle)?;
    assert_eq!(decode_bundle_json(&json), Ok(bundle));

    let bad_version = json.replace("\"schema_version\":1", "\"schema_version\":99");
    assert_eq!(
        decode_bundle_json(&bad_version),
        Err(TelemetryBundleError::UnsupportedSchemaVersion(99))
    );
    Ok(())
}

#[test]
fn crc32c_and_fnv1a_known_vectors() {
    assert_eq!(crc32c(b"123456789"), 0xE306_9283);
    assert_eq!(fnv1a_64(b""), 0xCBF2_9CE4_8422_2325);
    assert_eq!(fnv1a_64(b"a"), 0xAF63_DC4C_8601_EC8C);
}
