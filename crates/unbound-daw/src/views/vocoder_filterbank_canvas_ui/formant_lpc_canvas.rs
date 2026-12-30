use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::vocoder_filterbank_canvas_ui::copy::{
    COPY_DB_TICKS, COPY_SECTION_SIBILANCE_TITLE, COPY_SECTION_TRACT_TITLE, COPY_TRACT_FREQ_TICKS,
    format_formant_peak_zh, format_sibilance_pct_zh,
};
use crate::views::vocoder_filterbank_canvas_ui::state::{
    VOCODER_CANVAS_LPC_BINS, VocoderCanvasViewState, db_to_norm, tract_freq_hz_to_norm,
};
use crate::views::vocoder_filterbank_canvas_ui::theme_bridge::VocoderCanvasColors;

pub const TRACT_PANEL_MAX_PRIMITIVES: usize = 320;
const SIBILANCE_SEGMENTS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormantLpcPanelLayout {
    pub card_rect: Rect,
    pub plot_rect: Rect,
    pub meter_column_rect: Rect,
    pub meter_track_rect: Rect,
}

impl FormantLpcPanelLayout {
    #[must_use]
    pub fn compute(card_rect: Rect) -> Self {
        let meter_col_w = 78.0_f32;
        let meter_col_x = card_rect.origin.x + card_rect.size.x - meter_col_w - 10.0;
        let meter_column_rect = Rect::new(
            meter_col_x,
            card_rect.origin.y + 8.0,
            meter_col_w,
            card_rect.size.y - 16.0,
        );

        let plot_x = card_rect.origin.x + 46.0;
        let plot_y = card_rect.origin.y + 34.0;
        let plot_w = (meter_col_x - 10.0 - plot_x).max(160.0);
        let plot_h = (card_rect.size.y - 54.0).max(80.0);
        let plot_rect = Rect::new(plot_x, plot_y, plot_w, plot_h);

        let track_w = 24.0_f32;
        let track_x = meter_column_rect.origin.x + (meter_column_rect.size.x - track_w) * 0.5;
        let track_y = card_rect.origin.y + 34.0;
        let track_h = (card_rect.size.y - 68.0).max(60.0);
        let meter_track_rect = Rect::new(track_x, track_y, track_w, track_h);

        Self {
            card_rect,
            plot_rect,
            meter_column_rect,
            meter_track_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormantLpcPanelStats {
    pub envelope_segments: usize,
    pub formant_markers: usize,
    pub sibilance_segments: usize,
    pub total_primitives: usize,
}

pub fn push_formant_lpc_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocoderCanvasViewState,
    layout: &FormantLpcPanelLayout,
    colors: &VocoderCanvasColors,
) -> FormantLpcPanelStats {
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
        Rect::new(cr.origin.x + 12.0, cr.origin.y + 9.0, 200.0, 16.0),
        COPY_SECTION_TRACT_TITLE,
        11.5,
        VocoderCanvasColors::draw2d(colors.text_primary),
    ));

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
                color: VocoderCanvasColors::draw2d_alpha(colors.grid_minor, 140),
                width: 0.75,
                opacity: 1.0,
            });
        }
        if idx % 2 == 0 {
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    cr.origin.x + 6.0,
                    (y - 6.0).clamp(pr.origin.y, pr.origin.y + pr.size.y - 12.0),
                    36.0,
                    12.0,
                ),
                *label,
                8.5,
                VocoderCanvasColors::draw2d(colors.text_secondary),
            ));
        }
    }

    for (idx, label) in COPY_TRACT_FREQ_TICKS.iter().enumerate() {
        let frac = (idx as f32) / ((COPY_TRACT_FREQ_TICKS.len() - 1) as f32);
        let x = pr.origin.x + frac * pr.size.x;
        if idx > 0 && idx + 1 < COPY_TRACT_FREQ_TICKS.len() {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, pr.origin.y + 1.0),
                end: Vec2::new(x, pr.origin.y + pr.size.y - 1.0),
                color: VocoderCanvasColors::draw2d_alpha(colors.grid_minor, 130),
                width: 0.75,
                opacity: 1.0,
            });
        }
        let lx = (x - 16.0).clamp(pr.origin.x, pr.origin.x + pr.size.x - 36.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(lx, pr.origin.y + pr.size.y + 3.0, 36.0, 12.0),
            *label,
            8.5,
            VocoderCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    let envelope_segments = VOCODER_CANVAS_LPC_BINS - 1;
    let mut env_pts = [Vec2::ZERO; VOCODER_CANVAS_LPC_BINS];
    for (idx, slot) in env_pts.iter_mut().enumerate() {
        let t = (idx as f32) / (envelope_segments as f32);
        let db_norm = db_to_norm(state.lpc_envelope_db[idx]);
        *slot = Vec2::new(
            pr.origin.x + t * pr.size.x,
            (pr.origin.y + (1.0 - db_norm) * pr.size.y)
                .clamp(pr.origin.y + 2.0, pr.origin.y + pr.size.y - 2.0),
        );
    }

    for idx in 0..envelope_segments {
        cmds.push(Draw2dCommand::Line {
            start: env_pts[idx],
            end: env_pts[idx + 1],
            color: VocoderCanvasColors::draw2d(colors.tract_curve),
            width: 2.0,
            opacity: 1.0,
        });
    }

    for (idx, &peak_hz) in state.formant_peaks_hz.iter().enumerate() {
        let norm_x = tract_freq_hz_to_norm(peak_hz);
        let px = (pr.origin.x + norm_x * pr.size.x)
            .clamp(pr.origin.x + 4.0, pr.origin.x + pr.size.x - 4.0);
        let bin_idx = ((norm_x * (envelope_segments as f32)).round() as usize)
            .min(VOCODER_CANVAS_LPC_BINS - 1);
        let py = env_pts[bin_idx].y;
        let fill = colors.formant_fill(idx);
        let label_fg = colors.formant_label_on_fill(idx);

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(px, pr.origin.y + 2.0),
            end: Vec2::new(px, pr.origin.y + pr.size.y - 2.0),
            color: VocoderCanvasColors::draw2d_alpha(fill, 180),
            width: 1.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(px, py),
            radius: 4.0,
            fill: VocoderCanvasColors::draw2d(fill),
            stroke: VocoderCanvasColors::draw2d(colors.plot_bg),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let pill_w = 96.0_f32;
        let pill_h = 16.0_f32;
        let pill_x =
            (px - pill_w * 0.5).clamp(pr.origin.x + 3.0, pr.origin.x + pr.size.x - pill_w - 3.0);
        let pill_y = if idx % 2 == 0 {
            pr.origin.y + 4.0
        } else {
            pr.origin.y + 23.0
        };
        let label = format_formant_peak_zh(idx, peak_hz);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(pill_x, pill_y, pill_w, pill_h),
            radii: [4.0; 4],
            fill: VocoderCanvasColors::draw2d(fill),
            stroke: VocoderCanvasColors::draw2d_alpha(colors.border_strong, 120),
            stroke_width: 0.75,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(pill_x + 4.0, pill_y + 2.0, pill_w - 8.0, 12.0),
            &label,
            8.5,
            VocoderCanvasColors::draw2d(label_fg),
        ));
    }

    let mc = layout.meter_column_rect;
    let mt = layout.meter_track_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(mc.origin.x + 4.0, cr.origin.y + 10.0, mc.size.x - 8.0, 14.0),
        COPY_SECTION_SIBILANCE_TITLE,
        9.5,
        VocoderCanvasColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: mt,
        radii: [5.0; 4],
        fill: VocoderCanvasColors::draw2d(colors.meter_track_bg),
        stroke: VocoderCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let sib = if state.sibilance_activity.is_finite() {
        state.sibilance_activity.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let lit_count = (sib * (SIBILANCE_SEGMENTS as f32)).round() as usize;
    let inner_pad = 3.0_f32;
    let seg_gap = 2.0_f32;
    let usable_h = (mt.size.y - inner_pad * 2.0).max(16.0);
    let seg_h = ((usable_h - seg_gap * ((SIBILANCE_SEGMENTS - 1) as f32))
        / (SIBILANCE_SEGMENTS as f32))
        .max(2.0);
    let seg_w = (mt.size.x - inner_pad * 2.0).max(6.0);

    for seg in 0..SIBILANCE_SEGMENTS {
        let is_lit = seg < lit_count;
        let seg_color = if !is_lit {
            colors.meter_segment_off
        } else if seg >= 13 {
            colors.meter_red
        } else if seg >= 9 {
            colors.meter_yellow
        } else {
            colors.meter_green
        };
        let y = mt.origin.y + mt.size.y
            - inner_pad
            - ((seg + 1) as f32) * seg_h
            - (seg as f32) * seg_gap;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(mt.origin.x + inner_pad, y, seg_w, seg_h),
            fill: VocoderCanvasColors::draw2d(seg_color),
            stroke: VocoderCanvasColors::draw2d_alpha(seg_color, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let pct_text = format_sibilance_pct_zh(sib);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            mc.origin.x + 16.0,
            mt.origin.y + mt.size.y + 6.0,
            mc.size.x - 20.0,
            14.0,
        ),
        &pct_text,
        10.0,
        VocoderCanvasColors::draw2d(colors.text_primary),
    ));

    FormantLpcPanelStats {
        envelope_segments,
        formant_markers: 4,
        sibilance_segments: SIBILANCE_SEGMENTS,
        total_primitives: cmds.len().saturating_sub(start),
    }
}
