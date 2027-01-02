use std::collections::BTreeMap;

use super::{
    CalendarTimestamp, ContextLayer, EscapeMode, ExpansionPolicy, MissingTokenPolicy,
    ProjectSeedMeta, ResolutionSource, ScaffoldEntryKind, ScaffoldEntrySpec, TokenContext,
    TokenDefinition, TokenExpandError, TokenFilter, TokenNamespace, TokenSchema,
    TokenSyntaxDialect, TokenValueType, apply_token_filter, audit_template, escape_json_string,
    expand_parsed_template, expand_project_scaffold, expand_template, parse_template,
    sanitize_filename_component, validate_token_key,
};

fn build_standard_context() -> TokenContext {
    let mut ctx = TokenContext::new();
    let ts = match CalendarTimestamp::new(2026, 11, 25, 9, 8, 7) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.message_zh().is_empty());
            return ctx;
        }
    };
    let seed = ProjectSeedMeta {
        project_name: String::from("Neon Horizon"),
        client: String::from("Aurora Records"),
        author: String::from("Lin Chen"),
        bpm_hundredths: 12850,
        sample_rate_hz: 48000,
        bit_depth: 24,
        time_sig_num: 4,
        time_sig_den: 4,
        musical_key: String::from("F#m"),
        studio_name: String::from("Studio A"),
    };
    assert!(seed.validate().is_ok());
    assert!(ctx.apply_timestamp(ContextLayer::SystemDefault, ts).is_ok());
    assert!(
        ctx.apply_project_seed(ContextLayer::ProjectMeta, &seed)
            .is_ok()
    );
    assert!(
        ctx.set(ContextLayer::TrackScope, "track.index", "3")
            .is_ok()
    );
    assert!(
        ctx.set(ContextLayer::TrackScope, "track.name", "Lead Synth")
            .is_ok()
    );
    assert!(
        ctx.set(ContextLayer::TrackScope, "track.role", "instrument")
            .is_ok()
    );
    assert!(
        ctx.set(ContextLayer::TrackScope, "track.group", "MusicBus")
            .is_ok()
    );
    assert!(
        ctx.set(ContextLayer::TrackScope, "stem.name", "Synths")
            .is_ok()
    );
    assert!(
        ctx.set(ContextLayer::TemplateDefault, "stem.format", "wav")
            .is_ok()
    );
    ctx
}

#[test]
fn test_dialects_escaped_delimiters_and_filters() {
    let ctx = build_standard_context();
    let schema = TokenSchema::daw_standard_schema();

    assert_eq!(TokenSyntaxDialect::DoubleBrace.delimiters(), ("{{", "}}"));
    assert_eq!(TokenSyntaxDialect::DollarBrace.delimiters(), ("${", "}"));
    assert_eq!(TokenSyntaxDialect::AnglePercent.delimiters(), ("<%", "%>"));
    assert_eq!(TokenSyntaxDialect::DoubleBrace.code_name(), "double_brace");
    assert_eq!(TokenSyntaxDialect::DollarBrace.code_name(), "dollar_brace");
    assert_eq!(
        TokenSyntaxDialect::AnglePercent.code_name(),
        "angle_percent"
    );

    let mut policy = ExpansionPolicy::project_title_default();
    policy.dialect = TokenSyntaxDialect::DoubleBrace;
    let tpl = r"\{{literal}} {{project.name | trim | upper}} - {{track.index | pad_zero:3}}_{{track.name | snake}} ({{custom.missing ?? demo | title | prefix:[ | suffix:]}})";
    let res = expand_template(tpl, &ctx, Some(&schema), &policy);
    let Ok(expanded) = res else {
        assert!(false);
        return;
    };
    assert_eq!(
        expanded.expanded,
        "{{literal}} NEON HORIZON - 003_lead_synth ([Demo])"
    );
    assert!(expanded.referenced_keys.contains("project.name"));
    assert!(expanded.referenced_keys.contains("custom.missing"));
    assert!(expanded.missing_keys.is_empty());

    policy.dialect = TokenSyntaxDialect::DollarBrace;
    let res_dollar = expand_template(
        r"\${raw} ${project.name | slug}_${date.compact}",
        &ctx,
        Some(&schema),
        &policy,
    );
    let Ok(out_dollar) = res_dollar else {
        assert!(false);
        return;
    };
    assert_eq!(out_dollar.expanded, "${raw} neon-horizon_20261125");

    policy.dialect = TokenSyntaxDialect::AnglePercent;
    let res_angle = expand_template(
        r"\<%raw%> <%project.author | lower | max_len:8%>_<%custom.empty ??  | default_if_empty:fallback%>",
        &ctx,
        Some(&schema),
        &policy,
    );
    let Ok(out_angle) = res_angle else {
        assert!(false);
        return;
    };
    assert_eq!(out_angle.expanded, "<%raw%> lin chen_fallback");

    let filters = [
        TokenFilter::Trim,
        TokenFilter::Lower,
        TokenFilter::Upper,
        TokenFilter::TitleCase,
        TokenFilter::Slug,
        TokenFilter::SnakeCase,
        TokenFilter::FilenameSafe,
        TokenFilter::PadZero(4),
        TokenFilter::MaxLen(5),
        TokenFilter::Prefix(String::from("pre_")),
        TokenFilter::Suffix(String::from("_suf")),
        TokenFilter::DefaultIfEmpty(String::from("none")),
    ];
    for flt in &filters {
        assert!(!flt.canonical_name().is_empty());
    }
    assert_eq!(apply_token_filter("  AbC  ", &TokenFilter::Trim), "AbC");
    assert_eq!(apply_token_filter("AbC", &TokenFilter::Lower), "abc");
    assert_eq!(apply_token_filter("AbC", &TokenFilter::Upper), "ABC");
    assert_eq!(
        apply_token_filter("hello_world-mix", &TokenFilter::TitleCase),
        "Hello_World-Mix"
    );
    assert_eq!(
        apply_token_filter("Hello World! 2026", &TokenFilter::Slug),
        "hello-world-2026"
    );
    assert_eq!(
        apply_token_filter("Lead Synth 01", &TokenFilter::SnakeCase),
        "lead_synth_01"
    );
    assert_eq!(
        apply_token_filter("a:b*c?d", &TokenFilter::FilenameSafe),
        "a_b_c_d"
    );
    assert_eq!(apply_token_filter("7", &TokenFilter::PadZero(3)), "007");
    assert_eq!(
        apply_token_filter("abcdef", &TokenFilter::MaxLen(4)),
        "abcd"
    );
    assert_eq!(
        apply_token_filter("mix", &TokenFilter::Prefix(String::from("v1_"))),
        "v1_mix"
    );
    assert_eq!(
        apply_token_filter("mix", &TokenFilter::Suffix(String::from(".wav"))),
        "mix.wav"
    );
    assert_eq!(
        apply_token_filter("   ", &TokenFilter::DefaultIfEmpty(String::from("def"))),
        "def"
    );
}

#[test]
fn test_context_layer_precedence_and_namespaces() {
    let layers = ContextLayer::all_in_precedence_order();
    assert_eq!(
        layers,
        [
            ContextLayer::SystemDefault,
            ContextLayer::TemplateDefault,
            ContextLayer::ProjectMeta,
            ContextLayer::TrackScope,
            ContextLayer::UserOverride,
        ]
    );
    for layer in layers {
        assert!(!layer.code_name().is_empty());
    }

    let namespaces = [
        (TokenNamespace::Project, "project"),
        (TokenNamespace::DateTime, "datetime"),
        (TokenNamespace::Track, "track"),
        (TokenNamespace::Stem, "stem"),
        (TokenNamespace::Take, "take"),
        (TokenNamespace::Environment, "env"),
        (TokenNamespace::Custom, "custom"),
    ];
    for (ns, prefix) in namespaces {
        assert_eq!(ns.prefix(), prefix);
        let sample = format!("{prefix}.demo");
        assert_eq!(TokenNamespace::from_key(&sample), ns);
    }
    assert_eq!(
        TokenNamespace::from_key("date.compact"),
        TokenNamespace::DateTime
    );
    assert_eq!(
        TokenNamespace::from_key("time.compact"),
        TokenNamespace::DateTime
    );

    let mut ctx = TokenContext::new();
    assert!(
        ctx.set(ContextLayer::SystemDefault, "project.name", "Sys")
            .is_ok()
    );
    assert!(
        ctx.set(ContextLayer::TemplateDefault, "project.name", "Tpl")
            .is_ok()
    );
    assert!(
        ctx.set(ContextLayer::ProjectMeta, "project.name", "Meta")
            .is_ok()
    );
    assert!(
        ctx.set(ContextLayer::TrackScope, "project.name", "Trk")
            .is_ok()
    );
    assert_eq!(
        ctx.resolve_with_layer("project.name"),
        Some((ContextLayer::TrackScope, "Trk"))
    );
    assert!(
        ctx.set(ContextLayer::UserOverride, "project.name", "Usr")
            .is_ok()
    );
    assert_eq!(
        ctx.resolve_with_layer("project.name"),
        Some((ContextLayer::UserOverride, "Usr"))
    );
    let snap = ctx.effective_snapshot();
    assert_eq!(snap.get("project.name").map(String::as_str), Some("Usr"));

    let leap = CalendarTimestamp::new(2024, 2, 29, 23, 59, 59);
    let Ok(leap_ts) = leap else {
        assert!(false);
        return;
    };
    assert_eq!(leap_ts.format_ymd(), "2024-02-29");
    assert_eq!(leap_ts.format_compact_date(), "20240229");
    assert_eq!(leap_ts.format_compact_hms(), "235959");

    let non_leap = CalendarTimestamp::new(2025, 2, 29, 12, 0, 0);
    assert!(matches!(
        non_leap,
        Err(TokenExpandError::InvalidTimestamp { .. })
    ));

    assert!(validate_token_key("project.name_1").is_ok());
    assert!(matches!(
        validate_token_key("Project.Name"),
        Err(TokenExpandError::InvalidTokenKey { .. })
    ));
    assert!(matches!(
        validate_token_key("project..name"),
        Err(TokenExpandError::InvalidTokenKey { .. })
    ));
}

#[test]
fn test_schema_validation_and_whitelist_enforcement() {
    let mut schema = TokenSchema::daw_standard_schema();
    assert!(schema.get("project.name").is_some());
    assert!(!schema.definitions().is_empty());

    let custom_def = TokenDefinition::new(
        "custom.take",
        TokenValueType::Integer,
        false,
        "录音条次编号",
    )
    .with_default("1")
    .with_max_len(4)
    .with_allowed_values(&["1", "2", "3"]);
    assert!(schema.register(custom_def).is_ok());

    let invalid_def = TokenDefinition::new("custom.bad", TokenValueType::Integer, false, "");
    assert!(matches!(
        schema.register(invalid_def),
        Err(TokenExpandError::InvalidSchemaDefinition { .. })
    ));

    let mut ctx = build_standard_context();
    assert!(schema.validate_context(&ctx).is_ok());

    assert!(
        ctx.set(ContextLayer::UserOverride, "custom.take", "9")
            .is_ok()
    );
    assert!(matches!(
        schema.validate_context(&ctx),
        Err(TokenExpandError::SchemaValueViolation { .. })
    ));

    assert!(
        ctx.set(ContextLayer::UserOverride, "custom.take", "abc")
            .is_ok()
    );
    assert!(matches!(
        schema.validate_context(&ctx),
        Err(TokenExpandError::SchemaValueViolation { .. })
    ));

    assert!(
        ctx.set(ContextLayer::UserOverride, "custom.take", "2")
            .is_ok()
    );
    assert!(schema.validate_context(&ctx).is_ok());

    let mut policy = ExpansionPolicy::project_title_default();
    policy.enforce_schema_whitelist = true;
    let err_unreg = expand_template("{{custom.not_registered}}", &ctx, Some(&schema), &policy);
    assert!(matches!(
        err_unreg,
        Err(TokenExpandError::UnregisteredToken { .. })
    ));

    let ok_reg = expand_template("{{custom.take}}", &ctx, Some(&schema), &policy);
    let Ok(res_reg) = ok_reg else {
        assert!(false);
        return;
    };
    assert_eq!(res_reg.expanded, "2");
}

#[test]
fn test_recursive_expansion_cycle_depth_and_budget() {
    let mut ctx = TokenContext::new();
    assert!(
        ctx.set(ContextLayer::ProjectMeta, "project.a", "{{project.b}}")
            .is_ok()
    );
    assert!(
        ctx.set(ContextLayer::ProjectMeta, "project.b", "{{project.c}}")
            .is_ok()
    );
    assert!(
        ctx.set(ContextLayer::ProjectMeta, "project.c", "FINAL")
            .is_ok()
    );

    let mut policy = ExpansionPolicy::project_title_default();
    policy.allow_recursive_expansion = true;
    policy.max_recursion_depth = 4;

    let res = expand_template("Result={{project.a}}", &ctx, None, &policy);
    let Ok(ok) = res else {
        assert!(false);
        return;
    };
    assert_eq!(ok.expanded, "Result=FINAL");
    assert_eq!(ok.max_depth_reached, 2);

    policy.max_recursion_depth = 1;
    let depth_err = expand_template("Result={{project.a}}", &ctx, None, &policy);
    assert!(matches!(
        depth_err,
        Err(TokenExpandError::RecursionDepthExceeded { .. })
    ));

    let mut cyc_ctx = TokenContext::new();
    assert!(
        cyc_ctx
            .set(ContextLayer::ProjectMeta, "project.x", "{{project.y}}")
            .is_ok()
    );
    assert!(
        cyc_ctx
            .set(ContextLayer::ProjectMeta, "project.y", "{{project.x}}")
            .is_ok()
    );
    policy.max_recursion_depth = 4;
    let cyc_err = expand_template("{{project.x}}", &cyc_ctx, None, &policy);
    assert!(matches!(
        cyc_err,
        Err(TokenExpandError::CyclicTokenExpansion { .. })
    ));

    let mut budget_policy = ExpansionPolicy::project_title_default();
    budget_policy.max_output_bytes = 8;
    let mut big_ctx = TokenContext::new();
    assert!(
        big_ctx
            .set(
                ContextLayer::ProjectMeta,
                "project.name",
                "VeryLongProjectTitle",
            )
            .is_ok()
    );
    let budget_err = expand_template("{{project.name}}", &big_ctx, None, &budget_policy);
    assert!(matches!(
        budget_err,
        Err(TokenExpandError::OutputBudgetExceeded { .. })
    ));
}

#[test]
fn test_security_escaping_filename_path_and_json() {
    assert_eq!(EscapeMode::None.code_name(), "none");
    assert_eq!(
        EscapeMode::FilenameComponent.code_name(),
        "filename_component"
    );
    assert_eq!(EscapeMode::RelativePath.code_name(), "relative_path");
    assert_eq!(EscapeMode::JsonString.code_name(), "json_string");

    assert_eq!(sanitize_filename_component("CON"), "_CON");
    assert_eq!(sanitize_filename_component("nul.txt"), "_nul.txt");
    assert_eq!(
        sanitize_filename_component("a<b>c:d\"e/f\\g|h?i*j"),
        "a_b_c_d_e_f_g_h_i_j"
    );
    assert_eq!(sanitize_filename_component("..."), "_");

    assert_eq!(
        escape_json_string("line1\n\"quote\"\\tab\t"),
        "line1\\n\\\"quote\\\"\\\\tab\\t"
    );

    let mut ctx = TokenContext::new();
    assert!(
        ctx.set(ContextLayer::ProjectMeta, "project.name", "CON")
            .is_ok()
    );
    let file_policy = ExpansionPolicy::export_filename_strict();
    let res_file = expand_template("{{project.name}}.wav", &ctx, None, &file_policy);
    let Ok(ok_file) = res_file else {
        assert!(false);
        return;
    };
    assert_eq!(ok_file.expanded, "_CON.wav");

    let mut bad_path_ctx = TokenContext::new();
    assert!(
        bad_path_ctx
            .set(ContextLayer::ProjectMeta, "project.name", "../secret")
            .is_ok()
    );
    let path_policy = ExpansionPolicy::relative_path_strict();
    let err_path = expand_template(
        "audio/{{project.name}}/stem.wav",
        &bad_path_ctx,
        None,
        &path_policy,
    );
    assert!(matches!(
        err_path,
        Err(TokenExpandError::UnsafePathDetected { .. })
    ));

    let err_abs = expand_template("/etc/{{project.name}}", &ctx, None, &path_policy);
    assert!(matches!(
        err_abs,
        Err(TokenExpandError::UnsafePathDetected { .. })
    ));

    let mut json_policy = ExpansionPolicy::project_title_default();
    json_policy.escape_mode = EscapeMode::JsonString;
    let mut json_ctx = TokenContext::new();
    assert!(
        json_ctx
            .set(
                ContextLayer::ProjectMeta,
                "project.name",
                "Mix \"A\"\nFinal"
            )
            .is_ok()
    );
    let res_json = expand_template(
        r#"{"title":"{{project.name}}"}"#,
        &json_ctx,
        None,
        &json_policy,
    );
    let Ok(ok_json) = res_json else {
        assert!(false);
        return;
    };
    assert_eq!(ok_json.expanded, r#"{"title":"Mix \"A\"\nFinal"}"#);
}

#[test]
fn test_missing_token_policies_and_parsed_reuse() {
    let ctx = TokenContext::new();
    let schema = TokenSchema::daw_standard_schema();

    let mut p_err = ExpansionPolicy::project_title_default();
    p_err.missing_policy = MissingTokenPolicy::Error;
    let parsed = parse_template("Title: {{stem.format}} {{custom.absent}}", &p_err);
    let Ok(parsed_tpl) = parsed else {
        assert!(false);
        return;
    };
    assert_eq!(parsed_tpl.token_count, 2);
    assert!(matches!(
        expand_parsed_template(&parsed_tpl, &ctx, Some(&schema), &p_err),
        Err(TokenExpandError::MissingToken { .. })
    ));

    let mut p_def = p_err.clone();
    p_def.missing_policy = MissingTokenPolicy::UseDefaultOrError;
    let parsed_only_default = parse_template("Fmt={{stem.format}}", &p_def);
    let Ok(tpl_def) = parsed_only_default else {
        assert!(false);
        return;
    };
    let Ok(out_def) = expand_parsed_template(&tpl_def, &ctx, Some(&schema), &p_def) else {
        assert!(false);
        return;
    };
    assert_eq!(out_def.expanded, "Fmt=wav");
    assert_eq!(out_def.trace[0].source, ResolutionSource::SchemaDefault);

    let mut p_keep = p_err.clone();
    p_keep.missing_policy = MissingTokenPolicy::KeepLiteral;
    let Ok(out_keep) = expand_template("Val={{custom.absent}}", &ctx, Some(&schema), &p_keep)
    else {
        assert!(false);
        return;
    };
    assert_eq!(out_keep.expanded, "Val={{custom.absent}}");
    assert_eq!(
        out_keep.trace[0].source,
        ResolutionSource::MissingKeptLiteral
    );
    assert!(!out_keep.warnings.is_empty());

    let mut p_empty = p_err.clone();
    p_empty.missing_policy = MissingTokenPolicy::ReplaceWithEmpty;
    let Ok(out_empty) = expand_template("Val={{custom.absent}}", &ctx, Some(&schema), &p_empty)
    else {
        assert!(false);
        return;
    };
    assert_eq!(out_empty.expanded, "Val=");
    assert_eq!(
        out_empty.trace[0].source,
        ResolutionSource::MissingReplacedEmpty
    );

    let mut p_marker = p_err;
    p_marker.missing_policy = MissingTokenPolicy::ReplaceWithMarker(String::from("<MISSING>"));
    let Ok(out_marker) = expand_template("Val={{custom.absent}}", &ctx, Some(&schema), &p_marker)
    else {
        assert!(false);
        return;
    };
    assert_eq!(out_marker.expanded, "Val=<MISSING>");
    assert_eq!(
        out_marker.trace[0].source,
        ResolutionSource::MissingReplacedMarker
    );
}

#[test]
fn test_project_scaffold_batch_and_collision_detection() {
    let ctx = build_standard_context();
    let schema = TokenSchema::daw_standard_schema();
    let title_policy = ExpansionPolicy::project_title_default();
    let filename_policy = ExpansionPolicy::export_filename_strict();
    let path_policy = ExpansionPolicy::relative_path_strict();

    let mut stem_override = BTreeMap::new();
    stem_override.insert(String::from("stem.name"), String::from("Drums"));

    let entries = vec![
        ScaffoldEntrySpec {
            entry_id: String::from("title"),
            kind: ScaffoldEntryKind::ProjectTitle,
            template: String::from("{{project.name}} ({{project.bpm}} BPM)"),
            overrides: BTreeMap::new(),
        },
        ScaffoldEntrySpec {
            entry_id: String::from("dir_audio"),
            kind: ScaffoldEntryKind::DirectoryPath,
            template: String::from("{{project.slug}}/Audio"),
            overrides: BTreeMap::new(),
        },
        ScaffoldEntrySpec {
            entry_id: String::from("file_session"),
            kind: ScaffoldEntryKind::FilePath,
            template: String::from("{{project.slug}}/{{date.compact}}_{{project.slug}}.udaw"),
            overrides: BTreeMap::new(),
        },
        ScaffoldEntrySpec {
            entry_id: String::from("track_lead"),
            kind: ScaffoldEntryKind::TrackName,
            template: String::from("{{track.index | pad_zero:2}} {{track.name}}"),
            overrides: BTreeMap::new(),
        },
        ScaffoldEntrySpec {
            entry_id: String::from("bus_music"),
            kind: ScaffoldEntryKind::BusName,
            template: String::from("BUS {{track.group | upper}}"),
            overrides: BTreeMap::new(),
        },
        ScaffoldEntrySpec {
            entry_id: String::from("stem_drums"),
            kind: ScaffoldEntryKind::StemFileName,
            template: String::from(
                "{{project.slug}}_{{stem.name | snake}}_{{project.bpm}}bpm.{{stem.format}}",
            ),
            overrides: stem_override,
        },
        ScaffoldEntrySpec {
            entry_id: String::from("meta_studio"),
            kind: ScaffoldEntryKind::MetadataField,
            template: String::from("{{env.studio}} / {{project.author}}"),
            overrides: BTreeMap::new(),
        },
    ];

    let batch_1 = expand_project_scaffold(
        &entries,
        &ctx,
        Some(&schema),
        &title_policy,
        &filename_policy,
        &path_policy,
    );
    let batch_2 = expand_project_scaffold(
        &entries,
        &ctx,
        Some(&schema),
        &title_policy,
        &filename_policy,
        &path_policy,
    );
    let (Ok(res_1), Ok(res_2)) = (batch_1, batch_2) else {
        assert!(false);
        return;
    };
    assert_eq!(res_1.entries.len(), 7);
    assert_eq!(
        res_1.batch_fingerprint_fnv1a64,
        res_2.batch_fingerprint_fnv1a64
    );
    assert!(res_1.total_tokens_resolved >= 10);
    assert_eq!(
        res_1.entries[5].expanded,
        "neon-horizon_drums_128.50bpm.wav"
    );

    let colliding = vec![
        ScaffoldEntrySpec {
            entry_id: String::from("f1"),
            kind: ScaffoldEntryKind::FilePath,
            template: String::from("Stems/{{project.slug}}.wav"),
            overrides: BTreeMap::new(),
        },
        ScaffoldEntrySpec {
            entry_id: String::from("f2"),
            kind: ScaffoldEntryKind::FilePath,
            template: String::from("stems/{{project.slug}}.WAV"),
            overrides: BTreeMap::new(),
        },
    ];
    let col_err = expand_project_scaffold(
        &colliding,
        &ctx,
        Some(&schema),
        &title_policy,
        &filename_policy,
        &path_policy,
    );
    assert!(matches!(
        col_err,
        Err(TokenExpandError::ScaffoldPathCollision { .. })
    ));

    let dup_id = vec![
        ScaffoldEntrySpec {
            entry_id: String::from("same"),
            kind: ScaffoldEntryKind::TrackName,
            template: String::from("{{track.name}}"),
            overrides: BTreeMap::new(),
        },
        ScaffoldEntrySpec {
            entry_id: String::from("same"),
            kind: ScaffoldEntryKind::BusName,
            template: String::from("{{track.group}}"),
            overrides: BTreeMap::new(),
        },
    ];
    let dup_err = expand_project_scaffold(
        &dup_id,
        &ctx,
        Some(&schema),
        &title_policy,
        &filename_policy,
        &path_policy,
    );
    assert!(matches!(
        dup_err,
        Err(TokenExpandError::DuplicateScaffoldEntryId { .. })
    ));
}

#[test]
fn test_audit_template_and_chinese_error_messages() {
    let ctx = build_standard_context();
    let schema = TokenSchema::daw_standard_schema();
    let mut policy = ExpansionPolicy::project_title_default();
    policy.enforce_schema_whitelist = true;

    let ok_report = audit_template(
        "{{project.name}}_{{date.compact}}",
        &ctx,
        Some(&schema),
        &policy,
    );
    let Ok(r_ok) = ok_report else {
        assert!(false);
        return;
    };
    assert!(r_ok.is_ready);
    assert!(r_ok.missing_required_keys.is_empty());
    assert!(r_ok.unknown_keys.is_empty());
    assert_ne!(r_ok.fingerprint_fnv1a64, 0);

    let empty_ctx = TokenContext::new();
    let bad_report = audit_template(
        "{{project.name}}_{{custom.unregistered}}",
        &empty_ctx,
        Some(&schema),
        &policy,
    );
    let Ok(r_bad) = bad_report else {
        assert!(false);
        return;
    };
    assert!(!r_bad.is_ready);
    assert!(r_bad.missing_required_keys.contains("project.name"));
    assert!(r_bad.unknown_keys.contains("custom.unregistered"));
    assert!(r_bad.issues.iter().any(|i| i.severity_error));

    let sample_errors = [
        TokenExpandError::InvalidPolicy {
            field: String::from("max_output_bytes"),
            detail: String::from("输出上限不能为零"),
        },
        TokenExpandError::InvalidSchemaDefinition {
            key: String::from("project.name"),
            detail: String::from("重复注册同一键名"),
        },
        TokenExpandError::InvalidTokenKey {
            key: String::from("BAD"),
            detail: String::from("不允许大写"),
        },
        TokenExpandError::InvalidTimestamp {
            detail: String::from("日期越界"),
        },
        TokenExpandError::InvalidProjectSeed {
            detail: String::from("工程名称为空"),
        },
        TokenExpandError::InputTooLarge {
            actual_bytes: 100,
            limit_bytes: 50,
        },
        TokenExpandError::OutputBudgetExceeded {
            actual_bytes: 500,
            limit_bytes: 256,
        },
        TokenExpandError::TooManyTokens {
            actual_count: 20,
            limit_count: 10,
        },
        TokenExpandError::TooManyFilters {
            key: String::from("project.name"),
            actual_count: 9,
            limit_count: 4,
        },
        TokenExpandError::UnclosedToken { offset: 3 },
        TokenExpandError::EmptyTokenExpression { offset: 5 },
        TokenExpandError::UnknownFilter {
            name: String::from("mystery"),
            offset: 2,
        },
        TokenExpandError::InvalidFilterArgument {
            filter: String::from("pad_zero"),
            argument: String::from("x"),
            offset: 4,
        },
        TokenExpandError::UnregisteredToken {
            key: String::from("custom.x"),
        },
        TokenExpandError::MissingToken {
            key: String::from("project.name"),
        },
        TokenExpandError::MissingRequiredToken {
            key: String::from("project.name"),
        },
        TokenExpandError::SchemaValueViolation {
            key: String::from("project.bpm"),
            detail: String::from("不是有效小数"),
        },
        TokenExpandError::CyclicTokenExpansion {
            cycle_path: vec![String::from("a"), String::from("b"), String::from("a")],
        },
        TokenExpandError::RecursionDepthExceeded {
            key: String::from("project.a"),
            max_depth: 4,
        },
        TokenExpandError::UnsafePathDetected {
            value: String::from("../etc"),
            detail: String::from("包含上级目录跳转"),
        },
        TokenExpandError::DuplicateScaffoldEntryId {
            entry_id: String::from("e1"),
        },
        TokenExpandError::ScaffoldPathCollision {
            first_entry_id: String::from("e1"),
            second_entry_id: String::from("e2"),
            colliding_path: String::from("a/b.wav"),
        },
    ];
    for err in &sample_errors {
        let rendered = format!("{err}");
        assert_eq!(rendered, err.message_zh());
        assert!(
            rendered
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
}
