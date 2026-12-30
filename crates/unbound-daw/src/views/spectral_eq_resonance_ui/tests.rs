use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::spectral_eq_resonance_ui::SpectralEqResonanceHarnessApp;
use crate::views::spectral_eq_resonance_ui::copy::{
    UI_COPY_CATALOG, format_db_signed, format_freq_hz_zh, format_node_label_zh,
    format_percent_norm, format_weight_anchor_label_zh,
};
use crate::views::spectral_eq_resonance_ui::render::{
    KEY_SPECTRAL_EQ_RESONANCE_CANVAS, KEY_SPECTRAL_EQ_RESONANCE_ROOT,
    build_spectral_eq_resonance_commands_with_stats,
};
use crate::views::spectral_eq_resonance_ui::state::{
    PointerPhase, SPECTRAL_EQ_RESONANCE_MAX_PRIMITIVES, SpectralEqHitTarget,
    SpectralEqResonanceLayout, SpectralEqResonanceUiState, SpectralEqUiAction,
    apply_spectral_eq_action, eq_db_to_y, freq_to_x, handle_pointer_event, hit_test_spectral_eq,
};
use crate::views::spectral_eq_resonance_ui::theme_bridge::SpectralEqResonanceTheme;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/spectral_eq_resonance_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read spectral_eq_resonance_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn assert_command_bounds_finite(cmd: &Draw2dCommand, width_px: f32, height_px: f32) {
    let tol = 2.0_f32;
    match cmd {
        Draw2dCommand::RoundedRect { rect, .. } => {
            assert!(rect.origin.x.is_finite() && rect.origin.y.is_finite());
            assert!(rect.size.x.is_finite() && rect.size.y.is_finite());
            assert!(rect.origin.x >= -tol && rect.origin.y >= -tol);
            assert!(rect.origin.x + rect.size.x <= width_px + tol);
            assert!(rect.origin.y + rect.size.y <= height_px + tol);
        }
        Draw2dCommand::Line { start, end, .. } => {
            assert!(start.x.is_finite() && start.y.is_finite());
            assert!(end.x.is_finite() && end.y.is_finite());
            assert!(start.x >= -tol && start.x <= width_px + tol);
            assert!(end.x >= -tol && end.x <= width_px + tol);
            assert!(start.y >= -tol && start.y <= height_px + tol);
            assert!(end.y >= -tol && end.y <= height_px + tol);
        }
        Draw2dCommand::Circle { center, radius, .. } => {
            assert!(center.x.is_finite() && center.y.is_finite() && radius.is_finite());
            assert!(center.x >= -tol && center.x <= width_px + tol);
            assert!(center.y >= -tol && center.y <= height_px + tol);
        }
        Draw2dCommand::FillPolygon { points, .. } => {
            for pt in points {
                assert!(pt.x.is_finite() && pt.y.is_finite());
                assert!(pt.x >= -tol && pt.x <= width_px + tol);
                assert!(pt.y >= -tol && pt.y <= height_px + tol);
            }
        }
        Draw2dCommand::Text { bounds, .. } => {
            assert!(bounds.origin.x.is_finite() && bounds.origin.y.is_finite());
            assert!(bounds.size.x.is_finite() && bounds.size.y.is_finite());
            assert!(bounds.origin.x >= -tol && bounds.origin.y >= -tol);
            assert!(bounds.origin.x + bounds.size.x <= width_px + tol);
            assert!(bounds.origin.y + bounds.size.y <= height_px + tol);
        }
        _ => {}
    }
}

#[test]
fn source_hygiene_guard() {
    let files = source_files();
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
    let required_terms = [
        "频谱动态均衡",
        "共振抑制",
        "掩蔽碰撞高亮",
        "动态范围",
        "深度",
        "锐度",
        "选择性",
        "柔顺模式",
        "精准模式",
        "中置",
        "侧翼",
    ];
    for term in required_terms {
        assert!(
            UI_COPY_CATALOG.contains(&term),
            "missing required Chinese term: {term}"
        );
    }

    let forbidden = [
        "TODO",
        "FIXME",
        "SPECDYN",
        "RFC",
        "Wave-1",
        "FabFilter",
        "Pro-Q",
        "soothe2",
        "Spiff",
        "Neutron",
        "Draw2dCommand",
        "OffscreenTestHarness",
        "StudioThemeTokens",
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

    assert_eq!(format_freq_hz_zh(82.0), "82 Hz");
    assert_eq!(format_freq_hz_zh(2650.0), "2.65 kHz");
    assert_eq!(format_freq_hz_zh(16_500.0), "16.5 kHz");
    assert_eq!(format_db_signed(3.6), "+3.6 dB");
    assert_eq!(format_db_signed(-4.8), "-4.8 dB");
    assert_eq!(format_db_signed(0.0), "0.0 dB");
    assert_eq!(format_percent_norm(0.68), "68%");
    assert_eq!(format_node_label_zh(7), "节点 7");
    assert_eq!(format_weight_anchor_label_zh(2), "权重 3");
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let theme = SpectralEqResonanceTheme::from_theme(theme_id);
        let min_body = theme_id.min_body_contrast_ratio();

        let text_on_panel = contrast_ratio(theme.text_primary, theme.panel_bg);
        let text_on_card = contrast_ratio(theme.text_primary, theme.card_bg);
        let text_on_canvas = contrast_ratio(theme.text_primary, theme.canvas_bg);
        let lcd_contrast = contrast_ratio(theme.lcd_digits, theme.lcd_bg);

        let static_eq_on_canvas = contrast_ratio(theme.static_eq_curve, theme.canvas_bg);
        let dynamic_eq_on_canvas = contrast_ratio(theme.dynamic_eq_curve, theme.canvas_bg);
        let resonance_on_canvas = contrast_ratio(theme.resonance_curve, theme.canvas_bg);
        let collision_on_canvas = contrast_ratio(theme.collision_hot, theme.canvas_bg);
        let sidechain_on_canvas = contrast_ratio(theme.sidechain_curve, theme.canvas_bg);
        let weight_on_canvas = contrast_ratio(theme.weight_anchor, theme.canvas_bg);

        assert!(
            text_on_panel >= min_body,
            "text_on_panel failed for {theme_id:?}: {text_on_panel} < {min_body}"
        );
        assert!(
            text_on_card >= min_body,
            "text_on_card failed for {theme_id:?}: {text_on_card} < {min_body}"
        );
        assert!(
            text_on_canvas >= min_body,
            "text_on_canvas failed for {theme_id:?}: {text_on_canvas} < {min_body}"
        );
        assert!(
            lcd_contrast >= 4.5,
            "lcd_contrast failed for {theme_id:?}: {lcd_contrast}"
        );
        assert!(
            static_eq_on_canvas >= 3.0,
            "static_eq_on_canvas failed for {theme_id:?}: {static_eq_on_canvas}"
        );
        assert!(
            dynamic_eq_on_canvas >= 3.0,
            "dynamic_eq_on_canvas failed for {theme_id:?}: {dynamic_eq_on_canvas}"
        );
        assert!(
            resonance_on_canvas >= 3.0,
            "resonance_on_canvas failed for {theme_id:?}: {resonance_on_canvas}"
        );
        assert!(
            collision_on_canvas >= 3.0,
            "collision_on_canvas failed for {theme_id:?}: {collision_on_canvas}"
        );
        assert!(
            sidechain_on_canvas >= 3.0,
            "sidechain_on_canvas failed for {theme_id:?}: {sidechain_on_canvas}"
        );
        assert!(
            weight_on_canvas >= 3.0,
            "weight_on_canvas failed for {theme_id:?}: {weight_on_canvas}"
        );
    }
}

#[test]
fn full_load_primitive_budget_four_themes_two_viewports() {
    let viewports = [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)];
    for theme_id in DawThemeId::ALL {
        let state = SpectralEqResonanceUiState::studio_showcase(theme_id);
        assert_eq!(state.eq_nodes.len(), 12);
        for (w, h) in viewports {
            let (cmds, stats) = build_spectral_eq_resonance_commands_with_stats(&state, w, h);
            assert_eq!(cmds.len(), stats.total_primitives);
            assert_eq!(
                stats.total_primitives,
                stats.spectrum_primitives + stats.overlay_primitives
            );
            assert!(
                stats.total_primitives <= SPECTRAL_EQ_RESONANCE_MAX_PRIMITIVES,
                "primitive budget exceeded for {theme_id:?} @ {w}x{h}: {}",
                stats.total_primitives
            );
            assert!(stats.spectrum_primitives <= 400);
            assert!(stats.overlay_primitives <= 880);
            assert!(stats.total_primitives >= 300);

            for cmd in &cmds {
                assert_command_bounds_finite(cmd, w, h);
            }
        }
    }
}

#[test]
fn interactive_hit_testing_and_state_machine() {
    let w = 1280.0_f32;
    let h = 800.0_f32;
    let mut state = SpectralEqResonanceUiState::studio_showcase(DawThemeId::Dark);
    let layout = SpectralEqResonanceLayout::compute(w, h);

    let node3 = state.eq_nodes[2].clone();
    let node3_pt = Vec2::new(
        freq_to_x(node3.freq_hz, layout.plot_rect),
        eq_db_to_y(node3.static_gain_db, layout.plot_rect),
    );
    assert_eq!(
        hit_test_spectral_eq(&state, w, h, node3_pt),
        Some(SpectralEqHitTarget::EqNode(3))
    );
    let select_act = handle_pointer_event(&state, w, h, node3_pt, PointerPhase::Down);
    assert_eq!(select_act, Some(SpectralEqUiAction::SelectNode(3)));
    if let Some(a) = select_act {
        apply_spectral_eq_action(&mut state, &a);
    }
    assert_eq!(state.selected_node().map(|n| n.node_id), Some(3));

    let drag_pt = Vec2::new(
        freq_to_x(520.0, layout.plot_rect),
        eq_db_to_y(6.5, layout.plot_rect),
    );
    let drag_act = handle_pointer_event(&state, w, h, drag_pt, PointerPhase::Move);
    assert!(matches!(
        drag_act,
        Some(SpectralEqUiAction::DragNode { node_id: 3, .. })
    ));
    if let Some(a) = drag_act {
        apply_spectral_eq_action(&mut state, &a);
    }
    let updated = &state.eq_nodes[2];
    assert!((updated.freq_hz - 520.0).abs() < 12.0);
    assert!((updated.static_gain_db - 6.5).abs() < 0.5);

    let dyn_pt = Vec2::new(
        layout.dyn_range_slider_rect.origin.x + layout.dyn_range_slider_rect.size.x * 0.25,
        layout.dyn_range_slider_rect.origin.y + 10.0,
    );
    let dyn_act = handle_pointer_event(&state, w, h, dyn_pt, PointerPhase::Down);
    assert!(matches!(
        dyn_act,
        Some(SpectralEqUiAction::AdjustNodeDynamicRange { node_id: 3, .. })
    ));
    if let Some(a) = dyn_act {
        apply_spectral_eq_action(&mut state, &a);
    }
    assert!(state.eq_nodes[2].dynamic_range_db < -10.0);

    let anchor = state.resonance_weight_anchors()[1];
    let anchor_pt = Vec2::new(
        freq_to_x(anchor.freq_hz, layout.plot_rect),
        eq_db_to_y(anchor.weight_db, layout.plot_rect),
    );
    let prev_sharp = state.resonance_sharpness_norm;
    let anchor_act = handle_pointer_event(&state, w, h, anchor_pt, PointerPhase::Down);
    assert!(matches!(
        anchor_act,
        Some(SpectralEqUiAction::AdjustWeightAnchor {
            anchor_index: 1,
            ..
        })
    ));
    if let Some(a) = anchor_act {
        apply_spectral_eq_action(&mut state, &a);
    }
    assert!((state.resonance_sharpness_norm - prev_sharp).abs() > 0.01);

    let sc_pt = Vec2::new(
        layout.sidechain_toggle_rect.origin.x + 12.0,
        layout.sidechain_toggle_rect.origin.y + 12.0,
    );
    let sc_act = handle_pointer_event(&state, w, h, sc_pt, PointerPhase::Down);
    assert_eq!(sc_act, Some(SpectralEqUiAction::ToggleSidechainOverlay));
    if let Some(a) = sc_act {
        apply_spectral_eq_action(&mut state, &a);
    }
    assert!(!state.show_sidechain_overlay);

    let col_pt = Vec2::new(
        layout.collision_toggle_rect.origin.x + 12.0,
        layout.collision_toggle_rect.origin.y + 12.0,
    );
    let col_act = handle_pointer_event(&state, w, h, col_pt, PointerPhase::Down);
    assert_eq!(col_act, Some(SpectralEqUiAction::ToggleCollisionHeatmap));
    if let Some(a) = col_act {
        apply_spectral_eq_action(&mut state, &a);
    }
    assert!(!state.show_collision_heatmap);

    let mode_pt = Vec2::new(
        layout.mode_toggle_rect.origin.x + 12.0,
        layout.mode_toggle_rect.origin.y + 12.0,
    );
    let mode_act = handle_pointer_event(&state, w, h, mode_pt, PointerPhase::Down);
    assert_eq!(mode_act, Some(SpectralEqUiAction::ToggleResonanceSoftMode));
    if let Some(a) = mode_act {
        apply_spectral_eq_action(&mut state, &a);
    }
    assert!(!state.resonance_soft_mode);

    let res_pt = Vec2::new(
        layout.resonance_toggle_rect.origin.x + 12.0,
        layout.resonance_toggle_rect.origin.y + 12.0,
    );
    let res_act = handle_pointer_event(&state, w, h, res_pt, PointerPhase::Down);
    assert_eq!(res_act, Some(SpectralEqUiAction::ToggleResonanceEnabled));
    if let Some(a) = res_act {
        apply_spectral_eq_action(&mut state, &a);
    }
    assert!(!state.resonance_enabled);

    apply_spectral_eq_action(
        &mut state,
        &SpectralEqUiAction::DragNode {
            node_id: 3,
            freq_hz: f32::NAN,
            static_gain_db: f32::INFINITY,
        },
    );
    assert!(state.eq_nodes[2].freq_hz.is_finite());
    assert!(state.eq_nodes[2].static_gain_db.is_finite());
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("SPECTRAL_EQ_RESONANCE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create spectral eq resonance capture dir");
    }

    let cases = [
        (
            "spectral_eq_resonance_dark_1280x800",
            DawThemeId::Dark,
            SpectralEqResonanceUiState::studio_showcase(DawThemeId::Dark),
        ),
        (
            "spectral_eq_resonance_light_1280x800",
            DawThemeId::Light,
            SpectralEqResonanceUiState::studio_showcase(DawThemeId::Light),
        ),
        (
            "spectral_eq_resonance_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            SpectralEqResonanceUiState::studio_showcase(DawThemeId::WarmAnalog),
        ),
        (
            "spectral_eq_resonance_high_contrast_1280x800",
            DawThemeId::HighContrast,
            SpectralEqResonanceUiState::studio_showcase(DawThemeId::HighContrast),
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id, state) in cases {
        let app = SpectralEqResonanceHarnessApp::new(state, 1280.0, 800.0);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render spectral eq resonance frame");

        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPECTRAL_EQ_RESONANCE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPECTRAL_EQ_RESONANCE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save spectral eq resonance png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}
