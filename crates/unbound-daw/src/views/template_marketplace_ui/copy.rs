use crate::views::template_marketplace_ui::state::{
    MarketplaceCategory, MarketplaceInstallState, MarketplaceLicenseTier, MarketplaceNavSection,
    MarketplaceSortKey,
};

pub const COPY_MARKETPLACE_TITLE: &str = "工程模板市场";
pub const COPY_MARKETPLACE_SUBTITLE: &str = "离线索引校验与依赖分析";
pub const COPY_SEARCH_PLACEHOLDER: &str = "搜索模板、作者或标签";
pub const COPY_BTN_CLEAR_FILTERS: &str = "重置筛选";
pub const COPY_BTN_PREV_PAGE: &str = "上一页";
pub const COPY_BTN_NEXT_PAGE: &str = "下一页";
pub const COPY_BTN_INSTALL: &str = "加入安装";
pub const COPY_BTN_OPEN: &str = "新建工程";
pub const COPY_BTN_UPDATE: &str = "更新模板";
pub const COPY_BTN_RETRY: &str = "重试校验";
pub const COPY_BTN_UNINSTALL: &str = "卸载";
pub const COPY_BTN_CANCEL_QUEUE: &str = "取消排队";
pub const COPY_BTN_PIN: &str = "收藏";
pub const COPY_BTN_UNPIN: &str = "已收藏";
pub const COPY_BTN_CLOSE_DETAIL: &str = "收起";

pub const COPY_NAV_HEADER: &str = "视图导航";
pub const COPY_NAV_DISCOVER: &str = "发现模板";
pub const COPY_NAV_INSTALLED: &str = "已安装";
pub const COPY_NAV_PINNED: &str = "我的收藏";
pub const COPY_NAV_QUEUE: &str = "安装队列";
pub const COPY_CATEGORY_HEADER: &str = "模板分类";

pub const COPY_CAT_ALL: &str = "全部分类";
pub const COPY_CAT_POP_ELECTRONIC: &str = "流行与电子";
pub const COPY_CAT_ORCHESTRAL_FILM: &str = "管弦与配乐";
pub const COPY_CAT_ROCK_ACOUSTIC: &str = "摇滚与原声";
pub const COPY_CAT_PODCAST_BROADCAST: &str = "播客与广播";
pub const COPY_CAT_MIXING_MASTERING: &str = "混音与母带";
pub const COPY_CAT_IMMERSIVE_SPATIAL: &str = "全景与空间";

pub const COPY_LIC_FREE: &str = "免费版";
pub const COPY_LIC_EDUCATIONAL: &str = "教育版";
pub const COPY_LIC_PRO: &str = "专业版";
pub const COPY_LIC_STUDIO: &str = "工作室版";
pub const COPY_LIC_ALL: &str = "全部授权";

pub const COPY_SORT_RELEVANCE: &str = "综合排序";
pub const COPY_SORT_RATING_DESC: &str = "评分最高";
pub const COPY_SORT_DOWNLOADS_DESC: &str = "下载最多";
pub const COPY_SORT_TRACK_COUNT_ASC: &str = "轨数最少";
pub const COPY_SORT_PRICE_ASC: &str = "价格最低";

pub const COPY_STATE_AVAILABLE: &str = "可安装";
pub const COPY_STATE_QUEUED: &str = "排队中";
pub const COPY_STATE_DOWNLOADING: &str = "下载中";
pub const COPY_STATE_VERIFYING: &str = "校验中";
pub const COPY_STATE_INSTALLED: &str = "已安装";
pub const COPY_STATE_UPDATE_AVAILABLE: &str = "可更新";
pub const COPY_STATE_VERIFICATION_FAILED: &str = "校验失败";

pub const COPY_DETAIL_TITLE: &str = "模板详情";
pub const COPY_DETAIL_AUTHOR_PREFIX: &str = "作者";
pub const COPY_DETAIL_VERSION_PREFIX: &str = "版本";
pub const COPY_DETAIL_MIN_APP_PREFIX: &str = "最低主程序";
pub const COPY_DETAIL_DIGEST_HEADER: &str = "完整性摘要";
pub const COPY_DETAIL_DIGEST_OK: &str = "摘要校验通过";
pub const COPY_DETAIL_DIGEST_FAIL: &str = "摘要校验异常";
pub const COPY_DETAIL_DEPS_HEADER: &str = "依赖插件清单";
pub const COPY_DETAIL_DEPS_EMPTY: &str = "无额外依赖，开箱即用";
pub const COPY_DEP_REQUIRED: &str = "必需";
pub const COPY_DEP_OPTIONAL: &str = "可选";
pub const COPY_DEP_READY: &str = "已就绪";
pub const COPY_DEP_MISSING: &str = "缺失";
pub const COPY_DETAIL_EMPTY: &str = "请在左侧选择任意工程模板查看详情与依赖状态";
pub const COPY_GRID_EMPTY: &str = "没有匹配当前筛选条件的模板，请调整关键词或分类";
pub const COPY_QUEUE_STRIP_PREFIX: &str = "队列状态";
pub const COPY_QUEUE_EMPTY_SHORT: &str = "当前无等待安装任务";
pub const COPY_PRICE_FREE: &str = "免费";
pub const COPY_BADGE_VERIFIED: &str = "已校验";
pub const COPY_BADGE_PINNED: &str = "收藏";
pub const COPY_META_TRACK_UNIT: &str = "轨";
pub const COPY_META_BPM_UNIT: &str = "拍每分";

pub const COPY_ERR_INVALID_TRANSITION: &str = "非法的安装状态跃迁";
pub const COPY_ERR_UNKNOWN_TEMPLATE: &str = "未找到指定模板";
pub const COPY_ERR_MISSING_DEPENDENCY: &str = "存在缺失的必需依赖";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("marketplace.title", COPY_MARKETPLACE_TITLE),
    ("marketplace.subtitle", COPY_MARKETPLACE_SUBTITLE),
    ("marketplace.search_placeholder", COPY_SEARCH_PLACEHOLDER),
    ("marketplace.btn.clear_filters", COPY_BTN_CLEAR_FILTERS),
    ("marketplace.btn.prev_page", COPY_BTN_PREV_PAGE),
    ("marketplace.btn.next_page", COPY_BTN_NEXT_PAGE),
    ("marketplace.btn.install", COPY_BTN_INSTALL),
    ("marketplace.btn.open", COPY_BTN_OPEN),
    ("marketplace.btn.update", COPY_BTN_UPDATE),
    ("marketplace.btn.retry", COPY_BTN_RETRY),
    ("marketplace.btn.uninstall", COPY_BTN_UNINSTALL),
    ("marketplace.btn.cancel_queue", COPY_BTN_CANCEL_QUEUE),
    ("marketplace.btn.pin", COPY_BTN_PIN),
    ("marketplace.btn.unpin", COPY_BTN_UNPIN),
    ("marketplace.btn.close_detail", COPY_BTN_CLOSE_DETAIL),
    ("marketplace.nav.header", COPY_NAV_HEADER),
    ("marketplace.nav.discover", COPY_NAV_DISCOVER),
    ("marketplace.nav.installed", COPY_NAV_INSTALLED),
    ("marketplace.nav.pinned", COPY_NAV_PINNED),
    ("marketplace.nav.queue", COPY_NAV_QUEUE),
    ("marketplace.category.header", COPY_CATEGORY_HEADER),
    ("marketplace.category.all", COPY_CAT_ALL),
    (
        "marketplace.category.pop_electronic",
        COPY_CAT_POP_ELECTRONIC,
    ),
    (
        "marketplace.category.orchestral_film",
        COPY_CAT_ORCHESTRAL_FILM,
    ),
    ("marketplace.category.rock_acoustic", COPY_CAT_ROCK_ACOUSTIC),
    (
        "marketplace.category.podcast_broadcast",
        COPY_CAT_PODCAST_BROADCAST,
    ),
    (
        "marketplace.category.mixing_mastering",
        COPY_CAT_MIXING_MASTERING,
    ),
    (
        "marketplace.category.immersive_spatial",
        COPY_CAT_IMMERSIVE_SPATIAL,
    ),
    ("marketplace.license.all", COPY_LIC_ALL),
    ("marketplace.license.free", COPY_LIC_FREE),
    ("marketplace.license.educational", COPY_LIC_EDUCATIONAL),
    ("marketplace.license.pro", COPY_LIC_PRO),
    ("marketplace.license.studio", COPY_LIC_STUDIO),
    ("marketplace.sort.relevance", COPY_SORT_RELEVANCE),
    ("marketplace.sort.rating_desc", COPY_SORT_RATING_DESC),
    ("marketplace.sort.downloads_desc", COPY_SORT_DOWNLOADS_DESC),
    (
        "marketplace.sort.track_count_asc",
        COPY_SORT_TRACK_COUNT_ASC,
    ),
    ("marketplace.sort.price_asc", COPY_SORT_PRICE_ASC),
    ("marketplace.state.available", COPY_STATE_AVAILABLE),
    ("marketplace.state.queued", COPY_STATE_QUEUED),
    ("marketplace.state.downloading", COPY_STATE_DOWNLOADING),
    ("marketplace.state.verifying", COPY_STATE_VERIFYING),
    ("marketplace.state.installed", COPY_STATE_INSTALLED),
    (
        "marketplace.state.update_available",
        COPY_STATE_UPDATE_AVAILABLE,
    ),
    (
        "marketplace.state.verification_failed",
        COPY_STATE_VERIFICATION_FAILED,
    ),
    ("marketplace.detail.title", COPY_DETAIL_TITLE),
    (
        "marketplace.detail.author_prefix",
        COPY_DETAIL_AUTHOR_PREFIX,
    ),
    (
        "marketplace.detail.version_prefix",
        COPY_DETAIL_VERSION_PREFIX,
    ),
    (
        "marketplace.detail.min_app_prefix",
        COPY_DETAIL_MIN_APP_PREFIX,
    ),
    (
        "marketplace.detail.digest_header",
        COPY_DETAIL_DIGEST_HEADER,
    ),
    ("marketplace.detail.digest_ok", COPY_DETAIL_DIGEST_OK),
    ("marketplace.detail.digest_fail", COPY_DETAIL_DIGEST_FAIL),
    ("marketplace.detail.deps_header", COPY_DETAIL_DEPS_HEADER),
    ("marketplace.detail.deps_empty", COPY_DETAIL_DEPS_EMPTY),
    ("marketplace.dep.required", COPY_DEP_REQUIRED),
    ("marketplace.dep.optional", COPY_DEP_OPTIONAL),
    ("marketplace.dep.ready", COPY_DEP_READY),
    ("marketplace.dep.missing", COPY_DEP_MISSING),
    ("marketplace.detail.empty", COPY_DETAIL_EMPTY),
    ("marketplace.grid.empty", COPY_GRID_EMPTY),
    ("marketplace.queue.strip_prefix", COPY_QUEUE_STRIP_PREFIX),
    ("marketplace.queue.empty_short", COPY_QUEUE_EMPTY_SHORT),
    ("marketplace.price.free", COPY_PRICE_FREE),
    ("marketplace.badge.verified", COPY_BADGE_VERIFIED),
    ("marketplace.badge.pinned", COPY_BADGE_PINNED),
    ("marketplace.meta.track_unit", COPY_META_TRACK_UNIT),
    ("marketplace.meta.bpm_unit", COPY_META_BPM_UNIT),
    (
        "marketplace.err.invalid_transition",
        COPY_ERR_INVALID_TRANSITION,
    ),
    (
        "marketplace.err.unknown_template",
        COPY_ERR_UNKNOWN_TEMPLATE,
    ),
    (
        "marketplace.err.missing_dependency",
        COPY_ERR_MISSING_DEPENDENCY,
    ),
];

#[must_use]
pub const fn nav_section_label_zh(section: MarketplaceNavSection) -> &'static str {
    match section {
        MarketplaceNavSection::Discover => COPY_NAV_DISCOVER,
        MarketplaceNavSection::Installed => COPY_NAV_INSTALLED,
        MarketplaceNavSection::Pinned => COPY_NAV_PINNED,
        MarketplaceNavSection::Queue => COPY_NAV_QUEUE,
    }
}

#[must_use]
pub const fn category_label_zh(category: MarketplaceCategory) -> &'static str {
    match category {
        MarketplaceCategory::All => COPY_CAT_ALL,
        MarketplaceCategory::PopElectronic => COPY_CAT_POP_ELECTRONIC,
        MarketplaceCategory::OrchestralFilm => COPY_CAT_ORCHESTRAL_FILM,
        MarketplaceCategory::RockAcoustic => COPY_CAT_ROCK_ACOUSTIC,
        MarketplaceCategory::PodcastBroadcast => COPY_CAT_PODCAST_BROADCAST,
        MarketplaceCategory::MixingMastering => COPY_CAT_MIXING_MASTERING,
        MarketplaceCategory::ImmersiveSpatial => COPY_CAT_IMMERSIVE_SPATIAL,
    }
}

#[must_use]
pub const fn license_label_zh(license: MarketplaceLicenseTier) -> &'static str {
    match license {
        MarketplaceLicenseTier::Free => COPY_LIC_FREE,
        MarketplaceLicenseTier::Educational => COPY_LIC_EDUCATIONAL,
        MarketplaceLicenseTier::Pro => COPY_LIC_PRO,
        MarketplaceLicenseTier::Studio => COPY_LIC_STUDIO,
    }
}

#[must_use]
pub const fn sort_key_label_zh(sort_key: MarketplaceSortKey) -> &'static str {
    match sort_key {
        MarketplaceSortKey::Relevance => COPY_SORT_RELEVANCE,
        MarketplaceSortKey::RatingDesc => COPY_SORT_RATING_DESC,
        MarketplaceSortKey::DownloadsDesc => COPY_SORT_DOWNLOADS_DESC,
        MarketplaceSortKey::TrackCountAsc => COPY_SORT_TRACK_COUNT_ASC,
        MarketplaceSortKey::PriceAsc => COPY_SORT_PRICE_ASC,
    }
}

#[must_use]
pub const fn install_state_label_zh(state: MarketplaceInstallState) -> &'static str {
    match state {
        MarketplaceInstallState::Available => COPY_STATE_AVAILABLE,
        MarketplaceInstallState::Queued => COPY_STATE_QUEUED,
        MarketplaceInstallState::Downloading => COPY_STATE_DOWNLOADING,
        MarketplaceInstallState::Verifying => COPY_STATE_VERIFYING,
        MarketplaceInstallState::Installed => COPY_STATE_INSTALLED,
        MarketplaceInstallState::UpdateAvailable => COPY_STATE_UPDATE_AVAILABLE,
        MarketplaceInstallState::VerificationFailed => COPY_STATE_VERIFICATION_FAILED,
    }
}

#[must_use]
pub fn format_price_zh(price_cents_usd: u32) -> String {
    if price_cents_usd == 0 {
        return COPY_PRICE_FREE.to_owned();
    }
    let whole = price_cents_usd / 100;
    let frac = price_cents_usd % 100;
    format!("美元 {whole}.{frac:02}")
}

#[must_use]
pub fn format_rating_zh(rating_milli: u16) -> String {
    let clamped = rating_milli.min(5000);
    let whole = clamped / 1000;
    let tenth = (clamped % 1000) / 100;
    format!("评分 {whole}.{tenth}")
}

#[must_use]
pub fn format_download_count_zh(downloads: u64) -> String {
    if downloads >= 10_000 {
        let wan = downloads / 10_000;
        let tenth = (downloads % 10_000) / 1_000;
        format!("下载 {wan}.{tenth} 万")
    } else {
        format!("下载 {downloads}")
    }
}

#[must_use]
pub fn format_archive_size_zh(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        let mb = bytes / 1_048_576;
        format!("{mb} 兆字节")
    } else {
        let kb = (bytes / 1024).max(1);
        format!("{kb} 千字节")
    }
}

#[must_use]
pub fn format_page_indicator_zh(page_index: usize, total_pages: usize) -> String {
    let current = page_index.saturating_add(1).min(total_pages.max(1));
    let total = total_pages.max(1);
    format!("第 {current} / {total} 页")
}

#[must_use]
pub fn format_result_count_zh(count: usize) -> String {
    format!("共 {count} 个模板")
}
