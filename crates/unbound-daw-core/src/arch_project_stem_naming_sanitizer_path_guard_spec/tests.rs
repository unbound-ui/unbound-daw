use std::collections::BTreeMap;

use super::{
    AudioContainerFormat, CaseFoldPolicy, CollisionStrategy, GuardDecision, PathViolationKind,
    SanitizerPolicy, StemExportContext, StemExportItem, StemNamingError, SymlinkRule,
    TargetOsProfile, TrackRole, WhitespacePolicy, audit_export_batch, is_windows_reserved_name,
    normalize_and_guard_relative_dir, parse_template, render_template, resolve_stem_export_batch,
    sanitize_component, validate_output_root, verify_batch_integrity,
};

fn sample_context() -> StemExportContext {
    let mut custom = BTreeMap::new();
    custom.insert("client".to_string(), "StudioA".to_string());
    StemExportContext {
        project_name: "Midnight Session".to_string(),
        date_iso: "2027-01-02".to_string(),
        sample_rate_hz: 48000,
        bit_depth: 24,
        range_label: "Full".to_string(),
        bpm: 120,
        custom_tokens: custom,
    }
}

fn make_item(
    id: u64,
    index: u32,
    name: &str,
    bus: &str,
    role: TrackRole,
    dir: &str,
) -> StemExportItem {
    StemExportItem {
        track_id: id,
        track_index: index,
        track_name: name.to_string(),
        bus_name: bus.to_string(),
        role,
        take_number: 1,
        channel_layout: "ST".to_string(),
        sub_dir_hint: dir.to_string(),
        custom_filename_override: None,
    }
}

#[test]
fn sanitizes_forbidden_bidi_and_reserved_names() {
    let policy = SanitizerPolicy::cross_platform_strict();
    let res = sanitize_component("CON.lead", &policy);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert!(is_windows_reserved_name("CON.lead"));
        assert!(is_windows_reserved_name("lpt9"));
        assert!(is_windows_reserved_name("aux "));
        assert!(!is_windows_reserved_name("CONSOLE"));
        assert_eq!(r.sanitized, "CON.lead_stem");
        assert!(
            r.violations
                .iter()
                .any(|v| v.kind == PathViolationKind::ReservedDeviceName)
        );
    }

    let bidi = sanitize_component("vocal\u{202E}gpj.wav", &policy);
    assert!(bidi.is_ok());
    if let Ok(r) = bidi {
        assert!(!r.sanitized.contains('\u{202E}'));
        assert!(
            r.violations
                .iter()
                .any(|v| v.kind == PathViolationKind::UnicodeBidiControl)
        );
    }

    let bad = sanitize_component("  ...Lead: Vocal* / Take?  . ", &policy);
    assert!(bad.is_ok());
    if let Ok(r) = bad {
        assert!(!r.sanitized.starts_with('.'));
        assert!(!r.sanitized.ends_with('.'));
        assert!(!r.sanitized.contains(':'));
        assert!(!r.sanitized.contains('*'));
        assert!(!r.sanitized.contains('?'));
        assert!(!r.sanitized.contains('/'));
    }
}

#[test]
fn rejects_null_traversal_absolute_drive_unc_ads_and_symlink_escape() {
    let policy = SanitizerPolicy::cross_platform_strict();

    assert!(matches!(
        sanitize_component("bad\0name", &policy),
        Err(StemNamingError::NullByteDetected(_))
    ));
    assert!(matches!(
        normalize_and_guard_relative_dir("../secret", &policy, &[]),
        Err(StemNamingError::PathTraversalDetected(_))
    ));
    assert!(matches!(
        normalize_and_guard_relative_dir("drums/../../etc", &policy, &[]),
        Err(StemNamingError::PathTraversalDetected(_))
    ));
    assert!(matches!(
        normalize_and_guard_relative_dir("/etc/passwd", &policy, &[]),
        Err(StemNamingError::AbsolutePathNotAllowed(_))
    ));
    assert!(matches!(
        normalize_and_guard_relative_dir("C:\\Temp\\stems", &policy, &[]),
        Err(StemNamingError::WindowsDriveNotAllowed(_))
    ));
    assert!(matches!(
        normalize_and_guard_relative_dir("\\\\server\\share", &policy, &[]),
        Err(StemNamingError::WindowsUncNotAllowed(_))
    ));
    assert!(matches!(
        normalize_and_guard_relative_dir("drums/kick:stream", &policy, &[]),
        Err(StemNamingError::AlternateDataStreamDetected(_))
    ));

    let escape_rules = vec![SymlinkRule {
        link_relative_path: "drums/link".to_string(),
        target_relative_path: "../../../outside".to_string(),
    }];
    assert!(matches!(
        normalize_and_guard_relative_dir("drums/link/sub", &policy, &escape_rules),
        Err(StemNamingError::SymlinkEscapeDetected { .. })
    ));

    let safe_rules = vec![SymlinkRule {
        link_relative_path: "drums/link".to_string(),
        target_relative_path: "../shared".to_string(),
    }];
    let ok_dir = normalize_and_guard_relative_dir("drums/link/kick", &policy, &safe_rules);
    assert!(ok_dir.is_ok());
    if let Ok((dir, _, _)) = ok_dir {
        assert_eq!(dir, "drums/link/kick");
    }
}

#[test]
fn parses_and_renders_templates_with_escaped_braces() {
    let ctx = sample_context();
    let item = make_item(7, 3, "Lead Vocal", "VoxBus", TrackRole::Vocal, "vox");
    let ast = parse_template("{{raw}}_{project}_{track_index}_{role}_{track_name}_{custom:client}");
    assert!(ast.is_ok());
    if let Ok(parsed) = ast {
        let rendered = render_template(&parsed, &ctx, &item);
        assert!(rendered.is_ok());
        if let Ok(text) = rendered {
            assert_eq!(text, "{raw}_Midnight Session_03_vocal_Lead Vocal_StudioA");
        }
    }

    assert!(matches!(
        parse_template("{unknown_token}"),
        Err(StemNamingError::UnknownTemplateToken(_))
    ));
    assert!(matches!(
        parse_template("{project"),
        Err(StemNamingError::InvalidTemplateSyntax(_))
    ));
    assert!(matches!(
        parse_template("plain_text_only"),
        Err(StemNamingError::InvalidTemplateSyntax(_))
    ));
    assert!(matches!(
        parse_template("{}"),
        Err(StemNamingError::InvalidTemplateSyntax(_))
    ));
}

#[test]
fn resolves_exact_and_case_insensitive_collisions_deterministically() {
    let ctx = sample_context();
    let policy = SanitizerPolicy::cross_platform_strict();
    let items = vec![
        make_item(1, 1, "Synth", "Main", TrackRole::Synth, "keys"),
        make_item(2, 2, "Synth", "Main", TrackRole::Synth, "keys"),
        make_item(3, 3, "synth", "Main", TrackRole::Synth, "keys"),
    ];

    let plan = resolve_stem_export_batch(
        "D:\\Exports\\Album",
        "{track_name}",
        &ctx,
        &items,
        &policy,
        &[],
    );
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.output_root, "D:/Exports/Album");
        assert_eq!(p.exact_collisions_resolved, 1);
        assert_eq!(p.case_collisions_resolved, 2);
        assert_eq!(p.items[0].file_name, "Synth.wav");
        assert_eq!(p.items[1].file_name, "Synth_01.wav");
        assert_eq!(p.items[2].file_name, "synth_02.wav");
        assert!(verify_batch_integrity(&p, &policy).is_ok());
        let audit = audit_export_batch(&p);
        assert!(audit.passed);
        assert_eq!(audit.unique_relative_paths, 3);
        assert_eq!(audit.unique_folded_paths, 3);
        assert!(audit.summary_zh.contains("审计通过"));
    }
}

#[test]
fn rejects_duplicate_when_strategy_is_reject() {
    let ctx = sample_context();
    let mut policy = SanitizerPolicy::cross_platform_strict();
    policy.collision_strategy = CollisionStrategy::RejectDuplicate;
    let items = vec![
        make_item(10, 1, "Kick", "Drums", TrackRole::Drum, ""),
        make_item(11, 2, "kick", "Drums", TrackRole::Drum, ""),
    ];
    let res =
        resolve_stem_export_batch("/exports/run1", "{track_name}", &ctx, &items, &policy, &[]);
    assert!(matches!(
        res,
        Err(StemNamingError::CaseInsensitivePathCollision { .. })
    ));
}

#[test]
fn preserves_utf8_boundaries_and_enforces_path_limits() {
    let ctx = sample_context();
    let mut policy = SanitizerPolicy::posix_archive_default();
    policy.max_component_bytes = 24;
    policy.max_component_chars = 16;
    policy.max_full_path_bytes = 128;
    policy.format = AudioContainerFormat::Flac;
    policy.whitespace = WhitespacePolicy::CollapseToHyphen;
    policy.case_fold = CaseFoldPolicy::LowerAscii;

    let items = vec![
        make_item(
            21,
            1,
            "主唱人声轨超长标题测试名称一二三四五六",
            "Vox",
            TrackRole::Vocal,
            "人声",
        ),
        make_item(
            22,
            2,
            "主唱人声轨超长标题测试名称一二三四五六",
            "Vox",
            TrackRole::Vocal,
            "人声",
        ),
    ];
    let plan =
        resolve_stem_export_batch("/archive/stems", "{track_name}", &ctx, &items, &policy, &[]);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        for item in &p.items {
            assert!(item.file_name.len() <= policy.max_component_bytes);
            assert!(item.full_path.len() <= policy.max_full_path_bytes);
            assert!(item.file_name.ends_with(".flac"));
            assert_eq!(item.decision, GuardDecision::AllowedWithNormalization);
        }
        assert!(verify_batch_integrity(&p, &policy).is_ok());
    }
}

#[test]
fn validates_root_and_detects_tampered_fingerprint() {
    assert!(matches!(
        validate_output_root("", TargetOsProfile::CrossPlatformStrict),
        Err(StemNamingError::InvalidOutputRoot(_))
    ));
    assert!(matches!(
        validate_output_root("/tmp/../etc", TargetOsProfile::PosixUnix),
        Err(StemNamingError::PathTraversalDetected(_))
    ));

    let ctx = sample_context();
    let policy = SanitizerPolicy::windows_studio_safe();
    let items = vec![make_item(100, 1, "Bass", "LowEnd", TrackRole::Bass, "bass")];
    let plan = resolve_stem_export_batch(
        "C:\\Mix\\Out",
        "{track_index}_{track_name}",
        &ctx,
        &items,
        &policy,
        &[],
    );
    assert!(plan.is_ok());
    if let Ok(mut p) = plan {
        assert!(verify_batch_integrity(&p, &policy).is_ok());
        p.items[0].fingerprint_hex = "0000000000000000".to_string();
        assert!(matches!(
            verify_batch_integrity(&p, &policy),
            Err(StemNamingError::FingerprintMismatch { .. })
        ));
    }
}

#[test]
fn rejects_duplicate_track_id_and_oversized_batch() {
    let ctx = sample_context();
    let mut policy = SanitizerPolicy::macos_apfs_default();
    policy.max_stems_per_batch = 1;
    let items = vec![
        make_item(1, 1, "A", "Bus", TrackRole::Music, ""),
        make_item(2, 2, "B", "Bus", TrackRole::Music, ""),
    ];
    assert!(matches!(
        resolve_stem_export_batch("/Users/mix/out", "{track_name}", &ctx, &items, &policy, &[]),
        Err(StemNamingError::TooManyStems { count: 2, limit: 1 })
    ));

    policy.max_stems_per_batch = 10;
    let dup = vec![
        make_item(5, 1, "A", "Bus", TrackRole::Music, ""),
        make_item(5, 2, "B", "Bus", TrackRole::Music, ""),
    ];
    assert!(matches!(
        resolve_stem_export_batch("/Users/mix/out", "{track_name}", &ctx, &dup, &policy, &[]),
        Err(StemNamingError::DuplicateTrackId(5))
    ));
}
