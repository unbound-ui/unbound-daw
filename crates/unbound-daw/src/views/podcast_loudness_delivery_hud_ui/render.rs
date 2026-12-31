use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::podcast_loudness_delivery_hud_ui::copy::{
    COPY_CARD_OVERALL_STATUS, COPY_CARD_PROGRAM_LUFS, COPY_CARD_TARGET_LUFS, COPY_CARD_TRUE_PEAK,
    COPY_COL_GAIN_BAR, COPY_COL_GAIN_VAL, COPY_COL_LAMP, COPY_COL_MEASURED, COPY_COL_PEAK,
    COPY_COL_TRACK, COPY_EMPTY_HINT, COPY_EMPTY_TITLE, COPY_FOOTER_HINT, COPY_HUD_SUBTITLE,
    COPY_HUD_TITLE, COPY_METER_PASS_HINT, COPY_METER_SCALE_HIGH, COPY_METER_SCALE_LOW,
    COPY_METER_SCALE_MID, COPY_METER_SECTION_TITLE, COPY_METER_TARGET_HINT, COPY_TABLE_TITLE,
    format_dbtp, format_delta_lu, format_lufs, format_peak_pair, format_preset_badge,
    format_signed_db, format_track_count_badge, lamp_label, theme_label,
};
use crate::views::podcast_loudness_delivery_hud_ui::state::{
    DeliveryQcLamp, Draw2dCommandList, MAX_PRIMITIVES_LOUDNESS_HUD_UI, MAX_VISIBLE_TRACK_ROWS,
    PodcastLoudnessHudState, TrackLoudnessMeterRow, count_track_lamps, evaluate_overall_lamp,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

const MIN_VIEWPORT_W: f32 = 640.0;
const MIN_VIEWPORT_H: f32 = 420.0;
const METER_MIN_LUFS: f32 = -36.0;
const METER_MAX_LUFS: f32 = 0.0;
const GAIN_BAR_ABS_MAX_DB: f32 = 12.0;

#[derive(Debug, Clone, Copy)]
struct HudThemePalette {
    bg: Draw2dColor,
    panel: Draw2dColor,
    card: Draw2dColor,
    header_bg: Draw2dColor,
    border: Draw2dColor,
    border_strong: Draw2dColor,
    divider: Draw2dColor,
    grid: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    success: Draw2dColor,
    success_soft: Draw2dColor,
    warning: Draw2dColor,
    warning_soft: Draw2dColor,
    error: Draw2dColor,
    error_soft: Draw2dColor,
    transparent: Draw2dColor,
    outer_stroke_width: f32,
}

impl HudThemePalette {
    fn from_theme(theme: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme);
        let is_high_contrast = tokens.id == DawThemeId::HighContrast;
        let is_warm = tokens.id == DawThemeId::WarmAnalog;
        Self {
            bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            panel: Draw2dColor::Token(Token::SURFACE),
            card: Draw2dColor::Token(Token::SURFACE_RAISED),
            header_bg: Draw2dColor::Token(Token::HEADER_BG),
            border: Draw2dColor::Token(if is_high_contrast {
                Token::OUTLINE_STRONG
            } else {
                Token::CARD_BORDER
            }),
            border_strong: Draw2dColor::Token(Token::OUTLINE_STRONG),
            divider: Draw2dColor::Token(Token::DIVIDER),
            grid: Draw2dColor::Token(Token::GRID),
            text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
            text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
            accent: Draw2dColor::Token(if is_warm {
                Token::PRIMARY
            } else {
                Token::ACCENT
            }),
            accent_soft: Draw2dColor::Token(Token::ACCENT_SOFT),
            success: Draw2dColor::Token(Token::SUCCESS),
            success_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
            warning: Draw2dColor::Token(Token::WARNING),
            warning_soft: Draw2dColor::Token(Token::WARNING_SOFT),
            error: Draw2dColor::Token(Token::ERROR),
            error_soft: Draw2dColor::Token(Token::ERROR_SOFT),
            transparent: Draw2dColor::Token(Token::NONE),
            outer_stroke_width: if is_high_contrast { 2.0 } else { 1.0 },
        }
    }

    fn lamp_colors(self, lamp: DeliveryQcLamp) -> (Draw2dColor, Draw2dColor) {
        match lamp {
            DeliveryQcLamp::Pass => (self.success, self.success_soft),
            DeliveryQcLamp::Warning => (self.warning, self.warning_soft),
            DeliveryQcLamp::Fail => (self.error, self.error_soft),
        }
    }
}

fn sanitize_dim(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value.max(fallback)
    } else {
        fallback
    }
}

fn normalize_lufs(value: f32) -> f32 {
    if value.is_finite() {
        ((value - METER_MIN_LUFS) / (METER_MAX_LUFS - METER_MIN_LUFS)).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn push_header(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    state: &PodcastLoudnessHudState,
    theme: DawThemeId,
    effective_lamp: DeliveryQcLamp,
    palette: HudThemePalette,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: palette.header_bg,
        stroke: palette.border,
        stroke_width: palette.outer_stroke_width,
        opacity: 1.0,
    });

    let title_w = (rect.size.x - 390.0).max(180.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, title_w, 20.0),
        COPY_HUD_TITLE,
        14.0,
        palette.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 30.0, title_w, 16.0),
        COPY_HUD_SUBTITLE,
        10.0,
        palette.text_secondary,
    ));

    let badge_y = rect.origin.y + 14.0;
    let lamp_badge_w = 96.0;
    let lamp_badge_x = rect.origin.x + rect.size.x - 14.0 - lamp_badge_w;
    let (lamp_fg, lamp_bg) = palette.lamp_colors(effective_lamp);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(lamp_badge_x, badge_y, lamp_badge_w, 26.0),
        radii: [13.0; 4],
        fill: lamp_bg,
        stroke: lamp_fg,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(lamp_badge_x + 16.0, badge_y + 13.0),
        radius: 5.0,
        fill: lamp_fg,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(lamp_badge_x + 28.0, badge_y + 6.0, lamp_badge_w - 34.0, 14.0),
        lamp_label(effective_lamp),
        10.5,
        lamp_fg,
    ));

    let preset_w = 152.0;
    let preset_x = lamp_badge_x - 8.0 - preset_w;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(preset_x, badge_y, preset_w, 26.0),
        radii: [6.0; 4],
        fill: palette.accent_soft,
        stroke: palette.accent,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let preset_text = format_preset_badge(&state.preset_label);
    cmds.push(Draw2dCommand::text(
        Rect::new(preset_x + 10.0, badge_y + 6.0, preset_w - 20.0, 14.0),
        &preset_text,
        10.0,
        palette.text_primary,
    ));

    let theme_w = 96.0;
    let theme_x = preset_x - 8.0 - theme_w;
    if theme_x > rect.origin.x + 180.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(theme_x, badge_y, theme_w, 26.0),
            radii: [6.0; 4],
            fill: palette.card,
            stroke: palette.border,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(theme_x + 8.0, badge_y + 6.0, theme_w - 16.0, 14.0),
            theme_label(theme),
            10.0,
            palette.text_secondary,
        ));
    }
}

fn push_kpi_card(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    label: &str,
    value: &str,
    subtext: &str,
    accent: Draw2dColor,
    fill: Draw2dColor,
    palette: HudThemePalette,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill,
        stroke: palette.border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(rect.origin.x + 1.0, rect.origin.y + 8.0, 3.0, (rect.size.y - 16.0).max(8.0)),
        fill: accent,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, rect.size.x - 20.0, 14.0),
        label,
        10.0,
        palette.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 26.0, rect.size.x - 20.0, 20.0),
        value,
        13.5,
        palette.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 48.0, rect.size.x - 20.0, 14.0),
        subtext,
        9.5,
        accent,
    ));
}

fn push_summary_kpis(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    state: &PodcastLoudnessHudState,
    effective_lamp: DeliveryQcLamp,
    palette: HudThemePalette,
) {
    let gap = 10.0;
    let card_w = ((rect.size.x - gap * 3.0) * 0.25).max(120.0);
    let (lamp_fg, lamp_bg) = palette.lamp_colors(effective_lamp);
    let (pass_count, warn_count, fail_count) = count_track_lamps(&state.tracks);

    let target_text = format_lufs(state.target_lufs);
    let program_text = format_lufs(state.program_lufs);
    let delta_text = format_delta_lu(state.program_lufs, state.target_lufs);
    let peak_text = format_peak_pair(state.program_true_peak_dbtp, state.max_true_peak_dbtp);
    let margin_text = if state.program_true_peak_dbtp.is_finite()
        && state.max_true_peak_dbtp.is_finite()
    {
        format!("余量 {:+.1} dB", state.max_true_peak_dbtp - state.program_true_peak_dbtp)
    } else {
        COPY_CARD_TRUE_PEAK.to_string()
    };
    let track_stats = format!("达标 {pass_count} · 预警 {warn_count} · 超标 {fail_count}");

    push_kpi_card(
        cmds,
        Rect::new(rect.origin.x, rect.origin.y, card_w, rect.size.y),
        COPY_CARD_TARGET_LUFS,
        &target_text,
        COPY_METER_TARGET_HINT,
        palette.accent,
        palette.card,
        palette,
    );
    push_kpi_card(
        cmds,
        Rect::new(rect.origin.x + card_w + gap, rect.origin.y, card_w, rect.size.y),
        COPY_CARD_PROGRAM_LUFS,
        &program_text,
        &delta_text,
        lamp_fg,
        palette.card,
        palette,
    );
    push_kpi_card(
        cmds,
        Rect::new(rect.origin.x + (card_w + gap) * 2.0, rect.origin.y, card_w, rect.size.y),
        COPY_CARD_TRUE_PEAK,
        &peak_text,
        &margin_text,
        lamp_fg,
        palette.card,
        palette,
    );
    push_kpi_card(
        cmds,
        Rect::new(rect.origin.x + (card_w + gap) * 3.0, rect.origin.y, card_w, rect.size.y),
        COPY_CARD_OVERALL_STATUS,
        lamp_label(effective_lamp),
        &track_stats,
        lamp_fg,
        lamp_bg,
        palette,
    );
}

fn push_program_meter(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    state: &PodcastLoudnessHudState,
    effective_lamp: DeliveryQcLamp,
    palette: HudThemePalette,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: palette.panel,
        stroke: palette.border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 220.0, 16.0),
        COPY_METER_SECTION_TITLE,
        11.5,
        palette.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + rect.size.x - 160.0, rect.origin.y + 8.0, 146.0, 16.0),
        COPY_METER_PASS_HINT,
        9.5,
        palette.text_secondary,
    ));

    let bar_x = rect.origin.x + 14.0;
    let bar_y = rect.origin.y + 30.0;
    let bar_w = (rect.size.x - 28.0).max(160.0);
    let bar_h = 16.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
        radii: [4.0; 4],
        fill: palette.bg,
        stroke: palette.border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let target_lo = normalize_lufs(state.target_lufs - 1.0);
    let target_hi = normalize_lufs(state.target_lufs + 1.0);
    let band_x = bar_x + target_lo * bar_w;
    let band_w = ((target_hi - target_lo) * bar_w).max(4.0);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(band_x, bar_y + 1.0, band_w, bar_h - 2.0),
        fill: palette.success_soft,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let (lamp_fg, _) = palette.lamp_colors(effective_lamp);
    let fill_w = (normalize_lufs(state.program_lufs) * bar_w).max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x + 1.0, bar_y + 3.0, (fill_w - 2.0).max(2.0), bar_h - 6.0),
        radii: [3.0; 4],
        fill: lamp_fg,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let target_x = bar_x + normalize_lufs(state.target_lufs) * bar_w;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(target_x, bar_y - 3.0),
        end: Vec2::new(target_x, bar_y + bar_h + 3.0),
        color: palette.accent,
        width: 2.0,
        opacity: 1.0,
    });

    let label_y = bar_y + bar_h + 4.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(bar_x, label_y, 70.0, 14.0),
        COPY_METER_SCALE_LOW,
        9.0,
        palette.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(bar_x + bar_w * 0.5 - 30.0, label_y, 60.0, 14.0),
        COPY_METER_SCALE_MID,
        9.0,
        palette.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(bar_x + bar_w - 50.0, label_y, 50.0, 14.0),
        COPY_METER_SCALE_HIGH,
        9.0,
        palette.text_secondary,
    ));
}

fn push_track_row(
    cmds: &mut Draw2dCommandList,
    row: &TrackLoudnessMeterRow,
    index: usize,
    row_rect: Rect,
    col_x: [f32; 6],
    col_w: [f32; 6],
    palette: HudThemePalette,
) {
    let row_fill = if index % 2 == 0 {
        palette.card
    } else {
        palette.panel
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: row_rect,
        radii: [4.0; 4],
        fill: row_fill,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let text_y = row_rect.origin.y + (row_rect.size.y - 14.0) * 0.5;
    let label = if row.display_name.trim().is_empty() {
        row.track_id.as_str()
    } else {
        row.display_name.as_str()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(col_x[0], text_y, col_w[0], 14.0),
        label,
        10.0,
        palette.text_primary,
    ));

    let measured = format_lufs(row.measured_lufs);
    cmds.push(Draw2dCommand::text(
        Rect::new(col_x[1], text_y, col_w[1], 14.0),
        &measured,
        10.0,
        palette.text_primary,
    ));

    let bar_h = 8.0;
    let bar_y = row_rect.origin.y + (row_rect.size.y - bar_h) * 0.5;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(col_x[2], bar_y, col_w[2], bar_h),
        radii: [3.0; 4],
        fill: palette.bg,
        stroke: palette.grid,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let zero_x = col_x[2] + col_w[2] * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(zero_x, bar_y - 2.0),
        end: Vec2::new(zero_x, bar_y + bar_h + 2.0),
        color: palette.border_strong,
        width: 1.0,
        opacity: 1.0,
    });

    let (lamp_fg, lamp_bg) = palette.lamp_colors(row.lamp);
    let safe_gain = if row.gain_offset_db.is_finite() {
        row.gain_offset_db.clamp(-GAIN_BAR_ABS_MAX_DB, GAIN_BAR_ABS_MAX_DB)
    } else {
        0.0
    };
    let ratio = (safe_gain.abs() / GAIN_BAR_ABS_MAX_DB).clamp(0.0, 1.0);
    let span_w = (ratio * col_w[2] * 0.5).max(2.0);
    let fill_x = if safe_gain >= 0.0 {
        zero_x
    } else {
        zero_x - span_w
    };
    let bar_color = if safe_gain.abs() < 0.05 {
        palette.accent
    } else {
        lamp_fg
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(fill_x, bar_y + 1.0, span_w, bar_h - 2.0),
        radii: [2.0; 4],
        fill: bar_color,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let gain_text = format_signed_db(row.gain_offset_db);
    cmds.push(Draw2dCommand::text(
        Rect::new(col_x[3], text_y, col_w[3], 14.0),
        &gain_text,
        10.0,
        palette.text_primary,
    ));

    let peak_text = format_dbtp(row.true_peak_dbtp);
    cmds.push(Draw2dCommand::text(
        Rect::new(col_x[4], text_y, col_w[4], 14.0),
        &peak_text,
        10.0,
        palette.text_secondary,
    ));

    let pill_w = (col_w[5] - 4.0).max(52.0);
    let pill_h = (row_rect.size.y - 6.0).clamp(14.0, 20.0);
    let pill_y = row_rect.origin.y + (row_rect.size.y - pill_h) * 0.5;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(col_x[5], pill_y, pill_w, pill_h),
        radii: [pill_h * 0.5; 4],
        fill: lamp_bg,
        stroke: lamp_fg,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(col_x[5] + 10.0, pill_y + pill_h * 0.5),
        radius: 3.5,
        fill: lamp_fg,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(col_x[5] + 18.0, pill_y + (pill_h - 12.0) * 0.5, pill_w - 22.0, 12.0),
        lamp_label(row.lamp),
        9.5,
        lamp_fg,
    ));
}

fn push_track_table(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    state: &PodcastLoudnessHudState,
    palette: HudThemePalette,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: palette.panel,
        stroke: palette.border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 260.0, 16.0),
        COPY_TABLE_TITLE,
        11.5,
        palette.text_primary,
    ));

    let pad_x = 14.0;
    let inner_x = rect.origin.x + pad_x;
    let inner_w = (rect.size.x - pad_x * 2.0).max(480.0);
    let col_w = [
        inner_w * 0.22,
        inner_w * 0.14,
        inner_w * 0.25,
        inner_w * 0.12,
        inner_w * 0.14,
        inner_w * 0.13,
    ];
    let col_x = [
        inner_x,
        inner_x + col_w[0],
        inner_x + col_w[0] + col_w[1],
        inner_x + col_w[0] + col_w[1] + col_w[2],
        inner_x + col_w[0] + col_w[1] + col_w[2] + col_w[3],
        inner_x + col_w[0] + col_w[1] + col_w[2] + col_w[3] + col_w[4],
    ];

    let hdr_y = rect.origin.y + 30.0;
    let hdr_labels = [
        COPY_COL_TRACK,
        COPY_COL_MEASURED,
        COPY_COL_GAIN_BAR,
        COPY_COL_GAIN_VAL,
        COPY_COL_PEAK,
        COPY_COL_LAMP,
    ];
    for (idx, label) in hdr_labels.iter().enumerate() {
        cmds.push(Draw2dCommand::text(
            Rect::new(col_x[idx], hdr_y, col_w[idx], 14.0),
            label,
            9.5,
            palette.text_secondary,
        ));
    }
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(inner_x, hdr_y + 18.0),
        end: Vec2::new(inner_x + inner_w, hdr_y + 18.0),
        color: palette.divider,
        width: 1.0,
        opacity: 1.0,
    });

    if state.tracks.is_empty() {
        let empty_y = hdr_y + 30.0;
        let empty_h = (rect.size.y - 84.0).max(56.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(inner_x, empty_y, inner_w, empty_h),
            radii: [6.0; 4],
            fill: palette.card,
            stroke: palette.border,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x + 16.0, empty_y + 14.0, inner_w - 32.0, 18.0),
            COPY_EMPTY_TITLE,
            12.0,
            palette.text_primary,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x + 16.0, empty_y + 36.0, inner_w - 32.0, 16.0),
            COPY_EMPTY_HINT,
            10.0,
            palette.text_secondary,
        ));
        return 0;
    }

    let visible_count = state.tracks.len().min(MAX_VISIBLE_TRACK_ROWS);
    let list_y = hdr_y + 24.0;
    let avail_h = (rect.origin.y + rect.size.y - 10.0 - list_y).max(24.0);
    let row_gap = 2.0;
    let row_h = ((avail_h - row_gap * visible_count.saturating_sub(1) as f32)
        / visible_count as f32)
        .clamp(18.0, 28.0);

    for (index, row) in state.tracks.iter().take(visible_count).enumerate() {
        let y = list_y + index as f32 * (row_h + row_gap);
        if y + row_h > rect.origin.y + rect.size.y - 4.0 {
            break;
        }
        push_track_row(
            cmds,
            row,
            index,
            Rect::new(inner_x, y, inner_w, row_h),
            col_x,
            col_w,
            palette,
        );
    }

    visible_count
}

fn push_footer(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    visible_tracks: usize,
    total_tracks: usize,
    palette: HudThemePalette,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: palette.header_bg,
        stroke: palette.border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 6.0, (rect.size.x * 0.55).max(160.0), 14.0),
        COPY_FOOTER_HINT,
        9.5,
        palette.text_secondary,
    ));
    let count_text = format_track_count_badge(visible_tracks, total_tracks);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x * 0.56,
            rect.origin.y + 6.0,
            (rect.size.x * 0.42).max(140.0),
            14.0,
        ),
        &count_text,
        9.5,
        palette.text_secondary,
    ));
}

pub fn build_loudness_hud_primitives(
    state: &PodcastLoudnessHudState,
    theme: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> Draw2dCommandList {
    let width = sanitize_dim(viewport_w, MIN_VIEWPORT_W);
    let height = sanitize_dim(viewport_h, MIN_VIEWPORT_H);
    let palette = HudThemePalette::from_theme(theme);
    let effective_lamp = evaluate_overall_lamp(
        state.program_lufs,
        state.target_lufs,
        state.program_true_peak_dbtp,
        state.max_true_peak_dbtp,
    );

    let mut cmds = Draw2dCommandList::with_capacity(280);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, width, height),
        fill: palette.bg,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let pad = 12.0;
    let gap = 10.0;
    let inner_w = (width - pad * 2.0).max(400.0);

    let header_h = 54.0;
    let kpi_h = 68.0;
    let meter_h = 68.0;
    let footer_h = 26.0;

    let mut cursor_y = pad;
    push_header(
        &mut cmds,
        Rect::new(pad, cursor_y, inner_w, header_h),
        state,
        theme,
        effective_lamp,
        palette,
    );
    cursor_y += header_h + gap;

    push_summary_kpis(
        &mut cmds,
        Rect::new(pad, cursor_y, inner_w, kpi_h),
        state,
        effective_lamp,
        palette,
    );
    cursor_y += kpi_h + gap;

    push_program_meter(
        &mut cmds,
        Rect::new(pad, cursor_y, inner_w, meter_h),
        state,
        effective_lamp,
        palette,
    );
    cursor_y += meter_h + gap;

    let table_h = (height - cursor_y - footer_h - gap - pad).max(120.0);
    let visible_tracks = push_track_table(
        &mut cmds,
        Rect::new(pad, cursor_y, inner_w, table_h),
        state,
        palette,
    );
    cursor_y += table_h + gap;

    push_footer(
        &mut cmds,
        Rect::new(pad, cursor_y, inner_w, footer_h),
        visible_tracks,
        state.tracks.len(),
        palette,
    );

    if cmds.len() > MAX_PRIMITIVES_LOUDNESS_HUD_UI {
        cmds.truncate(MAX_PRIMITIVES_LOUDNESS_HUD_UI);
    }

    cmds
}
