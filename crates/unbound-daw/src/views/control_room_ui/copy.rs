pub const COPY_PANEL_TITLE: &str = "控制室监听中心";
pub const COPY_PANEL_SUBTITLE: &str = "四路等响度切听 · 四频段独听 · 对讲路由 · 响度标尺";
pub const COPY_SECTION_BIG_KNOB: &str = "主监听控制";
pub const COPY_SECTION_MONITOR_MATRIX: &str = "监听切听与诊断矩阵";
pub const COPY_SECTION_BAND_SOLO: &str = "四频段独听检查器";
pub const COPY_SECTION_TALKBACK: &str = "对讲控制与返听路由";
pub const COPY_SECTION_K_METER: &str = "专业响度标尺表";

pub const COPY_SLOT_SPEAKER_A: &str = "音箱 A";
pub const COPY_SLOT_SPEAKER_B: &str = "音箱 B";
pub const COPY_SLOT_SPEAKER_C: &str = "音箱 C";
pub const COPY_SLOT_HEADPHONES: &str = "耳机监听";

pub const COPY_BTN_DIM: &str = "压低";
pub const COPY_BTN_MUTE: &str = "静音";
pub const COPY_BTN_MONO: &str = "单声道";
pub const COPY_BTN_SIDE: &str = "差信号";
pub const COPY_BTN_POLARITY_L: &str = "左反相";
pub const COPY_BTN_SWAP_LR: &str = "互换声道";
pub const COPY_BTN_STEREO: &str = "立体声";
pub const COPY_BTN_TALKBACK: &str = "对讲开启";
pub const COPY_BTN_TALKBACK_IDLE: &str = "对讲待机";
pub const COPY_BTN_CLEAR_CLIP: &str = "清除削波";
pub const COPY_BTN_RESET_REF: &str = "复位参考";

pub const COPY_BAND_FULL: &str = "全频段";
pub const COPY_BAND_SUB: &str = "超低";
pub const COPY_BAND_LOW_MID: &str = "低中";
pub const COPY_BAND_HIGH_MID: &str = "中高";
pub const COPY_BAND_AIR: &str = "空气感";

pub const COPY_TB_MODE_MOMENTARY: &str = "瞬时对讲";
pub const COPY_TB_MODE_LATCH: &str = "锁定对讲";
pub const COPY_TB_MODE_AUTO_STOP: &str = "停止自动开启";

pub const COPY_CUE_TARGET_1: &str = "返听 1";
pub const COPY_CUE_TARGET_2: &str = "返听 2";
pub const COPY_CUE_TARGET_3: &str = "返听 3";
pub const COPY_CUE_TARGET_4: &str = "返听 4";

pub const COPY_K_SCALE_12: &str = "K-12 广播";
pub const COPY_K_SCALE_14: &str = "K-14 流行";
pub const COPY_K_SCALE_20: &str = "K-20 影院";

pub const COPY_KNOB_LABEL_MAIN: &str = "主监听音量";
pub const COPY_KNOB_HINT_GESTURE: &str = "上下拖拽调节 · Shift 精细 · 双击复位";
pub const COPY_STATUS_MUTED: &str = "已静音";
pub const COPY_STATUS_BYPASS_SAFE: &str = "导出母带自动旁路控制室";
pub const COPY_METER_CHANNEL_L: &str = "左声道";
pub const COPY_METER_CHANNEL_R: &str = "右声道";
pub const COPY_METER_CLIP_ALERT: &str = "削波警示";
pub const COPY_METER_CLIP_SAFE: &str = "峰值正常";
pub const COPY_METER_CORRELATION: &str = "立体声相关度";
pub const COPY_CROSSOVER_LABEL: &str = "分频点：120 赫兹 / 800 赫兹 / 4.0 千赫";

pub const COPY_ACC_ROOT: &str = "专业控制室监听矩阵工作台";
pub const COPY_ACC_BIG_KNOB: &str = "主监听大旋钮与电平状态画布";
pub const COPY_ACC_MATRIX: &str = "监听切听槽位、诊断按键与对讲控制画布";
pub const COPY_ACC_K_METER: &str = "专业双声道响度标尺与相位相关度画布";

pub const CONTROL_ROOM_UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_SECTION_BIG_KNOB,
    COPY_SECTION_MONITOR_MATRIX,
    COPY_SECTION_BAND_SOLO,
    COPY_SECTION_TALKBACK,
    COPY_SECTION_K_METER,
    COPY_SLOT_SPEAKER_A,
    COPY_SLOT_SPEAKER_B,
    COPY_SLOT_SPEAKER_C,
    COPY_SLOT_HEADPHONES,
    COPY_BTN_DIM,
    COPY_BTN_MUTE,
    COPY_BTN_MONO,
    COPY_BTN_SIDE,
    COPY_BTN_POLARITY_L,
    COPY_BTN_SWAP_LR,
    COPY_BTN_STEREO,
    COPY_BTN_TALKBACK,
    COPY_BTN_TALKBACK_IDLE,
    COPY_BTN_CLEAR_CLIP,
    COPY_BTN_RESET_REF,
    COPY_BAND_FULL,
    COPY_BAND_SUB,
    COPY_BAND_LOW_MID,
    COPY_BAND_HIGH_MID,
    COPY_BAND_AIR,
    COPY_TB_MODE_MOMENTARY,
    COPY_TB_MODE_LATCH,
    COPY_TB_MODE_AUTO_STOP,
    COPY_CUE_TARGET_1,
    COPY_CUE_TARGET_2,
    COPY_CUE_TARGET_3,
    COPY_CUE_TARGET_4,
    COPY_K_SCALE_12,
    COPY_K_SCALE_14,
    COPY_K_SCALE_20,
    COPY_KNOB_LABEL_MAIN,
    COPY_KNOB_HINT_GESTURE,
    COPY_STATUS_MUTED,
    COPY_STATUS_BYPASS_SAFE,
    COPY_METER_CHANNEL_L,
    COPY_METER_CHANNEL_R,
    COPY_METER_CLIP_ALERT,
    COPY_METER_CLIP_SAFE,
    COPY_METER_CORRELATION,
    COPY_CROSSOVER_LABEL,
    COPY_ACC_ROOT,
    COPY_ACC_BIG_KNOB,
    COPY_ACC_MATRIX,
    COPY_ACC_K_METER,
];

pub fn format_db_readout(db: f32, muted: bool) -> String {
    if muted || db <= -79.9 {
        "静音 -∞ dB".to_string()
    } else if db > 0.05 {
        format!("+{db:.1} dB")
    } else {
        format!("{db:.1} dB")
    }
}

pub fn format_trim_readout(trim_db: f32) -> String {
    if trim_db >= 0.05 {
        format!("配平 +{trim_db:.1} dB")
    } else if trim_db <= -0.05 {
        format!("配平 {trim_db:.1} dB")
    } else {
        "配平 0.0 dB".to_string()
    }
}

pub fn format_dim_status(effective_dim_db: f32, muted: bool) -> String {
    if muted {
        COPY_STATUS_MUTED.to_string()
    } else if effective_dim_db < -0.1 {
        format!("已压低 {effective_dim_db:.1} dB")
    } else {
        "监听电平正常".to_string()
    }
}

pub fn format_talkback_dim_readout(dim_db: f32, target_count: usize) -> String {
    format!("自动压低 {dim_db:.1} dB · 已选 {target_count} 路返听")
}

pub fn format_k_meter_readout(rms_k_l: f32, rms_k_r: f32, peak_dbfs: f32) -> String {
    format!("均值 {rms_k_l:+.1} / {rms_k_r:+.1} · 峰值 {peak_dbfs:.1} dB")
}

pub fn format_correlation_readout(correlation: f32) -> String {
    format!("相位相关度 {correlation:+.2}")
}
