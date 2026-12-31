#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionLanesCopyCatalog {
    pub panel_title: &'static str,
    pub active_badge: &'static str,
    pub pinned_badge: &'static str,
    pub clone_button: &'static str,
    pub switch_button: &'static str,
    pub promote_button: &'static str,
    pub diff_added: &'static str,
    pub diff_removed: &'static str,
    pub diff_modified: &'static str,
    pub empty_hint: &'static str,
}

pub const UI_COPY_CATALOG: VersionLanesCopyCatalog = VersionLanesCopyCatalog {
    panel_title: "播放列表多版本",
    active_badge: "当前",
    pinned_badge: "已固定",
    clone_button: "复制版本",
    switch_button: "切换",
    promote_button: "提升区间",
    diff_added: "新增",
    diff_removed: "移除",
    diff_modified: "已变更",
    empty_hint: "暂无历史版本，可点击复制版本创建备份",
};

pub const COPY_PIN_ACTION: &str = "固定";
pub const COPY_UNPIN_ACTION: &str = "取消固定";
pub const COPY_CLONED_SUFFIX: &str = "副本";
pub const COPY_NO_DIFF: &str = "无差异";
pub const COPY_TOTAL_VERSIONS_LEAD: &str = "共";
pub const COPY_TOTAL_VERSIONS_TAIL: &str = "个版本";
pub const COPY_FOOTER_HINT: &str = "点击行选择版本，支持固定保护、一键切换与区间提升";

#[must_use]
pub const fn ui_copy_entries() -> [&'static str; 10] {
    [
        UI_COPY_CATALOG.panel_title,
        UI_COPY_CATALOG.active_badge,
        UI_COPY_CATALOG.pinned_badge,
        UI_COPY_CATALOG.clone_button,
        UI_COPY_CATALOG.switch_button,
        UI_COPY_CATALOG.promote_button,
        UI_COPY_CATALOG.diff_added,
        UI_COPY_CATALOG.diff_removed,
        UI_COPY_CATALOG.diff_modified,
        UI_COPY_CATALOG.empty_hint,
    ]
}

#[must_use]
pub fn format_diff_counts_zh(added: usize, removed: usize, modified: usize) -> String {
    if added == 0 && removed == 0 && modified == 0 {
        return COPY_NO_DIFF.to_string();
    }
    let mut parts = Vec::with_capacity(3);
    if added > 0 {
        parts.push(format!("{} {added}", UI_COPY_CATALOG.diff_added));
    }
    if removed > 0 {
        parts.push(format!("{} {removed}", UI_COPY_CATALOG.diff_removed));
    }
    if modified > 0 {
        parts.push(format!("{} {modified}", UI_COPY_CATALOG.diff_modified));
    }
    parts.join(" · ")
}

#[must_use]
pub fn format_track_meta_zh(track_name: &str, total_versions: usize) -> String {
    format!(
        "{track_name} · {COPY_TOTAL_VERSIONS_LEAD} {total_versions} {COPY_TOTAL_VERSIONS_TAIL}"
    )
}
