use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;

use crate::views::acoustic_room_floorplan_ui::copy::UI_COPY_CATALOG;
use crate::views::acoustic_room_floorplan_ui::{
    AcousticFloorplanColors, AcousticRoomFloorplanHarnessApp, AcousticRoomFloorplanIntent,
    AcousticRoomFloorplanState, AcousticRoomFloorplanView, FloorplanDragTarget,
    FloorplanLayoutMetrics, FloorplanViewMode, KEY_ACOUSTIC_FLOORPLAN_CANVAS,
    KEY_ACOUSTIC_FLOORPLAN_ROOT, MAX_ACOUSTIC_FLOORPLAN_PRIMITIVES, MAX_DECAY_SPECTRUM_PRIMITIVES,
    MAX_DECAY_SPECTRUM_SLICES, MAX_EARLY_REFLECTION_RAYS, MAX_FLOORPLAN_PRIMITIVES,
    MAX_HEADER_FOOTER_PRIMITIVES, MAX_TELEMETRY_PRIMITIVES, WALL_SAFETY_MARGIN_M, WallFace,
    build_acoustic_room_floorplan_commands,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn module_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/acoustic_room_floorplan_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read acoustic_room_floorplan_ui dir");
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
    let files = module_source_files();
    assert_eq!(files.len(), 8);

    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ex", "tern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".ex", "pect(");
    let panic_macro = concat!("pa", "nic!(");
    let todo_macro = concat!("to", "do!(");
    let unimpl_macro = concat!("unimple", "mented!(");
    let hardcoded_draw2d_rgba = concat!("Draw2d", "Color::", "Rgba");
    let hardcoded_rgba8_new = concat!("Rgba8", "::new(");
    let hardcoded_from_rgba = concat!("from_", "rgba(");

    for path in files {
        let content = fs::read_to_string(&path).expect("read source");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();

        assert!(
            !content.contains(line_comment),
            "forbidden line comment found in {file_name}"
        );
        assert!(
            !content.contains(block_comment),
            "forbidden block comment found in {file_name}"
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
            "forbidden hash-map type found in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden hash-set type found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_draw2d_rgba),
            "forbidden hardcoded draw2d color found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba8_new),
            "forbidden hardcoded rgba constructor found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_from_rgba),
            "forbidden hardcoded color helper found in {file_name}"
        );

        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "unwrap found in production file {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "expect found in production file {file_name}"
            );
            assert!(
                !content.contains(panic_macro),
                "panic found in production file {file_name}"
            );
            assert!(
                !content.contains(todo_macro),
                "todo found in production file {file_name}"
            );
            assert!(
                !content.contains(unimpl_macro),
                "unimplemented found in production file {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "SPATIALREV",
        "W1",
        "W2",
        "W3",
        "W4",
        "W5",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        "NaN",
        "RFC",
        "ADR",
        "FDN",
        "UPOLS",
        "ISM",
        "DTO",
        "API",
        "RGBA",
        "UUID",
        "JSON",
        "TODO",
        "FIXME",
        "Harness",
    ];
    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy entry must contain natural Chinese: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "forbidden internal jargon '{token}' leaked in '{entry}'"
            );
        }
        seen.insert(entry);
    }
    assert_eq!(seen.len(), UI_COPY_CATALOG.len());
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let colors = AcousticFloorplanColors::from_tokens(tokens);
        let body_min = theme_id.min_body_contrast_ratio();
        let ui_min = 3.0;

        for (label, fg, bg) in [
            (
                "text_primary/canvas_bg",
                colors.text_primary,
                colors.canvas_bg,
            ),
            (
                "text_primary/panel_bg",
                colors.text_primary,
                colors.panel_bg,
            ),
            ("text_primary/card_bg", colors.text_primary, colors.card_bg),
            (
                "text_secondary/panel_bg",
                colors.text_secondary,
                colors.panel_bg,
            ),
            (
                "text_secondary/card_bg",
                colors.text_secondary,
                colors.card_bg,
            ),
            (
                "text_secondary/plot_bg",
                colors.text_secondary,
                colors.plot_bg,
            ),
            (
                "text_on_accent/accent_primary",
                colors.text_on_accent,
                colors.accent_primary,
            ),
        ] {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= body_min,
                "theme {theme_id:?} failed text contrast for {label}: {ratio:.2} < {body_min:.2}"
            );
        }

        for (label, fg, bg) in [
            (
                "source_marker/panel_bg",
                colors.source_marker,
                colors.panel_bg,
            ),
            (
                "listener_marker/panel_bg",
                colors.listener_marker,
                colors.panel_bg,
            ),
            ("direct_ray/panel_bg", colors.direct_ray, colors.panel_bg),
            (
                "first_order_ray/panel_bg",
                colors.first_order_ray,
                colors.panel_bg,
            ),
            (
                "wall_high/card_bg",
                colors.wall_high_absorption,
                colors.card_bg,
            ),
            (
                "wall_mid/card_bg",
                colors.wall_mid_absorption,
                colors.card_bg,
            ),
            (
                "wall_low/card_bg",
                colors.wall_low_absorption,
                colors.card_bg,
            ),
            (
                "spectrum_near/plot_bg",
                colors.spectrum_near,
                colors.plot_bg,
            ),
            ("spectrum_mid/plot_bg", colors.spectrum_mid, colors.plot_bg),
            ("spectrum_far/plot_bg", colors.spectrum_far, colors.plot_bg),
            (
                "meter_green/meter_track",
                colors.meter_green,
                colors.meter_track,
            ),
            (
                "meter_yellow/meter_track",
                colors.meter_yellow,
                colors.meter_track,
            ),
            (
                "meter_red/meter_track",
                colors.meter_red,
                colors.meter_track,
            ),
        ] {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= ui_min,
                "theme {theme_id:?} failed graphics contrast for {label}: {ratio:.2} < {ui_min:.2}"
            );
        }
    }
}

#[test]
fn full_load_primitive_budget_four_themes_dual_res() {
    let base_state = AcousticRoomFloorplanState::demo_full_load();
    assert_eq!(base_state.rays.len(), MAX_EARLY_REFLECTION_RAYS);
    assert_eq!(base_state.decay_slices.len(), MAX_DECAY_SPECTRUM_SLICES);

    let resolutions = [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)];
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        for (w, h) in resolutions {
            let rect = Rect::new(0.0, 0.0, w, h);
            for mode in FloorplanViewMode::ALL {
                let mut state = base_state.clone();
                state.view_mode = mode;
                let mut cmds = Vec::new();
                let stats =
                    AcousticRoomFloorplanView::render_with_stats(&mut cmds, rect, tokens, &state);
                assert_eq!(stats.total_primitives, cmds.len());
                assert!(
                    stats.header_footer_primitives <= MAX_HEADER_FOOTER_PRIMITIVES,
                    "header/footer exceeded: {}",
                    stats.header_footer_primitives
                );
                assert!(
                    stats.floorplan_primitives <= MAX_FLOORPLAN_PRIMITIVES,
                    "floorplan exceeded: {}",
                    stats.floorplan_primitives
                );
                assert!(
                    stats.decay_spectrum_primitives <= MAX_DECAY_SPECTRUM_PRIMITIVES,
                    "decay spectrum exceeded: {}",
                    stats.decay_spectrum_primitives
                );
                assert!(
                    stats.telemetry_primitives <= MAX_TELEMETRY_PRIMITIVES,
                    "telemetry exceeded: {}",
                    stats.telemetry_primitives
                );
                assert!(
                    stats.total_primitives <= MAX_ACOUSTIC_FLOORPLAN_PRIMITIVES,
                    "total primitives exceeded on {theme_id:?} {w}x{h} {mode:?}: {}",
                    stats.total_primitives
                );
                let direct_cmds = build_acoustic_room_floorplan_commands(rect, tokens, &state);
                assert_eq!(direct_cmds.len(), stats.total_primitives);
            }
        }
    }
}

#[test]
fn interactive_pointer_drag_wall_material_and_view_modes() {
    let mut state = AcousticRoomFloorplanState::demo_full_load();
    let rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
    let layout = FloorplanLayoutMetrics::compute(rect, state.view_mode);

    let src_px = layout.meters_to_screen(
        &state.room,
        state.placement.source_pos_m[0],
        state.placement.source_pos_m[1],
    );
    let down = AcousticRoomFloorplanView::handle_pointer_down(rect, src_px, &mut state);
    assert!(down.is_empty());
    assert_eq!(state.drag_target, FloorplanDragTarget::Source);

    let move_out_of_bounds =
        AcousticRoomFloorplanView::handle_pointer_move(rect, [-200.0, -200.0], &mut state);
    assert_eq!(move_out_of_bounds.len(), 1);
    assert!(state.placement.source_pos_m[0] >= WALL_SAFETY_MARGIN_M);
    assert!(state.placement.source_pos_m[1] >= WALL_SAFETY_MARGIN_M);
    AcousticRoomFloorplanView::handle_pointer_up(&mut state);
    assert_eq!(state.drag_target, FloorplanDragTarget::None);

    let lst_px = layout.meters_to_screen(
        &state.room,
        state.placement.listener_pos_m[0],
        state.placement.listener_pos_m[1],
    );
    let _ = AcousticRoomFloorplanView::handle_pointer_down(rect, lst_px, &mut state);
    assert_eq!(state.drag_target, FloorplanDragTarget::Listener);
    let move_far =
        AcousticRoomFloorplanView::handle_pointer_move(rect, [2000.0, 2000.0], &mut state);
    assert_eq!(move_far.len(), 1);
    assert!(state.placement.listener_pos_m[0] <= state.room.length_m - WALL_SAFETY_MARGIN_M);
    assert!(state.placement.listener_pos_m[1] <= state.room.width_m - WALL_SAFETY_MARGIN_M);
    AcousticRoomFloorplanView::handle_pointer_up(&mut state);

    let yaw_h = layout.listener_yaw_handle_pos(&state.room, &state.placement);
    let _ = AcousticRoomFloorplanView::handle_pointer_down(rect, yaw_h, &mut state);
    assert_eq!(state.drag_target, FloorplanDragTarget::ListenerYaw);
    let lst_new = layout.meters_to_screen(
        &state.room,
        state.placement.listener_pos_m[0],
        state.placement.listener_pos_m[1],
    );
    let yaw_ev = AcousticRoomFloorplanView::handle_pointer_move(
        rect,
        [lst_new[0] + 40.0, lst_new[1]],
        &mut state,
    );
    assert_eq!(yaw_ev.len(), 1);
    assert!((state.placement.listener_yaw_deg - 0.0).abs() < 1.0);
    AcousticRoomFloorplanView::handle_pointer_up(&mut state);

    let plan = layout.room_plan_rect(&state.room);
    let before_front = state.room.wall_materials[WallFace::Front.index()];
    let wall_click = AcousticRoomFloorplanView::handle_pointer_down(
        rect,
        [plan.origin.x + plan.size.x * 0.5, plan.origin.y],
        &mut state,
    );
    assert_eq!(
        wall_click,
        vec![AcousticRoomFloorplanIntent::CycleWallMaterial {
            face: WallFace::Front
        }]
    );
    assert_eq!(
        state.room.wall_materials[WallFace::Front.index()],
        before_front.next()
    );
    assert_eq!(state.selected_wall, Some(WallFace::Front));

    for (idx, expected_mode) in FloorplanViewMode::ALL.iter().enumerate() {
        let btn = layout.mode_button_rects[idx];
        let click = AcousticRoomFloorplanView::handle_pointer_down(
            rect,
            [
                btn.origin.x + btn.size.x * 0.5,
                btn.origin.y + btn.size.y * 0.5,
            ],
            &mut state,
        );
        assert_eq!(
            click,
            vec![AcousticRoomFloorplanIntent::SetViewMode {
                mode: *expected_mode
            }]
        );
        assert_eq!(state.view_mode, *expected_mode);
    }

    let nan_ev =
        AcousticRoomFloorplanView::handle_pointer_down(rect, [f32::NAN, 100.0], &mut state);
    assert!(nan_ev.is_empty());
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("ACOUSTIC_FLOORPLAN_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create acoustic floorplan capture dir");
    }

    let width = 1280u32;
    let height = 800u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered_frames = Vec::new();

    for theme_id in DawThemeId::ALL {
        let state = AcousticRoomFloorplanState::demo_full_load();
        let app =
            AcousticRoomFloorplanHarnessApp::new(theme_id, state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render acoustic room floorplan frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ACOUSTIC_FLOORPLAN_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ACOUSTIC_FLOORPLAN_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("acoustic_room_floorplan_{}.png", theme_id.slug()));
            img.save_png(&png_path)
                .expect("save acoustic room floorplan png");
        }
        rendered_frames.push(img);
    }

    if rendered_frames.len() == 4 {
        assert!(rendered_frames[0].diff_region_ratio(&rendered_frames[1], full_rect, 4) > 0.15);
        assert!(rendered_frames[0].diff_region_ratio(&rendered_frames[3], full_rect, 4) > 0.02);
    }
}
