use std::collections::{BTreeMap, BTreeSet};

use super::{
    I18nError, LocaleTag, TERMINOLOGY_I18N_EXT_KEY, TermDomain, TermEntry, TerminologyState,
    audit_all_locales, audit_locale, decode_terminology_state, default_glossary,
    default_zh_cn_glossary, encode_terminology_state, entries_in_domain, extract_placeholders,
    fallback_chain_for, format_term, resolve_term,
};

#[test]
fn ext_key_matches_spec() {
    assert_eq!(TERMINOLOGY_I18N_EXT_KEY, "terminology_i18n_pack_v1");
}

#[test]
fn default_locale_is_simplified_chinese() {
    assert_eq!(LocaleTag::default(), LocaleTag::ZhCn);
    assert_eq!(LocaleTag::default().as_bcp47(), "zh-CN");
    assert_eq!(LocaleTag::default().display_name_zh(), "简体中文");
}

#[test]
fn fallback_chains_are_acyclic_and_deterministic() {
    for locale in LocaleTag::ALL {
        let chain = fallback_chain_for(locale);
        assert!(!chain.is_empty());
        assert_eq!(chain.first().copied(), Some(locale));
        let unique: BTreeSet<LocaleTag> = chain.iter().copied().collect();
        assert_eq!(unique.len(), chain.len());
    }
    assert_eq!(
        fallback_chain_for(LocaleTag::ZhTw),
        vec![LocaleTag::ZhTw, LocaleTag::ZhCn, LocaleTag::EnUs]
    );
    assert_eq!(
        fallback_chain_for(LocaleTag::JaJp),
        vec![LocaleTag::JaJp, LocaleTag::EnUs, LocaleTag::ZhCn]
    );
}

#[test]
fn default_glossary_covers_all_eight_domains_with_full_coverage() {
    let glossary = default_zh_cn_glossary();
    assert_eq!(glossary, default_glossary());
    for domain in TermDomain::ALL {
        let domain_entries = entries_in_domain(&glossary, domain);
        assert!(domain_entries.len() >= 2);
    }
    let reports = audit_all_locales(&glossary);
    assert_eq!(reports.len(), LocaleTag::ALL.len());
    for report in reports {
        assert_eq!(report.coverage_bps, 10_000);
        assert!(report.missing_keys.is_empty());
        assert!(report.placeholder_mismatches.is_empty());
        assert!(report.forbidden_term_hits.is_empty());
    }
}

#[test]
fn resolve_term_prefers_exact_then_fallback() {
    let mut glossary = default_glossary();
    if let Some(entry) = glossary.get_mut("mixer.send_pre_fader") {
        entry.translations.remove(&LocaleTag::ZhTw);
    }
    let chain = fallback_chain_for(LocaleTag::ZhTw);
    assert_eq!(
        resolve_term(&glossary, "mixer.send_pre_fader", &chain),
        Some((LocaleTag::ZhCn, "推子前发送"))
    );
    assert_eq!(resolve_term(&glossary, "mixer.non_existent", &chain), None);
}

#[test]
fn resolve_term_skips_blank_translation() {
    let mut glossary = default_glossary();
    if let Some(entry) = glossary.get_mut("midi.velocity_curve") {
        entry.translations.insert(LocaleTag::JaJp, "   ".to_owned());
    }
    let chain = fallback_chain_for(LocaleTag::JaJp);
    assert_eq!(
        resolve_term(&glossary, "midi.velocity_curve", &chain),
        Some((LocaleTag::EnUs, "Velocity Curve"))
    );
}

#[test]
fn format_term_interpolates_placeholders_and_escaped_braces() {
    let mut args = BTreeMap::new();
    args.insert("bar".to_owned(), "12".to_owned());
    args.insert("beat".to_owned(), "3".to_owned());

    let result = format_term("播放头位置：{{固定}} {bar} 小节 {beat} 拍", &args);
    assert_eq!(result, Ok("播放头位置：{固定} 12 小节 3 拍".to_owned()));
}

#[test]
fn format_term_reports_missing_arg_and_brace_errors() {
    let args = BTreeMap::new();
    assert_eq!(
        format_term("增益分级：{db} dB", &args),
        Err(I18nError::MissingPlaceholderArg("db".to_owned()))
    );
    assert_eq!(
        format_term("未闭合：{db", &args),
        Err(I18nError::UnclosedBrace(12))
    );
    assert_eq!(
        format_term("多余：db}", &args),
        Err(I18nError::UnmatchedClosingBrace(11))
    );
    assert_eq!(
        format_term("空：{}", &args),
        Err(I18nError::EmptyPlaceholder(6))
    );
    assert_eq!(
        format_term("嵌套：{{a}b}", &args),
        Err(I18nError::UnmatchedClosingBrace(12))
    );
    assert_eq!(
        format_term("真嵌套：{a{b}}", &args),
        Err(I18nError::NestedOpenBrace(14))
    );
}

#[test]
fn extract_placeholders_returns_sorted_unique_set() {
    let extracted = extract_placeholders("{z} -> {a} -> {z} -> {{lit}}");
    let mut expected = BTreeSet::new();
    expected.insert("a".to_owned());
    expected.insert("z".to_owned());
    assert_eq!(extracted, Ok(expected));
}

#[test]
fn audit_locale_detects_missing_placeholder_drift_and_forbidden_hits() {
    let mut entries = BTreeMap::new();
    let mut trans_ok = BTreeMap::new();
    trans_ok.insert(LocaleTag::ZhCn, "量化：{grid}".to_owned());
    let mut ph_ok = BTreeSet::new();
    ph_ok.insert("grid".to_owned());
    entries.insert(
        "k1".to_owned(),
        TermEntry {
            key: "k1".to_owned(),
            domain: TermDomain::Midi,
            translations: trans_ok,
            forbidden_variants: BTreeMap::new(),
            placeholders: ph_ok,
            context_note: String::new(),
        },
    );

    let mut trans_drift = BTreeMap::new();
    trans_drift.insert(LocaleTag::ZhCn, "增益：{level} {extra}".to_owned());
    let mut ph_drift = BTreeSet::new();
    ph_drift.insert("db".to_owned());
    entries.insert(
        "k2".to_owned(),
        TermEntry {
            key: "k2".to_owned(),
            domain: TermDomain::Mixer,
            translations: trans_drift,
            forbidden_variants: BTreeMap::new(),
            placeholders: ph_drift,
            context_note: String::new(),
        },
    );

    let mut trans_forbidden = BTreeMap::new();
    trans_forbidden.insert(LocaleTag::ZhCn, "这是游标位置".to_owned());
    let mut forbidden = BTreeMap::new();
    forbidden.insert(LocaleTag::ZhCn, vec!["游标位置".to_owned()]);
    entries.insert(
        "k3".to_owned(),
        TermEntry {
            key: "k3".to_owned(),
            domain: TermDomain::Transport,
            translations: trans_forbidden,
            forbidden_variants: forbidden,
            placeholders: BTreeSet::new(),
            context_note: String::new(),
        },
    );

    entries.insert(
        "k4".to_owned(),
        TermEntry {
            key: "k4".to_owned(),
            domain: TermDomain::Education,
            translations: BTreeMap::new(),
            forbidden_variants: BTreeMap::new(),
            placeholders: BTreeSet::new(),
            context_note: String::new(),
        },
    );

    let report = audit_locale(&entries, LocaleTag::ZhCn);
    assert_eq!(report.total_keys, 4);
    assert_eq!(report.translated_keys, 3);
    assert_eq!(report.coverage_bps, 7_500);
    assert_eq!(report.missing_keys, vec!["k4".to_owned()]);
    assert_eq!(report.placeholder_mismatches, vec!["k2".to_owned()]);
    assert_eq!(report.forbidden_term_hits, vec!["k3".to_owned()]);
}

#[test]
fn audit_locale_empty_glossary_reports_zero_bps() {
    let entries = BTreeMap::new();
    let report = audit_locale(&entries, LocaleTag::EnUs);
    assert_eq!(report.total_keys, 0);
    assert_eq!(report.translated_keys, 0);
    assert_eq!(report.coverage_bps, 0);
}

#[test]
fn terminology_state_codec_round_trips() {
    let mut pinned = BTreeSet::new();
    pinned.insert(TermDomain::Mixer);
    pinned.insert(TermDomain::Mastering);

    let state = TerminologyState {
        active_locale: LocaleTag::DeDe,
        fallback_chain: fallback_chain_for(LocaleTag::DeDe),
        show_key_overlay: true,
        pinned_domains: pinned,
    };

    let encoded = encode_terminology_state(&state);
    let decoded = decode_terminology_state(&encoded);
    assert_eq!(decoded, Ok(state));
}

#[test]
fn terminology_state_codec_rejects_malformed_inputs() {
    assert_eq!(
        decode_terminology_state(
            "v=2\nactive_locale=zh-CN\nfallback_chain=zh-CN\nshow_key_overlay=false\npinned_domains=\n"
        ),
        Err(I18nError::UnsupportedCodecVersion("2".to_owned()))
    );
    assert_eq!(
        decode_terminology_state(
            "v=1\nactive_locale=zh-CN\nfallback_chain=zh-CN,zh-CN\nshow_key_overlay=false\npinned_domains=\n"
        ),
        Err(I18nError::InvalidFallbackChain(
            "回退链存在重复语言: zh-CN".to_owned()
        ))
    );
    assert_eq!(
        decode_terminology_state(
            "v=1\nactive_locale=zh-CN\nfallback_chain=zh-CN\nshow_key_overlay=yes\npinned_domains=\n"
        ),
        Err(I18nError::InvalidCodecFormat("非法布尔值: yes".to_owned()))
    );
}

#[test]
fn locale_and_domain_round_trip_codes() {
    for locale in LocaleTag::ALL {
        assert_eq!(LocaleTag::parse_bcp47(locale.as_bcp47()), Ok(locale));
    }
    for domain in TermDomain::ALL {
        assert_eq!(TermDomain::parse_code(domain.as_code()), Ok(domain));
    }
}
