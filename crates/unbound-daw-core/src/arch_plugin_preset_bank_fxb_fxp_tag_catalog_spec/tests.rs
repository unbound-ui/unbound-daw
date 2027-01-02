use super::{
    BankId, CatalogError, CatalogQuery, CategoryPath, NewPresetInput, PluginKey, PresetBank,
    PresetFormat, PresetHeader, PresetId, PresetOrigin, SortOrder, StarRating, TagCatalog, TagName,
    compute_fnv1a_64, encode_preset_header, parse_preset_header,
};
use std::collections::BTreeSet;

fn make_tags(items: &[&str]) -> Result<BTreeSet<TagName>, CatalogError> {
    let mut set = BTreeSet::new();
    for item in items {
        set.insert(TagName::parse(item)?);
    }
    Ok(set)
}

fn sample_catalog() -> Result<TagCatalog, CatalogError> {
    let mut cat = TagCatalog::new();
    let p_synth = PluginKey::parse("com.unbound.synth.alpha")?;
    let p_reverb = PluginKey::parse("com.unbound.fx.hallverb")?;

    let b1 = PresetBank::new(
        BankId::parse("bank_alpha_01")?,
        p_synth.clone(),
        "Alpha 工厂主库",
        PresetFormat::FxbOpaque,
        1,
        16,
    )?;
    let b2 = PresetBank::new(
        BankId::parse("bank_alpha_02")?,
        p_synth.clone(),
        "Alpha 用户扩展库",
        PresetFormat::FxbRegular,
        2,
        8,
    )?;
    let b3 = PresetBank::new(
        BankId::parse("bank_verb_01")?,
        p_reverb.clone(),
        "HallVerb 空间库",
        PresetFormat::FxbOpaque,
        1,
        8,
    )?;

    cat.register_bank(b1)?;
    cat.register_bank(b2)?;
    cat.register_bank(b3)?;

    cat.insert_preset(NewPresetInput {
        preset_id: PresetId::parse("pre_001")?,
        bank_id: BankId::parse("bank_alpha_01")?,
        plugin_key: p_synth.clone(),
        slot_index: 0,
        name: "Warm Analog Lead".to_string(),
        format: PresetFormat::FxpOpaque,
        origin: PresetOrigin::Factory,
        category: CategoryPath::parse("Synth/Lead")?,
        tags: make_tags(&["warm", "analog", "solo"])?,
        star_rating: StarRating::new(5)?,
        favorite: true,
        author: "Lin".to_string(),
        byte_size: 1024,
        checksum_fnv1a: compute_fnv1a_64(b"warm-lead"),
        modified_epoch_secs: 1000,
    })?;

    cat.insert_preset(NewPresetInput {
        preset_id: PresetId::parse("pre_002")?,
        bank_id: BankId::parse("bank_alpha_01")?,
        plugin_key: p_synth.clone(),
        slot_index: 1,
        name: "Glass Pad".to_string(),
        format: PresetFormat::FxpRegular,
        origin: PresetOrigin::Factory,
        category: CategoryPath::parse("Synth/Pad/Ambient")?,
        tags: make_tags(&["ambient", "airy", "analog"])?,
        star_rating: StarRating::new(4)?,
        favorite: false,
        author: "Lin".to_string(),
        byte_size: 512,
        checksum_fnv1a: compute_fnv1a_64(b"glass-pad"),
        modified_epoch_secs: 2000,
    })?;

    cat.insert_preset(NewPresetInput {
        preset_id: PresetId::parse("pre_003")?,
        bank_id: BankId::parse("bank_alpha_02")?,
        plugin_key: p_synth,
        slot_index: 0,
        name: "Acid Bassline".to_string(),
        format: PresetFormat::FxpOpaque,
        origin: PresetOrigin::User,
        category: CategoryPath::parse("Synth/Bass")?,
        tags: make_tags(&["acid", "punchy", "warm"])?,
        star_rating: StarRating::new(3)?,
        favorite: true,
        author: "Chen".to_string(),
        byte_size: 2048,
        checksum_fnv1a: compute_fnv1a_64(b"acid-bass"),
        modified_epoch_secs: 3000,
    })?;

    cat.insert_preset(NewPresetInput {
        preset_id: PresetId::parse("pre_004")?,
        bank_id: BankId::parse("bank_verb_01")?,
        plugin_key: p_reverb,
        slot_index: 0,
        name: "Cathedral Tail".to_string(),
        format: PresetFormat::FxpOpaque,
        origin: PresetOrigin::ThirdParty,
        category: CategoryPath::parse("FX/Reverb/Hall")?,
        tags: make_tags(&["ambient", "large", "tail"])?,
        star_rating: StarRating::new(5)?,
        favorite: true,
        author: "Zhou".to_string(),
        byte_size: 4096,
        checksum_fnv1a: compute_fnv1a_64(b"cathedral"),
        modified_epoch_secs: 4000,
    })?;

    Ok(cat)
}

#[test]
fn test_fxp_header_roundtrip_and_errors() -> Result<(), CatalogError> {
    let header = PresetHeader {
        format: PresetFormat::FxpOpaque,
        byte_size: 1280,
        version: 1,
        plugin_unique_id: 0x5542_4457,
        plugin_version: 100,
        item_count: 1,
        name: "Neon Pluck".to_string(),
    };
    let encoded = encode_preset_header(&header)?;
    assert_eq!(encoded.len(), 56);
    let decoded = parse_preset_header(&encoded)?;
    assert_eq!(decoded, header);

    let mut bad_magic = encoded.clone();
    bad_magic[0] = b'X';
    assert!(matches!(
        parse_preset_header(&bad_magic),
        Err(CatalogError::InvalidMagic(_))
    ));

    let mut bad_kind = encoded.clone();
    bad_kind[8..12].copy_from_slice(b"NOPE");
    assert!(matches!(
        parse_preset_header(&bad_kind),
        Err(CatalogError::InvalidContainerKind(_))
    ));

    assert!(matches!(
        parse_preset_header(&encoded[..20]),
        Err(CatalogError::TruncatedHeader { .. })
    ));
    assert!(matches!(
        parse_preset_header(&encoded[..40]),
        Err(CatalogError::TruncatedHeader { .. })
    ));
    Ok(())
}

#[test]
fn test_fxb_header_roundtrip_and_program_count_limit() -> Result<(), CatalogError> {
    let header = PresetHeader {
        format: PresetFormat::FxbOpaque,
        byte_size: 65536,
        version: 2,
        plugin_unique_id: 0x4142_4344,
        plugin_version: 204,
        item_count: 32,
        name: String::new(),
    };
    let encoded = encode_preset_header(&header)?;
    assert_eq!(encoded.len(), 156);
    let decoded = parse_preset_header(&encoded)?;
    assert_eq!(decoded, header);

    let bad = PresetHeader {
        item_count: 0,
        ..header
    };
    assert!(matches!(
        encode_preset_header(&bad),
        Err(CatalogError::InvalidProgramCount { .. })
    ));

    let bad_msg = format!("{}", CatalogError::InvalidStarRating(9));
    assert!(bad_msg.contains("星标评分超出范围"));
    Ok(())
}

#[test]
fn test_identifiers_tags_and_categories_validation() -> Result<(), CatalogError> {
    let tag = TagName::parse("  Analog  ")?;
    assert_eq!(tag.as_str(), "analog");
    assert!(TagName::parse("").is_err());
    assert!(TagName::parse("a,b").is_err());
    assert!(TagName::parse("a/b").is_err());

    let cat = CategoryPath::parse("Synth / Pad / Ambient")?;
    assert_eq!(cat.as_str(), "Synth/Pad/Ambient");
    assert_eq!(cat.depth(), 3);
    assert!(cat.starts_with_category(&CategoryPath::parse("Synth")?));
    assert!(cat.starts_with_category(&CategoryPath::parse("Synth/Pad")?));
    assert!(!cat.starts_with_category(&CategoryPath::parse("Synth/P")?));
    assert!(CategoryPath::parse("a/b/c/d/e/f").is_err());

    assert!(StarRating::new(0).is_ok());
    assert!(StarRating::new(5).is_ok());
    assert!(matches!(
        StarRating::new(6),
        Err(CatalogError::InvalidStarRating(6))
    ));
    Ok(())
}

#[test]
fn test_catalog_registration_and_conflict_checks() -> Result<(), CatalogError> {
    let mut cat = sample_catalog()?;
    cat.verify_index_integrity()?;

    let dup_bank = PresetBank::new(
        BankId::parse("bank_alpha_01")?,
        PluginKey::parse("com.unbound.synth.alpha")?,
        "重复库",
        PresetFormat::FxbOpaque,
        1,
        4,
    )?;
    assert!(matches!(
        cat.register_bank(dup_bank),
        Err(CatalogError::DuplicateBank(_))
    ));

    assert!(matches!(
        cat.remove_bank(&BankId::parse("bank_alpha_01")?),
        Err(CatalogError::BankNotEmpty { .. })
    ));

    let slot_conflict = NewPresetInput {
        preset_id: PresetId::parse("pre_999")?,
        bank_id: BankId::parse("bank_alpha_01")?,
        plugin_key: PluginKey::parse("com.unbound.synth.alpha")?,
        slot_index: 0,
        name: "Conflict".to_string(),
        format: PresetFormat::FxpOpaque,
        origin: PresetOrigin::User,
        category: CategoryPath::parse("Synth/Lead")?,
        tags: BTreeSet::new(),
        star_rating: StarRating::none(),
        favorite: false,
        author: "Tester".to_string(),
        byte_size: 16,
        checksum_fnv1a: 1,
        modified_epoch_secs: 5000,
    };
    assert!(matches!(
        cat.insert_preset(slot_conflict),
        Err(CatalogError::DuplicateSlot { .. })
    ));

    let mismatch = NewPresetInput {
        preset_id: PresetId::parse("pre_998")?,
        bank_id: BankId::parse("bank_alpha_01")?,
        plugin_key: PluginKey::parse("com.unbound.fx.hallverb")?,
        slot_index: 5,
        name: "Wrong Plugin".to_string(),
        format: PresetFormat::FxpOpaque,
        origin: PresetOrigin::User,
        category: CategoryPath::parse("FX/Reverb")?,
        tags: BTreeSet::new(),
        star_rating: StarRating::none(),
        favorite: false,
        author: "Tester".to_string(),
        byte_size: 16,
        checksum_fnv1a: 2,
        modified_epoch_secs: 5001,
    };
    assert!(matches!(
        cat.insert_preset(mismatch),
        Err(CatalogError::PluginMismatch { .. })
    ));
    Ok(())
}

#[test]
fn test_search_filters_sorting_and_pagination() -> Result<(), CatalogError> {
    let cat = sample_catalog()?;

    let q_req = CatalogQuery {
        required_tags: make_tags(&["warm"])?,
        sort_order: SortOrder::StarsDesc,
        ..CatalogQuery::default()
    };
    let res = cat.search(&q_req)?;
    assert_eq!(res.total_matched, 2);
    assert_eq!(res.items[0].preset_id.as_str(), "pre_001");
    assert_eq!(res.items[1].preset_id.as_str(), "pre_003");

    let q_any = CatalogQuery {
        any_tags: make_tags(&["acid", "tail"])?,
        excluded_tags: make_tags(&["acid"])?,
        ..CatalogQuery::default()
    };
    let res_any = cat.search(&q_any)?;
    assert_eq!(res_any.total_matched, 1);
    assert_eq!(res_any.items[0].preset_id.as_str(), "pre_004");

    let q_fav = CatalogQuery {
        favorites_only: true,
        min_stars: Some(StarRating::new(4)?),
        category_prefix: Some(CategoryPath::parse("Synth")?),
        ..CatalogQuery::default()
    };
    let res_fav = cat.search(&q_fav)?;
    assert_eq!(res_fav.total_matched, 1);
    assert_eq!(res_fav.items[0].name, "Warm Analog Lead");

    let q_page = CatalogQuery {
        sort_order: SortOrder::ModifiedDesc,
        offset: 1,
        limit: 2,
        ..CatalogQuery::default()
    };
    let page = cat.search(&q_page)?;
    assert_eq!(page.total_matched, 4);
    assert!(page.has_more);
    assert_eq!(page.items.len(), 2);
    assert_eq!(page.items[0].preset_id.as_str(), "pre_003");
    assert_eq!(page.items[1].preset_id.as_str(), "pre_002");

    let q_text = CatalogQuery {
        text_query: Some("cathedral".to_string()),
        ..CatalogQuery::default()
    };
    let text_res = cat.search(&q_text)?;
    assert_eq!(text_res.total_matched, 1);
    assert_eq!(text_res.items[0].preset_id.as_str(), "pre_004");

    let q_bad_limit = CatalogQuery {
        limit: 0,
        ..CatalogQuery::default()
    };
    assert!(matches!(
        cat.search(&q_bad_limit),
        Err(CatalogError::InvalidPageLimit(0))
    ));
    Ok(())
}

#[test]
fn test_tag_lifecycle_and_index_integrity() -> Result<(), CatalogError> {
    let mut cat = sample_catalog()?;
    let p1 = PresetId::parse("pre_001")?;
    let p2 = PresetId::parse("pre_002")?;

    assert!(cat.add_tag(&p1, TagName::parse("favorite-lead")?)?);
    assert!(!cat.add_tag(&p1, TagName::parse("favorite-lead")?)?);
    assert_eq!(
        cat.bulk_add_tag(&[p1.clone(), p2.clone()], &TagName::parse("vintage")?)?,
        2
    );
    let renamed = cat.rename_tag_globally(&TagName::parse("vintage")?, TagName::parse("retro")?)?;
    assert_eq!(renamed, 2);
    assert_eq!(cat.delete_tag_globally(&TagName::parse("retro")?), 2);

    cat.set_category(&p2, CategoryPath::parse("Synth/Keys")?)?;
    assert!(cat.remove_tag(&p1, &TagName::parse("solo")?)?);
    cat.replace_tags(&p1, make_tags(&["hero", "warm"])?)?;
    cat.set_star_rating(&p2, StarRating::new(5)?)?;
    assert!(cat.toggle_favorite(&p2)?);
    cat.set_favorite(&p1, false)?;

    cat.verify_index_integrity()?;
    let summary = cat.summary();
    assert_eq!(summary.preset_count, 4);
    assert_eq!(summary.favorite_count, 3);
    assert_eq!(cat.tag_facets().get(&TagName::parse("hero")?), Some(&1));
    assert_eq!(
        cat.category_facets()
            .get(&CategoryPath::parse("Synth/Keys")?),
        Some(&1)
    );
    Ok(())
}

#[test]
fn test_move_remove_and_bank_manifest() -> Result<(), CatalogError> {
    let mut cat = sample_catalog()?;
    let p2 = PresetId::parse("pre_002")?;
    let b2 = BankId::parse("bank_alpha_02")?;

    cat.update_preset_name(&p2, "Crystal Pad Mk2", 9000)?;
    cat.move_preset_to_bank(&p2, &b2, 3, 9001)?;
    cat.verify_index_integrity()?;

    let manifest = cat.export_bank_manifest(&b2)?;
    assert_eq!(manifest.occupied_slots, 2);
    assert_eq!(manifest.slots[0].slot_index, 0);
    assert_eq!(manifest.slots[1].slot_index, 3);
    assert_eq!(manifest.slots[1].name, "Crystal Pad Mk2");

    cat.remove_preset(&PresetId::parse("pre_004")?)?;
    let removed_bank = cat.remove_bank(&BankId::parse("bank_verb_01")?)?;
    assert_eq!(removed_bank.bank_id.as_str(), "bank_verb_01");
    cat.verify_index_integrity()?;

    let fnv_a = compute_fnv1a_64(b"unbound-daw");
    let fnv_b = compute_fnv1a_64(b"unbound-daw");
    assert_eq!(fnv_a, fnv_b);
    assert_ne!(fnv_a, compute_fnv1a_64(b"unbound-ui"));
    Ok(())
}
