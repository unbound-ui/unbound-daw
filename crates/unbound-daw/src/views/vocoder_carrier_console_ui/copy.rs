use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocoder_carrier_console_ui::state::{
    CONSOLE_BAND_PRESET_COUNT, CONSOLE_CARRIER_COUNT, CONSOLE_CATEGORY_COUNT, CONSOLE_KNOB_COUNT,
    CONSOLE_MODE_COUNT, CONSOLE_PRESET_COUNT, CONSOLE_SIBILANCE_COUNT, VocoderKnobKind,
};

pub const COPY_CONSOLE_TITLE: &str = "声码载波与话筒管控制台";
pub const COPY_ACC_ROOT: &str = "声码载波与话筒管控制台根容器";
pub const COPY_ACC_CANVAS: &str = "声码载波与话筒管控制台画布";
pub const COPY_PREV_PRESET: &str = "上一套";
pub const COPY_NEXT_PRESET: &str = "下一套";
pub const COPY_SLOT_A: &str = "甲槽";
pub const COPY_SLOT_B: &str = "乙槽";
pub const COPY_COPY_SLOT: &str = "槽位复制";
pub const COPY_MODE_LABEL: &str = "合成模式";
pub const COPY_BAND_LABEL: &str = "频段数";
pub const COPY_OCTAVE_LABEL: &str = "载波八度";
pub const COPY_SIBILANCE_LABEL: &str = "齿音处理";
pub const COPY_CHORD_HOLD: &str = "和弦保持";
pub const COPY_FREEZE: &str = "频段冻结";
pub const COPY_RESET_MATRIX: &str = "矩阵复位";

pub const COPY_PRESET_CATEGORIES: [&str; CONSOLE_CATEGORY_COUNT] = [
    "复古声码",
    "放克话筒管",
    "现代电音",
    "电影机械",
    "合唱铺底",
    "节奏交叉",
];

pub const COPY_PRESET_NAMES: [&str; CONSOLE_PRESET_COUNT] = [
    "复古磁带人声",
    "模拟暖色声码",
    "八十年代人声",
    "温暖电台播音",
    "经典放克话筒",
    "蓝调滑音口管",
    "灵魂律动话筒",
    "低音弹拨谈话",
    "未来霓虹电音",
    "清亮流行声码",
    "宽广立体电声",
    "炫彩高频电音",
    "科幻机甲播报",
    "深空铁卫语声",
    "赛博机械低语",
    "金属共鸣指令",
    "天籁和声铺底",
    "宽阔圣咏合唱",
    "丝绒弦乐人声",
    "梦幻漂浮和声",
    "碎拍节奏交叉",
    "脉冲门控交叉",
    "鼓组轮廓合成",
    "律动切片声码",
];

pub const COPY_ENGINE_MODES: [&str; CONSOLE_MODE_COUNT] =
    ["模拟声码", "听觉声码", "话筒管", "交叉合成"];

pub const COPY_BAND_PRESETS: [&str; CONSOLE_BAND_PRESET_COUNT] = ["8段", "16段", "24段", "32段"];

pub const COPY_CARRIER_NAMES: [&str; CONSOLE_CARRIER_COUNT] =
    ["锯齿波", "脉宽方波", "超级锯齿", "合唱噪声", "外部侧链"];

pub const COPY_CARRIER_SUBTITLES: [&str; CONSOLE_CARRIER_COUNT] = [
    "经典丰满谐波",
    "中空方波质感",
    "宽广多声叠波",
    "柔和气声底噪",
    "引入外部信号",
];

pub const COPY_SIBILANCE_MODES: [&str; CONSOLE_SIBILANCE_COUNT] = ["关闭", "噪波注入", "高频直通"];

pub const COPY_KNOB_LABELS: [&str; CONSOLE_KNOB_COUNT] = [
    "包络起音",
    "包络释音",
    "共振峰偏移",
    "频段带宽",
    "齿音清晰度",
    "干湿混合比",
];

pub const UI_COPY_CATALOG: [&str; 19] = [
    COPY_CONSOLE_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PREV_PRESET,
    COPY_NEXT_PRESET,
    COPY_SLOT_A,
    COPY_SLOT_B,
    COPY_COPY_SLOT,
    COPY_MODE_LABEL,
    COPY_BAND_LABEL,
    COPY_OCTAVE_LABEL,
    COPY_SIBILANCE_LABEL,
    COPY_CHORD_HOLD,
    COPY_FREEZE,
    COPY_RESET_MATRIX,
    "深色工作台",
    "浅色明亮",
    "暖色模拟",
    "高对比度",
];

#[must_use]
pub fn category_name_zh(index: u8) -> &'static str {
    COPY_PRESET_CATEGORIES[(index as usize) % CONSOLE_CATEGORY_COUNT]
}

#[must_use]
pub fn preset_name_zh(preset_id: u16) -> &'static str {
    COPY_PRESET_NAMES[(preset_id as usize) % CONSOLE_PRESET_COUNT]
}

#[must_use]
pub fn engine_mode_name_zh(index: u8) -> &'static str {
    COPY_ENGINE_MODES[(index as usize) % CONSOLE_MODE_COUNT]
}

#[must_use]
pub fn band_preset_name_zh(index: u8) -> &'static str {
    COPY_BAND_PRESETS[(index as usize) % CONSOLE_BAND_PRESET_COUNT]
}

#[must_use]
pub fn carrier_name_zh(index: u8) -> &'static str {
    COPY_CARRIER_NAMES[(index as usize) % CONSOLE_CARRIER_COUNT]
}

#[must_use]
pub fn carrier_subtitle_zh(index: u8) -> &'static str {
    COPY_CARRIER_SUBTITLES[(index as usize) % CONSOLE_CARRIER_COUNT]
}

#[must_use]
pub fn sibilance_mode_name_zh(index: u8) -> &'static str {
    COPY_SIBILANCE_MODES[(index as usize) % CONSOLE_SIBILANCE_COUNT]
}

#[must_use]
pub fn knob_label_zh(kind: VocoderKnobKind) -> &'static str {
    COPY_KNOB_LABELS[kind.index()]
}

#[must_use]
pub fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "深色工作台",
        DawThemeId::Light => "浅色明亮",
        DawThemeId::WarmAnalog => "暖色模拟",
        DawThemeId::HighContrast => "高对比度",
    }
}

#[must_use]
pub fn format_preset_readout_zh(preset_id: u16, custom_name: &str) -> String {
    let idx = (preset_id as usize) % CONSOLE_PRESET_COUNT;
    let display = if custom_name.trim().is_empty() {
        COPY_PRESET_NAMES[idx]
    } else {
        custom_name
    };
    format!("{:02} · {}", idx + 1, display)
}

#[must_use]
pub fn format_octave_label_zh(octave: i8) -> String {
    let clamped = octave.clamp(-2, 2);
    if clamped == 0 {
        "原调".to_string()
    } else if clamped > 0 {
        format!("+{}", clamped)
    } else {
        format!("{}", clamped)
    }
}

#[must_use]
pub fn format_knob_value_zh(kind: VocoderKnobKind, value: f32) -> String {
    let (min_v, max_v) = kind.bounds();
    let v = if value.is_finite() {
        value.clamp(min_v, max_v)
    } else {
        kind.default_value()
    };
    match kind {
        VocoderKnobKind::EnvAttackMs | VocoderKnobKind::EnvReleaseMs => {
            format!("{v:.1} 毫秒")
        }
        VocoderKnobKind::FormantShiftSemitones => {
            if v.abs() < 0.05 {
                "0.0 半音".to_string()
            } else {
                format!("{v:+.1} 半音")
            }
        }
        VocoderKnobKind::BandwidthScale
        | VocoderKnobKind::SibilanceSensitivity
        | VocoderKnobKind::DryWetMix => {
            format!("{:.0}%", (v * 100.0).round())
        }
    }
}
