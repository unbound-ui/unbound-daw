use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_comping_ui::copy::{
    UI_COPY_CATALOG, format_fade_ms, format_gain_db, format_lane_label, format_linked_tracks_badge,
};
use crate::views::vocal_comping_ui::model::{
    BOUNDARY_HIT_TOLERANCE_PX, MAX_CLEAN_GAIN_DB, MIN_CLEAN_GAIN_DB, VOCAL_COMPING_MAX_PRIMITIVES,
    VocalCompingLayout, VocalCompingUiAction, demo_full_load_input,
};
use crate::views::vocal_comping_ui::palette::VocalCompingPalette;
use crate::views::vocal_comping_ui::render::VocalCompingCanvas;
use crate::views::vocal_comping_ui::swipe_lanes::{equal_power_fade_in, equal_power_fade_out};

#[test]
fn full_load_respects_primitive_budget() {
    let input = demo_full_load_input();
    let viewport = Rect::new(0.0, 0.0, 1280.0, 480.0);
    let (list, stats) =
        VocalCompingCanvas::build_draw_list_with_stats(&input, viewport, DawThemeId::Dark);
    assert!(list.primitive_count() <= VOCAL_COMPING_MAX_PRIMITIVES);
    assert_eq!(list.primitive_count(), stats.total_primitives);
    assert!(!stats.truncated_by_budget);
    assert_eq!(stats.rendered_lanes, 6);
    assert_eq!(stats.rendered_regions, 16);
    assert!(stats.rendered_crossfades >= 15);
    assert_eq!(stats.rendered_markers, 32);
}

#[test]
fn all_four_themes_render_distinct_palettes() {
    let input = demo_full_load_input();
    let viewport = Rect::new(0.0, 0.0, 1024.0, 420.0);
    let mut bgs = Vec::new();
    for theme in DawThemeId::ALL {
        let palette = VocalCompingPalette::for_theme(theme);
        bgs.push(palette.panel_bg);
        let list = VocalCompingCanvas::build_draw_list(&input, viewport, theme);
        assert!(list.primitive_count() > 0);
        assert!(list.primitive_count() <= VOCAL_COMPING_MAX_PRIMITIVES);
    }
    assert_ne!(bgs[0], bgs[1]);
    assert_ne!(bgs[0], bgs[2]);
    assert_ne!(bgs[0], bgs[3]);
    assert_ne!(bgs[1], bgs[2]);
}

#[test]
fn toolbar_audition_mode_and_undo_redo_hit_tests() {
    let mut input = demo_full_load_input();
    let viewport = Rect::new(0.0, 0.0, 1280.0, 480.0);
    let layout = VocalCompingLayout::from_viewport(viewport, input.take_lanes.len());

    let mode_btn = layout.audition_btn_rects[2];
    let mode_pt = Vec2::new(
        mode_btn.origin.x + mode_btn.size.x * 0.5,
        mode_btn.origin.y + mode_btn.size.y * 0.5,
    );
    assert_eq!(
        VocalCompingCanvas::hit_test_click(&input, viewport, mode_pt),
        Some(VocalCompingUiAction::SwitchAuditionMode(2))
    );

    let undo_pt = Vec2::new(
        layout.undo_btn_rect.origin.x + 8.0,
        layout.undo_btn_rect.origin.y + 8.0,
    );
    let redo_pt = Vec2::new(
        layout.redo_btn_rect.origin.x + 8.0,
        layout.redo_btn_rect.origin.y + 8.0,
    );
    assert_eq!(
        VocalCompingCanvas::hit_test_click(&input, viewport, undo_pt),
        Some(VocalCompingUiAction::Undo)
    );
    assert_eq!(
        VocalCompingCanvas::hit_test_click(&input, viewport, redo_pt),
        Some(VocalCompingUiAction::Redo)
    );

    input.can_undo = false;
    input.can_redo = false;
    assert_eq!(
        VocalCompingCanvas::hit_test_click(&input, viewport, undo_pt),
        None
    );
    assert_eq!(
        VocalCompingCanvas::hit_test_click(&input, viewport, redo_pt),
        None
    );
}

#[test]
fn swipe_drag_in_lane_returns_clamped_range() {
    let mut input = demo_full_load_input();
    input.active_regions.clear();
    let viewport = Rect::new(0.0, 0.0, 1280.0, 480.0);
    let layout = VocalCompingLayout::from_viewport(viewport, input.take_lanes.len());
    let lane_r = layout.lane_rect(1);
    let start = Vec2::new(
        layout.ratio_to_x(0.25),
        lane_r.origin.y + lane_r.size.y * 0.5,
    );
    let end = Vec2::new(
        layout.ratio_to_x(0.65),
        lane_r.origin.y + lane_r.size.y * 0.5,
    );

    let action = VocalCompingCanvas::handle_pointer_drag(&input, viewport, start, end);
    match action {
        Some(VocalCompingUiAction::SwipeRange {
            take_lane_index,
            start_ratio,
            end_ratio,
        }) => {
            assert_eq!(take_lane_index, 1);
            assert!((start_ratio - 0.25).abs() < 0.01);
            assert!((end_ratio - 0.65).abs() < 0.01);
        }
        other => assert!(other.is_some()),
    }
}

#[test]
fn boundary_drag_respects_hit_tolerance() {
    let input = demo_full_load_input();
    let viewport = Rect::new(0.0, 0.0, 1280.0, 480.0);
    let layout = VocalCompingLayout::from_viewport(viewport, input.take_lanes.len());
    let target = input.active_regions[0];
    let edge_x = layout.ratio_to_x(target.end_ratio);
    let start = Vec2::new(
        edge_x + (BOUNDARY_HIT_TOLERANCE_PX * 0.5),
        layout.comp_track_rect.origin.y + 10.0,
    );
    let current = Vec2::new(layout.ratio_to_x(0.12), start.y);

    let action = VocalCompingCanvas::handle_pointer_drag(&input, viewport, start, current);
    assert!(matches!(
        action,
        Some(VocalCompingUiAction::DragBoundary { .. })
    ));
}

#[test]
fn clean_marker_vertical_drag_adjusts_and_clamps_gain() {
    let input = demo_full_load_input();
    let viewport = Rect::new(0.0, 0.0, 1280.0, 480.0);
    let layout = VocalCompingLayout::from_viewport(viewport, input.take_lanes.len());
    let marker = input.clean_markers[0];
    let mid_r = (marker.start_ratio + marker.end_ratio) * 0.5;
    let start = Vec2::new(
        layout.ratio_to_x(mid_r),
        layout.clean_lane_rect.origin.y + layout.clean_lane_rect.size.y * 0.5,
    );
    let drag_up = Vec2::new(start.x, start.y - 200.0);
    let action_up = VocalCompingCanvas::handle_pointer_drag(&input, viewport, start, drag_up);
    match action_up {
        Some(VocalCompingUiAction::AdjustSegmentGain {
            segment_id,
            new_gain_db,
        }) => {
            assert_eq!(segment_id, marker.segment_id);
            assert!((new_gain_db - MAX_CLEAN_GAIN_DB).abs() < 0.01);
        }
        _ => assert!(matches!(
            action_up,
            Some(VocalCompingUiAction::AdjustSegmentGain { .. })
        )),
    }

    let drag_down = Vec2::new(start.x, start.y + 200.0);
    let action_down = VocalCompingCanvas::handle_pointer_drag(&input, viewport, start, drag_down);
    match action_down {
        Some(VocalCompingUiAction::AdjustSegmentGain { new_gain_db, .. }) => {
            assert!((new_gain_db - MIN_CLEAN_GAIN_DB).abs() < 0.01);
        }
        _ => assert!(matches!(
            action_down,
            Some(VocalCompingUiAction::AdjustSegmentGain { .. })
        )),
    }
}

#[test]
fn clean_marker_click_toggles_bypass() {
    let input = demo_full_load_input();
    let viewport = Rect::new(0.0, 0.0, 1280.0, 480.0);
    let layout = VocalCompingLayout::from_viewport(viewport, input.take_lanes.len());
    let marker = input.clean_markers[1];
    let pt = Vec2::new(
        layout.ratio_to_x((marker.start_ratio + marker.end_ratio) * 0.5),
        layout.clean_lane_rect.origin.y + 12.0,
    );
    assert_eq!(
        VocalCompingCanvas::hit_test_click(&input, viewport, pt),
        Some(VocalCompingUiAction::ToggleSegmentBypass {
            segment_id: marker.segment_id,
        })
    );
}

#[test]
fn equal_power_crossfade_identity_holds() {
    for step in 0..=10 {
        let u = step as f32 / 10.0;
        let w_out = equal_power_fade_out(u);
        let w_in = equal_power_fade_in(u);
        let power = w_out * w_out + w_in * w_in;
        assert!((power - 1.0).abs() <= 1e-5);
    }
}

#[test]
fn non_finite_and_tiny_viewports_converge_safely() {
    let input = demo_full_load_input();
    let nan_vp = Rect::new(f32::NAN, f32::INFINITY, -50.0, f32::NAN);
    let list = VocalCompingCanvas::build_draw_list(&input, nan_vp, DawThemeId::Light);
    assert!(list.primitive_count() > 0);
    assert!(list.primitive_count() <= VOCAL_COMPING_MAX_PRIMITIVES);
    assert_eq!(
        VocalCompingCanvas::hit_test_click(&input, nan_vp, Vec2::new(f32::NAN, 10.0)),
        None
    );
}

#[test]
fn copy_catalog_is_simplified_chinese_and_clean() {
    assert!(UI_COPY_CATALOG.len() >= 18);
    for text in UI_COPY_CATALOG {
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        assert!(!text.contains("TODO"));
        assert!(!text.contains("TBD"));
    }
    assert!(format_gain_db(-12.0).contains("分贝"));
    assert!(format_fade_ms(10.0).contains("毫秒"));
    assert!(format_lane_label(0).contains("录音"));
    assert!(format_linked_tracks_badge(3).contains("联动"));
}

#[test]
fn empty_input_renders_cleanly_within_budget() {
    let mut input = demo_full_load_input();
    input.take_lanes.clear();
    input.active_regions.clear();
    input.clean_markers.clear();
    let (list, stats) = VocalCompingCanvas::build_draw_list_with_stats(
        &input,
        Rect::new(0.0, 0.0, 960.0, 360.0),
        DawThemeId::WarmAnalog,
    );
    assert!(list.primitive_count() > 0);
    assert!(list.primitive_count() <= VOCAL_COMPING_MAX_PRIMITIVES);
    assert_eq!(stats.rendered_lanes, 0);
    assert_eq!(stats.rendered_markers, 0);
}

#[test]
fn source_hygiene_redlines_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/vocal_comping_ui");
    let forbidden = [
        concat!("un", "safe"),
        concat!("ext", "ern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("Draw2dColor::", "Rgba"),
        concat!(".un", "wrap("),
        concat!(".exp", "ect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
        concat!("/", "/"),
        concat!("/", "*"),
    ];
    let entries = std::fs::read_dir(&dir);
    assert!(entries.is_ok());
    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            if let Ok(content) = std::fs::read_to_string(&path) {
                for token in forbidden {
                    assert!(
                        !content.contains(token),
                        "forbidden token detected in {:?}",
                        path
                    );
                }
            }
        }
    }
}
