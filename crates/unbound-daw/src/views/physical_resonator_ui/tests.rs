use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::physical_resonator_ui::copy::{
    UI_COPY_CATALOG, format_damping_badge_zh, format_dispersion_summary_zh,
    format_handles_summary_zh, format_morph_coord_zh, format_ratio_tick_zh,
    format_scale_percent_zh, format_stiffness_badge_zh,
};
use crate::views::physical_resonator_ui::render::{
    KEY_PHYSICAL_RESONATOR_CANVAS, KEY_PHYSICAL_RESONATOR_ROOT, PhysicalResonatorHarnessApp,
    build_physical_resonator_canvas_commands, build_physical_resonator_canvas_commands_with_stats,
    handle_resonator_pointer,
};
use crate::views::physical_resonator_ui::state::{
    MAX_PHYSICAL_RESONATOR_PRIMITIVES, MODAL_PARTIAL_COUNT, MaterialAnchorKind,
    PhysicalResonatorLayout, PhysicalResonatorUiAction, PhysicalResonatorUiState, PointerPhase,
    ResonatorDragTarget, ResonatorGeometryKind, apply_resonator_action,
};
use crate::views::physical_resonator_ui::theme::PhysicalResonatorColors;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/physical_resonator_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read physical_resonator_ui dir");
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
    let files = source_files();
    assert_eq!(files.len(), 6);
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
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");
    let color_ctor_from = concat!("from_", "rgba");
    let color_ctor_new = concat!("Rgba8", "::new(");
    let color_ctor_rgb = concat!("Rgba8", "::rgb(");

    for path in files {
        let content = fs::read_to_string(&path).expect("read source file");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(
            !content.contains(line_comment),
            "line comment in {file_name}"
        );
        assert!(
            !content.contains(block_comment),
            "block comment in {file_name}"
        );
        assert!(
            !content.contains(unsafe_kw),
            "forbidden keyword {unsafe_kw} in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden keyword {extern_kw} in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden collection {hash_map} in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden collection {hash_set} in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded color {hardcoded_rgba} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_from),
            "hardcoded color ctor {color_ctor_from} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_new),
            "hardcoded color ctor {color_ctor_new} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_rgb),
            "hardcoded color ctor {color_ctor_rgb} in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(!content.contains(unwrap_call), "unwrap in {file_name}");
            assert!(!content.contains(expect_call), "expect in {file_name}");
            assert!(!content.contains(panic_macro), "panic in {file_name}");
            assert!(!content.contains(todo_macro), "todo in {file_name}");
            assert!(
                !content.contains(unimpl_macro),
                "unimplemented in {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "TODO",
        "FIXME",
        "PHYSMOD",
        "RFC",
        "Draw2dCommand",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "Waveguide",
        "ModalBar",
        "Membrane",
        "Cylindrical",
        "Peak Hold",
        "Exciter",
        "Pickup",
        concat!("un", "wrap"),
        concat!("pa", "nic"),
        concat!("Hash", "Map"),
    ];
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "forbidden jargon {token} found in copy entry: {entry}"
            );
        }
    }

    assert_eq!(format_stiffness_badge_zh(0.64), "刚度 64%");
    assert_eq!(format_damping_badge_zh(0.34), "阻尼 34%");
    assert_eq!(format_morph_coord_zh(0.5, 0.25), "刚度 50% · 阻尼 25%");
    assert_eq!(
        format_handles_summary_zh(0.24, 0.56, 0.78),
        "激励 24% · 左拾音 56% · 右拾音 78%"
    );
    assert_eq!(
        format_dispersion_summary_zh(0.38, 32),
        "非谐波色散 38% · 活跃模态 32 阶"
    );
    assert_eq!(format_ratio_tick_zh(4), "4倍频");
    assert_eq!(format_scale_percent_zh(50), "50%");
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = PhysicalResonatorColors::for_theme(theme_id);
        let min_body = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };

        let text_on_panel = contrast_ratio(colors.text_primary, colors.panel_bg);
        let text_on_card = contrast_ratio(colors.text_primary, colors.card_bg);
        let text_on_plot = contrast_ratio(colors.text_primary, colors.plot_bg);
        let exciter_on_plot = contrast_ratio(colors.exciter_handle, colors.plot_bg);
        let pickup_l_on_plot = contrast_ratio(colors.pickup_left_handle, colors.plot_bg);
        let pickup_r_on_plot = contrast_ratio(colors.pickup_right_handle, colors.plot_bg);
        let peak_on_plot = contrast_ratio(colors.peak_hold_line, colors.plot_bg);

        assert!(
            text_on_panel >= min_body,
            "text_on_panel failed for {theme_id:?}: {text_on_panel} < {min_body}"
        );
        assert!(
            text_on_card >= min_body,
            "text_on_card failed for {theme_id:?}: {text_on_card} < {min_body}"
        );
        assert!(
            text_on_plot >= min_body,
            "text_on_plot failed for {theme_id:?}: {text_on_plot} < {min_body}"
        );
        assert!(
            exciter_on_plot >= 3.0,
            "exciter_on_plot failed for {theme_id:?}: {exciter_on_plot}"
        );
        assert!(
            pickup_l_on_plot >= 3.0,
            "pickup_l_on_plot failed for {theme_id:?}: {pickup_l_on_plot}"
        );
        assert!(
            pickup_r_on_plot >= 3.0,
            "pickup_r_on_plot failed for {theme_id:?}: {pickup_r_on_plot}"
        );
        assert!(
            peak_on_plot >= 3.0,
            "peak_on_plot failed for {theme_id:?}: {peak_on_plot}"
        );
    }
}

#[test]
fn full_load_primitive_budget_and_layout_bounds_two_viewports() {
    let viewports = [Vec2::new(1280.0, 800.0), Vec2::new(1024.0, 720.0)];

    for theme_id in DawThemeId::ALL {
        for geometry in ResonatorGeometryKind::ALL {
            let state = PhysicalResonatorUiState::full_load_showcase(theme_id, geometry);
            for viewport in viewports {
                let layout = PhysicalResonatorLayout::compute(viewport);
                assert!(
                    layout.morph_card_rect.origin.x + layout.morph_card_rect.size.x
                        < layout.geometry_card_rect.origin.x,
                    "morph card must not overlap geometry card"
                );
                assert!(
                    layout.morph_card_rect.origin.y + layout.morph_card_rect.size.y
                        < layout.spectrum_card_rect.origin.y,
                    "top row must not overlap spectrum card"
                );
                assert!(
                    layout.spectrum_card_rect.origin.y + layout.spectrum_card_rect.size.y
                        < layout.footer_rect.origin.y,
                    "spectrum card must not overlap footer"
                );
                assert!(
                    layout.footer_rect.origin.y + layout.footer_rect.size.y <= viewport.y,
                    "footer must stay within viewport height"
                );
                assert!(
                    layout.geometry_card_rect.origin.x + layout.geometry_card_rect.size.x
                        <= viewport.x,
                    "geometry card must stay within viewport width"
                );

                let (cmds, stats) =
                    build_physical_resonator_canvas_commands_with_stats(&state, viewport, theme_id);
                let direct_cmds =
                    build_physical_resonator_canvas_commands(&state, viewport, theme_id);
                assert_eq!(cmds.len(), direct_cmds.len());
                assert_eq!(cmds.len(), stats.total_primitives);
                assert!(
                    stats.total_primitives <= MAX_PHYSICAL_RESONATOR_PRIMITIVES,
                    "primitives exceeded budget: {}",
                    stats.total_primitives
                );
                assert!(stats.morph_pad_primitives <= 260);
                assert!(stats.geometry_primitives <= 340);
                assert!(stats.spectrum_primitives <= 480);
                assert!(stats.total_primitives >= 180);
            }
        }
    }
}

#[test]
fn interactive_state_machine_geometries_drags_and_modal_peaks() {
    let viewport = Vec2::new(1280.0, 800.0);
    let layout = PhysicalResonatorLayout::compute(viewport);
    let mut state = PhysicalResonatorUiState::acoustic_showcase(DawThemeId::Dark);

    for (idx, expected_kind) in ResonatorGeometryKind::ALL.iter().enumerate() {
        let tab = layout.geometry_tab_rects[idx];
        let pt = Vec2::new(tab.origin.x + tab.size.x * 0.5, tab.origin.y + 12.0);
        let actions = handle_resonator_pointer(&state, viewport, pt, PointerPhase::Down);
        assert_eq!(
            actions,
            vec![PhysicalResonatorUiAction::SelectGeometry(*expected_kind)]
        );
        for action in &actions {
            apply_resonator_action(&mut state, action);
        }
        assert_eq!(state.geometry, *expected_kind);
    }

    let (glass_x, glass_y) = MaterialAnchorKind::Glass.coordinates();
    let glass_pt = layout.morph_point(glass_x, glass_y);
    let down_actions = handle_resonator_pointer(&state, viewport, glass_pt, PointerPhase::Down);
    for action in &down_actions {
        apply_resonator_action(&mut state, action);
    }
    assert_eq!(state.active_drag, ResonatorDragTarget::MaterialMorphPad);
    assert_eq!(state.selected_anchor, Some(MaterialAnchorKind::Glass));

    let clamped_out = Vec2::new(layout.morph_plot_rect.origin.x - 40.0, 10.0);
    let move_actions = handle_resonator_pointer(&state, viewport, clamped_out, PointerPhase::Move);
    for action in &move_actions {
        apply_resonator_action(&mut state, action);
    }
    assert!((0.0..=1.0).contains(&state.stiffness));
    assert!((0.0..=1.0).contains(&state.damping));

    let up_actions = handle_resonator_pointer(&state, viewport, clamped_out, PointerPhase::Up);
    for action in &up_actions {
        apply_resonator_action(&mut state, action);
    }
    assert_eq!(state.active_drag, ResonatorDragTarget::None);

    let drag_cases = [
        (
            ResonatorDragTarget::ExciterPosition,
            layout.handle_center(state.exciter_position, 0.30),
        ),
        (
            ResonatorDragTarget::PickupLeft,
            layout.handle_center(state.pickup_left, 0.72),
        ),
        (
            ResonatorDragTarget::PickupRight,
            layout.handle_center(state.pickup_right, 0.72),
        ),
    ];

    for (expected_target, start_pt) in drag_cases {
        let down = handle_resonator_pointer(&state, viewport, start_pt, PointerPhase::Down);
        for action in &down {
            apply_resonator_action(&mut state, action);
        }
        assert_eq!(state.active_drag, expected_target);

        let far_right = Vec2::new(layout.handle_rail_rect.origin.x + 2000.0, start_pt.y);
        let moved = handle_resonator_pointer(&state, viewport, far_right, PointerPhase::Move);
        for action in &moved {
            apply_resonator_action(&mut state, action);
        }
        match expected_target {
            ResonatorDragTarget::ExciterPosition => {
                assert!((state.exciter_position - 0.95).abs() < 1e-4);
            }
            ResonatorDragTarget::PickupLeft => {
                assert!((state.pickup_left - 0.95).abs() < 1e-4);
            }
            ResonatorDragTarget::PickupRight => {
                assert!((state.pickup_right - 0.95).abs() < 1e-4);
            }
            ResonatorDragTarget::None | ResonatorDragTarget::MaterialMorphPad => {}
        }

        let up = handle_resonator_pointer(&state, viewport, far_right, PointerPhase::Up);
        for action in &up {
            apply_resonator_action(&mut state, action);
        }
        assert_eq!(state.active_drag, ResonatorDragTarget::None);
    }

    apply_resonator_action(
        &mut state,
        &PhysicalResonatorUiAction::TriggerExcitation { velocity: 1.0 },
    );
    let peak_snapshot = state.modal_peaks;
    apply_resonator_action(
        &mut state,
        &PhysicalResonatorUiAction::AdvanceSpectrum { dt_sec: 0.25 },
    );
    for idx in 0..MODAL_PARTIAL_COUNT {
        assert!(state.modal_peaks[idx] >= state.modal_energies[idx]);
        assert!(state.modal_energies[idx] <= peak_snapshot[idx] + 1e-4);
    }
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("PHYSICAL_RESONATOR_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create physical resonator capture dir");
    }

    let cases = [
        (
            "physical_resonator_dark_1280x800",
            DawThemeId::Dark,
            ResonatorGeometryKind::WaveguideString,
            1280_u32,
            800_u32,
        ),
        (
            "physical_resonator_light_1280x800",
            DawThemeId::Light,
            ResonatorGeometryKind::ModalBar,
            1280_u32,
            800_u32,
        ),
        (
            "physical_resonator_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            ResonatorGeometryKind::CircularMembrane,
            1280_u32,
            800_u32,
        ),
        (
            "physical_resonator_high_contrast_1024x720",
            DawThemeId::HighContrast,
            ResonatorGeometryKind::CylindricalTube,
            1024_u32,
            720_u32,
        ),
    ];

    let mut rendered_1280 = Vec::new();
    for (name, theme_id, geometry, width, height) in cases {
        let state = PhysicalResonatorUiState::full_load_showcase(theme_id, geometry);
        let app = PhysicalResonatorHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render physical resonator frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_PHYSICAL_RESONATOR_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_PHYSICAL_RESONATOR_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save physical resonator png");
        }
        if width == 1280 && height == 800 {
            rendered_1280.push(img);
        }
    }

    if rendered_1280.len() >= 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered_1280[0].diff_region_ratio(&rendered_1280[1], full_rect, 4) > 0.15);
    }
}
