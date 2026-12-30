use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::copy_value;
use super::state::{
    Draw2dRect, MAX_GUARD_INTERVAL_MS, MAX_STRENGTH_DB, MIN_STRENGTH_DB,
    WatermarkEmbedConsoleState, WatermarkThemePalette,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const WATERMARK_EMBED_CONSOLE_PRIMITIVE_BUDGET: usize = 1200;

const HEADER_HEIGHT: f32 = 54.0;
const FOOTER_HEIGHT: f32 = 30.0;
const OUTER_PAD: f32 = 14.0;
const GAP: f32 = 12.0;
const CARD_PAD: f32 = 12.0;
const CARD_RADIUS: f32 = 8.0;
const MAX_GUARD_MARKERS: usize = 30;
const WAVEFORM_POINTS: usize = 32;

pub struct WatermarkEmbedConsoleView;

impl WatermarkEmbedConsoleView {
    #[must_use]
    pub fn render(
        state: &WatermarkEmbedConsoleState,
        theme_id: DawThemeId,
        bounds: Draw2dRect,
        out: &mut Vec<Draw2dCommand>,
    ) -> usize {
        let start_len = out.len();
        let palette = WatermarkThemePalette::for_theme(theme_id);

        let origin_x = if bounds.origin.x.is_finite() {
            bounds.origin.x
        } else {
            0.0
        };
        let origin_y = if bounds.origin.y.is_finite() {
            bounds.origin.y
        } else {
            0.0
        };
        let width = if bounds.size.x.is_finite() {
            bounds.size.x.max(480.0)
        } else {
            1024.0
        };
        let height = if bounds.size.y.is_finite() {
            bounds.size.y.max(360.0)
        } else {
            540.0
        };

        let root = Rect::new(origin_x, origin_y, width, height);
        push_rounded(
            out,
            start_len,
            root,
            CARD_RADIUS,
            palette.canvas_color(),
            palette.outline_color(),
            1.0,
        );

        let header = Rect::new(origin_x, origin_y, width, HEADER_HEIGHT);
        push_rounded(
            out,
            start_len,
            header,
            CARD_RADIUS,
            palette.header_color(),
            palette.transparent(),
            0.0,
        );
        push_text(
            out,
            start_len,
            Rect::new(origin_x + OUTER_PAD, origin_y + 8.0, width * 0.62, 22.0),
            copy_value("panel_title"),
            15.0,
            palette.text_primary_color(),
        );
        push_text(
            out,
            start_len,
            Rect::new(origin_x + OUTER_PAD, origin_y + 30.0, width * 0.68, 16.0),
            copy_value("panel_subtitle"),
            11.0,
            palette.text_secondary_color(),
        );

        let status_label = if state.guard_enabled {
            copy_value("status_guard_on")
        } else {
            copy_value("status_guard_off")
        };
        let (badge_fill, badge_stroke, badge_text) = if state.guard_enabled {
            (
                palette.success_soft_color(),
                palette.success_color(),
                palette.success_color(),
            )
        } else {
            (
                palette.warning_soft_color(),
                palette.warning_color(),
                palette.warning_color(),
            )
        };
        let badge_w = 116.0;
        let badge_rect = Rect::new(
            origin_x + width - OUTER_PAD - badge_w,
            origin_y + 15.0,
            badge_w,
            24.0,
        );
        push_rounded(
            out,
            start_len,
            badge_rect,
            12.0,
            badge_fill,
            badge_stroke,
            1.0,
        );
        push_text(
            out,
            start_len,
            Rect::new(
                badge_rect.origin.x + 12.0,
                badge_rect.origin.y + 3.0,
                badge_rect.size.x - 24.0,
                18.0,
            ),
            status_label,
            11.0,
            badge_text,
        );

        push_line(
            out,
            start_len,
            Vec2::new(origin_x, origin_y + HEADER_HEIGHT),
            Vec2::new(origin_x + width, origin_y + HEADER_HEIGHT),
            palette.divider_color(),
            1.0,
        );

        let content_x = origin_x + OUTER_PAD;
        let content_y = origin_y + HEADER_HEIGHT + GAP;
        let content_w = (width - OUTER_PAD * 2.0).max(320.0);
        let content_h = (height - HEADER_HEIGHT - FOOTER_HEIGHT - GAP * 2.0).max(200.0);
        let left_w = (content_w - GAP) * 0.5;
        let right_x = content_x + left_w + GAP;
        let right_w = content_w - left_w - GAP;

        let scheme_h = content_h * 0.36;
        let strength_h = content_h * 0.30;
        let identity_h = (content_h - scheme_h - strength_h - GAP * 2.0).max(60.0);

        let scheme_card = Rect::new(content_x, content_y, left_w, scheme_h);
        let strength_card = Rect::new(content_x, content_y + scheme_h + GAP, left_w, strength_h);
        let identity_card = Rect::new(
            content_x,
            content_y + scheme_h + strength_h + GAP * 2.0,
            left_w,
            identity_h,
        );

        render_scheme_card(out, start_len, scheme_card, state, &palette);
        render_strength_card(out, start_len, strength_card, state, &palette);
        render_identity_card(out, start_len, identity_card, state, &palette);

        let guard_h = content_h * 0.52;
        let timeline_h = (content_h - guard_h - GAP).max(80.0);
        let guard_card = Rect::new(right_x, content_y, right_w, guard_h);
        let timeline_card = Rect::new(right_x, content_y + guard_h + GAP, right_w, timeline_h);

        render_guard_card(out, start_len, guard_card, state, &palette);
        render_timeline_card(out, start_len, timeline_card, state, &palette);

        let footer_y = origin_y + height - FOOTER_HEIGHT;
        push_line(
            out,
            start_len,
            Vec2::new(origin_x, footer_y),
            Vec2::new(origin_x + width, footer_y),
            palette.divider_color(),
            1.0,
        );
        let scheme_name = scheme_title(state.normalized_scheme_index());
        let footer_summary = format!(
            "{}：{} · {}：{:.1} {}",
            copy_value("footer_prefix"),
            scheme_name,
            copy_value("strength_label"),
            state.clamped_strength_db(),
            copy_value("strength_unit")
        );
        push_text(
            out,
            start_len,
            Rect::new(content_x, footer_y + 6.0, content_w * 0.72, 18.0),
            footer_summary,
            11.0,
            palette.text_secondary_color(),
        );
        push_text(
            out,
            start_len,
            Rect::new(content_x + content_w - 110.0, footer_y + 6.0, 110.0, 18.0),
            copy_value("footer_budget_ok"),
            11.0,
            palette.success_color(),
        );

        out.len().saturating_sub(start_len)
    }
}

fn scheme_title(index: usize) -> &'static str {
    match index {
        0 => copy_value("scheme_spread"),
        1 => copy_value("scheme_echo"),
        _ => copy_value("scheme_hybrid"),
    }
}

fn scheme_hint(index: usize) -> &'static str {
    match index {
        0 => copy_value("scheme_hint_spread"),
        1 => copy_value("scheme_hint_echo"),
        _ => copy_value("scheme_hint_hybrid"),
    }
}

fn render_scheme_card(
    out: &mut Vec<Draw2dCommand>,
    start_len: usize,
    rect: Rect,
    state: &WatermarkEmbedConsoleState,
    palette: &WatermarkThemePalette,
) {
    push_rounded(
        out,
        start_len,
        rect,
        CARD_RADIUS,
        palette.card_color(),
        palette.outline_color(),
        1.0,
    );
    push_text(
        out,
        start_len,
        Rect::new(
            rect.origin.x + CARD_PAD,
            rect.origin.y + 8.0,
            rect.size.x - CARD_PAD * 2.0,
            18.0,
        ),
        copy_value("section_scheme"),
        12.0,
        palette.text_primary_color(),
    );

    let active_idx = state.normalized_scheme_index();
    let inner_w = (rect.size.x - CARD_PAD * 2.0 - 16.0).max(90.0);
    let pill_w = inner_w / 3.0;
    let pill_y = rect.origin.y + 32.0;
    let pill_h = (rect.size.y - 44.0).max(36.0);

    let mut idx = 0usize;
    while idx < 3 {
        let px = rect.origin.x + CARD_PAD + idx as f32 * (pill_w + 8.0);
        let pill_rect = Rect::new(px, pill_y, pill_w, pill_h);
        let selected = idx == active_idx;
        let fill = if selected {
            palette.selection_color()
        } else {
            palette.raised_color()
        };
        let stroke = if selected {
            palette.accent_color()
        } else {
            palette.outline_color()
        };
        let title_color = if selected {
            palette.accent_color()
        } else {
            palette.text_primary_color()
        };
        push_rounded(out, start_len, pill_rect, 6.0, fill, stroke, 1.0);
        push_text(
            out,
            start_len,
            Rect::new(px + 8.0, pill_y + 8.0, pill_w - 16.0, 18.0),
            scheme_title(idx),
            12.0,
            title_color,
        );
        push_text(
            out,
            start_len,
            Rect::new(px + 8.0, pill_y + 28.0, pill_w - 16.0, 16.0),
            scheme_hint(idx),
            10.0,
            palette.text_secondary_color(),
        );
        idx += 1;
    }
}

fn render_strength_card(
    out: &mut Vec<Draw2dCommand>,
    start_len: usize,
    rect: Rect,
    state: &WatermarkEmbedConsoleState,
    palette: &WatermarkThemePalette,
) {
    push_rounded(
        out,
        start_len,
        rect,
        CARD_RADIUS,
        palette.card_color(),
        palette.outline_color(),
        1.0,
    );
    push_text(
        out,
        start_len,
        Rect::new(
            rect.origin.x + CARD_PAD,
            rect.origin.y + 8.0,
            rect.size.x * 0.5,
            18.0,
        ),
        copy_value("section_strength"),
        12.0,
        palette.text_primary_color(),
    );

    let db_val = state.clamped_strength_db();
    let readout = format!("{db_val:.1} {}", copy_value("strength_unit"));
    push_text(
        out,
        start_len,
        Rect::new(
            rect.origin.x + rect.size.x - CARD_PAD - 96.0,
            rect.origin.y + 8.0,
            96.0,
            18.0,
        ),
        readout,
        12.0,
        palette.accent_color(),
    );

    let track_x = rect.origin.x + CARD_PAD;
    let track_w = (rect.size.x - CARD_PAD * 2.0).max(80.0);
    let track_y = rect.origin.y + rect.size.y * 0.54;
    let ratio = state.strength_ratio();
    render_slider(
        out,
        start_len,
        track_x,
        track_y,
        track_w,
        ratio,
        palette.accent_color(),
        palette,
    );

    let guide_ratio = (-28.0 - MIN_STRENGTH_DB) / (MAX_STRENGTH_DB - MIN_STRENGTH_DB);
    let guide_x = track_x + track_w * guide_ratio;
    push_line(
        out,
        start_len,
        Vec2::new(guide_x, track_y - 10.0),
        Vec2::new(guide_x, track_y + 16.0),
        palette.success_color(),
        1.5,
    );
    push_text(
        out,
        start_len,
        Rect::new(track_x, track_y + 14.0, track_w, 16.0),
        copy_value("strength_guide"),
        10.0,
        palette.text_secondary_color(),
    );
}

fn render_identity_card(
    out: &mut Vec<Draw2dCommand>,
    start_len: usize,
    rect: Rect,
    state: &WatermarkEmbedConsoleState,
    palette: &WatermarkThemePalette,
) {
    push_rounded(
        out,
        start_len,
        rect,
        CARD_RADIUS,
        palette.card_color(),
        palette.outline_color(),
        1.0,
    );
    push_text(
        out,
        start_len,
        Rect::new(
            rect.origin.x + CARD_PAD,
            rect.origin.y + 8.0,
            rect.size.x * 0.55,
            18.0,
        ),
        copy_value("section_identity"),
        12.0,
        palette.text_primary_color(),
    );

    let valid = state.is_isrc_valid();
    let (badge_fill, badge_stroke, badge_label) = if valid {
        (
            palette.success_soft_color(),
            palette.success_color(),
            copy_value("isrc_valid"),
        )
    } else {
        (
            palette.danger_soft_color(),
            palette.danger_color(),
            copy_value("isrc_invalid"),
        )
    };
    let badge_rect = Rect::new(
        rect.origin.x + rect.size.x - CARD_PAD - 96.0,
        rect.origin.y + 7.0,
        96.0,
        20.0,
    );
    push_rounded(
        out,
        start_len,
        badge_rect,
        10.0,
        badge_fill,
        badge_stroke,
        1.0,
    );
    push_text(
        out,
        start_len,
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 2.0,
            badge_rect.size.x - 20.0,
            16.0,
        ),
        badge_label,
        10.0,
        badge_stroke,
    );

    let input_rect = Rect::new(
        rect.origin.x + CARD_PAD,
        rect.origin.y + 34.0,
        (rect.size.x - CARD_PAD * 2.0).max(80.0),
        28.0,
    );
    push_rounded(
        out,
        start_len,
        input_rect,
        4.0,
        palette.canvas_color(),
        if valid {
            palette.outline_strong_color()
        } else {
            palette.danger_color()
        },
        1.0,
    );
    let shown_isrc = if state.isrc_input.trim().is_empty() {
        copy_value("isrc_label").to_string()
    } else {
        state.isrc_input.clone()
    };
    push_text(
        out,
        start_len,
        Rect::new(
            input_rect.origin.x + 10.0,
            input_rect.origin.y + 5.0,
            input_rect.size.x - 20.0,
            18.0,
        ),
        shown_isrc,
        12.0,
        palette.text_primary_color(),
    );

    push_text(
        out,
        start_len,
        Rect::new(
            rect.origin.x + CARD_PAD,
            input_rect.origin.y + 34.0,
            rect.size.x - CARD_PAD * 2.0,
            16.0,
        ),
        copy_value("payload_crc_hint"),
        10.0,
        palette.text_secondary_color(),
    );
}

fn render_guard_card(
    out: &mut Vec<Draw2dCommand>,
    start_len: usize,
    rect: Rect,
    state: &WatermarkEmbedConsoleState,
    palette: &WatermarkThemePalette,
) {
    push_rounded(
        out,
        start_len,
        rect,
        CARD_RADIUS,
        palette.card_color(),
        palette.outline_color(),
        1.0,
    );
    push_text(
        out,
        start_len,
        Rect::new(
            rect.origin.x + CARD_PAD,
            rect.origin.y + 8.0,
            rect.size.x * 0.6,
            18.0,
        ),
        copy_value("section_guard"),
        12.0,
        palette.text_primary_color(),
    );

    let toggle_x = rect.origin.x + CARD_PAD;
    let toggle_y = rect.origin.y + 34.0;
    push_text(
        out,
        start_len,
        Rect::new(toggle_x, toggle_y + 2.0, rect.size.x * 0.5, 18.0),
        copy_value("guard_toggle_label"),
        11.0,
        palette.text_secondary_color(),
    );
    let sw_w = 40.0;
    let sw_h = 20.0;
    let sw_rect = Rect::new(
        rect.origin.x + rect.size.x - CARD_PAD - sw_w,
        toggle_y,
        sw_w,
        sw_h,
    );
    let sw_fill = if state.guard_enabled {
        palette.accent_color()
    } else {
        palette.track_color()
    };
    push_rounded(
        out,
        start_len,
        sw_rect,
        10.0,
        sw_fill,
        palette.outline_color(),
        1.0,
    );
    let knob_x = if state.guard_enabled {
        sw_rect.origin.x + sw_rect.size.x - 10.0
    } else {
        sw_rect.origin.x + 10.0
    };
    push_circle(
        out,
        start_len,
        Vec2::new(knob_x, sw_rect.origin.y + sw_h * 0.5),
        7.0,
        palette.thumb_color(),
        palette.transparent(),
    );

    let track_w = (rect.size.x - CARD_PAD * 2.0).max(80.0);
    let interval_sec = state.clamped_guard_interval_ms() as f32 / 1000.0;
    let interval_y = toggle_y + 42.0;
    push_text(
        out,
        start_len,
        Rect::new(toggle_x, interval_y - 18.0, track_w * 0.6, 16.0),
        copy_value("guard_interval_label"),
        11.0,
        palette.text_primary_color(),
    );
    push_text(
        out,
        start_len,
        Rect::new(toggle_x + track_w - 86.0, interval_y - 18.0, 86.0, 16.0),
        format!("{interval_sec:.1} {}", copy_value("guard_interval_unit")),
        11.0,
        palette.accent_color(),
    );
    render_slider(
        out,
        start_len,
        toggle_x,
        interval_y,
        track_w,
        state.interval_ratio(),
        if state.guard_enabled {
            palette.accent_color()
        } else {
            palette.outline_strong_color()
        },
        palette,
    );

    let level_y = interval_y + 48.0;
    push_text(
        out,
        start_len,
        Rect::new(toggle_x, level_y - 18.0, track_w * 0.55, 16.0),
        copy_value("guard_level_label"),
        11.0,
        palette.text_primary_color(),
    );
    push_text(
        out,
        start_len,
        Rect::new(toggle_x + track_w - 110.0, level_y - 18.0, 110.0, 16.0),
        format!(
            "{:.1} {}",
            state.clamped_guard_level_dbfs(),
            copy_value("guard_level_unit")
        ),
        11.0,
        palette.warning_color(),
    );
    render_slider(
        out,
        start_len,
        toggle_x,
        level_y,
        track_w,
        state.guard_level_ratio(),
        if state.guard_enabled {
            palette.warning_color()
        } else {
            palette.outline_strong_color()
        },
        palette,
    );
}

fn render_timeline_card(
    out: &mut Vec<Draw2dCommand>,
    start_len: usize,
    rect: Rect,
    state: &WatermarkEmbedConsoleState,
    palette: &WatermarkThemePalette,
) {
    push_rounded(
        out,
        start_len,
        rect,
        CARD_RADIUS,
        palette.card_color(),
        palette.outline_color(),
        1.0,
    );
    push_text(
        out,
        start_len,
        Rect::new(
            rect.origin.x + CARD_PAD,
            rect.origin.y + 8.0,
            rect.size.x * 0.55,
            18.0,
        ),
        copy_value("section_timeline"),
        12.0,
        palette.text_primary_color(),
    );
    push_text(
        out,
        start_len,
        Rect::new(
            rect.origin.x + rect.size.x - CARD_PAD - 160.0,
            rect.origin.y + 8.0,
            160.0,
            16.0,
        ),
        copy_value("timeline_marker_hint"),
        10.0,
        palette.text_secondary_color(),
    );

    let plot = Rect::new(
        rect.origin.x + CARD_PAD,
        rect.origin.y + 32.0,
        (rect.size.x - CARD_PAD * 2.0).max(80.0),
        (rect.size.y - 56.0).max(40.0),
    );
    push_rect(
        out,
        start_len,
        plot,
        palette.canvas_color(),
        palette.outline_color(),
        1.0,
    );

    let mid_y = plot.origin.y + plot.size.y * 0.5;
    push_line(
        out,
        start_len,
        Vec2::new(plot.origin.x, mid_y),
        Vec2::new(plot.origin.x + plot.size.x, mid_y),
        palette.divider_color(),
        1.0,
    );

    let mut grid = 1usize;
    while grid < 6 {
        let gx = plot.origin.x + plot.size.x * (grid as f32 / 6.0);
        push_line(
            out,
            start_len,
            Vec2::new(gx, plot.origin.y),
            Vec2::new(gx, plot.origin.y + plot.size.y),
            palette.divider_color(),
            1.0,
        );
        grid += 1;
    }

    let mut points = Vec::with_capacity(WAVEFORM_POINTS);
    let mut i = 0usize;
    while i < WAVEFORM_POINTS {
        let t = i as f32 / (WAVEFORM_POINTS - 1) as f32;
        let phase = t * 18.849_556;
        let amp = (phase.sin() * 0.65 + (phase * 0.37).cos() * 0.35) * (plot.size.y * 0.34);
        points.push(Vec2::new(plot.origin.x + t * plot.size.x, mid_y + amp));
        i += 1;
    }
    if has_budget(out, start_len) {
        out.push(Draw2dCommand::Polyline {
            points,
            color: palette.accent_color(),
            width: 1.5,
            closed: false,
            opacity: 0.9,
        });
    }

    if state.guard_enabled {
        let interval_ms = state.clamped_guard_interval_ms() as f32;
        let window_ms = MAX_GUARD_INTERVAL_MS as f32;
        let mut cursor_ms = interval_ms;
        let mut count = 0usize;
        while cursor_ms <= window_ms && count < MAX_GUARD_MARKERS {
            let ratio = cursor_ms / window_ms;
            let mx = plot.origin.x + ratio * plot.size.x;
            push_line(
                out,
                start_len,
                Vec2::new(mx, plot.origin.y + 2.0),
                Vec2::new(mx, plot.origin.y + plot.size.y - 2.0),
                palette.warning_color(),
                1.5,
            );
            cursor_ms += interval_ms;
            count += 1;
        }
    }

    push_text(
        out,
        start_len,
        Rect::new(plot.origin.x, plot.origin.y + plot.size.y + 4.0, 64.0, 14.0),
        copy_value("timeline_axis_start"),
        10.0,
        palette.text_secondary_color(),
    );
    push_text(
        out,
        start_len,
        Rect::new(
            plot.origin.x + plot.size.x - 76.0,
            plot.origin.y + plot.size.y + 4.0,
            76.0,
            14.0,
        ),
        copy_value("timeline_axis_end"),
        10.0,
        palette.text_secondary_color(),
    );
}

fn render_slider(
    out: &mut Vec<Draw2dCommand>,
    start_len: usize,
    x: f32,
    y: f32,
    width: f32,
    ratio: f32,
    active_color: Draw2dColor,
    palette: &WatermarkThemePalette,
) {
    let clamped = ratio.clamp(0.0, 1.0);
    let track = Rect::new(x, y, width, 6.0);
    push_rounded(
        out,
        start_len,
        track,
        3.0,
        palette.track_color(),
        palette.transparent(),
        0.0,
    );
    let fill_w = (width * clamped).max(6.0);
    let fill = Rect::new(x, y, fill_w, 6.0);
    push_rounded(
        out,
        start_len,
        fill,
        3.0,
        active_color,
        palette.transparent(),
        0.0,
    );
    let mut tick = 0usize;
    while tick < 5 {
        let tx = x + width * (tick as f32 / 4.0);
        push_line(
            out,
            start_len,
            Vec2::new(tx, y - 5.0),
            Vec2::new(tx, y - 2.0),
            palette.divider_color(),
            1.0,
        );
        tick += 1;
    }
    push_circle(
        out,
        start_len,
        Vec2::new(x + width * clamped, y + 3.0),
        7.0,
        palette.thumb_color(),
        active_color,
    );
}

fn has_budget(out: &[Draw2dCommand], start_len: usize) -> bool {
    out.len().saturating_sub(start_len) < WATERMARK_EMBED_CONSOLE_PRIMITIVE_BUDGET
}

fn push_rect(
    out: &mut Vec<Draw2dCommand>,
    start_len: usize,
    rect: Rect,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    if has_budget(out, start_len) {
        out.push(Draw2dCommand::Rect {
            rect,
            fill,
            stroke,
            stroke_width,
            opacity: 1.0,
        });
    }
}

fn push_rounded(
    out: &mut Vec<Draw2dCommand>,
    start_len: usize,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    if has_budget(out, start_len) {
        out.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [radius; 4],
            fill,
            stroke,
            stroke_width,
            opacity: 1.0,
        });
    }
}

fn push_line(
    out: &mut Vec<Draw2dCommand>,
    start_len: usize,
    start: Vec2,
    end: Vec2,
    color: Draw2dColor,
    width: f32,
) {
    if has_budget(out, start_len) {
        out.push(Draw2dCommand::Line {
            start,
            end,
            color,
            width,
            opacity: 1.0,
        });
    }
}

fn push_circle(
    out: &mut Vec<Draw2dCommand>,
    start_len: usize,
    center: Vec2,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
) {
    if has_budget(out, start_len) {
        out.push(Draw2dCommand::Circle {
            center,
            radius,
            fill,
            stroke,
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }
}

fn push_text(
    out: &mut Vec<Draw2dCommand>,
    start_len: usize,
    bounds: Rect,
    text: impl Into<String>,
    font_size: f32,
    color: Draw2dColor,
) {
    if has_budget(out, start_len) {
        out.push(Draw2dCommand::text(bounds, text, font_size, color));
    }
}
