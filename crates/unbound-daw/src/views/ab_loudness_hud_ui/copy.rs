use super::{AbComparisonRowKind, AbSlot, DeltaSeverity, LoudnessMatchMode};

pub const COPY_ACC_ROOT: &str = "甲乙等响度对比悬浮监测面板";
pub const COPY_ACC_CANVAS: &str = "甲乙响度差值表、补偿增益指示与切换按钮画布";
pub const COPY_PANEL_TITLE: &str = "甲乙等响度对比监测";
pub const COPY_PANEL_SUBTITLE: &str = "实时对比双路响度差值，自动补偿听感落差并支持一键切换";

pub const COPY_SLOT_A: &str = "参考甲";
pub const COPY_SLOT_B: &str = "参考乙";
pub const COPY_SLOT_A_SHORT: &str = "甲轨";
pub const COPY_SLOT_B_SHORT: &str = "乙轨";
pub const COPY_ACTIVE_SLOT_PREFIX: &str = "当前试听";

pub const COPY_SECTION_TABLE: &str = "响度差值对照表";
pub const COPY_COL_METRIC: &str = "计量维度";
pub const COPY_COL_SLOT_A: &str = "甲轨读数";
pub const COPY_COL_SLOT_B: &str = "乙轨读数";
pub const COPY_COL_DELTA: &str = "差值（乙减甲）";
pub const COPY_COL_STATUS: &str = "匹配状态";

pub const COPY_ROW_INTEGRATED: &str = "集成响度";
pub const COPY_ROW_SHORT_TERM: &str = "短期响度";
pub const COPY_ROW_MOMENTARY: &str = "瞬时响度";
pub const COPY_ROW_TRUE_PEAK: &str = "真峰值";
pub const COPY_ROW_LRA: &str = "响度范围";
pub const COPY_ROW_CREST: &str = "动态峰值因数";

pub const COPY_SECTION_COMPENSATION: &str = "补偿增益指示";
pub const COPY_COMP_RAW_LABEL: &str = "理论补偿";
pub const COPY_COMP_EFFECTIVE_LABEL: &str = "生效补偿";
pub const COPY_COMP_MANUAL_LABEL: &str = "手动偏置";
pub const COPY_COMP_LIMIT_LABEL: &str = "安全限幅";
pub const COPY_COMP_CLAMPED: &str = "已触及补偿上限";
pub const COPY_COMP_ACTIVE: &str = "自动等响度生效中";
pub const COPY_COMP_BYPASSED: &str = "已旁通补偿（原始电平）";

pub const COPY_MODE_MATCHED: &str = "自动等响度";
pub const COPY_MODE_BYPASSED: &str = "原始电平旁通";
pub const COPY_MODE_LOCKED_A: &str = "锁定甲轨基准";
pub const COPY_MODE_LOCKED_B: &str = "锁定乙轨基准";

pub const COPY_SEVERITY_ALIGNED: &str = "已对齐";
pub const COPY_SEVERITY_MILD: &str = "轻微偏移";
pub const COPY_SEVERITY_LARGE: &str = "落差较大";

pub const COPY_SECTION_CONTROLS: &str = "快捷切换控制";
pub const COPY_BTN_SWITCH_A: &str = "切换至甲";
pub const COPY_BTN_SWITCH_B: &str = "切换至乙";
pub const COPY_BTN_MATCH_ON: &str = "关闭等响度";
pub const COPY_BTN_MATCH_OFF: &str = "开启等响度";
pub const COPY_BTN_BYPASS: &str = "旁通补偿";
pub const COPY_BTN_RESET: &str = "重置读数";

pub const COPY_STATUS_READY: &str = "监测就绪，可点击按钮实时切换参考轨道与补偿模式";
pub const COPY_STATUS_ALIGNED: &str = "双路响度差值在安全容差内，听感对比可信";
pub const COPY_STATUS_OFFSET: &str = "检测到显著响度差值，建议开启自动等响度补偿";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_SLOT_A,
    COPY_SLOT_B,
    COPY_SLOT_A_SHORT,
    COPY_SLOT_B_SHORT,
    COPY_ACTIVE_SLOT_PREFIX,
    COPY_SECTION_TABLE,
    COPY_COL_METRIC,
    COPY_COL_SLOT_A,
    COPY_COL_SLOT_B,
    COPY_COL_DELTA,
    COPY_COL_STATUS,
    COPY_ROW_INTEGRATED,
    COPY_ROW_SHORT_TERM,
    COPY_ROW_MOMENTARY,
    COPY_ROW_TRUE_PEAK,
    COPY_ROW_LRA,
    COPY_ROW_CREST,
    COPY_SECTION_COMPENSATION,
    COPY_COMP_RAW_LABEL,
    COPY_COMP_EFFECTIVE_LABEL,
    COPY_COMP_MANUAL_LABEL,
    COPY_COMP_LIMIT_LABEL,
    COPY_COMP_CLAMPED,
    COPY_COMP_ACTIVE,
    COPY_COMP_BYPASSED,
    COPY_MODE_MATCHED,
    COPY_MODE_BYPASSED,
    COPY_MODE_LOCKED_A,
    COPY_MODE_LOCKED_B,
    COPY_SEVERITY_ALIGNED,
    COPY_SEVERITY_MILD,
    COPY_SEVERITY_LARGE,
    COPY_SECTION_CONTROLS,
    COPY_BTN_SWITCH_A,
    COPY_BTN_SWITCH_B,
    COPY_BTN_MATCH_ON,
    COPY_BTN_MATCH_OFF,
    COPY_BTN_BYPASS,
    COPY_BTN_RESET,
    COPY_STATUS_READY,
    COPY_STATUS_ALIGNED,
    COPY_STATUS_OFFSET,
];

#[must_use]
pub const fn active_slot_label(slot: AbSlot) -> &'static str {
    match slot {
        AbSlot::SlotA => COPY_SLOT_A,
        AbSlot::SlotB => COPY_SLOT_B,
    }
}

#[must_use]
pub const fn match_mode_label(mode: LoudnessMatchMode) -> &'static str {
    match mode {
        LoudnessMatchMode::Matched => COPY_MODE_MATCHED,
        LoudnessMatchMode::Bypassed => COPY_MODE_BYPASSED,
        LoudnessMatchMode::LockedA => COPY_MODE_LOCKED_A,
        LoudnessMatchMode::LockedB => COPY_MODE_LOCKED_B,
    }
}

#[must_use]
pub const fn severity_label(severity: DeltaSeverity) -> &'static str {
    match severity {
        DeltaSeverity::Aligned => COPY_SEVERITY_ALIGNED,
        DeltaSeverity::MildDrift => COPY_SEVERITY_MILD,
        DeltaSeverity::LargeOffset => COPY_SEVERITY_LARGE,
    }
}

#[must_use]
pub const fn row_kind_label(kind: AbComparisonRowKind) -> &'static str {
    match kind {
        AbComparisonRowKind::Integrated => COPY_ROW_INTEGRATED,
        AbComparisonRowKind::ShortTerm => COPY_ROW_SHORT_TERM,
        AbComparisonRowKind::Momentary => COPY_ROW_MOMENTARY,
        AbComparisonRowKind::TruePeak => COPY_ROW_TRUE_PEAK,
        AbComparisonRowKind::LoudnessRange => COPY_ROW_LRA,
        AbComparisonRowKind::CrestFactor => COPY_ROW_CREST,
    }
}

#[must_use]
pub const fn match_toggle_label(enabled: bool) -> &'static str {
    if enabled {
        COPY_BTN_MATCH_ON
    } else {
        COPY_BTN_MATCH_OFF
    }
}

#[must_use]
pub const fn compensation_status_label(enabled: bool, clamped: bool) -> &'static str {
    if !enabled {
        COPY_COMP_BYPASSED
    } else if clamped {
        COPY_COMP_CLAMPED
    } else {
        COPY_COMP_ACTIVE
    }
}

#[must_use]
pub fn format_signed_value(value: f32) -> String {
    let safe = if value.is_finite() { value } else { 0.0 };
    format!("{safe:+.1} 分贝")
}

#[must_use]
pub fn format_loudness_value(value: f32) -> String {
    let safe = if value.is_finite() { value } else { -70.0 };
    format!("{safe:.1} 响度单位")
}

#[must_use]
pub fn format_range_value(value: f32) -> String {
    let safe = if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    };
    format!("{safe:.1} 单位")
}
