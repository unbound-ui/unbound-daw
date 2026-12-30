pub const COPY_CANVAS_TITLE: &str = "四层拟音对位时间线";
pub const COPY_CANVAS_SUBTITLE: &str = "起音瞬态 · 主体质感 · 尾音空间 · 亚低频冲击";
pub const COPY_LAYER_ONSET: &str = "起音瞬态";
pub const COPY_LAYER_BODY: &str = "主体质感";
pub const COPY_LAYER_TAIL: &str = "尾音空间";
pub const COPY_LAYER_SUB_IMPACT: &str = "亚低频冲击";
pub const COPY_DEFAULT_ASSET_ONSET: &str = "金属撞针击发";
pub const COPY_DEFAULT_ASSET_BODY: &str = "重型腔体共鸣";
pub const COPY_DEFAULT_ASSET_TAIL: &str = "混凝土大厅尾迹";
pub const COPY_DEFAULT_ASSET_SUB: &str = "物理次声冲击波";
pub const COPY_TRANSIENT_SNAP: &str = "瞬态磁吸对齐";
pub const COPY_TRANSIENT_SNAP_ON: &str = "磁吸开";
pub const COPY_TRANSIENT_SNAP_OFF: &str = "磁吸关";
pub const COPY_SYNC_ANCHOR_LABEL: &str = "瞬态锚点";
pub const COPY_AUTO_PHASE_ALIGN: &str = "自动相位校准";
pub const COPY_COMPOSITE_PREVIEW_TITLE: &str = "合成总波形预览";
pub const COPY_SUB_SWEEP_LEGEND: &str = "亚低频频扫";
pub const COPY_AUDITION_COMPOSITE: &str = "试听合成";
pub const COPY_BTN_SOLO_FULL: &str = "独奏";
pub const COPY_BTN_MUTE_FULL: &str = "静音";
pub const COPY_BTN_POLARITY_FULL: &str = "相位反转";
pub const COPY_BTN_LOCK_FULL: &str = "种子锁定";
pub const COPY_BTN_SOLO_SHORT: &str = "独";
pub const COPY_BTN_MUTE_SHORT: &str = "静";
pub const COPY_BTN_POLARITY_SHORT: &str = "反";
pub const COPY_BTN_ALIGN_SHORT: &str = "校";
pub const COPY_BTN_LOCK_SHORT: &str = "锁";
pub const COPY_FADE_IN_LABEL: &str = "淡入";
pub const COPY_FADE_OUT_LABEL: &str = "淡出";
pub const COPY_TRUE_PEAK_LABEL: &str = "真峰值";
pub const COPY_LIMITER_GR_LABEL: &str = "限幅衰减";
pub const COPY_ACC_TIMELINE_ROOT: &str = "四层拟音叠加波形对位时间线画布";
pub const COPY_ACC_TIMELINE_CANVAS: &str = "拟音四层波形与合成包络绘制区";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_CANVAS_TITLE,
    COPY_CANVAS_SUBTITLE,
    COPY_LAYER_ONSET,
    COPY_LAYER_BODY,
    COPY_LAYER_TAIL,
    COPY_LAYER_SUB_IMPACT,
    COPY_DEFAULT_ASSET_ONSET,
    COPY_DEFAULT_ASSET_BODY,
    COPY_DEFAULT_ASSET_TAIL,
    COPY_DEFAULT_ASSET_SUB,
    COPY_TRANSIENT_SNAP,
    COPY_TRANSIENT_SNAP_ON,
    COPY_TRANSIENT_SNAP_OFF,
    COPY_SYNC_ANCHOR_LABEL,
    COPY_AUTO_PHASE_ALIGN,
    COPY_COMPOSITE_PREVIEW_TITLE,
    COPY_SUB_SWEEP_LEGEND,
    COPY_AUDITION_COMPOSITE,
    COPY_BTN_SOLO_FULL,
    COPY_BTN_MUTE_FULL,
    COPY_BTN_POLARITY_FULL,
    COPY_BTN_LOCK_FULL,
    COPY_BTN_SOLO_SHORT,
    COPY_BTN_MUTE_SHORT,
    COPY_BTN_POLARITY_SHORT,
    COPY_BTN_ALIGN_SHORT,
    COPY_BTN_LOCK_SHORT,
    COPY_FADE_IN_LABEL,
    COPY_FADE_OUT_LABEL,
    COPY_TRUE_PEAK_LABEL,
    COPY_LIMITER_GR_LABEL,
    COPY_ACC_TIMELINE_ROOT,
    COPY_ACC_TIMELINE_CANVAS,
];

#[must_use]
pub const fn default_layer_role_label(layer_index: u8) -> &'static str {
    match layer_index {
        0 => COPY_LAYER_ONSET,
        1 => COPY_LAYER_BODY,
        2 => COPY_LAYER_TAIL,
        _ => COPY_LAYER_SUB_IMPACT,
    }
}

#[must_use]
pub fn format_offset_ms_readout(offset_ms: f32) -> String {
    let v = if offset_ms.is_finite() {
        offset_ms.clamp(-250.0, 500.0)
    } else {
        0.0
    };
    if v >= 0.0 {
        format!("+{v:.2} 毫秒")
    } else {
        format!("{v:.2} 毫秒")
    }
}

#[must_use]
pub fn format_tick_ms_label(ms: f32) -> String {
    let v = if ms.is_finite() { ms } else { 0.0 };
    if (v - v.round()).abs() < 0.05 {
        format!("{:.0} 毫秒", v.round())
    } else {
        format!("{v:.1} 毫秒")
    }
}

#[must_use]
pub fn format_gain_db_readout(gain_db: f32) -> String {
    let v = if gain_db.is_finite() {
        gain_db.clamp(-60.0, 24.0)
    } else {
        0.0
    };
    if v <= -59.5 {
        COPY_BTN_MUTE_FULL.to_string()
    } else if v > 0.05 {
        format!("+{v:.1} 分贝")
    } else {
        format!("{v:.1} 分贝")
    }
}

#[must_use]
pub fn format_true_peak_readout(dbtp: f32) -> String {
    let v = if dbtp.is_finite() {
        dbtp.clamp(-60.0, 12.0)
    } else {
        -60.0
    };
    format!("{COPY_TRUE_PEAK_LABEL} {v:.1} 分贝")
}

#[must_use]
pub fn format_limiter_gr_readout(gr_db: f32) -> String {
    let v = if gr_db.is_finite() {
        gr_db.abs().clamp(0.0, 24.0)
    } else {
        0.0
    };
    format!("{COPY_LIMITER_GR_LABEL} -{v:.1} 分贝")
}
