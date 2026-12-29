pub mod cc_curves;
pub mod copy;
pub mod lane_stack;
pub mod state;
pub mod velocity_ramp;

#[cfg(test)]
mod tests;

pub use cc_curves::{
    build_cc_lane_draw_commands, cc_lane_accent_color, collect_cc_points,
    commit_cc_erase_in_range, commit_cc_freehand_stroke, commit_cc_point_upsert,
    commit_cc_reset_lane, commit_cc_scale_selected, commit_cc_segment_tension,
    commit_pitch_bend_reset_zero, evaluate_segment_norm, find_cc_lane, hit_test_cc_node,
    hit_test_segment_tension_handle, norm_to_cc_y, sample_cc_curve_polyline,
    segment_midpoint_handle_pos, simplify_freehand_points, y_to_cc_value,
};
pub use copy::{
    UI_COPY_CATALOG, format_lane_count_badge, format_lane_value, format_pitch_bend_semitones,
    lane_canvas_accessible_name, lane_label, ramp_curve_label, tool_label,
};
pub use lane_stack::{MultiChannelExprViewProps, build_multi_channel_expr_panel};
pub use state::{
    CcCurvePointDisplay, ExprLaneKind, KEY_LANES_APPLY_RAMP_BTN, KEY_LANES_CURVE_SEG,
    KEY_LANES_MODE_SEG, KEY_LANES_PB_RESET_BTN, KEY_LANES_REDO_BTN, KEY_LANES_RESET_BTN,
    KEY_LANES_ROOT, KEY_LANES_SCALE_DOWN_BTN, KEY_LANES_SCALE_UP_BTN, KEY_LANES_STACK_BAR,
    KEY_LANES_SUSTAIN_MODE_BTN, KEY_LANES_TAB_SEG, KEY_LANES_TOOL_SEG, KEY_LANES_TOOLBAR,
    KEY_LANES_UNDO_BTN, LANE_CC_MAX, LANE_CC_MIN, LANE_COLLAPSED_HEIGHT_PX,
    LANE_DEFAULT_HEIGHT_PX, LANE_HEADER_COMPACT_WIDTH_PX, LANE_HEADER_WIDTH_PX,
    LANE_HEIGHT_STEP_PX, LANE_MAX_HEIGHT_PX, LANE_MIN_HEIGHT_PX,
    LANE_NARROW_VIEWPORT_BREAKPOINT_PX, LANE_PITCH_BEND_CENTER,
    LANE_PITCH_BEND_DEFAULT_SEMITONES, LANE_PITCH_BEND_MAX, LANE_PITCH_BEND_MIN,
    LANE_SCALE_DOWN_FACTOR, LANE_SCALE_UP_FACTOR, LANE_SUSTAIN_THRESHOLD, LANE_VELOCITY_DEFAULT,
    LANE_VELOCITY_MAX, LANE_VELOCITY_MIN, LaneDisplayMode, LaneEditTool, LaneSlotConfig,
    MarqueeSelectionRect, MultiChannelExprAction, MultiChannelExprState, RampCurveShape,
    VelocityRampDraft, VelocityStemDisplay, lane_canvas_key, lane_collapse_key, lane_maximize_key,
    lane_resize_dec_key, lane_resize_inc_key, lane_stack_toggle_key,
};
pub use velocity_ramp::{
    build_velocity_lane_draw_commands, collect_velocity_stems, commit_velocity_draw,
    commit_velocity_ramp, commit_velocity_reset, commit_velocity_scale, evaluate_ramp_ratio,
    hit_test_velocity_stem, interpolate_ramp_velocity, velocity_to_y, y_to_velocity,
};
