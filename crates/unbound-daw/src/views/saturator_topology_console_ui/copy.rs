use crate::views::saturator_topology_console_ui::state::{
    CONSOLE_BAND_COUNT, CONSOLE_CATEGORY_COUNT, CONSOLE_KNOB_COUNT, CONSOLE_PRESET_COUNT,
    CONSOLE_TOPOLOGY_COUNT, ConsoleKnobKind,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_ACC_ROOT: &str = "多段谐波染色控制面板";
pub const COPY_ACC_CANVAS: &str = "拓扑选择、精密旋钮与预设对比控制台";
pub const COPY_CONSOLE_TITLE: &str = "谐波染色控制台";
pub const COPY_PREV_PRESET: &str = "上一套";
pub const COPY_NEXT_PRESET: &str = "下一套";
pub const COPY_SLOT_A: &str = "槽位甲";
pub const COPY_SLOT_B: &str = "槽位乙";
pub const COPY_COPY_SLOT: &str = "复制到对槽";
pub const COPY_PHASE_PREFIX: &str = "分频";
pub const COPY_PHASE_MIN: &str = "最小相位";
pub const COPY_PHASE_LIN: &str = "线性相位";
pub const COPY_ADAA_LABEL: &str = "抗混叠";
pub const COPY_AUTO_COMP: &str = "自动响度补偿";
pub const COPY_STATE_ON: &str = "开";
pub const COPY_STATE_OFF: &str = "关";
pub const COPY_BAND_BYPASS: &str = "旁";
pub const COPY_BAND_SOLO: &str = "独";
pub const COPY_BAND_MUTE: &str = "静";
pub const COPY_SECTION_BANDS: &str = "频段选择";
pub const COPY_SECTION_TOPOLOGIES: &str = "非线性拓扑";
pub const COPY_SECTION_KNOBS: &str = "精密染色旋钮";
pub const COPY_UNIT_DB: &str = "分贝";

pub const COPY_PRESET_CATEGORIES: [&str; CONSOLE_CATEGORY_COUNT] =
    ["母带", "人声", "鼓组", "贝斯", "总线", "创意"];

pub const COPY_PRESET_NAMES: [&str; CONSOLE_PRESET_COUNT] = [
    "黑盒暖管母带",
    "微晶空气激励",
    "变压器低频胶合",
    "宽场侧置光泽",
    "电子管丝绒人声",
    "中高频临场激励",
    "柔和偶次贴耳",
    "摇滚五极管穿透",
    "并行瞬态猛击",
    "军鼓波折脆裂",
    "底鼓磁芯紧致",
    "全套鼓组模拟过载",
    "次低频纯净上段激励",
    "场效应管温暖弹跳",
    "合成贝斯波折咆哮",
    "复古磁饱和稳重",
    "英式调音台胶合",
    "双管交替宽频染色",
    "中置凝实侧置闪耀",
    "透明谐波密度提升",
    "西海岸波折律动",
    "八位复古位碎纹理",
    "高低频反相动态染色",
    "极端五极管过载墙",
];

pub const COPY_BAND_NAMES: [&str; CONSOLE_BAND_COUNT] = ["低频", "中低频", "中高频", "高频"];

pub const COPY_TOPOLOGY_NAMES: [&str; CONSOLE_TOPOLOGY_COUNT] = [
    "三极管",
    "五极管",
    "场效应管",
    "变压器",
    "波折失真",
    "位碎降采",
];

pub const COPY_TOPOLOGY_SUBTITLES: [&str; CONSOLE_TOPOLOGY_COUNT] = [
    "偶次温暖",
    "奇偶张力",
    "柔和二次",
    "磁芯厚重",
    "折叠泛音",
    "阶梯纹理",
];

pub const COPY_ADAA_ORDERS: [&str; 3] = ["关闭", "一阶", "二阶"];

pub const COPY_KNOB_LABELS: [&str; CONSOLE_KNOB_COUNT] = [
    "驱动量",
    "直流偏置",
    "动态跟随",
    "中侧声道比例",
    "频段干湿比",
    "输出修剪",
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
    COPY_PHASE_PREFIX,
    COPY_PHASE_MIN,
    COPY_PHASE_LIN,
    COPY_ADAA_LABEL,
    COPY_AUTO_COMP,
    COPY_STATE_ON,
    COPY_STATE_OFF,
    COPY_BAND_BYPASS,
    COPY_BAND_SOLO,
    COPY_BAND_MUTE,
    COPY_SECTION_BANDS,
    COPY_SECTION_TOPOLOGIES,
    COPY_SECTION_KNOBS,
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
    COPY_PRESET_CATEGORIES[(index as usize) % CONSOLE_CATEGORY_COUNT]
}

#[must_use]
pub const fn preset_name_zh(preset_id: u16) -> &'static str {
    COPY_PRESET_NAMES[(preset_id as usize) % CONSOLE_PRESET_COUNT]
}

#[must_use]
pub const fn band_name_zh(band_index: u8) -> &'static str {
    COPY_BAND_NAMES[(band_index as usize) % CONSOLE_BAND_COUNT]
}

#[must_use]
pub const fn topology_name_zh(topology_index: u8) -> &'static str {
    COPY_TOPOLOGY_NAMES[(topology_index as usize) % CONSOLE_TOPOLOGY_COUNT]
}

#[must_use]
pub const fn topology_subtitle_zh(topology_index: u8) -> &'static str {
    COPY_TOPOLOGY_SUBTITLES[(topology_index as usize) % CONSOLE_TOPOLOGY_COUNT]
}

#[must_use]
pub const fn adaa_order_name_zh(order_index: u8) -> &'static str {
    COPY_ADAA_ORDERS[(order_index as usize) % 3]
}

#[must_use]
pub const fn knob_label_zh(kind: ConsoleKnobKind) -> &'static str {
    COPY_KNOB_LABELS[kind.index()]
}

#[must_use]
pub fn format_preset_readout_zh(preset_id: u16) -> String {
    let idx = (preset_id as usize) % CONSOLE_PRESET_COUNT;
    let cat_idx = idx / 4;
    format!(
        "{:02}/{:02} · {} · {}",
        idx + 1,
        CONSOLE_PRESET_COUNT,
        COPY_PRESET_CATEGORIES[cat_idx],
        COPY_PRESET_NAMES[idx]
    )
}

#[must_use]
pub fn format_phase_toggle_zh(linear_phase: bool) -> String {
    let mode = if linear_phase {
        COPY_PHASE_LIN
    } else {
        COPY_PHASE_MIN
    };
    format!("{COPY_PHASE_PREFIX}：{mode}")
}

#[must_use]
pub fn format_auto_comp_zh(enabled: bool) -> String {
    let status = if enabled {
        COPY_STATE_ON
    } else {
        COPY_STATE_OFF
    };
    format!("{COPY_AUTO_COMP}：{status}")
}

#[must_use]
pub fn format_knob_value_zh(kind: ConsoleKnobKind, raw: f32) -> String {
    let v = if raw.is_finite() { raw } else { 0.0 };
    match kind {
        ConsoleKnobKind::DriveDb => {
            let clamped = v.clamp(0.0, 36.0);
            format!("+{clamped:.1} {COPY_UNIT_DB}")
        }
        ConsoleKnobKind::BiasDc => {
            let pct = (v.clamp(-1.0, 1.0) * 100.0).round() as i32;
            if pct > 0 {
                format!("正偏 +{pct}%")
            } else if pct < 0 {
                format!("负偏 {pct}%")
            } else {
                String::from("中性 0%")
            }
        }
        ConsoleKnobKind::DynamicsDepth => {
            let pct = (v.clamp(-1.0, 1.0) * 100.0).round() as i32;
            if pct > 0 {
                format!("正向激励 +{pct}%")
            } else if pct < 0 {
                format!("反向压缩 {pct}%")
            } else {
                String::from("静态 0%")
            }
        }
        ConsoleKnobKind::MsRatio => {
            let pct = (v.clamp(-1.0, 1.0) * 100.0).round() as i32;
            if pct > 0 {
                format!("侧置 +{pct}%")
            } else if pct < 0 {
                format!("中置 {pct}%")
            } else {
                String::from("立体声均衡")
            }
        }
        ConsoleKnobKind::BandMix => {
            let pct = (v.clamp(0.0, 1.0) * 100.0).round() as i32;
            format!("湿声 {pct}%")
        }
        ConsoleKnobKind::OutputTrimDb => {
            let clamped = v.clamp(-18.0, 18.0);
            if clamped >= 0.0 {
                format!("+{clamped:.1} {COPY_UNIT_DB}")
            } else {
                format!("{clamped:.1} {COPY_UNIT_DB}")
            }
        }
    }
}
