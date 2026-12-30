use crate::views::analog_filter_mod_console_ui::state::{
    ANAFILT_CONSOLE_CATEGORY_COUNT, ANAFILT_CONSOLE_CIRCUIT_COUNT, ANAFILT_CONSOLE_KNOB_COUNT,
    ANAFILT_CONSOLE_NODE_COUNT, ANAFILT_CONSOLE_PRESET_COUNT, ANAFILT_CONSOLE_RESPONSE_COUNT,
    ANAFILT_CONSOLE_ROUTING_COUNT, ConsoleCircuitKind, ConsoleKnobId, ConsoleResponseKind,
    ConsoleRoutingKind,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_ACC_ROOT: &str = "模拟滤波器组路由、电路模型与精密旋钮控制台";
pub const COPY_ACC_CANVAS: &str = "预设对比、路由拓扑、电路模型与六旋钮控制面板";
pub const COPY_CONSOLE_TITLE: &str = "模拟滤波控制台";
pub const COPY_PREV_PRESET: &str = "上一套";
pub const COPY_NEXT_PRESET: &str = "下一套";
pub const COPY_SLOT_A: &str = "槽位甲";
pub const COPY_SLOT_B: &str = "槽位乙";
pub const COPY_COPY_SLOT: &str = "复制到对槽";
pub const COPY_ROUTING_LABEL: &str = "路由";
pub const COPY_RESPONSE_LABEL: &str = "响应";
pub const COPY_MOD_LABEL: &str = "调制源";
pub const COPY_NODE_ON: &str = "启";
pub const COPY_NODE_BYPASS: &str = "旁";
pub const COPY_STATE_ON: &str = "开";
pub const COPY_STATE_OFF: &str = "关";
pub const COPY_MOD_ENV: &str = "包络跟随";
pub const COPY_MOD_LFO: &str = "低频振荡";
pub const COPY_MOD_STEP: &str = "步进音序";
pub const COPY_UNIT_HZ: &str = "赫兹";
pub const COPY_UNIT_KHZ: &str = "千赫";
pub const COPY_UNIT_DB: &str = "分贝";

pub const COPY_PRESET_CATEGORIES: [&str; ANAFILT_CONSOLE_CATEGORY_COUNT] = [
    "经典梯形",
    "酸性自激",
    "元音共振",
    "放克哇音",
    "步进脉冲",
    "空间塑形",
];

pub const COPY_PRESET_NAMES: [&str; ANAFILT_CONSOLE_PRESET_COUNT] = [
    "温暖四极低通扫频",
    "醇厚低频共振增强",
    "丝滑高频柔和衰减",
    "双级梯形厚重铺底",
    "经典三零三酸性滑音",
    "尖峰自激过载切割",
    "重度反馈尖啸律动",
    "高通尖峰电音切分",
    "元音扫频说话质感",
    "宽阔合唱元音变形",
    "低沉喉音动态共振",
    "双节点交叉元音律动",
    "经典放克自动哇音",
    "瞬态跟随贝斯吐音",
    "反向包络收缩滤波",
    "吉他清脆切分哇音",
    "十六步切分律动脉冲",
    "八步摇摆合成铺底",
    "平滑滑音波浪切分",
    "低频泵感节奏门限",
    "左右错相宽幅扫频",
    "中侧分离侧边提亮",
    "双带通立体声共振",
    "精细陷波动态相位",
];

pub const COPY_ROUTING_NAMES: [&str; ANAFILT_CONSOLE_ROUTING_COUNT] =
    ["串联", "并联", "左右分离", "中侧矩阵"];

pub const COPY_NODE_NAMES: [&str; ANAFILT_CONSOLE_NODE_COUNT] =
    ["滤波一", "滤波二", "滤波三", "滤波四"];

pub const COPY_CIRCUIT_NAMES: [&str; ANAFILT_CONSOLE_CIRCUIT_COUNT] = [
    "晶体管梯形",
    "二极管尖峰",
    "态变量连续",
    "酸性二极管",
    "三联元音",
];

pub const COPY_CIRCUIT_SUBTITLES: [&str; ANAFILT_CONSOLE_CIRCUIT_COUNT] = [
    "四极级间饱和",
    "尖锐共振自激",
    "连续形态变形",
    "不对称酸削波",
    "五元音共振峰",
];

pub const COPY_RESPONSE_NAMES: [&str; ANAFILT_CONSOLE_RESPONSE_COUNT] =
    ["低通", "高通", "带通", "陷波"];

pub const COPY_KNOB_LABELS: [&str; ANAFILT_CONSOLE_KNOB_COUNT] = [
    "截止频率",
    "共振峰度",
    "模拟驱动",
    "反馈深度",
    "包络深度",
    "干湿混合",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_CONSOLE_TITLE,
    COPY_PREV_PRESET,
    COPY_NEXT_PRESET,
    COPY_SLOT_A,
    COPY_SLOT_B,
    COPY_COPY_SLOT,
    COPY_ROUTING_LABEL,
    COPY_RESPONSE_LABEL,
    COPY_MOD_LABEL,
    COPY_NODE_ON,
    COPY_NODE_BYPASS,
    COPY_STATE_ON,
    COPY_STATE_OFF,
    COPY_MOD_ENV,
    COPY_MOD_LFO,
    COPY_MOD_STEP,
    COPY_UNIT_HZ,
    COPY_UNIT_KHZ,
    COPY_UNIT_DB,
];

#[must_use]
pub const fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "暗夜主题",
        DawThemeId::Light => "浅色主题",
        DawThemeId::WarmAnalog => "暖模拟主题",
        DawThemeId::HighContrast => "高对比主题",
    }
}

#[must_use]
pub const fn category_name_zh(index: u8) -> &'static str {
    COPY_PRESET_CATEGORIES[(index as usize) % ANAFILT_CONSOLE_CATEGORY_COUNT]
}

#[must_use]
pub const fn preset_name_zh(preset_id: u16) -> &'static str {
    COPY_PRESET_NAMES[(preset_id as usize) % ANAFILT_CONSOLE_PRESET_COUNT]
}

#[must_use]
pub const fn routing_name_zh(kind: ConsoleRoutingKind) -> &'static str {
    COPY_ROUTING_NAMES[kind.index()]
}

#[must_use]
pub const fn node_name_zh(node_index: u8) -> &'static str {
    COPY_NODE_NAMES[(node_index as usize) % ANAFILT_CONSOLE_NODE_COUNT]
}

#[must_use]
pub const fn circuit_name_zh(kind: ConsoleCircuitKind) -> &'static str {
    COPY_CIRCUIT_NAMES[kind.index()]
}

#[must_use]
pub const fn circuit_subtitle_zh(kind: ConsoleCircuitKind) -> &'static str {
    COPY_CIRCUIT_SUBTITLES[kind.index()]
}

#[must_use]
pub const fn response_name_zh(kind: ConsoleResponseKind) -> &'static str {
    COPY_RESPONSE_NAMES[kind.index()]
}

#[must_use]
pub const fn knob_label_zh(knob: ConsoleKnobId) -> &'static str {
    COPY_KNOB_LABELS[knob.index()]
}

#[must_use]
pub fn format_preset_readout_zh(preset_id: u16) -> String {
    let idx = (preset_id as usize) % ANAFILT_CONSOLE_PRESET_COUNT;
    let cat_idx = idx / 4;
    format!(
        "{:02}/{:02} · {} · {}",
        idx + 1,
        ANAFILT_CONSOLE_PRESET_COUNT,
        COPY_PRESET_CATEGORIES[cat_idx],
        COPY_PRESET_NAMES[idx]
    )
}

#[must_use]
pub fn format_mod_toggle_zh(label: &str, enabled: bool) -> String {
    let status = if enabled {
        COPY_STATE_ON
    } else {
        COPY_STATE_OFF
    };
    format!("{label}·{status}")
}

#[must_use]
pub fn format_knob_value_zh(knob: ConsoleKnobId, raw: f32) -> String {
    let v = if raw.is_finite() {
        raw
    } else {
        knob.default_value()
    };
    match knob {
        ConsoleKnobId::CutoffHz => {
            let hz = v.clamp(20.0, 20000.0);
            if hz >= 1000.0 {
                format!("{:.2} {COPY_UNIT_KHZ}", hz / 1000.0)
            } else {
                format!("{hz:.0} {COPY_UNIT_HZ}")
            }
        }
        ConsoleKnobId::Resonance => {
            let pct = (v.clamp(0.0, 0.99) * 100.0).round() as i32;
            format!("{pct}%")
        }
        ConsoleKnobId::AnalogDriveDb => {
            let db = v.clamp(0.0, 24.0);
            format!("+{db:.1} {COPY_UNIT_DB}")
        }
        ConsoleKnobId::FeedbackAmount => {
            let pct = (v.clamp(-0.85, 0.85) * 100.0).round() as i32;
            if pct > 0 {
                format!("正反馈 +{pct}%")
            } else if pct < 0 {
                format!("负反馈 {pct}%")
            } else {
                String::from("中性 0%")
            }
        }
        ConsoleKnobId::EnvelopeDepth => {
            let pct = (v.clamp(-1.0, 1.0) * 100.0).round() as i32;
            if pct > 0 {
                format!("正向 +{pct}%")
            } else if pct < 0 {
                format!("反向 {pct}%")
            } else {
                String::from("静止 0%")
            }
        }
        ConsoleKnobId::DryWetMix => {
            let pct = (v.clamp(0.0, 1.0) * 100.0).round() as i32;
            format!("湿声 {pct}%")
        }
    }
}
