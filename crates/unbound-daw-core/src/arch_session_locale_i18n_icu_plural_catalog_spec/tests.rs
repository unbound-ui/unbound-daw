use super::*;

#[test]
fn locale_tag_normalization_and_fallback_chain() -> Result<(), String> {
    let tag = LocaleTag::parse("zh_hant_tw").map_err(|err| err.to_string())?;
    assert_eq!(tag.language(), "zh");
    assert_eq!(tag.script(), Some("Hant"));
    assert_eq!(tag.region(), Some("TW"));
    assert_eq!(tag.canonical(), "zh-Hant-TW");

    let default_tag = LocaleTag::parse("en-US").map_err(|err| err.to_string())?;
    let chain = tag.fallback_chain(Some(&default_tag));
    assert_eq!(chain, vec!["zh-Hant-TW", "zh-Hant", "zh", "en-US", "en"]);
    Ok(())
}

#[test]
fn locale_tag_rejects_invalid_inputs() {
    assert!(matches!(
        LocaleTag::parse(""),
        Err(PluralCatalogError::InvalidLocaleTag(_))
    ));
    assert!(matches!(
        LocaleTag::parse("e"),
        Err(PluralCatalogError::InvalidLocaleTag(_))
    ));
    assert!(matches!(
        LocaleTag::parse("en--US"),
        Err(PluralCatalogError::InvalidLocaleTag(_))
    ));
    assert!(matches!(
        LocaleTag::parse("en-US!"),
        Err(PluralCatalogError::InvalidLocaleTag(_))
    ));
}

#[test]
fn decimal_operands_exact_values_and_offset() -> Result<(), String> {
    let ops = PluralOperands::parse_decimal("1.20").map_err(|err| err.to_string())?;
    assert!(!ops.is_negative());
    assert_eq!(ops.integer_part(), 1);
    assert_eq!(ops.v_fraction_digits(), 2);
    assert_eq!(ops.w_fraction_digits_no_trailing(), 1);
    assert_eq!(ops.f_fraction_int(), 20);
    assert_eq!(ops.t_fraction_int_no_trailing(), 2);
    assert_eq!(ops.exact_unsigned(), None);
    assert_eq!(ops.formatted(), "1.20");

    let exact_one = PluralOperands::parse_decimal("1.00").map_err(|err| err.to_string())?;
    assert_eq!(exact_one.exact_unsigned(), Some(1));
    assert!(exact_one.is_exact_int(1));

    let shifted = PluralOperands::from_unsigned(5).apply_offset(2);
    assert_eq!(shifted.integer_part(), 3);
    assert_eq!(shifted.formatted(), "3");
    Ok(())
}

#[test]
fn builtin_cldr_cardinal_and_ordinal_rules() -> Result<(), String> {
    let en = LocaleTag::parse("en-US").map_err(|err| err.to_string())?;
    assert_eq!(
        select_builtin_category(
            &en,
            PluralRuleKind::Cardinal,
            &PluralOperands::from_unsigned(1)
        ),
        PluralCategory::One
    );
    assert_eq!(
        select_builtin_category(
            &en,
            PluralRuleKind::Cardinal,
            &PluralOperands::from_unsigned(2)
        ),
        PluralCategory::Other
    );
    assert_eq!(
        select_builtin_category(
            &en,
            PluralRuleKind::Ordinal,
            &PluralOperands::from_unsigned(1)
        ),
        PluralCategory::One
    );
    assert_eq!(
        select_builtin_category(
            &en,
            PluralRuleKind::Ordinal,
            &PluralOperands::from_unsigned(2)
        ),
        PluralCategory::Two
    );
    assert_eq!(
        select_builtin_category(
            &en,
            PluralRuleKind::Ordinal,
            &PluralOperands::from_unsigned(3)
        ),
        PluralCategory::Few
    );
    assert_eq!(
        select_builtin_category(
            &en,
            PluralRuleKind::Ordinal,
            &PluralOperands::from_unsigned(11)
        ),
        PluralCategory::Other
    );

    let ru = LocaleTag::parse("ru-RU").map_err(|err| err.to_string())?;
    assert_eq!(
        select_builtin_category(
            &ru,
            PluralRuleKind::Cardinal,
            &PluralOperands::from_unsigned(1)
        ),
        PluralCategory::One
    );
    assert_eq!(
        select_builtin_category(
            &ru,
            PluralRuleKind::Cardinal,
            &PluralOperands::from_unsigned(3)
        ),
        PluralCategory::Few
    );
    assert_eq!(
        select_builtin_category(
            &ru,
            PluralRuleKind::Cardinal,
            &PluralOperands::from_unsigned(5)
        ),
        PluralCategory::Many
    );

    let ar = LocaleTag::parse("ar").map_err(|err| err.to_string())?;
    assert_eq!(
        select_builtin_category(
            &ar,
            PluralRuleKind::Cardinal,
            &PluralOperands::from_unsigned(0)
        ),
        PluralCategory::Zero
    );
    assert_eq!(
        select_builtin_category(
            &ar,
            PluralRuleKind::Cardinal,
            &PluralOperands::from_unsigned(2)
        ),
        PluralCategory::Two
    );
    assert_eq!(
        select_builtin_category(
            &ar,
            PluralRuleKind::Cardinal,
            &PluralOperands::from_unsigned(10)
        ),
        PluralCategory::Few
    );
    assert_eq!(
        select_builtin_category(
            &ar,
            PluralRuleKind::Cardinal,
            &PluralOperands::from_unsigned(20)
        ),
        PluralCategory::Many
    );
    Ok(())
}

#[test]
fn pattern_parse_escape_offset_and_render() -> Result<(), String> {
    let en = LocaleTag::parse("en-US").map_err(|err| err.to_string())?;
    let pattern = PluralPattern::parse(
        "tracks.selected",
        PluralRuleKind::Cardinal,
        "offset:1 =0 {未选中轨道} =1 {仅 {name}} one {{name} 与另外 '#'# 条轨道} other {{name} 与另外 # 条轨道}",
        4,
    )
    .map_err(|err| err.to_string())?;
    assert_eq!(pattern.offset(), 1);
    assert_eq!(pattern.exact_selectors(), BTreeSet::from([0, 1]));

    let mut args = BTreeMap::new();
    args.insert("name".to_string(), "主旋律".to_string());

    let (sel0, _, text0, _, _) = pattern
        .render(
            &en,
            &PluralOperands::from_unsigned(0),
            &args,
            PlaceholderPolicy::RejectMissing,
            None,
        )
        .map_err(|err| err.to_string())?;
    assert_eq!(sel0, PluralSelector::Exact(0));
    assert_eq!(text0, "未选中轨道");

    let (sel2, _, text2, sub2, miss2) = pattern
        .render(
            &en,
            &PluralOperands::from_unsigned(2),
            &args,
            PlaceholderPolicy::RejectMissing,
            None,
        )
        .map_err(|err| err.to_string())?;
    assert_eq!(sel2, PluralSelector::Category(PluralCategory::One));
    assert_eq!(text2, "主旋律 与另外 #1 条轨道");
    assert_eq!(sub2, BTreeSet::from(["name".to_string()]));
    assert!(miss2.is_empty());

    let (sel5, _, text5, _, _) = pattern
        .render(
            &en,
            &PluralOperands::from_unsigned(5),
            &args,
            PlaceholderPolicy::RejectMissing,
            None,
        )
        .map_err(|err| err.to_string())?;
    assert_eq!(sel5, PluralSelector::Category(PluralCategory::Other));
    assert_eq!(text5, "主旋律 与另外 4 条轨道");
    Ok(())
}

#[test]
fn pattern_validation_errors_are_chinese() {
    let missing_other = PluralPattern::parse("k", PluralRuleKind::Cardinal, "one {# item}", 4);
    assert!(matches!(
        missing_other,
        Err(PluralCatalogError::MissingOtherBranch { .. })
    ));
    if let Err(err) = missing_other {
        assert!(err.to_string().contains("缺少必需的 other 分支"));
    }

    let dup = PluralPattern::parse("k", PluralRuleKind::Cardinal, "=1 {a} =1 {b} other {c}", 4);
    assert!(matches!(
        dup,
        Err(PluralCatalogError::DuplicateSelector { .. })
    ));

    let bad_offset = PluralPattern::parse("k", PluralRuleKind::Cardinal, "offset:x other {a}", 4);
    assert!(matches!(
        bad_offset,
        Err(PluralCatalogError::InvalidOffset { .. })
    ));

    let depth_err = PluralPattern::parse("k", PluralRuleKind::Cardinal, "other {{name}}", 1);
    assert!(matches!(
        depth_err,
        Err(PluralCatalogError::NestingLimitExceeded { .. })
    ));
}

#[test]
fn catalog_fallback_override_placeholder_and_audit() -> Result<(), String> {
    let en = LocaleTag::parse("en-US").map_err(|err| err.to_string())?;
    let zh = LocaleTag::parse("zh").map_err(|err| err.to_string())?;

    let mut en_bundle = LocaleCatalogBundle::new(en.clone(), 1);
    en_bundle
        .insert(
            PluralPattern::parse(
                "clip.count",
                PluralRuleKind::Cardinal,
                "one {# clip in {track}} other {# clips in {track}}",
                4,
            )
            .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())?;
    en_bundle
        .insert(
            PluralPattern::parse("only.en", PluralRuleKind::Cardinal, "other {ready}", 4)
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())?;

    let mut zh_bundle = LocaleCatalogBundle::new(zh.clone(), 2);
    zh_bundle
        .insert(
            PluralPattern::parse(
                "clip.count",
                PluralRuleKind::Cardinal,
                "other {共 # 个片段}",
                4,
            )
            .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())?;

    let mut catalog = PluralCatalog::new(en.clone(), 4);
    catalog
        .register_bundle(en_bundle)
        .map_err(|err| err.to_string())?;
    catalog
        .register_bundle(zh_bundle)
        .map_err(|err| err.to_string())?;

    let outcome = catalog
        .resolve(&PluralResolveRequest {
            locale: LocaleTag::parse("zh-Hant-TW").map_err(|err| err.to_string())?,
            message_id: "clip.count".to_string(),
            operands: PluralOperands::from_unsigned(3),
            args: BTreeMap::new(),
            placeholder_policy: PlaceholderPolicy::KeepMissing,
        })
        .map_err(|err| err.to_string())?;
    assert_eq!(outcome.resolved_locale, "zh");
    assert!(outcome.used_fallback_locale);
    assert_eq!(outcome.rendered_text, "共 3 个片段");

    let fallback_en = catalog
        .resolve(&PluralResolveRequest {
            locale: LocaleTag::parse("zh-CN").map_err(|err| err.to_string())?,
            message_id: "only.en".to_string(),
            operands: PluralOperands::from_unsigned(1),
            args: BTreeMap::new(),
            placeholder_policy: PlaceholderPolicy::KeepMissing,
        })
        .map_err(|err| err.to_string())?;
    assert_eq!(fallback_en.resolved_locale, "en-US");
    assert!(fallback_en.used_fallback_locale);

    let missing_err = catalog.resolve(&PluralResolveRequest {
        locale: en.clone(),
        message_id: "clip.count".to_string(),
        operands: PluralOperands::from_unsigned(1),
        args: BTreeMap::new(),
        placeholder_policy: PlaceholderPolicy::RejectMissing,
    });
    assert!(matches!(
        missing_err,
        Err(PluralCatalogError::MissingPlaceholder { .. })
    ));

    let rule = PluralRuleOverride::new("zh", PluralRuleKind::Cardinal, PluralCategory::Other)
        .map_err(|err| err.to_string())?
        .with_exact(0, PluralCategory::Zero);
    assert_eq!(
        rule.select(&PluralOperands::from_unsigned(0)),
        PluralCategory::Zero
    );
    catalog.register_rule_override(rule);

    let report = catalog.audit_catalog().map_err(|err| err.to_string())?;
    assert_eq!(report.locale_count, 2);
    assert_eq!(report.base_message_count, 2);
    assert_ne!(report.digest_fnv1a64, 0);
    let zh_audit = report
        .details
        .get("zh")
        .ok_or_else(|| "缺少 zh 审计明细".to_string())?;
    assert_eq!(
        zh_audit.missing_messages,
        BTreeSet::from(["only.en".to_string()])
    );
    assert!(zh_audit.placeholder_mismatches.contains_key("clip.count"));
    Ok(())
}
