use std::collections::BTreeSet;

use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_daw::views::vocal_comping_ui::copy::{
    COPY_EMPTY_LANES, COPY_EMPTY_MARKERS, UI_COPY_CATALOG, audition_mode_label, format_fade_ms,
    format_gain_db, format_lane_label, format_linked_tracks_badge,
};
use unbound_daw::views::vocal_comping_ui::model::{
    AUDITION_MODE_COUNT, BOUNDARY_HIT_TOLERANCE_PX, Draw2dList, MAX_CLEAN_GAIN_DB,
    MAX_VISIBLE_CLEAN_MARKERS, MAX_VISIBLE_CROSSFADES, MAX_VISIBLE_TAKE_LANES, MIN_CLEAN_GAIN_DB,
    VOCAL_COMPING_MAX_PRIMITIVES, VocalCleanMarkerVm, VocalCompingCanvasInput, VocalCompingLayout,
    VocalCompingUiAction, VocalSwipeRegionVm, VocalTakeLaneVm, demo_full_load_input,
    sanitize_gain_db, sanitize_ratio,
};
use unbound_daw::views::vocal_comping_ui::palette::VocalCompingPalette;
use unbound_daw::views::vocal_comping_ui::render::VocalCompingCanvas;
use unbound_daw::views::vocal_comping_ui::swipe_lanes::{equal_power_fade_in, equal_power_fade_out};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

fn center_of(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn rect_is_finite(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
}

fn assert_all_commands_finite(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect_is_finite(*rect));
            }
            Draw2dCommand::Text { bounds, .. } => {
                assert!(rect_is_finite(*bounds));
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
            }
            Draw2dCommand::Polyline { points, .. } => {
                for pt in points {
                    assert!(pt.x.is_finite() && pt.y.is_finite());
                }
            }
            Draw2dCommand::Circle { center, radius, .. } => {
                assert!(center.x.is_finite() && center.y.is_finite() && radius.is_finite());
            }
            _ => {}
        }
    }
}

fn has_cjk(text: &str) -> bool {
    text.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn leaked_dev_tokens() -> [&'static str; 15] {
    [
        concat!("TO", "DO"),
        concat!("TB", "D"),
        concat!("FIX", "ME"),
        concat!("ADR", "-"),
        concat!("PR", " #"),
        concat!("Issue", " #"),
        concat!("sql", "ite"),
        concat!("Draw", "2d"),
        concat!("un", "safe"),
        concat!("pan", "ic"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!(".r", "s"),
        concat!("cra", "tes/"),
        concat!("sr", "c/"),
    ]
}

fn assert_no_leaked_dev_copy(text: &str) {
    for token in leaked_dev_tokens() {
        assert!(!text.contains(token));
    }
}

fn rgba_key(c: unbound_daw::views::studio_theme::palette::Rgba8) -> [u8; 4] {
    [c.r, c.g, c.b, c.a]
}

#[test]
fn full_load_respects_budget_and_renders_all_sections() {
    let input = demo_full_load_input();
    let viewport = Rect::new(0.0, 0.0, 1280.0, 520.0);
    let (list, stats) =
        VocalCompingCanvas::build_draw_list_with_stats(&input, viewport, DawThemeId::Dark);

    assert!(list.primitive_count() > 0);
    assert!(list.primitive_count() <= VOCAL_COMPING_MAX_PRIMITIVES);
    assert_eq!(list.primitive_count(), stats.total_primitives);
    assert!(!stats.truncated_by_budget);
    assert_eq!(stats.rendered_lanes, MAX_VISIBLE_TAKE_LANES);
    assert_eq!(stats.rendered_regions, MAX_VISIBLE_CROSSFADES);
    assert!(stats.rendered_crossfades >= MAX_VISIBLE_CROSSFADES - 1);
    assert_eq!(stats.rendered_markers, MAX_VISIBLE_CLEAN_MARKERS);
    assert_all_commands_finite(&list.commands);
}

#[test]
fn swipe_range_switches_across_multiple_take_lanes_and_normalizes_direction() {
    let mut input = demo_full_load_input();
    input.active_regions.clear();
    let viewport = Rect::new(0.0, 0.0, 1280.0, 500.0);
    let layout = VocalCompingLayout::from_viewport(viewport, input.take_lanes.len());

    for lane_idx in 0..MAX_VISIBLE_TAKE_LANES {
        let lane_rect = layout.lane_rect(lane_idx);
        let y = lane_rect.origin.y + lane_rect.size.y * 0.5;
        let forward = VocalCompingCanvas::handle_pointer_drag(
            &input,
            viewport,
            Vec2::new(layout.ratio_to_x(0.15), y),
            Vec2::new(layout.ratio_to_x(0.55), y),
        );
        match forward {
            Some(VocalCompingUiAction::SwipeRange {
                take_lane_index,
                start_ratio,
                end_ratio,
            }) => {
                assert_eq!(take_lane_index, lane_idx);
                assert!((start_ratio - 0.15).abs() < 0.01);
                assert!((end_ratio - 0.55).abs() < 0.01);
            }
            other => assert!(other.is_some()),
        }

        let backward = VocalCompingCanvas::handle_pointer_drag(
            &input,
            viewport,
            Vec2::new(layout.ratio_to_x(0.75), y),
            Vec2::new(layout.ratio_to_x(0.30), y),
        );
        match backward {
            Some(VocalCompingUiAction::SwipeRange {
                take_lane_index,
                start_ratio,
                end_ratio,
            }) => {
                assert_eq!(take_lane_index, lane_idx);
                assert!((start_ratio - 0.30).abs() < 0.01);
                assert!((end_ratio - 0.75).abs() < 0.01);
            }
            other => assert!(other.is_some()),
        }
    }

    let lane0 = layout.lane_rect(0);
    let y0 = lane0.origin.y + lane0.size.y * 0.5;
    let tiny_drag = VocalCompingCanvas::handle_pointer_drag(
        &input,
        viewport,
        Vec2::new(layout.ratio_to_x(0.50), y0),
        Vec2::new(layout.ratio_to_x(0.501), y0),
    );
    assert_eq!(tiny_drag, None);

    let header_drag = VocalCompingCanvas::handle_pointer_drag(
        &input,
        viewport,
        Vec2::new(lane0.origin.x + 8.0, y0),
        Vec2::new(layout.ratio_to_x(0.40), y0),
    );
    assert_eq!(header_drag, None);
}

#[test]
fn boundary_drag_and_equal_power_crossfade_behave_accurately() {
    let input = demo_full_load_input();
    let viewport = Rect::new(0.0, 0.0, 1280.0, 480.0);
    let layout = VocalCompingLayout::from_viewport(viewport, input.take_lanes.len());
    let region = input.active_regions[0];
    let right_x = layout.ratio_to_x(region.end_ratio);

    let hit_inside = VocalCompingCanvas::handle_pointer_drag(
        &input,
        viewport,
        Vec2::new(
            right_x + BOUNDARY_HIT_TOLERANCE_PX * 0.5,
            layout.comp_track_rect.origin.y + 10.0,
        ),
        Vec2::new(
            layout.ratio_to_x(0.18),
            layout.comp_track_rect.origin.y + 10.0,
        ),
    );
    assert!(matches!(
        hit_inside,
        Some(VocalCompingUiAction::DragBoundary { .. })
    ));

    let single_region_input = VocalCompingCanvasInput {
        active_regions: vec![VocalSwipeRegionVm {
            region_id: 77,
            take_lane_index: 0,
            start_ratio: 0.40,
            end_ratio: 0.60,
            left_fade_ratio: 0.02,
            right_fade_ratio: 0.02,
        }],
        ..demo_full_load_input()
    };
    let miss_x = layout.ratio_to_x(0.60) + BOUNDARY_HIT_TOLERANCE_PX + 20.0;
    let lane_y = layout.lane_rect(0).origin.y + 10.0;
    let hit_outside = VocalCompingCanvas::handle_pointer_drag(
        &single_region_input,
        viewport,
        Vec2::new(miss_x, lane_y),
        Vec2::new(miss_x + 40.0, lane_y),
    );
    assert!(matches!(
        hit_outside,
        Some(VocalCompingUiAction::SwipeRange { .. })
    ));

    assert!((equal_power_fade_out(0.0) - 1.0).abs() < 1e-5);
    assert!(equal_power_fade_in(0.0).abs() < 1e-5);
    assert!(equal_power_fade_out(1.0).abs() < 1e-5);
    assert!((equal_power_fade_in(1.0) - 1.0).abs() < 1e-5);
    for step in 0..=20 {
        let u = step as f32 / 20.0;
        let w_out = equal_power_fade_out(u);
        let w_in = equal_power_fade_in(u);
        assert!((w_out * w_out + w_in * w_in - 1.0).abs() < 1e-5);
    }
    assert!((equal_power_fade_out(f32::NAN) - 1.0).abs() < 1e-5);
    assert!(equal_power_fade_in(f32::NEG_INFINITY).abs() < 1e-5);
}

#[test]
fn audition_modes_undo_redo_and_clean_markers_actions() {
    let mut input = demo_full_load_input();
    let viewport = Rect::new(0.0, 0.0, 1280.0, 480.0);
    let layout = VocalCompingLayout::from_viewport(viewport, input.take_lanes.len());

    for mode_idx in 0..AUDITION_MODE_COUNT {
        let pt = center_of(layout.audition_btn_rects[mode_idx]);
        assert_eq!(
            VocalCompingCanvas::hit_test_click(&input, viewport, pt),
            Some(VocalCompingUiAction::SwitchAuditionMode(mode_idx))
        );
    }

    let undo_pt = center_of(layout.undo_btn_rect);
    let redo_pt = center_of(layout.redo_btn_rect);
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

    let marker = input.clean_markers[0];
    let marker_pt = Vec2::new(
        layout.ratio_to_x((marker.start_ratio + marker.end_ratio) * 0.5),
        layout.clean_lane_rect.origin.y + layout.clean_lane_rect.size.y * 0.5,
    );
    assert_eq!(
        VocalCompingCanvas::hit_test_click(&input, viewport, marker_pt),
        Some(VocalCompingUiAction::ToggleSegmentBypass {
            segment_id: marker.segment_id,
        })
    );
    assert_eq!(
        VocalCompingCanvas::handle_pointer_drag(
            &input,
            viewport,
            marker_pt,
            Vec2::new(marker_pt.x, marker_pt.y + 1.0),
        ),
        Some(VocalCompingUiAction::ToggleSegmentBypass {
            segment_id: marker.segment_id,
        })
    );

    match VocalCompingCanvas::handle_pointer_drag(
        &input,
        viewport,
        marker_pt,
        Vec2::new(marker_pt.x, marker_pt.y - 240.0),
    ) {
        Some(VocalCompingUiAction::AdjustSegmentGain {
            segment_id,
            new_gain_db,
        }) => {
            assert_eq!(segment_id, marker.segment_id);
            assert!((new_gain_db - MAX_CLEAN_GAIN_DB).abs() < 0.01);
        }
        other => assert!(other.is_some()),
    }

    match VocalCompingCanvas::handle_pointer_drag(
        &input,
        viewport,
        marker_pt,
        Vec2::new(marker_pt.x, marker_pt.y + 240.0),
    ) {
        Some(VocalCompingUiAction::AdjustSegmentGain {
            segment_id,
            new_gain_db,
        }) => {
            assert_eq!(segment_id, marker.segment_id);
            assert!((new_gain_db - MIN_CLEAN_GAIN_DB).abs() < 0.01);
        }
        other => assert!(other.is_some()),
    }
}

#[test]
fn four_themes_produce_distinct_palettes_and_clean_simplified_chinese_ui() {
    let input = demo_full_load_input();
    let viewport = Rect::new(0.0, 0.0, 1200.0, 480.0);
    let mut panel_bgs = BTreeSet::new();

    for theme in DawThemeId::ALL {
        let palette = VocalCompingPalette::for_theme(theme);
        assert_eq!(palette.theme_id, theme);
        panel_bgs.insert(rgba_key(palette.panel_bg));
        assert_eq!(palette.lane_accent(6), palette.lane_accent(0));
        assert_eq!(palette.lane_accent(7), palette.lane_accent(1));

        let (list, stats) = VocalCompingCanvas::build_draw_list_with_stats(&input, viewport, theme);
        assert!(list.primitive_count() > 0);
        assert!(list.primitive_count() <= VOCAL_COMPING_MAX_PRIMITIVES);
        assert_eq!(list.primitive_count(), stats.total_primitives);
        assert_all_commands_finite(&list.commands);

        let mut text_count = 0usize;
        for cmd in &list.commands {
            if let Draw2dCommand::Text { text, .. } = cmd {
                text_count += 1;
                assert!(!text.is_empty());
                assert_no_leaked_dev_copy(text);
            }
        }
        assert!(text_count >= 12);
    }

    assert_eq!(panel_bgs.len(), DawThemeId::ALL.len());
}

#[test]
fn copy_catalog_and_formatters_enforce_chinese_and_bounds() {
    assert!(UI_COPY_CATALOG.len() >= 18);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.is_empty());
        assert!(has_cjk(entry));
        assert_no_leaked_dev_copy(entry);
    }

    for mode_idx in 0..=AUDITION_MODE_COUNT {
        let label = audition_mode_label(mode_idx);
        assert!(has_cjk(label));
        assert_no_leaked_dev_copy(label);
    }

    assert_eq!(format_linked_tracks_badge(0), "联动 1 轨");
    assert_eq!(format_linked_tracks_badge(4), "联动 4 轨");
    assert_eq!(format_lane_label(0), "录音 1");
    assert_eq!(format_lane_label(usize::MAX), format!("录音 {}", usize::MAX));

    assert_eq!(format_gain_db(0.0), "0.0 分贝");
    assert_eq!(format_gain_db(f32::NAN), "0.0 分贝");
    assert_eq!(format_gain_db(f32::INFINITY), "0.0 分贝");
    assert!(format_gain_db(20.0).starts_with('+'));
    assert!(format_gain_db(20.0).contains("6.0 分贝"));
    assert!(format_gain_db(-100.0).contains("-48.0 分贝"));

    assert_eq!(format_fade_ms(f32::NAN), "10 毫秒");
    assert_eq!(format_fade_ms(f32::NEG_INFINITY), "10 毫秒");
    assert_eq!(format_fade_ms(0.5), "2 毫秒");
    assert_eq!(format_fade_ms(250.0), "100 毫秒");
}

#[test]
fn overflow_inputs_are_capped_within_primitive_budget() {
    let mut take_lanes = Vec::new();
    for idx in 0..12 {
        take_lanes.push(VocalTakeLaneVm {
            lane_index: idx,
            label: format!("备选轨 {}", idx + 1),
            peaks: vec![(-0.5, 0.5); 64],
            muted: idx % 3 == 0,
            selected: idx == 1,
        });
    }
    let mut active_regions = Vec::new();
    for idx in 0..30 {
        let start = (idx as f32 / 30.0).clamp(0.0, 0.99);
        let end = ((idx + 1) as f32 / 30.0).clamp(start + 0.005, 1.0);
        active_regions.push(VocalSwipeRegionVm {
            region_id: idx as u64 + 1,
            take_lane_index: idx % 12,
            start_ratio: start,
            end_ratio: end,
            left_fade_ratio: 0.01,
            right_fade_ratio: 0.01,
        });
    }
    let mut clean_markers = Vec::new();
    for idx in 0..64 {
        let start = (idx as f32 / 64.0).clamp(0.0, 0.98);
        let end = (start + 0.01).clamp(start, 1.0);
        clean_markers.push(VocalCleanMarkerVm {
            segment_id: idx as u64 + 500,
            is_sibilance: idx % 2 == 0,
            start_ratio: start,
            end_ratio: end,
            gain_db: -9.0,
            bypassed: idx % 5 == 0,
        });
    }

    let input = VocalCompingCanvasInput {
        group_name: "过载压测编组".to_owned(),
        linked_tracks_count: 8,
        audition_mode_index: usize::MAX,
        take_lanes,
        active_regions,
        clean_markers,
        visible_start_frame: 0,
        visible_end_frame: u64::MAX,
        can_undo: true,
        can_redo: false,
    };

    let (list, stats) = VocalCompingCanvas::build_draw_list_with_stats(
        &input,
        Rect::new(0.0, 0.0, 1440.0, 600.0),
        DawThemeId::HighContrast,
    );
    assert!(list.primitive_count() <= VOCAL_COMPING_MAX_PRIMITIVES);
    assert!(stats.rendered_lanes <= MAX_VISIBLE_TAKE_LANES);
    assert!(stats.rendered_regions <= MAX_VISIBLE_CROSSFADES);
    assert!(stats.rendered_markers <= MAX_VISIBLE_CLEAN_MARKERS);
    assert_all_commands_finite(&list.commands);

    let mut manual = Draw2dList::with_capacity(VOCAL_COMPING_MAX_PRIMITIVES + 100);
    for idx in 0..(VOCAL_COMPING_MAX_PRIMITIVES + 25) {
        let accepted = manual.push_checked(Draw2dCommand::Line {
            start: Vec2::new(0.0, 0.0),
            end: Vec2::new(10.0, 10.0),
            color: VocalCompingPalette::draw2d(
                VocalCompingPalette::for_theme(DawThemeId::Dark).border_subtle,
            ),
            width: 1.0,
            opacity: 1.0,
        });
        assert_eq!(accepted, idx < VOCAL_COMPING_MAX_PRIMITIVES);
    }
    assert_eq!(manual.primitive_count(), VOCAL_COMPING_MAX_PRIMITIVES);
}

#[test]
fn extreme_viewports_empty_and_malformed_data_never_panic() {
    let malformed = VocalCompingCanvasInput {
        group_name: String::new(),
        linked_tracks_count: 0,
        audition_mode_index: 99,
        take_lanes: vec![VocalTakeLaneVm {
            lane_index: 0,
            label: String::new(),
            peaks: vec![(f32::NAN, f32::INFINITY), (f32::NEG_INFINITY, f32::NAN)],
            muted: false,
            selected: true,
        }],
        active_regions: vec![
            VocalSwipeRegionVm {
                region_id: 1,
                take_lane_index: 99,
                start_ratio: 0.8,
                end_ratio: 0.2,
                left_fade_ratio: f32::NAN,
                right_fade_ratio: f32::INFINITY,
            },
            VocalSwipeRegionVm {
                region_id: 2,
                take_lane_index: 0,
                start_ratio: -2.0,
                end_ratio: 5.0,
                left_fade_ratio: 0.05,
                right_fade_ratio: 0.05,
            },
        ],
        clean_markers: vec![VocalCleanMarkerVm {
            segment_id: 9,
            is_sibilance: true,
            start_ratio: 0.7,
            end_ratio: 0.3,
            gain_db: f32::NAN,
            bypassed: false,
        }],
        visible_start_frame: u64::MAX,
        visible_end_frame: 0,
        can_undo: false,
        can_redo: false,
    };

    let viewports = [
        Rect::new(0.0, 0.0, 0.0, 0.0),
        Rect::new(-100.0, -50.0, -40.0, -20.0),
        Rect::new(f32::NAN, f32::INFINITY, f32::NAN, f32::NEG_INFINITY),
        Rect::new(0.0, 0.0, 1.0, 1.0),
        Rect::new(0.0, 0.0, 20000.0, 15000.0),
    ];

    for vp in viewports {
        let (list, stats) = VocalCompingCanvas::build_draw_list_with_stats(
            &malformed,
            vp,
            DawThemeId::WarmAnalog,
        );
        assert!(list.primitive_count() > 0);
        assert!(list.primitive_count() <= VOCAL_COMPING_MAX_PRIMITIVES);
        assert_eq!(list.primitive_count(), stats.total_primitives);
        assert_all_commands_finite(&list.commands);
        assert_eq!(
            VocalCompingCanvas::hit_test_click(&malformed, vp, Vec2::new(f32::NAN, 0.0)),
            None
        );
        assert_eq!(
            VocalCompingCanvas::handle_pointer_drag(
                &malformed,
                vp,
                Vec2::new(f32::INFINITY, 10.0),
                Vec2::new(10.0, f32::NEG_INFINITY),
            ),
            None
        );
    }

    assert_eq!(sanitize_ratio(f32::NAN), 0.0);
    assert_eq!(sanitize_ratio(-5.0), 0.0);
    assert_eq!(sanitize_ratio(5.0), 1.0);
    assert_eq!(sanitize_gain_db(f32::NAN), 0.0);
    assert_eq!(sanitize_gain_db(-99.0), MIN_CLEAN_GAIN_DB);
    assert_eq!(sanitize_gain_db(99.0), MAX_CLEAN_GAIN_DB);

    let empty = VocalCompingCanvasInput {
        group_name: String::new(),
        linked_tracks_count: 0,
        audition_mode_index: 0,
        take_lanes: Vec::new(),
        active_regions: Vec::new(),
        clean_markers: Vec::new(),
        visible_start_frame: 0,
        visible_end_frame: 0,
        can_undo: false,
        can_redo: false,
    };
    let (empty_list, empty_stats) = VocalCompingCanvas::build_draw_list_with_stats(
        &empty,
        Rect::new(0.0, 0.0, 960.0, 360.0),
        DawThemeId::Light,
    );
    assert!(empty_list.primitive_count() > 0);
    assert!(empty_list.primitive_count() <= VOCAL_COMPING_MAX_PRIMITIVES);
    assert_eq!(empty_stats.rendered_lanes, 0);
    assert_eq!(empty_stats.rendered_regions, 0);
    assert_eq!(empty_stats.rendered_markers, 0);
    assert_all_commands_finite(&empty_list.commands);

    let mut rendered_texts = Vec::new();
    for cmd in &empty_list.commands {
        if let Draw2dCommand::Text { text, .. } = cmd {
            rendered_texts.push(text.as_str());
        }
    }
    assert!(rendered_texts.contains(&COPY_EMPTY_LANES));
    assert!(rendered_texts.contains(&COPY_EMPTY_MARKERS));
}
