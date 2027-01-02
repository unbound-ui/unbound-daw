use super::*;

#[test]
fn scope_priority_and_labels() {
    assert!(PlaceholderScope::Global.priority() < PlaceholderScope::Project.priority());
    assert!(PlaceholderScope::Project.priority() < PlaceholderScope::Track.priority());
    assert!(PlaceholderScope::Track.priority() < PlaceholderScope::Clip.priority());
    assert!(PlaceholderScope::Clip.priority() < PlaceholderScope::Export.priority());
    assert_eq!(PlaceholderScope::Global.as_label(), "全局");
    assert_eq!(PlaceholderScope::Export.as_label(), "导出");
    assert_eq!(
        PlaceholderScope::descending_order()[0],
        PlaceholderScope::Export
    );
    assert_eq!(
        PlaceholderScope::descending_order()[4],
        PlaceholderScope::Global
    );
}

#[test]
fn value_parse_and_format() {
    let text = PlaceholderValue::parse_for_kind("主音轨道", ValueKind::Text);
    assert_eq!(text, Ok(PlaceholderValue::Text("主音轨道".to_string())));

    let int_val = PlaceholderValue::parse_for_kind("120", ValueKind::Integer);
    assert_eq!(int_val, Ok(PlaceholderValue::Integer(120)));

    let dec_val = PlaceholderValue::parse_for_kind("48.0", ValueKind::Decimal);
    assert_eq!(dec_val, Ok(PlaceholderValue::Decimal(48.0)));
    assert_eq!(PlaceholderValue::Decimal(48.0).format_value(), "48.0");
    assert_eq!(PlaceholderValue::Decimal(44.1).format_value(), "44.1");

    let bad_dec = PlaceholderValue::parse_for_kind("NaN", ValueKind::Decimal);
    assert!(matches!(
        bad_dec,
        Err(BindSpecError::NonFiniteDecimal { .. })
    ));

    let bool_t = PlaceholderValue::parse_for_kind("yes", ValueKind::Boolean);
    assert_eq!(bool_t, Ok(PlaceholderValue::Boolean(true)));
    assert_eq!(PlaceholderValue::Boolean(false).format_value(), "false");

    let ident = PlaceholderValue::parse_for_kind("track_main_1", ValueKind::Identifier);
    assert_eq!(
        ident,
        Ok(PlaceholderValue::Identifier("track_main_1".to_string()))
    );
    assert_eq!(ValueKind::Identifier.as_label(), "标识符");
    assert!(PlaceholderValue::parse_for_kind("9bad", ValueKind::Identifier).is_err());
}

#[test]
fn identifier_validation_rules() {
    assert!(validate_identifier("project_name").is_ok());
    assert!(validate_identifier("_internal_2").is_ok());
    assert!(validate_identifier("").is_err());
    assert!(validate_identifier("1abc").is_err());
    assert!(validate_identifier("a-b").is_err());
    let too_long = "a".repeat(65);
    assert!(validate_identifier(&too_long).is_err());
}

#[test]
fn escape_and_filter_policies() {
    assert_eq!(
        apply_escape("stem", "Kick/Snare:01", EscapePolicy::PathSafe),
        Ok("Kick_Snare_01".to_string())
    );
    assert_eq!(
        apply_escape("stem", "Lead Synth *Main*..", EscapePolicy::FileStem),
        Ok("Lead_Synth_Main".to_string())
    );
    assert_eq!(
        apply_escape("raw", "a\nb", EscapePolicy::Literal),
        Ok("a\nb".to_string())
    );
    assert!(matches!(
        apply_escape("strict", "../secret", EscapePolicy::Strict),
        Err(BindSpecError::UnsafeValue { .. })
    ));

    assert_eq!(
        apply_filter("My Track 01", "slug"),
        Ok("my-track-01".to_string())
    );
    assert_eq!(
        apply_filter("MainMixBus", "snake"),
        Ok("main_mix_bus".to_string())
    );
    assert_eq!(
        apply_filter("MainMixBus", "upper_snake"),
        Ok("MAIN_MIX_BUS".to_string())
    );
    assert_eq!(apply_filter("  abc  ", "trim"), Ok("abc".to_string()));
    assert_eq!(apply_filter("a b\tc", "compact"), Ok("abc".to_string()));
    assert_eq!(apply_filter("ab", "upper"), Ok("AB".to_string()));
    assert_eq!(apply_filter("AB", "lower"), Ok("ab".to_string()));
    assert!(matches!(
        apply_filter("ab", "unknown"),
        Err(BindSpecError::UnknownFilter { .. })
    ));
}

#[test]
fn parse_tokens_and_escapes() {
    let limits = BindSpecLimits::default();
    let tokens = parse_template_tokens(r"\{{lit\}} {{project|slug:untitled}}-{{bpm}}", &limits);
    assert!(tokens.is_ok());
    let list = match tokens {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(list.len(), 4);
    assert!(matches!(list[0], TemplateToken::Literal(ref s) if s == "{{lit}} "));
    assert!(matches!(
        list[1],
        TemplateToken::Placeholder {
            ref name,
            filter: Some(ref flt),
            inline_default: Some(ref def),
            ..
        } if name == "project" && flt == "slug" && def == "untitled"
    ));

    assert!(matches!(
        parse_template_tokens("{{open", &limits),
        Err(BindSpecError::UnclosedPlaceholder { .. })
    ));
    assert!(matches!(
        parse_template_tokens("{{a {{b}}}}", &limits),
        Err(BindSpecError::NestedPlaceholder { .. })
    ));
    assert!(matches!(
        parse_template_tokens("{{  }}", &limits),
        Err(BindSpecError::EmptyPlaceholder { .. })
    ));
}

#[test]
fn binder_precedence_fallback_and_expand() {
    let mut binder = MacroPlaceholderBinder::with_default_limits();
    assert_eq!(binder.spec_count(), 0);
    assert!(binder.limits().max_expansion_depth >= 1);

    let r1 = binder.register_spec(
        PlaceholderSpec::new("project", PlaceholderScope::Project, ValueKind::Text)
            .with_required(true)
            .with_escape(EscapePolicy::FileStem)
            .with_description("工程名称"),
    );
    assert!(r1.is_ok());
    assert!(binder.get_spec("project").is_some());

    let r2 = binder.register_spec(
        PlaceholderSpec::new("export_title", PlaceholderScope::Export, ValueKind::Text)
            .with_fallbacks(vec!["clip_title".to_string(), "project".to_string()])
            .with_default(PlaceholderValue::Text("默认标题".to_string())),
    );
    assert!(r2.is_ok());

    let r3 = binder.register_spec(
        PlaceholderSpec::new("bpm", PlaceholderScope::Project, ValueKind::Integer)
            .with_default(PlaceholderValue::Integer(120)),
    );
    assert!(r3.is_ok());

    assert_eq!(binder.audit_required(), Ok(vec!["project".to_string()]));
    assert!(matches!(
        binder.expand("{{project}}"),
        Err(BindSpecError::MissingRequiredBinding { .. })
    ));

    let b1 = binder.bind_in_scope(
        PlaceholderScope::Project,
        "project",
        PlaceholderValue::Text("Neon Dawn".to_string()),
    );
    assert!(b1.is_ok());
    assert!(binder.audit_required().is_ok());

    let mismatch = binder.bind_in_scope(
        PlaceholderScope::Project,
        "bpm",
        PlaceholderValue::Text("not_int".to_string()),
    );
    assert!(matches!(mismatch, Err(BindSpecError::TypeMismatch { .. })));

    let report = match binder.expand("{{export_title|slug}}_{{bpm}}_{{opt:na}}_{{missing}}") {
        Ok(r) => r,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(report.output, "neon-dawn_120_na_{{missing}}");
    assert_eq!(
        report
            .applied_fallbacks
            .get("export_title")
            .map(String::as_str),
        Some("project")
    );
    assert!(report.unresolved_optional.contains("missing"));
    assert_eq!(
        report.bindings.get("opt").map(|b| b.origin.as_label()),
        Some("模板内联默认值".to_string())
    );
    assert!(report.output_bytes > 0);
    assert!(report.expansion_passes >= 1);

    let ov = binder.bind_override("bpm", PlaceholderValue::Integer(142));
    assert!(ov.is_ok());
    let resolved = binder.resolve_value("bpm");
    assert!(matches!(
        resolved,
        Ok(Some(ref b)) if b.rendered == "142" && b.origin == BindOrigin::Override
    ));
    binder.clear_overrides();
    let after_clear = binder.resolve_value("bpm");
    assert!(matches!(
        after_clear,
        Ok(Some(ref b)) if b.rendered == "120" && b.origin == BindOrigin::Default
    ));
    binder.clear_scope(PlaceholderScope::Project);
    assert_eq!(binder.audit_required(), Ok(vec!["project".to_string()]));
}

#[test]
fn recursive_expansion_and_cycle_detection() {
    let mut binder = MacroPlaceholderBinder::with_default_limits();
    assert!(
        binder
            .register_spec(
                PlaceholderSpec::new("a", PlaceholderScope::Project, ValueKind::Text)
                    .with_fallbacks(vec!["b".to_string()])
            )
            .is_ok()
    );
    assert!(matches!(
        binder.register_spec(
            PlaceholderSpec::new("b", PlaceholderScope::Project, ValueKind::Text)
                .with_fallbacks(vec!["a".to_string()])
        ),
        Err(BindSpecError::FallbackCycle { .. })
    ));

    let tight = BindSpecLimits {
        max_expansion_depth: 2,
        ..BindSpecLimits::default()
    };
    let mut rec = match MacroPlaceholderBinder::new(tight) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(
        rec.bind_in_scope(
            PlaceholderScope::Global,
            "loop_a",
            PlaceholderValue::Text("{{loop_b}}".to_string())
        )
        .is_ok()
    );
    assert!(
        rec.bind_in_scope(
            PlaceholderScope::Global,
            "loop_b",
            PlaceholderValue::Text("{{loop_a}}".to_string())
        )
        .is_ok()
    );
    assert!(matches!(
        rec.expand("{{loop_a}}"),
        Err(BindSpecError::ExpansionDepthExceeded { .. })
    ));
}

#[test]
fn limits_and_chinese_error_display() {
    let bad = BindSpecLimits {
        max_template_bytes: 0,
        ..BindSpecLimits::default()
    };
    assert!(matches!(
        MacroPlaceholderBinder::new(bad),
        Err(BindSpecError::InvalidLimit { .. })
    ));
    let err = BindSpecError::MissingRequiredBinding {
        name: "tempo".to_string(),
    };
    assert!(err.to_string().contains("缺少必填占位符绑定"));
}
