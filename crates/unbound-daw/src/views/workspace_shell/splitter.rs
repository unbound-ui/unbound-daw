use unbound_app::ViewBuilder;
use unbound_app::prelude::Role;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::workspace_shell::copy::splitter_accessible_label;
use crate::views::workspace_shell::types::{SplitterAxis, SplitterId, SplitterVisualState};

pub fn build_splitter_draw_commands(
    axis: SplitterAxis,
    width_px: f32,
    height_px: f32,
    visual_state: SplitterVisualState,
    dark: bool,
) -> Vec<Draw2dCommand> {
    let w = width_px.max(4.0);
    let h = height_px.max(4.0);

    let bg_fill = match visual_state {
        SplitterVisualState::Idle => Draw2dColor::Token(Token::SURFACE),
        SplitterVisualState::Hovered => {
            if dark {
                Draw2dColor::Rgba([46, 56, 76, 255])
            } else {
                Draw2dColor::Rgba([220, 228, 242, 255])
            }
        }
        SplitterVisualState::Dragging => Draw2dColor::Token(Token::ACCENT_SOFT),
    };

    let line_color = match visual_state {
        SplitterVisualState::Idle => Draw2dColor::Token(Token::DIVIDER),
        SplitterVisualState::Hovered => Draw2dColor::Token(Token::OUTLINE_STRONG),
        SplitterVisualState::Dragging => Draw2dColor::Token(Token::ACCENT),
    };

    let grip_color = match visual_state {
        SplitterVisualState::Idle => Draw2dColor::Token(Token::OUTLINE),
        SplitterVisualState::Hovered => Draw2dColor::Token(Token::PRIMARY),
        SplitterVisualState::Dragging => Draw2dColor::Token(Token::ACCENT),
    };

    let mut cmds = Vec::with_capacity(4);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: bg_fill,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    match axis {
        SplitterAxis::Vertical => {
            let cx = w * 0.5;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(cx, 0.0),
                end: Vec2::new(cx, h),
                color: line_color,
                width: if visual_state == SplitterVisualState::Dragging {
                    2.0
                } else {
                    1.0
                },
                opacity: 0.9,
            });
            let grip_h = 44.0_f32.min(h * 0.35).max(16.0);
            let grip_y = (h - grip_h) * 0.5;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new((w - 3.0).max(0.5) * 0.5, grip_y, 3.0, grip_h),
                radii: [1.5; 4],
                fill: grip_color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.95,
            });
        }
        SplitterAxis::Horizontal => {
            let cy = h * 0.5;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(0.0, cy),
                end: Vec2::new(w, cy),
                color: line_color,
                width: if visual_state == SplitterVisualState::Dragging {
                    2.0
                } else {
                    1.0
                },
                opacity: 0.9,
            });
            let grip_w = 52.0_f32.min(w * 0.25).max(20.0);
            let grip_x = (w - grip_w) * 0.5;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(grip_x, (h - 3.0).max(0.5) * 0.5, grip_w, 3.0),
                radii: [1.5; 4],
                fill: grip_color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.95,
            });
        }
    }

    cmds
}

pub fn build_splitter_handle(
    splitter: SplitterId,
    rect: Rect,
    visual_state: SplitterVisualState,
    dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let cmds = build_splitter_draw_commands(
        splitter.axis(),
        rect.width(),
        rect.height(),
        visual_state,
        dark,
    );
    let key = splitter.widget_key();
    view.canvas_draw_list(key, Some(Vec2::new(rect.width(), rect.height())), cmds);
    view.declare_semantic(key, Role::Slider, splitter_accessible_label(splitter));
}
