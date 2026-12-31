use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_comping_ui::clean_markers::draw_clean_markers;
use crate::views::vocal_comping_ui::copy::{
    COPY_BTN_REDO, COPY_BTN_UNDO, COPY_BUDGET_BADGE, COPY_FOOTER_HINT, COPY_PANEL_TITLE,
    audition_mode_label, format_linked_tracks_badge,
};
use crate::views::vocal_comping_ui::model::{
    AUDITION_MODE_COUNT, BOUNDARY_HIT_TOLERANCE_PX, Draw2dList, MAX_CLEAN_GAIN_DB,
    MAX_VISIBLE_CLEAN_MARKERS, MAX_VISIBLE_CROSSFADES, MAX_VISIBLE_TAKE_LANES, MIN_CLEAN_GAIN_DB,
    VOCAL_COMPING_MAX_PRIMITIVES, VocalCompingCanvasInput, VocalCompingLayout,
    VocalCompingRenderStats, VocalCompingUiAction, rect_contains, sanitize_gain_db, sanitize_ratio,
};
use crate::views::vocal_comping_ui::palette::VocalCompingPalette;
use crate::views::vocal_comping_ui::swipe_lanes::{draw_comp_track, draw_take_lanes};

pub struct VocalCompingCanvas;

impl VocalCompingCanvas {
    #[must_use]
    pub fn build_draw_list(
        input: &VocalCompingCanvasInput,
        viewport: Rect,
        theme_id: DawThemeId,
    ) -> Draw2dList {
        let (list, _) = Self::build_draw_list_with_stats(input, viewport, theme_id);
        list
    }

    #[must_use]
    pub fn build_draw_list_with_stats(
        input: &VocalCompingCanvasInput,
        viewport: Rect,
        theme_id: DawThemeId,
    ) -> (Draw2dList, VocalCompingRenderStats) {
        let layout = VocalCompingLayout::from_viewport(viewport, input.take_lanes.len());
        let palette = VocalCompingPalette::for_theme(theme_id);
        let mut list = Draw2dList::with_capacity(VOCAL_COMPING_MAX_PRIMITIVES);
        let mut stats = VocalCompingRenderStats::default();

        let _ = list.push_checked(Draw2dCommand::RoundedRect {
            rect: layout.viewport,
            radii: [6.0; 4],
            fill: VocalCompingPalette::draw2d(palette.panel_bg),
            stroke: VocalCompingPalette::draw2d(palette.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        draw_header(input, &layout, &palette, &mut list);
        draw_comp_track(input, &layout, &palette, &mut list, &mut stats);
        draw_take_lanes(input, &layout, &palette, &mut list, &mut stats);
        draw_clean_markers(input, &layout, &palette, &mut list, &mut stats);
        draw_footer(&layout, &palette, &mut list);

        stats.total_primitives = list.primitive_count();
        (list, stats)
    }

    #[must_use]
    pub fn handle_pointer_drag(
        input: &VocalCompingCanvasInput,
        viewport: Rect,
        start_pt: Vec2,
        current_pt: Vec2,
    ) -> Option<VocalCompingUiAction> {
        if !start_pt.x.is_finite()
            || !start_pt.y.is_finite()
            || !current_pt.x.is_finite()
            || !current_pt.y.is_finite()
        {
            return None;
        }
        let layout = VocalCompingLayout::from_viewport(viewport, input.take_lanes.len());

        if rect_contains(layout.clean_lane_rect, start_pt) {
            let start_ratio = layout.x_to_ratio(start_pt.x);
            for marker in input.clean_markers.iter().take(MAX_VISIBLE_CLEAN_MARKERS) {
                let s = sanitize_ratio(marker.start_ratio);
                let e = sanitize_ratio(marker.end_ratio);
                if start_ratio >= s && start_ratio <= e {
                    let dy = start_pt.y - current_pt.y;
                    if dy.abs() <= 2.0 {
                        return Some(VocalCompingUiAction::ToggleSegmentBypass {
                            segment_id: marker.segment_id,
                        });
                    }
                    let delta_db = dy * 0.45;
                    let new_gain_db = sanitize_gain_db(marker.gain_db + delta_db)
                        .clamp(MIN_CLEAN_GAIN_DB, MAX_CLEAN_GAIN_DB);
                    return Some(VocalCompingUiAction::AdjustSegmentGain {
                        segment_id: marker.segment_id,
                        new_gain_db,
                    });
                }
            }
            return None;
        }

        if let Some(boundary_hit) = hit_test_boundary(input, &layout, start_pt) {
            let new_ratio = layout.x_to_ratio(current_pt.x);
            return Some(VocalCompingUiAction::DragBoundary {
                region_id: boundary_hit.0,
                is_right_edge: boundary_hit.1,
                new_ratio,
            });
        }

        for (vis_idx, lane) in input
            .take_lanes
            .iter()
            .take(MAX_VISIBLE_TAKE_LANES)
            .enumerate()
        {
            let lane_r = layout.lane_rect(vis_idx);
            if rect_contains(lane_r, start_pt) && start_pt.x >= layout.timeline_x {
                let r0 = layout.x_to_ratio(start_pt.x);
                let r1 = layout.x_to_ratio(current_pt.x);
                let (lo, hi) = if r0 <= r1 { (r0, r1) } else { (r1, r0) };
                if hi - lo > 0.005 {
                    return Some(VocalCompingUiAction::SwipeRange {
                        take_lane_index: lane.lane_index,
                        start_ratio: lo,
                        end_ratio: hi,
                    });
                }
            }
        }

        Self::hit_test_toolbar(input, &layout, start_pt)
    }

    #[must_use]
    pub fn hit_test_click(
        input: &VocalCompingCanvasInput,
        viewport: Rect,
        pointer: Vec2,
    ) -> Option<VocalCompingUiAction> {
        if !pointer.x.is_finite() || !pointer.y.is_finite() {
            return None;
        }
        let layout = VocalCompingLayout::from_viewport(viewport, input.take_lanes.len());

        if let Some(action) = Self::hit_test_toolbar(input, &layout, pointer) {
            return Some(action);
        }

        if rect_contains(layout.clean_lane_rect, pointer) {
            let ratio = layout.x_to_ratio(pointer.x);
            for marker in input.clean_markers.iter().take(MAX_VISIBLE_CLEAN_MARKERS) {
                let s = sanitize_ratio(marker.start_ratio);
                let e = sanitize_ratio(marker.end_ratio);
                if ratio >= s && ratio <= e {
                    return Some(VocalCompingUiAction::ToggleSegmentBypass {
                        segment_id: marker.segment_id,
                    });
                }
            }
        }

        None
    }

    fn hit_test_toolbar(
        input: &VocalCompingCanvasInput,
        layout: &VocalCompingLayout,
        pointer: Vec2,
    ) -> Option<VocalCompingUiAction> {
        if rect_contains(layout.undo_btn_rect, pointer) && input.can_undo {
            return Some(VocalCompingUiAction::Undo);
        }
        if rect_contains(layout.redo_btn_rect, pointer) && input.can_redo {
            return Some(VocalCompingUiAction::Redo);
        }
        for (idx, rect) in layout.audition_btn_rects.iter().enumerate() {
            if rect_contains(*rect, pointer) && idx < AUDITION_MODE_COUNT {
                return Some(VocalCompingUiAction::SwitchAuditionMode(idx));
            }
        }
        None
    }
}

fn hit_test_boundary(
    input: &VocalCompingCanvasInput,
    layout: &VocalCompingLayout,
    pointer: Vec2,
) -> Option<(u64, bool)> {
    let in_vertical = pointer.y >= layout.comp_track_rect.origin.y
        && pointer.y <= layout.lanes_area_rect.origin.y + layout.lanes_area_rect.size.y;
    if !in_vertical {
        return None;
    }

    let mut best: Option<(f32, u64, bool)> = None;
    for region in input.active_regions.iter().take(MAX_VISIBLE_CROSSFADES) {
        let left_x = layout.ratio_to_x(region.start_ratio);
        let left_dist = (pointer.x - left_x).abs();
        if left_dist <= BOUNDARY_HIT_TOLERANCE_PX && best.is_none_or(|(d, _, _)| left_dist < d) {
            best = Some((left_dist, region.region_id, false));
        }
        let right_x = layout.ratio_to_x(region.end_ratio);
        let right_dist = (pointer.x - right_x).abs();
        if right_dist <= BOUNDARY_HIT_TOLERANCE_PX && best.is_none_or(|(d, _, _)| right_dist < d) {
            best = Some((right_dist, region.region_id, true));
        }
    }

    best.map(|(_, id, is_right)| (id, is_right))
}

fn draw_header(
    input: &VocalCompingCanvasInput,
    layout: &VocalCompingLayout,
    palette: &VocalCompingPalette,
    list: &mut Draw2dList,
) {
    let h = layout.header_rect;
    let _ = list.push_checked(Draw2dCommand::RoundedRect {
        rect: h,
        radii: [5.0; 4],
        fill: VocalCompingPalette::draw2d(palette.card_bg),
        stroke: VocalCompingPalette::draw2d(palette.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let _ = list.push_checked(Draw2dCommand::text(
        Rect::new(h.origin.x + 10.0, h.origin.y + 4.0, 128.0, 16.0),
        COPY_PANEL_TITLE.to_owned(),
        12.5,
        VocalCompingPalette::draw2d(palette.text_primary),
    ));
    let sub = if input.group_name.is_empty() {
        format_linked_tracks_badge(input.linked_tracks_count)
    } else {
        format!(
            "{} · {}",
            input.group_name,
            format_linked_tracks_badge(input.linked_tracks_count)
        )
    };
    let _ = list.push_checked(Draw2dCommand::text(
        Rect::new(h.origin.x + 10.0, h.origin.y + 20.0, 190.0, 14.0),
        sub,
        9.5,
        VocalCompingPalette::draw2d(palette.text_secondary),
    ));

    let active_mode = input.audition_mode_index.min(AUDITION_MODE_COUNT - 1);
    for (idx, btn) in layout.audition_btn_rects.iter().enumerate() {
        let is_active = idx == active_mode;
        let _ = list.push_checked(Draw2dCommand::RoundedRect {
            rect: *btn,
            radii: [4.0; 4],
            fill: VocalCompingPalette::draw2d(if is_active {
                palette.accent_primary
            } else {
                palette.panel_bg
            }),
            stroke: VocalCompingPalette::draw2d(if is_active {
                palette.selection_border
            } else {
                palette.control_border
            }),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        let _ = list.push_checked(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 4.0,
                btn.origin.y + 5.0,
                btn.size.x - 8.0,
                14.0,
            ),
            audition_mode_label(idx).to_owned(),
            9.5,
            VocalCompingPalette::draw2d(if is_active {
                palette.text_on_accent
            } else {
                palette.text_primary
            }),
        ));
    }

    draw_action_button(
        layout.undo_btn_rect,
        COPY_BTN_UNDO,
        input.can_undo,
        palette,
        list,
    );
    draw_action_button(
        layout.redo_btn_rect,
        COPY_BTN_REDO,
        input.can_redo,
        palette,
        list,
    );
}

fn draw_action_button(
    rect: Rect,
    label: &str,
    enabled: bool,
    palette: &VocalCompingPalette,
    list: &mut Draw2dList,
) {
    let _ = list.push_checked(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: VocalCompingPalette::draw2d(palette.panel_bg),
        stroke: VocalCompingPalette::draw2d(if enabled {
            palette.control_border
        } else {
            palette.border_subtle
        }),
        stroke_width: 0.9,
        opacity: if enabled { 1.0 } else { 0.5 },
    });
    let _ = list.push_checked(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 4.0,
            rect.origin.y + 5.0,
            rect.size.x - 8.0,
            14.0,
        ),
        label.to_owned(),
        10.0,
        VocalCompingPalette::draw2d(if enabled {
            palette.text_primary
        } else {
            palette.text_disabled
        }),
    ));
}

fn draw_footer(layout: &VocalCompingLayout, palette: &VocalCompingPalette, list: &mut Draw2dList) {
    let f = layout.footer_rect;
    let _ = list.push_checked(Draw2dCommand::RoundedRect {
        rect: f,
        radii: [4.0; 4],
        fill: VocalCompingPalette::draw2d(palette.card_bg),
        stroke: VocalCompingPalette::draw2d(palette.border_subtle),
        stroke_width: 0.75,
        opacity: 1.0,
    });
    let _ = list.push_checked(Draw2dCommand::text(
        Rect::new(
            f.origin.x + 10.0,
            f.origin.y + 4.0,
            (f.size.x - 110.0).max(80.0),
            14.0,
        ),
        COPY_FOOTER_HINT.to_owned(),
        9.5,
        VocalCompingPalette::draw2d(palette.text_secondary),
    ));
    let _ = list.push_checked(Draw2dCommand::text(
        Rect::new(f.origin.x + f.size.x - 94.0, f.origin.y + 4.0, 86.0, 14.0),
        COPY_BUDGET_BADGE.to_owned(),
        9.5,
        VocalCompingPalette::draw2d(palette.status_ready),
    ));
}
