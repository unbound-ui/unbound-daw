use unbound_daw_core::adaptive_layout_solver::{SolvedWorkspaceGrid, snap_hidpi_px};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::state::{MAX_PALETTE_VISIBLE_RESULTS, QuickCommandPaletteState};
use super::{
    COPY_PALETTE_EMPTY_ZH, COPY_PALETTE_FOOTER_HINT_ZH, COPY_PALETTE_PLACEHOLDER_ZH,
    COPY_PALETTE_TITLE_ZH,
};

#[derive(Debug, Clone, PartialEq)]
pub struct PaletteViewMetrics {
    pub modal_rect: Rect,
    pub visible_rows: usize,
}

#[must_use]
pub fn elide_title_ellipsis(title: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = title.chars().count();
    if count <= max_chars {
        return title.to_owned();
    }
    if max_chars == 1 {
        return "…".to_owned();
    }
    let prefix: String = title.chars().take(max_chars - 1).collect();
    format!("{prefix}…")
}

fn bounded_rect(x: f32, y: f32, w: f32, h: f32, bounds: Rect) -> Rect {
    let cx = x.clamp(bounds.origin.x, bounds.origin.x + bounds.size.x);
    let cy = y.clamp(bounds.origin.y, bounds.origin.y + bounds.size.y);
    let max_w = (bounds.origin.x + bounds.size.x - cx).max(0.0);
    let max_h = (bounds.origin.y + bounds.size.y - cy).max(0.0);
    Rect::new(cx, cy, w.clamp(0.0, max_w), h.clamp(0.0, max_h))
}

#[must_use]
pub fn build_palette_modal_commands(
    state: &QuickCommandPaletteState,
    grid: &SolvedWorkspaceGrid,
) -> (Vec<Draw2dCommand>, PaletteViewMetrics) {
    if !state.is_open {
        return (
            Vec::new(),
            PaletteViewMetrics {
                modal_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
                visible_rows: 0,
            },
        );
    }

    let vp = Rect::new(
        0.0,
        0.0,
        grid.viewport_rect.width,
        grid.viewport_rect.height,
    );
    let scale = grid.scale_factor;
    let modal_w = snap_hidpi_px(
        (vp.size.x * 0.46).clamp(320.0_f32.min(vp.size.x - 24.0), 680.0),
        scale,
    );
    let visible_rows = state.hits.len().min(MAX_PALETTE_VISIBLE_RESULTS);
    let row_h = snap_hidpi_px(34.0, scale);
    let header_h = snap_hidpi_px(36.0, scale);
    let input_h = snap_hidpi_px(36.0, scale);
    let footer_h = snap_hidpi_px(28.0, scale);
    let list_h = if visible_rows == 0 {
        snap_hidpi_px(48.0, scale)
    } else {
        snap_hidpi_px(visible_rows as f32 * (row_h + 4.0), scale)
    };
    let modal_h = snap_hidpi_px(
        (header_h + input_h + list_h + footer_h + 28.0).min((vp.size.y - 32.0).max(120.0)),
        scale,
    );
    let modal_x = snap_hidpi_px(((vp.size.x - modal_w) * 0.5).max(0.0), scale);
    let modal_y = snap_hidpi_px(
        (grid.top_bar_rect.height + 24.0).min((vp.size.y - modal_h - 12.0).max(0.0)),
        scale,
    );
    let modal_rect = bounded_rect(modal_x, modal_y, modal_w, modal_h, vp);

    let mut cmds = Vec::with_capacity(64);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: modal_rect,
        radii: [10.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::ACCENT),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let pad = snap_hidpi_px(12.0, scale);
    let inner_w = (modal_rect.size.x - pad * 2.0).max(0.0);

    cmds.push(Draw2dCommand::text(
        bounded_rect(
            modal_rect.origin.x + pad,
            modal_rect.origin.y + 10.0,
            inner_w,
            20.0,
            modal_rect,
        ),
        COPY_PALETTE_TITLE_ZH,
        14.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let input_rect = bounded_rect(
        modal_rect.origin.x + pad,
        modal_rect.origin.y + header_h,
        inner_w,
        input_h,
        modal_rect,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: input_rect,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let query_display = if state.query.trim().is_empty() {
        COPY_PALETTE_PLACEHOLDER_ZH.to_owned()
    } else {
        elide_title_ellipsis(&state.query, 40)
    };
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            input_rect.origin.x + 10.0,
            input_rect.origin.y + 9.0,
            (input_rect.size.x - 20.0).max(0.0),
            18.0,
            input_rect,
        ),
        query_display,
        12.0,
        Draw2dColor::Token(if state.query.trim().is_empty() {
            Token::TEXT_SECONDARY
        } else {
            Token::TEXT_PRIMARY
        }),
    ));

    let mut row_y = snap_hidpi_px(input_rect.origin.y + input_rect.size.y + 8.0, scale);
    let footer_y = snap_hidpi_px(
        (modal_rect.origin.y + modal_rect.size.y - footer_h - 6.0).max(row_y),
        scale,
    );

    if visible_rows == 0 {
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                modal_rect.origin.x + pad + 8.0,
                row_y + 12.0,
                (inner_w - 16.0).max(0.0),
                20.0,
                modal_rect,
            ),
            COPY_PALETTE_EMPTY_ZH,
            12.0,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ));
    } else {
        let max_title_chars = ((inner_w - 190.0) / 13.0).clamp(8.0, 28.0) as usize;
        for (idx, hit) in state.hits.iter().take(visible_rows).enumerate() {
            if row_y + row_h > footer_y {
                break;
            }
            let row_rect =
                bounded_rect(modal_rect.origin.x + pad, row_y, inner_w, row_h, modal_rect);
            let selected = idx == state.selected_index;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: row_rect,
                radii: [6.0; 4],
                fill: Draw2dColor::Token(if selected {
                    Token::ACCENT_SOFT
                } else {
                    Token::SURFACE
                }),
                stroke: Draw2dColor::Token(if selected {
                    Token::ACCENT
                } else {
                    Token::CARD_BORDER
                }),
                stroke_width: if selected { 1.5 } else { 1.0 },
                opacity: 1.0,
            });

            let title_text = elide_title_ellipsis(&hit.title_zh, max_title_chars);
            cmds.push(Draw2dCommand::text(
                bounded_rect(
                    row_rect.origin.x + 10.0,
                    row_rect.origin.y + 8.0,
                    (row_rect.size.x - 170.0).max(40.0),
                    18.0,
                    row_rect,
                ),
                title_text,
                12.0,
                Draw2dColor::Token(Token::TEXT_PRIMARY),
            ));

            let cat_x = (row_rect.origin.x + row_rect.size.x - 156.0).max(row_rect.origin.x + 10.0);
            cmds.push(Draw2dCommand::text(
                bounded_rect(cat_x, row_rect.origin.y + 8.0, 82.0, 18.0, row_rect),
                elide_title_ellipsis(&hit.category_zh, 6),
                11.0,
                Draw2dColor::Token(Token::TEXT_SECONDARY),
            ));

            if !hit.shortcut_hint.is_empty() {
                let sc_x =
                    (row_rect.origin.x + row_rect.size.x - 72.0).max(row_rect.origin.x + 10.0);
                cmds.push(Draw2dCommand::text(
                    bounded_rect(sc_x, row_rect.origin.y + 8.0, 64.0, 18.0, row_rect),
                    hit.shortcut_hint.clone(),
                    11.0,
                    Draw2dColor::Token(Token::ACCENT),
                ));
            }

            row_y = snap_hidpi_px(row_y + row_h + 4.0, scale);
        }
    }

    cmds.push(Draw2dCommand::text(
        bounded_rect(
            modal_rect.origin.x + pad,
            footer_y + 4.0,
            inner_w,
            18.0,
            modal_rect,
        ),
        COPY_PALETTE_FOOTER_HINT_ZH,
        11.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));

    (
        cmds,
        PaletteViewMetrics {
            modal_rect,
            visible_rows,
        },
    )
}
