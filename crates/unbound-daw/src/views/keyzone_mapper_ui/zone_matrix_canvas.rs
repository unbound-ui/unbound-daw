use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::keyzone_mapper_ui::copy::{
    COPY_LABEL_EMPTY_ZONES, COPY_LABEL_RELEASE_TAG, format_tune_badge,
};
use crate::views::keyzone_mapper_ui::state::{
    KeyzoneMapperAction, KeyzoneMapperUiState, KeyzoneTileVm, ZoneEdgeHandle,
};
use crate::views::keyzone_mapper_ui::theme_bridge::KeyzoneMapperThemeBridge;

const VELOCITY_TICKS: [u8; 5] = [0, 32, 64, 96, 127];
const EDGE_HIT_MARGIN_PX: f32 = 5.0;

#[must_use]
pub fn zone_to_rect(
    zone: &KeyzoneTileVm,
    low_key: u8,
    high_key: u8,
    matrix_rect: Rect,
) -> Option<Rect> {
    if high_key < low_key || zone.high_key < low_key || zone.low_key > high_key {
        return None;
    }
    let key_count = f32::from(high_key - low_key) + 1.0;
    let z_lo = zone.low_key.max(low_key);
    let z_hi = zone.high_key.min(high_key);
    let x0 = matrix_rect.origin.x + (f32::from(z_lo - low_key) / key_count) * matrix_rect.size.x;
    let x1 =
        matrix_rect.origin.x + (f32::from(z_hi - low_key + 1) / key_count) * matrix_rect.size.x;

    let v_lo = f32::from(zone.low_vel.min(127));
    let v_hi = f32::from(zone.high_vel.max(zone.low_vel).min(127));
    let y_top = matrix_rect.origin.y + ((127.0 - v_hi) / 128.0) * matrix_rect.size.y;
    let y_bot = matrix_rect.origin.y + ((128.0 - v_lo) / 128.0) * matrix_rect.size.y;

    let w = (x1 - x0 - 1.0).max(2.0);
    let h = (y_bot - y_top - 1.0).max(4.0);
    Some(Rect::new(x0 + 0.5, y_top + 0.5, w, h))
}

#[must_use]
pub fn pointer_to_key_vel(
    low_key: u8,
    high_key: u8,
    matrix_rect: Rect,
    pointer_x: f32,
    pointer_y: f32,
) -> (u8, u8) {
    let key_count = f32::from(high_key.saturating_sub(low_key)) + 1.0;
    let nx = ((pointer_x - matrix_rect.origin.x) / matrix_rect.size.x.max(1.0)).clamp(0.0, 0.9999);
    let key = low_key
        .saturating_add((nx * key_count).floor() as u8)
        .min(high_key);

    let ny = ((pointer_y - matrix_rect.origin.y) / matrix_rect.size.y.max(1.0)).clamp(0.0, 1.0);
    let vel = ((1.0 - ny) * 127.0).round().clamp(0.0, 127.0) as u8;
    (key, vel)
}

pub fn append_zone_matrix(
    state: &KeyzoneMapperUiState,
    axis_rect: Rect,
    matrix_rect: Rect,
    bridge: &KeyzoneMapperThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let low_key = state.visible_low_key.min(state.visible_high_key).min(127);
    let high_key = state.visible_high_key.max(state.visible_low_key).min(127);
    let key_count = f32::from(high_key - low_key) + 1.0;

    cmds.push(Draw2dCommand::Rect {
        rect: matrix_rect,
        fill: KeyzoneMapperThemeBridge::draw(bridge.matrix_bg),
        stroke: KeyzoneMapperThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for k in low_key..=high_key {
        if k % 12 != 0 {
            continue;
        }
        let x = matrix_rect.origin.x + (f32::from(k - low_key) / key_count) * matrix_rect.size.x;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, matrix_rect.origin.y),
            end: Vec2::new(x, matrix_rect.origin.y + matrix_rect.size.y),
            color: KeyzoneMapperThemeBridge::draw(bridge.grid_octave),
            width: 1.0,
            opacity: 0.85,
        });
    }

    for &vel in &VELOCITY_TICKS {
        let y = matrix_rect.origin.y + ((127.0 - f32::from(vel)) / 127.0) * matrix_rect.size.y;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(matrix_rect.origin.x, y),
            end: Vec2::new(matrix_rect.origin.x + matrix_rect.size.x, y),
            color: KeyzoneMapperThemeBridge::draw(bridge.grid_velocity),
            width: if vel == 64 { 1.0 } else { 0.75 },
            opacity: 0.70,
        });
        let label_y = (y - 6.0).clamp(
            axis_rect.origin.y,
            axis_rect.origin.y + axis_rect.size.y - 12.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                axis_rect.origin.x + 2.0,
                label_y,
                axis_rect.size.x - 6.0,
                12.0,
            ),
            vel.to_string(),
            9.0,
            KeyzoneMapperThemeBridge::draw(bridge.text_secondary),
        ));
    }

    let visible = state.visible_zones();
    if visible.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                matrix_rect.origin.x + 20.0,
                matrix_rect.origin.y + matrix_rect.size.y * 0.5 - 8.0,
                (matrix_rect.size.x - 40.0).max(160.0),
                18.0,
            ),
            COPY_LABEL_EMPTY_ZONES,
            12.0,
            KeyzoneMapperThemeBridge::draw(bridge.text_secondary),
        ));
        return cmds.len() - start_len;
    }

    for zone in visible {
        let Some(rect) = zone_to_rect(zone, low_key, high_key, matrix_rect) else {
            continue;
        };
        let swatch = bridge.rr_swatch(zone.round_robin_group);
        let fill = if zone.active_sounding {
            bridge.zone_active_fill
        } else {
            swatch.fill
        };
        let stroke = if zone.selected {
            bridge.zone_selected_border
        } else if zone.is_release_trigger {
            bridge.zone_release_border
        } else {
            swatch.border
        };
        let stroke_w = if zone.selected { 1.8 } else { 1.0 };
        let opacity = if zone.is_release_trigger { 0.82 } else { 0.94 };

        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [3.0; 4],
            fill: KeyzoneMapperThemeBridge::draw(fill),
            stroke: KeyzoneMapperThemeBridge::draw(stroke),
            stroke_width: stroke_w,
            opacity,
        });

        let root_x = if zone.root_key >= low_key && zone.root_key <= high_key {
            let raw = matrix_rect.origin.x
                + ((f32::from(zone.root_key - low_key) + 0.5) / key_count) * matrix_rect.size.x;
            raw.clamp(rect.origin.x + 3.0, rect.origin.x + rect.size.x - 3.0)
        } else {
            rect.origin.x + rect.size.x * 0.5
        };
        let tri_y = rect.origin.y + rect.size.y - 1.5;
        cmds.push(Draw2dCommand::Polyline {
            points: vec![
                Vec2::new(root_x, tri_y - 5.0),
                Vec2::new(root_x - 3.5, tri_y),
                Vec2::new(root_x + 3.5, tri_y),
            ],
            color: KeyzoneMapperThemeBridge::draw(bridge.zone_root_marker),
            width: 1.2,
            closed: true,
            opacity: 0.95,
        });

        if zone.selected && rect.size.x >= 20.0 {
            let handle_h = (rect.size.y * 0.55).clamp(6.0, 18.0);
            let hy = rect.origin.y + (rect.size.y - handle_h) * 0.5;
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(rect.origin.x + 1.0, hy, 2.5, handle_h),
                fill: KeyzoneMapperThemeBridge::draw(bridge.zone_selected_border),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(rect.origin.x + rect.size.x - 3.5, hy, 2.5, handle_h),
                fill: KeyzoneMapperThemeBridge::draw(bridge.zone_selected_border),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        if rect.size.x >= 44.0 && rect.size.y >= 16.0 {
            let label = if zone.is_release_trigger {
                format!("{COPY_LABEL_RELEASE_TAG} {}", zone.label_zh)
            } else {
                zone.label_zh.clone()
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 5.0,
                    rect.origin.y + 3.0,
                    (rect.size.x - 10.0).max(16.0),
                    13.0,
                ),
                &label,
                9.5,
                KeyzoneMapperThemeBridge::draw(swatch.label),
            ));
        }

        if rect.size.x >= 68.0 && rect.size.y >= 28.0 && zone.tune_cents != 0 {
            let badge = format_tune_badge(zone.tune_cents);
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + rect.size.x - 28.0,
                    rect.origin.y + rect.size.y - 14.0,
                    24.0,
                    12.0,
                ),
                &badge,
                8.5,
                KeyzoneMapperThemeBridge::draw(swatch.label),
            ));
        }
    }

    cmds.len() - start_len
}

#[must_use]
pub fn hit_test_zone_matrix(
    state: &KeyzoneMapperUiState,
    matrix_rect: Rect,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<KeyzoneMapperAction> {
    if !pointer_x.is_finite() || !pointer_y.is_finite() {
        return None;
    }
    if pointer_x < matrix_rect.origin.x
        || pointer_x > matrix_rect.origin.x + matrix_rect.size.x
        || pointer_y < matrix_rect.origin.y
        || pointer_y > matrix_rect.origin.y + matrix_rect.size.y
    {
        return None;
    }

    let low_key = state.visible_low_key.min(state.visible_high_key).min(127);
    let high_key = state.visible_high_key.max(state.visible_low_key).min(127);
    let (target_key, target_vel) =
        pointer_to_key_vel(low_key, high_key, matrix_rect, pointer_x, pointer_y);

    let visible = state.visible_zones();
    for zone in visible.into_iter().rev() {
        let Some(rect) = zone_to_rect(zone, low_key, high_key, matrix_rect) else {
            continue;
        };
        if pointer_x >= rect.origin.x
            && pointer_x <= rect.origin.x + rect.size.x
            && pointer_y >= rect.origin.y
            && pointer_y <= rect.origin.y + rect.size.y
        {
            let edge = if pointer_x - rect.origin.x <= EDGE_HIT_MARGIN_PX {
                Some(ZoneEdgeHandle::LeftKey)
            } else if rect.origin.x + rect.size.x - pointer_x <= EDGE_HIT_MARGIN_PX {
                Some(ZoneEdgeHandle::RightKey)
            } else if pointer_y - rect.origin.y <= EDGE_HIT_MARGIN_PX {
                Some(ZoneEdgeHandle::HighVelocity)
            } else if rect.origin.y + rect.size.y - pointer_y <= EDGE_HIT_MARGIN_PX {
                Some(ZoneEdgeHandle::LowVelocity)
            } else {
                None
            };
            if let Some(edge_handle) = edge {
                return Some(KeyzoneMapperAction::ResizeZoneEdge {
                    zone_id: zone.zone_id,
                    edge: edge_handle,
                    target_key,
                    target_vel,
                });
            }
            return Some(KeyzoneMapperAction::SelectZone {
                zone_id: zone.zone_id,
                additive: false,
            });
        }
    }
    None
}
