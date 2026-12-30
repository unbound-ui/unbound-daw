use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::transient_shaper_rack_ui::copy::{
    COPY_AB_COMPARE_TITLE, COPY_AB_SLOT_A, COPY_AB_SLOT_B, COPY_BTN_APPLY_SUGGESTION,
    COPY_BTN_COPY_A_TO_B, COPY_BTN_COPY_B_TO_A, COPY_BTN_GLOBAL_ACTIVE, COPY_BTN_GLOBAL_BYPASS,
    COPY_BTN_SHAPER_OFF, COPY_BTN_SHAPER_ON, COPY_BTN_UNDO_SUGGESTION, COPY_LISTEN_SECTION_TITLE,
    COPY_PANEL_TITLE, COPY_SIDECHAIN_FILTER_TITLE, COPY_SUGGESTIONS_EMPTY, COPY_SUGGESTIONS_TITLE,
    format_applied_summary, format_auto_gain_badge, format_clarity_badge, format_confidence_badge,
    format_sidechain_hpf, format_sidechain_lpf, listen_mode_label,
};
use crate::views::transient_shaper_rack_ui::state::{
    CONTROL_BAR_MAX_PRIMITIVES, LISTEN_MODE_COUNT, MAX_SUGGESTION_CARDS, TransientShaperRackUiState,
};
use crate::views::transient_shaper_rack_ui::theme_bridge::TransientShaperRackColors;

fn push_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    active_fill: Rgba8,
    active_text: Rgba8,
    colors: &TransientShaperRackColors,
) {
    let (fill, stroke, text_color) = if active {
        (active_fill, active_fill, active_text)
    } else {
        (colors.card_bg, colors.control_border, colors.text_primary)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: TransientShaperRackColors::draw2d(fill),
        stroke: TransientShaperRackColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + ((rect.size.y - 14.0) * 0.5).max(2.0),
            (rect.size.x - 12.0).max(16.0),
            14.0,
        ),
        label,
        10.0,
        TransientShaperRackColors::draw2d(text_color),
    ));
}

fn freq_to_log_norm(freq_hz: f32) -> f32 {
    let clamped = if freq_hz.is_finite() {
        freq_hz.clamp(20.0, 20_000.0)
    } else {
        1_000.0
    };
    let min_ln = 20.0f32.ln();
    let max_ln = 20_000.0f32.ln();
    ((clamped.ln() - min_ln) / (max_ln - min_ln)).clamp(0.0, 1.0)
}

pub fn push_ab_master_bar_commands(
    state: &TransientShaperRackUiState,
    rect: Rect,
    colors: &TransientShaperRackColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let pad = 10.0;
    let inner_x = rect.origin.x + pad;
    let inner_w = (rect.size.x - pad * 2.0).max(180.0);
    let btn_h = (rect.size.y - 16.0).clamp(24.0, 32.0);
    let btn_y = rect.origin.y + (rect.size.y - btn_h) * 0.5;
    let gap = 6.0;

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: TransientShaperRackColors::draw2d(colors.panel_bg),
        stroke: TransientShaperRackColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_w = (inner_w * 0.16).clamp(96.0, 172.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, btn_y + 4.0, title_w, 18.0),
        COPY_PANEL_TITLE,
        13.0,
        TransientShaperRackColors::draw2d(colors.text_primary),
    ));

    let clarity_w = (inner_w * 0.10).clamp(64.0, 108.0);
    let clarity_x = inner_x + title_w + gap;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(clarity_x, btn_y, clarity_w, btn_h),
        radii: [5.0; 4],
        fill: TransientShaperRackColors::draw2d(colors.lcd_bg),
        stroke: TransientShaperRackColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            clarity_x + 6.0,
            btn_y + 6.0,
            (clarity_w - 12.0).max(20.0),
            14.0,
        ),
        format_clarity_badge(state.clarity_score_percent),
        10.0,
        TransientShaperRackColors::draw2d(colors.lcd_digits),
    ));

    let controls_x = clarity_x + clarity_w + gap * 2.0;
    let controls_w = (inner_x + inner_w - controls_x).max(160.0);
    let label_w = (controls_w * 0.09).clamp(44.0, 68.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(controls_x, btn_y + 6.0, label_w, 14.0),
        COPY_AB_COMPARE_TITLE,
        10.0,
        TransientShaperRackColors::draw2d(colors.text_secondary),
    ));

    let slot_area_x = controls_x + label_w + gap;
    let slot_area_w = (controls_w - label_w - gap).max(120.0);
    let weights = [0.12f32, 0.12, 0.13, 0.27, 0.18, 0.18];
    let total_gaps = gap * (weights.len().saturating_sub(1) as f32);
    let usable_w = (slot_area_w - total_gaps).max(90.0);

    let mut cursor_x = slot_area_x;
    let w_a = usable_w * weights[0];
    push_pill(
        cmds,
        Rect::new(cursor_x, btn_y, w_a, btn_h),
        COPY_AB_SLOT_A,
        !state.active_slot_b,
        colors.accent_primary,
        colors.text_on_accent,
        colors,
    );
    cursor_x += w_a + gap;

    let w_b = usable_w * weights[1];
    push_pill(
        cmds,
        Rect::new(cursor_x, btn_y, w_b, btn_h),
        COPY_AB_SLOT_B,
        state.active_slot_b,
        colors.accent_primary,
        colors.text_on_accent,
        colors,
    );
    cursor_x += w_b + gap;

    let w_copy = usable_w * weights[2];
    push_pill(
        cmds,
        Rect::new(cursor_x, btn_y, w_copy, btn_h),
        if state.active_slot_b {
            COPY_BTN_COPY_B_TO_A
        } else {
            COPY_BTN_COPY_A_TO_B
        },
        false,
        colors.selection_fill,
        colors.text_primary,
        colors,
    );
    cursor_x += w_copy + gap;

    let w_agm = usable_w * weights[3];
    let agm_label = format_auto_gain_badge(state.live_auto_gain_comp_db);
    push_pill(
        cmds,
        Rect::new(cursor_x, btn_y, w_agm, btn_h),
        agm_label.as_str(),
        state.auto_gain_match,
        colors.status_success,
        colors.canvas_bg,
        colors,
    );
    cursor_x += w_agm + gap;

    let w_shaper = usable_w * weights[4];
    push_pill(
        cmds,
        Rect::new(cursor_x, btn_y, w_shaper, btn_h),
        if state.shaper_enabled {
            COPY_BTN_SHAPER_ON
        } else {
            COPY_BTN_SHAPER_OFF
        },
        state.shaper_enabled,
        colors.accent_primary,
        colors.text_on_accent,
        colors,
    );
    cursor_x += w_shaper + gap;

    let w_bypass = (inner_x + inner_w - cursor_x).max(40.0);
    push_pill(
        cmds,
        Rect::new(cursor_x, btn_y, w_bypass, btn_h),
        if state.bypass {
            COPY_BTN_GLOBAL_BYPASS
        } else {
            COPY_BTN_GLOBAL_ACTIVE
        },
        state.bypass,
        colors.status_error,
        colors.text_on_accent,
        colors,
    );

    cmds.len().saturating_sub(start_len)
}

pub fn push_sidechain_listen_bar_commands(
    state: &TransientShaperRackUiState,
    rect: Rect,
    colors: &TransientShaperRackColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let pad = 10.0;
    let inner_x = rect.origin.x + pad;
    let inner_w = (rect.size.x - pad * 2.0).max(180.0);
    let gap = 8.0;

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: TransientShaperRackColors::draw2d(colors.panel_bg),
        stroke: TransientShaperRackColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let listen_w = (inner_w * 0.60).max(140.0);
    let filter_x = inner_x + listen_w + gap;
    let filter_w = (inner_w - listen_w - gap).max(100.0);

    let header_y = rect.origin.y + 6.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, header_y, listen_w, 14.0),
        COPY_LISTEN_SECTION_TITLE,
        10.0,
        TransientShaperRackColors::draw2d(colors.text_secondary),
    ));

    let btn_y = header_y + 17.0;
    let btn_h = (rect.origin.y + rect.size.y - 6.0 - btn_y).clamp(20.0, 28.0);
    let pill_gap = 5.0;
    let pill_w = ((listen_w - pill_gap * (LISTEN_MODE_COUNT.saturating_sub(1) as f32))
        / LISTEN_MODE_COUNT as f32)
        .max(24.0);
    let active_mode = state
        .listen_mode_index
        .min(LISTEN_MODE_COUNT.saturating_sub(1));

    for mode_idx in 0..LISTEN_MODE_COUNT {
        let px = inner_x + mode_idx as f32 * (pill_w + pill_gap);
        let active_fill = if mode_idx == 0 {
            colors.accent_primary
        } else {
            colors.status_warning
        };
        let active_text = if mode_idx == 0 {
            colors.text_on_accent
        } else {
            colors.canvas_bg
        };
        push_pill(
            cmds,
            Rect::new(px, btn_y, pill_w, btn_h),
            listen_mode_label(mode_idx),
            active_mode == mode_idx,
            active_fill,
            active_text,
            colors,
        );
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(filter_x, header_y, (filter_w * 0.42).max(52.0), 14.0),
        COPY_SIDECHAIN_FILTER_TITLE,
        10.0,
        TransientShaperRackColors::draw2d(colors.text_secondary),
    ));

    let hpf_label = format_sidechain_hpf(state.sidechain_hpf_hz);
    let lpf_label = format_sidechain_lpf(state.sidechain_lpf_hz);
    let half_label_w = ((filter_w * 0.56) * 0.5).max(36.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            filter_x + filter_w - half_label_w * 2.0,
            header_y,
            half_label_w,
            14.0,
        ),
        hpf_label,
        9.5,
        TransientShaperRackColors::draw2d(colors.lcd_digits),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            filter_x + filter_w - half_label_w,
            header_y,
            half_label_w,
            14.0,
        ),
        lpf_label,
        9.5,
        TransientShaperRackColors::draw2d(colors.lcd_digits),
    ));

    let bar_y = btn_y + (btn_h - 10.0) * 0.5;
    let bar_rect = Rect::new(filter_x, bar_y, filter_w, 10.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
        radii: [4.0; 4],
        fill: TransientShaperRackColors::draw2d(colors.meter_track),
        stroke: TransientShaperRackColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let hpf_norm = freq_to_log_norm(state.sidechain_hpf_hz);
    let lpf_norm = freq_to_log_norm(state.sidechain_lpf_hz)
        .max(hpf_norm + 0.05)
        .min(1.0);
    let band_x = bar_rect.origin.x + hpf_norm * bar_rect.size.x;
    let band_w = ((lpf_norm - hpf_norm) * bar_rect.size.x).max(6.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(band_x, bar_rect.origin.y + 2.0, band_w, 6.0),
        radii: [3.0; 4],
        fill: TransientShaperRackColors::draw2d(colors.accent_primary),
        stroke: TransientShaperRackColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.len().saturating_sub(start_len)
}

pub fn push_smart_suggestions_panel_commands(
    state: &TransientShaperRackUiState,
    rect: Rect,
    colors: &TransientShaperRackColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let pad = 10.0;
    let inner_x = rect.origin.x + pad;
    let inner_w = (rect.size.x - pad * 2.0).max(180.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: TransientShaperRackColors::draw2d(colors.panel_bg),
        stroke: TransientShaperRackColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_y = rect.origin.y + 8.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, header_y, (inner_w * 0.50).max(110.0), 16.0),
        COPY_SUGGESTIONS_TITLE,
        11.5,
        TransientShaperRackColors::draw2d(colors.text_primary),
    ));

    let shown_count = state.suggestions.len().min(MAX_SUGGESTION_CARDS);
    let applied_count = state
        .suggestions
        .iter()
        .take(MAX_SUGGESTION_CARDS)
        .filter(|s| s.applied)
        .count();
    let badge_w = 96.0f32.min(inner_w * 0.30);
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x + inner_w - badge_w, header_y + 1.0, badge_w, 14.0),
        format_applied_summary(applied_count, shown_count),
        10.0,
        TransientShaperRackColors::draw2d(colors.text_secondary),
    ));

    let list_top = header_y + 22.0;
    let list_h = (rect.origin.y + rect.size.y - pad - list_top).max(40.0);

    if shown_count == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x, list_top + 8.0, inner_w, 16.0),
            COPY_SUGGESTIONS_EMPTY,
            10.5,
            TransientShaperRackColors::draw2d(colors.text_secondary),
        ));
        return cmds.len().saturating_sub(start_len);
    }

    let row_gap = 6.0;
    let row_h = ((list_h - row_gap * (MAX_SUGGESTION_CARDS.saturating_sub(1) as f32))
        / MAX_SUGGESTION_CARDS as f32)
        .max(26.0);

    for (idx, card) in state
        .suggestions
        .iter()
        .take(MAX_SUGGESTION_CARDS)
        .enumerate()
    {
        let ry = list_top + idx as f32 * (row_h + row_gap);
        let row_rect = Rect::new(inner_x, ry, inner_w, row_h);
        let row_border = if card.applied {
            colors.status_success
        } else {
            colors.border_subtle
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [6.0; 4],
            fill: TransientShaperRackColors::draw2d(colors.card_bg),
            stroke: TransientShaperRackColors::draw2d(row_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let conf_w = (inner_w * 0.11).clamp(66.0, 92.0);
        let action_w = (inner_w * 0.15).clamp(84.0, 126.0);
        let text_x = row_rect.origin.x + 8.0 + conf_w + 8.0;
        let text_w = (inner_w - conf_w - action_w - 32.0).max(60.0);

        let badge_h = (row_h - 12.0).clamp(18.0, 24.0);
        let badge_y = row_rect.origin.y + (row_h - badge_h) * 0.5;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(row_rect.origin.x + 8.0, badge_y, conf_w, badge_h),
            radii: [4.0; 4],
            fill: TransientShaperRackColors::draw2d(colors.lcd_bg),
            stroke: TransientShaperRackColors::draw2d(colors.lcd_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + 12.0,
                badge_y + 4.0,
                (conf_w - 8.0).max(20.0),
                14.0,
            ),
            format_confidence_badge(card.confidence_percent),
            9.5,
            TransientShaperRackColors::draw2d(colors.lcd_digits),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(text_x, row_rect.origin.y + 5.0, text_w, 15.0),
            card.title_zh.as_str(),
            10.5,
            TransientShaperRackColors::draw2d(colors.text_primary),
        ));
        if row_h >= 34.0 {
            cmds.push(Draw2dCommand::text(
                Rect::new(text_x, row_rect.origin.y + 21.0, text_w, 14.0),
                card.summary_zh.as_str(),
                9.5,
                TransientShaperRackColors::draw2d(colors.text_secondary),
            ));
        }

        let action_x = row_rect.origin.x + row_rect.size.x - action_w - 8.0;
        let action_h = (row_h - 10.0).clamp(20.0, 26.0);
        let action_y = row_rect.origin.y + (row_h - action_h) * 0.5;
        push_pill(
            cmds,
            Rect::new(action_x, action_y, action_w, action_h),
            if card.applied {
                COPY_BTN_UNDO_SUGGESTION
            } else {
                COPY_BTN_APPLY_SUGGESTION
            },
            card.applied,
            colors.status_success,
            colors.canvas_bg,
            colors,
        );
    }

    cmds.len().saturating_sub(start_len)
}

pub fn push_sidechain_and_ab_bar_commands(
    state: &TransientShaperRackUiState,
    top_bar_rect: Rect,
    listen_bar_rect: Rect,
    suggestions_rect: Rect,
    colors: &TransientShaperRackColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let top_count = push_ab_master_bar_commands(state, top_bar_rect, colors, cmds);
    let listen_count = push_sidechain_listen_bar_commands(state, listen_bar_rect, colors, cmds);
    let sugg_count = push_smart_suggestions_panel_commands(state, suggestions_rect, colors, cmds);
    let total = top_count + listen_count + sugg_count;
    debug_assert!(total <= CONTROL_BAR_MAX_PRIMITIVES);
    total
}
