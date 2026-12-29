use crate::views::step_sequencer::types::{
    QuickFillPreset, StepSequencerResolution, StepSublaneKind,
};

pub const COPY_PANEL_TITLE: &str = "步进音序器";
pub const COPY_SUBTITLE_DRUM_MODE: &str = "鼓机模式编辑器";

pub const COPY_RES_16: &str = "16 步";
pub const COPY_RES_32: &str = "32 步";
pub const COPY_RES_64: &str = "64 步";

pub const COPY_BTN_SUBLANE_EXPAND: &str = "展开参数子轨";
pub const COPY_BTN_SUBLANE_COLLAPSE: &str = "收起参数子轨";
pub const COPY_BTN_EUCLIDEAN_OPEN: &str = "欧几里得节奏";
pub const COPY_BTN_EUCLIDEAN_CLOSE: &str = "收起欧几里得";
pub const COPY_BTN_CONVERT_MIDI: &str = "转为音符片段";

pub const COPY_FILL_EVERY_2: &str = "每 2 步";
pub const COPY_FILL_FOUR_FLOOR: &str = "四拍底鼓";
pub const COPY_FILL_BACKBEAT: &str = "反拍军鼓";
pub const COPY_FILL_CLEAR: &str = "清空";
pub const COPY_FILL_INVERT: &str = "反选";
pub const COPY_FILL_SHIFT_LEFT: &str = "左移 1 步";
pub const COPY_FILL_SHIFT_RIGHT: &str = "右移 1 步";

pub const COPY_SUBLANE_VELOCITY: &str = "力度";
pub const COPY_SUBLANE_PROBABILITY: &str = "概率";
pub const COPY_SUBLANE_MICRO_TIMING: &str = "微偏移";
pub const COPY_SUBLANE_RATCHET: &str = "连击";
pub const COPY_SUBLANE_PITCH_OFFSET: &str = "音高";
pub const COPY_SUBLANE_RESET: &str = "恢复默认";

pub const COPY_LANE_MUTE: &str = "静音";
pub const COPY_LANE_SOLO: &str = "独奏";
pub const COPY_LANE_LEN_DEC: &str = "步长 -1";
pub const COPY_LANE_LEN_INC: &str = "步长 +1";

pub const COPY_EUC_TITLE: &str = "欧几里得节奏生成器";
pub const COPY_EUC_STEPS_DEC: &str = "总步数 -1";
pub const COPY_EUC_STEPS_INC: &str = "总步数 +1";
pub const COPY_EUC_PULSES_DEC: &str = "脉冲数 -1";
pub const COPY_EUC_PULSES_INC: &str = "脉冲数 +1";
pub const COPY_EUC_ROT_DEC: &str = "旋转 -1";
pub const COPY_EUC_ROT_INC: &str = "旋转 +1";
pub const COPY_EUC_APPLY: &str = "写入当前通道";

pub const COPY_LANE_DEFAULT_KICK: &str = "底鼓";
pub const COPY_LANE_DEFAULT_SNARE: &str = "军鼓";
pub const COPY_LANE_DEFAULT_HIHAT: &str = "闭合踩镲";
pub const COPY_LANE_DEFAULT_CLAP: &str = "拍手";
pub const COPY_PATTERN_DEFAULT_NAME: &str = "鼓组节奏型";

pub const COPY_STATUS_READY: &str = "已就绪：点击网格编排节拍，可展开参数子轨微调表现力";
pub const COPY_STATUS_STEP_TOGGLED: &str = "已切换当前步进格触发状态";
pub const COPY_STATUS_PARAM_UPDATED: &str = "已更新当前步进格参数子轨数值";
pub const COPY_STATUS_PARAM_RESET: &str = "已将该步进格参数恢复为默认值";
pub const COPY_STATUS_LANE_LEN_UPDATED: &str = "已调整当前通道复节奏步长";
pub const COPY_STATUS_LANE_MUTE_TOGGLED: &str = "已切换当前通道静音状态";
pub const COPY_STATUS_LANE_SOLO_TOGGLED: &str = "已切换当前通道独奏状态";
pub const COPY_STATUS_RESOLUTION_UPDATED: &str = "已切换步进音序器总步长视图";
pub const COPY_STATUS_PAGE_UPDATED: &str = "已切换当前步进页视图";
pub const COPY_STATUS_QUICK_FILL_APPLIED: &str = "已对当前通道应用快捷节奏填充";
pub const COPY_STATUS_EUC_PREVIEW_UPDATED: &str = "已更新欧几里得节奏实时预览";
pub const COPY_STATUS_EUC_APPLIED: &str = "已将欧几里得节奏写入当前通道";
pub const COPY_STATUS_CONVERTED_MIDI: &str = "已发起一键转换为音符片段请求";

pub const COPY_ACC_GRID_CANVAS: &str = "步进音序器多通道节拍网格画布";
pub const COPY_ACC_SUBLANE_CANVAS: &str = "步进音序器参数子轨柱状编辑画布";
pub const COPY_ACC_SUBLANE_TOGGLE: &str = "展开或收起底部参数子轨编辑面板";
pub const COPY_ACC_EUCLIDEAN_TOGGLE: &str = "展开或收起欧几里得节奏生成器面板";
pub const COPY_ACC_CONVERT_MIDI: &str = "将当前步进节奏型一键转换为音符片段";
pub const COPY_ACC_SUBLANE_RESET: &str = "将当前选中步进格的子轨参数恢复默认值";
pub const COPY_ACC_EUC_APPLY: &str = "将当前预览的欧几里得节奏写入选中通道";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_SUBTITLE_DRUM_MODE,
    COPY_RES_16,
    COPY_RES_32,
    COPY_RES_64,
    COPY_BTN_SUBLANE_EXPAND,
    COPY_BTN_SUBLANE_COLLAPSE,
    COPY_BTN_EUCLIDEAN_OPEN,
    COPY_BTN_EUCLIDEAN_CLOSE,
    COPY_BTN_CONVERT_MIDI,
    COPY_FILL_EVERY_2,
    COPY_FILL_FOUR_FLOOR,
    COPY_FILL_BACKBEAT,
    COPY_FILL_CLEAR,
    COPY_FILL_INVERT,
    COPY_FILL_SHIFT_LEFT,
    COPY_FILL_SHIFT_RIGHT,
    COPY_SUBLANE_VELOCITY,
    COPY_SUBLANE_PROBABILITY,
    COPY_SUBLANE_MICRO_TIMING,
    COPY_SUBLANE_RATCHET,
    COPY_SUBLANE_PITCH_OFFSET,
    COPY_SUBLANE_RESET,
    COPY_LANE_MUTE,
    COPY_LANE_SOLO,
    COPY_LANE_LEN_DEC,
    COPY_LANE_LEN_INC,
    COPY_EUC_TITLE,
    COPY_EUC_STEPS_DEC,
    COPY_EUC_STEPS_INC,
    COPY_EUC_PULSES_DEC,
    COPY_EUC_PULSES_INC,
    COPY_EUC_ROT_DEC,
    COPY_EUC_ROT_INC,
    COPY_EUC_APPLY,
    COPY_LANE_DEFAULT_KICK,
    COPY_LANE_DEFAULT_SNARE,
    COPY_LANE_DEFAULT_HIHAT,
    COPY_LANE_DEFAULT_CLAP,
    COPY_PATTERN_DEFAULT_NAME,
    COPY_STATUS_READY,
    COPY_STATUS_STEP_TOGGLED,
    COPY_STATUS_PARAM_UPDATED,
    COPY_STATUS_PARAM_RESET,
    COPY_STATUS_LANE_LEN_UPDATED,
    COPY_STATUS_LANE_MUTE_TOGGLED,
    COPY_STATUS_LANE_SOLO_TOGGLED,
    COPY_STATUS_RESOLUTION_UPDATED,
    COPY_STATUS_PAGE_UPDATED,
    COPY_STATUS_QUICK_FILL_APPLIED,
    COPY_STATUS_EUC_PREVIEW_UPDATED,
    COPY_STATUS_EUC_APPLIED,
    COPY_STATUS_CONVERTED_MIDI,
    COPY_ACC_GRID_CANVAS,
    COPY_ACC_SUBLANE_CANVAS,
    COPY_ACC_SUBLANE_TOGGLE,
    COPY_ACC_EUCLIDEAN_TOGGLE,
    COPY_ACC_CONVERT_MIDI,
    COPY_ACC_SUBLANE_RESET,
    COPY_ACC_EUC_APPLY,
];

pub const fn resolution_label(resolution: StepSequencerResolution) -> &'static str {
    match resolution {
        StepSequencerResolution::Steps16 => COPY_RES_16,
        StepSequencerResolution::Steps32 => COPY_RES_32,
        StepSequencerResolution::Steps64 => COPY_RES_64,
    }
}

pub const fn sublane_label(kind: StepSublaneKind) -> &'static str {
    match kind {
        StepSublaneKind::Velocity => COPY_SUBLANE_VELOCITY,
        StepSublaneKind::Probability => COPY_SUBLANE_PROBABILITY,
        StepSublaneKind::MicroTiming => COPY_SUBLANE_MICRO_TIMING,
        StepSublaneKind::Ratchet => COPY_SUBLANE_RATCHET,
        StepSublaneKind::PitchOffset => COPY_SUBLANE_PITCH_OFFSET,
    }
}

pub const fn quick_fill_label(preset: QuickFillPreset) -> &'static str {
    match preset {
        QuickFillPreset::Every2Steps => COPY_FILL_EVERY_2,
        QuickFillPreset::FourOnFloor => COPY_FILL_FOUR_FLOOR,
        QuickFillPreset::BackbeatSnare => COPY_FILL_BACKBEAT,
        QuickFillPreset::Clear => COPY_FILL_CLEAR,
        QuickFillPreset::Invert => COPY_FILL_INVERT,
        QuickFillPreset::ShiftLeft => COPY_FILL_SHIFT_LEFT,
        QuickFillPreset::ShiftRight => COPY_FILL_SHIFT_RIGHT,
    }
}

pub fn format_page_label(page_index: usize) -> String {
    let start = page_index * 16 + 1;
    let end = start + 15;
    format!("第 {start}–{end} 步")
}

pub fn format_pitch_label(pitch: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let name = NAMES[usize::from(pitch % 12)];
    let octave = i16::from(pitch / 12) - 1;
    format!("音高 {name}{octave}")
}

pub fn format_lane_step_count(step_count: u8) -> String {
    format!("{step_count} 步")
}

pub fn format_euclidean_summary(steps: usize, pulses: usize, rotation: usize) -> String {
    format!("脉冲 {pulses} / 总步数 {steps} · 旋转 {rotation}")
}

pub fn format_sublane_reading(
    kind: StepSublaneKind,
    velocity: u8,
    probability: f32,
    micro_timing_ticks: i16,
    ratchet_count: u8,
    pitch_offset: i8,
) -> String {
    match kind {
        StepSublaneKind::Velocity => format!("力度 {velocity}"),
        StepSublaneKind::Probability => {
            let pct = (probability.clamp(0.0, 1.0) * 100.0).round() as u32;
            format!("概率 {pct}%")
        }
        StepSublaneKind::MicroTiming => format!("微偏移 {micro_timing_ticks:+} 刻"),
        StepSublaneKind::Ratchet => format!("连击 {ratchet_count} 次"),
        StepSublaneKind::PitchOffset => format!("音高 {pitch_offset:+} 半音"),
    }
}
