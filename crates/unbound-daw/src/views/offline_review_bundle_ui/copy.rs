#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfflineReviewCopyCatalog {
    pub title: &'static str,
    pub subtitle: &'static str,
    pub tab_all: &'static str,
    pub tab_open: &'static str,
    pub tab_acknowledged: &'static str,
    pub tab_resolved: &'static str,
    pub tab_rejected: &'static str,
    pub col_timecode: &'static str,
    pub col_stem: &'static str,
    pub col_author: &'static str,
    pub col_note: &'static str,
    pub col_status: &'static str,
    pub action_acknowledge: &'static str,
    pub action_resolve: &'static str,
    pub action_reject: &'static str,
    pub action_export_bundle: &'static str,
    pub empty_state: &'static str,
}

pub const UI_COPY_CATALOG: OfflineReviewCopyCatalog = OfflineReviewCopyCatalog {
    title: "离线审听批注包",
    subtitle: "跨设备审阅时间锚点批注与签名校验",
    tab_all: "全部",
    tab_open: "待处理",
    tab_acknowledged: "已确认",
    tab_resolved: "已解决",
    tab_rejected: "已驳回",
    col_timecode: "时间码",
    col_stem: "干声轨道",
    col_author: "批注人",
    col_note: "审听意见",
    col_status: "状态",
    action_acknowledge: "确认收到",
    action_resolve: "标记已解决",
    action_reject: "驳回批注",
    action_export_bundle: "导出批注包",
    empty_state: "当前筛选条件下暂无审听批注",
};

pub const COPY_STAT_OPEN: &str = "待处理";
pub const COPY_STAT_RESOLVED: &str = "已解决";
pub const COPY_STAT_TOTAL: &str = "总计";
pub const COPY_BTN_PREV_PAGE: &str = "上一页";
pub const COPY_BTN_NEXT_PAGE: &str = "下一页";
pub const COPY_NO_SELECTION: &str = "请选择一条批注查看详情并执行处理操作";
pub const COPY_DIGEST_PREFIX: &str = "摘要";
pub const COPY_REVISION_PREFIX: &str = "版本";
pub const COPY_BUNDLE_PREFIX: &str = "批注包";

#[must_use]
pub fn format_bundle_meta_zh(bundle_id: &str, revision: u64, digest_short: &str) -> String {
    format!(
        "{COPY_BUNDLE_PREFIX} {bundle_id} · {COPY_REVISION_PREFIX} {revision} · {COPY_DIGEST_PREFIX} {digest_short}"
    )
}

#[must_use]
pub fn format_summary_counts_zh(open_count: usize, resolved_count: usize, total: usize) -> String {
    format!(
        "{COPY_STAT_OPEN} {open_count} · {COPY_STAT_RESOLVED} {resolved_count} · {COPY_STAT_TOTAL} {total}"
    )
}

#[must_use]
pub fn format_page_indicator_zh(page_index: usize, page_count: usize) -> String {
    let current = page_index.saturating_add(1).min(page_count.max(1));
    format!("第 {current} / {} 页", page_count.max(1))
}

#[must_use]
pub fn all_catalog_entries() -> [&'static str; 17] {
    [
        UI_COPY_CATALOG.title,
        UI_COPY_CATALOG.subtitle,
        UI_COPY_CATALOG.tab_all,
        UI_COPY_CATALOG.tab_open,
        UI_COPY_CATALOG.tab_acknowledged,
        UI_COPY_CATALOG.tab_resolved,
        UI_COPY_CATALOG.tab_rejected,
        UI_COPY_CATALOG.col_timecode,
        UI_COPY_CATALOG.col_stem,
        UI_COPY_CATALOG.col_author,
        UI_COPY_CATALOG.col_note,
        UI_COPY_CATALOG.col_status,
        UI_COPY_CATALOG.action_acknowledge,
        UI_COPY_CATALOG.action_resolve,
        UI_COPY_CATALOG.action_reject,
        UI_COPY_CATALOG.action_export_bundle,
        UI_COPY_CATALOG.empty_state,
    ]
}
