use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::model::MidiClip;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;

use crate::views::piano_roll_expr::canvas::build_expression_lane_draw_commands;
use crate::views::piano_roll_expr::copy::{
    COPY_ACC_APPLY_HUMANIZE, COPY_ACC_APPLY_SCALE, COPY_ACC_EXPR_CANVAS, COPY_ACC_LANE_SELECTOR,
    COPY_ACC_LEGATO, COPY_ACC_SCALE_HIGHLIGHT, COPY_ACC_SCALE_SNAP, COPY_ACC_TOOL_SELECTOR,
    COPY_BTN_APPLY_HUMANIZE, COPY_BTN_APPLY_RAMP, COPY_BTN_APPLY_SCALE, COPY_BTN_CYCLE_SCALE,
    COPY_BTN_LEGATO, COPY_BTN_REDO, COPY_BTN_RESET_LANE, COPY_BTN_ROOT_NEXT, COPY_BTN_ROOT_PREV,
    COPY_BTN_SCALE_DOWN, COPY_BTN_SCALE_UP, COPY_BTN_UNDO, COPY_EMPTY_CLIP_HINT,
    COPY_HUMANIZE_TIMING_LABEL, COPY_HUMANIZE_VELOCITY_LABEL, COPY_LANE_EXPRESSION,
    COPY_LANE_MOD_WHEEL, COPY_LANE_PITCH_BEND, COPY_LANE_VELOCITY, COPY_PANEL_TITLE,
    COPY_SCALE_HIGHLIGHT_OFF, COPY_SCALE_HIGHLIGHT_ON, COPY_SCALE_SNAP_OFF, COPY_SCALE_SNAP_ON,
    COPY_TOOL_DRAW, COPY_TOOL_MARQUEE, COPY_TOOL_RAMP, format_scale_summary,
    format_selection_badge, format_strength_pct, lane_label,
};
use crate::views::piano_roll_expr::state::PianoRollExprState;
use crate::views::piano_roll_expr::types::{
    EXPR_HUMANIZE_STEP_PCT, EXPR_SCALE_DOWN_FACTOR, EXPR_SCALE_UP_FACTOR, ExpressionEditTool,
    ExpressionLaneKind, ExpressionNodeDisplay, KEY_EXPR_APPLY_SCALE_BTN, KEY_EXPR_CANVAS,
    KEY_EXPR_HUMANIZE_APPLY_BTN, KEY_EXPR_HUMANIZE_ROW, KEY_EXPR_HUMANIZE_TIMING_DEC_BTN,
    KEY_EXPR_HUMANIZE_TIMING_INC_BTN, KEY_EXPR_HUMANIZE_VEL_DEC_BTN, KEY_EXPR_HUMANIZE_VEL_INC_BTN,
    KEY_EXPR_LANE_SEG, KEY_EXPR_LEGATO_BTN, KEY_EXPR_RAMP_BTN, KEY_EXPR_REDO_BTN,
    KEY_EXPR_RESET_LANE_BTN, KEY_EXPR_ROOT, KEY_EXPR_SCALE_DOWN_BTN, KEY_EXPR_SCALE_HIGHLIGHT_BTN,
    KEY_EXPR_SCALE_KIND_NEXT_BTN, KEY_EXPR_SCALE_ROOT_NEXT_BTN, KEY_EXPR_SCALE_ROOT_PREV_BTN,
    KEY_EXPR_SCALE_SNAP_BTN, KEY_EXPR_SCALE_UP_BTN, KEY_EXPR_TOOL_SEG, KEY_EXPR_TOOLBAR_ROW,
    KEY_EXPR_UNDO_BTN, PianoRollExprAction,
};
use crate::views::tracks::is_dark_theme;
use crate::views::viewmodel::PianoRollViewState;

pub struct PianoRollExprViewProps<'a> {
    pub clip: Option<&'a MidiClip>,
    pub nodes: &'a [ExpressionNodeDisplay],
    pub selected_count: usize,
    pub can_undo: bool,
    pub can_redo: bool,
    pub view_state: &'a PianoRollViewState,
    pub playhead_tick: u64,
    pub time_sig_numerator: u8,
    pub canvas_size: Vec2,
}

pub fn build_piano_roll_expr_panel(
    state: &PianoRollExprState,
    props: &PianoRollExprViewProps<'_>,
    view: &mut ViewBuilder<'_>,
) {
    let is_dark = is_dark_theme(state.theme);
    let compact = state.is_narrow_viewport();
    let surface_token = if is_dark {
        Token::SURFACE_RAISED
    } else {
        Token::SURFACE
    };

    let root_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .fill(surface_token.raw())
        .gap(6.0);

    view.container(KEY_EXPR_ROOT, root_desc, |root| {
        build_lane_toolbar_row(state, props, compact, root);
        build_scale_and_humanize_row(state, compact, root);

        if props.clip.is_none() {
            root.text(
                ui_key!("daw_expr_empty_hint"),
                COPY_EMPTY_CLIP_HINT,
                TextStyle::sized(12.0),
            );
            return;
        }

        let clip_start = props.clip.map_or(0, |c| c.start.get());
        let canvas_w = props.canvas_size.x.max(240.0);
        let canvas_h = props.canvas_size.y.max(state.lane_height_px);
        let cmds = build_expression_lane_draw_commands(
            state,
            props.nodes,
            props.view_state,
            props.playhead_tick,
            clip_start,
            props.time_sig_numerator,
            canvas_w,
            canvas_h,
        );
        root.canvas_draw_list(KEY_EXPR_CANVAS, Some(Vec2::new(canvas_w, canvas_h)), cmds);
        root.declare_semantic(KEY_EXPR_CANVAS, Role::Canvas, COPY_ACC_EXPR_CANVAS);
    });
}

fn build_lane_toolbar_row(
    state: &PianoRollExprState,
    props: &PianoRollExprViewProps<'_>,
    compact: bool,
    root: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    root.container(KEY_EXPR_TOOLBAR_ROW, row_desc, |bar| {
        if !compact {
            bar.text(
                ui_key!("daw_expr_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(12.5),
            );
        }

        let lane_seg = SegmentedDesc::new(
            Rect::ZERO,
            &[
                COPY_LANE_VELOCITY,
                COPY_LANE_MOD_WHEEL,
                COPY_LANE_EXPRESSION,
                COPY_LANE_PITCH_BEND,
            ],
        )
        .with_selected(state.active_lane.index());
        bar.segmented_action(KEY_EXPR_LANE_SEG, lane_seg, |idx| {
            PianoRollExprAction::SelectLane(ExpressionLaneKind::from_index(idx))
        });
        bar.declare_semantic(KEY_EXPR_LANE_SEG, Role::RadioGroup, COPY_ACC_LANE_SELECTOR);

        let tool_seg = SegmentedDesc::new(
            Rect::ZERO,
            &[COPY_TOOL_DRAW, COPY_TOOL_MARQUEE, COPY_TOOL_RAMP],
        )
        .with_selected(state.active_tool.index());
        bar.segmented_action(KEY_EXPR_TOOL_SEG, tool_seg, |idx| {
            PianoRollExprAction::SelectTool(ExpressionEditTool::from_index(idx))
        });
        bar.declare_semantic(KEY_EXPR_TOOL_SEG, Role::RadioGroup, COPY_ACC_TOOL_SELECTOR);

        bar.button_action(
            KEY_EXPR_SCALE_DOWN_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_SCALE_DOWN)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            PianoRollExprAction::ScaleSelectedValues(EXPR_SCALE_DOWN_FACTOR),
        );
        bar.button_action(
            KEY_EXPR_SCALE_UP_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_SCALE_UP)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            PianoRollExprAction::ScaleSelectedValues(EXPR_SCALE_UP_FACTOR),
        );
        bar.button_action(
            KEY_EXPR_RAMP_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_APPLY_RAMP)
                .with_variant(ButtonVariant::Secondary)
                .compact(),
            PianoRollExprAction::ApplyLinearRamp,
        );
        bar.button_action(
            KEY_EXPR_RESET_LANE_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_LANE)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            PianoRollExprAction::ResetActiveLane,
        );
        bar.button_action(
            KEY_EXPR_UNDO_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_UNDO)
                .with_variant(if props.can_undo {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            PianoRollExprAction::Undo,
        );
        bar.button_action(
            KEY_EXPR_REDO_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_REDO)
                .with_variant(if props.can_redo {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            PianoRollExprAction::Redo,
        );
        bar.badge(
            ui_key!("daw_expr_lane_badge"),
            BadgeDesc::label(format!(
                "{} · {}",
                lane_label(state.active_lane),
                format_selection_badge(props.nodes.len(), props.selected_count)
            )),
        );
    });
}

fn build_scale_and_humanize_row(
    state: &PianoRollExprState,
    compact: bool,
    root: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    root.container(KEY_EXPR_HUMANIZE_ROW, row_desc, |bar| {
        let highlight_label = if state.scale.highlight_enabled {
            COPY_SCALE_HIGHLIGHT_ON
        } else {
            COPY_SCALE_HIGHLIGHT_OFF
        };
        bar.button_action(
            KEY_EXPR_SCALE_HIGHLIGHT_BTN,
            ButtonDesc::new(Rect::ZERO, highlight_label)
                .with_variant(if state.scale.highlight_enabled {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_ACC_SCALE_HIGHLIGHT),
            PianoRollExprAction::ToggleScaleHighlight,
        );

        let snap_label = if state.scale.snap_enabled {
            COPY_SCALE_SNAP_ON
        } else {
            COPY_SCALE_SNAP_OFF
        };
        bar.button_action(
            KEY_EXPR_SCALE_SNAP_BTN,
            ButtonDesc::new(Rect::ZERO, snap_label)
                .with_variant(if state.scale.snap_enabled {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_ACC_SCALE_SNAP),
            PianoRollExprAction::ToggleScaleSnap,
        );

        bar.button_action(
            KEY_EXPR_SCALE_ROOT_PREV_BTN,
            ButtonDesc::new(Rect::ZERO, "-")
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_ROOT_PREV),
            PianoRollExprAction::StepScaleRoot(-1),
        );
        bar.badge(
            ui_key!("daw_expr_scale_badge"),
            BadgeDesc::label(format_scale_summary(
                state.scale.root_pitch_class,
                state.scale.kind,
            )),
        );
        bar.button_action(
            KEY_EXPR_SCALE_ROOT_NEXT_BTN,
            ButtonDesc::new(Rect::ZERO, "+")
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_ROOT_NEXT),
            PianoRollExprAction::StepScaleRoot(1),
        );
        bar.button_action(
            KEY_EXPR_SCALE_KIND_NEXT_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_CYCLE_SCALE)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            PianoRollExprAction::CycleScaleKind,
        );
        bar.button_action(
            KEY_EXPR_APPLY_SCALE_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_APPLY_SCALE)
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name(COPY_ACC_APPLY_SCALE),
            PianoRollExprAction::ApplyScaleSnap,
        );
        bar.button_action(
            KEY_EXPR_LEGATO_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_LEGATO)
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name(COPY_ACC_LEGATO),
            PianoRollExprAction::ApplyLegato,
        );

        bar.text(
            ui_key!("daw_expr_timing_lbl"),
            COPY_HUMANIZE_TIMING_LABEL,
            TextStyle::sized(11.5),
        );
        bar.button_action(
            KEY_EXPR_HUMANIZE_TIMING_DEC_BTN,
            ButtonDesc::new(Rect::ZERO, "-")
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            PianoRollExprAction::AdjustHumanizeTiming(-EXPR_HUMANIZE_STEP_PCT),
        );
        bar.badge(
            ui_key!("daw_expr_timing_val"),
            BadgeDesc::label(format_strength_pct(state.humanize.timing_strength_pct)),
        );
        bar.button_action(
            KEY_EXPR_HUMANIZE_TIMING_INC_BTN,
            ButtonDesc::new(Rect::ZERO, "+")
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            PianoRollExprAction::AdjustHumanizeTiming(EXPR_HUMANIZE_STEP_PCT),
        );

        bar.text(
            ui_key!("daw_expr_vel_lbl"),
            COPY_HUMANIZE_VELOCITY_LABEL,
            TextStyle::sized(11.5),
        );
        bar.button_action(
            KEY_EXPR_HUMANIZE_VEL_DEC_BTN,
            ButtonDesc::new(Rect::ZERO, "-")
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            PianoRollExprAction::AdjustHumanizeVelocity(-EXPR_HUMANIZE_STEP_PCT),
        );
        bar.badge(
            ui_key!("daw_expr_vel_val"),
            BadgeDesc::label(format_strength_pct(state.humanize.velocity_strength_pct)),
        );
        bar.button_action(
            KEY_EXPR_HUMANIZE_VEL_INC_BTN,
            ButtonDesc::new(Rect::ZERO, "+")
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            PianoRollExprAction::AdjustHumanizeVelocity(EXPR_HUMANIZE_STEP_PCT),
        );

        bar.button_action(
            KEY_EXPR_HUMANIZE_APPLY_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_APPLY_HUMANIZE)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_ACC_APPLY_HUMANIZE),
            PianoRollExprAction::ApplyHumanize,
        );

        if let Some(status) = &state.last_status
            && !compact
        {
            bar.badge(
                ui_key!("daw_expr_status_badge"),
                BadgeDesc::label(status.clone()),
            );
        }
    });
}
