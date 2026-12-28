pub mod canvas;
pub mod copy;
pub mod note_ops;
pub mod ops;
pub mod state;
pub mod types;
pub mod view;

pub use canvas::{
    build_expression_lane_draw_commands, build_scale_highlight_commands, expr_lane_accent_color,
    expr_lane_selected_color, expr_scale_highlight_color, hit_test_expression_node, norm_to_lane_y,
    y_to_lane_value,
};
pub use copy::{
    COPY_BTN_APPLY_HUMANIZE, COPY_BTN_APPLY_RAMP, COPY_BTN_APPLY_SCALE, COPY_BTN_CYCLE_SCALE,
    COPY_BTN_LEGATO, COPY_BTN_REDO, COPY_BTN_RESET_LANE, COPY_BTN_SCALE_DOWN, COPY_BTN_SCALE_UP,
    COPY_BTN_UNDO, COPY_EMPTY_CLIP_HINT, COPY_HUMANIZE_TIMING_LABEL, COPY_HUMANIZE_VELOCITY_LABEL,
    COPY_LANE_EXPRESSION, COPY_LANE_MOD_WHEEL, COPY_LANE_PITCH_BEND, COPY_LANE_VELOCITY,
    COPY_PANEL_TITLE, COPY_SCALE_HIGHLIGHT_OFF, COPY_SCALE_HIGHLIGHT_ON, COPY_SCALE_SNAP_OFF,
    COPY_SCALE_SNAP_ON, COPY_STATUS_HUMANIZED, COPY_STATUS_LANE_RESET, COPY_STATUS_LEGATO_APPLIED,
    COPY_STATUS_NO_CHANGE, COPY_STATUS_RAMP_APPLIED, COPY_STATUS_REDONE, COPY_STATUS_SCALE_SNAPPED,
    COPY_STATUS_SCALED, COPY_STATUS_UNDONE, COPY_TOOL_DRAW, COPY_TOOL_MARQUEE, COPY_TOOL_RAMP,
    UI_COPY_CATALOG, format_lane_value, format_pitch_class, format_scale_summary,
    format_selection_badge, format_strength_pct, lane_label, scale_kind_label,
};
pub use note_ops::{commit_apply_humanize, commit_apply_legato, commit_apply_scale_snap};
pub use ops::{
    collect_expression_nodes, commit_draw_expression_point, commit_linear_ramp,
    commit_reset_expression_lane, commit_scale_expression_values, find_expression_lane,
};
pub use state::PianoRollExprState;
pub use types::{
    CC_MAX, CC_MIN, EXPR_DEFAULT_LANE_HEIGHT_PX, EXPR_HUMANIZE_STEP_PCT, EXPR_MAX_LANE_HEIGHT_PX,
    EXPR_MAX_TIMING_JITTER_TICKS, EXPR_MAX_VELOCITY_JITTER, EXPR_MIN_LANE_HEIGHT_PX,
    EXPR_NARROW_VIEWPORT_WIDTH_PX, EXPR_SCALE_DOWN_FACTOR, EXPR_SCALE_UP_FACTOR,
    EXPRESSION_DEFAULT, ExpressionEditTool, ExpressionLaneKind, ExpressionMarquee,
    ExpressionNodeDisplay, ExpressionRampDraft, HumanizeConfig, KEY_EXPR_APPLY_SCALE_BTN,
    KEY_EXPR_CANVAS, KEY_EXPR_HUMANIZE_APPLY_BTN, KEY_EXPR_HUMANIZE_ROW,
    KEY_EXPR_HUMANIZE_TIMING_DEC_BTN, KEY_EXPR_HUMANIZE_TIMING_INC_BTN,
    KEY_EXPR_HUMANIZE_VEL_DEC_BTN, KEY_EXPR_HUMANIZE_VEL_INC_BTN, KEY_EXPR_LANE_SEG,
    KEY_EXPR_LEGATO_BTN, KEY_EXPR_RAMP_BTN, KEY_EXPR_REDO_BTN, KEY_EXPR_RESET_LANE_BTN,
    KEY_EXPR_ROOT, KEY_EXPR_SCALE_DOWN_BTN, KEY_EXPR_SCALE_HIGHLIGHT_BTN,
    KEY_EXPR_SCALE_KIND_NEXT_BTN, KEY_EXPR_SCALE_ROOT_NEXT_BTN, KEY_EXPR_SCALE_ROOT_PREV_BTN,
    KEY_EXPR_SCALE_SNAP_BTN, KEY_EXPR_SCALE_UP_BTN, KEY_EXPR_TOOL_SEG, KEY_EXPR_TOOLBAR_ROW,
    KEY_EXPR_UNDO_BTN, MOD_WHEEL_DEFAULT, MusicalScaleKind, PITCH_BEND_DEFAULT, PITCH_BEND_MAX,
    PITCH_BEND_MIN, PianoRollExprAction, ScaleGuideConfig, VELOCITY_DEFAULT, VELOCITY_MAX,
    VELOCITY_MIN,
};
pub use view::{PianoRollExprViewProps, build_piano_roll_expr_panel};
