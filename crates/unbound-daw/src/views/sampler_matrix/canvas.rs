use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::sampler_matrix::state::SamplerMatrixViewState;
use crate::views::sampler_matrix::types::{
    ChokeGroupId, MIDI_KEY_MAX, RoundRobinConfig, SamplerZoneEntry, VELOCITY_MAX, VELOCITY_MIN,
};
use crate::views::tracks::is_dark_theme;

pub const MATRIX_PADDING_PX: f32 = 8.0;

pub fn matrix_background_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([15, 23, 42, 255])
    } else {
        Draw2dColor::Rgba([248, 250, 252, 255])
    }
}

pub fn matrix_grid_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([51, 65, 85, 160])
    } else {
        Draw2dColor::Rgba([203, 213, 225, 190])
    }
}

pub fn round_robin_group_color(group_id: u8, is_dark: bool) -> Draw2dColor {
    match group_id % 4 {
        1 => {
            if is_dark {
                Draw2dColor::Rgba([56, 189, 248, 190])
            } else {
                Draw2dColor::Rgba([2, 132, 199, 170])
            }
        }
        2 => {
            if is_dark {
                Draw2dColor::Rgba([52, 211, 153, 190])
            } else {
                Draw2dColor::Rgba([5, 150, 105, 170])
            }
        }
        3 => {
            if is_dark {
                Draw2dColor::Rgba([167, 139, 250, 190])
            } else {
                Draw2dColor::Rgba([124, 58, 237, 170])
            }
        }
        _ => {
            if is_dark {
                Draw2dColor::Rgba([251, 191, 36, 190])
            } else {
                Draw2dColor::Rgba([217, 119, 6, 170])
            }
        }
    }
}

pub fn choke_group_color(group: ChokeGroupId, is_dark: bool) -> Draw2dColor {
    match group.0 % 4 {
        1 => {
            if is_dark {
                Draw2dColor::Rgba([244, 114, 182, 195])
            } else {
                Draw2dColor::Rgba([219, 39, 119, 175])
            }
        }
        2 => {
            if is_dark {
                Draw2dColor::Rgba([251, 146, 60, 195])
            } else {
                Draw2dColor::Rgba([234, 88, 12, 175])
            }
        }
        3 => {
            if is_dark {
                Draw2dColor::Rgba([45, 212, 191, 195])
            } else {
                Draw2dColor::Rgba([13, 148, 136, 175])
            }
        }
        _ => {
            if is_dark {
                Draw2dColor::Rgba([248, 113, 113, 195])
            } else {
                Draw2dColor::Rgba([220, 38, 38, 175])
            }
        }
    }
}

pub fn zone_fill_color(
    round_robin: Option<RoundRobinConfig>,
    choke_group: Option<ChokeGroupId>,
    is_dark: bool,
) -> Draw2dColor {
    if let Some(rr) = round_robin {
        return round_robin_group_color(rr.group_id, is_dark);
    }
    if let Some(cg) = choke_group {
        return choke_group_color(cg, is_dark);
    }
    if is_dark {
        Draw2dColor::Rgba([59, 130, 246, 165])
    } else {
        Draw2dColor::Rgba([37, 99, 235, 145])
    }
}

pub fn zone_selected_stroke_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([250, 204, 21, 255])
    } else {
        Draw2dColor::Rgba([180, 83, 9, 255])
    }
}

pub fn overlap_warning_stroke_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([248, 113, 113, 255])
    } else {
        Draw2dColor::Rgba([220, 38, 38, 255])
    }
}

pub fn compute_zone_rect(zone: &SamplerZoneEntry, canvas_size: Vec2) -> Rect {
    let plot_w = (canvas_size.x - MATRIX_PADDING_PX * 2.0).max(16.0);
    let plot_h = (canvas_size.y - MATRIX_PADDING_PX * 2.0).max(16.0);
    let key_span = f32::from(MIDI_KEY_MAX) + 1.0;
    let vel_span = f32::from(VELOCITY_MAX - VELOCITY_MIN + 1);

    let x0 = MATRIX_PADDING_PX + (f32::from(zone.key_min) / key_span) * plot_w;
    let x1 = MATRIX_PADDING_PX + ((f32::from(zone.key_max) + 1.0) / key_span) * plot_w;

    let norm_vel_top = f32::from(zone.vel_max - VELOCITY_MIN + 1) / vel_span;
    let norm_vel_bottom = f32::from(zone.vel_min - VELOCITY_MIN) / vel_span;
    let y0 = MATRIX_PADDING_PX + (1.0 - norm_vel_top) * plot_h;
    let y1 = MATRIX_PADDING_PX + (1.0 - norm_vel_bottom) * plot_h;

    Rect::new(x0, y0, (x1 - x0).max(6.0), (y1 - y0).max(6.0))
}

pub fn hit_test_matrix_zone(
    zones: &[SamplerZoneEntry],
    canvas_size: Vec2,
    point: Vec2,
) -> Option<u32> {
    for zone in zones.iter().rev() {
        let r = compute_zone_rect(zone, canvas_size);
        let in_x = point.x >= r.origin.x && point.x <= r.origin.x + r.size.x;
        let in_y = point.y >= r.origin.y && point.y <= r.origin.y + r.size.y;
        if in_x && in_y {
            return Some(zone.zone_id);
        }
    }
    None
}

pub fn build_key_velocity_matrix_commands(
    state: &SamplerMatrixViewState,
    canvas_size: Vec2,
) -> Vec<Draw2dCommand> {
    let is_dark = is_dark_theme(state.theme);
    let mut cmds = Vec::with_capacity(state.zones.len() * 2 + 24);
    let w = canvas_size.x.max(120.0);
    let h = canvas_size.y.max(80.0);
    let size = Vec2::new(w, h);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: matrix_background_color(is_dark),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let plot_w = (w - MATRIX_PADDING_PX * 2.0).max(16.0);
    let plot_h = (h - MATRIX_PADDING_PX * 2.0).max(16.0);
    let grid_color = matrix_grid_color(is_dark);

    for octave in 0..=10 {
        let key = (octave * 12).min(127) as f32;
        let x = MATRIX_PADDING_PX + (key / 128.0) * plot_w;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, MATRIX_PADDING_PX),
            end: Vec2::new(x, MATRIX_PADDING_PX + plot_h),
            color: grid_color,
            width: 1.0,
            opacity: 0.75,
        });
    }

    for tier in 1..4 {
        let y = MATRIX_PADDING_PX + (tier as f32 / 4.0) * plot_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(MATRIX_PADDING_PX, y),
            end: Vec2::new(MATRIX_PADDING_PX + plot_w, y),
            color: grid_color,
            width: 1.0,
            opacity: 0.65,
        });
    }

    let overlaps = state.detect_overlaps();
    for zone in &state.zones {
        let rect = compute_zone_rect(zone, size);
        let is_selected = state.selected_zone_id == Some(zone.zone_id);
        let is_overlapping = overlaps
            .iter()
            .any(|ov| ov.zone_a_id == zone.zone_id || ov.zone_b_id == zone.zone_id);

        let stroke = if is_selected {
            zone_selected_stroke_color(is_dark)
        } else if is_overlapping {
            overlap_warning_stroke_color(is_dark)
        } else {
            Draw2dColor::Token(Token::OUTLINE)
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [3.0; 4],
            fill: zone_fill_color(zone.round_robin, zone.choke_group, is_dark),
            stroke,
            stroke_width: if is_selected { 2.0 } else { 1.0 },
            opacity: if is_selected { 1.0 } else { 0.85 },
        });
    }

    cmds
}
