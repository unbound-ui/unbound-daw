use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::bounded_rect;
use super::state::{HeatmapLayoutMode, HeatmapTrackCell, ProjectHealthHeatmapState};

fn cell_heat_tokens(cell: &HeatmapTrackCell, selected: bool) -> (Token, Token) {
    let fill = if cell.frozen {
        Token::PRIMARY_SOFT
    } else if cell.cpu_share_pct >= 2.5 {
        Token::ERROR_SOFT
    } else if cell.cpu_share_pct >= 1.0 {
        Token::WARNING_SOFT
    } else {
        Token::SUCCESS_SOFT
    };
    let stroke = if selected {
        Token::ACCENT
    } else if cell.frozen {
        Token::PRIMARY
    } else if cell.cpu_share_pct >= 2.5 {
        Token::ERROR
    } else if cell.cpu_share_pct >= 1.0 {
        Token::WARNING
    } else {
        Token::CARD_BORDER
    };
    (fill, stroke)
}

pub fn append_heatmap_grid_commands(
    state: &ProjectHealthHeatmapState,
    rect: Rect,
    cmds: &mut Vec<Draw2dCommand>,
) -> (usize, usize) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let cols: usize = match state.layout_mode {
        HeatmapLayoutMode::SingleColumnTabbed => 8,
        HeatmapLayoutMode::SplitDualColumn => {
            if rect.size.x < 780.0 {
                8
            } else {
                16
            }
        }
        HeatmapLayoutMode::ExpandedWideThreeColumn => 16,
    };

    let sorted = state.sorted_tracks();
    let count = sorted.len().min(128);
    if count == 0 {
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                rect.origin.x + 16.0,
                rect.origin.y + 16.0,
                260.0,
                20.0,
                rect,
            ),
            "当前工程暂无活跃轨道数据",
            12.0,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ));
        return (0, cols);
    }

    let rows = count.div_ceil(cols).max(1);
    let pad = 10.0;
    let gap = 4.0;
    let inner_w = (rect.size.x - pad * 2.0 - gap * ((cols - 1) as f32)).max(16.0);
    let inner_h = (rect.size.y - pad * 2.0 - gap * ((rows - 1) as f32)).max(16.0);
    let cell_w = (inner_w / (cols as f32)).max(12.0);
    let cell_h = (inner_h / (rows as f32)).max(12.0);

    for (idx, cell) in sorted.iter().take(count).enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let x = rect.origin.x + pad + (col as f32) * (cell_w + gap);
        let y = rect.origin.y + pad + (row as f32) * (cell_h + gap);
        let cell_rect = bounded_rect(x, y, cell_w, cell_h, rect);
        let selected = state.selected_track_id == Some(cell.track_id);
        let (fill, stroke) = cell_heat_tokens(cell, selected);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: cell_rect,
            radii: [4.0; 4],
            fill: Draw2dColor::Token(fill),
            stroke: Draw2dColor::Token(stroke),
            stroke_width: if selected { 2.0 } else { 1.0 },
            opacity: 1.0,
        });

        let tag = if cell.frozen {
            format!("{:02} 冻", cell.track_id)
        } else {
            format!("{:02} {:.0}%", cell.track_id, cell.cpu_share_pct)
        };
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                cell_rect.origin.x + 4.0,
                cell_rect.origin.y + (cell_rect.size.y * 0.25).max(2.0),
                (cell_rect.size.x - 8.0).max(0.0),
                (cell_rect.size.y - 4.0).max(0.0),
                cell_rect,
            ),
            tag,
            10.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));
    }

    (count, cols)
}
