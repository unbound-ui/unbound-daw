use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::foh_speaker_processor_ui::copy::{
    COPY_DELAY_LABEL, COPY_GAIN_LABEL, COPY_INVERTED_POLARITY, COPY_LIMITER_ENGAGED,
    COPY_MUTE_LABEL, COPY_MUTED_BADGE, COPY_NORMAL_POLARITY, COPY_PEAK_GR_LABEL,
    COPY_PEAK_METER_LABEL, COPY_POLARITY_LABEL, COPY_THERMAL_GR_LABEL, format_band_range,
    format_db, format_delay_ms, way_name,
};
use crate::views::foh_speaker_processor_ui::state::{
    FOH_MAX_DB, FOH_MAX_DELAY_MS, FOH_MIN_DB, FOH_MIN_DELAY_MS, FohProcessorAction,
    FohProcessorLayoutMetrics, FohProcessorViewState, FohWayStripVm,
};
use crate::views::foh_speaker_processor_ui::theme_bridge::FohProcessorColors;

#[derive(Debug, Clone, Copy, PartialEq)]
struct StripSubRects {
    meter_bar: Rect,
    thermal_bar: Rect,
    peak_gr_bar: Rect,
    gain_bar: Rect,
    delay_bar: Rect,
    mute_btn: Rect,
    polarity_btn: Rect,
}

fn compute_strip_sub_rects(card: Rect) -> StripSubRects {
    let pad = 10.0;
    let x = card.origin.x + pad;
    let w = (card.size.x - pad * 2.0).max(40.0);
    let y0 = card.origin.y + 48.0;
    let bar_h = 8.0;
    let step = (card.size.y - 96.0).max(60.0) / 5.0;

    let meter_bar = Rect::new(x, y0 + 12.0, w, bar_h);
    let thermal_bar = Rect::new(x, y0 + step + 12.0, w, bar_h);
    let peak_gr_bar = Rect::new(x, y0 + step * 2.0 + 12.0, w, bar_h);
    let gain_bar = Rect::new(x, y0 + step * 3.0 + 12.0, w, bar_h);
    let delay_bar = Rect::new(x, y0 + step * 4.0 + 12.0, w, bar_h);

    let btn_y = card.origin.y + card.size.y - 34.0;
    let btn_gap = 6.0;
    let btn_w = ((w - btn_gap) * 0.5).max(24.0);
    let btn_h = 24.0;
    let mute_btn = Rect::new(x, btn_y, btn_w, btn_h);
    let polarity_btn = Rect::new(x + btn_w + btn_gap, btn_y, btn_w, btn_h);

    StripSubRects {
        meter_bar,
        thermal_bar,
        peak_gr_bar,
        gain_bar,
        delay_bar,
        mute_btn,
        polarity_btn,
    }
}

fn point_in_rect(point: Vec2, rect: Rect) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

fn push_horizontal_bar(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    ratio: f32,
    fill_color: unbound_ui::widgets::Draw2dColor,
    colors: &FohProcessorColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [3.0; 4],
        fill: FohProcessorColors::draw2d(colors.meter_track),
        stroke: FohProcessorColors::draw2d(colors.border_subtle),
        stroke_width: 0.75,
        opacity: 1.0,
    });
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let fill_w = rect.size.x * clamped;
    if fill_w > 1.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x, rect.origin.y, fill_w, rect.size.y),
            radii: [3.0; 4],
            fill: fill_color,
            stroke: FohProcessorColors::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}

fn render_single_strip(
    way: &FohWayStripVm,
    selected: bool,
    master_mute: bool,
    card: Rect,
    colors: &FohProcessorColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let accent = colors.way_accent(way.way_index);
    let border_color = if selected {
        colors.selection_border
    } else {
        colors.border_subtle
    };
    let bg_color = if selected {
        colors.selection_fill
    } else {
        colors.card_bg
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: FohProcessorColors::draw2d(bg_color),
        stroke: FohProcessorColors::draw2d(border_color),
        stroke_width: if selected { 1.8 } else { 1.0 },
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
        fill: FohProcessorColors::draw2d(accent),
        stroke: FohProcessorColors::transparent(),
        stroke_width: 0.0,
        opacity: if way.muted || master_mute { 0.35 } else { 1.0 },
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 10.0,
            card.origin.y + 10.0,
            card.size.x - 42.0,
            18.0,
        ),
        way_name(way.way_index),
        12.0,
        FohProcessorColors::draw2d(colors.text_primary),
    ));

    let dot_color = if way.limiter_engaged {
        colors.status_warning
    } else {
        colors.status_success
    };
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(card.origin.x + card.size.x - 16.0, card.origin.y + 19.0),
        radius: 4.5,
        fill: FohProcessorColors::draw2d(dot_color),
        stroke: FohProcessorColors::transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let range_text = format_band_range(way.hpf_hz, way.lpf_hz);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 10.0,
            card.origin.y + 28.0,
            card.size.x - 20.0,
            14.0,
        ),
        &range_text,
        10.0,
        FohProcessorColors::draw2d(colors.text_secondary),
    ));

    let sub = compute_strip_sub_rects(card);

    let peak_norm = ((way.output_peak_dbfs + 48.0) / 48.0).clamp(0.0, 1.0);
    let peak_label = format!(
        "{COPY_PEAK_METER_LABEL} {}",
        format_db(way.output_peak_dbfs)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sub.meter_bar.origin.x,
            sub.meter_bar.origin.y - 13.0,
            sub.meter_bar.size.x,
            12.0,
        ),
        &peak_label,
        9.5,
        FohProcessorColors::draw2d(colors.text_secondary),
    ));
    let meter_fill = if way.output_peak_dbfs > -3.0 {
        colors.status_error
    } else if way.output_peak_dbfs > -9.0 {
        colors.status_warning
    } else {
        colors.status_success
    };
    push_horizontal_bar(
        cmds,
        sub.meter_bar,
        peak_norm,
        FohProcessorColors::draw2d(meter_fill),
        colors,
    );

    let thermal_ratio = ((-way.thermal_gr_db) / 12.0).clamp(0.0, 1.0);
    let thermal_label = format!("{COPY_THERMAL_GR_LABEL} {}", format_db(way.thermal_gr_db));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sub.thermal_bar.origin.x,
            sub.thermal_bar.origin.y - 13.0,
            sub.thermal_bar.size.x,
            12.0,
        ),
        &thermal_label,
        9.5,
        FohProcessorColors::draw2d(colors.text_secondary),
    ));
    push_horizontal_bar(
        cmds,
        sub.thermal_bar,
        thermal_ratio,
        FohProcessorColors::draw2d(colors.status_warning),
        colors,
    );

    let peak_gr_ratio = ((-way.peak_gr_db) / 12.0).clamp(0.0, 1.0);
    let peak_gr_label = if way.limiter_engaged {
        format!("{COPY_LIMITER_ENGAGED} {}", format_db(way.peak_gr_db))
    } else {
        format!("{COPY_PEAK_GR_LABEL} {}", format_db(way.peak_gr_db))
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sub.peak_gr_bar.origin.x,
            sub.peak_gr_bar.origin.y - 13.0,
            sub.peak_gr_bar.size.x,
            12.0,
        ),
        &peak_gr_label,
        9.5,
        FohProcessorColors::draw2d(if way.limiter_engaged {
            colors.status_warning
        } else {
            colors.text_secondary
        }),
    ));
    push_horizontal_bar(
        cmds,
        sub.peak_gr_bar,
        peak_gr_ratio,
        FohProcessorColors::draw2d(colors.status_error),
        colors,
    );

    let gain_ratio = ((way.gain_db - FOH_MIN_DB) / (FOH_MAX_DB - FOH_MIN_DB)).clamp(0.0, 1.0);
    let gain_label = format!("{COPY_GAIN_LABEL} {}", format_db(way.gain_db));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sub.gain_bar.origin.x,
            sub.gain_bar.origin.y - 13.0,
            sub.gain_bar.size.x,
            12.0,
        ),
        &gain_label,
        9.5,
        FohProcessorColors::draw2d(colors.text_primary),
    ));
    push_horizontal_bar(
        cmds,
        sub.gain_bar,
        gain_ratio,
        FohProcessorColors::draw2d(accent),
        colors,
    );

    let delay_ratio =
        ((way.delay_ms - FOH_MIN_DELAY_MS) / (FOH_MAX_DELAY_MS - FOH_MIN_DELAY_MS)).clamp(0.0, 1.0);
    let delay_label = format!("{COPY_DELAY_LABEL} {}", format_delay_ms(way.delay_ms));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sub.delay_bar.origin.x,
            sub.delay_bar.origin.y - 13.0,
            sub.delay_bar.size.x,
            12.0,
        ),
        &delay_label,
        9.5,
        FohProcessorColors::draw2d(colors.text_primary),
    ));
    push_horizontal_bar(
        cmds,
        sub.delay_bar,
        delay_ratio,
        FohProcessorColors::draw2d(colors.accent_primary),
        colors,
    );

    let mute_fill = if way.muted {
        colors.status_error
    } else {
        colors.panel_bg
    };
    let mute_text = if way.muted {
        colors.text_on_accent
    } else {
        colors.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sub.mute_btn,
        radii: [5.0; 4],
        fill: FohProcessorColors::draw2d(mute_fill),
        stroke: FohProcessorColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sub.mute_btn.origin.x + 6.0,
            sub.mute_btn.origin.y + 5.0,
            (sub.mute_btn.size.x - 10.0).max(16.0),
            14.0,
        ),
        if way.muted {
            COPY_MUTED_BADGE
        } else {
            COPY_MUTE_LABEL
        },
        10.0,
        FohProcessorColors::draw2d(mute_text),
    ));

    let pol_fill = if way.polarity_inverted {
        colors.status_warning
    } else {
        colors.panel_bg
    };
    let pol_text = if way.polarity_inverted {
        colors.text_on_accent
    } else {
        colors.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sub.polarity_btn,
        radii: [5.0; 4],
        fill: FohProcessorColors::draw2d(pol_fill),
        stroke: FohProcessorColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sub.polarity_btn.origin.x + 6.0,
            sub.polarity_btn.origin.y + 5.0,
            (sub.polarity_btn.size.x - 10.0).max(16.0),
            14.0,
        ),
        if way.polarity_inverted {
            COPY_INVERTED_POLARITY
        } else if sub.polarity_btn.size.x >= 72.0 {
            COPY_POLARITY_LABEL
        } else {
            COPY_NORMAL_POLARITY
        },
        10.0,
        FohProcessorColors::draw2d(pol_text),
    ));
}

pub fn render_way_strips(
    state: &FohProcessorViewState,
    layout: &FohProcessorLayoutMetrics,
    colors: &FohProcessorColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    for (idx, way) in state.ways.iter().enumerate() {
        render_single_strip(
            way,
            state.selected_way == way.way_index,
            state.master_mute,
            layout.strip_rects[idx],
            colors,
            cmds,
        );
    }
    cmds.len() - start_len
}

#[must_use]
pub fn hit_test_way_strips(
    _state: &FohProcessorViewState,
    layout: &FohProcessorLayoutMetrics,
    point: Vec2,
) -> Option<FohProcessorAction> {
    for (idx, &card) in layout.strip_rects.iter().enumerate() {
        if !point_in_rect(point, card) {
            continue;
        }
        let sub = compute_strip_sub_rects(card);
        let way_index = idx as u8;
        if point_in_rect(point, sub.mute_btn) {
            return Some(FohProcessorAction::ToggleWayMute { way_index });
        }
        if point_in_rect(point, sub.polarity_btn) {
            return Some(FohProcessorAction::ToggleWayPolarity { way_index });
        }
        if point_in_rect(point, sub.gain_bar) {
            let t =
                ((point.x - sub.gain_bar.origin.x) / sub.gain_bar.size.x.max(1.0)).clamp(0.0, 1.0);
            let gain_db = FOH_MIN_DB + t * (FOH_MAX_DB - FOH_MIN_DB);
            return Some(FohProcessorAction::AdjustWayGainDb { way_index, gain_db });
        }
        if point_in_rect(point, sub.delay_bar) {
            let t = ((point.x - sub.delay_bar.origin.x) / sub.delay_bar.size.x.max(1.0))
                .clamp(0.0, 1.0);
            let delay_ms = FOH_MIN_DELAY_MS + t * (FOH_MAX_DELAY_MS - FOH_MIN_DELAY_MS);
            return Some(FohProcessorAction::AdjustWayDelayMs {
                way_index,
                delay_ms,
            });
        }
        return Some(FohProcessorAction::SelectWay { way_index });
    }
    None
}
