use crate::views::piano_roll_lanes::state::{
    ExprLaneKind, LANE_SUSTAIN_THRESHOLD, LaneEditTool, RampCurveShape,
};

pub const COPY_PANEL_TITLE: &str = "多通道表达编辑器";
pub const COPY_MODE_SINGLE_TAB: &str = "单通道标签";
pub const COPY_MODE_MULTI_STACK: &str = "多通道堆叠";

pub const COPY_LANE_VELOCITY: &str = "力度";
pub const COPY_LANE_PITCH_BEND: &str = "弯音";
pub const COPY_LANE_MOD_WHEEL: &str = "调制轮";
pub const COPY_LANE_SUSTAIN: &str = "延音踏板";

pub const COPY_LANE_SHORT_VELOCITY: &str = "力度";
pub const COPY_LANE_SHORT_PITCH_BEND: &str = "弯音";
pub const COPY_LANE_SHORT_MOD_WHEEL: &str = "调制";
pub const COPY_LANE_SHORT_SUSTAIN: &str = "延音";

pub const COPY_TOOL_DRAW: &str = "画笔";
pub const COPY_TOOL_RAMP: &str = "斜坡";
pub const COPY_TOOL_MARQUEE: &str = "框选缩放";
pub const COPY_TOOL_ERASER: &str = "橡皮擦";

pub const COPY_CURVE_LINEAR: &str = "线性斜坡";
pub const COPY_CURVE_CONVEX: &str = "渐强凸弧";
pub const COPY_CURVE_CONCAVE: &str = "渐弱凹弧";

pub const COPY_BTN_APPLY_RAMP: &str = "应用斜坡";
pub const COPY_BTN_PB_RESET_ZERO: &str = "弯音归零";
pub const COPY_BTN_SCALE_DOWN: &str = "缩放 -10%";
pub const COPY_BTN_SCALE_UP: &str = "缩放 +10%";
pub const COPY_BTN_RESET_LANE: &str = "重置通道";
pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";
pub const COPY_BTN_COLLAPSE: &str = "收起";
pub const COPY_BTN_EXPAND: &str = "展开";
pub const COPY_BTN_MAXIMIZE: &str = "最大化";
pub const COPY_BTN_RESTORE_STACK: &str = "还原堆叠";
pub const COPY_BTN_HEIGHT_DEC: &str = "矮";
pub const COPY_BTN_HEIGHT_INC: &str = "高";
pub const COPY_BTN_SUSTAIN_STEP: &str = "阶跃踏板";
pub const COPY_BTN_SUSTAIN_SMOOTH: &str = "平滑踏板";

pub const COPY_SUSTAIN_ZONE_DOWN: &str = "踩下延音";
pub const COPY_SUSTAIN_ZONE_UP: &str = "抬起释放";
pub const COPY_PITCH_BEND_CENTER_LABEL: &str = "中心 0";

pub const COPY_EMPTY_CLIP_HINT: &str = "请先在编排时间线中选中一个 MIDI 片段以编辑底部表达通道";
pub const COPY_STATUS_RAMP_APPLIED: &str = "已应用力度斜坡";
pub const COPY_STATUS_PB_RESET: &str = "已将弯音归零";
pub const COPY_STATUS_LANE_RESET: &str = "已重置当前表达通道";
pub const COPY_STATUS_SCALED: &str = "已缩放选中表达数值";
pub const COPY_STATUS_UNDONE: &str = "已撤销表达编辑";
pub const COPY_STATUS_REDONE: &str = "已重做表达编辑";
pub const COPY_STATUS_STACK_UPDATED: &str = "已更新多通道堆叠视图";

pub const COPY_ACC_ROOT_PANEL: &str = "钢琴卷帘多通道底部表达编辑器";
pub const COPY_ACC_MODE_SELECTOR: &str = "单通道与多通道堆叠模式切换";
pub const COPY_ACC_LANE_SELECTOR: &str = "底部表达通道选择器";
pub const COPY_ACC_TOOL_SELECTOR: &str = "表达曲线编辑工具选择器";
pub const COPY_ACC_CURVE_SELECTOR: &str = "力度斜坡曲率模式选择器";
pub const COPY_ACC_VELOCITY_CANVAS: &str = "力度杆状与斜坡编辑画布";
pub const COPY_ACC_PITCH_BEND_CANVAS: &str = "弯音双极曲线编辑画布";
pub const COPY_ACC_MOD_WHEEL_CANVAS: &str = "调制轮平滑曲线编辑画布";
pub const COPY_ACC_SUSTAIN_CANVAS: &str = "延音踏板区域与平滑曲线画布";
pub const COPY_ACC_STACK_TOGGLE: &str = "切换该通道在堆叠视图中的显示";
pub const COPY_ACC_COLLAPSE_TOGGLE: &str = "折叠或展开当前表达通道";
pub const COPY_ACC_MAXIMIZE_TOGGLE: &str = "最大化当前表达通道或还原堆叠";
pub const COPY_ACC_RESIZE_DEC: &str = "减小当前表达通道高度";
pub const COPY_ACC_RESIZE_INC: &str = "增大当前表达通道高度";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_MODE_SINGLE_TAB,
    COPY_MODE_MULTI_STACK,
    COPY_LANE_VELOCITY,
    COPY_LANE_PITCH_BEND,
    COPY_LANE_MOD_WHEEL,
    COPY_LANE_SUSTAIN,
    COPY_LANE_SHORT_VELOCITY,
    COPY_LANE_SHORT_PITCH_BEND,
    COPY_LANE_SHORT_MOD_WHEEL,
    COPY_LANE_SHORT_SUSTAIN,
    COPY_TOOL_DRAW,
    COPY_TOOL_RAMP,
    COPY_TOOL_MARQUEE,
    COPY_TOOL_ERASER,
    COPY_CURVE_LINEAR,
    COPY_CURVE_CONVEX,
    COPY_CURVE_CONCAVE,
    COPY_BTN_APPLY_RAMP,
    COPY_BTN_PB_RESET_ZERO,
    COPY_BTN_SCALE_DOWN,
    COPY_BTN_SCALE_UP,
    COPY_BTN_RESET_LANE,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_BTN_COLLAPSE,
    COPY_BTN_EXPAND,
    COPY_BTN_MAXIMIZE,
    COPY_BTN_RESTORE_STACK,
    COPY_BTN_HEIGHT_DEC,
    COPY_BTN_HEIGHT_INC,
    COPY_BTN_SUSTAIN_STEP,
    COPY_BTN_SUSTAIN_SMOOTH,
    COPY_SUSTAIN_ZONE_DOWN,
    COPY_SUSTAIN_ZONE_UP,
    COPY_PITCH_BEND_CENTER_LABEL,
    COPY_EMPTY_CLIP_HINT,
    COPY_STATUS_RAMP_APPLIED,
    COPY_STATUS_PB_RESET,
    COPY_STATUS_LANE_RESET,
    COPY_STATUS_SCALED,
    COPY_STATUS_UNDONE,
    COPY_STATUS_REDONE,
    COPY_STATUS_STACK_UPDATED,
    COPY_ACC_ROOT_PANEL,
    COPY_ACC_MODE_SELECTOR,
    COPY_ACC_LANE_SELECTOR,
    COPY_ACC_TOOL_SELECTOR,
    COPY_ACC_CURVE_SELECTOR,
    COPY_ACC_VELOCITY_CANVAS,
    COPY_ACC_PITCH_BEND_CANVAS,
    COPY_ACC_MOD_WHEEL_CANVAS,
    COPY_ACC_SUSTAIN_CANVAS,
    COPY_ACC_STACK_TOGGLE,
    COPY_ACC_COLLAPSE_TOGGLE,
    COPY_ACC_MAXIMIZE_TOGGLE,
    COPY_ACC_RESIZE_DEC,
    COPY_ACC_RESIZE_INC,
];

pub const fn lane_label(kind: ExprLaneKind, compact: bool) -> &'static str {
    if compact {
        match kind {
            ExprLaneKind::Velocity => COPY_LANE_SHORT_VELOCITY,
            ExprLaneKind::PitchBend => COPY_LANE_SHORT_PITCH_BEND,
            ExprLaneKind::ModWheelCc1 => COPY_LANE_SHORT_MOD_WHEEL,
            ExprLaneKind::SustainCc64 => COPY_LANE_SHORT_SUSTAIN,
        }
    } else {
        match kind {
            ExprLaneKind::Velocity => COPY_LANE_VELOCITY,
            ExprLaneKind::PitchBend => COPY_LANE_PITCH_BEND,
            ExprLaneKind::ModWheelCc1 => COPY_LANE_MOD_WHEEL,
            ExprLaneKind::SustainCc64 => COPY_LANE_SUSTAIN,
        }
    }
}

pub const fn lane_canvas_accessible_name(kind: ExprLaneKind) -> &'static str {
    match kind {
        ExprLaneKind::Velocity => COPY_ACC_VELOCITY_CANVAS,
        ExprLaneKind::PitchBend => COPY_ACC_PITCH_BEND_CANVAS,
        ExprLaneKind::ModWheelCc1 => COPY_ACC_MOD_WHEEL_CANVAS,
        ExprLaneKind::SustainCc64 => COPY_ACC_SUSTAIN_CANVAS,
    }
}

pub const fn tool_label(tool: LaneEditTool) -> &'static str {
    match tool {
        LaneEditTool::Draw => COPY_TOOL_DRAW,
        LaneEditTool::Ramp => COPY_TOOL_RAMP,
        LaneEditTool::MarqueeScale => COPY_TOOL_MARQUEE,
        LaneEditTool::Eraser => COPY_TOOL_ERASER,
    }
}

pub const fn ramp_curve_label(curve: RampCurveShape) -> &'static str {
    match curve {
        RampCurveShape::Linear => COPY_CURVE_LINEAR,
        RampCurveShape::ConvexCrescendo => COPY_CURVE_CONVEX,
        RampCurveShape::ConcaveDecrescendo => COPY_CURVE_CONCAVE,
        RampCurveShape::Custom(_) => COPY_CURVE_LINEAR,
    }
}

pub fn format_lane_value(kind: ExprLaneKind, value: i32) -> String {
    let clamped = value.clamp(kind.min_value(), kind.max_value());
    match kind {
        ExprLaneKind::PitchBend => {
            if clamped > 0 {
                format!("+{clamped}")
            } else {
                format!("{clamped}")
            }
        }
        ExprLaneKind::SustainCc64 => {
            let zone = if clamped >= LANE_SUSTAIN_THRESHOLD {
                COPY_SUSTAIN_ZONE_DOWN
            } else {
                COPY_SUSTAIN_ZONE_UP
            };
            format!("{clamped} ({zone})")
        }
        ExprLaneKind::Velocity | ExprLaneKind::ModWheelCc1 => format!("{clamped}"),
    }
}

pub fn format_pitch_bend_semitones(semitones: f32) -> String {
    let clean = if semitones.is_finite() {
        semitones.clamp(-24.0, 24.0)
    } else {
        0.0
    };
    if clean > 0.05 {
        format!("+{clean:.1} 半音")
    } else if clean < -0.05 {
        format!("{clean:.1} 半音")
    } else {
        COPY_PITCH_BEND_CENTER_LABEL.to_string()
    }
}

pub fn format_lane_count_badge(visible_lanes: usize, active_nodes: usize) -> String {
    format!("{visible_lanes} 通道 · {active_nodes} 节点")
}
