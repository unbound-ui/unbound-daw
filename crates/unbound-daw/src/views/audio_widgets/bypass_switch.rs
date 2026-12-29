use std::f32::consts::PI;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand, GradientDirection};

use crate::views::audio_widgets::AudioWidgetAction;
use crate::views::audio_widgets::copy::{
    COPY_BYPASS_ACTIVE, COPY_BYPASS_BYPASSED, format_bypass_accessible_name,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BypassSwitchSpec {
    pub id: u64,
    pub label: String,
    pub default_active: bool,
    pub compact: bool,
}

impl BypassSwitchSpec {
    pub fn new(id: u64, label: impl Into<String>, default_active: bool, compact: bool) -> Self {
        Self {
            id,
            label: label.into(),
            default_active,
            compact,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BypassSwitchState {
    pub spec: BypassSwitchSpec,
    pub active: bool,
    pub hovered: bool,
    pub focused: bool,
    pub revision: u64,
}

impl BypassSwitchState {
    pub fn new(spec: BypassSwitchSpec, initial_active: bool) -> Self {
        Self {
            spec,
            active: initial_active,
            hovered: false,
            focused: false,
            revision: 0,
        }
    }

    pub fn toggle(&mut self) -> bool {
        self.active = !self.active;
        self.revision = self.revision.saturating_add(1);
        self.active
    }

    pub fn set_active(&mut self, active: bool) -> bool {
        if self.active == active {
            return false;
        }
        self.active = active;
        self.revision = self.revision.saturating_add(1);
        true
    }

    pub fn reset_to_default(&mut self) -> bool {
        self.set_active(self.spec.default_active)
    }

    pub fn set_hovered(&mut self, hovered: bool) {
        self.hovered = hovered;
    }

    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    pub fn status_text(&self) -> &'static str {
        if self.active {
            COPY_BYPASS_ACTIVE
        } else {
            COPY_BYPASS_BYPASSED
        }
    }

    pub fn accessible_name(&self) -> String {
        format_bypass_accessible_name(&self.spec.label, self.active)
    }
}

pub fn build_bypass_switch_draw_commands(
    state: &BypassSwitchState,
    dark: bool,
    canvas_size: Vec2,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(36.0);
    let h = canvas_size.y.max(28.0);
    let center = Vec2::new(w * 0.5, h * 0.5);
    let icon_r = (w.min(h) * 0.28).clamp(5.5, 11.0);

    let (grad_start, grad_end) = if state.active {
        if dark {
            ([38, 136, 214, 255], [20, 84, 152, 255])
        } else {
            ([54, 158, 240, 255], [28, 114, 198, 255])
        }
    } else if dark {
        ([44, 48, 58, 255], [28, 32, 40, 255])
    } else {
        ([232, 236, 244, 255], [208, 214, 224, 255])
    };

    let border_color = if state.active {
        Draw2dColor::Rgba([116, 214, 255, 255])
    } else if state.hovered {
        if dark {
            Draw2dColor::Rgba([128, 142, 168, 255])
        } else {
            Draw2dColor::Rgba([102, 116, 140, 255])
        }
    } else if dark {
        Draw2dColor::Rgba([68, 76, 92, 255])
    } else {
        Draw2dColor::Rgba([168, 178, 194, 255])
    };

    let icon_color = if state.active {
        Draw2dColor::Rgba([244, 252, 255, 255])
    } else if dark {
        Draw2dColor::Rgba([128, 138, 156, 255])
    } else {
        Draw2dColor::Rgba([92, 102, 120, 255])
    };

    let mut cmds = Vec::with_capacity(10);

    if state.focused {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(0.5, 0.5, w - 1.0, h - 1.0),
            radii: [7.0; 4],
            fill: Draw2dColor::Rgba([0, 0, 0, 0]),
            stroke: Draw2dColor::Rgba([255, 196, 72, 255]),
            stroke_width: 2.0,
            opacity: 1.0,
        });
    }

    let body_rect = Rect::new(3.0, 3.0, w - 6.0, h - 6.0);
    cmds.push(Draw2dCommand::GradientRect {
        rect: body_rect,
        direction: GradientDirection::Vertical,
        start_rgba: grad_start,
        end_rgba: grad_end,
        exponent: 1.0,
        radii: [5.0; 4],
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: body_rect,
        radii: [5.0; 4],
        fill: Draw2dColor::Rgba([0, 0, 0, 0]),
        stroke: border_color,
        stroke_width: if state.hovered || state.active {
            1.5
        } else {
            1.0
        },
        opacity: 1.0,
    });

    if state.active {
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: icon_r + 4.0,
            fill: Draw2dColor::Rgba([96, 206, 255, 58]),
            stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
            stroke_width: 0.0,
            opacity: 0.9,
        });
    }

    let segments = 16usize;
    let start_rad = (-52.0_f32) * (PI / 180.0);
    let end_rad = (232.0_f32) * (PI / 180.0);
    let mut arc_pts = Vec::with_capacity(segments + 1);
    for idx in 0..=segments {
        let t = idx as f32 / segments as f32;
        let angle = start_rad + (end_rad - start_rad) * t;
        arc_pts.push(Vec2::new(
            center.x + icon_r * angle.cos(),
            center.y + icon_r * angle.sin(),
        ));
    }
    cmds.push(Draw2dCommand::Polyline {
        points: arc_pts,
        color: icon_color,
        width: 2.0,
        closed: false,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center.x, center.y - icon_r - 2.0),
        end: Vec2::new(center.x, center.y - 1.5),
        color: icon_color,
        width: 2.2,
        opacity: 1.0,
    });

    cmds
}

pub fn build_bypass_switch_widget(
    state: &BypassSwitchState,
    dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let widget_id = state.spec.id;
    let canvas_size = if state.spec.compact {
        Vec2::new(40.0, 30.0)
    } else {
        Vec2::new(56.0, 36.0)
    };
    let acc_name = state.accessible_name();

    let col_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(if state.spec.compact { 88.0 } else { 116.0 }))
        .gap(4.0);
    view.container(widget_id, col_desc, |col| {
        col.text(
            widget_id ^ 0x4259_5053_0001,
            state.spec.label.clone(),
            TextStyle::sized(11.5),
        );

        let cmds = build_bypass_switch_draw_commands(state, dark, canvas_size);
        let canvas_key = widget_id ^ 0x4259_5053_0002;
        col.canvas_draw_list(canvas_key, Some(canvas_size), cmds);
        col.declare_semantic(canvas_key, Role::Switch, acc_name.clone());

        let toggle_btn = ButtonDesc::new(Rect::ZERO, state.status_text())
            .with_variant(if state.active {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(acc_name);
        col.button_action(
            widget_id ^ 0x4259_5053_0003,
            toggle_btn,
            AudioWidgetAction::ToggleBypass { widget_id },
        );
    });
}
