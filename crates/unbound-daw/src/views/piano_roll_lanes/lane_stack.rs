use std::collections::BTreeSet;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::id::{NoteId, TrackId};
use unbound_daw_core::model::{MidiClip, Project};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;

use crate::views::piano_roll_lanes::cc_curves::{build_cc_lane_draw_commands, collect_cc_points};
use crate::views::piano_roll_lanes::copy::{
    COPY_ACC_COLLAPSE_TOGGLE, COPY_ACC_CURVE_SELECTOR, COPY_ACC_LANE_SELECTOR,
    COPY_ACC_MAXIMIZE_TOGGLE, COPY_ACC_MODE_SELECTOR, COPY_ACC_RESIZE_DEC, COPY_ACC_RESIZE_INC,
    COPY_ACC_ROOT_PANEL, COPY_ACC_STACK_TOGGLE, COPY_ACC_TOOL_SELECTOR, COPY_BTN_APPLY_RAMP,
    COPY_BTN_COLLAPSE, COPY_BTN_EXPAND, COPY_BTN_HEIGHT_DEC, COPY_BTN_HEIGHT_INC,
    COPY_BTN_MAXIMIZE, COPY_BTN_PB_RESET_ZERO, COPY_BTN_REDO, COPY_BTN_RESET_LANE,
    COPY_BTN_RESTORE_STACK, COPY_BTN_SCALE_DOWN, COPY_BTN_SCALE_UP, COPY_BTN_SUSTAIN_SMOOTH,
    COPY_BTN_SUSTAIN_STEP, COPY_BTN_UNDO, COPY_CURVE_CONCAVE, COPY_CURVE_CONVEX, COPY_CURVE_LINEAR,
    COPY_EMPTY_CLIP_HINT, COPY_LANE_MOD_WHEEL, COPY_LANE_PITCH_BEND, COPY_LANE_SHORT_MOD_WHEEL,
    COPY_LANE_SHORT_PITCH_BEND, COPY_LANE_SHORT_SUSTAIN, COPY_LANE_SHORT_VELOCITY,
    COPY_LANE_SUSTAIN, COPY_LANE_VELOCITY, COPY_MODE_MULTI_STACK, COPY_MODE_SINGLE_TAB,
    COPY_PANEL_TITLE, COPY_TOOL_DRAW, COPY_TOOL_ERASER, COPY_TOOL_MARQUEE, COPY_TOOL_RAMP,
    format_lane_count_badge, lane_canvas_accessible_name, lane_label,
};
use crate::views::piano_roll_lanes::state::{
    ExprLaneKind, KEY_LANES_APPLY_RAMP_BTN, KEY_LANES_CURVE_SEG, KEY_LANES_MODE_SEG,
    KEY_LANES_PB_RESET_BTN, KEY_LANES_REDO_BTN, KEY_LANES_RESET_BTN, KEY_LANES_ROOT,
    KEY_LANES_SCALE_DOWN_BTN, KEY_LANES_SCALE_UP_BTN, KEY_LANES_STACK_BAR,
    KEY_LANES_SUSTAIN_MODE_BTN, KEY_LANES_TAB_SEG, KEY_LANES_TOOL_SEG, KEY_LANES_TOOLBAR,
    KEY_LANES_UNDO_BTN, LANE_HEADER_COMPACT_WIDTH_PX, LANE_HEADER_WIDTH_PX, LANE_HEIGHT_STEP_PX,
    LANE_SCALE_DOWN_FACTOR, LANE_SCALE_UP_FACTOR, LaneDisplayMode, LaneEditTool,
    MultiChannelExprAction, MultiChannelExprState, RampCurveShape, lane_canvas_key,
    lane_collapse_key, lane_maximize_key, lane_resize_dec_key, lane_resize_inc_key,
    lane_stack_toggle_key,
};
use crate::views::piano_roll_lanes::velocity_ramp::{
    build_velocity_lane_draw_commands, collect_velocity_stems,
};
use crate::views::tracks::is_dark_theme;
use crate::views::viewmodel::{MAX_FRAME_PRIMITIVES_BUDGET, PianoRollViewState};

pub struct MultiChannelExprViewProps<'a> {
    pub project: &'a Project,
    pub track_id: Option<TrackId>,
    pub clip: Option<&'a MidiClip>,
    pub selected_notes: &'a BTreeSet<NoteId>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub view_state: &'a PianoRollViewState,
    pub playhead_tick: u64,
    pub time_sig_numerator: u8,
    pub panel_width: f32,
}

pub fn build_multi_channel_expr_panel(
    state: &MultiChannelExprState,
    props: &MultiChannelExprViewProps<'_>,
    view: &mut ViewBuilder<'_>,
) {
    let is_dark = is_dark_theme(state.theme);
    let compact = state.is_narrow_viewport();
    let surface = if is_dark {
        Token::SURFACE_RAISED
    } else {
        Token::SURFACE
    };
    let visible_lanes = state.visible_lanes();

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .fill(surface.raw())
        .gap(6.0);

    view.container(KEY_LANES_ROOT, root_desc, |root| {
        build_toolbar_row(state, props, visible_lanes.len(), compact, root);

        if state.display_mode == LaneDisplayMode::MultiStack {
            build_stack_selector_bar(state, compact, root);
        }

        if props.clip.is_none() || props.track_id.is_none() {
            root.text(
                ui_key!("daw_pr_lanes_empty_hint"),
                COPY_EMPTY_CLIP_HINT,
                TextStyle::sized(12.0),
            );
            root.declare_semantic(KEY_LANES_ROOT, Role::Group, COPY_ACC_ROOT_PANEL);
            return;
        }

        let Some(track_id) = props.track_id else {
            return;
        };
        let header_w = if compact {
            LANE_HEADER_COMPACT_WIDTH_PX
        } else {
            LANE_HEADER_WIDTH_PX
        };
        let total_w = if props.panel_width.is_finite() {
            props.panel_width.max(320.0)
        } else {
            960.0
        };
        let canvas_w = (total_w - header_w - 24.0).max(160.0);
        let per_lane_budget = (MAX_FRAME_PRIMITIVES_BUDGET / visible_lanes.len().max(1)).max(96);

        for kind in visible_lanes {
            build_single_lane_row(
                state,
                props,
                track_id,
                kind,
                header_w,
                canvas_w,
                per_lane_budget,
                is_dark,
                compact,
                root,
            );
        }

        root.declare_semantic(KEY_LANES_ROOT, Role::Group, COPY_ACC_ROOT_PANEL);
    });
}

fn build_toolbar_row(
    state: &MultiChannelExprState,
    props: &MultiChannelExprViewProps<'_>,
    visible_lane_count: usize,
    compact: bool,
    root: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    root.container(KEY_LANES_TOOLBAR, row_desc, |bar| {
        if !compact {
            bar.text(
                ui_key!("daw_pr_lanes_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(12.5),
            );
        }

        let mode_seg = SegmentedDesc::new(
            Rect::ZERO,
            &[COPY_MODE_SINGLE_TAB, COPY_MODE_MULTI_STACK],
        )
        .with_selected(state.display_mode.index());
        bar.segmented_action(KEY_LANES_MODE_SEG, mode_seg, |idx| {
            MultiChannelExprAction::SetDisplayMode(LaneDisplayMode::from_index(idx))
        });
        bar.declare_semantic(KEY_LANES_MODE_SEG, Role::RadioGroup, COPY_ACC_MODE_SELECTOR);

        if state.display_mode == LaneDisplayMode::SingleTab {
            let tab_labels = if compact {
                [
                    COPY_LANE_SHORT_VELOCITY,
                    COPY_LANE_SHORT_PITCH_BEND,
                    COPY_LANE_SHORT_MOD_WHEEL,
                    COPY_LANE_SHORT_SUSTAIN,
                ]
            } else {
                [
                    COPY_LANE_VELOCITY,
                    COPY_LANE_PITCH_BEND,
                    COPY_LANE_MOD_WHEEL,
                    COPY_LANE_SUSTAIN,
                ]
            };
            let tab_seg = SegmentedDesc::new(Rect::ZERO, &tab_labels)
                .with_selected(state.active_lane.index());
            bar.segmented_action(KEY_LANES_TAB_SEG, tab_seg, |idx| {
                MultiChannelExprAction::SelectActiveLane(ExprLaneKind::from_index(idx))
            });
            bar.declare_semantic(KEY_LANES_TAB_SEG, Role::RadioGroup, COPY_ACC_LANE_SELECTOR);
        }

        let tool_seg = SegmentedDesc::new(
            Rect::ZERO,
            &[
                COPY_TOOL_DRAW,
                COPY_TOOL_RAMP,
                COPY_TOOL_MARQUEE,
                COPY_TOOL_ERASER,
            ],
        )
        .with_selected(state.active_tool.index());
        bar.segmented_action(KEY_LANES_TOOL_SEG, tool_seg, |idx| {
            MultiChannelExprAction::SelectTool(LaneEditTool::from_index(idx))
        });
        bar.declare_semantic(KEY_LANES_TOOL_SEG, Role::RadioGroup, COPY_ACC_TOOL_SELECTOR);

        if state.active_tool == LaneEditTool::Ramp {
            let curve_seg = SegmentedDesc::new(
                Rect::ZERO,
                &[COPY_CURVE_LINEAR, COPY_CURVE_CONVEX, COPY_CURVE_CONCAVE],
            )
            .with_selected(state.ramp_curve.preset_index());
            bar.segmented_action(KEY_LANES_CURVE_SEG, curve_seg, |idx| {
                MultiChannelExprAction::SelectRampCurve(RampCurveShape::from_preset_index(idx))
            });
            bar.declare_semantic(
                KEY_LANES_CURVE_SEG,
                Role::RadioGroup,
                COPY_ACC_CURVE_SELECTOR,
            );
            bar.button_action(
                KEY_LANES_APPLY_RAMP_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_APPLY_RAMP)
                    .with_variant(ButtonVariant::Primary)
                    .compact(),
                MultiChannelExprAction::ApplyVelocityRamp,
            );
        }

        if state.active_lane == ExprLaneKind::PitchBend
            || state.display_mode == LaneDisplayMode::MultiStack
        {
            bar.button_action(
                KEY_LANES_PB_RESET_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_PB_RESET_ZERO)
                    .with_variant(ButtonVariant::Secondary)
                    .compact(),
                MultiChannelExprAction::ResetPitchBendToZero,
            );
        }

        if !compact {
            bar.button_action(
                KEY_LANES_SCALE_DOWN_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_SCALE_DOWN)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                MultiChannelExprAction::ScaleSelectedValues(LANE_SCALE_DOWN_FACTOR),
            );
            bar.button_action(
                KEY_LANES_SCALE_UP_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_SCALE_UP)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                MultiChannelExprAction::ScaleSelectedValues(LANE_SCALE_UP_FACTOR),
            );
        }

        bar.button_action(
            KEY_LANES_RESET_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_LANE)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            MultiChannelExprAction::ResetActiveLane,
        );
        bar.button_action(
            KEY_LANES_UNDO_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_UNDO)
                .with_variant(if props.can_undo {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            MultiChannelExprAction::Undo,
        );
        bar.button_action(
            KEY_LANES_REDO_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_REDO)
                .with_variant(if props.can_redo {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            MultiChannelExprAction::Redo,
        );

        let active_nodes = props.clip.map_or(0, |c| c.notes.len());
        bar.badge(
            ui_key!("daw_pr_lanes_summary_badge"),
            BadgeDesc::label(format_lane_count_badge(visible_lane_count, active_nodes)),
        );
    });
}

fn build_stack_selector_bar(
    state: &MultiChannelExprState,
    compact: bool,
    root: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });
    root.container(KEY_LANES_STACK_BAR, row_desc, |bar| {
        for kind in ExprLaneKind::ALL {
            let active = state.slot(kind).visible_in_stack;
            bar.button_action(
                lane_stack_toggle_key(kind),
                ButtonDesc::new(Rect::ZERO, lane_label(kind, compact))
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(COPY_ACC_STACK_TOGGLE),
                MultiChannelExprAction::ToggleLaneInStack(kind),
            );
        }
        if let Some(status) = &state.last_status
            && !compact
        {
            bar.badge(
                ui_key!("daw_pr_lanes_status_badge"),
                BadgeDesc::label(status.clone()),
            );
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn build_single_lane_row(
    state: &MultiChannelExprState,
    props: &MultiChannelExprViewProps<'_>,
    track_id: TrackId,
    kind: ExprLaneKind,
    header_w: f32,
    canvas_w: f32,
    primitive_budget: usize,
    is_dark: bool,
    compact: bool,
    root: &mut ViewBuilder<'_>,
) {
    let slot = state.slot(kind);
    let lane_h = state.effective_lane_height(kind);
    let is_maximized = state.maximized_lane == Some(kind);
    let is_active = state.active_lane == kind;

    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::px(lane_h))
        .gap(6.0);

    let row_key = ui_key!("daw_pr_lane_row") ^ ((kind.index() as u64) + 1);
    root.container(row_key, row_desc, |row| {
        let header_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(header_w))
            .height(Dim::px(lane_h))
            .fill(if is_active {
                Token::ACCENT_SOFT.raw()
            } else {
                Token::SURFACE_SUNKEN.raw()
            })
            .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
            .gap(4.0);
        let header_key = ui_key!("daw_pr_lane_header") ^ ((kind.index() as u64) + 1);
        row.container(header_key, header_desc, |hdr| {
            hdr.text(
                ui_key!("daw_pr_lane_name") ^ ((kind.index() as u64) + 1),
                lane_label(kind, compact),
                TextStyle::sized(11.5),
            );
            if !slot.collapsed || is_maximized {
                let ctrl_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(3.0);
                hdr.container(
                    ui_key!("daw_pr_lane_ctrl_row") ^ ((kind.index() as u64) + 1),
                    ctrl_desc,
                    |ctrl| {
                        ctrl.button_action(
                            lane_collapse_key(kind),
                            ButtonDesc::new(
                                Rect::ZERO,
                                if slot.collapsed {
                                    COPY_BTN_EXPAND
                                } else {
                                    COPY_BTN_COLLAPSE
                                },
                            )
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(COPY_ACC_COLLAPSE_TOGGLE),
                            MultiChannelExprAction::ToggleLaneCollapsed(kind),
                        );
                        ctrl.button_action(
                            lane_maximize_key(kind),
                            ButtonDesc::new(
                                Rect::ZERO,
                                if is_maximized {
                                    COPY_BTN_RESTORE_STACK
                                } else {
                                    COPY_BTN_MAXIMIZE
                                },
                            )
                            .with_variant(if is_maximized {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact()
                            .with_accessible_name(COPY_ACC_MAXIMIZE_TOGGLE),
                            MultiChannelExprAction::ToggleMaximizeLane(kind),
                        );
                    },
                );

                if !compact {
                    let size_row = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(3.0);
                    hdr.container(
                        ui_key!("daw_pr_lane_size_row") ^ ((kind.index() as u64) + 1),
                        size_row,
                        |srow| {
                            srow.button_action(
                                lane_resize_dec_key(kind),
                                ButtonDesc::new(Rect::ZERO, COPY_BTN_HEIGHT_DEC)
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact()
                                    .with_accessible_name(COPY_ACC_RESIZE_DEC),
                                MultiChannelExprAction::ResizeLaneHeight {
                                    lane: kind,
                                    delta_px: -LANE_HEIGHT_STEP_PX,
                                },
                            );
                            srow.button_action(
                                lane_resize_inc_key(kind),
                                ButtonDesc::new(Rect::ZERO, COPY_BTN_HEIGHT_INC)
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact()
                                    .with_accessible_name(COPY_ACC_RESIZE_INC),
                                MultiChannelExprAction::ResizeLaneHeight {
                                    lane: kind,
                                    delta_px: LANE_HEIGHT_STEP_PX,
                                },
                            );
                            if kind == ExprLaneKind::SustainCc64 {
                                srow.button_action(
                                    KEY_LANES_SUSTAIN_MODE_BTN,
                                    ButtonDesc::new(
                                        Rect::ZERO,
                                        if slot.sustain_smooth_curve {
                                            COPY_BTN_SUSTAIN_SMOOTH
                                        } else {
                                            COPY_BTN_SUSTAIN_STEP
                                        },
                                    )
                                    .with_variant(ButtonVariant::Secondary)
                                    .compact(),
                                    MultiChannelExprAction::ToggleSustainCurveMode,
                                );
                            }
                        },
                    );
                }
            } else {
                hdr.button_action(
                    lane_collapse_key(kind),
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_EXPAND)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_ACC_COLLAPSE_TOGGLE),
                    MultiChannelExprAction::ToggleLaneCollapsed(kind),
                );
            }
        });

        if slot.collapsed && !is_maximized {
            return;
        }

        let clip_start = props.clip.map_or(0, |c| c.start.get());
        let hovered_id = state
            .hovered_node
            .and_then(|(k, id)| if k == kind { Some(id) } else { None });

        let cmds = if kind == ExprLaneKind::Velocity {
            let stems = collect_velocity_stems(
                props.clip,
                props.selected_notes,
                hovered_id,
                state.ramp_draft.as_ref(),
            );
            build_velocity_lane_draw_commands(
                &stems,
                props.view_state,
                state.ramp_draft.as_ref(),
                state.marquee,
                props.playhead_tick,
                clip_start,
                props.time_sig_numerator,
                canvas_w,
                lane_h,
                is_dark,
                primitive_budget,
            )
        } else {
            let selected = state.selected_points_for(kind);
            let points = collect_cc_points(
                props.project,
                track_id,
                props.clip,
                kind,
                &selected,
                hovered_id,
            );
            let hovered_seg = state
                .hovered_tension_segment
                .and_then(|(k, seg)| if k == kind { Some(seg) } else { None });
            build_cc_lane_draw_commands(
                kind,
                &points,
                props.view_state,
                slot.sustain_smooth_curve,
                slot.pitch_bend_range_semitones,
                hovered_seg,
                state.marquee,
                props.playhead_tick,
                clip_start,
                props.time_sig_numerator,
                canvas_w,
                lane_h,
                is_dark,
                primitive_budget,
            )
        };

        let c_key = lane_canvas_key(kind);
        row.canvas_draw_list(c_key, Some(Vec2::new(canvas_w, lane_h)), cmds);
        row.declare_semantic(c_key, Role::Canvas, lane_canvas_accessible_name(kind));
    });
}
