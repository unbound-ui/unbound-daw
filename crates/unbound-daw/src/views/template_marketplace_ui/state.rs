use std::collections::{BTreeMap, BTreeSet};

use crate::views::studio_theme::ssot::DawThemeId;

pub const TEMPLATE_MARKETPLACE_MAX_PRIMITIVES: usize = 1150;
pub const MARKETPLACE_GRID_COLUMNS: usize = 3;
pub const MARKETPLACE_GRID_MAX_VISIBLE_CARDS: usize = 9;
pub const MARKETPLACE_DETAIL_MAX_DEP_ROWS: usize = 6;
pub const MARKETPLACE_QUEUE_MAX_VISIBLE_ROWS: usize = 4;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd)]
pub enum MarketplaceNavSection {
    #[default]
    Discover,
    Installed,
    Pinned,
    Queue,
}

impl MarketplaceNavSection {
    pub const ALL: [Self; 4] = [Self::Discover, Self::Installed, Self::Pinned, Self::Queue];
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd)]
pub enum MarketplaceCategory {
    #[default]
    All,
    PopElectronic,
    OrchestralFilm,
    RockAcoustic,
    PodcastBroadcast,
    MixingMastering,
    ImmersiveSpatial,
}

impl MarketplaceCategory {
    pub const ALL: [Self; 7] = [
        Self::All,
        Self::PopElectronic,
        Self::OrchestralFilm,
        Self::RockAcoustic,
        Self::PodcastBroadcast,
        Self::MixingMastering,
        Self::ImmersiveSpatial,
    ];
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum MarketplaceLicenseTier {
    Free,
    Educational,
    Pro,
    Studio,
}

impl MarketplaceLicenseTier {
    pub const ALL: [Self; 4] = [Self::Free, Self::Educational, Self::Pro, Self::Studio];
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd)]
pub enum MarketplaceSortKey {
    #[default]
    Relevance,
    RatingDesc,
    DownloadsDesc,
    TrackCountAsc,
    PriceAsc,
}

impl MarketplaceSortKey {
    pub const ALL: [Self; 5] = [
        Self::Relevance,
        Self::RatingDesc,
        Self::DownloadsDesc,
        Self::TrackCountAsc,
        Self::PriceAsc,
    ];
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd)]
pub enum MarketplaceInstallState {
    #[default]
    Available,
    Queued,
    Downloading,
    Verifying,
    Installed,
    UpdateAvailable,
    VerificationFailed,
}

impl MarketplaceInstallState {
    #[must_use]
    pub const fn can_transition_to(self, next: Self) -> bool {
        if matches!(
            (self, next),
            (Self::Available, Self::Queued)
                | (Self::UpdateAvailable, Self::Queued)
                | (Self::VerificationFailed, Self::Queued)
                | (Self::Queued, Self::Downloading)
                | (Self::Queued, Self::Available)
                | (Self::Downloading, Self::Verifying)
                | (Self::Downloading, Self::VerificationFailed)
                | (Self::Verifying, Self::Installed)
                | (Self::Verifying, Self::VerificationFailed)
                | (Self::Installed, Self::UpdateAvailable)
                | (Self::Installed, Self::Available)
        ) {
            return true;
        }
        false
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MarketplaceError {
    UnknownTemplate,
    InvalidTransition {
        from: MarketplaceInstallState,
        to: MarketplaceInstallState,
    },
    MissingRequiredDependency,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketplaceDependencyVm {
    pub id: String,
    pub display_name: String,
    pub min_version: String,
    pub required: bool,
    pub satisfied: bool,
    pub installed_version: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketplaceListingVm {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub author: String,
    pub category: MarketplaceCategory,
    pub license: MarketplaceLicenseTier,
    pub price_cents_usd: u32,
    pub track_count: u16,
    pub bpm: u16,
    pub min_app_version: String,
    pub package_version: String,
    pub archive_bytes: u64,
    pub sha256_hex: String,
    pub sha256_verified: bool,
    pub tags: BTreeSet<String>,
    pub dependencies: Vec<MarketplaceDependencyVm>,
    pub rating_milli: u16,
    pub download_count: u64,
    pub summary: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MarketplaceQueryVm {
    pub keyword: String,
    pub nav_section: MarketplaceNavSection,
    pub category: MarketplaceCategory,
    pub license: Option<MarketplaceLicenseTier>,
    pub sort_by: MarketplaceSortKey,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MarketplaceAction {
    SelectNav(MarketplaceNavSection),
    SelectCategory(MarketplaceCategory),
    SelectLicense(Option<MarketplaceLicenseTier>),
    SelectSort(MarketplaceSortKey),
    SetKeyword(String),
    ClearFilters,
    SelectListing(String),
    TogglePin(String),
    PrevPage,
    NextPage,
    RequestInstall(String),
    CancelQueued(String),
    RetryVerification(String),
    Uninstall(String),
    OpenTemplate(String),
    CloseDetail,
    SwitchTheme(DawThemeId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TemplateMarketplaceState {
    pub theme_id: DawThemeId,
    pub listings: Vec<MarketplaceListingVm>,
    pub query: MarketplaceQueryVm,
    pub selected_id: Option<String>,
    pub page_index: usize,
    pub detail_open: bool,
    pub installed_versions: BTreeMap<String, String>,
    pub install_states: BTreeMap<String, MarketplaceInstallState>,
    pub pinned_ids: BTreeSet<String>,
    pub install_queue: Vec<String>,
    pub last_opened_id: Option<String>,
    pub last_error: Option<MarketplaceError>,
}

impl TemplateMarketplaceState {
    #[must_use]
    pub fn new(theme_id: DawThemeId) -> Self {
        let listings = build_factory_marketplace_listings();
        let selected_id = listings.first().map(|item| item.id.clone());
        let mut installed_versions = BTreeMap::new();
        let mut install_states = BTreeMap::new();
        let mut pinned_ids = BTreeSet::new();
        let mut install_queue = Vec::new();

        for item in &listings {
            let state = match item.id.as_str() {
                "tpl-pop-synthwave" => {
                    installed_versions.insert(item.id.clone(), item.package_version.clone());
                    MarketplaceInstallState::Installed
                }
                "tpl-podcast-duo" => {
                    installed_versions.insert(item.id.clone(), "1.0.0".to_owned());
                    MarketplaceInstallState::UpdateAvailable
                }
                "tpl-orch-chamber" => {
                    install_queue.push(item.id.clone());
                    MarketplaceInstallState::Queued
                }
                "tpl-spatial-atmos" => MarketplaceInstallState::VerificationFailed,
                _ => MarketplaceInstallState::Available,
            };
            install_states.insert(item.id.clone(), state);
        }

        pinned_ids.insert("tpl-pop-synthwave".to_owned());
        pinned_ids.insert("tpl-master-loudness".to_owned());

        Self {
            theme_id,
            listings,
            query: MarketplaceQueryVm::default(),
            selected_id,
            page_index: 0,
            detail_open: true,
            installed_versions,
            install_states,
            pinned_ids,
            install_queue,
            last_opened_id: None,
            last_error: None,
        }
    }

    #[must_use]
    pub fn install_state_of(&self, id: &str) -> MarketplaceInstallState {
        self.install_states
            .get(id)
            .copied()
            .unwrap_or(MarketplaceInstallState::Available)
    }

    #[must_use]
    pub fn is_pinned(&self, id: &str) -> bool {
        self.pinned_ids.contains(id)
    }

    #[must_use]
    pub fn installed_count(&self) -> usize {
        self.install_states
            .values()
            .filter(|state| {
                matches!(
                    state,
                    MarketplaceInstallState::Installed | MarketplaceInstallState::UpdateAvailable
                )
            })
            .count()
    }

    #[must_use]
    pub fn pinned_count(&self) -> usize {
        self.pinned_ids.len()
    }

    #[must_use]
    pub fn queue_count(&self) -> usize {
        self.install_queue.len()
    }

    #[must_use]
    pub fn filtered_listings(&self) -> Vec<&MarketplaceListingVm> {
        let needle = self.query.keyword.trim().to_ascii_lowercase();
        let mut results: Vec<&MarketplaceListingVm> = self
            .listings
            .iter()
            .filter(|item| {
                let state = self.install_state_of(&item.id);
                let nav_match = match self.query.nav_section {
                    MarketplaceNavSection::Discover => true,
                    MarketplaceNavSection::Installed => matches!(
                        state,
                        MarketplaceInstallState::Installed
                            | MarketplaceInstallState::UpdateAvailable
                    ),
                    MarketplaceNavSection::Pinned => self.pinned_ids.contains(&item.id),
                    MarketplaceNavSection::Queue => matches!(
                        state,
                        MarketplaceInstallState::Queued
                            | MarketplaceInstallState::Downloading
                            | MarketplaceInstallState::Verifying
                            | MarketplaceInstallState::VerificationFailed
                    ),
                };
                if !nav_match {
                    return false;
                }
                if self.query.category != MarketplaceCategory::All
                    && item.category != self.query.category
                {
                    return false;
                }
                if let Some(license) = self.query.license
                    && item.license != license
                {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                item.title.to_ascii_lowercase().contains(&needle)
                    || item.author.to_ascii_lowercase().contains(&needle)
                    || item.slug.to_ascii_lowercase().contains(&needle)
                    || item
                        .tags
                        .iter()
                        .any(|tag| tag.to_ascii_lowercase().contains(&needle))
            })
            .collect();

        results.sort_by(|a, b| match self.query.sort_by {
            MarketplaceSortKey::Relevance => {
                let score_a = self.relevance_score(a);
                let score_b = self.relevance_score(b);
                score_b.cmp(&score_a).then_with(|| a.id.cmp(&b.id))
            }
            MarketplaceSortKey::RatingDesc => b
                .rating_milli
                .cmp(&a.rating_milli)
                .then_with(|| a.id.cmp(&b.id)),
            MarketplaceSortKey::DownloadsDesc => b
                .download_count
                .cmp(&a.download_count)
                .then_with(|| a.id.cmp(&b.id)),
            MarketplaceSortKey::TrackCountAsc => a
                .track_count
                .cmp(&b.track_count)
                .then_with(|| a.id.cmp(&b.id)),
            MarketplaceSortKey::PriceAsc => a
                .price_cents_usd
                .cmp(&b.price_cents_usd)
                .then_with(|| a.id.cmp(&b.id)),
        });

        results
    }

    fn relevance_score(&self, item: &MarketplaceListingVm) -> u64 {
        let pinned_bonus = if self.pinned_ids.contains(&item.id) {
            500_000
        } else {
            0
        };
        let verified_bonus = if item.sha256_verified { 50_000 } else { 0 };
        pinned_bonus + verified_bonus + u64::from(item.rating_milli) * 10 + item.download_count / 10
    }

    #[must_use]
    pub fn total_pages(&self) -> usize {
        let count = self.filtered_listings().len();
        if count == 0 {
            1
        } else {
            count.div_ceil(MARKETPLACE_GRID_MAX_VISIBLE_CARDS)
        }
    }

    #[must_use]
    pub fn visible_page_listings(&self) -> Vec<&MarketplaceListingVm> {
        let filtered = self.filtered_listings();
        let total_pages = if filtered.is_empty() {
            1
        } else {
            filtered.len().div_ceil(MARKETPLACE_GRID_MAX_VISIBLE_CARDS)
        };
        let clamped_page = self.page_index.min(total_pages.saturating_sub(1));
        let start = clamped_page * MARKETPLACE_GRID_MAX_VISIBLE_CARDS;
        let end = (start + MARKETPLACE_GRID_MAX_VISIBLE_CARDS).min(filtered.len());
        if start >= filtered.len() {
            Vec::new()
        } else {
            filtered[start..end].to_vec()
        }
    }

    #[must_use]
    pub fn selected_listing(&self) -> Option<&MarketplaceListingVm> {
        let selected_id = self.selected_id.as_deref()?;
        self.listings.iter().find(|item| item.id == selected_id)
    }

    #[must_use]
    pub fn missing_required_dependencies(listing: &MarketplaceListingVm) -> usize {
        listing
            .dependencies
            .iter()
            .filter(|dep| dep.required && !dep.satisfied)
            .count()
    }

    pub fn transition_install_state(
        &mut self,
        id: &str,
        next: MarketplaceInstallState,
    ) -> Result<(), MarketplaceError> {
        if !self.listings.iter().any(|item| item.id == id) {
            return Err(MarketplaceError::UnknownTemplate);
        }
        let current = self.install_state_of(id);
        if !current.can_transition_to(next) {
            return Err(MarketplaceError::InvalidTransition {
                from: current,
                to: next,
            });
        }
        self.install_states.insert(id.to_owned(), next);
        match next {
            MarketplaceInstallState::Queued => {
                if !self.install_queue.iter().any(|entry| entry == id) {
                    self.install_queue.push(id.to_owned());
                }
            }
            MarketplaceInstallState::Installed => {
                self.install_queue.retain(|entry| entry != id);
                if let Some(listing) = self.listings.iter().find(|item| item.id == id) {
                    self.installed_versions
                        .insert(id.to_owned(), listing.package_version.clone());
                }
            }
            MarketplaceInstallState::Available => {
                self.install_queue.retain(|entry| entry != id);
                self.installed_versions.remove(id);
            }
            MarketplaceInstallState::VerificationFailed => {
                self.install_queue.retain(|entry| entry != id);
            }
            MarketplaceInstallState::Downloading
            | MarketplaceInstallState::Verifying
            | MarketplaceInstallState::UpdateAvailable => {}
        }
        Ok(())
    }

    pub fn apply_action(&mut self, action: MarketplaceAction) -> bool {
        self.last_error = None;
        match action {
            MarketplaceAction::SelectNav(nav) => {
                self.query.nav_section = nav;
                self.page_index = 0;
                true
            }
            MarketplaceAction::SelectCategory(cat) => {
                self.query.category = cat;
                self.page_index = 0;
                true
            }
            MarketplaceAction::SelectLicense(license) => {
                self.query.license = license;
                self.page_index = 0;
                true
            }
            MarketplaceAction::SelectSort(sort) => {
                self.query.sort_by = sort;
                self.page_index = 0;
                true
            }
            MarketplaceAction::SetKeyword(keyword) => {
                self.query.keyword = keyword;
                self.page_index = 0;
                true
            }
            MarketplaceAction::ClearFilters => {
                self.query = MarketplaceQueryVm::default();
                self.page_index = 0;
                true
            }
            MarketplaceAction::SelectListing(id) => {
                if self.listings.iter().any(|item| item.id == id) {
                    self.selected_id = Some(id);
                    self.detail_open = true;
                    true
                } else {
                    self.last_error = Some(MarketplaceError::UnknownTemplate);
                    false
                }
            }
            MarketplaceAction::TogglePin(id) => {
                if !self.listings.iter().any(|item| item.id == id) {
                    self.last_error = Some(MarketplaceError::UnknownTemplate);
                    return false;
                }
                if !self.pinned_ids.remove(&id) {
                    self.pinned_ids.insert(id);
                }
                true
            }
            MarketplaceAction::PrevPage => {
                if self.page_index > 0 {
                    self.page_index -= 1;
                    true
                } else {
                    false
                }
            }
            MarketplaceAction::NextPage => {
                let total = self.total_pages();
                if self.page_index + 1 < total {
                    self.page_index += 1;
                    true
                } else {
                    false
                }
            }
            MarketplaceAction::RequestInstall(id) => {
                let Some(listing) = self.listings.iter().find(|item| item.id == id) else {
                    self.last_error = Some(MarketplaceError::UnknownTemplate);
                    return false;
                };
                if Self::missing_required_dependencies(listing) > 0 {
                    self.last_error = Some(MarketplaceError::MissingRequiredDependency);
                    return false;
                }
                if let Err(err) =
                    self.transition_install_state(&id, MarketplaceInstallState::Queued)
                {
                    self.last_error = Some(err);
                    false
                } else {
                    true
                }
            }
            MarketplaceAction::CancelQueued(id) => {
                if let Err(err) =
                    self.transition_install_state(&id, MarketplaceInstallState::Available)
                {
                    self.last_error = Some(err);
                    false
                } else {
                    true
                }
            }
            MarketplaceAction::RetryVerification(id) => {
                if let Err(err) =
                    self.transition_install_state(&id, MarketplaceInstallState::Queued)
                {
                    self.last_error = Some(err);
                    false
                } else {
                    true
                }
            }
            MarketplaceAction::Uninstall(id) => {
                if let Err(err) =
                    self.transition_install_state(&id, MarketplaceInstallState::Available)
                {
                    self.last_error = Some(err);
                    false
                } else {
                    true
                }
            }
            MarketplaceAction::OpenTemplate(id) => {
                if matches!(
                    self.install_state_of(&id),
                    MarketplaceInstallState::Installed | MarketplaceInstallState::UpdateAvailable
                ) {
                    self.last_opened_id = Some(id);
                    true
                } else {
                    false
                }
            }
            MarketplaceAction::CloseDetail => {
                if self.detail_open {
                    self.detail_open = false;
                    true
                } else {
                    false
                }
            }
            MarketplaceAction::SwitchTheme(theme_id) => {
                self.theme_id = theme_id;
                true
            }
        }
    }
}

#[must_use]
pub fn is_valid_sha256_hex(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn tag_set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

fn dep(
    id: &str,
    display_name: &str,
    min_version: &str,
    required: bool,
    satisfied: bool,
    installed_version: Option<&str>,
) -> MarketplaceDependencyVm {
    MarketplaceDependencyVm {
        id: id.to_owned(),
        display_name: display_name.to_owned(),
        min_version: min_version.to_owned(),
        required,
        satisfied,
        installed_version: installed_version.map(str::to_owned),
    }
}

#[must_use]
pub fn build_factory_marketplace_listings() -> Vec<MarketplaceListingVm> {
    vec![
        MarketplaceListingVm {
            id: "tpl-pop-synthwave".to_owned(),
            slug: "pop-synthwave-kit".to_owned(),
            title: "复古合成流行母带模板".to_owned(),
            author: "星河声学工坊".to_owned(),
            category: MarketplaceCategory::PopElectronic,
            license: MarketplaceLicenseTier::Free,
            price_cents_usd: 0,
            track_count: 16,
            bpm: 118,
            min_app_version: "1.0.0".to_owned(),
            package_version: "1.2.0".to_owned(),
            archive_bytes: 18_874_368,
            sha256_hex: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
                .to_owned(),
            sha256_verified: true,
            tags: tag_set(&["synthwave", "pop", "电子"]),
            dependencies: vec![
                dep(
                    "fx-analog-eq",
                    "模拟均衡器",
                    "1.1.0",
                    true,
                    true,
                    Some("1.3.0"),
                ),
                dep(
                    "fx-tape-sat",
                    "磁带饱和器",
                    "1.0.0",
                    false,
                    true,
                    Some("1.0.2"),
                ),
            ],
            rating_milli: 4820,
            download_count: 28_400,
            summary: "预置鼓组总线、侧链压限与复古合成主奏路由".to_owned(),
        },
        MarketplaceListingVm {
            id: "tpl-orch-chamber".to_owned(),
            slug: "orchestral-chamber-hall".to_owned(),
            title: "室内乐管弦厅堂编配".to_owned(),
            author: "云端爱乐实验室".to_owned(),
            category: MarketplaceCategory::OrchestralFilm,
            license: MarketplaceLicenseTier::Studio,
            price_cents_usd: 4900,
            track_count: 48,
            bpm: 84,
            min_app_version: "1.2.0".to_owned(),
            package_version: "2.0.1".to_owned(),
            archive_bytes: 67_108_864,
            sha256_hex: "1111111111111111222222222222222233333333333333334444444444444444"
                .to_owned(),
            sha256_verified: true,
            tags: tag_set(&["orchestral", "film", "配乐"]),
            dependencies: vec![
                dep(
                    "inst-strings",
                    "弦乐群音源",
                    "2.0.0",
                    true,
                    true,
                    Some("2.1.0"),
                ),
                dep(
                    "fx-conv-hall",
                    "卷积厅堂混响",
                    "1.4.0",
                    true,
                    true,
                    Some("1.4.2"),
                ),
            ],
            rating_milli: 4910,
            download_count: 14_200,
            summary: "四组弦乐声部与早期反射舞台摆位预设".to_owned(),
        },
        MarketplaceListingVm {
            id: "tpl-rock-live".to_owned(),
            slug: "rock-band-live-room".to_owned(),
            title: "摇滚乐队实录排练室".to_owned(),
            author: "原声动力".to_owned(),
            category: MarketplaceCategory::RockAcoustic,
            license: MarketplaceLicenseTier::Pro,
            price_cents_usd: 1900,
            track_count: 24,
            bpm: 132,
            min_app_version: "1.0.0".to_owned(),
            package_version: "1.1.0".to_owned(),
            archive_bytes: 25_165_824,
            sha256_hex: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaabbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
                .to_owned(),
            sha256_verified: true,
            tags: tag_set(&["rock", "drum", "原声"]),
            dependencies: vec![dep(
                "fx-drum-bus",
                "鼓组并行压缩",
                "1.0.0",
                true,
                true,
                Some("1.2.0"),
            )],
            rating_milli: 4650,
            download_count: 11_900,
            summary: "双吉他音箱模拟、贝斯直录与真实鼓房总线".to_owned(),
        },
        MarketplaceListingVm {
            id: "tpl-podcast-duo".to_owned(),
            slug: "podcast-duo-broadcast".to_owned(),
            title: "双人对谈播客制作包".to_owned(),
            author: "声波电台".to_owned(),
            category: MarketplaceCategory::PodcastBroadcast,
            license: MarketplaceLicenseTier::Free,
            price_cents_usd: 0,
            track_count: 8,
            bpm: 100,
            min_app_version: "1.0.0".to_owned(),
            package_version: "1.3.0".to_owned(),
            archive_bytes: 8_388_608,
            sha256_hex: "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"
                .to_owned(),
            sha256_verified: true,
            tags: tag_set(&["podcast", "voice", "播客"]),
            dependencies: vec![dep(
                "fx-deesser",
                "智能齿音消除",
                "1.0.0",
                true,
                true,
                Some("1.1.0"),
            )],
            rating_milli: 4780,
            download_count: 42_600,
            summary: "人声降噪、自动闪避垫乐与响度达标输出".to_owned(),
        },
        MarketplaceListingVm {
            id: "tpl-master-loudness".to_owned(),
            slug: "streaming-master-chain".to_owned(),
            title: "流媒体母带交付链路".to_owned(),
            author: "精工母带社".to_owned(),
            category: MarketplaceCategory::MixingMastering,
            license: MarketplaceLicenseTier::Pro,
            price_cents_usd: 2900,
            track_count: 10,
            bpm: 120,
            min_app_version: "1.1.0".to_owned(),
            package_version: "1.4.2".to_owned(),
            archive_bytes: 12_582_912,
            sha256_hex: "2222222222222222333333333333333344444444444444445555555555555555"
                .to_owned(),
            sha256_verified: true,
            tags: tag_set(&["mastering", "lufs", "母带"]),
            dependencies: vec![
                dep(
                    "fx-lin-eq",
                    "线性相位均衡",
                    "1.2.0",
                    true,
                    true,
                    Some("1.2.1"),
                ),
                dep(
                    "fx-tp-limiter",
                    "真峰值限制器",
                    "1.5.0",
                    true,
                    true,
                    Some("1.5.4"),
                ),
            ],
            rating_milli: 4950,
            download_count: 19_800,
            summary: "多平台响度对比与参考曲目快速切换".to_owned(),
        },
        MarketplaceListingVm {
            id: "tpl-spatial-atmos".to_owned(),
            slug: "immersive-spatial-bed".to_owned(),
            title: "全景声空间混音床".to_owned(),
            author: "声景矩阵".to_owned(),
            category: MarketplaceCategory::ImmersiveSpatial,
            license: MarketplaceLicenseTier::Studio,
            price_cents_usd: 5900,
            track_count: 64,
            bpm: 96,
            min_app_version: "1.3.0".to_owned(),
            package_version: "1.0.0".to_owned(),
            archive_bytes: 83_886_080,
            sha256_hex: "9999999999999999888888888888888877777777777777776666666666666666"
                .to_owned(),
            sha256_verified: false,
            tags: tag_set(&["spatial", "atmos", "空间"]),
            dependencies: vec![
                dep(
                    "fx-binaural-pan",
                    "双耳空间声像",
                    "2.0.0",
                    true,
                    false,
                    None,
                ),
                dep(
                    "fx-room-ir",
                    "球面脉冲混响",
                    "1.0.0",
                    false,
                    true,
                    Some("1.0.0"),
                ),
            ],
            rating_milli: 4520,
            download_count: 5_300,
            summary: "立体声床与动态对象轨分层空间渲染".to_owned(),
        },
        MarketplaceListingVm {
            id: "tpl-edu-chord".to_owned(),
            slug: "edu-harmony-starter".to_owned(),
            title: "课堂和声入门示范工程".to_owned(),
            author: "开源音乐教研组".to_owned(),
            category: MarketplaceCategory::PopElectronic,
            license: MarketplaceLicenseTier::Educational,
            price_cents_usd: 0,
            track_count: 6,
            bpm: 92,
            min_app_version: "1.0.0".to_owned(),
            package_version: "1.0.3".to_owned(),
            archive_bytes: 6_291_456,
            sha256_hex: "3333333333333333444444444444444455555555555555556666666666666666"
                .to_owned(),
            sha256_verified: true,
            tags: tag_set(&["education", "chord", "教学"]),
            dependencies: Vec::new(),
            rating_milli: 4700,
            download_count: 16_500,
            summary: "零依赖课堂演示工程，含基础和弦进行轨道".to_owned(),
        },
        MarketplaceListingVm {
            id: "tpl-acoustic-folk".to_owned(),
            slug: "acoustic-folk-session".to_owned(),
            title: "木吉他民谣弹唱工程".to_owned(),
            author: "南山录音棚".to_owned(),
            category: MarketplaceCategory::RockAcoustic,
            license: MarketplaceLicenseTier::Free,
            price_cents_usd: 0,
            track_count: 12,
            bpm: 78,
            min_app_version: "1.0.0".to_owned(),
            package_version: "1.1.2".to_owned(),
            archive_bytes: 14_680_064,
            sha256_hex: "4444444444444444555555555555555566666666666666667777777777777777"
                .to_owned(),
            sha256_verified: true,
            tags: tag_set(&["acoustic", "guitar", "民谣"]),
            dependencies: vec![dep(
                "fx-plate-reverb",
                "板式混响",
                "1.0.0",
                false,
                true,
                Some("1.1.0"),
            )],
            rating_milli: 4610,
            download_count: 9_800,
            summary: "双麦立体声木吉他与温暖人声混响发送".to_owned(),
        },
        MarketplaceListingVm {
            id: "tpl-film-trailer".to_owned(),
            slug: "cinematic-trailer-pack".to_owned(),
            title: "影视预告片打击乐引擎".to_owned(),
            author: "光影配乐工坊".to_owned(),
            category: MarketplaceCategory::OrchestralFilm,
            license: MarketplaceLicenseTier::Pro,
            price_cents_usd: 3900,
            track_count: 36,
            bpm: 110,
            min_app_version: "1.1.0".to_owned(),
            package_version: "1.0.8".to_owned(),
            archive_bytes: 52_428_800,
            sha256_hex: "5555555555555555666666666666666677777777777777778888888888888888"
                .to_owned(),
            sha256_verified: true,
            tags: tag_set(&["trailer", "cinematic", "预告片"]),
            dependencies: vec![dep(
                "fx-sub-enhancer",
                "低频冲击增强",
                "1.0.0",
                true,
                true,
                Some("1.0.5"),
            )],
            rating_milli: 4840,
            download_count: 13_400,
            summary: "三段式情绪推进结构与低频冲击总线".to_owned(),
        },
        MarketplaceListingVm {
            id: "tpl-radio-drama".to_owned(),
            slug: "broadcast-drama-suite".to_owned(),
            title: "广播剧对白拟音矩阵".to_owned(),
            author: "声波电台".to_owned(),
            category: MarketplaceCategory::PodcastBroadcast,
            license: MarketplaceLicenseTier::Educational,
            price_cents_usd: 900,
            track_count: 20,
            bpm: 100,
            min_app_version: "1.0.0".to_owned(),
            package_version: "1.0.4".to_owned(),
            archive_bytes: 20_971_520,
            sha256_hex: "6666666666666666777777777777777788888888888888889999999999999999"
                .to_owned(),
            sha256_verified: true,
            tags: tag_set(&["radio", "foley", "拟音"]),
            dependencies: vec![dep(
                "fx-gate",
                "多段噪声门",
                "1.0.0",
                true,
                true,
                Some("1.0.1"),
            )],
            rating_milli: 4490,
            download_count: 4_100,
            summary: "多角色对白分组与环境底噪自动过渡".to_owned(),
        },
        MarketplaceListingVm {
            id: "tpl-mix-vocal".to_owned(),
            slug: "modern-vocal-mix-bus".to_owned(),
            title: "现代流行人声混音总线".to_owned(),
            author: "精工母带社".to_owned(),
            category: MarketplaceCategory::MixingMastering,
            license: MarketplaceLicenseTier::Free,
            price_cents_usd: 0,
            track_count: 14,
            bpm: 108,
            min_app_version: "1.0.0".to_owned(),
            package_version: "1.5.0".to_owned(),
            archive_bytes: 9_437_184,
            sha256_hex: "777777777777777788888888888888889999999999999999aaaaaaaaaaaaaaaa"
                .to_owned(),
            sha256_verified: true,
            tags: tag_set(&["vocal", "mix", "人声"]),
            dependencies: vec![dep(
                "fx-opt-comp",
                "光电压缩器",
                "1.0.0",
                true,
                true,
                Some("1.2.0"),
            )],
            rating_milli: 4880,
            download_count: 35_100,
            summary: "主唱与和声分层发送，自带并行压缩链路".to_owned(),
        },
        MarketplaceListingVm {
            id: "tpl-edm-drop".to_owned(),
            slug: "edm-festival-drop".to_owned(),
            title: "电子音乐节脉冲编曲".to_owned(),
            author: "星河声学工坊".to_owned(),
            category: MarketplaceCategory::PopElectronic,
            license: MarketplaceLicenseTier::Pro,
            price_cents_usd: 2400,
            track_count: 32,
            bpm: 128,
            min_app_version: "1.1.0".to_owned(),
            package_version: "1.0.6".to_owned(),
            archive_bytes: 31_457_280,
            sha256_hex: "88888888888888889999999999999999aaaaaaaaaaaaaaaabbbbbbbbbbbbbbbb"
                .to_owned(),
            sha256_verified: true,
            tags: tag_set(&["edm", "club", "电子"]),
            dependencies: vec![dep(
                "fx-sidechain",
                "侧链律动器",
                "1.1.0",
                true,
                true,
                Some("1.1.2"),
            )],
            rating_milli: 4720,
            download_count: 21_700,
            summary: "高能量副歌铺底、扫频自动化与低频单声道锁定".to_owned(),
        },
    ]
}
