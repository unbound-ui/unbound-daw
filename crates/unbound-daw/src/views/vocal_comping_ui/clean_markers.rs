use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::vocal_comping_ui::copy::{
    COPY_BREATH_LABEL, COPY_CLEAN_LANE_TITLE, COPY_EMPTY_MARKERS, COPY_SIBILANCE_LABEL,
};
use crate::views::vocal_comping_ui::model::{
    Draw2dList, MAX_CLEAN_GAIN_DB, MAX_VISIBLE_CLEAN_MARKERS, MIN_CLEAN_GAIN_DB,
    VocalCompingCanvasInput, VocalCompingLayout, VocalCompingRenderStats, sanitize_gain_db,
    sanitize_ratio,
};
use crate::views::vocal_comping_ui::palette::VocalCompingPalette;

pub fn draw_clean_markers(
    input: &VocalCompingCanvasInput,
    layout: &VocalCompingLayout,
    palette: &VocalCompingPalette,
    list: &mut Draw2dList,
    stats: &mut VocalCompingRenderStats,
) {
    let r = layout.clean_lane_rect;
    let _ = list.push_checked(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [5.0; 4],
        fill: VocalCompingPalette::draw2d(palette.card_bg),
        stroke: VocalCompingPalette::draw2d(palette.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let _ = list.push_checked(Draw2dCommand::text(
        Rect::new(
            r.origin.x + 8.0,
            r.origin.y + 4.0,
            layout.track_header_width - 12.0,
            15.0,
        ),
        COPY_CLEAN_LANE_TITLE.to_owned(),
        10.5,
        VocalCompingPalette::draw2d(palette.text_primary),
    ));
    let _ = list.push_checked(Draw2dCommand::text(
        Rect::new(
            r.origin.x + 8.0,
            r.origin.y + 20.0,
            layout.track_header_width - 12.0,
            14.0,
        ),
        format!("{COPY_BREATH_LABEL} · {COPY_SIBILANCE_LABEL}"),
        9.0,
        VocalCompingPalette::draw2d(palette.text_secondary),
    ));

    if input.clean_markers.is_empty() {
        let _ = list.push_checked(Draw2dCommand::text(
            Rect::new(
                layout.timeline_x + 8.0,
                r.origin.y + 10.0,
                layout.timeline_width - 16.0,
                16.0,
            ),
            COPY_EMPTY_MARKERS.to_owned(),
            10.5,
            VocalCompingPalette::draw2d(palette.text_disabled),
        ));
        return;
    }

    let gain_span = MAX_CLEAN_GAIN_DB - MIN_CLEAN_GAIN_DB;
    for marker in input.clean_markers.iter().take(MAX_VISIBLE_CLEAN_MARKERS) {
        let start_r = sanitize_ratio(marker.start_ratio);
        let end_r = sanitize_ratio(marker.end_ratio);
        if end_r <= start_r {
            continue;
        }
        let x0 = layout.ratio_to_x(start_r);
        let x1 = layout.ratio_to_x(end_r);
        let marker_w = (x1 - x0).max(4.0);
        let marker_rect = Rect::new(x0, r.origin.y + 4.0, marker_w, (r.size.y - 8.0).max(10.0));

        let (fill, border) = if marker.bypassed {
            (palette.bypassed_fill, palette.border_subtle)
        } else if marker.is_sibilance {
            (palette.sibilance_fill, palette.sibilance_border)
        } else {
            (palette.breath_fill, palette.breath_border)
        };

        if !list.push_checked(Draw2dCommand::RoundedRect {
            rect: marker_rect,
            radii: [3.0; 4],
            fill: VocalCompingPalette::draw2d(fill),
            stroke: VocalCompingPalette::draw2d(border),
            stroke_width: 0.9,
            opacity: if marker.bypassed { 0.45 } else { 0.9 },
        }) {
            stats.truncated_by_budget = true;
            return;
        }

        let gain_norm = if gain_span > 0.0 {
            ((sanitize_gain_db(marker.gain_db) - MIN_CLEAN_GAIN_DB) / gain_span).clamp(0.0, 1.0)
        } else {
            0.5
        };
        let handle_y = marker_rect.origin.y + marker_rect.size.y
            - gain_norm * (marker_rect.size.y - 4.0)
            - 2.0;
        if !list.push_checked(Draw2dCommand::Line {
            start: Vec2::new(marker_rect.origin.x + 1.0, handle_y),
            end: Vec2::new(marker_rect.origin.x + marker_rect.size.x - 1.0, handle_y),
            color: VocalCompingPalette::draw2d(border),
            width: 2.0,
            opacity: if marker.bypassed { 0.4 } else { 1.0 },
        }) {
            stats.truncated_by_budget = true;
            return;
        }

        stats.rendered_markers = stats.rendered_markers.saturating_add(1);
    }
}
