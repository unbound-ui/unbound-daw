use unbound_app::ViewBuilder;
use unbound_app::prelude::{OverlayEntry, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::audio_widgets::copy::{COPY_VALUE_BUBBLE_FINE_BADGE, format_value_delta};
use crate::views::audio_widgets::fader::FaderState;
use crate::views::audio_widgets::inline_edit::ParamUnit;
use crate::views::audio_widgets::knob::KnobState;

pub const VALUE_BUBBLE_WIDTH_PX: f32 = 176.0;
pub const VALUE_BUBBLE_HEIGHT_PX: f32 = 42.0;
pub const VALUE_BUBBLE_FINE_WIDTH_PX: f32 = 224.0;
pub const VALUE_BUBBLE_OFFSET_Y_PX: f32 = 6.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueBubbleModel {
    pub widget_id: u64,
    pub param_name: String,
    pub value_text: String,
    pub delta_text: String,
    pub fine_mode: bool,
    pub visible: bool,
}

impl ValueBubbleModel {
    pub fn from_knob(state: &KnobState) -> Self {
        let baseline = if state.interaction.dragging {
            state.interaction.drag_start_value
        } else {
            state.spec.default_value
        };
        let delta = state.value - baseline;
        Self {
            widget_id: state.spec.id,
            param_name: state.spec.label.clone(),
            value_text: format_tabular_slot(&state.formatted_value()),
            delta_text: format_value_delta(delta, state.spec.unit, state.spec.max_value),
            fine_mode: state.interaction.fine_mode,
            visible: state.interaction.hovered || state.interaction.dragging,
        }
    }

    pub fn from_fader(state: &FaderState) -> Self {
        let baseline = if state.dragging {
            state.drag_start_db
        } else {
            state.spec.default_db
        };
        let delta = state.gain_db - baseline;
        Self {
            widget_id: state.spec.id,
            param_name: state.spec.label.clone(),
            value_text: format_tabular_slot(&state.formatted_db()),
            delta_text: format_value_delta(delta, ParamUnit::Decibel, state.spec.curve.max_db()),
            fine_mode: state.fine_mode,
            visible: state.hovered || state.dragging,
        }
    }

    pub fn bubble_size(&self) -> Vec2 {
        let width = if self.fine_mode {
            VALUE_BUBBLE_FINE_WIDTH_PX
        } else {
            VALUE_BUBBLE_WIDTH_PX
        };
        Vec2::new(width, VALUE_BUBBLE_HEIGHT_PX)
    }

    pub fn accessible_summary(&self) -> String {
        if self.fine_mode {
            format!(
                "{}：{}（{}，{}）",
                self.param_name,
                self.value_text.trim(),
                self.delta_text,
                COPY_VALUE_BUBBLE_FINE_BADGE
            )
        } else {
            format!(
                "{}：{}（{}）",
                self.param_name,
                self.value_text.trim(),
                self.delta_text
            )
        }
    }
}

pub fn format_tabular_slot(value: &str) -> String {
    format!("{value:>9}")
}

pub fn compute_value_bubble_bounds(anchor_rect: Rect, viewport: Rect, size: Vec2) -> Rect {
    let vp_w = viewport.size.x.max(size.x + 8.0);
    let vp_h = viewport.size.y.max(size.y + 8.0);
    let raw_x = anchor_rect.origin.x + (anchor_rect.size.x - size.x) * 0.5;
    let clamped_x = raw_x.clamp(4.0, (vp_w - size.x - 4.0).max(4.0));
    let above_y = anchor_rect.origin.y - size.y - VALUE_BUBBLE_OFFSET_Y_PX;
    let y = if above_y >= 4.0 {
        above_y
    } else {
        (anchor_rect.origin.y + anchor_rect.size.y + VALUE_BUBBLE_OFFSET_Y_PX)
            .min((vp_h - size.y - 4.0).max(4.0))
    };
    Rect::new(clamped_x, y, size.x, size.y)
}

pub fn build_value_bubble_draw_commands(
    bubble: &ValueBubbleModel,
    dark: bool,
    size: Vec2,
) -> Vec<Draw2dCommand> {
    let w = size.x.max(VALUE_BUBBLE_WIDTH_PX);
    let h = size.y.max(VALUE_BUBBLE_HEIGHT_PX);

    let bg = if dark {
        Draw2dColor::Rgba([18, 22, 30, 242])
    } else {
        Draw2dColor::Rgba([250, 252, 255, 246])
    };
    let border = if bubble.fine_mode {
        Draw2dColor::Rgba([245, 178, 56, 255])
    } else if dark {
        Draw2dColor::Rgba([76, 94, 122, 255])
    } else {
        Draw2dColor::Rgba([164, 176, 196, 255])
    };
    let title_color = if dark {
        Draw2dColor::Rgba([172, 184, 204, 255])
    } else {
        Draw2dColor::Rgba([74, 84, 102, 255])
    };
    let value_color = if dark {
        Draw2dColor::Rgba([242, 248, 255, 255])
    } else {
        Draw2dColor::Rgba([18, 24, 36, 255])
    };
    let delta_color = if dark {
        Draw2dColor::Rgba([112, 196, 255, 255])
    } else {
        Draw2dColor::Rgba([20, 108, 198, 255])
    };

    let mut cmds = Vec::with_capacity(8);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.25,
        opacity: 1.0,
    });

    let pill_w = if bubble.fine_mode { 62.0 } else { 0.0 };
    let title_w = (w - pill_w - 16.0).max(60.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(8.0, 4.0, title_w, 14.0),
        bubble.param_name.clone(),
        10.0,
        title_color,
    ));

    if bubble.fine_mode {
        let pill_x = w - pill_w - 6.0;
        let pill_rect = Rect::new(pill_x, 4.0, pill_w, 15.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill_rect,
            radii: [7.5; 4],
            fill: Draw2dColor::Rgba([245, 178, 56, 48]),
            stroke: Draw2dColor::Rgba([245, 178, 56, 220]),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(pill_x + 4.0, 5.0, pill_w - 8.0, 13.0),
            COPY_VALUE_BUBBLE_FINE_BADGE,
            9.0,
            if dark {
                Draw2dColor::Rgba([255, 212, 118, 255])
            } else {
                Draw2dColor::Rgba([148, 92, 8, 255])
            },
        ));
    }

    let value_w = (w * 0.48).max(74.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(8.0, 21.0, value_w, 16.0),
        bubble.value_text.clone(),
        11.5,
        value_color,
    ));

    let delta_x = 8.0 + value_w + 4.0;
    let delta_w = (w - delta_x - 6.0).max(48.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(delta_x, 22.0, delta_w, 14.0),
        bubble.delta_text.clone(),
        10.0,
        delta_color,
    ));

    cmds
}

pub fn build_value_bubble_overlay(
    bubble: &ValueBubbleModel,
    anchor_rect: Rect,
    viewport: Rect,
    dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    if !bubble.visible {
        return;
    }
    let size = bubble.bubble_size();
    let bounds = compute_value_bubble_bounds(anchor_rect, viewport, size);
    let overlay_key = bubble.widget_id ^ 0x5642_5542_0001;
    let canvas_key = bubble.widget_id ^ 0x5642_5542_0002;
    let entry = OverlayEntry::tooltip(overlay_key, bubble.widget_id, bounds);
    let cmds = build_value_bubble_draw_commands(bubble, dark, size);
    let acc = bubble.accessible_summary();
    view.overlay_layer(overlay_key, entry, |ov| {
        ov.canvas_draw_list(canvas_key, Some(size), cmds);
        ov.declare_semantic(canvas_key, Role::Status, acc);
    });
}
