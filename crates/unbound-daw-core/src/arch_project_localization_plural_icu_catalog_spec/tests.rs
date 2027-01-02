use std::collections::BTreeMap;

use super::{
    FallbackPolicy, LocaleTag, LocalizationCatalog, LocalizationError, MessageArg, MessageAst,
    PluralCategory, PluralKind, PluralOperands, evaluate_plural, required_categories,
};

#[test]
fn locale_tag_parse_canonical_and_parent_chain() {
    let tag = LocaleTag::parse("zh_hans_cn").ok();
    assert!(tag.is_some());
    if let Some(tag) = tag {
        assert_eq!(tag.canonical(), "zh-Hans-CN");
        assert_eq!(tag.language(), "zh");
        assert_eq!(tag.script(), Some("Hans"));
        assert_eq!(tag.region(), Some("CN"));
        let p1 = tag.parent();
        assert_eq!(
            p1.as_ref().map(|t| t.canonical()),
            Some("zh-Hans".to_string())
        );
        let p2 = p1.and_then(|t| t.parent());
        assert_eq!(p2.as_ref().map(|t| t.canonical()), Some("zh".to_string()));
        assert_eq!(p2.and_then(|t| t.parent()), None);
    }

    assert_eq!(
        LocaleTag::parse("  "),
        Err(LocalizationError::EmptyLocaleTag)
    );
    assert!(matches!(
        LocaleTag::parse("1-US"),
        Err(LocalizationError::InvalidLocaleTag(_))
    ));
}

#[test]
fn cldr_plural_rules_multi_locale_cardinal_and_ordinal() {
    let en = match LocaleTag::parse("en-US") {
        Ok(t) => t,
        Err(e) => return assert!(false, "{e}"),
    };
    let zh = match LocaleTag::parse("zh-CN") {
        Ok(t) => t,
        Err(e) => return assert!(false, "{e}"),
    };
    let ru = match LocaleTag::parse("ru-RU") {
        Ok(t) => t,
        Err(e) => return assert!(false, "{e}"),
    };
    let ar = match LocaleTag::parse("ar") {
        Ok(t) => t,
        Err(e) => return assert!(false, "{e}"),
    };

    assert_eq!(
        evaluate_plural(&en, PluralKind::Cardinal, PluralOperands::from_i64(1)),
        PluralCategory::One
    );
    assert_eq!(
        evaluate_plural(&en, PluralKind::Cardinal, PluralOperands::from_i64(2)),
        PluralCategory::Other
    );
    assert_eq!(
        evaluate_plural(&en, PluralKind::Ordinal, PluralOperands::from_i64(1)),
        PluralCategory::One
    );
    assert_eq!(
        evaluate_plural(&en, PluralKind::Ordinal, PluralOperands::from_i64(2)),
        PluralCategory::Two
    );
    assert_eq!(
        evaluate_plural(&en, PluralKind::Ordinal, PluralOperands::from_i64(3)),
        PluralCategory::Few
    );
    assert_eq!(
        evaluate_plural(&en, PluralKind::Ordinal, PluralOperands::from_i64(11)),
        PluralCategory::Other
    );
    assert_eq!(
        evaluate_plural(&en, PluralKind::Ordinal, PluralOperands::from_i64(22)),
        PluralCategory::Two
    );

    assert_eq!(
        evaluate_plural(&zh, PluralKind::Cardinal, PluralOperands::from_i64(1)),
        PluralCategory::Other
    );

    assert_eq!(
        evaluate_plural(&ru, PluralKind::Cardinal, PluralOperands::from_i64(1)),
        PluralCategory::One
    );
    assert_eq!(
        evaluate_plural(&ru, PluralKind::Cardinal, PluralOperands::from_i64(3)),
        PluralCategory::Few
    );
    assert_eq!(
        evaluate_plural(&ru, PluralKind::Cardinal, PluralOperands::from_i64(5)),
        PluralCategory::Many
    );
    assert_eq!(
        evaluate_plural(&ru, PluralKind::Cardinal, PluralOperands::from_i64(11)),
        PluralCategory::Many
    );

    assert_eq!(
        evaluate_plural(&ar, PluralKind::Cardinal, PluralOperands::from_i64(0)),
        PluralCategory::Zero
    );
    assert_eq!(
        evaluate_plural(&ar, PluralKind::Cardinal, PluralOperands::from_i64(2)),
        PluralCategory::Two
    );
    assert_eq!(
        evaluate_plural(&ar, PluralKind::Cardinal, PluralOperands::from_i64(7)),
        PluralCategory::Few
    );
    assert_eq!(
        evaluate_plural(&ar, PluralKind::Cardinal, PluralOperands::from_i64(15)),
        PluralCategory::Many
    );

    let ru_req = required_categories(&ru, PluralKind::Cardinal);
    assert!(ru_req.contains(&PluralCategory::One));
    assert!(ru_req.contains(&PluralCategory::Few));
    assert!(ru_req.contains(&PluralCategory::Many));
    assert!(ru_req.contains(&PluralCategory::Other));
}

#[test]
fn icu_parser_rejects_invalid_templates_with_zh_errors() {
    let err_brace = MessageAst::parse("en", "k.brace", "Hello {name");
    assert!(matches!(
        err_brace,
        Err(LocalizationError::UnbalancedBrace { .. })
    ));
    assert!(
        err_brace
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
            .contains("花括号")
    );

    let err_other = MessageAst::parse("en", "k.other", "{count, plural, one {# track}}");
    assert!(matches!(
        err_other,
        Err(LocalizationError::MissingOtherBranch { .. })
    ));

    let err_dup = MessageAst::parse("en", "k.dup", "{count, plural, one {a} one {b} other {c}}");
    assert!(matches!(
        err_dup,
        Err(LocalizationError::DuplicateBranch { .. })
    ));

    let err_kind = MessageAst::parse("en", "k.kind", "{x, unknownfmt, a {1}}");
    assert!(matches!(
        err_kind,
        Err(LocalizationError::UnsupportedSelectKind { .. })
    ));
}

#[test]
fn format_plural_offset_exact_and_nested_select() {
    let en = match LocaleTag::parse("en-US") {
        Ok(t) => t,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut catalog = match LocalizationCatalog::new(FallbackPolicy::new(en.clone())) {
        Ok(c) => c,
        Err(e) => return assert!(false, "{e}"),
    };
    let tpl = "{role, select, producer {Producer {name} invited {count, plural, offset:1 =0 {nobody} =1 {only you} one {you and # guest} other {you and # guests}}} other {{name} invited {count, plural, =0 {nobody} other {# guests}}}}";
    assert!(catalog.insert_message(&en, "project.invite", tpl).is_ok());

    let mut args0 = BTreeMap::new();
    args0.insert("role".to_string(), MessageArg::Text("producer".to_string()));
    args0.insert("name".to_string(), MessageArg::Text("Lin".to_string()));
    args0.insert("count".to_string(), MessageArg::Integer(0));
    let r0 = catalog.format_with_fallback(&en, "project.invite", &args0);
    assert_eq!(
        r0.ok().map(|v| v.rendered_text),
        Some("Producer Lin invited nobody".to_string())
    );

    let mut args2 = args0.clone();
    args2.insert("count".to_string(), MessageArg::Integer(2));
    let r2 = catalog.format_with_fallback(&en, "project.invite", &args2);
    assert_eq!(
        r2.ok().map(|v| v.rendered_text),
        Some("Producer Lin invited you and 1 guest".to_string())
    );

    let mut args5 = args0.clone();
    args5.insert("count".to_string(), MessageArg::Integer(5));
    let r5 = catalog.format_with_fallback(&en, "project.invite", &args5);
    assert_eq!(
        r5.ok().map(|v| v.rendered_text),
        Some("Producer Lin invited you and 4 guests".to_string())
    );

    let mut missing = BTreeMap::new();
    missing.insert("role".to_string(), MessageArg::Text("producer".to_string()));
    let err_missing = catalog.format_with_fallback(&en, "project.invite", &missing);
    assert!(matches!(
        err_missing,
        Err(LocalizationError::MissingArgument { .. })
    ));

    let mut wrong_ty = args0;
    wrong_ty.insert("count".to_string(), MessageArg::Text("abc".to_string()));
    let err_ty = catalog.format_with_fallback(&en, "project.invite", &wrong_ty);
    assert!(matches!(
        err_ty,
        Err(LocalizationError::ArgumentTypeMismatch { .. })
    ));
}

#[test]
fn validation_catches_placeholder_mismatch_and_missing_plural_categories() {
    let en = match LocaleTag::parse("en") {
        Ok(t) => t,
        Err(e) => return assert!(false, "{e}"),
    };
    let ru = match LocaleTag::parse("ru") {
        Ok(t) => t,
        Err(e) => return assert!(false, "{e}"),
    };
    let zh = match LocaleTag::parse("zh-CN") {
        Ok(t) => t,
        Err(e) => return assert!(false, "{e}"),
    };

    let mut catalog = match LocalizationCatalog::new(FallbackPolicy::new(en.clone())) {
        Ok(c) => c,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(catalog.register_locale(ru.clone()).is_ok());
    assert!(catalog.register_locale(zh.clone()).is_ok());

    assert!(
        catalog
            .insert_message(
                &en,
                "mixer.tracks",
                "{count, plural, one {# track in {project}} other {# tracks in {project}}}"
            )
            .is_ok()
    );
    assert!(
        catalog
            .insert_message(
                &ru,
                "mixer.tracks",
                "{count, plural, one {# трек} other {# треков}}"
            )
            .is_ok()
    );
    assert!(
        catalog
            .insert_message(&zh, "mixer.orphan", "多余词条")
            .is_ok()
    );

    let report = match catalog.validate() {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(report.has_errors());
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "MISSING_PLACEHOLDER" && i.locale == "ru")
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "MISSING_PLURAL_CATEGORY" && i.locale == "ru")
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == "EXTRA_ORPHAN_KEY" && i.locale == "zh-CN")
    );
    assert_eq!(
        report.stats_by_locale.get("zh-CN").map(|s| s.coverage_bps),
        Some(0)
    );
    assert!(report.summary_zh().contains("错误="));
}

#[test]
fn fallback_chain_resolves_explicit_and_detects_cycles() {
    let en = match LocaleTag::parse("en") {
        Ok(t) => t,
        Err(e) => return assert!(false, "{e}"),
    };
    let zh_hant_hk = match LocaleTag::parse("zh-Hant-HK") {
        Ok(t) => t,
        Err(e) => return assert!(false, "{e}"),
    };
    let zh_hant_tw = match LocaleTag::parse("zh-Hant-TW") {
        Ok(t) => t,
        Err(e) => return assert!(false, "{e}"),
    };

    let mut bad_policy = FallbackPolicy::new(en.clone());
    bad_policy.add_fallback_chain(zh_hant_hk.clone(), vec![zh_hant_tw.clone()]);
    bad_policy.add_fallback_chain(zh_hant_tw.clone(), vec![zh_hant_hk.clone()]);
    assert!(matches!(
        bad_policy.validate_no_cycles(),
        Err(LocalizationError::CyclicFallbackChain(_))
    ));

    let mut policy = FallbackPolicy::new(en.clone());
    policy.add_fallback_chain(zh_hant_hk.clone(), vec![zh_hant_tw.clone()]);
    let mut catalog = match LocalizationCatalog::new(policy) {
        Ok(c) => c,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(catalog.register_locale(zh_hant_tw.clone()).is_ok());
    assert!(catalog.insert_message(&en, "app.save", "Save").is_ok());
    assert!(
        catalog
            .insert_message(&zh_hant_tw, "app.save", "儲存")
            .is_ok()
    );

    let args = BTreeMap::new();
    let res = match catalog.format_with_fallback(&zh_hant_hk, "app.save", &args) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(res.is_fallback);
    assert_eq!(res.resolved_locale, "zh-Hant-TW");
    assert_eq!(res.rendered_text, "儲存");
    assert_eq!(res.checked_chain, vec!["zh-Hant-HK", "zh-Hant-TW"]);
}

#[test]
fn snapshot_roundtrip_and_checksum_tamper_detection() {
    let en = match LocaleTag::parse("en") {
        Ok(t) => t,
        Err(e) => return assert!(false, "{e}"),
    };
    let zh = match LocaleTag::parse("zh-CN") {
        Ok(t) => t,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut policy = FallbackPolicy::new(en.clone());
    policy.add_fallback_chain(zh.clone(), vec![en.clone()]);
    let mut catalog = match LocalizationCatalog::new(policy) {
        Ok(c) => c,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(catalog.register_locale(zh.clone()).is_ok());
    assert!(
        catalog
            .insert_message(
                &en,
                "dialog.quit",
                "Quit '{app}'?\nUnsaved edits will be lost."
            )
            .is_ok()
    );
    assert!(
        catalog
            .insert_message(
                &zh,
                "dialog.quit",
                "确定退出 '{app}' 吗？\n未保存改动将丢失。"
            )
            .is_ok()
    );

    let encoded = catalog.encode_snapshot();
    let decoded = match LocalizationCatalog::decode_snapshot(&encoded) {
        Ok(c) => c,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(catalog.checksum_hex(), decoded.checksum_hex());

    let tampered = encoded.replace("未保存改动将丢失", "篡改内容");
    assert!(matches!(
        LocalizationCatalog::decode_snapshot(&tampered),
        Err(LocalizationError::SnapshotChecksumMismatch { .. })
    ));
}
