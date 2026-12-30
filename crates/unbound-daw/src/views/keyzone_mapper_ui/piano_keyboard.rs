use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::keyzone_mapper_ui::copy::format_midi_note_name;
use crate::views::keyzone_mapper_ui::state::KeyzoneMapperUiState;
use crate::views::keyzone_mapper_ui::theme_bridge::KeyzoneMapperThemeBridge;

#[must_use]
pub const fn is_black_key(midi_key: u8) -> bool {
    matches!(midi_key % 12, 1 | 3 | 6 | 8 | 10)
}

#[must_use]
pub fn midi_key_to_rect(
    midi_key: u8,
    low_key: u8,
    high_key: u8,
    keyboard_rect: Rect,
) -> Option<Rect> {
    if high_key < low_key || midi_key < low_key || midi_key > high_key {
        return None;
    }
    let key_count = (high_key - low_key + 1) as f32;
    let key_w = keyboard_rect.size.x / key_count;
    let x = keyboard_rect.origin.x + f32::from(midi_key - low_key) * key_w;
    if is_black_key(midi_key) {
        Some(Rect::new(
            x,
            keyboard_rect.origin.y,
            key_w,
            keyboard_rect.size.y * 0.62,
        ))
    } else {
        Some(Rect::new(
            x,
            keyboard_rect.origin.y,
            key_w,
            keyboard_rect.size.y,
        ))
    }
}

pub fn append_piano_keyboard(
    state: &KeyzoneMapperUiState,
    keyboard_rect: Rect,
    bridge: &KeyzoneMapperThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let low_key = state.visible_low_key.min(state.visible_high_key).min(127);
    let high_key = state.visible_high_key.max(state.visible_low_key).min(127);
    let key_count = usize::from(high_key - low_key) + 1;
    let key_w = keyboard_rect.size.x / (key_count as f32);

    cmds.push(Draw2dCommand::Rect {
        rect: keyboard_rect,
        fill: KeyzoneMapperThemeBridge::draw(bridge.matrix_bg),
        stroke: KeyzoneMapperThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mut selected_roots = [false; 128];
    for zone in &state.zones {
        if zone.selected && zone.root_key < 128 {
            selected_roots[usize::from(zone.root_key)] = true;
        }
    }

    for k in low_key..=high_key {
        if is_black_key(k) {
            continue;
        }
        let x = keyboard_rect.origin.x + f32::from(k - low_key) * key_w;
        let active = state.is_midi_key_active(k);
        let is_ks = state.keyswitch_for_key(k).is_some();
        let fill = if active {
            bridge.key_active_bg
        } else if is_ks {
            bridge.key_keyswitch_band
        } else {
            bridge.white_key_bg
        };
        let stroke = if is_ks {
            bridge.key_keyswitch_border
        } else {
            bridge.white_key_border
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x, keyboard_rect.origin.y, key_w, keyboard_rect.size.y),
            fill: KeyzoneMapperThemeBridge::draw(fill),
            stroke: KeyzoneMapperThemeBridge::draw(stroke),
            stroke_width: 0.75,
            opacity: 1.0,
        });

        if selected_roots[usize::from(k)] {
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(
                    x + key_w * 0.5,
                    keyboard_rect.origin.y + keyboard_rect.size.y - 11.0,
                ),
                radius: (key_w * 0.28).clamp(2.2, 4.2),
                fill: KeyzoneMapperThemeBridge::draw(bridge.key_root_dot),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        if k % 12 == 0 && key_w >= 8.0 {
            let label = format_midi_note_name(k);
            let label_color = if active {
                bridge.text_on_accent
            } else {
                bridge.black_key_bg
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    x + 1.0,
                    keyboard_rect.origin.y + keyboard_rect.size.y - 16.0,
                    key_w.max(18.0),
                    13.0,
                ),
                &label,
                8.5,
                KeyzoneMapperThemeBridge::draw(label_color),
            ));
        }
    }

    for k in low_key..=high_key {
        if !is_black_key(k) {
            continue;
        }
        let x = keyboard_rect.origin.x + f32::from(k - low_key) * key_w;
        let active = state.is_midi_key_active(k);
        let is_ks = state.keyswitch_for_key(k).is_some();
        let fill = if active {
            bridge.key_active_bg
        } else if is_ks {
            bridge.key_keyswitch_border
        } else {
            bridge.black_key_bg
        };
        let bk_h = keyboard_rect.size.y * 0.62;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x, keyboard_rect.origin.y, key_w, bk_h),
            fill: KeyzoneMapperThemeBridge::draw(fill),
            stroke: KeyzoneMapperThemeBridge::draw(bridge.black_key_border),
            stroke_width: 0.75,
            opacity: 1.0,
        });

        if selected_roots[usize::from(k)] {
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(x + key_w * 0.5, keyboard_rect.origin.y + bk_h - 8.0),
                radius: (key_w * 0.25).clamp(2.0, 3.6),
                fill: KeyzoneMapperThemeBridge::draw(bridge.key_root_dot),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    cmds.len() - start_len
}

#[must_use]
pub fn hit_test_piano_keyboard(
    state: &KeyzoneMapperUiState,
    keyboard_rect: Rect,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<u8> {
    if !pointer_x.is_finite() || !pointer_y.is_finite() {
        return None;
    }
    if pointer_x < keyboard_rect.origin.x
        || pointer_x > keyboard_rect.origin.x + keyboard_rect.size.x
        || pointer_y < keyboard_rect.origin.y
        || pointer_y > keyboard_rect.origin.y + keyboard_rect.size.y
    {
        return None;
    }
    let low_key = state.visible_low_key.min(state.visible_high_key).min(127);
    let high_key = state.visible_high_key.max(state.visible_low_key).min(127);
    let key_count = (high_key - low_key + 1) as f32;
    let rel_x = (pointer_x - keyboard_rect.origin.x).clamp(0.0, keyboard_rect.size.x - 0.01);
    let key_idx = ((rel_x / keyboard_rect.size.x) * key_count).floor() as u8;
    let midi_key = low_key.saturating_add(key_idx).min(high_key);
    Some(midi_key)
}
