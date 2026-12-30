use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::mpe_expression::{MpeZoneConfig, VelocityRampCurve};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::mpe_expression::canvas::build_mpe_expression_canvas_commands;
use crate::views::mpe_expression::copy::{
    COPY_ACC_CANVAS, COPY_ACC_INSPECTOR, COPY_ACC_SHAPING_BAR, COPY_ACC_TOOLBAR,
    COPY_ACC_WORKBENCH_ROOT, COPY_BTN_APPLY_BRUSH, COPY_BTN_APPLY_COMPRESS,
    COPY_BTN_APPLY_CRESCENDO, COPY_BTN_APPLY_DECRESCENDO, COPY_BTN_APPLY_EXPAND,
    COPY_BTN_APPLY_RANDOMIZE, COPY_BTN_INLINE_PITCH_OFF, COPY_BTN_INLINE_PITCH_ON, COPY_BTN_REDO,
    COPY_BTN_UNDO, COPY_BTN_ZONE_SINGLE, COPY_BTN_ZONE_SPLIT, COPY_LANE_PITCH_BEND,
    COPY_LANE_PRESSURE, COPY_LANE_SLIDE, COPY_LANE_VELOCITY, COPY_RAMP_EXPONENTIAL,
    COPY_RAMP_LINEAR, COPY_RAMP_S_CURVE, COPY_SECTION_INSPECTOR, COPY_SECTION_NOTES,
    COPY_SECTION_SHAPING, COPY_SECTION_TOOLS, COPY_SECTION_ZONE, COPY_TOOL_PITCH_CURVE,
    COPY_TOOL_PRESSURE_CURVE, COPY_TOOL_SLIDE_CURVE, COPY_TOOL_VELOCITY_BRUSH,
    COPY_TOOL_VELOCITY_DYNAMICS, COPY_TOOL_VELOCITY_RAMP, COPY_WORKBENCH_SUBTITLE,
    COPY_WORKBENCH_TITLE, format_chance_badge, format_dynamics_badge, format_history_badge,
    format_note_channel_badge, format_pitch_bend_badge, format_pressure_badge,
    format_release_velocity_badge, format_slide_badge, format_velocity_range_badge,
    format_zone_badge,
};
use crate::views::mpe_expression::state::MpeWorkbenchState;
use crate::views::mpe_expression::types::{
    KEY_MPE_BRUSH_APPLY_BTN, KEY_MPE_CANVAS, KEY_MPE_COMPRESS_BTN, KEY_MPE_CRESCENDO_BTN,
    KEY_MPE_DECRESCENDO_BTN, KEY_MPE_EXPAND_BTN, KEY_MPE_HEADER, KEY_MPE_INLINE_TOGGLE_BTN,
    KEY_MPE_INSPECTOR, KEY_MPE_NOTE_BTN_BASE, KEY_MPE_RAMP_BTN_BASE, KEY_MPE_RANDOMIZE_BTN,
    KEY_MPE_REDO_BTN, KEY_MPE_ROOT, KEY_MPE_SHAPING_BAR, KEY_MPE_TOOL_BTN_BASE, KEY_MPE_TOOLBAR,
    KEY_MPE_UNDO_BTN, KEY_MPE_ZONE_SINGLE_BTN, KEY_MPE_ZONE_SPLIT_BTN, MpeViewportMetrics,
    MpeWorkbenchAction, MpeWorkbenchTool, indexed_mpe_expr_key, mpe_expr_key,
};

pub fn tool_label(tool: MpeWorkbenchTool) -> &'static str {
    match tool {
        MpeWorkbenchTool::PitchCurve => COPY_TOOL_PITCH_CURVE,
        MpeWorkbenchTool::SlideCurve => COPY_TOOL_SLIDE_CURVE,
        MpeWorkbenchTool::PressureCurve => COPY_TOOL_PRESSURE_CURVE,
        MpeWorkbenchTool::VelocityBrush => COPY_TOOL_VELOCITY_BRUSH,
        MpeWorkbenchTool::VelocityRamp => COPY_TOOL_VELOCITY_RAMP,
        MpeWorkbenchTool::VelocityDynamics => COPY_TOOL_VELOCITY_DYNAMICS,
    }
}

fn build_header(state: &MpeWorkbenchState, panel: &mut ViewBuilder<'_>) {
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(8.0);
    panel.container(KEY_MPE_HEADER, header_desc, |row| {
        row.text(
            mpe_expr_key("daw_mpe_expr_title"),
            COPY_WORKBENCH_TITLE,
            TextStyle::sized(15.0),
        );
        row.text(
            mpe_expr_key("daw_mpe_expr_subtitle"),
            COPY_WORKBENCH_SUBTITLE,
            TextStyle::sized(11.0),
        );
        row.badge(
            mpe_expr_key("daw_mpe_expr_status_badge"),
            BadgeDesc::label(state.status_message.clone()),
        );
        row.badge(
            mpe_expr_key("daw_mpe_expr_history_badge"),
            BadgeDesc::label(format_history_badge(
                state.history.undo_len(),
                state.history.redo_len(),
            )),
        );
        let undo_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_UNDO)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_UNDO);
        row.button_action(KEY_MPE_UNDO_BTN, undo_btn, MpeWorkbenchAction::Undo);
        row.declare_semantic(KEY_MPE_UNDO_BTN, Role::Button, COPY_BTN_UNDO);

        let redo_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_REDO)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_REDO);
        row.button_action(KEY_MPE_REDO_BTN, redo_btn, MpeWorkbenchAction::Redo);
        row.declare_semantic(KEY_MPE_REDO_BTN, Role::Button, COPY_BTN_REDO);
    });
}

fn build_toolbar_and_shaping(state: &MpeWorkbenchState, panel: &mut ViewBuilder<'_>) {
    let toolbar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
        .gap(6.0);
    panel.container(KEY_MPE_TOOLBAR, toolbar_desc, |row| {
        row.text(
            mpe_expr_key("daw_mpe_expr_tools_heading"),
            COPY_SECTION_TOOLS,
            TextStyle::sized(11.0),
        );
        for (idx, tool) in MpeWorkbenchTool::ALL.into_iter().enumerate() {
            let label = tool_label(tool);
            let key = indexed_mpe_expr_key(KEY_MPE_TOOL_BTN_BASE, idx);
            let btn = ButtonDesc::new(Rect::ZERO, label)
                .with_variant(if state.active_tool == tool {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(label);
            row.button_action(key, btn, MpeWorkbenchAction::SelectTool(tool));
            row.declare_semantic(key, Role::Button, label);
        }

        let inline_label = if state.show_inline_pitch_overlay {
            COPY_BTN_INLINE_PITCH_ON
        } else {
            COPY_BTN_INLINE_PITCH_OFF
        };
        let inline_btn = ButtonDesc::new(Rect::ZERO, inline_label)
            .with_variant(if state.show_inline_pitch_overlay {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(inline_label);
        row.button_action(
            KEY_MPE_INLINE_TOGGLE_BTN,
            inline_btn,
            MpeWorkbenchAction::ToggleInlinePitchOverlay,
        );
        row.declare_semantic(KEY_MPE_INLINE_TOGGLE_BTN, Role::Button, inline_label);
    });
    panel.declare_semantic(KEY_MPE_TOOLBAR, Role::Group, COPY_ACC_TOOLBAR);

    let shaping_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
        .gap(6.0);
    panel.container(KEY_MPE_SHAPING_BAR, shaping_desc, |row| {
        row.text(
            mpe_expr_key("daw_mpe_expr_shaping_heading"),
            COPY_SECTION_SHAPING,
            TextStyle::sized(11.0),
        );

        let ramp_choices = [
            (COPY_RAMP_LINEAR, VelocityRampCurve::Linear),
            (
                COPY_RAMP_EXPONENTIAL,
                VelocityRampCurve::Exponential { exponent: 1.6 },
            ),
            (COPY_RAMP_S_CURVE, VelocityRampCurve::SCurve),
        ];
        for (idx, (label, curve)) in ramp_choices.into_iter().enumerate() {
            let key = indexed_mpe_expr_key(KEY_MPE_RAMP_BTN_BASE, idx);
            let is_active = state.ramp_curve == curve;
            let btn = ButtonDesc::new(Rect::ZERO, label)
                .with_variant(if is_active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(label);
            row.button_action(key, btn, MpeWorkbenchAction::SetRampCurve(curve));
            row.declare_semantic(key, Role::Button, label);
        }

        let actions = [
            (
                KEY_MPE_CRESCENDO_BTN,
                COPY_BTN_APPLY_CRESCENDO,
                MpeWorkbenchAction::ApplyCrescendoRamp,
            ),
            (
                KEY_MPE_DECRESCENDO_BTN,
                COPY_BTN_APPLY_DECRESCENDO,
                MpeWorkbenchAction::ApplyDecrescendoRamp,
            ),
            (
                KEY_MPE_BRUSH_APPLY_BTN,
                COPY_BTN_APPLY_BRUSH,
                MpeWorkbenchAction::ApplyPreviewBrushStroke,
            ),
            (
                KEY_MPE_COMPRESS_BTN,
                COPY_BTN_APPLY_COMPRESS,
                MpeWorkbenchAction::ApplyVelocityCompression,
            ),
            (
                KEY_MPE_EXPAND_BTN,
                COPY_BTN_APPLY_EXPAND,
                MpeWorkbenchAction::ApplyVelocityExpansion,
            ),
            (
                KEY_MPE_RANDOMIZE_BTN,
                COPY_BTN_APPLY_RANDOMIZE,
                MpeWorkbenchAction::ApplyVelocityRandomize,
            ),
        ];
        for (key, label, action) in actions {
            let btn = ButtonDesc::new(Rect::ZERO, label)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(label);
            row.button_action(key, btn, action);
            row.declare_semantic(key, Role::Button, label);
        }
    });
    panel.declare_semantic(KEY_MPE_SHAPING_BAR, Role::Group, COPY_ACC_SHAPING_BAR);
}

fn build_inspector(
    state: &MpeWorkbenchState,
    metrics: MpeViewportMetrics,
    row: &mut ViewBuilder<'_>,
) {
    let inspector_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.inspector_width_px))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(8.0, 8.0, 8.0, 8.0))
        .gap(6.0);

    row.container(KEY_MPE_INSPECTOR, inspector_desc, |sidebar| {
        sidebar.text(
            mpe_expr_key("daw_mpe_expr_inspector_title"),
            COPY_SECTION_INSPECTOR,
            TextStyle::sized(13.0),
        );

        let lane_legend = format!(
            "{COPY_LANE_PITCH_BEND} · {COPY_LANE_SLIDE} · {COPY_LANE_PRESSURE} · {COPY_LANE_VELOCITY}"
        );
        sidebar.text(
            mpe_expr_key("daw_mpe_expr_lane_legend"),
            lane_legend,
            TextStyle::sized(10.0),
        );

        if let Some(note_id) = state.selected_note_id {
            let eval = state.store.evaluate_note(note_id, 0.45);
            sidebar.badge(
                mpe_expr_key("daw_mpe_expr_pb_badge"),
                BadgeDesc::label(format_pitch_bend_badge(eval.pitch_bend_semitones)),
            );
            sidebar.badge(
                mpe_expr_key("daw_mpe_expr_slide_badge"),
                BadgeDesc::label(format_slide_badge(eval.slide)),
            );
            sidebar.badge(
                mpe_expr_key("daw_mpe_expr_pressure_badge"),
                BadgeDesc::label(format_pressure_badge(eval.pressure)),
            );
            if let Some(expr) = state.store.get(note_id) {
                sidebar.badge(
                    mpe_expr_key("daw_mpe_expr_relvel_badge"),
                    BadgeDesc::label(format_release_velocity_badge(expr.release_velocity)),
                );
                sidebar.badge(
                    mpe_expr_key("daw_mpe_expr_chance_badge"),
                    BadgeDesc::label(format_chance_badge(expr.chance_percent)),
                );
                sidebar.badge(
                    mpe_expr_key("daw_mpe_expr_velrange_badge"),
                    BadgeDesc::label(format_velocity_range_badge(expr.velocity_range)),
                );
            }
        }

        sidebar.badge(
            mpe_expr_key("daw_mpe_expr_dyn_badge"),
            BadgeDesc::label(format_dynamics_badge(
                state.dynamics_spec.ratio,
                state.dynamics_spec.min_clamp,
                state.dynamics_spec.max_clamp,
            )),
        );

        sidebar.text(
            mpe_expr_key("daw_mpe_expr_zone_heading"),
            COPY_SECTION_ZONE,
            TextStyle::sized(12.0),
        );
        let zcfg = state.allocator.config();
        sidebar.badge(
            mpe_expr_key("daw_mpe_expr_zone_badge"),
            BadgeDesc::label(format_zone_badge(
                zcfg.lower_member_channels,
                zcfg.upper_member_channels,
                zcfg.pitch_bend_range_semitones,
            )),
        );

        let zone_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        sidebar.container(mpe_expr_key("daw_mpe_expr_zone_row"), zone_row_desc, |zrow| {
            let single_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_ZONE_SINGLE)
                .with_variant(if zcfg.upper_member_channels == 0 {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_BTN_ZONE_SINGLE);
            zrow.button_action(
                KEY_MPE_ZONE_SINGLE_BTN,
                single_btn,
                MpeWorkbenchAction::SetZoneConfig(MpeZoneConfig::default()),
            );
            zrow.declare_semantic(KEY_MPE_ZONE_SINGLE_BTN, Role::Button, COPY_BTN_ZONE_SINGLE);

            let split_cfg = MpeZoneConfig {
                lower_member_channels: 7,
                upper_member_channels: 7,
                pitch_bend_range_semitones: 48,
            };
            let split_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_ZONE_SPLIT)
                .with_variant(if zcfg.upper_member_channels > 0 {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_BTN_ZONE_SPLIT);
            zrow.button_action(
                KEY_MPE_ZONE_SPLIT_BTN,
                split_btn,
                MpeWorkbenchAction::SetZoneConfig(split_cfg),
            );
            zrow.declare_semantic(KEY_MPE_ZONE_SPLIT_BTN, Role::Button, COPY_BTN_ZONE_SPLIT);
        });

        sidebar.text(
            mpe_expr_key("daw_mpe_expr_notes_heading"),
            COPY_SECTION_NOTES,
            TextStyle::sized(12.0),
        );
        let max_rows = if metrics.compact { 5 } else { 7 };
        for (idx, (&note_id, note)) in state.clip.notes.iter().take(max_rows).enumerate() {
            let is_selected = state.selected_note_id == Some(note_id);
            let ch = state.allocator.channel_for(note_id);
            let label = format_note_channel_badge(
                idx + 1,
                note.pitch.get(),
                note.velocity.get(),
                ch,
            );
            let key = indexed_mpe_expr_key(KEY_MPE_NOTE_BTN_BASE, idx);
            let btn = ButtonDesc::new(Rect::ZERO, label.clone())
                .with_variant(if is_selected {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(label.clone());
            sidebar.button_action(key, btn, MpeWorkbenchAction::SelectNote(note_id));
            sidebar.declare_semantic(key, Role::Button, label);
        }
    });
    row.declare_semantic(KEY_MPE_INSPECTOR, Role::Group, COPY_ACC_INSPECTOR);
}

pub fn build_mpe_expression_workbench(
    state: &MpeWorkbenchState,
    metrics: MpeViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_px))
        .height(Dim::px(metrics.height_px))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    view.container(KEY_MPE_ROOT, root_desc, |panel| {
        build_header(state, panel);
        build_toolbar_and_shaping(state, panel);

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(8.0);
        panel.container(mpe_expr_key("daw_mpe_expr_body_row"), body_desc, |row| {
            let cmds = build_mpe_expression_canvas_commands(
                state,
                metrics.canvas_size.x,
                metrics.canvas_size.y,
            );
            row.canvas_draw_list(KEY_MPE_CANVAS, Some(metrics.canvas_size), cmds);
            row.declare_semantic(KEY_MPE_CANVAS, Role::Canvas, COPY_ACC_CANVAS);

            build_inspector(state, metrics, row);
        });
    });
    view.declare_semantic(KEY_MPE_ROOT, Role::Group, COPY_ACC_WORKBENCH_ROOT);
}
