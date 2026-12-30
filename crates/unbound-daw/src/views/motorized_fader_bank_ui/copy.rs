pub const COPY_PANEL_TITLE: &str = "电动推子控制面";
pub const COPY_PROTOCOL_DEFAULT: &str = "通用控制协议";
pub const COPY_PROTOCOL_HUI: &str = "双向控制协议";
pub const COPY_BANK_PREFIX: &str = "推子组";
pub const COPY_STRIP_PREFIX: &str = "轨道";
pub const COPY_BTN_MUTE: &str = "静音";
pub const COPY_BTN_SOLO: &str = "独奏";
pub const COPY_BTN_REC_ARM: &str = "待录";
pub const COPY_BTN_SELECT: &str = "选中";
pub const COPY_BADGE_TOUCH_LOCK: &str = "触摸锁定";
pub const COPY_BADGE_FEEDBACK_PENDING: &str = "回写同步";
pub const COPY_BADGE_TOUCH_AND_PENDING: &str = "锁定待同步";
pub const COPY_TARGET_GHOST_LEGEND: &str = "虚影指示目标位置";
pub const COPY_FOOTER_HINT: &str = "支持触摸防回环与十四位精度回写";
pub const COPY_DB_NEG_INF: &str = "负无穷分贝";
pub const COPY_DB_UNIT: &str = "分贝";
pub const COPY_VPOT_PREFIX: &str = "旋钮";
pub const COPY_VPOT_CENTER: &str = "居中";
pub const COPY_TRACK_KICK: &str = "底鼓";
pub const COPY_TRACK_SNARE: &str = "军鼓";
pub const COPY_TRACK_BASS: &str = "贝斯";
pub const COPY_TRACK_KEYS: &str = "键盘";
pub const COPY_TRACK_GUITAR: &str = "吉他";
pub const COPY_TRACK_VOCAL: &str = "人声";
pub const COPY_TRACK_CHOIR: &str = "和声";
pub const COPY_TRACK_MASTER: &str = "总轨";
pub const COPY_HIT_SCRIBBLE: &str = "字符显示条";
pub const COPY_HIT_VPOT: &str = "编码器灯环";
pub const COPY_HIT_FADER: &str = "电动推子轨道";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PROTOCOL_DEFAULT,
    COPY_PROTOCOL_HUI,
    COPY_BANK_PREFIX,
    COPY_STRIP_PREFIX,
    COPY_BTN_MUTE,
    COPY_BTN_SOLO,
    COPY_BTN_REC_ARM,
    COPY_BTN_SELECT,
    COPY_BADGE_TOUCH_LOCK,
    COPY_BADGE_FEEDBACK_PENDING,
    COPY_BADGE_TOUCH_AND_PENDING,
    COPY_TARGET_GHOST_LEGEND,
    COPY_FOOTER_HINT,
    COPY_DB_NEG_INF,
    COPY_DB_UNIT,
    COPY_VPOT_PREFIX,
    COPY_VPOT_CENTER,
    COPY_TRACK_KICK,
    COPY_TRACK_SNARE,
    COPY_TRACK_BASS,
    COPY_TRACK_KEYS,
    COPY_TRACK_GUITAR,
    COPY_TRACK_VOCAL,
    COPY_TRACK_CHOIR,
    COPY_TRACK_MASTER,
    COPY_HIT_SCRIBBLE,
    COPY_HIT_VPOT,
    COPY_HIT_FADER,
];

#[must_use]
pub fn format_bank_badge_zh(bank_offset: u16, protocol_label_zh: &str) -> String {
    let start = bank_offset.saturating_add(1);
    let end = start.saturating_add(7);
    format!("{COPY_BANK_PREFIX} {start}-{end} · {protocol_label_zh}")
}

#[must_use]
pub fn format_strip_title_zh(strip_index: u8, track_label_zh: &str) -> String {
    if track_label_zh.is_empty() {
        format!("{COPY_STRIP_PREFIX}{}", strip_index.saturating_add(1))
    } else {
        track_label_zh.to_string()
    }
}

#[must_use]
pub fn format_vpot_label_zh(value_0_to_11: u8) -> String {
    let clamped = value_0_to_11.min(11);
    if clamped == 6 {
        format!("{COPY_VPOT_PREFIX} {COPY_VPOT_CENTER}")
    } else {
        format!("{COPY_VPOT_PREFIX} {clamped}/11")
    }
}

#[must_use]
pub fn format_fader_db_zh(fader_14bit: u16) -> String {
    let clamped = fader_14bit.min(16_383);
    if clamped == 0 {
        return COPY_DB_NEG_INF.to_string();
    }
    let norm = clamped as f32 / 16_383.0;
    let db = if norm >= 0.75 {
        ((norm - 0.75) / 0.25) * 10.0
    } else {
        ((norm / 0.75).max(0.000_1)).log10() * 40.0
    };
    let db_clamped = db.clamp(-60.0, 10.0);
    if db_clamped > 0.05 {
        format!("+{db_clamped:.1} {COPY_DB_UNIT}")
    } else {
        format!("{db_clamped:.1} {COPY_DB_UNIT}")
    }
}

#[must_use]
pub const fn strip_status_badge_zh(touch_locked: bool, feedback_pending: bool) -> Option<&'static str> {
    match (touch_locked, feedback_pending) {
        (true, true) => Some(COPY_BADGE_TOUCH_AND_PENDING),
        (true, false) => Some(COPY_BADGE_TOUCH_LOCK),
        (false, true) => Some(COPY_BADGE_FEEDBACK_PENDING),
        (false, false) => None,
    }
}
