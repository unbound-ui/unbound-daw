use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::vocal_align_ui::model::{
    TransientAnchor, VocalAlignCompareMode, VocalAlignDubStripVm, WarpCurvePoint,
};
use crate::views::vocal_align_ui::palette::VocalAlignPalette;
use crate::views::vocal_align_ui::state::VocalAlignUiState;

#[derive(Clone, Copy)]
struct PeakSeriesStyle {
    color: Rgba8,
    opacity: f32,
    stroke_width: f32,
    max_bars: usize,
    primitive_budget_limit: usize,
}

#[derive(Clone, Copy)]
pub struct DubWaveformOverlayParams {
    pub compare_mode: VocalAlignCompareMode,
    pub show_raw_overlay: bool,
    pub max_primary_bars: usize,
    pub max_overlay_bars: usize,
    pub primitive_budget_limit: usize,
}

#[derive(Clone, Copy)]
pub struct WarpCurveRenderParams {
    pub show_stretch: bool,
    pub show_pitch: bool,
    pub max_segments_per_curve: usize,
    pub primitive_budget_limit: usize,
}

fn push_peak_series(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    peaks: &[(f32, f32)],
    style: PeakSeriesStyle,
) -> usize {
    if peaks.is_empty()
        || style.max_bars == 0
        || rect.size.x <= 1.0
        || rect.size.y <= 1.0
        || cmds.len() >= style.primitive_budget_limit
    {
        return 0;
    }

    let available = style.primitive_budget_limit.saturating_sub(cmds.len());
    let bars = peaks.len().min(style.max_bars).min(available);
    if bars == 0 {
        return 0;
    }

    let mid_y = rect.origin.y + rect.size.y * 0.5;
    let half_h = rect.size.y * 0.45;
    let step_x = rect.size.x / bars as f32;
    let draw_color = VocalAlignPalette::draw2d(style.color);
    let mut emitted = 0_usize;

    for i in 0..bars {
        let start_idx = i * peaks.len() / bars;
        let end_idx = ((i + 1) * peaks.len() / bars).max(start_idx + 1);
        let mut min_v = 0.0_f32;
        let mut max_v = 0.0_f32;
        for &(lo, hi) in &peaks[start_idx..end_idx.min(peaks.len())] {
            let safe_lo = if lo.is_finite() {
                lo.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let safe_hi = if hi.is_finite() {
                hi.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            if safe_lo < min_v {
                min_v = safe_lo;
            }
            if safe_hi > max_v {
                max_v = safe_hi;
            }
        }
        let x = rect.origin.x + step_x * (i as f32 + 0.5);
        let y_top = mid_y - max_v * half_h;
        let y_bot = mid_y - min_v * half_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, y_top),
            end: Vec2::new(x, y_bot.max(y_top + 1.0)),
            color: draw_color,
            width: style.stroke_width,
            opacity: style.opacity,
        });
        emitted += 1;
    }

    emitted
}

pub fn push_guide_waveform(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    peaks: &[(f32, f32)],
    palette: &VocalAlignPalette,
    max_bars: usize,
    primitive_budget_limit: usize,
) -> usize {
    let mut emitted = 0_usize;
    if cmds.len() < primitive_budget_limit {
        let mid_y = rect.origin.y + rect.size.y * 0.5;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(rect.origin.x, mid_y),
            end: Vec2::new(rect.origin.x + rect.size.x, mid_y),
            color: VocalAlignPalette::draw2d(palette.grid_line),
            width: 0.7,
            opacity: 0.45,
        });
        emitted += 1;
    }
    emitted += push_peak_series(
        cmds,
        rect,
        peaks,
        PeakSeriesStyle {
            color: palette.guide_waveform_fill,
            opacity: 0.92,
            stroke_width: 1.6,
            max_bars,
            primitive_budget_limit,
        },
    );
    emitted
}

pub fn push_dub_waveform_overlay(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    strip: &VocalAlignDubStripVm,
    palette: &VocalAlignPalette,
    params: DubWaveformOverlayParams,
) -> usize {
    let mut emitted = 0_usize;
    if cmds.len() < params.primitive_budget_limit {
        let mid_y = rect.origin.y + rect.size.y * 0.5;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(rect.origin.x, mid_y),
            end: Vec2::new(rect.origin.x + rect.size.x, mid_y),
            color: VocalAlignPalette::draw2d(palette.grid_line),
            width: 0.6,
            opacity: 0.4,
        });
        emitted += 1;
    }

    match params.compare_mode {
        VocalAlignCompareMode::Aligned => {
            if params.show_raw_overlay {
                emitted += push_peak_series(
                    cmds,
                    rect,
                    &strip.raw_peaks,
                    PeakSeriesStyle {
                        color: palette.dub_raw_overlay,
                        opacity: 0.38,
                        stroke_width: 1.2,
                        max_bars: params.max_overlay_bars,
                        primitive_budget_limit: params.primitive_budget_limit,
                    },
                );
            }
            emitted += push_peak_series(
                cmds,
                rect,
                &strip.aligned_peaks,
                PeakSeriesStyle {
                    color: palette.dub_aligned_fill,
                    opacity: 0.92,
                    stroke_width: 1.6,
                    max_bars: params.max_primary_bars,
                    primitive_budget_limit: params.primitive_budget_limit,
                },
            );
        }
        VocalAlignCompareMode::Original => {
            emitted += push_peak_series(
                cmds,
                rect,
                &strip.raw_peaks,
                PeakSeriesStyle {
                    color: palette.dub_raw_overlay,
                    opacity: 0.92,
                    stroke_width: 1.6,
                    max_bars: params.max_primary_bars,
                    primitive_budget_limit: params.primitive_budget_limit,
                },
            );
        }
    }

    emitted
}

pub fn push_warp_and_pitch_curves(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    points: &[WarpCurvePoint],
    palette: &VocalAlignPalette,
    params: WarpCurveRenderParams,
) -> usize {
    if points.len() < 2
        || (!params.show_stretch && !params.show_pitch)
        || params.max_segments_per_curve == 0
    {
        return 0;
    }

    let step = ((points.len() - 1) / params.max_segments_per_curve).max(1);
    let mid_y = rect.origin.y + rect.size.y * 0.5;
    let half_h = rect.size.y * 0.42;
    let mut emitted = 0_usize;

    let mut idx = 0_usize;
    while idx + step < points.len() {
        let p0 = points[idx];
        let p1 = points[idx + step];
        let x0 = rect.origin.x + rect.size.x * p0.frame_ratio.clamp(0.0, 1.0);
        let x1 = rect.origin.x + rect.size.x * p1.frame_ratio.clamp(0.0, 1.0);

        if params.show_stretch && cmds.len() < params.primitive_budget_limit {
            let s0 = if p0.stretch_ratio.is_finite() {
                ((p0.stretch_ratio - 1.0) / 0.35).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let s1 = if p1.stretch_ratio.is_finite() {
                ((p1.stretch_ratio - 1.0) / 0.35).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, mid_y - s0 * half_h),
                end: Vec2::new(x1, mid_y - s1 * half_h),
                color: VocalAlignPalette::draw2d(palette.stretch_curve_line),
                width: 1.5,
                opacity: 0.85,
            });
            emitted += 1;
        }

        if params.show_pitch && cmds.len() < params.primitive_budget_limit {
            let c0 = if p0.pitch_shift_cents.is_finite() {
                (p0.pitch_shift_cents / 100.0).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let c1 = if p1.pitch_shift_cents.is_finite() {
                (p1.pitch_shift_cents / 100.0).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, mid_y - c0 * half_h),
                end: Vec2::new(x1, mid_y - c1 * half_h),
                color: VocalAlignPalette::draw2d(palette.pitch_curve_line),
                width: 1.4,
                opacity: 0.85,
            });
            emitted += 1;
        }

        idx += step;
    }

    emitted
}

pub fn push_transient_anchors(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &VocalAlignUiState,
    dub_track_index: usize,
    palette: &VocalAlignPalette,
    max_anchors: usize,
    primitive_budget_limit: usize,
) -> usize {
    let mut emitted = 0_usize;
    let mut rendered = 0_usize;

    for anchor in state
        .anchors
        .iter()
        .filter(|anchor| anchor.dub_track_index == dub_track_index)
    {
        if rendered >= max_anchors || cmds.len().saturating_add(3) > primitive_budget_limit {
            break;
        }
        let Some(dub_ratio) = state.frame_to_ratio(anchor.dub_frame) else {
            continue;
        };
        let color = anchor_color(anchor, state.selected_anchor_id, palette);
        let draw_color = VocalAlignPalette::draw2d(color);
        let ax = rect.origin.x + rect.size.x * dub_ratio;
        let mid_y = rect.origin.y + rect.size.y * 0.5;

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(ax, rect.origin.y),
            end: Vec2::new(ax, rect.origin.y + rect.size.y),
            color: draw_color,
            width: if state.selected_anchor_id == Some(anchor.id) {
                1.8
            } else {
                1.1
            },
            opacity: 0.9,
        });
        emitted += 1;

        if let Some(guide_ratio) = state.frame_to_ratio(anchor.guide_frame) {
            let gx = rect.origin.x + rect.size.x * guide_ratio;
            if (gx - ax).abs() > 0.5 {
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(gx, rect.origin.y + 3.0),
                    end: Vec2::new(ax, mid_y),
                    color: draw_color,
                    width: 1.0,
                    opacity: 0.65,
                });
                emitted += 1;
            }
        }

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(ax, mid_y),
            radius: if state.selected_anchor_id == Some(anchor.id) {
                5.0
            } else {
                3.8
            },
            fill: draw_color,
            stroke: VocalAlignPalette::draw2d(palette.canvas_bg),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        emitted += 1;
        rendered += 1;
    }

    emitted
}

#[must_use]
fn anchor_color(
    anchor: &TransientAnchor,
    selected_anchor_id: Option<u64>,
    palette: &VocalAlignPalette,
) -> Rgba8 {
    if anchor.locked {
        palette.anchor_locked
    } else if selected_anchor_id == Some(anchor.id) {
        palette.anchor_selected
    } else {
        palette.anchor_default
    }
}
