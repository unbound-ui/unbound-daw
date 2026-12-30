use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{AlignX, AlignY, Draw2dColor, Draw2dCommand, ElideMode};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use super::copy::lookup_copy;
use super::state::{
    BeatAccentLevel, ClickCueTimelineViewState, ClickTimelineSection, CueVoiceMarker,
    CueVoiceMarkerKind,
};

pub type Draw2dPrimitive = Draw2dCommand;

pub const DRAW2D_PRIMITIVE_BUDGET: usize = 1200;

#[derive(Debug, Clone, Copy)]
struct TimelineTokenPalette {
    transparent: Draw2dColor,
    canvas_bg: Draw2dColor,
    frame_border: Draw2dColor,
    header_bg: Draw2dColor,
    lane_alt_bg: Draw2dColor,
    divider: Draw2dColor,
    grid_line: Draw2dColor,
    section_fill: Draw2dColor,
    section_selected_fill: Draw2dColor,
    section_border: Draw2dColor,
    section_selected_border: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    text_on_accent: Draw2dColor,
    downbeat_accent: Draw2dColor,
    primary_accent: Draw2dColor,
    subdivision_tick: Draw2dColor,
    ghost_tick: Draw2dColor,
    drop_bar_bg: Draw2dColor,
    drop_bar_stripe: Draw2dColor,
    drop_bar_border: Draw2dColor,
    cue_flag_fill: Draw2dColor,
    cue_flag_warning_fill: Draw2dColor,
    cue_flag_selected_fill: Draw2dColor,
    cue_preroll_fill: Draw2dColor,
    cue_stem: Draw2dColor,
    playhead: Draw2dColor,
    count_in_bg: Draw2dColor,
    count_in_border: Draw2dColor,
    count_in_active_dot: Draw2dColor,
    count_in_idle_dot: Draw2dColor,
    status_playing_bg: Draw2dColor,
    status_stopped_bg: Draw2dColor,
}

impl TimelineTokenPalette {
    fn from_theme(theme: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme);
        let transparent = Draw2dColor::Token(Token::NONE);

        match tokens.id {
            DawThemeId::Dark => Self {
                transparent,
                canvas_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
                frame_border: Draw2dColor::Token(Token::OUTLINE),
                header_bg: Draw2dColor::Token(Token::HEADER_BG),
                lane_alt_bg: Draw2dColor::Token(Token::SURFACE),
                divider: Draw2dColor::Token(Token::DIVIDER),
                grid_line: Draw2dColor::Token(Token::GRID),
                section_fill: Draw2dColor::Token(Token::SURFACE_RAISED),
                section_selected_fill: Draw2dColor::Token(Token::SELECTION),
                section_border: Draw2dColor::Token(Token::CARD_BORDER),
                section_selected_border: Draw2dColor::Token(Token::PRIMARY),
                text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
                text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
                text_on_accent: Draw2dColor::Token(Token::ON_PRIMARY),
                downbeat_accent: Draw2dColor::Token(Token::ACCENT),
                primary_accent: Draw2dColor::Token(Token::PRIMARY),
                subdivision_tick: Draw2dColor::Token(Token::TEXT_SECONDARY),
                ghost_tick: Draw2dColor::Token(Token::GRID_DOT),
                drop_bar_bg: Draw2dColor::Token(Token::WARNING_SOFT),
                drop_bar_stripe: Draw2dColor::Token(Token::WARNING),
                drop_bar_border: Draw2dColor::Token(Token::INPUT_BORDER_WARNING),
                cue_flag_fill: Draw2dColor::Token(Token::PRIMARY_SOFT),
                cue_flag_warning_fill: Draw2dColor::Token(Token::ERROR_SOFT),
                cue_flag_selected_fill: Draw2dColor::Token(Token::ACCENT),
                cue_preroll_fill: Draw2dColor::Token(Token::ACCENT_SOFT),
                cue_stem: Draw2dColor::Token(Token::SNAP_GUIDE),
                playhead: Draw2dColor::Token(Token::ERROR),
                count_in_bg: Draw2dColor::Token(Token::HUD_BG),
                count_in_border: Draw2dColor::Token(Token::WARNING),
                count_in_active_dot: Draw2dColor::Token(Token::WARNING),
                count_in_idle_dot: Draw2dColor::Token(Token::CONTROL_TRACK),
                status_playing_bg: Draw2dColor::Token(Token::SUCCESS_SOFT),
                status_stopped_bg: Draw2dColor::Token(Token::DISABLED),
            },
            DawThemeId::Light => Self {
                transparent,
                canvas_bg: Draw2dColor::Token(Token::SURFACE),
                frame_border: Draw2dColor::Token(Token::OUTLINE),
                header_bg: Draw2dColor::Token(Token::CARD_BG),
                lane_alt_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
                divider: Draw2dColor::Token(Token::DIVIDER),
                grid_line: Draw2dColor::Token(Token::GRID),
                section_fill: Draw2dColor::Token(Token::CARD_BG),
                section_selected_fill: Draw2dColor::Token(Token::PRIMARY_SOFT),
                section_border: Draw2dColor::Token(Token::OUTLINE),
                section_selected_border: Draw2dColor::Token(Token::PRIMARY),
                text_primary: Draw2dColor::Token(Token::ON_SURFACE),
                text_secondary: Draw2dColor::Token(Token::ON_SURFACE_MUTED),
                text_on_accent: Draw2dColor::Token(Token::ON_PRIMARY),
                downbeat_accent: Draw2dColor::Token(Token::PRIMARY),
                primary_accent: Draw2dColor::Token(Token::ACCENT),
                subdivision_tick: Draw2dColor::Token(Token::ON_SURFACE_MUTED),
                ghost_tick: Draw2dColor::Token(Token::GRID_DOT),
                drop_bar_bg: Draw2dColor::Token(Token::WARNING_SOFT),
                drop_bar_stripe: Draw2dColor::Token(Token::WARNING),
                drop_bar_border: Draw2dColor::Token(Token::WARNING),
                cue_flag_fill: Draw2dColor::Token(Token::SECONDARY_SOFT),
                cue_flag_warning_fill: Draw2dColor::Token(Token::ERROR_SOFT),
                cue_flag_selected_fill: Draw2dColor::Token(Token::PRIMARY),
                cue_preroll_fill: Draw2dColor::Token(Token::PRIMARY_SOFT),
                cue_stem: Draw2dColor::Token(Token::OUTLINE_STRONG),
                playhead: Draw2dColor::Token(Token::ERROR),
                count_in_bg: Draw2dColor::Token(Token::OVERLAY_BG),
                count_in_border: Draw2dColor::Token(Token::PRIMARY),
                count_in_active_dot: Draw2dColor::Token(Token::ACCENT),
                count_in_idle_dot: Draw2dColor::Token(Token::CONTROL_TRACK),
                status_playing_bg: Draw2dColor::Token(Token::SUCCESS_SOFT),
                status_stopped_bg: Draw2dColor::Token(Token::CONTROL_DISABLED_BG),
            },
            DawThemeId::WarmAnalog => Self {
                transparent,
                canvas_bg: Draw2dColor::Token(Token::CANVAS_BACKDROP),
                frame_border: Draw2dColor::Token(Token::CARD_BORDER),
                header_bg: Draw2dColor::Token(Token::NAV_BG),
                lane_alt_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
                divider: Draw2dColor::Token(Token::DIVIDER),
                grid_line: Draw2dColor::Token(Token::GRID),
                section_fill: Draw2dColor::Token(Token::CANVAS_NODE),
                section_selected_fill: Draw2dColor::Token(Token::CANVAS_NODE_SELECTED),
                section_border: Draw2dColor::Token(Token::CONTROL_STROKE_SUBTLE),
                section_selected_border: Draw2dColor::Token(Token::ACCENT),
                text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
                text_secondary: Draw2dColor::Token(Token::NAV_TEXT_MUTED),
                text_on_accent: Draw2dColor::Token(Token::ON_ACCENT),
                downbeat_accent: Draw2dColor::Token(Token::WARNING),
                primary_accent: Draw2dColor::Token(Token::ACCENT_SWATCH_1),
                subdivision_tick: Draw2dColor::Token(Token::ACCENT_SWATCH_2),
                ghost_tick: Draw2dColor::Token(Token::GRID_DOT),
                drop_bar_bg: Draw2dColor::Token(Token::ERROR_SOFT),
                drop_bar_stripe: Draw2dColor::Token(Token::WARNING),
                drop_bar_border: Draw2dColor::Token(Token::INPUT_BORDER_WARNING),
                cue_flag_fill: Draw2dColor::Token(Token::ACCENT_SOFT),
                cue_flag_warning_fill: Draw2dColor::Token(Token::WARNING_SOFT),
                cue_flag_selected_fill: Draw2dColor::Token(Token::ACCENT),
                cue_preroll_fill: Draw2dColor::Token(Token::ACCENT_SOFT),
                cue_stem: Draw2dColor::Token(Token::ACCENT),
                playhead: Draw2dColor::Token(Token::ACCENT_SWATCH_0),
                count_in_bg: Draw2dColor::Token(Token::HUD_BG),
                count_in_border: Draw2dColor::Token(Token::ACCENT),
                count_in_active_dot: Draw2dColor::Token(Token::ACCENT),
                count_in_idle_dot: Draw2dColor::Token(Token::CONTROL_TRACK),
                status_playing_bg: Draw2dColor::Token(Token::SUCCESS_SOFT),
                status_stopped_bg: Draw2dColor::Token(Token::DISABLED),
            },
            DawThemeId::HighContrast => Self {
                transparent,
                canvas_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
                frame_border: Draw2dColor::Token(Token::OUTLINE_STRONG),
                header_bg: Draw2dColor::Token(Token::HEADER_BG),
                lane_alt_bg: Draw2dColor::Token(Token::SURFACE),
                divider: Draw2dColor::Token(Token::OUTLINE_STRONG),
                grid_line: Draw2dColor::Token(Token::OUTLINE),
                section_fill: Draw2dColor::Token(Token::SURFACE_RAISED),
                section_selected_fill: Draw2dColor::Token(Token::SELECTION),
                section_border: Draw2dColor::Token(Token::OUTLINE_STRONG),
                section_selected_border: Draw2dColor::Token(Token::FOCUS_RING),
                text_primary: Draw2dColor::Token(Token::ON_SURFACE),
                text_secondary: Draw2dColor::Token(Token::TEXT_PRIMARY),
                text_on_accent: Draw2dColor::Token(Token::ON_SELECTION),
                downbeat_accent: Draw2dColor::Token(Token::FOCUS_RING),
                primary_accent: Draw2dColor::Token(Token::PRIMARY),
                subdivision_tick: Draw2dColor::Token(Token::ON_SURFACE),
                ghost_tick: Draw2dColor::Token(Token::OUTLINE),
                drop_bar_bg: Draw2dColor::Token(Token::WARNING_SOFT),
                drop_bar_stripe: Draw2dColor::Token(Token::WARNING),
                drop_bar_border: Draw2dColor::Token(Token::ERROR),
                cue_flag_fill: Draw2dColor::Token(Token::NAV_SELECTED),
                cue_flag_warning_fill: Draw2dColor::Token(Token::ERROR),
                cue_flag_selected_fill: Draw2dColor::Token(Token::FOCUS_RING),
                cue_preroll_fill: Draw2dColor::Token(Token::PRIMARY_SOFT),
                cue_stem: Draw2dColor::Token(Token::FOCUS_RING),
                playhead: Draw2dColor::Token(Token::FOCUS_RING),
                count_in_bg: Draw2dColor::Token(Token::HUD_BG),
                count_in_border: Draw2dColor::Token(Token::FOCUS_RING),
                count_in_active_dot: Draw2dColor::Token(Token::FOCUS_RING),
                count_in_idle_dot: Draw2dColor::Token(Token::OUTLINE),
                status_playing_bg: Draw2dColor::Token(Token::SUCCESS),
                status_stopped_bg: Draw2dColor::Token(Token::DISABLED),
            },
        }
    }
}

struct PrimitiveBudgetWriter {
    items: Vec<Draw2dPrimitive>,
    budget: usize,
}

impl PrimitiveBudgetWriter {
    fn new(budget: usize) -> Self {
        Self {
            items: Vec::with_capacity(budget.min(256)),
            budget,
        }
    }

    fn remaining(&self) -> usize {
        self.budget.saturating_sub(self.items.len())
    }

    fn push(&mut self, cmd: Draw2dPrimitive) -> bool {
        if self.items.len() >= self.budget {
            return false;
        }
        self.items.push(cmd);
        true
    }

    fn into_vec(self) -> Vec<Draw2dPrimitive> {
        self.items
    }
}

fn bar_to_x(bar: f32, visible_start: f32, visible_span: f32, left: f32, width: f32) -> f32 {
    if visible_span <= 0.0 {
        return left;
    }
    left + ((bar - visible_start) / visible_span) * width
}

fn make_text(
    bounds: Rect,
    text: String,
    font_size: f32,
    color: Draw2dColor,
    weight: u16,
    align_x: AlignX,
) -> Draw2dPrimitive {
    Draw2dCommand::Text {
        bounds,
        text,
        font_size,
        color,
        weight,
        align_x,
        align_y: AlignY::Middle,
        elide: Some(ElideMode::End),
        family: None,
        opacity: 1.0,
    }
}

fn render_header(
    writer: &mut PrimitiveBudgetWriter,
    state: &ClickCueTimelineViewState,
    palette: &TimelineTokenPalette,
    header_rect: Rect,
) {
    let hx = header_rect.origin.x;
    let hy = header_rect.origin.y;
    let hw = header_rect.size.x;
    let hh = header_rect.size.y;

    writer.push(Draw2dCommand::Rect {
        rect: header_rect,
        fill: palette.header_bg,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    writer.push(Draw2dCommand::Line {
        start: Vec2::new(hx, hy + hh),
        end: Vec2::new(hx + hw, hy + hh),
        color: palette.divider,
        width: 1.0,
        opacity: 1.0,
    });

    let title_str = if state.song_title_zh.trim().is_empty() {
        String::from(lookup_copy("click_cue.title"))
    } else {
        state.song_title_zh.clone()
    };
    let title_w = (hw * 0.42).max(80.0);
    writer.push(make_text(
        Rect::new(hx + 12.0, hy, title_w, hh),
        title_str,
        13.0,
        palette.text_primary,
        600,
        AlignX::Left,
    ));

    let playhead = state.safe_playhead_bar();
    let active_sec = state
        .section_at_bar(playhead)
        .or_else(|| state.sections.first());
    let summary_text = if let Some(sec) = active_sec {
        format!(
            "{:.0}{} · {}/{} · {}",
            sec.clamped_bpm(),
            lookup_copy("click_cue.unit.bpm"),
            sec.safe_time_sig_num(),
            sec.safe_time_sig_den(),
            sec.subdivision.label_zh()
        )
    } else {
        String::from(lookup_copy("click_cue.empty.sections"))
    };

    let badge_w = (hw * 0.30).clamp(100.0, 240.0);
    let badge_h = (hh - 10.0).max(16.0);
    let badge_x = hx + title_w + 18.0;
    let badge_y = hy + (hh - badge_h) * 0.5;
    if badge_x + badge_w + 8.0 < hx + hw {
        let badge_rect = Rect::new(badge_x, badge_y, badge_w, badge_h);
        writer.push(Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [4.0; 4],
            fill: palette.section_fill,
            stroke: palette.section_border,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        writer.push(make_text(
            Rect::new(badge_x + 6.0, badge_y, (badge_w - 12.0).max(12.0), badge_h),
            summary_text,
            11.0,
            palette.text_secondary,
            500,
            AlignX::Center,
        ));
    }

    let status_w = 88.0_f32.min((hw * 0.22).max(56.0));
    let status_x = hx + hw - status_w - 10.0;
    if status_x > badge_x + 12.0 {
        let status_label = if state.count_in.active {
            lookup_copy("click_cue.status.count_in")
        } else if state.is_playing {
            lookup_copy("click_cue.status.playing")
        } else {
            lookup_copy("click_cue.status.stopped")
        };
        let status_fill = if state.count_in.active {
            palette.drop_bar_bg
        } else if state.is_playing {
            palette.status_playing_bg
        } else {
            palette.status_stopped_bg
        };
        let status_rect = Rect::new(status_x, badge_y, status_w, badge_h);
        writer.push(Draw2dCommand::RoundedRect {
            rect: status_rect,
            radii: [4.0; 4],
            fill: status_fill,
            stroke: palette.section_border,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        writer.push(make_text(
            status_rect,
            String::from(status_label),
            11.0,
            palette.text_primary,
            600,
            AlignX::Center,
        ));
    }
}

fn render_bar_grid(
    writer: &mut PrimitiveBudgetWriter,
    palette: &TimelineTokenPalette,
    timeline_rect: Rect,
    visible_start: f32,
    visible_end: f32,
    visible_span: f32,
) {
    let tx = timeline_rect.origin.x;
    let ty = timeline_rect.origin.y;
    let tw = timeline_rect.size.x;
    let th = timeline_rect.size.y;

    let first_bar = visible_start.floor().max(1.0) as u32;
    let last_bar = visible_end.ceil().max(visible_start) as u32;
    let total_bars = last_bar.saturating_sub(first_bar).max(1);
    let stride = ((total_bars / 32) + 1).max(1);

    let mut bar = first_bar;
    while bar <= last_bar {
        if writer.remaining() <= 160 {
            break;
        }
        let x = bar_to_x(bar as f32, visible_start, visible_span, tx, tw);
        if x >= tx && x <= tx + tw {
            writer.push(Draw2dCommand::Line {
                start: Vec2::new(x, ty),
                end: Vec2::new(x, ty + th),
                color: palette.grid_line,
                width: 1.0,
                opacity: 0.65,
            });
            if tw / (total_bars as f32 / stride as f32).max(1.0) >= 24.0 {
                writer.push(make_text(
                    Rect::new(x + 3.0, ty + 2.0, 40.0, 14.0),
                    format!("{}{}", bar, lookup_copy("click_cue.unit.bar")),
                    10.0,
                    palette.text_secondary,
                    400,
                    AlignX::Left,
                ));
            }
        }
        bar = bar.saturating_add(stride);
    }
}

fn render_section_strip(
    writer: &mut PrimitiveBudgetWriter,
    sec: &ClickTimelineSection,
    is_selected: bool,
    palette: &TimelineTokenPalette,
    tempo_lane: Rect,
    subdiv_lane: Rect,
    visible_start: f32,
    visible_end: f32,
    visible_span: f32,
    drop_stripe_budget: &mut usize,
) {
    let sec_start = sec.start_bar as f32;
    let sec_end = sec.end_bar_exclusive() as f32;
    if sec_end <= visible_start || sec_start >= visible_end {
        return;
    }

    let clamped_start = sec_start.max(visible_start);
    let clamped_end = sec_end.min(visible_end);
    let x0 = bar_to_x(
        clamped_start,
        visible_start,
        visible_span,
        tempo_lane.origin.x,
        tempo_lane.size.x,
    );
    let x1 = bar_to_x(
        clamped_end,
        visible_start,
        visible_span,
        tempo_lane.origin.x,
        tempo_lane.size.x,
    );
    let w = (x1 - x0).max(2.0);

    let fill = if is_selected {
        palette.section_selected_fill
    } else {
        palette.section_fill
    };
    let border = if is_selected {
        palette.section_selected_border
    } else {
        palette.section_border
    };

    let strip_rect = Rect::new(
        x0 + 1.0,
        tempo_lane.origin.y + 18.0,
        (w - 2.0).max(2.0),
        (tempo_lane.size.y - 22.0).max(16.0),
    );
    writer.push(Draw2dCommand::RoundedRect {
        rect: strip_rect,
        radii: [4.0; 4],
        fill,
        stroke: border,
        stroke_width: if is_selected { 1.5 } else { 1.0 },
        opacity: 1.0,
    });

    if strip_rect.size.x >= 48.0 {
        let label = format!(
            "{} {:.0} {}/{} {}",
            sec.label_zh,
            sec.clamped_bpm(),
            sec.safe_time_sig_num(),
            sec.safe_time_sig_den(),
            sec.subdivision.label_zh()
        );
        writer.push(make_text(
            Rect::new(
                strip_rect.origin.x + 6.0,
                strip_rect.origin.y,
                (strip_rect.size.x - 12.0).max(8.0),
                strip_rect.size.y,
            ),
            label,
            11.0,
            palette.text_primary,
            600,
            AlignX::Left,
        ));
    }

    let first_vis_bar = clamped_start.floor().max(sec.start_bar as f32) as u32;
    let last_vis_bar = clamped_end.ceil().min(sec.end_bar_exclusive() as f32) as u32;
    let beats_per_bar = usize::from(sec.safe_time_sig_num());
    let px_per_bar = tempo_lane.size.x / visible_span.max(1.0);
    let draw_subdiv_ticks = px_per_bar >= 18.0;
    let max_bars_in_section = last_vis_bar.saturating_sub(first_vis_bar);
    let bar_stride = ((max_bars_in_section / 24) + 1).max(1);

    let sx = subdiv_lane.origin.x;
    let sy = subdiv_lane.origin.y;
    let sw = subdiv_lane.size.x;
    let sh = subdiv_lane.size.y;

    let mut bar = first_vis_bar;
    while bar < last_vis_bar {
        if writer.remaining() <= 100 {
            break;
        }
        let bx0 = bar_to_x(bar as f32, visible_start, visible_span, sx, sw);
        let bx1 = bar_to_x((bar + 1) as f32, visible_start, visible_span, sx, sw);
        let bw = (bx1 - bx0).max(1.0);

        if sec.drop_click_bars.contains(&bar) {
            render_drop_bar_warning(
                writer,
                palette,
                Rect::new(bx0, sy + 4.0, bw, (sh - 8.0).max(12.0)),
                drop_stripe_budget,
            );
        } else if draw_subdiv_ticks {
            let beat_w = bw / (beats_per_bar.max(1) as f32);
            let max_ticks = beats_per_bar.min(8);
            for beat_idx in 0..max_ticks {
                if writer.remaining() <= 90 {
                    break;
                }
                let level = sec.accent_for_beat(beat_idx);
                let tick_h = (sh - 14.0).max(6.0) * level.height_ratio();
                let tx = bx0 + (beat_idx as f32) * beat_w + 2.0;
                let ty = sy + sh - 6.0 - tick_h;
                let tick_color = match level {
                    BeatAccentLevel::Downbeat => palette.downbeat_accent,
                    BeatAccentLevel::Primary => palette.primary_accent,
                    BeatAccentLevel::Normal => palette.subdivision_tick,
                    BeatAccentLevel::Ghost | BeatAccentLevel::Silent => palette.ghost_tick,
                };
                writer.push(Draw2dCommand::Rect {
                    rect: Rect::new(tx, ty, (beat_w * 0.42).clamp(2.0, 8.0), tick_h),
                    fill: tick_color,
                    stroke: palette.transparent,
                    stroke_width: 0.0,
                    opacity: if matches!(level, BeatAccentLevel::Silent) {
                        0.35
                    } else {
                        0.9
                    },
                });
            }
        }
        bar = bar.saturating_add(bar_stride);
    }
}

fn render_drop_bar_warning(
    writer: &mut PrimitiveBudgetWriter,
    palette: &TimelineTokenPalette,
    rect: Rect,
    stripe_budget: &mut usize,
) {
    let rx = rect.origin.x;
    let ry = rect.origin.y;
    let rw = rect.size.x;
    let rh = rect.size.y;

    writer.push(Draw2dCommand::Rect {
        rect,
        fill: palette.drop_bar_bg,
        stroke: palette.drop_bar_border,
        stroke_width: 1.0,
        opacity: 0.85,
    });

    if *stripe_budget > 0 && rw >= 4.0 && rh >= 8.0 {
        let step = 10.0_f32;
        let max_stripes_here = (*stripe_budget).min(6);
        let mut drawn = 0usize;
        let mut offset = 0.0_f32;
        while drawn < max_stripes_here && offset < rw + rh {
            if writer.remaining() <= 80 {
                break;
            }
            let x_start = (rx + offset).min(rx + rw);
            let y_start = ry + (offset - rw).max(0.0);
            let x_end = (rx + offset - rh).max(rx);
            let y_end = (ry + offset).min(ry + rh);
            writer.push(Draw2dCommand::Line {
                start: Vec2::new(x_start, y_start),
                end: Vec2::new(x_end, y_end),
                color: palette.drop_bar_stripe,
                width: 1.5,
                opacity: 0.9,
            });
            drawn += 1;
            *stripe_budget = stripe_budget.saturating_sub(1);
            offset += step;
        }
    }

    if rw >= 44.0 && rh >= 18.0 {
        writer.push(make_text(
            Rect::new(rx + 2.0, ry + 2.0, rw - 4.0, 14.0),
            String::from(lookup_copy("click_cue.badge.drop_bar")),
            9.5,
            palette.text_primary,
            600,
            AlignX::Center,
        ));
    }
}

fn render_cue_marker(
    writer: &mut PrimitiveBudgetWriter,
    marker: &CueVoiceMarker,
    is_selected: bool,
    beats_per_bar: u8,
    palette: &TimelineTokenPalette,
    cue_lane: Rect,
    visible_start: f32,
    visible_end: f32,
    visible_span: f32,
    stagger_row: usize,
) {
    let pos = marker.bar_position(beats_per_bar);
    let pre_roll_bars = marker.safe_pre_roll_bars(beats_per_bar);
    let pre_start = (pos - pre_roll_bars).max(1.0);
    if pos < visible_start && pre_start < visible_start {
        return;
    }
    if pre_start > visible_end && pos > visible_end {
        return;
    }

    let cx = cue_lane.origin.x;
    let cy = cue_lane.origin.y;
    let cw = cue_lane.size.x;
    let ch = cue_lane.size.y;

    let x_cue = bar_to_x(pos, visible_start, visible_span, cx, cw).clamp(cx, cx + cw);
    let x_pre = bar_to_x(pre_start, visible_start, visible_span, cx, cw).clamp(cx, cx + cw);

    let row_y = cy + 6.0 + ((stagger_row % 2) as f32) * 22.0;
    let flag_h = 18.0_f32.min((ch - 10.0).max(12.0));

    if x_cue - x_pre >= 2.0 {
        writer.push(Draw2dCommand::Rect {
            rect: Rect::new(x_pre, row_y + flag_h * 0.35, x_cue - x_pre, 4.0),
            fill: palette.cue_preroll_fill,
            stroke: palette.transparent,
            stroke_width: 0.0,
            opacity: 0.85,
        });
    }

    writer.push(Draw2dCommand::Line {
        start: Vec2::new(x_cue, cy + 2.0),
        end: Vec2::new(x_cue, cy + ch - 2.0),
        color: palette.cue_stem,
        width: if is_selected { 2.0 } else { 1.2 },
        opacity: 1.0,
    });

    let flag_fill = if is_selected {
        palette.cue_flag_selected_fill
    } else if matches!(
        marker.kind,
        CueVoiceMarkerKind::TransitionWarning | CueVoiceMarkerKind::BreakdownQuiet
    ) {
        palette.cue_flag_warning_fill
    } else {
        palette.cue_flag_fill
    };
    let text_color = if is_selected {
        palette.text_on_accent
    } else {
        palette.text_primary
    };

    let flag_w = 88.0_f32.min((cx + cw - x_cue - 4.0).max(24.0));
    let flag_rect = Rect::new(x_cue + 2.0, row_y, flag_w, flag_h);
    writer.push(Draw2dCommand::RoundedRect {
        rect: flag_rect,
        radii: [3.0; 4],
        fill: flag_fill,
        stroke: if is_selected {
            palette.section_selected_border
        } else {
            palette.section_border
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });
    writer.push(Draw2dCommand::Circle {
        center: Vec2::new(x_cue, row_y + flag_h * 0.5),
        radius: 3.0,
        fill: flag_fill,
        stroke: palette.cue_stem,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    writer.push(make_text(
        Rect::new(
            flag_rect.origin.x + 4.0,
            flag_rect.origin.y,
            (flag_rect.size.x - 8.0).max(8.0),
            flag_rect.size.y,
        ),
        String::from(marker.display_label()),
        10.0,
        text_color,
        500,
        AlignX::Left,
    ));
}

fn render_playhead_and_count_in(
    writer: &mut PrimitiveBudgetWriter,
    state: &ClickCueTimelineViewState,
    palette: &TimelineTokenPalette,
    timeline_rect: Rect,
    visible_start: f32,
    visible_end: f32,
    visible_span: f32,
) {
    let tx = timeline_rect.origin.x;
    let ty = timeline_rect.origin.y;
    let tw = timeline_rect.size.x;
    let th = timeline_rect.size.y;

    let playhead = state.safe_playhead_bar();
    if playhead >= visible_start && playhead <= visible_end {
        let px = bar_to_x(playhead, visible_start, visible_span, tx, tw);
        writer.push(Draw2dCommand::Line {
            start: Vec2::new(px, ty),
            end: Vec2::new(px, ty + th),
            color: palette.playhead,
            width: 2.0,
            opacity: 1.0,
        });
        writer.push(Draw2dCommand::Circle {
            center: Vec2::new(px, ty + 6.0),
            radius: 4.5,
            fill: palette.playhead,
            stroke: palette.transparent,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    if state.count_in.active && tw >= 140.0 && th >= 60.0 {
        let pill_w = 176.0_f32.min(tw - 20.0);
        let pill_h = 34.0_f32;
        let pill_x = tx + tw - pill_w - 10.0;
        let pill_y = ty + 10.0;
        let pill_rect = Rect::new(pill_x, pill_y, pill_w, pill_h);
        writer.push(Draw2dCommand::RoundedRect {
            rect: pill_rect,
            radii: [6.0; 4],
            fill: palette.count_in_bg,
            stroke: palette.count_in_border,
            stroke_width: 1.5,
            opacity: 0.96,
        });

        let total_bars = state.count_in.total_bars.max(1);
        let cur_bar = state.count_in.current_bar.clamp(1, total_bars);
        let beats_per_bar = state.count_in.beats_per_bar.clamp(1, 8);
        let cur_beat = state.count_in.current_beat.clamp(1, beats_per_bar);
        let label = format!(
            "{} {}/{}",
            lookup_copy("click_cue.lane.count_in"),
            cur_bar,
            total_bars
        );
        writer.push(make_text(
            Rect::new(pill_x + 8.0, pill_y + 2.0, pill_w - 16.0, 14.0),
            label,
            10.0,
            palette.text_primary,
            600,
            AlignX::Left,
        ));

        let dot_spacing = ((pill_w - 24.0) / f32::from(beats_per_bar)).min(18.0);
        for idx in 1..=beats_per_bar {
            let dot_x = pill_x + 14.0 + f32::from(idx - 1) * dot_spacing;
            let dot_y = pill_y + 24.0;
            let is_active_dot = idx <= cur_beat;
            writer.push(Draw2dCommand::Circle {
                center: Vec2::new(dot_x, dot_y),
                radius: if idx == cur_beat { 4.0 } else { 3.0 },
                fill: if is_active_dot {
                    palette.count_in_active_dot
                } else {
                    palette.count_in_idle_dot
                },
                stroke: palette.transparent,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }
}

#[must_use]
pub fn build_click_cue_timeline_primitives(
    state: &ClickCueTimelineViewState,
    theme: DawThemeId,
    viewport: [f32; 4],
) -> Vec<Draw2dPrimitive> {
    let [vx, vy, vw, vh] = viewport;
    if !vx.is_finite()
        || !vy.is_finite()
        || !vw.is_finite()
        || !vh.is_finite()
        || vw <= 0.0
        || vh <= 0.0
    {
        return Vec::new();
    }

    let palette = TimelineTokenPalette::from_theme(theme);
    let mut writer = PrimitiveBudgetWriter::new(DRAW2D_PRIMITIVE_BUDGET);

    let root_rect = Rect::new(vx, vy, vw, vh);
    writer.push(Draw2dCommand::RoundedRect {
        rect: root_rect,
        radii: [6.0; 4],
        fill: palette.canvas_bg,
        stroke: palette.frame_border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_h = (vh * 0.16).clamp(26.0, 42.0).min(vh);
    let header_rect = Rect::new(vx, vy, vw, header_h);
    render_header(&mut writer, state, &palette, header_rect);

    let body_y = vy + header_h;
    let body_h = (vh - header_h).max(0.0);
    if body_h < 24.0 {
        return writer.into_vec();
    }

    let gutter_w = if vw >= 280.0 { 92.0 } else { 0.0 };
    let timeline_x = vx + gutter_w;
    let timeline_w = (vw - gutter_w).max(16.0);

    let tempo_h = body_h * 0.34;
    let subdiv_h = body_h * 0.34;
    let cue_h = (body_h - tempo_h - subdiv_h).max(12.0);

    let tempo_lane = Rect::new(timeline_x, body_y, timeline_w, tempo_h);
    let subdiv_lane = Rect::new(timeline_x, body_y + tempo_h, timeline_w, subdiv_h);
    let cue_lane = Rect::new(timeline_x, body_y + tempo_h + subdiv_h, timeline_w, cue_h);
    let full_timeline_rect = Rect::new(timeline_x, body_y, timeline_w, body_h);

    writer.push(Draw2dCommand::Rect {
        rect: subdiv_lane,
        fill: palette.lane_alt_bg,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    writer.push(Draw2dCommand::Line {
        start: Vec2::new(vx, subdiv_lane.origin.y),
        end: Vec2::new(vx + vw, subdiv_lane.origin.y),
        color: palette.divider,
        width: 1.0,
        opacity: 1.0,
    });
    writer.push(Draw2dCommand::Line {
        start: Vec2::new(vx, cue_lane.origin.y),
        end: Vec2::new(vx + vw, cue_lane.origin.y),
        color: palette.divider,
        width: 1.0,
        opacity: 1.0,
    });

    if gutter_w > 0.0 {
        writer.push(Draw2dCommand::Line {
            start: Vec2::new(timeline_x, body_y),
            end: Vec2::new(timeline_x, body_y + body_h),
            color: palette.divider,
            width: 1.0,
            opacity: 1.0,
        });
        writer.push(make_text(
            Rect::new(
                vx + 8.0,
                tempo_lane.origin.y,
                gutter_w - 12.0,
                tempo_lane.size.y,
            ),
            String::from(lookup_copy("click_cue.lane.tempo_map")),
            10.5,
            palette.text_secondary,
            500,
            AlignX::Left,
        ));
        writer.push(make_text(
            Rect::new(
                vx + 8.0,
                subdiv_lane.origin.y,
                gutter_w - 12.0,
                subdiv_lane.size.y,
            ),
            String::from(lookup_copy("click_cue.lane.subdivision")),
            10.5,
            palette.text_secondary,
            500,
            AlignX::Left,
        ));
        writer.push(make_text(
            Rect::new(
                vx + 8.0,
                cue_lane.origin.y,
                gutter_w - 12.0,
                cue_lane.size.y,
            ),
            String::from(lookup_copy("click_cue.lane.cue_voice")),
            10.5,
            palette.text_secondary,
            500,
            AlignX::Left,
        ));
    }

    let (visible_start, visible_end) = state.sanitized_visible_range();
    let visible_span = (visible_end - visible_start).max(1.0);

    render_bar_grid(
        &mut writer,
        &palette,
        full_timeline_rect,
        visible_start,
        visible_end,
        visible_span,
    );

    let mut drop_stripe_budget = 140usize;
    if state.sections.is_empty() {
        writer.push(make_text(
            tempo_lane,
            String::from(lookup_copy("click_cue.empty.sections")),
            11.0,
            palette.text_secondary,
            400,
            AlignX::Center,
        ));
    } else {
        for sec in &state.sections {
            if writer.remaining() <= 80 {
                break;
            }
            let is_selected = state
                .selected_section_id
                .as_deref()
                .is_some_and(|id| id == sec.section_id);
            render_section_strip(
                &mut writer,
                sec,
                is_selected,
                &palette,
                tempo_lane,
                subdiv_lane,
                visible_start,
                visible_end,
                visible_span,
                &mut drop_stripe_budget,
            );
        }
    }

    if state.cue_markers.is_empty() {
        writer.push(make_text(
            cue_lane,
            String::from(lookup_copy("click_cue.empty.cues")),
            11.0,
            palette.text_secondary,
            400,
            AlignX::Center,
        ));
    } else {
        for (idx, marker) in state.cue_markers.iter().enumerate() {
            if writer.remaining() <= 36 {
                break;
            }
            let beats_per_bar = state
                .section_at_bar(marker.bar as f32)
                .map_or(4, ClickTimelineSection::safe_time_sig_num);
            let is_selected = state
                .selected_cue_id
                .as_deref()
                .is_some_and(|id| id == marker.cue_id);
            render_cue_marker(
                &mut writer,
                marker,
                is_selected,
                beats_per_bar,
                &palette,
                cue_lane,
                visible_start,
                visible_end,
                visible_span,
                idx,
            );
        }
    }

    render_playhead_and_count_in(
        &mut writer,
        state,
        &palette,
        full_timeline_rect,
        visible_start,
        visible_end,
        visible_span,
    );

    writer.into_vec()
}
