use crate::views::hardware_surface_ui::state::{CalibrationStep, HardwareUiProtocolTab};

pub const COPY_ACC_ROOT: &str = "硬件控制面映射矩阵与电动推子校准面板";
pub const COPY_ACC_CANVAS: &str =
    "包含协议切换页签、八通道映射矩阵、液晶预览屏、三点校准标尺与防拉链参数条";

pub const COPY_PANEL_TITLE: &str = "硬件控制面映射与校准";
pub const COPY_PANEL_SUBTITLE: &str = "双向协议映射 · 液晶预览 · 电动推子三点校准 · 防拉链平滑";

pub const COPY_TAB_MCU: &str = "MCU 协议";
pub const COPY_TAB_HUI: &str = "HUI 协议";
pub const COPY_TAB_OSC: &str = "OSC 1.1";

pub const COPY_STATUS_ONLINE: &str = "设备在线";
pub const COPY_STATUS_OFFLINE: &str = "设备离线";
pub const COPY_HEARTBEAT_IDLE: &str = "心跳待机";

pub const COPY_BANK_PREV: &str = "上一组";
pub const COPY_BANK_NEXT: &str = "下一组";
pub const COPY_BANK_LABEL: &str = "通道组偏移";

pub const COPY_SCRIBBLE_TITLE: &str = "液晶字符条实时预览";
pub const COPY_MATRIX_TITLE: &str = "八通道映射矩阵";

pub const COPY_LED_MUTE: &str = "静";
pub const COPY_LED_SOLO: &str = "独";
pub const COPY_LED_REC: &str = "录";
pub const COPY_TOUCHED: &str = "触控中";
pub const COPY_CALIBRATED: &str = "已校准";
pub const COPY_UNCALIBRATED: &str = "待校准";

pub const COPY_CALIBRATION_TITLE: &str = "电动推子三点行程校准";
pub const COPY_CALIBRATION_START: &str = "开始校准";
pub const COPY_CALIBRATION_MIN: &str = "采集底端零点";
pub const COPY_CALIBRATION_UNITY: &str = "采集 0 dB 位";
pub const COPY_CALIBRATION_MAX: &str = "采集顶端满程";
pub const COPY_CALIBRATION_SWEEP: &str = "推子扫程自检";

pub const COPY_STEP_IDLE: &str = "等待校准指令";
pub const COPY_STEP_MIN: &str = "请将电动推子推至底端并采集";
pub const COPY_STEP_UNITY: &str = "请将电动推子推至 0 dB 刻度并采集";
pub const COPY_STEP_MAX: &str = "请将电动推子推至顶端并采集";
pub const COPY_STEP_VERIFIED: &str = "三点行程校准已通过验证";

pub const COPY_DEZIPPER_TITLE: &str = "推子防拉链平滑与接管模式";
pub const COPY_SMOOTHING_LABEL: &str = "平滑时间常数";
pub const COPY_TAKEOVER_LABEL: &str = "接管策略";
pub const COPY_TAKEOVER_IMMEDIATE: &str = "立即跳变";
pub const COPY_TAKEOVER_PICKUP: &str = "拾取锁定";
pub const COPY_TAKEOVER_SCALING: &str = "比例缩放";

pub const COPY_FOOTER_HINT: &str = "点击通道条可选中校准目标，拖动或点击平滑条可调整防拉链时间常数";

pub const COPY_DEFAULT_TRACK_NAMES: [&str; 8] = [
    "底鼓主轨",
    "军鼓主轨",
    "贝斯低音",
    "钢琴织体",
    "弦乐铺底",
    "主奏合成",
    "主唱人声",
    "空间混响",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_TAB_MCU,
    COPY_TAB_HUI,
    COPY_TAB_OSC,
    COPY_STATUS_ONLINE,
    COPY_STATUS_OFFLINE,
    COPY_HEARTBEAT_IDLE,
    COPY_BANK_PREV,
    COPY_BANK_NEXT,
    COPY_BANK_LABEL,
    COPY_SCRIBBLE_TITLE,
    COPY_MATRIX_TITLE,
    COPY_LED_MUTE,
    COPY_LED_SOLO,
    COPY_LED_REC,
    COPY_TOUCHED,
    COPY_CALIBRATED,
    COPY_UNCALIBRATED,
    COPY_CALIBRATION_TITLE,
    COPY_CALIBRATION_START,
    COPY_CALIBRATION_MIN,
    COPY_CALIBRATION_UNITY,
    COPY_CALIBRATION_MAX,
    COPY_CALIBRATION_SWEEP,
    COPY_STEP_IDLE,
    COPY_STEP_MIN,
    COPY_STEP_UNITY,
    COPY_STEP_MAX,
    COPY_STEP_VERIFIED,
    COPY_DEZIPPER_TITLE,
    COPY_SMOOTHING_LABEL,
    COPY_TAKEOVER_LABEL,
    COPY_TAKEOVER_IMMEDIATE,
    COPY_TAKEOVER_PICKUP,
    COPY_TAKEOVER_SCALING,
    COPY_FOOTER_HINT,
];

#[must_use]
pub const fn protocol_tab_label_zh(tab: HardwareUiProtocolTab) -> &'static str {
    match tab {
        HardwareUiProtocolTab::Mcu => COPY_TAB_MCU,
        HardwareUiProtocolTab::Hui => COPY_TAB_HUI,
        HardwareUiProtocolTab::Osc11 => COPY_TAB_OSC,
    }
}

#[must_use]
pub const fn calibration_step_label_zh(step: CalibrationStep) -> &'static str {
    match step {
        CalibrationStep::Idle => COPY_STEP_IDLE,
        CalibrationStep::CaptureBottomMin => COPY_STEP_MIN,
        CalibrationStep::CaptureUnity0dB => COPY_STEP_UNITY,
        CalibrationStep::CaptureTopMax => COPY_STEP_MAX,
        CalibrationStep::Verified => COPY_STEP_VERIFIED,
    }
}

#[must_use]
pub const fn takeover_mode_label_zh(index: u8) -> &'static str {
    match index {
        0 => COPY_TAKEOVER_IMMEDIATE,
        1 => COPY_TAKEOVER_PICKUP,
        _ => COPY_TAKEOVER_SCALING,
    }
}

#[must_use]
pub fn format_bank_range_zh(bank_offset: u16) -> String {
    let start = u32::from(bank_offset).saturating_add(1);
    let end = start.saturating_add(7);
    format!("第 {start:02}–{end:02} 轨")
}

#[must_use]
pub fn format_rtt_ms_zh(rtt_ms: Option<u32>) -> String {
    match rtt_ms {
        Some(ms) => format!("心跳往返 {ms} 毫秒"),
        None => COPY_HEARTBEAT_IDLE.to_string(),
    }
}

#[must_use]
pub fn format_smoothing_ms_zh(ms: f32) -> String {
    let safe = if ms.is_finite() {
        ms.clamp(1.0, 120.0)
    } else {
        20.0
    };
    format!("{safe:.1} 毫秒")
}

#[must_use]
pub fn format_strip_index_zh(strip_index: u8) -> String {
    format!("通道 {:02}", u16::from(strip_index).saturating_add(1))
}

#[must_use]
pub fn format_fader_db_zh(norm: f32) -> String {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if clamped <= 0.005 {
        return "-∞ dB".to_string();
    }
    let db = if clamped >= 0.75 {
        (clamped - 0.75) * 40.0
    } else {
        (clamped / 0.75 - 1.0) * 60.0
    };
    if db >= 0.05 {
        format!("+{db:.1} dB")
    } else if db <= -0.05 {
        format!("{db:.1} dB")
    } else {
        "0.0 dB".to_string()
    }
}
