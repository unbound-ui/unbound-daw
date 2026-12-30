pub const COPY_PANEL_TITLE: &str = "调制矩阵编辑器";
pub const COPY_PANEL_SUBTITLE: &str = "通用白盒路由与双极性深度控制";
pub const COPY_ACC_ROOT: &str = "调制矩阵编辑器面板";
pub const COPY_ACC_CANVAS: &str = "调制矩阵槽位列表与双极性深度画布";

pub const COPY_FILTER_ALL: &str = "全部槽位";
pub const COPY_FILTER_ACTIVE: &str = "仅看启用";
pub const COPY_FILTER_MUTED: &str = "仅看静音";

pub const COPY_BTN_PREV_PAGE: &str = "上一页";
pub const COPY_BTN_NEXT_PAGE: &str = "下一页";
pub const COPY_BTN_CLEAR_ALL: &str = "清空路由";
pub const COPY_BTN_RESET_DEFAULT: &str = "恢复默认";

pub const COPY_COL_SLOT: &str = "槽位";
pub const COPY_COL_ENABLE: &str = "开关";
pub const COPY_COL_SOURCE: &str = "调制源";
pub const COPY_COL_TARGET: &str = "调制目标";
pub const COPY_COL_DEPTH: &str = "双极性深度";
pub const COPY_COL_POLARITY: &str = "极性";
pub const COPY_COL_CURVE: &str = "曲线";
pub const COPY_COL_ACTIONS: &str = "操作";

pub const COPY_STATE_ENABLED: &str = "启用";
pub const COPY_STATE_MUTED: &str = "静音";
pub const COPY_BTN_INVERT: &str = "反相";
pub const COPY_BTN_INVERTED: &str = "已反";
pub const COPY_BTN_DELETE: &str = "移除";

pub const COPY_EMPTY_TITLE: &str = "当前筛选条件下暂无调制路由槽位";
pub const COPY_EMPTY_HINT: &str = "可切换筛选条件或点击恢复默认载入示例路由";

pub const COPY_SRC_LFO: &str = "低频振荡";
pub const COPY_SRC_ENVELOPE: &str = "包络";
pub const COPY_SRC_MACRO_KNOB: &str = "宏控旋钮";
pub const COPY_SRC_VELOCITY: &str = "按键力度";
pub const COPY_SRC_AFTERTOUCH: &str = "触后压力";
pub const COPY_SRC_MOD_WHEEL: &str = "调制轮";
pub const COPY_SRC_SIDECHAIN: &str = "侧链包络";

pub const COPY_POLARITY_UNIPOLAR: &str = "单极";
pub const COPY_POLARITY_BIPOLAR: &str = "双极";

pub const COPY_CURVE_LINEAR: &str = "线性";
pub const COPY_CURVE_EXPONENTIAL: &str = "指数";
pub const COPY_CURVE_LOGARITHMIC: &str = "对数";
pub const COPY_CURVE_S_CURVE: &str = "柔弯";
pub const COPY_CURVE_STEPPED: &str = "阶梯";

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖色";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比";

pub const COPY_FOOTER_RANGE_MINUS: &str = "负向百";
pub const COPY_FOOTER_RANGE_ZERO: &str = "零点";
pub const COPY_FOOTER_RANGE_PLUS: &str = "正向百";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_FILTER_ALL,
    COPY_FILTER_ACTIVE,
    COPY_FILTER_MUTED,
    COPY_BTN_PREV_PAGE,
    COPY_BTN_NEXT_PAGE,
    COPY_BTN_CLEAR_ALL,
    COPY_BTN_RESET_DEFAULT,
    COPY_COL_SLOT,
    COPY_COL_ENABLE,
    COPY_COL_SOURCE,
    COPY_COL_TARGET,
    COPY_COL_DEPTH,
    COPY_COL_POLARITY,
    COPY_COL_CURVE,
    COPY_COL_ACTIONS,
    COPY_STATE_ENABLED,
    COPY_STATE_MUTED,
    COPY_BTN_INVERT,
    COPY_BTN_INVERTED,
    COPY_BTN_DELETE,
    COPY_EMPTY_TITLE,
    COPY_EMPTY_HINT,
    COPY_SRC_LFO,
    COPY_SRC_ENVELOPE,
    COPY_SRC_MACRO_KNOB,
    COPY_SRC_VELOCITY,
    COPY_SRC_AFTERTOUCH,
    COPY_SRC_MOD_WHEEL,
    COPY_SRC_SIDECHAIN,
    COPY_POLARITY_UNIPOLAR,
    COPY_POLARITY_BIPOLAR,
    COPY_CURVE_LINEAR,
    COPY_CURVE_EXPONENTIAL,
    COPY_CURVE_LOGARITHMIC,
    COPY_CURVE_S_CURVE,
    COPY_CURVE_STEPPED,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_THEME_WARM,
    COPY_THEME_HIGH_CONTRAST,
    COPY_FOOTER_RANGE_MINUS,
    COPY_FOOTER_RANGE_ZERO,
    COPY_FOOTER_RANGE_PLUS,
];

#[must_use]
pub fn format_slot_number(slot_id: u32) -> String {
    format!("槽{slot_id:02}")
}

#[must_use]
pub fn format_signed_depth_percent(depth: f32) -> String {
    let safe = if depth.is_finite() {
        depth.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let pct = (safe * 100.0).round() as i32;
    if pct > 0 {
        format!("+{pct}%")
    } else {
        format!("{pct}%")
    }
}

#[must_use]
pub fn format_page_indicator(page_index: usize, total_pages: usize) -> String {
    let safe_total = total_pages.max(1);
    let current = page_index.min(safe_total.saturating_sub(1)) + 1;
    format!("第 {current}/{safe_total} 页")
}

#[must_use]
pub fn format_summary_counts(active: usize, muted: usize, total: usize) -> String {
    format!("启用 {active} · 静音 {muted} · 共 {total}")
}

#[must_use]
pub fn format_budget_readout(primitives: usize, max_primitives: usize) -> String {
    format!("图元 {primitives}/{max_primitives}")
}

#[must_use]
pub fn format_source_label(kind_label: &str, index: u16) -> String {
    let display = index.saturating_add(1);
    format!("{kind_label} {display}")
}
