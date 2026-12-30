pub struct CabinSeatStageUiCopy {
    pub panel_title: &'static str,
    pub focus_mode_label: &'static str,
    pub speaker_delay_label: &'static str,
    pub speaker_trim_label: &'static str,
    pub polarity_invert_label: &'static str,
    pub headrest_isolation_label: &'static str,
    pub auto_align_action: &'static str,
}

pub const UI_COPY_CATALOG: CabinSeatStageUiCopy = CabinSeatStageUiCopy {
    panel_title: "汽车座舱多区声场调音台",
    focus_mode_label: "皇帝位聚焦模式",
    speaker_delay_label: "时间对齐延时",
    speaker_trim_label: "通道电平微调",
    polarity_invert_label: "相位反相",
    headrest_isolation_label: "头枕音区隔离度",
    auto_align_action: "一键几何延时校准",
};

pub const COPY_STAGE_FRONT: &str = "车头";
pub const COPY_STAGE_REAR: &str = "车尾";
pub const COPY_STAGE_LEFT: &str = "左侧";
pub const COPY_STAGE_RIGHT: &str = "右侧";
pub const COPY_INSPECTOR_TITLE: &str = "通道与音区精调";
pub const COPY_NO_CHANNEL_SELECTED: &str = "未选中扬声器通道";
pub const COPY_POLARITY_NORMAL: &str = "正相";
pub const COPY_POLARITY_INVERTED: &str = "反相";
pub const COPY_CHANNEL_ENABLED: &str = "已启用";
pub const COPY_CHANNEL_BYPASSED: &str = "已旁通";
pub const COPY_ZONE_MUTED: &str = "静音";
pub const COPY_ZONE_ACTIVE: &str = "监听";
pub const COPY_ZONE_DRIVER: &str = "主驾";
pub const COPY_ZONE_FRONT_PASSENGER: &str = "副驾";
pub const COPY_ZONE_REAR_LEFT: &str = "后左";
pub const COPY_ZONE_REAR_RIGHT: &str = "后右";
pub const COPY_ZONE_THIRD_LEFT: &str = "三排左";
pub const COPY_ZONE_THIRD_RIGHT: &str = "三排右";
pub const COPY_MODE_DRIVER_SWEET_SPOT: &str = "主驾皇帝位";
pub const COPY_MODE_ALL_BALANCED: &str = "全车均衡";
pub const COPY_MODE_INDEPENDENT_HEADREST: &str = "独立头枕分区";

#[must_use]
pub fn format_header_summary(zone_count: usize, speaker_count: usize) -> String {
    format!("{zone_count} 音区 · {speaker_count} 扬声器")
}

#[must_use]
pub fn format_delay_readout(delay_ms: f32) -> String {
    format!("{delay_ms:.2} 毫秒")
}

#[must_use]
pub fn format_trim_readout(trim_db: f32) -> String {
    if trim_db >= 0.0 {
        format!("+{trim_db:.1} dB")
    } else {
        format!("{trim_db:.1} dB")
    }
}

#[must_use]
pub fn format_isolation_readout(isolation_db: f32) -> String {
    format!("{isolation_db:.1} dB")
}

#[must_use]
pub fn format_channel_badge(channel_index: u8, label: &str) -> String {
    format!("通道 {channel_index} · {label}")
}
