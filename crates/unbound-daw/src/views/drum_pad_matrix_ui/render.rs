use std::f32::consts::{FRAC_PI_2, TAU};

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_pad_matrix_ui::copy::{
    COPY_BADGE_MUTE_SHORT, COPY_BADGE_SOLO_SHORT, COPY_BTN_AUTO_SLICE, COPY_BTN_EXPORT_MIDI,
    COPY_BTN_MAP_16_PADS, COPY_PARAM_CHOKE, COPY_PARAM_DECAY, COPY_PARAM_PITCH,
    COPY_PARAM_ROUND_ROBIN, COPY_PARAM_TRANSIENT, COPY_SLICE_EMPTY_HINT, COPY_SLICE_PANEL_TITLE,
    COPY_VIEW_TITLE, format_bank_label, format_choke_badge, format_decay_ms, format_layer_count,
    format_pad_header, format_pitch_semitones, format_selected_pad_summary,
    format_slice_count_summary, format_slice_marker_index, format_transient_attack,
};
use crate::views::drum_pad_matrix_ui::state::{
    DRUM_PAD_MATRIX_MAX_PRIMITIVES, Draw2dCommandList, Draw2dRect, DrumPadMatrixLayoutMetrics,
    DrumPadMatrixViewState, DrumPadTileViewModel, DrumSlicePreviewViewModel, MAX_SLICE_MARKERS,
    PADS_PER_BANK,
};
use crate::views::drum_pad_matrix_ui::theme_bridge::DrumPadMatrixColors;
use crate::views::studio_theme::ssot::DawThemeId;

const MAX_WAVEFORM_BARS: usize = 96;
const LEVEL_RING_SEGMENTS: usize = 10;

pub fn render_drum_pad_matrix(
    state: &DrumPadMatrixViewState,
    pads: &[DrumPadTileViewModel; PADS_PER_BANK],
    slice_preview: &DrumSlicePreviewViewModel,
    theme_id: DawThemeId,
    viewport: Draw2dRect,
    out: &mut Draw2dCommandList,
) -> DrumPadMatrixLayoutMetrics {
    let start_len = out.len();
    let colors = DrumPadMatrixColors::for_theme(theme_id);
    let mut metrics =
        DrumPadMatrixLayoutMetrics::compute(viewport, pads, &slice_preview.slice_positions_norm);

    out.push(Draw2dCommand::RoundedRect {
        rect: metrics.root_rect,
        radii: [10.0; 4],
        fill: DrumPadMatrixColors::draw2d(colors.canvas_bg),
        stroke: DrumPadMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_header_and_bank_bar(state, &metrics, &colors, out);
    push_pad_matrix_grid(state, pads, &metrics, &colors, out);
    push_quick_param_strip(state, pads, &metrics, &colors, out);
    push_slice_waveform_panel(state, slice_preview, &metrics, &colors, out);

    let max_total = start_len.saturating_add(DRUM_PAD_MATRIX_MAX_PRIMITIVES);
    if out.len() > max_total {
        out.truncate(max_total);
    }
    metrics.primitive_count = out.len().saturating_sub(start_len);
    metrics
}

fn push_header_and_bank_bar(
    state: &DrumPadMatrixViewState,
    metrics: &DrumPadMatrixLayoutMetrics,
    colors: &DrumPadMatrixColors,
    out: &mut Draw2dCommandList,
) {
    let hdr = metrics.header_rect;
    out.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [8.0; 4],
        fill: DrumPadMatrixColors::draw2d(colors.panel_bg),
        stroke: DrumPadMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    out.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 12.0, hdr.origin.y + 6.0, 220.0, 16.0),
        COPY_VIEW_TITLE,
        13.5,
        DrumPadMatrixColors::draw2d(colors.text_primary),
    ));

    out.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 12.0, hdr.origin.y + 24.0, 240.0, 14.0),
        state.status_message.as_str(),
        10.0,
        DrumPadMatrixColors::draw2d(colors.text_secondary),
    ));

    let active_idx = state.active_bank.index() as usize;
    for (idx, rect) in metrics.bank_tab_rects.iter().enumerate() {
        let is_active = idx == active_idx;
        let fill = if is_active {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let stroke = if is_active {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let text_color = if is_active {
            colors.text_on_accent
        } else {
            colors.text_primary
        };

        out.push(Draw2dCommand::RoundedRect {
            rect: *rect,
            radii: [6.0; 4],
            fill: DrumPadMatrixColors::draw2d(fill),
            stroke: DrumPadMatrixColors::draw2d(stroke),
            stroke_width: if is_active { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        out.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 5.0,
                (rect.size.x - 16.0).max(20.0),
                16.0,
            ),
            format_bank_label(idx as u8),
            11.0,
            DrumPadMatrixColors::draw2d(text_color),
        ));
    }
}

fn push_pad_matrix_grid(
    state: &DrumPadMatrixViewState,
    pads: &[DrumPadTileViewModel; PADS_PER_BANK],
    metrics: &DrumPadMatrixLayoutMetrics,
    colors: &DrumPadMatrixColors,
    out: &mut Draw2dCommandList,
) {
    for (i, pad) in pads.iter().enumerate() {
        let rect = metrics.pad_rects[i];
        let swatch = colors.pad_swatch(pad.pad_index);
        let is_selected = state.selected_pad as usize == i;
        let is_hovered = state.hovered_pad == Some(i as u8);
        let vel = sanitize_unit(pad.velocity_norm);
        let peak = sanitize_unit(pad.meter_peak);

        let base_fill = if pad.muted {
            colors.panel_bg
        } else if pad.triggered {
            colors.selection_fill
        } else {
            colors.card_bg
        };

        let border_color = if is_selected {
            colors.focus_ring
        } else if pad.triggered {
            swatch.accent_bar
        } else if is_hovered {
            colors.border_strong
        } else {
            colors.control_border
        };

        let border_width = if is_selected || pad.triggered {
            2.0
        } else {
            1.0
        };

        out.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [8.0; 4],
            fill: DrumPadMatrixColors::draw2d(base_fill),
            stroke: DrumPadMatrixColors::draw2d(border_color),
            stroke_width: border_width,
            opacity: 1.0,
        });

        let vel_bar_max_w = (rect.size.x - 12.0).max(8.0);
        let vel_bar_w = (vel_bar_max_w * vel.max(0.08)).min(vel_bar_max_w);
        let vel_opacity = (0.35 + vel * 0.65).clamp(0.35, 1.0);
        out.push(Draw2dCommand::Rect {
            rect: Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + rect.size.y - 5.0,
                vel_bar_w,
                3.0,
            ),
            fill: DrumPadMatrixColors::draw2d(if pad.muted {
                colors.border_subtle
            } else {
                swatch.accent_bar
            }),
            stroke: DrumPadMatrixColors::draw2d(colors.canvas_bg),
            stroke_width: 0.0,
            opacity: vel_opacity,
        });

        let label_text = format_pad_header(pad.pad_index, pad.label.as_str());
        let label_color = if pad.muted {
            colors.text_disabled
        } else {
            colors.text_primary
        };
        out.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 7.0,
                rect.origin.y + 6.0,
                (rect.size.x - 36.0).max(24.0),
                15.0,
            ),
            label_text,
            11.0,
            DrumPadMatrixColors::draw2d(label_color),
        ));

        let layer_text = format_layer_count(pad.layer_count);
        out.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 7.0,
                rect.origin.y + 22.0,
                (rect.size.x - 38.0).max(24.0),
                13.0,
            ),
            layer_text,
            9.5,
            DrumPadMatrixColors::draw2d(colors.text_secondary),
        ));

        push_pad_level_ring(rect, peak, pad.triggered, colors, out);

        let mute_rect = metrics.pad_mute_rects[i];
        let mute_fill = if pad.muted {
            colors.status_error
        } else {
            colors.panel_bg
        };
        let mute_text = if pad.muted {
            colors.text_on_accent
        } else {
            colors.text_secondary
        };
        out.push(Draw2dCommand::RoundedRect {
            rect: mute_rect,
            radii: [4.0; 4],
            fill: DrumPadMatrixColors::draw2d(mute_fill),
            stroke: DrumPadMatrixColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        out.push(Draw2dCommand::text(
            Rect::new(
                mute_rect.origin.x + 4.0,
                mute_rect.origin.y + 2.0,
                (mute_rect.size.x - 4.0).max(10.0),
                12.0,
            ),
            COPY_BADGE_MUTE_SHORT,
            9.5,
            DrumPadMatrixColors::draw2d(mute_text),
        ));

        let solo_rect = metrics.pad_solo_rects[i];
        let solo_fill = if pad.soloed {
            colors.status_warning
        } else {
            colors.panel_bg
        };
        let solo_text = if pad.soloed {
            colors.text_on_accent
        } else {
            colors.text_secondary
        };
        out.push(Draw2dCommand::RoundedRect {
            rect: solo_rect,
            radii: [4.0; 4],
            fill: DrumPadMatrixColors::draw2d(solo_fill),
            stroke: DrumPadMatrixColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        out.push(Draw2dCommand::text(
            Rect::new(
                solo_rect.origin.x + 4.0,
                solo_rect.origin.y + 2.0,
                (solo_rect.size.x - 4.0).max(10.0),
                12.0,
            ),
            COPY_BADGE_SOLO_SHORT,
            9.5,
            DrumPadMatrixColors::draw2d(solo_text),
        ));

        if let Some(choke_rect) = metrics.pad_choke_rects[i] {
            out.push(Draw2dCommand::RoundedRect {
                rect: choke_rect,
                radii: [4.0; 4],
                fill: DrumPadMatrixColors::draw2d(colors.accent_soft),
                stroke: DrumPadMatrixColors::draw2d(colors.accent_primary),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            out.push(Draw2dCommand::text(
                Rect::new(
                    choke_rect.origin.x + 4.0,
                    choke_rect.origin.y + 2.0,
                    (choke_rect.size.x - 6.0).max(18.0),
                    12.0,
                ),
                format_choke_badge(pad.choke_group),
                9.0,
                DrumPadMatrixColors::draw2d(colors.text_primary),
            ));
        }
    }
}

fn push_pad_level_ring(
    pad_rect: Draw2dRect,
    peak: f32,
    triggered: bool,
    colors: &DrumPadMatrixColors,
    out: &mut Draw2dCommandList,
) {
    let radius = 10.0_f32.min((pad_rect.size.y * 0.18).max(6.0));
    let center = Vec2::new(
        pad_rect.origin.x + pad_rect.size.x - radius - 8.0,
        pad_rect.origin.y + radius + 7.0,
    );

    out.push(Draw2dCommand::Circle {
        center,
        radius,
        fill: DrumPadMatrixColors::draw2d(colors.meter_bg),
        stroke: DrumPadMatrixColors::draw2d(colors.meter_segment_off),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    if peak > 0.01 {
        let sweep = peak * TAU;
        let mut pts = Vec::with_capacity(LEVEL_RING_SEGMENTS + 1);
        for seg in 0..=LEVEL_RING_SEGMENTS {
            let t = seg as f32 / LEVEL_RING_SEGMENTS as f32;
            let angle = -FRAC_PI_2 + sweep * t;
            pts.push(Vec2::new(
                center.x + angle.cos() * radius,
                center.y + angle.sin() * radius,
            ));
        }
        let level_color = colors.meter_level_color(peak);
        out.push(Draw2dCommand::Polyline {
            points: pts,
            color: DrumPadMatrixColors::draw2d(level_color),
            width: 2.2,
            closed: false,
            opacity: 1.0,
        });
    }

    if triggered {
        out.push(Draw2dCommand::Circle {
            center,
            radius: (radius * 0.36).max(2.0),
            fill: DrumPadMatrixColors::draw2d(colors.meter_peak_hold),
            stroke: DrumPadMatrixColors::draw2d(colors.meter_peak_hold),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}

fn push_quick_param_strip(
    state: &DrumPadMatrixViewState,
    pads: &[DrumPadTileViewModel; PADS_PER_BANK],
    metrics: &DrumPadMatrixLayoutMetrics,
    colors: &DrumPadMatrixColors,
    out: &mut Draw2dCommandList,
) {
    let strip = metrics.quick_param_bar_rect;
    out.push(Draw2dCommand::RoundedRect {
        rect: strip,
        radii: [8.0; 4],
        fill: DrumPadMatrixColors::draw2d(colors.panel_bg),
        stroke: DrumPadMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let sel_idx = (state.selected_pad as usize).min(PADS_PER_BANK - 1);
    let sel_pad = &pads[sel_idx];
    let params = state.quick_params[sel_idx];
    let active_choke = if params.choke_group > 0 {
        params.choke_group
    } else {
        sel_pad.choke_group
    };

    out.push(Draw2dCommand::text(
        Rect::new(
            strip.origin.x + 10.0,
            strip.origin.y + 4.0,
            (strip.size.x - 20.0).max(80.0),
            14.0,
        ),
        format_selected_pad_summary(state.active_bank.index(), sel_pad.pad_index, &sel_pad.label),
        10.5,
        DrumPadMatrixColors::draw2d(colors.text_secondary),
    ));

    let items = [
        (
            COPY_PARAM_PITCH,
            format_pitch_semitones(params.pitch_semitones),
            (f32::from(params.pitch_semitones) + 24.0) / 48.0,
        ),
        (
            COPY_PARAM_DECAY,
            format_decay_ms(params.decay_ms),
            (f32::from(params.decay_ms) / 4000.0).clamp(0.0, 1.0),
        ),
        (
            COPY_PARAM_TRANSIENT,
            format_transient_attack(params.transient_attack_pct),
            (f32::from(params.transient_attack_pct) + 100.0) / 200.0,
        ),
        (
            COPY_PARAM_CHOKE,
            format_choke_badge(active_choke),
            f32::from(active_choke) / 16.0,
        ),
        (
            COPY_PARAM_ROUND_ROBIN,
            params.round_robin_mode.label_zh().to_string(),
            if params.round_robin_mode
                == crate::views::drum_pad_matrix_ui::state::PadRoundRobinMode::Off
            {
                0.0
            } else {
                1.0
            },
        ),
    ];

    for (idx, (label, value, ratio)) in items.iter().enumerate() {
        let card = metrics.quick_param_rects[idx];
        out.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [6.0; 4],
            fill: DrumPadMatrixColors::draw2d(colors.card_bg),
            stroke: DrumPadMatrixColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        out.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 6.0,
                card.origin.y + 3.0,
                (card.size.x - 12.0).max(20.0),
                12.0,
            ),
            *label,
            9.5,
            DrumPadMatrixColors::draw2d(colors.text_secondary),
        ));
        out.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 6.0,
                card.origin.y + 16.0,
                (card.size.x - 12.0).max(20.0),
                14.0,
            ),
            value.as_str(),
            10.5,
            DrumPadMatrixColors::draw2d(colors.text_primary),
        ));

        let bar_w = ((card.size.x - 12.0).max(4.0)) * sanitize_unit(*ratio);
        out.push(Draw2dCommand::Rect {
            rect: Rect::new(
                card.origin.x + 6.0,
                card.origin.y + card.size.y - 4.0,
                bar_w.max(2.0),
                2.0,
            ),
            fill: DrumPadMatrixColors::draw2d(colors.accent_primary),
            stroke: DrumPadMatrixColors::draw2d(colors.card_bg),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}

fn push_slice_waveform_panel(
    state: &DrumPadMatrixViewState,
    slice_preview: &DrumSlicePreviewViewModel,
    metrics: &DrumPadMatrixLayoutMetrics,
    colors: &DrumPadMatrixColors,
    out: &mut Draw2dCommandList,
) {
    let panel = metrics.slice_panel_rect;
    out.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: DrumPadMatrixColors::draw2d(colors.panel_bg),
        stroke: DrumPadMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    out.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + 10.0,
            panel.origin.y + 8.0,
            (panel.size.x - 20.0).max(80.0),
            16.0,
        ),
        COPY_SLICE_PANEL_TITLE,
        12.5,
        DrumPadMatrixColors::draw2d(colors.text_primary),
    ));

    out.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + 10.0,
            panel.origin.y + 25.0,
            (panel.size.x - 20.0).max(80.0),
            14.0,
        ),
        format_slice_count_summary(metrics.slice_count, &slice_preview.source_bpm_text),
        10.0,
        DrumPadMatrixColors::draw2d(colors.text_secondary),
    ));

    let wave = metrics.waveform_rect;
    out.push(Draw2dCommand::RoundedRect {
        rect: wave,
        radii: [6.0; 4],
        fill: DrumPadMatrixColors::draw2d(colors.lcd_bg),
        stroke: DrumPadMatrixColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mid_y = wave.origin.y + wave.size.y * 0.5;
    out.push(Draw2dCommand::Line {
        start: Vec2::new(wave.origin.x + 2.0, mid_y),
        end: Vec2::new(wave.origin.x + wave.size.x - 2.0, mid_y),
        color: DrumPadMatrixColors::draw2d(colors.divider),
        width: 1.0,
        opacity: 0.7,
    });

    if slice_preview.peaks.is_empty() {
        out.push(Draw2dCommand::text(
            Rect::new(
                wave.origin.x + 12.0,
                mid_y - 8.0,
                (wave.size.x - 24.0).max(60.0),
                16.0,
            ),
            COPY_SLICE_EMPTY_HINT,
            10.5,
            DrumPadMatrixColors::draw2d(colors.lcd_label),
        ));
    } else {
        push_waveform_bars(&slice_preview.peaks, wave, colors, out);
    }

    let slice_limit = slice_preview
        .slice_positions_norm
        .len()
        .min(MAX_SLICE_MARKERS);
    for idx in 0..slice_limit {
        let norm = sanitize_unit(slice_preview.slice_positions_norm[idx]);
        let x = wave.origin.x + norm * wave.size.x;
        let is_dragging = state.dragging_slice == Some(idx as u8);
        let is_selected = slice_preview.selected_slice == Some(idx as u8);

        let line_color = if is_dragging {
            colors.playhead
        } else if is_selected {
            colors.focus_ring
        } else {
            colors.waveform_envelope_line
        };

        out.push(Draw2dCommand::Line {
            start: Vec2::new(x, wave.origin.y + 18.0),
            end: Vec2::new(x, wave.origin.y + wave.size.y - 2.0),
            color: DrumPadMatrixColors::draw2d(line_color),
            width: if is_dragging || is_selected { 2.0 } else { 1.2 },
            opacity: 1.0,
        });

        if let Some(handle_rect) = metrics.slice_handle_rects[idx] {
            let handle_fill = if is_dragging || is_selected {
                colors.accent_primary
            } else {
                colors.waveform_envelope_node
            };
            out.push(Draw2dCommand::RoundedRect {
                rect: handle_rect,
                radii: [4.0; 4],
                fill: DrumPadMatrixColors::draw2d(handle_fill),
                stroke: DrumPadMatrixColors::draw2d(colors.control_border),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            out.push(Draw2dCommand::text(
                Rect::new(
                    handle_rect.origin.x + 2.0,
                    handle_rect.origin.y + 2.0,
                    (handle_rect.size.x - 4.0).max(10.0),
                    12.0,
                ),
                format_slice_marker_index(idx as u8),
                8.5,
                DrumPadMatrixColors::draw2d(colors.text_on_accent),
            ));
        }
    }

    let action_buttons = [
        (metrics.auto_slice_btn_rect, COPY_BTN_AUTO_SLICE, true),
        (metrics.map_pads_btn_rect, COPY_BTN_MAP_16_PADS, false),
        (metrics.export_midi_btn_rect, COPY_BTN_EXPORT_MIDI, false),
    ];
    for (rect, label, is_primary) in action_buttons {
        let fill = if is_primary {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let stroke = if is_primary {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let text_color = if is_primary {
            colors.text_on_accent
        } else {
            colors.text_primary
        };

        out.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: DrumPadMatrixColors::draw2d(fill),
            stroke: DrumPadMatrixColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        out.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 7.0,
                (rect.size.x - 12.0).max(20.0),
                14.0,
            ),
            label,
            10.5,
            DrumPadMatrixColors::draw2d(text_color),
        ));
    }
}

fn push_waveform_bars(
    peaks: &[f32],
    wave: Draw2dRect,
    colors: &DrumPadMatrixColors,
    out: &mut Draw2dCommandList,
) {
    let bar_count = peaks.len().min(MAX_WAVEFORM_BARS);
    if bar_count == 0 || wave.size.x <= 4.0 || wave.size.y <= 8.0 {
        return;
    }

    let usable_w = (wave.size.x - 8.0).max(4.0);
    let step_x = usable_w / bar_count as f32;
    let bar_w = (step_x * 0.68).clamp(1.2, 6.0);
    let half_h = ((wave.size.y - 24.0) * 0.48).max(4.0);
    let mid_y = wave.origin.y + 18.0 + (wave.size.y - 20.0) * 0.5;

    for b in 0..bar_count {
        let src_start = (b * peaks.len()) / bar_count;
        let src_end = (((b + 1) * peaks.len()) / bar_count).max(src_start + 1);
        let mut max_amp = 0.0_f32;
        for &sample in &peaks[src_start..src_end.min(peaks.len())] {
            if sample.is_finite() {
                max_amp = max_amp.max(sample.abs().clamp(0.0, 1.0));
            }
        }
        let amp_h = (max_amp * half_h).max(1.5);
        let x = wave.origin.x + 4.0 + b as f32 * step_x;
        out.push(Draw2dCommand::Rect {
            rect: Rect::new(x, mid_y - amp_h, bar_w, amp_h * 2.0),
            fill: DrumPadMatrixColors::draw2d(colors.waveform_fill),
            stroke: DrumPadMatrixColors::draw2d(colors.waveform_peak_stroke),
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
}

#[must_use]
fn sanitize_unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}
