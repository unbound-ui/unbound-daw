use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::podcast_dialogue_ui::copy;
use crate::views::podcast_dialogue_ui::hit_test::PodcastDialogueLayout;
use crate::views::podcast_dialogue_ui::state::{
    MAX_DUCKING_DEPTH_DB, MAX_RENDERED_DUCKING_POINTS, MAX_RENDERED_SPEAKERS,
    MAX_RENDERED_TRIM_CANDIDATES, MAX_RENDERED_VAD_RIBBONS, MIN_DUCKING_DEPTH_DB,
    PODCAST_DIALOGUE_MAX_PRIMITIVES, PodcastDialogueRenderReport, PodcastDialogueViewState,
    clamp_f32, sanitize_f32,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct DialoguePalette {
    canvas_bg: Rgba8,
    panel_bg: Rgba8,
    card_bg: Rgba8,
    card_selected_bg: Rgba8,
    border_subtle: Rgba8,
    border_strong: Rgba8,
    grid_line: Rgba8,
    text_primary: Rgba8,
    text_secondary: Rgba8,
    text_muted: Rgba8,
    accent_primary: Rgba8,
    accent_secondary: Rgba8,
    trim_active_fill: Rgba8,
    trim_active_stroke: Rgba8,
    trim_exempt_fill: Rgba8,
    trim_exempt_stroke: Rgba8,
    ducking_total_line: Rgba8,
    ducking_voice_line: Rgba8,
    playhead_line: Rgba8,
    speaking_indicator: Rgba8,
    tokens: &'static StudioThemeTokens,
}

impl DialoguePalette {
    fn from_theme(theme: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme);
        Self {
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            card_selected_bg: tokens.surface.overlay,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            grid_line: tokens.timeline.grid_beat,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_muted: tokens.text.disabled,
            accent_primary: tokens.accent.primary,
            accent_secondary: tokens.accent.hover,
            trim_active_fill: tokens.status.warning.with_alpha(52),
            trim_active_stroke: tokens.status.warning,
            trim_exempt_fill: tokens.status.success.with_alpha(38),
            trim_exempt_stroke: tokens.status.success,
            ducking_total_line: tokens.accent.primary,
            ducking_voice_line: tokens.acoustic_meter.yellow,
            playhead_line: tokens.timeline.playhead,
            speaking_indicator: tokens.status.success,
            tokens,
        }
    }

    fn track_accent(&self, color_slot: u8) -> Rgba8 {
        self.tokens.track_swatch(color_slot as usize).accent_bar
    }

    fn track_fill(&self, color_slot: u8) -> Rgba8 {
        self.tokens.track_swatch(color_slot as usize).fill
    }
}

fn clamp_rect_to_root(rect: Rect, root: Rect) -> Rect {
    let max_x = root.origin.x + root.size.x;
    let max_y = root.origin.y + root.size.y;
    let x = clamp_f32(rect.origin.x, root.origin.x, max_x);
    let y = clamp_f32(rect.origin.y, root.origin.y, max_y);
    let w = clamp_f32(rect.size.x, 0.0, (max_x - x).max(0.0));
    let h = clamp_f32(rect.size.y, 0.0, (max_y - y).max(0.0));
    Rect::new(x, y, w, h)
}

fn clamp_vec_to_root(pos: Vec2, root: Rect) -> Vec2 {
    let max_x = root.origin.x + root.size.x;
    let max_y = root.origin.y + root.size.y;
    Vec2::new(
        clamp_f32(pos.x, root.origin.x, max_x),
        clamp_f32(pos.y, root.origin.y, max_y),
    )
}

pub fn render_podcast_dialogue(
    state: &PodcastDialogueViewState,
    bounds: Rect,
    theme: DawThemeId,
    commands: &mut Vec<Draw2dCommand>,
) -> PodcastDialogueRenderReport {
    let start_len = commands.len();
    let layout = PodcastDialogueLayout::compute(state, bounds);
    let palette = DialoguePalette::from_theme(theme);
    let duration_ms = state.safe_viewport_duration_ms();

    let chrome_start = commands.len();
    push_chrome_and_ruler(state, &layout, &palette, duration_ms, commands);
    let chrome_primitives = commands.len().saturating_sub(chrome_start);

    let lane_start = commands.len();
    let rendered_speakers = push_speaker_lanes(state, &layout, &palette, commands);
    let speaker_lane_primitives = commands.len().saturating_sub(lane_start);

    let vad_start = commands.len();
    let rendered_vad_ribbons = push_vad_ribbons(state, &layout, &palette, duration_ms, commands);
    let vad_ribbon_primitives = commands.len().saturating_sub(vad_start);

    let trim_start = commands.len();
    let rendered_trim_candidates = if state.show_trim_preview {
        push_trim_candidates(state, &layout, &palette, duration_ms, commands)
    } else {
        0
    };
    let trim_preview_primitives = commands.len().saturating_sub(trim_start);

    let ducking_start = commands.len();
    let rendered_ducking_points = if state.show_ducking_overlay {
        push_ducking_overlay(state, &layout, &palette, duration_ms, commands)
    } else {
        0
    };
    let ducking_overlay_primitives = commands.len().saturating_sub(ducking_start);

    push_playhead(state, &layout, &palette, duration_ms, commands);

    let added = commands.len().saturating_sub(start_len);
    let budget_clamped = added > PODCAST_DIALOGUE_MAX_PRIMITIVES;
    if budget_clamped {
        commands.truncate(start_len + PODCAST_DIALOGUE_MAX_PRIMITIVES);
    }

    let total_primitives = commands.len().saturating_sub(start_len);
    PodcastDialogueRenderReport {
        theme,
        total_primitives,
        chrome_primitives,
        speaker_lane_primitives,
        vad_ribbon_primitives,
        trim_preview_primitives,
        ducking_overlay_primitives,
        rendered_speakers,
        rendered_vad_ribbons,
        rendered_trim_candidates,
        rendered_ducking_points,
        budget_clamped,
    }
}

fn push_chrome_and_ruler(
    state: &PodcastDialogueViewState,
    layout: &PodcastDialogueLayout,
    palette: &DialoguePalette,
    duration_ms: u64,
    commands: &mut Vec<Draw2dCommand>,
) {
    commands.push(Draw2dCommand::RoundedRect {
        rect: layout.root,
        radii: [4.0; 4],
        fill: palette.canvas_bg.to_draw2d(),
        stroke: palette.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::RoundedRect {
        rect: clamp_rect_to_root(layout.toolbar, layout.root),
        radii: [6.0; 4],
        fill: palette.panel_bg.to_draw2d(),
        stroke: palette.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_w = (layout.apply_trim_button.origin.x - layout.toolbar.origin.x - 16.0).max(80.0);
    let title_rect = clamp_rect_to_root(
        Rect::new(
            layout.toolbar.origin.x + 10.0,
            layout.toolbar.origin.y + 4.0,
            title_w * 0.55,
            18.0,
        ),
        layout.root,
    );
    commands.push(Draw2dCommand::text(
        title_rect,
        copy::TITLE_WORKBENCH,
        13.0,
        palette.text_primary.to_draw2d(),
    ));

    let saved_rect = clamp_rect_to_root(
        Rect::new(
            layout.toolbar.origin.x + 10.0,
            layout.toolbar.origin.y + 21.0,
            title_w,
            15.0,
        ),
        layout.root,
    );
    commands.push(Draw2dCommand::text(
        saved_rect,
        copy::format_saved_summary_zh(state.effective_saved_ms()),
        11.0,
        palette.text_secondary.to_draw2d(),
    ));

    let apply_rect = clamp_rect_to_root(layout.apply_trim_button, layout.root);
    commands.push(Draw2dCommand::RoundedRect {
        rect: apply_rect,
        radii: [4.0; 4],
        fill: if state.show_trim_preview {
            palette.accent_primary.to_draw2d()
        } else {
            palette.card_bg.to_draw2d()
        },
        stroke: palette.accent_primary.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        clamp_rect_to_root(
            Rect::new(
                apply_rect.origin.x + 6.0,
                apply_rect.origin.y + 4.0,
                (apply_rect.size.x - 12.0).max(20.0),
                18.0,
            ),
            layout.root,
        ),
        copy::ACTION_PREVIEW_SILENCE_TRIM,
        11.0,
        palette.text_primary.to_draw2d(),
    ));

    let undo_rect = clamp_rect_to_root(layout.undo_trim_button, layout.root);
    commands.push(Draw2dCommand::RoundedRect {
        rect: undo_rect,
        radii: [4.0; 4],
        fill: palette.card_bg.to_draw2d(),
        stroke: palette.border_strong.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        clamp_rect_to_root(
            Rect::new(
                undo_rect.origin.x + 6.0,
                undo_rect.origin.y + 4.0,
                (undo_rect.size.x - 12.0).max(20.0),
                18.0,
            ),
            layout.root,
        ),
        copy::ACTION_UNDO_SILENCE_TRIM,
        11.0,
        palette.text_primary.to_draw2d(),
    ));

    let slider_rect = clamp_rect_to_root(layout.ducking_slider, layout.root);
    commands.push(Draw2dCommand::RoundedRect {
        rect: slider_rect,
        radii: [4.0; 4],
        fill: palette.card_bg.to_draw2d(),
        stroke: palette.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let depth_db = state.inferred_ducking_depth_db();
    let depth_norm = ((depth_db - MIN_DUCKING_DEPTH_DB)
        / (MAX_DUCKING_DEPTH_DB - MIN_DUCKING_DEPTH_DB))
        .clamp(0.0, 1.0) as f32;
    let fill_w = (slider_rect.size.x * depth_norm).max(4.0);
    commands.push(Draw2dCommand::RoundedRect {
        rect: clamp_rect_to_root(
            Rect::new(
                slider_rect.origin.x,
                slider_rect.origin.y,
                fill_w,
                slider_rect.size.y,
            ),
            layout.root,
        ),
        radii: [4.0; 4],
        fill: palette.accent_secondary.with_alpha(96).to_draw2d(),
        stroke: palette.accent_secondary.to_draw2d(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        clamp_rect_to_root(
            Rect::new(
                slider_rect.origin.x + 6.0,
                slider_rect.origin.y + 4.0,
                (slider_rect.size.x - 12.0).max(20.0),
                18.0,
            ),
            layout.root,
        ),
        format!(
            "{} {}",
            copy::LABEL_DUCKING_DEPTH,
            copy::format_gain_db_zh(depth_db)
        ),
        10.5,
        palette.text_primary.to_draw2d(),
    ));

    let ruler_rect = clamp_rect_to_root(layout.ruler, layout.root);
    commands.push(Draw2dCommand::RoundedRect {
        rect: ruler_rect,
        radii: [4.0; 4],
        fill: palette.panel_bg.to_draw2d(),
        stroke: palette.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let tick_count = 6usize;
    for tick in 0..=tick_count {
        let ratio = (tick as f64) / (tick_count as f64);
        let tick_ms = (ratio * (duration_ms as f64)).round() as u64;
        let x = layout.time_ms_to_x(tick_ms, duration_ms);
        commands.push(Draw2dCommand::Line {
            start: clamp_vec_to_root(Vec2::new(x, ruler_rect.origin.y + 14.0), layout.root),
            end: clamp_vec_to_root(
                Vec2::new(x, ruler_rect.origin.y + ruler_rect.size.y),
                layout.root,
            ),
            color: palette.border_strong.to_draw2d(),
            width: 1.0,
            opacity: 1.0,
        });
        if tick < tick_count {
            let label_rect = clamp_rect_to_root(
                Rect::new(x + 3.0, ruler_rect.origin.y + 2.0, 44.0, 14.0),
                layout.root,
            );
            commands.push(Draw2dCommand::text(
                label_rect,
                copy::format_ruler_time_ms(tick_ms),
                10.0,
                palette.text_muted.to_draw2d(),
            ));
        }
    }
}

fn push_speaker_lanes(
    state: &PodcastDialogueViewState,
    layout: &PodcastDialogueLayout,
    palette: &DialoguePalette,
    commands: &mut Vec<Draw2dCommand>,
) -> usize {
    let lanes_bg = clamp_rect_to_root(layout.timeline_lanes, layout.root);
    commands.push(Draw2dCommand::RoundedRect {
        rect: lanes_bg,
        radii: [4.0; 4],
        fill: palette.panel_bg.to_draw2d(),
        stroke: palette.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if state.speakers.is_empty() {
        let empty_rect = clamp_rect_to_root(
            Rect::new(
                layout.timeline_lanes.origin.x + 12.0,
                layout.timeline_lanes.origin.y + 12.0,
                (layout.timeline_lanes.size.x - 24.0).max(60.0),
                22.0,
            ),
            layout.root,
        );
        commands.push(Draw2dCommand::text(
            empty_rect,
            copy::LABEL_EMPTY_SPEAKERS,
            12.0,
            palette.text_muted.to_draw2d(),
        ));
        return 0;
    }

    let mut rendered = 0usize;
    for (idx, speaker) in state
        .speakers
        .iter()
        .take(MAX_RENDERED_SPEAKERS)
        .enumerate()
    {
        let header_rect = clamp_rect_to_root(layout.speaker_header_rect(idx), layout.root);
        let lane_rect = clamp_rect_to_root(layout.speaker_lane_rect(idx), layout.root);
        let swatch_accent = palette.track_accent(speaker.color_slot);

        commands.push(Draw2dCommand::RoundedRect {
            rect: header_rect,
            radii: [4.0; 4],
            fill: if speaker.selected {
                palette.card_selected_bg.to_draw2d()
            } else {
                palette.card_bg.to_draw2d()
            },
            stroke: if speaker.selected {
                palette.accent_primary.to_draw2d()
            } else {
                palette.border_subtle.to_draw2d()
            },
            stroke_width: if speaker.selected { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        commands.push(Draw2dCommand::RoundedRect {
            rect: clamp_rect_to_root(
                Rect::new(
                    header_rect.origin.x + 2.0,
                    header_rect.origin.y + 2.0,
                    4.0,
                    (header_rect.size.y - 4.0).max(6.0),
                ),
                layout.root,
            ),
            radii: [2.0; 4],
            fill: swatch_accent.to_draw2d(),
            stroke: swatch_accent.to_draw2d(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let name_rect = clamp_rect_to_root(
            Rect::new(
                header_rect.origin.x + 10.0,
                header_rect.origin.y + 2.0,
                (header_rect.size.x - 24.0).max(32.0),
                (header_rect.size.y * 0.5).max(12.0),
            ),
            layout.root,
        );
        commands.push(Draw2dCommand::text(
            name_rect,
            format!("{} · {}", speaker.display_name, speaker.role.label_zh()),
            11.0,
            palette.text_primary.to_draw2d(),
        ));

        if header_rect.size.y >= 28.0 {
            let meter_rect = clamp_rect_to_root(
                Rect::new(
                    header_rect.origin.x + 10.0,
                    header_rect.origin.y + header_rect.size.y * 0.52,
                    (header_rect.size.x - 20.0).max(32.0),
                    (header_rect.size.y * 0.44).max(10.0),
                ),
                layout.root,
            );
            let status_word = if speaker.speaking_active {
                copy::LABEL_SPEAKING_ACTIVE
            } else {
                copy::LABEL_SPEAKING_IDLE
            };
            commands.push(Draw2dCommand::text(
                meter_rect,
                format!(
                    "{status_word} {}",
                    copy::format_gain_db_zh(speaker.dugan_gain_db)
                ),
                9.5,
                if speaker.speaking_active {
                    palette.speaking_indicator.to_draw2d()
                } else {
                    palette.text_secondary.to_draw2d()
                },
            ));
        }

        commands.push(Draw2dCommand::RoundedRect {
            rect: lane_rect,
            radii: [2.0; 4],
            fill: if idx % 2 == 0 {
                palette.canvas_bg.to_draw2d()
            } else {
                palette.card_bg.with_alpha(180).to_draw2d()
            },
            stroke: palette.grid_line.to_draw2d(),
            stroke_width: 0.5,
            opacity: 1.0,
        });

        rendered += 1;
    }

    rendered
}

fn push_vad_ribbons(
    state: &PodcastDialogueViewState,
    layout: &PodcastDialogueLayout,
    palette: &DialoguePalette,
    duration_ms: u64,
    commands: &mut Vec<Draw2dCommand>,
) -> usize {
    if layout.visible_speakers == 0 {
        return 0;
    }

    let mut rendered = 0usize;
    for ribbon in state.vad_ribbons.iter().take(MAX_RENDERED_VAD_RIBBONS) {
        if ribbon.speaker_index >= layout.visible_speakers {
            continue;
        }
        let lane = layout.speaker_lane_rect(ribbon.speaker_index);
        let x0 = layout.time_ms_to_x(ribbon.start_ms, duration_ms);
        let x1 = layout.time_ms_to_x(ribbon.end_ms.max(ribbon.start_ms), duration_ms);
        let width = (x1 - x0).max(3.0);
        let conf = sanitize_f32(ribbon.confidence, 0.5).clamp(0.2, 1.0);
        let ribbon_h = (lane.size.y * (0.38 + conf * 0.42)).max(6.0);
        let ribbon_y = lane.origin.y + (lane.size.y - ribbon_h) * 0.5;
        let color_slot = state
            .speakers
            .get(ribbon.speaker_index)
            .map_or(ribbon.speaker_index as u8, |s| s.color_slot);
        let fill = palette.track_fill(color_slot).with_alpha(178);
        let stroke = palette.track_accent(color_slot);

        commands.push(Draw2dCommand::RoundedRect {
            rect: clamp_rect_to_root(Rect::new(x0, ribbon_y, width, ribbon_h), layout.root),
            radii: [3.0; 4],
            fill: fill.to_draw2d(),
            stroke: stroke.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        rendered += 1;
    }

    rendered
}

fn push_trim_candidates(
    state: &PodcastDialogueViewState,
    layout: &PodcastDialogueLayout,
    palette: &DialoguePalette,
    duration_ms: u64,
    commands: &mut Vec<Draw2dCommand>,
) -> usize {
    let mut rendered = 0usize;
    for candidate in state
        .trim_candidates
        .iter()
        .take(MAX_RENDERED_TRIM_CANDIDATES)
    {
        let rect = clamp_rect_to_root(
            layout.trim_candidate_rect(candidate.start_ms, candidate.end_ms, duration_ms),
            layout.root,
        );
        let (fill, stroke) = if candidate.exempt {
            (palette.trim_exempt_fill, palette.trim_exempt_stroke)
        } else {
            (palette.trim_active_fill, palette.trim_active_stroke)
        };

        commands.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [2.0; 4],
            fill: fill.to_draw2d(),
            stroke: stroke.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let cap_rect = clamp_rect_to_root(
            Rect::new(rect.origin.x, rect.origin.y, rect.size.x, 5.0),
            layout.root,
        );
        commands.push(Draw2dCommand::RoundedRect {
            rect: cap_rect,
            radii: [2.0; 4],
            fill: stroke.to_draw2d(),
            stroke: stroke.to_draw2d(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        rendered += 1;
    }
    rendered
}

fn push_ducking_overlay(
    state: &PodcastDialogueViewState,
    layout: &PodcastDialogueLayout,
    palette: &DialoguePalette,
    duration_ms: u64,
    commands: &mut Vec<Draw2dCommand>,
) -> usize {
    let panel = clamp_rect_to_root(layout.ducking_panel, layout.root);
    commands.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [6.0; 4],
        fill: palette.panel_bg.to_draw2d(),
        stroke: palette.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::text(
        clamp_rect_to_root(
            Rect::new(panel.origin.x + 10.0, panel.origin.y + 4.0, 140.0, 16.0),
            layout.root,
        ),
        copy::LABEL_DUCKING_CURVE_TITLE,
        11.0,
        palette.text_primary.to_draw2d(),
    ));

    let legend_x = layout.ducking_plot.origin.x;
    commands.push(Draw2dCommand::text(
        clamp_rect_to_root(
            Rect::new(legend_x, panel.origin.y + 4.0, 180.0, 16.0),
            layout.root,
        ),
        format!(
            "{} / {}",
            copy::LABEL_DUCKING_TOTAL,
            copy::LABEL_DUCKING_VOICE_BAND
        ),
        10.0,
        palette.text_secondary.to_draw2d(),
    ));

    let plot = clamp_rect_to_root(layout.ducking_plot, layout.root);
    commands.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [4.0; 4],
        fill: palette.canvas_bg.to_draw2d(),
        stroke: palette.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let db_refs = [0.0_f32, -6.0_f32, -12.0_f32, -18.0_f32];
    for db in db_refs {
        let norm = ((-db) / 24.0).clamp(0.0, 1.0);
        let y = plot.origin.y + norm * plot.size.y;
        commands.push(Draw2dCommand::Line {
            start: clamp_vec_to_root(Vec2::new(plot.origin.x, y), layout.root),
            end: clamp_vec_to_root(Vec2::new(plot.origin.x + plot.size.x, y), layout.root),
            color: palette.grid_line.to_draw2d(),
            width: 0.75,
            opacity: 0.85,
        });
    }

    let mut total_pts = Vec::with_capacity(
        state
            .ducking_envelope_points
            .len()
            .min(MAX_RENDERED_DUCKING_POINTS),
    );
    let mut voice_pts = Vec::with_capacity(
        state
            .ducking_envelope_points
            .len()
            .min(MAX_RENDERED_DUCKING_POINTS),
    );

    for pt in state
        .ducking_envelope_points
        .iter()
        .take(MAX_RENDERED_DUCKING_POINTS)
    {
        let x = layout.time_ms_to_x(pt.time_ms, duration_ms);
        let total_db = if pt.total_duck_db.is_finite() {
            pt.total_duck_db.clamp(-24.0, 0.0) as f32
        } else {
            0.0
        };
        let voice_db = if pt.voice_band_duck_db.is_finite() {
            pt.voice_band_duck_db.clamp(-24.0, 0.0) as f32
        } else {
            0.0
        };
        let y_total = plot.origin.y + ((-total_db) / 24.0) * plot.size.y;
        let y_voice = plot.origin.y + ((-voice_db) / 24.0) * plot.size.y;
        total_pts.push(clamp_vec_to_root(Vec2::new(x, y_total), layout.root));
        voice_pts.push(clamp_vec_to_root(Vec2::new(x, y_voice), layout.root));
    }

    let count = total_pts.len();
    if count >= 2 {
        commands.push(Draw2dCommand::Polyline {
            points: total_pts,
            color: palette.ducking_total_line.to_draw2d(),
            width: 2.0,
            closed: false,
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::Polyline {
            points: voice_pts,
            color: palette.ducking_voice_line.to_draw2d(),
            width: 1.5,
            closed: false,
            opacity: 0.92,
        });
    } else if let Some(single) = total_pts.first().copied() {
        commands.push(Draw2dCommand::Circle {
            center: single,
            radius: 3.0,
            fill: palette.ducking_total_line.to_draw2d(),
            stroke: palette.border_strong.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    count
}

fn push_playhead(
    state: &PodcastDialogueViewState,
    layout: &PodcastDialogueLayout,
    palette: &DialoguePalette,
    duration_ms: u64,
    commands: &mut Vec<Draw2dCommand>,
) {
    let x = layout.time_ms_to_x(state.playhead_ms, duration_ms);
    let y_top = layout.ruler.origin.y;
    let y_bottom = if state.show_ducking_overlay {
        layout.ducking_plot.origin.y + layout.ducking_plot.size.y
    } else {
        layout.timeline_lanes.origin.y + layout.timeline_lanes.size.y
    };

    commands.push(Draw2dCommand::Line {
        start: clamp_vec_to_root(Vec2::new(x, y_top), layout.root),
        end: clamp_vec_to_root(Vec2::new(x, y_bottom), layout.root),
        color: palette.playhead_line.to_draw2d(),
        width: 1.5,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::Circle {
        center: clamp_vec_to_root(Vec2::new(x, y_top + 6.0), layout.root),
        radius: 4.0,
        fill: palette.playhead_line.to_draw2d(),
        stroke: palette.canvas_bg.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
}
