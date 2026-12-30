use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{COPY_STAGE_TITLE, DRUM_PIECE_SHORT_ZH, MIC_HANDLE_SHORT_ZH, format_delay_ms_zh};
use super::state::{
    AcousticDrumStageHit, AcousticDrumStageViewState, DRUM_PIECE_COUNT, DrumPieceKind,
    MIC_HANDLE_COUNT, MicHandleKind,
};
use super::theme_bridge::AcousticDrumStageColors;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageCanvasLayout {
    pub panel_rect: Rect,
    pub stage_rect: Rect,
    pub piece_centers: [Vec2; DRUM_PIECE_COUNT],
    pub piece_radii: [f32; DRUM_PIECE_COUNT],
    pub mic_centers: [Vec2; MIC_HANDLE_COUNT],
    pub mic_radius: f32,
}

#[must_use]
fn safe_non_neg(v: f32) -> f32 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

#[must_use]
fn max_radius_inside_rect(center: Vec2, rect: Rect) -> f32 {
    let dx_left = (center.x - rect.origin.x).max(0.0);
    let dx_right = (rect.origin.x + rect.size.x - center.x).max(0.0);
    let dy_top = (center.y - rect.origin.y).max(0.0);
    let dy_bottom = (rect.origin.y + rect.size.y - center.y).max(0.0);
    dx_left.min(dx_right).min(dy_top).min(dy_bottom)
}

impl StageCanvasLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect, state: &AcousticDrumStageViewState) -> Self {
        let px = if panel_rect.origin.x.is_finite() {
            panel_rect.origin.x
        } else {
            0.0
        };
        let py = if panel_rect.origin.y.is_finite() {
            panel_rect.origin.y
        } else {
            0.0
        };
        let pw = safe_non_neg(panel_rect.size.x);
        let ph = safe_non_neg(panel_rect.size.y);
        let safe_panel = Rect::new(px, py, pw, ph);

        let pad_x = (pw * 0.025).clamp(0.0, 12.0).min(pw * 0.5);
        let header_h = (ph * 0.11).clamp(0.0, 28.0).min(ph);
        let pad_bottom = (ph * 0.03).clamp(0.0, 10.0).min((ph - header_h).max(0.0));

        let sx = px + pad_x;
        let sy = py + header_h;
        let sw = (pw - pad_x * 2.0).max(0.0);
        let sh = (ph - header_h - pad_bottom).max(0.0);
        let stage_rect = Rect::new(sx, sy, sw, sh);

        let ref_dim = sw.min(sh);
        let clean = state.sanitized();

        let mut piece_centers = [Vec2::new(sx, sy); DRUM_PIECE_COUNT];
        let mut piece_radii = [0.0_f32; DRUM_PIECE_COUNT];
        let mut p = 0usize;
        while p < DRUM_PIECE_COUNT {
            let data = &clean.pieces[p];
            let max_r = (ref_dim * 0.16).max(0.0);
            let min_r = (ref_dim * 0.04).min(max_r);
            let r = (ref_dim * data.radius_norm).clamp(min_r, max_r);
            let cx = sx + data.pos_norm[0] * sw;
            let cy = sy + data.pos_norm[1] * sh;
            let clamped_x = if sw > r * 2.0 {
                cx.clamp(sx + r, sx + sw - r)
            } else {
                sx + sw * 0.5
            };
            let clamped_y = if sh > r * 2.0 {
                cy.clamp(sy + r, sy + sh - r)
            } else {
                sy + sh * 0.5
            };
            piece_centers[p] = Vec2::new(clamped_x, clamped_y);
            piece_radii[p] = r;
            p += 1;
        }

        let mic_radius = (ref_dim * 0.052).clamp(0.0, 16.0).min(ref_dim * 0.18);
        let mut mic_centers = [Vec2::new(sx, sy); MIC_HANDLE_COUNT];
        let mut m = 0usize;
        while m < MIC_HANDLE_COUNT {
            let data = &clean.mics[m];
            let cx = sx + data.pos_norm[0] * sw;
            let cy = sy + data.pos_norm[1] * sh;
            let clamped_x = if sw > mic_radius * 2.0 {
                cx.clamp(sx + mic_radius, sx + sw - mic_radius)
            } else {
                sx + sw * 0.5
            };
            let clamped_y = if sh > mic_radius * 2.0 {
                cy.clamp(sy + mic_radius, sy + sh - mic_radius)
            } else {
                sy + sh * 0.5
            };
            mic_centers[m] = Vec2::new(clamped_x, clamped_y);
            m += 1;
        }

        Self {
            panel_rect: safe_panel,
            stage_rect,
            piece_centers,
            piece_radii,
            mic_centers,
            mic_radius,
        }
    }
}

struct TagSpec {
    center: Vec2,
    width: f32,
    height: f32,
    font_size: f32,
    bg: Draw2dColor,
    border: Draw2dColor,
    fg: Draw2dColor,
}

fn push_clamped_text_tag(
    cmds: &mut Vec<Draw2dCommand>,
    bounds: Rect,
    spec: TagSpec,
    label: String,
) {
    let w = spec.width.min(bounds.size.x).max(0.0);
    let h = spec.height.min(bounds.size.y).max(0.0);
    if w <= 2.0 || h <= 2.0 {
        return;
    }
    let max_x = bounds.origin.x + (bounds.size.x - w).max(0.0);
    let max_y = bounds.origin.y + (bounds.size.y - h).max(0.0);
    let x = (spec.center.x - w * 0.5).clamp(bounds.origin.x, max_x);
    let y = (spec.center.y - h * 0.5).clamp(bounds.origin.y, max_y);
    let tag_rect = Rect::new(x, y, w, h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: tag_rect,
        radii: [h * 0.35; 4],
        fill: spec.bg,
        stroke: spec.border,
        stroke_width: 1.0,
        opacity: 0.94,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 2.0, y + 1.0, (w - 4.0).max(0.0), (h - 2.0).max(0.0)),
        label,
        spec.font_size,
        spec.fg,
    ));
}

pub fn push_stage_canvas(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticDrumStageViewState,
    layout: &StageCanvasLayout,
    colors: &AcousticDrumStageColors,
) -> usize {
    let start_len = cmds.len();
    let pr = layout.panel_rect;
    let sr = layout.stage_rect;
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

    let title_h = (sr.origin.y - pr.origin.y).max(0.0);
    if title_h >= 12.0 && pr.size.x >= 40.0 {
        let title_font = (title_h * 0.48).clamp(9.0, 14.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pr.origin.x + 12.0,
                pr.origin.y + 4.0,
                (pr.size.x - 24.0).max(0.0),
                (title_h - 6.0).max(0.0),
            ),
            COPY_STAGE_TITLE,
            title_font,
            AcousticDrumStageColors::draw2d(colors.text_primary),
        ));
    }

    if sr.size.x <= 4.0 || sr.size.y <= 4.0 {
        return cmds.len().saturating_sub(start_len);
    }

    let stage_border = colors.border_contrast_color(colors.canvas_bg);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sr,
        radii: [6.0; 4],
        fill: AcousticDrumStageColors::draw2d(colors.canvas_bg),
        stroke: AcousticDrumStageColors::draw2d(stage_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let grid_color = AcousticDrumStageColors::draw2d_alpha(stage_border, 95);
    let mut gx = 1usize;
    while gx <= 4 {
        let x = sr.origin.x + sr.size.x * (gx as f32 / 5.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, sr.origin.y + 1.0),
            end: Vec2::new(x, sr.origin.y + sr.size.y - 1.0),
            color: grid_color,
            width: 1.0,
            opacity: 0.45,
        });
        gx += 1;
    }
    let mut gy = 1usize;
    while gy <= 3 {
        let y = sr.origin.y + sr.size.y * (gy as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(sr.origin.x + 1.0, y),
            end: Vec2::new(sr.origin.x + sr.size.x - 1.0, y),
            color: grid_color,
            width: 1.0,
            opacity: 0.45,
        });
        gy += 1;
    }

    let sel_idx = clean.selected_piece.index();
    let sel_center = layout.piece_centers[sel_idx];
    let delay_font = (sr.size.x.min(sr.size.y) * 0.036).clamp(8.0, 11.0);
    let delay_fg = AcousticDrumStageColors::draw2d(colors.best_readable_text_on(colors.overlay_bg));
    let mut mi = 0usize;
    while mi < MIC_HANDLE_COUNT {
        let mic_kind = MicHandleKind::ALL[mi];
        let mic_center = layout.mic_centers[mi];
        let is_active = clean.active_mic == Some(mic_kind);
        let line_color = if is_active {
            AcousticDrumStageColors::draw2d(colors.accent_primary)
        } else {
            AcousticDrumStageColors::draw2d_alpha(colors.accent_hover, 185)
        };
        cmds.push(Draw2dCommand::Line {
            start: sel_center,
            end: mic_center,
            color: line_color,
            width: if is_active { 1.8 } else { 1.15 },
            opacity: if is_active { 0.92 } else { 0.68 },
        });
        if sr.size.x >= 140.0 && sr.size.y >= 110.0 {
            let delay_ms = clean.delay_ms_for_mic(clean.selected_piece, mic_kind);
            let mid = Vec2::new(
                (sel_center.x + mic_center.x) * 0.5,
                (sel_center.y + mic_center.y) * 0.5,
            );
            push_clamped_text_tag(
                cmds,
                sr,
                TagSpec {
                    center: mid,
                    width: 58.0,
                    height: 16.0,
                    font_size: delay_font,
                    bg: AcousticDrumStageColors::draw2d(colors.overlay_bg),
                    border: AcousticDrumStageColors::draw2d(stage_border),
                    fg: delay_fg,
                },
                format_delay_ms_zh(delay_ms),
            );
        }
        mi += 1;
    }

    let label_font = (sr.size.x.min(sr.size.y) * 0.044).clamp(8.5, 13.0);
    let mut pi = 0usize;
    while pi < DRUM_PIECE_COUNT {
        let data = &clean.pieces[pi];
        let center = layout.piece_centers[pi];
        let radius = layout.piece_radii[pi];
        let is_selected = pi == sel_idx;
        let max_safe_r = max_radius_inside_rect(center, sr);

        if radius >= 2.0 {
            if is_selected {
                cmds.push(Draw2dCommand::Circle {
                    center,
                    radius: (radius + 4.5).min(max_safe_r).max(radius),
                    fill: AcousticDrumStageColors::draw2d_alpha(colors.selection_fill, 95),
                    stroke: AcousticDrumStageColors::draw2d(colors.selection_border),
                    stroke_width: 2.0,
                    opacity: 0.95,
                });
            }

            if data.hit_level > 0.01 {
                let glow_r = (radius + 2.0 + data.hit_level * 3.5)
                    .min(max_safe_r)
                    .max(radius);
                cmds.push(Draw2dCommand::Circle {
                    center,
                    radius: glow_r,
                    fill: AcousticDrumStageColors::draw2d_alpha(colors.accent_soft, 55),
                    stroke: AcousticDrumStageColors::draw2d_alpha(colors.track_accents[pi], 170),
                    stroke_width: 1.5,
                    opacity: (0.25 + data.hit_level * 0.65).clamp(0.0, 1.0),
                });

                let ripple_r = (radius * (0.35 + data.ripple_phase * 0.58)).max(1.0);
                cmds.push(Draw2dCommand::Circle {
                    center,
                    radius: ripple_r,
                    fill: AcousticDrumStageColors::draw2d_alpha(colors.accent_soft, 0),
                    stroke: AcousticDrumStageColors::draw2d_alpha(colors.waveform_stroke, 180),
                    stroke_width: 1.2,
                    opacity: ((1.0 - data.ripple_phase) * data.hit_level).clamp(0.1, 0.85),
                });
            }

            cmds.push(Draw2dCommand::Circle {
                center,
                radius,
                fill: AcousticDrumStageColors::draw2d(colors.track_fills[pi]),
                stroke: AcousticDrumStageColors::draw2d(colors.track_borders[pi]),
                stroke_width: if is_selected { 2.0 } else { 1.4 },
                opacity: 1.0,
            });

            cmds.push(Draw2dCommand::Circle {
                center,
                radius: (radius * 0.78).max(1.0),
                fill: AcousticDrumStageColors::draw2d(colors.card_bg),
                stroke: AcousticDrumStageColors::draw2d(colors.track_accents[pi]),
                stroke_width: 1.1,
                opacity: 0.96,
            });

            if radius >= 10.0 {
                let text_color =
                    AcousticDrumStageColors::draw2d(colors.best_readable_text_on(colors.card_bg));
                let text_w = (radius * 1.4).max(12.0).min(sr.size.x);
                let text_h = (label_font + 4.0).max(10.0).min(sr.size.y);
                let tx = (center.x - text_w * 0.5).clamp(
                    sr.origin.x,
                    (sr.origin.x + sr.size.x - text_w).max(sr.origin.x),
                );
                let ty = (center.y - text_h * 0.5).clamp(
                    sr.origin.y,
                    (sr.origin.y + sr.size.y - text_h).max(sr.origin.y),
                );
                cmds.push(Draw2dCommand::text(
                    Rect::new(tx, ty, text_w, text_h),
                    DRUM_PIECE_SHORT_ZH[pi],
                    label_font,
                    text_color,
                ));
            }
        }
        pi += 1;
    }

    let mic_r = layout.mic_radius;
    let mic_font = (mic_r * 0.65).clamp(8.0, 10.5);
    let mut j = 0usize;
    while j < MIC_HANDLE_COUNT {
        let data = &clean.mics[j];
        let center = layout.mic_centers[j];
        let is_active = clean.active_mic == Some(data.kind);
        let max_safe_r = max_radius_inside_rect(center, sr);
        if mic_r >= 2.0 {
            if data.level > 0.01 {
                let halo_r = (mic_r + 1.5 + data.level * 2.5).min(max_safe_r).max(mic_r);
                cmds.push(Draw2dCommand::Circle {
                    center,
                    radius: halo_r,
                    fill: AcousticDrumStageColors::draw2d_alpha(colors.accent_soft, 40),
                    stroke: AcousticDrumStageColors::draw2d(
                        colors.heat_color_for_energy(data.level),
                    ),
                    stroke_width: 1.25,
                    opacity: (0.25 + data.level * 0.6).clamp(0.0, 0.9),
                });
            }

            cmds.push(Draw2dCommand::Circle {
                center,
                radius: mic_r,
                fill: AcousticDrumStageColors::draw2d(if is_active {
                    colors.accent_primary
                } else {
                    colors.overlay_bg
                }),
                stroke: AcousticDrumStageColors::draw2d(if is_active {
                    colors.selection_border
                } else {
                    stage_border
                }),
                stroke_width: if is_active { 2.0 } else { 1.4 },
                opacity: 1.0,
            });

            cmds.push(Draw2dCommand::Circle {
                center,
                radius: (mic_r * 0.36).max(1.0),
                fill: AcousticDrumStageColors::draw2d(if is_active {
                    colors.text_on_accent
                } else {
                    colors.accent_primary
                }),
                stroke: AcousticDrumStageColors::draw2d(stage_border),
                stroke_width: 0.8,
                opacity: 1.0,
            });

            if sr.size.x >= 120.0 && sr.size.y >= 100.0 {
                let tag_y = if data.kind.is_overhead() {
                    center.y + mic_r + 9.0
                } else {
                    center.y - mic_r - 9.0
                };
                let tag_fg = AcousticDrumStageColors::draw2d(
                    colors.best_readable_text_on(colors.overlay_bg),
                );
                push_clamped_text_tag(
                    cmds,
                    sr,
                    TagSpec {
                        center: Vec2::new(center.x, tag_y),
                        width: 36.0,
                        height: 15.0,
                        font_size: mic_font,
                        bg: AcousticDrumStageColors::draw2d(colors.overlay_bg),
                        border: AcousticDrumStageColors::draw2d(stage_border),
                        fg: tag_fg,
                    },
                    MIC_HANDLE_SHORT_ZH[j].to_string(),
                );
            }
        }
        j += 1;
    }

    cmds.len().saturating_sub(start_len)
}

#[must_use]
pub fn hit_test_stage_canvas(
    layout: &StageCanvasLayout,
    point: Vec2,
) -> Option<AcousticDrumStageHit> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return None;
    }

    let mic_r2 = layout.mic_radius * layout.mic_radius;
    if layout.mic_radius > 0.0 {
        let mut m = 0usize;
        while m < MIC_HANDLE_COUNT {
            let c = layout.mic_centers[m];
            let dx = point.x - c.x;
            let dy = point.y - c.y;
            if dx * dx + dy * dy <= mic_r2 {
                return Some(AcousticDrumStageHit::MicHandle(MicHandleKind::ALL[m]));
            }
            m += 1;
        }
    }

    let mut p = 0usize;
    while p < DRUM_PIECE_COUNT {
        let r = layout.piece_radii[p];
        if r > 0.0 {
            let c = layout.piece_centers[p];
            let dx = point.x - c.x;
            let dy = point.y - c.y;
            if dx * dx + dy * dy <= r * r {
                return Some(AcousticDrumStageHit::DrumPiece(DrumPieceKind::from_index(
                    p,
                )));
            }
        }
        p += 1;
    }

    None
}
