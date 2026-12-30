use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::vocoder_filterbank_canvas_ui::copy::{
    COPY_AXIS_INPUT_BAND, COPY_AXIS_OUTPUT_BAND, COPY_BTN_FREEZE_OFF, COPY_BTN_FREEZE_ON,
    COPY_BTN_MUTE, COPY_BTN_SOLO, COPY_DB_TICKS, COPY_FREQ_TICKS, COPY_LEGEND_CARRIER,
    COPY_LEGEND_GAIN_CURVE, COPY_LEGEND_MODULATOR, COPY_LEGEND_OUTPUT, COPY_MAP_AXIS_TICKS,
    COPY_SECTION_FORMANT_MAP_TITLE, COPY_SECTION_SPECTRUM_TITLE, format_formant_shift_zh,
    format_selected_band_readout_zh,
};
use crate::views::vocoder_filterbank_canvas_ui::state::{
    VOCODER_CANVAS_MAX_BANDS, VOCODER_FORMANT_SHIFT_MAX_ST, VOCODER_FORMANT_SHIFT_MIN_ST,
    VocoderCanvasAction, VocoderCanvasViewState, db_to_norm, gain_db_to_norm, norm_to_gain_db,
};
use crate::views::vocoder_filterbank_canvas_ui::theme_bridge::VocoderCanvasColors;

pub const SPECTRUM_MAX_PRIMITIVES: usize = 680;
pub const FORMANT_MAP_MAX_PRIMITIVES: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectrumPanelLayout {
    pub card_rect: Rect,
    pub plot_rect: Rect,
    pub freeze_rect: Rect,
    pub mute_rect: Rect,
    pub solo_rect: Rect,
    pub readout_rect: Rect,
}

impl SpectrumPanelLayout {
    #[must_use]
    pub fn compute(card_rect: Rect) -> Self {
        let right = card_rect.origin.x + card_rect.size.x - 12.0;
        let btn_y = card_rect.origin.y + 8.0;
        let btn_h = 22.0_f32;
        let freeze_w = 118.0_f32;
        let mute_w = 48.0_f32;
        let solo_w = 48.0_f32;
        let readout_w = 196.0_f32;

        let freeze_rect = Rect::new(right - freeze_w, btn_y, freeze_w, btn_h);
        let mute_rect = Rect::new(freeze_rect.origin.x - 6.0 - mute_w, btn_y, mute_w, btn_h);
        let solo_rect = Rect::new(mute_rect.origin.x - 6.0 - solo_w, btn_y, solo_w, btn_h);
        let readout_rect = Rect::new(
            solo_rect.origin.x - 8.0 - readout_w,
            btn_y,
            readout_w,
            btn_h,
        );

        let plot_x = card_rect.origin.x + 48.0;
        let plot_y = card_rect.origin.y + 38.0;
        let plot_w = (card_rect.size.x - 60.0).max(200.0);
        let plot_h = (card_rect.size.y - 58.0).max(90.0);
        let plot_rect = Rect::new(plot_x, plot_y, plot_w, plot_h);

        Self {
            card_rect,
            plot_rect,
            freeze_rect,
            mute_rect,
            solo_rect,
            readout_rect,
        }
    }

    #[must_use]
    pub fn band_column_rect(&self, band_index: usize, active_bands: usize) -> Rect {
        let count = active_bands.clamp(4, VOCODER_CANVAS_MAX_BANDS);
        let idx = band_index.min(count - 1);
        let slot_w = self.plot_rect.size.x / (count as f32);
        let x = self.plot_rect.origin.x + (idx as f32) * slot_w;
        Rect::new(x, self.plot_rect.origin.y, slot_w, self.plot_rect.size.y)
    }

    #[must_use]
    pub fn band_gain_handle_center(
        &self,
        band_index: usize,
        active_bands: usize,
        gain_db: f32,
    ) -> Vec2 {
        let col = self.band_column_rect(band_index, active_bands);
        let norm = gain_db_to_norm(gain_db);
        let cx = col.origin.x + col.size.x * 0.5;
        let cy = (self.plot_rect.origin.y + self.plot_rect.size.y * (1.0 - norm)).clamp(
            self.plot_rect.origin.y + 5.0,
            self.plot_rect.origin.y + self.plot_rect.size.y - 5.0,
        );
        Vec2::new(cx, cy)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpectrumPanelStats {
    pub rendered_bands: usize,
    pub gain_curve_segments: usize,
    pub total_primitives: usize,
}

pub fn push_spectrum_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocoderCanvasViewState,
    layout: &SpectrumPanelLayout,
    colors: &VocoderCanvasColors,
) -> SpectrumPanelStats {
    let start = cmds.len();
    let cr = layout.card_rect;
    let pr = layout.plot_rect;
    let active_bands = state.clamped_active_bands();
    let selected_idx = state.clamped_selected_band();
    let selected_band = state.bands[selected_idx];

    cmds.push(Draw2dCommand::RoundedRect {
        rect: cr,
        radii: [8.0; 4],
        fill: VocoderCanvasColors::draw2d(colors.card_bg),
        stroke: VocoderCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(cr.origin.x + 12.0, cr.origin.y + 10.0, 290.0, 16.0),
        COPY_SECTION_SPECTRUM_TITLE,
        11.5,
        VocoderCanvasColors::draw2d(colors.text_primary),
    ));

    let legend_items = [
        (COPY_LEGEND_MODULATOR, colors.modulator_bar),
        (COPY_LEGEND_OUTPUT, colors.output_bar),
        (COPY_LEGEND_CARRIER, colors.carrier_cap),
        (COPY_LEGEND_GAIN_CURVE, colors.gain_curve),
    ];
    let mut lx = cr.origin.x + 306.0;
    for (label, swatch) in legend_items {
        if lx + 56.0 < layout.readout_rect.origin.x {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(lx, cr.origin.y + 15.0, 8.0, 8.0),
                radii: [2.0; 4],
                fill: VocoderCanvasColors::draw2d(swatch),
                stroke: VocoderCanvasColors::draw2d_alpha(swatch, 0),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(lx + 11.0, cr.origin.y + 12.0, 48.0, 14.0),
                label,
                9.0,
                VocoderCanvasColors::draw2d(colors.text_secondary),
            ));
            lx += 60.0;
        }
    }

    let readout = format_selected_band_readout_zh(
        selected_idx as u8,
        selected_band.center_hz,
        selected_band.gain_db,
        selected_band.mute,
        selected_band.solo,
    );
    push_pill(
        cmds,
        layout.readout_rect,
        colors.overlay_bg,
        colors.border_subtle,
        colors.text_primary,
        &readout,
        9.0,
    );

    let solo_fill = if selected_band.solo {
        colors.status_warning
    } else {
        colors.panel_bg
    };
    let solo_fg = if selected_band.solo {
        colors.best_readable_text_on(solo_fill)
    } else {
        colors.text_primary
    };
    push_pill(
        cmds,
        layout.solo_rect,
        solo_fill,
        if selected_band.solo {
            colors.focus_ring
        } else {
            colors.control_border
        },
        solo_fg,
        COPY_BTN_SOLO,
        9.5,
    );

    let mute_fill = if selected_band.mute {
        colors.status_danger
    } else {
        colors.panel_bg
    };
    let mute_fg = if selected_band.mute {
        colors.best_readable_text_on(mute_fill)
    } else {
        colors.text_primary
    };
    push_pill(
        cmds,
        layout.mute_rect,
        mute_fill,
        if selected_band.mute {
            colors.focus_ring
        } else {
            colors.control_border
        },
        mute_fg,
        COPY_BTN_MUTE,
        9.5,
    );

    let freeze_fill = if state.freeze_enabled {
        colors.accent_primary
    } else {
        colors.panel_bg
    };
    let freeze_fg = if state.freeze_enabled {
        colors.best_readable_text_on(freeze_fill)
    } else {
        colors.text_primary
    };
    let freeze_label = if state.freeze_enabled {
        COPY_BTN_FREEZE_ON
    } else {
        COPY_BTN_FREEZE_OFF
    };
    push_pill(
        cmds,
        layout.freeze_rect,
        freeze_fill,
        if state.freeze_enabled {
            colors.focus_ring
        } else {
            colors.control_border
        },
        freeze_fg,
        freeze_label,
        9.5,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [5.0; 4],
        fill: VocoderCanvasColors::draw2d(colors.plot_bg),
        stroke: VocoderCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    for (idx, label) in COPY_DB_TICKS.iter().enumerate() {
        let frac = (idx as f32) / ((COPY_DB_TICKS.len() - 1) as f32);
        let y = pr.origin.y + frac * pr.size.y;
        if idx > 0 && idx + 1 < COPY_DB_TICKS.len() {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(pr.origin.x + 1.0, y),
                end: Vec2::new(pr.origin.x + pr.size.x - 1.0, y),
                color: VocoderCanvasColors::draw2d_alpha(colors.grid_minor, 150),
                width: 0.75,
                opacity: 1.0,
            });
        }
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cr.origin.x + 6.0,
                (y - 6.0).clamp(pr.origin.y, pr.origin.y + pr.size.y - 12.0),
                38.0,
                12.0,
            ),
            *label,
            8.5,
            VocoderCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    for (idx, label) in COPY_FREQ_TICKS.iter().enumerate() {
        let frac = (idx as f32) / ((COPY_FREQ_TICKS.len() - 1) as f32);
        let x = pr.origin.x + frac * pr.size.x;
        if idx > 0 && idx + 1 < COPY_FREQ_TICKS.len() {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, pr.origin.y + 1.0),
                end: Vec2::new(x, pr.origin.y + pr.size.y - 1.0),
                color: VocoderCanvasColors::draw2d_alpha(colors.grid_minor, 130),
                width: 0.75,
                opacity: 1.0,
            });
        }
        let label_x = (x - 18.0).clamp(pr.origin.x, pr.origin.x + pr.size.x - 40.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(label_x, pr.origin.y + pr.size.y + 3.0, 40.0, 12.0),
            *label,
            8.5,
            VocoderCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    let sel_col = layout.band_column_rect(selected_idx, active_bands);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            sel_col.origin.x + 1.0,
            pr.origin.y + 1.0,
            (sel_col.size.x - 2.0).max(2.0),
            (pr.size.y - 2.0).max(2.0),
        ),
        fill: VocoderCanvasColors::draw2d_alpha(colors.selection_fill, 150),
        stroke: VocoderCanvasColors::draw2d(colors.selection_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mut gain_points = [Vec2::ZERO; VOCODER_CANVAS_MAX_BANDS];
    for (idx, gain_slot) in gain_points.iter_mut().enumerate().take(active_bands) {
        let band = state.bands[idx];
        let col = layout.band_column_rect(idx, active_bands);
        let audible = state.is_band_audible(idx);
        let pad_x = (col.size.x * 0.14).clamp(1.5, 4.0);
        let bar_w = (col.size.x - pad_x * 2.0).max(3.0);
        let bar_x = col.origin.x + pad_x;

        let mod_h = (db_to_norm(band.modulator_db) * (pr.size.y - 6.0)).max(2.0);
        let mod_y = pr.origin.y + pr.size.y - mod_h - 1.0;
        let mod_alpha = if audible { 145_u8 } else { 55_u8 };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(bar_x, mod_y, bar_w, mod_h),
            fill: VocoderCanvasColors::draw2d_alpha(colors.modulator_bar, mod_alpha),
            stroke: VocoderCanvasColors::draw2d_alpha(colors.modulator_bar, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let out_h = (db_to_norm(band.output_db) * (pr.size.y - 6.0)).max(2.0);
        let out_y = pr.origin.y + pr.size.y - out_h - 1.0;
        let inner_w = (bar_w * 0.62).max(2.0);
        let inner_x = bar_x + (bar_w - inner_w) * 0.5;
        let out_color = if band.mute {
            colors.text_disabled
        } else if band.solo {
            colors.status_warning
        } else if idx == selected_idx {
            colors.accent_hover
        } else {
            colors.output_bar
        };
        let out_alpha = if audible { 230_u8 } else { 85_u8 };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(inner_x, out_y, inner_w, out_h),
            fill: VocoderCanvasColors::draw2d_alpha(out_color, out_alpha),
            stroke: VocoderCanvasColors::draw2d_alpha(out_color, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let car_y =
            (pr.origin.y + pr.size.y - db_to_norm(band.carrier_db) * (pr.size.y - 6.0) - 2.0)
                .clamp(pr.origin.y + 2.0, pr.origin.y + pr.size.y - 3.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(bar_x, car_y),
            end: Vec2::new(bar_x + bar_w, car_y),
            color: VocoderCanvasColors::draw2d(colors.carrier_cap),
            width: 2.0,
            opacity: 1.0,
        });

        *gain_slot = layout.band_gain_handle_center(idx, active_bands, band.gain_db);
    }

    let gain_curve_segments = active_bands.saturating_sub(1);
    for idx in 0..gain_curve_segments {
        cmds.push(Draw2dCommand::Line {
            start: gain_points[idx],
            end: gain_points[idx + 1],
            color: VocoderCanvasColors::draw2d(colors.gain_curve),
            width: 1.8,
            opacity: 1.0,
        });
    }

    for (idx, pt) in gain_points.iter().enumerate().take(active_bands) {
        let is_selected = idx == selected_idx;
        let radius = if is_selected { 4.8_f32 } else { 2.6_f32 };
        let fill = if is_selected {
            colors.focus_ring
        } else {
            colors.gain_node
        };
        cmds.push(Draw2dCommand::Circle {
            center: *pt,
            radius,
            fill: VocoderCanvasColors::draw2d(fill),
            stroke: VocoderCanvasColors::draw2d(colors.plot_bg),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    SpectrumPanelStats {
        rendered_bands: active_bands,
        gain_curve_segments,
        total_primitives: cmds.len().saturating_sub(start),
    }
}

#[must_use]
pub fn hit_test_spectrum_panel(
    state: &VocoderCanvasViewState,
    layout: &SpectrumPanelLayout,
    x: f32,
    y: f32,
) -> Option<VocoderCanvasAction> {
    let selected = state.clamped_selected_band() as u8;
    if rect_contains(layout.freeze_rect, x, y) {
        return Some(VocoderCanvasAction::ToggleFreeze);
    }
    if rect_contains(layout.solo_rect, x, y) {
        return Some(VocoderCanvasAction::ToggleBandSolo(selected));
    }
    if rect_contains(layout.mute_rect, x, y) {
        return Some(VocoderCanvasAction::ToggleBandMute(selected));
    }

    if !rect_contains(layout.plot_rect, x, y) {
        return None;
    }

    let active_bands = state.clamped_active_bands();
    let rel_x = ((x - layout.plot_rect.origin.x) / layout.plot_rect.size.x).clamp(0.0, 0.9999);
    let band_idx = ((rel_x * (active_bands as f32)) as usize).min(active_bands - 1);
    let handle =
        layout.band_gain_handle_center(band_idx, active_bands, state.bands[band_idx].gain_db);
    let dx = x - handle.x;
    let dy = y - handle.y;
    if dx * dx + dy * dy <= 10.0 * 10.0 {
        let norm_y =
            (1.0 - (y - layout.plot_rect.origin.y) / layout.plot_rect.size.y).clamp(0.0, 1.0);
        let gain_db = norm_to_gain_db(norm_y);
        return Some(VocoderCanvasAction::SetBandGainDb {
            band_index: band_idx as u8,
            gain_db,
        });
    }

    Some(VocoderCanvasAction::SelectBand(band_idx as u8))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormantMapPanelLayout {
    pub card_rect: Rect,
    pub plot_rect: Rect,
}

impl FormantMapPanelLayout {
    #[must_use]
    pub fn compute(card_rect: Rect) -> Self {
        let plot_x = card_rect.origin.x + 42.0;
        let plot_y = card_rect.origin.y + 34.0;
        let plot_w = (card_rect.size.x - 56.0).max(120.0);
        let plot_h = (card_rect.size.y - 54.0).max(80.0);
        Self {
            card_rect,
            plot_rect: Rect::new(plot_x, plot_y, plot_w, plot_h),
        }
    }

    #[must_use]
    pub fn point_for_norm(&self, x_norm: f32, y_norm: f32) -> Vec2 {
        let nx = if x_norm.is_finite() {
            x_norm.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let ny = if y_norm.is_finite() {
            y_norm.clamp(0.0, 1.0)
        } else {
            0.5
        };
        Vec2::new(
            self.plot_rect.origin.x + nx * self.plot_rect.size.x,
            self.plot_rect.origin.y + (1.0 - ny) * self.plot_rect.size.y,
        )
    }

    #[must_use]
    pub fn center_handle_pos(&self, state: &VocoderCanvasViewState) -> Vec2 {
        let mid_idx = VOCODER_CANVAS_MAX_BANDS / 2;
        let y_norm = state.formant_map_y[mid_idx];
        let pt = self.point_for_norm(0.5, y_norm);
        Vec2::new(
            pt.x.clamp(
                self.plot_rect.origin.x + 8.0,
                self.plot_rect.origin.x + self.plot_rect.size.x - 8.0,
            ),
            pt.y.clamp(
                self.plot_rect.origin.y + 8.0,
                self.plot_rect.origin.y + self.plot_rect.size.y - 8.0,
            ),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormantMapPanelStats {
    pub diagonal_dashes: usize,
    pub curve_segments: usize,
    pub total_primitives: usize,
}

pub fn push_formant_map_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocoderCanvasViewState,
    layout: &FormantMapPanelLayout,
    colors: &VocoderCanvasColors,
) -> FormantMapPanelStats {
    let start = cmds.len();
    let cr = layout.card_rect;
    let pr = layout.plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: cr,
        radii: [8.0; 4],
        fill: VocoderCanvasColors::draw2d(colors.card_bg),
        stroke: VocoderCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(cr.origin.x + 12.0, cr.origin.y + 9.0, 150.0, 16.0),
        COPY_SECTION_FORMANT_MAP_TITLE,
        11.5,
        VocoderCanvasColors::draw2d(colors.text_primary),
    ));

    let shift_text = format_formant_shift_zh(state.formant_shift_semitones, state.bandwidth_scale);
    let readout_w = 192.0_f32.min((cr.size.x - 170.0).max(120.0));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            cr.origin.x + cr.size.x - readout_w - 12.0,
            cr.origin.y + 10.0,
            readout_w,
            14.0,
        ),
        &shift_text,
        9.5,
        VocoderCanvasColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [5.0; 4],
        fill: VocoderCanvasColors::draw2d(colors.plot_bg),
        stroke: VocoderCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    for idx in 1..4 {
        let frac = (idx as f32) / 4.0;
        let gx = pr.origin.x + frac * pr.size.x;
        let gy = pr.origin.y + frac * pr.size.y;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, pr.origin.y + 1.0),
            end: Vec2::new(gx, pr.origin.y + pr.size.y - 1.0),
            color: VocoderCanvasColors::draw2d_alpha(colors.grid_minor, 140),
            width: 0.75,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(pr.origin.x + 1.0, gy),
            end: Vec2::new(pr.origin.x + pr.size.x - 1.0, gy),
            color: VocoderCanvasColors::draw2d_alpha(colors.grid_minor, 140),
            width: 0.75,
            opacity: 1.0,
        });
    }

    for (idx, tick) in COPY_MAP_AXIS_TICKS.iter().enumerate() {
        let frac = (idx as f32) / ((COPY_MAP_AXIS_TICKS.len() - 1) as f32);
        let tx = (pr.origin.x + frac * pr.size.x - 8.0)
            .clamp(pr.origin.x, pr.origin.x + pr.size.x - 20.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(tx, pr.origin.y + pr.size.y + 3.0, 20.0, 12.0),
            *tick,
            8.5,
            VocoderCanvasColors::draw2d(colors.text_secondary),
        ));
        let ty = (pr.origin.y + (1.0 - frac) * pr.size.y - 6.0)
            .clamp(pr.origin.y, pr.origin.y + pr.size.y - 12.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(cr.origin.x + 10.0, ty, 24.0, 12.0),
            *tick,
            8.5,
            VocoderCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            pr.origin.x + pr.size.x * 0.5 - 24.0,
            pr.origin.y + pr.size.y + 3.0,
            52.0,
            12.0,
        ),
        COPY_AXIS_INPUT_BAND,
        8.5,
        VocoderCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 6.0, pr.origin.y + 4.0, 56.0, 12.0),
        COPY_AXIS_OUTPUT_BAND,
        8.5,
        VocoderCanvasColors::draw2d(colors.text_secondary),
    ));

    let diagonal_dashes = 14_usize;
    for idx in 0..diagonal_dashes {
        let t0 = (idx as f32) / (diagonal_dashes as f32);
        let t1 = (t0 + 0.55 / (diagonal_dashes as f32)).min(1.0);
        cmds.push(Draw2dCommand::Line {
            start: layout.point_for_norm(t0, t0),
            end: layout.point_for_norm(t1, t1),
            color: VocoderCanvasColors::draw2d_alpha(colors.grid_major, 190),
            width: 1.0,
            opacity: 1.0,
        });
    }

    let curve_segments = VOCODER_CANVAS_MAX_BANDS - 1;
    for idx in 0..curve_segments {
        let x0 = (idx as f32) / (curve_segments as f32);
        let x1 = ((idx + 1) as f32) / (curve_segments as f32);
        let y0 = state.formant_map_y[idx];
        let y1 = state.formant_map_y[idx + 1];
        cmds.push(Draw2dCommand::Line {
            start: layout.point_for_norm(x0, y0),
            end: layout.point_for_norm(x1, y1),
            color: VocoderCanvasColors::draw2d(colors.mapping_curve),
            width: 2.2,
            opacity: 1.0,
        });
    }

    let handle = layout.center_handle_pos(state);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(handle.x, pr.origin.y + 2.0),
        end: Vec2::new(handle.x, pr.origin.y + pr.size.y - 2.0),
        color: VocoderCanvasColors::draw2d_alpha(colors.focus_ring, 100),
        width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: handle,
        radius: 6.5,
        fill: VocoderCanvasColors::draw2d(colors.accent_primary),
        stroke: VocoderCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 1.6,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: handle,
        radius: 2.5,
        fill: VocoderCanvasColors::draw2d(colors.best_readable_text_on(colors.accent_primary)),
        stroke: VocoderCanvasColors::draw2d_alpha(colors.canvas_bg, 0),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    FormantMapPanelStats {
        diagonal_dashes,
        curve_segments,
        total_primitives: cmds.len().saturating_sub(start),
    }
}

#[must_use]
pub fn hit_test_formant_map_panel(
    layout: &FormantMapPanelLayout,
    x: f32,
    y: f32,
) -> Option<VocoderCanvasAction> {
    if !rect_contains(layout.plot_rect, x, y) {
        return None;
    }
    let norm_y = (1.0 - (y - layout.plot_rect.origin.y) / layout.plot_rect.size.y).clamp(0.0, 1.0);
    let delta = norm_y - 0.5;
    let semitones =
        (delta / 0.22 * 12.0).clamp(VOCODER_FORMANT_SHIFT_MIN_ST, VOCODER_FORMANT_SHIFT_MAX_ST);
    Some(VocoderCanvasAction::DragFormantShift(semitones))
}

fn push_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
    label: &str,
    font_size: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: VocoderCanvasColors::draw2d(fill),
        stroke: VocoderCanvasColors::draw2d(stroke),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + (rect.size.y - font_size) * 0.5 - 1.0,
            (rect.size.x - 12.0).max(8.0),
            font_size + 3.0,
        ),
        label,
        font_size,
        VocoderCanvasColors::draw2d(text_color),
    ));
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
