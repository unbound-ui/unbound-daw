use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::audition_deck_ui::copy::{
    COPY_EMPTY_WAVEFORM_HINT, COPY_LABEL_DRAG_ACTIVE, COPY_LABEL_DRAG_DEFAULT_TARGET,
    COPY_LABEL_LOOP_END_HANDLE, COPY_LABEL_LOOP_START_HANDLE, COPY_LABEL_WAITING_BAR,
};
use crate::views::audition_deck_ui::state::AuditionDeckState;
use crate::views::audition_deck_ui::theme_bridge::AuditionDeckThemeBridge;
use crate::views::audition_deck_ui::types::{
    AuditionDeckHitRegions, AuditionWaveformHit, LoopHandleKind, LoopSliceRange,
    MAX_BEAT_GRID_LINES, MAX_TRANSIENT_MARKERS, MAX_WAVEFORM_BAR_BINS, sanitize_unit,
};

const HANDLE_HIT_WIDTH_PX: f32 = 14.0;
const TRANSIENT_HIT_TOLERANCE_PX: f32 = 6.0;

#[must_use]
pub fn decimate_waveform_peaks(peaks: &[(f32, f32)], max_bins: usize) -> Vec<(f32, f32)> {
    if peaks.is_empty() || max_bins == 0 {
        return Vec::new();
    }
    let target_bins = peaks.len().min(max_bins);
    let mut out = Vec::with_capacity(target_bins);
    let total = peaks.len();
    for bin in 0..target_bins {
        let start = bin * total / target_bins;
        let end = (((bin + 1) * total) / target_bins)
            .max(start + 1)
            .min(total);
        let mut min_v = 0.0_f32;
        let mut max_v = 0.0_f32;
        let mut any = false;
        for &(lo_raw, hi_raw) in &peaks[start..end] {
            let lo = if lo_raw.is_finite() {
                lo_raw.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let hi = if hi_raw.is_finite() {
                hi_raw.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let (a, b) = if lo <= hi { (lo, hi) } else { (hi, lo) };
            if !any {
                min_v = a;
                max_v = b;
                any = true;
            } else {
                min_v = min_v.min(a);
                max_v = max_v.max(b);
            }
        }
        out.push((min_v, max_v));
    }
    out
}

#[must_use]
pub fn decimate_normalized_positions(positions: &[f32], max_count: usize) -> Vec<f32> {
    if positions.is_empty() || max_count == 0 {
        return Vec::new();
    }
    let mut valid = Vec::with_capacity(positions.len().min(max_count));
    if positions.len() <= max_count {
        for &p in positions {
            if p.is_finite() {
                valid.push(p.clamp(0.0, 1.0));
            }
        }
        return valid;
    }
    let total = positions.len();
    for i in 0..max_count {
        let idx = i * total / max_count;
        if let Some(&p) = positions.get(idx)
            && p.is_finite()
        {
            valid.push(p.clamp(0.0, 1.0));
        }
    }
    valid
}

#[must_use]
pub fn compute_waveform_hit_regions(
    waveform_rect: Rect,
    loop_range: LoopSliceRange,
    volume_track_rect: Rect,
) -> AuditionDeckHitRegions {
    let start_x = waveform_rect.origin.x + loop_range.start_norm * waveform_rect.size.x;
    let end_x = waveform_rect.origin.x + loop_range.end_norm * waveform_rect.size.x;
    let half_w = HANDLE_HIT_WIDTH_PX * 0.5;
    let start_handle_rect = Rect::new(
        (start_x - half_w).max(waveform_rect.origin.x),
        waveform_rect.origin.y,
        HANDLE_HIT_WIDTH_PX,
        waveform_rect.size.y,
    );
    let end_handle_rect = Rect::new(
        (end_x - half_w).min(waveform_rect.origin.x + waveform_rect.size.x - HANDLE_HIT_WIDTH_PX),
        waveform_rect.origin.y,
        HANDLE_HIT_WIDTH_PX,
        waveform_rect.size.y,
    );
    AuditionDeckHitRegions {
        waveform_rect,
        start_handle_rect,
        end_handle_rect,
        volume_track_rect,
    }
}

#[must_use]
pub fn rect_contains_point(rect: Rect, pos: Vec2) -> bool {
    pos.x >= rect.origin.x
        && pos.x <= rect.origin.x + rect.size.x
        && pos.y >= rect.origin.y
        && pos.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_waveform_canvas(
    pos: Vec2,
    regions: &AuditionDeckHitRegions,
    transients: &[f32],
) -> AuditionWaveformHit {
    if rect_contains_point(regions.volume_track_rect, pos) && regions.volume_track_rect.size.x > 0.0
    {
        let norm = sanitize_unit(
            (pos.x - regions.volume_track_rect.origin.x) / regions.volume_track_rect.size.x,
        );
        return AuditionWaveformHit::VolumeFader(norm);
    }
    if rect_contains_point(regions.start_handle_rect, pos) {
        return AuditionWaveformHit::LoopHandle(LoopHandleKind::Start);
    }
    if rect_contains_point(regions.end_handle_rect, pos) {
        return AuditionWaveformHit::LoopHandle(LoopHandleKind::End);
    }
    if rect_contains_point(regions.waveform_rect, pos) && regions.waveform_rect.size.x > 0.0 {
        let mut best_transient: Option<(usize, f32)> = None;
        for (idx, &t_norm) in transients.iter().take(MAX_TRANSIENT_MARKERS).enumerate() {
            let tx = regions.waveform_rect.origin.x
                + sanitize_unit(t_norm) * regions.waveform_rect.size.x;
            let dist = (pos.x - tx).abs();
            if dist <= TRANSIENT_HIT_TOLERANCE_PX
                && best_transient.is_none_or(|(_, best_d)| dist < best_d)
            {
                best_transient = Some((idx, dist));
            }
        }
        if let Some((idx, _)) = best_transient {
            return AuditionWaveformHit::Transient(idx);
        }
        let norm =
            sanitize_unit((pos.x - regions.waveform_rect.origin.x) / regions.waveform_rect.size.x);
        return AuditionWaveformHit::WaveformSeek(norm);
    }
    AuditionWaveformHit::None
}

pub fn append_waveform_canvas_commands(
    state: &AuditionDeckState,
    wave_rect: Rect,
    bridge: &AuditionDeckThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: wave_rect,
        radii: [6.0; 4],
        fill: AuditionDeckThemeBridge::draw(bridge.waveform_bg),
        stroke: AuditionDeckThemeBridge::draw(bridge.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let inner_x = wave_rect.origin.x + 4.0;
    let inner_y = wave_rect.origin.y + 4.0;
    let inner_w = (wave_rect.size.x - 8.0).max(24.0);
    let inner_h = (wave_rect.size.y - 8.0).max(24.0);
    let mid_y = inner_y + inner_h * 0.5;

    let loop_range = LoopSliceRange::new(state.loop_range.start_norm, state.loop_range.end_norm);
    let loop_x0 = inner_x + loop_range.start_norm * inner_w;
    let loop_x1 = inner_x + loop_range.end_norm * inner_w;

    if state.loop_enabled {
        if loop_x0 > inner_x + 1.0 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(inner_x, inner_y, loop_x0 - inner_x, inner_h),
                fill: AuditionDeckThemeBridge::draw(bridge.loop_outside_shade),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        if loop_x1 < inner_x + inner_w - 1.0 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(loop_x1, inner_y, inner_x + inner_w - loop_x1, inner_h),
                fill: AuditionDeckThemeBridge::draw(bridge.loop_outside_shade),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(loop_x0, inner_y, (loop_x1 - loop_x0).max(2.0), inner_h),
            fill: AuditionDeckThemeBridge::draw(bridge.loop_region_fill),
            stroke: AuditionDeckThemeBridge::draw(bridge.loop_region_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    let beats = decimate_normalized_positions(&state.beat_positions_norm, MAX_BEAT_GRID_LINES);
    for (idx, beat_norm) in beats.iter().copied().enumerate() {
        let bx = inner_x + beat_norm * inner_w;
        let is_bar = idx % 4 == 0;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(bx, inner_y),
            end: Vec2::new(bx, inner_y + inner_h),
            color: AuditionDeckThemeBridge::draw(if is_bar {
                bridge.beat_grid_bar
            } else {
                bridge.beat_grid
            }),
            width: if is_bar { 1.25 } else { 1.0 },
            opacity: if is_bar { 0.85 } else { 0.50 },
        });
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(inner_x, mid_y),
        end: Vec2::new(inner_x + inner_w, mid_y),
        color: AuditionDeckThemeBridge::draw(bridge.waveform_centerline),
        width: 1.0,
        opacity: 0.70,
    });

    let max_bins = ((inner_w / 3.0).floor() as usize).clamp(16, MAX_WAVEFORM_BAR_BINS);
    let bins = decimate_waveform_peaks(&state.waveform_peaks, max_bins);
    if bins.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x + 12.0, mid_y - 10.0, inner_w - 24.0, 20.0),
            COPY_EMPTY_WAVEFORM_HINT,
            12.0,
            AuditionDeckThemeBridge::draw(bridge.text_secondary),
        ));
    } else {
        let bin_count = bins.len();
        let step_w = inner_w / (bin_count as f32);
        let bar_w = (step_w - 1.0).max(1.0);
        let half_amp = (inner_h * 0.44).max(8.0);
        let mut upper_pts = Vec::with_capacity(bin_count);
        let mut lower_pts = Vec::with_capacity(bin_count);

        for (i, &(lo, hi)) in bins.iter().enumerate() {
            let x = inner_x + (i as f32) * step_w;
            let cx = x + step_w * 0.5;
            let y_top = mid_y - hi.abs() * half_amp;
            let y_bot = mid_y + lo.abs() * half_amp;
            let bar_h = (y_bot - y_top).max(2.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x, y_top, bar_w, bar_h),
                fill: AuditionDeckThemeBridge::draw(bridge.waveform_fill),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            upper_pts.push(Vec2::new(cx, y_top));
            lower_pts.push(Vec2::new(cx, y_bot));
        }

        if upper_pts.len() >= 2 {
            cmds.push(Draw2dCommand::Polyline {
                points: upper_pts,
                color: AuditionDeckThemeBridge::draw(bridge.waveform_peak),
                width: 1.25,
                closed: false,
                opacity: 0.95,
            });
            cmds.push(Draw2dCommand::Polyline {
                points: lower_pts,
                color: AuditionDeckThemeBridge::draw(bridge.waveform_peak),
                width: 1.25,
                closed: false,
                opacity: 0.95,
            });
        }
    }

    let transients =
        decimate_normalized_positions(&state.transient_positions_norm, MAX_TRANSIENT_MARKERS);
    for (idx, t_norm) in transients.iter().copied().enumerate() {
        let tx = inner_x + t_norm * inner_w;
        let is_selected = state.selected_transient_index == Some(idx);
        let marker_color = if is_selected {
            bridge.transient_selected
        } else {
            bridge.transient_marker
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(tx, inner_y + 2.0),
            end: Vec2::new(tx, inner_y + inner_h - 2.0),
            color: AuditionDeckThemeBridge::draw(marker_color),
            width: if is_selected { 2.0 } else { 1.0 },
            opacity: if is_selected { 0.95 } else { 0.72 },
        });
        if is_selected {
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(tx, inner_y + 6.0),
                radius: 3.5,
                fill: AuditionDeckThemeBridge::draw(marker_color),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    if state.loop_enabled {
        let handle_specs = [
            (
                LoopHandleKind::Start,
                loop_x0,
                COPY_LABEL_LOOP_START_HANDLE,
                true,
            ),
            (
                LoopHandleKind::End,
                loop_x1,
                COPY_LABEL_LOOP_END_HANDLE,
                false,
            ),
        ];
        for (kind, hx, label, align_right) in handle_specs {
            let active = state.active_drag_handle == Some(kind);
            let h_color = if active {
                bridge.loop_handle_active
            } else {
                bridge.loop_handle_fill
            };
            let tab_w = 10.0_f32;
            let tab_x = if align_right {
                hx.min(inner_x + inner_w - tab_w)
            } else {
                (hx - tab_w).max(inner_x)
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(tab_x, inner_y, tab_w, 18.0),
                radii: [3.0; 4],
                fill: AuditionDeckThemeBridge::draw(h_color),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(hx, inner_y),
                end: Vec2::new(hx, inner_y + inner_h),
                color: AuditionDeckThemeBridge::draw(h_color),
                width: if active { 2.5 } else { 1.75 },
                opacity: 1.0,
            });
            let label_x = if align_right {
                tab_x + tab_w + 3.0
            } else {
                (tab_x - 28.0).max(inner_x + 2.0)
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(label_x, inner_y + 2.0, 28.0, 14.0),
                label,
                9.5,
                AuditionDeckThemeBridge::draw(bridge.text_secondary),
            ));
        }
    }

    let playhead_x = inner_x + sanitize_unit(state.playhead_norm) * inner_w;
    let head_color = if state.waiting_for_bar {
        bridge.waiting_pulse
    } else {
        bridge.playhead
    };
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(playhead_x, inner_y),
        end: Vec2::new(playhead_x, inner_y + inner_h),
        color: AuditionDeckThemeBridge::draw(head_color),
        width: 2.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(playhead_x, inner_y + 5.0),
        radius: 4.0,
        fill: AuditionDeckThemeBridge::draw(head_color),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    if state.waiting_for_bar {
        let pulse_alpha = 0.55 + 0.45 * sanitize_unit(state.bar_pulse_phase);
        let badge_w = 136.0_f32.min(inner_w - 16.0);
        let badge_rect = Rect::new(
            inner_x + inner_w - badge_w - 6.0,
            inner_y + 6.0,
            badge_w,
            20.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [4.0; 4],
            fill: AuditionDeckThemeBridge::draw(bridge.waiting_pulse),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: pulse_alpha,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                badge_rect.origin.x + 6.0,
                badge_rect.origin.y + 3.0,
                badge_w - 12.0,
                14.0,
            ),
            COPY_LABEL_WAITING_BAR,
            10.0,
            AuditionDeckThemeBridge::draw(bridge.text_on_accent),
        ));
    }

    if state.drag_to_track_active {
        let banner_h = 24.0_f32;
        let banner_rect = Rect::new(
            inner_x + 8.0,
            inner_y + inner_h - banner_h - 6.0,
            (inner_w - 16.0).max(160.0),
            banner_h,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: banner_rect,
            radii: [5.0; 4],
            fill: AuditionDeckThemeBridge::draw(bridge.drag_overlay_bg),
            stroke: AuditionDeckThemeBridge::draw(bridge.drag_overlay_border),
            stroke_width: 1.25,
            opacity: 1.0,
        });
        let hint_text = state
            .drag_target_hint
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(COPY_LABEL_DRAG_DEFAULT_TARGET);
        let combined = format!("{COPY_LABEL_DRAG_ACTIVE} · {hint_text}");
        cmds.push(Draw2dCommand::text(
            Rect::new(
                banner_rect.origin.x + 8.0,
                banner_rect.origin.y + 5.0,
                banner_rect.size.x - 16.0,
                14.0,
            ),
            &combined,
            10.5,
            AuditionDeckThemeBridge::draw(bridge.text_primary),
        ));
    }
}
