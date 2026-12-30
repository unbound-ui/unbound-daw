use std::f32::consts::TAU;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::audio_widgets::knob::{
    KNOB_ARC_SEGMENTS, KnobState, build_knob_draw_commands, knob_norm_to_angle_rad,
    sample_knob_arc_points,
};
use crate::views::design_system::{
    CanvasSemanticPalette, RadiusScale, SpacingScale, TypographyRole, tabular_text_style,
    text_style, truncate_with_ellipsis,
};
use crate::views::macro_mod_ui::copy::{
    COPY_BADGE_MACRO_BOUND, COPY_BTN_BIND_TARGET, format_modulated_knob_accessible_name,
};
use crate::views::macro_mod_ui::types::{KnobModulationOverlay, MacroModAction, MacroModPalette};
use crate::views::studio_theme::preset::StudioThemeId;

pub const MOD_RING_RADIAL_OFFSET_PX: f32 = 3.0;
pub const MOD_RING_STROKE_WIDTH_PX: f32 = 2.0;

pub fn build_modulated_knob_draw_commands(
    state: &KnobState,
    overlay: &KnobModulationOverlay,
    theme_id: StudioThemeId,
    canvas_size: Vec2,
) -> Vec<Draw2dCommand> {
    let palette = MacroModPalette::for_theme(theme_id);
    let mut cmds = build_knob_draw_commands(state, theme_id.is_dark(), canvas_size);

    let sanitized = overlay.sanitized();
    let w = canvas_size.x.max(40.0);
    let h = canvas_size.y.max(40.0);
    let center = Vec2::new(w * 0.5, h * 0.5);
    let outer_radius = (w.min(h) * 0.5 - 5.0).max(14.0);
    let mod_ring_radius = outer_radius + MOD_RING_RADIAL_OFFSET_PX;

    if sanitized.mapping_target_highlight {
        let pulse = 0.5 + 0.5 * (sanitized.pulse_phase * TAU).sin();
        let pulse_opacity = 0.45 + 0.45 * pulse;
        let pulse_radius = (mod_ring_radius + RadiusScale::Micro.px() + 2.0 * pulse).round();
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: pulse_radius,
            fill: CanvasSemanticPalette::transparent(),
            stroke: MacroModPalette::to_draw2d(palette.mapping_pulse_ring),
            stroke_width: 2.0,
            opacity: pulse_opacity,
        });
    }

    if sanitized.active {
        let span = (sanitized.range_max_norm - sanitized.range_min_norm).abs();
        if span > 1e-4 {
            let arc_color = if sanitized.inverted_range {
                MacroModPalette::to_draw2d(palette.mod_arc_inverted)
            } else {
                MacroModPalette::to_draw2d(palette.mod_arc_positive)
            };
            let segments = ((span * KNOB_ARC_SEGMENTS as f64).ceil() as usize).max(4);
            let pts = sample_knob_arc_points(
                center,
                mod_ring_radius,
                sanitized.range_min_norm,
                sanitized.range_max_norm,
                segments,
            );
            cmds.push(Draw2dCommand::Polyline {
                points: pts,
                color: arc_color,
                width: MOD_RING_STROKE_WIDTH_PX,
                closed: false,
                opacity: 0.92,
            });
        }

        let live_angle = knob_norm_to_angle_rad(sanitized.live_norm);
        let live_pt = Vec2::new(
            center.x + mod_ring_radius * live_angle.cos(),
            center.y + mod_ring_radius * live_angle.sin(),
        );
        cmds.push(Draw2dCommand::Circle {
            center: live_pt,
            radius: RadiusScale::Control.px(),
            fill: MacroModPalette::to_draw2d(palette.mod_live_glow),
            stroke: CanvasSemanticPalette::transparent(),
            stroke_width: 0.0,
            opacity: 0.45,
        });
        cmds.push(Draw2dCommand::Circle {
            center: live_pt,
            radius: 3.0,
            fill: MacroModPalette::to_draw2d(palette.mod_live_dot),
            stroke: MacroModPalette::to_draw2d(palette.mod_arc_positive),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    if sanitized.macro_bound {
        let badge_pos = Vec2::new(
            center.x + outer_radius * 0.72,
            center.y - outer_radius * 0.72,
        );
        cmds.push(Draw2dCommand::Circle {
            center: badge_pos,
            radius: 3.0,
            fill: MacroModPalette::to_draw2d(palette.macro_bound_badge),
            stroke: CanvasSemanticPalette::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds
}

pub fn build_modulated_knob_widget(
    state: &KnobState,
    overlay: &KnobModulationOverlay,
    theme_id: StudioThemeId,
    container_width_px: f32,
    action_on_click: Option<MacroModAction>,
    view: &mut ViewBuilder<'_>,
) {
    let widget_id = state.spec.id;
    let canvas_dim = state.spec.diameter_px + 20.0;
    let width = container_width_px.max(canvas_dim + 12.0);
    let value_text = state.formatted_value();
    let sanitized = overlay.sanitized();
    let acc_name = format_modulated_knob_accessible_name(
        &state.spec.label,
        &value_text,
        sanitized.live_norm,
        sanitized.active,
        sanitized.mapping_target_highlight,
    );

    let col_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width))
        .gap(SpacingScale::Compact.gap_px());
    view.container(widget_id ^ 0x4D4F_444B_0001, col_desc, |col| {
        col.text(
            widget_id ^ 0x4D4F_444B_0002,
            truncate_with_ellipsis(&state.spec.label, 12),
            text_style(TypographyRole::CaptionLabel),
        );

        let canvas_size = Vec2::new(canvas_dim, canvas_dim);
        let cmds = build_modulated_knob_draw_commands(state, &sanitized, theme_id, canvas_size);
        let canvas_key = widget_id ^ 0x4D4F_444B_0003;
        col.canvas_draw_list(canvas_key, Some(canvas_size), cmds);
        col.declare_semantic(canvas_key, Role::Slider, acc_name);

        if let Some(action) = action_on_click {
            let btn_label = if sanitized.mapping_target_highlight {
                COPY_BTN_BIND_TARGET.to_string()
            } else {
                value_text.clone()
            };
            let btn_variant = if sanitized.mapping_target_highlight {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            };
            let btn = ButtonDesc::new(Rect::ZERO, btn_label)
                .with_variant(btn_variant)
                .compact()
                .with_accessible_name(format!("操作旋钮 {}", state.spec.label));
            col.button_action(widget_id ^ 0x4D4F_444B_0004, btn, action);
        } else {
            col.text(
                widget_id ^ 0x4D4F_444B_0005,
                value_text,
                tabular_text_style(TypographyRole::MicroReadout),
            );
        }

        if sanitized.macro_bound {
            col.badge(
                widget_id ^ 0x4D4F_444B_0006,
                BadgeDesc::label(COPY_BADGE_MACRO_BOUND),
            );
        }
    });
}
