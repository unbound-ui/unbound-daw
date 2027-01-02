use super::*;

fn sample_meta(track_index: usize, track_name: &str) -> StemMetadata {
    StemMetadata {
        project: String::from("DemoSong"),
        track_index,
        track_name: String::from(track_name),
        bpm: 120,
        sample_rate: 48000,
        bit_depth: 24,
        date: String::from("2027-01-02"),
        channels: 2,
    }
}

#[test]
fn expands_all_supported_tokens_and_escaped_braces() {
    let meta = sample_meta(7, "LeadVocal");
    let tpl = "{{{project}}}_{track_index:03}_{track_name}_{bpm}bpm_{sample_rate}Hz_{bit_depth}bit_{date}_{channels}ch";
    let expanded = expand_template(tpl, &meta);
    assert_eq!(
        expanded,
        Ok(String::from(
            "{DemoSong}_007_LeadVocal_120bpm_48000Hz_24bit_2027-01-02_2ch"
        ))
    );
}

#[test]
fn expands_chinese_alias_tokens() {
    let meta = sample_meta(3, "木吉他");
    let tpl = "{工程名}_{轨号:02}_{轨名}_{BPM}_{采样率}_{位深}_{日期}_{通道数}";
    let expanded = expand_template(tpl, &meta);
    assert_eq!(
        expanded,
        Ok(String::from("DemoSong_03_木吉他_120_48000_24_2027-01-02_2"))
    );
}

#[test]
fn rejects_malformed_templates_with_chinese_errors() {
    let meta = sample_meta(1, "Kick");

    let e_empty = expand_template("", &meta);
    assert_eq!(e_empty, Err(NamingError::EmptyTemplate));
    if let Err(err) = e_empty {
        assert!(err.to_string().contains("空"));
    }

    let e_unclosed = expand_template("{project", &meta);
    assert_eq!(e_unclosed, Err(NamingError::UnclosedToken { position: 0 }));

    let e_extra_close = expand_template("a}b", &meta);
    assert_eq!(
        e_extra_close,
        Err(NamingError::UnexpectedCloseBrace { position: 1 })
    );

    let e_empty_tok = expand_template("a_{}_b", &meta);
    assert_eq!(e_empty_tok, Err(NamingError::EmptyToken { position: 2 }));

    let e_unknown = expand_template("{nope}", &meta);
    assert_eq!(
        e_unknown,
        Err(NamingError::UnknownToken {
            token: String::from("nope")
        })
    );

    let e_bad_spec = expand_template("{project:02}", &meta);
    assert_eq!(
        e_bad_spec,
        Err(NamingError::InvalidFormatSpec {
            token: String::from("project"),
            spec: String::from("02")
        })
    );
}

#[test]
fn sanitizes_cross_platform_illegal_chars_and_traversal() {
    let policy = SanitizePolicy::default();
    let (sanitized, reserved, traversal) =
        sanitize_stem("../sub/dir\\kick:*?\"<>|\t\x07..", &policy);
    assert!(traversal);
    assert!(!reserved);
    assert!(!sanitized.contains('/'));
    assert!(!sanitized.contains('\\'));
    assert!(!sanitized.contains(".."));
    assert!(!sanitized.contains(':'));
    assert!(!sanitized.contains('*'));
    assert!(!sanitized.contains('?'));
    assert!(!sanitized.contains('"'));
    assert!(!sanitized.contains('<'));
    assert!(!sanitized.contains('>'));
    assert!(!sanitized.contains('|'));
    assert_eq!(sanitized, "sub_dir_kick");
}

#[test]
fn guards_windows_reserved_device_names() {
    assert!(is_windows_reserved_name("CON"));
    assert!(is_windows_reserved_name("prn.wav"));
    assert!(is_windows_reserved_name("aux ."));
    assert!(is_windows_reserved_name("NUL"));
    assert!(is_windows_reserved_name("COM1"));
    assert!(is_windows_reserved_name("com9.txt"));
    assert!(is_windows_reserved_name("LPT1"));
    assert!(is_windows_reserved_name("lpt9"));
    assert!(!is_windows_reserved_name("CONSOLE"));
    assert!(!is_windows_reserved_name("COM10"));

    let policy = SanitizePolicy::default();
    let (sanitized, reserved, _) = sanitize_stem("CON", &policy);
    assert!(reserved);
    assert_eq!(sanitized, "_CON");

    let (sanitized_ext, reserved_ext, _) = sanitize_stem("nul.mix", &policy);
    assert!(reserved_ext);
    assert_eq!(sanitized_ext, "_nul.mix");
}

#[test]
fn linux_platform_allows_colon_and_reserved_names() {
    let policy = SanitizePolicy {
        platform: TargetPlatform::Linux,
        ..SanitizePolicy::default()
    };
    let (sanitized, reserved, traversal) = sanitize_stem("CON:01", &policy);
    assert!(!reserved);
    assert!(!traversal);
    assert_eq!(sanitized, "CON:01");
}

#[test]
fn utf8_truncation_respects_char_boundaries() {
    let input = "主唱旋律轨道";
    assert_eq!(input.len(), 18);
    let (cut, truncated) = truncate_utf8_bytes(input, 7);
    assert!(truncated);
    assert_eq!(cut, "主唱");
    assert_eq!(cut.len(), 6);

    let (exact, truncated_exact) = truncate_utf8_bytes(input, 18);
    assert!(!truncated_exact);
    assert_eq!(exact, input);
}

#[test]
fn batch_plan_detects_case_insensitive_conflicts_and_deduplicates() {
    let metas = vec![
        sample_meta(1, "Vocal"),
        sample_meta(2, "vocal"),
        sample_meta(3, "VOCAL"),
        sample_meta(4, "Bass"),
    ];
    let policy = SanitizePolicy::default();
    let plan = match plan_batch_export("{track_name}", &metas, &policy) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    assert_eq!(plan.preflight_conflicts.len(), 1);
    assert_eq!(plan.preflight_conflicts[0].normalized_key, "vocal.wav");
    assert_eq!(plan.preflight_conflicts[0].indices, vec![0, 1, 2]);
    assert!(plan.remaining_conflicts.is_empty());

    assert_eq!(plan.items[0].filename, "Vocal.wav");
    assert_eq!(plan.items[0].collision_suffix, None);
    assert_eq!(plan.items[1].filename, "vocal_2.wav");
    assert_eq!(plan.items[1].collision_suffix, Some(2));
    assert_eq!(plan.items[2].filename, "VOCAL_3.wav");
    assert_eq!(plan.items[2].collision_suffix, Some(3));
    assert_eq!(plan.items[3].filename, "Bass.wav");
    assert_eq!(plan.items[3].collision_suffix, None);
}

#[test]
fn batch_plan_enforces_max_bytes_with_collision_suffix() {
    let metas = vec![
        sample_meta(1, "吉他主奏轨道"),
        sample_meta(2, "吉他主奏轨道"),
    ];
    let policy = SanitizePolicy {
        max_filename_bytes: 16,
        extension: String::from("wav"),
        ..SanitizePolicy::default()
    };
    let plan = match plan_batch_export("{track_name}", &metas, &policy) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    assert!(plan.remaining_conflicts.is_empty());
    for item in &plan.items {
        assert!(item.byte_len <= 16);
        assert!(item.was_truncated);
        assert!(item.filename.ends_with(".wav"));
    }
    assert_eq!(plan.items[0].collision_suffix, None);
    assert_eq!(plan.items[1].collision_suffix, Some(2));
}

#[test]
fn batch_plan_validates_policy_errors() {
    let metas = vec![sample_meta(1, "Kick")];
    let bad_bytes = SanitizePolicy {
        max_filename_bytes: 4,
        extension: String::from("wav"),
        ..SanitizePolicy::default()
    };
    assert_eq!(
        plan_batch_export("{track_name}", &metas, &bad_bytes),
        Err(NamingError::InvalidMaxBytes {
            max_bytes: 4,
            minimum_required: 5
        })
    );

    let bad_fallback = SanitizePolicy {
        fallback_stem: String::from("   "),
        ..SanitizePolicy::default()
    };
    assert_eq!(
        plan_batch_export("{track_name}", &metas, &bad_fallback),
        Err(NamingError::EmptyFallbackStem)
    );

    let bad_sep = SanitizePolicy {
        dedup_separator: String::new(),
        ..SanitizePolicy::default()
    };
    assert_eq!(
        plan_batch_export("{track_name}", &metas, &bad_sep),
        Err(NamingError::EmptyDedupSeparator)
    );

    let bad_repl = SanitizePolicy {
        replacement_char: '/',
        ..SanitizePolicy::default()
    };
    assert_eq!(
        plan_batch_export("{track_name}", &metas, &bad_repl),
        Err(NamingError::InvalidReplacementChar { ch: '/' })
    );
}
