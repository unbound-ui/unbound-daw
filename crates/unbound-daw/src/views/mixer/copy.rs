use unbound_daw_core::model::SendTap;

pub const COPY_MIXER_PANEL_TITLE: &str = "混音台";
pub const COPY_MIXER_MODE_COMPACT: &str = "紧凑视图";
pub const COPY_MIXER_MODE_PANORAMA: &str = "全景展开";
pub const COPY_MIXER_SECTION_FX: &str = "效果插槽";
pub const COPY_MIXER_SECTION_SENDS: &str = "发送矩阵";
pub const COPY_MIXER_SECTION_DYNAMICS: &str = "动态与路由";
pub const COPY_MIXER_MASTER_BUS: &str = "主总线";
pub const COPY_MIXER_MASTER_METER_ACC: &str = "混音台主总线电平";
pub const COPY_MIXER_MASTER_GR_ACC: &str = "主总线压缩增益衰减指示";
pub const COPY_MIXER_TRACKS_SCROLL_ACC: &str = "混音台多轨通道条横向滚动区";
pub const COPY_MIXER_TOOLBAR_ACC: &str = "混音台视图与分区控制栏";
pub const COPY_MIXER_ROUTE_MASTER: &str = "主输出";
pub const COPY_MIXER_BTN_MUTE: &str = "M";
pub const COPY_MIXER_BTN_SOLO: &str = "S";
pub const COPY_MIXER_BTN_REC_ARM: &str = "录";
pub const COPY_MIXER_BTN_RESET_ZERO_DB: &str = "0 dB";
pub const COPY_MIXER_BTN_RESET_COMPACT: &str = "0dB";
pub const COPY_MIXER_BTN_BYPASS: &str = "旁路";
pub const COPY_MIXER_BTN_MOVE_UP: &str = "上移";
pub const COPY_MIXER_BTN_MOVE_DOWN: &str = "下移";
pub const COPY_MIXER_BTN_WET_DEC: &str = "-";
pub const COPY_MIXER_BTN_WET_INC: &str = "+";
pub const COPY_MIXER_BTN_ADD_SEND: &str = "添加发送";
pub const COPY_MIXER_BTN_REMOVE_SEND: &str = "移除";
pub const COPY_MIXER_BTN_SEND_ON: &str = "开";
pub const COPY_MIXER_BTN_SEND_OFF: &str = "关";
pub const COPY_MIXER_TAP_PRE: &str = "推子前";
pub const COPY_MIXER_TAP_POST: &str = "推子后";
pub const COPY_MIXER_FX_EMPTY: &str = "无效果插槽";
pub const COPY_MIXER_SENDS_EMPTY: &str = "无总线发送";
pub const COPY_MIXER_GR_TITLE: &str = "增益衰减";
pub const COPY_MIXER_GR_IDLE: &str = "未挂载压缩";
pub const COPY_MIXER_GR_BYPASSED: &str = "压缩已旁路";
pub const COPY_MIXER_GR_RESET_PEAK: &str = "清零峰值";
pub const COPY_MIXER_SEND_INFINITE_NEG: &str = "-∞ dB";

pub const COPY_FX_EQ: &str = "均衡";
pub const COPY_FX_COMPRESSOR: &str = "压缩";
pub const COPY_FX_DELAY: &str = "延迟";
pub const COPY_FX_REVERB: &str = "混响";
pub const COPY_FX_FILTER: &str = "滤波";
pub const COPY_FX_LIMITER: &str = "限幅";
pub const COPY_FX_CHORUS: &str = "合唱";
pub const COPY_FX_IMAGER: &str = "声场";
pub const COPY_FX_GENERIC: &str = "效果";

pub fn send_tap_label(tap: SendTap) -> &'static str {
    match tap {
        SendTap::PreFader => COPY_MIXER_TAP_PRE,
        SendTap::PostFader => COPY_MIXER_TAP_POST,
    }
}

pub fn format_track_count_badge(track_count: usize, bus_count: usize) -> String {
    if bus_count == 0 {
        format!("{track_count} 轨")
    } else {
        format!("{track_count} 轨 · {bus_count} 总线")
    }
}

pub fn format_fx_slot_count(count: usize, max_slots: usize) -> String {
    format!("{COPY_MIXER_SECTION_FX} {count}/{max_slots}")
}

pub fn format_send_slot_count(count: usize) -> String {
    format!("{COPY_MIXER_SECTION_SENDS} {count}")
}

pub fn format_wet_dry_percent(percent: u8) -> String {
    format!("湿 {percent}%")
}

pub fn format_send_db_readout(gain_db: f64, enabled: bool) -> String {
    if !enabled {
        return COPY_MIXER_BTN_SEND_OFF.to_string();
    }
    if !gain_db.is_finite() || gain_db <= -59.5 {
        return COPY_MIXER_SEND_INFINITE_NEG.to_string();
    }
    format!("{gain_db:+.1} dB")
}

pub fn format_route_target_label(bus_name: Option<&str>) -> String {
    match bus_name {
        Some(name) if !name.trim().is_empty() => format!("去向 {name}"),
        _ => format!("去向 {COPY_MIXER_ROUTE_MASTER}"),
    }
}

pub fn format_acc_track_meter(track_name: &str) -> String {
    format!("{track_name} 推子与电平")
}

pub fn format_acc_track_gr(track_name: &str) -> String {
    format!("{track_name} 压缩增益衰减指示")
}

pub fn format_acc_mute(track_name: &str) -> String {
    format!("静音 {track_name}")
}

pub fn format_acc_solo(track_name: &str) -> String {
    format!("独奏 {track_name}")
}

pub fn format_acc_record_arm(track_name: &str) -> String {
    format!("切换 {track_name} 录音预备")
}

pub fn format_acc_reset_fader(track_name: &str) -> String {
    format!("复位 {track_name} 推子至 0 dB")
}

pub fn format_acc_reset_pan(track_name: &str) -> String {
    format!("复位 {track_name} 声像")
}

pub fn format_acc_open_fx(track_name: &str, fx_label: &str, slot_idx: usize) -> String {
    format!("打开 {track_name} 第 {} 槽 {fx_label}", slot_idx + 1)
}

pub fn format_acc_toggle_fx_bypass(track_name: &str, fx_label: &str) -> String {
    format!("切换 {track_name} {fx_label} 旁路")
}

pub fn format_acc_fx_wet_dry(track_name: &str, fx_label: &str, percent: u8) -> String {
    format!("{track_name} {fx_label} 干湿比 {percent}%")
}

pub fn format_acc_fx_wet_step(track_name: &str, fx_label: &str, increase: bool) -> String {
    if increase {
        format!("提高 {track_name} {fx_label} 干湿比")
    } else {
        format!("降低 {track_name} {fx_label} 干湿比")
    }
}

pub fn format_acc_fx_move(track_name: &str, fx_label: &str, move_up: bool) -> String {
    if move_up {
        format!("上移 {track_name} {fx_label} 效果槽")
    } else {
        format!("下移 {track_name} {fx_label} 效果槽")
    }
}

pub fn format_acc_send_level(track_name: &str, bus_name: &str, tap: SendTap) -> String {
    format!(
        "{track_name} 至 {bus_name} {} 发送电平",
        send_tap_label(tap)
    )
}

pub fn format_acc_send_toggle(track_name: &str, bus_name: &str) -> String {
    format!("切换 {track_name} 至 {bus_name} 发送开关")
}

pub fn format_acc_send_tap(track_name: &str, bus_name: &str, tap: SendTap) -> String {
    format!(
        "切换 {track_name} 至 {bus_name} 发送节点，当前 {}",
        send_tap_label(tap)
    )
}

pub fn format_acc_send_add(track_name: &str, bus_name: &str) -> String {
    format!("为 {track_name} 添加至 {bus_name} 的发送槽")
}

pub fn format_acc_send_remove(track_name: &str, bus_name: &str) -> String {
    format!("移除 {track_name} 至 {bus_name} 的发送槽")
}

pub fn format_acc_toggle_section(section_label: &str, visible: bool) -> String {
    if visible {
        format!("折叠 {section_label} 分区")
    } else {
        format!("展开 {section_label} 分区")
    }
}

pub fn format_acc_switch_mode(is_panorama: bool) -> String {
    if is_panorama {
        "切换至紧凑视图".to_string()
    } else {
        "切换至全景展开视图".to_string()
    }
}

pub fn format_acc_send_step(track_name: &str, bus_name: &str, increase: bool) -> String {
    if increase {
        format!("提高 {track_name} 至 {bus_name} 发送电平")
    } else {
        format!("降低 {track_name} 至 {bus_name} 发送电平")
    }
}

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_MIXER_PANEL_TITLE,
    COPY_MIXER_MODE_COMPACT,
    COPY_MIXER_MODE_PANORAMA,
    COPY_MIXER_SECTION_FX,
    COPY_MIXER_SECTION_SENDS,
    COPY_MIXER_SECTION_DYNAMICS,
    COPY_MIXER_MASTER_BUS,
    COPY_MIXER_MASTER_METER_ACC,
    COPY_MIXER_MASTER_GR_ACC,
    COPY_MIXER_TRACKS_SCROLL_ACC,
    COPY_MIXER_TOOLBAR_ACC,
    COPY_MIXER_ROUTE_MASTER,
    COPY_MIXER_BTN_BYPASS,
    COPY_MIXER_BTN_MOVE_UP,
    COPY_MIXER_BTN_MOVE_DOWN,
    COPY_MIXER_BTN_ADD_SEND,
    COPY_MIXER_BTN_REMOVE_SEND,
    COPY_MIXER_BTN_SEND_ON,
    COPY_MIXER_BTN_SEND_OFF,
    COPY_MIXER_TAP_PRE,
    COPY_MIXER_TAP_POST,
    COPY_MIXER_FX_EMPTY,
    COPY_MIXER_SENDS_EMPTY,
    COPY_MIXER_GR_TITLE,
    COPY_MIXER_GR_IDLE,
    COPY_MIXER_GR_BYPASSED,
    COPY_MIXER_GR_RESET_PEAK,
    COPY_FX_EQ,
    COPY_FX_COMPRESSOR,
    COPY_FX_DELAY,
    COPY_FX_REVERB,
    COPY_FX_FILTER,
    COPY_FX_LIMITER,
    COPY_FX_CHORUS,
    COPY_FX_IMAGER,
    COPY_FX_GENERIC,
];
