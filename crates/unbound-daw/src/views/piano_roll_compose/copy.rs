use crate::views::piano_roll_compose::musical_tools::{InvertPivotMode, StrumDirection};
use crate::views::piano_roll_compose::scale_fold::ComposeScaleKind;

pub const COPY_TOOLBAR_TITLE: &str = "编曲工具栏";

pub const COPY_SCALE_HIGHLIGHT_ON: &str = "音阶高亮：开";
pub const COPY_SCALE_HIGHLIGHT_OFF: &str = "音阶高亮：关";
pub const COPY_FOLD_SCALE_ON: &str = "折叠至音阶：开";
pub const COPY_FOLD_SCALE_OFF: &str = "折叠至音阶：关";
pub const COPY_PRESERVE_OUT_ON: &str = "保留调外音：开";
pub const COPY_PRESERVE_OUT_OFF: &str = "保留调外音：关";
pub const COPY_BTN_ROOT_PREV: &str = "降半音";
pub const COPY_BTN_ROOT_NEXT: &str = "升半音";
pub const COPY_BTN_CYCLE_SCALE: &str = "切换调式";

pub const COPY_GHOST_ON: &str = "幽灵音符：开";
pub const COPY_GHOST_OFF: &str = "幽灵音符：关";
pub const COPY_GHOST_ALL_ON: &str = "全部音轨";
pub const COPY_GHOST_ALL_OFF: &str = "隐藏全部";

pub const COPY_BTN_LEGATO: &str = "一键连音";
pub const COPY_BTN_STRUM: &str = "扫弦";
pub const COPY_BTN_STRUM_STEP_DEC: &str = "减小步长";
pub const COPY_BTN_STRUM_STEP_INC: &str = "增大步长";
pub const COPY_BTN_STRUM_SLOPE_DEC: &str = "减弱斜率";
pub const COPY_BTN_STRUM_SLOPE_INC: &str = "增强斜率";
pub const COPY_BTN_TRANSPOSE_OCT_DOWN: &str = "降八度";
pub const COPY_BTN_TRANSPOSE_SEMI_DOWN: &str = "降半音";
pub const COPY_BTN_TRANSPOSE_SEMI_UP: &str = "升半音";
pub const COPY_BTN_TRANSPOSE_OCT_UP: &str = "升八度";
pub const COPY_BTN_TRANSPOSE_DEGREE_DOWN: &str = "降一级";
pub const COPY_BTN_TRANSPOSE_DEGREE_UP: &str = "升一级";
pub const COPY_BTN_INVERT: &str = "反转";
pub const COPY_BTN_INVERT_SNAP_ON: &str = "反转吸附：开";
pub const COPY_BTN_INVERT_SNAP_OFF: &str = "反转吸附：关";
pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";

pub const COPY_SCALE_CHROMATIC: &str = "半音阶";
pub const COPY_SCALE_MAJOR: &str = "大调";
pub const COPY_SCALE_NATURAL_MINOR: &str = "自然小调";
pub const COPY_SCALE_HARMONIC_MINOR: &str = "和声小调";
pub const COPY_SCALE_MELODIC_MINOR: &str = "旋律小调";
pub const COPY_SCALE_PENTATONIC_MAJOR: &str = "大调五声";
pub const COPY_SCALE_PENTATONIC_MINOR: &str = "小调五声";
pub const COPY_SCALE_DORIAN: &str = "多利亚";
pub const COPY_SCALE_MIXOLYDIAN: &str = "混合利底亚";
pub const COPY_SCALE_BLUES: &str = "布鲁斯";

pub const COPY_STRUM_UP: &str = "向上扫弦";
pub const COPY_STRUM_DOWN: &str = "向下扫弦";
pub const COPY_STRUM_ALTERNATE: &str = "交替扫弦";

pub const COPY_INVERT_CENTER: &str = "中心轴反转";
pub const COPY_INVERT_FIRST_NOTE: &str = "首音轴反转";
pub const COPY_INVERT_FIXED: &str = "固定轴反转";

pub const COPY_EMPTY_CLIP_HINT: &str = "请选择一个 MIDI 片段以启用编曲工具";
pub const COPY_STATUS_LEGATO_APPLIED: &str = "已应用一键连音";
pub const COPY_STATUS_STRUM_APPLIED: &str = "已应用和弦扫弦";
pub const COPY_STATUS_TRANSPOSE_APPLIED: &str = "已应用音高移调";
pub const COPY_STATUS_INVERT_APPLIED: &str = "已应用音高反转";
pub const COPY_STATUS_NO_CHANGE: &str = "当前音符无需调整";
pub const COPY_STATUS_UNDONE: &str = "已撤销上一步编曲操作";
pub const COPY_STATUS_REDONE: &str = "已重做上一步编曲操作";
pub const COPY_STATUS_FOLD_ENABLED: &str = "已折叠至当前音阶";
pub const COPY_STATUS_FOLD_DISABLED: &str = "已展开全部半音行";
pub const COPY_STATUS_GHOST_UPDATED: &str = "已更新跨轨幽灵音符显示";
pub const COPY_STATUS_TRACK_SWITCHED: &str = "已切换至目标幽灵音轨";

pub const COPY_ACC_TOOLBAR: &str = "钢琴卷帘编曲工具栏";
pub const COPY_ACC_SCALE_HIGHLIGHT: &str = "切换音阶背景高亮";
pub const COPY_ACC_FOLD_SCALE: &str = "切换折叠至当前音阶视图";
pub const COPY_ACC_PRESERVE_OUT: &str = "折叠时保留已有调外音符行";
pub const COPY_ACC_GHOST_TOGGLE: &str = "切换跨轨幽灵音符总开关";
pub const COPY_ACC_LEGATO: &str = "延伸音符至下一音符实现无缝连音";
pub const COPY_ACC_STRUM: &str = "按和弦错开起始时间并调整扫弦力度";
pub const COPY_ACC_TRANSPOSE: &str = "按半音、八度或调内音级移动音高";
pub const COPY_ACC_INVERT: &str = "围绕选定轴心镜像翻转音高";
pub const COPY_ACC_CANVAS: &str = "钢琴卷帘编曲画布";

pub const COPY_TX_LEGATO: &str = "钢琴卷帘一键连音";
pub const COPY_TX_STRUM: &str = "钢琴卷帘和弦扫弦";
pub const COPY_TX_TRANSPOSE: &str = "钢琴卷帘音高移调";
pub const COPY_TX_INVERT: &str = "钢琴卷帘音高反转";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_TOOLBAR_TITLE,
    COPY_SCALE_HIGHLIGHT_ON,
    COPY_SCALE_HIGHLIGHT_OFF,
    COPY_FOLD_SCALE_ON,
    COPY_FOLD_SCALE_OFF,
    COPY_PRESERVE_OUT_ON,
    COPY_PRESERVE_OUT_OFF,
    COPY_BTN_ROOT_PREV,
    COPY_BTN_ROOT_NEXT,
    COPY_BTN_CYCLE_SCALE,
    COPY_GHOST_ON,
    COPY_GHOST_OFF,
    COPY_GHOST_ALL_ON,
    COPY_GHOST_ALL_OFF,
    COPY_BTN_LEGATO,
    COPY_BTN_STRUM,
    COPY_BTN_STRUM_STEP_DEC,
    COPY_BTN_STRUM_STEP_INC,
    COPY_BTN_STRUM_SLOPE_DEC,
    COPY_BTN_STRUM_SLOPE_INC,
    COPY_BTN_TRANSPOSE_OCT_DOWN,
    COPY_BTN_TRANSPOSE_SEMI_DOWN,
    COPY_BTN_TRANSPOSE_SEMI_UP,
    COPY_BTN_TRANSPOSE_OCT_UP,
    COPY_BTN_TRANSPOSE_DEGREE_DOWN,
    COPY_BTN_TRANSPOSE_DEGREE_UP,
    COPY_BTN_INVERT,
    COPY_BTN_INVERT_SNAP_ON,
    COPY_BTN_INVERT_SNAP_OFF,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_SCALE_CHROMATIC,
    COPY_SCALE_MAJOR,
    COPY_SCALE_NATURAL_MINOR,
    COPY_SCALE_HARMONIC_MINOR,
    COPY_SCALE_MELODIC_MINOR,
    COPY_SCALE_PENTATONIC_MAJOR,
    COPY_SCALE_PENTATONIC_MINOR,
    COPY_SCALE_DORIAN,
    COPY_SCALE_MIXOLYDIAN,
    COPY_SCALE_BLUES,
    COPY_STRUM_UP,
    COPY_STRUM_DOWN,
    COPY_STRUM_ALTERNATE,
    COPY_INVERT_CENTER,
    COPY_INVERT_FIRST_NOTE,
    COPY_INVERT_FIXED,
    COPY_EMPTY_CLIP_HINT,
    COPY_STATUS_LEGATO_APPLIED,
    COPY_STATUS_STRUM_APPLIED,
    COPY_STATUS_TRANSPOSE_APPLIED,
    COPY_STATUS_INVERT_APPLIED,
    COPY_STATUS_NO_CHANGE,
    COPY_STATUS_UNDONE,
    COPY_STATUS_REDONE,
    COPY_STATUS_FOLD_ENABLED,
    COPY_STATUS_FOLD_DISABLED,
    COPY_STATUS_GHOST_UPDATED,
    COPY_STATUS_TRACK_SWITCHED,
    COPY_ACC_TOOLBAR,
    COPY_ACC_SCALE_HIGHLIGHT,
    COPY_ACC_FOLD_SCALE,
    COPY_ACC_PRESERVE_OUT,
    COPY_ACC_GHOST_TOGGLE,
    COPY_ACC_LEGATO,
    COPY_ACC_STRUM,
    COPY_ACC_TRANSPOSE,
    COPY_ACC_INVERT,
    COPY_ACC_CANVAS,
    COPY_TX_LEGATO,
    COPY_TX_STRUM,
    COPY_TX_TRANSPOSE,
    COPY_TX_INVERT,
];

pub const fn scale_kind_label(kind: ComposeScaleKind) -> &'static str {
    match kind {
        ComposeScaleKind::Chromatic => COPY_SCALE_CHROMATIC,
        ComposeScaleKind::Major => COPY_SCALE_MAJOR,
        ComposeScaleKind::NaturalMinor => COPY_SCALE_NATURAL_MINOR,
        ComposeScaleKind::HarmonicMinor => COPY_SCALE_HARMONIC_MINOR,
        ComposeScaleKind::MelodicMinor => COPY_SCALE_MELODIC_MINOR,
        ComposeScaleKind::PentatonicMajor => COPY_SCALE_PENTATONIC_MAJOR,
        ComposeScaleKind::PentatonicMinor => COPY_SCALE_PENTATONIC_MINOR,
        ComposeScaleKind::Dorian => COPY_SCALE_DORIAN,
        ComposeScaleKind::Mixolydian => COPY_SCALE_MIXOLYDIAN,
        ComposeScaleKind::Blues => COPY_SCALE_BLUES,
    }
}

pub const fn strum_direction_label(direction: StrumDirection) -> &'static str {
    match direction {
        StrumDirection::Up => COPY_STRUM_UP,
        StrumDirection::Down => COPY_STRUM_DOWN,
        StrumDirection::Alternate => COPY_STRUM_ALTERNATE,
    }
}

pub const fn invert_pivot_label(pivot: InvertPivotMode) -> &'static str {
    match pivot {
        InvertPivotMode::SelectionCenter => COPY_INVERT_CENTER,
        InvertPivotMode::FirstNote => COPY_INVERT_FIRST_NOTE,
        InvertPivotMode::FixedPitch(_) => COPY_INVERT_FIXED,
    }
}

pub fn format_pitch_class(root_pitch_class: u8) -> &'static str {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    NAMES[usize::from(root_pitch_class % 12)]
}

pub fn format_midi_note_name(pitch: u8) -> String {
    let clamped = pitch.min(127);
    let octave = i16::from(clamped / 12) - 1;
    format!("{}{}", format_pitch_class(clamped % 12), octave)
}

pub fn format_scale_summary(root_pitch_class: u8, kind: ComposeScaleKind) -> String {
    format!(
        "{} {}",
        format_pitch_class(root_pitch_class),
        scale_kind_label(kind)
    )
}

pub fn format_fold_rows_badge(visible_rows: usize, folded: bool) -> String {
    if folded {
        format!("折叠 {visible_rows} 行")
    } else {
        format!("完整 {visible_rows} 行")
    }
}

pub fn format_ghost_count_badge(ghost_count: usize) -> String {
    format!("幽灵 {ghost_count} 音")
}

pub fn format_strum_step_badge(step_ticks: u64, velocity_slope_pct: i8) -> String {
    if velocity_slope_pct >= 0 {
        format!("错开 {step_ticks} · 力度 +{velocity_slope_pct}%")
    } else {
        format!("错开 {step_ticks} · 力度 {velocity_slope_pct}%")
    }
}

pub fn format_selection_scope_badge(selected_count: usize, total_count: usize) -> String {
    if selected_count > 0 {
        format!("作用于选区 {selected_count} 音")
    } else {
        format!("作用于全片段 {total_count} 音")
    }
}
