pub mod cc_curves;
pub mod copy;
pub mod lane_stack;
pub mod state;
pub mod velocity_ramp;

#[cfg(test)]
mod tests;

pub use cc_curves::{
    CcCurvePointDisplay, CcHitTarget, build_cc_curve_draw_commands, cc_norm_to_y,
    collect_cc_curve_points, commit_cc_point, commit_erase_cc_points_in_range,
    commit_freehand_cc_stroke, commit_reset_cc_lane, commit_scale_cc_values,
    commit_segment_tension, commit_zero_pitch_bend, evaluate_tension_segment, find_channel_lane,
    hit_test_cc_curve, sample_cc_curve_polyline, simplify_freehand_points, tension_from_drag_y,
    y_to_cc_value,
};
pub use copy::{
    COPY_ACC_CHANNEL_TOGGLE_PREFIX, COPY_ACC_CURVATURE_SELECTOR, COPY_ACC_LANE_CANVAS_PREFIX,
    COPY_ACC_LANE_COLLAPSE, COPY_ACC_LANE_HEIGHT_DEC, COPY_ACC_LANE_HEIGHT_INC,
    COPY_ACC_PANEL_ROOT, COPY_ACC_TOOL_SELECTOR, COPY_ACC_VIEW_MODE, COPY_ACC_ZERO_PITCH_BEND,
    COPY_BTN_APPLY_RAMP, COPY_BTN_COLLAPSE, COPY_BTN_EXPAND, COPY_BTN_HEIGHT_DEC,
    COPY_BTN_HEIGHT_INC, COPY_BTN_REDO, COPY_BTN_RESET_CHANNEL, COPY_BTN_SCALE_DOWN,
    COPY_BTN_SCALE_UP, COPY_BTN_UNDO, COPY_BTN_ZERO_PITCH_BEND, COPY_CHANNEL_MOD_WHEEL,
    COPY_CHANNEL_PITCH_BEND, COPY_CHANNEL_SUSTAIN, COPY_CHANNEL_VELOCITY, COPY_CURVATURE_CONCAVE,
    COPY_CURVATURE_CONVEX, COPY_CURVATURE_LINEAR, COPY_EMPTY_CLIP_HINT, COPY_PANEL_TITLE,
    COPY_PITCH_ZERO_LABEL, COPY_STATUS_CHANNEL_RESET, COPY_STATUS_CURVE_UPDATED,
    COPY_STATUS_ERASED, COPY_STATUS_NO_CHANGE, COPY_STATUS_PITCH_ZEROED, COPY_STATUS_RAMP_APPLIED,
    COPY_STATUS_REDONE, COPY_STATUS_SCALED, COPY_STATUS_TENSION_UPDATED, COPY_STATUS_UNDONE,
    COPY_SUSTAIN_PRESSED, COPY_SUSTAIN_RELEASED, COPY_TOOL_BRUSH, COPY_TOOL_ERASER,
    COPY_TOOL_MARQUEE, COPY_TOOL_RAMP, COPY_VIEW_MODE_SINGLE, COPY_VIEW_MODE_STACKED,
    UI_COPY_CATALOG, channel_label, curvature_label, format_channel_accessible_name,
    format_channel_value, format_lane_summary, format_pitch_semitone_tick, format_ramp_readout,
    tool_label, view_mode_label,
};
pub use lane_stack::{
    LaneRectLayout, PianoRollLanesViewProps, build_piano_roll_lanes_panel, channel_accent_color,
    channel_fill_color, channel_ghost_color, channel_selected_color, compute_lane_stack_layout,
    pitch_bend_negative_color, sustain_pressed_band_color,
};
pub use state::{
    ActiveTensionDrag, CC_MAX, CC_MIN, DEFAULT_PITCH_BEND_RANGE_SEMITONES,
    DEFAULT_SIMPLIFY_EPSILON_NORM, ExprLaneChannel, ExprLaneTool, FreehandStrokeBuffer,
    KEY_LANES_APPLY_RAMP_BTN, KEY_LANES_CURVATURE_SEG, KEY_LANES_REDO_BTN, KEY_LANES_RESET_BTN,
    KEY_LANES_ROOT, KEY_LANES_SCALE_DOWN_BTN, KEY_LANES_SCALE_UP_BTN, KEY_LANES_STACK_CONTAINER,
    KEY_LANES_TOOL_SEG, KEY_LANES_TOOLBAR_ROW, KEY_LANES_UNDO_BTN, KEY_LANES_VIEW_MODE_SEG,
    KEY_LANES_ZERO_PITCH_BTN, LANE_COLLAPSED_HEIGHT_PX, LANE_DEFAULT_HEIGHT_PX,
    LANE_HEADER_COMPACT_WIDTH_PX, LANE_HEADER_WIDTH_PX, LANE_HEIGHT_STEP_PX, LANE_MAX_HEIGHT_PX,
    LANE_MIN_HEIGHT_PX, LANE_NARROW_VIEWPORT_PX, LANE_SCALE_DOWN_FACTOR, LANE_SCALE_UP_FACTOR,
    LaneMarqueeDraft, LaneSlotConfig, LaneViewMode, MOD_WHEEL_DEFAULT, MultiChannelExprState,
    PITCH_BEND_DEFAULT, PITCH_BEND_MAX, PITCH_BEND_MIN, PianoRollLanesAction, RampCurvature,
    SUSTAIN_DEFAULT, SUSTAIN_PEDAL_THRESHOLD, VELOCITY_DEFAULT, VELOCITY_MAX, VELOCITY_MIN,
    VelocityRampDraft, channel_canvas_key, channel_collapse_key, channel_header_key,
    channel_height_dec_key, channel_height_inc_key, channel_row_key, channel_toggle_key,
};
pub use velocity_ramp::{
    VelocityStemDisplay, build_velocity_ramp_draw_commands, collect_velocity_stems,
    commit_draw_velocity_point, commit_reset_velocities, commit_scale_velocities,
    commit_velocity_ramp, evaluate_velocity_ramp, hit_test_velocity_stem, velocity_to_y,
    y_to_velocity,
};
