use std::collections::BTreeSet;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::id::{NoteId, TrackId};
use unbound_daw_core::model::{MidiClip, Project};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dColor;

use crate::views::piano_roll_lanes::cc_curves::{
    build_cc_curve_draw_commands, collect_cc_curve_points,
};
use crate::views::piano_roll_lanes::copy::{
    COPY_ACC_CHANNEL_TOGGLE_PREFIX, COPY_ACC_CURVATURE_SELECTOR, COPY_ACC_LANE_CANVAS_PREFIX,
    COPY_ACC_LANE_COLLAPSE, COPY_ACC_LANE_HEIGHT_DEC, COPY_ACC_LANE_HEIGHT_INC,
    COPY_ACC_PANEL_ROOT, COPY_ACC_TOOL_SELECTOR, COPY_ACC_VIEW_MODE, COPY_ACC_ZERO_PITCH_BEND,
    COPY_BTN_APPLY_RAMP, COPY_BTN_COLLAPSE, COPY_BTN_EXPAND, COPY_BTN_HEIGHT_DEC,
    COPY_BTN_HEIGHT_INC, COPY_BTN_REDO, COPY_BTN_RESET_CHANNEL, COPY_BTN_SCALE_DOWN,
    COPY_BTN_SCALE_UP, COPY_BTN_UNDO, COPY_BTN_ZERO_PITCH_BEND, COPY_CURVATURE_CONCAVE,
    COPY_CURVATURE_CONVEX, COPY_CURVATURE_LINEAR, COPY_EMPTY_CLIP_HINT, COPY_PANEL_TITLE,
    COPY_TOOL_BRUSH, COPY_TOOL_ERASER, COPY_TOOL_MARQUEE, COPY_TOOL_RAMP, COPY_VIEW_MODE_SINGLE,
    COPY_VIEW_MODE_STACKED, channel_label, format_channel_accessible_name, format_lane_summary,
};
use crate::views::piano_roll_lanes::state::{
    ExprLaneChannel, ExprLaneTool, KEY_LANES_APPLY_RAMP_BTN, KEY_LANES_CURVATURE_SEG,
    KEY_LANES_REDO_BTN, KEY_LANES_RESET_BTN, KEY_LANES_ROOT, KEY_LANES_SCALE_DOWN_BTN,
    KEY_LANES_SCALE_UP_BTN, KEY_LANES_STACK_CONTAINER, KEY_LANES_TOOL_SEG, KEY_LANES_TOOLBAR_ROW,
    KEY_LANES_UNDO_BTN, KEY_LANES_VIEW_MODE_SEG, KEY_LANES_ZERO_PITCH_BTN,
    LANE_COLLAPSED_HEIGHT_PX, LANE_HEADER_COMPACT_WIDTH_PX, LANE_HEADER_WIDTH_PX,
    LANE_HEIGHT_STEP_PX, LANE_MAX_HEIGHT_PX, LANE_MIN_HEIGHT_PX, LANE_SCALE_DOWN_FACTOR,
    LANE_SCALE_UP_FACTOR, LaneViewMode, MultiChannelExprState, PianoRollLanesAction, RampCurvature,
    channel_canvas_key, channel_collapse_key, channel_header_key, channel_height_dec_key,
    channel_height_inc_key, channel_row_key, channel_toggle_key,
};
use crate::views::piano_roll_lanes::velocity_ramp::{
    build_velocity_ramp_draw_commands, collect_velocity_stems,
};
use crate::views::tracks::is_dark_theme;
use crate::views::viewmodel::PianoRollViewState;

pub fn channel_accent_color(channel: ExprLaneChannel, is_dark: bool) -> Draw2dColor {
    match (channel, is_dark) {
        (ExprLaneChannel::Velocity, true) => Draw2dColor::Rgba([56, 189, 248, 240]),
        (ExprLaneChannel::Velocity, false) => Draw2dColor::Rgba([2, 132, 199, 240]),
        (ExprLaneChannel::PitchBend, true) => Draw2dColor::Rgba([251, 191, 36, 240]),
        (ExprLaneChannel::PitchBend, false) => Draw2dColor::Rgba([217, 119, 6, 240]),
        (ExprLaneChannel::ModWheelCc1, true) => Draw2dColor::Rgba([167, 139, 250, 240]),
        (ExprLaneChannel::ModWheelCc1, false) => Draw2dColor::Rgba([109, 40, 217, 240]),
        (ExprLaneChannel::SustainCc64, true) => Draw2dColor::Rgba([52, 211, 153, 240]),
        (ExprLaneChannel::SustainCc64, false) => Draw2dColor::Rgba([5, 150, 105, 240]),
    }
}

pub fn channel_fill_color(channel: ExprLaneChannel, is_dark: bool) -> Draw2dColor {
    match (channel, is_dark) {
        (ExprLaneChannel::Velocity, true) => Draw2dColor::Rgba([56, 189, 248, 180]),
        (ExprLaneChannel::Velocity, false) => Draw2dColor::Rgba([2, 132, 199, 160]),
        (ExprLaneChannel::PitchBend, true) => Draw2dColor::Rgba([251, 191, 36, 190]),
        (ExprLaneChannel::PitchBend, false) => Draw2dColor::Rgba([217, 119, 6, 175]),
        (ExprLaneChannel::ModWheelCc1, true) => Draw2dColor::Rgba([167, 139, 250, 180]),
        (ExprLaneChannel::ModWheelCc1, false) => Draw2dColor::Rgba([109, 40, 217, 165]),
        (ExprLaneChannel::SustainCc64, true) => Draw2dColor::Rgba([52, 211, 153, 180]),
        (ExprLaneChannel::SustainCc64, false) => Draw2dColor::Rgba([5, 150, 105, 165]),
    }
}

pub fn channel_ghost_color(channel: ExprLaneChannel, is_dark: bool) -> Draw2dColor {
    match (channel, is_dark) {
        (ExprLaneChannel::Velocity, true) => Draw2dColor::Rgba([125, 211, 252, 220]),
        (ExprLaneChannel::Velocity, false) => Draw2dColor::Rgba([14, 165, 233, 220]),
        _ => channel_accent_color(channel, is_dark),
    }
}

pub fn pitch_bend_negative_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([248, 113, 113, 210])
    } else {
        Draw2dColor::Rgba([220, 38, 38, 190])
    }
}

pub fn sustain_pressed_band_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([16, 185, 129, 220])
    } else {
        Draw2dColor::Rgba([4, 120, 87, 200])
    }
}

pub fn channel_selected_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([248, 250, 252, 255])
    } else {
        Draw2dColor::Rgba([15, 23, 42, 255])
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneRectLayout {
    pub channel: ExprLaneChannel,
    pub collapsed: bool,
    pub header_width_px: f32,
    pub canvas_width_px: f32,
    pub height_px: f32,
    pub y_offset_px: f32,
}

pub fn compute_lane_stack_layout(
    state: &MultiChannelExprState,
    total_width_px: f32,
    max_total_height_px: f32,
) -> Vec<LaneRectLayout> {
    let w = if total_width_px.is_finite() {
        total_width_px.max(240.0)
    } else {
        720.0
    };
    let compact = state.is_narrow_viewport();
    let header_w = if compact {
        LANE_HEADER_COMPACT_WIDTH_PX
    } else {
        LANE_HEADER_WIDTH_PX
    }
    .min(w * 0.34);
    let canvas_w = (w - header_w - 8.0).max(120.0);
    let channels = state.visible_channels();
    if channels.is_empty() {
        return Vec::new();
    }

    let raw_heights: Vec<(ExprLaneChannel, bool, f32)> = channels
        .into_iter()
        .map(|ch| {
            let slot = state.slot(ch);
            let h = if state.view_mode == LaneViewMode::Single {
                let target = max_total_height_px.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX);
                if slot.collapsed {
                    LANE_COLLAPSED_HEIGHT_PX
                } else {
                    target
                }
            } else {
                slot.effective_height_px()
            };
            (ch, slot.collapsed, h)
        })
        .collect();

    let total_raw: f32 = raw_heights.iter().map(|(_, _, h)| *h).sum();
    let cap = if max_total_height_px.is_finite() && max_total_height_px > 0.0 {
        max_total_height_px.max(LANE_MIN_HEIGHT_PX)
    } else {
        total_raw
    };
    let scale = if state.view_mode == LaneViewMode::Stacked && total_raw > cap {
        (cap / total_raw).clamp(0.55, 1.0)
    } else {
        1.0
    };

    let mut y = 0.0_f32;
    let mut layouts = Vec::with_capacity(raw_heights.len());
    for (ch, collapsed, raw_h) in raw_heights {
        let h = if collapsed {
            LANE_COLLAPSED_HEIGHT_PX
        } else {
            (raw_h * scale).clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX)
        };
        layouts.push(LaneRectLayout {
            channel: ch,
            collapsed,
            header_width_px: header_w,
            canvas_width_px: canvas_w,
            height_px: h,
            y_offset_px: y,
        });
        y += h + 4.0;
    }
    layouts
}

pub struct PianoRollLanesViewProps<'a> {
    pub project: &'a Project,
    pub track_id: TrackId,
    pub clip: Option<&'a MidiClip>,
    pub selected_notes: &'a BTreeSet<NoteId>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub view_state: &'a PianoRollViewState,
    pub playhead_tick: u64,
    pub time_sig_numerator: u8,
    pub canvas_size: Vec2,
}

pub fn build_piano_roll_lanes_panel(
    state: &MultiChannelExprState,
    props: &PianoRollLanesViewProps<'_>,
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

    view.container(KEY_LANES_ROOT, root_desc, |root| {
        root.declare_semantic(KEY_LANES_ROOT, Role::Region, COPY_ACC_PANEL_ROOT);
        build_lanes_toolbar(state, props, compact, root);

        if props.clip.is_none() {
            root.text(
                ui_key!("daw_pr_lanes_empty_hint"),
                COPY_EMPTY_CLIP_HINT,
                TextStyle::sized(12.0),
            );
            return;
        }

        let layouts = compute_lane_stack_layout(
            state,
            props.canvas_size.x.max(260.0),
            props.canvas_size.y.max(LANE_MIN_HEIGHT_PX),
        );
        let clip_start = props.clip.map_or(0, |c| c.start.get());

        let stack_desc = RawNodeDesc::container().width(Dim::percent(100.0)).gap(4.0);
        root.container(KEY_LANES_STACK_CONTAINER, stack_desc, |stack| {
            for layout in layouts {
                build_single_lane_row(state, props, layout, clip_start, compact, is_dark, stack);
            }
        });
    });
}

fn build_lanes_toolbar(
    state: &MultiChannelExprState,
    props: &PianoRollLanesViewProps<'_>,
    compact: bool,
    root: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    root.container(KEY_LANES_TOOLBAR_ROW, row_desc, |bar| {
        if !compact {
            bar.text(
                ui_key!("daw_pr_lanes_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(12.5),
            );
        }

        let mode_seg =
            SegmentedDesc::new(Rect::ZERO, &[COPY_VIEW_MODE_SINGLE, COPY_VIEW_MODE_STACKED])
                .with_selected(state.view_mode.index());
        bar.segmented_action(KEY_LANES_VIEW_MODE_SEG, mode_seg, |idx| {
            PianoRollLanesAction::SetViewMode(LaneViewMode::from_index(idx))
        });
        bar.declare_semantic(
            KEY_LANES_VIEW_MODE_SEG,
            Role::RadioGroup,
            COPY_ACC_VIEW_MODE,
        );

        for ch in ExprLaneChannel::ALL {
            let active = match state.view_mode {
                LaneViewMode::Single => state.active_channel == ch,
                LaneViewMode::Stacked => state.slot(ch).visible,
            };
            let acc = format_channel_accessible_name(COPY_ACC_CHANNEL_TOGGLE_PREFIX, ch);
            let btn = ButtonDesc::toggle_button(channel_label(ch), active)
                .compact()
                .with_accessible_name(acc);
            let action = match state.view_mode {
                LaneViewMode::Single => PianoRollLanesAction::SelectChannel(ch),
                LaneViewMode::Stacked => PianoRollLanesAction::ToggleChannelVisible(ch),
            };
            bar.button_action(channel_toggle_key(ch), btn, action);
        }

        let tool_seg = SegmentedDesc::new(
            Rect::ZERO,
            &[
                COPY_TOOL_BRUSH,
                COPY_TOOL_RAMP,
                COPY_TOOL_MARQUEE,
                COPY_TOOL_ERASER,
            ],
        )
        .with_selected(state.active_tool.index());
        bar.segmented_action(KEY_LANES_TOOL_SEG, tool_seg, |idx| {
            PianoRollLanesAction::SelectTool(ExprLaneTool::from_index(idx))
        });
        bar.declare_semantic(KEY_LANES_TOOL_SEG, Role::RadioGroup, COPY_ACC_TOOL_SELECTOR);

        let curve_seg = SegmentedDesc::new(
            Rect::ZERO,
            &[
                COPY_CURVATURE_LINEAR,
                COPY_CURVATURE_CONVEX,
                COPY_CURVATURE_CONCAVE,
            ],
        )
        .with_selected(state.ramp_curvature.index());
        bar.segmented_action(KEY_LANES_CURVATURE_SEG, curve_seg, |idx| {
            PianoRollLanesAction::SetRampCurvature(RampCurvature::from_index(idx))
        });
        bar.declare_semantic(
            KEY_LANES_CURVATURE_SEG,
            Role::RadioGroup,
            COPY_ACC_CURVATURE_SELECTOR,
        );

        bar.button_action(
            KEY_LANES_APPLY_RAMP_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_APPLY_RAMP)
                .with_variant(ButtonVariant::Primary)
                .compact(),
            PianoRollLanesAction::ApplyVelocityRamp,
        );
        bar.button_action(
            KEY_LANES_ZERO_PITCH_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_ZERO_PITCH_BEND)
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name(COPY_ACC_ZERO_PITCH_BEND),
            PianoRollLanesAction::ZeroPitchBend,
        );
        if !compact {
            bar.button_action(
                KEY_LANES_SCALE_DOWN_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_SCALE_DOWN)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                PianoRollLanesAction::ScaleSelected(LANE_SCALE_DOWN_FACTOR),
            );
            bar.button_action(
                KEY_LANES_SCALE_UP_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_SCALE_UP)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                PianoRollLanesAction::ScaleSelected(LANE_SCALE_UP_FACTOR),
            );
        }
        bar.button_action(
            KEY_LANES_RESET_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_CHANNEL)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            PianoRollLanesAction::ResetActiveChannel,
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
            PianoRollLanesAction::Undo,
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
            PianoRollLanesAction::Redo,
        );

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
    props: &PianoRollLanesViewProps<'_>,
    layout: LaneRectLayout,
    clip_start: u64,
    compact: bool,
    is_dark: bool,
    stack: &mut ViewBuilder<'_>,
) {
    let ch = layout.channel;
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(4.0);

    stack.container(channel_row_key(ch), row_desc, |row| {
        let (node_count, selected_count) = if ch == ExprLaneChannel::Velocity {
            let stems =
                collect_velocity_stems(props.clip, props.selected_notes, state.velocity_ramp);
            let sel = stems.iter().filter(|s| s.selected).count();
            (stems.len(), sel)
        } else {
            let sel_set = state.selected_points_for(ch);
            let pts = collect_cc_curve_points(
                props.project,
                props.track_id,
                props.clip,
                ch,
                &sel_set,
                state.tension_drag,
            );
            let sel = pts.iter().filter(|p| p.selected).count();
            (pts.len(), sel)
        };

        let header_desc = RawNodeDesc::container()
            .width(Dim::px(layout.header_width_px))
            .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
            .fill(Token::SURFACE_SUNKEN.raw())
            .gap(4.0);
        row.container(channel_header_key(ch), header_desc, |hdr| {
            hdr.text(
                channel_header_key(ch).wrapping_add(1),
                channel_label(ch),
                TextStyle::sized(11.5),
            );
            if !layout.collapsed && !compact {
                hdr.badge(
                    channel_header_key(ch).wrapping_add(2),
                    BadgeDesc::label(format_lane_summary(node_count, selected_count)),
                );
            }
            let collapse_lbl = if layout.collapsed {
                COPY_BTN_EXPAND
            } else {
                COPY_BTN_COLLAPSE
            };
            hdr.button_action(
                channel_collapse_key(ch),
                ButtonDesc::new(Rect::ZERO, collapse_lbl)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_ACC_LANE_COLLAPSE),
                PianoRollLanesAction::ToggleChannelCollapsed(ch),
            );
            if !layout.collapsed {
                hdr.button_action(
                    channel_height_dec_key(ch),
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_HEIGHT_DEC)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_ACC_LANE_HEIGHT_DEC),
                    PianoRollLanesAction::AdjustChannelHeight(ch, -LANE_HEIGHT_STEP_PX),
                );
                hdr.button_action(
                    channel_height_inc_key(ch),
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_HEIGHT_INC)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_ACC_LANE_HEIGHT_INC),
                    PianoRollLanesAction::AdjustChannelHeight(ch, LANE_HEIGHT_STEP_PX),
                );
            }
        });

        if layout.collapsed {
            return;
        }

        let cmds = if ch == ExprLaneChannel::Velocity {
            let stems =
                collect_velocity_stems(props.clip, props.selected_notes, state.velocity_ramp);
            build_velocity_ramp_draw_commands(
                &stems,
                state.velocity_ramp,
                state.marquee,
                props.view_state,
                props.playhead_tick,
                clip_start,
                props.time_sig_numerator,
                layout.canvas_width_px,
                layout.height_px,
                is_dark,
            )
        } else {
            let sel_set = state.selected_points_for(ch);
            let pts = collect_cc_curve_points(
                props.project,
                props.track_id,
                props.clip,
                ch,
                &sel_set,
                state.tension_drag,
            );
            build_cc_curve_draw_commands(
                ch,
                &pts,
                state.marquee,
                state.tension_drag,
                state.pitch_bend_range_semitones,
                props.view_state,
                props.playhead_tick,
                clip_start,
                props.time_sig_numerator,
                layout.canvas_width_px,
                layout.height_px,
                is_dark,
            )
        };

        let canvas_key = channel_canvas_key(ch);
        row.canvas_draw_list(
            canvas_key,
            Some(Vec2::new(layout.canvas_width_px, layout.height_px)),
            cmds,
        );
        row.declare_semantic(
            canvas_key,
            Role::Canvas,
            format_channel_accessible_name(COPY_ACC_LANE_CANVAS_PREFIX, ch),
        );
    });
}
