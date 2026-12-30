use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::audio_to_midi_preview_ui::copy::{
    COPY_DRUM_CLOSED_HIHAT, COPY_DRUM_KICK, COPY_DRUM_MID_TOM, COPY_DRUM_SNARE,
    COPY_LABEL_CHORD_RIBBON, COPY_LABEL_TRANSIENT_LEGEND,
};
use crate::views::audio_to_midi_preview_ui::preview_state::{
    AudioToMidiPreviewState, DrumHitKind, MAX_CHORD_SEGMENTS, MAX_PREVIEW_NOTES,
    MAX_WAVEFORM_COLUMNS, PITCH_DISPLAY_MAX, PITCH_DISPLAY_MIN,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewCanvasRegions {
    pub frame: Rect,
    pub ruler_strip: Rect,
    pub main_plot: Rect,
    pub chord_ribbon: Rect,
}

pub fn compute_preview_canvas_regions(canvas_size: Vec2) -> PreviewCanvasRegions {
    let w = canvas_size.x.max(420.0);
    let h = canvas_size.y.max(280.0);
    let pad = 10.0;
    let ruler_h = 26.0;
    let chord_h = 74.0;
    let gap = 8.0;
    let main_y = pad + ruler_h + gap;
    let main_h = (h - main_y - chord_h - gap - pad).max(120.0);
    let chord_y = main_y + main_h + gap;

    PreviewCanvasRegions {
        frame: Rect::new(0.0, 0.0, w, h),
        ruler_strip: Rect::new(pad, pad, w - pad * 2.0, ruler_h),
        main_plot: Rect::new(pad, main_y, w - pad * 2.0, main_h),
        chord_ribbon: Rect::new(pad, chord_y, w - pad * 2.0, chord_h),
    }
}

pub fn hit_test_chord_segment(
    state: &AudioToMidiPreviewState,
    canvas_size: Vec2,
    point: Vec2,
) -> Option<usize> {
    let regions = compute_preview_canvas_regions(canvas_size);
    let ribbon = regions.chord_ribbon;
    if point.x < ribbon.origin.x
        || point.x > ribbon.origin.x + ribbon.size.x
        || point.y < ribbon.origin.y
        || point.y > ribbon.origin.y + ribbon.size.y
    {
        return None;
    }
    let ratio = ((point.x - ribbon.origin.x) / ribbon.size.x.max(1.0)).clamp(0.0, 0.9999);
    state
        .chord_segments
        .iter()
        .enumerate()
        .find(|(_, seg)| ratio >= seg.start_ratio && ratio < seg.end_ratio)
        .map(|(idx, _)| idx)
}

pub fn hit_test_preview_note(
    state: &AudioToMidiPreviewState,
    canvas_size: Vec2,
    point: Vec2,
) -> Option<u32> {
    let regions = compute_preview_canvas_regions(canvas_size);
    let plot = regions.main_plot;
    if point.x < plot.origin.x
        || point.x > plot.origin.x + plot.size.x
        || point.y < plot.origin.y
        || point.y > plot.origin.y + plot.size.y
    {
        return None;
    }
    for note in state.preview_notes.iter().rev() {
        let rect = note_rect_in_plot(plot, note.start_ratio, note.duration_ratio, note.pitch);
        if point.x >= rect.origin.x
            && point.x <= rect.origin.x + rect.size.x
            && point.y >= rect.origin.y
            && point.y <= rect.origin.y + rect.size.y
        {
            return Some(note.id);
        }
    }
    None
}

fn note_rect_in_plot(plot: Rect, start_ratio: f32, duration_ratio: f32, pitch: u8) -> Rect {
    let x = plot.origin.x + start_ratio.clamp(0.0, 1.0) * plot.size.x;
    let w = (duration_ratio.clamp(0.006, 1.0) * plot.size.x).max(6.0);
    let pitch_span = f32::from(PITCH_DISPLAY_MAX - PITCH_DISPLAY_MIN).max(1.0);
    let norm_pitch =
        (f32::from(pitch.clamp(PITCH_DISPLAY_MIN, PITCH_DISPLAY_MAX) - PITCH_DISPLAY_MIN))
            / pitch_span;
    let note_h = (plot.size.y / 22.0).clamp(6.0, 12.0);
    let usable_h = (plot.size.y - note_h - 16.0).max(20.0);
    let y = plot.origin.y + 8.0 + (1.0 - norm_pitch) * usable_h;
    Rect::new(x, y, w.min(plot.origin.x + plot.size.x - x), note_h)
}

pub fn build_transient_and_note_overlay_commands(
    state: &AudioToMidiPreviewState,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let roles = state.color_roles();
    let palette = roles.palette;
    let regions = compute_preview_canvas_regions(canvas_size);
    let mut cmds = Vec::with_capacity(640);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: regions.frame,
        radii: [8.0; 4],
        fill: palette.surface.sunken.to_draw2d(),
        stroke: palette.border.strong.to_draw2d(),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: regions.ruler_strip,
        radii: [5.0; 4],
        fill: palette.timeline.ruler_bg.to_draw2d(),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let bars = usize::from(state.duration_bars.max(1));
    let beats_total = (bars * 4).min(32);
    for beat in 0..=beats_total {
        let ratio = beat as f32 / beats_total as f32;
        let x = regions.main_plot.origin.x + ratio * regions.main_plot.size.x;
        let is_bar = beat % 4 == 0;
        if beat < beats_total && is_bar {
            cmds.push(Draw2dCommand::text(
                Rect::new(x + 4.0, regions.ruler_strip.origin.y + 5.0, 48.0, 16.0),
                format!("第 {} 小节", (beat / 4) + 1),
                if compact { 9.5 } else { 10.5 },
                palette.timeline.ruler_text.to_draw2d(),
            ));
        }
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, regions.main_plot.origin.y),
            end: Vec2::new(x, regions.main_plot.origin.y + regions.main_plot.size.y),
            color: if is_bar {
                palette.timeline.grid_bar.to_draw2d()
            } else {
                palette.timeline.grid_beat.to_draw2d()
            },
            width: if is_bar { 1.2 } else { 0.8 },
            opacity: if is_bar { 0.85 } else { 0.45 },
        });
    }

    let legend_x = regions.ruler_strip.origin.x + regions.ruler_strip.size.x - 252.0;
    if legend_x > regions.ruler_strip.origin.x + 150.0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(legend_x, regions.ruler_strip.origin.y + 5.0, 56.0, 16.0),
            COPY_LABEL_TRANSIENT_LEGEND,
            9.5,
            palette.text.secondary.to_draw2d(),
        ));
        let legend_items = [
            (DrumHitKind::Kick, COPY_DRUM_KICK),
            (DrumHitKind::Snare, COPY_DRUM_SNARE),
            (DrumHitKind::ClosedHiHat, COPY_DRUM_CLOSED_HIHAT),
            (DrumHitKind::MidTom, COPY_DRUM_MID_TOM),
        ];
        for (idx, (kind, label)) in legend_items.iter().copied().enumerate() {
            let lx = legend_x + 56.0 + idx as f32 * 49.0;
            let ly = regions.ruler_strip.origin.y + 13.0;
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(lx, ly),
                radius: 3.5,
                fill: roles.drum_color(kind).to_draw2d(),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(lx + 6.0, regions.ruler_strip.origin.y + 5.0, 42.0, 16.0),
                label,
                9.0,
                palette.text.secondary.to_draw2d(),
            ));
        }
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: regions.main_plot,
        radii: [6.0; 4],
        fill: palette.surface.base.to_draw2d(),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let center_y = regions.main_plot.origin.y + regions.main_plot.size.y * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(regions.main_plot.origin.x, center_y),
        end: Vec2::new(
            regions.main_plot.origin.x + regions.main_plot.size.x,
            center_y,
        ),
        color: palette.border.divider.to_draw2d(),
        width: 1.0,
        opacity: 0.6,
    });

    if state.params.show_waveform && !state.waveform.is_empty() {
        let cols = state.waveform.len().min(MAX_WAVEFORM_COLUMNS);
        let col_w = regions.main_plot.size.x / cols as f32;
        let half_h = regions.main_plot.size.y * 0.42;
        let mut upper_pts = Vec::with_capacity(cols);
        let mut lower_pts = Vec::with_capacity(cols);
        for (idx, col) in state.waveform.iter().take(cols).enumerate() {
            let x = regions.main_plot.origin.x + (idx as f32 + 0.5) * col_w;
            let top_y = center_y - col.max_amp.clamp(0.0, 1.0) * half_h;
            let bot_y = center_y + col.min_amp.abs().clamp(0.0, 1.0) * half_h;
            upper_pts.push(Vec2::new(x, top_y));
            lower_pts.push(Vec2::new(x, bot_y));
            let rms_h = (col.rms.clamp(0.0, 1.0) * half_h * 2.0).max(2.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    x - (col_w * 0.34).max(1.0),
                    center_y - rms_h * 0.5,
                    (col_w * 0.68).max(1.6),
                    rms_h,
                ),
                fill: palette.waveform.rms_fill.to_draw2d(),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.42,
            });
        }
        cmds.push(Draw2dCommand::Polyline {
            points: upper_pts,
            color: palette.waveform.peak_stroke.to_draw2d(),
            width: 1.5,
            closed: false,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::Polyline {
            points: lower_pts,
            color: palette.waveform.fill.to_draw2d(),
            width: 1.3,
            closed: false,
            opacity: 0.85,
        });
    }

    if state.params.show_transients {
        for hit in &state.transients {
            let x = regions.main_plot.origin.x
                + hit.position_ratio.clamp(0.0, 1.0) * regions.main_plot.size.x;
            let color = roles.drum_color(hit.drum_kind).to_draw2d();
            let line_top = regions.main_plot.origin.y + 6.0;
            let line_bot = regions.main_plot.origin.y + regions.main_plot.size.y - 6.0;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, line_top),
                end: Vec2::new(x, line_bot),
                color,
                width: 1.3,
                opacity: 0.45 + hit.strength.clamp(0.0, 1.0) * 0.45,
            });
            cmds.push(Draw2dCommand::Polyline {
                points: vec![
                    Vec2::new(x, line_top - 4.0),
                    Vec2::new(x + 4.0, line_top),
                    Vec2::new(x, line_top + 4.0),
                    Vec2::new(x - 4.0, line_top),
                ],
                color,
                width: 1.6,
                closed: true,
                opacity: 0.95,
            });
        }
    }

    if state.params.show_notes {
        for note in state.preview_notes.iter().take(MAX_PREVIEW_NOTES) {
            let rect = note_rect_in_plot(
                regions.main_plot,
                note.start_ratio,
                note.duration_ratio,
                note.pitch,
            );
            let fill = if note.selected {
                palette.waveform.midi_note_selected.to_draw2d()
            } else {
                palette.waveform.midi_note_fill.to_draw2d()
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [3.0; 4],
                fill,
                stroke: palette.waveform.midi_note_border.to_draw2d(),
                stroke_width: if note.selected { 1.8 } else { 1.0 },
                opacity: 0.62 + (f32::from(note.velocity) / 127.0) * 0.34,
            });
        }
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: regions.chord_ribbon,
        radii: [6.0; 4],
        fill: palette.surface.raised.to_draw2d(),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            regions.chord_ribbon.origin.x + 8.0,
            regions.chord_ribbon.origin.y + 4.0,
            180.0,
            15.0,
        ),
        COPY_LABEL_CHORD_RIBBON,
        10.0,
        palette.text.secondary.to_draw2d(),
    ));

    if state.params.show_chord_strip {
        let strip_y = regions.chord_ribbon.origin.y + 22.0;
        let strip_h = (regions.chord_ribbon.size.y - 28.0).max(34.0);
        let strip_x = regions.chord_ribbon.origin.x + 6.0;
        let strip_w = (regions.chord_ribbon.size.x - 12.0).max(120.0);

        for (idx, seg) in state
            .chord_segments
            .iter()
            .take(MAX_CHORD_SEGMENTS)
            .enumerate()
        {
            let seg_x = strip_x + seg.start_ratio.clamp(0.0, 1.0) * strip_w;
            let seg_w =
                ((seg.end_ratio - seg.start_ratio).clamp(0.02, 1.0) * strip_w - 2.0).max(12.0);
            let (accent, soft) = roles.chord_role_colors(seg.harmonic_role);
            let selected = state.selected_chord_index == Some(idx);

            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(seg_x, strip_y, seg_w, strip_h),
                radii: [4.0; 4],
                fill: soft.to_draw2d(),
                stroke: if selected {
                    palette.border.focus_ring.to_draw2d()
                } else {
                    accent.to_draw2d()
                },
                stroke_width: if selected { 2.0 } else { 1.0 },
                opacity: 1.0,
            });

            cmds.push(Draw2dCommand::text(
                Rect::new(seg_x + 3.0, strip_y + 4.0, (seg_w - 4.0).max(8.0), 15.0),
                seg.symbol.clone(),
                if compact { 9.5 } else { 10.5 },
                palette.text.primary.to_draw2d(),
            ));

            if seg_w >= 34.0 {
                cmds.push(Draw2dCommand::text(
                    Rect::new(seg_x + 3.0, strip_y + 19.0, (seg_w - 4.0).max(8.0), 13.0),
                    seg.roman_numeral.clone(),
                    8.5,
                    palette.text.secondary.to_draw2d(),
                ));
            }

            let conf_bar_y = strip_y + strip_h - 8.0;
            let conf_track_w = (seg_w - 6.0).max(6.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(seg_x + 3.0, conf_bar_y, conf_track_w, 4.0),
                fill: palette.meter.track_bg.to_draw2d(),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    seg_x + 3.0,
                    conf_bar_y,
                    (conf_track_w * seg.confidence.clamp(0.0, 1.0)).max(2.0),
                    4.0,
                ),
                fill: roles.confidence_color(seg.confidence).to_draw2d(),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    cmds
}
