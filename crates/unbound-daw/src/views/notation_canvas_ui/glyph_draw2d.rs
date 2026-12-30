use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::notation_canvas_ui::state::{AccidentalKind, ClefKind, NoteDurationKind};
use crate::views::notation_canvas_ui::theme_map::NotationCanvasPalette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderLod {
    Full,
    Compact,
    Safe,
}

#[must_use]
pub fn staff_step_to_y(staff_top_y: f32, sp_px: f32, step: i16) -> f32 {
    let middle_line_y = staff_top_y + 2.0 * sp_px;
    middle_line_y - (f32::from(step) * 0.5 * sp_px)
}

pub fn push_clef(
    cmds: &mut Vec<Draw2dCommand>,
    clef: ClefKind,
    x: f32,
    staff_top_y: f32,
    sp_px: f32,
    color: Draw2dColor,
) {
    match clef {
        ClefKind::Treble => {
            let points = vec![
                Vec2::new(x + sp_px * 0.35, staff_top_y + sp_px * 4.5),
                Vec2::new(x + sp_px * 0.35, staff_top_y - sp_px * 0.4),
                Vec2::new(x + sp_px * 1.15, staff_top_y + sp_px * 0.7),
                Vec2::new(x - sp_px * 0.25, staff_top_y + sp_px * 2.2),
                Vec2::new(x + sp_px * 0.95, staff_top_y + sp_px * 3.5),
                Vec2::new(x + sp_px * 0.2, staff_top_y + sp_px * 3.6),
            ];
            cmds.push(Draw2dCommand::Polyline {
                points,
                color,
                width: (sp_px * 0.16).max(1.2),
                closed: false,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(x + sp_px * 0.28, staff_top_y + sp_px * 4.65),
                radius: (sp_px * 0.2).max(1.4),
                fill: color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        ClefKind::Bass => {
            let points = vec![
                Vec2::new(x, staff_top_y + sp_px * 1.0),
                Vec2::new(x + sp_px * 0.95, staff_top_y + sp_px * 0.4),
                Vec2::new(x + sp_px * 1.05, staff_top_y + sp_px * 1.9),
                Vec2::new(x + sp_px * 0.1, staff_top_y + sp_px * 3.4),
            ];
            cmds.push(Draw2dCommand::Polyline {
                points,
                color,
                width: (sp_px * 0.18).max(1.4),
                closed: false,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(x + sp_px * 1.45, staff_top_y + sp_px * 0.55),
                radius: (sp_px * 0.16).max(1.2),
                fill: color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(x + sp_px * 1.45, staff_top_y + sp_px * 1.45),
                radius: (sp_px * 0.16).max(1.2),
                fill: color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        ClefKind::Alto => {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, staff_top_y),
                end: Vec2::new(x, staff_top_y + sp_px * 4.0),
                color,
                width: (sp_px * 0.22).max(1.6),
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x + sp_px * 0.45, staff_top_y),
                end: Vec2::new(x + sp_px * 0.45, staff_top_y + sp_px * 4.0),
                color,
                width: (sp_px * 0.12).max(1.0),
                opacity: 1.0,
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn push_notehead_and_stem(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    step: i16,
    duration: NoteDurationKind,
    sp_px: f32,
    color: Draw2dColor,
    palette: NotationCanvasPalette,
    lod: RenderLod,
    draw_individual_flag: bool,
) -> Option<(f32, f32)> {
    let rx = sp_px * 0.56;
    let ry = sp_px * 0.42;
    let hollow = duration.is_hollow();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x - rx, y - ry, rx * 2.0, ry * 2.0),
        radii: [ry; 4],
        fill: if hollow {
            NotationCanvasPalette::draw(palette.paper_bg)
        } else {
            color
        },
        stroke: color,
        stroke_width: if hollow { (sp_px * 0.16).max(1.2) } else { 0.0 },
        opacity: 1.0,
    });

    if !duration.has_stem() {
        return None;
    }

    let stem_up = step < 0;
    let stem_x = if stem_up {
        x + rx - sp_px * 0.08
    } else {
        x - rx + sp_px * 0.08
    };
    let stem_len = sp_px * 3.1;
    let stem_end_y = if stem_up { y - stem_len } else { y + stem_len };

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(stem_x, y),
        end: Vec2::new(stem_x, stem_end_y),
        color,
        width: (sp_px * 0.12).max(1.0),
        opacity: 1.0,
    });

    if draw_individual_flag && lod == RenderLod::Full {
        let dir = if stem_up { 1.0 } else { -1.0 };
        for flag_idx in 0..duration.beam_count() {
            let fy = stem_end_y + dir * (flag_idx as f32) * sp_px * 0.55;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(stem_x, fy),
                end: Vec2::new(stem_x + sp_px * 0.65, fy + dir * sp_px * 0.5),
                color,
                width: (sp_px * 0.18).max(1.2),
                opacity: 1.0,
            });
        }
    }

    Some((stem_x, stem_end_y))
}

pub fn push_ledger_lines(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    step: i16,
    staff_top_y: f32,
    sp_px: f32,
    color: Draw2dColor,
) {
    let half_w = sp_px * 0.85;
    if step <= -6 {
        let mut s = -6;
        while s >= step {
            let ly = staff_step_to_y(staff_top_y, sp_px, s);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x - half_w, ly),
                end: Vec2::new(x + half_w, ly),
                color,
                width: 1.0,
                opacity: 1.0,
            });
            s -= 2;
        }
    } else if step >= 6 {
        let mut s = 6;
        while s <= step {
            let ly = staff_step_to_y(staff_top_y, sp_px, s);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x - half_w, ly),
                end: Vec2::new(x + half_w, ly),
                color,
                width: 1.0,
                opacity: 1.0,
            });
            s += 2;
        }
    }
}

pub fn push_accidental(
    cmds: &mut Vec<Draw2dCommand>,
    accidental: AccidentalKind,
    x: f32,
    y: f32,
    sp_px: f32,
    color: Draw2dColor,
) {
    let label = match accidental {
        AccidentalKind::None => return,
        AccidentalKind::Sharp => "♯",
        AccidentalKind::Flat => "♭",
        AccidentalKind::Natural => "♮",
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(x - sp_px * 1.45, y - sp_px * 0.72, sp_px * 1.1, sp_px * 1.4),
        label,
        (sp_px * 1.15).max(9.0),
        color,
    ));
}

pub fn push_rest(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    staff_top_y: f32,
    duration: NoteDurationKind,
    sp_px: f32,
    color: Draw2dColor,
) {
    let mid_y = staff_top_y + sp_px * 2.0;
    match duration {
        NoteDurationKind::Whole => {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x - sp_px * 0.5, staff_top_y + sp_px, sp_px, sp_px * 0.48),
                fill: color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        NoteDurationKind::Half => {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x - sp_px * 0.5, mid_y - sp_px * 0.48, sp_px, sp_px * 0.48),
                fill: color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        NoteDurationKind::Quarter | NoteDurationKind::Eighth | NoteDurationKind::Sixteenth => {
            let pts = vec![
                Vec2::new(x - sp_px * 0.25, mid_y - sp_px * 0.8),
                Vec2::new(x + sp_px * 0.25, mid_y - sp_px * 0.2),
                Vec2::new(x - sp_px * 0.25, mid_y + sp_px * 0.3),
                Vec2::new(x + sp_px * 0.2, mid_y + sp_px * 0.9),
            ];
            cmds.push(Draw2dCommand::Polyline {
                points: pts,
                color,
                width: (sp_px * 0.16).max(1.2),
                closed: false,
                opacity: 1.0,
            });
        }
    }
}

pub fn push_beam(
    cmds: &mut Vec<Draw2dCommand>,
    start: Vec2,
    end: Vec2,
    beam_count: u8,
    sp_px: f32,
    color: Draw2dColor,
) {
    let beam_w = (sp_px * 0.34).max(2.0);
    let dy_step = sp_px * 0.48;
    for level in 0..beam_count {
        let offset = (level as f32) * dy_step;
        cmds.push(Draw2dCommand::Polyline {
            points: vec![
                Vec2::new(start.x, start.y + offset),
                Vec2::new(end.x, end.y + offset),
            ],
            color,
            width: beam_w,
            closed: false,
            opacity: 1.0,
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn push_jianpu_event(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    jianpu_y: f32,
    degree: u8,
    octave_shift: i8,
    duration: NoteDurationKind,
    is_rest: bool,
    sp_px: f32,
    color: Draw2dColor,
    lod: RenderLod,
) {
    let digit = if is_rest {
        "0"
    } else {
        match degree {
            1 => "1",
            2 => "2",
            3 => "3",
            4 => "4",
            5 => "5",
            6 => "6",
            7 => "7",
            _ => "1",
        }
    };
    let font_size = (sp_px * 1.45).max(10.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            x - sp_px * 0.45,
            jianpu_y - sp_px * 0.7,
            sp_px * 1.0,
            sp_px * 1.5,
        ),
        digit,
        font_size,
        color,
    ));

    if lod == RenderLod::Safe {
        return;
    }

    let underlines = duration.beam_count();
    for idx in 0..underlines {
        let uy = jianpu_y + sp_px * (0.85 + idx as f32 * 0.32);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x - sp_px * 0.42, uy),
            end: Vec2::new(x + sp_px * 0.42, uy),
            color,
            width: 1.0,
            opacity: 1.0,
        });
    }

    let dashes = duration.dash_count();
    if dashes > 0 {
        for idx in 0..dashes {
            let dx = x + sp_px * (0.95 + idx as f32 * 0.9);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(dx, jianpu_y + sp_px * 0.08),
                end: Vec2::new(dx + sp_px * 0.55, jianpu_y + sp_px * 0.08),
                color,
                width: (sp_px * 0.14).max(1.0),
                opacity: 1.0,
            });
        }
    }

    if !is_rest && lod == RenderLod::Full {
        let dot_r = (sp_px * 0.14).max(1.1);
        if octave_shift > 0 {
            let count = octave_shift.unsigned_abs().min(2);
            for i in 0..count {
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(
                        x + sp_px * 0.04,
                        jianpu_y - sp_px * (0.95 + i as f32 * 0.38),
                    ),
                    radius: dot_r,
                    fill: color,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
        } else if octave_shift < 0 {
            let count = octave_shift.unsigned_abs().min(2);
            let base = 0.85 + f32::from(underlines) * 0.35 + 0.25;
            for i in 0..count {
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(
                        x + sp_px * 0.04,
                        jianpu_y + sp_px * (base + i as f32 * 0.38),
                    ),
                    radius: dot_r,
                    fill: color,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
        }
    }
}
