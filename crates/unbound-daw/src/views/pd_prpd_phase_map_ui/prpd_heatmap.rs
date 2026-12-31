use std::f32::consts::PI;

use crate::views::studio_theme::StudioThemeTokens;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACTION_CLEAR_PHASE, COPY_AXIS_CHARGE, COPY_AXIS_PHASE, COPY_LEGEND_ENVELOPE,
    COPY_LEGEND_HIGH, COPY_LEGEND_LOW, COPY_LEGEND_MID, COPY_LEGEND_NEG_HALF, COPY_LEGEND_PEAK,
    COPY_LEGEND_POS_HALF, COPY_LEGEND_SINE_REF, COPY_PANEL_PRPD, COPY_PHASE_HINT,
    format_phase_range_zh,
};
use super::state::{
    PdPrpdAction, PdPrpdOverlayMode, PdPrpdViewState, UI_PRPD_CHARGE_BINS, UI_PRPD_PHASE_BINS,
};

pub const DISPLAY_PHASE_BINS: usize = 36;
pub const DISPLAY_CHARGE_BINS: usize = 16;
pub const MAX_HEATMAP_CELL_PRIMITIVES: usize = DISPLAY_PHASE_BINS * DISPLAY_CHARGE_BINS;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrpdHeatmapLayout {
    pub card_rect: Rect,
    pub plot_rect: Rect,
    pub clear_btn_rect: Rect,
}

impl PrpdHeatmapLayout {
    #[must_use]
    pub fn compute(card_rect: Rect) -> Self {
        let plot_left = card_rect.origin.x + 54.0;
        let plot_right = card_rect.origin.x + card_rect.size.x - 20.0;
        let plot_top = card_rect.origin.y + 44.0;
        let plot_bottom = card_rect.origin.y + card_rect.size.y - 54.0;
        let plot_rect = Rect::new(
            plot_left,
            plot_top,
            (plot_right - plot_left).max(120.0),
            (plot_bottom - plot_top).max(100.0),
        );
        let clear_btn_rect = Rect::new(
            card_rect.origin.x + card_rect.size.x - 92.0,
            card_rect.origin.y + 10.0,
            78.0,
            24.0,
        );
        Self {
            card_rect,
            plot_rect,
            clear_btn_rect,
        }
    }
}

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn density_color(norm: f32, tokens: &StudioThemeTokens, dimmed: bool) -> Draw2dColor {
    let base = if norm < 0.25 {
        tokens.accent.soft
    } else if norm < 0.50 {
        tokens.status.success
    } else if norm < 0.78 {
        tokens.status.warning
    } else {
        tokens.status.error
    };
    if dimmed {
        base.with_alpha(96).to_draw2d()
    } else {
        let alpha = (135.0 + norm.clamp(0.0, 1.0) * 120.0).round() as u8;
        base.with_alpha(alpha).to_draw2d()
    }
}

fn downsample_grid(
    src: &[u32; UI_PRPD_PHASE_BINS * UI_PRPD_CHARGE_BINS],
) -> ([[u32; DISPLAY_PHASE_BINS]; DISPLAY_CHARGE_BINS], u32) {
    let mut dst = [[0_u32; DISPLAY_PHASE_BINS]; DISPLAY_CHARGE_BINS];
    let mut max_val = 0_u32;
    let p_step = UI_PRPD_PHASE_BINS / DISPLAY_PHASE_BINS;
    let c_step = UI_PRPD_CHARGE_BINS / DISPLAY_CHARGE_BINS;

    for dc in 0..DISPLAY_CHARGE_BINS {
        for dp in 0..DISPLAY_PHASE_BINS {
            let mut sum = 0_u32;
            for oc in 0..c_step {
                let sc = dc * c_step + oc;
                for op in 0..p_step {
                    let sp = dp * p_step + op;
                    sum = sum.saturating_add(src[sc * UI_PRPD_PHASE_BINS + sp]);
                }
            }
            dst[dc][dp] = sum;
            if sum > max_val {
                max_val = sum;
            }
        }
    }
    (dst, max_val)
}

fn compute_envelope(
    grid: &[[u32; DISPLAY_PHASE_BINS]; DISPLAY_CHARGE_BINS],
) -> [f32; DISPLAY_PHASE_BINS] {
    let mut env = [0.0_f32; DISPLAY_PHASE_BINS];
    for dp in 0..DISPLAY_PHASE_BINS {
        let mut highest = 0_usize;
        let mut found = false;
        for dc in 0..DISPLAY_CHARGE_BINS {
            if grid[dc][dp] > 0 {
                highest = dc;
                found = true;
            }
        }
        if found {
            env[dp] = (highest as f32 + 0.5) / DISPLAY_CHARGE_BINS as f32;
        }
    }
    env
}

pub fn push_prpd_heatmap_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &PdPrpdViewState,
    layout: &PrpdHeatmapLayout,
    tokens: &StudioThemeTokens,
) -> usize {
    let start = cmds.len();
    let cr = layout.card_rect;
    let pr = layout.plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: cr,
        radii: [10.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(cr.origin.x + 14.0, cr.origin.y + 12.0, 260.0, 20.0),
        COPY_PANEL_PRPD,
        13.5,
        tokens.text.primary.to_draw2d(),
    ));

    if let Some(bin) = state.selected_phase_bin {
        let phase_label = format_phase_range_zh(bin);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                cr.origin.x + cr.size.x - 242.0,
                cr.origin.y + 10.0,
                142.0,
                24.0,
            ),
            radii: [6.0; 4],
            fill: tokens.accent.soft.to_draw2d(),
            stroke: tokens.accent.selection_border.to_draw2d(),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cr.origin.x + cr.size.x - 234.0,
                cr.origin.y + 15.0,
                128.0,
                14.0,
            ),
            &phase_label,
            10.0,
            tokens.text.primary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.clear_btn_rect,
            radii: [6.0; 4],
            fill: tokens.surface.overlay.to_draw2d(),
            stroke: tokens.border.control_border.to_draw2d(),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.clear_btn_rect.origin.x + 11.0,
                layout.clear_btn_rect.origin.y + 5.0,
                56.0,
                14.0,
            ),
            COPY_ACTION_CLEAR_PHASE,
            10.0,
            tokens.text.secondary.to_draw2d(),
        ));
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cr.origin.x + cr.size.x - 180.0,
                cr.origin.y + 15.0,
                166.0,
                14.0,
            ),
            COPY_PHASE_HINT,
            10.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [6.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.strong.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for idx in 0..=4_usize {
        let frac = idx as f32 / 4.0;
        let gy = pr.origin.y + pr.size.y * (1.0 - frac);
        if idx > 0 && idx < 4 {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(pr.origin.x, gy),
                end: Vec2::new(pr.origin.x + pr.size.x, gy),
                color: tokens.timeline.grid_beat.with_alpha(120).to_draw2d(),
                width: 0.8,
                opacity: 1.0,
            });
        }
        let charge_tick = (state.peak_charge_pc.max(100.0) * frac).round();
        let label = format!("{charge_tick:.0}");
        cmds.push(Draw2dCommand::text(
            Rect::new(cr.origin.x + 8.0, gy - 7.0, 42.0, 14.0),
            &label,
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    for idx in 0..=4_usize {
        let frac = idx as f32 / 4.0;
        let gx = pr.origin.x + pr.size.x * frac;
        if idx > 0 && idx < 4 {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(gx, pr.origin.y),
                end: Vec2::new(gx, pr.origin.y + pr.size.y),
                color: tokens.timeline.grid_bar.with_alpha(120).to_draw2d(),
                width: 0.8,
                opacity: 1.0,
            });
        }
        let deg_label = match state.overlay_mode {
            PdPrpdOverlayMode::DualHalfCycleCompare => format!("{}°", idx * 45),
            _ => format!("{}°", idx * 90),
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(gx - 14.0, pr.origin.y + pr.size.y + 6.0, 32.0, 14.0),
            &deg_label,
            9.5,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let (grid, max_val) = downsample_grid(&state.prpd_cells);
    let cell_w = pr.size.x / DISPLAY_PHASE_BINS as f32;
    let cell_h = pr.size.y / DISPLAY_CHARGE_BINS as f32;
    let dim_cells = state.overlay_mode == PdPrpdOverlayMode::PhaseEnvelope;

    if max_val > 0 && state.overlay_mode != PdPrpdOverlayMode::DualHalfCycleCompare {
        let denom = max_val as f32;
        for dc in 0..DISPLAY_CHARGE_BINS {
            let cy = pr.origin.y + pr.size.y - (dc + 1) as f32 * cell_h;
            for dp in 0..DISPLAY_PHASE_BINS {
                let raw = grid[dc][dp];
                if raw == 0 {
                    continue;
                }
                let norm = (raw as f32 / denom).sqrt().clamp(0.0, 1.0);
                let cx = pr.origin.x + dp as f32 * cell_w;
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(
                        cx + 0.5,
                        cy + 0.5,
                        (cell_w - 1.0).max(1.0),
                        (cell_h - 1.0).max(1.0),
                    ),
                    fill: density_color(norm, tokens, dim_cells),
                    stroke: none_color(),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
        }
    }

    if state.overlay_mode != PdPrpdOverlayMode::DualHalfCycleCompare {
        let segs = 36_usize;
        let mid_y = pr.origin.y + pr.size.y * 0.5;
        let amp = pr.size.y * 0.42;
        for i in 0..segs {
            let t0 = i as f32 / segs as f32;
            let t1 = (i + 1) as f32 / segs as f32;
            let x0 = pr.origin.x + pr.size.x * t0;
            let x1 = pr.origin.x + pr.size.x * t1;
            let y0 = mid_y - (t0 * 2.0 * PI).sin() * amp;
            let y1 = mid_y - (t1 * 2.0 * PI).sin() * amp;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, y0),
                end: Vec2::new(x1, y1),
                color: tokens.waveform.peak_stroke.with_alpha(180).to_draw2d(),
                width: 1.4,
                opacity: 1.0,
            });
        }
    }

    let env = compute_envelope(&grid);
    if state.overlay_mode == PdPrpdOverlayMode::PhaseEnvelope {
        for dp in 0..(DISPLAY_PHASE_BINS - 1) {
            let x0 = pr.origin.x + (dp as f32 + 0.5) * cell_w;
            let x1 = pr.origin.x + (dp as f32 + 1.5) * cell_w;
            let y0 = pr.origin.y + pr.size.y * (1.0 - env[dp]);
            let y1 = pr.origin.y + pr.size.y * (1.0 - env[dp + 1]);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, y0),
                end: Vec2::new(x1, y1),
                color: tokens.accent.primary.to_draw2d(),
                width: 2.2,
                opacity: 1.0,
            });
        }
    } else if state.overlay_mode == PdPrpdOverlayMode::DualHalfCycleCompare {
        let half = DISPLAY_PHASE_BINS / 2;
        let seg_w = pr.size.x / (half - 1) as f32;
        for i in 0..(half - 1) {
            let x0 = pr.origin.x + i as f32 * seg_w;
            let x1 = pr.origin.x + (i + 1) as f32 * seg_w;
            let py0 = pr.origin.y + pr.size.y * (1.0 - env[i]);
            let py1 = pr.origin.y + pr.size.y * (1.0 - env[i + 1]);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, py0),
                end: Vec2::new(x1, py1),
                color: tokens.status.error.to_draw2d(),
                width: 2.2,
                opacity: 1.0,
            });
            let ny0 = pr.origin.y + pr.size.y * (1.0 - env[half + i]);
            let ny1 = pr.origin.y + pr.size.y * (1.0 - env[half + i + 1]);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, ny0),
                end: Vec2::new(x1, ny1),
                color: tokens.accent.primary.to_draw2d(),
                width: 2.2,
                opacity: 1.0,
            });
        }
        let bar_w = (seg_w * 0.42).max(3.0);
        for i in 0..half {
            let bx = pr.origin.x + i as f32 * seg_w - bar_w;
            let ph = pr.size.y * env[i] * 0.45;
            if ph > 1.0 {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(bx.max(pr.origin.x), pr.origin.y + pr.size.y - ph, bar_w, ph),
                    fill: tokens.status.error.with_alpha(95).to_draw2d(),
                    stroke: none_color(),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
            let nh = pr.size.y * env[half + i] * 0.45;
            if nh > 1.0 {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(
                        (bx + bar_w).min(pr.origin.x + pr.size.x - bar_w),
                        pr.origin.y + pr.size.y - nh,
                        bar_w,
                        nh,
                    ),
                    fill: tokens.accent.primary.with_alpha(95).to_draw2d(),
                    stroke: none_color(),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
        }
    }

    if let Some(bin) = state.selected_phase_bin {
        let clamped = (bin as usize).min(UI_PRPD_PHASE_BINS - 1);
        let frac = (clamped as f32 + 0.5) / UI_PRPD_PHASE_BINS as f32;
        let sel_w = (pr.size.x / DISPLAY_PHASE_BINS as f32).max(6.0);
        let sx = pr.origin.x + pr.size.x * frac;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                (sx - sel_w * 0.5).max(pr.origin.x),
                pr.origin.y,
                sel_w,
                pr.size.y,
            ),
            fill: tokens.accent.selection_fill.with_alpha(55).to_draw2d(),
            stroke: tokens.accent.selection_border.to_draw2d(),
            stroke_width: 1.2,
            opacity: 1.0,
        });
    }

    let legend_y = pr.origin.y + pr.size.y + 28.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x, legend_y, 120.0, 14.0),
        COPY_AXIS_PHASE,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cr.origin.x + 10.0, pr.origin.y - 18.0, 96.0, 14.0),
        COPY_AXIS_CHARGE,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let leg_x = pr.origin.x + pr.size.x - 320.0;
    match state.overlay_mode {
        PdPrpdOverlayMode::DualHalfCycleCompare => {
            push_legend_chip(
                cmds,
                leg_x + 80.0,
                legend_y,
                tokens.status.error.to_draw2d(),
                COPY_LEGEND_POS_HALF,
                tokens,
            );
            push_legend_chip(
                cmds,
                leg_x + 190.0,
                legend_y,
                tokens.accent.primary.to_draw2d(),
                COPY_LEGEND_NEG_HALF,
                tokens,
            );
        }
        PdPrpdOverlayMode::PhaseEnvelope => {
            push_legend_chip(
                cmds,
                leg_x + 40.0,
                legend_y,
                tokens.accent.primary.to_draw2d(),
                COPY_LEGEND_ENVELOPE,
                tokens,
            );
            push_legend_chip(
                cmds,
                leg_x + 165.0,
                legend_y,
                tokens.waveform.peak_stroke.to_draw2d(),
                COPY_LEGEND_SINE_REF,
                tokens,
            );
        }
        PdPrpdOverlayMode::PrpdDensity => {
            push_legend_chip(
                cmds,
                leg_x,
                legend_y,
                tokens.accent.soft.to_draw2d(),
                COPY_LEGEND_LOW,
                tokens,
            );
            push_legend_chip(
                cmds,
                leg_x + 76.0,
                legend_y,
                tokens.status.success.to_draw2d(),
                COPY_LEGEND_MID,
                tokens,
            );
            push_legend_chip(
                cmds,
                leg_x + 152.0,
                legend_y,
                tokens.status.warning.to_draw2d(),
                COPY_LEGEND_HIGH,
                tokens,
            );
            push_legend_chip(
                cmds,
                leg_x + 228.0,
                legend_y,
                tokens.status.error.to_draw2d(),
                COPY_LEGEND_PEAK,
                tokens,
            );
        }
    }

    cmds.len().saturating_sub(start)
}

fn push_legend_chip(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    color: Draw2dColor,
    label: &str,
    tokens: &StudioThemeTokens,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x, y + 2.0, 12.0, 10.0),
        radii: [3.0; 4],
        fill: color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 16.0, y, 58.0, 14.0),
        label,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
}

#[must_use]
pub fn hit_test_prpd_heatmap(
    state: &PdPrpdViewState,
    layout: &PrpdHeatmapLayout,
    x: f32,
    y: f32,
) -> Option<PdPrpdAction> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    if state.selected_phase_bin.is_some() && rect_contains(layout.clear_btn_rect, x, y) {
        return Some(PdPrpdAction::ClearPhaseSelection);
    }
    if rect_contains(layout.plot_rect, x, y) {
        let frac = ((x - layout.plot_rect.origin.x) / layout.plot_rect.size.x).clamp(0.0, 0.9999);
        let bin = (frac * UI_PRPD_PHASE_BINS as f32).floor() as u8;
        return Some(PdPrpdAction::SelectPhaseBin(bin));
    }
    None
}

fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
