use crate::views::piano_roll_lanes::state::{
    ExprLaneChannel, ExprLaneTool, LaneViewMode, RampCurvature, SUSTAIN_PEDAL_THRESHOLD,
};

pub const COPY_PANEL_TITLE: &str = "多通道表达编辑";
pub const COPY_CHANNEL_VELOCITY: &str = "力度";
pub const COPY_CHANNEL_PITCH_BEND: &str = "弯音";
pub const COPY_CHANNEL_MOD_WHEEL: &str = "调制轮";
pub const COPY_CHANNEL_SUSTAIN: &str = "延音踏板";

pub const COPY_VIEW_MODE_SINGLE: &str = "单轨视图";
pub const COPY_VIEW_MODE_STACKED: &str = "多轨堆叠";

pub const COPY_TOOL_BRUSH: &str = "画笔绘制";
pub const COPY_TOOL_RAMP: &str = "斜坡绘制";
pub const COPY_TOOL_MARQUEE: &str = "框选缩放";
pub const COPY_TOOL_ERASER: &str = "橡皮擦";

pub const COPY_CURVATURE_LINEAR: &str = "线性斜坡";
pub const COPY_CURVATURE_CONVEX: &str = "渐强凸弧";
pub const COPY_CURVATURE_CONCAVE: &str = "渐弱凹弧";

pub const COPY_BTN_APPLY_RAMP: &str = "应用斜坡";
pub const COPY_BTN_ZERO_PITCH_BEND: &str = "弯音归零";
pub const COPY_BTN_RESET_CHANNEL: &str = "重置通道";
pub const COPY_BTN_SCALE_DOWN: &str = "缩小 85%";
pub const COPY_BTN_SCALE_UP: &str = "放大 115%";
pub const COPY_BTN_UNDO: &str = "撤销";
pub const COPY_BTN_REDO: &str = "重做";
pub const COPY_BTN_COLLAPSE: &str = "折叠";
pub const COPY_BTN_EXPAND: &str = "展开";
pub const COPY_BTN_HEIGHT_DEC: &str = "调矮";
pub const COPY_BTN_HEIGHT_INC: &str = "调高";

pub const COPY_SUSTAIN_PRESSED: &str = "踩下";
pub const COPY_SUSTAIN_RELEASED: &str = "抬起";
pub const COPY_PITCH_ZERO_LABEL: &str = "零位";
pub const COPY_EMPTY_CLIP_HINT: &str = "请先选择需要编辑的 MIDI 片段";

pub const COPY_STATUS_RAMP_APPLIED: &str = "已应用力度斜坡";
pub const COPY_STATUS_CURVE_UPDATED: &str = "已更新平滑表达曲线";
pub const COPY_STATUS_TENSION_UPDATED: &str = "已调整曲线张力";
pub const COPY_STATUS_PITCH_ZEROED: &str = "已将弯音归零";
pub const COPY_STATUS_CHANNEL_RESET: &str = "已重置当前表达通道";
pub const COPY_STATUS_SCALED: &str = "已缩放所选表达数值";
pub const COPY_STATUS_ERASED: &str = "已擦除区间表达节点";
pub const COPY_STATUS_UNDONE: &str = "已撤销上一步表达编辑";
pub const COPY_STATUS_REDONE: &str = "已重做上一步表达编辑";
pub const COPY_STATUS_NO_CHANGE: &str = "当前选区无需调整";

pub const COPY_ACC_PANEL_ROOT: &str = "钢琴卷帘多通道底部表达编辑器";
pub const COPY_ACC_VIEW_MODE: &str = "切换单轨或堆叠视图模式";
pub const COPY_ACC_TOOL_SELECTOR: &str = "切换表达通道编辑工具";
pub const COPY_ACC_CURVATURE_SELECTOR: &str = "切换力度斜坡曲率模式";
pub const COPY_ACC_CHANNEL_TOGGLE_PREFIX: &str = "切换显示表达通道";
pub const COPY_ACC_LANE_CANVAS_PREFIX: &str = "表达通道交互画布";
pub const COPY_ACC_LANE_COLLAPSE: &str = "折叠或展开当前表达通道";
pub const COPY_ACC_LANE_HEIGHT_DEC: &str = "减小当前表达通道高度";
pub const COPY_ACC_LANE_HEIGHT_INC: &str = "增大当前表达通道高度";
pub const COPY_ACC_ZERO_PITCH_BEND: &str = "将弯音通道一键归零";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_CHANNEL_VELOCITY,
    COPY_CHANNEL_PITCH_BEND,
    COPY_CHANNEL_MOD_WHEEL,
    COPY_CHANNEL_SUSTAIN,
    COPY_VIEW_MODE_SINGLE,
    COPY_VIEW_MODE_STACKED,
    COPY_TOOL_BRUSH,
    COPY_TOOL_RAMP,
    COPY_TOOL_MARQUEE,
    COPY_TOOL_ERASER,
    COPY_CURVATURE_LINEAR,
    COPY_CURVATURE_CONVEX,
    COPY_CURVATURE_CONCAVE,
    COPY_BTN_APPLY_RAMP,
    COPY_BTN_ZERO_PITCH_BEND,
    COPY_BTN_RESET_CHANNEL,
    COPY_BTN_SCALE_DOWN,
    COPY_BTN_SCALE_UP,
    COPY_BTN_UNDO,
    COPY_BTN_REDO,
    COPY_BTN_COLLAPSE,
    COPY_BTN_EXPAND,
    COPY_BTN_HEIGHT_DEC,
    COPY_BTN_HEIGHT_INC,
    COPY_SUSTAIN_PRESSED,
    COPY_SUSTAIN_RELEASED,
    COPY_PITCH_ZERO_LABEL,
    COPY_EMPTY_CLIP_HINT,
    COPY_STATUS_RAMP_APPLIED,
    COPY_STATUS_CURVE_UPDATED,
    COPY_STATUS_TENSION_UPDATED,
    COPY_STATUS_PITCH_ZEROED,
    COPY_STATUS_CHANNEL_RESET,
    COPY_STATUS_SCALED,
    COPY_STATUS_ERASED,
    COPY_STATUS_UNDONE,
    COPY_STATUS_REDONE,
    COPY_STATUS_NO_CHANGE,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_VIEW_MODE,
    COPY_ACC_TOOL_SELECTOR,
    COPY_ACC_CURVATURE_SELECTOR,
    COPY_ACC_CHANNEL_TOGGLE_PREFIX,
    COPY_ACC_LANE_CANVAS_PREFIX,
    COPY_ACC_LANE_COLLAPSE,
    COPY_ACC_LANE_HEIGHT_DEC,
    COPY_ACC_LANE_HEIGHT_INC,
    COPY_ACC_ZERO_PITCH_BEND,
];

pub const fn channel_label(channel: ExprLaneChannel) -> &'static str {
    match channel {
        ExprLaneChannel::Velocity => COPY_CHANNEL_VELOCITY,
        ExprLaneChannel::PitchBend => COPY_CHANNEL_PITCH_BEND,
        ExprLaneChannel::ModWheelCc1 => COPY_CHANNEL_MOD_WHEEL,
        ExprLaneChannel::SustainCc64 => COPY_CHANNEL_SUSTAIN,
    }
}

pub const fn tool_label(tool: ExprLaneTool) -> &'static str {
    match tool {
        ExprLaneTool::Brush => COPY_TOOL_BRUSH,
        ExprLaneTool::Ramp => COPY_TOOL_RAMP,
        ExprLaneTool::MarqueeScale => COPY_TOOL_MARQUEE,
        ExprLaneTool::Eraser => COPY_TOOL_ERASER,
    }
}

pub const fn curvature_label(curvature: RampCurvature) -> &'static str {
    match curvature {
        RampCurvature::Linear => COPY_CURVATURE_LINEAR,
        RampCurvature::CrescendoConvex => COPY_CURVATURE_CONVEX,
        RampCurvature::DecrescendoConcave => COPY_CURVATURE_CONCAVE,
    }
}

pub const fn view_mode_label(mode: LaneViewMode) -> &'static str {
    match mode {
        LaneViewMode::Single => COPY_VIEW_MODE_SINGLE,
        LaneViewMode::Stacked => COPY_VIEW_MODE_STACKED,
    }
}

pub fn format_channel_value(
    channel: ExprLaneChannel,
    value: i32,
    pitch_bend_range_semitones: u8,
) -> String {
    let clamped = value.clamp(channel.min_value(), channel.max_value());
    match channel {
        ExprLaneChannel::Velocity | ExprLaneChannel::ModWheelCc1 => format!("{clamped}"),
        ExprLaneChannel::PitchBend => {
            let semitones = ExprLaneChannel::pitch_bend_semitones(
                clamped,
                f32::from(pitch_bend_range_semitones),
            );
            if semitones > 0.05 {
                format!("+{semitones:.1} 半音")
            } else if semitones < -0.05 {
                format!("{semitones:.1} 半音")
            } else {
                COPY_PITCH_ZERO_LABEL.to_string()
            }
        }
        ExprLaneChannel::SustainCc64 => {
            if clamped >= SUSTAIN_PEDAL_THRESHOLD {
                format!("{} {clamped}", COPY_SUSTAIN_PRESSED)
            } else {
                format!("{} {clamped}", COPY_SUSTAIN_RELEASED)
            }
        }
    }
}

pub fn format_pitch_semitone_tick(semitones: i32) -> String {
    if semitones > 0 {
        format!("+{semitones}")
    } else if semitones < 0 {
        format!("{semitones}")
    } else {
        "0".to_string()
    }
}

pub fn format_ramp_readout(start_vel: u8, end_vel: u8, affected_count: usize) -> String {
    format!("{start_vel} → {end_vel} ({affected_count} 音符)")
}

pub fn format_lane_summary(node_count: usize, selected_count: usize) -> String {
    format!("节点 {node_count} · 已选 {selected_count}")
}

pub fn format_channel_accessible_name(prefix: &str, channel: ExprLaneChannel) -> String {
    format!("{prefix}：{}", channel_label(channel))
}
