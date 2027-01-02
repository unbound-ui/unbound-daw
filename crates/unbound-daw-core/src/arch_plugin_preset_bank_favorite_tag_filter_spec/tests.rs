use super::*;

fn setup_sample_index() -> Result<PresetBankFavoriteIndex, PresetBankError> {
    let mut index = PresetBankFavoriteIndex::new();

    let mut factory = BankDescriptor::new(
        "synth.alpha",
        "factory_core",
        "原厂核心库",
        PresetTier::Factory,
    );
    factory.read_only = false;
    index.register_bank(factory)?;

    let mut expansion = BankDescriptor::new(
        "synth.alpha",
        "exp_cinema",
        "影视扩展包",
        PresetTier::Expansion,
    );
    expansion.read_only = false;
    index.register_bank(expansion)?;

    let user = BankDescriptor::new("synth.alpha", "user_main", "用户预置库", PresetTier::User);
    index.register_bank(user)?;

    let other_plugin =
        BankDescriptor::new("synth.beta", "user_beta", "Beta 用户库", PresetTier::User);
    index.register_bank(other_plugin)?;

    index.register_tag_alias(&TagDimension::Character, "Warmth", "warm")?;
    index.register_tag_alias(&TagDimension::Instrument, "Sub Bass", "bass")?;

    let mut p1 = PresetRecord::new(
        "synth.alpha",
        "factory_core",
        "p001",
        "Warm Analog Pad",
        PresetTier::Factory,
    );
    p1.author = "Studio Team".to_string();
    p1.created_at_ms = 1000;
    p1.updated_at_ms = 1000;
    p1.add_tag(&TagDimension::Instrument, "Pad")?;
    p1.add_tag(&TagDimension::Character, "Warmth")?;
    p1.add_tag(&TagDimension::Genre, "Ambient")?;
    p1.add_tag(&TagDimension::Mood, "Dreamy")?;
    index.insert_preset(p1)?;

    let mut p2 = PresetRecord::new(
        "synth.alpha",
        "factory_core",
        "p002",
        "Deep Sub Bass",
        PresetTier::Factory,
    );
    p2.author = "LowEnd Lab".to_string();
    p2.created_at_ms = 2000;
    p2.updated_at_ms = 2000;
    p2.add_tag(&TagDimension::Instrument, "Sub Bass")?;
    p2.add_tag(&TagDimension::Character, "Punchy")?;
    p2.add_tag(&TagDimension::Genre, "Techno")?;
    index.insert_preset(p2)?;

    let mut p3 = PresetRecord::new(
        "synth.alpha",
        "exp_cinema",
        "p003",
        "Cinematic Brass Swell",
        PresetTier::Expansion,
    );
    p3.author = "Film Score".to_string();
    p3.created_at_ms = 3000;
    p3.updated_at_ms = 3000;
    p3.add_tag(&TagDimension::Instrument, "Brass")?;
    p3.add_tag(&TagDimension::Character, "Wide")?;
    p3.add_tag(&TagDimension::Genre, "Cinematic")?;
    p3.add_tag(&TagDimension::Mood, "Epic")?;
    index.insert_preset(p3)?;

    let mut p4 = PresetRecord::new(
        "synth.alpha",
        "user_main",
        "p004",
        "Bright Pluck Lead",
        PresetTier::User,
    );
    p4.author = "Alice".to_string();
    p4.created_at_ms = 4000;
    p4.updated_at_ms = 4000;
    p4.add_tag(&TagDimension::Instrument, "Lead")?;
    p4.add_tag(&TagDimension::Character, "Bright")?;
    p4.add_tag(&TagDimension::Genre, "House")?;
    index.insert_preset(p4)?;

    let mut p5 = PresetRecord::new(
        "synth.beta",
        "user_beta",
        "p001",
        "Beta Warm Keys",
        PresetTier::User,
    );
    p5.author = "Bob".to_string();
    p5.created_at_ms = 5000;
    p5.updated_at_ms = 5000;
    p5.add_tag(&TagDimension::Instrument, "Keys")?;
    p5.add_tag(&TagDimension::Character, "Warm")?;
    index.insert_preset(p5)?;

    Ok(index)
}

#[test]
fn test_bank_registration_and_readonly_guards() -> Result<(), PresetBankError> {
    let mut index = PresetBankFavoriteIndex::new();
    let ro_bank = BankDescriptor::new("synth.alpha", "factory_ro", "只读原厂", PresetTier::Factory);
    assert!(ro_bank.read_only);
    index.register_bank(ro_bank)?;

    let dup = BankDescriptor::new("synth.alpha", "factory_ro", "重复库", PresetTier::Factory);
    assert!(matches!(
        index.register_bank(dup),
        Err(PresetBankError::DuplicateBankId(_))
    ));

    let empty_plugin = BankDescriptor::new(" ", "b1", "库", PresetTier::User);
    assert_eq!(
        index.register_bank(empty_plugin),
        Err(PresetBankError::EmptyPluginId)
    );

    let empty_bank = BankDescriptor::new("p1", "", "库", PresetTier::User);
    assert_eq!(
        index.register_bank(empty_bank),
        Err(PresetBankError::EmptyBankId)
    );

    let p = PresetRecord::new(
        "synth.alpha",
        "factory_ro",
        "p1",
        "Test",
        PresetTier::Factory,
    );
    assert!(matches!(
        index.insert_preset(p),
        Err(PresetBankError::ReadOnlyBank(_))
    ));

    let err_msg = PresetBankError::ReadOnlyBank("factory_ro".to_string()).to_string();
    assert!(err_msg.contains("只读"));

    let mut limited = PresetBankFavoriteIndex::with_limits(IndexLimits {
        max_banks: 1,
        max_presets: 1,
    });
    limited.register_bank(BankDescriptor::new("p1", "u1", "用户1", PresetTier::User))?;
    assert!(matches!(
        limited.register_bank(BankDescriptor::new("p1", "u2", "用户2", PresetTier::User)),
        Err(PresetBankError::BankLimitExceeded(1))
    ));
    limited.insert_preset(PresetRecord::new(
        "p1",
        "u1",
        "id1",
        "One",
        PresetTier::User,
    ))?;
    assert!(matches!(
        limited.insert_preset(PresetRecord::new(
            "p1",
            "u1",
            "id2",
            "Two",
            PresetTier::User
        )),
        Err(PresetBankError::PresetLimitExceeded(1))
    ));
    Ok(())
}

#[test]
fn test_layered_override_shadowing_and_restore() -> Result<(), PresetBankError> {
    let mut index = setup_sample_index()?;
    let logical = LogicalPresetId::new("synth.alpha", "p001");

    let initial = index.resolve_preset(&logical);
    assert!(initial.is_some());
    if let Some(view) = initial {
        assert_eq!(view.origin_tier, PresetTier::Factory);
        assert!(!view.is_user_override);
        assert!(view.overridden_bank_ids.is_empty());
    }

    let mut custom = PresetRecord::new(
        "synth.alpha",
        "user_main",
        "p001",
        "Warm Analog Pad v2",
        PresetTier::User,
    );
    custom.add_tag(&TagDimension::Instrument, "Pad")?;
    custom.add_tag(&TagDimension::Character, "Analog")?;
    index.override_factory_preset("user_main", custom)?;

    let resolved = index.resolve_preset(&logical);
    assert!(resolved.is_some());
    if let Some(view) = resolved {
        assert_eq!(view.active_key.bank_id, "user_main");
        assert_eq!(view.display_name, "Warm Analog Pad v2");
        assert!(view.is_user_override);
        assert_eq!(view.overridden_bank_ids, vec!["factory_core".to_string()]);
    }

    let mut query_effective = PresetQuery::default();
    query_effective.plugin_id = Some("synth.alpha".to_string());
    let eff_res = index.execute_query(&query_effective)?;
    assert_eq!(eff_res.total_matched, 4);

    let mut query_all = PresetQuery::default();
    query_all.plugin_id = Some("synth.alpha".to_string());
    query_all.include_shadowed = true;
    let all_res = index.execute_query(&query_all)?;
    assert_eq!(all_res.total_matched, 5);
    assert!(all_res.items.iter().any(|v| v.is_shadowed));

    let restored_key = index.restore_factory_preset("synth.alpha", "p001")?;
    assert_eq!(restored_key.bank_id, "factory_core");

    assert!(matches!(
        index.restore_factory_preset("synth.alpha", "p004"),
        Err(PresetBankError::CannotRestoreFactoryPreset(_))
    ));
    Ok(())
}

#[test]
fn test_favorites_ratings_usage_and_sorting() -> Result<(), PresetBankError> {
    let mut index = setup_sample_index()?;
    let id1 = LogicalPresetId::new("synth.alpha", "p001");
    let id2 = LogicalPresetId::new("synth.alpha", "p002");
    let id3 = LogicalPresetId::new("synth.alpha", "p003");
    let id4 = LogicalPresetId::new("synth.alpha", "p004");

    assert!(matches!(
        RatingScore::new(11),
        Err(PresetBankError::InvalidRating(11))
    ));
    assert!(matches!(
        RatingScore::from_whole_stars(6),
        Err(PresetBankError::InvalidRating(12))
    ));

    let r5 = RatingScore::from_whole_stars(5)?;
    let r4_5 = RatingScore::new(9)?;
    let r3 = RatingScore::from_whole_stars(3)?;
    assert_eq!(r4_5.whole_stars_floor(), 4);

    assert!(index.toggle_favorite(&id2)?);
    assert!(index.toggle_favorite(&id4)?);
    assert!(!index.toggle_favorite(&id4)?);
    index.set_favorite(&id4, true)?;

    index.set_rating(&id1, r3)?;
    index.set_rating(&id2, r4_5)?;
    index.set_rating(&id3, r5)?;
    index.set_rating(&id4, r5)?;

    index.set_pinned_rank(&id4, Some(1))?;
    index.set_pinned_rank(&id2, Some(2))?;

    assert_eq!(index.record_usage(&id2, 1000)?, 1);
    assert_eq!(index.record_usage(&id2, 2000)?, 2);
    assert_eq!(index.record_usage(&id4, 1500)?, 1);

    let mut q = PresetQuery::default();
    q.plugin_id = Some("synth.alpha".to_string());
    let res = index.execute_query(&q)?;
    let ids: Vec<String> = res
        .items
        .iter()
        .map(|v| v.logical_id.preset_id.clone())
        .collect();
    assert_eq!(ids, vec!["p004", "p002", "p003", "p001"]);

    let mut fav_q = PresetQuery::default();
    fav_q.plugin_id = Some("synth.alpha".to_string());
    fav_q.favorites_only = true;
    fav_q.min_rating = Some(RatingScore::new(9)?);
    let fav_res = index.execute_query(&fav_q)?;
    assert_eq!(fav_res.total_matched, 2);
    assert!(fav_res.plan.used_favorite_index);
    Ok(())
}

#[test]
fn test_tag_aliases_and_boolean_filtering() -> Result<(), PresetBankError> {
    let index = setup_sample_index()?;

    let mut bad_alias = TagAliasRegistry::new();
    assert!(matches!(
        bad_alias.register(&TagDimension::Character, "warm", "warm"),
        Err(PresetBankError::InvalidAliasTarget(_))
    ));
    bad_alias.register(&TagDimension::Character, "a", "b")?;
    assert!(matches!(
        bad_alias.register(&TagDimension::Character, "b", "a"),
        Err(PresetBankError::InvalidAliasTarget(_))
    ));

    let expr = TagFilterExpr::And(vec![
        TagFilterExpr::MatchTag {
            dimension: TagDimension::Character,
            value: "Warmth".to_string(),
        },
        TagFilterExpr::Or(vec![
            TagFilterExpr::MatchTag {
                dimension: TagDimension::Genre,
                value: "Ambient".to_string(),
            },
            TagFilterExpr::MatchTag {
                dimension: TagDimension::Instrument,
                value: "Keys".to_string(),
            },
        ]),
    ]);

    let mut q = PresetQuery::default();
    q.tag_filter = Some(expr);
    let res = index.execute_query(&q)?;
    assert_eq!(res.total_matched, 2);
    assert!(res.plan.used_tag_index);

    let not_expr = TagFilterExpr::And(vec![
        TagFilterExpr::MatchDimensionPresent {
            dimension: TagDimension::Genre,
        },
        TagFilterExpr::Not(Box::new(TagFilterExpr::MatchAnyValue {
            dimension: TagDimension::Genre,
            values: vec!["Techno".to_string(), "House".to_string()],
        })),
    ]);
    let mut q2 = PresetQuery::default();
    q2.plugin_id = Some("synth.alpha".to_string());
    q2.tag_filter = Some(not_expr);
    let res2 = index.execute_query(&q2)?;
    let ids: Vec<String> = res2
        .items
        .iter()
        .map(|v| v.logical_id.preset_id.clone())
        .collect();
    assert_eq!(ids, vec!["p003", "p001"]);

    let mut deep = TagFilterExpr::MatchAll;
    for _ in 0..20 {
        deep = TagFilterExpr::Not(Box::new(deep));
    }
    assert!(matches!(
        deep.validate(0),
        Err(PresetBankError::TagNestingLimitExceeded(_))
    ));
    Ok(())
}

#[test]
fn test_prefix_and_fuzzy_search_ranking() -> Result<(), PresetBankError> {
    let index = setup_sample_index()?;

    let mut prefix_q = PresetQuery::default();
    prefix_q.plugin_id = Some("synth.alpha".to_string());
    prefix_q.text_query = Some("warm".to_string());
    prefix_q.fuzzy_config = FuzzyConfig {
        enable_prefix: true,
        enable_substring: false,
        enable_subsequence: false,
        max_edit_distance: 0,
        min_score_bps: 3000,
    };
    let prefix_res = index.execute_query(&prefix_q)?;
    assert_eq!(prefix_res.total_matched, 1);
    assert_eq!(prefix_res.items[0].logical_id.preset_id, "p001");
    assert!(prefix_res.plan.used_prefix_index);

    let mut fuzzy_q = PresetQuery::default();
    fuzzy_q.plugin_id = Some("synth.alpha".to_string());
    fuzzy_q.text_query = Some("cinematc".to_string());
    fuzzy_q.sort_policy = SortPolicy {
        keys: vec![SortKey::desc(SortField::RelevanceScore)],
    };
    let fuzzy_res = index.execute_query(&fuzzy_q)?;
    assert!(!fuzzy_res.items.is_empty());
    assert_eq!(fuzzy_res.items[0].logical_id.preset_id, "p003");
    assert!(matches!(
        fuzzy_res.items[0].match_kind,
        Some(TextMatchKind::EditDistance | TextMatchKind::Subsequence)
    ));

    let mut subseq_q = PresetQuery::default();
    subseq_q.plugin_id = Some("synth.alpha".to_string());
    subseq_q.text_query = Some("wap".to_string());
    subseq_q.fuzzy_config = FuzzyConfig {
        enable_prefix: false,
        enable_substring: false,
        enable_subsequence: true,
        max_edit_distance: 0,
        min_score_bps: 3000,
    };
    let subseq_res = index.execute_query(&subseq_q)?;
    assert_eq!(subseq_res.total_matched, 1);
    assert_eq!(subseq_res.items[0].logical_id.preset_id, "p001");
    assert_eq!(
        subseq_res.items[0].match_kind,
        Some(TextMatchKind::Subsequence)
    );

    let mut bad_q = PresetQuery::default();
    bad_q.fuzzy_config.min_score_bps = 10001;
    assert!(matches!(
        index.execute_query(&bad_q),
        Err(PresetBankError::InvalidFuzzyThreshold(10001))
    ));
    Ok(())
}

#[test]
fn test_facets_pagination_cursor_and_cache_signature() -> Result<(), PresetBankError> {
    let mut index = setup_sample_index()?;
    index.set_favorite(&LogicalPresetId::new("synth.alpha", "p001"), true)?;
    index.set_rating(
        &LogicalPresetId::new("synth.alpha", "p001"),
        RatingScore::from_whole_stars(4)?,
    )?;

    let mut q = PresetQuery::default();
    q.plugin_id = Some("synth.alpha".to_string());
    q.include_facets = true;
    q.page = PageRequest {
        page_size: 2,
        offset: 0,
        cursor: None,
    };

    let page1 = index.execute_query(&q)?;
    assert_eq!(page1.total_matched, 4);
    assert_eq!(page1.items.len(), 2);
    assert_eq!(page1.next_cursor.as_deref(), Some("off:2"));

    let facets = page1.facets;
    assert!(facets.is_some());
    if let Some(report) = facets {
        assert_eq!(report.favorite_count, 1);
        assert_eq!(report.rated_count, 1);
        assert_eq!(report.by_tier.get("factory").copied(), Some(2));
        assert_eq!(report.by_tier.get("expansion").copied(), Some(1));
        assert_eq!(report.by_tier.get("user").copied(), Some(1));
    }

    let mut q2 = q.clone();
    q2.page.cursor = page1.next_cursor.clone();
    let page2 = index.execute_query(&q2)?;
    assert_eq!(page2.items.len(), 2);
    assert_eq!(page2.offset, 2);
    assert!(page2.next_cursor.is_none());

    let sig_before = page1.cache_signature;
    index.set_favorite(&LogicalPresetId::new("synth.alpha", "p002"), true)?;
    let page1_after = index.execute_query(&q)?;
    assert_ne!(sig_before, page1_after.cache_signature);

    let mut bad_page = PresetQuery::default();
    bad_page.page.page_size = 0;
    assert!(matches!(
        index.execute_query(&bad_page),
        Err(PresetBankError::InvalidPageSize(0))
    ));

    let mut bad_cursor = PresetQuery::default();
    bad_cursor.page.cursor = Some("bad".to_string());
    assert!(matches!(
        index.execute_query(&bad_cursor),
        Err(PresetBankError::InvalidCursor(_))
    ));
    Ok(())
}

#[test]
fn test_remove_preset_remove_bank_and_fingerprint() -> Result<(), PresetBankError> {
    let mut index = setup_sample_index()?;
    let fp_initial = index.deterministic_fingerprint();
    let stats = index.stats();
    assert_eq!(stats.bank_count, 4);
    assert_eq!(stats.raw_preset_count, 5);
    assert_eq!(stats.effective_preset_count, 5);

    let removed = index.remove_preset(&PresetKey::new("synth.alpha", "user_main", "p004"))?;
    assert_eq!(removed.display_name, "Bright Pluck Lead");
    assert_ne!(fp_initial, index.deterministic_fingerprint());

    let dropped_count = index.remove_bank("synth.beta", "user_beta")?;
    assert_eq!(dropped_count, 1);
    assert_eq!(index.stats().bank_count, 3);
    assert_eq!(index.stats().raw_preset_count, 3);

    assert!(matches!(
        index.remove_bank("synth.beta", "missing"),
        Err(PresetBankError::UnknownBank(_))
    ));
    Ok(())
}

#[test]
fn test_normalize_token_and_unicode_support() {
    assert_eq!(normalize_token("  Sub-Bass  Lead_01 "), "sub_bass_lead_01");
    assert_eq!(normalize_token("温暖模拟音色  Pad"), "温暖模拟音色_pad");
    assert_eq!(normalize_token("---"), "");
}
