use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::binaural_monitor_hud_ui::copy::{
    COPY_CHECK_EQ_SLOT, COPY_CHECK_INTERLOCK, COPY_CHECK_REFLECTION, COPY_CHECK_XRUN,
    COPY_EQ_SLOT_OFF, COPY_EQ_SLOT_ON, COPY_INTERLOCK_ACTIVE, COPY_INTERLOCK_BYPASSED,
    COPY_KPI_BUDGET_TITLE, COPY_KPI_CHANNELS_TITLE, COPY_KPI_INTERLOCK_TITLE,
    COPY_KPI_LOUDNESS_TITLE, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_SECTION_CHECKLIST,
    COPY_SECTION_SPEAKERS, COPY_SECTION_STAGES, COPY_SECTION_TIERS, COPY_STAGE_HRTF,
    COPY_STAGE_PANNER, COPY_STAGE_REFLECTION, bed_layout_label, compliance_label,
    distance_mode_label, format_budget_percent, format_channel_budget, format_footer_summary,
    format_loudness_pair, format_stage_us, format_tier_label, monitor_mode_label,
    reflection_tier_label,
};
use crate::views::binaural_monitor_hud_ui::state::{
    BINAURAL_HUD_MAX_PRIMITIVES, BinauralMonitorHudLayout, BinauralMonitorHudRenderStats,
    BinauralMonitorHudState, ComplianceLevel, Draw2dContext, Draw2dRect, MAX_ATMOS_TOTAL_CHANNELS,
    MAX_SPEAKER_CHANNELS, SPATIAL_RT_BUDGET_TIERS,
};
use crate::views::studio_theme::ssot::StudioThemeTokens;

const fn compliance_tokens(level: ComplianceLevel) -> (Token, Token) {
    match level {
        ComplianceLevel::Pass => (Token::SUCCESS_SOFT, Token::SUCCESS),
        ComplianceLevel::Warning => (Token::WARNING_SOFT, Token::WARNING),
        ComplianceLevel::Fail => (Token::ERROR_SOFT, Token::ERROR),
    }
}

const fn ratio_fill_token(ratio: f32) -> Token {
    if ratio > 1.0 {
        Token::ERROR
    } else if ratio >= 0.85 {
        Token::WARNING
    } else {
        Token::SUCCESS
    }
}

fn push_rounded_panel(
    ctx: &mut Draw2dContext,
    rect: Rect,
    radii: f32,
    fill: Token,
    stroke: Token,
    stroke_width: f32,
) {
    ctx.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radii; 4],
        fill: Draw2dColor::Token(fill),
        stroke: Draw2dColor::Token(stroke),
        stroke_width,
        opacity: 1.0,
    });
}

fn push_header(ctx: &mut Draw2dContext, rect: Rect, state: &BinauralMonitorHudState) -> usize {
    let start = ctx.len();
    push_rounded_panel(ctx, rect, 8.0, Token::SURFACE_RAISED, Token::OUTLINE, 1.0);

    ctx.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 300.0, 20.0),
        COPY_PANEL_TITLE,
        14.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    ctx.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 29.0,
            (rect.size.x - 190.0).max(160.0),
            16.0,
        ),
        COPY_PANEL_SUBTITLE,
        10.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));

    let overall = state.overall_compliance();
    let (badge_bg, badge_fg) = compliance_tokens(overall);
    let badge_w = 112.0;
    let badge_h = 26.0;
    let badge_rect = Rect::new(
        rect.origin.x + rect.size.x - badge_w - 12.0,
        rect.origin.y + (rect.size.y - badge_h) * 0.5,
        badge_w,
        badge_h,
    );
    push_rounded_panel(ctx, badge_rect, 13.0, badge_bg, badge_fg, 1.0);
    ctx.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 14.0,
            badge_rect.origin.y + 5.0,
            badge_w - 28.0,
            16.0,
        ),
        compliance_label(overall),
        11.0,
        Draw2dColor::Token(badge_fg),
    ));

    ctx.len().saturating_sub(start)
}

fn push_kpi_row(ctx: &mut Draw2dContext, rect: Rect, state: &BinauralMonitorHudState) -> usize {
    let start = ctx.len();
    let gap = 8.0;
    let card_w = ((rect.size.x - gap * 3.0) * 0.25).max(80.0);

    let interlock_val = monitor_mode_label(state.monitor_mode);
    let channels_val = format_channel_budget(state.total_channels(), MAX_ATMOS_TOTAL_CHANNELS);
    let budget_val = format_budget_percent(state.spatial_budget_ratio());
    let loudness_val = format_loudness_pair(
        state.loudness.integrated_lkfs,
        state.loudness.true_peak_dbtp,
    );

    let cards = [
        (
            COPY_KPI_INTERLOCK_TITLE,
            interlock_val,
            state.interlock_compliance(),
        ),
        (
            COPY_KPI_CHANNELS_TITLE,
            channels_val.as_str(),
            state.channel_compliance(),
        ),
        (
            COPY_KPI_BUDGET_TITLE,
            budget_val.as_str(),
            state.budget_compliance(),
        ),
        (
            COPY_KPI_LOUDNESS_TITLE,
            loudness_val.as_str(),
            state.loudness.compliance(),
        ),
    ];

    for (idx, (title, value, status)) in cards.iter().enumerate() {
        let cx = rect.origin.x + (card_w + gap) * idx as f32;
        let card_rect = Rect::new(cx, rect.origin.y, card_w, rect.size.y);
        let (_, accent) = compliance_tokens(*status);
        push_rounded_panel(ctx, card_rect, 6.0, Token::CARD_BG, Token::CARD_BORDER, 1.0);
        ctx.push(Draw2dCommand::text(
            Rect::new(cx + 10.0, rect.origin.y + 8.0, card_w - 20.0, 14.0),
            *title,
            10.0,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ));
        ctx.push(Draw2dCommand::text(
            Rect::new(cx + 10.0, rect.origin.y + 28.0, card_w - 20.0, 22.0),
            *value,
            14.0,
            Draw2dColor::Token(accent),
        ));
    }

    ctx.len().saturating_sub(start)
}

fn push_tier_matrix(ctx: &mut Draw2dContext, rect: Rect, state: &BinauralMonitorHudState) -> usize {
    let start = ctx.len();
    push_rounded_panel(ctx, rect, 6.0, Token::SURFACE_RAISED, Token::OUTLINE, 1.0);
    ctx.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 7.0,
            rect.size.x - 20.0,
            16.0,
        ),
        COPY_SECTION_TIERS,
        11.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let row_h = 21.0;
    let base_y = rect.origin.y + 28.0;
    for (idx, tier) in SPATIAL_RT_BUDGET_TIERS.iter().enumerate() {
        let is_active = idx == state.active_tier_index;
        let row_rect = Rect::new(
            rect.origin.x + 8.0,
            base_y + (row_h + 3.0) * idx as f32,
            rect.size.x - 16.0,
            row_h,
        );
        let (fill, stroke, text_tok) = if is_active {
            (Token::ACCENT_SOFT, Token::PRIMARY, Token::TEXT_PRIMARY)
        } else {
            (Token::SURFACE_SUNKEN, Token::NONE, Token::TEXT_SECONDARY)
        };
        push_rounded_panel(
            ctx,
            row_rect,
            4.0,
            fill,
            stroke,
            if is_active { 1.0 } else { 0.0 },
        );
        let label = format_tier_label(*tier);
        ctx.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + 8.0,
                row_rect.origin.y + 3.0,
                row_rect.size.x - 16.0,
                15.0,
            ),
            &label,
            10.0,
            Draw2dColor::Token(text_tok),
        ));
    }

    ctx.len().saturating_sub(start)
}

fn push_stage_bars(ctx: &mut Draw2dContext, rect: Rect, state: &BinauralMonitorHudState) -> usize {
    let start = ctx.len();
    push_rounded_panel(ctx, rect, 6.0, Token::SURFACE_RAISED, Token::OUTLINE, 1.0);
    ctx.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 7.0,
            rect.size.x - 20.0,
            16.0,
        ),
        COPY_SECTION_STAGES,
        11.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let tier = state.active_tier();
    let stages = [
        (
            COPY_STAGE_HRTF,
            state.stage_timing.hrtf_us,
            tier.hrtf_budget_us,
        ),
        (
            COPY_STAGE_PANNER,
            state.stage_timing.panner_us,
            tier.panner_budget_us,
        ),
        (
            COPY_STAGE_REFLECTION,
            state.stage_timing.reflection_lfe_us,
            tier.reflection_lfe_budget_us,
        ),
    ];

    let bar_w = (rect.size.x - 24.0).max(80.0);
    let base_y = rect.origin.y + 30.0;
    for (idx, (label, used, budget)) in stages.iter().enumerate() {
        let ry = base_y + idx as f32 * 30.0;
        let ratio = *used as f32 / (*budget).max(1) as f32;
        ctx.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 12.0, ry, bar_w * 0.62, 14.0),
            *label,
            10.0,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ));
        let readout = format_stage_us(*used, *budget);
        ctx.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 12.0 + bar_w * 0.56, ry, bar_w * 0.44, 14.0),
            &readout,
            10.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));
        let track_rect = Rect::new(rect.origin.x + 12.0, ry + 16.0, bar_w, 8.0);
        push_rounded_panel(ctx, track_rect, 4.0, Token::CONTROL_TRACK, Token::NONE, 0.0);
        let fill_w = (bar_w * ratio.clamp(0.0, 1.0)).max(2.0);
        let fill_rect = Rect::new(track_rect.origin.x, track_rect.origin.y, fill_w, 8.0);
        push_rounded_panel(
            ctx,
            fill_rect,
            4.0,
            ratio_fill_token(ratio),
            Token::NONE,
            0.0,
        );
    }

    ctx.len().saturating_sub(start)
}

fn push_checklist(ctx: &mut Draw2dContext, rect: Rect, state: &BinauralMonitorHudState) -> usize {
    let start = ctx.len();
    push_rounded_panel(ctx, rect, 6.0, Token::SURFACE_RAISED, Token::OUTLINE, 1.0);
    ctx.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 7.0,
            rect.size.x - 20.0,
            16.0,
        ),
        COPY_SECTION_CHECKLIST,
        11.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let interlock_text = if state.crossfeed_auto_bypassed {
        COPY_INTERLOCK_BYPASSED
    } else {
        COPY_INTERLOCK_ACTIVE
    };
    let eq_text = if state.headphone_eq_slot_active {
        COPY_EQ_SLOT_ON
    } else {
        COPY_EQ_SLOT_OFF
    };
    let xrun_text = format!("欠载次数 {}", state.xrun_count);
    let refl_text = format!(
        "{} ({})",
        reflection_tier_label(state.reflection_tier),
        distance_mode_label(state.distance_mode)
    );

    let items = [
        (
            COPY_CHECK_INTERLOCK,
            interlock_text,
            state.interlock_compliance(),
        ),
        (
            COPY_CHECK_XRUN,
            xrun_text.as_str(),
            if state.xrun_count == 0 {
                ComplianceLevel::Pass
            } else {
                ComplianceLevel::Fail
            },
        ),
        (
            COPY_CHECK_EQ_SLOT,
            eq_text,
            if state.headphone_eq_slot_active {
                ComplianceLevel::Pass
            } else {
                ComplianceLevel::Warning
            },
        ),
        (
            COPY_CHECK_REFLECTION,
            refl_text.as_str(),
            if state.spatial_budget_ratio() >= 0.85 {
                ComplianceLevel::Warning
            } else {
                ComplianceLevel::Pass
            },
        ),
    ];

    let col_w = ((rect.size.x - 24.0 - 8.0) * 0.5).max(120.0);
    for (idx, (label, val, status)) in items.iter().enumerate() {
        let col = (idx % 2) as f32;
        let row = (idx / 2) as f32;
        let ix = rect.origin.x + 12.0 + col * (col_w + 8.0);
        let iy = rect.origin.y + 28.0 + row * 26.0;
        let (pill_bg, pill_fg) = compliance_tokens(*status);
        push_rounded_panel(
            ctx,
            Rect::new(ix, iy, col_w, 22.0),
            4.0,
            Token::SURFACE_SUNKEN,
            Token::NONE,
            0.0,
        );
        ctx.push(Draw2dCommand::text(
            Rect::new(ix + 8.0, iy + 4.0, col_w * 0.62, 14.0),
            *label,
            10.0,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ));
        let badge_w = (col_w * 0.34).max(60.0);
        let badge_rect = Rect::new(ix + col_w - badge_w - 4.0, iy + 2.0, badge_w, 18.0);
        push_rounded_panel(ctx, badge_rect, 9.0, pill_bg, pill_fg, 0.0);
        ctx.push(Draw2dCommand::text(
            Rect::new(
                badge_rect.origin.x + 6.0,
                badge_rect.origin.y + 2.0,
                badge_w - 12.0,
                14.0,
            ),
            *val,
            9.0,
            Draw2dColor::Token(pill_fg),
        ));
    }

    ctx.len().saturating_sub(start)
}

fn push_speaker_strip(
    ctx: &mut Draw2dContext,
    rect: Rect,
    state: &BinauralMonitorHudState,
) -> usize {
    let start = ctx.len();
    push_rounded_panel(ctx, rect, 6.0, Token::SURFACE_RAISED, Token::OUTLINE, 1.0);
    let title = format!(
        "{}  ({})",
        COPY_SECTION_SPEAKERS,
        bed_layout_label(state.layout)
    );
    ctx.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 6.0,
            rect.size.x - 20.0,
            15.0,
        ),
        &title,
        10.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let active_beds = state.layout.channel_count();
    let pad = 10.0;
    let gap = 4.0;
    let bar_area_w = (rect.size.x - pad * 2.0).max(160.0);
    let col_w = ((bar_area_w - gap * (MAX_SPEAKER_CHANNELS as f32 - 1.0))
        / MAX_SPEAKER_CHANNELS as f32)
        .max(4.0);
    let track_h = (rect.size.y - 30.0).max(14.0);
    let track_y = rect.origin.y + 24.0;

    for idx in 0..MAX_SPEAKER_CHANNELS {
        let bx = rect.origin.x + pad + (col_w + gap) * idx as f32;
        let track_rect = Rect::new(bx, track_y, col_w, track_h);
        push_rounded_panel(ctx, track_rect, 2.0, Token::CONTROL_TRACK, Token::NONE, 0.0);

        let level = if state.speaker_rms[idx].is_finite() {
            state.speaker_rms[idx].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let fill_h = (track_h * level).max(1.0);
        let fill_tok = if idx >= active_beds {
            Token::DISABLED
        } else if level > 0.85 {
            Token::ERROR
        } else if level > 0.65 {
            Token::WARNING
        } else {
            Token::SUCCESS
        };
        let fill_rect = Rect::new(bx, track_y + (track_h - fill_h), col_w, fill_h);
        push_rounded_panel(ctx, fill_rect, 2.0, fill_tok, Token::NONE, 0.0);
    }

    ctx.len().saturating_sub(start)
}

fn push_footer(
    ctx: &mut Draw2dContext,
    rect: Rect,
    state: &BinauralMonitorHudState,
    theme: &StudioThemeTokens,
) -> usize {
    let start = ctx.len();
    push_rounded_panel(
        ctx,
        rect,
        6.0,
        Token::STATUS_BAR_SURFACE,
        Token::DIVIDER,
        1.0,
    );
    let summary = format_footer_summary(
        theme.id,
        state.adm_fingerprint,
        state.total_hoa_energy,
        state.total_speaker_energy,
    );
    ctx.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 6.0,
            rect.size.x - 20.0,
            16.0,
        ),
        &summary,
        10.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    ctx.len().saturating_sub(start)
}

pub fn render_binaural_monitor_hud_with_stats(
    ctx: &mut Draw2dContext,
    rect: Draw2dRect,
    state: &BinauralMonitorHudState,
) -> BinauralMonitorHudRenderStats {
    let start_len = ctx.len();
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let layout = BinauralMonitorHudLayout::compute(rect);

    push_rounded_panel(
        ctx,
        layout.root_rect,
        10.0,
        Token::SURFACE,
        Token::OUTLINE,
        1.0,
    );
    let header_primitives = push_header(ctx, layout.header_rect, state);
    let kpi_primitives = push_kpi_row(ctx, layout.kpi_rect, state);
    let tier_matrix_primitives = push_tier_matrix(ctx, layout.tier_matrix_rect, state);
    let stage_bars_primitives = push_stage_bars(ctx, layout.stage_bars_rect, state);
    let checklist_primitives = push_checklist(ctx, layout.checklist_rect, state);
    let speaker_strip_primitives = push_speaker_strip(ctx, layout.speaker_strip_rect, state);
    let footer_primitives = push_footer(ctx, layout.footer_rect, state, theme);

    let total_primitives = ctx.len().saturating_sub(start_len);
    debug_assert!(total_primitives <= BINAURAL_HUD_MAX_PRIMITIVES);

    BinauralMonitorHudRenderStats {
        header_primitives,
        kpi_primitives,
        tier_matrix_primitives,
        stage_bars_primitives,
        checklist_primitives,
        speaker_strip_primitives,
        footer_primitives,
        total_primitives,
    }
}
