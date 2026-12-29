use unbound_daw_core::model::SendTap;

pub const COPY_MIXER_TITLE: &str = "全景混音台";
pub const COPY_MODE_COMPACT: &str = "紧凑模式";
pub const COPY_MODE_EXPANDED: &str = "全景展开";
pub const COPY_SECTION_FX: &str = "效果槽";
pub const COPY_SECTION_SENDS: &str = "辅助发送";
pub const COPY_SECTION_DYNAMICS: &str = "动态与路由";
pub const COPY_MASTER_BUS: &str = "主总线";
pub const COPY_ROUTING_PREFIX: &str = "路由";
pub const COPY_ROUTING_MASTER: &str = "主总线";
pub const COPY_ROUTING_UNKNOWN_BUS: &str = "未命名总线";
pub const COPY_SEND_PRE_FADER: &str = "推子前";
pub const COPY_SEND_POST_FADER: &str = "推子后";
pub const COPY_SEND_ENABLED: &str = "开";
pub const COPY_SEND_DISABLED: &str = "关";
pub const COPY_SEND_ADD: &str = "添加发送";
pub const COPY_SEND_REMOVE: &str = "移除";
pub const COPY_SEND_EMPTY: &str = "暂无发送";
pub const COPY_FX_EMPTY: &str = "空效果槽";
pub const COPY_FX_BYPASS: &str = "旁路";
pub const COPY_FX_MOVE_UP: &str = "上移";
pub const COPY_FX_MOVE_DOWN: &str = "下移";
pub const COPY_FX_WET_DRY_LABEL: &str = "干湿比";
pub const COPY_FX_DRAG_HINT: &str = "拖拽排序中";
pub const COPY_GR_LABEL: &str = "增益衰减";
pub const COPY_GR_IDLE: &str = "静默";
pub const COPY_GR_BYPASSED: &str = "已旁路";
pub const COPY_MUTE_SHORT: &str = "静音";
pub const COPY_SOLO_SHORT: &str = "独奏";
pub const COPY_RECORD_ARM_SHORT: &str = "录音待命";
pub const COPY_RESET_ZERO_DB: &str = "0 dB";
pub const COPY_SCROLL_LEFT: &str = "左移轨道";
pub const COPY_SCROLL_RIGHT: &str = "右移轨道";
pub const COPY_ACC_WORKSPACE_ROOT: &str = "全景混音台工作区";
pub const COPY_ACC_MASTER_STRIP: &str = "混音台主总线通道条";
pub const COPY_ACC_MASTER_METER: &str = "混音台主总线电平";
pub const COPY_ACC_GR_METER: &str = "通道压缩增益衰减表";
pub const COPY_STATUS_READY: &str = "全景混音台已就绪";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_MIXER_TITLE,
    COPY_MODE_COMPACT,
    COPY_MODE_EXPANDED,
    COPY_SECTION_FX,
    COPY_SECTION_SENDS,
    COPY_SECTION_DYNAMICS,
    COPY_MASTER_BUS,
    COPY_ROUTING_PREFIX,
    COPY_ROUTING_MASTER,
    COPY_ROUTING_UNKNOWN_BUS,
    COPY_SEND_PRE_FADER,
    COPY_SEND_POST_FADER,
    COPY_SEND_ENABLED,
    COPY_SEND_DISABLED,
    COPY_SEND_ADD,
    COPY_SEND_REMOVE,
    COPY_SEND_EMPTY,
    COPY_FX_EMPTY,
    COPY_FX_BYPASS,
    COPY_FX_MOVE_UP,
    COPY_FX_MOVE_DOWN,
    COPY_FX_WET_DRY_LABEL,
    COPY_FX_DRAG_HINT,
    COPY_GR_LABEL,
    COPY_GR_IDLE,
    COPY_GR_BYPASSED,
    COPY_MUTE_SHORT,
    COPY_SOLO_SHORT,
    COPY_RECORD_ARM_SHORT,
    COPY_RESET_ZERO_DB,
    COPY_SCROLL_LEFT,
    COPY_SCROLL_RIGHT,
    COPY_ACC_WORKSPACE_ROOT,
    COPY_ACC_MASTER_STRIP,
    COPY_ACC_MASTER_METER,
    COPY_ACC_GR_METER,
    COPY_STATUS_READY,
];

pub fn format_send_tap_label(tap: SendTap) -> &'static str {
    match tap {
        SendTap::PreFader => COPY_SEND_PRE_FADER,
        SendTap::PostFader => COPY_SEND_POST_FADER,
    }
}

pub fn format_routing_badge(target_name: &str) -> String {
    format!("{COPY_ROUTING_PREFIX}：{target_name}")
}

pub fn format_wet_dry_percent(percent: u8) -> String {
    format!("{percent}%")
}

pub fn format_send_db_readout(gain_db: f64, enabled: bool) -> String {
    if !enabled {
        return COPY_SEND_DISABLED.to_string();
    }
    if !gain_db.is_finite() || gain_db <= -59.5 {
        return "-∞ dB".to_string();
    }
    format!("{gain_db:+.1} dB")
}

pub fn format_gr_readout(reduction_db: f32, has_compressor: bool, bypassed: bool) -> String {
    if !has_compressor {
        return COPY_GR_IDLE.to_string();
    }
    if bypassed {
        return COPY_GR_BYPASSED.to_string();
    }
    if !reduction_db.is_finite() || reduction_db >= -0.05 {
        return "0.0 dB".to_string();
    }
    let clamped = reduction_db.clamp(-24.0, 0.0);
    format!("{clamped:.1} dB")
}

pub fn format_fx_slot_accessible_name(track_name: &str, slot_index: usize, label: &str) -> String {
    format!(
        "打开 {track_name} 第 {} 槽位 {label} 编辑器",
        slot_index + 1
    )
}

pub fn format_fx_bypass_accessible_name(track_name: &str, label: &str) -> String {
    format!("切换 {track_name} {label} 旁路状态")
}

pub fn format_fx_move_accessible_name(track_name: &str, label: &str, move_up: bool) -> String {
    let dir = if move_up {
        COPY_FX_MOVE_UP
    } else {
        COPY_FX_MOVE_DOWN
    };
    format!("{dir} {track_name} {label} 效果槽")
}

pub fn format_send_tap_accessible_name(track_name: &str, bus_name: &str, tap: SendTap) -> String {
    let next = match tap {
        SendTap::PreFader => COPY_SEND_POST_FADER,
        SendTap::PostFader => COPY_SEND_PRE_FADER,
    };
    format!("将 {track_name} 到 {bus_name} 的发送切换为{next}")
}

pub fn format_track_meter_accessible_name(track_name: &str) -> String {
    format!("{track_name} 推子与立体声电平")
}

pub fn format_track_gr_accessible_name(track_name: &str) -> String {
    format!("{track_name} 压缩增益衰减指示")
}
