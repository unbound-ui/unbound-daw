pub const COPY_VIEW_TITLE: &str = "总谱分页预览";
pub const COPY_HEADER_SUBTITLE: &str = "多页矢量排版 · 边距与装订线辅助";
pub const COPY_PREV_PAGE: &str = "上一页";
pub const COPY_NEXT_PAGE: &str = "下一页";
pub const COPY_ZOOM_FIT_PAGE: &str = "适配页面";
pub const COPY_ZOOM_FIT_WIDTH: &str = "适配页宽";
pub const COPY_ZOOM_100: &str = "原始比例";
pub const COPY_ZOOM_150: &str = "放大视图";
pub const COPY_TOGGLE_MARGINS: &str = "显示页边距";
pub const COPY_TOGGLE_MEASURES: &str = "显示小节号";
pub const COPY_AUDITION_ACTIVE: &str = "正在试听";
pub const COPY_EMPTY_PAGES: &str = "无可用谱页";
pub const COPY_BINDING_GUTTER: &str = "装订线";
pub const COPY_MARGIN_GUIDE: &str = "页边距辅助线";
pub const COPY_SYSTEM_LABEL: &str = "谱表行";
pub const COPY_FOOTER_HINT: &str = "使用导航栏翻页、切换缩放比例或开关辅助线";
pub const COPY_SCORE_PLACEHOLDER_TITLE: &str = "总谱预览画布";
pub const COPY_EMPTY_HINT: &str = "请先在工程中生成分页布局后再执行预览";
pub const COPY_BUDGET_NORMAL: &str = "图元预算正常";
pub const COPY_BUDGET_CLAMPED: &str = "图元预算已截断";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_HEADER_SUBTITLE,
    COPY_PREV_PAGE,
    COPY_NEXT_PAGE,
    COPY_ZOOM_FIT_PAGE,
    COPY_ZOOM_FIT_WIDTH,
    COPY_ZOOM_100,
    COPY_ZOOM_150,
    COPY_TOGGLE_MARGINS,
    COPY_TOGGLE_MEASURES,
    COPY_AUDITION_ACTIVE,
    COPY_EMPTY_PAGES,
    COPY_BINDING_GUTTER,
    COPY_MARGIN_GUIDE,
    COPY_SYSTEM_LABEL,
    COPY_FOOTER_HINT,
    COPY_SCORE_PLACEHOLDER_TITLE,
    COPY_EMPTY_HINT,
    COPY_BUDGET_NORMAL,
    COPY_BUDGET_CLAMPED,
];

#[must_use]
pub fn format_page_indicator_zh(current_page_one_based: usize, total_pages: usize) -> String {
    if total_pages == 0 {
        return COPY_EMPTY_PAGES.to_string();
    }
    let clamped = current_page_one_based.clamp(1, total_pages);
    format!("第 {clamped}/{total_pages} 页")
}

#[must_use]
pub fn format_active_measure_zh(measure: u32) -> String {
    let safe_measure = measure.max(1);
    format!("{COPY_AUDITION_ACTIVE} · 第 {safe_measure} 小节")
}

#[must_use]
pub fn format_measure_number_zh(measure: u32) -> String {
    let safe_measure = measure.max(1);
    format!("{safe_measure}")
}

#[must_use]
pub fn format_system_label_zh(system_one_based: usize) -> String {
    let safe_index = system_one_based.max(1);
    format!("{COPY_SYSTEM_LABEL} {safe_index}")
}

#[must_use]
pub fn format_budget_status_zh(primitives: usize, limit: usize, within_budget: bool) -> String {
    let label = if within_budget {
        COPY_BUDGET_NORMAL
    } else {
        COPY_BUDGET_CLAMPED
    };
    format!("{label} {primitives}/{limit}")
}
