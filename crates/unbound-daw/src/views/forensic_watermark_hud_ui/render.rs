use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

use super::copy::{
    COPY_BER_TITLE, COPY_CHART_AXIS_END, COPY_CHART_AXIS_START, COPY_CHART_AXIS_THRESHOLD,
    COPY_CHART_TITLE, COPY_HUD_SUBTITLE, COPY_HUD_TITLE, COPY_ISRC_UNMATCHED, COPY_METRIC_BER,
    COPY_METRIC_CONFIDENCE, COPY_METRIC_ISRC, COPY_METRIC_SNR, COPY_REPORT_FOOTER,
    COPY_STATUS_LOCKED, COPY_STATUS_UNLOCKED, COPY_SUMMARY_PENDING, COPY_SUMMARY_VERIFIED,
    COPY_SUMMARY_WARNING, COPY_UNIT_DB,
};
use super::state::{
    Draw2dRect, FORENSIC_HUD_MAX_PRIMITIVES, FORENSIC_SCORE_HISTORY_LEN, ForensicIntegrityTier,
    ForensicWatermarkHudState, LOCK_CONFIDENCE_THRESHOLD, WARN_CONFIDENCE_THRESHOLD,
};

const BER_SEGMENT_COUNT: usize = 16;

#[derive(Debug, Clone, Copy)]
struct ForensicHudPalette {
    panel_bg: Draw2dColor,
    header_bg: Draw2dColor,
    card_bg: Draw2dColor,
    chart_bg: Draw2dColor,
    border: Draw2dColor,
    border_strong: Draw2dColor,
    grid: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    accent: Draw2dColor,
    success: Draw2dColor,
    success_soft: Draw2dColor,
    warning: Draw2dColor,
    warning_soft: Draw2dColor,
    error: Draw2dColor,
    error_soft: Draw2dColor,
    track_bg: Draw2dColor,
    none: Draw2dColor,
}

impl ForensicHudPalette {
    fn from_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let is_high_contrast = matches!(tokens.theme_kind, ThemeKind::HighContrast);
        let is_warm_analog = matches!(tokens.id, DawThemeId::WarmAnalog);
        let border = if is_high_contrast {
            Draw2dColor::Token(Token::OUTLINE_STRONG)
        } else {
            Draw2dColor::Token(Token::CARD_BORDER)
        };
        let accent = if is_warm_analog {
            Draw2dColor::Token(Token::SECONDARY)
        } else {
            Draw2dColor::Token(Token::PRIMARY)
        };
        let chart_bg = if is_high_contrast {
            Draw2dColor::Token(Token::SURFACE)
        } else {
            Draw2dColor::Token(Token::SURFACE_SUNKEN)
        };
        Self {
            panel_bg: Draw2dColor::Token(Token::SURFACE),
            header_bg: Draw2dColor::Token(Token::HEADER_BG),
            card_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
            chart_bg,
            border,
            border_strong: Draw2dColor::Token(Token::OUTLINE_STRONG),
            grid: Draw2dColor::Token(Token::GRID),
            text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
            text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
            accent,
            success: Draw2dColor::Token(Token::SUCCESS),
            success_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
            warning: Draw2dColor::Token(Token::WARNING),
            warning_soft: Draw2dColor::Token(Token::WARNING_SOFT),
            error: Draw2dColor::Token(Token::ERROR),
            error_soft: Draw2dColor::Token(Token::ERROR_SOFT),
            track_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            none: Draw2dColor::Token(Token::NONE),
        }
    }
}

struct BoundedEmitter<'a> {
    out: &'a mut Vec<Draw2dCommand>,
    emitted: usize,
    limit: usize,
}

impl<'a> BoundedEmitter<'a> {
    fn new(out: &'a mut Vec<Draw2dCommand>, limit: usize) -> Self {
        Self {
            out,
            emitted: 0,
            limit,
        }
    }

    fn push(&mut self, cmd: Draw2dCommand) {
        if self.emitted < self.limit {
            self.out.push(cmd);
            self.emitted += 1;
        }
    }

    fn rounded_rect(
        &mut self,
        rect: Rect,
        radius: f32,
        fill: Draw2dColor,
        stroke: Draw2dColor,
        stroke_width: f32,
    ) {
        self.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [radius; 4],
            fill,
            stroke,
            stroke_width,
            opacity: 1.0,
        });
    }

    fn rect(&mut self, rect: Rect, fill: Draw2dColor, stroke: Draw2dColor, stroke_width: f32) {
        self.push(Draw2dCommand::Rect {
            rect,
            fill,
            stroke,
            stroke_width,
            opacity: 1.0,
        });
    }

    fn line(&mut self, start: Vec2, end: Vec2, color: Draw2dColor, width: f32) {
        self.push(Draw2dCommand::line(start, end, color, width));
    }

    fn circle(
        &mut self,
        center: Vec2,
        radius: f32,
        fill: Draw2dColor,
        stroke: Draw2dColor,
        stroke_width: f32,
    ) {
        self.push(Draw2dCommand::Circle {
            center,
            radius,
            fill,
            stroke,
            stroke_width,
            opacity: 1.0,
        });
    }

    fn text(&mut self, bounds: Rect, content: String, font_size: f32, color: Draw2dColor) {
        self.push(Draw2dCommand::text(bounds, content, font_size, color));
    }
}

pub struct ForensicWatermarkHudView;

impl ForensicWatermarkHudView {
    #[must_use]
    pub fn render(
        state: &ForensicWatermarkHudState,
        theme_id: DawThemeId,
        bounds: Draw2dRect,
        out: &mut Vec<Draw2dCommand>,
    ) -> usize {
        if !bounds.origin.x.is_finite()
            || !bounds.origin.y.is_finite()
            || !bounds.size.x.is_finite()
            || !bounds.size.y.is_finite()
            || bounds.size.x <= 1.0
            || bounds.size.y <= 1.0
        {
            return 0;
        }

        let palette = ForensicHudPalette::from_theme(theme_id);
        let mut emit = BoundedEmitter::new(out, FORENSIC_HUD_MAX_PRIMITIVES);

        let pad = (bounds.size.x.min(bounds.size.y) * 0.03).clamp(6.0, 16.0);
        let inner_x = bounds.origin.x + pad;
        let inner_y = bounds.origin.y + pad;
        let inner_w = (bounds.size.x - pad * 2.0).max(1.0);
        let inner_h = (bounds.size.y - pad * 2.0).max(1.0);

        emit.rounded_rect(bounds, 8.0, palette.panel_bg, palette.border, 1.0);

        let header_h = (inner_h * 0.16).clamp(32.0, 56.0);
        let gap = (pad * 0.75).clamp(4.0, 12.0);
        let kpi_h = (inner_h * 0.22).clamp(44.0, 84.0);
        let footer_h = (inner_h * 0.18).clamp(36.0, 68.0);
        let chart_h = (inner_h - header_h - kpi_h - footer_h - gap * 3.0).max(40.0);

        let header_rect = Rect::new(inner_x, inner_y, inner_w, header_h);
        render_header(&mut emit, state, &palette, header_rect);

        let kpi_y = header_rect.origin.y + header_rect.size.y + gap;
        let kpi_rect = Rect::new(inner_x, kpi_y, inner_w, kpi_h);
        render_kpi_row(&mut emit, state, &palette, kpi_rect, gap);

        let chart_y = kpi_rect.origin.y + kpi_rect.size.y + gap;
        let chart_rect = Rect::new(inner_x, chart_y, inner_w, chart_h);
        render_score_chart(&mut emit, state, &palette, chart_rect);

        let footer_y = chart_rect.origin.y + chart_rect.size.y + gap;
        let footer_rect = Rect::new(inner_x, footer_y, inner_w, footer_h);
        if footer_rect.origin.y + footer_rect.size.y <= bounds.origin.y + bounds.size.y + 1.0 {
            render_ber_footer(&mut emit, state, &palette, footer_rect);
        }

        emit.emitted
    }
}

fn render_header(
    emit: &mut BoundedEmitter<'_>,
    state: &ForensicWatermarkHudState,
    palette: &ForensicHudPalette,
    rect: Rect,
) {
    emit.rounded_rect(rect, 6.0, palette.header_bg, palette.border, 1.0);

    let title_w = (rect.size.x * 0.62).max(1.0);
    let title_rect = Rect::new(
        rect.origin.x + 12.0,
        rect.origin.y + 4.0,
        (title_w - 16.0).max(1.0),
        (rect.size.y * 0.50).max(12.0),
    );
    emit.text(
        title_rect,
        COPY_HUD_TITLE.to_owned(),
        14.0,
        palette.text_primary,
    );

    let subtitle_rect = Rect::new(
        rect.origin.x + 12.0,
        rect.origin.y + rect.size.y * 0.50,
        (title_w - 16.0).max(1.0),
        (rect.size.y * 0.42).max(10.0),
    );
    emit.text(
        subtitle_rect,
        COPY_HUD_SUBTITLE.to_owned(),
        11.0,
        palette.text_secondary,
    );

    let badge_w = (rect.size.x * 0.30).clamp(96.0, 180.0);
    let badge_h = (rect.size.y * 0.56).clamp(20.0, 30.0);
    let badge_rect = Rect::new(
        rect.origin.x + rect.size.x - badge_w - 10.0,
        rect.origin.y + (rect.size.y - badge_h) * 0.5,
        badge_w,
        badge_h,
    );
    let (badge_fill, badge_stroke, dot_color, label) = if state.frame_locked {
        (
            palette.success_soft,
            palette.success,
            palette.success,
            COPY_STATUS_LOCKED,
        )
    } else {
        (
            palette.warning_soft,
            palette.warning,
            palette.warning,
            COPY_STATUS_UNLOCKED,
        )
    };
    emit.rounded_rect(badge_rect, badge_h * 0.5, badge_fill, badge_stroke, 1.0);
    emit.circle(
        Vec2::new(
            badge_rect.origin.x + 12.0,
            badge_rect.origin.y + badge_rect.size.y * 0.5,
        ),
        4.0,
        dot_color,
        palette.none,
        0.0,
    );
    let badge_text_rect = Rect::new(
        badge_rect.origin.x + 22.0,
        badge_rect.origin.y + 2.0,
        (badge_rect.size.x - 28.0).max(1.0),
        (badge_rect.size.y - 4.0).max(1.0),
    );
    emit.text(badge_text_rect, label.to_owned(), 11.0, palette.text_primary);
}

fn render_kpi_row(
    emit: &mut BoundedEmitter<'_>,
    state: &ForensicWatermarkHudState,
    palette: &ForensicHudPalette,
    rect: Rect,
    gap: f32,
) {
    let card_count = 4usize;
    let total_gap = gap * (card_count - 1) as f32;
    let card_w = ((rect.size.x - total_gap) / card_count as f32).max(1.0);

    let conf = state.clamped_confidence();
    let snr_db = state.clamped_snr_db();
    let snr_norm = state.normalized_snr();
    let ber = state.clamped_ber();

    let conf_color = score_color(conf, palette);
    let ber_color = if ber <= 0.02 {
        palette.success
    } else if ber <= 0.10 {
        palette.warning
    } else {
        palette.error
    };
    let isrc_display = match state.matched_isrc.as_deref() {
        Some(code) if !code.trim().is_empty() => code.to_owned(),
        _ => COPY_ISRC_UNMATCHED.to_owned(),
    };

    let conf_value = format!("{:.1}%", conf * 100.0);
    let snr_value = format!("{snr_db:.1} {COPY_UNIT_DB}");
    let ber_value = format!("{:.2}%", ber * 100.0);

    let cards = [
        (COPY_METRIC_CONFIDENCE, conf_value, conf_color, Some(conf)),
        (COPY_METRIC_SNR, snr_value, palette.accent, Some(snr_norm)),
        (COPY_METRIC_BER, ber_value, ber_color, Some(1.0 - ber)),
        (
            COPY_METRIC_ISRC,
            isrc_display,
            if state.matched_isrc.is_some() {
                palette.success
            } else {
                palette.border_strong
            },
            None,
        ),
    ];

    for (idx, (label, value, bar_color, progress)) in cards.iter().enumerate() {
        let card_x = rect.origin.x + idx as f32 * (card_w + gap);
        let card_rect = Rect::new(card_x, rect.origin.y, card_w, rect.size.y);
        emit.rounded_rect(card_rect, 6.0, palette.card_bg, palette.border, 1.0);

        let accent_strip = Rect::new(
            card_rect.origin.x + 1.0,
            card_rect.origin.y + 8.0,
            3.0,
            (card_rect.size.y - 16.0).max(4.0),
        );
        emit.rect(accent_strip, *bar_color, palette.none, 0.0);

        let label_rect = Rect::new(
            card_rect.origin.x + 10.0,
            card_rect.origin.y + 6.0,
            (card_rect.size.x - 16.0).max(1.0),
            (card_rect.size.y * 0.30).max(10.0),
        );
        emit.text(label_rect, (*label).to_owned(), 11.0, palette.text_secondary);

        let value_rect = Rect::new(
            card_rect.origin.x + 10.0,
            card_rect.origin.y + card_rect.size.y * 0.34,
            (card_rect.size.x - 16.0).max(1.0),
            (card_rect.size.y * 0.38).max(12.0),
        );
        emit.text(value_rect, value.clone(), 13.0, palette.text_primary);

        if let Some(ratio) = progress {
            let track_h = 5.0;
            let track_y = card_rect.origin.y + card_rect.size.y - track_h - 8.0;
            let track_w = (card_rect.size.x - 20.0).max(4.0);
            let track_rect = Rect::new(card_rect.origin.x + 10.0, track_y, track_w, track_h);
            emit.rounded_rect(track_rect, 2.5, palette.track_bg, palette.none, 0.0);
            let fill_w = (track_w * ratio.clamp(0.0, 1.0)).max(2.0);
            let fill_rect = Rect::new(card_rect.origin.x + 10.0, track_y, fill_w, track_h);
            emit.rounded_rect(fill_rect, 2.5, *bar_color, palette.none, 0.0);
        }
    }
}

fn render_score_chart(
    emit: &mut BoundedEmitter<'_>,
    state: &ForensicWatermarkHudState,
    palette: &ForensicHudPalette,
    rect: Rect,
) {
    emit.rounded_rect(rect, 6.0, palette.chart_bg, palette.border, 1.0);

    let title_rect = Rect::new(
        rect.origin.x + 12.0,
        rect.origin.y + 6.0,
        (rect.size.x * 0.55).max(1.0),
        18.0,
    );
    emit.text(
        title_rect,
        COPY_CHART_TITLE.to_owned(),
        12.0,
        palette.text_primary,
    );

    let threshold_legend_rect = Rect::new(
        rect.origin.x + rect.size.x - 110.0,
        rect.origin.y + 6.0,
        98.0,
        18.0,
    );
    emit.text(
        threshold_legend_rect,
        format!("{COPY_CHART_AXIS_THRESHOLD} {:.0}%", LOCK_CONFIDENCE_THRESHOLD * 100.0),
        10.0,
        palette.success,
    );

    let plot_x = rect.origin.x + 12.0;
    let plot_y = rect.origin.y + 28.0;
    let plot_w = (rect.size.x - 24.0).max(8.0);
    let plot_h = (rect.size.y - 50.0).max(12.0);

    for step in 1..=4 {
        let ratio = step as f32 * 0.25;
        let gy = plot_y + plot_h * (1.0 - ratio);
        emit.line(
            Vec2::new(plot_x, gy),
            Vec2::new(plot_x + plot_w, gy),
            palette.grid,
            1.0,
        );
    }

    let thresh_y = plot_y + plot_h * (1.0 - LOCK_CONFIDENCE_THRESHOLD);
    emit.line(
        Vec2::new(plot_x, thresh_y),
        Vec2::new(plot_x + plot_w, thresh_y),
        palette.success,
        1.5,
    );

    let slot_w = plot_w / FORENSIC_SCORE_HISTORY_LEN as f32;
    let bar_w = (slot_w * 0.62).max(1.5);
    let mut curve_points = Vec::with_capacity(FORENSIC_SCORE_HISTORY_LEN);

    for idx in 0..FORENSIC_SCORE_HISTORY_LEN {
        let score = state.score_at(idx);
        let cx = plot_x + (idx as f32 + 0.5) * slot_w;
        let bar_h = (plot_h * score).max(1.5);
        let by = plot_y + plot_h - bar_h;
        let bar_rect = Rect::new(cx - bar_w * 0.5, by, bar_w, bar_h);
        emit.rect(bar_rect, score_color(score, palette), palette.none, 0.0);
        curve_points.push(Vec2::new(cx, by));
    }

    let peak_idx = state.peak_score_index();
    let latest_idx = FORENSIC_SCORE_HISTORY_LEN - 1;
    let peak_pt = curve_points[peak_idx];
    let latest_pt = curve_points[latest_idx];

    emit.push(Draw2dCommand::polyline(
        curve_points,
        palette.accent,
        1.75,
        false,
    ));

    emit.circle(peak_pt, 3.5, palette.success, palette.panel_bg, 1.0);
    emit.circle(latest_pt, 4.0, palette.accent, palette.panel_bg, 1.0);

    let axis_y = plot_y + plot_h + 4.0;
    let left_axis = Rect::new(plot_x, axis_y, 72.0, 14.0);
    let right_axis = Rect::new(plot_x + plot_w - 64.0, axis_y, 64.0, 14.0);
    emit.text(
        left_axis,
        COPY_CHART_AXIS_START.to_owned(),
        10.0,
        palette.text_secondary,
    );
    emit.text(
        right_axis,
        COPY_CHART_AXIS_END.to_owned(),
        10.0,
        palette.text_secondary,
    );
}

fn render_ber_footer(
    emit: &mut BoundedEmitter<'_>,
    state: &ForensicWatermarkHudState,
    palette: &ForensicHudPalette,
    rect: Rect,
) {
    let tier = state.integrity_tier();
    let (bg, border, active_color, summary) = match tier {
        ForensicIntegrityTier::Verified => (
            palette.success_soft,
            palette.success,
            palette.success,
            COPY_SUMMARY_VERIFIED,
        ),
        ForensicIntegrityTier::Warning => (
            palette.warning_soft,
            palette.warning,
            palette.warning,
            COPY_SUMMARY_WARNING,
        ),
        ForensicIntegrityTier::Pending => (
            palette.error_soft,
            palette.error,
            palette.error,
            COPY_SUMMARY_PENDING,
        ),
    };

    emit.rounded_rect(rect, 6.0, bg, border, 1.0);

    let title_rect = Rect::new(
        rect.origin.x + 12.0,
        rect.origin.y + 4.0,
        (rect.size.x * 0.45).max(1.0),
        16.0,
    );
    emit.text(
        title_rect,
        COPY_BER_TITLE.to_owned(),
        11.0,
        palette.text_primary,
    );

    let tag_rect = Rect::new(
        rect.origin.x + rect.size.x - 96.0,
        rect.origin.y + 4.0,
        84.0,
        16.0,
    );
    emit.text(
        tag_rect,
        COPY_REPORT_FOOTER.to_owned(),
        10.0,
        palette.text_secondary,
    );

    let quality = (1.0 - state.clamped_ber()).clamp(0.0, 1.0);
    let filled_segments = ((quality * BER_SEGMENT_COUNT as f32).round() as usize)
        .min(BER_SEGMENT_COUNT);
    let seg_area_x = rect.origin.x + 12.0;
    let seg_area_w = (rect.size.x - 24.0).max(16.0);
    let seg_gap = 3.0;
    let seg_w = ((seg_area_w - seg_gap * (BER_SEGMENT_COUNT - 1) as f32)
        / BER_SEGMENT_COUNT as f32)
        .max(2.0);
    let seg_y = rect.origin.y + rect.size.y * 0.44;
    let seg_h = 8.0;

    for idx in 0..BER_SEGMENT_COUNT {
        let sx = seg_area_x + idx as f32 * (seg_w + seg_gap);
        let fill = if idx < filled_segments {
            active_color
        } else {
            palette.track_bg
        };
        emit.rounded_rect(
            Rect::new(sx, seg_y, seg_w, seg_h),
            2.0,
            fill,
            palette.none,
            0.0,
        );
    }

    let summary_rect = Rect::new(
        rect.origin.x + 12.0,
        seg_y + seg_h + 4.0,
        (rect.size.x - 24.0).max(1.0),
        14.0,
    );
    emit.text(
        summary_rect,
        summary.to_owned(),
        10.0,
        palette.text_primary,
    );
}

fn score_color(score: f32, palette: &ForensicHudPalette) -> Draw2dColor {
    if score >= LOCK_CONFIDENCE_THRESHOLD {
        palette.success
    } else if score >= WARN_CONFIDENCE_THRESHOLD {
        palette.warning
    } else {
        palette.error
    }
}
