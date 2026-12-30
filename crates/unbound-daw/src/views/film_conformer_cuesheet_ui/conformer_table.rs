use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::film_conformer_cuesheet_ui::copy::{
    COPY_BTN_ADOPT, COPY_BTN_ADOPTED, COPY_COL_ACTION, COPY_COL_BPM, COPY_COL_DOWNBEAT,
    COPY_COL_MAX_ERR, COPY_COL_MEAN_ERR, COPY_COL_METER, COPY_COL_RANK, COPY_COL_SCORE,
    COPY_EMPTY_CONFORMER, COPY_LABEL_ADOPTED_SUMMARY, COPY_LABEL_UNADOPTED_HINT,
    COPY_SECTION_CONFORMER, format_bpm_readout, format_deviation_ms, format_downbeat_ratio,
    format_frame_rate_badge, format_score_percent,
};
use crate::views::film_conformer_cuesheet_ui::state::{
    FilmConformerCuesheetState, FilmConformerPanelAction, MAX_VISIBLE_CANDIDATES,
};
use crate::views::film_conformer_cuesheet_ui::theme_bridge::FilmConformerCuesheetColors;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConformerTableLayoutMetrics {
    pub width: f32,
    pub height: f32,
    pub pad: f32,
    pub header_y: f32,
    pub col_header_y: f32,
    pub rows_start_y: f32,
    pub row_h: f32,
    pub row_gap: f32,
    pub footer_y: f32,
    pub col_x: [f32; 8],
    pub col_w: [f32; 8],
}

impl ConformerTableLayoutMetrics {
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        let w = width.max(480.0);
        let h = height.max(230.0);
        let pad = 12.0;
        let inner_w = (w - pad * 2.0).max(456.0);
        let header_y = pad;
        let col_header_y = header_y + 26.0;
        let rows_start_y = col_header_y + 22.0;
        let footer_h = 24.0;
        let row_gap = 5.0;
        let avail_rows_h = (h - rows_start_y - footer_h - pad - 6.0).max(120.0);
        let row_h = ((avail_rows_h - row_gap * 4.0) / 5.0).clamp(24.0, 38.0);
        let footer_y = rows_start_y + (row_h + row_gap) * 5.0 + 2.0;

        let ratios: [f32; 8] = [0.07, 0.13, 0.08, 0.12, 0.12, 0.11, 0.22, 0.15];
        let mut col_x = [0.0_f32; 8];
        let mut col_w = [0.0_f32; 8];
        let mut cursor = pad;
        for idx in 0..8 {
            col_x[idx] = cursor;
            col_w[idx] = inner_w * ratios[idx];
            cursor += col_w[idx];
        }

        Self {
            width: w,
            height: h,
            pad,
            header_y,
            col_header_y,
            rows_start_y,
            row_h,
            row_gap,
            footer_y,
            col_x,
            col_w,
        }
    }

    #[must_use]
    pub fn row_rect(&self, index: usize) -> Rect {
        let clamped = index.min(MAX_VISIBLE_CANDIDATES.saturating_sub(1));
        let y = self.rows_start_y + (clamped as f32) * (self.row_h + self.row_gap);
        Rect::new(self.pad, y, self.width - self.pad * 2.0, self.row_h)
    }

    #[must_use]
    pub fn adopt_button_rect(&self, index: usize) -> Rect {
        let row = self.row_rect(index);
        let bw = (self.col_w[7] - 10.0).max(66.0);
        let bh = (self.row_h - 8.0).max(20.0);
        let bx = self.col_x[7] + 4.0;
        let by = row.origin.y + (row.size.y - bh) * 0.5;
        Rect::new(bx, by, bw, bh)
    }
}

fn contains_point(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

fn deviation_severity_code(max_error_ms: f64) -> u8 {
    if !max_error_ms.is_finite() || max_error_ms > 25.0 {
        2
    } else if max_error_ms > 12.0 {
        1
    } else {
        0
    }
}

#[must_use]
pub fn build_conformer_table_draw_commands(
    state: &FilmConformerCuesheetState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = ConformerTableLayoutMetrics::new(width, height);
    let colors = FilmConformerCuesheetColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(140);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [8.0; 4],
        fill: FilmConformerCuesheetColors::draw2d(colors.card_bg),
        stroke: FilmConformerCuesheetColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.pad,
            metrics.header_y + 2.0,
            metrics.width * 0.55,
            18.0,
        ),
        format!(
            "{COPY_SECTION_CONFORMER} · 定位点 {} 处",
            state.hitpoint_count
        ),
        12.5,
        FilmConformerCuesheetColors::draw2d(colors.text_primary),
    ));

    let fps_badge_w = 170.0_f32.min(metrics.width * 0.28);
    let fps_badge_rect = Rect::new(
        metrics.width - metrics.pad - fps_badge_w,
        metrics.header_y,
        fps_badge_w,
        20.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: fps_badge_rect,
        radii: [5.0; 4],
        fill: FilmConformerCuesheetColors::draw2d(colors.lcd_bg),
        stroke: FilmConformerCuesheetColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            fps_badge_rect.origin.x + 8.0,
            fps_badge_rect.origin.y + 3.0,
            fps_badge_rect.size.x - 16.0,
            14.0,
        ),
        format_frame_rate_badge(state.frame_rate, state.drop_frame),
        10.5,
        FilmConformerCuesheetColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            metrics.pad,
            metrics.col_header_y,
            metrics.width - metrics.pad * 2.0,
            18.0,
        ),
        radii: [4.0; 4],
        fill: FilmConformerCuesheetColors::draw2d(colors.panel_bg),
        stroke: FilmConformerCuesheetColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let col_labels = [
        COPY_COL_RANK,
        COPY_COL_BPM,
        COPY_COL_METER,
        COPY_COL_MAX_ERR,
        COPY_COL_MEAN_ERR,
        COPY_COL_DOWNBEAT,
        COPY_COL_SCORE,
        COPY_COL_ACTION,
    ];
    for (idx, label) in col_labels.iter().enumerate() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                metrics.col_x[idx] + 6.0,
                metrics.col_header_y + 2.0,
                metrics.col_w[idx] - 8.0,
                14.0,
            ),
            (*label).to_owned(),
            10.0,
            FilmConformerCuesheetColors::draw2d(colors.text_secondary),
        ));
    }

    if state.candidates.is_empty() {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                metrics.pad,
                metrics.rows_start_y + 12.0,
                metrics.width - metrics.pad * 2.0,
                56.0,
            ),
            radii: [6.0; 4],
            fill: FilmConformerCuesheetColors::draw2d(colors.panel_bg),
            stroke: FilmConformerCuesheetColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                metrics.pad + 14.0,
                metrics.rows_start_y + 30.0,
                metrics.width - metrics.pad * 2.0 - 28.0,
                20.0,
            ),
            COPY_EMPTY_CONFORMER.to_owned(),
            11.5,
            FilmConformerCuesheetColors::draw2d(colors.text_secondary),
        ));
        return cmds;
    }

    for (idx, cand) in state
        .candidates
        .iter()
        .take(MAX_VISIBLE_CANDIDATES)
        .enumerate()
    {
        let row = metrics.row_rect(idx);
        let row_fill = if cand.adopted {
            colors.accent_selection_fill
        } else if cand.selected {
            colors.overlay_bg
        } else {
            colors.panel_bg
        };
        let row_stroke = if cand.adopted {
            colors.accent_selection_border
        } else if cand.selected {
            colors.focus_ring
        } else {
            colors.border_subtle
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row,
            radii: [6.0; 4],
            fill: FilmConformerCuesheetColors::draw2d(row_fill),
            stroke: FilmConformerCuesheetColors::draw2d(row_stroke),
            stroke_width: if cand.adopted || cand.selected {
                1.5
            } else {
                1.0
            },
            opacity: 1.0,
        });

        let text_y = row.origin.y + (row.size.y - 15.0) * 0.5;
        let rank_bar = Rect::new(
            row.origin.x + 2.0,
            row.origin.y + 4.0,
            4.0,
            row.size.y - 8.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: rank_bar,
            radii: [2.0; 4],
            fill: FilmConformerCuesheetColors::draw2d(colors.rank_accent(idx)),
            stroke: FilmConformerCuesheetColors::draw2d(colors.rank_accent(idx)),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                metrics.col_x[0] + 10.0,
                text_y,
                metrics.col_w[0] - 12.0,
                15.0,
            ),
            format!("#{}", cand.rank),
            11.0,
            FilmConformerCuesheetColors::draw2d(colors.text_primary),
        ));

        let bpm_box = Rect::new(
            metrics.col_x[1] + 4.0,
            row.origin.y + 4.0,
            (metrics.col_w[1] - 12.0).max(58.0),
            (row.size.y - 8.0).max(18.0),
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bpm_box,
            radii: [4.0; 4],
            fill: FilmConformerCuesheetColors::draw2d(colors.lcd_bg),
            stroke: FilmConformerCuesheetColors::draw2d(colors.lcd_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                bpm_box.origin.x + 6.0,
                bpm_box.origin.y + (bpm_box.size.y - 14.0) * 0.5,
                bpm_box.size.x - 10.0,
                14.0,
            ),
            format_bpm_readout(cand.bpm),
            11.0,
            FilmConformerCuesheetColors::draw2d(colors.lcd_digits),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(metrics.col_x[2] + 6.0, text_y, metrics.col_w[2] - 8.0, 15.0),
            cand.meter.display_label(),
            11.0,
            FilmConformerCuesheetColors::draw2d(colors.text_primary),
        ));

        let sev = deviation_severity_code(cand.max_error_ms);
        cmds.push(Draw2dCommand::text(
            Rect::new(metrics.col_x[3] + 6.0, text_y, metrics.col_w[3] - 8.0, 15.0),
            format_deviation_ms(cand.max_error_ms),
            11.0,
            FilmConformerCuesheetColors::draw2d(colors.severity_color(sev)),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(metrics.col_x[4] + 6.0, text_y, metrics.col_w[4] - 8.0, 15.0),
            format_deviation_ms(cand.mean_error_ms),
            11.0,
            FilmConformerCuesheetColors::draw2d(colors.text_secondary),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(metrics.col_x[5] + 6.0, text_y, metrics.col_w[5] - 8.0, 15.0),
            format_downbeat_ratio(cand.downbeat_hits, cand.total_hitpoints),
            11.0,
            FilmConformerCuesheetColors::draw2d(colors.text_primary),
        ));

        let bar_w = (metrics.col_w[6] - 54.0).max(40.0);
        let bar_h = 8.0;
        let bar_x = metrics.col_x[6] + 6.0;
        let bar_y = row.origin.y + (row.size.y - bar_h) * 0.5;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
            radii: [4.0; 4],
            fill: FilmConformerCuesheetColors::draw2d(colors.bar_track),
            stroke: FilmConformerCuesheetColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        let fill_w = (bar_w * cand.score_norm.clamp(0.05, 1.0)).max(4.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, fill_w, bar_h),
            radii: [4.0; 4],
            fill: FilmConformerCuesheetColors::draw2d(if cand.adopted {
                colors.status_pass
            } else {
                colors.bar_fill
            }),
            stroke: FilmConformerCuesheetColors::draw2d(colors.bar_fill),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(bar_x + bar_w + 6.0, text_y, 38.0, 15.0),
            format_score_percent(cand.score_norm),
            10.5,
            FilmConformerCuesheetColors::draw2d(colors.text_primary),
        ));

        let btn_rect = metrics.adopt_button_rect(idx);
        let (btn_fill, btn_stroke, btn_text_color, btn_label) = if cand.adopted {
            (
                colors.accent_primary,
                colors.accent_primary,
                colors.text_on_accent,
                COPY_BTN_ADOPTED,
            )
        } else {
            (
                colors.card_bg,
                colors.control_border,
                colors.text_primary,
                COPY_BTN_ADOPT,
            )
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn_rect,
            radii: [5.0; 4],
            fill: FilmConformerCuesheetColors::draw2d(btn_fill),
            stroke: FilmConformerCuesheetColors::draw2d(btn_stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn_rect.origin.x + 8.0,
                btn_rect.origin.y + (btn_rect.size.y - 14.0) * 0.5,
                btn_rect.size.x - 12.0,
                14.0,
            ),
            btn_label.to_owned(),
            10.5,
            FilmConformerCuesheetColors::draw2d(btn_text_color),
        ));
    }

    let summary_text = match state.adopted_candidate() {
        Some(cand) => format!(
            "{COPY_LABEL_ADOPTED_SUMMARY}：第 {} 名 · {} BPM · {} · 最大偏差 {} · 平均偏差 {}",
            cand.rank,
            format_bpm_readout(cand.bpm),
            cand.meter.display_label(),
            format_deviation_ms(cand.max_error_ms),
            format_deviation_ms(cand.mean_error_ms)
        ),
        None => COPY_LABEL_UNADOPTED_HINT.to_owned(),
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.pad,
            metrics.footer_y + 2.0,
            metrics.width - metrics.pad * 2.0,
            16.0,
        ),
        summary_text,
        10.5,
        FilmConformerCuesheetColors::draw2d(colors.text_secondary),
    ));

    cmds
}

#[must_use]
pub fn hit_test_conformer_table(
    state: &FilmConformerCuesheetState,
    width: f32,
    height: f32,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<FilmConformerPanelAction> {
    let metrics = ConformerTableLayoutMetrics::new(width, height);
    let visible = state.candidates.len().min(MAX_VISIBLE_CANDIDATES);
    for idx in 0..visible {
        if contains_point(metrics.adopt_button_rect(idx), pointer_x, pointer_y) {
            return Some(FilmConformerPanelAction::AdoptCandidate(idx));
        }
        if contains_point(metrics.row_rect(idx), pointer_x, pointer_y) {
            return Some(FilmConformerPanelAction::SelectCandidate(idx));
        }
    }
    None
}
