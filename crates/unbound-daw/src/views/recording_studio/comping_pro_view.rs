use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use super::copy::{
    COPY_COMP_ALT_A, COPY_COMP_ALT_B, COPY_COMP_ALT_C, COPY_COMPING_SECTION,
    COPY_CURVE_EQUAL_POWER, COPY_CURVE_LINEAR, COPY_CURVE_LOG, COPY_CURVE_SCURVE,
    COPY_SEAM_FADE_LABEL, COPY_TOGGLE_OFF, COPY_TOGGLE_ON, COPY_ZERO_CROSS_SNAP, format_seam_ms_zh,
};
use super::state::{
    CompAlternativeSlot, CompSeamCurveUi, RecordingStudioLayout, RecordingStudioState,
};
use super::theme_bridge::RecordingStudioColors;

pub const COMPING_PRO_MAX_PRIMITIVES: usize = 512;
pub const COMPING_PRO_MAX_WAVEFORM_BARS_PER_LANE: usize = 64;

#[must_use]
pub fn push_comping_pro_commands(
    state: &RecordingStudioState,
    layout: &RecordingStudioLayout,
    colors: &RecordingStudioColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let budget_end = start.saturating_add(COMPING_PRO_MAX_PRIMITIVES);
    let r = layout.comping_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: RecordingStudioColors::draw2d(colors.panel_bg),
        stroke: RecordingStudioColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 12.0, r.origin.y + 10.0, 160.0, 18.0),
        COPY_COMPING_SECTION,
        13.0,
        RecordingStudioColors::draw2d(colors.text_primary),
    ));

    let alts: [(CompAlternativeSlot, &str); 3] = [
        (CompAlternativeSlot::A, COPY_COMP_ALT_A),
        (CompAlternativeSlot::B, COPY_COMP_ALT_B),
        (CompAlternativeSlot::C, COPY_COMP_ALT_C),
    ];
    let mut ax = r.origin.x + 178.0;
    for (slot, label) in alts {
        let active = state.active_comp == slot;
        let w = 78.0_f32;
        if ax + w > r.origin.x + r.size.x - 12.0 {
            break;
        }
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(ax, r.origin.y + 7.0, w, 24.0),
            radii: [5.0; 4],
            fill: RecordingStudioColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.card_bg
            }),
            stroke: RecordingStudioColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(ax + 6.0, r.origin.y + 12.0, w - 12.0, 14.0),
            label,
            10.0,
            RecordingStudioColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_secondary
            }),
        ));
        ax += w + 6.0;
    }

    let curve_label = match state.seam_curve {
        CompSeamCurveUi::EqualPower => COPY_CURVE_EQUAL_POWER,
        CompSeamCurveUi::Linear => COPY_CURVE_LINEAR,
        CompSeamCurveUi::SCurve => COPY_CURVE_SCURVE,
        CompSeamCurveUi::Logarithmic => COPY_CURVE_LOG,
    };
    let status_line = format!(
        "{COPY_ZERO_CROSS_SNAP}：{} · {COPY_SEAM_FADE_LABEL}：{}（{curve_label}）",
        if state.zero_cross_snap {
            COPY_TOGGLE_ON
        } else {
            COPY_TOGGLE_OFF
        },
        format_seam_ms_zh(state.seam_duration_ms)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 12.0, r.origin.y + 36.0, r.size.x - 24.0, 16.0),
        status_line,
        11.0,
        RecordingStudioColors::draw2d(colors.text_secondary),
    ));

    let track_x = r.origin.x + 12.0;
    let track_y = r.origin.y + 58.0;
    let track_w = (r.size.x - 24.0).max(120.0);
    let track_h = (r.size.y - 70.0).max(80.0);

    let lane_count = state.comp_lanes.len().max(1);
    let lane_gap = 6.0_f32;
    let lane_h = ((track_h - lane_gap * (lane_count as f32 - 1.0)) / (lane_count as f32)).max(24.0);

    let region_reserve = state
        .comp_alternatives
        .get(&state.active_comp)
        .map_or(0, |regs| regs.len().saturating_mul(3))
        .min(COMPING_PRO_MAX_PRIMITIVES / 4);
    let lane_budget_end = budget_end.saturating_sub(region_reserve);

    for (idx, lane) in state.comp_lanes.iter().enumerate() {
        let ly = track_y + (idx as f32) * (lane_h + lane_gap);
        if ly + lane_h > r.origin.y + r.size.y - 4.0 {
            break;
        }
        if cmds.len().saturating_add(2) > lane_budget_end {
            break;
        }
        let accent = colors.lane_accents[idx % colors.lane_accents.len()];
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track_x, ly, track_w, lane_h),
            radii: [5.0; 4],
            fill: RecordingStudioColors::draw2d(colors.card_bg),
            stroke: RecordingStudioColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(track_x + 8.0, ly + 4.0, 108.0, 14.0),
            lane.label.clone(),
            10.0,
            RecordingStudioColors::draw2d(colors.text_primary),
        ));

        let wave_x = track_x + 116.0;
        let wave_w = (track_w - 124.0).max(40.0);
        let wave_right = (wave_x + wave_w).min(r.origin.x + r.size.x - 4.0);
        let mid_y = ly + lane_h * 0.54;
        let peaks = &lane.waveform_peaks;
        let remaining_for_wave = lane_budget_end.saturating_sub(cmds.len());
        let max_bars = remaining_for_wave.min(COMPING_PRO_MAX_WAVEFORM_BARS_PER_LANE);
        if !peaks.is_empty() && max_bars > 0 {
            let bar_count = peaks.len().min(max_bars);
            let step_w = wave_w / (bar_count as f32);
            let stride = peaks.len() as f32 / bar_count as f32;
            for bar_idx in 0..bar_count {
                let src_start =
                    (((bar_idx as f32) * stride) as usize).min(peaks.len().saturating_sub(1));
                let src_end = ((((bar_idx + 1) as f32) * stride) as usize)
                    .max(src_start.saturating_add(1))
                    .min(peaks.len());
                let mut peak = 0.0_f32;
                for &sample in &peaks[src_start..src_end] {
                    if sample.is_finite() && sample > peak {
                        peak = sample;
                    }
                }
                let bx = wave_x + (bar_idx as f32) * step_w + step_w * 0.5;
                if bx < wave_x || bx > wave_right {
                    continue;
                }
                let amp = peak.clamp(0.05, 1.0) * (lane_h * 0.36);
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(bx, mid_y - amp),
                    end: Vec2::new(bx, mid_y + amp),
                    color: RecordingStudioColors::draw2d(accent),
                    width: 2.0,
                    opacity: 1.0,
                });
            }
        }
    }

    if let Some(regions) = state.comp_alternatives.get(&state.active_comp) {
        let wave_x = track_x + 116.0;
        let wave_w = (track_w - 124.0).max(40.0);
        for (reg_idx, reg) in regions.iter().enumerate() {
            let rx = wave_x + reg.start_ratio.clamp(0.0, 1.0) * wave_w;
            let rw = ((reg.end_ratio - reg.start_ratio).clamp(0.0, 1.0) * wave_w).max(2.0);
            let ly = track_y + (reg.take_index as f32) * (lane_h + lane_gap);
            if ly + lane_h <= r.origin.y + r.size.y - 4.0 && cmds.len() < budget_end {
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(rx, ly + 2.0, rw, lane_h - 4.0),
                    radii: [4.0; 4],
                    fill: RecordingStudioColors::draw2d(colors.selection_fill),
                    stroke: RecordingStudioColors::draw2d(colors.selection_border),
                    stroke_width: 1.5,
                    opacity: 0.35,
                });
            }
            if reg_idx > 0 {
                if cmds.len() >= budget_end {
                    break;
                }
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(rx, track_y),
                    end: Vec2::new(rx, track_y + track_h),
                    color: RecordingStudioColors::draw2d(colors.playhead),
                    width: 1.5,
                    opacity: 1.0,
                });
                if cmds.len() >= budget_end {
                    break;
                }
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(rx, track_y + 6.0),
                    radius: 4.0,
                    fill: RecordingStudioColors::draw2d(colors.playhead),
                    stroke: RecordingStudioColors::draw2d(colors.border_strong),
                    stroke_width: 1.0,
                    opacity: 1.0,
                });
            }
        }
    }

    cmds.len() - start
}
