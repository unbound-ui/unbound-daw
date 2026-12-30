pub const COPY_ACC_ROOT: &str = "四唱盘分轨混音与演出控台工作区";
pub const COPY_ACC_CANVAS: &str = "四唱盘混音台、分轨隔离推子与打击垫演出画布";

pub const COPY_VIEW_TITLE: &str = "分轨混音与演出控台";
pub const COPY_VIEW_SUBTITLE: &str = "四唱盘隔离均衡 · 实时分轨 · 打击垫与节拍效果";

pub const COPY_SECTION_MIXER: &str = "四通道混音台";
pub const COPY_SECTION_CROSSFADER: &str = "交叉推子与过渡曲线";
pub const COPY_SECTION_STEMS: &str = "实时四分轨隔离";
pub const COPY_SECTION_BEAT_FX: &str = "节拍同步演出效果";
pub const COPY_SECTION_PADS: &str = "八键演出打击垫";

pub const COPY_DECK_A: &str = "唱盘 A";
pub const COPY_DECK_B: &str = "唱盘 B";
pub const COPY_DECK_C: &str = "唱盘 C";
pub const COPY_DECK_D: &str = "唱盘 D";

pub const COPY_DECK_SHORT_A: &str = "A";
pub const COPY_DECK_SHORT_B: &str = "B";
pub const COPY_DECK_SHORT_C: &str = "C";
pub const COPY_DECK_SHORT_D: &str = "D";

pub const COPY_TRIM_LABEL: &str = "增益";
pub const COPY_EQ_HIGH: &str = "高频";
pub const COPY_EQ_MID: &str = "中频";
pub const COPY_EQ_LOW: &str = "低频";
pub const COPY_EQ_KILL_SHORT: &str = "绝";
pub const COPY_FILTER_LABEL: &str = "滤波";
pub const COPY_FILTER_LPF: &str = "低通";
pub const COPY_FILTER_BYPASS: &str = "直通";
pub const COPY_FILTER_HPF: &str = "高通";
pub const COPY_FADER_LABEL: &str = "音量";
pub const COPY_ASSIGN_A: &str = "A";
pub const COPY_ASSIGN_THRU: &str = "直";
pub const COPY_ASSIGN_B: &str = "B";
pub const COPY_PFL_CUE: &str = "PFL";
pub const COPY_METER_L: &str = "L";
pub const COPY_METER_R: &str = "R";

pub const COPY_CURVE_LINEAR: &str = "线性过渡";
pub const COPY_CURVE_CONST_POWER: &str = "等功率";
pub const COPY_CURVE_FAST_CUT: &str = "快切搓盘";
pub const COPY_CURVE_CENTER_DIP: &str = "中点衰减";

pub const COPY_STEM_DRUMS: &str = "鼓组";
pub const COPY_STEM_BASS: &str = "贝斯";
pub const COPY_STEM_VOCALS: &str = "人声";
pub const COPY_STEM_OTHER: &str = "器乐";
pub const COPY_STEM_KILL: &str = "静音";
pub const COPY_STEM_FX_SEND: &str = "FX";
pub const COPY_STEM_LOSSLESS_BADGE: &str = "无损相加重建";

pub const COPY_PAD_MODE_HOT_CUE: &str = "热触发点";
pub const COPY_PAD_MODE_LOOP_ROLL: &str = "循环滚奏";
pub const COPY_PAD_MODE_BEAT_JUMP: &str = "节拍跳转";
pub const COPY_PAD_MODE_STEM_FX: &str = "分轨效果";

pub const COPY_FX_BYPASS: &str = "旁通";
pub const COPY_FX_ACTIVE: &str = "启用";
pub const COPY_FX_ECHO: &str = "节拍回声";
pub const COPY_FX_ROLL: &str = "节拍滚奏";
pub const COPY_FX_GATE: &str = "断奏门限";
pub const COPY_FX_FLANGER: &str = "同步镶边";
pub const COPY_FX_REVERB: &str = "空间混响";
pub const COPY_FX_WET_LABEL: &str = "干湿比";
pub const COPY_FX_DIV_LABEL: &str = "分拍";

pub const COPY_CUE_MASTER_MIX: &str = "预听/主输出";
pub const COPY_AUTO_TRANSITION_IDLE: &str = "自动过渡";
pub const COPY_AUTO_TRANSITION_ACTIVE: &str = "过渡进行中";
pub const COPY_TRANS_BASS_SWAP: &str = "低频互换";
pub const COPY_TRANS_ECHO_OUT: &str = "回声淡出";
pub const COPY_TRANS_STEM_DROP: &str = "人声清唱";
pub const COPY_TRANS_FILTER_SWEEP: &str = "滤波扫频";

pub const COPY_HOT_CUE_NAMES: [&str; 8] = [
    "前奏切入",
    "主歌人声",
    "铺垫抬升",
    "副歌爆发",
    "间奏碎拍",
    "人声清唱",
    "二次高潮",
    "尾奏收束",
];

pub const COPY_LOOP_ROLL_NAMES: [&str; 8] = [
    "1/16 滚奏",
    "1/8 滚奏",
    "1/4 滚奏",
    "1/2 滚奏",
    "1 拍滚奏",
    "2 拍滚奏",
    "4 拍滚奏",
    "8 拍滚奏",
];

pub const COPY_BEAT_JUMP_NAMES: [&str; 8] = [
    "回跳 16 拍",
    "回跳 8 拍",
    "回跳 4 拍",
    "回跳 1 拍",
    "前跳 1 拍",
    "前跳 4 拍",
    "前跳 8 拍",
    "前跳 16 拍",
];

pub const COPY_STEM_FX_NAMES: [&str; 8] = [
    "鼓组回声",
    "贝斯滤波",
    "人声混响",
    "器乐门限",
    "人声清唱",
    "纯伴奏切",
    "纯鼓独奏",
    "全轨还原",
];

pub const COPY_FX_DIV_LABELS: [&str; 6] = ["1/8", "1/4", "1/2", "1拍", "2拍", "4拍"];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_SECTION_MIXER,
    COPY_SECTION_CROSSFADER,
    COPY_SECTION_STEMS,
    COPY_SECTION_BEAT_FX,
    COPY_SECTION_PADS,
    COPY_DECK_A,
    COPY_DECK_B,
    COPY_DECK_C,
    COPY_DECK_D,
    COPY_TRIM_LABEL,
    COPY_EQ_HIGH,
    COPY_EQ_MID,
    COPY_EQ_LOW,
    COPY_EQ_KILL_SHORT,
    COPY_FILTER_LABEL,
    COPY_FILTER_LPF,
    COPY_FILTER_BYPASS,
    COPY_FILTER_HPF,
    COPY_FADER_LABEL,
    COPY_ASSIGN_THRU,
    COPY_CURVE_LINEAR,
    COPY_CURVE_CONST_POWER,
    COPY_CURVE_FAST_CUT,
    COPY_CURVE_CENTER_DIP,
    COPY_STEM_DRUMS,
    COPY_STEM_BASS,
    COPY_STEM_VOCALS,
    COPY_STEM_OTHER,
    COPY_STEM_KILL,
    COPY_STEM_LOSSLESS_BADGE,
    COPY_PAD_MODE_HOT_CUE,
    COPY_PAD_MODE_LOOP_ROLL,
    COPY_PAD_MODE_BEAT_JUMP,
    COPY_PAD_MODE_STEM_FX,
    COPY_FX_BYPASS,
    COPY_FX_ACTIVE,
    COPY_FX_ECHO,
    COPY_FX_ROLL,
    COPY_FX_GATE,
    COPY_FX_FLANGER,
    COPY_FX_REVERB,
    COPY_FX_WET_LABEL,
    COPY_FX_DIV_LABEL,
    COPY_CUE_MASTER_MIX,
    COPY_AUTO_TRANSITION_IDLE,
    COPY_AUTO_TRANSITION_ACTIVE,
    COPY_TRANS_BASS_SWAP,
    COPY_TRANS_ECHO_OUT,
    COPY_TRANS_STEM_DROP,
    COPY_TRANS_FILTER_SWEEP,
    COPY_HOT_CUE_NAMES[0],
    COPY_HOT_CUE_NAMES[1],
    COPY_HOT_CUE_NAMES[2],
    COPY_HOT_CUE_NAMES[3],
    COPY_HOT_CUE_NAMES[4],
    COPY_HOT_CUE_NAMES[5],
    COPY_HOT_CUE_NAMES[6],
    COPY_HOT_CUE_NAMES[7],
    COPY_LOOP_ROLL_NAMES[0],
    COPY_LOOP_ROLL_NAMES[7],
    COPY_BEAT_JUMP_NAMES[0],
    COPY_BEAT_JUMP_NAMES[7],
    COPY_STEM_FX_NAMES[0],
    COPY_STEM_FX_NAMES[7],
];

#[must_use]
pub fn format_master_clock_zh(bpm_milli: u32, key_badge: &str) -> String {
    let whole = bpm_milli / 1000;
    let tenths = (bpm_milli % 1000) / 100;
    format!("主时钟 {whole}.{tenths} BPM · {key_badge}")
}

#[must_use]
pub fn format_focused_deck_zh(deck_index: usize) -> String {
    let label = match deck_index {
        0 => COPY_DECK_A,
        1 => COPY_DECK_B,
        2 => COPY_DECK_C,
        _ => COPY_DECK_D,
    };
    format!("聚焦 {label}")
}

#[must_use]
pub fn format_trim_db_zh(trim_db: f32) -> String {
    let clamped = if trim_db.is_finite() {
        trim_db.clamp(-12.0, 12.0)
    } else {
        0.0
    };
    if clamped >= 0.0 {
        format!("+{clamped:.1} dB")
    } else {
        format!("{clamped:.1} dB")
    }
}

#[must_use]
pub fn format_percent_zh(value_0_to_1: f32) -> String {
    let pct = if value_0_to_1.is_finite() {
        (value_0_to_1.clamp(0.0, 1.0) * 100.0).round() as i32
    } else {
        0
    };
    format!("{pct}%")
}

#[must_use]
pub fn format_crossfader_balance_zh(gain_a: f32, gain_b: f32) -> String {
    let a = if gain_a.is_finite() {
        (gain_a.clamp(0.0, 1.0) * 100.0).round() as i32
    } else {
        0
    };
    let b = if gain_b.is_finite() {
        (gain_b.clamp(0.0, 1.0) * 100.0).round() as i32
    } else {
        0
    };
    format!("A 侧 {a}% · B 侧 {b}%")
}

#[must_use]
pub fn format_cue_mix_zh(cue_master_mix: f32) -> String {
    let pct = if cue_master_mix.is_finite() {
        (cue_master_mix.clamp(0.0, 1.0) * 100.0).round() as i32
    } else {
        50
    };
    format!("{COPY_CUE_MASTER_MIX} {pct}%")
}

#[must_use]
pub fn format_fx_wet_zh(wet: f32) -> String {
    let pct = if wet.is_finite() {
        (wet.clamp(0.0, 1.0) * 100.0).round() as i32
    } else {
        0
    };
    format!("{COPY_FX_WET_LABEL} {pct}%")
}
