use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::foh_speaker_processor_ui::copy::{
    COPY_DELAY_LABEL, COPY_GAIN_LABEL, COPY_LIMITER_ENGAGED, COPY_LIMITER_IDLE, COPY_MUTE_OFF,
    COPY_MUTE_ON, COPY_OUTPUT_PEAK, COPY_PEAK_GR, COPY_PHASE_CAL_BADGE, COPY_POLARITY_INVERTED,
    COPY_POLARITY_NORMAL, COPY_THERMAL_GR, format_band_range, format_dbfs, format_delay_ms,
    format_gr_db, format_signed_db, way_role_label,
};
use crate::views::foh_speaker_processor_ui::state::{
    FOH_MAX_DELAY_MS, FOH_MAX_GAIN_DB, FOH_MIN_DELAY_MS, FOH_MIN_GAIN_DB, FOH_WAY_COUNT,
    FohProcessorAction, FohProcessorLayoutMetrics, FohProcessorViewState,
};
use crate::views::foh_speaker_processor_ui::theme_bridge::FohProcessorColors;

fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

fn push_bar_meter(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    ratio: f32,
    fill_color: unbound_ui::widgets::Draw2dColor,
    colors: &FohProcessorColors,
    reverse_from_right: bool,
) {
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [3.0; 4],
        fill: FohProcessorColors::draw2d(colors.meter_track),
        stroke: FohProcessorColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    let fill_w = rect.size.x * clamped;
    if fill_w > 1.0 {
        let fill_x = if reverse_from_right {
            rect.origin.x + rect.size.x - fill_w
        } else {
            rect.origin.x
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(fill_x, rect.origin.y, fill_w, rect.size.y),
            radii: [3.0; 4],
            fill: fill_color,
            stroke: FohProcessorColors::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}

pub fn render_way_strips(
    state: &FohProcessorViewState,
    layout: &FohProcessorLayoutMetrics,
    colors: &FohProcessorColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.strips_panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: FohProcessorColors::draw2d(colors.panel_bg),
        stroke: FohProcessorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mut idx = 0usize;
    while idx < FOH_WAY_COUNT {
        let way = &state.ways[idx];
        let strip = &layout.way_strips[idx];
        let card = strip.card_rect;
        let selected = state.selected_way as usize == idx;
        let accent = colors.way_accent(idx as u8);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [6.0; 4],
            fill: FohProcessorColors::draw2d(if selected {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: FohProcessorColors::draw2d(if selected {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if selected { 1.4 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                card.origin.x + 1.0,
                card.origin.y + 1.0,
                card.size.x - 2.0,
                4.0,
            ),
            radii: [2.0; 4],
            fill: FohProcessorColors::draw2d(if way.muted {
                colors.text_disabled
            } else {
                accent
            }),
            stroke: FohProcessorColors::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let content_x = card.origin.x + 10.0;
        let content_w = (card.size.x - 20.0).max(60.0);

        cmds.push(Draw2dCommand::text(
            Rect::new(content_x, card.origin.y + 10.0, content_w - 64.0, 18.0),
            way_role_label(idx as u8),
            12.0,
            FohProcessorColors::draw2d(colors.text_primary),
        ));

        let phase_rect = Rect::new(
            card.origin.x + card.size.x - 86.0,
            card.origin.y + 9.0,
            76.0,
            16.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: phase_rect,
            radii: [3.0; 4],
            fill: FohProcessorColors::draw2d(colors.lcd_bg),
            stroke: FohProcessorColors::draw2d(colors.lcd_border),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                phase_rect.origin.x + 4.0,
                phase_rect.origin.y + 2.0,
                68.0,
                13.0,
            ),
            COPY_PHASE_CAL_BADGE,
            9.0,
            FohProcessorColors::draw2d(colors.lcd_digits),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(content_x, card.origin.y + 28.0, content_w, 14.0),
            &format_band_range(way.hpf_hz, way.lpf_hz),
            10.0,
            FohProcessorColors::draw2d(colors.text_secondary),
        ));

        let gain_ratio =
            ((way.gain_db - FOH_MIN_GAIN_DB) / (FOH_MAX_GAIN_DB - FOH_MIN_GAIN_DB)).clamp(0.0, 1.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                content_x,
                strip.gain_track_rect.origin.y - 16.0,
                content_w * 0.5,
                14.0,
            ),
            COPY_GAIN_LABEL,
            10.0,
            FohProcessorColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                content_x + content_w * 0.5,
                strip.gain_track_rect.origin.y - 16.0,
                content_w * 0.5,
                14.0,
            ),
            &format_signed_db(way.gain_db),
            10.0,
            FohProcessorColors::draw2d(colors.text_primary),
        ));
        push_bar_meter(
            cmds,
            strip.gain_track_rect,
            gain_ratio,
            FohProcessorColors::draw2d(accent),
            colors,
            false,
        );
        let gain_thumb_x =
            strip.gain_track_rect.origin.x + gain_ratio * strip.gain_track_rect.size.x;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(
                gain_thumb_x,
                strip.gain_track_rect.origin.y + strip.gain_track_rect.size.y * 0.5,
            ),
            radius: 5.5,
            fill: FohProcessorColors::draw2d(colors.text_primary),
            stroke: FohProcessorColors::draw2d(accent),
            stroke_width: 1.5,
            opacity: 1.0,
        });

        let delay_ratio = ((way.delay_ms - FOH_MIN_DELAY_MS)
            / (FOH_MAX_DELAY_MS - FOH_MIN_DELAY_MS))
            .clamp(0.0, 1.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                content_x,
                strip.delay_track_rect.origin.y - 16.0,
                content_w * 0.5,
                14.0,
            ),
            COPY_DELAY_LABEL,
            10.0,
            FohProcessorColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                content_x + content_w * 0.5,
                strip.delay_track_rect.origin.y - 16.0,
                content_w * 0.5,
                14.0,
            ),
            &format_delay_ms(way.delay_ms),
            10.0,
            FohProcessorColors::draw2d(colors.lcd_digits),
        ));
        push_bar_meter(
            cmds,
            strip.delay_track_rect,
            delay_ratio,
            FohProcessorColors::draw2d(colors.accent_primary),
            colors,
            false,
        );
        let delay_thumb_x =
            strip.delay_track_rect.origin.x + delay_ratio * strip.delay_track_rect.size.x;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(
                delay_thumb_x,
                strip.delay_track_rect.origin.y + strip.delay_track_rect.size.y * 0.5,
            ),
            radius: 5.5,
            fill: FohProcessorColors::draw2d(colors.text_primary),
            stroke: FohProcessorColors::draw2d(colors.accent_primary),
            stroke_width: 1.5,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: strip.polarity_btn_rect,
            radii: [4.0; 4],
            fill: FohProcessorColors::draw2d(if way.polarity_inverted {
                colors.status_warning
            } else {
                colors.panel_bg
            }),
            stroke: FohProcessorColors::draw2d(if way.polarity_inverted {
                colors.status_warning
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.polarity_btn_rect.origin.x + 6.0,
                strip.polarity_btn_rect.origin.y + 5.0,
                (strip.polarity_btn_rect.size.x - 12.0).max(16.0),
                14.0,
            ),
            if way.polarity_inverted {
                COPY_POLARITY_INVERTED
            } else {
                COPY_POLARITY_NORMAL
            },
            10.0,
            FohProcessorColors::draw2d(if way.polarity_inverted {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));

        cmds.push(Draw2dCommand::RoundedRect {
            rect: strip.mute_btn_rect,
            radii: [4.0; 4],
            fill: FohProcessorColors::draw2d(if way.muted {
                colors.status_error
            } else {
                colors.panel_bg
            }),
            stroke: FohProcessorColors::draw2d(if way.muted {
                colors.status_error
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.mute_btn_rect.origin.x + 6.0,
                strip.mute_btn_rect.origin.y + 5.0,
                (strip.mute_btn_rect.size.x - 12.0).max(16.0),
                14.0,
            ),
            if way.muted {
                COPY_MUTE_ON
            } else {
                COPY_MUTE_OFF
            },
            10.0,
            FohProcessorColors::draw2d(if way.muted {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));

        let peak_ratio = ((way.output_peak_dbfs + 48.0) / 48.0).clamp(0.0, 1.0);
        let peak_color = if way.output_peak_dbfs >= -1.0 {
            colors.meter_clip
        } else if way.output_peak_dbfs >= -6.0 {
            colors.meter_warn
        } else {
            colors.meter_safe
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                content_x,
                strip.peak_meter_rect.origin.y - 15.0,
                content_w * 0.5,
                13.0,
            ),
            COPY_OUTPUT_PEAK,
            9.5,
            FohProcessorColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                content_x + content_w * 0.5,
                strip.peak_meter_rect.origin.y - 15.0,
                content_w * 0.5,
                13.0,
            ),
            &format_dbfs(way.output_peak_dbfs),
            9.5,
            FohProcessorColors::draw2d(colors.text_primary),
        ));
        push_bar_meter(
            cmds,
            strip.peak_meter_rect,
            peak_ratio,
            FohProcessorColors::draw2d(peak_color),
            colors,
            false,
        );

        let thermal_ratio = (way.thermal_gr_db.abs() / 12.0).clamp(0.0, 1.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                content_x,
                strip.thermal_gr_rect.origin.y - 15.0,
                content_w * 0.6,
                13.0,
            ),
            COPY_THERMAL_GR,
            9.5,
            FohProcessorColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                content_x + content_w * 0.6,
                strip.thermal_gr_rect.origin.y - 15.0,
                content_w * 0.4,
                13.0,
            ),
            &format_gr_db(way.thermal_gr_db),
            9.5,
            FohProcessorColors::draw2d(colors.status_warning),
        ));
        push_bar_meter(
            cmds,
            strip.thermal_gr_rect,
            thermal_ratio,
            FohProcessorColors::draw2d(colors.status_warning),
            colors,
            true,
        );

        let peak_gr_ratio = (way.peak_gr_db.abs() / 12.0).clamp(0.0, 1.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                content_x,
                strip.peak_gr_rect.origin.y - 15.0,
                content_w * 0.6,
                13.0,
            ),
            COPY_PEAK_GR,
            9.5,
            FohProcessorColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                content_x + content_w * 0.6,
                strip.peak_gr_rect.origin.y - 15.0,
                content_w * 0.4,
                13.0,
            ),
            &format_gr_db(way.peak_gr_db),
            9.5,
            FohProcessorColors::draw2d(colors.status_error),
        ));
        push_bar_meter(
            cmds,
            strip.peak_gr_rect,
            peak_gr_ratio,
            FohProcessorColors::draw2d(colors.status_error),
            colors,
            true,
        );

        let badge_y = strip.peak_gr_rect.origin.y + strip.peak_gr_rect.size.y + 8.0;
        let badge_h = 18.0f32;
        if badge_y + badge_h <= card.origin.y + card.size.y - 4.0 {
            let badge_rect = Rect::new(content_x, badge_y, content_w, badge_h);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: badge_rect,
                radii: [4.0; 4],
                fill: FohProcessorColors::draw2d(if way.limiter_engaged {
                    colors.status_error
                } else {
                    colors.lcd_bg
                }),
                stroke: FohProcessorColors::draw2d(if way.limiter_engaged {
                    colors.status_error
                } else {
                    colors.border_subtle
                }),
                stroke_width: 0.8,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    badge_rect.origin.x + 8.0,
                    badge_rect.origin.y + 2.0,
                    (badge_rect.size.x - 16.0).max(20.0),
                    14.0,
                ),
                if way.limiter_engaged {
                    COPY_LIMITER_ENGAGED
                } else {
                    COPY_LIMITER_IDLE
                },
                9.5,
                FohProcessorColors::draw2d(if way.limiter_engaged {
                    colors.text_on_accent
                } else {
                    colors.text_secondary
                }),
            ));
        }

        idx += 1;
    }

    cmds.len() - start_len
}

#[must_use]
pub fn hit_test_way_strips(
    point: Vec2,
    layout: &FohProcessorLayoutMetrics,
) -> Option<FohProcessorAction> {
    let mut idx = 0usize;
    while idx < FOH_WAY_COUNT {
        let strip = &layout.way_strips[idx];
        let way_index = idx as u8;
        if rect_contains(strip.polarity_btn_rect, point) {
            return Some(FohProcessorAction::ToggleWayPolarity { way_index });
        }
        if rect_contains(strip.mute_btn_rect, point) {
            return Some(FohProcessorAction::ToggleWayMute { way_index });
        }
        if rect_contains(strip.gain_track_rect, point) {
            let t = ((point.x - strip.gain_track_rect.origin.x)
                / strip.gain_track_rect.size.x.max(1.0))
            .clamp(0.0, 1.0);
            let gain_db = FOH_MIN_GAIN_DB + t * (FOH_MAX_GAIN_DB - FOH_MIN_GAIN_DB);
            return Some(FohProcessorAction::AdjustWayGainDb { way_index, gain_db });
        }
        if rect_contains(strip.delay_track_rect, point) {
            let t = ((point.x - strip.delay_track_rect.origin.x)
                / strip.delay_track_rect.size.x.max(1.0))
            .clamp(0.0, 1.0);
            let delay_ms = FOH_MIN_DELAY_MS + t * (FOH_MAX_DELAY_MS - FOH_MIN_DELAY_MS);
            return Some(FohProcessorAction::AdjustWayDelayMs {
                way_index,
                delay_ms,
            });
        }
        if rect_contains(strip.card_rect, point) {
            return Some(FohProcessorAction::SelectWay { way_index });
        }
        idx += 1;
    }
    None
}
