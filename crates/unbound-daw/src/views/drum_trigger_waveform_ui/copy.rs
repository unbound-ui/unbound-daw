pub const COPY_ACC_ROOT: &str = "鼓组瞬态波形与多麦相位工作台";
pub const COPY_ACC_CANVAS: &str = "实时波形瞬态触发画布、动态阈值防抖区间、串音频谱与相位相关仪";
pub const COPY_VIEW_TITLE: &str = "鼓组瞬态波形与相位监控";
pub const COPY_VIEW_SUBTITLE: &str = "原声干轨 · 替换瞬态叠加 · 串音抑制 · 亚采样对齐";

pub const COPY_WAVEFORM_TITLE: &str = "实时波形瞬态触发画布";
pub const COPY_LEGEND_DRY: &str = "原声包络";
pub const COPY_LEGEND_REPLACED: &str = "替换瞬态";
pub const COPY_LEGEND_VALID_HIT: &str = "有效触发";
pub const COPY_LEGEND_SUPPRESSED: &str = "已抑制串音";
pub const COPY_LEGEND_THRESHOLD: &str = "瞬态阈值";
pub const COPY_LEGEND_GUARD: &str = "防抖保护窗";
pub const COPY_EMPTY_WAVEFORM_HINT: &str =
    "当前等待鼓组音频输入，检测到瞬态后将实时呈现波形与触发标记";
pub const COPY_DRAG_HINT: &str = "可上下拖拽瞬态阈值线，或左右拖拽防抖保护窗右边界实时微调";

pub const COPY_THRESHOLD_LABEL: &str = "瞬态阈值";
pub const COPY_HYSTERESIS_LABEL: &str = "滞回带";
pub const COPY_RETRIGGER_GUARD_LABEL: &str = "防抖保护窗";
pub const COPY_TRIGGER_SUMMARY_LABEL: &str = "触发统计";

pub const COPY_BLEED_TITLE: &str = "三频段串音抑制";
pub const COPY_BLEED_ACTIVE: &str = "串音抑制：已开启";
pub const COPY_BLEED_BYPASSED: &str = "串音抑制：已旁通";
pub const COPY_BLEED_STATUS_GATING: &str = "门控衰减中";
pub const COPY_BLEED_STATUS_STANDBY: &str = "实时监听中";
pub const COPY_BLEED_STATUS_OFF: &str = "已旁通";
pub const COPY_BAND_LOW: &str = "低频段 · 底鼓串音";
pub const COPY_BAND_MID: &str = "中频段 · 鼓腔主体";
pub const COPY_BAND_HIGH: &str = "高频段 · 镲片串音";
pub const COPY_BLEED_FLOOR_LABEL: &str = "侧链串音基底";
pub const COPY_BLEED_CONFIDENCE_LABEL: &str = "抑制置信度";
pub const COPY_BLEED_REJECTION_LABEL: &str = "综合门控衰减";

pub const COPY_PHASE_TITLE: &str = "多麦相位相关仪";
pub const COPY_PHASE_CORRELATION_LABEL: &str = "相位相关度";
pub const COPY_SUBSAMPLE_ALIGN_LABEL: &str = "亚采样对齐";
pub const COPY_PHASE_MODE_LABEL: &str = "对齐模式";
pub const COPY_PHASE_AXIS_NEG: &str = "反相";
pub const COPY_PHASE_AXIS_ZERO: &str = "正交";
pub const COPY_PHASE_AXIS_POS: &str = "同相";

pub const COPY_PHASE_LOCKED: &str = "相位已锁定";
pub const COPY_PHASE_TRACKING: &str = "自动对齐中";
pub const COPY_PHASE_INVERTED_WARN: &str = "反相告警";
pub const COPY_PHASE_BYPASSED: &str = "已旁通";

pub const COPY_MODE_AUTO: &str = "自动互相关";
pub const COPY_MODE_MANUAL: &str = "手动微调";
pub const COPY_MODE_DISABLED: &str = "已旁通";

pub const COPY_PIECE_KICK: &str = "底鼓主麦";
pub const COPY_PIECE_SNARE_TOP: &str = "军鼓顶麦";
pub const COPY_PIECE_SNARE_BOTTOM: &str = "军鼓底麦";
pub const COPY_PIECE_RACK_TOM: &str = "高位嗵鼓";
pub const COPY_PIECE_FLOOR_TOM: &str = "落地嗵鼓";
pub const COPY_PIECE_OVERHEAD: &str = "吊麦总轨";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_WAVEFORM_TITLE,
    COPY_LEGEND_DRY,
    COPY_LEGEND_REPLACED,
    COPY_LEGEND_VALID_HIT,
    COPY_LEGEND_SUPPRESSED,
    COPY_LEGEND_THRESHOLD,
    COPY_LEGEND_GUARD,
    COPY_EMPTY_WAVEFORM_HINT,
    COPY_DRAG_HINT,
    COPY_THRESHOLD_LABEL,
    COPY_HYSTERESIS_LABEL,
    COPY_RETRIGGER_GUARD_LABEL,
    COPY_TRIGGER_SUMMARY_LABEL,
    COPY_BLEED_TITLE,
    COPY_BLEED_ACTIVE,
    COPY_BLEED_BYPASSED,
    COPY_BLEED_STATUS_GATING,
    COPY_BLEED_STATUS_STANDBY,
    COPY_BLEED_STATUS_OFF,
    COPY_BAND_LOW,
    COPY_BAND_MID,
    COPY_BAND_HIGH,
    COPY_BLEED_FLOOR_LABEL,
    COPY_BLEED_CONFIDENCE_LABEL,
    COPY_BLEED_REJECTION_LABEL,
    COPY_PHASE_TITLE,
    COPY_PHASE_CORRELATION_LABEL,
    COPY_SUBSAMPLE_ALIGN_LABEL,
    COPY_PHASE_MODE_LABEL,
    COPY_PHASE_AXIS_NEG,
    COPY_PHASE_AXIS_ZERO,
    COPY_PHASE_AXIS_POS,
    COPY_PHASE_LOCKED,
    COPY_PHASE_TRACKING,
    COPY_PHASE_INVERTED_WARN,
    COPY_PHASE_BYPASSED,
    COPY_MODE_AUTO,
    COPY_MODE_MANUAL,
    COPY_MODE_DISABLED,
    COPY_PIECE_KICK,
    COPY_PIECE_SNARE_TOP,
    COPY_PIECE_SNARE_BOTTOM,
    COPY_PIECE_RACK_TOM,
    COPY_PIECE_FLOOR_TOM,
    COPY_PIECE_OVERHEAD,
];

#[must_use]
pub fn format_db_zh(db: f32) -> String {
    let clamped = if db.is_finite() {
        db.clamp(-96.0, 12.0)
    } else {
        -60.0
    };
    format!("{clamped:.1} 分贝")
}

#[must_use]
pub fn format_ms_zh(ms: f32) -> String {
    let clamped = if ms.is_finite() {
        ms.clamp(0.0, 5000.0)
    } else {
        0.0
    };
    format!("{clamped:.1} 毫秒")
}

#[must_use]
pub fn format_axis_time_zh(ms: f32) -> String {
    let clamped = if ms.is_finite() {
        ms.clamp(0.0, 5000.0)
    } else {
        0.0
    };
    format!("{} 毫秒", clamped.round() as i32)
}

#[must_use]
pub fn format_axis_db_zh(db: f32) -> String {
    let clamped = if db.is_finite() {
        db.clamp(-60.0, 0.0)
    } else {
        -60.0
    };
    format!("{}", clamped.round() as i32)
}

#[must_use]
pub fn format_trigger_counts_zh(valid_hits: usize, suppressed_hits: usize) -> String {
    format!("命中 {valid_hits} · 已抑制 {suppressed_hits}")
}

#[must_use]
pub fn format_header_piece_badge(
    piece_zh: &str,
    valid_hits: usize,
    suppressed_hits: usize,
) -> String {
    format!("{piece_zh} · 有效 {valid_hits} · 已抑制 {suppressed_hits}")
}

#[must_use]
pub fn format_band_readout_zh(energy_db: f32, attenuation_db: f32) -> String {
    let energy = if energy_db.is_finite() {
        energy_db.clamp(-60.0, 0.0)
    } else {
        -60.0
    };
    let atten = if attenuation_db.is_finite() {
        attenuation_db.clamp(-48.0, 0.0)
    } else {
        0.0
    };
    format!("能量 {energy:.1} 分贝 · 衰减 {atten:.1} 分贝")
}

#[must_use]
pub fn format_correlation_zh(corr: f32) -> String {
    let clamped = if corr.is_finite() {
        corr.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    if clamped >= 0.005 {
        format!("+{clamped:.2}")
    } else if clamped <= -0.005 {
        format!("{clamped:.2}")
    } else {
        "0.00".to_string()
    }
}

#[must_use]
pub fn format_subsample_delay_zh(delay_ms: f32, delay_samples: f32) -> String {
    let ms = if delay_ms.is_finite() {
        delay_ms.clamp(-20.0, 20.0)
    } else {
        0.0
    };
    let samples = if delay_samples.is_finite() {
        delay_samples.clamp(-960.0, 960.0)
    } else {
        0.0
    };
    let ms_sign = if ms >= 0.005 { "+" } else { "" };
    let sp_sign = if samples >= 0.005 { "+" } else { "" };
    format!("{ms_sign}{ms:.2} 毫秒 / {sp_sign}{samples:.2} 采样点")
}

#[must_use]
pub fn format_percent_zh(norm: f32) -> String {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{}%", (clamped * 100.0).round() as i32)
}

#[must_use]
pub fn format_velocity_zh(velocity: u8) -> String {
    format!("力 {}", velocity.clamp(1, 127))
}
