use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_BADGE_PPQ, COPY_FOOTER_BUDGET_CLAMPED, COPY_FOOTER_BUDGET_OK, COPY_FOOTER_SEED_LABEL,
    COPY_FOOTER_UNIT_SEMITONE, COPY_KPI_DISPLAY, COPY_KPI_FOLD, COPY_KPI_FOLD_OFF,
    COPY_KPI_FOLD_ON, COPY_KPI_FOLLOW, COPY_KPI_GRID, COPY_KPI_STRENGTH, COPY_KPI_SWING,
    COPY_SECTION_CHORD_TRACK, COPY_SECTION_EMPTY_CHORDS, COPY_SECTION_MPE_LANES,
    COPY_SECTION_PIANO_ROLL, COPY_THEME_DARK, COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM,
    COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE, curve_mode_label, display_mode_label, follow_mode_label,
    lane_kind_label, quantize_grid_label,
};
use super::state::{
    AUTHORITATIVE_PPQ, COMPILED_MPE_POINTS, ChordTrackSegmentVm, FollowConstraintMode,
    GrooveChordRenderStats, GrooveChordViewport, GrooveGridDisplayMode,
    MAIN_ROLL_MAX_DRAW_COMMANDS, MIDI_GROOVE_CHORD_MAX_DRAW_COMMANDS, MPE_LANES_MAX_DRAW_COMMANDS,
    MidiGrooveChordViewState, MpeLaneKind, groove_offset_for_step, lookup_active_segment,
    pitch_class_allowed,
};

struct GrooveChordThemeStyle {
    stroke_base: f32,
    stroke_strong: f32,
    theme_label: &'static str,
    canvas_bg: Draw2dColor,
    panel_bg: Draw2dColor,
    card_bg: Draw2dColor,
    sunken_bg: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    divider: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    on_accent: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_error: Draw2dColor,
    none: Draw2dColor,
}

fn resolve_theme_style(theme: DawThemeId) -> GrooveChordThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.8, COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.8, COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.9, COPY_THEME_WARM),
        DawThemeId::HighContrast => (1.75, 2.6, COPY_THEME_HC),
    };
    let canvas_bg = if is_hc {
        Draw2dColor::Token(Token::SURFACE_SUNKEN)
    } else {
        Draw2dColor::Token(Token::SURFACE)
    };
    let border_subtle = if is_hc {
        Draw2dColor::Token(Token::OUTLINE_STRONG)
    } else {
        Draw2dColor::Token(Token::CARD_BORDER)
    };
    let accent = if matches!(tokens.id, DawThemeId::WarmAnalog) {
        Draw2dColor::Token(Token::WARNING)
    } else {
        Draw2dColor::Token(Token::ACCENT)
    };
    GrooveChordThemeStyle {
        stroke_base,
        stroke_strong,
        theme_label,
        canvas_bg,
        panel_bg: Draw2dColor::Token(Token::HEADER_BG),
        card_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
        sunken_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        border_subtle,
        border_strong: Draw2dColor::Token(Token::OUTLINE_STRONG),
        divider: Draw2dColor::Token(Token::DIVIDER),
        text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
        text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
        accent,
        accent_soft: Draw2dColor::Token(Token::ACCENT_SOFT),
        on_accent: Draw2dColor::Token(Token::ON_PRIMARY),
        status_ok: Draw2dColor::Token(Token::SUCCESS),
        status_ok_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
        status_warn: Draw2dColor::Token(Token::WARNING),
        status_warn_soft: Draw2dColor::Token(Token::WARNING_SOFT),
        status_error: Draw2dColor::Token(Token::ERROR),
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn tick_to_x(tick: u64, viewport: &GrooveChordViewport, left: f32, width: f32) -> f32 {
    let span = viewport.span_ticks.max(1) as f64;
    let delta = tick as f64 - viewport.start_tick as f64;
    let norm = (delta / span).clamp(0.0, 1.0);
    left + (norm as f32) * width.max(0.0)
}

fn push_capped(cmds: &mut Vec<Draw2dCommand>, cmd: Draw2dCommand, limit: usize) -> bool {
    if cmds.len() >= limit {
        return false;
    }
    cmds.push(cmd);
    true
}

fn is_black_key(pitch: u8) -> bool {
    matches!(pitch % 12, 1 | 3 | 6 | 8 | 10)
}

fn pitch_name_zh(pitch: u8) -> &'static str {
    match pitch % 12 {
        0 => "C",
        1 => "C#",
        2 => "D",
        3 => "D#",
        4 => "E",
        5 => "F",
        6 => "F#",
        7 => "G",
        8 => "G#",
        9 => "A",
        10 => "A#",
        _ => "B",
    }
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MidiGrooveChordViewState,
    width: f32,
    pad: f32,
    style: &GrooveChordThemeStyle,
    limit: usize,
) {
    let header_h = 56.0;
    push_capped(
        cmds,
        Draw2dCommand::Rect {
            rect: clamped_rect(0.0, 0.0, width, header_h),
            fill: style.panel_bg,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        },
        limit,
    );
    push_capped(
        cmds,
        Draw2dCommand::Line {
            start: Vec2::new(0.0, header_h),
            end: Vec2::new(width, header_h),
            color: style.divider,
            width: style.stroke_base,
            opacity: 1.0,
        },
        limit,
    );
    push_capped(
        cmds,
        Draw2dCommand::RoundedRect {
            rect: clamped_rect(pad, 12.0, 5.0, 32.0),
            radii: [2.5; 4],
            fill: style.accent,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        },
        limit,
    );
    push_capped(
        cmds,
        Draw2dCommand::text(
            clamped_rect(pad + 13.0, 9.0, 480.0, 21.0),
            COPY_VIEW_TITLE,
            15.5,
            style.text_primary,
        ),
        limit,
    );
    push_capped(
        cmds,
        Draw2dCommand::text(
            clamped_rect(pad + 13.0, 31.0, 560.0, 16.0),
            COPY_VIEW_SUBTITLE,
            10.5,
            style.text_secondary,
        ),
        limit,
    );

    let follow_badge_w = 108.0;
    let follow_x = (width - pad - follow_badge_w).max(pad + 520.0);
    let follow_fill = match state.follow_mode {
        FollowConstraintMode::Off => style.sunken_bg,
        FollowConstraintMode::HighlightOnly => style.accent_soft,
        FollowConstraintMode::SnapToScale => style.status_ok_soft,
        FollowConstraintMode::ChordToneFollow => style.status_warn_soft,
    };
    let follow_stroke = match state.follow_mode {
        FollowConstraintMode::Off => style.border_subtle,
        FollowConstraintMode::HighlightOnly => style.accent,
        FollowConstraintMode::SnapToScale => style.status_ok,
        FollowConstraintMode::ChordToneFollow => style.status_warn,
    };
    push_capped(
        cmds,
        Draw2dCommand::RoundedRect {
            rect: clamped_rect(follow_x, 14.0, follow_badge_w, 28.0),
            radii: [5.0; 4],
            fill: follow_fill,
            stroke: follow_stroke,
            stroke_width: style.stroke_strong,
            opacity: 1.0,
        },
        limit,
    );
    push_capped(
        cmds,
        Draw2dCommand::text(
            clamped_rect(follow_x + 10.0, 20.0, follow_badge_w - 16.0, 16.0),
            follow_mode_label(state.follow_mode),
            10.5,
            follow_stroke,
        ),
        limit,
    );

    let ppq_w = 88.0;
    let ppq_x = (follow_x - ppq_w - 8.0).max(pad + 420.0);
    push_capped(
        cmds,
        Draw2dCommand::RoundedRect {
            rect: clamped_rect(ppq_x, 14.0, ppq_w, 28.0),
            radii: [5.0; 4],
            fill: style.sunken_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        },
        limit,
    );
    push_capped(
        cmds,
        Draw2dCommand::text(
            clamped_rect(ppq_x + 10.0, 20.0, ppq_w - 16.0, 16.0),
            COPY_BADGE_PPQ,
            10.0,
            style.text_secondary,
        ),
        limit,
    );

    let theme_w = 72.0;
    let theme_x = (ppq_x - theme_w - 8.0).max(pad + 340.0);
    push_capped(
        cmds,
        Draw2dCommand::RoundedRect {
            rect: clamped_rect(theme_x, 14.0, theme_w, 28.0),
            radii: [5.0; 4],
            fill: style.sunken_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        },
        limit,
    );
    push_capped(
        cmds,
        Draw2dCommand::text(
            clamped_rect(theme_x + 10.0, 20.0, theme_w - 16.0, 16.0),
            style.theme_label,
            10.0,
            style.text_secondary,
        ),
        limit,
    );
}

fn push_kpi_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MidiGrooveChordViewState,
    rect: Rect,
    style: &GrooveChordThemeStyle,
    limit: usize,
) {
    let gap = 8.0;
    let card_count = 6_usize;
    let card_w = ((rect.width() - gap * ((card_count - 1) as f32)) / (card_count as f32)).max(40.0);
    let fold_val = if state.fold_in_scale {
        COPY_KPI_FOLD_ON
    } else {
        COPY_KPI_FOLD_OFF
    };
    let items: [(&str, String, Draw2dColor); 6] = [
        (
            COPY_KPI_GRID,
            quantize_grid_label(state.grid).to_string(),
            style.accent,
        ),
        (
            COPY_KPI_SWING,
            format!("{:.0}%", state.swing_percent.clamp(0.0, 100.0)),
            style.status_warn,
        ),
        (
            COPY_KPI_STRENGTH,
            format!("{:.0}%", state.strength_percent.clamp(0.0, 100.0)),
            style.status_ok,
        ),
        (
            COPY_KPI_DISPLAY,
            display_mode_label(state.display_mode).to_string(),
            style.accent,
        ),
        (
            COPY_KPI_FOLLOW,
            follow_mode_label(state.follow_mode).to_string(),
            style.status_ok,
        ),
        (COPY_KPI_FOLD, fold_val.to_string(), style.border_strong),
    ];

    for (idx, (label, val, accent)) in items.iter().enumerate() {
        let x = rect.origin.x + (idx as f32) * (card_w + gap);
        let card = clamped_rect(x, rect.origin.y, card_w, rect.height());
        push_capped(
            cmds,
            Draw2dCommand::RoundedRect {
                rect: card,
                radii: [6.0; 4],
                fill: style.card_bg,
                stroke: style.border_subtle,
                stroke_width: style.stroke_base,
                opacity: 1.0,
            },
            limit,
        );
        push_capped(
            cmds,
            Draw2dCommand::RoundedRect {
                rect: clamped_rect(x + 2.0, rect.origin.y + 7.0, 3.0, rect.height() - 14.0),
                radii: [1.5; 4],
                fill: *accent,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 1.0,
            },
            limit,
        );
        push_capped(
            cmds,
            Draw2dCommand::text(
                clamped_rect(x + 10.0, rect.origin.y + 6.0, card_w - 14.0, 14.0),
                *label,
                9.5,
                style.text_secondary,
            ),
            limit,
        );
        push_capped(
            cmds,
            Draw2dCommand::text(
                clamped_rect(x + 10.0, rect.origin.y + 22.0, card_w - 14.0, 18.0),
                val.clone(),
                12.5,
                style.text_primary,
            ),
            limit,
        );
    }
}

fn push_chord_track_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MidiGrooveChordViewState,
    viewport: &GrooveChordViewport,
    rect: Rect,
    key_col_w: f32,
    style: &GrooveChordThemeStyle,
    limit: usize,
) -> usize {
    push_capped(
        cmds,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: style.card_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        },
        limit,
    );
    push_capped(
        cmds,
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + 8.0,
                rect.origin.y + 10.0,
                key_col_w - 12.0,
                16.0,
            ),
            COPY_SECTION_CHORD_TRACK,
            10.5,
            style.text_secondary,
        ),
        limit,
    );

    let timeline_x = rect.origin.x + key_col_w;
    let timeline_w = (rect.width() - key_col_w - 4.0).max(0.0);
    let view_end = viewport.start_tick.saturating_add(viewport.span_ticks);
    let active_seg = state.active_chord_at(state.playhead_tick);
    let mut visible_chords = 0_usize;

    for seg in &state.chord_segments {
        if seg.end_tick <= viewport.start_tick || seg.start_tick >= view_end {
            continue;
        }
        visible_chords += 1;
        let x0 = tick_to_x(
            seg.start_tick.max(viewport.start_tick),
            viewport,
            timeline_x,
            timeline_w,
        );
        let x1 = tick_to_x(seg.end_tick.min(view_end), viewport, timeline_x, timeline_w);
        let seg_w = (x1 - x0 - 2.0).max(2.0);
        let is_active = active_seg.is_some_and(|a| a.segment_id == seg.segment_id);
        let (fill, stroke) = if is_active {
            (style.accent_soft, style.accent)
        } else {
            (style.sunken_bg, style.border_subtle)
        };
        if !push_capped(
            cmds,
            Draw2dCommand::RoundedRect {
                rect: clamped_rect(x0 + 1.0, rect.origin.y + 4.0, seg_w, rect.height() - 8.0),
                radii: [4.0; 4],
                fill,
                stroke,
                stroke_width: if is_active {
                    style.stroke_strong
                } else {
                    style.stroke_base
                },
                opacity: 1.0,
            },
            limit,
        ) {
            break;
        }
        push_capped(
            cmds,
            Draw2dCommand::text(
                clamped_rect(
                    x0 + 8.0,
                    rect.origin.y + 10.0,
                    (seg_w - 12.0).max(0.0),
                    16.0,
                ),
                seg.label.clone(),
                10.5,
                if is_active {
                    style.text_primary
                } else {
                    style.text_secondary
                },
            ),
            limit,
        );
    }

    if visible_chords == 0 {
        push_capped(
            cmds,
            Draw2dCommand::text(
                clamped_rect(timeline_x + 12.0, rect.origin.y + 10.0, 200.0, 16.0),
                COPY_SECTION_EMPTY_CHORDS,
                10.0,
                style.text_secondary,
            ),
            limit,
        );
    }

    visible_chords
}

fn collect_visible_pitches(
    state: &MidiGrooveChordViewState,
    viewport: &GrooveChordViewport,
    active_chord: Option<&ChordTrackSegmentVm>,
) -> Vec<u8> {
    let low = viewport.pitch_low.min(viewport.pitch_high);
    let high = viewport.pitch_low.max(viewport.pitch_high);
    let mut rows = Vec::new();
    for pitch in (low..=high).rev() {
        if state.fold_in_scale
            && let Some(seg) = active_chord
            && !pitch_class_allowed(seg, pitch, FollowConstraintMode::SnapToScale)
        {
            continue;
        }
        rows.push(pitch);
    }
    if rows.is_empty() {
        rows.push(60);
    }
    rows
}

fn push_piano_roll(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MidiGrooveChordViewState,
    viewport: &GrooveChordViewport,
    rect: Rect,
    key_col_w: f32,
    style: &GrooveChordThemeStyle,
    limit: usize,
) -> (usize, usize) {
    push_capped(
        cmds,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: style.sunken_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        },
        limit,
    );

    let header_h = 24.0;
    push_capped(
        cmds,
        Draw2dCommand::text(
            clamped_rect(rect.origin.x + 8.0, rect.origin.y + 4.0, 240.0, 16.0),
            COPY_SECTION_PIANO_ROLL,
            10.0,
            style.text_secondary,
        ),
        limit,
    );
    push_capped(
        cmds,
        Draw2dCommand::Line {
            start: Vec2::new(rect.origin.x, rect.origin.y + header_h),
            end: Vec2::new(rect.origin.x + rect.width(), rect.origin.y + header_h),
            color: style.divider,
            width: style.stroke_base,
            opacity: 1.0,
        },
        limit,
    );

    let body_y = rect.origin.y + header_h;
    let body_h = (rect.height() - header_h).max(16.0);
    let timeline_x = rect.origin.x + key_col_w;
    let timeline_w = (rect.width() - key_col_w - 2.0).max(16.0);
    let active_chord = lookup_active_segment(&state.chord_segments, state.playhead_tick);
    let rows = collect_visible_pitches(state, viewport, active_chord);
    let row_h = (body_h / (rows.len() as f32)).max(4.0);

    for (idx, pitch) in rows.iter().enumerate() {
        let y = body_y + (idx as f32) * row_h;
        let in_scale = active_chord
            .is_some_and(|seg| pitch_class_allowed(seg, *pitch, FollowConstraintMode::SnapToScale));
        let in_chord = active_chord.is_some_and(|seg| {
            pitch_class_allowed(seg, *pitch, FollowConstraintMode::ChordToneFollow)
        });
        let row_fill = match (state.follow_mode, in_chord, in_scale) {
            (FollowConstraintMode::ChordToneFollow, true, _) => style.status_warn_soft,
            (FollowConstraintMode::HighlightOnly | FollowConstraintMode::SnapToScale, true, _) => {
                style.accent_soft
            }
            (
                FollowConstraintMode::HighlightOnly
                | FollowConstraintMode::SnapToScale
                | FollowConstraintMode::ChordToneFollow,
                false,
                true,
            ) => style.card_bg,
            _ if is_black_key(*pitch) => style.panel_bg,
            _ => style.sunken_bg,
        };
        if !push_capped(
            cmds,
            Draw2dCommand::Rect {
                rect: clamped_rect(timeline_x, y, timeline_w, row_h),
                fill: row_fill,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: if in_chord { 0.42 } else { 0.85 },
            },
            limit,
        ) {
            break;
        }
        let key_fill = if is_black_key(*pitch) {
            style.panel_bg
        } else {
            style.card_bg
        };
        push_capped(
            cmds,
            Draw2dCommand::Rect {
                rect: clamped_rect(rect.origin.x + 1.0, y, key_col_w - 2.0, row_h),
                fill: key_fill,
                stroke: style.border_subtle,
                stroke_width: 0.5,
                opacity: 1.0,
            },
            limit,
        );
        if *pitch % 12 == 0 || row_h >= 12.0 {
            push_capped(
                cmds,
                Draw2dCommand::text(
                    clamped_rect(rect.origin.x + 6.0, y + 1.0, key_col_w - 10.0, row_h),
                    format!("{}{}", pitch_name_zh(*pitch), (*pitch as i32 / 12) - 1),
                    8.5,
                    style.text_secondary,
                ),
                limit,
            );
        }
    }

    let step = state.grid.step_ticks().max(AUTHORITATIVE_PPQ / 16);
    let view_end = viewport.start_tick.saturating_add(viewport.span_ticks);
    let mut max_lines = 48_usize;
    let first_beat = viewport.start_tick / AUTHORITATIVE_PPQ;
    let last_beat = view_end / AUTHORITATIVE_PPQ;
    let beat_stride = ((last_beat.saturating_sub(first_beat)) / 24).max(1);
    let mut beat = first_beat;
    while beat <= last_beat && max_lines > 0 {
        let tick = beat.saturating_mul(AUTHORITATIVE_PPQ);
        let x = tick_to_x(tick, viewport, timeline_x, timeline_w);
        let is_bar = beat % 4 == 0;
        if matches!(
            state.display_mode,
            GrooveGridDisplayMode::RawOnly | GrooveGridDisplayMode::DualOverlay
        ) {
            push_capped(
                cmds,
                Draw2dCommand::Line {
                    start: Vec2::new(x, body_y),
                    end: Vec2::new(x, body_y + body_h),
                    color: if is_bar {
                        style.border_strong
                    } else {
                        style.divider
                    },
                    width: if is_bar { 1.1 } else { 0.7 },
                    opacity: if is_bar { 0.85 } else { 0.5 },
                },
                limit,
            );
        }
        if matches!(
            state.display_mode,
            GrooveGridDisplayMode::GrooveOnly | GrooveGridDisplayMode::DualOverlay
        ) {
            let offset = groove_offset_for_step(
                state.humanize_seed,
                beat,
                state.swing_percent,
                state.strength_percent,
                state.grid,
            );
            let groove_tick = if offset >= 0 {
                tick.saturating_add(offset.unsigned_abs())
            } else {
                tick.saturating_sub(offset.unsigned_abs())
            };
            let gx = tick_to_x(
                groove_tick.clamp(viewport.start_tick, view_end),
                viewport,
                timeline_x,
                timeline_w,
            );
            if (gx - x).abs() >= 0.5 || state.display_mode == GrooveGridDisplayMode::GrooveOnly {
                push_capped(
                    cmds,
                    Draw2dCommand::Line {
                        start: Vec2::new(gx, body_y),
                        end: Vec2::new(gx, body_y + body_h),
                        color: style.status_warn,
                        width: 0.9,
                        opacity: 0.65,
                    },
                    limit,
                );
            }
        }
        beat = beat.saturating_add(beat_stride);
        max_lines -= 1;
    }

    let mut visible_notes = 0_usize;
    let _ = step;
    for note in &state.notes {
        let start = note.effective_start_tick();
        let end = start.saturating_add(note.duration_ticks);
        if end <= viewport.start_tick || start >= view_end {
            continue;
        }
        let Some(row_idx) = rows.iter().position(|p| *p == note.pitch) else {
            continue;
        };
        visible_notes += 1;
        let y = body_y + (row_idx as f32) * row_h + 1.0;
        let h = (row_h - 2.0).max(3.0);
        let x0 = tick_to_x(
            start.max(viewport.start_tick),
            viewport,
            timeline_x,
            timeline_w,
        );
        let x1 = tick_to_x(end.min(view_end), viewport, timeline_x, timeline_w);
        let w = (x1 - x0).max(4.0);
        if note.groove_offset_ticks != 0 && state.display_mode == GrooveGridDisplayMode::DualOverlay
        {
            let rx0 = tick_to_x(
                note.raw_start_tick.max(viewport.start_tick),
                viewport,
                timeline_x,
                timeline_w,
            );
            push_capped(
                cmds,
                Draw2dCommand::RoundedRect {
                    rect: clamped_rect(rx0, y, w, h),
                    radii: [2.0; 4],
                    fill: style.none,
                    stroke: style.border_strong,
                    stroke_width: 0.8,
                    opacity: 0.55,
                },
                limit,
            );
        }
        let note_fill = if note.selected {
            style.accent
        } else {
            style.status_ok
        };
        let note_stroke = if note.selected {
            style.on_accent
        } else {
            style.border_strong
        };
        if !push_capped(
            cmds,
            Draw2dCommand::RoundedRect {
                rect: clamped_rect(x0, y, w, h),
                radii: [3.0; 4],
                fill: note_fill,
                stroke: note_stroke,
                stroke_width: style.stroke_base,
                opacity: 0.92,
            },
            limit,
        ) {
            break;
        }
    }

    if state.playhead_tick >= viewport.start_tick && state.playhead_tick <= view_end {
        let px = tick_to_x(state.playhead_tick, viewport, timeline_x, timeline_w);
        push_capped(
            cmds,
            Draw2dCommand::Line {
                start: Vec2::new(px, body_y),
                end: Vec2::new(px, body_y + body_h),
                color: style.status_error,
                width: style.stroke_strong,
                opacity: 1.0,
            },
            limit,
        );
    }

    (visible_notes, rows.len())
}

fn push_mpe_lanes(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MidiGrooveChordViewState,
    rect: Rect,
    key_col_w: f32,
    style: &GrooveChordThemeStyle,
    lane_limit: usize,
) {
    let start_len = cmds.len();
    let max_len = start_len.saturating_add(lane_limit);
    push_capped(
        cmds,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: style.card_bg,
            stroke: style.border_subtle,
            stroke_width: style.stroke_base,
            opacity: 1.0,
        },
        max_len,
    );

    let title_h = 22.0;
    push_capped(
        cmds,
        Draw2dCommand::text(
            clamped_rect(rect.origin.x + 8.0, rect.origin.y + 4.0, 260.0, 14.0),
            COPY_SECTION_MPE_LANES,
            10.0,
            style.text_secondary,
        ),
        max_len,
    );

    let lanes_y = rect.origin.y + title_h;
    let lanes_h = (rect.height() - title_h - 4.0).max(24.0);
    let each_h = lanes_h / 3.0;
    let plot_x = rect.origin.x + key_col_w;
    let plot_w = (rect.width() - key_col_w - 10.0).max(20.0);

    for (idx, lane) in state.mpe_lanes.iter().enumerate() {
        let ly = lanes_y + (idx as f32) * each_h;
        let is_active = lane.kind == state.active_lane;
        let line_color = match lane.kind {
            MpeLaneKind::PitchBend => style.accent,
            MpeLaneKind::Slide => style.status_warn,
            MpeLaneKind::Pressure => style.status_ok,
        };
        push_capped(
            cmds,
            Draw2dCommand::Rect {
                rect: clamped_rect(plot_x, ly + 2.0, plot_w, (each_h - 4.0).max(8.0)),
                fill: if is_active {
                    style.sunken_bg
                } else {
                    style.panel_bg
                },
                stroke: if is_active {
                    line_color
                } else {
                    style.border_subtle
                },
                stroke_width: if is_active { style.stroke_strong } else { 0.7 },
                opacity: 1.0,
            },
            max_len,
        );
        push_capped(
            cmds,
            Draw2dCommand::text(
                clamped_rect(rect.origin.x + 8.0, ly + 6.0, key_col_w - 12.0, 14.0),
                lane_kind_label(lane.kind),
                9.5,
                if is_active {
                    style.text_primary
                } else {
                    style.text_secondary
                },
            ),
            max_len,
        );
        push_capped(
            cmds,
            Draw2dCommand::text(
                clamped_rect(rect.origin.x + 8.0, ly + 20.0, key_col_w - 12.0, 12.0),
                curve_mode_label(lane.curve_mode),
                8.5,
                style.text_secondary,
            ),
            max_len,
        );

        let base_norm = lane.normalized_height(lane.default_value);
        let plot_top = ly + 6.0;
        let plot_h = (each_h - 12.0).max(6.0);
        let base_y = plot_top + (1.0 - base_norm) * plot_h;
        push_capped(
            cmds,
            Draw2dCommand::Line {
                start: Vec2::new(plot_x + 2.0, base_y),
                end: Vec2::new(plot_x + plot_w - 2.0, base_y),
                color: style.divider,
                width: 0.8,
                opacity: 0.7,
            },
            max_len,
        );

        let seg_count = 32_usize;
        let denom = seg_count as f32;
        let mut prev_pt = Vec2::new(
            plot_x + 2.0,
            plot_top + (1.0 - lane.normalized_height(lane.sample_normalized(0.0))) * plot_h,
        );
        for s_idx in 1..=seg_count {
            let t = (s_idx as f32) / denom;
            let val = lane.sample_normalized(t);
            let curr_pt = Vec2::new(
                plot_x + 2.0 + t * (plot_w - 4.0),
                plot_top + (1.0 - lane.normalized_height(val)) * plot_h,
            );
            if !push_capped(
                cmds,
                Draw2dCommand::Line {
                    start: prev_pt,
                    end: curr_pt,
                    color: line_color,
                    width: if is_active { 1.9 } else { 1.3 },
                    opacity: if lane.active { 1.0 } else { 0.45 },
                },
                max_len,
            ) {
                break;
            }
            if s_idx % 8 == 0 && is_active {
                let _ = push_capped(
                    cmds,
                    Draw2dCommand::RoundedRect {
                        rect: clamped_rect(curr_pt.x - 2.5, curr_pt.y - 2.5, 5.0, 5.0),
                        radii: [2.5; 4],
                        fill: style.card_bg,
                        stroke: line_color,
                        stroke_width: 1.2,
                        opacity: 1.0,
                    },
                    max_len,
                );
            }
            prev_pt = curr_pt;
        }

        if idx == 0 && COMPILED_MPE_POINTS > 0 {
            let peak = lane.sample_normalized(0.25);
            push_capped(
                cmds,
                Draw2dCommand::text(
                    clamped_rect(plot_x + plot_w - 92.0, ly + 4.0, 86.0, 12.0),
                    format!("{peak:+.2} {COPY_FOOTER_UNIT_SEMITONE}"),
                    8.5,
                    style.text_secondary,
                ),
                max_len,
            );
        }
    }
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MidiGrooveChordViewState,
    rect: Rect,
    main_cmds: usize,
    lane_cmds: usize,
    clamped: bool,
    style: &GrooveChordThemeStyle,
    limit: usize,
) {
    let total = main_cmds.saturating_add(lane_cmds);
    let status_text = if clamped {
        COPY_FOOTER_BUDGET_CLAMPED
    } else {
        COPY_FOOTER_BUDGET_OK
    };
    let summary = format!(
        "{status_text} · 主视图 {main_cmds}/{MAIN_ROLL_MAX_DRAW_COMMANDS} · 表情泳道 {lane_cmds}/{MPE_LANES_MAX_DRAW_COMMANDS} · 合计 {total}/{MIDI_GROOVE_CHORD_MAX_DRAW_COMMANDS} · {COPY_FOOTER_SEED_LABEL} {:08X}",
        state.humanize_seed & 0xFFFF_FFFF
    );
    push_capped(
        cmds,
        Draw2dCommand::Rect {
            rect,
            fill: style.panel_bg,
            stroke: style.border_subtle,
            stroke_width: 0.8,
            opacity: 1.0,
        },
        limit,
    );
    push_capped(
        cmds,
        Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + 12.0,
                rect.origin.y + 6.0,
                rect.width() - 24.0,
                16.0,
            ),
            summary,
            9.5,
            if clamped {
                style.status_warn
            } else {
                style.text_secondary
            },
        ),
        limit,
    );
}

#[must_use]
pub fn render_midi_groove_chord_view(
    state: &MidiGrooveChordViewState,
    viewport: GrooveChordViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, GrooveChordRenderStats) {
    let style = resolve_theme_style(theme);
    let width = viewport.width.max(320.0);
    let height = viewport.height.max(240.0);
    let pad = 12.0;
    let key_col_w = 88.0;
    let mut cmds = Vec::with_capacity(256);

    push_capped(
        &mut cmds,
        Draw2dCommand::Rect {
            rect: clamped_rect(0.0, 0.0, width, height),
            fill: style.canvas_bg,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        },
        MAIN_ROLL_MAX_DRAW_COMMANDS,
    );
    push_header(
        &mut cmds,
        state,
        width,
        pad,
        &style,
        MAIN_ROLL_MAX_DRAW_COMMANDS,
    );
    push_kpi_strip(
        &mut cmds,
        state,
        clamped_rect(pad, 66.0, width - pad * 2.0, 48.0),
        &style,
        MAIN_ROLL_MAX_DRAW_COMMANDS,
    );
    let visible_chords = push_chord_track_strip(
        &mut cmds,
        state,
        &viewport,
        clamped_rect(pad, 122.0, width - pad * 2.0, 36.0),
        key_col_w,
        &style,
        MAIN_ROLL_MAX_DRAW_COMMANDS,
    );

    let footer_h = 28.0;
    let mpe_h = (height * 0.27).clamp(140.0, 210.0);
    let roll_y = 166.0;
    let roll_h = (height - roll_y - mpe_h - footer_h - 18.0).max(120.0);
    let (visible_notes, visible_rows) = push_piano_roll(
        &mut cmds,
        state,
        &viewport,
        clamped_rect(pad, roll_y, width - pad * 2.0, roll_h),
        key_col_w,
        &style,
        MAIN_ROLL_MAX_DRAW_COMMANDS,
    );
    let main_commands = cmds.len();

    let mpe_y = roll_y + roll_h + 8.0;
    push_mpe_lanes(
        &mut cmds,
        state,
        clamped_rect(pad, mpe_y, width - pad * 2.0, mpe_h),
        key_col_w,
        &style,
        MPE_LANES_MAX_DRAW_COMMANDS.saturating_sub(4),
    );
    let lane_commands = cmds.len().saturating_sub(main_commands);

    let footer_limit = MIDI_GROOVE_CHORD_MAX_DRAW_COMMANDS;
    let pre_clamped = main_commands >= MAIN_ROLL_MAX_DRAW_COMMANDS
        || lane_commands >= MPE_LANES_MAX_DRAW_COMMANDS;
    push_footer(
        &mut cmds,
        state,
        clamped_rect(0.0, height - footer_h, width, footer_h),
        main_commands,
        lane_commands,
        pre_clamped,
        &style,
        footer_limit,
    );

    let total_commands = cmds.len();
    let clamped = pre_clamped || total_commands >= MIDI_GROOVE_CHORD_MAX_DRAW_COMMANDS;
    let stats = GrooveChordRenderStats {
        main_commands,
        lane_commands,
        total_commands,
        clamped,
        visible_chords,
        visible_notes,
        visible_rows,
    };
    (cmds, stats)
}
