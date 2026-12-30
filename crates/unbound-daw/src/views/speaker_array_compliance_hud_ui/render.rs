use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::speaker_array_compliance_hud_ui::copy::{
    COPY_BINAURAL_ACTIVE, COPY_BINAURAL_BYPASSED, COPY_BINAURAL_NOTE_ACTIVE,
    COPY_BINAURAL_NOTE_BYPASSED, COPY_CHANNEL_FALLBACK, COPY_COL_CHANNEL, COPY_COL_DELAY,
    COPY_COL_MUTE, COPY_COL_PEAK, COPY_COL_POLARITY, COPY_COL_TRIM, COPY_EMPTY_SPEAKERS,
    COPY_HUD_SUBTITLE, COPY_HUD_TITLE, COPY_KPI_DELTA, COPY_KPI_INTEGRATED, COPY_KPI_TARGET,
    COPY_KPI_TRUE_PEAK, COPY_LEGEND_FAIL, COPY_LEGEND_PASS, COPY_LEGEND_WARN,
    COPY_POLARITY_INVERTED, COPY_POLARITY_NORMAL, COPY_STATE_ACTIVE, COPY_STATE_MUTED, format_db,
    format_dbtp, format_delay_ms, format_delta_lkfs, format_layout_badge, format_lkfs,
    format_rendered_count, format_signed_db,
};
use crate::views::speaker_array_compliance_hud_ui::model::{
    ComplianceLevel, DELAY_MAX_MS, Draw2dCommandList, LOUDNESS_MAX_LKFS, LOUDNESS_MIN_LKFS,
    MAX_SPEAKER_HUD_PRIMITIVES, MAX_VISIBLE_SPEAKER_ROWS, MIN_HUD_VIEWPORT_H, MIN_HUD_VIEWPORT_W,
    PEAK_MAX_DBFS, PEAK_MIN_DBFS, SpeakerArrayComplianceHudViewModel, SpeakerHudRenderStats,
    TRIM_MAX_DB, TRIM_MIN_DB, normalized_ratio, peak_level_compliance, sanitize_finite,
    sanitize_viewport_dim,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::StudioThemeTokens;

const OUTER_PAD: f32 = 12.0;
const SECTION_GAP: f32 = 8.0;
const HEADER_HEIGHT: f32 = 52.0;
const BINAURAL_BAR_HEIGHT: f32 = 28.0;
const KPI_STRIP_HEIGHT: f32 = 68.0;
const TABLE_HEADER_HEIGHT: f32 = 24.0;
const FOOTER_HEIGHT: f32 = 26.0;
const ROW_GAP: f32 = 3.0;
const MIN_ROW_HEIGHT: f32 = 20.0;
const MAX_ROW_HEIGHT: f32 = 30.0;

#[must_use]
const fn to_draw2d(color: Rgba8) -> Draw2dColor {
    color.to_draw2d()
}

#[must_use]
const fn transparent() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn push_panel(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    radii: [f32; 4],
    fill: Rgba8,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii,
        fill: to_draw2d(fill),
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

fn push_bar_fill(
    cmds: &mut Draw2dCommandList,
    track: Rect,
    ratio: f32,
    fill: Rgba8,
    radii: [f32; 4],
) {
    let clamped = ratio.clamp(0.0, 1.0);
    let fill_w = (track.size.x * clamped).max(if clamped > 0.0 { 2.0 } else { 0.0 });
    push_panel(
        cmds,
        Rect::new(track.origin.x, track.origin.y, fill_w, track.size.y),
        radii,
        fill,
        transparent(),
        0.0,
    );
}

fn compliance_palette(level: ComplianceLevel, tokens: &StudioThemeTokens) -> (Rgba8, Rgba8, Rgba8) {
    match level {
        ComplianceLevel::Pass => (
            tokens.status.success_soft,
            tokens.status.success,
            tokens.status.success,
        ),
        ComplianceLevel::Warning => (
            tokens.status.warning_soft,
            tokens.status.warning,
            tokens.status.warning,
        ),
        ComplianceLevel::Fail => (
            tokens.status.error_soft,
            tokens.status.error,
            tokens.status.error,
        ),
    }
}

struct ColumnLayout {
    ch_x: f32,
    ch_w: f32,
    trim_x: f32,
    trim_w: f32,
    delay_x: f32,
    delay_w: f32,
    pol_x: f32,
    pol_w: f32,
    mute_x: f32,
    mute_w: f32,
    peak_x: f32,
    peak_w: f32,
}

impl ColumnLayout {
    fn from_row_rect(row: Rect) -> Self {
        let gap = 8.0;
        let x0 = row.origin.x + 8.0;
        let usable = (row.size.x - 16.0 - gap * 5.0).max(320.0);
        let ch_w = (usable * 0.17).clamp(72.0, 140.0);
        let pol_w = 50.0;
        let mute_w = 50.0;
        let remaining = (usable - ch_w - pol_w - mute_w).max(160.0);
        let trim_w = remaining * 0.32;
        let delay_w = remaining * 0.30;
        let peak_w = (remaining - trim_w - delay_w).max(80.0);

        let ch_x = x0;
        let trim_x = ch_x + ch_w + gap;
        let delay_x = trim_x + trim_w + gap;
        let pol_x = delay_x + delay_w + gap;
        let mute_x = pol_x + pol_w + gap;
        let peak_x = mute_x + mute_w + gap;

        Self {
            ch_x,
            ch_w,
            trim_x,
            trim_w,
            delay_x,
            delay_w,
            pol_x,
            pol_w,
            mute_x,
            mute_w,
            peak_x,
            peak_w,
        }
    }
}

fn push_header(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    vm: &SpeakerArrayComplianceHudViewModel,
    tokens: &StudioThemeTokens,
) {
    push_panel(
        cmds,
        rect,
        [8.0; 4],
        tokens.surface.card,
        to_draw2d(tokens.border.subtle),
        1.0,
    );

    let comp_w = 88.0;
    let layout_w = 136.0;
    let badge_h = 28.0;
    let badge_y = rect.origin.y + (rect.size.y - badge_h) * 0.5;
    let comp_x = rect.origin.x + rect.size.x - comp_w - 10.0;
    let layout_x = comp_x - layout_w - 8.0;

    let title_max_w = (layout_x - rect.origin.x - 22.0).max(140.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, title_max_w, 18.0),
        COPY_HUD_TITLE,
        14.0,
        to_draw2d(tokens.text.primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 28.0,
            title_max_w,
            16.0,
        ),
        COPY_HUD_SUBTITLE,
        10.5,
        to_draw2d(tokens.text.secondary),
    ));

    let layout_rect = Rect::new(layout_x, badge_y, layout_w, badge_h);
    push_panel(
        cmds,
        layout_rect,
        [6.0; 4],
        tokens.surface.overlay,
        to_draw2d(tokens.border.control_border),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout_rect.origin.x + 8.0,
            layout_rect.origin.y + 6.0,
            layout_rect.size.x - 16.0,
            16.0,
        ),
        format_layout_badge(&vm.layout_label),
        11.0,
        to_draw2d(tokens.text.primary),
    ));

    let (comp_bg, comp_stroke, comp_fg) = compliance_palette(vm.compliance, tokens);
    let comp_rect = Rect::new(comp_x, badge_y, comp_w, badge_h);
    push_panel(
        cmds,
        comp_rect,
        [6.0; 4],
        comp_bg,
        to_draw2d(comp_stroke),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            comp_rect.origin.x + 12.0,
            comp_rect.origin.y + 6.0,
            comp_rect.size.x - 24.0,
            16.0,
        ),
        vm.compliance.label_zh(),
        11.5,
        to_draw2d(comp_fg),
    ));
}

fn push_binaural_bar(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    bypassed: bool,
    tokens: &StudioThemeTokens,
) {
    let (bg, stroke, dot, label, note) = if bypassed {
        (
            tokens.status.warning_soft,
            tokens.status.warning,
            tokens.status.warning,
            COPY_BINAURAL_BYPASSED,
            COPY_BINAURAL_NOTE_BYPASSED,
        )
    } else {
        (
            tokens.status.success_soft,
            tokens.status.success,
            tokens.status.success,
            COPY_BINAURAL_ACTIVE,
            COPY_BINAURAL_NOTE_ACTIVE,
        )
    };
    push_panel(cmds, rect, [6.0; 4], bg, to_draw2d(stroke), 1.0);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 16.0, rect.origin.y + rect.size.y * 0.5),
        radius: 4.5,
        fill: to_draw2d(dot),
        stroke: transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 28.0, rect.origin.y + 6.0, 148.0, 16.0),
        label,
        11.0,
        to_draw2d(tokens.text.primary),
    ));
    let note_w = (rect.size.x - 196.0).max(120.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 184.0, rect.origin.y + 6.0, note_w, 16.0),
        note,
        10.5,
        to_draw2d(tokens.text.secondary),
    ));
}

fn push_loudness_kpi_strip(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    vm: &SpeakerArrayComplianceHudViewModel,
    tokens: &StudioThemeTokens,
) {
    let gap = 8.0;
    let card_h = 46.0;
    let card_w = ((rect.size.x - gap * 3.0) * 0.25).max(120.0);

    let peak_color = if vm.true_peak_dbtp > -1.0 {
        tokens.status.error
    } else if vm.true_peak_dbtp > -2.0 {
        tokens.status.warning
    } else {
        tokens.status.success
    };
    let delta = sanitize_finite(vm.integrated_lkfs, 0.0) - sanitize_finite(vm.target_lkfs, 0.0);
    let delta_color = if delta.abs() > 2.0 {
        tokens.status.error
    } else if delta.abs() > 1.0 {
        tokens.status.warning
    } else {
        tokens.status.success
    };

    let cards = [
        (
            COPY_KPI_INTEGRATED,
            format_lkfs(vm.integrated_lkfs),
            tokens.lcd.primary_digits,
        ),
        (
            COPY_KPI_TARGET,
            format_lkfs(vm.target_lkfs),
            tokens.text.primary,
        ),
        (
            COPY_KPI_DELTA,
            format_delta_lkfs(vm.integrated_lkfs, vm.target_lkfs),
            delta_color,
        ),
        (
            COPY_KPI_TRUE_PEAK,
            format_dbtp(vm.true_peak_dbtp),
            peak_color,
        ),
    ];

    for (idx, (label, value, fg)) in cards.iter().enumerate() {
        let cx = rect.origin.x + (idx as f32) * (card_w + gap);
        let card_rect = Rect::new(cx, rect.origin.y, card_w, card_h);
        push_panel(
            cmds,
            card_rect,
            [6.0; 4],
            tokens.lcd.background,
            to_draw2d(tokens.lcd.border),
            1.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 10.0, rect.origin.y + 6.0, card_w - 20.0, 14.0),
            *label,
            10.0,
            to_draw2d(tokens.lcd.secondary_label),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 10.0, rect.origin.y + 22.0, card_w - 20.0, 18.0),
            value.as_str(),
            12.0,
            to_draw2d(*fg),
        ));
    }

    let bar_rect = Rect::new(
        rect.origin.x,
        rect.origin.y + card_h + 6.0,
        rect.size.x,
        12.0,
    );
    push_panel(
        cmds,
        bar_rect,
        [4.0; 4],
        tokens.acoustic_meter.track_bg,
        to_draw2d(tokens.border.subtle),
        1.0,
    );
    let integrated_ratio =
        normalized_ratio(vm.integrated_lkfs, LOUDNESS_MIN_LKFS, LOUDNESS_MAX_LKFS);
    let (_, _, bar_fg) = compliance_palette(vm.compliance, tokens);
    push_bar_fill(cmds, bar_rect, integrated_ratio, bar_fg, [4.0; 4]);

    let target_ratio = normalized_ratio(vm.target_lkfs, LOUDNESS_MIN_LKFS, LOUDNESS_MAX_LKFS);
    let tick_x = bar_rect.origin.x + bar_rect.size.x * target_ratio;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(tick_x, bar_rect.origin.y - 2.0),
        end: Vec2::new(tick_x, bar_rect.origin.y + bar_rect.size.y + 2.0),
        color: to_draw2d(tokens.text.primary),
        width: 2.0,
        opacity: 1.0,
    });
}

fn push_table_header(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    cols: &ColumnLayout,
    tokens: &StudioThemeTokens,
) {
    push_panel(
        cmds,
        rect,
        [4.0; 4],
        tokens.surface.panel,
        to_draw2d(tokens.border.divider),
        1.0,
    );
    let y = rect.origin.y + 5.0;
    let headers = [
        (cols.ch_x, cols.ch_w, COPY_COL_CHANNEL),
        (cols.trim_x, cols.trim_w, COPY_COL_TRIM),
        (cols.delay_x, cols.delay_w, COPY_COL_DELAY),
        (cols.pol_x, cols.pol_w, COPY_COL_POLARITY),
        (cols.mute_x, cols.mute_w, COPY_COL_MUTE),
        (cols.peak_x, cols.peak_w, COPY_COL_PEAK),
    ];
    for (x, w, text) in headers {
        cmds.push(Draw2dCommand::text(
            Rect::new(x, y, w, 14.0),
            text,
            10.5,
            to_draw2d(tokens.text.secondary),
        ));
    }
}

fn push_footer(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    rendered: usize,
    total: usize,
    tokens: &StudioThemeTokens,
) {
    push_panel(
        cmds,
        rect,
        [6.0; 4],
        tokens.surface.card,
        to_draw2d(tokens.border.subtle),
        1.0,
    );
    let ly = rect.origin.y + 6.0;
    let mut lx = rect.origin.x + 12.0;
    let legends = [
        (COPY_LEGEND_PASS, tokens.status.success),
        (COPY_LEGEND_WARN, tokens.status.warning),
        (COPY_LEGEND_FAIL, tokens.status.error),
    ];
    for (label, color) in legends {
        push_panel(
            cmds,
            Rect::new(lx, ly + 2.0, 10.0, 10.0),
            [2.0; 4],
            color,
            transparent(),
            0.0,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 14.0, ly, 62.0, 14.0),
            label,
            10.0,
            to_draw2d(tokens.text.secondary),
        ));
        lx += 82.0;
    }
    let count_w = 136.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (rect.origin.x + rect.size.x - count_w - 10.0).max(lx + 8.0),
            ly,
            count_w,
            14.0,
        ),
        format_rendered_count(rendered, total),
        10.0,
        to_draw2d(tokens.text.secondary),
    ));
}

#[must_use]
pub fn build_speaker_array_compliance_hud_draw_list(
    vm: &SpeakerArrayComplianceHudViewModel,
    viewport_w: f32,
    viewport_h: f32,
) -> (Draw2dCommandList, SpeakerHudRenderStats) {
    let tokens = StudioThemeTokens::for_theme(vm.theme_id);
    let safe_w = sanitize_viewport_dim(viewport_w, MIN_HUD_VIEWPORT_W);
    let safe_h = sanitize_viewport_dim(viewport_h, MIN_HUD_VIEWPORT_H);
    let content_w = (safe_w - OUTER_PAD * 2.0).max(320.0);

    let mut cmds = Vec::with_capacity(320);

    push_panel(
        &mut cmds,
        Rect::new(0.0, 0.0, safe_w, safe_h),
        [0.0; 4],
        tokens.surface.canvas,
        transparent(),
        0.0,
    );

    let header_rect = Rect::new(OUTER_PAD, OUTER_PAD, content_w, HEADER_HEIGHT);
    push_header(&mut cmds, header_rect, vm, tokens);

    let binaural_rect = Rect::new(
        OUTER_PAD,
        header_rect.origin.y + header_rect.size.y + SECTION_GAP,
        content_w,
        BINAURAL_BAR_HEIGHT,
    );
    push_binaural_bar(&mut cmds, binaural_rect, vm.binaural_bypassed, tokens);

    let kpi_rect = Rect::new(
        OUTER_PAD,
        binaural_rect.origin.y + binaural_rect.size.y + SECTION_GAP,
        content_w,
        KPI_STRIP_HEIGHT,
    );
    push_loudness_kpi_strip(&mut cmds, kpi_rect, vm, tokens);

    let footer_rect = Rect::new(
        OUTER_PAD,
        safe_h - OUTER_PAD - FOOTER_HEIGHT,
        content_w,
        FOOTER_HEIGHT,
    );

    let table_y = kpi_rect.origin.y + kpi_rect.size.y + SECTION_GAP;
    let table_h = (footer_rect.origin.y - SECTION_GAP - table_y).max(96.0);
    let table_rect = Rect::new(OUTER_PAD, table_y, content_w, table_h);
    push_panel(
        &mut cmds,
        table_rect,
        [8.0; 4],
        tokens.surface.card,
        to_draw2d(tokens.border.subtle),
        1.0,
    );

    let th_rect = Rect::new(
        table_rect.origin.x + 8.0,
        table_rect.origin.y + 6.0,
        (table_rect.size.x - 16.0).max(320.0),
        TABLE_HEADER_HEIGHT,
    );
    let cols = ColumnLayout::from_row_rect(th_rect);
    push_table_header(&mut cmds, th_rect, &cols, tokens);

    let rows_top = th_rect.origin.y + th_rect.size.y + 4.0;
    let rows_avail_h = (table_rect.origin.y + table_rect.size.y - rows_top - 6.0).max(0.0);
    let row_count = vm.speakers.len().min(MAX_VISIBLE_SPEAKER_ROWS);

    let rendered_speaker_rows = if row_count == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                table_rect.origin.x + 16.0,
                rows_top + 14.0,
                (table_rect.size.x - 32.0).max(160.0),
                18.0,
            ),
            COPY_EMPTY_SPEAKERS,
            11.5,
            to_draw2d(tokens.text.disabled),
        ));
        0
    } else {
        let total_gap = ROW_GAP * ((row_count.saturating_sub(1)) as f32);
        let computed_h =
            ((rows_avail_h - total_gap) / (row_count as f32)).clamp(MIN_ROW_HEIGHT, MAX_ROW_HEIGHT);

        let mut rendered = 0usize;
        for (idx, speaker) in vm.speakers.iter().take(row_count).enumerate() {
            let row_y = rows_top + (idx as f32) * (computed_h + ROW_GAP);
            if row_y + computed_h > table_rect.origin.y + table_rect.size.y - 2.0 {
                break;
            }
            let row_rect = Rect::new(th_rect.origin.x, row_y, th_rect.size.x, computed_h);
            let row_fill = if idx % 2 == 0 {
                tokens.surface.panel
            } else {
                tokens.surface.overlay
            };
            push_panel(
                &mut cmds,
                row_rect,
                [4.0; 4],
                row_fill,
                to_draw2d(tokens.border.subtle),
                0.75,
            );

            let text_y = row_y + ((computed_h - 14.0) * 0.5).max(2.0);
            let label = speaker.channel_label.trim();
            let display_label = if label.is_empty() {
                COPY_CHANNEL_FALLBACK
            } else {
                label
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(cols.ch_x, text_y, cols.ch_w, 14.0),
                display_label,
                10.5,
                to_draw2d(if speaker.muted {
                    tokens.text.disabled
                } else {
                    tokens.text.primary
                }),
            ));

            let bar_h = (computed_h - 10.0).clamp(8.0, 14.0);
            let bar_y = row_y + (computed_h - bar_h) * 0.5;
            let val_w = 56.0;

            let trim_bar_w = (cols.trim_w - val_w - 6.0).max(28.0);
            let trim_track = Rect::new(cols.trim_x, bar_y, trim_bar_w, bar_h);
            push_panel(
                &mut cmds,
                trim_track,
                [3.0; 4],
                tokens.acoustic_meter.track_bg,
                transparent(),
                0.0,
            );
            let trim_ratio = normalized_ratio(speaker.trim_gain_db, TRIM_MIN_DB, TRIM_MAX_DB);
            push_bar_fill(
                &mut cmds,
                trim_track,
                trim_ratio,
                tokens.accent.primary,
                [3.0; 4],
            );
            cmds.push(Draw2dCommand::text(
                Rect::new(cols.trim_x + trim_bar_w + 6.0, text_y, val_w, 14.0),
                format_signed_db(speaker.trim_gain_db),
                9.5,
                to_draw2d(tokens.text.secondary),
            ));

            let delay_bar_w = (cols.delay_w - val_w - 6.0).max(28.0);
            let delay_track = Rect::new(cols.delay_x, bar_y, delay_bar_w, bar_h);
            push_panel(
                &mut cmds,
                delay_track,
                [3.0; 4],
                tokens.acoustic_meter.track_bg,
                transparent(),
                0.0,
            );
            let delay_ratio = normalized_ratio(speaker.delay_ms.max(0.0), 0.0, DELAY_MAX_MS);
            push_bar_fill(
                &mut cmds,
                delay_track,
                delay_ratio,
                tokens.status.collab_diff,
                [3.0; 4],
            );
            cmds.push(Draw2dCommand::text(
                Rect::new(cols.delay_x + delay_bar_w + 6.0, text_y, val_w, 14.0),
                format_delay_ms(speaker.delay_ms),
                9.5,
                to_draw2d(tokens.text.secondary),
            ));

            let (pol_bg, pol_stroke, pol_fg, pol_text) = if speaker.invert_polarity {
                (
                    tokens.status.warning_soft,
                    tokens.status.warning,
                    tokens.status.warning,
                    COPY_POLARITY_INVERTED,
                )
            } else {
                (
                    tokens.surface.card,
                    tokens.border.control_border,
                    tokens.text.secondary,
                    COPY_POLARITY_NORMAL,
                )
            };
            let badge_h = (computed_h - 6.0).clamp(14.0, 20.0);
            let badge_y = row_y + (computed_h - badge_h) * 0.5;
            push_panel(
                &mut cmds,
                Rect::new(cols.pol_x, badge_y, cols.pol_w, badge_h),
                [4.0; 4],
                pol_bg,
                to_draw2d(pol_stroke),
                0.75,
            );
            cmds.push(Draw2dCommand::text(
                Rect::new(cols.pol_x + 8.0, text_y, cols.pol_w - 16.0, 14.0),
                pol_text,
                9.5,
                to_draw2d(pol_fg),
            ));

            let (mute_bg, mute_stroke, mute_fg, mute_text) = if speaker.muted {
                (
                    tokens.status.error_soft,
                    tokens.status.error,
                    tokens.status.error,
                    COPY_STATE_MUTED,
                )
            } else {
                (
                    tokens.status.success_soft,
                    tokens.status.success,
                    tokens.status.success,
                    COPY_STATE_ACTIVE,
                )
            };
            push_panel(
                &mut cmds,
                Rect::new(cols.mute_x, badge_y, cols.mute_w, badge_h),
                [4.0; 4],
                mute_bg,
                to_draw2d(mute_stroke),
                0.75,
            );
            cmds.push(Draw2dCommand::text(
                Rect::new(cols.mute_x + 8.0, text_y, cols.mute_w - 16.0, 14.0),
                mute_text,
                9.5,
                to_draw2d(mute_fg),
            ));

            let peak_bar_w = (cols.peak_w - val_w - 6.0).max(28.0);
            let peak_track = Rect::new(cols.peak_x, bar_y, peak_bar_w, bar_h);
            push_panel(
                &mut cmds,
                peak_track,
                [3.0; 4],
                tokens.acoustic_meter.track_bg,
                transparent(),
                0.0,
            );
            let peak_ratio = normalized_ratio(speaker.peak_dbfs, PEAK_MIN_DBFS, PEAK_MAX_DBFS);
            let peak_color = if speaker.muted {
                tokens.acoustic_meter.segment_off
            } else {
                match peak_level_compliance(speaker.peak_dbfs) {
                    ComplianceLevel::Pass => tokens.acoustic_meter.green,
                    ComplianceLevel::Warning => tokens.acoustic_meter.yellow,
                    ComplianceLevel::Fail => tokens.acoustic_meter.red,
                }
            };
            push_bar_fill(&mut cmds, peak_track, peak_ratio, peak_color, [3.0; 4]);
            cmds.push(Draw2dCommand::text(
                Rect::new(cols.peak_x + peak_bar_w + 6.0, text_y, val_w, 14.0),
                format_db(speaker.peak_dbfs),
                9.5,
                to_draw2d(if speaker.muted {
                    tokens.text.disabled
                } else {
                    tokens.text.primary
                }),
            ));

            rendered += 1;
        }
        rendered
    };

    push_footer(
        &mut cmds,
        footer_rect,
        rendered_speaker_rows,
        vm.speakers.len(),
        tokens,
    );

    cmds.truncate(MAX_SPEAKER_HUD_PRIMITIVES);
    let stats = SpeakerHudRenderStats {
        primitive_count: cmds.len(),
        rendered_speaker_rows,
        theme_id: vm.theme_id,
    };
    (cmds, stats)
}
