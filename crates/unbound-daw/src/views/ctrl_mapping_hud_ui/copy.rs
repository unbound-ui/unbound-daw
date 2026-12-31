use std::fmt;

pub const COPY_HUD_TITLE: &str = "硬件控制面通道映射";
pub const COPY_HUD_SUBTITLE: &str = "自动化录制模式、八槽宏控范围映射与双向反馈状态";

pub const COPY_MODE_TOOLBAR_TITLE: &str = "自动化模式";
pub const COPY_MODE_READ: &str = "读取";
pub const COPY_MODE_WRITE: &str = "覆写";
pub const COPY_MODE_TOUCH: &str = "轻触";
pub const COPY_MODE_LATCH: &str = "锁定";
pub const COPY_MODE_TRIM: &str = "微调";

pub const COPY_LEARN_IDLE: &str = "学习待机";
pub const COPY_LEARN_LISTENING: &str = "正在监听";
pub const COPY_LEARN_CAPTURED: &str = "已捕获信号";
pub const COPY_LEARN_CONFLICT: &str = "映射冲突";

pub const COPY_LEARN_START_BTN: &str = "开始学习";
pub const COPY_LEARN_CONFIRM_BTN: &str = "确认绑定";
pub const COPY_LEARN_CANCEL_BTN: &str = "取消学习";

pub const COPY_BANK_PREV_BTN: &str = "上一组";
pub const COPY_BANK_NEXT_BTN: &str = "下一组";

pub const COPY_CHANNEL_PANEL_TITLE: &str = "通道映射列表";
pub const COPY_COL_CHANNEL: &str = "通道";
pub const COPY_COL_SOURCE: &str = "来源协议";
pub const COPY_COL_ADDRESS: &str = "控制地址";
pub const COPY_COL_TARGET: &str = "目标参数";
pub const COPY_COL_CURVE: &str = "曲线整形";
pub const COPY_COL_TAKEOVER: &str = "接管模式";
pub const COPY_COL_VALUE: &str = "当前值";
pub const COPY_COL_FEEDBACK: &str = "反馈状态";

pub const COPY_SRC_MIDI_CC7: &str = "七位控制";
pub const COPY_SRC_MIDI_CC14: &str = "十四位控制";
pub const COPY_SRC_MIDI_NRPN14: &str = "高精编号";
pub const COPY_SRC_PITCH_BEND14: &str = "电动推子";
pub const COPY_SRC_NOTE_ON: &str = "触发按键";
pub const COPY_SRC_OSC: &str = "网络地址";

pub const COPY_CURVE_LINEAR: &str = "线性";
pub const COPY_CURVE_LOG: &str = "对数";
pub const COPY_CURVE_EXP: &str = "指数";
pub const COPY_CURVE_SCURVE: &str = "平滑";
pub const COPY_CURVE_BIPOLAR: &str = "双极";
pub const COPY_CURVE_STEPPED: &str = "阶梯";

pub const COPY_TAKEOVER_JUMP: &str = "直接跳变";
pub const COPY_TAKEOVER_PICKUP: &str = "拾取对齐";
pub const COPY_TAKEOVER_SCALING: &str = "比例缩放";

pub const COPY_FB_SYNCED: &str = "同步正常";
pub const COPY_FB_TOUCH_SUPPRESSED: &str = "触摸抑制";
pub const COPY_FB_ECHO_SUPPRESSED: &str = "防回环中";
pub const COPY_FB_DISCONNECTED: &str = "未连接";

pub const COPY_MACRO_PANEL_TITLE: &str = "八槽宏控范围映射";
pub const COPY_MACRO_REVERSE_TAG: &str = "反向";
pub const COPY_MACRO_FORWARD_TAG: &str = "正向";
pub const COPY_MACRO_INVERT_BTN: &str = "反转范围";

pub const COPY_FOOTER_NORMAL_HINT: &str = "双工反馈链路运行正常，触摸期间自动屏蔽马达回写";
pub const COPY_FOOTER_CONFLICT_PREFIX: &str = "检测到同源地址冲突";

pub const COPY_ERR_INVALID_CHANNEL: &str = "通道索引超出有效范围";
pub const COPY_ERR_INVALID_MACRO_SLOT: &str = "宏控槽位索引超出有效范围";
pub const COPY_ERR_EMPTY_BINDING: &str = "当前没有可确认的捕获绑定";
pub const COPY_ERR_BANK_BOUNDARY: &str = "已到达通道组边界";

pub const COPY_ACC_ROOT: &str = "硬件控制面通道映射面板";
pub const COPY_ACC_CANVAS: &str = "自动化模式工具栏、通道映射表、宏控范围条与双向反馈状态画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_HUD_TITLE,
    COPY_HUD_SUBTITLE,
    COPY_MODE_TOOLBAR_TITLE,
    COPY_MODE_READ,
    COPY_MODE_WRITE,
    COPY_MODE_TOUCH,
    COPY_MODE_LATCH,
    COPY_MODE_TRIM,
    COPY_LEARN_IDLE,
    COPY_LEARN_LISTENING,
    COPY_LEARN_CAPTURED,
    COPY_LEARN_CONFLICT,
    COPY_LEARN_START_BTN,
    COPY_LEARN_CONFIRM_BTN,
    COPY_LEARN_CANCEL_BTN,
    COPY_BANK_PREV_BTN,
    COPY_BANK_NEXT_BTN,
    COPY_CHANNEL_PANEL_TITLE,
    COPY_COL_CHANNEL,
    COPY_COL_SOURCE,
    COPY_COL_ADDRESS,
    COPY_COL_TARGET,
    COPY_COL_CURVE,
    COPY_COL_TAKEOVER,
    COPY_COL_VALUE,
    COPY_COL_FEEDBACK,
    COPY_SRC_MIDI_CC7,
    COPY_SRC_MIDI_CC14,
    COPY_SRC_MIDI_NRPN14,
    COPY_SRC_PITCH_BEND14,
    COPY_SRC_NOTE_ON,
    COPY_SRC_OSC,
    COPY_CURVE_LINEAR,
    COPY_CURVE_LOG,
    COPY_CURVE_EXP,
    COPY_CURVE_SCURVE,
    COPY_CURVE_BIPOLAR,
    COPY_CURVE_STEPPED,
    COPY_TAKEOVER_JUMP,
    COPY_TAKEOVER_PICKUP,
    COPY_TAKEOVER_SCALING,
    COPY_FB_SYNCED,
    COPY_FB_TOUCH_SUPPRESSED,
    COPY_FB_ECHO_SUPPRESSED,
    COPY_FB_DISCONNECTED,
    COPY_MACRO_PANEL_TITLE,
    COPY_MACRO_REVERSE_TAG,
    COPY_MACRO_FORWARD_TAG,
    COPY_MACRO_INVERT_BTN,
    COPY_FOOTER_NORMAL_HINT,
    COPY_FOOTER_CONFLICT_PREFIX,
    COPY_ERR_INVALID_CHANNEL,
    COPY_ERR_INVALID_MACRO_SLOT,
    COPY_ERR_EMPTY_BINDING,
    COPY_ERR_BANK_BOUNDARY,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CtrlMappingHudError {
    InvalidChannel,
    InvalidMacroSlot,
    EmptyBinding,
    BankBoundary,
}

impl CtrlMappingHudError {
    #[must_use]
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidChannel => COPY_ERR_INVALID_CHANNEL,
            Self::InvalidMacroSlot => COPY_ERR_INVALID_MACRO_SLOT,
            Self::EmptyBinding => COPY_ERR_EMPTY_BINDING,
            Self::BankBoundary => COPY_ERR_BANK_BOUNDARY,
        }
    }
}

impl fmt::Display for CtrlMappingHudError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[must_use]
pub fn format_bank_label_zh(bank_offset: usize, bank_size: usize, total: usize) -> String {
    let start = bank_offset.saturating_add(1);
    let end = bank_offset.saturating_add(bank_size).min(total);
    format!("第 {start}-{end} / {total} 通道")
}

#[must_use]
pub fn format_telemetry_echo_zh(echo_ms: u32) -> String {
    format!("防回环 {echo_ms} 毫秒")
}

#[must_use]
pub fn format_telemetry_touch_return_zh(return_ms: u32) -> String {
    format!("回归 {return_ms} 毫秒")
}

#[must_use]
pub fn format_telemetry_rate_zh(fader_hz: u16, lcd_hz: u16) -> String {
    format!("推子 {fader_hz} 次/秒 · 屏幕 {lcd_hz} 次/秒")
}

#[must_use]
pub fn format_telemetry_lsb_zh(lsb_err: u8) -> String {
    format!("推子误差 {lsb_err} 级")
}

#[must_use]
pub fn format_telemetry_dropped_zh(dropped: u64) -> String {
    format!("丢弃事件 {dropped}")
}

#[must_use]
pub fn format_value_percent_zh(value_norm: f32) -> String {
    let pct = (value_norm.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("{pct}%")
}

#[must_use]
pub fn format_macro_range_zh(start_norm: f32, end_norm: f32, bindings: u8) -> String {
    let s = (start_norm.clamp(0.0, 1.0) * 100.0).round() as u32;
    let e = (end_norm.clamp(0.0, 1.0) * 100.0).round() as u32;
    let dir = if start_norm > end_norm {
        COPY_MACRO_REVERSE_TAG
    } else {
        COPY_MACRO_FORWARD_TAG
    };
    format!("{dir} {s}%-{e}% ({bindings})")
}

#[must_use]
pub fn format_conflict_footer_zh(conflict_pairs: usize) -> String {
    if conflict_pairs == 0 {
        COPY_FOOTER_NORMAL_HINT.to_string()
    } else {
        format!("{COPY_FOOTER_CONFLICT_PREFIX}：{conflict_pairs} 组")
    }
}
