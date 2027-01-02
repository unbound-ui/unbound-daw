use std::collections::BTreeSet;

use super::{
    BankSearchIndexer, FavoriteFilter, IndexConfig, IndexerError, MatchMode, PluginCategory,
    PresetOrigin, PresetRecord, SearchQuery, SortOrder, diff_index_snapshots,
};

fn make_tags(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

fn make_preset(
    preset_id: &str,
    plugin_id: &str,
    name: &str,
    bank_name: &str,
    origin: PresetOrigin,
    category: PluginCategory,
    tags: &[&str],
    description: &str,
    rating: u8,
    favorite: bool,
) -> PresetRecord {
    PresetRecord {
        preset_id: preset_id.to_string(),
        plugin_id: plugin_id.to_string(),
        name: name.to_string(),
        bank_name: bank_name.to_string(),
        origin,
        category,
        author: "Unbound Team".to_string(),
        tags: make_tags(tags),
        characters: BTreeSet::new(),
        description: description.to_string(),
        rating,
        favorite,
        use_count: 0,
        last_used_epoch_ms: 0,
        version: 1,
        missing_plugin: false,
    }
}

fn sample_indexer() -> Result<BankSearchIndexer, String> {
    let mut indexer = BankSearchIndexer::with_default_config();
    let presets = vec![
        make_preset(
            "fac_01",
            "synth.aura",
            "Warm Analog Pad",
            "Aura Factory",
            PresetOrigin::Factory,
            PluginCategory::Synth,
            &["pad", "warm", "analog"],
            "Classic lush stereo pad for ambient scores",
            4,
            false,
        ),
        make_preset(
            "fac_02",
            "synth.aura",
            "Deep Sub Bass",
            "Aura Factory",
            PresetOrigin::Factory,
            PluginCategory::Synth,
            &["bass", "sub", "mono"],
            "Tight low end sine bass",
            5,
            true,
        ),
        make_preset(
            "usr_01",
            "synth.aura",
            "温暖合成铺底",
            "我的精选库",
            PresetOrigin::User,
            PluginCategory::Synth,
            &["pad", "ambient", "温暖"],
            "适合电影配乐的柔和温暖铺底音色",
            5,
            true,
        ),
        make_preset(
            "usr_02",
            "fx.hall",
            "Vocal Plate Reverb",
            "混响收藏",
            PresetOrigin::User,
            PluginCategory::Reverb,
            &["vocal", "plate", "bright"],
            "Airy plate reverb tuned for lead vocal tracks",
            3,
            false,
        ),
        make_preset(
            "exp_01",
            "drum.pulse",
            "Punchy Analog Kick",
            "Vintage Drums",
            PresetOrigin::Expansion,
            PluginCategory::DrumMachine,
            &["kick", "analog", "punchy"],
            "Warm analog kick drum with short decay",
            4,
            false,
        ),
    ];
    indexer
        .merge_bank_batch(presets, false)
        .map_err(|e| e.to_string())?;
    Ok(indexer)
}

#[test]
fn test_factory_preset_protection_and_validation() -> Result<(), String> {
    let mut indexer = sample_indexer()?;

    let overwrite = make_preset(
        "fac_01",
        "synth.aura",
        "Modified Pad",
        "User Bank",
        PresetOrigin::User,
        PluginCategory::Synth,
        &["pad"],
        "Attempt overwrite",
        3,
        false,
    );
    let err_overwrite = indexer.insert_or_replace(overwrite.clone(), false);
    assert!(matches!(
        err_overwrite,
        Err(IndexerError::FactoryPresetProtected(_))
    ));
    if let Err(e) = err_overwrite {
        assert!(e.to_string().contains("出厂预设"));
    }

    let err_remove = indexer.remove_preset("fac_01", false);
    assert!(matches!(
        err_remove,
        Err(IndexerError::FactoryPresetProtected(_))
    ));

    let replaced = indexer
        .insert_or_replace(overwrite, true)
        .map_err(|e| e.to_string())?;
    assert!(replaced);

    let invalid = make_preset(
        "",
        "synth.aura",
        "Bad",
        "Bank",
        PresetOrigin::User,
        PluginCategory::Synth,
        &[],
        "",
        3,
        false,
    );
    assert!(matches!(
        indexer.insert_or_replace(invalid, false),
        Err(IndexerError::EmptyPresetId)
    ));

    let bad_rating = make_preset(
        "usr_bad",
        "synth.aura",
        "Bad Rating",
        "Bank",
        PresetOrigin::User,
        PluginCategory::Synth,
        &[],
        "",
        6,
        false,
    );
    assert!(matches!(
        indexer.insert_or_replace(bad_rating, false),
        Err(IndexerError::InvalidRating(6))
    ));

    let audit = indexer.audit();
    assert!(audit.ok);
    Ok(())
}

#[test]
fn test_full_text_all_any_and_exact_phrase() -> Result<(), String> {
    let indexer = sample_indexer()?;

    let q_all = SearchQuery {
        query_text: "warm analog".to_string(),
        match_mode: MatchMode::AllTerms,
        ..SearchQuery::default()
    };
    let r_all = indexer.search(&q_all).map_err(|e| e.to_string())?;
    assert_eq!(r_all.total_hits, 2);
    assert_eq!(r_all.hits[0].preset_id, "fac_01");

    let q_any = SearchQuery {
        query_text: "vocal sub".to_string(),
        match_mode: MatchMode::AnyTerm,
        ..SearchQuery::default()
    };
    let r_any = indexer.search(&q_any).map_err(|e| e.to_string())?;
    assert_eq!(r_any.total_hits, 2);

    let q_phrase = SearchQuery {
        query_text: "warm analog pad".to_string(),
        match_mode: MatchMode::ExactPhrase,
        ..SearchQuery::default()
    };
    let r_phrase = indexer.search(&q_phrase).map_err(|e| e.to_string())?;
    assert_eq!(r_phrase.total_hits, 1);
    assert_eq!(r_phrase.hits[0].preset_id, "fac_01");
    assert!(r_phrase.hits[0].exact_phrase_matched);

    let q_phrase_miss = SearchQuery {
        query_text: "analog warm pad".to_string(),
        match_mode: MatchMode::ExactPhrase,
        ..SearchQuery::default()
    };
    let r_miss = indexer.search(&q_phrase_miss).map_err(|e| e.to_string())?;
    assert_eq!(r_miss.total_hits, 0);
    Ok(())
}

#[test]
fn test_prefix_and_cjk_search() -> Result<(), String> {
    let indexer = sample_indexer()?;

    let suggestions = indexer.suggest_terms("ana", 10);
    assert!(suggestions.iter().any(|s| s == "analog"));

    let q_pref = SearchQuery {
        query_text: "rev".to_string(),
        use_prefix_match: true,
        ..SearchQuery::default()
    };
    let r_pref = indexer.search(&q_pref).map_err(|e| e.to_string())?;
    assert_eq!(r_pref.total_hits, 1);
    assert_eq!(r_pref.hits[0].preset_id, "usr_02");

    let q_cjk = SearchQuery {
        query_text: "温暖铺底".to_string(),
        match_mode: MatchMode::AllTerms,
        ..SearchQuery::default()
    };
    let r_cjk = indexer.search(&q_cjk).map_err(|e| e.to_string())?;
    assert_eq!(r_cjk.total_hits, 1);
    assert_eq!(r_cjk.hits[0].preset_id, "usr_01");
    Ok(())
}

#[test]
fn test_favorites_and_collections_filtering() -> Result<(), String> {
    let mut indexer = sample_indexer()?;

    let q_only_fav = SearchQuery {
        favorite_filter: FavoriteFilter::OnlyFavorites,
        ..SearchQuery::default()
    };
    let r_fav = indexer.search(&q_only_fav).map_err(|e| e.to_string())?;
    assert_eq!(r_fav.total_hits, 2);

    let toggled = indexer
        .toggle_favorite("usr_02")
        .map_err(|e| e.to_string())?;
    assert!(toggled);

    let q_no_fav = SearchQuery {
        favorite_filter: FavoriteFilter::ExcludeFavorites,
        ..SearchQuery::default()
    };
    let r_no_fav = indexer.search(&q_no_fav).map_err(|e| e.to_string())?;
    assert_eq!(r_no_fav.total_hits, 2);

    indexer
        .create_collection("直播常用")
        .map_err(|e| e.to_string())?;
    assert!(matches!(
        indexer.create_collection("直播常用"),
        Err(IndexerError::CollectionAlreadyExists(_))
    ));
    indexer
        .add_to_collection("直播常用", "usr_01")
        .map_err(|e| e.to_string())?;
    indexer
        .add_to_collection("直播常用", "exp_01")
        .map_err(|e| e.to_string())?;

    let q_col = SearchQuery {
        collection_filter: Some("直播常用".to_string()),
        ..SearchQuery::default()
    };
    let r_col = indexer.search(&q_col).map_err(|e| e.to_string())?;
    assert_eq!(r_col.total_hits, 2);

    let removed = indexer
        .remove_from_collection("直播常用", "exp_01")
        .map_err(|e| e.to_string())?;
    assert!(removed);
    let r_col_after = indexer.search(&q_col).map_err(|e| e.to_string())?;
    assert_eq!(r_col_after.total_hits, 1);

    indexer
        .delete_collection("直播常用")
        .map_err(|e| e.to_string())?;
    assert!(indexer.audit().ok);
    Ok(())
}

#[test]
fn test_facets_sorting_and_pagination() -> Result<(), String> {
    let mut indexer = sample_indexer()?;
    indexer
        .record_usage("usr_02", 1_700_000_999)
        .map_err(|e| e.to_string())?;
    indexer.set_rating("usr_02", 5).map_err(|e| e.to_string())?;

    let mut req_tags = BTreeSet::new();
    req_tags.insert("pad".to_string());
    let mut exc_tags = BTreeSet::new();
    exc_tags.insert("ambient".to_string());

    let q_tags = SearchQuery {
        required_tags: req_tags,
        excluded_tags: exc_tags,
        ..SearchQuery::default()
    };
    let r_tags = indexer.search(&q_tags).map_err(|e| e.to_string())?;
    assert_eq!(r_tags.total_hits, 1);
    assert_eq!(r_tags.hits[0].preset_id, "fac_01");

    let q_recent = SearchQuery {
        sort_order: SortOrder::LastUsedDesc,
        offset: 0,
        limit: 2,
        ..SearchQuery::default()
    };
    let r_recent = indexer.search(&q_recent).map_err(|e| e.to_string())?;
    assert_eq!(r_recent.total_hits, 5);
    assert_eq!(r_recent.hits.len(), 2);
    assert_eq!(r_recent.hits[0].preset_id, "usr_02");
    assert_eq!(
        r_recent
            .facets
            .by_origin
            .get(&PresetOrigin::Factory)
            .copied(),
        Some(2)
    );
    assert_eq!(
        r_recent.facets.by_origin.get(&PresetOrigin::User).copied(),
        Some(2)
    );
    assert_eq!(r_recent.facets.favorites_count, 2);

    let q_fav_first = SearchQuery {
        sort_order: SortOrder::FavoriteFirst,
        ..SearchQuery::default()
    };
    let r_ff = indexer.search(&q_fav_first).map_err(|e| e.to_string())?;
    assert!(r_ff.hits[0].favorite);
    assert!(r_ff.hits[1].favorite);
    Ok(())
}

#[test]
fn test_config_audit_rebuild_and_snapshot_diff() -> Result<(), String> {
    let bad_cfg = IndexConfig {
        min_token_len: 0,
        ..IndexConfig::default()
    };
    assert!(matches!(
        BankSearchIndexer::new(bad_cfg),
        Err(IndexerError::InvalidConfig(_))
    ));

    let mut indexer = sample_indexer()?;
    let snap_before = indexer.snapshot();

    let extra = make_preset(
        "cld_01",
        "synth.aura",
        "Shimmer Glass Lead",
        "Cloud Pack",
        PresetOrigin::CloudSynced,
        PluginCategory::Synth,
        &["lead", "glass"],
        "Bright stereo shimmer lead",
        4,
        true,
    );
    indexer
        .insert_or_replace(extra, false)
        .map_err(|e| e.to_string())?;
    indexer
        .create_collection("舞台主奏")
        .map_err(|e| e.to_string())?;
    indexer.rebuild_index();

    let snap_after = indexer.snapshot();
    let diff = diff_index_snapshots(&snap_before, &snap_after);
    assert!(diff.added_presets.contains("cld_01"));
    assert!(diff.added_favorites.contains("cld_01"));
    assert!(diff.added_collections.contains("舞台主奏"));
    assert!(diff.checksum_changed);
    assert!(diff.revision_to > diff.revision_from);

    let report = indexer.render_report_zh();
    assert!(report.contains("一致性状态：正常"));
    assert!(report.contains("预设总数：6"));
    Ok(())
}
