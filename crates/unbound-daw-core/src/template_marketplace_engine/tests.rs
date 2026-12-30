use std::collections::{BTreeMap, BTreeSet};

use super::catalog::{
    CatalogIndex, InstallState, TEMPLATE_MARKETPLACE_EXT_KEY, TemplateCategory, TemplateDependency,
    TemplateLicenseTier, TemplateListing,
};
use super::codec::{decode_marketplace_state, encode_marketplace_state};
use super::error::MarketplaceError;
use super::manifest::{
    check_app_version_compatibility, compare_semver, compute_local_checksum_u64,
    detect_missing_dependencies, validate_listing, validate_sha256_hex, verify_package_digest,
};
use super::query::{MarketplaceQuery, MarketplaceSortKey, filter_and_sort, summarize_facets};
use super::state::{
    MarketplaceState, mark_update_available, pin_template, record_verified_install,
    transition_install_state, unpin_template,
};

const SAMPLE_SHA_A: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const SAMPLE_SHA_B: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

fn sample_listing(id: &str, slug: &str, title: &str) -> TemplateListing {
    let mut tags = BTreeSet::new();
    tags.insert("中文教学".to_string());
    tags.insert("混音母带".to_string());
    TemplateListing {
        id: id.to_string(),
        slug: slug.to_string(),
        title: title.to_string(),
        author: "星辉音频工作室".to_string(),
        category: TemplateCategory::MixingMastering,
        license: TemplateLicenseTier::Free,
        price_cents_usd: 0,
        track_count: 16,
        bpm: 120,
        min_app_version: "1.2.0".to_string(),
        package_version: "1.0.0".to_string(),
        archive_bytes: 1_048_576,
        sha256_hex: SAMPLE_SHA_A.to_string(),
        tags,
        dependencies: vec![TemplateDependency {
            id: "core.eq".to_string(),
            display_name: "核心参量均衡器".to_string(),
            min_version: "1.1.0".to_string(),
            required: true,
        }],
        rating_milli: 4800,
        download_count: 1200,
    }
}

#[test]
fn test_validate_listing_accepts_valid_entry() -> Result<(), MarketplaceError> {
    let listing = sample_listing("tpl.mix.001", "mix-starter-kit", "入门混音工程模板");
    validate_listing(&listing)
}

#[test]
fn test_validate_listing_rejects_invalid_fields() {
    let mut bad_rating = sample_listing("tpl.bad.rating", "bad-rating", "评分越界模板");
    bad_rating.rating_milli = 5001;
    assert!(matches!(
        validate_listing(&bad_rating),
        Err(MarketplaceError::InvalidRating { rating_milli: 5001 })
    ));

    let mut bad_bpm = sample_listing("tpl.bad.bpm", "bad-bpm", "速度越界模板");
    bad_bpm.bpm = 10;
    assert!(matches!(
        validate_listing(&bad_bpm),
        Err(MarketplaceError::InvalidBpm { bpm: 10 })
    ));

    let mut bad_slug = sample_listing("tpl.bad.slug", "bad--slug", "短链非法模板");
    bad_slug.slug = "bad--slug".to_string();
    assert!(matches!(
        validate_listing(&bad_slug),
        Err(MarketplaceError::InvalidSlug { .. })
    ));

    let mut dup_dep = sample_listing("tpl.bad.dep", "dup-dep", "重复依赖模板");
    dup_dep.dependencies.push(TemplateDependency {
        id: "core.eq".to_string(),
        display_name: "重复均衡器".to_string(),
        min_version: "1.0.0".to_string(),
        required: false,
    });
    assert!(matches!(
        validate_listing(&dup_dep),
        Err(MarketplaceError::DuplicateDependencyId { .. })
    ));
}

#[test]
fn test_verify_package_digest_constant_time_match_and_tamper() -> Result<(), MarketplaceError> {
    validate_sha256_hex(SAMPLE_SHA_A)?;
    verify_package_digest(SAMPLE_SHA_A, SAMPLE_SHA_A)?;
    assert!(matches!(
        verify_package_digest(SAMPLE_SHA_A, SAMPLE_SHA_B),
        Err(MarketplaceError::DigestMismatch { .. })
    ));
    assert!(matches!(
        verify_package_digest("ABCDEF", SAMPLE_SHA_A),
        Err(MarketplaceError::InvalidSha256Format { .. })
    ));
    Ok(())
}

#[test]
fn test_semver_comparison_and_app_compatibility() -> Result<(), MarketplaceError> {
    assert_eq!(compare_semver("1.2.3", "1.2.3")?, std::cmp::Ordering::Equal);
    assert_eq!(compare_semver("1.2.9", "1.10.0")?, std::cmp::Ordering::Less);
    assert_eq!(
        compare_semver("2.0.0", "1.99.99")?,
        std::cmp::Ordering::Greater
    );
    check_app_version_compatibility("1.2.0", "1.4.0")?;
    assert!(matches!(
        check_app_version_compatibility("2.0.0", "1.9.5"),
        Err(MarketplaceError::IncompatibleAppVersion { .. })
    ));
    Ok(())
}

#[test]
fn test_detect_missing_and_outdated_dependencies() {
    let mut listing = sample_listing("tpl.deps", "deps-check", "依赖检测模板");
    listing.dependencies.push(TemplateDependency {
        id: "fx.reverb".to_string(),
        display_name: "空间混响插件".to_string(),
        min_version: "2.1.0".to_string(),
        required: true,
    });
    listing.dependencies.push(TemplateDependency {
        id: "synth.pad".to_string(),
        display_name: "铺底合成器".to_string(),
        min_version: "1.0.0".to_string(),
        required: false,
    });

    let mut available = BTreeMap::new();
    available.insert("core.eq".to_string(), "1.1.0".to_string());
    available.insert("fx.reverb".to_string(), "2.0.5".to_string());

    let missing = detect_missing_dependencies(&listing, &available);
    assert_eq!(missing.len(), 2);
    assert_eq!(missing[0].id, "fx.reverb");
    assert_eq!(missing[1].id, "synth.pad");
}

#[test]
fn test_filter_and_sort_deterministic_tie_breaker() {
    let mut a = sample_listing("tpl.b", "b-item", "流行电子鼓组");
    a.rating_milli = 4500;
    a.download_count = 500;
    a.category = TemplateCategory::PopElectronic;

    let mut b = sample_listing("tpl.a", "a-item", "流行电子合成器");
    b.rating_milli = 4500;
    b.download_count = 500;
    b.category = TemplateCategory::PopElectronic;

    let mut c = sample_listing("tpl.c", "c-item", "管弦配乐模板");
    c.category = TemplateCategory::OrchestralFilm;
    c.license = TemplateLicenseTier::Pro;
    c.price_cents_usd = 2900;

    let listings = vec![a, b, c];
    let query = MarketplaceQuery {
        keyword: "流行".to_string(),
        category: Some(TemplateCategory::PopElectronic),
        sort_by: MarketplaceSortKey::RatingDesc,
        ..MarketplaceQuery::default()
    };

    let result = filter_and_sort(&listings, &query);
    assert_eq!(result.len(), 2);
    assert_eq!(result[0].id, "tpl.a");
    assert_eq!(result[1].id, "tpl.b");
}

#[test]
fn test_filter_and_sort_500_catalog_scale_and_facets() {
    let mut listings = Vec::with_capacity(500);
    for idx in 0..500u16 {
        let mut item = sample_listing(
            &format!("tpl.scale.{idx:03}"),
            &format!("scale-item-{idx:03}"),
            &format!("规模测试模板 {idx:03}"),
        );
        item.category = if idx % 3 == 0 {
            TemplateCategory::OrchestralFilm
        } else if idx % 3 == 1 {
            TemplateCategory::PodcastBroadcast
        } else {
            TemplateCategory::ImmersiveSpatial
        };
        item.license = if idx % 2 == 0 {
            TemplateLicenseTier::Free
        } else {
            TemplateLicenseTier::Educational
        };
        item.track_count = 8 + (idx % 64);
        item.price_cents_usd = u32::from(idx % 5) * 500;
        item.download_count = u64::from(500 - idx);
        listings.push(item);
    }

    let query = MarketplaceQuery {
        license: Some(TemplateLicenseTier::Educational),
        min_tracks: Some(20),
        max_tracks: Some(40),
        sort_by: MarketplaceSortKey::TrackCountAsc,
        ..MarketplaceQuery::default()
    };
    let filtered = filter_and_sort(&listings, &query);
    assert!(!filtered.is_empty());
    for pair in filtered.windows(2) {
        assert!(
            pair[0].track_count < pair[1].track_count
                || (pair[0].track_count == pair[1].track_count && pair[0].id < pair[1].id)
        );
    }
    let facets = summarize_facets(&filtered);
    assert_eq!(facets.total_count, filtered.len());
    assert_eq!(
        facets
            .by_license
            .get(&TemplateLicenseTier::Educational)
            .copied(),
        Some(filtered.len())
    );
}

#[test]
fn test_install_state_machine_valid_transitions() -> Result<(), MarketplaceError> {
    let mut state = MarketplaceState::default();
    let id = "tpl.mix.001";
    transition_install_state(&mut state, id, InstallState::Queued)?;
    transition_install_state(&mut state, id, InstallState::Downloading)?;
    transition_install_state(&mut state, id, InstallState::Verifying)?;
    record_verified_install(&mut state, id, "1.0.0", SAMPLE_SHA_A, SAMPLE_SHA_A)?;
    assert_eq!(state.install_states.get(id), Some(&InstallState::Installed));
    assert_eq!(
        state.installed_versions.get(id).map(String::as_str),
        Some("1.0.0")
    );
    assert_eq!(
        state.last_verified_sha256.get(id).map(String::as_str),
        Some(SAMPLE_SHA_A)
    );
    Ok(())
}

#[test]
fn test_install_state_machine_rejects_illegal_transitions() -> Result<(), MarketplaceError> {
    let mut state = MarketplaceState::default();
    let id = "tpl.mix.002";
    assert!(matches!(
        transition_install_state(&mut state, id, InstallState::Installed),
        Err(MarketplaceError::InvalidStateTransition { .. })
    ));
    transition_install_state(&mut state, id, InstallState::Queued)?;
    transition_install_state(&mut state, id, InstallState::Downloading)?;
    transition_install_state(&mut state, id, InstallState::Verifying)?;
    assert!(matches!(
        record_verified_install(&mut state, id, "1.0.0", SAMPLE_SHA_A, SAMPLE_SHA_B),
        Err(MarketplaceError::DigestMismatch { .. })
    ));
    assert_eq!(
        state.install_states.get(id),
        Some(&InstallState::VerificationFailed)
    );
    Ok(())
}

#[test]
fn test_pin_and_update_workflow() -> Result<(), MarketplaceError> {
    let mut state = MarketplaceState::default();
    let id = "tpl.orch.001";
    assert!(pin_template(&mut state, id)?);
    assert!(!pin_template(&mut state, id)?);

    transition_install_state(&mut state, id, InstallState::Queued)?;
    transition_install_state(&mut state, id, InstallState::Downloading)?;
    transition_install_state(&mut state, id, InstallState::Verifying)?;
    record_verified_install(&mut state, id, "1.0.0", SAMPLE_SHA_A, SAMPLE_SHA_A)?;

    assert!(!mark_update_available(&mut state, id, "1.0.0")?);
    assert!(mark_update_available(&mut state, id, "1.2.0")?);
    assert_eq!(
        state.install_states.get(id),
        Some(&InstallState::UpdateAvailable)
    );
    assert!(unpin_template(&mut state, id)?);
    assert!(!unpin_template(&mut state, id)?);
    Ok(())
}

#[test]
fn test_codec_round_trip_byte_identical() -> Result<(), MarketplaceError> {
    let mut state = MarketplaceState {
        catalog_revision: 42,
        ..MarketplaceState::default()
    };
    state
        .installed_versions
        .insert("tpl.a".to_string(), "1.3.2".to_string());
    state
        .installed_versions
        .insert("tpl.b".to_string(), "2.0.0".to_string());
    state.pinned_ids.insert("tpl.a".to_string());
    state
        .install_states
        .insert("tpl.a".to_string(), InstallState::Installed);
    state
        .install_states
        .insert("tpl.b".to_string(), InstallState::UpdateAvailable);
    state
        .last_verified_sha256
        .insert("tpl.a".to_string(), SAMPLE_SHA_A.to_string());

    let encoded_once = encode_marketplace_state(&state);
    let decoded = decode_marketplace_state(&encoded_once)?;
    assert_eq!(decoded, state);
    let encoded_twice = encode_marketplace_state(&decoded);
    assert_eq!(encoded_once, encoded_twice);
    assert_eq!(TEMPLATE_MARKETPLACE_EXT_KEY, "template_marketplace_v1");
    Ok(())
}

#[test]
fn test_codec_rejects_corrupted_or_invalid_payload() {
    assert!(matches!(
        decode_marketplace_state(""),
        Err(MarketplaceError::CodecFormat { .. })
    ));
    assert!(matches!(
        decode_marketplace_state("header=wrong_header\nrev=1"),
        Err(MarketplaceError::CodecFormat { .. })
    ));
    assert!(matches!(
        decode_marketplace_state("header=template_marketplace_v1\n"),
        Err(MarketplaceError::CodecFormat { .. })
    ));
    assert!(matches!(
        decode_marketplace_state("header=template_marketplace_v1\nrev=1\nst=tpl.a=unknown_state"),
        Err(MarketplaceError::CodecFormat { .. })
    ));
}

#[test]
fn test_catalog_index_upsert_lookup_and_remove() -> Result<(), MarketplaceError> {
    let mut index = CatalogIndex::new(7);
    let listing = sample_listing("tpl.idx.001", "idx-item", "索引管理模板");
    index.upsert(listing.clone())?;
    assert_eq!(index.len(), 1);
    assert!(!index.is_empty());
    assert_eq!(index.get("tpl.idx.001"), Some(&listing));
    assert_eq!(
        index.ids_in_category(TemplateCategory::MixingMastering),
        vec!["tpl.idx.001".to_string()]
    );
    assert_eq!(
        index.ids_with_tag("中文教学"),
        vec!["tpl.idx.001".to_string()]
    );

    let removed = index.remove("tpl.idx.001");
    assert_eq!(removed, Some(listing));
    assert!(index.is_empty());
    assert!(
        index
            .ids_in_category(TemplateCategory::MixingMastering)
            .is_empty()
    );
    assert!(index.ids_with_tag("中文教学").is_empty());
    assert_ne!(compute_local_checksum_u64(b"unbound-daw"), 0);
    Ok(())
}

#[test]
fn test_all_labels_and_errors_are_simplified_chinese() {
    assert!(TemplateLicenseTier::Free.label_zh().contains("免费"));
    assert!(TemplateLicenseTier::Educational.label_zh().contains("教育"));
    assert!(TemplateLicenseTier::Pro.label_zh().contains("专业"));
    assert!(TemplateLicenseTier::Studio.label_zh().contains("工作室"));
    assert!(
        TemplateCategory::ImmersiveSpatial
            .label_zh()
            .contains("空间")
    );
    assert!(InstallState::VerificationFailed.label_zh().contains("失败"));
    assert!(
        MarketplaceSortKey::DownloadsDesc
            .label_zh()
            .contains("下载")
    );

    let err_msg = MarketplaceError::TemplateNotFound {
        template_id: "tpl.missing".to_string(),
    }
    .to_string();
    assert!(err_msg.contains("未找到模板"));
}
