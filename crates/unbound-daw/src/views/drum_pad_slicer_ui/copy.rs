pub const COPY_VIEW_TITLE: &str = "打击垫矩阵与切片工作台";
pub const COPY_VIEW_SUBTITLE: &str = "四库六十四垫瞬态切片映射与实时电平监控";
pub const COPY_ACC_ROOT: &str = "打击垫矩阵与瞬态切片编辑器";
pub const COPY_ACC_CANVAS: &str = "打击垫网格与切片波形画布";
pub const COPY_PAD_SECTION_TITLE: &str = "打击垫矩阵";
pub const COPY_SLICER_SECTION_TITLE: &str = "瞬态切片预览";
pub const COPY_PARAMS_SECTION_TITLE: &str = "选中打击垫快速参数";

pub const COPY_BANK_A: &str = "库 A";
pub const COPY_BANK_B: &str = "库 B";
pub const COPY_BANK_C: &str = "库 C";
pub const COPY_BANK_D: &str = "库 D";

pub const COPY_BTN_AUTO_SLICE: &str = "自动切片";
pub const COPY_BTN_MAP_TO_PADS: &str = "映射到十六垫";
pub const COPY_BTN_EXPORT_MIDI: &str = "导出律动 MIDI";

pub const COPY_BADGE_MUTE: &str = "静";
pub const COPY_BADGE_SOLO: &str = "独";
pub const COPY_EMPTY_WAVEFORM_HINT: &str = "当前切片槽位暂无采样波形，点击自动切片生成演示数据";
pub const COPY_DRAG_SLICE_HINT: &str = "拖拽竖向切片标记调整瞬态起点，点击按钮一键映射到当前库";
pub const COPY_SENSITIVITY_LABEL: &str = "瞬态灵敏度";
pub const COPY_SLICE_COUNT_LABEL: &str = "切片数量";
pub const COPY_SELECTED_PAD_LABEL: &str = "当前垫";
pub const COPY_MIDI_EXPORTED_STATUS: &str = "已导出当前律动 MIDI 片段";
pub const COPY_AUTO_SLICED_STATUS: &str = "已完成瞬态自动切片";
pub const COPY_MAPPED_TO_PADS_STATUS: &str = "已将切片映射到当前库打击垫";
pub const COPY_READY_STATUS: &str = "就绪";

pub const COPY_PARAM_PITCH: &str = "音高";
pub const COPY_PARAM_DECAY: &str = "衰减";
pub const COPY_PARAM_TRANSIENT: &str = "瞬态冲击";
pub const COPY_PARAM_CHOKE: &str = "互斥组";
pub const COPY_PARAM_ROUND_ROBIN: &str = "轮循模式";
pub const COPY_PARAM_MUTE: &str = "静音";
pub const COPY_PARAM_SOLO: &str = "独奏";

pub const COPY_RR_OFF: &str = "关闭";
pub const COPY_RR_CYCLE: &str = "顺序轮循";
pub const COPY_RR_RANDOM: &str = "随机无重复";
pub const COPY_RR_ALTERNATE: &str = "交替";

pub const COPY_CHOKE_NONE: &str = "无互斥";

pub const COPY_DEFAULT_PAD_NAMES: [&str; 16] = [
    "底鼓一号",
    "底鼓二号",
    "军鼓主音",
    "军鼓边击",
    "拍手叠层",
    "闭镲轻击",
    "闭镲紧致",
    "开镲短尾",
    "低音嗵鼓",
    "中音嗵鼓",
    "高音嗵鼓",
    "砂槌律动",
    "铃鼓碎拍",
    "碎音镲片",
    "叮叮镲片",
    "效果撞击",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PAD_SECTION_TITLE,
    COPY_SLICER_SECTION_TITLE,
    COPY_PARAMS_SECTION_TITLE,
    COPY_BANK_A,
    COPY_BANK_B,
    COPY_BANK_C,
    COPY_BANK_D,
    COPY_BTN_AUTO_SLICE,
    COPY_BTN_MAP_TO_PADS,
    COPY_BTN_EXPORT_MIDI,
    COPY_BADGE_MUTE,
    COPY_BADGE_SOLO,
    COPY_EMPTY_WAVEFORM_HINT,
    COPY_DRAG_SLICE_HINT,
    COPY_SENSITIVITY_LABEL,
    COPY_SLICE_COUNT_LABEL,
    COPY_SELECTED_PAD_LABEL,
    COPY_MIDI_EXPORTED_STATUS,
    COPY_AUTO_SLICED_STATUS,
    COPY_MAPPED_TO_PADS_STATUS,
    COPY_READY_STATUS,
    COPY_PARAM_PITCH,
    COPY_PARAM_DECAY,
    COPY_PARAM_TRANSIENT,
    COPY_PARAM_CHOKE,
    COPY_PARAM_ROUND_ROBIN,
    COPY_PARAM_MUTE,
    COPY_PARAM_SOLO,
    COPY_RR_OFF,
    COPY_RR_CYCLE,
    COPY_RR_RANDOM,
    COPY_RR_ALTERNATE,
    COPY_CHOKE_NONE,
];

#[must_use]
pub fn format_bank_label(bank_index: usize) -> &'static str {
    match bank_index {
        0 => COPY_BANK_A,
        1 => COPY_BANK_B,
        2 => COPY_BANK_C,
        _ => COPY_BANK_D,
    }
}

#[must_use]
pub fn format_choke_badge(group: u8) -> String {
    if group == 0 {
        COPY_CHOKE_NONE.to_string()
    } else {
        format!("互斥 {group}")
    }
}

#[must_use]
pub fn format_layer_count(layers: u8) -> String {
    format!("{layers} 层")
}

#[must_use]
pub fn format_velocity_zh(velocity: u8) -> String {
    format!("力度 {velocity}")
}

#[must_use]
pub fn format_pitch_zh(semitones: f32) -> String {
    if semitones >= 0.0 {
        format!("+{semitones:.1} 半音")
    } else {
        format!("{semitones:.1} 半音")
    }
}

#[must_use]
pub fn format_decay_zh(ms: f32) -> String {
    format!("{ms:.0} 毫秒")
}

#[must_use]
pub fn format_percent_zh(value: f32) -> String {
    let pct = (value.clamp(0.0, 1.0) * 100.0).round();
    format!("{pct:.0}%")
}

#[must_use]
pub fn format_slice_index(index: usize) -> String {
    format!("切片 {}", index + 1)
}

#[must_use]
pub fn format_slice_count(count: usize) -> String {
    format!("{count} / 16 切片")
}

#[must_use]
pub fn format_pad_code(bank_label: &str, local_index: usize) -> String {
    format!("{bank_label}-{}", local_index + 1)
}

#[must_use]
pub fn format_primitive_budget(used: usize, limit: usize) -> String {
    format!("图元 {used}/{limit}")
}
