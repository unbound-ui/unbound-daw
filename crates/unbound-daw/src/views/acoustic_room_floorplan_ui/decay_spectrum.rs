use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::acoustic_room_floorplan_ui::copy::{
    COPY_FREQ_TICKS, COPY_LEVEL_TICKS, COPY_SUBTITLE_SPECTRUM, COPY_SUBTITLE_TELEMETRY,
    COPY_TELEMETRY_EARLY, COPY_TELEMETRY_LATE, COPY_TELEMETRY_RAYS, COPY_TELEMETRY_RT60,
    COPY_TIME_END, COPY_TIME_MID, COPY_TIME_START, format_db_readout, format_rt60_readout,
    format_spectrum_summary,
};
use crate::views::acoustic_room_floorplan_ui::state::{
    AcousticRoomFloorplanState, DECAY_SPECTRUM_BANDS, FloorplanLayoutMetrics,
    MAX_DECAY_SPECTRUM_SLICES,
};
use crate::views::acoustic_room_floorplan_ui::theme_bridge::AcousticFloorplanColors;

pub fn push_decay_spectrum_commands(
    state: &AcousticRoomFloorplanState,
    layout: &FloorplanLayoutMetrics,
    colors: &AcousticFloorplanColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let card = layout.spectrum_card_rect;
    let plot = layout.spectrum_plot_rect;
    if card.size.x <= 1.0 || card.size.y <= 1.0 {
        return 0;
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: AcousticFloorplanColors::draw2d(colors.card_bg),
        stroke: AcousticFloorplanColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 12.0, card.origin.y + 8.0, 220.0, 18.0),
        COPY_SUBTITLE_SPECTRUM,
        12.0,
        AcousticFloorplanColors::draw2d(colors.text_primary),
    ));

    let slice_count = state.decay_slices.len().min(MAX_DECAY_SPECTRUM_SLICES);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (card.origin.x + card.size.x - 165.0).max(card.origin.x + 210.0),
            card.origin.y + 9.0,
            154.0,
            16.0,
        ),
        format_spectrum_summary(slice_count, DECAY_SPECTRUM_BANDS),
        10.0,
        AcousticFloorplanColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: AcousticFloorplanColors::draw2d(colors.plot_bg),
        stroke: AcousticFloorplanColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad_l = 48.0;
    let pad_r = 22.0;
    let pad_t = 16.0;
    let pad_b = 28.0;
    let inner_x = plot.origin.x + pad_l;
    let inner_y = plot.origin.y + pad_t;
    let inner_w = (plot.size.x - pad_l - pad_r).max(80.0);
    let inner_h = (plot.size.y - pad_t - pad_b).max(60.0);

    let depth_dx = (inner_w * 0.22).min(90.0);
    let depth_dy = (inner_h * 0.36).min(95.0);
    let front_w = (inner_w - depth_dx).max(60.0);
    let front_h = (inner_h - depth_dy).max(40.0);
    let front_x0 = inner_x;
    let front_y_bottom = inner_y + inner_h;

    for (idx, label) in COPY_LEVEL_TICKS.iter().enumerate() {
        let frac = (idx as f32) / ((COPY_LEVEL_TICKS.len() - 1) as f32);
        let y_front = front_y_bottom - front_h * (1.0 - frac);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(front_x0, y_front),
            end: Vec2::new(front_x0 + depth_dx, y_front - depth_dy),
            color: AcousticFloorplanColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.45,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(front_x0 + depth_dx, y_front - depth_dy),
            end: Vec2::new(front_x0 + depth_dx + front_w, y_front - depth_dy),
            color: AcousticFloorplanColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.45,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(plot.origin.x + 4.0, y_front - 6.0, 42.0, 12.0),
            *label,
            8.5,
            AcousticFloorplanColors::draw2d(colors.text_secondary),
        ));
    }

    for (idx, label) in COPY_FREQ_TICKS.iter().enumerate() {
        let frac = (idx as f32) / ((COPY_FREQ_TICKS.len() - 1) as f32);
        let fx = front_x0 + front_w * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(fx, front_y_bottom),
            end: Vec2::new(fx + depth_dx, front_y_bottom - depth_dy),
            color: AcousticFloorplanColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.45,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(fx - 18.0, front_y_bottom + 6.0, 44.0, 13.0),
            *label,
            8.5,
            AcousticFloorplanColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(front_x0 + front_w + 4.0, front_y_bottom - 8.0, 40.0, 12.0),
        COPY_TIME_START,
        8.5,
        AcousticFloorplanColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            front_x0 + front_w + depth_dx * 0.5 + 2.0,
            front_y_bottom - depth_dy * 0.5 - 8.0,
            44.0,
            12.0,
        ),
        COPY_TIME_MID,
        8.5,
        AcousticFloorplanColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (front_x0 + front_w + depth_dx - 26.0).min(plot.origin.x + plot.size.x - 36.0),
            (front_y_bottom - depth_dy - 14.0).max(plot.origin.y + 4.0),
            34.0,
            12.0,
        ),
        COPY_TIME_END,
        8.5,
        AcousticFloorplanColors::draw2d(colors.text_secondary),
    ));

    if slice_count > 0 {
        let denom = (slice_count.saturating_sub(1)).max(1) as f32;
        for rev_idx in (0..slice_count).rev() {
            let slice = &state.decay_slices[rev_idx];
            let depth_norm = (rev_idx as f32) / denom;
            let base_x = front_x0 + depth_dx * depth_norm;
            let base_y = front_y_bottom - depth_dy * depth_norm;

            let mut points = Vec::with_capacity(DECAY_SPECTRUM_BANDS);
            for (b, &db_val) in slice.band_db.iter().enumerate() {
                let bx_frac = (b as f32) / ((DECAY_SPECTRUM_BANDS - 1) as f32);
                let safe_db = if db_val.is_finite() {
                    db_val.clamp(-60.0, 0.0)
                } else {
                    -60.0
                };
                let level_norm = (safe_db + 60.0) / 60.0;
                let px = base_x + front_w * bx_frac;
                let py = base_y - front_h * level_norm;
                points.push(Vec2::new(px, py));
            }

            let ridge_color = colors.spectrum_color_for_depth(rev_idx, slice_count);
            let width = if rev_idx == 0 { 2.2 } else { 1.4 };
            let opacity = (0.96 - depth_norm * 0.34).clamp(0.45, 0.98);
            cmds.push(Draw2dCommand::Polyline {
                points,
                color: AcousticFloorplanColors::draw2d(ridge_color),
                width,
                closed: false,
                opacity,
            });
        }
    }

    cmds.len().saturating_sub(start_len)
}

pub fn push_telemetry_commands(
    state: &AcousticRoomFloorplanState,
    layout: &FloorplanLayoutMetrics,
    colors: &AcousticFloorplanColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let card = layout.telemetry_card_rect;
    if card.size.x <= 1.0 || card.size.y <= 1.0 {
        return 0;
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: AcousticFloorplanColors::draw2d(colors.card_bg),
        stroke: AcousticFloorplanColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 12.0, card.origin.y + 8.0, 160.0, 16.0),
        COPY_SUBTITLE_TELEMETRY,
        11.5,
        AcousticFloorplanColors::draw2d(colors.text_primary),
    ));

    let badge_text = format!(
        "{} {} · {} {}",
        COPY_TELEMETRY_RT60,
        format_rt60_readout(state.telemetry.effective_rt60_mid_s),
        COPY_TELEMETRY_RAYS,
        state.telemetry.active_ray_count
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            (card.origin.x + card.size.x - 220.0).max(card.origin.x + 170.0),
            card.origin.y + 8.0,
            208.0,
            16.0,
        ),
        badge_text,
        10.0,
        AcousticFloorplanColors::draw2d(colors.text_secondary),
    ));

    let bar_x = card.origin.x + 104.0;
    let bar_w = (card.size.x - 188.0).max(60.0);
    let bar_h = 16.0;

    push_single_energy_meter(
        COPY_TELEMETRY_EARLY,
        state.telemetry.early_rms_db,
        state.telemetry.early_peak_db,
        card.origin.x + 12.0,
        bar_x,
        card.origin.y + 36.0,
        bar_w,
        bar_h,
        colors,
        cmds,
    );

    push_single_energy_meter(
        COPY_TELEMETRY_LATE,
        state.telemetry.late_rms_db,
        state.telemetry.late_peak_db,
        card.origin.x + 12.0,
        bar_x,
        card.origin.y + 66.0,
        bar_w,
        bar_h,
        colors,
        cmds,
    );

    cmds.len().saturating_sub(start_len)
}

#[allow(clippy::too_many_arguments)]
fn push_single_energy_meter(
    label: &str,
    rms_db: f32,
    peak_db: f32,
    label_x: f32,
    bar_x: f32,
    row_y: f32,
    bar_w: f32,
    bar_h: f32,
    colors: &AcousticFloorplanColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::text(
        Rect::new(label_x, row_y + 1.0, 88.0, 15.0),
        label,
        10.0,
        AcousticFloorplanColors::draw2d(colors.text_primary),
    ));

    let track_rect = Rect::new(bar_x, row_y, bar_w, bar_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track_rect,
        radii: [4.0; 4],
        fill: AcousticFloorplanColors::draw2d(colors.meter_track),
        stroke: AcousticFloorplanColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let safe_rms = if rms_db.is_finite() {
        rms_db.clamp(-60.0, 0.0)
    } else {
        -60.0
    };
    let safe_peak = if peak_db.is_finite() {
        peak_db.clamp(-60.0, 0.0)
    } else {
        -60.0
    };
    let rms_norm = (safe_rms + 60.0) / 60.0;
    let peak_norm = (safe_peak + 60.0) / 60.0;
    let fill_w = (bar_w * rms_norm).max(2.0);
    let fill_color = colors.meter_color_for_db(safe_rms);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, row_y, fill_w, bar_h),
        radii: [4.0; 4],
        fill: AcousticFloorplanColors::draw2d(fill_color),
        stroke: AcousticFloorplanColors::draw2d(fill_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let peak_x = bar_x + bar_w * peak_norm;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(peak_x, row_y + 1.0),
        end: Vec2::new(peak_x, row_y + bar_h - 1.0),
        color: AcousticFloorplanColors::draw2d(colors.meter_peak),
        width: 2.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(bar_x + bar_w + 8.0, row_y + 1.0, 68.0, 15.0),
        format_db_readout(safe_rms),
        10.0,
        AcousticFloorplanColors::draw2d(colors.text_secondary),
    ));
}
