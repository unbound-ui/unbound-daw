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

pub const COPY_STAGE_TITLE: &str = "座舱俯视声场与席位拓扑";
pub const COPY_FRONT_DIRECTION: &str = "车头前方";
pub const COPY_REAR_DIRECTION: &str = "车尾后方";
pub const COPY_INSPECTOR_TITLE: &str = "选中扬声器通道参数";
pub const COPY_CHANNEL_MATRIX_TITLE: &str = "扬声器延时与电平微调条";
pub const COPY_ISOLATION_SECTION_TITLE: &str = "各席位头枕音区隔离度";
pub const COPY_POLARITY_NORMAL: &str = "正相";
pub const COPY_POLARITY_INVERTED: &str = "反相";
pub const COPY_STATE_ENABLED: &str = "启用";
pub const COPY_STATE_DISABLED: &str = "旁路";
pub const COPY_ZONE_MUTED: &str = "静音";
pub const COPY_NO_CHANNEL_SELECTED: &str = "未选中通道";
pub const COPY_STATUS_HINT: &str = "点击席位或扬声器节点查看延时、相位与增益参数";
pub const COPY_FOCUS_BALANCED: &str = "全车均衡模式";
pub const COPY_FOCUS_DRIVER: &str = "主驾皇帝位";
pub const COPY_FOCUS_HEADREST_MULTI: &str = "多区独立头枕";

pub fn format_speaker_index(channel_index: u8) -> String {
    format!("{channel_index:02}")
}

pub fn format_delay_ms(delay_ms: f32) -> String {
    let safe = if delay_ms.is_finite() {
        delay_ms.max(0.0)
    } else {
        0.0
    };
    format!("{safe:.2} 毫秒")
}

pub fn format_trim_db(trim_db: f32) -> String {
    let safe = if trim_db.is_finite() { trim_db } else { 0.0 };
    if safe > 0.0 {
        format!("+{safe:.1} 分贝")
    } else {
        format!("{safe:.1} 分贝")
    }
}

pub fn format_isolation_db(isolation_db: f32) -> String {
    let safe = if isolation_db.is_finite() {
        isolation_db.max(0.0)
    } else {
        0.0
    };
    format!("{safe:.1} 分贝")
}

pub fn format_counts_summary(zone_count: usize, speaker_count: usize) -> String {
    format!("席位 {zone_count} 区 · 扬声器 {speaker_count} 路")
}

pub fn format_budget_readout(primitive_count: usize, budget: usize) -> String {
    format!("图元 {primitive_count} / {budget}")
}

pub fn format_theme_label(is_dark: bool, is_high_contrast: bool) -> &'static str {
    if is_high_contrast {
        "高对比度主题"
    } else if is_dark {
        "深色主题"
    } else {
        "浅色主题"
    }
}
