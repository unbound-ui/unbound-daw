use super::*;

#[test]
fn parse_and_expand_core_tokens() -> Result<(), String> {
    let tpl = parse_template("${tracknum%2}_${project}_${track}_${bpm}bpm_${date}_${samplerate}Hz")
        .map_err(|e| e.to_string())?;
    assert_eq!(tpl.token_count(), 6);
    assert!(tpl.used_tokens().contains("track"));
    assert!(tpl.used_tokens().contains("bpm"));
    assert!(tpl.used_tokens().contains("date"));
    assert!(tpl.used_tokens().contains("samplerate"));

    let ctx = StemTokenContext::new("t1")
        .with_track_index(3)
        .with_project("Dawn")
        .with_track("Lead Vocal")
        .with_bpm("128.5")
        .with_date("2027-01-02")
        .with_sample_rate(48000);

    let expanded =
        expand_template(&tpl, &ctx, &TokenExpandOptions::default()).map_err(|e| e.to_string())?;
    assert_eq!(expanded, "03_Dawn_Lead Vocal_128p5bpm_2027-01-02_48000Hz");
    Ok(())
}

#[test]
fn parse_bare_tokens_escape_and_errors() -> Result<(), String> {
    let tpl = parse_template("$$stem_$track-$bpm-$date-$samplerate").map_err(|e| e.to_string())?;
    let ctx = StemTokenContext::new("t1")
        .with_track("Kick")
        .with_bpm("120")
        .with_date("20270102")
        .with_sample_rate(44100);
    let opts = TokenExpandOptions {
        samplerate_khz: true,
        ..TokenExpandOptions::default()
    };
    let expanded = expand_template(&tpl, &ctx, &opts).map_err(|e| e.to_string())?;
    assert_eq!(expanded, "$stem_Kick-120-20270102-441k");

    assert!(matches!(
        parse_template(""),
        Err(NamingError::EmptyTemplate)
    ));
    assert!(matches!(
        parse_template("${track"),
        Err(NamingError::UnclosedBrace { .. })
    ));
    assert!(matches!(
        parse_template("foo}"),
        Err(NamingError::UnexpectedClosingBrace { .. })
    ));
    assert!(matches!(
        parse_template("${ }"),
        Err(NamingError::EmptyTokenName { .. })
    ));
    Ok(())
}

#[test]
fn unknown_token_and_default_value_policies() -> Result<(), String> {
    let tpl_with_def =
        parse_template("${track:fallback}_${custom_tag:raw}").map_err(|e| e.to_string())?;
    let ctx = StemTokenContext::new("t1");
    let out = expand_template(&tpl_with_def, &ctx, &TokenExpandOptions::default())
        .map_err(|e| e.to_string())?;
    assert_eq!(out, "fallback_raw");

    let tpl_unknown = parse_template("${track}_$unknown_key").map_err(|e| e.to_string())?;
    let ctx2 = StemTokenContext::new("t2").with_track("Bass");
    let err = expand_template(&tpl_unknown, &ctx2, &TokenExpandOptions::default());
    assert!(matches!(err, Err(NamingError::UnknownToken { .. })));

    let preserve = TokenExpandOptions {
        unknown_policy: UnknownTokenPolicy::PreserveLiteral,
        ..TokenExpandOptions::default()
    };
    assert_eq!(
        expand_template(&tpl_unknown, &ctx2, &preserve).map_err(|e| e.to_string())?,
        "Bass_$unknown_key"
    );

    let replace = TokenExpandOptions {
        unknown_policy: UnknownTokenPolicy::ReplaceFallback,
        unknown_fallback: "na".to_string(),
        ..TokenExpandOptions::default()
    };
    assert_eq!(
        expand_template(&tpl_unknown, &ctx2, &replace).map_err(|e| e.to_string())?,
        "Bass_na"
    );
    Ok(())
}

#[test]
fn cross_platform_illegal_chars_and_reserved_names() {
    let policy = SanitizePolicy::default();
    let (san, diag) = sanitize_stem("  Vocal:Lead/Main*Take?\"1\"<|>\\ \t\n . ", &policy);
    assert_eq!(san, "Vocal_Lead_Main_Take_1");
    assert!(diag.replaced_chars >= 6);
    assert!(diag.removed_control_chars >= 2);
    assert!(diag.trimmed_edges);

    for reserved in [
        "CON", "prn", "Aux", "NUL", "com1", "LPT9", "con.bak", "NUL.wav",
    ] {
        assert!(is_windows_reserved_device_name(reserved));
        let (out, d) = sanitize_stem(reserved, &policy);
        assert!(d.reserved_name_escaped);
        assert!(!is_windows_reserved_device_name(&out));
    }

    assert!(!is_windows_reserved_device_name("CONSOLE"));
    assert!(!is_windows_reserved_device_name("COM10"));
    assert!(!is_windows_reserved_device_name("LPT0"));

    let (hidden, hdiag) = sanitize_stem(".secret_bus", &policy);
    assert_eq!(hidden, "_secret_bus");
    assert!(hdiag.hidden_dot_escaped);

    let (empty, ediag) = sanitize_stem("   \r\n   ", &policy);
    assert_eq!(empty, "untitled_stem");
    assert!(ediag.fallback_used);
}

#[test]
fn platform_specific_char_rules() {
    assert!(is_forbidden_char('/', TargetPlatform::Linux));
    assert!(!is_forbidden_char(':', TargetPlatform::Linux));
    assert!(!is_forbidden_char('*', TargetPlatform::Linux));
    assert!(is_forbidden_char(':', TargetPlatform::MacOs));
    assert!(is_forbidden_char('/', TargetPlatform::MacOs));
    assert!(!is_forbidden_char('?', TargetPlatform::MacOs));
    assert!(is_forbidden_char('?', TargetPlatform::Windows));
    assert!(is_forbidden_char(':', TargetPlatform::CrossPlatformUnion));
}

#[test]
fn case_insensitive_collision_numbering_and_budget() -> Result<(), String> {
    let config = ExportPipelineConfig {
        directory: "/exports/album".to_string(),
        extension: ".WAV".to_string(),
        path_separator: '/',
        expand_options: TokenExpandOptions::default(),
        sanitize_policy: SanitizePolicy::default(),
        budget_config: PathBudgetConfig::cross_platform_safe(),
        collision_policy: CollisionPolicy {
            style: CollisionStyle::UnderscoreNumber,
            start_index: 2,
            zero_pad_width: 2,
            max_attempts: 50,
        },
    };
    let contexts = vec![
        StemTokenContext::new("t1").with_track("Lead"),
        StemTokenContext::new("t2").with_track("lead"),
        StemTokenContext::new("t3").with_track("LEAD"),
    ];
    let existing = vec!["Lead_02.wav"];
    let plan =
        plan_stem_exports("$track", &contexts, &existing, &config).map_err(|e| e.to_string())?;
    assert_eq!(plan.entries.len(), 3);
    assert_eq!(plan.entries[0].filename, "Lead.wav");
    assert_eq!(plan.entries[0].collision_index, None);
    assert_eq!(plan.entries[1].filename, "lead_03.wav");
    assert_eq!(plan.entries[1].collision_index, Some(3));
    assert_eq!(plan.entries[2].filename, "LEAD_04.wav");
    assert_eq!(plan.entries[2].collision_index, Some(4));
    assert_eq!(plan.collision_count, 2);

    let manifest = encode_manifest(&plan);
    let verified_fp = verify_manifest(&manifest).map_err(|e| e.to_string())?;
    assert_eq!(verified_fp, plan.manifest_fingerprint);
    Ok(())
}

#[test]
fn utf8_and_utf16_path_length_budget_truncation() -> Result<(), String> {
    let long_cjk = "主唱旋律轨".repeat(12);
    let config = ExportPipelineConfig {
        directory: "/d".to_string(),
        extension: "wav".to_string(),
        path_separator: '/',
        expand_options: TokenExpandOptions::default(),
        sanitize_policy: SanitizePolicy::default(),
        budget_config: PathBudgetConfig {
            max_filename_units: 32,
            max_full_path_units: 40,
            filename_unit: LengthUnit::Utf8Bytes,
            full_path_unit: LengthUnit::Utf16CodeUnits,
            truncation_strategy: TruncationStrategy::Tail,
            middle_ellipsis: "~".to_string(),
            reserve_suffix_chars: 4,
        },
        collision_policy: CollisionPolicy::default(),
    };
    let contexts = vec![
        StemTokenContext::new("c1").with_track(&long_cjk),
        StemTokenContext::new("c2").with_track(&long_cjk),
    ];
    let plan = plan_stem_exports("$track", &contexts, &[], &config).map_err(|e| e.to_string())?;
    assert_eq!(plan.truncated_count, 2);
    assert_eq!(plan.collision_count, 1);
    for entry in &plan.entries {
        assert!(measure_length(&entry.filename, LengthUnit::Utf8Bytes) <= 32);
        assert!(measure_length(&entry.full_path, LengthUnit::Utf16CodeUnits) <= 40);
        assert!(entry.filename.ends_with(".wav"));
    }
    assert_ne!(
        plan.entries[0].filename.to_lowercase(),
        plan.entries[1].filename.to_lowercase()
    );
    Ok(())
}

#[test]
fn batch_validation_and_chinese_errors() {
    let config = ExportPipelineConfig::new("/out", "wav");
    let empty_err = plan_stem_exports("$track", &[], &[], &config);
    assert!(matches!(empty_err, Err(NamingError::EmptyBatch)));
    if let Err(e) = empty_err {
        assert!(e.to_string().contains("不能为空"));
    }

    let dup_ctx = vec![
        StemTokenContext::new("same").with_track("A"),
        StemTokenContext::new("same").with_track("B"),
    ];
    let dup_err = plan_stem_exports("$track", &dup_ctx, &[], &config);
    assert!(matches!(dup_err, Err(NamingError::DuplicateTrackId { .. })));

    let bad_dir = ExportPipelineConfig::new(&"a".repeat(300), "wav");
    let ctx = vec![StemTokenContext::new("x").with_track("A")];
    let dir_err = plan_stem_exports("$track", &ctx, &[], &bad_dir);
    assert!(matches!(dir_err, Err(NamingError::DirectoryTooLong { .. })));

    let bad_manifest = verify_manifest("WRONG_HEADER\n");
    assert!(matches!(
        bad_manifest,
        Err(NamingError::ManifestCorrupted { .. })
    ));
}
