pub const COPY_VIEW_TITLE: &str = "欧几里得步进音序器";

pub const COPY_STEPS_16: &str = "16 步";
pub const COPY_STEPS_32: &str = "32 步";
pub const COPY_STEPS_64: &str = "64 步";

pub const COPY_PAGE_1: &str = "第 1 页";
pub const COPY_PAGE_2: &str = "第 2 页";
pub const COPY_PAGE_3: &str = "第 3 页";
pub const COPY_PAGE_4: &str = "第 4 页";

pub const COPY_GROOVE_PREFIX: &str = "律动：";
pub const COPY_GROOVE_NONE: &str = "标准直拍";
pub const COPY_SWING_LABEL: &str = "摆动幅度";
pub const COPY_BAKE_MIDI_BTN: &str = "烘焙至乐曲轨";

pub const COPY_EUCLIDEAN_TITLE: &str = "欧几里得脉冲";
pub const COPY_EUCLIDEAN_CIRCULAR: &str = "环形视图";
pub const COPY_EUCLIDEAN_LINEAR: &str = "线性视图";
pub const COPY_EUCLIDEAN_STEPS_LABEL: &str = "总步数";
pub const COPY_EUCLIDEAN_PULSES_LABEL: &str = "脉冲数";
pub const COPY_EUCLIDEAN_ROTATION_LABEL: &str = "相位旋转";
pub const COPY_EUCLIDEAN_INACTIVE: &str = "未启用欧几里得";
pub const COPY_STEPPER_MINUS: &str = "－";
pub const COPY_STEPPER_PLUS: &str = "＋";

pub const COPY_SUBLANE_VELOCITY: &str = "力度";
pub const COPY_SUBLANE_PROBABILITY: &str = "概率";
pub const COPY_SUBLANE_RATCHET: &str = "棘轮连击";
pub const COPY_SUBLANE_MICRO_TIMING: &str = "微偏移";

pub const COPY_MUTE_SHORT: &str = "静";
pub const COPY_SOLO_SHORT: &str = "独";

pub const COPY_EMPTY_ROWS: &str = "暂无鼓垫步进轨道";

pub const COPY_DEFAULT_PAD_NAMES: [&str; 16] = [
    "底鼓",
    "军鼓",
    "闭合踩镲",
    "开放踩镲",
    "拍手",
    "边击",
    "低音通鼓",
    "中音通鼓",
    "高音通鼓",
    "碎音镲",
    "叮叮镲",
    "牛铃",
    "沙锤",
    "铃鼓",
    "康加鼓",
    "特效打击",
];

#[must_use]
pub const fn page_label(page_index: u8) -> &'static str {
    match page_index {
        0 => COPY_PAGE_1,
        1 => COPY_PAGE_2,
        2 => COPY_PAGE_3,
        _ => COPY_PAGE_4,
    }
}

#[must_use]
pub fn format_swing_percent(swing_bp: i16) -> String {
    let clamped = swing_bp.clamp(-5000, 5000);
    let whole = clamped / 100;
    let frac = (clamped % 100).unsigned_abs() / 10;
    if clamped > 0 {
        format!("+{whole}.{frac}%")
    } else if clamped < 0 {
        format!("{whole}.{frac}%")
    } else {
        "0.0%".to_string()
    }
}

#[must_use]
pub fn format_groove_chip(groove_name: &str) -> String {
    let trimmed = groove_name.trim();
    if trimmed.is_empty() {
        format!("{COPY_GROOVE_PREFIX}{COPY_GROOVE_NONE}")
    } else {
        format!("{COPY_GROOVE_PREFIX}{trimmed}")
    }
}

#[must_use]
pub fn format_euclidean_summary(steps: u8, pulses: u8, rotation: u8) -> String {
    format!("步 {steps} · 脉 {pulses} · 旋 {rotation}")
}

#[must_use]
pub fn format_ratchet_badge(ratchet: u8) -> &'static str {
    match ratchet {
        2 => "2连",
        3 => "3连",
        4 => "4连",
        5 => "5连",
        6 => "6连",
        7 => "7连",
        8 => "8连",
        _ => "",
    }
}
