use super::*;

fn build_demo_taxonomy() -> TagTaxonomy {
    let mut tax = TagTaxonomy::with_default_facets(IndexBudgetConfig::default()).ok();
    let mut t = match tax.take() {
        Some(v) => v,
        None => TagTaxonomy::new(IndexBudgetConfig::default()),
    };
    let nodes = vec![
        TagNode {
            id: TagId(100),
            facet_id: FacetId(1),
            slug: "drums".to_string(),
            label_zh: "鼓组".to_string(),
            label_en: "Drums".to_string(),
            parent_id: None,
            aliases: ["perc", "kit"].into_iter().map(String::from).collect(),
            deprecated_into: None,
            description: "鼓类总览".to_string(),
        },
        TagNode {
            id: TagId(101),
            facet_id: FacetId(1),
            slug: "kick".to_string(),
            label_zh: "底鼓".to_string(),
            label_en: "Kick".to_string(),
            parent_id: Some(TagId(100)),
            aliases: ["bass-drum", "bd"].into_iter().map(String::from).collect(),
            deprecated_into: None,
            description: "低频底鼓".to_string(),
        },
        TagNode {
            id: TagId(102),
            facet_id: FacetId(1),
            slug: "snare".to_string(),
            label_zh: "军鼓".to_string(),
            label_en: "Snare".to_string(),
            parent_id: Some(TagId(100)),
            aliases: ["sd"].into_iter().map(String::from).collect(),
            deprecated_into: None,
            description: "中高频军鼓".to_string(),
        },
        TagNode {
            id: TagId(103),
            facet_id: FacetId(1),
            slug: "synth".to_string(),
            label_zh: "合成器".to_string(),
            label_en: "Synth".to_string(),
            parent_id: None,
            aliases: ["synthesizer"].into_iter().map(String::from).collect(),
            deprecated_into: None,
            description: "合成音源".to_string(),
        },
        TagNode {
            id: TagId(104),
            facet_id: FacetId(1),
            slug: "lead".to_string(),
            label_zh: "主音".to_string(),
            label_en: "Lead".to_string(),
            parent_id: Some(TagId(103)),
            aliases: BTreeSet::new(),
            deprecated_into: None,
            description: "主旋律音色".to_string(),
        },
        TagNode {
            id: TagId(105),
            facet_id: FacetId(1),
            slug: "old-kick".to_string(),
            label_zh: "旧底鼓".to_string(),
            label_en: "Old Kick".to_string(),
            parent_id: Some(TagId(100)),
            aliases: BTreeSet::new(),
            deprecated_into: Some(TagId(101)),
            description: "已废弃标签".to_string(),
        },
        TagNode {
            id: TagId(200),
            facet_id: FacetId(2),
            slug: "electronic".to_string(),
            label_zh: "电子".to_string(),
            label_en: "Electronic".to_string(),
            parent_id: None,
            aliases: ["edm"].into_iter().map(String::from).collect(),
            deprecated_into: None,
            description: "电子音乐".to_string(),
        },
        TagNode {
            id: TagId(201),
            facet_id: FacetId(2),
            slug: "house".to_string(),
            label_zh: "浩室".to_string(),
            label_en: "House".to_string(),
            parent_id: Some(TagId(200)),
            aliases: BTreeSet::new(),
            deprecated_into: None,
            description: "四四拍浩室".to_string(),
        },
        TagNode {
            id: TagId(202),
            facet_id: FacetId(2),
            slug: "techno".to_string(),
            label_zh: "铁克诺".to_string(),
            label_en: "Techno".to_string(),
            parent_id: Some(TagId(200)),
            aliases: BTreeSet::new(),
            deprecated_into: None,
            description: "工业脉冲节奏".to_string(),
        },
        TagNode {
            id: TagId(300),
            facet_id: FacetId(3),
            slug: "dark".to_string(),
            label_zh: "暗黑".to_string(),
            label_en: "Dark".to_string(),
            parent_id: None,
            aliases: BTreeSet::new(),
            deprecated_into: None,
            description: "阴郁低沉".to_string(),
        },
        TagNode {
            id: TagId(301),
            facet_id: FacetId(3),
            slug: "uplifting".to_string(),
            label_zh: "振奋".to_string(),
            label_en: "Uplifting".to_string(),
            parent_id: None,
            aliases: BTreeSet::new(),
            deprecated_into: None,
            description: "明亮向上".to_string(),
        },
        TagNode {
            id: TagId(800),
            facet_id: FacetId(8),
            slug: "one-shot".to_string(),
            label_zh: "单次采样".to_string(),
            label_en: "One Shot".to_string(),
            parent_id: None,
            aliases: ["hit"].into_iter().map(String::from).collect(),
            deprecated_into: None,
            description: "单发采样".to_string(),
        },
        TagNode {
            id: TagId(801),
            facet_id: FacetId(8),
            slug: "loop".to_string(),
            label_zh: "循环乐段".to_string(),
            label_en: "Loop".to_string(),
            parent_id: None,
            aliases: BTreeSet::new(),
            deprecated_into: None,
            description: "可循环素材".to_string(),
        },
    ];
    for node in nodes {
        assert!(t.register_tag(node).is_ok());
    }
    t
}

fn make_sample(
    id: u64,
    pack_id: u32,
    title: &str,
    kind: SampleKind,
    duration_ms: u32,
    bpm: Option<u16>,
    key: Option<MusicalKey>,
    tags: &[u32],
    favorite: bool,
    rating_stars: u8,
) -> SampleMetadata {
    SampleMetadata {
        id: SampleId(id),
        pack_id: PackId(pack_id),
        title: title.to_string(),
        relative_path: format!("packs/{}/{}.wav", pack_id, title.replace(' ', "_")),
        kind,
        duration_ms,
        sample_rate_hz: 48_000,
        bit_depth: 24,
        channels: 2,
        bpm,
        key,
        loudness_lufs_tenths: Some(-110),
        peak_dbfs_tenths: Some(-10),
        tags: tags.iter().copied().map(TagId).collect(),
        custom_keywords: BTreeSet::new(),
        favorite,
        rating_stars,
        fingerprint_hex: format!("fp{:08x}", id),
        created_epoch_sec: 1_700_000_000 + id * 60,
    }
}

fn build_demo_index() -> FacetedIndex {
    let mut index = FacetedIndex::new(build_demo_taxonomy());
    let samples = vec![
        make_sample(
            1,
            10,
            "Punchy Analog Kick",
            SampleKind::OneShot,
            420,
            Some(124),
            MusicalKey::parse("Am").ok(),
            &[101, 201, 300, 800],
            true,
            5,
        ),
        make_sample(
            2,
            10,
            "Crisp House Snare",
            SampleKind::OneShot,
            310,
            Some(126),
            MusicalKey::parse("C").ok(),
            &[102, 201, 301, 800],
            false,
            4,
        ),
        make_sample(
            3,
            11,
            "Dark Techno Kick Loop",
            SampleKind::Loop,
            4000,
            Some(132),
            MusicalKey::parse("Em").ok(),
            &[101, 202, 300, 801],
            true,
            5,
        ),
        make_sample(
            4,
            11,
            "Bright Synth Lead",
            SampleKind::Loop,
            8000,
            Some(64),
            MusicalKey::parse("G").ok(),
            &[104, 201, 301, 801],
            false,
            3,
        ),
        make_sample(
            5,
            12,
            "Warehouse Acid Lead",
            SampleKind::Loop,
            6000,
            Some(128),
            MusicalKey::parse("Am").ok(),
            &[104, 202, 300, 801],
            true,
            4,
        ),
    ];
    let summary = index.batch_index(samples);
    assert_eq!(summary.succeeded, 5);
    assert!(summary.failed.is_empty());
    index
}

#[test]
fn slug_normalization_and_validation() {
    assert_eq!(
        normalize_slug("  Deep_House / Kick  ", 32),
        Ok("deep-house-kick".to_string())
    );
    assert!(matches!(
        normalize_slug("   ", 32),
        Err(TaxonomyIndexError::EmptyIdentifier { .. })
    ));
    assert!(matches!(
        normalize_slug("kick@boom", 32),
        Err(TaxonomyIndexError::InvalidSlugCharacter { .. })
    ));
    assert!(matches!(
        normalize_slug("abcdef", 4),
        Err(TaxonomyIndexError::IdentifierTooLong { .. })
    ));
}

#[test]
fn tokenizer_deduplicates_and_caps_tokens() {
    let tokens = tokenize_query_text("Kick, kick! House-128 BPM", 3);
    assert_eq!(tokens, vec!["kick", "house", "128"]);
    let zh_tokens = tokenize_query_text("暗黑 浩室 底鼓 暗黑", 8);
    assert_eq!(zh_tokens, vec!["暗黑", "浩室", "底鼓"]);
}

#[test]
fn taxonomy_hierarchy_aliases_and_deprecation() {
    let tax = build_demo_taxonomy();
    assert_eq!(tax.lookup_by_slug_or_alias("BD"), Some(TagId(101)));
    assert_eq!(tax.lookup_by_slug_or_alias("EDM"), Some(TagId(200)));
    assert_eq!(tax.ancestors(TagId(101)), Ok(vec![TagId(100)]));
    assert_eq!(
        tax.descendants(TagId(100)),
        Ok([TagId(101), TagId(102), TagId(105)].into_iter().collect())
    );
    assert_eq!(tax.resolve_canonical(TagId(105)), Ok(TagId(101)));
    assert_eq!(tax.compute_depth(TagId(101)), Ok(1));
    let stats = tax.stats();
    assert_eq!(stats.facet_count, 10);
    assert_eq!(stats.tag_count, 13);
    assert_eq!(stats.deprecated_count, 1);
    assert_eq!(stats.max_observed_depth, 1);
}

#[test]
fn taxonomy_rejects_cycles_and_cross_facet_parents() {
    let mut tax = build_demo_taxonomy();
    assert!(matches!(
        tax.reparent_tag(TagId(100), Some(TagId(101))),
        Err(TaxonomyIndexError::HierarchyCycleDetected { .. })
    ));
    assert!(matches!(
        tax.reparent_tag(TagId(101), Some(TagId(200))),
        Err(TaxonomyIndexError::ParentFacetMismatch { .. })
    ));
    assert!(matches!(
        tax.deprecate_tag(TagId(101), TagId(101)),
        Err(TaxonomyIndexError::SelfDeprecationNotAllowed { .. })
    ));
    assert!(matches!(
        tax.deprecate_tag(TagId(101), TagId(105)),
        Err(TaxonomyIndexError::DeprecationCycleDetected { .. })
    ));
    assert!(matches!(
        tax.add_alias(TagId(102), "bd"),
        Err(TaxonomyIndexError::AliasConflict { .. })
    ));
    assert!(matches!(
        tax.register_tag(TagNode {
            id: TagId(900),
            facet_id: FacetId(3),
            slug: "deep-dark".to_string(),
            label_zh: "深暗".to_string(),
            label_en: "Deep Dark".to_string(),
            parent_id: Some(TagId(300)),
            aliases: BTreeSet::new(),
            deprecated_into: None,
            description: "非层级分面测试".to_string(),
        }),
        Err(TaxonomyIndexError::HierarchyNotAllowed { .. })
    ));
}

#[test]
fn taxonomy_snapshot_roundtrip_and_digest_stability() {
    let tax = build_demo_taxonomy();
    let digest_before = tax.compute_digest();
    let snapshot = tax.export_snapshot();
    let restored = TagTaxonomy::import_snapshot(&snapshot, IndexBudgetConfig::default());
    assert!(restored.is_ok());
    if let Ok(restored_tax) = restored {
        assert_eq!(restored_tax.compute_digest(), digest_before);
        assert_eq!(restored_tax.ancestors(TagId(101)), Ok(vec![TagId(100)]));
        assert_eq!(restored_tax.resolve_canonical(TagId(105)), Ok(TagId(101)));
    }
    let bad = TagTaxonomy::import_snapshot("BAD_HEADER\n", IndexBudgetConfig::default());
    assert!(matches!(
        bad,
        Err(TaxonomyIndexError::InvalidSnapshotFormat { .. })
    ));
}

#[test]
fn musical_key_parsing_and_camelot_compatibility() {
    let am = MusicalKey::parse("Am");
    let c_maj = MusicalKey::parse("C major");
    let em = MusicalKey::parse("e min");
    let dm = MusicalKey::parse("Dm");
    let f_sharp = MusicalKey::parse("F#");
    assert!(am.is_ok() && c_maj.is_ok() && em.is_ok() && dm.is_ok() && f_sharp.is_ok());
    if let (Ok(am), Ok(c_maj), Ok(em), Ok(dm), Ok(f_sharp)) = (am, c_maj, em, dm, f_sharp) {
        assert_eq!(am.camelot_code(), "8A");
        assert_eq!(c_maj.camelot_code(), "8B");
        assert_eq!(am.relative_key(), c_maj);
        assert!(am.is_compatible_with(c_maj));
        assert!(am.is_compatible_with(em));
        assert!(am.is_compatible_with(dm));
        assert!(!am.is_compatible_with(f_sharp));
        assert_eq!(format!("{}", am), "Am");
        assert_eq!(format!("{}", c_maj), "C");
    }
    assert!(matches!(
        MusicalKey::parse("H#"),
        Err(TaxonomyIndexError::InvalidMusicalKey { .. })
    ));
}

#[test]
fn tempo_range_half_and_double_time_matching() {
    let range = TempoRange::new(120, 130);
    assert!(range.is_ok());
    if let Ok(r) = range {
        assert_eq!(r.match_bpm(125, false), BpmMatchMode::ExactRange);
        assert_eq!(r.match_bpm(64, false), BpmMatchMode::None);
        assert_eq!(r.match_bpm(64, true), BpmMatchMode::HalfTime);
        assert_eq!(r.match_bpm(250, true), BpmMatchMode::DoubleTime);
        assert_eq!(r.match_bpm(90, true), BpmMatchMode::None);
    }
    assert!(matches!(
        TempoRange::new(140, 120),
        Err(TaxonomyIndexError::InvalidTempoRange { .. })
    ));
}

#[test]
fn sample_validation_checks_required_facets_and_limits() {
    let tax = build_demo_taxonomy();
    let missing_format = make_sample(
        90,
        1,
        "Missing Format",
        SampleKind::OneShot,
        100,
        Some(120),
        None,
        &[101],
        false,
        3,
    );
    assert!(matches!(
        missing_format.validate(&tax),
        Err(TaxonomyIndexError::MissingRequiredFacet { facet_id: 8, .. })
    ));
    let too_many_formats = make_sample(
        91,
        1,
        "Dual Format",
        SampleKind::OneShot,
        100,
        Some(120),
        None,
        &[101, 800, 801],
        false,
        3,
    );
    assert!(matches!(
        too_many_formats.validate(&tax),
        Err(TaxonomyIndexError::TooManyTagsForFacet {
            facet_id: 8,
            max_allowed: 1,
            actual: 2,
            ..
        })
    ));
    let bad_rating = make_sample(
        92,
        1,
        "Overrated",
        SampleKind::OneShot,
        100,
        Some(120),
        None,
        &[101, 800],
        false,
        6,
    );
    assert!(matches!(
        bad_rating.validate(&tax),
        Err(TaxonomyIndexError::InvalidSampleMetadata { .. })
    ));
}

#[test]
fn index_canonicalizes_deprecated_tags_and_audits_health() {
    let mut index = build_demo_index();
    let legacy = make_sample(
        10,
        13,
        "Legacy Kick Sample",
        SampleKind::OneShot,
        300,
        Some(125),
        None,
        &[105, 800],
        false,
        4,
    );
    assert!(index.index_sample(legacy).is_ok());
    let stored = index.get_sample(SampleId(10));
    assert!(stored.is_some_and(|s| s.tags.contains(&TagId(101)) && !s.tags.contains(&TagId(105))));
    let audit = index.verify_consistency();
    assert!(audit.healthy);
    assert_eq!(audit.sample_count, 6);
    assert_eq!(audit.orphaned_posting_entries, 0);
    assert_eq!(audit.missing_posting_entries, 0);
    assert!(index.remove_sample(SampleId(10)).is_ok());
    assert!(index.verify_consistency().healthy);
}

#[test]
fn hierarchical_and_disjunctive_faceted_search() {
    let index = build_demo_index();
    let query = SearchQuery {
        facet_filters: vec![
            FacetFilter::any_of(FacetId(1), vec![TagId(100)]),
            FacetFilter::any_of(FacetId(2), vec![TagId(201)]),
        ],
        ..SearchQuery::default()
    };
    let resp = index.search(&query);
    assert!(resp.is_ok());
    if let Ok(r) = resp {
        assert_eq!(r.total_hits, 2);
        let genre_group = r.facets.iter().find(|g| g.facet_id == FacetId(2));
        assert!(genre_group.is_some());
        if let Some(group) = genre_group {
            let techno_bucket = group.buckets.iter().find(|b| b.tag_id == TagId(202));
            assert!(techno_bucket.is_some_and(|b| b.count == 1));
            let house_bucket = group.buckets.iter().find(|b| b.tag_id == TagId(201));
            assert!(house_bucket.is_some_and(|b| b.count == 2 && b.is_selected));
        }
    }
}

#[test]
fn text_bpm_key_and_pagination_search() {
    let index = build_demo_index();
    let query = SearchQuery {
        tempo_range: TempoRange::new(122, 130).ok(),
        allow_half_double_bpm: true,
        key_filter: MusicalKey::parse("Am").ok(),
        include_compatible_keys: true,
        page_size: 2,
        cursor_offset: 0,
        sort_by: SortOrder::Relevance,
        ..SearchQuery::default()
    };
    let resp = index.search(&query);
    assert!(resp.is_ok());
    if let Ok(r) = resp {
        assert_eq!(r.total_hits, 3);
        assert_eq!(r.hits.len(), 2);
        assert_eq!(r.next_offset, Some(2));
        assert_eq!(r.hits[0].sample_id, SampleId(1));
    }
    let bad_page = index.search(&SearchQuery {
        page_size: 0,
        ..SearchQuery::default()
    });
    assert!(matches!(
        bad_page,
        Err(TaxonomyIndexError::InvalidPageSize { .. })
    ));
}

#[test]
fn smart_collections_and_taxonomy_migration() {
    let mut index = build_demo_index();
    let mut registry = SmartCollectionRegistry::new(16);
    let col = SmartCollection {
        id: 1,
        name: "收藏暗黑素材".to_string(),
        query: SearchQuery {
            favorites_only: true,
            facet_filters: vec![FacetFilter::any_of(FacetId(3), vec![TagId(300)])],
            ..SearchQuery::default()
        },
        pinned: true,
        max_preview_items: 10,
    };
    assert!(registry.register(col).is_ok());
    let eval = registry.evaluate(1, &index);
    assert!(eval.is_ok());
    if let Ok(res) = eval {
        assert_eq!(res.total_hits, 3);
    }
    assert_eq!(registry.list_ordered().len(), 1);
    let report = apply_taxonomy_migration(
        &mut index,
        &[
            MigrationAction::RedirectTag {
                from_tag: TagId(102),
                to_tag: TagId(101),
            },
            MigrationAction::AddAlias {
                tag_id: TagId(101),
                alias: "thump".to_string(),
            },
        ],
    );
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.actions_applied, 2);
        assert_eq!(rep.samples_rewritten, 1);
        assert!(rep.warnings.is_empty());
    }
    assert_eq!(
        index.taxonomy().lookup_by_slug_or_alias("thump"),
        Some(TagId(101))
    );
    assert!(index.verify_consistency().healthy);
    assert!(registry.remove(1).is_ok());
    assert!(matches!(
        registry.remove(1),
        Err(TaxonomyIndexError::CollectionNotFound { .. })
    ));
}

#[test]
fn update_sample_rollback_and_chinese_errors() {
    let mut index = build_demo_index();
    let bad_update = make_sample(
        1,
        10,
        "Broken Update",
        SampleKind::OneShot,
        100,
        Some(124),
        None,
        &[9999, 800],
        true,
        5,
    );
    let err = index.update_sample(bad_update);
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = format!("{}", e);
        assert!(msg.contains("未找到标签编号") || msg.contains("未知标签"));
    }
    assert!(
        index
            .get_sample(SampleId(1))
            .is_some_and(|s| s.title == "Punchy Analog Kick")
    );
    assert!(index.verify_consistency().healthy);
    assert_ne!(index.compute_index_digest(), 0);
}
