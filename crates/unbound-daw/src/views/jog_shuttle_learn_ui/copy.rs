use crate::views::jog_shuttle_learn_ui::state::HeartbeatBadgeStatus;
use crate::views::studio_theme::DawThemeId;

pub const COPY_PANEL_TITLE: &str = "穿梭轮盘与 MIDI 学习面板";
pub const COPY_PANEL_SUBTITLE: &str = "控制面实时定位、协议心跳监测与映射捕获";
pub const COPY_JOG_SECTION_TITLE: &str = "穿梭轮盘与时间码";
pub const COPY_TIMECODE_LABEL: &str = "当前时间码";
pub const COPY_SPEED_LABEL: &str = "穿梭速率";
pub const COPY_SHUTTLE_LABEL: &str = "外环偏转";
pub const COPY_WHEEL_ANGLE_LABEL: &str = "轮盘角度";
pub const COPY_HEARTBEAT_SECTION_TITLE: &str = "协议心跳状态";
pub const COPY_RTT_LABEL: &str = "往返时延";
pub const COPY_LEARN_SECTION_TITLE: &str = "MIDI 映射学习列表";
pub const COPY_LEARN_ACTIVE_BADGE: &str = "学习捕获中";
pub const COPY_LEARN_IDLE_BADGE: &str = "待机监控";
pub const COPY_BANK_PREFIX: &str = "当前分组：";
pub const COPY_BANK_DEFAULT: &str = "默认分组";

pub const COPY_HEARTBEAT_CONNECTED: &str = "已连接";
pub const COPY_HEARTBEAT_RECONNECTING: &str = "重连中";
pub const COPY_HEARTBEAT_TIMED_OUT: &str = "心跳超时";
pub const COPY_HEARTBEAT_DISCONNECTED: &str = "未连接";

pub const COPY_COL_SLOT: &str = "槽位";
pub const COPY_COL_TARGET: &str = "目标参数";
pub const COPY_COL_BINDING: &str = "映射信号";
pub const COPY_COL_CURVE: &str = "响应曲线";
pub const COPY_COL_TAKEOVER: &str = "接管模式";
pub const COPY_COL_STATE: &str = "状态";

pub const COPY_STATE_CONFLICT: &str = "存在冲突";
pub const COPY_STATE_ARMED: &str = "等待捕获";
pub const COPY_STATE_BOUND: &str = "已绑定";

pub const COPY_EMPTY_TITLE: &str = "暂无 MIDI 映射条目";
pub const COPY_EMPTY_HINT: &str = "开启学习捕获后旋转硬件控制器即可添加绑定";
pub const COPY_FOOTER_UNIT_NOTE: &str = "角度单位：毫度 · 偏转与速率单位：千分比";
pub const COPY_FOOTER_TRUNCATED: &str = "仅展示前部可见槽位";
pub const COPY_UNKNOWN_TIMECODE: &str = "--:--:--:--";

pub const COPY_THEME_DARK: &str = "深色主题";
pub const COPY_THEME_LIGHT: &str = "浅色主题";
pub const COPY_THEME_WARM_ANALOG: &str = "暖色模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比度";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("panel_subtitle", COPY_PANEL_SUBTITLE),
    ("jog_section_title", COPY_JOG_SECTION_TITLE),
    ("timecode_label", COPY_TIMECODE_LABEL),
    ("speed_label", COPY_SPEED_LABEL),
    ("shuttle_label", COPY_SHUTTLE_LABEL),
    ("wheel_angle_label", COPY_WHEEL_ANGLE_LABEL),
    ("heartbeat_section_title", COPY_HEARTBEAT_SECTION_TITLE),
    ("rtt_label", COPY_RTT_LABEL),
    ("learn_section_title", COPY_LEARN_SECTION_TITLE),
    ("learn_active_badge", COPY_LEARN_ACTIVE_BADGE),
    ("learn_idle_badge", COPY_LEARN_IDLE_BADGE),
    ("bank_prefix", COPY_BANK_PREFIX),
    ("bank_default", COPY_BANK_DEFAULT),
    ("heartbeat_connected", COPY_HEARTBEAT_CONNECTED),
    ("heartbeat_reconnecting", COPY_HEARTBEAT_RECONNECTING),
    ("heartbeat_timed_out", COPY_HEARTBEAT_TIMED_OUT),
    ("heartbeat_disconnected", COPY_HEARTBEAT_DISCONNECTED),
    ("col_slot", COPY_COL_SLOT),
    ("col_target", COPY_COL_TARGET),
    ("col_binding", COPY_COL_BINDING),
    ("col_curve", COPY_COL_CURVE),
    ("col_takeover", COPY_COL_TAKEOVER),
    ("col_state", COPY_COL_STATE),
    ("state_conflict", COPY_STATE_CONFLICT),
    ("state_armed", COPY_STATE_ARMED),
    ("state_bound", COPY_STATE_BOUND),
    ("empty_title", COPY_EMPTY_TITLE),
    ("empty_hint", COPY_EMPTY_HINT),
    ("footer_unit_note", COPY_FOOTER_UNIT_NOTE),
    ("footer_truncated", COPY_FOOTER_TRUNCATED),
    ("unknown_timecode", COPY_UNKNOWN_TIMECODE),
    ("theme_dark", COPY_THEME_DARK),
    ("theme_light", COPY_THEME_LIGHT),
    ("theme_warm_analog", COPY_THEME_WARM_ANALOG),
    ("theme_high_contrast", COPY_THEME_HIGH_CONTRAST),
];

pub fn format_heartbeat_badge_zh(status: HeartbeatBadgeStatus) -> &'static str {
    match status {
        HeartbeatBadgeStatus::Connected => COPY_HEARTBEAT_CONNECTED,
        HeartbeatBadgeStatus::Reconnecting => COPY_HEARTBEAT_RECONNECTING,
        HeartbeatBadgeStatus::TimedOut => COPY_HEARTBEAT_TIMED_OUT,
        HeartbeatBadgeStatus::Disconnected => COPY_HEARTBEAT_DISCONNECTED,
    }
}

pub fn theme_label_zh(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM_ANALOG,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

pub fn format_bank_badge_zh(bank_label: &str) -> String {
    let trimmed = bank_label.trim();
    if trimmed.is_empty() {
        format!("{COPY_BANK_PREFIX}{COPY_BANK_DEFAULT}")
    } else {
        format!("{COPY_BANK_PREFIX}{trimmed}")
    }
}

pub fn format_timecode_bytes(bytes: &[u8; 11]) -> String {
    let mut out = String::with_capacity(11);
    let mut valid = true;
    for &b in bytes {
        if b.is_ascii_graphic() {
            out.push(b as char);
        } else {
            valid = false;
            break;
        }
    }
    if valid && !out.is_empty() {
        out
    } else {
        COPY_UNKNOWN_TIMECODE.to_string()
    }
}

pub fn format_speed_ratio_zh(speed_ratio_permille: i32) -> String {
    let ratio = speed_ratio_permille as f32 / 1000.0;
    format!("{ratio:+.2} 倍")
}

pub fn format_shuttle_permille_zh(shuttle_ring_permille: i16) -> String {
    let clamped = shuttle_ring_permille.clamp(-1000, 1000);
    let pct = clamped as f32 / 10.0;
    format!("{pct:+.1}%")
}

pub fn format_wheel_angle_zh(wheel_angle_millideg: i32) -> String {
    let normalized = wheel_angle_millideg.rem_euclid(360_000);
    let deg = normalized as f32 / 1000.0;
    format!("{deg:.1}°")
}

pub fn format_rtt_ms_zh(status: HeartbeatBadgeStatus, rtt_ms: u32) -> String {
    match status {
        HeartbeatBadgeStatus::Connected => format!("{rtt_ms} 毫秒"),
        HeartbeatBadgeStatus::Reconnecting => "重试中".to_string(),
        HeartbeatBadgeStatus::TimedOut => "响应超时".to_string(),
        HeartbeatBadgeStatus::Disconnected => "未建立连接".to_string(),
    }
}

pub fn format_row_state_zh(has_conflict: bool, armed: bool) -> &'static str {
    if has_conflict {
        COPY_STATE_CONFLICT
    } else if armed {
        COPY_STATE_ARMED
    } else {
        COPY_STATE_BOUND
    }
}

pub fn format_footer_summary_zh(visible: usize, total: usize, conflicts: usize) -> String {
    if total > visible {
        format!("展示 {visible}/{total} 项 · 冲突 {conflicts} 项 · {COPY_FOOTER_TRUNCATED}")
    } else {
        format!("共 {total} 项 · 冲突 {conflicts} 项 · {COPY_FOOTER_UNIT_NOTE}")
    }
}
