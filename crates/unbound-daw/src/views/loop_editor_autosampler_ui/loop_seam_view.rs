use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::loop_editor_autosampler_ui::copy::{
    COPY_LABEL_LOOP_END, COPY_LABEL_LOOP_START, COPY_LEGEND_BLENDED, COPY_LEGEND_POST_SEAM,
    COPY_LEGEND_PRE_SEAM, COPY_SECTION_OVERVIEW, COPY_SECTION_SEAM_ZOOM, format_crossfade_ms,
    format_fine_tune_cents, format_loop_bounds_pct, format_seam_correlation,
    format_seam_discontinuity,
};
use crate::views::loop_editor_autosampler_ui::state::{
    LoopSeamEditorVm, OVERVIEW_MAX_BINS, SEAM_WAVE_POINTS, sanitize_signed_unit, sanitize_unit,
};
use crate::views::loop_editor_autosampler_ui::theme_bridge::LoopEditorThemeBridge;

#[must_use]
pub fn decimate_overview_peaks(peaks: &[f32], max_bins: usize) -> Vec<f32> {
    if peaks.is_empty() || max_bins == 0 {
        return Vec::new();
    }
    let bins = peaks.len().min(max_bins);
    let mut out = Vec::with_capacity(bins);
    let total = peaks.len();
    for b in 0..bins {
        let start = b * total / bins;
        let end = (((b + 1) * total) / bins).max(start + 1).min(total);
        let mut peak = 0.0_f32;
        for &v in &peaks[start..end] {
            peak = peak.max(sanitize_unit(v.abs()));
        }
        out.push(peak);
    }
    out
}

pub fn append_loop_seam_view_commands(
    vm: &LoopSeamEditorVm,
    section_rect: Rect,
    overview_rect: Rect,
    zoom_rect: Rect,
    bridge: &LoopEditorThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let before = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: section_rect,
        radii: [6.0; 4],
        fill: LoopEditorThemeBridge::draw(bridge.card_bg),
        stroke: LoopEditorThemeBridge::draw(bridge.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    append_overview_panel(vm, overview_rect, bridge, cmds);
    append_seam_zoom_panel(vm, zoom_rect, bridge, cmds);

    cmds.len().saturating_sub(before)
}

fn append_overview_panel(
    vm: &LoopSeamEditorVm,
    rect: Rect,
    bridge: &LoopEditorThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let header_h = 24.0_f32;
    let footer_h = 22.0_f32;
    let pad = 8.0_f32;

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x, rect.origin.y + 2.0, rect.size.x * 0.52, 16.0),
        COPY_SECTION_OVERVIEW,
        12.0,
        LoopEditorThemeBridge::draw(bridge.text_primary),
    ));

    let pitch_text = format_fine_tune_cents(&vm.detected_pitch_label_zh, vm.fine_tune_cents);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x * 0.52,
            rect.origin.y + 3.0,
            rect.size.x * 0.48,
            15.0,
        ),
        &pitch_text,
        10.5,
        LoopEditorThemeBridge::draw(bridge.text_secondary),
    ));

    let wave_rect = Rect::new(
        rect.origin.x,
        rect.origin.y + header_h,
        rect.size.x,
        (rect.size.y - header_h - footer_h - 4.0).max(48.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: wave_rect,
        radii: [5.0; 4],
        fill: LoopEditorThemeBridge::draw(bridge.wave_bg),
        stroke: LoopEditorThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let inner_x = wave_rect.origin.x + pad;
    let inner_y = wave_rect.origin.y + 6.0;
    let inner_w = (wave_rect.size.x - pad * 2.0).max(16.0);
    let inner_h = (wave_rect.size.y - 12.0).max(20.0);
    let mid_y = inner_y + inner_h * 0.5;

    let (loop_s, loop_e) = vm.sanitized_loop_bounds();
    let loop_x0 = inner_x + loop_s * inner_w;
    let loop_x1 = inner_x + loop_e * inner_w;

    if loop_x0 > inner_x + 1.0 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(inner_x, inner_y, loop_x0 - inner_x, inner_h),
            fill: LoopEditorThemeBridge::draw(bridge.loop_outside_shade),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    if loop_x1 < inner_x + inner_w - 1.0 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(loop_x1, inner_y, inner_x + inner_w - loop_x1, inner_h),
            fill: LoopEditorThemeBridge::draw(bridge.loop_outside_shade),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(loop_x0, inner_y, (loop_x1 - loop_x0).max(2.0), inner_h),
        fill: LoopEditorThemeBridge::draw(bridge.loop_region_fill),
        stroke: LoopEditorThemeBridge::draw(bridge.loop_region_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let xf_ratio = (vm.crossfade_ms.clamp(0.0, 250.0) / 250.0) * 0.28;
    let xf_w = ((loop_x1 - loop_x0) * xf_ratio).clamp(4.0, (loop_x1 - loop_x0) * 0.45);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new((loop_x1 - xf_w).max(loop_x0), inner_y, xf_w, inner_h),
        fill: LoopEditorThemeBridge::draw(bridge.crossfade_band_fill),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(inner_x, mid_y),
        end: Vec2::new(inner_x + inner_w, mid_y),
        color: LoopEditorThemeBridge::draw(bridge.wave_zero_line),
        width: 1.0,
        opacity: 0.75,
    });

    let bins = decimate_overview_peaks(&vm.overview_peaks, OVERVIEW_MAX_BINS);
    if !bins.is_empty() {
        let step_w = inner_w / bins.len() as f32;
        let bar_w = (step_w * 0.72).clamp(1.5, 6.0);
        for (idx, &amp) in bins.iter().enumerate() {
            let half_h = (amp * inner_h * 0.44).max(2.0);
            let x = inner_x + idx as f32 * step_w + (step_w - bar_w) * 0.5;
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x, mid_y - half_h, bar_w, half_h * 2.0),
                fill: LoopEditorThemeBridge::draw(bridge.overview_bar_fill),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    for (hx, label) in [
        (loop_x0, COPY_LABEL_LOOP_START),
        (loop_x1, COPY_LABEL_LOOP_END),
    ] {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(hx, inner_y),
            end: Vec2::new(hx, inner_y + inner_h),
            color: LoopEditorThemeBridge::draw(bridge.loop_region_border),
            width: 2.0,
            opacity: 1.0,
        });
        let pill_x = (hx - 18.0).clamp(inner_x, inner_x + inner_w - 36.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(pill_x, inner_y + 2.0, 36.0, 15.0),
            radii: [3.0; 4],
            fill: LoopEditorThemeBridge::draw(bridge.control_active_bg),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(pill_x + 4.0, inner_y + 3.0, 28.0, 13.0),
            label,
            9.5,
            LoopEditorThemeBridge::draw(bridge.text_on_accent),
        ));
    }

    let footer_y = wave_rect.origin.y + wave_rect.size.y + 4.0;
    let bounds_txt = format_loop_bounds_pct(loop_s, loop_e);
    let xf_txt = format_crossfade_ms(vm.crossfade_ms);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x, footer_y, rect.size.x * 0.52, 16.0),
        &bounds_txt,
        10.5,
        LoopEditorThemeBridge::draw(bridge.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x * 0.52,
            footer_y,
            rect.size.x * 0.48,
            16.0,
        ),
        &xf_txt,
        10.5,
        LoopEditorThemeBridge::draw(bridge.text_secondary),
    ));
}

fn append_seam_zoom_panel(
    vm: &LoopSeamEditorVm,
    rect: Rect,
    bridge: &LoopEditorThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let header_h = 24.0_f32;
    let footer_h = 22.0_f32;
    let pad = 10.0_f32;

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x, rect.origin.y + 2.0, rect.size.x * 0.50, 16.0),
        COPY_SECTION_SEAM_ZOOM,
        12.0,
        LoopEditorThemeBridge::draw(bridge.text_primary),
    ));

    let corr_text = format_seam_correlation(vm.seam_correlation);
    let delta_text = format_seam_discontinuity(vm.seam_discontinuity());
    let badge_w = 104.0_f32;
    let badge_y = rect.origin.y + 1.0;
    let badge2_x = rect.origin.x + rect.size.x - badge_w;
    let badge1_x = (badge2_x - badge_w - 6.0).max(rect.origin.x + rect.size.x * 0.50);

    for (bx, txt, accent) in [
        (badge1_x, corr_text.as_str(), bridge.status_ok),
        (badge2_x, delta_text.as_str(), bridge.accent_primary),
    ] {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, badge_y, badge_w, 19.0),
            radii: [4.0; 4],
            fill: LoopEditorThemeBridge::draw(bridge.control_bg),
            stroke: LoopEditorThemeBridge::draw(accent),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(bx + 6.0, badge_y + 3.0, badge_w - 12.0, 14.0),
            txt,
            10.0,
            LoopEditorThemeBridge::draw(bridge.text_primary),
        ));
    }

    let plot_rect = Rect::new(
        rect.origin.x,
        rect.origin.y + header_h,
        rect.size.x,
        (rect.size.y - header_h - footer_h - 4.0).max(48.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot_rect,
        radii: [5.0; 4],
        fill: LoopEditorThemeBridge::draw(bridge.wave_bg),
        stroke: LoopEditorThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let inner_x = plot_rect.origin.x + pad;
    let inner_y = plot_rect.origin.y + 8.0;
    let inner_w = (plot_rect.size.x - pad * 2.0).max(24.0);
    let inner_h = (plot_rect.size.y - 16.0).max(24.0);
    let mid_y = inner_y + inner_h * 0.5;
    let center_x = inner_x + inner_w * 0.5;

    let xf_half_w = (inner_w * 0.18).max(12.0);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(center_x - xf_half_w, inner_y, xf_half_w * 2.0, inner_h),
        fill: LoopEditorThemeBridge::draw(bridge.crossfade_band_fill),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    for frac in [0.25_f32, 0.75_f32] {
        let gy = inner_y + inner_h * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(inner_x, gy),
            end: Vec2::new(inner_x + inner_w, gy),
            color: LoopEditorThemeBridge::draw(bridge.wave_grid),
            width: 1.0,
            opacity: 0.60,
        });
    }
    for frac in [0.25_f32, 0.75_f32] {
        let gx = inner_x + inner_w * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, inner_y),
            end: Vec2::new(gx, inner_y + inner_h),
            color: LoopEditorThemeBridge::draw(bridge.wave_grid),
            width: 1.0,
            opacity: 0.60,
        });
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(inner_x, mid_y),
        end: Vec2::new(inner_x + inner_w, mid_y),
        color: LoopEditorThemeBridge::draw(bridge.wave_zero_line),
        width: 1.0,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center_x, inner_y),
        end: Vec2::new(center_x, inner_y + inner_h),
        color: LoopEditorThemeBridge::draw(bridge.seam_center_line),
        width: 1.5,
        opacity: 0.95,
    });

    append_waveform_polyline(
        &vm.pre_seam_wave,
        WavePolylineGeometry {
            inner_x,
            inner_w,
            mid_y,
            amp_px: inner_h * 0.42,
        },
        WavePolylineStyle {
            color: bridge.seam_pre_curve,
            stroke_width: 1.5,
            opacity: 0.78,
        },
        cmds,
    );
    append_waveform_polyline(
        &vm.post_seam_wave,
        WavePolylineGeometry {
            inner_x,
            inner_w,
            mid_y,
            amp_px: inner_h * 0.42,
        },
        WavePolylineStyle {
            color: bridge.seam_post_curve,
            stroke_width: 1.5,
            opacity: 0.78,
        },
        cmds,
    );
    append_waveform_polyline(
        &vm.blended_seam_wave,
        WavePolylineGeometry {
            inner_x,
            inner_w,
            mid_y,
            amp_px: inner_h * 0.42,
        },
        WavePolylineStyle {
            color: bridge.seam_blended_curve,
            stroke_width: 2.2,
            opacity: 1.0,
        },
        cmds,
    );

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(center_x, mid_y),
        radius: 4.0,
        fill: LoopEditorThemeBridge::draw(bridge.seam_blended_curve),
        stroke: LoopEditorThemeBridge::draw(bridge.wave_bg),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let legend_y = plot_rect.origin.y + plot_rect.size.y + 4.0;
    let legend_items = [
        (COPY_LEGEND_PRE_SEAM, bridge.seam_pre_curve),
        (COPY_LEGEND_POST_SEAM, bridge.seam_post_curve),
        (COPY_LEGEND_BLENDED, bridge.seam_blended_curve),
    ];
    let item_w = (rect.size.x / 3.0).max(80.0);
    for (idx, (label, color)) in legend_items.iter().enumerate() {
        let lx = rect.origin.x + idx as f32 * item_w;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(lx + 6.0, legend_y + 7.5),
            radius: 4.0,
            fill: LoopEditorThemeBridge::draw(*color),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 15.0, legend_y + 1.0, item_w - 18.0, 15.0),
            *label,
            10.5,
            LoopEditorThemeBridge::draw(bridge.text_secondary),
        ));
    }
}

struct WavePolylineGeometry {
    inner_x: f32,
    inner_w: f32,
    mid_y: f32,
    amp_px: f32,
}

struct WavePolylineStyle {
    color: crate::views::studio_theme::palette::Rgba8,
    stroke_width: f32,
    opacity: f32,
}

fn append_waveform_polyline(
    wave: &[f32; SEAM_WAVE_POINTS],
    geom: WavePolylineGeometry,
    style: WavePolylineStyle,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let denom = (SEAM_WAVE_POINTS.saturating_sub(1)).max(1) as f32;
    for idx in 0..SEAM_WAVE_POINTS.saturating_sub(1) {
        let x0 = geom.inner_x + (idx as f32 / denom) * geom.inner_w;
        let x1 = geom.inner_x + ((idx + 1) as f32 / denom) * geom.inner_w;
        let y0 = geom.mid_y - sanitize_signed_unit(wave[idx]) * geom.amp_px;
        let y1 = geom.mid_y - sanitize_signed_unit(wave[idx + 1]) * geom.amp_px;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, y0),
            end: Vec2::new(x1, y1),
            color: LoopEditorThemeBridge::draw(style.color),
            width: style.stroke_width,
            opacity: style.opacity,
        });
    }
}
