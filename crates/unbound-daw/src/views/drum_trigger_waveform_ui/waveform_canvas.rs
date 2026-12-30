use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_trigger_waveform_ui::copy::{
    COPY_DRAG_HINT, COPY_EMPTY_WAVEFORM_HINT, COPY_HYSTERESIS_LABEL, COPY_LEGEND_DRY,
    COPY_LEGEND_GUARD, COPY_LEGEND_REPLACED, COPY_LEGEND_SUPPRESSED, COPY_LEGEND_THRESHOLD,
    COPY_LEGEND_VALID_HIT, COPY_RETRIGGER_GUARD_LABEL, COPY_THRESHOLD_LABEL,
    COPY_TRIGGER_SUMMARY_LABEL, COPY_WAVEFORM_TITLE, format_axis_db_zh, format_axis_time_zh,
    format_db_zh, format_ms_zh, format_trigger_counts_zh, format_velocity_zh,
};
use crate::views::drum_trigger_waveform_ui::state::{
    DrumTriggerHitMarkerVm, DrumTriggerWaveformLayout, DrumTriggerWaveformUiState,
    MAX_VISIBLE_GHOST_MARKERS, MAX_VISIBLE_TRIGGER_MARKERS, MAX_WAVEFORM_BUCKETS, MIN_DB_FLOOR,
    SuppressedBleedMarkerVm, WAVEFORM_CANVAS_MAX_PRIMITIVES, WaveformBucketVm,
};
use crate::views::drum_trigger_waveform_ui::theme_bridge::DrumTriggerWaveformColors;

pub fn push_waveform_canvas_commands(
    state: &DrumTriggerWaveformUiState,
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.waveform_panel_rect;
    let plot = layout.waveform_plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(colors.panel_bg),
        stroke: DrumTriggerWaveformColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 11.0, 220.0, 18.0),
        COPY_WAVEFORM_TITLE,
        13.0,
        DrumTriggerWaveformColors::draw2d(colors.text_primary),
    ));

    push_legend_strip(panel, colors, cmds);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(colors.plot_bg),
        stroke: DrumTriggerWaveformColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_grid_and_axes(state, layout, colors, cmds);

    if state.waveform_buckets.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + 24.0,
                plot.origin.y + plot.size.y * 0.48,
                plot.size.x - 48.0,
                18.0,
            ),
            COPY_EMPTY_WAVEFORM_HINT,
            11.0,
            DrumTriggerWaveformColors::draw2d(colors.text_secondary),
        ));
    } else {
        let downsampled = downsample_buckets(&state.waveform_buckets, MAX_WAVEFORM_BUCKETS);
        push_dry_envelope_bars(&downsampled, layout, colors, cmds);
        push_replaced_transient_contour(&downsampled, layout, colors, cmds);
    }

    let visible_ghosts =
        aggregate_ghost_markers(&state.suppressed_markers, MAX_VISIBLE_GHOST_MARKERS);
    push_suppressed_ghost_markers(&visible_ghosts, state, layout, colors, cmds);

    let visible_hits = aggregate_hit_markers(&state.valid_hits, MAX_VISIBLE_TRIGGER_MARKERS);
    push_valid_hit_markers(&visible_hits, state, layout, colors, cmds);

    push_waveform_footer(state, layout, colors, cmds);

    let produced = cmds.len().saturating_sub(start_len);
    if produced > WAVEFORM_CANVAS_MAX_PRIMITIVES {
        cmds.truncate(start_len + WAVEFORM_CANVAS_MAX_PRIMITIVES);
        WAVEFORM_CANVAS_MAX_PRIMITIVES
    } else {
        produced
    }
}

fn push_legend_strip(
    panel: Rect,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let items: [(&str, _); 6] = [
        (COPY_LEGEND_DRY, colors.dry_waveform_stroke),
        (COPY_LEGEND_REPLACED, colors.replaced_transient_line),
        (COPY_LEGEND_VALID_HIT, colors.valid_hit_marker),
        (COPY_LEGEND_SUPPRESSED, colors.suppressed_ghost),
        (COPY_LEGEND_THRESHOLD, colors.threshold_line),
        (COPY_LEGEND_GUARD, colors.retrigger_guard_border),
    ];
    let mut cursor_x = panel.origin.x + 14.0;
    let y = panel.origin.y + 35.0;
    let max_x = panel.origin.x + panel.size.x - 16.0;
    for (label, swatch) in items {
        let item_w = 88.0;
        if cursor_x + item_w > max_x {
            break;
        }
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cursor_x, y + 3.0, 10.0, 6.0),
            radii: [2.0; 4],
            fill: DrumTriggerWaveformColors::draw2d(swatch),
            stroke: DrumTriggerWaveformColors::draw2d(swatch),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cursor_x + 14.0, y, 72.0, 13.0),
            label,
            9.5,
            DrumTriggerWaveformColors::draw2d(colors.text_secondary),
        ));
        cursor_x += item_w;
    }
}

fn push_grid_and_axes(
    state: &DrumTriggerWaveformUiState,
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let plot = layout.waveform_plot_rect;
    let db_ticks: [f32; 5] = [0.0, -12.0, -24.0, -36.0, -48.0];
    for db in db_ticks {
        let y = layout.db_to_y(db);
        if db < 0.0 {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(plot.origin.x + 1.0, y),
                end: Vec2::new(plot.origin.x + plot.size.x - 1.0, y),
                color: DrumTriggerWaveformColors::draw2d(colors.grid_minor),
                width: 0.8,
                opacity: 0.55,
            });
        }
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.waveform_panel_rect.origin.x + 8.0,
                y - 6.0,
                30.0,
                12.0,
            ),
            format_axis_db_zh(db),
            9.0,
            DrumTriggerWaveformColors::draw2d(colors.scale_text),
        ));
    }

    let dur = if state.window_duration_ms.is_finite() && state.window_duration_ms > 1.0 {
        state.window_duration_ms
    } else {
        800.0
    };
    let steps = 4usize;
    for i in 0..=steps {
        let frac = i as f32 / steps as f32;
        let t_ms = dur * frac;
        let x = plot.origin.x + frac * plot.size.x;
        if i > 0 && i < steps {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, plot.origin.y + 1.0),
                end: Vec2::new(x, plot.origin.y + plot.size.y - 1.0),
                color: DrumTriggerWaveformColors::draw2d(colors.grid_major),
                width: 0.8,
                opacity: 0.45,
            });
        }
        let label_x = if i == steps {
            (x - 46.0).max(plot.origin.x)
        } else {
            x
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(label_x, plot.origin.y + plot.size.y + 4.0, 52.0, 13.0),
            format_axis_time_zh(t_ms),
            9.0,
            DrumTriggerWaveformColors::draw2d(colors.scale_text),
        ));
    }
}

fn push_dry_envelope_bars(
    buckets: &[WaveformBucketVm],
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    if buckets.is_empty() {
        return;
    }
    let plot = layout.waveform_plot_rect;
    let count = buckets.len() as f32;
    let step_w = plot.size.x / count;
    let bar_w = (step_w - 1.0).max(1.5);
    let bottom_y = plot.origin.y + plot.size.y - 1.0;

    for (idx, bucket) in buckets.iter().enumerate() {
        let x = plot.origin.x + idx as f32 * step_w + 0.5;
        let peak_y = layout.db_to_y(bucket.dry_peak_db);
        let peak_h = (bottom_y - peak_y).max(1.0);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x, peak_y, bar_w, peak_h),
            fill: DrumTriggerWaveformColors::draw2d(colors.dry_waveform_fill.with_alpha(150)),
            stroke: DrumTriggerWaveformColors::draw2d(colors.dry_waveform_stroke),
            stroke_width: 0.0,
            opacity: 0.85,
        });

        let rms_y = layout.db_to_y(bucket.dry_rms_db);
        let rms_h = (bottom_y - rms_y).max(1.0);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x, rms_y, bar_w, rms_h),
            fill: DrumTriggerWaveformColors::draw2d(colors.dry_waveform_rms.with_alpha(190)),
            stroke: DrumTriggerWaveformColors::draw2d(colors.dry_waveform_rms),
            stroke_width: 0.0,
            opacity: 0.9,
        });
    }
}

fn push_replaced_transient_contour(
    buckets: &[WaveformBucketVm],
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    if buckets.len() < 2 {
        return;
    }
    let plot = layout.waveform_plot_rect;
    let count = buckets.len() as f32;
    let step_w = plot.size.x / count;

    for idx in 0..(buckets.len() - 1) {
        let a = buckets[idx];
        let b = buckets[idx + 1];
        if a.replaced_peak_db <= MIN_DB_FLOOR + 1.0 && b.replaced_peak_db <= MIN_DB_FLOOR + 1.0 {
            continue;
        }
        let x0 = plot.origin.x + (idx as f32 + 0.5) * step_w;
        let y0 = layout.db_to_y(a.replaced_peak_db);
        let x1 = plot.origin.x + (idx as f32 + 1.5) * step_w;
        let y1 = layout.db_to_y(b.replaced_peak_db);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, y0),
            end: Vec2::new(x1, y1),
            color: DrumTriggerWaveformColors::draw2d(colors.replaced_transient_line),
            width: 1.8,
            opacity: 0.95,
        });
    }
}

fn push_suppressed_ghost_markers(
    markers: &[SuppressedBleedMarkerVm],
    state: &DrumTriggerWaveformUiState,
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let plot = layout.waveform_plot_rect;
    let bottom_y = plot.origin.y + plot.size.y - 2.0;
    for marker in markers {
        let x = layout.time_to_x(marker.time_ms, state.window_duration_ms);
        let top_y = layout.db_to_y(marker.peak_db);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, bottom_y),
            end: Vec2::new(x, top_y),
            color: DrumTriggerWaveformColors::draw2d(colors.suppressed_ghost),
            width: 1.2,
            opacity: 0.58,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x, top_y),
            radius: 3.5,
            fill: DrumTriggerWaveformColors::draw2d(colors.plot_bg),
            stroke: DrumTriggerWaveformColors::draw2d(colors.suppressed_ghost),
            stroke_width: 1.4,
            opacity: 0.9,
        });
    }
}

fn push_valid_hit_markers(
    markers: &[(usize, DrumTriggerHitMarkerVm)],
    state: &DrumTriggerWaveformUiState,
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let plot = layout.waveform_plot_rect;
    let bottom_y = plot.origin.y + plot.size.y - 2.0;
    let mut last_label_x = -1000.0_f32;

    for &(orig_idx, hit) in markers {
        let x = layout.time_to_x(hit.time_ms, state.window_duration_ms);
        let vel_norm = (f32::from(hit.velocity.clamp(1, 127)) / 127.0).clamp(0.08, 1.0);
        let stem_top_y = bottom_y - vel_norm * (plot.size.y - 16.0);
        let is_selected = state.selected_hit_index == Some(orig_idx);
        let color = if is_selected {
            colors.focus_ring
        } else {
            colors.valid_hit_marker
        };

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, bottom_y),
            end: Vec2::new(x, stem_top_y),
            color: DrumTriggerWaveformColors::draw2d(color),
            width: if is_selected { 2.4 } else { 1.6 },
            opacity: 0.96,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x, stem_top_y),
            radius: if is_selected { 4.8 } else { 3.6 },
            fill: DrumTriggerWaveformColors::draw2d(color),
            stroke: DrumTriggerWaveformColors::draw2d(colors.text_on_accent),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        if is_selected || (x - last_label_x) >= 62.0 {
            let label_x = (x - 16.0).clamp(plot.origin.x + 2.0, plot.origin.x + plot.size.x - 42.0);
            let label_y = (stem_top_y - 15.0).max(plot.origin.y + 3.0);
            cmds.push(Draw2dCommand::text(
                Rect::new(label_x, label_y, 42.0, 12.0),
                format_velocity_zh(hit.velocity),
                9.0,
                DrumTriggerWaveformColors::draw2d(colors.text_primary),
            ));
            last_label_x = x;
        }
    }
}

fn push_waveform_footer(
    state: &DrumTriggerWaveformUiState,
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let footer = layout.waveform_footer_rect;
    let card_gap = 8.0;
    let card_w = (footer.size.x - card_gap * 3.0) / 4.0;
    let card_h = 48.0;
    let cards: [(&str, String); 4] = [
        (COPY_THRESHOLD_LABEL, format_db_zh(state.threshold_db)),
        (COPY_HYSTERESIS_LABEL, format_db_zh(state.hysteresis_db)),
        (
            COPY_RETRIGGER_GUARD_LABEL,
            format_ms_zh(state.retrigger_guard_ms),
        ),
        (
            COPY_TRIGGER_SUMMARY_LABEL,
            format_trigger_counts_zh(state.valid_hits.len(), state.suppressed_markers.len()),
        ),
    ];

    for (idx, (title, value)) in cards.into_iter().enumerate() {
        let x = footer.origin.x + idx as f32 * (card_w + card_gap);
        let rect = Rect::new(x, footer.origin.y, card_w, card_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: DrumTriggerWaveformColors::draw2d(colors.card_bg),
            stroke: DrumTriggerWaveformColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 9.0,
                rect.origin.y + 7.0,
                rect.size.x - 18.0,
                13.0,
            ),
            title,
            9.5,
            DrumTriggerWaveformColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 9.0,
                rect.origin.y + 24.0,
                rect.size.x - 18.0,
                16.0,
            ),
            value,
            11.5,
            DrumTriggerWaveformColors::draw2d(colors.text_primary),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            footer.origin.x + 2.0,
            footer.origin.y + card_h + 6.0,
            footer.size.x - 4.0,
            14.0,
        ),
        COPY_DRAG_HINT,
        9.5,
        DrumTriggerWaveformColors::draw2d(colors.text_secondary),
    ));
}

#[must_use]
pub fn downsample_buckets(
    source: &[WaveformBucketVm],
    max_buckets: usize,
) -> Vec<WaveformBucketVm> {
    if source.is_empty() || max_buckets == 0 {
        return Vec::new();
    }
    if source.len() <= max_buckets {
        return source.to_vec();
    }
    let mut out = Vec::with_capacity(max_buckets);
    let len = source.len();
    for i in 0..max_buckets {
        let start = i * len / max_buckets;
        let end = ((i + 1) * len / max_buckets).max(start + 1).min(len);
        let mut dry_peak = MIN_DB_FLOOR;
        let mut dry_rms = MIN_DB_FLOOR;
        let mut replaced_peak = MIN_DB_FLOOR;
        for b in &source[start..end] {
            if b.dry_peak_db.is_finite() && b.dry_peak_db > dry_peak {
                dry_peak = b.dry_peak_db;
            }
            if b.dry_rms_db.is_finite() && b.dry_rms_db > dry_rms {
                dry_rms = b.dry_rms_db;
            }
            if b.replaced_peak_db.is_finite() && b.replaced_peak_db > replaced_peak {
                replaced_peak = b.replaced_peak_db;
            }
        }
        out.push(WaveformBucketVm {
            dry_peak_db: dry_peak,
            dry_rms_db: dry_rms,
            replaced_peak_db: replaced_peak,
        });
    }
    out
}

#[must_use]
fn aggregate_hit_markers(
    hits: &[DrumTriggerHitMarkerVm],
    max_count: usize,
) -> Vec<(usize, DrumTriggerHitMarkerVm)> {
    if hits.is_empty() || max_count == 0 {
        return Vec::new();
    }
    if hits.len() <= max_count {
        return hits.iter().copied().enumerate().collect();
    }
    let mut out = Vec::with_capacity(max_count);
    let len = hits.len();
    for i in 0..max_count {
        let start = i * len / max_count;
        let end = ((i + 1) * len / max_count).max(start + 1).min(len);
        let mut best_idx = start;
        let mut best = hits[start];
        for (offset, candidate) in hits[start..end].iter().enumerate() {
            if candidate.velocity > best.velocity {
                best_idx = start + offset;
                best = *candidate;
            }
        }
        out.push((best_idx, best));
    }
    out
}

#[must_use]
fn aggregate_ghost_markers(
    markers: &[SuppressedBleedMarkerVm],
    max_count: usize,
) -> Vec<SuppressedBleedMarkerVm> {
    if markers.is_empty() || max_count == 0 {
        return Vec::new();
    }
    if markers.len() <= max_count {
        return markers.to_vec();
    }
    let mut out = Vec::with_capacity(max_count);
    let len = markers.len();
    for i in 0..max_count {
        let start = i * len / max_count;
        let end = ((i + 1) * len / max_count).max(start + 1).min(len);
        let mut best = markers[start];
        for candidate in &markers[start..end] {
            if candidate.peak_db > best.peak_db {
                best = *candidate;
            }
        }
        out.push(best);
    }
    out
}
