use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::wavetable_grain_canvas_ui::copy::{
    UI_COPY_CATALOG, format_active_grains_zh, format_formant_window_badge_zh,
    format_frame_readout_zh, format_harmonic_tilt_zh, format_morph_percent_zh,
};
use crate::views::wavetable_grain_canvas_ui::render::{
    KEY_WAVETABLE_GRAIN_CANVAS, KEY_WAVETABLE_GRAIN_ROOT, WavetableGrainCanvasHarnessApp,
    build_wavetable_grain_canvas_commands, build_wavetable_grain_canvas_commands_with_stats,
    handle_wavetable_grain_pointer,
};
use crate::views::wavetable_grain_canvas_ui::state::{
    CanvasDragTarget, CanvasViewMode, FORMANT_SHIFT_MAX_ST, FORMANT_SHIFT_MIN_ST,
    GrainWindowKindMirror, MAX_ACTIVE_GRAINS, PointerPhase, WAVETABLE_GRAIN_CANVAS_MAX_PRIMITIVES,
    WAVETABLE_TOTAL_FRAMES, WavetableGrainCanvasAction, WavetableGrainCanvasLayout,
    WavetableGrainCanvasState, apply_canvas_action,
};
use crate::views::wavetable_grain_canvas_ui::theme_bridge::WavetableGrainCanvasColors;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/wavetable_grain_canvas_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read wavetable_grain_canvas_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn assert_command_within_viewport(cmd: &Draw2dCommand, viewport: Vec2) {
    let eps = 1.0_f32;
    match cmd {
        Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
            assert!(rect.origin.x >= -eps && rect.origin.y >= -eps);
            assert!(rect.origin.x + rect.size.x <= viewport.x + eps);
            assert!(rect.origin.y + rect.size.y <= viewport.y + eps);
        }
        Draw2dCommand::Line { start, end, .. } => {
            assert!(start.x >= -eps && start.x <= viewport.x + eps);
            assert!(start.y >= -eps && start.y <= viewport.y + eps);
            assert!(end.x >= -eps && end.x <= viewport.x + eps);
            assert!(end.y >= -eps && end.y <= viewport.y + eps);
        }
        Draw2dCommand::Circle { center, radius, .. } => {
            assert!(center.x - *radius >= -eps);
            assert!(center.y - *radius >= -eps);
            assert!(center.x + *radius <= viewport.x + eps);
            assert!(center.y + *radius <= viewport.y + eps);
        }
        Draw2dCommand::Text { bounds, .. } => {
            assert!(bounds.origin.x >= -eps && bounds.origin.y >= -eps);
            assert!(bounds.origin.x + bounds.size.x <= viewport.x + eps);
            assert!(bounds.origin.y + bounds.size.y <= viewport.y + eps);
        }
        _ => {}
    }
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
        "GRANMORPH",
        "RFC",
        "DSP",
        "LUT",
        "POD",
        "FFT",
        "Draw2dCommand",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "Morph",
        "Formant",
        "Hann",
        "Tukey",
        "Blackman",
        "Gaussian",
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

    assert_eq!(
        format_frame_readout_zh(128, WAVETABLE_TOTAL_FRAMES),
        "第 128/256 帧"
    );
    assert_eq!(
        format_active_grains_zh(64, MAX_ACTIVE_GRAINS),
        "活跃粒子 64/64"
    );
    assert_eq!(
        format_formant_window_badge_zh(3.5, "汉宁窗"),
        "共振峰 +3.5 半音 · 汉宁窗"
    );
    assert_eq!(format_harmonic_tilt_zh(0.35), "谐波倾斜 +0.35");
    assert_eq!(format_morph_percent_zh(0.5), "扫表进度 50%");
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = WavetableGrainCanvasColors::for_theme(theme_id);
        let min_body = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };

        let text_on_panel = contrast_ratio(colors.text_primary, colors.panel_bg);
        let text_on_card = contrast_ratio(colors.text_primary, colors.card_bg);
        let text_on_plot = contrast_ratio(colors.text_primary, colors.plot_bg);
        let active_frame_on_plot = contrast_ratio(colors.active_frame_stroke, colors.plot_bg);
        let forward_grain_on_plot = contrast_ratio(colors.grain_forward, colors.plot_bg);
        let reverse_grain_on_plot = contrast_ratio(colors.grain_reverse, colors.plot_bg);
        let formant_on_plot = contrast_ratio(colors.formant_envelope, colors.plot_bg);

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
            active_frame_on_plot >= 3.0,
            "active_frame_on_plot failed for {theme_id:?}: {active_frame_on_plot}"
        );
        assert!(
            forward_grain_on_plot >= 3.0,
            "forward_grain_on_plot failed for {theme_id:?}: {forward_grain_on_plot}"
        );
        assert!(
            reverse_grain_on_plot >= 3.0,
            "reverse_grain_on_plot failed for {theme_id:?}: {reverse_grain_on_plot}"
        );
        assert!(
            formant_on_plot >= 3.0,
            "formant_on_plot failed for {theme_id:?}: {formant_on_plot}"
        );
    }
}

#[test]
fn full_load_primitive_budget() {
    let viewports = [Vec2::new(1280.0, 800.0), Vec2::new(1024.0, 720.0)];

    for theme_id in DawThemeId::ALL {
        for view_mode in CanvasViewMode::ALL {
            let state = WavetableGrainCanvasState::full_load_showcase(theme_id, view_mode);
            for viewport in viewports {
                let layout = WavetableGrainCanvasLayout::compute(viewport);
                assert!(
                    layout.header_rect.origin.y + layout.header_rect.size.y
                        < layout.terrain_card_rect.origin.y
                );
                assert!(
                    layout.terrain_card_rect.origin.y + layout.terrain_card_rect.size.y
                        < layout.spectrum_card_rect.origin.y
                );
                assert!(
                    layout.spectrum_card_rect.origin.y + layout.spectrum_card_rect.size.y
                        < layout.footer_rect.origin.y
                );
                assert!(layout.footer_rect.origin.y + layout.footer_rect.size.y <= viewport.y);

                let (cmds, stats) =
                    build_wavetable_grain_canvas_commands_with_stats(&state, viewport, theme_id);
                let direct_cmds = build_wavetable_grain_canvas_commands(&state, viewport, theme_id);
                assert_eq!(cmds.len(), direct_cmds.len());
                assert_eq!(cmds.len(), stats.total_primitives);
                assert!(
                    stats.total_primitives <= WAVETABLE_GRAIN_CANVAS_MAX_PRIMITIVES,
                    "total primitives exceeded budget: {}",
                    stats.total_primitives
                );
                assert!(stats.chrome_primitives <= 48);
                assert!(stats.terrain_primitives <= 720);
                assert!(stats.spectrum_primitives <= 160);
                assert!(stats.grain_primitives <= 320);
                assert!(stats.interaction_primitives <= 52);
                assert!(stats.total_primitives >= 900);

                for cmd in &cmds {
                    assert_command_within_viewport(cmd, viewport);
                }
            }
        }
    }
}

#[test]
fn interactive_hit_testing_and_state_transitions() {
    let viewport = Vec2::new(1280.0, 800.0);
    let layout = WavetableGrainCanvasLayout::compute(viewport);
    let mut state = WavetableGrainCanvasState::full_load_showcase(
        DawThemeId::Dark,
        CanvasViewMode::DualOverlay,
    );

    for (idx, expected_mode) in CanvasViewMode::ALL.iter().enumerate() {
        let rect = layout.view_mode_rects[idx];
        let pt = Vec2::new(rect.origin.x + rect.size.x * 0.5, rect.origin.y + 12.0);
        let actions = handle_wavetable_grain_pointer(&state, viewport, pt, PointerPhase::Down);
        assert_eq!(
            actions,
            vec![WavetableGrainCanvasAction::SelectViewMode(*expected_mode)]
        );
        for action in &actions {
            apply_canvas_action(&mut state, action);
        }
        assert_eq!(state.view_mode, *expected_mode);
    }

    for (idx, expected_window) in GrainWindowKindMirror::ALL.iter().enumerate() {
        let rect = layout.window_pill_rects[idx];
        let pt = Vec2::new(rect.origin.x + rect.size.x * 0.5, rect.origin.y + 12.0);
        let actions = handle_wavetable_grain_pointer(&state, viewport, pt, PointerPhase::Down);
        assert_eq!(
            actions,
            vec![WavetableGrainCanvasAction::SelectWindowKind(
                *expected_window
            )]
        );
        for action in &actions {
            apply_canvas_action(&mut state, action);
        }
        assert_eq!(state.window_kind, *expected_window);
    }

    let terrain_pt = Vec2::new(
        layout.terrain_plot_rect.origin.x + layout.terrain_plot_rect.size.x * 0.5,
        layout.terrain_plot_rect.origin.y + layout.terrain_plot_rect.size.y * 0.5,
    );
    let down = handle_wavetable_grain_pointer(&state, viewport, terrain_pt, PointerPhase::Down);
    for action in &down {
        apply_canvas_action(&mut state, action);
    }
    assert_eq!(state.active_drag, CanvasDragTarget::TerrainMorph);

    let below_terrain = Vec2::new(terrain_pt.x, layout.terrain_plot_rect.origin.y + 2000.0);
    let moved = handle_wavetable_grain_pointer(&state, viewport, below_terrain, PointerPhase::Move);
    for action in &moved {
        apply_canvas_action(&mut state, action);
    }
    assert!((state.morph_position - 1.0).abs() < 1e-4);
    assert_eq!(state.active_frame_one_based(), WAVETABLE_TOTAL_FRAMES);

    let up = handle_wavetable_grain_pointer(&state, viewport, below_terrain, PointerPhase::Up);
    for action in &up {
        apply_canvas_action(&mut state, action);
    }
    assert_eq!(state.active_drag, CanvasDragTarget::None);

    let handle_pt = layout.formant_handle_center(state.formant_shift_st);
    let down_formant =
        handle_wavetable_grain_pointer(&state, viewport, handle_pt, PointerPhase::Down);
    for action in &down_formant {
        apply_canvas_action(&mut state, action);
    }
    assert_eq!(state.active_drag, CanvasDragTarget::FormantHandle);

    let far_left = Vec2::new(-100.0, handle_pt.y);
    let move_left = handle_wavetable_grain_pointer(&state, viewport, far_left, PointerPhase::Move);
    for action in &move_left {
        apply_canvas_action(&mut state, action);
    }
    assert!((state.formant_shift_st - FORMANT_SHIFT_MIN_ST).abs() < 1e-4);

    let far_right = Vec2::new(5000.0, handle_pt.y);
    let move_right =
        handle_wavetable_grain_pointer(&state, viewport, far_right, PointerPhase::Move);
    for action in &move_right {
        apply_canvas_action(&mut state, action);
    }
    assert!((state.formant_shift_st - FORMANT_SHIFT_MAX_ST).abs() < 1e-4);

    let up_formant = handle_wavetable_grain_pointer(&state, viewport, far_right, PointerPhase::Up);
    for action in &up_formant {
        apply_canvas_action(&mut state, action);
    }
    assert_eq!(state.active_drag, CanvasDragTarget::None);

    let prev_morph = state.morph_position;
    apply_canvas_action(
        &mut state,
        &WavetableGrainCanvasAction::SetMorphPosition {
            position_norm: f32::NAN,
        },
    );
    assert!((state.morph_position - prev_morph).abs() < 1e-6);
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("WAVETABLE_GRAIN_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create wavetable grain capture dir");
    }

    let cases = [
        (
            "wavetable_grain_canvas_dark_1280x800",
            DawThemeId::Dark,
            CanvasViewMode::DualOverlay,
            GrainWindowKindMirror::Hann,
        ),
        (
            "wavetable_grain_canvas_light_1280x800",
            DawThemeId::Light,
            CanvasViewMode::DualOverlay,
            GrainWindowKindMirror::Tukey,
        ),
        (
            "wavetable_grain_canvas_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            CanvasViewMode::IsometricTerrain,
            GrainWindowKindMirror::Blackman,
        ),
        (
            "wavetable_grain_canvas_high_contrast_1280x800",
            DawThemeId::HighContrast,
            CanvasViewMode::DualOverlay,
            GrainWindowKindMirror::Gaussian,
        ),
    ];

    let width = 1280_u32;
    let height = 800_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id, view_mode, window_kind) in cases {
        let mut state = WavetableGrainCanvasState::full_load_showcase(theme_id, view_mode);
        apply_canvas_action(
            &mut state,
            &WavetableGrainCanvasAction::SelectWindowKind(window_kind),
        );
        let app = WavetableGrainCanvasHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render wavetable grain canvas frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_WAVETABLE_GRAIN_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_WAVETABLE_GRAIN_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save wavetable grain canvas png");
        }
        rendered.push(img);
    }

    if rendered.len() >= 2 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}
