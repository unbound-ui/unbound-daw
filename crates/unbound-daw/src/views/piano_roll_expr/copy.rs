use crate::views::piano_roll_expr::types::{ExpressionLaneKind, MusicalScaleKind};

pub const COPY_PANEL_TITLE: &str = "表达与微时序";
pub const COPY_LANE_VELOCITY: &str = "力度";
pub const COPY_LANE_MOD_WHEEL: &str = "调制轮";
pub const COPY_LANE_EXPRESSION: &str = "表情";
pub const COPY_LANE_PITCH_BEND: &str = "弯音";

pub const COPY_TOOL_DRAW: &str = "点选绘制";
pub const COPY_TOOL_MARQUEE: &str = "框选缩放";
pub const COPY_TOOL_RAMP: &str = "斜坡拉直";

pub const COPY_BTN_SCALE_DOWN: &str = "缩放 85%";
pub const COPY_BTN_SCALE_UP: &str = "缩放 115%";
pub const COPY_BTN_APPLY_RAMP: &str = "应用斜坡";
pub const COPY_BTN_RESET_LANE: &str = "重置泳道";
pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";

pub const COPY_SCALE_HIGHLIGHT_ON: &str = "音阶高亮：开";
pub const COPY_SCALE_HIGHLIGHT_OFF: &str = "音阶高亮：关";
pub const COPY_SCALE_SNAP_ON: &str = "音阶吸附：开";
pub const COPY_SCALE_SNAP_OFF: &str = "音阶吸附：关";
pub const COPY_BTN_APPLY_SCALE: &str = "吸附音阶";
pub const COPY_BTN_LEGATO: &str = "连奏化";
pub const COPY_BTN_ROOT_PREV: &str = "降半音";
pub const COPY_BTN_ROOT_NEXT: &str = "升半音";
pub const COPY_BTN_CYCLE_SCALE: &str = "切换音阶";

pub const COPY_HUMANIZE_TIMING_LABEL: &str = "微时序";
pub const COPY_HUMANIZE_VELOCITY_LABEL: &str = "力度起伏";
pub const COPY_BTN_APPLY_HUMANIZE: &str = "人性化微调";

pub const COPY_SCALE_CHROMATIC: &str = "半音阶";
pub const COPY_SCALE_MAJOR: &str = "大调";
pub const COPY_SCALE_NATURAL_MINOR: &str = "自然小调";
pub const COPY_SCALE_PENTATONIC_MAJOR: &str = "大调五声";
pub const COPY_SCALE_PENTATONIC_MINOR: &str = "小调五声";
pub const COPY_SCALE_DORIAN: &str = "多利亚";
pub const COPY_SCALE_HARMONIC_MINOR: &str = "和声小调";

pub const COPY_EMPTY_CLIP_HINT: &str = "请先选择需要编辑的 MIDI 片段";
pub const COPY_STATUS_LANE_RESET: &str = "已重置当前表达泳道";
pub const COPY_STATUS_RAMP_APPLIED: &str = "已应用线性斜坡拉直";
pub const COPY_STATUS_SCALED: &str = "已批量缩放表达数值";
pub const COPY_STATUS_SCALE_SNAPPED: &str = "已将音符吸附到当前音阶";
pub const COPY_STATUS_LEGATO_APPLIED: &str = "已应用连奏化处理";
pub const COPY_STATUS_HUMANIZED: &str = "已应用人性化微时序与力度微调";
pub const COPY_STATUS_UNDONE: &str = "已撤销上一步编辑";
pub const COPY_STATUS_REDONE: &str = "已重做上一步编辑";
pub const COPY_STATUS_NO_CHANGE: &str = "当前选区无需调整";

pub const COPY_ACC_LANE_SELECTOR: &str = "切换表达泳道";
pub const COPY_ACC_TOOL_SELECTOR: &str = "切换表达编辑工具";
pub const COPY_ACC_EXPR_CANVAS: &str = "钢琴卷帘底部表达泳道画布";
pub const COPY_ACC_SCALE_HIGHLIGHT: &str = "切换音阶高亮显示";
pub const COPY_ACC_SCALE_SNAP: &str = "切换音阶吸附开关";
pub const COPY_ACC_APPLY_SCALE: &str = "将选中音符吸附至当前音阶";
pub const COPY_ACC_LEGATO: &str = "消除音符间隙实现连奏";
pub const COPY_ACC_APPLY_HUMANIZE: &str = "按当前强度应用人性化微调";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_LANE_VELOCITY,
    COPY_LANE_MOD_WHEEL,
    COPY_LANE_EXPRESSION,
    COPY_LANE_PITCH_BEND,
    COPY_TOOL_DRAW,
    COPY_TOOL_MARQUEE,
    COPY_TOOL_RAMP,
    COPY_BTN_SCALE_DOWN,
    COPY_BTN_SCALE_UP,
    COPY_BTN_APPLY_RAMP,
    COPY_BTN_RESET_LANE,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_SCALE_HIGHLIGHT_ON,
    COPY_SCALE_HIGHLIGHT_OFF,
    COPY_SCALE_SNAP_ON,
    COPY_SCALE_SNAP_OFF,
    COPY_BTN_APPLY_SCALE,
    COPY_BTN_LEGATO,
    COPY_BTN_ROOT_PREV,
    COPY_BTN_ROOT_NEXT,
    COPY_BTN_CYCLE_SCALE,
    COPY_HUMANIZE_TIMING_LABEL,
    COPY_HUMANIZE_VELOCITY_LABEL,
    COPY_BTN_APPLY_HUMANIZE,
    COPY_SCALE_CHROMATIC,
    COPY_SCALE_MAJOR,
    COPY_SCALE_NATURAL_MINOR,
    COPY_SCALE_PENTATONIC_MAJOR,
    COPY_SCALE_PENTATONIC_MINOR,
    COPY_SCALE_DORIAN,
    COPY_SCALE_HARMONIC_MINOR,
    COPY_EMPTY_CLIP_HINT,
    COPY_STATUS_LANE_RESET,
    COPY_STATUS_RAMP_APPLIED,
    COPY_STATUS_SCALED,
    COPY_STATUS_SCALE_SNAPPED,
    COPY_STATUS_LEGATO_APPLIED,
    COPY_STATUS_HUMANIZED,
    COPY_STATUS_UNDONE,
    COPY_STATUS_REDONE,
    COPY_STATUS_NO_CHANGE,
    COPY_ACC_LANE_SELECTOR,
    COPY_ACC_TOOL_SELECTOR,
    COPY_ACC_EXPR_CANVAS,
    COPY_ACC_SCALE_HIGHLIGHT,
    COPY_ACC_SCALE_SNAP,
    COPY_ACC_APPLY_SCALE,
    COPY_ACC_LEGATO,
    COPY_ACC_APPLY_HUMANIZE,
];

pub const fn lane_label(lane: ExpressionLaneKind) -> &'static str {
    match lane {
        ExpressionLaneKind::Velocity => COPY_LANE_VELOCITY,
        ExpressionLaneKind::ModWheel => COPY_LANE_MOD_WHEEL,
        ExpressionLaneKind::Expression => COPY_LANE_EXPRESSION,
        ExpressionLaneKind::PitchBend => COPY_LANE_PITCH_BEND,
    }
}

pub const fn scale_kind_label(kind: MusicalScaleKind) -> &'static str {
    match kind {
        MusicalScaleKind::Chromatic => COPY_SCALE_CHROMATIC,
        MusicalScaleKind::Major => COPY_SCALE_MAJOR,
        MusicalScaleKind::NaturalMinor => COPY_SCALE_NATURAL_MINOR,
        MusicalScaleKind::PentatonicMajor => COPY_SCALE_PENTATONIC_MAJOR,
        MusicalScaleKind::PentatonicMinor => COPY_SCALE_PENTATONIC_MINOR,
        MusicalScaleKind::Dorian => COPY_SCALE_DORIAN,
        MusicalScaleKind::HarmonicMinor => COPY_SCALE_HARMONIC_MINOR,
    }
}

pub fn format_pitch_class(root: u8) -> &'static str {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    NAMES[usize::from(root % 12)]
}

pub fn format_scale_summary(root: u8, kind: MusicalScaleKind) -> String {
    format!("{} {}", format_pitch_class(root), scale_kind_label(kind))
}

pub fn format_strength_pct(pct: u8) -> String {
    format!("{}%", pct.min(100))
}

pub fn format_selection_badge(node_count: usize, selected_count: usize) -> String {
    format!("节点 {node_count} · 已选 {selected_count}")
}

pub fn format_lane_value(lane: ExpressionLaneKind, value: i32) -> String {
    let clamped = value.clamp(lane.min_value(), lane.max_value());
    match lane {
        ExpressionLaneKind::PitchBend => {
            if clamped > 0 {
                format!("+{clamped}")
            } else {
                format!("{clamped}")
            }
        }
        ExpressionLaneKind::Velocity
        | ExpressionLaneKind::ModWheel
        | ExpressionLaneKind::Expression => format!("{clamped}"),
    }
}
