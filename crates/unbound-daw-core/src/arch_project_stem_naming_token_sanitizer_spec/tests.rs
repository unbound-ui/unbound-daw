use super::*;

#[test]
fn parses_and_expands_template_with_modifiers_and_escapes() -> Result<(), NamingSanitizerError> {
    let registry = TokenRegistry::daw_default();
    let tpl = NamingTemplate::parse(
        "{{STEM}}_{index:pad3}_{project:slug}_{stem:upper}_{region:default=full}_{bpm}bpm}}",
    )?;
    let mut ctx = StemTokenContext::new();
    ctx.insert("project", "Summer Night! Mix");
    ctx.insert("stem", "Lead Vocal");
    ctx.insert("index", "7");
    ctx.insert("bpm", "128");

    let refs = tpl.referenced_tokens();
    assert!(refs.contains("index"));
    assert!(refs.contains("project"));
    assert!(refs.contains("stem"));
    assert!(refs.contains("region"));
    assert!(refs.contains("bpm"));

    let expanded = tpl.expand(&registry, &ctx)?;
    assert_eq!(
        expanded,
        "{STEM}_007_summer-night-mix_LEAD VOCAL_full_128bpm}"
    );
    Ok(())
}

#[test]
fn rejects_malformed_templates_with_chinese_errors() {
    let cases = [
        ("", "命名模板不能为空"),
        ("{project", "未闭合"),
        ("project}", "多余的右花括号"),
        ("{}", "令牌名称为空"),
        ("{123bad}", "包含非法字符"),
        ("{project:pad0}", "无效"),
        ("{project:unknownmod}", "无效"),
    ];
    for (raw, expected_substr) in cases {
        let err = NamingTemplate::parse(raw);
        assert!(err.is_err());
        if let Err(e) = err {
            assert!(
                e.message_zh().contains(expected_substr),
                "模板 '{}' 错误 '{}' 未包含 '{}'",
                raw,
                e.message_zh(),
                expected_substr
            );
        }
    }
}

#[test]
fn handles_registry_custom_tokens_and_missing_required() -> Result<(), NamingSanitizerError> {
    let mut registry = TokenRegistry::daw_default();
    registry.register(TokenSpec::new("client", "客户名称", false, "demo"))?;
    let dup = registry.register(TokenSpec::new("client", "重复客户", false, "x"));
    assert!(matches!(
        dup,
        Err(NamingSanitizerError::DuplicateTokenDefinition { .. })
    ));

    let tpl = NamingTemplate::parse("{project}_{stem}_{client:lower}")?;
    let mut ctx = StemTokenContext::new();
    ctx.insert("project", "Alpha");
    let missing = tpl.expand(&registry, &ctx);
    assert!(matches!(
        missing,
        Err(NamingSanitizerError::MissingRequiredToken { .. })
    ));

    ctx.insert("stem", "Drums");
    assert_eq!(tpl.expand(&registry, &ctx)?, "Alpha_Drums_demo");
    ctx.insert("client", "ACME");
    assert_eq!(tpl.expand(&registry, &ctx)?, "Alpha_Drums_acme");

    let unknown_tpl = NamingTemplate::parse("{project}_{nope}")?;
    let unknown_err = unknown_tpl.expand(&registry, &ctx);
    assert!(matches!(
        unknown_err,
        Err(NamingSanitizerError::UnknownToken { .. })
    ));
    Ok(())
}

#[test]
fn sanitizes_illegal_chars_per_platform() -> Result<(), NamingSanitizerError> {
    let raw = "Kick:Drums/Bus*1?<v2>|\t\"Mix\"... ";

    let win = SanitizationPolicy::for_platform(TargetPlatform::Windows).sanitize_stem(raw)?;
    assert_eq!(win.value, "Kick_Drums_Bus_1_v2_Mix");
    assert!(
        win.actions
            .contains(&SanitizationAction::ReplacedIllegalChar)
    );
    assert!(
        win.actions
            .contains(&SanitizationAction::RemovedControlChar)
    );
    assert!(
        win.actions
            .contains(&SanitizationAction::CollapsedSeparator)
    );
    assert!(
        win.actions
            .contains(&SanitizationAction::TrimmedEdgeDotOrSpace)
    );

    let linux = SanitizationPolicy::for_platform(TargetPlatform::Linux).sanitize_stem("a/b:c*d")?;
    assert_eq!(linux.value, "a_b:c*d");

    let mac = SanitizationPolicy::for_platform(TargetPlatform::MacOs).sanitize_stem("a/b:c*d")?;
    assert_eq!(mac.value, "a_b_c*d");

    let cross = SanitizationPolicy::cross_platform_default().sanitize_stem("a/b:c*d")?;
    assert_eq!(cross.value, "a_b_c_d");
    Ok(())
}

#[test]
fn neutralizes_windows_reserved_names_and_dot_segments() -> Result<(), NamingSanitizerError> {
    let policy = SanitizationPolicy::cross_platform_default();
    for reserved in [
        "CON", "prn", "Aux", "NUL", "com1", "COM9", "lpt1", "LPT9", "con.txt", "CLOCK$",
    ] {
        assert!(is_windows_reserved_name(reserved));
        let res = policy.sanitize_stem(reserved)?;
        assert!(res.value.starts_with('_'));
        assert!(
            res.actions
                .contains(&SanitizationAction::EscapedReservedDeviceName)
        );
    }

    let single_dot = policy.sanitize_stem(".")?;
    assert_eq!(single_dot.value, "stem");
    assert!(
        single_dot
            .actions
            .contains(&SanitizationAction::TrimmedEdgeDotOrSpace)
    );

    let linux_dot = SanitizationPolicy::for_platform(TargetPlatform::Linux).sanitize_stem("..")?;
    assert_eq!(linux_dot.value, "_stem");
    assert!(
        linux_dot
            .actions
            .contains(&SanitizationAction::NeutralizedDotSegment)
    );

    let empty = policy.sanitize_stem("   ***   ")?;
    assert_eq!(empty.value, "stem");
    assert!(empty.actions.contains(&SanitizationAction::FallbackApplied));
    Ok(())
}

#[test]
fn resolves_collisions_with_numbering_and_existing_files() -> Result<(), NamingSanitizerError> {
    let registry = TokenRegistry::daw_default();
    let tpl = NamingTemplate::parse("{project}_{stem}")?;
    let sanitization = SanitizationPolicy::cross_platform_default();
    let mut collision = CollisionPolicy::default_numbered();
    collision.number_first_on_collision = false;

    let mut existing = BTreeSet::new();
    existing.insert("Song_Vocal.wav".to_string());
    existing.insert("song_vocal_01.wav".to_string());

    let mut ctx1 = StemTokenContext::new();
    ctx1.insert("project", "Song");
    ctx1.insert("stem", "Vocal");

    let mut ctx2 = StemTokenContext::new();
    ctx2.insert("project", "Song");
    ctx2.insert("stem", "VOCAL");

    let mut ctx3 = StemTokenContext::new();
    ctx3.insert("project", "Song");
    ctx3.insert("stem", "Bass");

    let reqs = vec![
        StemExportRequest::new("t1", ".WAV", ctx1),
        StemExportRequest::new("t2", "wav", ctx2),
        StemExportRequest::new("t3", "wav", ctx3),
    ];

    let manifest = plan_stem_exports(&tpl, &registry, &sanitization, &collision, &reqs, &existing)?;
    assert_eq!(manifest.entries.len(), 3);
    assert_eq!(manifest.entries[0].file_name, "Song_Vocal_02.wav");
    assert_eq!(manifest.entries[0].collision_number, Some(2));
    assert_eq!(manifest.entries[1].file_name, "Song_VOCAL_03.wav");
    assert_eq!(manifest.entries[1].collision_number, Some(3));
    assert_eq!(manifest.entries[2].file_name, "Song_Bass.wav");
    assert_eq!(manifest.entries[2].collision_number, None);

    manifest.verify_integrity()?;
    let summary = manifest.summarize_zh();
    assert!(summary.contains("总条目: 3"));
    assert!(summary.contains("触发重名编号: 2"));
    Ok(())
}

#[test]
fn supports_collision_reject_parens_and_prefix_strategies() -> Result<(), NamingSanitizerError> {
    let registry = TokenRegistry::daw_default();
    let tpl = NamingTemplate::parse("{project}_{stem}")?;
    let sanitization = SanitizationPolicy::cross_platform_default();
    let empty_existing = BTreeSet::new();

    let mut ctx = StemTokenContext::new();
    ctx.insert("project", "P");
    ctx.insert("stem", "S");
    let reqs = vec![
        StemExportRequest::new("a", "wav", ctx.clone()),
        StemExportRequest::new("b", "wav", ctx),
    ];

    let mut reject_policy = CollisionPolicy::default_numbered();
    reject_policy.strategy = CollisionStrategy::Reject;
    let err = plan_stem_exports(
        &tpl,
        &registry,
        &sanitization,
        &reject_policy,
        &reqs,
        &empty_existing,
    );
    assert!(matches!(
        err,
        Err(NamingSanitizerError::CollisionDetected { .. })
    ));

    let mut parens_policy = CollisionPolicy::default_numbered();
    parens_policy.strategy = CollisionStrategy::SuffixParens;
    parens_policy.number_first_on_collision = true;
    let parens_manifest = plan_stem_exports(
        &tpl,
        &registry,
        &sanitization,
        &parens_policy,
        &reqs,
        &empty_existing,
    )?;
    assert_eq!(parens_manifest.entries[0].file_name, "P_S (01).wav");
    assert_eq!(parens_manifest.entries[1].file_name, "P_S (02).wav");

    let mut prefix_policy = CollisionPolicy::default_numbered();
    prefix_policy.strategy = CollisionStrategy::PrefixNumber;
    prefix_policy.always_number = true;
    prefix_policy.start_index = 10;
    prefix_policy.step = 5;
    let prefix_manifest = plan_stem_exports(
        &tpl,
        &registry,
        &sanitization,
        &prefix_policy,
        &reqs,
        &empty_existing,
    )?;
    assert_eq!(prefix_manifest.entries[0].file_name, "10_P_S.wav");
    assert_eq!(prefix_manifest.entries[1].file_name, "15_P_S.wav");
    Ok(())
}

#[test]
fn truncates_unicode_safely_within_byte_and_utf16_budgets() -> Result<(), NamingSanitizerError> {
    let registry = TokenRegistry::daw_default();
    let tpl = NamingTemplate::parse("{project}_{stem}")?;
    let mut sanitization = SanitizationPolicy::for_platform(TargetPlatform::Linux);
    sanitization.max_filename_length = 24;
    sanitization.length_unit = LengthLimitUnit::Utf8Bytes;

    let mut ctx = StemTokenContext::new();
    ctx.insert("project", "中文工程名");
    ctx.insert("stem", "主唱人声干轨导出测试");

    let reqs = vec![StemExportRequest::new("u1", "flac", ctx)];
    let manifest = plan_stem_exports(
        &tpl,
        &registry,
        &sanitization,
        &CollisionPolicy::default_numbered(),
        &reqs,
        &BTreeSet::new(),
    )?;
    let entry = &manifest.entries[0];
    assert!(entry.file_name.ends_with(".flac"));
    assert!(entry.file_name.len() <= 24);
    assert!(
        entry
            .actions
            .contains(&SanitizationAction::TruncatedToLimit)
    );

    let emoji_cut = LengthLimitUnit::Utf16CodeUnits.truncate_to("A🎵B🎵C", 4);
    assert_eq!(emoji_cut, "A🎵B");
    Ok(())
}

#[test]
fn detects_manifest_fingerprint_tampering_and_invalid_policies() -> Result<(), NamingSanitizerError>
{
    let registry = TokenRegistry::daw_default();
    let tpl = NamingTemplate::parse("{project}_{stem}")?;
    let sanitization = SanitizationPolicy::cross_platform_default();
    let collision = CollisionPolicy::default_numbered();

    let mut ctx = StemTokenContext::new();
    ctx.insert("project", "TrackSet");
    ctx.insert("stem", "Keys");
    let reqs = vec![StemExportRequest::new("k1", "wav", ctx)];
    let mut manifest = plan_stem_exports(
        &tpl,
        &registry,
        &sanitization,
        &collision,
        &reqs,
        &BTreeSet::new(),
    )?;
    manifest.verify_integrity()?;

    manifest.entries[0].file_name = "Tampered.wav".to_string();
    let tamper_err = manifest.verify_integrity();
    assert!(matches!(
        tamper_err,
        Err(NamingSanitizerError::ManifestFingerprintMismatch { .. })
    ));

    let mut bad_policy = SanitizationPolicy::cross_platform_default();
    bad_policy.replacement_char = '/';
    assert!(matches!(
        bad_policy.validate(),
        Err(NamingSanitizerError::InvalidReplacementChar { .. })
    ));

    let mut bad_len = SanitizationPolicy::cross_platform_default();
    bad_len.max_filename_length = 4;
    assert!(matches!(
        bad_len.validate(),
        Err(NamingSanitizerError::InvalidMaxLength { .. })
    ));

    let mut bad_collision = CollisionPolicy::default_numbered();
    bad_collision.step = 0;
    assert!(matches!(
        bad_collision.validate(),
        Err(NamingSanitizerError::InvalidCounterStep)
    ));
    Ok(())
}
