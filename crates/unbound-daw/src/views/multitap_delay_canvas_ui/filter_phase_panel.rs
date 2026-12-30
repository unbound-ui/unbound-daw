use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::multitap_delay_canvas_ui::copy::{
    COPY_FILTER_DB_TICKS, COPY_FREQ_TICKS, COPY_LABEL_HIGH_CUT, COPY_LABEL_LOW_CUT,
    COPY_SCOPE_ANTI_PHASE, COPY_SCOPE_AXIS_L, COPY_SCOPE_AXIS_R, COPY_SCOPE_IN_PHASE,
    COPY_SECTION_FILTER, COPY_SECTION_PHASE, format_correlation_zh, format_diffusion_pct_zh,
    format_ducking_db_zh, format_freq_hz_zh, format_resonance_q_zh,
};
use crate::views::multitap_delay_canvas_ui::state::{
    DelayCanvasIntent, MODFX_CANVAS_FREQ_BINS, MODFX_CANVAS_LISSAJOUS_POINTS, MODFX_MAX_FREQ_HZ,
    MODFX_MAX_RESONANCE_Q, MODFX_MIN_FREQ_HZ, MODFX_MIN_RESONANCE_Q, MultiTapDelayCanvasState,
    clamp_finite,
};
use crate::views::multitap_delay_canvas_ui::theme_bridge::DelayCanvasColors;

const FREQ_TICK_VALUES: [f32; 6] = [20.0, 100.0, 500.0, 2000.0, 8000.0, 20000.0];
const FILTER_MIN_DB: f32 = -24.0;
const FILTER_MAX_DB: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilterPanelStats {
    pub total_primitives: usize,
    pub curve_segments: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhasePanelStats {
    pub total_primitives: usize,
    pub trace_segments: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterPanelLayout {
    pub panel_rect: Rect,
    pub plot_rect: Rect,
    pub low_cut_pill: Rect,
    pub high_cut_pill: Rect,
    pub resonance_pill: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhasePanelLayout {
    pub panel_rect: Rect,
    pub scope_rect: Rect,
    pub telemetry_rect: Rect,
}

impl FilterPanelLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let px = panel_rect.origin.x;
        let py = panel_rect.origin.y;
        let pw = panel_rect.size.x;
        let ph = panel_rect.size.y;

        let pad = 12.0_f32;
        let header_h = 30.0_f32;
        let left_axis_w = 54.0_f32;
        let axis_label_h = 16.0_f32;
        let pills_h = 26.0_f32;

        let plot_x = px + pad + left_axis_w;
        let plot_y = py + header_h;
        let plot_w = (pw - pad * 2.0 - left_axis_w).max(160.0);
        let plot_h = (ph - header_h - axis_label_h - pills_h - pad - 6.0).max(76.0);
        let plot_rect = Rect::new(plot_x, plot_y, plot_w, plot_h);

        let pills_y = plot_y + plot_h + axis_label_h + 4.0;
        let gap = 8.0_f32;
        let pill_w = ((pw - pad * 2.0 - gap * 2.0) / 3.0).max(60.0);
        let low_cut_pill = Rect::new(px + pad, pills_y, pill_w, pills_h);
        let high_cut_pill = Rect::new(px + pad + pill_w + gap, pills_y, pill_w, pills_h);
        let resonance_pill = Rect::new(px + pad + (pill_w + gap) * 2.0, pills_y, pill_w, pills_h);

        Self {
            panel_rect,
            plot_rect,
            low_cut_pill,
            high_cut_pill,
            resonance_pill,
        }
    }

    #[must_use]
    pub fn freq_to_x(&self, hz: f32) -> f32 {
        let clean = clamp_finite(hz, MODFX_MIN_FREQ_HZ, MODFX_MAX_FREQ_HZ);
        let min_ln = MODFX_MIN_FREQ_HZ.ln();
        let max_ln = MODFX_MAX_FREQ_HZ.ln();
        let t = ((clean.ln() - min_ln) / (max_ln - min_ln)).clamp(0.0, 1.0);
        let inner_x = self.plot_rect.origin.x + 8.0;
        let inner_w = (self.plot_rect.size.x - 16.0).max(20.0);
        inner_x + t * inner_w
    }

    #[must_use]
    pub fn x_to_freq(&self, x: f32) -> f32 {
        let inner_x = self.plot_rect.origin.x + 8.0;
        let inner_w = (self.plot_rect.size.x - 16.0).max(20.0);
        let t = ((x - inner_x) / inner_w).clamp(0.0, 1.0);
        let min_ln = MODFX_MIN_FREQ_HZ.ln();
        let max_ln = MODFX_MAX_FREQ_HZ.ln();
        (min_ln + t * (max_ln - min_ln))
            .exp()
            .clamp(MODFX_MIN_FREQ_HZ, MODFX_MAX_FREQ_HZ)
    }

    #[must_use]
    pub fn db_to_y(&self, db: f32) -> f32 {
        let clean = clamp_finite(db, FILTER_MIN_DB, FILTER_MAX_DB);
        let t = ((clean - FILTER_MIN_DB) / (FILTER_MAX_DB - FILTER_MIN_DB)).clamp(0.0, 1.0);
        let inner_y = self.plot_rect.origin.y + 8.0;
        let inner_h = (self.plot_rect.size.y - 16.0).max(20.0);
        inner_y + (1.0 - t) * inner_h
    }

    #[must_use]
    pub fn low_cut_handle_center(&self, low_cut_hz: f32) -> Vec2 {
        Vec2::new(self.freq_to_x(low_cut_hz), self.db_to_y(-3.0))
    }

    #[must_use]
    pub fn high_cut_handle_center(&self, high_cut_hz: f32) -> Vec2 {
        Vec2::new(self.freq_to_x(high_cut_hz), self.db_to_y(-3.0))
    }

    #[must_use]
    pub fn resonance_handle_center(
        &self,
        low_cut_hz: f32,
        high_cut_hz: f32,
        resonance_q: f32,
    ) -> Vec2 {
        let clean_low = clamp_finite(low_cut_hz, MODFX_MIN_FREQ_HZ, MODFX_MAX_FREQ_HZ);
        let clean_high = clamp_finite(high_cut_hz, clean_low, MODFX_MAX_FREQ_HZ);
        let mid_hz = (clean_low * clean_high).sqrt();
        let q_norm = ((clamp_finite(resonance_q, MODFX_MIN_RESONANCE_Q, MODFX_MAX_RESONANCE_Q)
            - MODFX_MIN_RESONANCE_Q)
            / (MODFX_MAX_RESONANCE_Q - MODFX_MIN_RESONANCE_Q))
            .clamp(0.0, 1.0);
        let db_pos = -6.0 + q_norm * 16.0;
        Vec2::new(self.freq_to_x(mid_hz), self.db_to_y(db_pos))
    }
}

impl PhasePanelLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let px = panel_rect.origin.x;
        let py = panel_rect.origin.y;
        let pw = panel_rect.size.x;
        let ph = panel_rect.size.y;

        let pad = 12.0_f32;
        let header_h = 30.0_f32;
        let inner_y = py + header_h;
        let inner_h = (ph - header_h - pad).max(80.0);
        let inner_w = (pw - pad * 2.0).max(160.0);

        let gap = 10.0_f32;
        let scope_w = (inner_w * 0.56).min(inner_h * 1.25).max(110.0);
        let scope_rect = Rect::new(px + pad, inner_y, scope_w, inner_h);

        let tele_x = px + pad + scope_w + gap;
        let tele_w = (inner_w - scope_w - gap).max(76.0);
        let telemetry_rect = Rect::new(tele_x, inner_y, tele_w, inner_h);

        Self {
            panel_rect,
            scope_rect,
            telemetry_rect,
        }
    }
}

pub fn push_filter_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MultiTapDelayCanvasState,
    layout: &FilterPanelLayout,
    colors: &DelayCanvasColors,
) -> FilterPanelStats {
    let start_len = cmds.len();
    let px = layout.panel_rect.origin.x;
    let py = layout.panel_rect.origin.y;
    let pw = layout.panel_rect.size.x;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.panel_rect,
        radii: [8.0; 4],
        fill: DelayCanvasColors::draw2d(colors.panel_bg),
        stroke: DelayCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(px + 12.0, py + 7.0, 180.0, 18.0),
        COPY_SECTION_FILTER,
        13.0,
        DelayCanvasColors::draw2d(colors.text_primary),
    ));

    let diff_text = format_diffusion_pct_zh(state.diffusion_amount);
    cmds.push(Draw2dCommand::text(
        Rect::new(px + pw - 116.0, py + 8.0, 104.0, 16.0),
        &diff_text,
        10.5,
        DelayCanvasColors::draw2d(colors.text_secondary),
    ));

    let pr = layout.plot_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [6.0; 4],
        fill: DelayCanvasColors::draw2d(colors.meter_track_bg),
        stroke: DelayCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let diff_norm = clamp_finite(state.diffusion_amount, 0.0, 1.0);
    let band_x1 = layout.freq_to_x(state.feedback_low_cut_hz);
    let band_x2 = layout
        .freq_to_x(state.feedback_high_cut_hz)
        .max(band_x1 + 6.0);
    let band_h = ((pr.size.y - 16.0) * (0.18 + 0.42 * diff_norm)).max(12.0);
    let band_y = (layout.db_to_y(0.0) - band_h * 0.35)
        .clamp(pr.origin.y + 4.0, pr.origin.y + pr.size.y - band_h - 4.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(band_x1, band_y, (band_x2 - band_x1).max(6.0), band_h),
        radii: [4.0; 4],
        fill: DelayCanvasColors::draw2d_alpha(colors.filter_diffusion, 46),
        stroke: DelayCanvasColors::draw2d_alpha(colors.filter_diffusion, 110),
        stroke_width: 0.7,
        opacity: 1.0,
    });

    for (idx, label) in COPY_FILTER_DB_TICKS.iter().enumerate() {
        let db = FILTER_MAX_DB
            - (idx as f32)
                * ((FILTER_MAX_DB - FILTER_MIN_DB) / ((COPY_FILTER_DB_TICKS.len() - 1) as f32));
        let y = layout.db_to_y(db);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(pr.origin.x + 2.0, y),
            end: Vec2::new(pr.origin.x + pr.size.x - 2.0, y),
            color: DelayCanvasColors::draw2d_alpha(
                if (db).abs() < 0.5 {
                    colors.grid_bar
                } else {
                    colors.grid_beat
                },
                160,
            ),
            width: if (db).abs() < 0.5 { 1.0 } else { 0.7 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(px + 8.0, y - 6.0, 52.0, 12.0),
            *label,
            9.0,
            DelayCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    for (idx, &freq) in FREQ_TICK_VALUES.iter().enumerate() {
        let x = layout.freq_to_x(freq);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, pr.origin.y + 2.0),
            end: Vec2::new(x, pr.origin.y + pr.size.y - 2.0),
            color: DelayCanvasColors::draw2d_alpha(colors.grid_subdivision, 175),
            width: 0.7,
            opacity: 1.0,
        });
        let label_x = (x - 18.0).clamp(pr.origin.x, pr.origin.x + pr.size.x - 48.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(label_x, pr.origin.y + pr.size.y + 2.0, 48.0, 12.0),
            COPY_FREQ_TICKS[idx],
            9.0,
            DelayCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    let min_ln = MODFX_MIN_FREQ_HZ.ln();
    let max_ln = MODFX_MAX_FREQ_HZ.ln();
    let mut prev_pt: Option<Vec2> = None;
    let mut curve_segments = 0usize;
    for (idx, &mag_db) in state.feedback_filter_mag_db.iter().enumerate() {
        let t = (idx as f32) / ((MODFX_CANVAS_FREQ_BINS - 1) as f32);
        let freq = (min_ln + t * (max_ln - min_ln)).exp();
        let pt = Vec2::new(layout.freq_to_x(freq), layout.db_to_y(mag_db));
        if let Some(p0) = prev_pt {
            cmds.push(Draw2dCommand::Line {
                start: p0,
                end: pt,
                color: DelayCanvasColors::draw2d(colors.filter_curve),
                width: 2.0,
                opacity: 1.0,
            });
            curve_segments += 1;
        }
        prev_pt = Some(pt);
    }

    let low_c = layout.low_cut_handle_center(state.feedback_low_cut_hz);
    let high_c = layout.high_cut_handle_center(state.feedback_high_cut_hz);
    let res_c = layout.resonance_handle_center(
        state.feedback_low_cut_hz,
        state.feedback_high_cut_hz,
        state.feedback_resonance_q,
    );

    push_filter_handle(cmds, low_c, colors.status_success, colors.focus_ring);
    push_filter_handle(cmds, high_c, colors.accent_primary, colors.focus_ring);
    push_filter_handle(cmds, res_c, colors.status_warning, colors.focus_ring);

    let low_text = format_freq_hz_zh(COPY_LABEL_LOW_CUT, state.feedback_low_cut_hz);
    let high_text = format_freq_hz_zh(COPY_LABEL_HIGH_CUT, state.feedback_high_cut_hz);
    let res_text = format_resonance_q_zh(state.feedback_resonance_q);
    push_inline_pill(
        cmds,
        layout.low_cut_pill,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        &low_text,
        10.0,
    );
    push_inline_pill(
        cmds,
        layout.high_cut_pill,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        &high_text,
        10.0,
    );
    push_inline_pill(
        cmds,
        layout.resonance_pill,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        &res_text,
        10.0,
    );

    FilterPanelStats {
        total_primitives: cmds.len().saturating_sub(start_len),
        curve_segments,
    }
}

pub fn push_phase_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MultiTapDelayCanvasState,
    layout: &PhasePanelLayout,
    colors: &DelayCanvasColors,
) -> PhasePanelStats {
    let start_len = cmds.len();
    let px = layout.panel_rect.origin.x;
    let py = layout.panel_rect.origin.y;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.panel_rect,
        radii: [8.0; 4],
        fill: DelayCanvasColors::draw2d(colors.panel_bg),
        stroke: DelayCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(px + 12.0, py + 7.0, 180.0, 18.0),
        COPY_SECTION_PHASE,
        13.0,
        DelayCanvasColors::draw2d(colors.text_primary),
    ));

    let sr = layout.scope_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sr,
        radii: [6.0; 4],
        fill: DelayCanvasColors::draw2d(colors.meter_track_bg),
        stroke: DelayCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let cx = sr.origin.x + sr.size.x * 0.5;
    let cy = sr.origin.y + sr.size.y * 0.5;
    let rx = (sr.size.x * 0.42).max(16.0);
    let ry = (sr.size.y * 0.40).max(16.0);
    let ring_r = rx.min(ry) * 0.94;

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cx, cy),
        radius: ring_r,
        fill: DelayCanvasColors::draw2d_alpha(colors.meter_track_bg, 0),
        stroke: DelayCanvasColors::draw2d_alpha(colors.border_subtle, 165),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(sr.origin.x + 6.0, cy),
        end: Vec2::new(sr.origin.x + sr.size.x - 6.0, cy),
        color: DelayCanvasColors::draw2d_alpha(colors.border_strong, 175),
        width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx, sr.origin.y + 6.0),
        end: Vec2::new(cx, sr.origin.y + sr.size.y - 6.0),
        color: DelayCanvasColors::draw2d_alpha(colors.border_strong, 175),
        width: 0.9,
        opacity: 1.0,
    });

    let diag = ring_r * 0.707;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx - diag, cy + diag),
        end: Vec2::new(cx + diag, cy - diag),
        color: DelayCanvasColors::draw2d_alpha(colors.border_subtle, 125),
        width: 0.7,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx - diag, cy - diag),
        end: Vec2::new(cx + diag, cy + diag),
        color: DelayCanvasColors::draw2d_alpha(colors.border_subtle, 125),
        width: 0.7,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(sr.origin.x + 6.0, sr.origin.y + 4.0, 44.0, 12.0),
        COPY_SCOPE_AXIS_L,
        9.0,
        DelayCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sr.origin.x + sr.size.x - 46.0,
            sr.origin.y + 4.0,
            42.0,
            12.0,
        ),
        COPY_SCOPE_AXIS_R,
        9.0,
        DelayCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sr.origin.x + 6.0,
            sr.origin.y + sr.size.y - 16.0,
            36.0,
            12.0,
        ),
        COPY_SCOPE_IN_PHASE,
        9.0,
        DelayCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sr.origin.x + sr.size.x - 38.0,
            sr.origin.y + sr.size.y - 16.0,
            34.0,
            12.0,
        ),
        COPY_SCOPE_ANTI_PHASE,
        9.0,
        DelayCanvasColors::draw2d(colors.text_secondary),
    ));

    let mut prev_pt: Option<Vec2> = None;
    let mut trace_segments = 0usize;
    let mut last_pt = Vec2::new(cx, cy);
    for idx in 0..MODFX_CANVAS_LISSAJOUS_POINTS {
        let sx = clamp_finite(state.lissajous_x[idx], -1.0, 1.0);
        let sy = clamp_finite(state.lissajous_y[idx], -1.0, 1.0);
        let pt = Vec2::new(cx + sx * rx, cy - sy * ry);
        if let Some(p0) = prev_pt {
            let fade = 95u8.saturating_add(((idx * 160) / MODFX_CANVAS_LISSAJOUS_POINTS) as u8);
            cmds.push(Draw2dCommand::Line {
                start: p0,
                end: pt,
                color: DelayCanvasColors::draw2d_alpha(colors.lissajous_trace, fade),
                width: 1.6,
                opacity: 1.0,
            });
            trace_segments += 1;
        }
        prev_pt = Some(pt);
        last_pt = pt;
    }

    cmds.push(Draw2dCommand::Circle {
        center: last_pt,
        radius: 3.5,
        fill: DelayCanvasColors::draw2d(colors.lissajous_head),
        stroke: DelayCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let tr = layout.telemetry_rect;
    let tx = tr.origin.x;
    let ty = tr.origin.y;
    let tw = tr.size.x;

    let corr = clamp_finite(state.stereo_correlation, -1.0, 1.0);
    let corr_text = format_correlation_zh(corr);
    cmds.push(Draw2dCommand::text(
        Rect::new(tx, ty + 2.0, tw, 15.0),
        &corr_text,
        10.5,
        DelayCanvasColors::draw2d(colors.text_primary),
    ));

    let corr_bar = Rect::new(tx, ty + 21.0, tw, 12.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: corr_bar,
        radii: [4.0; 4],
        fill: DelayCanvasColors::draw2d(colors.meter_track_bg),
        stroke: DelayCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    let mid_x = tx + tw * 0.5;
    let fill_color = if corr >= 0.25 {
        colors.meter_green
    } else if corr >= -0.1 {
        colors.meter_yellow
    } else {
        colors.meter_red
    };
    let half_w = (tw * 0.5 - 2.0).max(2.0);
    let seg_w = (corr.abs() * half_w).max(2.0);
    let seg_x = if corr >= 0.0 { mid_x } else { mid_x - seg_w };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(seg_x, ty + 23.0, seg_w, 8.0),
        radii: [3.0; 4],
        fill: DelayCanvasColors::draw2d(fill_color),
        stroke: DelayCanvasColors::draw2d(fill_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(mid_x, ty + 20.0),
        end: Vec2::new(mid_x, ty + 34.0),
        color: DelayCanvasColors::draw2d(colors.border_strong),
        width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(tx, ty + 36.0, 26.0, 11.0),
        "-1",
        8.5,
        DelayCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(mid_x - 6.0, ty + 36.0, 16.0, 11.0),
        "0",
        8.5,
        DelayCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(tx + tw - 22.0, ty + 36.0, 22.0, 11.0),
        "+1",
        8.5,
        DelayCanvasColors::draw2d(colors.text_secondary),
    ));

    let duck_y = ty + 58.0;
    let duck_db = clamp_finite(state.ducking_gain_reduction_db, -24.0, 0.0);
    let duck_text = format_ducking_db_zh(duck_db);
    cmds.push(Draw2dCommand::text(
        Rect::new(tx, duck_y, tw, 15.0),
        &duck_text,
        10.5,
        DelayCanvasColors::draw2d(colors.text_primary),
    ));
    let duck_bar = Rect::new(tx, duck_y + 19.0, tw, 12.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: duck_bar,
        radii: [4.0; 4],
        fill: DelayCanvasColors::draw2d(colors.meter_track_bg),
        stroke: DelayCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    let duck_norm = ((-duck_db) / 24.0).clamp(0.0, 1.0);
    let duck_fill = if duck_db <= -12.0 {
        colors.meter_red
    } else {
        colors.meter_yellow
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            tx + 1.0,
            duck_y + 21.0,
            ((tw - 2.0) * duck_norm).max(2.0),
            8.0,
        ),
        radii: [3.0; 4],
        fill: DelayCanvasColors::draw2d(duck_fill),
        stroke: DelayCanvasColors::draw2d(duck_fill),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let diff_pill_y = (ty + tr.size.y - 26.0).max(duck_y + 38.0);
    let diff_pill_h = (ty + tr.size.y - diff_pill_y).clamp(18.0, 26.0);
    let diff_text = format_diffusion_pct_zh(state.diffusion_amount);
    push_inline_pill(
        cmds,
        Rect::new(tx, diff_pill_y, tw, diff_pill_h),
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        &diff_text,
        10.0,
    );

    PhasePanelStats {
        total_primitives: cmds.len().saturating_sub(start_len),
        trace_segments,
    }
}

#[must_use]
pub fn hit_test_filter_panel(
    state: &MultiTapDelayCanvasState,
    layout: &FilterPanelLayout,
    x: f32,
    y: f32,
) -> Option<DelayCanvasIntent> {
    let low_c = layout.low_cut_handle_center(state.feedback_low_cut_hz);
    let high_c = layout.high_cut_handle_center(state.feedback_high_cut_hz);
    let res_c = layout.resonance_handle_center(
        state.feedback_low_cut_hz,
        state.feedback_high_cut_hz,
        state.feedback_resonance_q,
    );

    if dist_sq(x, y, low_c) <= 169.0 {
        return Some(DelayCanvasIntent::SetFeedbackLowCutHz(layout.x_to_freq(x)));
    }
    if dist_sq(x, y, high_c) <= 169.0 {
        return Some(DelayCanvasIntent::SetFeedbackHighCutHz(layout.x_to_freq(x)));
    }
    if dist_sq(x, y, res_c) <= 169.0 {
        let pr = layout.plot_rect;
        let norm_y = (1.0 - ((y - pr.origin.y) / pr.size.y.max(1.0))).clamp(0.0, 1.0);
        let q = MODFX_MIN_RESONANCE_Q + norm_y * (MODFX_MAX_RESONANCE_Q - MODFX_MIN_RESONANCE_Q);
        return Some(DelayCanvasIntent::SetFeedbackResonanceQ(q));
    }

    if rect_contains(layout.low_cut_pill, x, y) {
        let r = layout.low_cut_pill;
        let t = ((x - r.origin.x) / r.size.x.max(1.0)).clamp(0.0, 1.0);
        let hz = (MODFX_MIN_FREQ_HZ.ln() + t * (2000.0_f32.ln() - MODFX_MIN_FREQ_HZ.ln())).exp();
        return Some(DelayCanvasIntent::SetFeedbackLowCutHz(hz));
    }
    if rect_contains(layout.high_cut_pill, x, y) {
        let r = layout.high_cut_pill;
        let t = ((x - r.origin.x) / r.size.x.max(1.0)).clamp(0.0, 1.0);
        let hz = (1000.0_f32.ln() + t * (MODFX_MAX_FREQ_HZ.ln() - 1000.0_f32.ln())).exp();
        return Some(DelayCanvasIntent::SetFeedbackHighCutHz(hz));
    }
    if rect_contains(layout.resonance_pill, x, y) {
        let r = layout.resonance_pill;
        let t = ((x - r.origin.x) / r.size.x.max(1.0)).clamp(0.0, 1.0);
        let q = MODFX_MIN_RESONANCE_Q + t * (MODFX_MAX_RESONANCE_Q - MODFX_MIN_RESONANCE_Q);
        return Some(DelayCanvasIntent::SetFeedbackResonanceQ(q));
    }

    None
}

fn push_filter_handle(
    cmds: &mut Vec<Draw2dCommand>,
    center: Vec2,
    fill: crate::views::studio_theme::palette::Rgba8,
    stroke: crate::views::studio_theme::palette::Rgba8,
) {
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: 6.0,
        fill: DelayCanvasColors::draw2d(fill),
        stroke: DelayCanvasColors::draw2d(stroke),
        stroke_width: 1.5,
        opacity: 1.0,
    });
}

fn push_inline_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    fill: crate::views::studio_theme::palette::Rgba8,
    stroke: crate::views::studio_theme::palette::Rgba8,
    text_color: crate::views::studio_theme::palette::Rgba8,
    label: &str,
    font_size: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: DelayCanvasColors::draw2d(fill),
        stroke: DelayCanvasColors::draw2d(stroke),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + (rect.size.y - font_size) * 0.5 - 1.0,
            (rect.size.x - 16.0).max(8.0),
            font_size + 4.0,
        ),
        label,
        font_size,
        DelayCanvasColors::draw2d(text_color),
    ));
}

#[must_use]
fn dist_sq(x: f32, y: f32, c: Vec2) -> f32 {
    let dx = x - c.x;
    let dy = y - c.y;
    dx * dx + dy * dy
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
