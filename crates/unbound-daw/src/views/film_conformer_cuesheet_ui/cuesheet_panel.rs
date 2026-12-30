use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::film_conformer_cuesheet_ui::copy::{
    COPY_BTN_REFRESH_EXPORT, COPY_CUE_COL_DUR, COPY_CUE_COL_END, COPY_CUE_COL_NUM,
    COPY_CUE_COL_RIGHTS, COPY_CUE_COL_START, COPY_CUE_COL_TEMPO, COPY_CUE_COL_TITLE,
    COPY_CUE_COL_USAGE, COPY_EMPTY_CUESHEET, COPY_LABEL_PREVIEW_LINES, COPY_LABEL_TOTAL_DURATION,
    COPY_SECTION_CUESHEET, COPY_SECTION_EXPORT_PREVIEW, COPY_TC_MODE_DF, COPY_TC_MODE_NDF,
    compliance_status_label_zh, format_bpm_readout, usage_label_zh,
};
use crate::views::film_conformer_cuesheet_ui::state::{
    ExportFormatKind, FilmConformerCuesheetState, FilmConformerPanelAction, MAX_PREVIEW_LINES,
    MAX_VISIBLE_CUES,
};
use crate::views::film_conformer_cuesheet_ui::theme_bridge::FilmConformerCuesheetColors;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CuesheetPanelLayoutMetrics {
    pub width: f32,
    pub height: f32,
    pub left_rect: Rect,
    pub right_rect: Rect,
    pub cue_col_header_y: f32,
    pub cue_rows_start_y: f32,
    pub cue_row_h: f32,
    pub cue_row_gap: f32,
    pub cue_col_x: [f32; 8],
    pub cue_col_w: [f32; 8],
    pub format_tabs_y: f32,
    pub format_tab_h: f32,
    pub actions_y: f32,
    pub actions_h: f32,
    pub compliance_y: f32,
    pub compliance_h: f32,
    pub preview_rect: Rect,
}

impl CuesheetPanelLayoutMetrics {
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        let w = width.max(480.0);
        let h = height.max(280.0);
        let gap = 10.0;
        let left_w = ((w - gap) * 0.58).max(280.0);
        let right_w = (w - gap - left_w).max(190.0);
        let left_rect = Rect::new(0.0, 0.0, left_w, h);
        let right_rect = Rect::new(left_w + gap, 0.0, right_w, h);

        let pad = 10.0;
        let cue_col_header_y = pad + 26.0;
        let cue_rows_start_y = cue_col_header_y + 22.0;
        let cue_row_gap = 5.0;
        let avail_h = (h - cue_rows_start_y - pad - 4.0).max(130.0);
        let cue_row_h = ((avail_h - cue_row_gap * 5.0) / 6.0).clamp(22.0, 38.0);

        let inner_left_w = (left_w - pad * 2.0).max(260.0);
        let ratios: [f32; 8] = [0.08, 0.16, 0.15, 0.15, 0.12, 0.14, 0.11, 0.09];
        let mut cue_col_x = [0.0_f32; 8];
        let mut cue_col_w = [0.0_f32; 8];
        let mut cursor = left_rect.origin.x + pad;
        for idx in 0..8 {
            cue_col_x[idx] = cursor;
            cue_col_w[idx] = inner_left_w * ratios[idx];
            cursor += cue_col_w[idx];
        }

        let format_tabs_y = right_rect.origin.y + pad + 24.0;
        let format_tab_h = 24.0;
        let actions_y = format_tabs_y + format_tab_h + 8.0;
        let actions_h = 24.0;
        let compliance_y = actions_y + actions_h + 8.0;
        let compliance_h = 72.0;
        let preview_y = compliance_y + compliance_h + 8.0;
        let preview_h = (h - preview_y - pad).max(80.0);
        let preview_rect = Rect::new(
            right_rect.origin.x + pad,
            preview_y,
            (right_rect.size.x - pad * 2.0).max(160.0),
            preview_h,
        );

        Self {
            width: w,
            height: h,
            left_rect,
            right_rect,
            cue_col_header_y,
            cue_rows_start_y,
            cue_row_h,
            cue_row_gap,
            cue_col_x,
            cue_col_w,
            format_tabs_y,
            format_tab_h,
            actions_y,
            actions_h,
            compliance_y,
            compliance_h,
            preview_rect,
        }
    }

    #[must_use]
    pub fn cue_row_rect(&self, index: usize) -> Rect {
        let clamped = index.min(MAX_VISIBLE_CUES.saturating_sub(1));
        let y = self.cue_rows_start_y + (clamped as f32) * (self.cue_row_h + self.cue_row_gap);
        Rect::new(
            self.left_rect.origin.x + 10.0,
            y,
            (self.left_rect.size.x - 20.0).max(200.0),
            self.cue_row_h,
        )
    }

    #[must_use]
    pub fn format_tab_rect(&self, index: usize) -> Rect {
        let pad = 10.0;
        let gap = 6.0;
        let total_w = (self.right_rect.size.x - pad * 2.0).max(160.0);
        let tab_w = ((total_w - gap * 2.0) / 3.0).max(48.0);
        let clamped = index.min(2);
        let x = self.right_rect.origin.x + pad + (clamped as f32) * (tab_w + gap);
        Rect::new(x, self.format_tabs_y, tab_w, self.format_tab_h)
    }

    #[must_use]
    pub fn drop_frame_toggle_rect(&self) -> Rect {
        let pad = 10.0;
        let gap = 8.0;
        let total_w = (self.right_rect.size.x - pad * 2.0).max(160.0);
        let w = ((total_w - gap) * 0.48).max(76.0);
        Rect::new(
            self.right_rect.origin.x + pad,
            self.actions_y,
            w,
            self.actions_h,
        )
    }

    #[must_use]
    pub fn refresh_export_button_rect(&self) -> Rect {
        let toggle = self.drop_frame_toggle_rect();
        let gap = 8.0;
        let x = toggle.origin.x + toggle.size.x + gap;
        let right_edge = self.right_rect.origin.x + self.right_rect.size.x - 10.0;
        Rect::new(
            x,
            self.actions_y,
            (right_edge - x).max(76.0),
            self.actions_h,
        )
    }

    #[must_use]
    pub fn compliance_badge_rect(&self, index: usize) -> Rect {
        let pad = 10.0;
        let gap = 6.0;
        let total_w = (self.right_rect.size.x - pad * 2.0).max(160.0);
        let cell_w = ((total_w - gap) * 0.5).max(74.0);
        let cell_h = ((self.compliance_h - gap) * 0.5).max(28.0);
        let col = index % 2;
        let row = (index / 2).min(1);
        let x = self.right_rect.origin.x + pad + (col as f32) * (cell_w + gap);
        let y = self.compliance_y + (row as f32) * (cell_h + gap);
        Rect::new(x, y, cell_w, cell_h)
    }
}

fn contains_point(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn build_cuesheet_panel_draw_commands(
    state: &FilmConformerCuesheetState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = CuesheetPanelLayoutMetrics::new(width, height);
    let colors = FilmConformerCuesheetColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(220);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.left_rect,
        radii: [8.0; 4],
        fill: FilmConformerCuesheetColors::draw2d(colors.card_bg),
        stroke: FilmConformerCuesheetColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.left_rect.origin.x + 10.0,
            metrics.left_rect.origin.y + 10.0,
            metrics.left_rect.size.x * 0.58,
            18.0,
        ),
        format!(
            "{COPY_SECTION_CUESHEET} · {}（{}）",
            state.production_title, state.episode_or_reel
        ),
        12.0,
        FilmConformerCuesheetColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.left_rect.origin.x + metrics.left_rect.size.x - 196.0,
            metrics.left_rect.origin.y + 11.0,
            186.0,
            16.0,
        ),
        format!(
            "{COPY_LABEL_TOTAL_DURATION} {} · {} 首",
            state.total_music_tc,
            state.cue_rows.len()
        ),
        10.5,
        FilmConformerCuesheetColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            metrics.left_rect.origin.x + 10.0,
            metrics.cue_col_header_y,
            metrics.left_rect.size.x - 20.0,
            18.0,
        ),
        radii: [4.0; 4],
        fill: FilmConformerCuesheetColors::draw2d(colors.panel_bg),
        stroke: FilmConformerCuesheetColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let cue_headers = [
        COPY_CUE_COL_NUM,
        COPY_CUE_COL_TITLE,
        COPY_CUE_COL_START,
        COPY_CUE_COL_END,
        COPY_CUE_COL_DUR,
        COPY_CUE_COL_TEMPO,
        COPY_CUE_COL_USAGE,
        COPY_CUE_COL_RIGHTS,
    ];
    for (idx, label) in cue_headers.iter().enumerate() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                metrics.cue_col_x[idx] + 4.0,
                metrics.cue_col_header_y + 2.0,
                metrics.cue_col_w[idx] - 6.0,
                14.0,
            ),
            (*label).to_owned(),
            9.5,
            FilmConformerCuesheetColors::draw2d(colors.text_secondary),
        ));
    }

    if state.cue_rows.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                metrics.left_rect.origin.x + 16.0,
                metrics.cue_rows_start_y + 20.0,
                metrics.left_rect.size.x - 32.0,
                18.0,
            ),
            COPY_EMPTY_CUESHEET.to_owned(),
            11.0,
            FilmConformerCuesheetColors::draw2d(colors.text_secondary),
        ));
    } else {
        for (idx, row) in state.cue_rows.iter().take(MAX_VISIBLE_CUES).enumerate() {
            let rect = metrics.cue_row_rect(idx);
            let is_selected = state.selected_cue_index == Some(idx);
            let fill = if is_selected {
                colors.accent_selection_fill
            } else {
                colors.panel_bg
            };
            let stroke = if is_selected {
                colors.accent_selection_border
            } else {
                colors.border_subtle
            };

            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [5.0; 4],
                fill: FilmConformerCuesheetColors::draw2d(fill),
                stroke: FilmConformerCuesheetColors::draw2d(stroke),
                stroke_width: if is_selected { 1.5 } else { 1.0 },
                opacity: 1.0,
            });

            let text_y = rect.origin.y + (rect.size.y - 14.0) * 0.5;
            let status_color = if row.compliant {
                colors.status_pass
            } else {
                colors.status_fail
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    rect.origin.x + 2.0,
                    rect.origin.y + 4.0,
                    3.5,
                    rect.size.y - 8.0,
                ),
                radii: [2.0; 4],
                fill: FilmConformerCuesheetColors::draw2d(status_color),
                stroke: FilmConformerCuesheetColors::draw2d(status_color),
                stroke_width: 0.0,
                opacity: 1.0,
            });

            let cells = [
                row.cue_number.clone(),
                row.title.clone(),
                row.start_tc.clone(),
                row.end_tc.clone(),
                row.duration_tc.clone(),
                format!("{} {}", format_bpm_readout(row.bpm), row.meter_label),
                usage_label_zh(row.usage).to_owned(),
                format!("{}%", row.rights_total_percent),
            ];
            for (c_idx, value) in cells.into_iter().enumerate() {
                let text_color = if c_idx == 7 {
                    status_color
                } else if c_idx == 2 || c_idx == 3 || c_idx == 4 {
                    colors.lcd_label
                } else {
                    colors.text_primary
                };
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        metrics.cue_col_x[c_idx] + 5.0,
                        text_y,
                        metrics.cue_col_w[c_idx] - 6.0,
                        14.0,
                    ),
                    value,
                    10.0,
                    FilmConformerCuesheetColors::draw2d(text_color),
                ));
            }
        }
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.right_rect,
        radii: [8.0; 4],
        fill: FilmConformerCuesheetColors::draw2d(colors.card_bg),
        stroke: FilmConformerCuesheetColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.right_rect.origin.x + 10.0,
            metrics.right_rect.origin.y + 10.0,
            metrics.right_rect.size.x * 0.65,
            18.0,
        ),
        COPY_SECTION_EXPORT_PREVIEW.to_owned(),
        12.0,
        FilmConformerCuesheetColors::draw2d(colors.text_primary),
    ));

    let sev_code = state.overall_severity.code();
    let sev_pill = Rect::new(
        metrics.right_rect.origin.x + metrics.right_rect.size.x - 86.0,
        metrics.right_rect.origin.y + 8.0,
        76.0,
        19.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sev_pill,
        radii: [5.0; 4],
        fill: FilmConformerCuesheetColors::draw2d(colors.severity_soft_color(sev_code)),
        stroke: FilmConformerCuesheetColors::draw2d(colors.severity_color(sev_code)),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sev_pill.origin.x + 8.0,
            sev_pill.origin.y + 3.0,
            sev_pill.size.x - 12.0,
            13.0,
        ),
        compliance_status_label_zh(sev_code).to_owned(),
        10.0,
        FilmConformerCuesheetColors::draw2d(colors.severity_color(sev_code)),
    ));

    for (idx, fmt) in ExportFormatKind::ALL.iter().enumerate() {
        let tab_rect = metrics.format_tab_rect(idx);
        let active = state.export_format == *fmt;
        let (fill, stroke, text_col) = if active {
            (
                colors.accent_primary,
                colors.accent_primary,
                colors.text_on_accent,
            )
        } else {
            (colors.panel_bg, colors.control_border, colors.text_primary)
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: tab_rect,
            radii: [5.0; 4],
            fill: FilmConformerCuesheetColors::draw2d(fill),
            stroke: FilmConformerCuesheetColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                tab_rect.origin.x + 6.0,
                tab_rect.origin.y + 5.0,
                tab_rect.size.x - 10.0,
                14.0,
            ),
            fmt.label_zh().to_owned(),
            9.5,
            FilmConformerCuesheetColors::draw2d(text_col),
        ));
    }

    let df_rect = metrics.drop_frame_toggle_rect();
    let df_label = if state.drop_frame {
        COPY_TC_MODE_DF
    } else {
        COPY_TC_MODE_NDF
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: df_rect,
        radii: [5.0; 4],
        fill: FilmConformerCuesheetColors::draw2d(colors.panel_bg),
        stroke: FilmConformerCuesheetColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            df_rect.origin.x + 8.0,
            df_rect.origin.y + 5.0,
            df_rect.size.x - 14.0,
            14.0,
        ),
        df_label.to_owned(),
        10.0,
        FilmConformerCuesheetColors::draw2d(colors.text_primary),
    ));

    let refresh_rect = metrics.refresh_export_button_rect();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: refresh_rect,
        radii: [5.0; 4],
        fill: FilmConformerCuesheetColors::draw2d(colors.accent_soft),
        stroke: FilmConformerCuesheetColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            refresh_rect.origin.x + 8.0,
            refresh_rect.origin.y + 5.0,
            refresh_rect.size.x - 14.0,
            14.0,
        ),
        format!(
            "{COPY_BTN_REFRESH_EXPORT} (.{})",
            state.export_format.file_extension()
        ),
        10.0,
        FilmConformerCuesheetColors::draw2d(colors.text_primary),
    ));

    for (idx, item) in state.compliance_items.iter().take(4).enumerate() {
        let cell = metrics.compliance_badge_rect(idx);
        let code = item.severity.code();
        cmds.push(Draw2dCommand::RoundedRect {
            rect: cell,
            radii: [5.0; 4],
            fill: FilmConformerCuesheetColors::draw2d(colors.severity_soft_color(code)),
            stroke: FilmConformerCuesheetColors::draw2d(colors.severity_color(code)),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cell.origin.x + 8.0,
                cell.origin.y + 4.0,
                cell.size.x - 14.0,
                12.0,
            ),
            item.label_zh.clone(),
            9.5,
            FilmConformerCuesheetColors::draw2d(colors.severity_color(code)),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cell.origin.x + 8.0,
                cell.origin.y + 17.0,
                cell.size.x - 14.0,
                12.0,
            ),
            item.detail_zh.clone(),
            9.0,
            FilmConformerCuesheetColors::draw2d(colors.text_primary),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.preview_rect,
        radii: [6.0; 4],
        fill: FilmConformerCuesheetColors::draw2d(colors.lcd_bg),
        stroke: FilmConformerCuesheetColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.preview_rect.origin.x + 8.0,
            metrics.preview_rect.origin.y + 6.0,
            metrics.preview_rect.size.x - 16.0,
            13.0,
        ),
        format!(
            "{COPY_LABEL_PREVIEW_LINES} · {} · {} 字节",
            state.export_format.label_zh(),
            state.export_byte_len
        ),
        9.5,
        FilmConformerCuesheetColors::draw2d(colors.lcd_label),
    ));

    let line_start_y = metrics.preview_rect.origin.y + 24.0;
    let line_step =
        ((metrics.preview_rect.size.y - 30.0) / (MAX_PREVIEW_LINES as f32)).clamp(13.0, 19.0);
    for (idx, line) in state
        .export_preview_lines
        .iter()
        .take(MAX_PREVIEW_LINES)
        .enumerate()
    {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                metrics.preview_rect.origin.x + 8.0,
                line_start_y + (idx as f32) * line_step,
                metrics.preview_rect.size.x - 16.0,
                13.0,
            ),
            line.clone(),
            9.5,
            FilmConformerCuesheetColors::draw2d(colors.lcd_digits),
        ));
    }

    cmds
}

#[must_use]
pub fn hit_test_cuesheet_panel(
    state: &FilmConformerCuesheetState,
    width: f32,
    height: f32,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<FilmConformerPanelAction> {
    let metrics = CuesheetPanelLayoutMetrics::new(width, height);
    let visible_cues = state.cue_rows.len().min(MAX_VISIBLE_CUES);
    for idx in 0..visible_cues {
        if contains_point(metrics.cue_row_rect(idx), pointer_x, pointer_y) {
            return Some(FilmConformerPanelAction::SelectCueIndex(idx));
        }
    }
    for (idx, fmt) in ExportFormatKind::ALL.iter().enumerate() {
        if contains_point(metrics.format_tab_rect(idx), pointer_x, pointer_y) {
            return Some(FilmConformerPanelAction::SelectExportFormat(*fmt));
        }
    }
    if contains_point(metrics.drop_frame_toggle_rect(), pointer_x, pointer_y) {
        return Some(FilmConformerPanelAction::ToggleDropFrame);
    }
    if contains_point(metrics.refresh_export_button_rect(), pointer_x, pointer_y) {
        return Some(FilmConformerPanelAction::TriggerExportPreview);
    }
    None
}
