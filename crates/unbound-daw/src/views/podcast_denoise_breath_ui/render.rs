use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::podcast_denoise_breath_ui::copy::{
    COPY_BTN_APPLY_BATCH_TRIM, COPY_BTN_CAPTURE_NOISE, COPY_BTN_FILTER_EXEMPT_OFF,
    COPY_BTN_FILTER_EXEMPT_ON, COPY_COL_CONFIDENCE, COPY_COL_KIND, COPY_COL_SPEAKER,
    COPY_COL_STATUS, COPY_COL_TIME, COPY_EMPTY_MARKERS_HINT, COPY_EMPTY_MARKERS_TITLE,
    COPY_FREQ_HIGH, COPY_FREQ_HIGH_MID, COPY_FREQ_LOW, COPY_FREQ_LOW_MID, COPY_FREQ_MID,
    COPY_LEGEND_NOISE_FLOOR, COPY_LEGEND_REDUCTION_CURVE, COPY_PANEL_MARKERS_TITLE,
    COPY_PANEL_SPECTRUM_SUBTITLE, COPY_PANEL_SPECTRUM_TITLE, COPY_SPEAKER_LABEL,
    COPY_SPEAKER_UNSELECTED, COPY_SPECTRUM_EMPTY, COPY_STATUS_EXEMPT, COPY_STATUS_PENDING_TRIM,
    COPY_THEME_DARK, COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT, COPY_THEME_WARM_ANALOG,
    COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE, format_marker_count_badge, format_strength_percent,
};
use crate::views::podcast_denoise_breath_ui::state::{
    MAX_BAND_DISPLAY_COUNT, MAX_MARKER_DISPLAY_COUNT, PodcastDenoiseBreathViewState,
    normalize_confidence, normalize_noise_floor_ratio, normalize_reduction_ratio,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub type Draw2dCommandList = Vec<Draw2dCommand>;

pub const MAX_PRIMITIVES_DENOISE_BREATH_UI: usize = 1150;

const MIN_VIEWPORT_W: f32 = 360.0;
const MIN_VIEWPORT_H: f32 = 280.0;
const OUTER_PAD: f32 = 12.0;
const HEADER_H: f32 = 58.0;
const FOOTER_H: f32 = 30.0;
const PANEL_GAP: f32 = 10.0;

#[derive(Debug, Clone, Copy)]
struct ThemeMetrics {
    theme_label: &'static str,
    border_width: f32,
    curve_width: f32,
    divider_width: f32,
    accent_fill: Token,
    accent_stroke: Token,
    panel_fill: Token,
    card_fill: Token,
    sunken_fill: Token,
    text_primary: Token,
    text_secondary: Token,
    border_token: Token,
    curve_token: Token,
    floor_token: Token,
    exempt_fill: Token,
    exempt_stroke: Token,
    pending_fill: Token,
    pending_stroke: Token,
}

impl ThemeMetrics {
    fn from_theme(theme: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme);
        let (theme_label, border_width, curve_width, divider_width) = match tokens.id {
            DawThemeId::Dark => (COPY_THEME_DARK, 1.0, 2.0, 1.0),
            DawThemeId::Light => (COPY_THEME_LIGHT, 1.0, 2.0, 1.0),
            DawThemeId::WarmAnalog => (COPY_THEME_WARM_ANALOG, 1.25, 2.25, 1.0),
            DawThemeId::HighContrast => (COPY_THEME_HIGH_CONTRAST, 2.0, 2.5, 1.5),
        };
        let border_token = match tokens.id {
            DawThemeId::HighContrast => Token::OUTLINE_STRONG,
            _ => Token::CARD_BORDER,
        };
        Self {
            theme_label,
            border_width,
            curve_width,
            divider_width,
            accent_fill: Token::ACCENT_SOFT,
            accent_stroke: Token::ACCENT,
            panel_fill: Token::SURFACE_RAISED,
            card_fill: Token::SURFACE,
            sunken_fill: Token::SURFACE_SUNKEN,
            text_primary: Token::TEXT_PRIMARY,
            text_secondary: Token::TEXT_SECONDARY,
            border_token,
            curve_token: Token::PRIMARY,
            floor_token: Token::SECONDARY,
            exempt_fill: Token::SUCCESS_SOFT,
            exempt_stroke: Token::SUCCESS,
            pending_fill: Token::WARNING_SOFT,
            pending_stroke: Token::WARNING,
        }
    }
}

fn no_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn token_color(token: Token) -> Draw2dColor {
    Draw2dColor::Token(token)
}

fn sanitize_viewport(viewport_w: f32, viewport_h: f32) -> (f32, f32) {
    let w = if viewport_w.is_finite() {
        viewport_w.max(MIN_VIEWPORT_W)
    } else {
        MIN_VIEWPORT_W
    };
    let h = if viewport_h.is_finite() {
        viewport_h.max(MIN_VIEWPORT_H)
    } else {
        MIN_VIEWPORT_H
    };
    (w, h)
}

fn push_header(
    cmds: &mut Draw2dCommandList,
    state: &PodcastDenoiseBreathViewState,
    rect: Rect,
    metrics: ThemeMetrics,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: token_color(metrics.panel_fill),
        stroke: token_color(metrics.border_token),
        stroke_width: metrics.border_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 280.0, 20.0),
        COPY_VIEW_TITLE,
        14.0,
        token_color(metrics.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 30.0, 320.0, 16.0),
        COPY_VIEW_SUBTITLE,
        10.0,
        token_color(metrics.text_secondary),
    ));

    let speaker_text = if state.selected_speaker_id.trim().is_empty() {
        COPY_SPEAKER_UNSELECTED.to_string()
    } else {
        format!("{COPY_SPEAKER_LABEL}：{}", state.selected_speaker_id)
    };
    let right_x = (rect.origin.x + rect.size.x - 420.0).max(rect.origin.x + 290.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(right_x, rect.origin.y + 12.0, 160.0, 32.0),
        radii: [6.0; 4],
        fill: token_color(metrics.card_fill),
        stroke: token_color(metrics.border_token),
        stroke_width: metrics.border_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(right_x + 8.0, rect.origin.y + 20.0, 144.0, 16.0),
        speaker_text,
        10.0,
        token_color(metrics.text_primary),
    ));

    let capture_rect = Rect::new(right_x + 170.0, rect.origin.y + 12.0, 110.0, 32.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: capture_rect,
        radii: [6.0; 4],
        fill: token_color(metrics.accent_fill),
        stroke: token_color(metrics.accent_stroke),
        stroke_width: metrics.border_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            capture_rect.origin.x + 10.0,
            capture_rect.origin.y + 8.0,
            90.0,
            16.0,
        ),
        COPY_BTN_CAPTURE_NOISE,
        10.0,
        token_color(metrics.text_primary),
    ));

    let apply_rect = Rect::new(right_x + 290.0, rect.origin.y + 12.0, 116.0, 32.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: apply_rect,
        radii: [6.0; 4],
        fill: token_color(metrics.pending_fill),
        stroke: token_color(metrics.pending_stroke),
        stroke_width: metrics.border_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            apply_rect.origin.x + 8.0,
            apply_rect.origin.y + 8.0,
            100.0,
            16.0,
        ),
        COPY_BTN_APPLY_BATCH_TRIM,
        10.0,
        token_color(metrics.text_primary),
    ));
}

fn push_spectrum_panel(
    cmds: &mut Draw2dCommandList,
    state: &PodcastDenoiseBreathViewState,
    rect: Rect,
    metrics: ThemeMetrics,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: token_color(metrics.panel_fill),
        stroke: token_color(metrics.border_token),
        stroke_width: metrics.border_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 10.0, 220.0, 18.0),
        COPY_PANEL_SPECTRUM_TITLE,
        12.0,
        token_color(metrics.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 28.0, 260.0, 14.0),
        COPY_PANEL_SPECTRUM_SUBTITLE,
        9.5,
        token_color(metrics.text_secondary),
    ));

    let strength_badge_rect = Rect::new(
        (rect.origin.x + rect.size.x - 132.0).max(rect.origin.x + 12.0),
        rect.origin.y + 10.0,
        118.0,
        24.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: strength_badge_rect,
        radii: [5.0; 4],
        fill: token_color(metrics.card_fill),
        stroke: token_color(metrics.accent_stroke),
        stroke_width: metrics.border_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            strength_badge_rect.origin.x + 8.0,
            strength_badge_rect.origin.y + 4.0,
            102.0,
            16.0,
        ),
        format_strength_percent(state.strength_percent),
        9.5,
        token_color(metrics.text_primary),
    ));

    let legend_y = rect.origin.y + 46.0;
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(rect.origin.x + 14.0, legend_y + 3.0, 10.0, 6.0),
        fill: token_color(metrics.floor_token),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 28.0, legend_y, 70.0, 14.0),
        COPY_LEGEND_NOISE_FLOOR,
        9.0,
        token_color(metrics.text_secondary),
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(rect.origin.x + 108.0, legend_y + 6.0),
        end: Vec2::new(rect.origin.x + 124.0, legend_y + 6.0),
        color: token_color(metrics.curve_token),
        width: metrics.curve_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 128.0, legend_y, 70.0, 14.0),
        COPY_LEGEND_REDUCTION_CURVE,
        9.0,
        token_color(metrics.text_secondary),
    ));

    let plot_rect = Rect::new(
        rect.origin.x + 14.0,
        rect.origin.y + 66.0,
        (rect.size.x - 28.0).max(80.0),
        (rect.size.y - 98.0).max(60.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot_rect,
        radii: [6.0; 4],
        fill: token_color(metrics.sunken_fill),
        stroke: token_color(metrics.border_token),
        stroke_width: metrics.border_width,
        opacity: 1.0,
    });

    for step in 1..=3 {
        let y = plot_rect.origin.y + plot_rect.size.y * (step as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_rect.origin.x + 1.0, y),
            end: Vec2::new(plot_rect.origin.x + plot_rect.size.x - 1.0, y),
            color: token_color(Token::GRID),
            width: metrics.divider_width,
            opacity: 0.75,
        });
    }

    let freq_labels = [
        COPY_FREQ_LOW,
        COPY_FREQ_LOW_MID,
        COPY_FREQ_MID,
        COPY_FREQ_HIGH_MID,
        COPY_FREQ_HIGH,
    ];
    for (idx, label) in freq_labels.iter().enumerate() {
        let ratio = (idx as f32 + 0.5) / freq_labels.len() as f32;
        let x = plot_rect.origin.x + plot_rect.size.x * ratio;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot_rect.origin.y + 1.0),
            end: Vec2::new(x, plot_rect.origin.y + plot_rect.size.y - 1.0),
            color: token_color(Token::GRID),
            width: metrics.divider_width,
            opacity: 0.45,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                (x - 22.0).max(plot_rect.origin.x),
                plot_rect.origin.y + plot_rect.size.y + 6.0,
                44.0,
                14.0,
            ),
            *label,
            9.0,
            token_color(metrics.text_secondary),
        ));
    }

    let visible_bands: Vec<_> = state.bands.iter().take(MAX_BAND_DISPLAY_COUNT).collect();
    if visible_bands.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot_rect.origin.x + 16.0,
                plot_rect.origin.y + plot_rect.size.y * 0.45,
                (plot_rect.size.x - 32.0).max(40.0),
                18.0,
            ),
            COPY_SPECTRUM_EMPTY,
            10.5,
            token_color(metrics.text_secondary),
        ));
        return;
    }

    let slot_w = plot_rect.size.x / visible_bands.len() as f32;
    let bar_w = (slot_w * 0.46).clamp(2.0, 18.0);
    let mut curve_points = Vec::with_capacity(visible_bands.len());

    for (idx, band) in visible_bands.iter().enumerate() {
        let cx = plot_rect.origin.x + slot_w * (idx as f32 + 0.5);
        let floor_ratio = normalize_noise_floor_ratio(band.noise_floor_db);
        let floor_h = (plot_rect.size.y * floor_ratio).max(2.0);
        let floor_y = plot_rect.origin.y + plot_rect.size.y - floor_h;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(cx - bar_w * 0.5, floor_y, bar_w, floor_h),
            fill: token_color(metrics.floor_token),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 0.45,
        });

        let red_ratio = normalize_reduction_ratio(band.reduction_db, state.strength_percent);
        let red_h = (plot_rect.size.y * red_ratio).max(1.0);
        let red_y = plot_rect.origin.y + red_h;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(cx - bar_w * 0.35, plot_rect.origin.y + 1.0, bar_w * 0.7, red_h),
            fill: token_color(metrics.accent_fill),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 0.85,
        });
        curve_points.push(Vec2::new(cx, red_y));
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, red_y),
            radius: 3.0,
            fill: token_color(metrics.curve_token),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    if curve_points.len() >= 2 {
        cmds.push(Draw2dCommand::Polyline {
            points: curve_points,
            color: token_color(metrics.curve_token),
            width: metrics.curve_width,
            closed: false,
            opacity: 1.0,
        });
    }
}

fn push_markers_panel(
    cmds: &mut Draw2dCommandList,
    state: &PodcastDenoiseBreathViewState,
    rect: Rect,
    metrics: ThemeMetrics,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: token_color(metrics.panel_fill),
        stroke: token_color(metrics.border_token),
        stroke_width: metrics.border_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 10.0, 220.0, 18.0),
        COPY_PANEL_MARKERS_TITLE,
        12.0,
        token_color(metrics.text_primary),
    ));

    let visible_markers: Vec<_> = state
        .markers
        .iter()
        .filter(|marker| !state.show_exempt_only || marker.exempt)
        .take(MAX_MARKER_DISPLAY_COUNT)
        .collect();

    let count_badge_rect = Rect::new(
        (rect.origin.x + rect.size.x - 246.0).max(rect.origin.x + 12.0),
        rect.origin.y + 8.0,
        116.0,
        24.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: count_badge_rect,
        radii: [5.0; 4],
        fill: token_color(metrics.card_fill),
        stroke: token_color(metrics.border_token),
        stroke_width: metrics.border_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            count_badge_rect.origin.x + 8.0,
            count_badge_rect.origin.y + 5.0,
            100.0,
            14.0,
        ),
        format_marker_count_badge(visible_markers.len(), state.markers.len()),
        9.0,
        token_color(metrics.text_secondary),
    ));

    let filter_rect = Rect::new(
        (rect.origin.x + rect.size.x - 122.0).max(rect.origin.x + 134.0),
        rect.origin.y + 8.0,
        110.0,
        24.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: filter_rect,
        radii: [5.0; 4],
        fill: token_color(if state.show_exempt_only {
            metrics.exempt_fill
        } else {
            metrics.card_fill
        }),
        stroke: token_color(if state.show_exempt_only {
            metrics.exempt_stroke
        } else {
            metrics.border_token
        }),
        stroke_width: metrics.border_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            filter_rect.origin.x + 8.0,
            filter_rect.origin.y + 5.0,
            94.0,
            14.0,
        ),
        if state.show_exempt_only {
            COPY_BTN_FILTER_EXEMPT_ON
        } else {
            COPY_BTN_FILTER_EXEMPT_OFF
        },
        9.0,
        token_color(metrics.text_primary),
    ));

    let list_x = rect.origin.x + 12.0;
    let list_w = (rect.size.x - 24.0).max(160.0);
    let col_y = rect.origin.y + 38.0;

    cmds.push(Draw2dCommand::text(
        Rect::new(list_x + 8.0, col_y, 74.0, 14.0),
        COPY_COL_SPEAKER,
        9.0,
        token_color(metrics.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(list_x + list_w * 0.20, col_y, 78.0, 14.0),
        COPY_COL_TIME,
        9.0,
        token_color(metrics.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(list_x + list_w * 0.43, col_y, 64.0, 14.0),
        COPY_COL_KIND,
        9.0,
        token_color(metrics.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(list_x + list_w * 0.63, col_y, 60.0, 14.0),
        COPY_COL_CONFIDENCE,
        9.0,
        token_color(metrics.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(list_x + list_w * 0.82, col_y, 58.0, 14.0),
        COPY_COL_STATUS,
        9.0,
        token_color(metrics.text_secondary),
    ));

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(list_x, col_y + 18.0),
        end: Vec2::new(list_x + list_w, col_y + 18.0),
        color: token_color(Token::DIVIDER),
        width: metrics.divider_width,
        opacity: 1.0,
    });

    if visible_markers.is_empty() {
        let empty_rect = Rect::new(list_x, col_y + 30.0, list_w, 64.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: empty_rect,
            radii: [6.0; 4],
            fill: token_color(metrics.sunken_fill),
            stroke: token_color(metrics.border_token),
            stroke_width: metrics.border_width,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                empty_rect.origin.x + 16.0,
                empty_rect.origin.y + 16.0,
                (empty_rect.size.x - 32.0).max(40.0),
                16.0,
            ),
            COPY_EMPTY_MARKERS_TITLE,
            10.5,
            token_color(metrics.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                empty_rect.origin.x + 16.0,
                empty_rect.origin.y + 36.0,
                (empty_rect.size.x - 32.0).max(40.0),
                14.0,
            ),
            COPY_EMPTY_MARKERS_HINT,
            9.5,
            token_color(metrics.text_secondary),
        ));
        return;
    }

    let avail_h = (rect.origin.y + rect.size.y - (col_y + 24.0) - 10.0).max(160.0);
    let row_gap = 4.0;
    let row_h = ((avail_h - row_gap * (MAX_MARKER_DISPLAY_COUNT.saturating_sub(1) as f32))
        / MAX_MARKER_DISPLAY_COUNT as f32)
        .clamp(18.0, 28.0);

    for (idx, marker) in visible_markers.iter().enumerate() {
        let row_y = col_y + 24.0 + idx as f32 * (row_h + row_gap);
        let row_rect = Rect::new(list_x, row_y, list_w, row_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [4.0; 4],
            fill: token_color(metrics.card_fill),
            stroke: token_color(metrics.border_token),
            stroke_width: metrics.border_width * 0.85,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(list_x + 8.0, row_y + 4.0, list_w * 0.18, row_h - 6.0),
            marker.speaker_label.clone(),
            9.5,
            token_color(metrics.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                list_x + list_w * 0.20,
                row_y + 4.0,
                list_w * 0.21,
                row_h - 6.0,
            ),
            marker.time_label.clone(),
            9.5,
            token_color(metrics.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                list_x + list_w * 0.43,
                row_y + 4.0,
                list_w * 0.18,
                row_h - 6.0,
            ),
            marker.kind_label.clone(),
            9.5,
            token_color(metrics.text_primary),
        ));

        let bar_x = list_x + list_w * 0.63;
        let bar_w = (list_w * 0.16).max(24.0);
        let bar_y = row_y + (row_h - 6.0) * 0.5;
        let conf = normalize_confidence(marker.confidence);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, bar_w, 6.0),
            radii: [3.0; 4],
            fill: token_color(metrics.sunken_fill),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, (bar_w * conf).max(2.0), 6.0),
            radii: [3.0; 4],
            fill: token_color(metrics.curve_token),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let badge_x = list_x + list_w * 0.82;
        let badge_w = (list_w * 0.16).max(48.0);
        let badge_h = (row_h - 6.0).max(12.0);
        let (badge_fill, badge_stroke, badge_label) = if marker.exempt {
            (
                metrics.exempt_fill,
                metrics.exempt_stroke,
                COPY_STATUS_EXEMPT,
            )
        } else {
            (
                metrics.pending_fill,
                metrics.pending_stroke,
                COPY_STATUS_PENDING_TRIM,
            )
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(badge_x, row_y + 3.0, badge_w, badge_h),
            radii: [4.0; 4],
            fill: token_color(badge_fill),
            stroke: token_color(badge_stroke),
            stroke_width: metrics.border_width * 0.85,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(badge_x + 6.0, row_y + 4.0, badge_w - 12.0, badge_h - 2.0),
            badge_label,
            8.5,
            token_color(metrics.text_primary),
        ));
    }
}

fn push_footer(
    cmds: &mut Draw2dCommandList,
    state: &PodcastDenoiseBreathViewState,
    rect: Rect,
    metrics: ThemeMetrics,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: token_color(metrics.panel_fill),
        stroke: token_color(metrics.border_token),
        stroke_width: metrics.border_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 7.0,
            (rect.size.x - 140.0).max(80.0),
            16.0,
        ),
        state.status_message.clone(),
        9.5,
        token_color(metrics.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (rect.origin.x + rect.size.x - 116.0).max(rect.origin.x + 12.0),
            rect.origin.y + 7.0,
            104.0,
            16.0,
        ),
        metrics.theme_label,
        9.0,
        token_color(metrics.text_secondary),
    ));
}

#[must_use]
pub fn build_denoise_breath_view_primitives(
    state: &PodcastDenoiseBreathViewState,
    theme: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> Draw2dCommandList {
    let (w, h) = sanitize_viewport(viewport_w, viewport_h);
    let metrics = ThemeMetrics::from_theme(theme);
    let mut cmds: Draw2dCommandList = Vec::with_capacity(384);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: token_color(Token::SURFACE),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let inner_w = (w - OUTER_PAD * 2.0).max(160.0);
    let header_rect = Rect::new(OUTER_PAD, OUTER_PAD, inner_w, HEADER_H);
    push_header(&mut cmds, state, header_rect, metrics);

    let body_y = header_rect.origin.y + header_rect.size.y + PANEL_GAP;
    let body_h = (h - body_y - FOOTER_H - PANEL_GAP - OUTER_PAD).max(120.0);
    let spectrum_h = (body_h * 0.44).clamp(120.0, 260.0);
    let spectrum_rect = Rect::new(OUTER_PAD, body_y, inner_w, spectrum_h);
    push_spectrum_panel(&mut cmds, state, spectrum_rect, metrics);

    let markers_y = spectrum_rect.origin.y + spectrum_rect.size.y + PANEL_GAP;
    let markers_h = (body_y + body_h - markers_y).max(120.0);
    let markers_rect = Rect::new(OUTER_PAD, markers_y, inner_w, markers_h);
    push_markers_panel(&mut cmds, state, markers_rect, metrics);

    let footer_rect = Rect::new(OUTER_PAD, h - OUTER_PAD - FOOTER_H, inner_w, FOOTER_H);
    push_footer(&mut cmds, state, footer_rect, metrics);

    cmds.truncate(MAX_PRIMITIVES_DENOISE_BREATH_UI);
    cmds
}
