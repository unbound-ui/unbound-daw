use crate::views::sampler_matrix::types::{
    ChokeGroupId, FilterAdsrParams, LoopRange, PitchTuneParams, RoundRobinConfig,
    SamplerMatrixMode, SamplerZoneValidationError,
};

pub const COPY_PANEL_TITLE: &str = "采样器矩阵";
pub const COPY_MODE_MULTI_SAMPLER: &str = "多采样器键区";
pub const COPY_MODE_DRUM_PAD_16: &str = "十六垫鼓机";

pub const COPY_SECTION_KEY_RANGE: &str = "键区范围";
pub const COPY_SECTION_VEL_LAYER: &str = "力度分层";
pub const COPY_SECTION_SLICE_FRAMES: &str = "音频切片与帧区间";
pub const COPY_SECTION_LOOP_RANGE: &str = "循环区间";
pub const COPY_SECTION_PITCH_TUNE: &str = "音高微调";
pub const COPY_SECTION_FILTER_ENVELOPE: &str = "滤波包络";
pub const COPY_SECTION_GROUPING: &str = "轮循触发与互斥静音组";

pub const COPY_LABEL_ROUND_ROBIN: &str = "轮循触发";
pub const COPY_LABEL_CHOKE_GROUP: &str = "互斥静音组";
pub const COPY_LABEL_LOOP_ON: &str = "循环区间：开";
pub const COPY_LABEL_LOOP_OFF: &str = "循环区间：关";
pub const COPY_LABEL_GROUP_NONE: &str = "未分组";

pub const COPY_BTN_KEY_MIN_DEC: &str = "起始音高 -1";
pub const COPY_BTN_KEY_MIN_INC: &str = "起始音高 +1";
pub const COPY_BTN_KEY_MAX_DEC: &str = "结束音高 -1";
pub const COPY_BTN_KEY_MAX_INC: &str = "结束音高 +1";
pub const COPY_BTN_VEL_MIN_DEC: &str = "最小力度 -8";
pub const COPY_BTN_VEL_MIN_INC: &str = "最小力度 +8";
pub const COPY_BTN_VEL_MAX_DEC: &str = "最大力度 -8";
pub const COPY_BTN_VEL_MAX_INC: &str = "最大力度 +8";
pub const COPY_BTN_FRAME_START_INC: &str = "起点帧推进";
pub const COPY_BTN_FRAME_END_DEC: &str = "终点帧收缩";
pub const COPY_BTN_PITCH_SEMI_DEC: &str = "半音 -1";
pub const COPY_BTN_PITCH_SEMI_INC: &str = "半音 +1";
pub const COPY_BTN_PITCH_CENT_DEC: &str = "音分 -5";
pub const COPY_BTN_PITCH_CENT_INC: &str = "音分 +5";
pub const COPY_BTN_ADSR_ATTACK_INC: &str = "起音 +5 毫秒";
pub const COPY_BTN_ADSR_DECAY_INC: &str = "衰减 +20 毫秒";
pub const COPY_BTN_ADSR_SUSTAIN_INC: &str = "持续 +10%";
pub const COPY_BTN_ADSR_RELEASE_INC: &str = "释音 +30 毫秒";
pub const COPY_BTN_CYCLE_RR: &str = "切换轮循组";
pub const COPY_BTN_CYCLE_CHOKE: &str = "切换互斥静音组";
pub const COPY_BTN_RESET_ZONE: &str = "复位当前键区";
pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";

pub const COPY_STATUS_READY: &str = "已就绪：可切换键区与十六垫鼓机视图并微调采样参数";
pub const COPY_STATUS_MODE_MULTI: &str = "已切换至多采样器键区与力度分层矩阵";
pub const COPY_STATUS_MODE_DRUM: &str = "已切换至十六宫格鼓机打击垫视图";
pub const COPY_STATUS_ZONE_UPDATED: &str = "已更新当前键区映射与采样参数";
pub const COPY_STATUS_GROUP_UPDATED: &str = "已更新轮循触发与互斥静音组归属";
pub const COPY_STATUS_ZONE_RESET: &str = "已复位当前键区至初始预置参数";
pub const COPY_STATUS_UNDONE: &str = "已撤销上一步采样器矩阵编辑";
pub const COPY_STATUS_REDONE: &str = "已重做上一步采样器矩阵编辑";
pub const COPY_STATUS_NO_HISTORY: &str = "当前没有可撤销或重做的编辑记录";
pub const COPY_EMPTY_SELECTION_HINT: &str = "请先选中一个采样键区或鼓机打击垫";

pub const COPY_ERR_KEY_BOUNDS: &str = "音高键区越界：有效范围为 0 至 127，已保留原设置";
pub const COPY_ERR_KEY_INVERTED: &str = "起始音高不能高于结束音高，已拒绝本次边界调整";
pub const COPY_ERR_VEL_BOUNDS: &str = "力度分层越界：有效范围为 1 至 127，已保留原设置";
pub const COPY_ERR_VEL_INVERTED: &str = "最小力度不能高于最大力度，已拒绝本次分层调整";
pub const COPY_ERR_FRAME_RANGE: &str = "采样起止帧区间非法，起点帧必须小于终点帧";
pub const COPY_ERR_LOOP_RANGE: &str = "循环区间超出采样起止帧范围，已取消调整";
pub const COPY_ERR_PITCH_BOUNDS: &str = "音高微调超出允许的半音或音分范围";
pub const COPY_ERR_FILTER_ENVELOPE: &str = "滤波包络参数超出安全范围";
pub const COPY_ERR_GROUP_BOUNDS: &str = "分组编号超出允许范围（1 至 8）";

pub const COPY_ACC_MATRIX_CANVAS: &str = "多采样器音高键区与力度分层二维映射画布";
pub const COPY_ACC_MODE_MULTI: &str = "切换到多采样器键区映射视图";
pub const COPY_ACC_MODE_DRUM: &str = "切换到十六垫鼓机打击垫视图";
pub const COPY_ACC_LOOP_TOGGLE: &str = "开启或关闭采样循环区间";
pub const COPY_ACC_CYCLE_RR: &str = "切换当前键区的轮循触发分组";
pub const COPY_ACC_CYCLE_CHOKE: &str = "切换当前键区的互斥静音组";
pub const COPY_ACC_RESET_ZONE: &str = "复位当前选中键区参数";
pub const COPY_ACC_UNDO: &str = "撤销上一步采样器矩阵编辑";
pub const COPY_ACC_REDO: &str = "重做上一步采样器矩阵编辑";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_MODE_MULTI_SAMPLER,
    COPY_MODE_DRUM_PAD_16,
    COPY_SECTION_KEY_RANGE,
    COPY_SECTION_VEL_LAYER,
    COPY_SECTION_SLICE_FRAMES,
    COPY_SECTION_LOOP_RANGE,
    COPY_SECTION_PITCH_TUNE,
    COPY_SECTION_FILTER_ENVELOPE,
    COPY_SECTION_GROUPING,
    COPY_LABEL_ROUND_ROBIN,
    COPY_LABEL_CHOKE_GROUP,
    COPY_LABEL_LOOP_ON,
    COPY_LABEL_LOOP_OFF,
    COPY_LABEL_GROUP_NONE,
    COPY_BTN_KEY_MIN_DEC,
    COPY_BTN_KEY_MIN_INC,
    COPY_BTN_KEY_MAX_DEC,
    COPY_BTN_KEY_MAX_INC,
    COPY_BTN_VEL_MIN_DEC,
    COPY_BTN_VEL_MIN_INC,
    COPY_BTN_VEL_MAX_DEC,
    COPY_BTN_VEL_MAX_INC,
    COPY_BTN_FRAME_START_INC,
    COPY_BTN_FRAME_END_DEC,
    COPY_BTN_PITCH_SEMI_DEC,
    COPY_BTN_PITCH_SEMI_INC,
    COPY_BTN_PITCH_CENT_DEC,
    COPY_BTN_PITCH_CENT_INC,
    COPY_BTN_ADSR_ATTACK_INC,
    COPY_BTN_ADSR_DECAY_INC,
    COPY_BTN_ADSR_SUSTAIN_INC,
    COPY_BTN_ADSR_RELEASE_INC,
    COPY_BTN_CYCLE_RR,
    COPY_BTN_CYCLE_CHOKE,
    COPY_BTN_RESET_ZONE,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_STATUS_READY,
    COPY_STATUS_MODE_MULTI,
    COPY_STATUS_MODE_DRUM,
    COPY_STATUS_ZONE_UPDATED,
    COPY_STATUS_GROUP_UPDATED,
    COPY_STATUS_ZONE_RESET,
    COPY_STATUS_UNDONE,
    COPY_STATUS_REDONE,
    COPY_STATUS_NO_HISTORY,
    COPY_EMPTY_SELECTION_HINT,
    COPY_ERR_KEY_BOUNDS,
    COPY_ERR_KEY_INVERTED,
    COPY_ERR_VEL_BOUNDS,
    COPY_ERR_VEL_INVERTED,
    COPY_ERR_FRAME_RANGE,
    COPY_ERR_LOOP_RANGE,
    COPY_ERR_PITCH_BOUNDS,
    COPY_ERR_FILTER_ENVELOPE,
    COPY_ERR_GROUP_BOUNDS,
    COPY_ACC_MATRIX_CANVAS,
    COPY_ACC_MODE_MULTI,
    COPY_ACC_MODE_DRUM,
    COPY_ACC_LOOP_TOGGLE,
    COPY_ACC_CYCLE_RR,
    COPY_ACC_CYCLE_CHOKE,
    COPY_ACC_RESET_ZONE,
    COPY_ACC_UNDO,
    COPY_ACC_REDO,
];

pub const fn mode_label(mode: SamplerMatrixMode) -> &'static str {
    match mode {
        SamplerMatrixMode::MultiSampler => COPY_MODE_MULTI_SAMPLER,
        SamplerMatrixMode::DrumPad16 => COPY_MODE_DRUM_PAD_16,
    }
}

pub const fn validation_error_copy(err: &SamplerZoneValidationError) -> &'static str {
    match err {
        SamplerZoneValidationError::KeyOutOfBounds => COPY_ERR_KEY_BOUNDS,
        SamplerZoneValidationError::KeyRangeInverted => COPY_ERR_KEY_INVERTED,
        SamplerZoneValidationError::VelocityOutOfBounds => COPY_ERR_VEL_BOUNDS,
        SamplerZoneValidationError::VelocityRangeInverted => COPY_ERR_VEL_INVERTED,
        SamplerZoneValidationError::FrameRangeInvalid => COPY_ERR_FRAME_RANGE,
        SamplerZoneValidationError::LoopRangeInvalid => COPY_ERR_LOOP_RANGE,
        SamplerZoneValidationError::PitchOutOfBounds => COPY_ERR_PITCH_BOUNDS,
        SamplerZoneValidationError::FilterAdsrInvalid => COPY_ERR_FILTER_ENVELOPE,
        SamplerZoneValidationError::RoundRobinGroupOutOfBounds
        | SamplerZoneValidationError::ChokeGroupOutOfBounds => COPY_ERR_GROUP_BOUNDS,
    }
}

pub fn format_note_name(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let pitch_class = NAMES[usize::from(note % 12)];
    let octave = i16::from(note / 12) - 1;
    format!("{pitch_class}{octave}")
}

pub fn format_key_range(key_min: u8, key_max: u8) -> String {
    format!(
        "{COPY_SECTION_KEY_RANGE} {}–{} ({key_min}–{key_max})",
        format_note_name(key_min),
        format_note_name(key_max)
    )
}

pub fn format_velocity_range(vel_min: u8, vel_max: u8) -> String {
    format!("{COPY_SECTION_VEL_LAYER} {vel_min}–{vel_max}")
}

pub fn format_frame_range(start_frame: u64, end_frame: u64) -> String {
    format!("起止帧 {start_frame}–{end_frame}")
}

pub fn format_loop_range(loop_range: LoopRange) -> String {
    if loop_range.enabled {
        format!(
            "{COPY_SECTION_LOOP_RANGE} {}–{}",
            loop_range.start_frame, loop_range.end_frame
        )
    } else {
        COPY_LABEL_LOOP_OFF.to_string()
    }
}

pub fn format_pitch_tune(tune: PitchTuneParams) -> String {
    format!(
        "{COPY_SECTION_PITCH_TUNE} {:+} 半音 / {:+} 音分",
        tune.semitones, tune.cents
    )
}

pub fn format_filter_envelope(adsr: FilterAdsrParams) -> String {
    let sustain_pct = (adsr.sustain_level.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!(
        "{COPY_SECTION_FILTER_ENVELOPE} 起音 {:.0} 毫秒 · 衰减 {:.0} 毫秒 · 持续 {sustain_pct}% · 释音 {:.0} 毫秒",
        adsr.attack_ms, adsr.decay_ms, adsr.release_ms
    )
}

pub fn format_round_robin_badge(rr: Option<RoundRobinConfig>) -> String {
    match rr {
        Some(cfg) => format!(
            "{COPY_LABEL_ROUND_ROBIN} 第 {} 组 · 槽位 {}",
            cfg.group_id,
            cfg.slot_index + 1
        ),
        None => format!("{COPY_LABEL_ROUND_ROBIN}：{COPY_LABEL_GROUP_NONE}"),
    }
}

pub fn format_choke_badge(choke: Option<ChokeGroupId>) -> String {
    match choke {
        Some(group) => format!("{COPY_LABEL_CHOKE_GROUP} 第 {} 组", group.0),
        None => format!("{COPY_LABEL_CHOKE_GROUP}：{COPY_LABEL_GROUP_NONE}"),
    }
}

pub fn format_overlap_warning(zone_a_name: &str, zone_b_name: &str) -> String {
    format!(
        "键区重叠提示：「{zone_a_name}」与「{zone_b_name}」存在音高与力度重叠，触发时将叠加发声"
    )
}

pub fn format_trigger_status(slice_name: &str, choked_count: usize) -> String {
    if choked_count > 0 {
        format!("已触发「{slice_name}」，并按互斥静音组切断 {choked_count} 个关联声部")
    } else {
        format!("已触发「{slice_name}」")
    }
}

pub fn format_pad_caption(pad_index: u8, slice_name: &str) -> String {
    format!("垫 {:02} · {slice_name}", pad_index + 1)
}
