use crate::views::granular_mod_matrix_ui::state::{GrainWindowKind, ModSource, ModTarget};

pub const COPY_PANEL_TITLE: &str = "粒子调制矩阵与宏控台";
pub const COPY_ACC_ROOT: &str = "粒子调制矩阵与宏控台面板";
pub const COPY_ACC_CANVAS: &str = "粒子调制矩阵与八宏控交互画布";
pub const COPY_BTN_CLEAR_ROUTES: &str = "清空路由";
pub const COPY_BTN_RESET_ROUTES: &str = "重置默认";
pub const COPY_SECTION_MACROS: &str = "八路宏控旋钮";
pub const COPY_SECTION_MACROS_HINT: &str = "点选宏控高亮关联槽位，拖拽调节实时宏值";
pub const COPY_SECTION_MATRIX: &str = "十六槽双向调制矩阵";
pub const COPY_SECTION_MATRIX_HINT: &str = "点击胶囊切换源与目标，拖拽进度条调节正负深度";
pub const COPY_PAGE_FIRST: &str = "槽位一至八";
pub const COPY_PAGE_SECOND: &str = "槽位九至十六";
pub const COPY_COL_SLOT: &str = "编号";
pub const COPY_COL_ENABLE: &str = "开关";
pub const COPY_COL_SOURCE: &str = "调制源";
pub const COPY_COL_TARGET: &str = "调制目标";
pub const COPY_COL_DEPTH: &str = "双向深度";
pub const COPY_COL_LIVE: &str = "活跃";
pub const COPY_COL_ACTIONS: &str = "极性与清理";
pub const COPY_STATE_ENABLED: &str = "启";
pub const COPY_STATE_DISABLED: &str = "停";
pub const COPY_BTN_INVERT: &str = "反相";
pub const COPY_BTN_DELETE: &str = "清除";
pub const COPY_FOOTER_WINDOW_LABEL: &str = "粒子窗形";
pub const COPY_FORMANT_PRESERVE_ON: &str = "共振峰保持：开启";
pub const COPY_FORMANT_PRESERVE_OFF: &str = "共振峰保持：关闭";
pub const COPY_STATUS_READY: &str = "十六槽双向调制路由实时就绪";
pub const COPY_STATUS_CLEARED: &str = "已清空全部调制槽位并归零深度";
pub const COPY_STATUS_RESET: &str = "已恢复出厂十六槽粒子调制路由";
pub const COPY_STATUS_INVERTED: &str = "已翻转当前调制槽位正负极性";
pub const COPY_STATUS_DELETED: &str = "已停用并归零选中调制槽位";
pub const COPY_STATUS_WINDOW_UPDATED: &str = "已切换粒子包络窗形函数";
pub const COPY_STATUS_FORMANT_ON: &str = "已开启共振峰包络保持";
pub const COPY_STATUS_FORMANT_OFF: &str = "已关闭共振峰包络保持";
pub const COPY_STATUS_PAGE_ONE: &str = "当前显示调制槽位一至八";
pub const COPY_STATUS_PAGE_TWO: &str = "当前显示调制槽位九至十六";
pub const COPY_STATUS_SLOT_UPDATED: &str = "已更新调制槽位参数与路由";

pub const COPY_WINDOW_HANN: &str = "汉宁窗";
pub const COPY_WINDOW_TUKEY: &str = "图基窗";
pub const COPY_WINDOW_BLACKMAN: &str = "布莱克曼窗";
pub const COPY_WINDOW_GAUSSIAN: &str = "高斯窗";

pub const COPY_SRC_MACRO_1: &str = "宏控一";
pub const COPY_SRC_MACRO_2: &str = "宏控二";
pub const COPY_SRC_MACRO_3: &str = "宏控三";
pub const COPY_SRC_MACRO_4: &str = "宏控四";
pub const COPY_SRC_MACRO_5: &str = "宏控五";
pub const COPY_SRC_MACRO_6: &str = "宏控六";
pub const COPY_SRC_MACRO_7: &str = "宏控七";
pub const COPY_SRC_MACRO_8: &str = "宏控八";
pub const COPY_SRC_ENV_1: &str = "包络一";
pub const COPY_SRC_ENV_2: &str = "包络二";
pub const COPY_SRC_LFO_1: &str = "低频振荡一";
pub const COPY_SRC_LFO_2: &str = "低频振荡二";
pub const COPY_SRC_VELOCITY: &str = "力度";
pub const COPY_SRC_AFTERTOUCH: &str = "触后";
pub const COPY_SRC_RANDOM_DRIFT: &str = "随机漂移";

pub const COPY_DST_WAVETABLE_POS: &str = "波表位置";
pub const COPY_DST_GRAIN_DENSITY: &str = "粒子密度";
pub const COPY_DST_POSITION_SPRAY: &str = "位置喷雾";
pub const COPY_DST_GRAIN_DURATION: &str = "粒子时长";
pub const COPY_DST_PITCH_OFFSET: &str = "音高偏移";
pub const COPY_DST_WINDOW_SLOPE: &str = "窗形陡度";
pub const COPY_DST_FORMANT_SHIFT: &str = "共振峰平移";
pub const COPY_DST_PAN_SPREAD: &str = "声像散布";

pub const COPY_MACRO_NAME_1: &str = "宏控一 · 粒子密度";
pub const COPY_MACRO_NAME_2: &str = "宏控二 · 空间喷雾";
pub const COPY_MACRO_NAME_3: &str = "宏控三 · 波表扫描";
pub const COPY_MACRO_NAME_4: &str = "宏控四 · 音高漂移";
pub const COPY_MACRO_NAME_5: &str = "宏控五 · 窗形塑形";
pub const COPY_MACRO_NAME_6: &str = "宏控六 · 共振峰移";
pub const COPY_MACRO_NAME_7: &str = "宏控七 · 声像扩散";
pub const COPY_MACRO_NAME_8: &str = "宏控八 · 粒子时长";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_BTN_CLEAR_ROUTES,
    COPY_BTN_RESET_ROUTES,
    COPY_SECTION_MACROS,
    COPY_SECTION_MACROS_HINT,
    COPY_SECTION_MATRIX,
    COPY_SECTION_MATRIX_HINT,
    COPY_PAGE_FIRST,
    COPY_PAGE_SECOND,
    COPY_COL_SLOT,
    COPY_COL_ENABLE,
    COPY_COL_SOURCE,
    COPY_COL_TARGET,
    COPY_COL_DEPTH,
    COPY_COL_LIVE,
    COPY_COL_ACTIONS,
    COPY_STATE_ENABLED,
    COPY_STATE_DISABLED,
    COPY_BTN_INVERT,
    COPY_BTN_DELETE,
    COPY_FOOTER_WINDOW_LABEL,
    COPY_FORMANT_PRESERVE_ON,
    COPY_FORMANT_PRESERVE_OFF,
    COPY_STATUS_READY,
    COPY_STATUS_CLEARED,
    COPY_STATUS_RESET,
    COPY_STATUS_INVERTED,
    COPY_STATUS_DELETED,
    COPY_STATUS_WINDOW_UPDATED,
    COPY_STATUS_FORMANT_ON,
    COPY_STATUS_FORMANT_OFF,
    COPY_STATUS_PAGE_ONE,
    COPY_STATUS_PAGE_TWO,
    COPY_STATUS_SLOT_UPDATED,
    COPY_WINDOW_HANN,
    COPY_WINDOW_TUKEY,
    COPY_WINDOW_BLACKMAN,
    COPY_WINDOW_GAUSSIAN,
    COPY_SRC_MACRO_1,
    COPY_SRC_MACRO_2,
    COPY_SRC_MACRO_3,
    COPY_SRC_MACRO_4,
    COPY_SRC_MACRO_5,
    COPY_SRC_MACRO_6,
    COPY_SRC_MACRO_7,
    COPY_SRC_MACRO_8,
    COPY_SRC_ENV_1,
    COPY_SRC_ENV_2,
    COPY_SRC_LFO_1,
    COPY_SRC_LFO_2,
    COPY_SRC_VELOCITY,
    COPY_SRC_AFTERTOUCH,
    COPY_SRC_RANDOM_DRIFT,
    COPY_DST_WAVETABLE_POS,
    COPY_DST_GRAIN_DENSITY,
    COPY_DST_POSITION_SPRAY,
    COPY_DST_GRAIN_DURATION,
    COPY_DST_PITCH_OFFSET,
    COPY_DST_WINDOW_SLOPE,
    COPY_DST_FORMANT_SHIFT,
    COPY_DST_PAN_SPREAD,
    COPY_MACRO_NAME_1,
    COPY_MACRO_NAME_2,
    COPY_MACRO_NAME_3,
    COPY_MACRO_NAME_4,
    COPY_MACRO_NAME_5,
    COPY_MACRO_NAME_6,
    COPY_MACRO_NAME_7,
    COPY_MACRO_NAME_8,
];

#[must_use]
pub const fn window_kind_label(kind: GrainWindowKind) -> &'static str {
    match kind {
        GrainWindowKind::Hann => COPY_WINDOW_HANN,
        GrainWindowKind::Tukey => COPY_WINDOW_TUKEY,
        GrainWindowKind::Blackman => COPY_WINDOW_BLACKMAN,
        GrainWindowKind::Gaussian => COPY_WINDOW_GAUSSIAN,
    }
}

#[must_use]
pub const fn mod_source_label(source: ModSource) -> &'static str {
    match source {
        ModSource::Macro1 => COPY_SRC_MACRO_1,
        ModSource::Macro2 => COPY_SRC_MACRO_2,
        ModSource::Macro3 => COPY_SRC_MACRO_3,
        ModSource::Macro4 => COPY_SRC_MACRO_4,
        ModSource::Macro5 => COPY_SRC_MACRO_5,
        ModSource::Macro6 => COPY_SRC_MACRO_6,
        ModSource::Macro7 => COPY_SRC_MACRO_7,
        ModSource::Macro8 => COPY_SRC_MACRO_8,
        ModSource::Env1 => COPY_SRC_ENV_1,
        ModSource::Env2 => COPY_SRC_ENV_2,
        ModSource::Lfo1 => COPY_SRC_LFO_1,
        ModSource::Lfo2 => COPY_SRC_LFO_2,
        ModSource::Velocity => COPY_SRC_VELOCITY,
        ModSource::Aftertouch => COPY_SRC_AFTERTOUCH,
        ModSource::RandomDrift => COPY_SRC_RANDOM_DRIFT,
    }
}

#[must_use]
pub const fn mod_target_label(target: ModTarget) -> &'static str {
    match target {
        ModTarget::WavetablePosition => COPY_DST_WAVETABLE_POS,
        ModTarget::GrainDensity => COPY_DST_GRAIN_DENSITY,
        ModTarget::PositionSpray => COPY_DST_POSITION_SPRAY,
        ModTarget::GrainDuration => COPY_DST_GRAIN_DURATION,
        ModTarget::PitchOffset => COPY_DST_PITCH_OFFSET,
        ModTarget::WindowSlope => COPY_DST_WINDOW_SLOPE,
        ModTarget::FormantShift => COPY_DST_FORMANT_SHIFT,
        ModTarget::PanSpread => COPY_DST_PAN_SPREAD,
    }
}

#[must_use]
pub const fn default_macro_name(index: usize) -> &'static str {
    match index {
        0 => COPY_MACRO_NAME_1,
        1 => COPY_MACRO_NAME_2,
        2 => COPY_MACRO_NAME_3,
        3 => COPY_MACRO_NAME_4,
        4 => COPY_MACRO_NAME_5,
        5 => COPY_MACRO_NAME_6,
        6 => COPY_MACRO_NAME_7,
        _ => COPY_MACRO_NAME_8,
    }
}

#[must_use]
pub fn format_percent(value_norm: f32) -> String {
    let clamped = if value_norm.is_finite() {
        value_norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as i32;
    format!("{pct}%")
}

#[must_use]
pub fn format_signed_depth(depth: f32) -> String {
    let clamped = if depth.is_finite() {
        depth.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as i32;
    if pct > 0 {
        format!("+{pct}%")
    } else {
        format!("{pct}%")
    }
}

#[must_use]
pub fn format_density_readout(density_hz: f32) -> String {
    let safe = if density_hz.is_finite() {
        density_hz.clamp(1.0, 240.0)
    } else {
        1.0
    };
    format!("密度 {safe:.0} 赫兹")
}

#[must_use]
pub fn format_spray_readout(spray_norm: f32) -> String {
    let clamped = if spray_norm.is_finite() {
        spray_norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as i32;
    format!("喷雾 {pct}%")
}

#[must_use]
pub fn format_pitch_readout(pitch_semitones: f32) -> String {
    let safe = if pitch_semitones.is_finite() {
        pitch_semitones.clamp(-24.0, 24.0)
    } else {
        0.0
    };
    if safe > 0.05 {
        format!("音高 +{safe:.1} 半音")
    } else {
        format!("音高 {safe:.1} 半音")
    }
}

#[must_use]
pub fn format_window_readout(kind: GrainWindowKind) -> String {
    format!("窗形 {}", window_kind_label(kind))
}

#[must_use]
pub fn format_active_slots(active: usize, total: usize) -> String {
    format!("活跃 {active}/{total}")
}

#[must_use]
pub fn format_bound_targets(count: usize) -> String {
    format!("绑定 {count} 槽")
}

#[must_use]
pub fn format_slot_index(slot_index: usize) -> String {
    format!("{:02}", slot_index + 1)
}

#[must_use]
pub fn format_macro_selected_status(macro_index: usize, bound_count: usize) -> String {
    format!(
        "已选中{}，关联 {} 个活跃调制槽位",
        default_macro_name(macro_index),
        bound_count
    )
}
