use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::fm_matrix_harmonic_canvas_ui::copy::{
    COPY_LABEL_PEAK_L, COPY_LABEL_PEAK_R, COPY_SCOPE_ANTI_PHASE, COPY_SCOPE_AXIS_L,
    COPY_SCOPE_AXIS_R, COPY_SCOPE_IN_PHASE, COPY_SECTION_SCOPE, format_active_voices_zh,
    format_formant_q_zh, format_peak_db_zh,
};
use crate::views::fm_matrix_harmonic_canvas_ui::state::{
    FM_CANVAS_LISSAJOUS_POINTS, FM_CANVAS_MAX_VOICES, FmMatrixHarmonicCanvasState, push_pill,
};
use crate::views::fm_matrix_harmonic_canvas_ui::theme_binding::FmCanvasColors;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LissajousScopeStats {
    pub total_primitives: usize,
    pub trace_segments: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LissajousScopeLayout {
    pub panel_rect: Rect,
    pub scope_rect: Rect,
    pub telemetry_rect: Rect,
}

impl LissajousScopeLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let px = panel_rect.origin.x;
        let py = panel_rect.origin.y;
        let pw = panel_rect.size.x;
        let ph = panel_rect.size.y;

        let pad = 12.0_f32;
        let header_h = 34.0_f32;
        let inner_y = py + header_h;
        let inner_h = (ph - header_h - pad).max(80.0);
        let inner_w = (pw - pad * 2.0).max(180.0);

        let scope_w = (inner_w * 0.56).min(inner_h * 1.45).max(110.0);
        let scope_rect = Rect::new(px + pad, inner_y, scope_w, inner_h);

        let gap = 12.0_f32;
        let tele_x = px + pad + scope_w + gap;
        let tele_w = (inner_w - scope_w - gap).max(80.0);
        let telemetry_rect = Rect::new(tele_x, inner_y, tele_w, inner_h);

        Self {
            panel_rect,
            scope_rect,
            telemetry_rect,
        }
    }
}

pub fn push_lissajous_scope(
    cmds: &mut Vec<Draw2dCommand>,
    state: &FmMatrixHarmonicCanvasState,
    layout: &LissajousScopeLayout,
    colors: &FmCanvasColors,
) -> LissajousScopeStats {
    let start_len = cmds.len();
    let px = layout.panel_rect.origin.x;
    let py = layout.panel_rect.origin.y;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.panel_rect,
        radii: [8.0; 4],
        fill: FmCanvasColors::draw2d(colors.panel_bg),
        stroke: FmCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(px + 12.0, py + 9.0, 160.0, 18.0),
        COPY_SECTION_SCOPE,
        13.0,
        FmCanvasColors::draw2d(colors.text_primary),
    ));

    let sr = layout.scope_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sr,
        radii: [6.0; 4],
        fill: FmCanvasColors::draw2d(colors.meter_track_bg),
        stroke: FmCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let cx = sr.origin.x + sr.size.x * 0.5;
    let cy = sr.origin.y + sr.size.y * 0.5;
    let rx = (sr.size.x * 0.44).max(16.0);
    let ry = (sr.size.y * 0.42).max(16.0);
    let ring_r = rx.min(ry) * 0.92;

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(cx, cy),
        radius: ring_r,
        fill: FmCanvasColors::draw2d_alpha(colors.meter_track_bg, 0),
        stroke: FmCanvasColors::draw2d_alpha(colors.border_subtle, 160),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(sr.origin.x + 6.0, cy),
        end: Vec2::new(sr.origin.x + sr.size.x - 6.0, cy),
        color: FmCanvasColors::draw2d_alpha(colors.border_strong, 170),
        width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx, sr.origin.y + 6.0),
        end: Vec2::new(cx, sr.origin.y + sr.size.y - 6.0),
        color: FmCanvasColors::draw2d_alpha(colors.border_strong, 170),
        width: 0.9,
        opacity: 1.0,
    });

    let diag_x = ring_r * 0.707;
    let diag_y = ring_r * 0.707;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx - diag_x, cy + diag_y),
        end: Vec2::new(cx + diag_x, cy - diag_y),
        color: FmCanvasColors::draw2d_alpha(colors.border_subtle, 120),
        width: 0.7,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cx - diag_x, cy - diag_y),
        end: Vec2::new(cx + diag_x, cy + diag_y),
        color: FmCanvasColors::draw2d_alpha(colors.border_subtle, 120),
        width: 0.7,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(sr.origin.x + 6.0, sr.origin.y + 4.0, 44.0, 12.0),
        COPY_SCOPE_AXIS_L,
        9.0,
        FmCanvasColors::draw2d(colors.text_secondary),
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
        FmCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sr.origin.x + 6.0,
            sr.origin.y + sr.size.y - 16.0,
            38.0,
            12.0,
        ),
        COPY_SCOPE_IN_PHASE,
        9.0,
        FmCanvasColors::draw2d(colors.text_secondary),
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
        FmCanvasColors::draw2d(colors.text_secondary),
    ));

    let mut prev_pt: Option<Vec2> = None;
    let mut trace_segments = 0usize;
    let mut last_pt = Vec2::new(cx, cy);
    for idx in 0..FM_CANVAS_LISSAJOUS_POINTS {
        let sx = if state.lissajous_x[idx].is_finite() {
            state.lissajous_x[idx].clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let sy = if state.lissajous_y[idx].is_finite() {
            state.lissajous_y[idx].clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let pt = Vec2::new(cx + sx * rx, cy - sy * ry);
        if let Some(p0) = prev_pt {
            let fade = 95u8.saturating_add(((idx * 160) / FM_CANVAS_LISSAJOUS_POINTS) as u8);
            cmds.push(Draw2dCommand::Line {
                start: p0,
                end: pt,
                color: FmCanvasColors::draw2d_alpha(colors.lissajous_trace, fade),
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
        fill: FmCanvasColors::draw2d(colors.lissajous_head),
        stroke: FmCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let tr = layout.telemetry_rect;
    let tx = tr.origin.x;
    let ty = tr.origin.y;
    let tw = tr.size.x;

    let voices_badge = Rect::new(tx, ty, tw, 26.0);
    let voices_text = format_active_voices_zh(state.active_voices, FM_CANVAS_MAX_VOICES);
    push_pill(
        cmds,
        voices_badge,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        &voices_text,
        10.5,
    );

    let voice_bar_y = ty + 32.0;
    let voice_bar_rect = Rect::new(tx, voice_bar_y, tw, 8.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: voice_bar_rect,
        radii: [4.0; 4],
        fill: FmCanvasColors::draw2d(colors.meter_track_bg),
        stroke: FmCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.7,
        opacity: 1.0,
    });
    let voice_norm =
        (f32::from(state.active_voices) / f32::from(FM_CANVAS_MAX_VOICES)).clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            tx + 1.0,
            voice_bar_y + 1.0,
            ((tw - 2.0) * voice_norm).max(2.0),
            6.0,
        ),
        radii: [3.0; 4],
        fill: FmCanvasColors::draw2d(colors.accent_primary),
        stroke: FmCanvasColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let peak_l_y = ty + 48.0;
    push_peak_row(
        cmds,
        tx,
        peak_l_y,
        tw,
        COPY_LABEL_PEAK_L,
        state.peak_db_l,
        colors,
    );

    let peak_r_y = ty + 84.0;
    push_peak_row(
        cmds,
        tx,
        peak_r_y,
        tw,
        COPY_LABEL_PEAK_R,
        state.peak_db_r,
        colors,
    );

    let q_y = (ty + tr.size.y - 26.0).max(peak_r_y + 34.0);
    let q_h = (ty + tr.size.y - q_y).clamp(18.0, 26.0);
    let q_text = format_formant_q_zh(state.formant_q);
    push_pill(
        cmds,
        Rect::new(tx, q_y, tw, q_h),
        colors.card_bg,
        colors.border_subtle,
        colors.text_secondary,
        &q_text,
        10.0,
    );

    LissajousScopeStats {
        total_primitives: cmds.len().saturating_sub(start_len),
        trace_segments,
    }
}

fn push_peak_row(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    db: f32,
    colors: &FmCanvasColors,
) {
    let text = format_peak_db_zh(label, db);
    cmds.push(Draw2dCommand::text(
        Rect::new(x, y, w, 14.0),
        &text,
        10.0,
        FmCanvasColors::draw2d(colors.text_primary),
    ));

    let bar_rect = Rect::new(x, y + 17.0, w, 9.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
        radii: [4.0; 4],
        fill: FmCanvasColors::draw2d(colors.meter_track_bg),
        stroke: FmCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.7,
        opacity: 1.0,
    });

    let clean_db = if db.is_finite() {
        db.clamp(-60.0, 6.0)
    } else {
        -60.0
    };
    let norm = ((clean_db + 60.0) / 66.0).clamp(0.0, 1.0);
    let fill_color = if clean_db >= -1.0 {
        colors.meter_red
    } else if clean_db >= -9.0 {
        colors.meter_yellow
    } else {
        colors.meter_green
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x + 1.0, y + 18.0, ((w - 2.0) * norm).max(2.0), 7.0),
        radii: [3.0; 4],
        fill: FmCanvasColors::draw2d(fill_color),
        stroke: FmCanvasColors::draw2d(fill_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}
