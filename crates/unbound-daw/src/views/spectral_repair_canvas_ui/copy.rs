pub const TITLE_CANVAS: &str = "频谱修复画布";
pub const TOOL_RECTANGLE_SELECT: &str = "矩形选区";
pub const TOOL_FREE_LASSO: &str = "自由套索";
pub const TOOL_HARMONIC_COMB: &str = "谐波选区";
pub const TOOL_CLONE_STAMP: &str = "克隆印章";
pub const TOOL_BAND_AUDITION: &str = "频带试听";

pub const PREVIEW_REPAIRED: &str = "修复后";
pub const PREVIEW_ORIGINAL: &str = "修复前";
pub const PREVIEW_DIFFERENCE: &str = "差分热力";

pub const STACK_TITLE: &str = "修复操作栈";
pub const STATUS_ENABLED: &str = "启用";
pub const STATUS_BYPASSED: &str = "旁路";
pub const ACTION_UNDO: &str = "撤销";
pub const ACTION_REDO: &str = "重做";
pub const ACTION_APPLY_REPAIR: &str = "应用修复";

pub const OP_DECLICK: &str = "去咔嗒";
pub const OP_DECLIP: &str = "去削波";
pub const OP_DEHUM: &str = "去哼声";
pub const OP_SPECTRAL_DENOISE: &str = "频谱降噪";
pub const OP_ATTENUATION: &str = "衰减处理";
pub const METRIC_SNR_IMPROVEMENT: &str = "信噪比提升";
pub const LABEL_AXIS_FREQ: &str = "频率";
pub const LABEL_AXIS_TIME: &str = "时间";
pub const LABEL_EMPTY_STACK: &str = "暂无修复记录";
pub const SEMANTIC_ROOT_DESC: &str = "频谱修复画布与修复操作栈视图";
pub const SEMANTIC_SURFACE_DESC: &str = "对数频谱热力图与选区工具绘制区";

pub const UI_COPY_CATALOG: &[&str] = &[
    TITLE_CANVAS,
    TOOL_RECTANGLE_SELECT,
    TOOL_FREE_LASSO,
    TOOL_HARMONIC_COMB,
    TOOL_CLONE_STAMP,
    TOOL_BAND_AUDITION,
    PREVIEW_REPAIRED,
    PREVIEW_ORIGINAL,
    PREVIEW_DIFFERENCE,
    STACK_TITLE,
    STATUS_ENABLED,
    STATUS_BYPASSED,
    ACTION_UNDO,
    ACTION_REDO,
    ACTION_APPLY_REPAIR,
    OP_DECLICK,
    OP_DECLIP,
    OP_DEHUM,
    OP_SPECTRAL_DENOISE,
    OP_ATTENUATION,
    METRIC_SNR_IMPROVEMENT,
    LABEL_AXIS_FREQ,
    LABEL_AXIS_TIME,
    LABEL_EMPTY_STACK,
    SEMANTIC_ROOT_DESC,
    SEMANTIC_SURFACE_DESC,
];

pub fn format_freq_hz_zh(freq_hz: f32) -> String {
    let safe = if freq_hz.is_finite() {
        freq_hz.max(0.0)
    } else {
        0.0
    };
    if safe >= 1000.0 {
        let khz = safe / 1000.0;
        if (khz - khz.round()).abs() < 0.05 {
            format!("{:.0}千赫", khz.round())
        } else {
            format!("{khz:.1}千赫")
        }
    } else {
        format!("{safe:.0}赫兹")
    }
}

pub fn format_time_secs_zh(secs: f32) -> String {
    let safe = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
    if safe >= 60.0 {
        let mins = (safe / 60.0).floor() as u32;
        let rem = safe - (mins as f32) * 60.0;
        format!("{mins}分{rem:.1}秒")
    } else {
        format!("{safe:.1}秒")
    }
}

pub fn format_db_signed(db: f32) -> String {
    let safe = if db.is_finite() { db } else { 0.0 };
    if safe > 0.05 {
        format!("+{safe:.1} dB")
    } else if safe < -0.05 {
        format!("{safe:.1} dB")
    } else {
        "0.0 dB".to_string()
    }
}
