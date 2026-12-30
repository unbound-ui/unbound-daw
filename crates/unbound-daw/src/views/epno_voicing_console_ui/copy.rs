use crate::views::epno_voicing_console_ui::state::{
    EPNO_CATEGORY_COUNT, EPNO_KNOB_COUNT, EPNO_MODEL_COUNT, EPNO_PICKUP_SWITCH_COUNT,
    EPNO_PRESET_COUNT, EPNO_TREMOLO_MODE_COUNT, EpnoKnobId, EpnoModelKind, EpnoPickupSwitchMode,
    EpnoTremoloMode,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_ACC_ROOT: &str = "机电电钢音色控制台主容器";
pub const COPY_ACC_CANVAS: &str = "机电电钢音色控制台交互画布";
pub const COPY_CONSOLE_TITLE: &str = "机电电钢控制台";
pub const COPY_PREV_PRESET: &str = "上一套";
pub const COPY_NEXT_PRESET: &str = "下一套";
pub const COPY_SLOT_A: &str = "槽位甲";
pub const COPY_SLOT_B: &str = "槽位乙";
pub const COPY_COPY_SLOT: &str = "复制到对槽";
pub const COPY_PICKUP_SECTION: &str = "拾音切换";
pub const COPY_TREMOLO_SECTION: &str = "颤音模式";
pub const COPY_SUSTAIN_ON: &str = "延音踏板·踩下";
pub const COPY_SUSTAIN_OFF: &str = "延音踏板·抬起";
pub const COPY_AUDITION_KEY: &str = "试听琴键";
pub const COPY_AUDITION_ACTIVE: &str = "试听发声中";

pub const COPY_MODEL_NAMES: [&str; EPNO_MODEL_COUNT] =
    ["七三舞台", "标志款", "二百型簧片", "六型切向击弦"];

pub const COPY_CATEGORY_NAMES: [&str; EPNO_CATEGORY_COUNT] = [
    "经典舞台",
    "灵歌放克",
    "霓虹氛围",
    "切向击弦",
    "摇滚过载",
    "现代制作",
];

pub const COPY_PRESET_NAMES: [&str; EPNO_PRESET_COUNT] = [
    "七三舞台柔暖音色",
    "标志款醇厚咆哮",
    "经典爵士圆润和弦",
    "清澈钟声独奏",
    "放克切分簧片",
    "律动偏置吠叫",
    "复古双琴叠加感",
    "暖色过载伴奏",
    "宽幅立体声摇摆",
    "梦境慢速平移颤音",
    "深夜低音共鸣垫",
    "温柔晶体泛音",
    "经典六型放克拨弦",
    "中频凹陷清脆切分",
    "硬核失真锐利击弦",
    "低音紧致律动弦",
    "电子管边缘微破音",
    "硬朗舞台咆哮独奏",
    "复古二百型嘶吼",
    "重度过载冲锋键",
    "极净棚录直通电钢",
    "明亮流行透明铺底",
    "宽景谐波颤音垫",
    "短促打击合成键",
];

pub const COPY_PICKUP_SWITCH_NAMES: [&str; EPNO_PICKUP_SWITCH_COUNT] =
    ["全通", "低切", "中凹", "高亮"];

pub const COPY_TREMOLO_MODE_NAMES: [&str; EPNO_TREMOLO_MODE_COUNT] =
    ["关闭", "单声道颤音", "立体声平移", "谐波颤音"];

pub const COPY_KNOB_LABELS: [&str; EPNO_KNOB_COUNT] = [
    "锤毡硬度",
    "钟声泛音比",
    "止音回落声",
    "前级驱动",
    "颤音速率",
    "颤音深度",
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
    COPY_PICKUP_SECTION,
    COPY_TREMOLO_SECTION,
    COPY_SUSTAIN_ON,
    COPY_SUSTAIN_OFF,
    COPY_AUDITION_KEY,
    COPY_AUDITION_ACTIVE,
    "暗夜",
    "浅色",
    "暖模拟",
    "高对比",
];

#[must_use]
pub const fn model_name_zh(model: EpnoModelKind) -> &'static str {
    COPY_MODEL_NAMES[model.as_index()]
}

#[must_use]
pub const fn category_name_zh(category_index: usize) -> &'static str {
    COPY_CATEGORY_NAMES[category_index % EPNO_CATEGORY_COUNT]
}

#[must_use]
pub const fn preset_name_zh(preset_index: usize) -> &'static str {
    COPY_PRESET_NAMES[preset_index % EPNO_PRESET_COUNT]
}

#[must_use]
pub const fn pickup_switch_name_zh(mode: EpnoPickupSwitchMode) -> &'static str {
    COPY_PICKUP_SWITCH_NAMES[mode.as_index()]
}

#[must_use]
pub const fn tremolo_mode_name_zh(mode: EpnoTremoloMode) -> &'static str {
    COPY_TREMOLO_MODE_NAMES[mode.as_index()]
}

#[must_use]
pub const fn knob_label_zh(knob: EpnoKnobId) -> &'static str {
    COPY_KNOB_LABELS[knob.as_index()]
}

#[must_use]
pub const fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "暗夜",
        DawThemeId::Light => "浅色",
        DawThemeId::WarmAnalog => "暖模拟",
        DawThemeId::HighContrast => "高对比",
    }
}

#[must_use]
pub fn format_preset_readout_zh(preset_index: usize) -> String {
    let idx = preset_index % EPNO_PRESET_COUNT;
    format!(
        "{:02}/{} · {}",
        idx + 1,
        EPNO_PRESET_COUNT,
        preset_name_zh(idx)
    )
}

#[must_use]
pub fn format_knob_value_zh(knob: EpnoKnobId, value: f32) -> String {
    let clamped = knob.clamp(value);
    match knob {
        EpnoKnobId::HammerHardness
        | EpnoKnobId::BellMix
        | EpnoKnobId::DamperNoise
        | EpnoKnobId::TremoloDepth => {
            let pct = (clamped * 100.0).round() as i32;
            format!("{pct}%")
        }
        EpnoKnobId::PreampDriveDb => {
            format!("+{clamped:.1} 分贝")
        }
        EpnoKnobId::TremoloRateHz => {
            format!("{clamped:.1} 赫兹")
        }
    }
}
