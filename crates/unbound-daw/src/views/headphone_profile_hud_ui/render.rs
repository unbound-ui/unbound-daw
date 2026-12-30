use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::headphone_profile_hud_ui::copy::{
    COPY_ACTION_RESET, COPY_BAND_DISABLED, COPY_BAND_ENABLED, COPY_BANDS_SECTION, COPY_COL_BAND,
    COPY_COL_FREQ, COPY_COL_GAIN, COPY_COL_KIND, COPY_COL_Q, COPY_COL_STATE, COPY_CURVE_SECTION,
    COPY_EMPTY_BANDS, COPY_HEADROOM_LABEL, COPY_LEGEND_COMP, COPY_LEGEND_TARGET,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_PREAMP_LABEL, COPY_PROFILE_LABEL,
    COPY_TARGET_LABEL, ab_slot_label, bypass_status_label, filter_kind_label, format_band_count,
    format_freq_hz, format_gain_db, format_headroom_db, format_preamp_db, format_q_factor,
    headroom_status_label, target_curve_label,
};
use crate::views::headphone_profile_hud_ui::layout::HeadphoneHudLayout;
use crate::views::headphone_profile_hud_ui::state::{
    HeadphoneProfileHudState, HeadroomSeverity, MAX_HEADPHONE_EQ_BANDS, MIN_CURVE_DB,
};
use crate::views::headphone_profile_hud_ui::theme_bridge::HeadphoneHudColors;
use crate::views::studio_theme::palette::Rgba8;

fn headroom_color(severity: HeadroomSeverity, colors: &HeadphoneHudColors) -> Rgba8 {
    match severity {
        HeadroomSeverity::Safe => colors.status_success,
        HeadroomSeverity::Warning => colors.status_warning,
        HeadroomSeverity::Critical => colors.status_error,
    }
}

pub fn push_header_commands(
    state: &HeadphoneProfileHudState,
    rect: Rect,
    colors: &HeadphoneHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let badge_color = if state.bypass {
        colors.status_warning
    } else {
        colors.status_success
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: HeadphoneHudColors::draw2d(colors.panel_bg),
        stroke: HeadphoneHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 260.0, 20.0),
        COPY_PANEL_TITLE,
        14.0,
        HeadphoneHudColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 30.0,
            (rect.size.x - 290.0).max(120.0),
            16.0,
        ),
        COPY_PANEL_SUBTITLE,
        10.0,
        HeadphoneHudColors::draw2d(colors.text_secondary),
    ));

    let profile_text = format!("{COPY_PROFILE_LABEL}：{}", state.active_profile_name());
    let profile_w = 185.0_f32.min((rect.size.x * 0.34).max(110.0));
    let badge_w = 112.0;
    let badge_x = rect.origin.x + rect.size.x - badge_w - 10.0;
    let profile_x = (badge_x - profile_w - 8.0).max(rect.origin.x + 220.0);

    if profile_x + 60.0 < badge_x {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                profile_x,
                rect.origin.y + 13.0,
                badge_x - profile_x - 8.0,
                28.0,
            ),
            radii: [6.0; 4],
            fill: HeadphoneHudColors::draw2d(colors.card_bg),
            stroke: HeadphoneHudColors::draw2d(colors.border_strong),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                profile_x + 8.0,
                rect.origin.y + 19.0,
                badge_x - profile_x - 22.0,
                16.0,
            ),
            &profile_text,
            10.0,
            HeadphoneHudColors::draw2d(colors.text_primary),
        ));
    }

    let badge_rect = Rect::new(badge_x, rect.origin.y + 13.0, badge_w, 28.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: HeadphoneHudColors::draw2d(colors.card_bg),
        stroke: HeadphoneHudColors::draw2d(badge_color),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(badge_x + 10.0, rect.origin.y + 19.0, badge_w - 20.0, 16.0),
        bypass_status_label(state.bypass),
        10.5,
        HeadphoneHudColors::draw2d(badge_color),
    ));

    cmds.len().saturating_sub(start_len)
}

pub fn push_curve_commands(
    state: &HeadphoneProfileHudState,
    layout: &HeadphoneHudLayout,
    colors: &HeadphoneHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let card = layout.curve_rect;
    let plot = layout.plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: HeadphoneHudColors::draw2d(colors.panel_bg),
        stroke: HeadphoneHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 12.0, card.origin.y + 7.0, 220.0, 16.0),
        COPY_CURVE_SECTION,
        11.0,
        HeadphoneHudColors::draw2d(colors.text_primary),
    ));

    let legend_x = (card.origin.x + card.size.x - 190.0).max(card.origin.x + 210.0);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(legend_x + 4.0, card.origin.y + 14.0),
        radius: 3.5,
        fill: HeadphoneHudColors::draw2d(colors.accent_primary),
        stroke: HeadphoneHudColors::draw2d(colors.panel_bg),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x + 12.0, card.origin.y + 7.0, 74.0, 14.0),
        COPY_LEGEND_COMP,
        9.5,
        HeadphoneHudColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(legend_x + 92.0, card.origin.y + 14.0),
        radius: 3.5,
        fill: HeadphoneHudColors::draw2d(colors.meter_yellow),
        stroke: HeadphoneHudColors::draw2d(colors.panel_bg),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x + 100.0, card.origin.y + 7.0, 76.0, 14.0),
        COPY_LEGEND_TARGET,
        9.5,
        HeadphoneHudColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [4.0; 4],
        fill: HeadphoneHudColors::draw2d(colors.card_bg),
        stroke: HeadphoneHudColors::draw2d(colors.divider),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    for db in [-12.0_f32, -6.0, 0.0, 6.0, 12.0] {
        let y = layout.db_to_y(db);
        let is_zero = db.abs() < 0.01;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x, y),
            end: Vec2::new(plot.origin.x + plot.size.x, y),
            color: HeadphoneHudColors::draw2d(if is_zero {
                colors.border_strong
            } else {
                colors.divider
            }),
            width: if is_zero { 1.2 } else { 0.7 },
            opacity: if is_zero { 0.9 } else { 0.55 },
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(card.origin.x + 6.0, y - 6.0, 34.0, 12.0),
            &format!("{db:+.0}"),
            8.5,
            HeadphoneHudColors::draw2d(colors.text_secondary),
        ));
    }

    for (freq, label) in [
        (50.0_f32, "50"),
        (200.0, "200"),
        (1_000.0, "1千"),
        (5_000.0, "5千"),
        (16_000.0, "16千"),
    ] {
        let x = layout.freq_to_x(freq);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y),
            end: Vec2::new(x, plot.origin.y + plot.size.y),
            color: HeadphoneHudColors::draw2d(colors.divider),
            width: 0.7,
            opacity: 0.45,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x - 16.0, plot.origin.y + plot.size.y + 4.0, 32.0, 12.0),
            label,
            8.5,
            HeadphoneHudColors::draw2d(colors.text_secondary),
        ));
    }

    let target_pts: Vec<Vec2> = state
        .sample_target_curve()
        .into_iter()
        .map(|(f, db)| Vec2::new(layout.freq_to_x(f), layout.db_to_y(db)))
        .collect();
    cmds.push(Draw2dCommand::Polyline {
        points: target_pts,
        color: HeadphoneHudColors::draw2d(colors.meter_yellow),
        width: 1.5,
        closed: false,
        opacity: 0.75,
    });

    let comp_pts: Vec<Vec2> = state
        .sample_response_curve()
        .into_iter()
        .map(|(f, db)| Vec2::new(layout.freq_to_x(f), layout.db_to_y(db)))
        .collect();
    cmds.push(Draw2dCommand::Polyline {
        points: comp_pts,
        color: HeadphoneHudColors::draw2d(if state.bypass {
            colors.text_disabled
        } else {
            colors.accent_primary
        }),
        width: 2.2,
        closed: false,
        opacity: if state.bypass { 0.5 } else { 1.0 },
    });

    for (idx, band) in state.bands.iter().take(MAX_HEADPHONE_EQ_BANDS).enumerate() {
        let x = layout.freq_to_x(band.freq_hz);
        let y = layout.db_to_y(if state.bypass {
            0.0
        } else {
            band.gain_db.max(MIN_CURVE_DB)
        });
        let is_selected = idx == state.selected_band;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x, y),
            radius: if is_selected { 4.2 } else { 2.8 },
            fill: HeadphoneHudColors::draw2d(if !band.enabled || state.bypass {
                colors.meter_off
            } else if is_selected {
                colors.status_warning
            } else {
                colors.accent_primary
            }),
            stroke: HeadphoneHudColors::draw2d(colors.card_bg),
            stroke_width: 0.8,
            opacity: 1.0,
        });
    }

    cmds.len().saturating_sub(start_len)
}

pub fn push_meter_commands(
    state: &HeadphoneProfileHudState,
    rect: Rect,
    colors: &HeadphoneHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let gap = 8.0;
    let card_w = ((rect.size.x - gap * 2.0) / 3.0).max(80.0);

    let target_card = Rect::new(rect.origin.x, rect.origin.y, card_w, rect.size.y);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: target_card,
        radii: [6.0; 4],
        fill: HeadphoneHudColors::draw2d(colors.panel_bg),
        stroke: HeadphoneHudColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            target_card.origin.x + 10.0,
            target_card.origin.y + 8.0,
            card_w - 20.0,
            14.0,
        ),
        COPY_TARGET_LABEL,
        9.5,
        HeadphoneHudColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            target_card.origin.x + 10.0,
            target_card.origin.y + 28.0,
            card_w - 20.0,
            18.0,
        ),
        target_curve_label(state.target_curve),
        12.0,
        HeadphoneHudColors::draw2d(colors.text_primary),
    ));

    let preamp_card = Rect::new(
        target_card.origin.x + card_w + gap,
        rect.origin.y,
        card_w,
        rect.size.y,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: preamp_card,
        radii: [6.0; 4],
        fill: HeadphoneHudColors::draw2d(colors.panel_bg),
        stroke: HeadphoneHudColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            preamp_card.origin.x + 10.0,
            preamp_card.origin.y + 8.0,
            card_w - 20.0,
            14.0,
        ),
        COPY_PREAMP_LABEL,
        9.5,
        HeadphoneHudColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            preamp_card.origin.x + 10.0,
            preamp_card.origin.y + 26.0,
            88.0,
            16.0,
        ),
        &format_preamp_db(state.preamp_db),
        11.5,
        HeadphoneHudColors::draw2d(colors.text_primary),
    ));
    let bar_w = (card_w - 110.0).max(24.0);
    let bar_rect = Rect::new(
        preamp_card.origin.x + 98.0,
        preamp_card.origin.y + 30.0,
        bar_w,
        8.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
        radii: [4.0; 4],
        fill: HeadphoneHudColors::draw2d(colors.meter_track),
        stroke: HeadphoneHudColors::draw2d(colors.divider),
        stroke_width: 0.6,
        opacity: 1.0,
    });
    let preamp_ratio = (state.preamp_db.abs() / 24.0).clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            bar_rect.origin.x,
            bar_rect.origin.y,
            (bar_rect.size.x * preamp_ratio).max(2.0),
            bar_rect.size.y,
        ),
        radii: [4.0; 4],
        fill: HeadphoneHudColors::draw2d(colors.accent_primary),
        stroke: HeadphoneHudColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let severity = state.headroom_severity();
    let hr_color = headroom_color(severity, colors);
    let hr_card = Rect::new(
        preamp_card.origin.x + card_w + gap,
        rect.origin.y,
        card_w,
        rect.size.y,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hr_card,
        radii: [6.0; 4],
        fill: HeadphoneHudColors::draw2d(colors.panel_bg),
        stroke: HeadphoneHudColors::draw2d(hr_color),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            hr_card.origin.x + 10.0,
            hr_card.origin.y + 8.0,
            card_w - 20.0,
            14.0,
        ),
        COPY_HEADROOM_LABEL,
        9.5,
        HeadphoneHudColors::draw2d(colors.text_secondary),
    ));
    let hr_text = format!(
        "{} · {}",
        format_headroom_db(state.headroom_db),
        headroom_status_label(severity)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            hr_card.origin.x + 10.0,
            hr_card.origin.y + 28.0,
            card_w - 20.0,
            18.0,
        ),
        &hr_text,
        11.0,
        HeadphoneHudColors::draw2d(hr_color),
    ));

    cmds.len().saturating_sub(start_len)
}

pub fn push_band_table_commands(
    state: &HeadphoneProfileHudState,
    layout: &HeadphoneHudLayout,
    colors: &HeadphoneHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let rect = layout.band_table_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: HeadphoneHudColors::draw2d(colors.panel_bg),
        stroke: HeadphoneHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_y = rect.origin.y + 8.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, header_y, 160.0, 15.0),
        COPY_BANDS_SECTION,
        11.0,
        HeadphoneHudColors::draw2d(colors.text_primary),
    ));

    let col_x = [
        rect.origin.x + 14.0,
        rect.origin.x + rect.size.x * 0.14,
        rect.origin.x + rect.size.x * 0.31,
        rect.origin.x + rect.size.x * 0.50,
        rect.origin.x + rect.size.x * 0.72,
        rect.origin.x + rect.size.x * 0.86,
    ];
    let header_cols = [
        COPY_COL_BAND,
        COPY_COL_KIND,
        COPY_COL_FREQ,
        COPY_COL_GAIN,
        COPY_COL_Q,
        COPY_COL_STATE,
    ];
    let table_head_y = rect.origin.y + 8.0;
    if rect.size.x >= 560.0 {
        for (i, label) in header_cols.iter().enumerate() {
            if i == 0 {
                continue;
            }
            cmds.push(Draw2dCommand::text(
                Rect::new(col_x[i], table_head_y, 70.0, 14.0),
                label,
                9.5,
                HeadphoneHudColors::draw2d(colors.text_secondary),
            ));
        }
    }

    if state.bands.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 16.0,
                rect.origin.y + 44.0,
                rect.size.x - 32.0,
                20.0,
            ),
            COPY_EMPTY_BANDS,
            11.5,
            HeadphoneHudColors::draw2d(colors.text_disabled),
        ));
        return cmds.len().saturating_sub(start_len);
    }

    let count = state.bands.len().min(MAX_HEADPHONE_EQ_BANDS);
    for (idx, band) in state.bands.iter().take(count).enumerate() {
        let row = layout.band_row_rect(idx, count);
        let is_selected = idx == state.selected_band;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row,
            radii: [4.0; 4],
            fill: HeadphoneHudColors::draw2d(if is_selected {
                colors.accent_soft
            } else {
                colors.card_bg
            }),
            stroke: HeadphoneHudColors::draw2d(if is_selected {
                colors.accent_primary
            } else {
                colors.divider
            }),
            stroke_width: if is_selected { 1.0 } else { 0.5 },
            opacity: if band.enabled { 1.0 } else { 0.6 },
        });
        let text_color = if band.enabled {
            colors.text_primary
        } else {
            colors.text_disabled
        };
        let text_y = row.origin.y + (row.size.y - 13.0) * 0.5;
        cmds.push(Draw2dCommand::text(
            Rect::new(col_x[0], text_y, 44.0, 13.0),
            &format!("#{}", band.band_index),
            9.5,
            HeadphoneHudColors::draw2d(text_color),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(col_x[1], text_y, 68.0, 13.0),
            filter_kind_label(band.kind),
            9.5,
            HeadphoneHudColors::draw2d(text_color),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(col_x[2], text_y, 82.0, 13.0),
            &format_freq_hz(band.freq_hz),
            9.5,
            HeadphoneHudColors::draw2d(text_color),
        ));

        let gain_text = format_gain_db(band.gain_db);
        let gain_color = if !band.enabled {
            colors.text_disabled
        } else if band.gain_db > 0.05 {
            colors.meter_yellow
        } else if band.gain_db < -0.05 {
            colors.meter_green
        } else {
            colors.text_secondary
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(col_x[3], text_y, 76.0, 13.0),
            &gain_text,
            9.5,
            HeadphoneHudColors::draw2d(gain_color),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(col_x[4], text_y, 46.0, 13.0),
            &format_q_factor(band.q),
            9.5,
            HeadphoneHudColors::draw2d(text_color),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(col_x[5], text_y, 44.0, 13.0),
            if band.enabled {
                COPY_BAND_ENABLED
            } else {
                COPY_BAND_DISABLED
            },
            9.5,
            HeadphoneHudColors::draw2d(if band.enabled {
                colors.status_success
            } else {
                colors.text_disabled
            }),
        ));
    }

    cmds.len().saturating_sub(start_len)
}

pub fn push_footer_commands(
    state: &HeadphoneProfileHudState,
    rect: Rect,
    colors: &HeadphoneHudColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: HeadphoneHudColors::draw2d(colors.panel_bg),
        stroke: HeadphoneHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let chip_h = 26.0;
    let chip_y = rect.origin.y + (rect.size.y - chip_h) * 0.5;
    let ab_rect = Rect::new(rect.origin.x + 10.0, chip_y, 118.0, chip_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: ab_rect,
        radii: [6.0; 4],
        fill: HeadphoneHudColors::draw2d(if state.ab_slot_b {
            colors.accent_soft
        } else {
            colors.card_bg
        }),
        stroke: HeadphoneHudColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(ab_rect.origin.x + 10.0, chip_y + 5.0, 98.0, 16.0),
        ab_slot_label(state.ab_slot_b),
        10.0,
        HeadphoneHudColors::draw2d(colors.text_primary),
    ));

    let bypass_rect = Rect::new(
        ab_rect.origin.x + ab_rect.size.x + 8.0,
        chip_y,
        102.0,
        chip_h,
    );
    let bypass_color = if state.bypass {
        colors.status_warning
    } else {
        colors.status_success
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bypass_rect,
        radii: [6.0; 4],
        fill: HeadphoneHudColors::draw2d(colors.card_bg),
        stroke: HeadphoneHudColors::draw2d(bypass_color),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(bypass_rect.origin.x + 10.0, chip_y + 5.0, 82.0, 16.0),
        bypass_status_label(state.bypass),
        10.0,
        HeadphoneHudColors::draw2d(bypass_color),
    ));

    let reset_rect = Rect::new(
        bypass_rect.origin.x + bypass_rect.size.x + 8.0,
        chip_y,
        100.0,
        chip_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: reset_rect,
        radii: [6.0; 4],
        fill: HeadphoneHudColors::draw2d(colors.card_bg),
        stroke: HeadphoneHudColors::draw2d(colors.border_strong),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(reset_rect.origin.x + 10.0, chip_y + 5.0, 80.0, 16.0),
        COPY_ACTION_RESET,
        10.0,
        HeadphoneHudColors::draw2d(colors.text_secondary),
    ));

    let status_text = format_band_count(state.enabled_band_count(), state.bands.len());
    let status_w = 120.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - status_w - 12.0,
            chip_y + 5.0,
            status_w,
            16.0,
        ),
        &status_text,
        10.0,
        HeadphoneHudColors::draw2d(colors.text_secondary),
    ));

    cmds.len().saturating_sub(start_len)
}
