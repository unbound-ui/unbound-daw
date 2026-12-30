use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::multiband_exciter_canvas_ui::copy::{
    COPY_BYPASS_LABEL, COPY_DB_TICKS, COPY_FREQ_TICKS, COPY_MUTE_LABEL, COPY_SOLO_LABEL,
    COPY_SPECTRUM_LEGEND_POST, COPY_SPECTRUM_LEGEND_PRE, COPY_SPECTRUM_TITLE, band_name_zh,
    format_drive_zh, format_freq_hz_zh, format_split_hover_zh,
};
use crate::views::multiband_exciter_canvas_ui::state::{
    EXCITER_CANVAS_BAND_COUNT, EXCITER_CANVAS_SPECTRUM_BINS, EXCITER_CANVAS_SPLIT_COUNT,
    EXCITER_MAX_DB, EXCITER_MIN_DB, ExciterCanvasAction, ExciterCanvasViewState, freq_hz_to_norm,
    norm_to_freq_hz,
};
use crate::views::multiband_exciter_canvas_ui::theme_bridge::ExciterCanvasColors;

pub const SPECTRUM_MAX_PRIMITIVES: usize = 680;

const FREQ_GRID_HZ: [f32; 9] = [
    20.0, 50.0, 100.0, 200.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 20_000.0,
];

const DB_GRID_VALUES: [f32; 5] = [0.0, -15.0, -30.0, -45.0, -60.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectrumPanelLayout {
    pub panel_rect: Rect,
    pub plot_rect: Rect,
    pub band_strip_y: f32,
    pub band_strip_h: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpectrumPanelStats {
    pub total_primitives: usize,
    pub pre_segments: usize,
    pub post_segments: usize,
}

impl SpectrumPanelLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let left_margin = 54.0_f32;
        let right_margin = 16.0_f32;
        let top_margin = 34.0_f32;
        let bottom_margin = 24.0_f32;
        let plot_w = (panel_rect.size.x - left_margin - right_margin).max(160.0);
        let plot_h = (panel_rect.size.y - top_margin - bottom_margin).max(96.0);
        let plot_rect = Rect::new(
            panel_rect.origin.x + left_margin,
            panel_rect.origin.y + top_margin,
            plot_w,
            plot_h,
        );
        Self {
            panel_rect,
            plot_rect,
            band_strip_y: plot_rect.origin.y + 6.0,
            band_strip_h: 44.0,
        }
    }

    #[must_use]
    pub fn freq_to_x(&self, hz: f32) -> f32 {
        self.plot_rect.origin.x + freq_hz_to_norm(hz) * self.plot_rect.size.x
    }

    #[must_use]
    pub fn x_to_freq(&self, x: f32) -> f32 {
        let norm = ((x - self.plot_rect.origin.x) / self.plot_rect.size.x.max(1.0)).clamp(0.0, 1.0);
        norm_to_freq_hz(norm)
    }

    #[must_use]
    pub fn db_to_y(&self, db: f32) -> f32 {
        let clamped = if db.is_finite() {
            db.clamp(EXCITER_MIN_DB, EXCITER_MAX_DB)
        } else {
            EXCITER_MIN_DB
        };
        let norm = (clamped - EXCITER_MIN_DB) / (EXCITER_MAX_DB - EXCITER_MIN_DB);
        self.plot_rect.origin.y + (1.0 - norm) * self.plot_rect.size.y
    }

    #[must_use]
    pub fn band_rects(
        &self,
        splits: [f32; EXCITER_CANVAS_SPLIT_COUNT],
    ) -> [Rect; EXCITER_CANVAS_BAND_COUNT] {
        let x0 = self.plot_rect.origin.x;
        let x1 = self.freq_to_x(splits[0]);
        let x2 = self.freq_to_x(splits[1]);
        let x3 = self.freq_to_x(splits[2]);
        let x4 = self.plot_rect.origin.x + self.plot_rect.size.x;
        let y = self.plot_rect.origin.y;
        let h = self.plot_rect.size.y;
        [
            Rect::new(x0, y, (x1 - x0).max(2.0), h),
            Rect::new(x1, y, (x2 - x1).max(2.0), h),
            Rect::new(x2, y, (x3 - x2).max(2.0), h),
            Rect::new(x3, y, (x4 - x3).max(2.0), h),
        ]
    }

    #[must_use]
    pub fn split_handle_rect(&self, hz: f32) -> Rect {
        let cx = self.freq_to_x(hz);
        let w = 22.0_f32;
        let h = 18.0_f32;
        let x = (cx - w * 0.5).clamp(
            self.plot_rect.origin.x,
            self.plot_rect.origin.x + self.plot_rect.size.x - w,
        );
        Rect::new(x, self.plot_rect.origin.y + 2.0, w, h)
    }

    #[must_use]
    pub fn band_solo_mute_rects(&self, band_rect: Rect) -> (Rect, Rect) {
        let btn_w = 34.0_f32.min((band_rect.size.x * 0.42).max(24.0));
        let btn_h = 18.0_f32;
        let gap = 4.0_f32;
        let total_w = btn_w * 2.0 + gap;
        let start_x = (band_rect.origin.x + (band_rect.size.x - total_w) * 0.5).clamp(
            band_rect.origin.x + 2.0,
            (band_rect.origin.x + band_rect.size.x - total_w - 2.0).max(band_rect.origin.x + 2.0),
        );
        let y = self.band_strip_y + 24.0;
        let solo_rect = Rect::new(start_x, y, btn_w, btn_h);
        let mute_rect = Rect::new(start_x + btn_w + gap, y, btn_w, btn_h);
        (solo_rect, mute_rect)
    }
}

pub fn push_spectrum_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ExciterCanvasViewState,
    layout: &SpectrumPanelLayout,
    colors: &ExciterCanvasColors,
) -> SpectrumPanelStats {
    let start_len = cmds.len();
    let pr = layout.panel_rect;
    let plot = layout.plot_rect;
    let splits = state.sanitized_splits();
    let band_rects = layout.band_rects(splits);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: ExciterCanvasColors::draw2d(colors.panel_bg),
        stroke: ExciterCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 14.0, pr.origin.y + 9.0, 180.0, 18.0),
        COPY_SPECTRUM_TITLE,
        12.5,
        ExciterCanvasColors::draw2d(colors.text_primary),
    ));

    let legend_post_x = pr.origin.x + pr.size.x - 110.0;
    let legend_pre_x = legend_post_x - 108.0;
    let legend_y = pr.origin.y + 11.0;

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(legend_pre_x, legend_y + 7.0),
        end: Vec2::new(legend_pre_x + 16.0, legend_y + 7.0),
        color: ExciterCanvasColors::draw2d_alpha(colors.spectrum_pre, 190),
        width: 2.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_pre_x + 20.0, legend_y, 82.0, 15.0),
        COPY_SPECTRUM_LEGEND_PRE,
        10.0,
        ExciterCanvasColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(legend_post_x, legend_y + 7.0),
        end: Vec2::new(legend_post_x + 16.0, legend_y + 7.0),
        color: ExciterCanvasColors::draw2d(colors.spectrum_post),
        width: 2.4,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_post_x + 20.0, legend_y, 82.0, 15.0),
        COPY_SPECTRUM_LEGEND_POST,
        10.0,
        ExciterCanvasColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: ExciterCanvasColors::draw2d(colors.plot_bg),
        stroke: ExciterCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (idx, br) in band_rects.iter().enumerate() {
        let selected = usize::from(state.selected_band) == idx;
        let audible = state.is_band_audible(idx);
        let band = state.bands[idx];
        let band_color = colors.band_accent(idx);
        let fill_alpha = if !audible || band.bypass {
            14_u8
        } else if selected {
            52_u8
        } else {
            24_u8
        };

        cmds.push(Draw2dCommand::Rect {
            rect: *br,
            fill: ExciterCanvasColors::draw2d_alpha(band_color, fill_alpha),
            stroke: ExciterCanvasColors::draw2d_alpha(band_color, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        if selected {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(br.origin.x, br.origin.y, br.size.x, 3.0),
                fill: ExciterCanvasColors::draw2d(band_color),
                stroke: ExciterCanvasColors::draw2d_alpha(band_color, 0),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    for (idx, &db) in DB_GRID_VALUES.iter().enumerate() {
        let y = layout.db_to_y(db);
        if idx > 0 && idx + 1 < DB_GRID_VALUES.len() {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(plot.origin.x + 1.0, y),
                end: Vec2::new(plot.origin.x + plot.size.x - 1.0, y),
                color: ExciterCanvasColors::draw2d_alpha(colors.grid_minor, 130),
                width: 0.8,
                opacity: 1.0,
            });
        }
        let label_y = (y - 7.0).clamp(pr.origin.y + 24.0, pr.origin.y + pr.size.y - 16.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(pr.origin.x + 6.0, label_y, 46.0, 14.0),
            COPY_DB_TICKS[idx],
            9.0,
            ExciterCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    for (idx, &hz) in FREQ_GRID_HZ.iter().enumerate() {
        let x = layout.freq_to_x(hz);
        if idx > 0 && idx + 1 < FREQ_GRID_HZ.len() {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, plot.origin.y + 1.0),
                end: Vec2::new(x, plot.origin.y + plot.size.y - 1.0),
                color: ExciterCanvasColors::draw2d_alpha(colors.grid_minor, 120),
                width: 0.8,
                opacity: 1.0,
            });
        }
        let tick_w = 48.0_f32;
        let tick_x = (x - tick_w * 0.5).clamp(plot.origin.x, plot.origin.x + plot.size.x - tick_w);
        cmds.push(Draw2dCommand::text(
            Rect::new(tick_x, plot.origin.y + plot.size.y + 5.0, tick_w, 14.0),
            COPY_FREQ_TICKS[idx],
            9.0,
            ExciterCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    let mut pre_segments = 0_usize;
    for i in 0..(EXCITER_CANVAS_SPECTRUM_BINS - 1) {
        let t0 = (i as f32) / ((EXCITER_CANVAS_SPECTRUM_BINS - 1) as f32);
        let t1 = ((i + 1) as f32) / ((EXCITER_CANVAS_SPECTRUM_BINS - 1) as f32);
        let x0 = plot.origin.x + t0 * plot.size.x;
        let x1 = plot.origin.x + t1 * plot.size.x;
        let y0 = layout.db_to_y(state.pre_spectrum_db[i]);
        let y1 = layout.db_to_y(state.pre_spectrum_db[i + 1]);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, y0),
            end: Vec2::new(x1, y1),
            color: ExciterCanvasColors::draw2d_alpha(colors.spectrum_pre, 165),
            width: 1.5,
            opacity: 1.0,
        });
        pre_segments += 1;
    }

    let mut post_segments = 0_usize;
    for i in 0..(EXCITER_CANVAS_SPECTRUM_BINS - 1) {
        let t0 = (i as f32) / ((EXCITER_CANVAS_SPECTRUM_BINS - 1) as f32);
        let t1 = ((i + 1) as f32) / ((EXCITER_CANVAS_SPECTRUM_BINS - 1) as f32);
        let x0 = plot.origin.x + t0 * plot.size.x;
        let x1 = plot.origin.x + t1 * plot.size.x;
        let y0 = layout.db_to_y(state.post_spectrum_db[i]);
        let y1 = layout.db_to_y(state.post_spectrum_db[i + 1]);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, y0),
            end: Vec2::new(x1, y1),
            color: ExciterCanvasColors::draw2d(colors.spectrum_post),
            width: 2.3,
            opacity: 1.0,
        });
        post_segments += 1;
    }

    for (idx, br) in band_rects.iter().enumerate() {
        let band = state.bands[idx];
        let selected = usize::from(state.selected_band) == idx;
        let header_text = if band.bypass {
            format!("{} · {}", band_name_zh(idx), COPY_BYPASS_LABEL)
        } else {
            format!("{} · {}", band_name_zh(idx), format_drive_zh(band.drive_db))
        };
        let label_w = (br.size.x - 12.0).max(40.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(br.origin.x + 6.0, layout.band_strip_y + 4.0, label_w, 16.0),
            &header_text,
            10.0,
            ExciterCanvasColors::draw2d(if selected {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));

        let (solo_rect, mute_rect) = layout.band_solo_mute_rects(*br);
        let solo_fill = if band.solo {
            colors.status_warning
        } else {
            colors.card_bg
        };
        let solo_fg = if band.solo {
            colors.best_readable_text_on(solo_fill)
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: solo_rect,
            radii: [4.0; 4],
            fill: ExciterCanvasColors::draw2d(solo_fill),
            stroke: ExciterCanvasColors::draw2d(if band.solo {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                solo_rect.origin.x + 4.0,
                solo_rect.origin.y + 3.0,
                (solo_rect.size.x - 8.0).max(16.0),
                13.0,
            ),
            COPY_SOLO_LABEL,
            9.0,
            ExciterCanvasColors::draw2d(solo_fg),
        ));

        let mute_fill = if band.mute {
            colors.status_danger
        } else {
            colors.card_bg
        };
        let mute_fg = if band.mute {
            colors.best_readable_text_on(mute_fill)
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: mute_rect,
            radii: [4.0; 4],
            fill: ExciterCanvasColors::draw2d(mute_fill),
            stroke: ExciterCanvasColors::draw2d(if band.mute {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                mute_rect.origin.x + 4.0,
                mute_rect.origin.y + 3.0,
                (mute_rect.size.x - 8.0).max(16.0),
                13.0,
            ),
            COPY_MUTE_LABEL,
            9.0,
            ExciterCanvasColors::draw2d(mute_fg),
        ));
    }

    for (idx, &hz) in splits.iter().enumerate() {
        let sx = layout.freq_to_x(hz);
        let hovered = state.hovered_split == Some(idx as u8);
        let line_color = if hovered {
            colors.focus_ring
        } else {
            colors.border_strong
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(sx, plot.origin.y + 18.0),
            end: Vec2::new(sx, plot.origin.y + plot.size.y - 1.0),
            color: ExciterCanvasColors::draw2d(line_color),
            width: if hovered { 2.2 } else { 1.4 },
            opacity: 1.0,
        });

        let handle = layout.split_handle_rect(hz);
        let handle_fill = if hovered {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let handle_fg = if hovered {
            colors.best_readable_text_on(handle_fill)
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: handle,
            radii: [5.0; 4],
            fill: ExciterCanvasColors::draw2d(handle_fill),
            stroke: ExciterCanvasColors::draw2d(if hovered {
                colors.focus_ring
            } else {
                colors.border_strong
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let split_marker = format!("{}", idx + 1);
        cmds.push(Draw2dCommand::text(
            Rect::new(handle.origin.x + 7.0, handle.origin.y + 3.0, 10.0, 13.0),
            &split_marker,
            9.5,
            ExciterCanvasColors::draw2d(handle_fg),
        ));

        let readout = if hovered {
            format_split_hover_zh(idx, hz)
        } else {
            format_freq_hz_zh(hz)
        };
        let badge_w = if hovered { 108.0_f32 } else { 58.0_f32 };
        let badge_h = 18.0_f32;
        let badge_x = (sx - badge_w * 0.5).clamp(
            plot.origin.x + 4.0,
            plot.origin.x + plot.size.x - badge_w - 4.0,
        );
        let badge_y = plot.origin.y + plot.size.y - badge_h - 6.0;
        let badge_rect = Rect::new(badge_x, badge_y, badge_w, badge_h);
        let badge_fill = if hovered {
            colors.overlay_bg
        } else {
            colors.panel_bg
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [4.0; 4],
            fill: ExciterCanvasColors::draw2d(badge_fill),
            stroke: ExciterCanvasColors::draw2d(if hovered {
                colors.focus_ring
            } else {
                colors.border_subtle
            }),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                badge_rect.origin.x + 6.0,
                badge_rect.origin.y + 3.0,
                badge_w - 12.0,
                13.0,
            ),
            &readout,
            9.0,
            ExciterCanvasColors::draw2d(colors.text_primary),
        ));
    }

    let total_primitives = cmds.len().saturating_sub(start_len);
    SpectrumPanelStats {
        total_primitives,
        pre_segments,
        post_segments,
    }
}

#[must_use]
pub fn hit_test_spectrum_panel(
    state: &ExciterCanvasViewState,
    layout: &SpectrumPanelLayout,
    x: f32,
    y: f32,
) -> Option<ExciterCanvasAction> {
    if !rect_contains(layout.plot_rect, x, y) {
        return None;
    }

    let splits = state.sanitized_splits();
    for (idx, &hz) in splits.iter().enumerate() {
        let handle = layout.split_handle_rect(hz);
        let sx = layout.freq_to_x(hz);
        let near_line = (x - sx).abs() <= 8.0;
        if rect_contains(handle, x, y) || near_line {
            let requested = layout.x_to_freq(x);
            let clamped = state.clamped_split_drag_hz(idx as u8, requested);
            return Some(ExciterCanvasAction::DragSplitHz {
                split_index: idx as u8,
                hz: clamped,
            });
        }
    }

    let band_rects = layout.band_rects(splits);
    for (idx, br) in band_rects.iter().enumerate() {
        let (solo_rect, mute_rect) = layout.band_solo_mute_rects(*br);
        if rect_contains(solo_rect, x, y) {
            return Some(ExciterCanvasAction::ToggleBandSolo(idx as u8));
        }
        if rect_contains(mute_rect, x, y) {
            return Some(ExciterCanvasAction::ToggleBandMute(idx as u8));
        }
    }

    for (idx, br) in band_rects.iter().enumerate() {
        if rect_contains(*br, x, y) {
            return Some(ExciterCanvasAction::SelectBand(idx as u8));
        }
    }

    None
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
