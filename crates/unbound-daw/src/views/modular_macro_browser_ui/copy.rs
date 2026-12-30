use crate::views::modular_macro_browser_ui::state::{
    CvSignalDomain, MacroCurveMode, ModuleCategory, PresetDiffKind, PresetDiffScope,
    PresetIntegrityStatus,
};

pub const COPY_ACC_ROOT: &str = "模块化机架浏览器与宏调制工作台容器";
pub const COPY_ACC_CANVAS: &str = "模块化机架浏览器、宏映射、调制路由与预设对比画布";
pub const COPY_PANEL_TITLE: &str = "模块化浏览器与宏调制工作台";
pub const COPY_SECTION_BROWSER: &str = "分类模块库";
pub const COPY_SECTION_BROWSER_HINT: &str = "按分类筛选或输入关键词快速加入机架";
pub const COPY_SEARCH_PLACEHOLDER: &str = "输入模块名称或用途关键词";
pub const COPY_BTN_CLEAR_SEARCH: &str = "清空";
pub const COPY_BTN_ADD_MODULE: &str = "加入机架";
pub const COPY_EMPTY_MODULES: &str = "当前筛选条件下暂无匹配模块";

pub const COPY_CAT_ALL: &str = "全部";
pub const COPY_CAT_OSCILLATOR: &str = "振荡器";
pub const COPY_CAT_FILTER: &str = "滤波器";
pub const COPY_CAT_ENVELOPE_LFO: &str = "包络与低频";
pub const COPY_CAT_VCA_SH: &str = "放大与保持";
pub const COPY_CAT_MIXER_UTIL: &str = "混音与工具";

pub const COPY_SECTION_MACROS: &str = "八路全局宏旋钮与范围映射";
pub const COPY_SECTION_MACROS_HINT: &str = "点击旋钮卡片选中，点击曲线标签切换响应";
pub const COPY_MACRO_UNBOUND: &str = "尚未绑定目标参数";
pub const COPY_CURVE_LINEAR: &str = "线性";
pub const COPY_CURVE_EXPONENTIAL: &str = "指数";
pub const COPY_CURVE_LOGARITHMIC: &str = "对数";
pub const COPY_LABEL_SELECTED_MACRO: &str = "当前映射";
pub const COPY_LABEL_RANGE_BOUNDS: &str = "映射范围";
pub const COPY_LABEL_CURVE_MODE: &str = "曲线模式";

pub const COPY_SECTION_ROUTING: &str = "控制电压调制路由总表";
pub const COPY_SECTION_ROUTING_HINT: &str = "支持定位连线、静音切换与反馈环提示";
pub const COPY_BADGE_FEEDBACK_LOOP: &str = "单采样反馈环";
pub const COPY_BTN_LOCATE: &str = "定位";
pub const COPY_BTN_MUTE: &str = "静音";
pub const COPY_BTN_UNMUTE: &str = "启用";
pub const COPY_DOMAIN_AUDIO: &str = "音频";
pub const COPY_DOMAIN_CV_UNIPOLAR: &str = "单极控制";
pub const COPY_DOMAIN_CV_BIPOLAR: &str = "双极控制";
pub const COPY_DOMAIN_GATE: &str = "门控触发";
pub const COPY_DOMAIN_CLOCK: &str = "时钟同步";

pub const COPY_SECTION_DIFF: &str = "预设版本对比与完整性";
pub const COPY_SECTION_DIFF_HINT: &str = "核验跳线快照改动与摘要一致性";
pub const COPY_BTN_REVERIFY: &str = "重新校验";
pub const COPY_INTEGRITY_VALID: &str = "校验正常";
pub const COPY_INTEGRITY_MODIFIED: &str = "已修改";
pub const COPY_INTEGRITY_CORRUPTED: &str = "校验异常";
pub const COPY_INTEGRITY_DESC_VALID: &str = "快照摘要与记录值完全一致";
pub const COPY_INTEGRITY_DESC_MODIFIED: &str = "存在未保存的跳线或宏参数变更";
pub const COPY_INTEGRITY_DESC_CORRUPTED: &str = "检测到摘要不匹配，建议恢复基线";
pub const COPY_DIFF_SCOPE_MODULE: &str = "模块";
pub const COPY_DIFF_SCOPE_CABLE: &str = "跳线";
pub const COPY_DIFF_SCOPE_MACRO: &str = "宏绑定";
pub const COPY_DIFF_KIND_ADDED: &str = "新增";
pub const COPY_DIFF_KIND_REMOVED: &str = "移除";
pub const COPY_DIFF_KIND_MODIFIED: &str = "变更";
pub const COPY_STATUS_LAST_ACTION_PREFIX: &str = "最近操作";
pub const COPY_STATUS_READY: &str = "工作台就绪";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PANEL_TITLE,
    COPY_SECTION_BROWSER,
    COPY_SECTION_BROWSER_HINT,
    COPY_SEARCH_PLACEHOLDER,
    COPY_BTN_CLEAR_SEARCH,
    COPY_BTN_ADD_MODULE,
    COPY_EMPTY_MODULES,
    COPY_CAT_ALL,
    COPY_CAT_OSCILLATOR,
    COPY_CAT_FILTER,
    COPY_CAT_ENVELOPE_LFO,
    COPY_CAT_VCA_SH,
    COPY_CAT_MIXER_UTIL,
    COPY_SECTION_MACROS,
    COPY_SECTION_MACROS_HINT,
    COPY_MACRO_UNBOUND,
    COPY_CURVE_LINEAR,
    COPY_CURVE_EXPONENTIAL,
    COPY_CURVE_LOGARITHMIC,
    COPY_LABEL_SELECTED_MACRO,
    COPY_LABEL_RANGE_BOUNDS,
    COPY_LABEL_CURVE_MODE,
    COPY_SECTION_ROUTING,
    COPY_SECTION_ROUTING_HINT,
    COPY_BADGE_FEEDBACK_LOOP,
    COPY_BTN_LOCATE,
    COPY_BTN_MUTE,
    COPY_BTN_UNMUTE,
    COPY_DOMAIN_AUDIO,
    COPY_DOMAIN_CV_UNIPOLAR,
    COPY_DOMAIN_CV_BIPOLAR,
    COPY_DOMAIN_GATE,
    COPY_DOMAIN_CLOCK,
    COPY_SECTION_DIFF,
    COPY_SECTION_DIFF_HINT,
    COPY_BTN_REVERIFY,
    COPY_INTEGRITY_VALID,
    COPY_INTEGRITY_MODIFIED,
    COPY_INTEGRITY_CORRUPTED,
    COPY_INTEGRITY_DESC_VALID,
    COPY_INTEGRITY_DESC_MODIFIED,
    COPY_INTEGRITY_DESC_CORRUPTED,
    COPY_DIFF_SCOPE_MODULE,
    COPY_DIFF_SCOPE_CABLE,
    COPY_DIFF_SCOPE_MACRO,
    COPY_DIFF_KIND_ADDED,
    COPY_DIFF_KIND_REMOVED,
    COPY_DIFF_KIND_MODIFIED,
    COPY_STATUS_LAST_ACTION_PREFIX,
    COPY_STATUS_READY,
];

#[must_use]
pub const fn category_label(category: ModuleCategory) -> &'static str {
    match category {
        ModuleCategory::All => COPY_CAT_ALL,
        ModuleCategory::Oscillator => COPY_CAT_OSCILLATOR,
        ModuleCategory::Filter => COPY_CAT_FILTER,
        ModuleCategory::EnvelopeLfo => COPY_CAT_ENVELOPE_LFO,
        ModuleCategory::VcaSampleHold => COPY_CAT_VCA_SH,
        ModuleCategory::MixerUtility => COPY_CAT_MIXER_UTIL,
    }
}

#[must_use]
pub const fn curve_mode_label(mode: MacroCurveMode) -> &'static str {
    match mode {
        MacroCurveMode::Linear => COPY_CURVE_LINEAR,
        MacroCurveMode::Exponential => COPY_CURVE_EXPONENTIAL,
        MacroCurveMode::Logarithmic => COPY_CURVE_LOGARITHMIC,
    }
}

#[must_use]
pub const fn signal_domain_label(domain: CvSignalDomain) -> &'static str {
    match domain {
        CvSignalDomain::Audio => COPY_DOMAIN_AUDIO,
        CvSignalDomain::CvUnipolar => COPY_DOMAIN_CV_UNIPOLAR,
        CvSignalDomain::CvBipolar => COPY_DOMAIN_CV_BIPOLAR,
        CvSignalDomain::GateTrigger => COPY_DOMAIN_GATE,
        CvSignalDomain::Clock => COPY_DOMAIN_CLOCK,
    }
}

#[must_use]
pub const fn integrity_status_label(status: PresetIntegrityStatus) -> &'static str {
    match status {
        PresetIntegrityStatus::Valid => COPY_INTEGRITY_VALID,
        PresetIntegrityStatus::Modified => COPY_INTEGRITY_MODIFIED,
        PresetIntegrityStatus::Corrupted => COPY_INTEGRITY_CORRUPTED,
    }
}

#[must_use]
pub const fn integrity_status_desc(status: PresetIntegrityStatus) -> &'static str {
    match status {
        PresetIntegrityStatus::Valid => COPY_INTEGRITY_DESC_VALID,
        PresetIntegrityStatus::Modified => COPY_INTEGRITY_DESC_MODIFIED,
        PresetIntegrityStatus::Corrupted => COPY_INTEGRITY_DESC_CORRUPTED,
    }
}

#[must_use]
pub const fn diff_scope_label(scope: PresetDiffScope) -> &'static str {
    match scope {
        PresetDiffScope::Module => COPY_DIFF_SCOPE_MODULE,
        PresetDiffScope::Cable => COPY_DIFF_SCOPE_CABLE,
        PresetDiffScope::MacroBinding => COPY_DIFF_SCOPE_MACRO,
    }
}

#[must_use]
pub const fn diff_kind_label(kind: PresetDiffKind) -> &'static str {
    match kind {
        PresetDiffKind::Added => COPY_DIFF_KIND_ADDED,
        PresetDiffKind::Removed => COPY_DIFF_KIND_REMOVED,
        PresetDiffKind::Modified => COPY_DIFF_KIND_MODIFIED,
    }
}

#[must_use]
pub fn format_module_meta(width_hp: u8, input_ports: u8, output_ports: u8) -> String {
    format!("{width_hp} 单位宽 · {input_ports} 入 / {output_ports} 出")
}

#[must_use]
pub fn format_match_count(matched: usize, total: usize) -> String {
    format!("匹配 {matched}/{total} 项")
}

#[must_use]
pub fn format_macro_slot_title(slot_index: u8, label: &str) -> String {
    format!("宏 {} · {label}", slot_index.saturating_add(1))
}

#[must_use]
pub fn format_percent(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as i32;
    format!("{pct}%")
}

#[must_use]
pub fn format_range_span(min_norm: f32, max_norm: f32) -> String {
    format!(
        "{} – {}",
        format_percent(min_norm),
        format_percent(max_norm)
    )
}

#[must_use]
pub fn format_signed_depth(depth: f32) -> String {
    let clamped = if depth.is_finite() {
        depth.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as i32;
    if pct >= 0 {
        format!("+{pct}%")
    } else {
        format!("{pct}%")
    }
}

#[must_use]
pub fn format_route_summary(active_routes: usize, feedback_routes: usize) -> String {
    format!("共 {active_routes} 条路由 · 反馈环 {feedback_routes} 处")
}

#[must_use]
pub fn format_checksum_readout(checksum: u64) -> String {
    format!("摘要 {checksum:016X}")
}

#[must_use]
pub fn format_diff_header(base_name: &str, current_name: &str) -> String {
    format!("{base_name} → {current_name}")
}

#[must_use]
pub fn format_diff_counts(modules: usize, cables: usize, macros: usize) -> String {
    format!("模块 {modules} · 跳线 {cables} · 宏 {macros}")
}

#[must_use]
pub fn format_added_feedback(module_name: &str) -> String {
    format!("已请求加入机架：{module_name}")
}

#[must_use]
pub fn format_located_route(source: &str, target: &str) -> String {
    format!("已定位连线：{source} → {target}")
}
