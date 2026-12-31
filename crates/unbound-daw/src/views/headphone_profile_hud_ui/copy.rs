use crate::views::headphone_profile_hud_ui::state::{
    HeadphoneFilterKind, HeadphoneTargetCurveKind, HeadroomSeverity,
};

pub const COPY_ACC_ROOT: &str = "耳机补偿曲线悬浮监控面板";
pub const COPY_ACC_CANVAS: &str = "耳机频响白盒补偿曲线与频段参数画布";
pub const COPY_PANEL_TITLE: &str = "耳机频响补偿曲线监控";
pub const COPY_PANEL_SUBTITLE: &str = "白盒参数化补偿、安全前级余量与双槽对比视图";
pub const COPY_PROFILE_LABEL: &str = "当前补偿配置";
pub const COPY_TARGET_LABEL: &str = "目标参考曲线";
pub const COPY_CURVE_SECTION: &str = "复合频响与目标响应曲线";
pub const COPY_LEGEND_COMP: &str = "补偿响应";
pub const COPY_LEGEND_TARGET: &str = "目标参考";
pub const COPY_PREAMP_LABEL: &str = "安全前级增益";
pub const COPY_HEADROOM_LABEL: &str = "防削波安全余量";
pub const COPY_BANDS_SECTION: &str = "参数化均衡频段清单";
pub const COPY_COL_BAND: &str = "频段";
pub const COPY_COL_KIND: &str = "滤波类型";
pub const COPY_COL_FREQ: &str = "频率";
pub const COPY_COL_GAIN: &str = "增益";
pub const COPY_COL_Q: &str = "品质因数";
pub const COPY_COL_STATE: &str = "状态";
pub const COPY_EMPTY_BANDS: &str = "暂无补偿均衡频段";
pub const COPY_BAND_ENABLED: &str = "启用";
pub const COPY_BAND_DISABLED: &str = "关闭";
pub const COPY_BYPASS_ACTIVE: &str = "补偿已旁路";
pub const COPY_BYPASS_INACTIVE: &str = "补偿生效中";
pub const COPY_AB_SLOT_A: &str = "对比槽位：甲";
pub const COPY_AB_SLOT_B: &str = "对比槽位：乙";
pub const COPY_ACTION_RESET: &str = "重置补偿参数";
pub const COPY_TARGET_HARMAN: &str = "哈曼包耳参考";
pub const COPY_TARGET_DIFFUSE: &str = "扩散场参考";
pub const COPY_TARGET_FLAT: &str = "平直监听参考";
pub const COPY_TARGET_CUSTOM: &str = "自定义曲线";
pub const COPY_FILTER_PEAK: &str = "峰值滤波";
pub const COPY_FILTER_LOW_SHELF: &str = "低架滤波";
pub const COPY_FILTER_HIGH_SHELF: &str = "高架滤波";
pub const COPY_FILTER_LOW_PASS: &str = "低通滤波";
pub const COPY_FILTER_HIGH_PASS: &str = "高通滤波";
pub const COPY_HEADROOM_SAFE: &str = "余量充足";
pub const COPY_HEADROOM_WARN: &str = "余量偏低";
pub const COPY_HEADROOM_CRIT: &str = "存在削波风险";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_PROFILE_LABEL,
    COPY_TARGET_LABEL,
    COPY_CURVE_SECTION,
    COPY_LEGEND_COMP,
    COPY_LEGEND_TARGET,
    COPY_PREAMP_LABEL,
    COPY_HEADROOM_LABEL,
    COPY_BANDS_SECTION,
    COPY_COL_BAND,
    COPY_COL_KIND,
    COPY_COL_FREQ,
    COPY_COL_GAIN,
    COPY_COL_Q,
    COPY_COL_STATE,
    COPY_EMPTY_BANDS,
    COPY_BAND_ENABLED,
    COPY_BAND_DISABLED,
    COPY_BYPASS_ACTIVE,
    COPY_BYPASS_INACTIVE,
    COPY_AB_SLOT_A,
    COPY_AB_SLOT_B,
    COPY_ACTION_RESET,
    COPY_TARGET_HARMAN,
    COPY_TARGET_DIFFUSE,
    COPY_TARGET_FLAT,
    COPY_TARGET_CUSTOM,
    COPY_FILTER_PEAK,
    COPY_FILTER_LOW_SHELF,
    COPY_FILTER_HIGH_SHELF,
    COPY_FILTER_LOW_PASS,
    COPY_FILTER_HIGH_PASS,
    COPY_HEADROOM_SAFE,
    COPY_HEADROOM_WARN,
    COPY_HEADROOM_CRIT,
];

#[must_use]
pub const fn target_curve_label(target: HeadphoneTargetCurveKind) -> &'static str {
    match target {
        HeadphoneTargetCurveKind::HarmanOverEar => COPY_TARGET_HARMAN,
        HeadphoneTargetCurveKind::DiffuseField => COPY_TARGET_DIFFUSE,
        HeadphoneTargetCurveKind::StudioFlat => COPY_TARGET_FLAT,
        HeadphoneTargetCurveKind::Custom => COPY_TARGET_CUSTOM,
    }
}

#[must_use]
pub const fn filter_kind_label(kind: HeadphoneFilterKind) -> &'static str {
    match kind {
        HeadphoneFilterKind::Peak => COPY_FILTER_PEAK,
        HeadphoneFilterKind::LowShelf => COPY_FILTER_LOW_SHELF,
        HeadphoneFilterKind::HighShelf => COPY_FILTER_HIGH_SHELF,
        HeadphoneFilterKind::LowPass => COPY_FILTER_LOW_PASS,
        HeadphoneFilterKind::HighPass => COPY_FILTER_HIGH_PASS,
    }
}

#[must_use]
pub const fn bypass_status_label(bypass: bool) -> &'static str {
    if bypass {
        COPY_BYPASS_ACTIVE
    } else {
        COPY_BYPASS_INACTIVE
    }
}

#[must_use]
pub const fn ab_slot_label(ab_slot_b: bool) -> &'static str {
    if ab_slot_b {
        COPY_AB_SLOT_B
    } else {
        COPY_AB_SLOT_A
    }
}

#[must_use]
pub const fn headroom_status_label(severity: HeadroomSeverity) -> &'static str {
    match severity {
        HeadroomSeverity::Safe => COPY_HEADROOM_SAFE,
        HeadroomSeverity::Warning => COPY_HEADROOM_WARN,
        HeadroomSeverity::Critical => COPY_HEADROOM_CRIT,
    }
}

#[must_use]
pub fn format_freq_hz(freq_hz: f32) -> String {
    let val = if freq_hz.is_finite() {
        freq_hz.clamp(20.0, 20_000.0)
    } else {
        1_000.0
    };
    if val >= 1_000.0 {
        format!("{:.1} 千赫兹", val / 1_000.0)
    } else {
        format!("{val:.0} 赫兹")
    }
}

#[must_use]
pub fn format_gain_db(gain_db: f32) -> String {
    let val = if gain_db.is_finite() {
        gain_db.clamp(-24.0, 18.0)
    } else {
        0.0
    };
    format!("{val:+.1} 分贝")
}

#[must_use]
pub fn format_preamp_db(preamp_db: f32) -> String {
    let val = if preamp_db.is_finite() {
        preamp_db.clamp(-24.0, 0.0)
    } else {
        0.0
    };
    format!("{val:.1} 分贝")
}

#[must_use]
pub fn format_headroom_db(headroom_db: f32) -> String {
    let val = if headroom_db.is_finite() {
        headroom_db.clamp(-12.0, 24.0)
    } else {
        0.0
    };
    format!("{val:.2} 分贝")
}

#[must_use]
pub fn format_q_factor(q: f32) -> String {
    let val = if q.is_finite() {
        q.clamp(0.1, 20.0)
    } else {
        1.0
    };
    format!("{val:.2}")
}

#[must_use]
pub fn format_band_count(enabled: usize, total: usize) -> String {
    format!("启用 {enabled}/{total} 段")
}
