use unbound_daw_core::bus_matrix_routing_model::{BusKind, BusNodeId, RoutingTapPoint};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{AlignX, AlignY, Draw2dColor, Draw2dCommand, ElideMode};

use crate::views::bus_matrix_routing_ui::copy::{
    COPY_BADGE_DISABLED, COPY_BADGE_MASTER, COPY_BADGE_MUTE, COPY_BADGE_PHASE, COPY_BADGE_SOLO,
    COPY_BADGE_SOLO_SAFE, COPY_COL_LATENCY, COPY_COL_LAYER, COPY_COL_SOURCE, COPY_FILTER_ALL,
    COPY_INSPECTOR_EMPTY, COPY_THEME_DARK, COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT,
    COPY_THEME_WARM_ANALOG, bus_kind_short_label, format_cell_gain, format_header_metrics,
    format_inspector_edge, format_latency_compact, format_layer_badge, format_primitive_badge,
    tap_point_short_label,
};
use crate::views::bus_matrix_routing_ui::state::{
    BUS_MATRIX_MAX_PRIMITIVES, BusMatrixFilterKind, BusMatrixRenderStats, BusMatrixRoutingUiState,
    BusMatrixUiAction, MatrixCellCoord,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const TOOLBAR_HEIGHT: f32 = 40.0;
const COLUMN_HEADER_HEIGHT: f32 = 46.0;
const INSPECTOR_HEIGHT: f32 = 44.0;
const ROW_HEADER_WIDTH: f32 = 196.0;
const LATENCY_COL_WIDTH: f32 = 104.0;
const MIN_ROW_HEIGHT: f32 = 34.0;
const MAX_ROW_HEIGHT: f32 = 46.0;
const CELL_GAP: f32 = 3.0;
const OUTER_PAD: f32 = 10.0;

#[derive(Debug, Clone, Default)]
pub struct MatrixHitRegions {
    pub width: f32,
    pub height: f32,
    pub cell_rects: Vec<(BusNodeId, BusNodeId, Rect)>,
    pub mute_rects: Vec<(BusNodeId, Rect)>,
    pub solo_rects: Vec<(BusNodeId, Rect)>,
    pub filter_pills: Vec<(BusMatrixFilterKind, Rect)>,
    pub theme_pills: Vec<(DawThemeId, Rect)>,
}

fn push_cmd(commands: &mut Vec<Draw2dCommand>, cmd: Draw2dCommand, truncated: &mut bool) -> bool {
    if commands.len() >= BUS_MATRIX_MAX_PRIMITIVES {
        *truncated = true;
        return false;
    }
    commands.push(cmd);
    true
}

const fn theme_label(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM_ANALOG,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

const fn filter_label(filter: BusMatrixFilterKind) -> &'static str {
    match filter {
        BusMatrixFilterKind::All => COPY_FILTER_ALL,
        BusMatrixFilterKind::Kind(kind) => bus_kind_short_label(kind),
    }
}

const fn bus_kind_accent_token(kind: BusKind) -> Token {
    match kind {
        BusKind::Track => Token::PRIMARY,
        BusKind::SubGroup => Token::SECONDARY,
        BusKind::AuxFx => Token::ACCENT,
        BusKind::Sidechain => Token::WARNING,
        BusKind::Master => Token::SUCCESS,
    }
}

const fn tap_point_token(tap: RoutingTapPoint) -> Token {
    match tap {
        RoutingTapPoint::PreFader => Token::WARNING,
        RoutingTapPoint::PostFader => Token::PRIMARY,
        RoutingTapPoint::PostFx => Token::ACCENT,
    }
}

fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

pub fn build_bus_matrix_draw_commands(
    state: &BusMatrixRoutingUiState,
    width_px: f32,
    height_px: f32,
) -> (Vec<Draw2dCommand>, MatrixHitRegions, BusMatrixRenderStats) {
    let width = width_px.max(640.0);
    let height = height_px.max(360.0);
    let theme_tokens = StudioThemeTokens::for_theme(state.theme_id);
    let _min_contrast = theme_tokens.id.min_body_contrast_ratio();

    let mut commands = Vec::with_capacity(512);
    let mut regions = MatrixHitRegions {
        width,
        height,
        ..MatrixHitRegions::default()
    };
    let mut truncated = false;

    let full_rect = Rect::new(0.0, 0.0, width, height);
    let _ = push_cmd(
        &mut commands,
        Draw2dCommand::rounded_rect(
            full_rect,
            [8.0; 4],
            Draw2dColor::Token(Token::WORKSPACE_SURFACE),
        )
        .with_stroke(Draw2dColor::Token(Token::OUTLINE), 1.0),
        &mut truncated,
    );

    let toolbar_rect = Rect::new(
        OUTER_PAD,
        OUTER_PAD,
        width - OUTER_PAD * 2.0,
        TOOLBAR_HEIGHT,
    );
    let _ = push_cmd(
        &mut commands,
        Draw2dCommand::rounded_rect(toolbar_rect, [6.0; 4], Draw2dColor::Token(Token::HEADER_BG))
            .with_stroke(Draw2dColor::Token(Token::CARD_BORDER), 1.0),
        &mut truncated,
    );

    let mut pill_x = toolbar_rect.origin.x + 8.0;
    let pill_y = toolbar_rect.origin.y + 8.0;
    let pill_h = 24.0;
    for filter in BusMatrixFilterKind::ALL_OPTIONS {
        let label = filter_label(filter);
        let pill_w = (label.chars().count() as f32 * 12.0 + 18.0).max(52.0);
        let pill_rect = Rect::new(pill_x, pill_y, pill_w, pill_h);
        let active = state.kind_filter == filter;
        let fill = if active {
            Draw2dColor::Token(Token::NAV_SELECTED)
        } else {
            Draw2dColor::Token(Token::CONTROL_FILL)
        };
        let stroke = if active {
            Draw2dColor::Token(Token::PRIMARY)
        } else {
            Draw2dColor::Token(Token::CONTROL_STROKE)
        };
        let text_color = if active {
            Draw2dColor::Token(Token::ON_SELECTION)
        } else {
            Draw2dColor::Token(Token::TEXT_SECONDARY)
        };
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::rounded_rect(pill_rect, [4.0; 4], fill).with_stroke(stroke, 1.0),
            &mut truncated,
        );
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::text(pill_rect, label, 11.0, text_color)
                .with_align(AlignX::Center, AlignY::Middle)
                .with_weight(if active { 600 } else { 500 }),
            &mut truncated,
        );
        regions.filter_pills.push((filter, pill_rect));
        pill_x += pill_w + 6.0;
    }

    let mut theme_x = toolbar_rect.origin.x + toolbar_rect.size.x - 8.0;
    for theme in DawThemeId::ALL.into_iter().rev() {
        let label = theme_label(theme);
        let pill_w = (label.chars().count() as f32 * 11.5 + 16.0).max(46.0);
        theme_x -= pill_w;
        if theme_x <= pill_x + 12.0 {
            break;
        }
        let pill_rect = Rect::new(theme_x, pill_y, pill_w, pill_h);
        let active = state.theme_id == theme;
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::rounded_rect(
                pill_rect,
                [4.0; 4],
                if active {
                    Draw2dColor::Token(Token::ACCENT_SOFT)
                } else {
                    Draw2dColor::Token(Token::SURFACE_SUNKEN)
                },
            )
            .with_stroke(
                if active {
                    Draw2dColor::Token(Token::ACCENT)
                } else {
                    Draw2dColor::Token(Token::DIVIDER)
                },
                1.0,
            ),
            &mut truncated,
        );
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::text(
                pill_rect,
                label,
                10.5,
                if active {
                    Draw2dColor::Token(Token::ON_SURFACE)
                } else {
                    Draw2dColor::Token(Token::TEXT_SECONDARY)
                },
            )
            .with_align(AlignX::Center, AlignY::Middle),
            &mut truncated,
        );
        regions.theme_pills.push((theme, pill_rect));
        theme_x -= 4.0;
    }

    let sources = state.visible_source_nodes();
    let targets = state.visible_target_nodes();

    let matrix_top = toolbar_rect.origin.y + toolbar_rect.size.y + 8.0;
    let matrix_bottom = height - OUTER_PAD - INSPECTOR_HEIGHT - 8.0;
    let available_h = (matrix_bottom - matrix_top - COLUMN_HEADER_HEIGHT).max(60.0);
    let available_w = (width - OUTER_PAD * 2.0 - ROW_HEADER_WIDTH - LATENCY_COL_WIDTH).max(120.0);

    let max_cols = targets.len().max(1);
    let col_w =
        ((available_w - CELL_GAP * (max_cols as f32 + 1.0)) / max_cols as f32).clamp(62.0, 128.0);
    let visible_cols = targets
        .len()
        .min(((available_w / (col_w + CELL_GAP)).floor() as usize).max(1));

    let row_count_raw = sources.len().max(1);
    let ideal_row_h = (available_h - CELL_GAP * (row_count_raw as f32)) / row_count_raw as f32;
    let row_h = ideal_row_h.clamp(MIN_ROW_HEIGHT, MAX_ROW_HEIGHT);
    let visible_rows = sources
        .len()
        .min(((available_h / (row_h + CELL_GAP)).floor() as usize).max(1));

    let matrix_rect = Rect::new(
        OUTER_PAD,
        matrix_top,
        width - OUTER_PAD * 2.0,
        (matrix_bottom - matrix_top).max(COLUMN_HEADER_HEIGHT + MIN_ROW_HEIGHT),
    );
    let _ = push_cmd(
        &mut commands,
        Draw2dCommand::rounded_rect(
            matrix_rect,
            [6.0; 4],
            Draw2dColor::Token(Token::CANVAS_BACKDROP),
        )
        .with_stroke(Draw2dColor::Token(Token::CARD_BORDER), 1.0),
        &mut truncated,
    );

    let source_hdr_rect = Rect::new(
        matrix_rect.origin.x + 1.0,
        matrix_rect.origin.y + 1.0,
        ROW_HEADER_WIDTH - 2.0,
        COLUMN_HEADER_HEIGHT - 2.0,
    );
    let _ = push_cmd(
        &mut commands,
        Draw2dCommand::rect(source_hdr_rect, Draw2dColor::Token(Token::SURFACE_RAISED)),
        &mut truncated,
    );
    let _ = push_cmd(
        &mut commands,
        Draw2dCommand::text(
            Rect::new(
                source_hdr_rect.origin.x + 10.0,
                source_hdr_rect.origin.y,
                source_hdr_rect.size.x - 16.0,
                source_hdr_rect.size.y,
            ),
            COPY_COL_SOURCE,
            11.5,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        )
        .with_align(AlignX::Left, AlignY::Middle)
        .with_weight(600),
        &mut truncated,
    );

    let grid_x0 = matrix_rect.origin.x + ROW_HEADER_WIDTH;
    for (col_idx, target) in targets.iter().take(visible_cols).enumerate() {
        let cx = grid_x0 + CELL_GAP + col_idx as f32 * (col_w + CELL_GAP);
        let hdr_rect = Rect::new(
            cx,
            matrix_rect.origin.y + 2.0,
            col_w,
            COLUMN_HEADER_HEIGHT - 4.0,
        );
        let accent_tok = bus_kind_accent_token(target.kind);
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::rounded_rect(
                hdr_rect,
                [4.0; 4],
                Draw2dColor::Token(Token::SURFACE_RAISED),
            )
            .with_stroke(Draw2dColor::Token(Token::DIVIDER), 1.0),
            &mut truncated,
        );
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::rect(
                Rect::new(hdr_rect.origin.x, hdr_rect.origin.y, hdr_rect.size.x, 3.0),
                Draw2dColor::Token(accent_tok),
            ),
            &mut truncated,
        );
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::text(
                Rect::new(
                    hdr_rect.origin.x + 4.0,
                    hdr_rect.origin.y + 5.0,
                    hdr_rect.size.x - 8.0,
                    18.0,
                ),
                &target.name,
                11.0,
                Draw2dColor::Token(Token::TEXT_PRIMARY),
            )
            .with_align(AlignX::Center, AlignY::Middle)
            .with_weight(600)
            .with_elide(Some(ElideMode::End)),
            &mut truncated,
        );
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::text(
                Rect::new(
                    hdr_rect.origin.x + 4.0,
                    hdr_rect.origin.y + 23.0,
                    hdr_rect.size.x - 8.0,
                    16.0,
                ),
                bus_kind_short_label(target.kind),
                9.5,
                Draw2dColor::Token(Token::TEXT_SECONDARY),
            )
            .with_align(AlignX::Center, AlignY::Middle)
            .with_elide(Some(ElideMode::End)),
            &mut truncated,
        );
    }

    let lat_hdr_x = matrix_rect.origin.x + matrix_rect.size.x - LATENCY_COL_WIDTH;
    let lat_hdr_rect = Rect::new(
        lat_hdr_x,
        matrix_rect.origin.y + 1.0,
        LATENCY_COL_WIDTH - 1.0,
        COLUMN_HEADER_HEIGHT - 2.0,
    );
    let _ = push_cmd(
        &mut commands,
        Draw2dCommand::rect(lat_hdr_rect, Draw2dColor::Token(Token::SURFACE_RAISED)),
        &mut truncated,
    );
    let _ = push_cmd(
        &mut commands,
        Draw2dCommand::text(
            lat_hdr_rect,
            COPY_COL_LATENCY,
            11.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        )
        .with_align(AlignX::Center, AlignY::Middle)
        .with_weight(600),
        &mut truncated,
    );

    let _ = push_cmd(
        &mut commands,
        Draw2dCommand::line(
            Vec2::new(
                matrix_rect.origin.x,
                matrix_rect.origin.y + COLUMN_HEADER_HEIGHT,
            ),
            Vec2::new(
                matrix_rect.origin.x + matrix_rect.size.x,
                matrix_rect.origin.y + COLUMN_HEADER_HEIGHT,
            ),
            Draw2dColor::Token(Token::OUTLINE),
            1.0,
        ),
        &mut truncated,
    );

    let mut active_edges_drawn = 0usize;
    let body_y0 = matrix_rect.origin.y + COLUMN_HEADER_HEIGHT + CELL_GAP;

    for (row_idx, source) in sources.iter().take(visible_rows).enumerate() {
        if truncated {
            break;
        }
        let ry = body_y0 + row_idx as f32 * (row_h + CELL_GAP);
        let row_bg = if row_idx % 2 == 0 {
            Draw2dColor::Token(Token::SURFACE)
        } else {
            Draw2dColor::Token(Token::SURFACE_SUNKEN)
        };
        let row_hdr = Rect::new(
            matrix_rect.origin.x + 2.0,
            ry,
            ROW_HEADER_WIDTH - 4.0,
            row_h,
        );
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::rounded_rect(row_hdr, [4.0; 4], row_bg)
                .with_stroke(Draw2dColor::Token(Token::DIVIDER), 1.0),
            &mut truncated,
        );
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::rect(
                Rect::new(
                    row_hdr.origin.x,
                    row_hdr.origin.y + 4.0,
                    4.0,
                    row_hdr.size.y - 8.0,
                ),
                Draw2dColor::Token(bus_kind_accent_token(source.kind)),
            ),
            &mut truncated,
        );
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::text(
                Rect::new(
                    row_hdr.origin.x + 10.0,
                    row_hdr.origin.y,
                    92.0,
                    row_hdr.size.y,
                ),
                &source.name,
                11.5,
                Draw2dColor::Token(Token::TEXT_PRIMARY),
            )
            .with_align(AlignX::Left, AlignY::Middle)
            .with_weight(500)
            .with_elide(Some(ElideMode::End)),
            &mut truncated,
        );

        let btn_y = row_hdr.origin.y + (row_hdr.size.y - 20.0) * 0.5;
        let mute_rect = Rect::new(row_hdr.origin.x + row_hdr.size.x - 68.0, btn_y, 20.0, 20.0);
        let solo_rect = Rect::new(row_hdr.origin.x + row_hdr.size.x - 45.0, btn_y, 20.0, 20.0);
        let flag_rect = Rect::new(row_hdr.origin.x + row_hdr.size.x - 22.0, btn_y, 18.0, 20.0);

        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::rounded_rect(
                mute_rect,
                [3.0; 4],
                if source.muted {
                    Draw2dColor::Token(Token::ERROR_SOFT)
                } else {
                    Draw2dColor::Token(Token::CONTROL_FILL)
                },
            )
            .with_stroke(
                if source.muted {
                    Draw2dColor::Token(Token::ERROR)
                } else {
                    Draw2dColor::Token(Token::CONTROL_STROKE)
                },
                1.0,
            ),
            &mut truncated,
        );
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::text(
                mute_rect,
                COPY_BADGE_MUTE,
                9.5,
                if source.muted {
                    Draw2dColor::Token(Token::ERROR)
                } else {
                    Draw2dColor::Token(Token::TEXT_SECONDARY)
                },
            )
            .with_align(AlignX::Center, AlignY::Middle),
            &mut truncated,
        );
        regions.mute_rects.push((source.id, mute_rect));

        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::rounded_rect(
                solo_rect,
                [3.0; 4],
                if source.solo {
                    Draw2dColor::Token(Token::WARNING_SOFT)
                } else {
                    Draw2dColor::Token(Token::CONTROL_FILL)
                },
            )
            .with_stroke(
                if source.solo {
                    Draw2dColor::Token(Token::WARNING)
                } else {
                    Draw2dColor::Token(Token::CONTROL_STROKE)
                },
                1.0,
            ),
            &mut truncated,
        );
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::text(
                solo_rect,
                COPY_BADGE_SOLO,
                9.5,
                if source.solo {
                    Draw2dColor::Token(Token::WARNING)
                } else {
                    Draw2dColor::Token(Token::TEXT_SECONDARY)
                },
            )
            .with_align(AlignX::Center, AlignY::Middle),
            &mut truncated,
        );
        regions.solo_rects.push((source.id, solo_rect));

        if source.solo_safe {
            let _ = push_cmd(
                &mut commands,
                Draw2dCommand::text(
                    flag_rect,
                    COPY_BADGE_SOLO_SAFE,
                    9.0,
                    Draw2dColor::Token(Token::SUCCESS),
                )
                .with_align(AlignX::Center, AlignY::Middle),
                &mut truncated,
            );
        } else if matches!(source.kind, BusKind::Master) {
            let _ = push_cmd(
                &mut commands,
                Draw2dCommand::text(
                    flag_rect,
                    COPY_BADGE_MASTER,
                    9.0,
                    Draw2dColor::Token(Token::ACCENT),
                )
                .with_align(AlignX::Center, AlignY::Middle),
                &mut truncated,
            );
        }

        for (col_idx, target) in targets.iter().take(visible_cols).enumerate() {
            if truncated {
                break;
            }
            let cx = grid_x0 + CELL_GAP + col_idx as f32 * (col_w + CELL_GAP);
            let cell_rect = Rect::new(cx, ry, col_w, row_h);
            let coord = MatrixCellCoord {
                source: source.id,
                target: target.id,
            };
            let is_selected = state.selected_cell == Some(coord);
            let is_hovered = state.hovered_cell == Some(coord);
            let is_diagonal = source.id == target.id;
            let is_master_source = matches!(source.kind, BusKind::Master);
            let edge_opt = state
                .find_edge(source.id, target.id)
                .filter(|edge| state.tap_filter.matches(edge.tap_point));

            let (cell_fill, cell_stroke) = if is_diagonal || is_master_source {
                (
                    Draw2dColor::Token(Token::DISABLED),
                    Draw2dColor::Token(Token::DIVIDER),
                )
            } else if let Some(edge) = edge_opt {
                if edge.enabled {
                    (
                        Draw2dColor::Token(Token::PRIMARY_SOFT),
                        Draw2dColor::Token(tap_point_token(edge.tap_point)),
                    )
                } else {
                    (
                        Draw2dColor::Token(Token::SURFACE_RAISED),
                        Draw2dColor::Token(Token::OUTLINE),
                    )
                }
            } else if is_hovered {
                (
                    Draw2dColor::Token(Token::HOVER),
                    Draw2dColor::Token(Token::OUTLINE_STRONG),
                )
            } else {
                (row_bg, Draw2dColor::Token(Token::GRID))
            };

            let stroke_color = if is_selected {
                Draw2dColor::Token(Token::FOCUS_RING)
            } else {
                cell_stroke
            };
            let stroke_w = if is_selected { 2.0 } else { 1.0 };

            let _ = push_cmd(
                &mut commands,
                Draw2dCommand::rounded_rect(cell_rect, [4.0; 4], cell_fill)
                    .with_stroke(stroke_color, stroke_w),
                &mut truncated,
            );

            if let Some(edge) = edge_opt {
                if edge.enabled {
                    active_edges_drawn += 1;
                    let norm = ((edge.gain_db + 96.0) / 120.0).clamp(0.06, 1.0) as f32;
                    let bar_w = (cell_rect.size.x - 10.0) * norm;
                    let bar_rect = Rect::new(
                        cell_rect.origin.x + 5.0,
                        cell_rect.origin.y + cell_rect.size.y - 7.0,
                        bar_w,
                        3.5,
                    );
                    let _ = push_cmd(
                        &mut commands,
                        Draw2dCommand::rounded_rect(
                            bar_rect,
                            [1.5; 4],
                            Draw2dColor::Token(tap_point_token(edge.tap_point)),
                        ),
                        &mut truncated,
                    );
                }
                let gain_label = format_cell_gain(edge.gain_db);
                let _ = push_cmd(
                    &mut commands,
                    Draw2dCommand::text(
                        Rect::new(
                            cell_rect.origin.x + 4.0,
                            cell_rect.origin.y + 3.0,
                            cell_rect.size.x - 24.0,
                            cell_rect.size.y - 11.0,
                        ),
                        &gain_label,
                        10.5,
                        if edge.enabled {
                            Draw2dColor::Token(Token::TEXT_PRIMARY)
                        } else {
                            Draw2dColor::Token(Token::TEXT_DISABLED)
                        },
                    )
                    .with_align(AlignX::Left, AlignY::Middle)
                    .with_weight(if edge.enabled { 600 } else { 400 }),
                    &mut truncated,
                );
                let badge = if !edge.enabled {
                    COPY_BADGE_DISABLED
                } else if edge.phase_invert {
                    COPY_BADGE_PHASE
                } else {
                    tap_point_short_label(edge.tap_point)
                };
                let badge_color = if !edge.enabled {
                    Draw2dColor::Token(Token::TEXT_DISABLED)
                } else if edge.phase_invert {
                    Draw2dColor::Token(Token::ERROR)
                } else {
                    Draw2dColor::Token(tap_point_token(edge.tap_point))
                };
                let _ = push_cmd(
                    &mut commands,
                    Draw2dCommand::text(
                        Rect::new(
                            cell_rect.origin.x + cell_rect.size.x - 19.0,
                            cell_rect.origin.y + 3.0,
                            15.0,
                            cell_rect.size.y - 11.0,
                        ),
                        badge,
                        9.5,
                        badge_color,
                    )
                    .with_align(AlignX::Center, AlignY::Middle)
                    .with_weight(600),
                    &mut truncated,
                );
            }

            if !is_diagonal && !is_master_source {
                regions.cell_rects.push((source.id, target.id, cell_rect));
            }
        }

        let cum_latency = state.node_cumulative_latency(source.id);
        let layer_text = state
            .node_layer_index(source.id)
            .map(format_layer_badge)
            .unwrap_or_else(|| COPY_COL_LAYER.to_owned());
        let lat_rect = Rect::new(lat_hdr_x + 2.0, ry, LATENCY_COL_WIDTH - 4.0, row_h);
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::rounded_rect(lat_rect, [4.0; 4], Draw2dColor::Token(Token::CODE_BG)),
            &mut truncated,
        );
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::text(
                Rect::new(
                    lat_rect.origin.x + 4.0,
                    lat_rect.origin.y + 2.0,
                    lat_rect.size.x - 8.0,
                    16.0,
                ),
                format_latency_compact(cum_latency),
                10.5,
                Draw2dColor::Token(Token::CODE_TEXT),
            )
            .with_align(AlignX::Center, AlignY::Middle)
            .with_weight(600),
            &mut truncated,
        );
        let _ = push_cmd(
            &mut commands,
            Draw2dCommand::text(
                Rect::new(
                    lat_rect.origin.x + 4.0,
                    lat_rect.origin.y + 17.0,
                    lat_rect.size.x - 8.0,
                    14.0,
                ),
                layer_text,
                9.5,
                Draw2dColor::Token(Token::TEXT_SECONDARY),
            )
            .with_align(AlignX::Center, AlignY::Middle),
            &mut truncated,
        );
    }

    let inspector_rect = Rect::new(
        OUTER_PAD,
        height - OUTER_PAD - INSPECTOR_HEIGHT,
        width - OUTER_PAD * 2.0,
        INSPECTOR_HEIGHT,
    );
    let _ = push_cmd(
        &mut commands,
        Draw2dCommand::rounded_rect(
            inspector_rect,
            [6.0; 4],
            Draw2dColor::Token(Token::STATUS_BAR_SURFACE),
        )
        .with_stroke(
            if state.last_error.is_some() {
                Draw2dColor::Token(Token::ERROR)
            } else {
                Draw2dColor::Token(Token::CARD_BORDER)
            },
            1.0,
        ),
        &mut truncated,
    );

    let inspector_text = if let Some(edge_id) = state.selected_edge_id {
        if let Some(edge) = state.graph.edge(edge_id) {
            let src_name = state
                .graph
                .node(edge.source)
                .map(|n| n.name.as_str())
                .unwrap_or("未知源");
            let dst_name = state
                .graph
                .node(edge.target)
                .map(|n| n.name.as_str())
                .unwrap_or("未知目标");
            format_inspector_edge(
                src_name,
                dst_name,
                edge.gain_db,
                edge.pan,
                edge.tap_point,
                edge.phase_invert,
                edge.enabled,
            )
        } else {
            COPY_INSPECTOR_EMPTY.to_owned()
        }
    } else if let Some(err) = &state.last_error {
        err.clone()
    } else {
        let metrics = format_header_metrics(
            state.graph.nodes().len(),
            state.active_edge_count(),
            state.layer_count(),
            state.max_cumulative_latency(),
            state.sample_rate_hz,
        );
        format!("{} · {metrics}", state.status_message)
    };

    let _ = push_cmd(
        &mut commands,
        Draw2dCommand::text(
            Rect::new(
                inspector_rect.origin.x + 12.0,
                inspector_rect.origin.y + 4.0,
                inspector_rect.size.x - 148.0,
                inspector_rect.size.y - 8.0,
            ),
            inspector_text,
            11.0,
            if state.last_error.is_some() {
                Draw2dColor::Token(Token::ERROR)
            } else {
                Draw2dColor::Token(Token::TEXT_PRIMARY)
            },
        )
        .with_align(AlignX::Left, AlignY::Middle)
        .with_elide(Some(ElideMode::End)),
        &mut truncated,
    );

    let budget_text =
        format_primitive_badge(commands.len().saturating_add(1), BUS_MATRIX_MAX_PRIMITIVES);
    let _ = push_cmd(
        &mut commands,
        Draw2dCommand::text(
            Rect::new(
                inspector_rect.origin.x + inspector_rect.size.x - 130.0,
                inspector_rect.origin.y + 4.0,
                118.0,
                inspector_rect.size.y - 8.0,
            ),
            budget_text,
            10.5,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        )
        .with_align(AlignX::Right, AlignY::Middle),
        &mut truncated,
    );

    let has_rgba_color = commands
        .iter()
        .any(|cmd| format!("{cmd:?}").contains("Rgba("));

    let stats = BusMatrixRenderStats {
        primitive_count: commands.len(),
        visible_rows,
        visible_cols,
        active_edges: active_edges_drawn,
        layer_count: state.layer_count(),
        max_cumulative_latency_samples: state.max_cumulative_latency(),
        truncated_for_budget: truncated,
        has_rgba_color,
    };

    (commands, regions, stats)
}

pub fn hit_test_bus_matrix(
    regions: &MatrixHitRegions,
    x: f32,
    y: f32,
) -> Option<BusMatrixUiAction> {
    for (filter, rect) in &regions.filter_pills {
        if rect_contains(*rect, x, y) {
            return Some(BusMatrixUiAction::SetFilterKind(*filter));
        }
    }
    for (theme, rect) in &regions.theme_pills {
        if rect_contains(*rect, x, y) {
            return Some(BusMatrixUiAction::SelectTheme(*theme));
        }
    }
    for (node_id, rect) in &regions.mute_rects {
        if rect_contains(*rect, x, y) {
            return Some(BusMatrixUiAction::ToggleMute(*node_id));
        }
    }
    for (node_id, rect) in &regions.solo_rects {
        if rect_contains(*rect, x, y) {
            return Some(BusMatrixUiAction::ToggleSolo(*node_id));
        }
    }
    for (source, target, rect) in &regions.cell_rects {
        if rect_contains(*rect, x, y) {
            return Some(BusMatrixUiAction::ToggleEdge {
                source: *source,
                target: *target,
            });
        }
    }
    None
}
