use crate::views::acoustic_drum_bleed_console_ui::state::{
    ACDRUM_CONSOLE_CATEGORY_COUNT, ACDRUM_CONSOLE_KNOB_COUNT, ACDRUM_CONSOLE_MATERIAL_COUNT,
    ACDRUM_CONSOLE_MIC_COUNT, ACDRUM_CONSOLE_PRESET_COUNT, ACDRUM_CONSOLE_ROOM_COUNT, DrumKnobId,
    DrumRoomProfile, DrumShellMaterial,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_ACC_ROOT: &str = "原声鼓多麦串音控制台";
pub const COPY_ACC_CANVAS: &str = "原声鼓多麦串音控制画布";
pub const COPY_CONSOLE_TITLE: &str = "原声鼓多麦串音控制台";
pub const COPY_PREV_PRESET: &str = "上一套";
pub const COPY_NEXT_PRESET: &str = "下一套";
pub const COPY_SLOT_A: &str = "槽位甲";
pub const COPY_SLOT_B: &str = "槽位乙";
pub const COPY_COPY_SLOT: &str = "复制到对槽";
pub const COPY_MATERIAL_LABEL: &str = "鼓腔材质";
pub const COPY_MIXER_SECTION_TITLE: &str = "多麦串音混音条";
pub const COPY_ROOM_LABEL: &str = "房间声学";
pub const COPY_KNOBS_SECTION_TITLE: &str = "鼓腔与母线精密控制";
pub const COPY_MIC_PHASE: &str = "Ø";
pub const COPY_MIC_MUTE: &str = "静";
pub const COPY_MIC_SOLO: &str = "独";
pub const COPY_BLEED_PREFIX: &str = "串音";

pub const COPY_PRESET_CATEGORIES: [&str; ACDRUM_CONSOLE_CATEGORY_COUNT] = [
    "经典摇滚",
    "爵士原声",
    "现代流行",
    "重型金属",
    "复古放克",
    "影视打击",
];

pub const COPY_PRESET_NAMES: [&str; ACDRUM_CONSOLE_PRESET_COUNT] = [
    "英伦复古摇滚套鼓",
    "体育场大房间重击",
    "七十年代暖磁带套鼓",
    "车库原声干脆鼓组",
    "纽约俱乐部原声爵士",
    "刷子轻抚木质套鼓",
    "三重奏温暖原声套鼓",
    "午夜酒廊近场鼓组",
    "流行金曲紧致套鼓",
    "清澈现代录音棚套鼓",
    "轻快律动流行套鼓",
    "宽阔副歌贴耳套鼓",
    "双踩紧致金属套鼓",
    "重锤高张力军鼓套鼓",
    "现代前卫金属鼓组",
    "低频冲击重型套鼓",
    "七零干声放克套鼓",
    "灵魂乐紧致军鼓套鼓",
    "复古单声道律动鼓组",
    "灵动切分节奏套鼓",
    "交响大厅史诗套鼓",
    "悬疑深沉巨型通鼓",
    "大片动作冲击套鼓",
    "宽银幕原声群鼓",
];

pub const COPY_SHELL_MATERIALS: [&str; ACDRUM_CONSOLE_MATERIAL_COUNT] =
    ["枫木", "桦木", "桃花心木", "黄铜", "精钢"];

pub const COPY_SHELL_MATERIAL_SUBTITLES: [&str; ACDRUM_CONSOLE_MATERIAL_COUNT] =
    ["温暖均衡", "清晰聚焦", "低频醇厚", "明亮丰满", "凌厉穿透"];

pub const COPY_MIC_BUS_NAMES: [&str; ACDRUM_CONSOLE_MIC_COUNT] = [
    "底鼓近麦",
    "军鼓顶麦",
    "军鼓底麦",
    "踩镲近麦",
    "通鼓近麦",
    "镲片点麦",
    "顶置立体声",
    "房间立体声",
];

pub const COPY_ROOM_PROFILES: [&str; ACDRUM_CONSOLE_ROOM_COUNT] =
    ["干声棚", "木质录音室", "石墙现场厅", "音乐厅"];

pub const COPY_KNOB_LABELS: [&str; ACDRUM_CONSOLE_KNOB_COUNT] = [
    "音高微调",
    "鼓膜阻尼",
    "响弦张力",
    "响弦交感",
    "全局串音",
    "母线激励",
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
    COPY_MATERIAL_LABEL,
    COPY_MIXER_SECTION_TITLE,
    COPY_ROOM_LABEL,
    COPY_KNOBS_SECTION_TITLE,
    COPY_MIC_MUTE,
    COPY_MIC_SOLO,
    COPY_BLEED_PREFIX,
    COPY_PRESET_CATEGORIES[0],
    COPY_PRESET_CATEGORIES[1],
    COPY_PRESET_CATEGORIES[2],
    COPY_PRESET_CATEGORIES[3],
    COPY_PRESET_CATEGORIES[4],
    COPY_PRESET_CATEGORIES[5],
    COPY_SHELL_MATERIALS[0],
    COPY_SHELL_MATERIALS[1],
    COPY_SHELL_MATERIALS[2],
    COPY_SHELL_MATERIALS[3],
    COPY_SHELL_MATERIALS[4],
    COPY_SHELL_MATERIAL_SUBTITLES[0],
    COPY_SHELL_MATERIAL_SUBTITLES[1],
    COPY_SHELL_MATERIAL_SUBTITLES[2],
    COPY_SHELL_MATERIAL_SUBTITLES[3],
    COPY_SHELL_MATERIAL_SUBTITLES[4],
    COPY_MIC_BUS_NAMES[0],
    COPY_MIC_BUS_NAMES[1],
    COPY_MIC_BUS_NAMES[2],
    COPY_MIC_BUS_NAMES[3],
    COPY_MIC_BUS_NAMES[4],
    COPY_MIC_BUS_NAMES[5],
    COPY_MIC_BUS_NAMES[6],
    COPY_MIC_BUS_NAMES[7],
    COPY_ROOM_PROFILES[0],
    COPY_ROOM_PROFILES[1],
    COPY_ROOM_PROFILES[2],
    COPY_ROOM_PROFILES[3],
    COPY_KNOB_LABELS[0],
    COPY_KNOB_LABELS[1],
    COPY_KNOB_LABELS[2],
    COPY_KNOB_LABELS[3],
    COPY_KNOB_LABELS[4],
    COPY_KNOB_LABELS[5],
];

#[must_use]
pub fn category_name_zh(index: u8) -> &'static str {
    let idx = (index as usize) % ACDRUM_CONSOLE_CATEGORY_COUNT;
    COPY_PRESET_CATEGORIES[idx]
}

#[must_use]
pub fn preset_name_zh(preset_index: usize) -> &'static str {
    COPY_PRESET_NAMES[preset_index % ACDRUM_CONSOLE_PRESET_COUNT]
}

#[must_use]
pub fn format_preset_readout_zh(preset_index: usize) -> String {
    let idx = preset_index % ACDRUM_CONSOLE_PRESET_COUNT;
    let cat = idx / 4;
    format!(
        "{:02}/24 · {} · {}",
        idx + 1,
        COPY_PRESET_CATEGORIES[cat],
        COPY_PRESET_NAMES[idx]
    )
}

#[must_use]
pub fn shell_material_name_zh(material: DrumShellMaterial) -> &'static str {
    COPY_SHELL_MATERIALS[material.index()]
}

#[must_use]
pub fn shell_material_subtitle_zh(material: DrumShellMaterial) -> &'static str {
    COPY_SHELL_MATERIAL_SUBTITLES[material.index()]
}

#[must_use]
pub fn mic_bus_name_zh(index: usize) -> &'static str {
    COPY_MIC_BUS_NAMES[index % ACDRUM_CONSOLE_MIC_COUNT]
}

#[must_use]
pub fn room_profile_name_zh(room: DrumRoomProfile) -> &'static str {
    COPY_ROOM_PROFILES[room.index()]
}

#[must_use]
pub fn knob_label_zh(knob: DrumKnobId) -> &'static str {
    COPY_KNOB_LABELS[knob.index()]
}

#[must_use]
pub fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "深色",
        DawThemeId::Light => "浅色",
        DawThemeId::WarmAnalog => "暖模拟",
        DawThemeId::HighContrast => "高对比",
    }
}

#[must_use]
pub fn format_mic_bleed_zh(bleed_norm: f32) -> String {
    let clamped = if bleed_norm.is_finite() {
        bleed_norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as i32;
    format!("{COPY_BLEED_PREFIX} {pct}%")
}

#[must_use]
pub fn format_knob_value_zh(knob: DrumKnobId, normalized: f32) -> String {
    let clean = knob.sanitize_normalized(normalized);
    let val = knob.display_value(clean);
    match knob {
        DrumKnobId::PitchTuneHz => {
            if val.abs() < 0.05 {
                "0.0 赫兹".to_string()
            } else if val > 0.0 {
                format!("+{val:.1} 赫兹")
            } else {
                format!("{val:.1} 赫兹")
            }
        }
        DrumKnobId::HeadDamping
        | DrumKnobId::SnareTension
        | DrumKnobId::SnareSympathy
        | DrumKnobId::GlobalBleed => {
            let pct = val.round() as i32;
            format!("{pct}%")
        }
        DrumKnobId::BusDriveDb => {
            format!("+{val:.1} 分贝")
        }
    }
}
