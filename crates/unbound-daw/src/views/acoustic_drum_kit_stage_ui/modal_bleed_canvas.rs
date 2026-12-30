use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use super::copy::{
    COPY_BLEED_TITLE, COPY_CENTER_LABEL, COPY_EDGE_LABEL, COPY_LEFT_SHORT, COPY_MASTER_OUT_LABEL,
    COPY_MODAL_TITLE, COPY_RIGHT_SHORT, COPY_SNARE_SYMPATHY_LABEL, COPY_STRIKE_TITLE,
    DRUM_PIECE_NAMES_ZH, DRUM_PIECE_SHORT_ZH, format_db_zh, format_freq_zh, format_percent_zh,
};
use super::state::{
    ACDRUM_BLEED_HEATMAP_BUDGET, ACDRUM_MODAL_SPECTRUM_BUDGET, AcousticDrumStageHit,
    AcousticDrumStageViewState, DRUM_PIECE_COUNT, MODAL_SPECTRUM_POINTS,
};
use super::theme_bridge::AcousticDrumStageColors;

const FREQ_MIN_HZ: f32 = 30.0;
const FREQ_MAX_HZ: f32 = 16000.0;
const FREQ_TICKS: [(f32, &str); 5] = [
    (30.0, "30 赫兹"),
    (200.0, "200 赫兹"),
    (1000.0, "1 千赫"),
    (4000.0, "4 千赫"),
    (16000.0, "16 千赫"),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModalSpectrumLayout {
    pub panel_rect: Rect,
    pub spectrum_rect: Rect,
    pub target_center: Vec2,
    pub target_radius: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BleedHeatmapLayout {
    pub panel_rect: Rect,
    pub grid_rect: Rect,
    pub sympathy_rect: Rect,
    pub meter_l_rect: Rect,
    pub meter_r_rect: Rect,
}

#[must_use]
fn safe_non_neg(v: f32) -> f32 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

#[must_use]
fn safe_coord(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

#[must_use]
fn freq_norm_log(hz: f32) -> f32 {
    let clamped = if hz.is_finite() {
        hz.clamp(FREQ_MIN_HZ, FREQ_MAX_HZ)
    } else {
        FREQ_MIN_HZ
    };
    let min_ln = FREQ_MIN_HZ.ln();
    let max_ln = FREQ_MAX_HZ.ln();
    ((clamped.ln() - min_ln) / (max_ln - min_ln)).clamp(0.0, 1.0)
}

#[must_use]
fn bin_to_freq_hz(bin: usize) -> f32 {
    let t = (bin.min(MODAL_SPECTRUM_POINTS - 1) as f32) / ((MODAL_SPECTRUM_POINTS - 1) as f32);
    let min_ln = FREQ_MIN_HZ.ln();
    let max_ln = FREQ_MAX_HZ.ln();
    (min_ln + t * (max_ln - min_ln)).exp()
}

impl ModalSpectrumLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let px = safe_coord(panel_rect.origin.x);
        let py = safe_coord(panel_rect.origin.y);
        let pw = safe_non_neg(panel_rect.size.x);
        let ph = safe_non_neg(panel_rect.size.y);
        let safe_panel = Rect::new(px, py, pw, ph);

        let pad = (pw.min(ph) * 0.04).clamp(0.0, 10.0);
        let header_h = (ph * 0.14).clamp(0.0, 26.0).min(ph);
        let footer_h = (ph * 0.10).clamp(0.0, 18.0).min((ph - header_h).max(0.0));
        let inner_x = px + pad;
        let inner_y = py + header_h;
        let inner_w = (pw - pad * 2.0).max(0.0);
        let inner_h = (ph - header_h - pad - footer_h).max(0.0);

        let gap = (inner_w * 0.025).clamp(0.0, 10.0);
        let target_area_w = (inner_w * 0.28)
            .min(inner_h.max(24.0) + 16.0)
            .min(inner_w * 0.40);
        let spec_w = (inner_w - target_area_w - gap).max(0.0);
        let spectrum_rect = Rect::new(inner_x, inner_y, spec_w, inner_h);

        let target_x = inner_x + spec_w + gap;
        let target_cx = target_x + target_area_w * 0.5;
        let target_cy = inner_y + inner_h * 0.52;
        let target_radius = (target_area_w.min(inner_h) * 0.42).max(0.0);

        Self {
            panel_rect: safe_panel,
            spectrum_rect,
            target_center: Vec2::new(target_cx, target_cy),
            target_radius,
        }
    }
}

impl BleedHeatmapLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let px = safe_coord(panel_rect.origin.x);
        let py = safe_coord(panel_rect.origin.y);
        let pw = safe_non_neg(panel_rect.size.x);
        let ph = safe_non_neg(panel_rect.size.y);
        let safe_panel = Rect::new(px, py, pw, ph);

        let pad = (pw.min(ph) * 0.04).clamp(0.0, 10.0);
        let header_h = (ph * 0.14).clamp(0.0, 26.0).min(ph);
        let sympathy_h = (ph * 0.14).clamp(0.0, 24.0).min((ph - header_h).max(0.0));
        let gap = (pw.min(ph) * 0.025).clamp(0.0, 8.0);

        let inner_x = px + pad;
        let inner_y = py + header_h;
        let inner_w = (pw - pad * 2.0).max(0.0);
        let body_h = (ph - header_h - sympathy_h - pad - gap).max(0.0);

        let meter_block_w = (inner_w * 0.18).clamp(0.0, 68.0).min(inner_w * 0.35);
        let label_margin = if inner_w >= 140.0 && body_h >= 90.0 {
            16.0
        } else {
            0.0
        };
        let grid_avail_w = (inner_w - meter_block_w - gap - label_margin).max(0.0);
        let grid_avail_h = (body_h - label_margin).max(0.0);
        let grid_rect = Rect::new(
            inner_x + label_margin,
            inner_y + label_margin,
            grid_avail_w,
            grid_avail_h,
        );

        let meter_x = inner_x + inner_w - meter_block_w;
        let bar_gap = (meter_block_w * 0.14).clamp(2.0, 8.0);
        let bar_w = ((meter_block_w - bar_gap * 3.0) * 0.5).max(0.0);
        let meter_top = inner_y + label_margin;
        let meter_h = (body_h - label_margin - 14.0).max(0.0);
        let meter_l_rect = Rect::new(meter_x + bar_gap, meter_top, bar_w, meter_h);
        let meter_r_rect = Rect::new(meter_x + bar_gap * 2.0 + bar_w, meter_top, bar_w, meter_h);

        let sympathy_rect = Rect::new(inner_x, inner_y + body_h + gap, inner_w, sympathy_h);

        Self {
            panel_rect: safe_panel,
            grid_rect,
            sympathy_rect,
            meter_l_rect,
            meter_r_rect,
        }
    }
}

pub fn push_modal_spectrum_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticDrumStageViewState,
    layout: &ModalSpectrumLayout,
    colors: &AcousticDrumStageColors,
) -> usize {
    let start_len = cmds.len();
    let pr = layout.panel_rect;
    let sr = layout.spectrum_rect;
    if pr.size.x <= 1.0 || pr.size.y <= 1.0 {
        return 0;
    }

    let clean = state.sanitized();
    let panel_border = colors.border_contrast_color(colors.panel_bg);
    let plot_border = colors.border_contrast_color(colors.plot_bg);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: AcousticDrumStageColors::draw2d(colors.panel_bg),
        stroke: AcousticDrumStageColors::draw2d(panel_border),
        stroke_width: 1.25,
        opacity: 1.0,
    });

    let title_h = (sr.origin.y - pr.origin.y).max(0.0);
    if title_h >= 12.0 && pr.size.x >= 60.0 {
        let piece_name = DRUM_PIECE_NAMES_ZH[clean.selected_piece.index()];
        let peak_hz = bin_to_freq_hz(clean.modal_peak_bin);
        let header_text = format!(
            "{COPY_MODAL_TITLE} · {piece_name} · {}",
            format_freq_zh(peak_hz)
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pr.origin.x + 10.0,
                pr.origin.y + 4.0,
                (pr.size.x - 20.0).max(0.0),
                (title_h - 6.0).max(0.0),
            ),
            header_text,
            (title_h * 0.46).clamp(8.5, 13.0),
            AcousticDrumStageColors::draw2d(colors.text_primary),
        ));
    }

    if sr.size.x > 6.0 && sr.size.y > 6.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: sr,
            radii: [5.0; 4],
            fill: AcousticDrumStageColors::draw2d(colors.plot_bg),
            stroke: AcousticDrumStageColors::draw2d(plot_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let grid_stroke = AcousticDrumStageColors::draw2d_alpha(plot_border, 110);
        let mut gy = 1usize;
        while gy <= 3 {
            let y = sr.origin.y + sr.size.y * (gy as f32 / 4.0);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(sr.origin.x + 1.0, y),
                end: Vec2::new(sr.origin.x + sr.size.x - 1.0, y),
                color: grid_stroke,
                width: 1.0,
                opacity: 0.45,
            });
            gy += 1;
        }

        let show_ticks =
            sr.size.x >= 180.0 && pr.origin.y + pr.size.y - (sr.origin.y + sr.size.y) >= 12.0;
        let tick_y = sr.origin.y + sr.size.y + 2.0;
        let tick_h = (pr.origin.y + pr.size.y - tick_y - 2.0).max(0.0);
        let mut ti = 0usize;
        while ti < FREQ_TICKS.len() {
            let (hz, label) = FREQ_TICKS[ti];
            let x = sr.origin.x + freq_norm_log(hz) * sr.size.x;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, sr.origin.y + 1.0),
                end: Vec2::new(x, sr.origin.y + sr.size.y - 1.0),
                color: grid_stroke,
                width: 1.0,
                opacity: 0.45,
            });
            if show_ticks && tick_h >= 8.0 {
                let lw = 44.0_f32.min(sr.size.x * 0.25);
                let lx = (x - lw * 0.5)
                    .clamp(sr.origin.x, (sr.origin.x + sr.size.x - lw).max(sr.origin.x));
                cmds.push(Draw2dCommand::text(
                    Rect::new(lx, tick_y, lw, tick_h),
                    label,
                    8.5,
                    AcousticDrumStageColors::draw2d(colors.text_secondary),
                ));
            }
            ti += 1;
        }

        let mut prev_pt = Vec2::new(sr.origin.x, sr.origin.y + sr.size.y);
        let mut peak_pt = prev_pt;
        let mut i = 0usize;
        while i < MODAL_SPECTRUM_POINTS {
            let t = i as f32 / (MODAL_SPECTRUM_POINTS - 1) as f32;
            let norm = ((clean.modal_spectrum_db[i] + 80.0) / 80.0).clamp(0.0, 1.0);
            let x = sr.origin.x + 2.0 + t * (sr.size.x - 4.0).max(0.0);
            let y = sr.origin.y + sr.size.y - 2.0 - norm * (sr.size.y - 4.0).max(0.0);
            let cur = Vec2::new(x, y);
            if i == clean.modal_peak_bin {
                peak_pt = cur;
            }
            if i > 0 {
                cmds.push(Draw2dCommand::Line {
                    start: prev_pt,
                    end: cur,
                    color: AcousticDrumStageColors::draw2d(colors.waveform_stroke),
                    width: 1.6,
                    opacity: 0.96,
                });
            }
            prev_pt = cur;
            i += 1;
        }

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(peak_pt.x, sr.origin.y + sr.size.y - 2.0),
            end: peak_pt,
            color: AcousticDrumStageColors::draw2d(colors.accent_primary),
            width: 1.4,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::Circle {
            center: peak_pt,
            radius: 4.0_f32.min(sr.size.x * 0.1).min(sr.size.y * 0.1).max(1.0),
            fill: AcousticDrumStageColors::draw2d(colors.accent_primary),
            stroke: AcousticDrumStageColors::draw2d(colors.text_on_accent),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    let r = layout.target_radius;
    let tc = layout.target_center;
    if r >= 6.0 {
        let rings = [1.0_f32, 0.66_f32, 0.33_f32];
        let mut ri = 0usize;
        while ri < rings.len() {
            cmds.push(Draw2dCommand::Circle {
                center: tc,
                radius: (r * rings[ri]).max(1.0),
                fill: if ri == 0 {
                    AcousticDrumStageColors::draw2d(colors.card_bg)
                } else {
                    AcousticDrumStageColors::draw2d_alpha(colors.card_bg, 0)
                },
                stroke: AcousticDrumStageColors::draw2d(if ri == 0 {
                    colors.border_contrast_color(colors.card_bg)
                } else {
                    colors.accent_soft
                }),
                stroke_width: if ri == 0 { 1.4 } else { 1.0 },
                opacity: 1.0,
            });
            ri += 1;
        }

        let cross_color = AcousticDrumStageColors::draw2d_alpha(colors.border_strong, 140);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(tc.x - r, tc.y),
            end: Vec2::new(tc.x + r, tc.y),
            color: cross_color,
            width: 1.0,
            opacity: 0.65,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(tc.x, tc.y - r),
            end: Vec2::new(tc.x, tc.y + r),
            color: cross_color,
            width: 1.0,
            opacity: 0.65,
        });

        let dot_r = (r * 0.12).clamp(2.5, 6.0);
        let max_offset = (r - dot_r).max(0.0);
        let dist = clean.strike_radius.clamp(0.0, 1.0) * max_offset;
        let dot_center = Vec2::new(
            tc.x + clean.strike_angle_rad.cos() * dist,
            tc.y + clean.strike_angle_rad.sin() * dist,
        );
        cmds.push(Draw2dCommand::Circle {
            center: dot_center,
            radius: dot_r,
            fill: AcousticDrumStageColors::draw2d(colors.accent_primary),
            stroke: AcousticDrumStageColors::draw2d(colors.selection_border),
            stroke_width: 1.2,
            opacity: 1.0,
        });

        if r >= 22.0 {
            let label_w = (r * 2.0).min(pr.size.x * 0.35);
            let title_x = (tc.x - label_w * 0.5).clamp(
                pr.origin.x + 2.0,
                (pr.origin.x + pr.size.x - label_w - 2.0).max(pr.origin.x + 2.0),
            );
            let title_y = (tc.y - r - 15.0).max(pr.origin.y + 4.0);
            cmds.push(Draw2dCommand::text(
                Rect::new(title_x, title_y, label_w, 13.0),
                COPY_STRIKE_TITLE,
                9.0,
                AcousticDrumStageColors::draw2d(colors.text_primary),
            ));
            let foot_y = (tc.y + r + 2.0).min(pr.origin.y + pr.size.y - 14.0);
            let foot_text = format!(
                "{COPY_CENTER_LABEL}→{COPY_EDGE_LABEL} {}",
                format_percent_zh(clean.strike_radius)
            );
            cmds.push(Draw2dCommand::text(
                Rect::new(title_x, foot_y, label_w, 12.0),
                foot_text,
                8.5,
                AcousticDrumStageColors::draw2d(colors.text_secondary),
            ));
        }
    }

    let written = cmds.len().saturating_sub(start_len);
    if written > ACDRUM_MODAL_SPECTRUM_BUDGET {
        cmds.truncate(start_len + ACDRUM_MODAL_SPECTRUM_BUDGET);
        return ACDRUM_MODAL_SPECTRUM_BUDGET;
    }
    written
}

pub fn push_bleed_heatmap_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticDrumStageViewState,
    layout: &BleedHeatmapLayout,
    colors: &AcousticDrumStageColors,
) -> usize {
    let start_len = cmds.len();
    let pr = layout.panel_rect;
    let gr = layout.grid_rect;
    if pr.size.x <= 1.0 || pr.size.y <= 1.0 {
        return 0;
    }

    let clean = state.sanitized();
    let panel_border = colors.border_contrast_color(colors.panel_bg);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: AcousticDrumStageColors::draw2d(colors.panel_bg),
        stroke: AcousticDrumStageColors::draw2d(panel_border),
        stroke_width: 1.25,
        opacity: 1.0,
    });

    let title_h = (gr.origin.y - pr.origin.y).clamp(0.0, 24.0);
    if title_h >= 12.0 && pr.size.x >= 60.0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pr.origin.x + 10.0,
                pr.origin.y + 4.0,
                (pr.size.x - 20.0).max(0.0),
                (title_h - 4.0).max(0.0),
            ),
            COPY_BLEED_TITLE,
            (title_h * 0.48).clamp(8.5, 13.0),
            AcousticDrumStageColors::draw2d(colors.text_primary),
        ));
    }

    if gr.size.x > 8.0 && gr.size.y > 8.0 {
        let cell_w = gr.size.x / DRUM_PIECE_COUNT as f32;
        let cell_h = gr.size.y / DRUM_PIECE_COUNT as f32;
        let show_labels = cell_w >= 14.0 && cell_h >= 10.0 && gr.origin.x - pr.origin.x >= 14.0;

        let mut row = 0usize;
        while row < DRUM_PIECE_COUNT {
            if show_labels {
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        pr.origin.x + 4.0,
                        gr.origin.y + row as f32 * cell_h + 1.0,
                        14.0,
                        cell_h.max(10.0),
                    ),
                    DRUM_PIECE_SHORT_ZH[row],
                    8.5,
                    AcousticDrumStageColors::draw2d(colors.text_secondary),
                ));
            }
            let mut col = 0usize;
            while col < DRUM_PIECE_COUNT {
                if row == 0 && show_labels {
                    cmds.push(Draw2dCommand::text(
                        Rect::new(
                            gr.origin.x + col as f32 * cell_w + 1.0,
                            (gr.origin.y - 13.0).max(pr.origin.y + 4.0),
                            cell_w.max(12.0),
                            12.0,
                        ),
                        DRUM_PIECE_SHORT_ZH[col],
                        8.5,
                        AcousticDrumStageColors::draw2d(colors.text_secondary),
                    ));
                }
                let energy = clean.bleed_matrix[row][col];
                let fill_rgb = colors.heat_color_for_energy(energy);
                let cell_rect = Rect::new(
                    gr.origin.x + col as f32 * cell_w + 0.75,
                    gr.origin.y + row as f32 * cell_h + 0.75,
                    (cell_w - 1.5).max(1.0),
                    (cell_h - 1.5).max(1.0),
                );
                let stroke_rgb = if row == clean.selected_piece.index() {
                    colors.selection_border
                } else {
                    panel_border
                };
                cmds.push(Draw2dCommand::Rect {
                    rect: cell_rect,
                    fill: AcousticDrumStageColors::draw2d(fill_rgb),
                    stroke: AcousticDrumStageColors::draw2d(stroke_rgb),
                    stroke_width: if row == clean.selected_piece.index() {
                        1.1
                    } else {
                        0.6
                    },
                    opacity: 1.0,
                });
                col += 1;
            }
            row += 1;
        }
    }

    let ml = layout.meter_l_rect;
    let mr = layout.meter_r_rect;
    if ml.size.x >= 4.0 && ml.size.y >= 12.0 && mr.size.x >= 4.0 {
        let meters = [
            (ml, clean.master_peak_l, COPY_LEFT_SHORT),
            (mr, clean.master_peak_r, COPY_RIGHT_SHORT),
        ];
        let mut mi = 0usize;
        while mi < meters.len() {
            let (rect, peak, label) = meters[mi];
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [3.0; 4],
                fill: AcousticDrumStageColors::draw2d(colors.meter_track_bg),
                stroke: AcousticDrumStageColors::draw2d(panel_border),
                stroke_width: 0.9,
                opacity: 1.0,
            });
            let fill_h = (rect.size.y - 2.0).max(0.0) * peak.clamp(0.0, 1.0);
            if fill_h > 1.0 {
                let meter_rgb = if peak > 0.88 {
                    colors.meter_red
                } else if peak > 0.65 {
                    colors.meter_yellow
                } else {
                    colors.meter_green
                };
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(
                        rect.origin.x + 1.0,
                        rect.origin.y + rect.size.y - 1.0 - fill_h,
                        (rect.size.x - 2.0).max(1.0),
                        fill_h,
                    ),
                    fill: AcousticDrumStageColors::draw2d(meter_rgb),
                    stroke: AcousticDrumStageColors::draw2d_alpha(meter_rgb, 0),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
            let lbl_y = (rect.origin.y + rect.size.y + 1.0).min(pr.origin.y + pr.size.y - 12.0);
            cmds.push(Draw2dCommand::text(
                Rect::new(rect.origin.x, lbl_y, rect.size.x.max(12.0), 12.0),
                label,
                8.5,
                AcousticDrumStageColors::draw2d(colors.text_secondary),
            ));
            mi += 1;
        }
        let m_title_x = ml.origin.x;
        let m_title_w = (mr.origin.x + mr.size.x - ml.origin.x).max(24.0);
        if ml.origin.y - pr.origin.y >= 16.0 {
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    m_title_x,
                    (ml.origin.y - 14.0).max(pr.origin.y + 4.0),
                    m_title_w,
                    12.0,
                ),
                COPY_MASTER_OUT_LABEL,
                8.0,
                AcousticDrumStageColors::draw2d(colors.text_primary),
            ));
        }
    }

    let sym = layout.sympathy_rect;
    if sym.size.x >= 40.0 && sym.size.y >= 10.0 {
        let track_h = (sym.size.y * 0.42).clamp(4.0, 10.0);
        let track_y = sym.origin.y + sym.size.y - track_h;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(sym.origin.x, track_y, sym.size.x, track_h),
            radii: [3.0; 4],
            fill: AcousticDrumStageColors::draw2d(colors.meter_track_bg),
            stroke: AcousticDrumStageColors::draw2d(panel_border),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        let fill_w = (sym.size.x - 2.0).max(0.0) * clean.snare_sympathy.clamp(0.0, 1.0);
        if fill_w > 1.0 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    sym.origin.x + 1.0,
                    track_y + 1.0,
                    fill_w,
                    (track_h - 2.0).max(1.0),
                ),
                radii: [2.0; 4],
                fill: AcousticDrumStageColors::draw2d(colors.status_warning),
                stroke: AcousticDrumStageColors::draw2d_alpha(colors.status_warning, 0),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        let sym_label = format!(
            "{COPY_SNARE_SYMPATHY_LABEL} {} · {} {}",
            format_percent_zh(clean.snare_sympathy),
            COPY_MASTER_OUT_LABEL,
            format_db_zh(clean.master_peak_l.max(clean.master_peak_r))
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                sym.origin.x,
                sym.origin.y,
                sym.size.x,
                (sym.size.y - track_h).max(10.0),
            ),
            sym_label,
            8.5,
            AcousticDrumStageColors::draw2d(colors.text_primary),
        ));
    }

    let written = cmds.len().saturating_sub(start_len);
    if written > ACDRUM_BLEED_HEATMAP_BUDGET {
        cmds.truncate(start_len + ACDRUM_BLEED_HEATMAP_BUDGET);
        return ACDRUM_BLEED_HEATMAP_BUDGET;
    }
    written
}

#[must_use]
pub fn hit_test_modal_target(
    layout: &ModalSpectrumLayout,
    point: Vec2,
) -> Option<AcousticDrumStageHit> {
    if !point.x.is_finite() || !point.y.is_finite() || layout.target_radius <= 0.0 {
        return None;
    }
    let dx = point.x - layout.target_center.x;
    let dy = point.y - layout.target_center.y;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist <= layout.target_radius {
        Some(AcousticDrumStageHit::StrikeTarget {
            strike_radius: (dist / layout.target_radius).clamp(0.0, 1.0),
            strike_angle_rad: dy.atan2(dx),
        })
    } else {
        None
    }
}

#[must_use]
pub fn hit_test_bleed_grid(
    layout: &BleedHeatmapLayout,
    point: Vec2,
) -> Option<AcousticDrumStageHit> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return None;
    }
    let gr = layout.grid_rect;
    if gr.size.x <= 0.0 || gr.size.y <= 0.0 {
        return None;
    }
    let rel_x = point.x - gr.origin.x;
    let rel_y = point.y - gr.origin.y;
    if rel_x < 0.0 || rel_y < 0.0 || rel_x >= gr.size.x || rel_y >= gr.size.y {
        return None;
    }
    let col = ((rel_x / gr.size.x) * DRUM_PIECE_COUNT as f32).floor() as usize;
    let row = ((rel_y / gr.size.y) * DRUM_PIECE_COUNT as f32).floor() as usize;
    Some(AcousticDrumStageHit::BleedCell {
        source_piece: row.min(DRUM_PIECE_COUNT - 1),
        target_bus: col.min(DRUM_PIECE_COUNT - 1),
    })
}
