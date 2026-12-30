use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::fm_matrix_harmonic_canvas_ui::copy::{
    COPY_AXIS_HARMONIC_1, COPY_AXIS_HARMONIC_16, COPY_AXIS_HARMONIC_64, COPY_AXIS_HARMONIC_128,
    COPY_LABEL_FORMANT_SHIFT, COPY_LABEL_PRISM, COPY_SECTION_HARMONIC, format_formant_shift_zh,
    format_prism_amount_zh,
};
use crate::views::fm_matrix_harmonic_canvas_ui::state::{
    FM_CANVAS_HARMONIC_COUNT, FmCanvasIntent, FmCanvasLayout, FmMatrixHarmonicCanvasState,
    push_pill,
};
use crate::views::fm_matrix_harmonic_canvas_ui::theme_binding::FmCanvasColors;

pub const FORMANT_SHIFT_MIN_SEMITONES: f32 = -24.0;
pub const FORMANT_SHIFT_MAX_SEMITONES: f32 = 24.0;
const FORMANT_CURVE_SEGMENTS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HarmonicCanvasStats {
    pub total_primitives: usize,
    pub harmonic_bars: usize,
    pub formant_segments: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HarmonicCanvasLayout {
    pub panel_rect: Rect,
    pub spectrum_rect: Rect,
    pub formant_slider_rect: Rect,
    pub prism_slider_rect: Rect,
}

impl HarmonicCanvasLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let px = panel_rect.origin.x;
        let py = panel_rect.origin.y;
        let pw = panel_rect.size.x;
        let ph = panel_rect.size.y;

        let pad = 12.0_f32;
        let header_h = 36.0_f32;
        let axis_h = 18.0_f32;
        let controls_h = 42.0_f32;

        let spec_y = py + header_h;
        let spec_h = (ph - header_h - axis_h - controls_h - pad).max(80.0);
        let spectrum_rect = Rect::new(px + pad, spec_y, (pw - pad * 2.0).max(160.0), spec_h);

        let ctrl_y = spec_y + spec_h + axis_h + 16.0;
        let half_w = ((pw - pad * 2.0 - 16.0) * 0.5).max(80.0);
        let slider_h = 12.0_f32;
        let formant_slider_rect = Rect::new(px + pad, ctrl_y, half_w, slider_h);
        let prism_slider_rect = Rect::new(px + pad + half_w + 16.0, ctrl_y, half_w, slider_h);

        Self {
            panel_rect,
            spectrum_rect,
            formant_slider_rect,
            prism_slider_rect,
        }
    }

    #[must_use]
    pub fn formant_handle_center(&self, formant_shift_semitones: f32) -> Vec2 {
        let clamped = if formant_shift_semitones.is_finite() {
            formant_shift_semitones.clamp(FORMANT_SHIFT_MIN_SEMITONES, FORMANT_SHIFT_MAX_SEMITONES)
        } else {
            0.0
        };
        let norm = (clamped - FORMANT_SHIFT_MIN_SEMITONES)
            / (FORMANT_SHIFT_MAX_SEMITONES - FORMANT_SHIFT_MIN_SEMITONES);
        let x =
            self.spectrum_rect.origin.x + 12.0 + norm * (self.spectrum_rect.size.x - 24.0).max(1.0);
        let y = self.spectrum_rect.origin.y + self.spectrum_rect.size.y * 0.28;
        Vec2::new(x, y)
    }
}

pub fn push_harmonic_canvas(
    cmds: &mut Vec<Draw2dCommand>,
    state: &FmMatrixHarmonicCanvasState,
    layout: &HarmonicCanvasLayout,
    colors: &FmCanvasColors,
) -> HarmonicCanvasStats {
    let start_len = cmds.len();
    let px = layout.panel_rect.origin.x;
    let py = layout.panel_rect.origin.y;
    let pw = layout.panel_rect.size.x;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.panel_rect,
        radii: [8.0; 4],
        fill: FmCanvasColors::draw2d(colors.panel_bg),
        stroke: FmCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(px + 12.0, py + 9.0, 170.0, 18.0),
        COPY_SECTION_HARMONIC,
        13.0,
        FmCanvasColors::draw2d(colors.text_primary),
    ));

    let prism_text = format_prism_amount_zh(state.prism_amount);
    let prism_pill_w = 114.0_f32;
    let prism_pill = Rect::new(px + pw - prism_pill_w - 12.0, py + 6.0, prism_pill_w, 22.0);
    push_pill(
        cmds,
        prism_pill,
        colors.card_bg,
        colors.prism_indicator,
        colors.text_primary,
        &prism_text,
        10.0,
    );

    let formant_text = format_formant_shift_zh(state.formant_shift_semitones);
    let formant_pill_w = 148.0_f32;
    let formant_pill = Rect::new(
        prism_pill.origin.x - formant_pill_w - 8.0,
        py + 6.0,
        formant_pill_w,
        22.0,
    );
    push_pill(
        cmds,
        formant_pill,
        colors.card_bg,
        colors.formant_curve_stroke,
        colors.text_primary,
        &formant_text,
        10.0,
    );

    let sr = layout.spectrum_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sr,
        radii: [6.0; 4],
        fill: FmCanvasColors::draw2d(colors.meter_track_bg),
        stroke: FmCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    for step in 1..4 {
        let gy = sr.origin.y + sr.size.y * (step as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(sr.origin.x + 2.0, gy),
            end: Vec2::new(sr.origin.x + sr.size.x - 2.0, gy),
            color: FmCanvasColors::draw2d_alpha(colors.border_subtle, 140),
            width: 0.8,
            opacity: 1.0,
        });
    }

    let inner_x = sr.origin.x + 4.0;
    let inner_w = (sr.size.x - 8.0).max(128.0);
    let inner_bottom = sr.origin.y + sr.size.y - 4.0;
    let inner_h = (sr.size.y - 10.0).max(24.0);
    let bin_stride = inner_w / (FM_CANVAS_HARMONIC_COUNT as f32);
    let bar_w = (bin_stride * 0.72).max(1.5);

    let mut harmonic_bars = 0usize;
    for (idx, &raw_amp) in state.harmonic_amplitudes.iter().enumerate() {
        let amp = if raw_amp.is_finite() {
            raw_amp.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bh = (inner_h * amp).max(1.5);
        let bx = inner_x + (idx as f32) * bin_stride;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(bx, inner_bottom - bh, bar_w, bh),
            fill: FmCanvasColors::draw2d_alpha(colors.harmonic_bar_fill, 190),
            stroke: FmCanvasColors::draw2d_alpha(colors.harmonic_bar_fill, 190),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        harmonic_bars += 1;
    }

    for pair in 0..(FM_CANVAS_HARMONIC_COUNT / 2) {
        let i0 = pair * 2;
        let i1 = i0 + 1;
        let a0 = if state.harmonic_live_amps[i0].is_finite() {
            state.harmonic_live_amps[i0].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let a1 = if state.harmonic_live_amps[i1].is_finite() {
            state.harmonic_live_amps[i1].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let peak = a0.max(a1);
        let lh = (inner_h * peak).max(1.5);
        let lx = inner_x + (i0 as f32) * bin_stride;
        let lw = (bin_stride * 1.6).max(2.0);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(lx, inner_bottom - lh, lw, 2.5),
            fill: FmCanvasColors::draw2d(colors.harmonic_live_fill),
            stroke: FmCanvasColors::draw2d(colors.harmonic_live_fill),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let prism = if state.prism_amount.is_finite() {
        state.prism_amount.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    for tick in 1..=8 {
        let base_norm = (tick as f32) / 9.0;
        let shifted = (base_norm + prism * 0.08 * base_norm).clamp(0.03, 0.97);
        let tx = inner_x + shifted * inner_w;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(tx, sr.origin.y + 3.0),
            end: Vec2::new(tx, sr.origin.y + 11.0),
            color: FmCanvasColors::draw2d(colors.prism_indicator),
            width: 1.4,
            opacity: 1.0,
        });
    }

    let shift = if state.formant_shift_semitones.is_finite() {
        state
            .formant_shift_semitones
            .clamp(FORMANT_SHIFT_MIN_SEMITONES, FORMANT_SHIFT_MAX_SEMITONES)
    } else {
        0.0
    };
    let center_norm = (shift - FORMANT_SHIFT_MIN_SEMITONES)
        / (FORMANT_SHIFT_MAX_SEMITONES - FORMANT_SHIFT_MIN_SEMITONES);
    let q = if state.formant_q.is_finite() {
        state.formant_q.clamp(0.5, 16.0)
    } else {
        2.0
    };
    let sigma = (0.24 / q.sqrt()).clamp(0.05, 0.35);

    let mut prev_pt: Option<Vec2> = None;
    let mut formant_segments = 0usize;
    for seg in 0..=FORMANT_CURVE_SEGMENTS {
        let u = (seg as f32) / (FORMANT_CURVE_SEGMENTS as f32);
        let d1 = (u - center_norm) / sigma;
        let d2 = (u - (center_norm + 0.22).min(0.95)) / (sigma * 1.25);
        let gain = (0.22 + 0.72 * (-0.5 * d1 * d1).exp() + 0.30 * (-0.5 * d2 * d2).exp())
            .clamp(0.08, 0.96);
        let pt = Vec2::new(inner_x + u * inner_w, inner_bottom - gain * inner_h);
        if let Some(p0) = prev_pt {
            cmds.push(Draw2dCommand::Line {
                start: p0,
                end: pt,
                color: FmCanvasColors::draw2d(colors.formant_curve_stroke),
                width: 2.0,
                opacity: 1.0,
            });
            formant_segments += 1;
        }
        prev_pt = Some(pt);
    }

    let handle = layout.formant_handle_center(state.formant_shift_semitones);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(handle.x, sr.origin.y + 4.0),
        end: Vec2::new(handle.x, sr.origin.y + sr.size.y - 4.0),
        color: FmCanvasColors::draw2d_alpha(colors.formant_curve_stroke, 150),
        width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: handle,
        radius: 6.0,
        fill: FmCanvasColors::draw2d(colors.formant_curve_stroke),
        stroke: FmCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let axis_y = sr.origin.y + sr.size.y + 3.0;
    let axis_labels = [
        (0.0_f32, COPY_AXIS_HARMONIC_1),
        (0.14_f32, COPY_AXIS_HARMONIC_16),
        (0.50_f32, COPY_AXIS_HARMONIC_64),
        (0.92_f32, COPY_AXIS_HARMONIC_128),
    ];
    for (u, lbl) in axis_labels {
        let ax = (inner_x + u * (inner_w - 44.0)).min(sr.origin.x + sr.size.x - 42.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(ax, axis_y, 42.0, 14.0),
            lbl,
            9.5,
            FmCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    push_bipolar_slider(
        cmds,
        layout.formant_slider_rect,
        COPY_LABEL_FORMANT_SHIFT,
        center_norm * 2.0 - 1.0,
        colors.formant_curve_stroke,
        colors,
    );
    push_bipolar_slider(
        cmds,
        layout.prism_slider_rect,
        COPY_LABEL_PRISM,
        prism,
        colors.prism_indicator,
        colors,
    );

    HarmonicCanvasStats {
        total_primitives: cmds.len().saturating_sub(start_len),
        harmonic_bars,
        formant_segments,
    }
}

fn push_bipolar_slider(
    cmds: &mut Vec<Draw2dCommand>,
    track: Rect,
    label: &str,
    bipolar: f32,
    accent: crate::views::studio_theme::palette::Rgba8,
    colors: &FmCanvasColors,
) {
    cmds.push(Draw2dCommand::text(
        Rect::new(track.origin.x, track.origin.y - 15.0, track.size.x, 14.0),
        label,
        10.0,
        FmCanvasColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [5.0; 4],
        fill: FmCanvasColors::draw2d(colors.meter_track_bg),
        stroke: FmCanvasColors::draw2d(colors.control_border),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    let clamped = bipolar.clamp(-1.0, 1.0);
    let mid_x = track.origin.x + track.size.x * 0.5;
    let half_w = track.size.x * 0.5;
    let fill_w = (half_w * clamped.abs()).max(2.0);
    let fill_x = if clamped >= 0.0 {
        mid_x
    } else {
        mid_x - fill_w
    };
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            fill_x,
            track.origin.y + 2.0,
            fill_w,
            (track.size.y - 4.0).max(4.0),
        ),
        fill: FmCanvasColors::draw2d(accent),
        stroke: FmCanvasColors::draw2d(accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let knob_x = (mid_x + clamped * (half_w - 5.0))
        .clamp(track.origin.x + 5.0, track.origin.x + track.size.x - 5.0);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(knob_x, track.origin.y + track.size.y * 0.5),
        radius: 5.5,
        fill: FmCanvasColors::draw2d(colors.text_primary),
        stroke: FmCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 1.2,
        opacity: 1.0,
    });
}

#[must_use]
pub fn hit_test_harmonic_canvas(
    state: &FmMatrixHarmonicCanvasState,
    layout: &HarmonicCanvasLayout,
    x: f32,
    y: f32,
) -> Option<FmCanvasIntent> {
    let handle = layout.formant_handle_center(state.formant_shift_semitones);
    let dx = x - handle.x;
    let dy = y - handle.y;
    if dx * dx + dy * dy <= 144.0 {
        let sr = layout.spectrum_rect;
        let span = (sr.size.x - 24.0).max(1.0);
        let norm = ((x - (sr.origin.x + 12.0)) / span).clamp(0.0, 1.0);
        let semitones = FORMANT_SHIFT_MIN_SEMITONES
            + norm * (FORMANT_SHIFT_MAX_SEMITONES - FORMANT_SHIFT_MIN_SEMITONES);
        return Some(FmCanvasIntent::SetFormantShiftSemitones(
            semitones.clamp(FORMANT_SHIFT_MIN_SEMITONES, FORMANT_SHIFT_MAX_SEMITONES),
        ));
    }

    let formant_hit = Rect::new(
        layout.formant_slider_rect.origin.x - 4.0,
        layout.formant_slider_rect.origin.y - 8.0,
        layout.formant_slider_rect.size.x + 8.0,
        layout.formant_slider_rect.size.y + 16.0,
    );
    if FmCanvasLayout::rect_contains(formant_hit, x, y) {
        let span = layout.formant_slider_rect.size.x.max(1.0);
        let norm = ((x - layout.formant_slider_rect.origin.x) / span).clamp(0.0, 1.0);
        let semitones = FORMANT_SHIFT_MIN_SEMITONES
            + norm * (FORMANT_SHIFT_MAX_SEMITONES - FORMANT_SHIFT_MIN_SEMITONES);
        return Some(FmCanvasIntent::SetFormantShiftSemitones(
            semitones.clamp(FORMANT_SHIFT_MIN_SEMITONES, FORMANT_SHIFT_MAX_SEMITONES),
        ));
    }

    let prism_hit = Rect::new(
        layout.prism_slider_rect.origin.x - 4.0,
        layout.prism_slider_rect.origin.y - 8.0,
        layout.prism_slider_rect.size.x + 8.0,
        layout.prism_slider_rect.size.y + 16.0,
    );
    if FmCanvasLayout::rect_contains(prism_hit, x, y) {
        let span = layout.prism_slider_rect.size.x.max(1.0);
        let norm = ((x - layout.prism_slider_rect.origin.x) / span).clamp(0.0, 1.0);
        let prism = (norm * 2.0 - 1.0).clamp(-1.0, 1.0);
        return Some(FmCanvasIntent::SetPrismAmount(prism));
    }

    if FmCanvasLayout::rect_contains(layout.spectrum_rect, x, y) {
        let sr = layout.spectrum_rect;
        let inner_x = sr.origin.x + 4.0;
        let inner_w = (sr.size.x - 8.0).max(1.0);
        let inner_bottom = sr.origin.y + sr.size.y - 4.0;
        let inner_h = (sr.size.y - 10.0).max(1.0);
        let norm_x = ((x - inner_x) / inner_w).clamp(0.0, 0.999_999);
        let bin = (norm_x * (FM_CANVAS_HARMONIC_COUNT as f32)).floor() as usize;
        let index = bin.min(FM_CANVAS_HARMONIC_COUNT - 1) as u8;
        let amplitude = ((inner_bottom - y) / inner_h).clamp(0.0, 1.0);
        return Some(FmCanvasIntent::PaintHarmonicBin { index, amplitude });
    }

    None
}
