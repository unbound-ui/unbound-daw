pub const COPY_PANEL_TITLE: &str = "音轨头";
pub const COPY_ZOOM_GROUP_LABEL: &str = "轨高缩放";
pub const COPY_TIER_COMPACT: &str = "紧凑";
pub const COPY_TIER_STANDARD: &str = "标准";
pub const COPY_TIER_EXPANDED: &str = "展开";

pub const COPY_COLOR_PALETTE_TITLE: &str = "音轨色板";
pub const COPY_COLOR_PALETTE_CLOSE: &str = "关闭色板";
pub const COPY_INSTRUMENT_PICKER_TITLE: &str = "乐器图标";
pub const COPY_INSTRUMENT_PICKER_CLOSE: &str = "关闭图标";

pub const COPY_BADGE_MUTE_NAME: &str = "静音";
pub const COPY_BADGE_SOLO_NAME: &str = "独奏";
pub const COPY_BADGE_RECORD_NAME: &str = "录谱";
pub const COPY_BADGE_FREEZE_NAME: &str = "冻结";
pub const COPY_BADGE_MONITOR_NAME: &str = "监听";

pub const COPY_CONFLICT_MUTE_SOLO: &str = "静音与独奏同时生效，静音优先";
pub const COPY_CONFLICT_FROZEN_RECORD: &str = "轨道已冻结，解冻后方可录谱";

pub const COPY_GAIN_STEP_DOWN: &str = "降益";
pub const COPY_GAIN_STEP_UP: &str = "增益";
pub const COPY_GAIN_RESET: &str = "归零";
pub const COPY_STATUS_RECORDING_ACTIVE: &str = "录谱进行中";
pub const COPY_STATUS_RECORDING_ARMED: &str = "录谱已待命";
pub const COPY_STATUS_RECORDING_IDLE: &str = "未启用录谱";
pub const COPY_STATUS_FROZEN_LOCKED: &str = "已冻结锁定";
pub const COPY_STATUS_UNFROZEN: &str = "实时演奏中";
pub const COPY_METER_A11Y_LABEL: &str = "音轨迷你立体声峰值电平条";
pub const COPY_METER_CLIP_RESET: &str = "清除削波提示";
pub const COPY_PANEL_A11Y_LABEL: &str = "专业音轨头列表";
pub const COPY_STATUS_READY: &str = "音轨头已就绪";
pub const COPY_STATUS_COLOR_UPDATED: &str = "已更新音轨配色";
pub const COPY_STATUS_INSTRUMENT_UPDATED: &str = "已更新乐器图标";
pub const COPY_STATUS_HEIGHT_UPDATED: &str = "已切换音轨高度";
pub const COPY_STATUS_BADGE_UPDATED: &str = "已更新轨道状态";
pub const COPY_STATUS_GAIN_UPDATED: &str = "已调整轨道增益";
pub const COPY_STATUS_CLIP_CLEARED: &str = "已清除削波灯";
pub const COPY_STATUS_POPOVER_CLOSED: &str = "已关闭选择弹层";

pub const COPY_INST_SYNTH: &str = "合成器";
pub const COPY_INST_DRUMS: &str = "鼓组";
pub const COPY_INST_BASS: &str = "贝斯";
pub const COPY_INST_PIANO: &str = "键盘钢琴";
pub const COPY_INST_GUITAR: &str = "吉他";
pub const COPY_INST_STRINGS: &str = "弦乐";
pub const COPY_INST_VOCAL_SAMPLE: &str = "人声采样";
pub const COPY_INST_EFFECT_BUS: &str = "效果总线";

pub const COPY_COLOR_NAMES: [&str; 16] = [
    "深海蓝",
    "青空蓝",
    "碧波青",
    "翠玉绿",
    "松针绿",
    "青柠绿",
    "琥珀金",
    "暖阳橙",
    "珊瑚红",
    "绯红",
    "玫粉",
    "丁香紫",
    "电光紫",
    "靛蓝",
    "暖灰褐",
    "银霜灰",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_ZOOM_GROUP_LABEL,
    COPY_TIER_COMPACT,
    COPY_TIER_STANDARD,
    COPY_TIER_EXPANDED,
    COPY_COLOR_PALETTE_TITLE,
    COPY_COLOR_PALETTE_CLOSE,
    COPY_INSTRUMENT_PICKER_TITLE,
    COPY_INSTRUMENT_PICKER_CLOSE,
    COPY_BADGE_MUTE_NAME,
    COPY_BADGE_SOLO_NAME,
    COPY_BADGE_RECORD_NAME,
    COPY_BADGE_FREEZE_NAME,
    COPY_BADGE_MONITOR_NAME,
    COPY_CONFLICT_MUTE_SOLO,
    COPY_CONFLICT_FROZEN_RECORD,
    COPY_GAIN_STEP_DOWN,
    COPY_GAIN_STEP_UP,
    COPY_GAIN_RESET,
    COPY_STATUS_RECORDING_ACTIVE,
    COPY_STATUS_RECORDING_ARMED,
    COPY_STATUS_RECORDING_IDLE,
    COPY_STATUS_FROZEN_LOCKED,
    COPY_STATUS_UNFROZEN,
    COPY_METER_A11Y_LABEL,
    COPY_METER_CLIP_RESET,
    COPY_PANEL_A11Y_LABEL,
    COPY_STATUS_READY,
    COPY_STATUS_COLOR_UPDATED,
    COPY_STATUS_INSTRUMENT_UPDATED,
    COPY_STATUS_HEIGHT_UPDATED,
    COPY_STATUS_BADGE_UPDATED,
    COPY_STATUS_GAIN_UPDATED,
    COPY_STATUS_CLIP_CLEARED,
    COPY_STATUS_POPOVER_CLOSED,
    COPY_INST_SYNTH,
    COPY_INST_DRUMS,
    COPY_INST_BASS,
    COPY_INST_PIANO,
    COPY_INST_GUITAR,
    COPY_INST_STRINGS,
    COPY_INST_VOCAL_SAMPLE,
    COPY_INST_EFFECT_BUS,
    COPY_COLOR_NAMES[0],
    COPY_COLOR_NAMES[1],
    COPY_COLOR_NAMES[2],
    COPY_COLOR_NAMES[3],
    COPY_COLOR_NAMES[4],
    COPY_COLOR_NAMES[5],
    COPY_COLOR_NAMES[6],
    COPY_COLOR_NAMES[7],
    COPY_COLOR_NAMES[8],
    COPY_COLOR_NAMES[9],
    COPY_COLOR_NAMES[10],
    COPY_COLOR_NAMES[11],
    COPY_COLOR_NAMES[12],
    COPY_COLOR_NAMES[13],
    COPY_COLOR_NAMES[14],
    COPY_COLOR_NAMES[15],
];

pub fn format_track_count_heading(count: usize) -> String {
    format!("音轨（{count}）")
}

pub fn format_gain_db_compact(gain_db: f64) -> String {
    if !gain_db.is_finite() {
        return "0.0 dB".to_string();
    }
    format!("{gain_db:+.1} dB")
}

pub fn format_pan_compact(pan: f64) -> String {
    if !pan.is_finite() || pan.abs() < 0.03 {
        "居中".to_string()
    } else if pan < 0.0 {
        format!("左 {:.0}", (-pan * 100.0).round())
    } else {
        format!("右 {:.0}", (pan * 100.0).round())
    }
}

pub fn format_frozen_strip_label(frozen: bool, duration_secs: Option<f32>) -> String {
    if !frozen {
        return COPY_STATUS_UNFROZEN.to_string();
    }
    match duration_secs {
        Some(secs) if secs.is_finite() && secs > 0.0 => format!("已冻结（{secs:.1} 秒）"),
        _ => COPY_STATUS_FROZEN_LOCKED.to_string(),
    }
}

pub fn format_badge_a11y(track_name: &str, badge_name: &str, active: bool) -> String {
    let state_word = if active { "已开启" } else { "未开启" };
    format!("{track_name} {badge_name}（{state_word}）")
}

pub fn format_color_swatch_a11y(track_name: &str, color_name: &str) -> String {
    format!("设置 {track_name} 轨色为 {color_name}")
}

pub fn format_instrument_a11y(track_name: &str, instrument_name: &str) -> String {
    format!("设置 {track_name} 乐器图标为 {instrument_name}")
}

pub fn format_height_tier_a11y(track_name: &str, tier_label: &str) -> String {
    format!("切换 {track_name} 轨高，当前为{tier_label}档")
}
