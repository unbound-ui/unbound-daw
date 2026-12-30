use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;

use crate::views::spatial_dome_ui::copy::{
    UI_COPY_CATALOG, format_azimuth_readout, format_bar_tick_label, format_distance_readout,
    format_elevation_readout, format_keyframe_count_badge, format_object_count_badge,
    format_playhead_readout, format_spread_readout, interp_mode_label, layout_kind_label,
    node_kind_label, view_mode_label,
};
use crate::views::spatial_dome_ui::{
    BedLayoutKind, DomeViewMode, KEY_SPATIAL_DOME_CANVAS, KEY_SPATIAL_DOME_ROOT,
    MAX_DOME_GRID_AND_ANCHORS_PRIMITIVES, MAX_OBJECTS_AND_DROPS_PRIMITIVES, MAX_SPATIAL_OBJECTS,
    MAX_TRAJECTORY_AND_TIMELINE_PRIMITIVES, SPATIAL_DOME_MAX_PRIMITIVES, SpatialDomeColors,
    SpatialDomeEvent, SpatialDomeLayoutMetrics, SpatialDomeUiState, SpatialDomeView,
    SpatialNodeKind, TrajectoryInterpMode, apply_dome_event, build_spatial_dome_view,
    cartesian_to_spherical, interpolate_azimuth_deg, project_dome_point, shortest_arc_delta_deg,
    spherical_to_cartesian, unproject_dome_point, wrap_azimuth_deg,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct SpatialDomeTestApp {
    theme_id: DawThemeId,
    ui_state: SpatialDomeUiState,
    width: f32,
    height: f32,
}

impl SpatialDomeTestApp {
    fn new(theme_id: DawThemeId, ui_state: SpatialDomeUiState, width: f32, height: f32) -> Self {
        Self {
            theme_id,
            ui_state,
            width,
            height,
        }
    }
}

impl Application for SpatialDomeTestApp {
    type State = SpatialDomeUiState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.ui_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(dome_event) = event.action::<SpatialDomeEvent>(ctx) {
            apply_dome_event(state, &dome_event);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let tokens = StudioThemeTokens::for_theme(self.theme_id);
        let _ = build_spatial_dome_view(tokens, state, self.width, self.height, builder);
    }
}

fn spatial_dome_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/spatial_dome_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read spatial_dome_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn source_hygiene_guard() {
    let files = spatial_dome_source_files();
    assert_eq!(files.len(), 7);
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ex", "tern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".ex", "pect(");
    let panic_macro = concat!("pa", "nic!(");
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");

    for path in files {
        let content = fs::read_to_string(&path).expect("read source");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(
            !content.contains(line_comment),
            "line comment found in {file_name}"
        );
        assert!(
            !content.contains(block_comment),
            "block comment found in {file_name}"
        );
        assert!(
            !content.contains(unsafe_kw),
            "forbidden low-level block keyword found in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden ffi linkage keyword found in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden map type found in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden set type found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded rgba color found in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "forbidden unchecked unwrap found in {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "forbidden unchecked expect found in {file_name}"
            );
            assert!(
                !content.contains(panic_macro),
                "forbidden abort macro found in {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "SPATIAL-W4",
        "SPATIAL-W5",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        "NaN",
        "RFC",
        "ADR",
        "JSON",
        "DSP",
        "OffscreenTestHarness",
    ];
    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy must contain Simplified Chinese: {entry}"
        );
        for term in forbidden_jargon {
            assert!(
                !entry.contains(term),
                "forbidden jargon `{term}` in copy: {entry}"
            );
        }
        seen.insert(entry);
    }
    assert_eq!(seen.len(), UI_COPY_CATALOG.len());

    assert_eq!(view_mode_label(DomeViewMode::TopDown), "俯视");
    assert_eq!(layout_kind_label(BedLayoutKind::Atmos714), "7.1.4 全景声");
    assert_eq!(
        interp_mode_label(TrajectoryInterpMode::CatmullRom),
        "平滑曲线"
    );
    assert_eq!(node_kind_label(SpatialNodeKind::Bed), "声床");
    assert!(format_azimuth_readout(45.2).contains("+45.2°"));
    assert!(format_azimuth_readout(f64::NAN).contains("+0.0°"));
    assert!(format_elevation_readout(30.0).contains("+30.0°"));
    assert!(format_distance_readout(6.5).contains("6.5 m"));
    assert!(format_spread_readout(0.35).contains("35%"));
    assert!(format_object_count_badge(32, 32).contains("32/32"));
    assert!(format_playhead_readout(2400).contains("2400"));
    assert!(format_keyframe_count_badge(4).contains("4 个"));
    assert_eq!(format_bar_tick_label(2, 8, 7680), "1920");
}

#[test]
fn four_themes_pass_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = SpatialDomeColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);
        let min_text_ratio = theme_id.min_body_contrast_ratio();

        assert!(contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_on_accent, colors.accent_primary) >= min_text_ratio);
    }

    for legacy_id in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = SpatialDomeColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn projection_round_trip_and_shortest_arc() {
    let cases = [
        (0.0, 0.0, 1.0),
        (30.0, 0.0, 6.5),
        (-90.0, 45.0, 10.0),
        (135.0, 45.0, 8.2),
        (180.0, -35.0, 4.0),
        (-135.0, 15.0, 12.0),
    ];
    for (az, el, dist) in cases {
        let [x, y, z] = spherical_to_cartesian(az, el, dist);
        let (az2, el2, dist2) = cartesian_to_spherical(x, y, z);
        assert!(shortest_arc_delta_deg(az, az2).abs() <= 1e-12);
        assert!((el - el2).abs() <= 1e-12);
        assert!((dist - dist2).abs() <= 1e-12);
    }

    assert!((shortest_arc_delta_deg(170.0, -170.0) - 20.0).abs() <= 1e-12);
    assert!((shortest_arc_delta_deg(-170.0, 170.0) + 20.0).abs() <= 1e-12);
    let mid_az = interpolate_azimuth_deg(
        160.0,
        170.0,
        -170.0,
        -160.0,
        0.5,
        TrajectoryInterpMode::CatmullRom,
    );
    assert!(shortest_arc_delta_deg(mid_az, 180.0).abs() < 1.0);
    assert!((wrap_azimuth_deg(540.0) - 180.0).abs() <= 1e-12);

    let plot = Rect::new(20.0, 40.0, 760.0, 480.0);
    for mode in DomeViewMode::ALL {
        let p = project_dome_point(plot, mode, 45.0, 20.0, 0.8);
        assert!(p.x.is_finite() && p.y.is_finite());
        let (un_az, un_el) = unproject_dome_point(plot, mode, p.x, p.y, 45.0, 20.0);
        assert!(un_az.is_finite() && un_el.is_finite());
    }
}

#[test]
fn full_load_primitive_budget_hard_cap() {
    const {
        assert!(SPATIAL_DOME_MAX_PRIMITIVES == 1350);
        assert!(SPATIAL_DOME_MAX_PRIMITIVES + 1000 <= 2350);
        assert!(SPATIAL_DOME_MAX_PRIMITIVES + 1000 <= 2400);
        assert!(
            MAX_DOME_GRID_AND_ANCHORS_PRIMITIVES
                + MAX_OBJECTS_AND_DROPS_PRIMITIVES
                + MAX_TRAJECTORY_AND_TIMELINE_PRIMITIVES
                <= SPATIAL_DOME_MAX_PRIMITIVES
        );
    }

    let mut state = SpatialDomeUiState::full_load_demo();
    assert_eq!(state.objects.len(), MAX_SPATIAL_OBJECTS);

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        for mode in DomeViewMode::ALL {
            state.view_mode = mode;
            for (w, h) in [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)] {
                let mut cmds = Vec::new();
                let stats = SpatialDomeView::render_with_stats(
                    &mut cmds,
                    Rect::new(0.0, 0.0, w, h),
                    tokens,
                    &state,
                );
                assert_eq!(stats.total_primitives, cmds.len());
                assert!(stats.total_primitives > 60);
                assert!(stats.total_primitives <= SPATIAL_DOME_MAX_PRIMITIVES);
                assert!(
                    stats.dome_grid_and_anchors_primitives <= MAX_DOME_GRID_AND_ANCHORS_PRIMITIVES
                );
                assert!(stats.objects_and_drops_primitives <= MAX_OBJECTS_AND_DROPS_PRIMITIVES);
                assert!(
                    stats.trajectory_and_timeline_primitives
                        <= MAX_TRAJECTORY_AND_TIMELINE_PRIMITIVES
                );
            }
        }
    }
}

#[test]
fn pointer_hit_test_and_drag_events() {
    let mut state = SpatialDomeUiState::default_demo();
    let rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
    let metrics = SpatialDomeLayoutMetrics::compute(rect);
    let center = |r: Rect| [r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5];

    let mode_ev = SpatialDomeView::handle_pointer_event(
        rect,
        center(metrics.view_mode_btn_rects[0]),
        true,
        false,
        &mut state,
    );
    assert_eq!(
        mode_ev,
        vec![SpatialDomeEvent::SelectViewMode(DomeViewMode::TopDown)]
    );
    apply_dome_event(&mut state, &mode_ev[0]);
    assert_eq!(state.view_mode, DomeViewMode::TopDown);

    let layout_ev = SpatialDomeView::handle_pointer_event(
        rect,
        center(metrics.layout_btn_rects[1]),
        true,
        false,
        &mut state,
    );
    assert_eq!(
        layout_ev,
        vec![SpatialDomeEvent::SelectLayout(BedLayoutKind::Surround51)]
    );
    apply_dome_event(&mut state, &layout_ev[0]);
    assert_eq!(state.layout_kind, BedLayoutKind::Surround51);

    let obj = state.objects[0].clone();
    let p = project_dome_point(
        metrics.dome_plot_rect,
        state.view_mode,
        obj.position.azimuth_deg,
        obj.position.elevation_deg,
        obj.position.norm_radius(),
    );
    let hit_ev = SpatialDomeView::handle_pointer_event(rect, [p.x, p.y], true, false, &mut state);
    assert_eq!(hit_ev, vec![SpatialDomeEvent::SelectObject(obj.id)]);
    assert_eq!(state.dragging_object_id, Some(obj.id));

    let drag_ev = SpatialDomeView::handle_pointer_event(
        rect,
        [p.x + 28.0, p.y - 16.0],
        false,
        false,
        &mut state,
    );
    assert!(matches!(
        drag_ev.as_slice(),
        [SpatialDomeEvent::DragObjectPosition { id, .. }] if *id == obj.id
    ));
    apply_dome_event(&mut state, &drag_ev[0]);

    let rel_ev = SpatialDomeView::handle_pointer_event(rect, [p.x, p.y], false, true, &mut state);
    assert!(rel_ev.is_empty());
    assert_eq!(state.dragging_object_id, None);

    let spread_ev = SpatialDomeView::handle_pointer_event(
        rect,
        center(metrics.spread_slider_rect),
        true,
        false,
        &mut state,
    );
    assert!(matches!(
        spread_ev.as_slice(),
        [SpatialDomeEvent::AdjustObjectSpread { .. }]
    ));
    apply_dome_event(&mut state, &spread_ev[0]);

    let mute_ev = SpatialDomeView::handle_pointer_event(
        rect,
        center(metrics.mute_btn_rect),
        true,
        false,
        &mut state,
    );
    assert_eq!(mute_ev, vec![SpatialDomeEvent::ToggleObjectMute(obj.id)]);
    apply_dome_event(&mut state, &mute_ev[0]);
    assert!(state.objects[0].muted);

    let seek_ev = SpatialDomeView::handle_pointer_event(
        rect,
        center(metrics.timeline_track_rect),
        true,
        false,
        &mut state,
    );
    assert!(matches!(
        seek_ev.as_slice(),
        [SpatialDomeEvent::SeekPlayhead(_)]
    ));
    apply_dome_event(&mut state, &seek_ev[0]);

    let before_kf = state.objects[0].trajectory.len();
    let add_ev = SpatialDomeView::handle_pointer_event(
        rect,
        center(metrics.add_keyframe_btn_rect),
        true,
        false,
        &mut state,
    );
    apply_dome_event(&mut state, &add_ev[0]);
    assert!(state.objects[0].trajectory.len() >= before_kf);

    let rem_ev = SpatialDomeView::handle_pointer_event(
        rect,
        center(metrics.remove_keyframe_btn_rect),
        true,
        false,
        &mut state,
    );
    apply_dome_event(&mut state, &rem_ev[0]);

    let nan_ev =
        SpatialDomeView::handle_pointer_event(rect, [f32::NAN, 100.0], true, false, &mut state);
    assert!(nan_ev.is_empty());
}

#[test]
fn spatial_dome_offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("SPATIAL_DOME_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create spatial dome capture dir");
    }

    let dark_1280 = SpatialDomeUiState::default_demo();
    let mut light_1280 = SpatialDomeUiState::default_demo();
    light_1280.view_mode = DomeViewMode::TopDown;
    light_1280.selected_object_id = Some(3);

    let mut dark_1024 = SpatialDomeUiState::full_load_demo();
    dark_1024.view_mode = DomeViewMode::Isometric;

    let mut light_1024 = SpatialDomeUiState::default_demo();
    light_1024.view_mode = DomeViewMode::Side;
    light_1024.layout_kind = BedLayoutKind::Surround51;

    let cases = [
        (
            "spatial_dome_dark_1280x800",
            DawThemeId::Dark,
            dark_1280,
            1280u32,
            800u32,
        ),
        (
            "spatial_dome_light_1280x800",
            DawThemeId::Light,
            light_1280,
            1280u32,
            800u32,
        ),
        (
            "spatial_dome_dark_1024x720",
            DawThemeId::Dark,
            dark_1024,
            1024u32,
            720u32,
        ),
        (
            "spatial_dome_light_1024x720",
            DawThemeId::Light,
            light_1024,
            1024u32,
            720u32,
        ),
    ];

    let mut pair_1280 = Vec::new();
    for (name, theme_id, ui_state, width, height) in cases {
        let app = SpatialDomeTestApp::new(theme_id, ui_state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render spatial dome frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPATIAL_DOME_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPATIAL_DOME_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save spatial dome png");
        }
        if width == 1280 {
            pair_1280.push(img);
        }
    }

    if pair_1280.len() == 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(pair_1280[0].diff_region_ratio(&pair_1280[1], full_rect, 4) > 0.15);
    }
}
