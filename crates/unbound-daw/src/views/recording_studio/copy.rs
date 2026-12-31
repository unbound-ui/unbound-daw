pub const COPY_STUDIO_TITLE: &str = "商业级录音与拼轨工作台";
pub const COPY_PUNCH_SECTION: &str = "自动穿插与节拍器";
pub const COPY_AUTO_PUNCH_IN: &str = "自动穿入";
pub const COPY_AUTO_PUNCH_OUT: &str = "自动穿出";
pub const COPY_PRE_ROLL: &str = "预滚动";
pub const COPY_POST_ROLL: &str = "后滚动";
pub const COPY_COUNT_IN: &str = "预备拍";
pub const COPY_METRONOME_LABEL: &str = "节拍器音色";
pub const COPY_METRONOME_WOODBLOCK: &str = "木鱼";
pub const COPY_METRONOME_CLICK: &str = "电子节拍";
pub const COPY_METRONOME_RIMSHOT: &str = "边击";

pub const COPY_PHASE_IDLE: &str = "待机";
pub const COPY_PHASE_ARMED: &str = "录音待命";
pub const COPY_PHASE_COUNT_IN: &str = "预备拍中";
pub const COPY_PHASE_PRE_ROLL: &str = "预滚动中";
pub const COPY_PHASE_PUNCH_WAIT: &str = "等待穿入";
pub const COPY_PHASE_RECORDING: &str = "正在录音";
pub const COPY_PHASE_POST_ROLL: &str = "后滚动中";
pub const COPY_PHASE_FINALIZING: &str = "正在封存";

pub const COPY_TUNER_SECTION: &str = "输入调音表与监听路由";
pub const COPY_MONITOR_OFF: &str = "关闭监听";
pub const COPY_MONITOR_IN: &str = "直通监听";
pub const COPY_MONITOR_AUTO: &str = "自动监听";
pub const COPY_MONITOR_HW_BYPASS: &str = "硬件直通";
pub const COPY_HPF_ANTI_POP: &str = "防喷麦滤波";
pub const COPY_SOFT_CLIP_GUARD: &str = "防削波保护";
pub const COPY_CLIP_ALERT: &str = "输入削波告警";
pub const COPY_CLIP_SAFE: &str = "电平安全";

pub const COPY_COMPING_SECTION: &str = "快速扫选拼轨画布";
pub const COPY_COMP_ALT_A: &str = "拼轨方案甲";
pub const COPY_COMP_ALT_B: &str = "拼轨方案乙";
pub const COPY_COMP_ALT_C: &str = "拼轨方案丙";
pub const COPY_ZERO_CROSS_SNAP: &str = "零交叉吸附";
pub const COPY_TOGGLE_ON: &str = "开";
pub const COPY_TOGGLE_OFF: &str = "关";
pub const COPY_SEAM_FADE_LABEL: &str = "接缝淡化";
pub const COPY_CURVE_EQUAL_POWER: &str = "等功率曲线";
pub const COPY_CURVE_LINEAR: &str = "线性曲线";
pub const COPY_CURVE_SCURVE: &str = "平滑曲线";
pub const COPY_CURVE_LOG: &str = "对数曲线";

pub const COPY_POOL_SECTION: &str = "录音素材池";
pub const COPY_POOL_UNDO_TAKE: &str = "撤消上遍录音";
pub const COPY_POOL_RESTORE: &str = "恢复素材";
pub const COPY_POOL_PURGE_ARM: &str = "清理未用素材";
pub const COPY_POOL_PURGE_CONFIRM: &str = "确认彻底清理";
pub const COPY_POOL_IN_USE: &str = "引用中";
pub const COPY_POOL_TRASHED: &str = "回收站";
pub const COPY_POOL_UNUSED: &str = "未引用";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_STUDIO_TITLE,
    COPY_PUNCH_SECTION,
    COPY_AUTO_PUNCH_IN,
    COPY_AUTO_PUNCH_OUT,
    COPY_PRE_ROLL,
    COPY_POST_ROLL,
    COPY_COUNT_IN,
    COPY_METRONOME_LABEL,
    COPY_METRONOME_WOODBLOCK,
    COPY_METRONOME_CLICK,
    COPY_METRONOME_RIMSHOT,
    COPY_PHASE_IDLE,
    COPY_PHASE_ARMED,
    COPY_PHASE_COUNT_IN,
    COPY_PHASE_PRE_ROLL,
    COPY_PHASE_PUNCH_WAIT,
    COPY_PHASE_RECORDING,
    COPY_PHASE_POST_ROLL,
    COPY_PHASE_FINALIZING,
    COPY_TUNER_SECTION,
    COPY_MONITOR_OFF,
    COPY_MONITOR_IN,
    COPY_MONITOR_AUTO,
    COPY_MONITOR_HW_BYPASS,
    COPY_HPF_ANTI_POP,
    COPY_SOFT_CLIP_GUARD,
    COPY_CLIP_ALERT,
    COPY_CLIP_SAFE,
    COPY_COMPING_SECTION,
    COPY_COMP_ALT_A,
    COPY_COMP_ALT_B,
    COPY_COMP_ALT_C,
    COPY_ZERO_CROSS_SNAP,
    COPY_TOGGLE_ON,
    COPY_TOGGLE_OFF,
    COPY_SEAM_FADE_LABEL,
    COPY_CURVE_EQUAL_POWER,
    COPY_CURVE_LINEAR,
    COPY_CURVE_SCURVE,
    COPY_CURVE_LOG,
    COPY_POOL_SECTION,
    COPY_POOL_UNDO_TAKE,
    COPY_POOL_RESTORE,
    COPY_POOL_PURGE_ARM,
    COPY_POOL_PURGE_CONFIRM,
    COPY_POOL_IN_USE,
    COPY_POOL_TRASHED,
    COPY_POOL_UNUSED,
];

#[must_use]
pub fn format_cents_zh(cents: f32) -> String {
    let clamped = if cents.is_finite() {
        cents.clamp(-50.0, 50.0)
    } else {
        0.0
    };
    format!("{clamped:+.1} 音分")
}

#[must_use]
pub fn format_freq_zh(freq_hz: f32) -> String {
    let clean = if freq_hz.is_finite() && freq_hz > 0.0 {
        freq_hz
    } else {
        440.0
    };
    format!("{clean:.1} 赫兹")
}

#[must_use]
pub fn format_seam_ms_zh(ms: f32) -> String {
    let clean = if ms.is_finite() {
        ms.clamp(0.0, 100.0)
    } else {
        10.0
    };
    format!("{clean:.1} 毫秒")
}

#[must_use]
pub fn format_peak_dbfs_zh(dbfs: f32) -> String {
    let clean = if dbfs.is_finite() {
        dbfs.clamp(-96.0, 6.0)
    } else {
        -60.0
    };
    format!("{clean:.1} 分贝")
}
