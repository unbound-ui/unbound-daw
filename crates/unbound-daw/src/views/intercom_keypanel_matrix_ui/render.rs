use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{AlignX, AlignY, Draw2dColor, Draw2dCommand, ElideMode};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use super::copy::copy_text;
use super::state::{
    INTERCOM_KEYPANEL_UI_MAX_PRIMITIVES, IntercomKeypanelMatrixViewModel,
    IntercomKeypanelRenderStats, KeypanelButtonVm, MAX_KEYPANEL_BUTTONS, MAX_PARTYLINE_LABELS,
    MatrixCellVm, clamp_norm, effective_matrix_dim, is_key_selected, sanitize_extent,
};

pub type Draw2dScene = Vec<Draw2dCommand>;

const OUTER_PAD: f32 = 12.0;
const SECTION_GAP: f32 = 10.0;
const HEADER_HEIGHT: f32 = 46.0;
const PARTYLINE_HEIGHT: f32 = 42.0;
const SECTION_HEADER_H: f32 = 24.0;
const KEY_GRID_COLS: usize = 4;
const KEY_GAP: f32 = 6.0;
const MATRIX_GAP: f32 = 3.0;

#[must_use]
fn border_width_for_theme(theme_id: DawThemeId, tokens: &StudioThemeTokens) -> f32 {
    let effective = if tokens.id == DawThemeId::HighContrast || theme_id == DawThemeId::HighContrast
    {
        DawThemeId::HighContrast
    } else {
        theme_id
    };
    match effective {
        DawThemeId::HighContrast => 2.0,
        DawThemeId::Dark | DawThemeId::Light | DawThemeId::WarmAnalog => 1.0,
    }
}

#[must_use]
fn header_surface_token(theme_id: DawThemeId) -> Token {
    match theme_id {
        DawThemeId::HighContrast => Token::SURFACE_RAISED,
        DawThemeId::Dark | DawThemeId::Light | DawThemeId::WarmAnalog => Token::HEADER_BG,
    }
}

#[must_use]
fn resolve_tokens(theme_id: DawThemeId, tokens: &StudioThemeTokens) -> &'static StudioThemeTokens {
    if tokens.id == theme_id {
        StudioThemeTokens::for_theme(tokens.id)
    } else {
        StudioThemeTokens::for_theme(theme_id)
    }
}

fn push_header_section(
    scene: &mut Draw2dScene,
    width: f32,
    border_w: f32,
    theme_id: DawThemeId,
    vm: &IntercomKeypanelMatrixViewModel,
) {
    let inner_w = (width - OUTER_PAD * 2.0).max(120.0);
    scene.push(
        Draw2dCommand::rounded_rect(
            Rect::new(OUTER_PAD, OUTER_PAD, inner_w, HEADER_HEIGHT),
            [8.0; 4],
            Draw2dColor::Token(header_surface_token(theme_id)),
        )
        .with_stroke(Draw2dColor::Token(Token::OUTLINE_STRONG), border_w),
    );

    scene.push(Draw2dCommand::Text {
        bounds: Rect::new(OUTER_PAD + 12.0, OUTER_PAD + 6.0, inner_w * 0.42, 18.0),
        text: copy_text("panel_title").to_string(),
        font_size: 14.0,
        color: Draw2dColor::Token(Token::ON_SURFACE),
        weight: 600,
        align_x: AlignX::Left,
        align_y: AlignY::Middle,
        elide: Some(ElideMode::End),
        family: None,
        opacity: 1.0,
    });

    let subtitle_text = if vm.production_title.is_empty() {
        format!("{} · {}", copy_text("badge_talk"), vm.active_talk_count)
    } else {
        format!(
            "{} · {} {}",
            vm.production_title,
            copy_text("badge_talk"),
            vm.active_talk_count
        )
    };
    scene.push(Draw2dCommand::Text {
        bounds: Rect::new(OUTER_PAD + 12.0, OUTER_PAD + 24.0, inner_w * 0.44, 16.0),
        text: subtitle_text,
        font_size: 11.0,
        color: Draw2dColor::Token(Token::SECONDARY),
        weight: 400,
        align_x: AlignX::Left,
        align_y: AlignY::Middle,
        elide: Some(ElideMode::End),
        family: None,
        opacity: 1.0,
    });

    let status_fill = if vm.loop_warning {
        Token::WARNING_SOFT
    } else {
        Token::SUCCESS_SOFT
    };
    let status_stroke = if vm.loop_warning {
        Token::WARNING
    } else {
        Token::SUCCESS
    };
    let status_label = if vm.loop_warning {
        copy_text("status_loop_warn")
    } else {
        copy_text("status_ready")
    };
    let status_w = (inner_w * 0.28).clamp(110.0, 260.0);
    let action_w = 92.0_f32;
    let clear_x = OUTER_PAD + inner_w - action_w - 10.0;
    let all_call_x = clear_x - action_w - 8.0;
    let status_x = (all_call_x - status_w - 10.0).max(OUTER_PAD + inner_w * 0.42);

    scene.push(
        Draw2dCommand::rounded_rect(
            Rect::new(status_x, OUTER_PAD + 11.0, status_w, 24.0),
            [12.0; 4],
            Draw2dColor::Token(status_fill),
        )
        .with_stroke(Draw2dColor::Token(status_stroke), border_w),
    );
    scene.push(Draw2dCommand::Text {
        bounds: Rect::new(status_x + 8.0, OUTER_PAD + 11.0, status_w - 16.0, 24.0),
        text: status_label.to_string(),
        font_size: 11.0,
        color: Draw2dColor::Token(status_stroke),
        weight: 600,
        align_x: AlignX::Center,
        align_y: AlignY::Middle,
        elide: Some(ElideMode::End),
        family: None,
        opacity: 1.0,
    });

    scene.push(
        Draw2dCommand::rounded_rect(
            Rect::new(all_call_x, OUTER_PAD + 10.0, action_w, 26.0),
            [6.0; 4],
            Draw2dColor::Token(Token::PRIMARY_SOFT),
        )
        .with_stroke(Draw2dColor::Token(Token::PRIMARY), border_w),
    );
    scene.push(Draw2dCommand::Text {
        bounds: Rect::new(all_call_x + 4.0, OUTER_PAD + 10.0, action_w - 8.0, 26.0),
        text: copy_text("action_all_call").to_string(),
        font_size: 11.0,
        color: Draw2dColor::Token(Token::PRIMARY),
        weight: 600,
        align_x: AlignX::Center,
        align_y: AlignY::Middle,
        elide: Some(ElideMode::End),
        family: None,
        opacity: 1.0,
    });

    scene.push(
        Draw2dCommand::rounded_rect(
            Rect::new(clear_x, OUTER_PAD + 10.0, action_w, 26.0),
            [6.0; 4],
            Draw2dColor::Token(Token::SURFACE_RAISED),
        )
        .with_stroke(Draw2dColor::Token(Token::OUTLINE), border_w),
    );
    scene.push(Draw2dCommand::Text {
        bounds: Rect::new(clear_x + 4.0, OUTER_PAD + 10.0, action_w - 8.0, 26.0),
        text: copy_text("action_clear_latch").to_string(),
        font_size: 11.0,
        color: Draw2dColor::Token(Token::ON_SURFACE),
        weight: 600,
        align_x: AlignX::Center,
        align_y: AlignY::Middle,
        elide: Some(ElideMode::End),
        family: None,
        opacity: 1.0,
    });
}

fn push_partyline_strip(
    scene: &mut Draw2dScene,
    y: f32,
    width: f32,
    border_w: f32,
    vm: &IntercomKeypanelMatrixViewModel,
) {
    let inner_w = (width - OUTER_PAD * 2.0).max(120.0);
    scene.push(
        Draw2dCommand::rounded_rect(
            Rect::new(OUTER_PAD, y, inner_w, PARTYLINE_HEIGHT),
            [6.0; 4],
            Draw2dColor::Token(Token::SURFACE_SUNKEN),
        )
        .with_stroke(Draw2dColor::Token(Token::OUTLINE), border_w),
    );

    scene.push(Draw2dCommand::Text {
        bounds: Rect::new(OUTER_PAD + 10.0, y + 4.0, 110.0, PARTYLINE_HEIGHT - 8.0),
        text: copy_text("section_partyline").to_string(),
        font_size: 12.0,
        color: Draw2dColor::Token(Token::SECONDARY),
        weight: 600,
        align_x: AlignX::Left,
        align_y: AlignY::Middle,
        elide: Some(ElideMode::End),
        family: None,
        opacity: 1.0,
    });

    let visible_count = vm.partyline_labels.len().min(MAX_PARTYLINE_LABELS);
    if visible_count == 0 {
        return;
    }
    let start_x = OUTER_PAD + 124.0;
    let avail_w = (inner_w - 134.0).max(80.0);
    let chip_gap = 6.0;
    let chip_w = ((avail_w - chip_gap * visible_count.saturating_sub(1) as f32)
        / visible_count as f32)
        .clamp(42.0, 128.0);
    for (idx, label) in vm.partyline_labels.iter().take(visible_count).enumerate() {
        let chip_x = start_x + idx as f32 * (chip_w + chip_gap);
        if chip_x + chip_w > OUTER_PAD + inner_w - 6.0 {
            break;
        }
        scene.push(
            Draw2dCommand::rounded_rect(
                Rect::new(chip_x, y + 9.0, chip_w, PARTYLINE_HEIGHT - 18.0),
                [10.0; 4],
                Draw2dColor::Token(Token::ACCENT_SOFT),
            )
            .with_stroke(Draw2dColor::Token(Token::ACCENT), border_w),
        );
        scene.push(Draw2dCommand::Text {
            bounds: Rect::new(
                chip_x + 4.0,
                y + 9.0,
                (chip_w - 8.0).max(16.0),
                PARTYLINE_HEIGHT - 18.0,
            ),
            text: label.clone(),
            font_size: 11.0,
            color: Draw2dColor::Token(Token::ON_SURFACE),
            weight: 600,
            align_x: AlignX::Center,
            align_y: AlignY::Middle,
            elide: Some(ElideMode::End),
            family: None,
            opacity: 1.0,
        });
    }
}

fn key_button_state_tokens(btn: &KeypanelButtonVm, selected: bool) -> (Token, Token, &'static str) {
    if !btn.online {
        return (
            Token::SURFACE_SUNKEN,
            Token::OUTLINE,
            copy_text("badge_offline"),
        );
    }
    if btn.talk_active {
        return (Token::ACCENT_SOFT, Token::ERROR, copy_text("badge_talk"));
    }
    if btn.listen_active {
        return (
            Token::SUCCESS_SOFT,
            Token::SUCCESS,
            copy_text("badge_listen"),
        );
    }
    if btn.latched {
        return (
            Token::WARNING_SOFT,
            Token::WARNING,
            copy_text("badge_latch"),
        );
    }
    if selected {
        return (Token::SELECTION, Token::PRIMARY, copy_text("badge_listen"));
    }
    (Token::SURFACE_RAISED, Token::OUTLINE, "")
}

fn push_keypanel_section(
    scene: &mut Draw2dScene,
    panel_rect: Rect,
    border_w: f32,
    vm: &IntercomKeypanelMatrixViewModel,
) -> usize {
    scene.push(
        Draw2dCommand::rounded_rect(
            panel_rect,
            [8.0; 4],
            Draw2dColor::Token(Token::SURFACE_SUNKEN),
        )
        .with_stroke(Draw2dColor::Token(Token::OUTLINE_STRONG), border_w),
    );
    scene.push(Draw2dCommand::Text {
        bounds: Rect::new(
            panel_rect.origin.x + 10.0,
            panel_rect.origin.y + 4.0,
            panel_rect.size.x - 20.0,
            SECTION_HEADER_H,
        ),
        text: copy_text("section_keypanel").to_string(),
        font_size: 12.0,
        color: Draw2dColor::Token(Token::ON_SURFACE),
        weight: 600,
        align_x: AlignX::Left,
        align_y: AlignY::Middle,
        elide: Some(ElideMode::End),
        family: None,
        opacity: 1.0,
    });
    scene.push(Draw2dCommand::line(
        Vec2::new(
            panel_rect.origin.x + 1.0,
            panel_rect.origin.y + SECTION_HEADER_H + 4.0,
        ),
        Vec2::new(
            panel_rect.origin.x + panel_rect.size.x - 1.0,
            panel_rect.origin.y + SECTION_HEADER_H + 4.0,
        ),
        Draw2dColor::Token(Token::DIVIDER),
        1.0,
    ));

    let rendered = vm.key_buttons.len().min(MAX_KEYPANEL_BUTTONS);
    if rendered == 0 {
        return 0;
    }
    let rows = rendered.div_ceil(KEY_GRID_COLS).max(1);
    let body_x = panel_rect.origin.x + 8.0;
    let body_y = panel_rect.origin.y + SECTION_HEADER_H + 10.0;
    let body_w = (panel_rect.size.x - 16.0).max(80.0);
    let body_h = (panel_rect.size.y - SECTION_HEADER_H - 18.0).max(60.0);
    let btn_w = ((body_w - KEY_GAP * (KEY_GRID_COLS.saturating_sub(1)) as f32)
        / KEY_GRID_COLS as f32)
        .max(24.0);
    let btn_h = ((body_h - KEY_GAP * (rows.saturating_sub(1)) as f32) / rows as f32).max(28.0);

    for (slot, btn) in vm.key_buttons.iter().take(rendered).enumerate() {
        let col = slot % KEY_GRID_COLS;
        let row = slot / KEY_GRID_COLS;
        let x = body_x + col as f32 * (btn_w + KEY_GAP);
        let y = body_y + row as f32 * (btn_h + KEY_GAP);
        let selected = is_key_selected(vm, btn.key_index);
        let (fill_tok, stroke_tok, state_badge) = key_button_state_tokens(btn, selected);
        let effective_stroke = if selected { Token::PRIMARY } else { stroke_tok };
        let effective_stroke_w = if selected { border_w + 1.0 } else { border_w };

        scene.push(
            Draw2dCommand::rounded_rect(
                Rect::new(x, y, btn_w, btn_h),
                [6.0; 4],
                Draw2dColor::Token(fill_tok),
            )
            .with_stroke(Draw2dColor::Token(effective_stroke), effective_stroke_w),
        );

        let indicator_color = if !btn.online {
            Token::SECONDARY
        } else if btn.talk_active {
            Token::ERROR
        } else if btn.listen_active {
            Token::SUCCESS
        } else if btn.is_partyline {
            Token::ACCENT
        } else {
            Token::OUTLINE
        };
        scene.push(Draw2dCommand::rect(
            Rect::new(x + 2.0, y + 4.0, 4.0, (btn_h - 8.0).max(8.0)),
            Draw2dColor::Token(indicator_color),
        ));

        scene.push(Draw2dCommand::Text {
            bounds: Rect::new(x + 10.0, y + 4.0, (btn_w - 16.0).max(12.0), 16.0),
            text: format!("K{:02} {}", btn.key_index, btn.label),
            font_size: 11.0,
            color: Draw2dColor::Token(Token::ON_SURFACE),
            weight: 600,
            align_x: AlignX::Left,
            align_y: AlignY::Middle,
            elide: Some(ElideMode::End),
            family: None,
            opacity: 1.0,
        });

        let pill_w = (btn_w - 18.0).max(16.0);
        let pill_y = y + (btn_h - 18.0).max(18.0);
        let pill_h = 14.0.min((btn_h - 6.0).max(10.0));
        let talk_fill = if btn.talk_active {
            Token::ERROR
        } else {
            Token::SURFACE
        };
        scene.push(Draw2dCommand::rounded_rect(
            Rect::new(x + 10.0, pill_y, pill_w * 0.46, pill_h),
            [4.0; 4],
            Draw2dColor::Token(talk_fill),
        ));
        let listen_fill = if btn.listen_active {
            Token::SUCCESS
        } else {
            Token::SURFACE
        };
        scene.push(Draw2dCommand::rounded_rect(
            Rect::new(x + 10.0 + pill_w * 0.52, pill_y, pill_w * 0.46, pill_h),
            [4.0; 4],
            Draw2dColor::Token(listen_fill),
        ));

        if !state_badge.is_empty() && btn_h >= 40.0 {
            scene.push(Draw2dCommand::Text {
                bounds: Rect::new(x + 10.0, y + 20.0, (btn_w - 16.0).max(12.0), 14.0),
                text: state_badge.to_string(),
                font_size: 10.0,
                color: Draw2dColor::Token(stroke_tok),
                weight: 400,
                align_x: AlignX::Left,
                align_y: AlignY::Middle,
                elide: Some(ElideMode::End),
                family: None,
                opacity: 1.0,
            });
        }
    }

    rendered
}

fn find_matrix_cell<'a>(
    vm: &'a IntercomKeypanelMatrixViewModel,
    row: usize,
    col: usize,
) -> Option<&'a MatrixCellVm> {
    vm.matrix_cells
        .iter()
        .find(|cell| cell.row_idx == row && cell.col_idx == col)
}

fn push_matrix_section(
    scene: &mut Draw2dScene,
    matrix_rect: Rect,
    border_w: f32,
    vm: &IntercomKeypanelMatrixViewModel,
) -> usize {
    scene.push(
        Draw2dCommand::rounded_rect(
            matrix_rect,
            [8.0; 4],
            Draw2dColor::Token(Token::SURFACE_SUNKEN),
        )
        .with_stroke(Draw2dColor::Token(Token::OUTLINE_STRONG), border_w),
    );
    scene.push(Draw2dCommand::Text {
        bounds: Rect::new(
            matrix_rect.origin.x + 10.0,
            matrix_rect.origin.y + 4.0,
            matrix_rect.size.x * 0.55,
            SECTION_HEADER_H,
        ),
        text: copy_text("section_matrix").to_string(),
        font_size: 12.0,
        color: Draw2dColor::Token(Token::ON_SURFACE),
        weight: 600,
        align_x: AlignX::Left,
        align_y: AlignY::Middle,
        elide: Some(ElideMode::End),
        family: None,
        opacity: 1.0,
    });
    scene.push(Draw2dCommand::Text {
        bounds: Rect::new(
            matrix_rect.origin.x + matrix_rect.size.x * 0.55,
            matrix_rect.origin.y + 4.0,
            matrix_rect.size.x * 0.42,
            SECTION_HEADER_H,
        ),
        text: copy_text("badge_mix_minus").to_string(),
        font_size: 11.0,
        color: Draw2dColor::Token(Token::PRIMARY),
        weight: 400,
        align_x: AlignX::Right,
        align_y: AlignY::Middle,
        elide: Some(ElideMode::End),
        family: None,
        opacity: 1.0,
    });
    scene.push(Draw2dCommand::line(
        Vec2::new(
            matrix_rect.origin.x + 1.0,
            matrix_rect.origin.y + SECTION_HEADER_H + 4.0,
        ),
        Vec2::new(
            matrix_rect.origin.x + matrix_rect.size.x - 1.0,
            matrix_rect.origin.y + SECTION_HEADER_H + 4.0,
        ),
        Draw2dColor::Token(Token::DIVIDER),
        1.0,
    ));

    let dim = effective_matrix_dim(vm);
    if dim == 0 {
        return 0;
    }

    let axis_pad = 24.0;
    let grid_x = matrix_rect.origin.x + 10.0 + axis_pad;
    let grid_y = matrix_rect.origin.y + SECTION_HEADER_H + 10.0 + axis_pad;
    let grid_w = (matrix_rect.size.x - 20.0 - axis_pad).max(64.0);
    let grid_h = (matrix_rect.size.y - SECTION_HEADER_H - 18.0 - axis_pad).max(64.0);
    let cell_w = ((grid_w - MATRIX_GAP * (dim.saturating_sub(1)) as f32) / dim as f32).max(10.0);
    let cell_h = ((grid_h - MATRIX_GAP * (dim.saturating_sub(1)) as f32) / dim as f32).max(10.0);

    for idx in 0..dim {
        let col_x = grid_x + idx as f32 * (cell_w + MATRIX_GAP);
        scene.push(Draw2dCommand::Text {
            bounds: Rect::new(col_x, grid_y - axis_pad + 2.0, cell_w, 18.0),
            text: format!("D{}", idx + 1),
            font_size: 10.0,
            color: Draw2dColor::Token(Token::SECONDARY),
            weight: 600,
            align_x: AlignX::Center,
            align_y: AlignY::Middle,
            elide: Some(ElideMode::End),
            family: None,
            opacity: 1.0,
        });
        let row_y = grid_y + idx as f32 * (cell_h + MATRIX_GAP);
        scene.push(Draw2dCommand::Text {
            bounds: Rect::new(matrix_rect.origin.x + 6.0, row_y, axis_pad - 2.0, cell_h),
            text: format!("S{}", idx + 1),
            font_size: 10.0,
            color: Draw2dColor::Token(Token::SECONDARY),
            weight: 600,
            align_x: AlignX::Center,
            align_y: AlignY::Middle,
            elide: Some(ElideMode::End),
            family: None,
            opacity: 1.0,
        });
    }

    let mut rendered_cells = 0_usize;
    for row in 0..dim {
        for col in 0..dim {
            let x = grid_x + col as f32 * (cell_w + MATRIX_GAP);
            let y = grid_y + row as f32 * (cell_h + MATRIX_GAP);
            let cell = find_matrix_cell(vm, row, col);
            let (active, excluded, gain_norm) = match cell {
                Some(entry) => (
                    entry.active,
                    entry.mix_minus_excluded,
                    clamp_norm(entry.gain_norm),
                ),
                None => (false, row == col, 0.0),
            };
            let fill_tok = if excluded {
                Token::SURFACE
            } else if active {
                Token::PRIMARY_SOFT
            } else {
                Token::SURFACE_RAISED
            };
            let stroke_tok = if excluded {
                Token::OUTLINE_STRONG
            } else if active {
                Token::PRIMARY
            } else {
                Token::OUTLINE
            };
            scene.push(
                Draw2dCommand::rounded_rect(
                    Rect::new(x, y, cell_w, cell_h),
                    [4.0; 4],
                    Draw2dColor::Token(fill_tok),
                )
                .with_stroke(Draw2dColor::Token(stroke_tok), border_w),
            );
            if excluded {
                scene.push(Draw2dCommand::line(
                    Vec2::new(x + 3.0, y + 3.0),
                    Vec2::new(x + cell_w - 3.0, y + cell_h - 3.0),
                    Draw2dColor::Token(Token::DIVIDER),
                    1.0,
                ));
            } else if active {
                let bar_h = ((cell_h - 6.0) * gain_norm).max(2.0);
                scene.push(Draw2dCommand::rect(
                    Rect::new(
                        x + 3.0,
                        y + cell_h - 3.0 - bar_h,
                        (cell_w - 6.0).max(2.0),
                        bar_h,
                    ),
                    Draw2dColor::Token(Token::PRIMARY),
                ));
            }
            rendered_cells += 1;
        }
    }

    rendered_cells
}

pub fn render_intercom_keypanel_matrix_scene(
    scene: &mut Draw2dScene,
    width: f32,
    height: f32,
    theme_id: DawThemeId,
    tokens: &StudioThemeTokens,
    vm: &IntercomKeypanelMatrixViewModel,
) -> IntercomKeypanelRenderStats {
    let before = scene.len();
    let effective_tokens = resolve_tokens(theme_id, tokens);
    let border_w = border_width_for_theme(theme_id, effective_tokens);
    let w = sanitize_extent(width, 1080.0);
    let h = sanitize_extent(height, 720.0);

    scene.push(
        Draw2dCommand::rect(
            Rect::new(0.0, 0.0, w, h),
            Draw2dColor::Token(Token::SURFACE),
        )
        .with_stroke(Draw2dColor::Token(Token::NONE), 0.0),
    );

    push_header_section(scene, w, border_w, effective_tokens.id, vm);

    let partyline_y = OUTER_PAD + HEADER_HEIGHT + SECTION_GAP;
    push_partyline_strip(scene, partyline_y, w, border_w, vm);

    let body_y = partyline_y + PARTYLINE_HEIGHT + SECTION_GAP;
    let body_h = (h - body_y - OUTER_PAD).max(180.0);
    let inner_w = (w - OUTER_PAD * 2.0).max(240.0);
    let keypanel_w = ((inner_w - SECTION_GAP) * 0.56).max(140.0);
    let matrix_w = (inner_w - SECTION_GAP - keypanel_w).max(120.0);

    let keypanel_rect = Rect::new(OUTER_PAD, body_y, keypanel_w, body_h);
    let matrix_rect = Rect::new(
        OUTER_PAD + keypanel_w + SECTION_GAP,
        body_y,
        matrix_w,
        body_h,
    );

    let rendered_keys = push_keypanel_section(scene, keypanel_rect, border_w, vm);
    let rendered_cells = push_matrix_section(scene, matrix_rect, border_w, vm);

    let primitive_count = scene.len().saturating_sub(before);
    IntercomKeypanelRenderStats {
        primitive_count,
        within_budget: primitive_count <= INTERCOM_KEYPANEL_UI_MAX_PRIMITIVES,
        rendered_keys,
        rendered_cells,
    }
}
