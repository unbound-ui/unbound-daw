use super::*;

fn sample_spec() -> TemplateBundleSpec {
    let mut tokens = BTreeMap::new();
    tokens.insert(
        "project_name".to_string(),
        PlaceholderToken {
            name: "project_name".to_string(),
            kind: TokenKind::ProjectName,
            required: true,
            default_value: None,
            max_len: 64,
            allow_empty: false,
        },
    );
    tokens.insert(
        "author".to_string(),
        PlaceholderToken {
            name: "author".to_string(),
            kind: TokenKind::Author,
            required: false,
            default_value: Some("未知作者".to_string()),
            max_len: 32,
            allow_empty: false,
        },
    );
    tokens.insert(
        "sample_rate".to_string(),
        PlaceholderToken {
            name: "sample_rate".to_string(),
            kind: TokenKind::SampleRateHz,
            required: false,
            default_value: Some("48000".to_string()),
            max_len: 8,
            allow_empty: false,
        },
    );
    tokens.insert(
        "banner".to_string(),
        PlaceholderToken {
            name: "banner".to_string(),
            kind: TokenKind::CustomKey,
            required: false,
            default_value: Some("{{project_name|upper}} - {{author}}".to_string()),
            max_len: 96,
            allow_empty: false,
        },
    );
    TemplateBundleSpec {
        bundle_id: "studio.band.basic".to_string(),
        version: "1.0.0".to_string(),
        delimiter_style: TokenDelimiterStyle::DoubleBrace,
        tokens,
        entries: vec![
            TemplateBundleEntry {
                path_template: "{{project_name|kebab}}/project.udaw.toml".to_string(),
                content_template: "name = \"{{project_name|trim}}\"\nsr = {{sample_rate}}\n"
                    .to_string(),
                kind: TemplateEntryKind::ProjectManifest,
                required: true,
            },
            TemplateBundleEntry {
                path_template: "{{project_name|kebab}}/README.md".to_string(),
                content_template: "# {{banner}}\n".to_string(),
                kind: TemplateEntryKind::ReadmeText,
                required: false,
            },
        ],
        max_recursion_depth: 4,
        max_output_bytes: 65536,
        allow_unknown_tokens: false,
    }
}

#[test]
fn expand_bundle_happy_path_with_nested_default() {
    let spec = sample_spec();
    let mut values = BTreeMap::new();
    values.insert("project_name".to_string(), " Midnight Synth ".to_string());
    let ctx = ExpandContext {
        values,
        strict_mode: true,
        escape_path_segments: true,
    };
    let report = expand_bundle(&spec, &ctx);
    assert!(report.is_ok());
    let Ok(report) = report else {
        return;
    };
    assert_eq!(report.entries.len(), 2);
    assert_eq!(
        report.entries[0].resolved_path,
        "midnight-synth/project.udaw.toml"
    );
    assert_eq!(
        report.entries[0].resolved_content,
        "name = \"Midnight Synth\"\nsr = 48000\n"
    );
    assert_eq!(report.entries[1].resolved_path, "midnight-synth/README.md");
    assert_eq!(
        report.entries[1].resolved_content,
        "#  MIDNIGHT SYNTH  - 未知作者\n"
    );
    assert!(report.defaulted_tokens.contains("author"));
    assert!(report.defaulted_tokens.contains("sample_rate"));
    assert!(report.defaulted_tokens.contains("banner"));
}

#[test]
fn detect_cyclic_default_dependency() {
    let mut spec = sample_spec();
    spec.tokens.insert(
        "cycle_a".to_string(),
        PlaceholderToken {
            name: "cycle_a".to_string(),
            kind: TokenKind::CustomKey,
            required: false,
            default_value: Some("{{cycle_b}}".to_string()),
            max_len: 32,
            allow_empty: true,
        },
    );
    spec.tokens.insert(
        "cycle_b".to_string(),
        PlaceholderToken {
            name: "cycle_b".to_string(),
            kind: TokenKind::CustomKey,
            required: false,
            default_value: Some("{{cycle_a}}".to_string()),
            max_len: 32,
            allow_empty: true,
        },
    );
    let err = validate_bundle_spec(&spec);
    assert!(matches!(err, Err(ExpandError::CyclicDefaultDependency(_))));
}

#[test]
fn transform_chain_and_sanitize() {
    let expr = parse_macro_expr("track_title|trim|sanitize|truncate:12");
    assert!(expr.is_ok());
    let Ok(expr) = expr else {
        return;
    };
    assert_eq!(expr.token_name, "track_title");
    assert_eq!(expr.transforms.len(), 3);
    let res = apply_transform_chain("  Lead:/Guitar*?  ", &expr.transforms);
    assert!(matches!(res, Ok((ref s, false)) if s == "Lead__Guitar"));
}

#[test]
fn parse_and_extract_alternate_delimiters() {
    let extracted = extract_tokens_from_template(
        "BPM=${tempo|default:120}, KEY=${scale|lower}",
        TokenDelimiterStyle::DollarBrace,
    );
    assert!(extracted.is_ok());
    let Ok(items) = extracted else {
        return;
    };
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].token_name, "tempo");
    assert_eq!(items[1].token_name, "scale");
}

#[test]
fn reject_missing_required_and_unsafe_path() {
    let spec = sample_spec();
    let empty_ctx = ExpandContext {
        values: BTreeMap::new(),
        strict_mode: true,
        escape_path_segments: false,
    };
    let err = expand_bundle(&spec, &empty_ctx);
    assert!(matches!(err, Err(ExpandError::MissingRequiredToken(_))));

    let mut values = BTreeMap::new();
    values.insert("project_name".to_string(), "../escape".to_string());
    let unsafe_ctx = ExpandContext {
        values,
        strict_mode: true,
        escape_path_segments: false,
    };
    let mut bad_spec = spec;
    bad_spec.entries = vec![TemplateBundleEntry {
        path_template: "{{project_name}}/project.toml".to_string(),
        content_template: "ok".to_string(),
        kind: TemplateEntryKind::ProjectManifest,
        required: true,
    }];
    let path_err = expand_bundle(&bad_spec, &unsafe_ctx);
    assert!(matches!(path_err, Err(ExpandError::UnsafePathSegment(_))));
}

#[test]
fn error_messages_are_chinese_and_readable() {
    let err = ExpandError::UnclosedDelimiter { position: 7 };
    assert!(err.to_string().contains("定界符未闭合"));
    let err2 = ExpandError::OutputSizeExceeded {
        total: 2048,
        limit: 1024,
    };
    assert!(err2.to_string().contains("总字节数"));
}

#[test]
fn reject_output_size_limit_and_unknown_transform() {
    let mut spec = sample_spec();
    spec.max_output_bytes = 16;
    let mut values = BTreeMap::new();
    values.insert(
        "project_name".to_string(),
        "Very Long Audio Project".to_string(),
    );
    let ctx = ExpandContext {
        values,
        strict_mode: true,
        escape_path_segments: true,
    };
    assert!(matches!(
        expand_bundle(&spec, &ctx),
        Err(ExpandError::OutputSizeExceeded { .. })
    ));
    assert!(matches!(
        parse_macro_expr("name|magic"),
        Err(ExpandError::UnknownTransform(_))
    ));
}
