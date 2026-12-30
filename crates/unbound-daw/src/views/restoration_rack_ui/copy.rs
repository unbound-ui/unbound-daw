pub const TITLE_PANEL: &str = "音频修复机架与批处理";
pub const SECTION_MODULES: &str = "四合一修复机架";
pub const SECTION_FINGERPRINT: &str = "噪声指纹采集";
pub const SECTION_BATCH_CHAIN: &str = "批处理修复链";
pub const SECTION_HISTORY_STACK: &str = "修复历史栈";

pub const MODULE_DECLICK_TITLE: &str = "去咔嗒与炒豆声";
pub const MODULE_DECLIP_TITLE: &str = "去削波修复";
pub const MODULE_DEHUM_TITLE: &str = "交流哼声消除";
pub const MODULE_DENOISE_TITLE: &str = "频谱智能降噪";

pub const PARAM_SENSITIVITY: &str = "灵敏度";
pub const PARAM_TRANSIENT_PROTECT: &str = "瞬态保护";
pub const PARAM_CLIP_THRESHOLD: &str = "削波阈值";
pub const PARAM_HEADROOM: &str = "余量回退";
pub const PARAM_HUM_BASE_FREQ: &str = "工频基频";
pub const PARAM_HUM_DEPTH: &str = "陷波深度";
pub const PARAM_DENOISE_REDUCTION: &str = "降噪深度";
pub const PARAM_FREQ_SMOOTH: &str = "频带平滑";

pub const LABEL_GAIN_REDUCTION: &str = "实时衰减";
pub const LABEL_EVENTS_COUNT: &str = "已修复";
pub const STATUS_ENABLED: &str = "启用";
pub const STATUS_BYPASSED: &str = "旁路";

pub const PHASE_IDLE: &str = "待采集";
pub const PHASE_SELECTING: &str = "框选纯噪段";
pub const PHASE_LEARNING: &str = "学习中";
pub const PHASE_READY: &str = "指纹就绪";

pub const HINT_IDLE: &str = "请先在波形中框选纯底噪片段，再开始学习噪声轮廓";
pub const HINT_SELECTING: &str = "已进入选区引导，请确认纯噪声片段后点击开始学习";
pub const HINT_LEARNING: &str = "正在统计各频带长时噪声功率谱，请保持播放纯噪段";
pub const HINT_READY: &str = "噪声指纹已锁定，可直接开启频谱智能降噪或重采样";

pub const ACTION_START_LEARN: &str = "开始学习噪声";
pub const ACTION_STOP_LEARN: &str = "结束学习";
pub const ACTION_CLEAR_FINGERPRINT: &str = "清除指纹";
pub const ACTION_RUN_BATCH: &str = "运行批处理链";
pub const ACTION_UNDO: &str = "撤销";
pub const ACTION_REDO: &str = "重做";

pub const METRIC_SNR_IMPROVEMENT: &str = "信噪比改善";
pub const METRIC_TRANSIENT_PRESERVATION: &str = "瞬态保留率";
pub const LABEL_ACTIVE_PRESET: &str = "当前预设";
pub const LABEL_EMPTY_HISTORY: &str = "暂无修复历史记录";
pub const LABEL_CURRENT_STEP: &str = "当前";

pub const PRESET_VINYL_CLEANUP: &str = "黑胶老唱片去噪去咔嗒";
pub const PRESET_CLIP_RESCUE: &str = "爆音过载抢救";
pub const PRESET_HUM_50HZ: &str = "50赫兹交流电哼声清除";
pub const PRESET_DIALOGUE_CLEAN: &str = "室内对话底噪净化";
pub const PRESET_LIVE_TRANSIENT: &str = "现场录音瞬态异响擦除";
pub const PRESET_FEEDBACK_NOTCH: &str = "高频啸叫谐波剔除";

pub const HISTORY_STEP_INIT: &str = "载入原始音频素材";
pub const HISTORY_STEP_LEARN_NOISE: &str = "采集室内底噪指纹轮廓";
pub const HISTORY_STEP_DECLICK_PASS: &str = "黑胶脉冲咔嗒自动修复";
pub const HISTORY_STEP_DEHUM_PASS: &str = "消除工频交流哼声与谐波";
pub const HISTORY_STEP_DENOISE_PASS: &str = "频谱智能宽带底噪抑制";
pub const HISTORY_STEP_BATCH_RUN: &str = "执行批处理修复链";

pub const SEMANTIC_ROOT_DESC: &str = "四合一音频修复机架、噪声指纹采集与修复历史面板";
pub const SEMANTIC_SURFACE_DESC: &str = "音频修复机架控制与状态绘制画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    TITLE_PANEL,
    SECTION_MODULES,
    SECTION_FINGERPRINT,
    SECTION_BATCH_CHAIN,
    SECTION_HISTORY_STACK,
    MODULE_DECLICK_TITLE,
    MODULE_DECLIP_TITLE,
    MODULE_DEHUM_TITLE,
    MODULE_DENOISE_TITLE,
    PARAM_SENSITIVITY,
    PARAM_TRANSIENT_PROTECT,
    PARAM_CLIP_THRESHOLD,
    PARAM_HEADROOM,
    PARAM_HUM_BASE_FREQ,
    PARAM_HUM_DEPTH,
    PARAM_DENOISE_REDUCTION,
    PARAM_FREQ_SMOOTH,
    LABEL_GAIN_REDUCTION,
    LABEL_EVENTS_COUNT,
    STATUS_ENABLED,
    STATUS_BYPASSED,
    PHASE_IDLE,
    PHASE_SELECTING,
    PHASE_LEARNING,
    PHASE_READY,
    HINT_IDLE,
    HINT_SELECTING,
    HINT_LEARNING,
    HINT_READY,
    ACTION_START_LEARN,
    ACTION_STOP_LEARN,
    ACTION_CLEAR_FINGERPRINT,
    ACTION_RUN_BATCH,
    ACTION_UNDO,
    ACTION_REDO,
    METRIC_SNR_IMPROVEMENT,
    METRIC_TRANSIENT_PRESERVATION,
    LABEL_ACTIVE_PRESET,
    LABEL_EMPTY_HISTORY,
    LABEL_CURRENT_STEP,
    PRESET_VINYL_CLEANUP,
    PRESET_CLIP_RESCUE,
    PRESET_HUM_50HZ,
    PRESET_DIALOGUE_CLEAN,
    PRESET_LIVE_TRANSIENT,
    PRESET_FEEDBACK_NOTCH,
    HISTORY_STEP_INIT,
    HISTORY_STEP_LEARN_NOISE,
    HISTORY_STEP_DECLICK_PASS,
    HISTORY_STEP_DEHUM_PASS,
    HISTORY_STEP_DENOISE_PASS,
    HISTORY_STEP_BATCH_RUN,
    SEMANTIC_ROOT_DESC,
    SEMANTIC_SURFACE_DESC,
];

pub fn format_db_signed(db: f32) -> String {
    let safe = if db.is_finite() { db } else { 0.0 };
    if safe > 0.05 {
        format!("+{safe:.1}分贝")
    } else if safe < -0.05 {
        format!("{safe:.1}分贝")
    } else {
        "0.0分贝".to_string()
    }
}

pub fn format_reduction_db(db: f32) -> String {
    let safe = if db.is_finite() { db.abs() } else { 0.0 };
    if safe < 0.05 {
        "0.0分贝".to_string()
    } else {
        format!("-{safe:.1}分贝")
    }
}

pub fn format_percent_zh(value_pct: f32) -> String {
    let safe = if value_pct.is_finite() {
        value_pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{safe:.0}%")
}

pub fn format_norm_percent_zh(norm: f32) -> String {
    let safe = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{:.0}%", safe * 100.0)
}

pub fn format_activity_count_zh(count: u32) -> String {
    format!("{LABEL_EVENTS_COUNT} {count}处")
}
