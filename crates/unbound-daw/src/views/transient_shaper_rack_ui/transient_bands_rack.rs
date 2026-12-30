use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::transient_shaper_rack_ui::copy::{
    COPY_BTN_ACTIVE, COPY_BTN_BYPASSED, COPY_BTN_MUTE, COPY_BTN_SOLO, COPY_CROSSOVER_TITLE,
    COPY_LABEL_SENSITIVITY, COPY_LABEL_SUSTAIN, COPY_LABEL_SUSTAIN_METER, COPY_LABEL_TRANSIENT,
    COPY_LABEL_TRANSIENT_METER, COPY_RACK_SECTION_TITLE, format_crossover_marker,
    format_percent_norm, format_signed_db,
};
use crate::views::transient_shaper_rack_ui::state::{
    ACTIVITY_MAX_DB, ACTIVITY_MIN_DB, BAND_RACK_BASE_MAX_PRIMITIVES,
    BAND_RACK_CONTROLS_MAX_PRIMITIVES, BAND_RACK_TOTAL_MAX_PRIMITIVES, GAIN_MAX_DB, GAIN_MIN_DB,
    TransientBandCardVm, TransientShaperRackUiState,
};
use crate::views::transient_shaper_rack_ui::theme_bridge::TransientShaperRackColors;

const METER_SEGMENTS: usize = 8;

fn push_small_pill(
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
        (
            colors.panel_bg,
            colors.control_border,
            colors.text_secondary,
        )
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: TransientShaperRackColors::draw2d(fill),
        stroke: TransientShaperRackColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 4.0,
            rect.origin.y + 3.0,
            (rect.size.x - 8.0).max(16.0),
            (rect.size.y - 6.0).max(12.0),
        ),
        label,
        9.5,
        TransientShaperRackColors::draw2d(text_color),
    ));
}

fn push_bipolar_fader(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    gain_db: f32,
    accent: Rgba8,
    dimmed: bool,
    colors: &TransientShaperRackColors,
) {
    let text_color = if dimmed {
        colors.text_disabled
    } else {
        colors.text_primary
    };
    let label_h = 15.0;
    let value_w = 56.0f32.min(rect.size.x * 0.44);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x,
            rect.origin.y,
            (rect.size.x - value_w - 4.0).max(36.0),
            label_h,
        ),
        label,
        10.5,
        TransientShaperRackColors::draw2d(text_color),
    ));
    let val_text = format_signed_db(gain_db, GAIN_MIN_DB, GAIN_MAX_DB);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - value_w,
            rect.origin.y,
            value_w,
            label_h,
        ),
        val_text,
        10.5,
        TransientShaperRackColors::draw2d(if dimmed {
            colors.text_disabled
        } else {
            colors.lcd_digits
        }),
    ));

    let track_y = rect.origin.y + label_h + 4.0;
    let track_h = (rect.size.y - label_h - 6.0).clamp(10.0, 14.0);
    let track_rect = Rect::new(rect.origin.x, track_y, rect.size.x, track_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track_rect,
        radii: [4.0; 4],
        fill: TransientShaperRackColors::draw2d(colors.meter_track),
        stroke: TransientShaperRackColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let center_x = track_rect.origin.x + track_rect.size.x * 0.5;
    let norm = if gain_db.is_finite() {
        (gain_db / GAIN_MAX_DB).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let half_w = (track_rect.size.x * 0.5 - 2.0).max(4.0);
    let fill_w = (norm.abs() * half_w).max(2.0);
    let fill_x = if norm >= 0.0 {
        center_x
    } else {
        (center_x - fill_w).max(track_rect.origin.x + 1.0)
    };
    let fill_color = if dimmed {
        colors.meter_off
    } else if norm >= 0.0 {
        accent
    } else {
        colors.status_warning
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(fill_x, track_rect.origin.y + 2.0, fill_w, track_h - 4.0),
        radii: [3.0; 4],
        fill: TransientShaperRackColors::draw2d(fill_color),
        stroke: TransientShaperRackColors::draw2d(fill_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center_x, track_rect.origin.y),
        end: Vec2::new(center_x, track_rect.origin.y + track_h),
        color: TransientShaperRackColors::draw2d(colors.border_strong),
        width: 1.5,
        opacity: 1.0,
    });

    let thumb_x = (center_x + norm * half_w).clamp(
        track_rect.origin.x + 4.0,
        track_rect.origin.x + track_rect.size.x - 4.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(thumb_x - 3.5, track_rect.origin.y - 1.0, 7.0, track_h + 2.0),
        radii: [3.0; 4],
        fill: TransientShaperRackColors::draw2d(colors.text_primary),
        stroke: TransientShaperRackColors::draw2d(colors.canvas_bg),
        stroke_width: 1.0,
        opacity: 1.0,
    });
}

fn push_unipolar_bar(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    norm: f32,
    dimmed: bool,
    colors: &TransientShaperRackColors,
) {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let label_h = 14.0;
    let value_w = 40.0f32.min(rect.size.x * 0.36);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x,
            rect.origin.y,
            (rect.size.x - value_w - 4.0).max(36.0),
            label_h,
        ),
        label,
        10.0,
        TransientShaperRackColors::draw2d(if dimmed {
            colors.text_disabled
        } else {
            colors.text_secondary
        }),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - value_w,
            rect.origin.y,
            value_w,
            label_h,
        ),
        format_percent_norm(clamped),
        10.0,
        TransientShaperRackColors::draw2d(if dimmed {
            colors.text_disabled
        } else {
            colors.text_primary
        }),
    ));

    let track_y = rect.origin.y + label_h + 3.0;
    let track_h = (rect.size.y - label_h - 4.0).clamp(7.0, 10.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(rect.origin.x, track_y, rect.size.x, track_h),
        radii: [3.0; 4],
        fill: TransientShaperRackColors::draw2d(colors.meter_track),
        stroke: TransientShaperRackColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let fill_w = ((rect.size.x - 2.0) * clamped).max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(rect.origin.x + 1.0, track_y + 1.0, fill_w, track_h - 2.0),
        radii: [2.5; 4],
        fill: TransientShaperRackColors::draw2d(if dimmed {
            colors.meter_off
        } else {
            colors.accent_primary
        }),
        stroke: TransientShaperRackColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn push_activity_meter(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    activity_db: f32,
    dimmed: bool,
    colors: &TransientShaperRackColors,
) {
    let label_h = 13.0;
    let val_w = 50.0f32.min(rect.size.x * 0.44);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x,
            rect.origin.y,
            (rect.size.x - val_w - 2.0).max(30.0),
            label_h,
        ),
        label,
        9.5,
        TransientShaperRackColors::draw2d(if dimmed {
            colors.text_disabled
        } else {
            colors.text_secondary
        }),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - val_w,
            rect.origin.y,
            val_w,
            label_h,
        ),
        format_signed_db(activity_db, ACTIVITY_MIN_DB, ACTIVITY_MAX_DB),
        9.5,
        TransientShaperRackColors::draw2d(if dimmed {
            colors.text_disabled
        } else {
            colors.lcd_digits
        }),
    ));

    let norm = if activity_db.is_finite() {
        ((activity_db - ACTIVITY_MIN_DB) / (ACTIVITY_MAX_DB - ACTIVITY_MIN_DB)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let lit_count = if dimmed {
        0
    } else {
        ((norm * METER_SEGMENTS as f32).round() as usize).min(METER_SEGMENTS)
    };

    let seg_y = rect.origin.y + label_h + 3.0;
    let seg_h = (rect.size.y - label_h - 4.0).clamp(6.0, 9.0);
    let gap = 2.0;
    let total_gaps = gap * (METER_SEGMENTS.saturating_sub(1) as f32);
    let seg_w = ((rect.size.x - total_gaps) / METER_SEGMENTS as f32).max(3.0);

    for seg in 0..METER_SEGMENTS {
        let sx = rect.origin.x + seg as f32 * (seg_w + gap);
        let color = if seg < lit_count {
            if seg >= 6 {
                colors.meter_red
            } else if seg >= 4 {
                colors.meter_yellow
            } else {
                colors.meter_green
            }
        } else {
            colors.meter_off
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(sx, seg_y, seg_w, seg_h),
            radii: [2.0; 4],
            fill: TransientShaperRackColors::draw2d(color),
            stroke: TransientShaperRackColors::draw2d(color),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}

fn push_band_card_controls(
    band: &TransientBandCardVm,
    card_rect: Rect,
    band_accent: Rgba8,
    rack_dimmed: bool,
    colors: &TransientShaperRackColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let dimmed = rack_dimmed || !band.enabled || band.mute;
    let pad = 10.0;
    let inner_x = card_rect.origin.x + pad;
    let inner_w = (card_rect.size.x - pad * 2.0).max(80.0);

    let btn_y = card_rect.origin.y + 34.0;
    let btn_h = 21.0;
    let btn_gap = 5.0;
    let btn_w = ((inner_w - btn_gap * 2.0) / 3.0).max(24.0);
    push_small_pill(
        cmds,
        Rect::new(inner_x, btn_y, btn_w, btn_h),
        COPY_BTN_SOLO,
        band.solo,
        colors.status_warning,
        colors.canvas_bg,
        colors,
    );
    push_small_pill(
        cmds,
        Rect::new(inner_x + btn_w + btn_gap, btn_y, btn_w, btn_h),
        COPY_BTN_MUTE,
        band.mute,
        colors.status_error,
        colors.text_on_accent,
        colors,
    );
    push_small_pill(
        cmds,
        Rect::new(inner_x + (btn_w + btn_gap) * 2.0, btn_y, btn_w, btn_h),
        if band.enabled {
            COPY_BTN_ACTIVE
        } else {
            COPY_BTN_BYPASSED
        },
        band.enabled,
        band_accent,
        colors.text_on_accent,
        colors,
    );

    let body_top = btn_y + btn_h + 8.0;
    let body_h = (card_rect.origin.y + card_rect.size.y - pad - body_top).max(100.0);
    let fader_h = (body_h * 0.24).clamp(28.0, 38.0);
    let sens_h = (body_h * 0.18).clamp(22.0, 30.0);
    let meter_h = (body_h * 0.18).clamp(22.0, 28.0);
    let row_gap = ((body_h - fader_h * 2.0 - sens_h - meter_h * 2.0) / 4.0).clamp(3.0, 10.0);

    let transient_y = body_top;
    push_bipolar_fader(
        cmds,
        Rect::new(inner_x, transient_y, inner_w, fader_h),
        COPY_LABEL_TRANSIENT,
        band.transient_gain_db,
        band_accent,
        dimmed,
        colors,
    );

    let sustain_y = transient_y + fader_h + row_gap;
    push_bipolar_fader(
        cmds,
        Rect::new(inner_x, sustain_y, inner_w, fader_h),
        COPY_LABEL_SUSTAIN,
        band.sustain_gain_db,
        colors.accent_primary,
        dimmed,
        colors,
    );

    let sens_y = sustain_y + fader_h + row_gap;
    push_unipolar_bar(
        cmds,
        Rect::new(inner_x, sens_y, inner_w, sens_h),
        COPY_LABEL_SENSITIVITY,
        band.sensitivity_norm,
        dimmed,
        colors,
    );

    let t_meter_y = sens_y + sens_h + row_gap;
    push_activity_meter(
        cmds,
        Rect::new(inner_x, t_meter_y, inner_w, meter_h),
        COPY_LABEL_TRANSIENT_METER,
        band.live_transient_activity_db,
        dimmed,
        colors,
    );

    let s_meter_y = t_meter_y + meter_h + row_gap;
    push_activity_meter(
        cmds,
        Rect::new(inner_x, s_meter_y, inner_w, meter_h),
        COPY_LABEL_SUSTAIN_METER,
        band.live_sustain_activity_db,
        dimmed,
        colors,
    );
}

pub fn push_transient_bands_rack_commands(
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
    let title_w = (inner_w * 0.34).clamp(130.0, 240.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, header_y + 2.0, title_w, 18.0),
        COPY_RACK_SECTION_TITLE,
        12.0,
        TransientShaperRackColors::draw2d(colors.text_primary),
    ));

    let ruler_x = inner_x + title_w + 8.0;
    let ruler_w = (inner_w - title_w - 8.0).max(120.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(ruler_x, header_y, ruler_w, 22.0),
        radii: [5.0; 4],
        fill: TransientShaperRackColors::draw2d(colors.lcd_bg),
        stroke: TransientShaperRackColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let label_slot_w = (ruler_w * 0.22).clamp(52.0, 88.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(ruler_x + 8.0, header_y + 4.0, label_slot_w, 14.0),
        COPY_CROSSOVER_TITLE,
        9.5,
        TransientShaperRackColors::draw2d(colors.text_secondary),
    ));

    let marker_area_x = ruler_x + label_slot_w + 4.0;
    let marker_area_w = (ruler_w - label_slot_w - 10.0).max(60.0);
    let marker_w = marker_area_w / 3.0;
    for (idx, &freq_hz) in state.crossover_hz.iter().enumerate() {
        let mx = marker_area_x + idx as f32 * marker_w;
        cmds.push(Draw2dCommand::text(
            Rect::new(mx, header_y + 4.0, (marker_w - 4.0).max(20.0), 14.0),
            format_crossover_marker(idx, freq_hz),
            9.5,
            TransientShaperRackColors::draw2d(colors.lcd_digits),
        ));
    }

    let cards_top = header_y + 30.0;
    let cards_h = (rect.origin.y + rect.size.y - pad - cards_top).max(100.0);
    let card_gap = if inner_w < 740.0 { 6.0 } else { 10.0 };
    let card_w = ((inner_w - card_gap * 3.0) / 4.0).max(60.0);

    let mut card_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 4];
    for (idx, band) in state.bands.iter().enumerate() {
        let cx = inner_x + idx as f32 * (card_w + card_gap);
        let card_rect = Rect::new(cx, cards_top, card_w, cards_h);
        card_rects[idx] = card_rect;
        let accent = colors.band_accent(idx);
        let border = if band.solo {
            colors.status_warning
        } else if band.enabled && !band.mute {
            colors.border_strong
        } else {
            colors.border_subtle
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [7.0; 4],
            fill: TransientShaperRackColors::draw2d(colors.card_bg),
            stroke: TransientShaperRackColors::draw2d(border),
            stroke_width: if band.solo { 1.5 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                card_rect.origin.x + 1.0,
                card_rect.origin.y + 1.0,
                card_w - 2.0,
                4.0,
            ),
            radii: [3.0; 4],
            fill: TransientShaperRackColors::draw2d(if band.enabled && !band.mute {
                accent
            } else {
                colors.meter_off
            }),
            stroke: TransientShaperRackColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let band_title_w = (card_w * 0.40).clamp(36.0, 86.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 10.0,
                card_rect.origin.y + 11.0,
                band_title_w,
                16.0,
            ),
            band.label_zh,
            11.5,
            TransientShaperRackColors::draw2d(colors.text_primary),
        ));
        let freq_x = card_rect.origin.x + 10.0 + band_title_w;
        let freq_w = (card_w - 20.0 - band_title_w).max(28.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(freq_x, card_rect.origin.y + 12.0, freq_w, 14.0),
            band.freq_range_zh.as_str(),
            9.5,
            TransientShaperRackColors::draw2d(colors.text_secondary),
        ));
    }

    let base_primitives = cmds.len().saturating_sub(start_len);
    debug_assert!(base_primitives <= BAND_RACK_BASE_MAX_PRIMITIVES);

    let controls_start = cmds.len();
    let rack_dimmed = state.bypass || !state.shaper_enabled;
    for (idx, band) in state.bands.iter().enumerate() {
        push_band_card_controls(
            band,
            card_rects[idx],
            colors.band_accent(idx),
            rack_dimmed,
            colors,
            cmds,
        );
    }

    let controls_primitives = cmds.len().saturating_sub(controls_start);
    debug_assert!(controls_primitives <= BAND_RACK_CONTROLS_MAX_PRIMITIVES);

    let total = cmds.len().saturating_sub(start_len);
    debug_assert!(total <= BAND_RACK_TOTAL_MAX_PRIMITIVES);
    total
}
