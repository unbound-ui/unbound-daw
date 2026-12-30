use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::notation_toolbox_ui::copy::{
    COPY_ROOT_BADGE, COPY_SECTION_GUITAR_DIAGRAM, COPY_SECTION_PIANO_DIAGRAM, format_capo_readout,
    format_fret_position_label,
};
use crate::views::notation_toolbox_ui::guitar_chord_db::{
    CapoTransposedVoicing, GUITAR_FRET_WINDOW, GUITAR_STRING_COUNT, PIANO_KEY_COUNT,
    PianoChordVoicing,
};
use crate::views::notation_toolbox_ui::state::piano_inversion_label_zh;
use crate::views::notation_toolbox_ui::theme_map::NotationToolboxPalette;

const BLACK_KEY_PATTERN: [bool; 12] = [
    false, true, false, true, false, false, true, false, true, false, true, false,
];

#[must_use]
const fn is_black_key(key_index: usize) -> bool {
    BLACK_KEY_PATTERN[key_index % 12]
}

pub fn render_guitar_chord_diagram(
    voicing: &CapoTransposedVoicing,
    palette: &NotationToolboxPalette,
    bounds: Rect,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bounds,
        radii: [8.0; 4],
        fill: NotationToolboxPalette::draw2d(palette.card_bg),
        stroke: NotationToolboxPalette::draw2d(palette.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            bounds.origin.x + 10.0,
            bounds.origin.y + 7.0,
            (bounds.size.x - 20.0).max(60.0),
            16.0,
        ),
        format!(
            "{COPY_SECTION_GUITAR_DIAGRAM} · {}",
            voicing.shape_chord_name
        ),
        12.0,
        NotationToolboxPalette::draw2d(palette.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            bounds.origin.x + 10.0,
            bounds.origin.y + 24.0,
            (bounds.size.x - 20.0).max(60.0),
            14.0,
        ),
        format_capo_readout(voicing.capo_fret, &voicing.sounding_chord_name),
        10.0,
        NotationToolboxPalette::draw2d(palette.text_secondary),
    ));

    let shape = voicing.shape_voicing;
    let grid_left = bounds.origin.x + 34.0;
    let grid_top = bounds.origin.y + 54.0;
    let grid_w = (bounds.size.x - 52.0).max(80.0);
    let grid_h = (bounds.size.y - 70.0).max(70.0);
    let string_step = grid_w / (GUITAR_STRING_COUNT - 1) as f32;
    let fret_step = grid_h / f32::from(GUITAR_FRET_WINDOW);

    if shape.base_fret == 1 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(grid_left - 1.5, grid_top - 2.5, grid_w + 3.0, 4.5),
            fill: NotationToolboxPalette::draw2d(palette.guitar_nut),
            stroke: NotationToolboxPalette::draw2d(palette.guitar_nut),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(bounds.origin.x + 4.0, grid_top + 2.0, 28.0, 14.0),
            format_fret_position_label(shape.base_fret),
            10.0,
            NotationToolboxPalette::draw2d(palette.text_secondary),
        ));
    }

    for fret_idx in 0..=GUITAR_FRET_WINDOW {
        let y = grid_top + f32::from(fret_idx) * fret_step;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(grid_left, y),
            end: Vec2::new(grid_left + grid_w, y),
            color: NotationToolboxPalette::draw2d(palette.guitar_fret),
            width: if fret_idx == 0 && shape.base_fret > 1 {
                1.5
            } else {
                1.0
            },
            opacity: 1.0,
        });
    }

    for string_idx in 0..GUITAR_STRING_COUNT {
        let x = grid_left + string_idx as f32 * string_step;
        let width = 1.6 - (string_idx as f32 * 0.12);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, grid_top),
            end: Vec2::new(x, grid_top + grid_h),
            color: NotationToolboxPalette::draw2d(palette.guitar_string),
            width: width.max(0.9),
            opacity: 1.0,
        });
    }

    let dot_r = (string_step.min(fret_step) * 0.34).clamp(5.0, 9.5);
    if let Some(barre) = shape.barre {
        let rel_fret = barre.fret.saturating_sub(shape.base_fret);
        if rel_fret < GUITAR_FRET_WINDOW {
            let start_s = usize::from(barre.start_string.min(5));
            let end_s = usize::from(barre.end_string.min(5));
            let (lo, hi) = if start_s <= end_s {
                (start_s, end_s)
            } else {
                (end_s, start_s)
            };
            let x0 = grid_left + lo as f32 * string_step - dot_r;
            let x1 = grid_left + hi as f32 * string_step + dot_r;
            let cy = grid_top + (f32::from(rel_fret) + 0.5) * fret_step;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    x0,
                    cy - dot_r * 0.85,
                    (x1 - x0).max(dot_r * 2.0),
                    dot_r * 1.7,
                ),
                radii: [dot_r * 0.85; 4],
                fill: NotationToolboxPalette::draw2d(palette.guitar_barre_fill),
                stroke: NotationToolboxPalette::draw2d(palette.selection_border),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            if barre.finger > 0 {
                cmds.push(Draw2dCommand::text(
                    Rect::new(x0 + 3.0, cy - 6.0, (x1 - x0 - 6.0).max(12.0), 12.0),
                    barre.finger.to_string(),
                    9.5,
                    NotationToolboxPalette::draw2d(palette.guitar_dot_text),
                ));
            }
        }
    }

    let marker_y = grid_top - 11.0;
    let marker_r = 4.2;
    for string_idx in 0..GUITAR_STRING_COUNT {
        let x = grid_left + string_idx as f32 * string_step;
        match shape.frets[string_idx] {
            None => {
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(x - marker_r, marker_y - marker_r),
                    end: Vec2::new(x + marker_r, marker_y + marker_r),
                    color: NotationToolboxPalette::draw2d(palette.guitar_mute_stroke),
                    width: 1.4,
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(x + marker_r, marker_y - marker_r),
                    end: Vec2::new(x - marker_r, marker_y + marker_r),
                    color: NotationToolboxPalette::draw2d(palette.guitar_mute_stroke),
                    width: 1.4,
                    opacity: 1.0,
                });
            }
            Some(0) => {
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(x, marker_y),
                    radius: marker_r,
                    fill: NotationToolboxPalette::draw2d(palette.card_bg),
                    stroke: NotationToolboxPalette::draw2d(palette.guitar_open_stroke),
                    stroke_width: 1.4,
                    opacity: 1.0,
                });
            }
            Some(fret) => {
                let covered_by_barre = shape.barre.is_some_and(|b| {
                    b.fret == fret
                        && string_idx >= usize::from(b.start_string)
                        && string_idx <= usize::from(b.end_string)
                });
                if covered_by_barre {
                    continue;
                }
                let rel_fret = fret.saturating_sub(shape.base_fret);
                if rel_fret < GUITAR_FRET_WINDOW {
                    let cy = grid_top + (f32::from(rel_fret) + 0.5) * fret_step;
                    cmds.push(Draw2dCommand::Circle {
                        center: Vec2::new(x, cy),
                        radius: dot_r,
                        fill: NotationToolboxPalette::draw2d(palette.guitar_dot_fill),
                        stroke: NotationToolboxPalette::draw2d(palette.selection_border),
                        stroke_width: 1.0,
                        opacity: 1.0,
                    });
                    let finger = shape.fingers[string_idx];
                    if finger > 0 {
                        cmds.push(Draw2dCommand::text(
                            Rect::new(x - 4.0, cy - 6.0, 10.0, 12.0),
                            finger.to_string(),
                            9.5,
                            NotationToolboxPalette::draw2d(palette.guitar_dot_text),
                        ));
                    }
                }
            }
        }
    }
}

pub fn render_piano_chord_diagram(
    voicing: &PianoChordVoicing,
    palette: &NotationToolboxPalette,
    bounds: Rect,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bounds,
        radii: [8.0; 4],
        fill: NotationToolboxPalette::draw2d(palette.card_bg),
        stroke: NotationToolboxPalette::draw2d(palette.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let chord_name = voicing.quality.format_chord_name(voicing.root);
    let inv_label = piano_inversion_label_zh(voicing.inversion);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bounds.origin.x + 10.0,
            bounds.origin.y + 7.0,
            (bounds.size.x - 20.0).max(60.0),
            16.0,
        ),
        format!("{COPY_SECTION_PIANO_DIAGRAM} · {chord_name}（{inv_label}）"),
        12.0,
        NotationToolboxPalette::draw2d(palette.text_primary),
    ));

    let kb_left = bounds.origin.x + 10.0;
    let kb_top = bounds.origin.y + 30.0;
    let kb_w = (bounds.size.x - 20.0).max(140.0);
    let kb_h = (bounds.size.y - 42.0).max(52.0);
    let white_count = 14usize;
    let white_w = kb_w / white_count as f32;
    let black_w = white_w * 0.62;
    let black_h = kb_h * 0.60;

    let mut white_slot = 0usize;
    let mut white_x_by_key = [0.0_f32; PIANO_KEY_COUNT];
    for (key_idx, white_x_slot) in white_x_by_key.iter_mut().enumerate() {
        if !is_black_key(key_idx) {
            let x = kb_left + white_slot as f32 * white_w;
            *white_x_slot = x;
            let active = voicing.active_keys.contains(&(key_idx as u8));
            let fill = if active {
                palette.piano_active_key_fill
            } else {
                palette.piano_white_key_fill
            };
            let stroke = if active {
                palette.piano_active_key_border
            } else {
                palette.piano_white_key_border
            };
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x, kb_top, (white_w - 0.8).max(4.0), kb_h),
                fill: NotationToolboxPalette::draw2d(fill),
                stroke: NotationToolboxPalette::draw2d(stroke),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            white_slot += 1;
        }
    }

    for key_idx in 0..PIANO_KEY_COUNT {
        if is_black_key(key_idx) {
            let prev_white_x = if key_idx > 0 {
                white_x_by_key[key_idx - 1]
            } else {
                kb_left
            };
            let x = prev_white_x + white_w - black_w * 0.5;
            let active = voicing.active_keys.contains(&(key_idx as u8));
            let fill = if active {
                palette.piano_active_key_fill
            } else {
                palette.piano_black_key_fill
            };
            let stroke = if active {
                palette.piano_active_key_border
            } else {
                palette.piano_black_key_border
            };
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x, kb_top, black_w.max(3.5), black_h),
                fill: NotationToolboxPalette::draw2d(fill),
                stroke: NotationToolboxPalette::draw2d(stroke),
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }
    }

    let root_idx = usize::from(voicing.root_key_index).min(PIANO_KEY_COUNT - 1);
    let (badge_cx, badge_cy) = if is_black_key(root_idx) {
        let prev_white_x = if root_idx > 0 {
            white_x_by_key[root_idx - 1]
        } else {
            kb_left
        };
        (prev_white_x + white_w, kb_top + black_h - 10.0)
    } else {
        (
            white_x_by_key[root_idx] + white_w * 0.5,
            kb_top + kb_h - 12.0,
        )
    };
    let badge_r = (white_w * 0.36).clamp(5.5, 8.5);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(badge_cx, badge_cy),
        radius: badge_r,
        fill: NotationToolboxPalette::draw2d(palette.root_badge_fill),
        stroke: NotationToolboxPalette::draw2d(palette.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(badge_cx - 5.0, badge_cy - 6.0, 12.0, 12.0),
        COPY_ROOT_BADGE,
        8.5,
        NotationToolboxPalette::draw2d(palette.root_badge_text),
    ));
}
