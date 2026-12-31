use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use super::catalog::{TemplateCategory, TemplateLicenseTier, TemplateListing};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum MarketplaceSortKey {
    Relevance,
    RatingDesc,
    DownloadsDesc,
    TrackCountAsc,
    PriceAsc,
}

impl MarketplaceSortKey {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Relevance => "综合相关度",
            Self::RatingDesc => "评分从高到低",
            Self::DownloadsDesc => "下载量从高到低",
            Self::TrackCountAsc => "轨道数从少到多",
            Self::PriceAsc => "价格从低到高",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketplaceQuery {
    pub keyword: String,
    pub category: Option<TemplateCategory>,
    pub license: Option<TemplateLicenseTier>,
    pub max_price_cents: Option<u32>,
    pub min_tracks: Option<u16>,
    pub max_tracks: Option<u16>,
    pub tag_filter: BTreeSet<String>,
    pub sort_by: MarketplaceSortKey,
}

impl Default for MarketplaceQuery {
    fn default() -> Self {
        Self {
            keyword: String::new(),
            category: None,
            license: None,
            max_price_cents: None,
            min_tracks: None,
            max_tracks: None,
            tag_filter: BTreeSet::new(),
            sort_by: MarketplaceSortKey::Relevance,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketplaceFacetSummary {
    pub total_count: usize,
    pub by_category: BTreeMap<TemplateCategory, usize>,
    pub by_license: BTreeMap<TemplateLicenseTier, usize>,
}

fn relevance_score(listing: &TemplateListing, keyword_lower: &str) -> u32 {
    if keyword_lower.is_empty() {
        return 0;
    }
    let title_lower = listing.title.to_lowercase();
    let author_lower = listing.author.to_lowercase();
    let slug_lower = listing.slug.to_lowercase();
    let mut score = 0u32;
    if title_lower == keyword_lower {
        score += 100;
    } else if title_lower.contains(keyword_lower) {
        score += 50;
    }
    if slug_lower.contains(keyword_lower) {
        score += 30;
    }
    if author_lower.contains(keyword_lower) {
        score += 20;
    }
    for tag in &listing.tags {
        if tag.to_lowercase().contains(keyword_lower) {
            score += 10;
        }
    }
    score
}

fn matches_query(listing: &TemplateListing, query: &MarketplaceQuery, keyword_lower: &str) -> bool {
    if let Some(category) = query.category
        && listing.category != category
    {
        return false;
    }
    if let Some(license) = query.license
        && listing.license != license
    {
        return false;
    }
    if let Some(max_price) = query.max_price_cents
        && listing.price_cents_usd > max_price
    {
        return false;
    }
    if let Some(min_tracks) = query.min_tracks
        && listing.track_count < min_tracks
    {
        return false;
    }
    if let Some(max_tracks) = query.max_tracks
        && listing.track_count > max_tracks
    {
        return false;
    }
    if !query.tag_filter.is_empty() && !query.tag_filter.is_subset(&listing.tags) {
        return false;
    }
    if !keyword_lower.is_empty() && relevance_score(listing, keyword_lower) == 0 {
        return false;
    }
    true
}

#[must_use]
pub fn filter_and_sort<'a>(
    listings: &'a [TemplateListing],
    query: &MarketplaceQuery,
) -> Vec<&'a TemplateListing> {
    let keyword_lower = query.keyword.trim().to_lowercase();
    let mut matched: Vec<&'a TemplateListing> = listings
        .iter()
        .filter(|listing| matches_query(listing, query, &keyword_lower))
        .collect();

    matched.sort_by(|lhs, rhs| {
        let primary = match query.sort_by {
            MarketplaceSortKey::Relevance => {
                let lhs_score = relevance_score(lhs, &keyword_lower);
                let rhs_score = relevance_score(rhs, &keyword_lower);
                rhs_score
                    .cmp(&lhs_score)
                    .then_with(|| rhs.rating_milli.cmp(&lhs.rating_milli))
                    .then_with(|| rhs.download_count.cmp(&lhs.download_count))
            }
            MarketplaceSortKey::RatingDesc => rhs
                .rating_milli
                .cmp(&lhs.rating_milli)
                .then_with(|| rhs.download_count.cmp(&lhs.download_count)),
            MarketplaceSortKey::DownloadsDesc => rhs
                .download_count
                .cmp(&lhs.download_count)
                .then_with(|| rhs.rating_milli.cmp(&lhs.rating_milli)),
            MarketplaceSortKey::TrackCountAsc => lhs.track_count.cmp(&rhs.track_count),
            MarketplaceSortKey::PriceAsc => lhs.price_cents_usd.cmp(&rhs.price_cents_usd),
        };
        if primary == Ordering::Equal {
            lhs.id.cmp(&rhs.id)
        } else {
            primary
        }
    });

    matched
}

#[must_use]
pub fn summarize_facets(listings: &[&TemplateListing]) -> MarketplaceFacetSummary {
    let mut by_category = BTreeMap::new();
    let mut by_license = BTreeMap::new();
    for listing in listings {
        *by_category.entry(listing.category).or_insert(0) += 1;
        *by_license.entry(listing.license).or_insert(0) += 1;
    }
    MarketplaceFacetSummary {
        total_count: listings.len(),
        by_category,
        by_license,
    }
}
