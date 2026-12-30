use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::granular_mod_matrix_ui::copy::{
    UI_COPY_CATALOG, format_active_slots, format_bound_targets, format_density_readout,
    format_percent, format_pitch_readout, format_signed_depth, format_slot_index,
    format_spray_readout, format_window_readout,
};
use crate::views::granular_mod_matrix_ui::{
    FOOTER_BAR_MAX_PRIMITIVES, GRANULAR_MOD_MATRIX_MAX_PRIMITIVES,
    GRANULAR_SYNTH_COMBINED_MAX_PRIMITIVES, GrainWindowKind, GranularModMatrixAction,
    GranularModMatrixColors, GranularModMatrixHarnessApp, GranularModMatrixLayoutMetrics,
    GranularModMatrixState, GranularModMatrixView, HEADER_BAR_MAX_PRIMITIVES,
    KEY_GRANULAR_MOD_MATRIX_CANVAS, KEY_GRANULAR_MOD_MATRIX_ROOT, MACRO_CARD_MAX_PRIMITIVES,
    MACRO_PANEL_MAX_PRIMITIVES, MATRIX_PANEL_MAX_PRIMITIVES, MOD_SLOT_COUNT, MatrixPage, ModSource,
    ModTarget, WAVETABLE_GRAIN_CANVAS_BUDGET_PRIMITIVES, apply_granular_mod_matrix_action,
    build_granular_mod_matrix_commands, hit_test_action,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::{DawThemeId, tokens_for};

fn panel_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir
        .join("src")
        .join("views")
        .join("granular_mod_matrix_ui");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read granular mod matrix ui dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.origin.x < b.origin.x + b.size.x - 0.5
        && a.origin.x + a.size.x > b.origin.x + 0.5
        && a.origin.y < b.origin.y + b.size.y - 0.5
        && a.origin.y + a.size.y > b.origin.y + 0.5
}

fn rect_within(inner: Rect, outer: Rect) -> bool {
    inner.origin.x >= outer.origin.x - 1.0
        && inner.origin.y >= outer.origin.y - 1.0
        && inner.origin.x + inner.size.x <= outer.origin.x + outer.size.x + 1.0
        && inner.origin.y + inner.size.y <= outer.origin.y + outer.size.y + 1.0
}

#[test]
fn source_hygiene_guard() {
    let files = panel_source_files();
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
    let hardcoded_from_rgba = concat!("Draw2d", "Color::", "from_rgba");
    let hardcoded_rgba8_new = concat!("Rgba8", "::", "new(");
    let hardcoded_rgba8_rgb = concat!("Rgba8", "::", "rgb(");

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
            "forbidden kw u found in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden kw e found in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden map found in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden set found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded rgba found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_from_rgba),
            "hardcoded from_rgba found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba8_new),
            "hardcoded rgba8 new found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba8_rgb),
            "hardcoded rgba8 rgb found in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "unwrap found in {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "expect found in {file_name}"
            );
            assert!(!content.contains(panic_macro), "panic found in {file_name}");
            assert!(!content.contains(todo_macro), "todo found in {file_name}");
            assert!(
                !content.contains(unimpl_macro),
                "unimplemented found in {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "GRANMORPH",
        "RFC",
        "DSP",
        "LUT",
        "POD",
        "FFT",
        "Draw2dCommand",
        "Draw2d",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        "Rgba",
        "NaN",
        "ADR",
        "JSON",
        "LFO",
        "ADSR",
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

    assert_eq!(format_percent(0.74), "74%");
    assert_eq!(format_signed_depth(0.68), "+68%");
    assert_eq!(format_signed_depth(-0.45), "-45%");
    assert_eq!(format_density_readout(96.0), "密度 96 赫兹");
    assert_eq!(format_spray_readout(0.44), "喷雾 44%");
    assert_eq!(format_pitch_readout(3.5), "音高 +3.5 半音");
    assert_eq!(format_window_readout(GrainWindowKind::Hann), "窗形 汉宁窗");
    assert_eq!(format_active_slots(16, 16), "活跃 16/16");
    assert_eq!(format_bound_targets(2), "绑定 2 槽");
    assert_eq!(format_slot_index(0), "01");
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = GranularModMatrixColors::for_theme(theme_id);
        let text_floor = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };

        assert!(
            contrast_ratio(colors.text_primary, colors.canvas_bg) >= text_floor,
            "text_primary on canvas_bg failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.panel_bg) >= text_floor,
            "text_primary on panel_bg failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.card_bg) >= text_floor,
            "text_primary on card_bg failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.selection_fill) >= 4.5,
            "text_primary on selection_fill failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_on_accent, colors.accent_primary) >= 4.5,
            "text_on_accent on accent_primary failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5,
            "lcd_digits on lcd_bg failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.accent_primary, colors.panel_bg) >= 3.0,
            "accent_primary on panel_bg failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.positive_mod, colors.meter_track) >= 3.0,
            "positive_mod on meter_track failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.negative_mod, colors.meter_track) >= 3.0,
            "negative_mod on meter_track failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.positive_mod, colors.card_bg) >= 3.0,
            "positive_mod on card_bg failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.negative_mod, colors.card_bg) >= 3.0,
            "negative_mod on card_bg failed for {theme_id:?}"
        );
    }
}

#[test]
fn full_load_primitive_budget() {
    const _: () = assert!(
        WAVETABLE_GRAIN_CANVAS_BUDGET_PRIMITIVES + GRANULAR_MOD_MATRIX_MAX_PRIMITIVES
            <= GRANULAR_SYNTH_COMBINED_MAX_PRIMITIVES
    );
    assert_eq!(GRANULAR_MOD_MATRIX_MAX_PRIMITIVES, 1050);
    assert_eq!(
        WAVETABLE_GRAIN_CANVAS_BUDGET_PRIMITIVES + GRANULAR_MOD_MATRIX_MAX_PRIMITIVES,
        2350
    );

    let viewports = [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)];
    for (w, h) in viewports {
        let bounds = Rect::new(0.0, 0.0, w, h);
        let layout = GranularModMatrixLayoutMetrics::compute(bounds);

        assert!(rect_within(layout.header_rect, bounds));
        assert!(rect_within(layout.macro_panel_rect, bounds));
        assert!(rect_within(layout.matrix_panel_rect, bounds));
        assert!(rect_within(layout.footer_rect, bounds));
        assert!(!rects_overlap(layout.header_rect, layout.macro_panel_rect));
        assert!(!rects_overlap(
            layout.macro_panel_rect,
            layout.matrix_panel_rect
        ));
        assert!(!rects_overlap(layout.matrix_panel_rect, layout.footer_rect));

        for i in 0..layout.macro_card_rects.len() {
            assert!(rect_within(
                layout.macro_card_rects[i],
                layout.macro_panel_rect
            ));
            for j in (i + 1)..layout.macro_card_rects.len() {
                assert!(!rects_overlap(
                    layout.macro_card_rects[i],
                    layout.macro_card_rects[j]
                ));
            }
        }

        for row in &layout.matrix_rows {
            assert!(rect_within(row.row_rect, layout.matrix_panel_rect));
            assert!(!rects_overlap(row.enable_rect, row.source_rect));
            assert!(!rects_overlap(row.source_rect, row.target_rect));
            assert!(!rects_overlap(row.target_rect, row.depth_bar_rect));
            assert!(!rects_overlap(row.depth_bar_rect, row.live_dot_rect));
            assert!(!rects_overlap(row.live_dot_rect, row.invert_rect));
            assert!(!rects_overlap(row.invert_rect, row.delete_rect));
        }

        for theme_id in DawThemeId::ALL {
            let state = GranularModMatrixState::demo_full_load(theme_id);
            let theme = tokens_for(theme_id);
            let mut cmds = Vec::new();
            let stats = GranularModMatrixView::render_with_stats(&mut cmds, bounds, theme, &state);

            assert!(stats.header_primitives <= HEADER_BAR_MAX_PRIMITIVES);
            assert!(stats.macro_primitives <= MACRO_PANEL_MAX_PRIMITIVES);
            assert!(stats.max_macro_card_primitives <= MACRO_CARD_MAX_PRIMITIVES);
            assert!(stats.matrix_primitives <= MATRIX_PANEL_MAX_PRIMITIVES);
            assert!(stats.footer_primitives <= FOOTER_BAR_MAX_PRIMITIVES);
            assert!(stats.total_primitives <= GRANULAR_MOD_MATRIX_MAX_PRIMITIVES);
            assert_eq!(stats.total_primitives, cmds.len());

            for cmd in &cmds {
                match *cmd {
                    Draw2dCommand::RoundedRect { rect, .. } => {
                        assert!(
                            rect_within(rect, bounds),
                            "rounded rect out of bounds at {w}x{h}: {rect:?}"
                        );
                    }
                    Draw2dCommand::Circle { center, radius, .. } => {
                        assert!(center.x - radius >= -2.0 && center.x + radius <= w + 2.0);
                        assert!(center.y - radius >= -2.0 && center.y + radius <= h + 2.0);
                    }
                    Draw2dCommand::Line { start, end, .. } => {
                        assert!(start.x >= -2.0 && start.x <= w + 2.0);
                        assert!(start.y >= -2.0 && start.y <= h + 2.0);
                        assert!(end.x >= -2.0 && end.x <= w + 2.0);
                        assert!(end.y >= -2.0 && end.y <= h + 2.0);
                    }
                    _ => {}
                }
            }

            let standalone_cmds =
                build_granular_mod_matrix_commands(&state, Vec2::new(w, h), theme_id);
            assert_eq!(standalone_cmds.len(), stats.total_primitives);
        }
    }
}

#[test]
fn interactive_hit_testing_and_state_transitions() {
    let mut state = GranularModMatrixState::demo_full_load(DawThemeId::Dark);
    let bounds = Rect::new(0.0, 0.0, 1280.0, 800.0);
    let layout = GranularModMatrixLayoutMetrics::compute(bounds);

    let macro_3_center = Vec2::new(
        layout.macro_card_rects[3].origin.x + 20.0,
        layout.macro_card_rects[3].origin.y + 20.0,
    );
    assert_eq!(
        hit_test_action(&state, bounds, macro_3_center),
        Some(GranularModMatrixAction::SelectMacro(3))
    );
    apply_granular_mod_matrix_action(&mut state, &GranularModMatrixAction::SelectMacro(3));
    assert_eq!(state.selected_macro, 3);

    apply_granular_mod_matrix_action(
        &mut state,
        &GranularModMatrixAction::DragMacroDelta {
            macro_index: 3,
            delta_norm: 0.90,
        },
    );
    assert!((state.macros[3].value_norm - 1.0).abs() < 1e-5);
    apply_granular_mod_matrix_action(
        &mut state,
        &GranularModMatrixAction::SetMacroValue {
            macro_index: 3,
            value_norm: f32::NAN,
        },
    );
    assert!((state.macros[3].value_norm - 0.0).abs() < 1e-5);

    let page_2_center = Vec2::new(
        layout.page_second_rect.origin.x + 12.0,
        layout.page_second_rect.origin.y + 10.0,
    );
    assert_eq!(
        hit_test_action(&state, bounds, page_2_center),
        Some(GranularModMatrixAction::SetMatrixPage(
            MatrixPage::SecondHalf
        ))
    );
    apply_granular_mod_matrix_action(
        &mut state,
        &GranularModMatrixAction::SetMatrixPage(MatrixPage::SecondHalf),
    );
    assert_eq!(state.active_page, MatrixPage::SecondHalf);
    assert_eq!(state.visible_slot_start(), 8);

    let row0 = layout.matrix_rows[0];
    let enable_pt = Vec2::new(
        row0.enable_rect.origin.x + 8.0,
        row0.enable_rect.origin.y + 8.0,
    );
    assert_eq!(
        hit_test_action(&state, bounds, enable_pt),
        Some(GranularModMatrixAction::ToggleSlotEnabled(8))
    );
    apply_granular_mod_matrix_action(&mut state, &GranularModMatrixAction::ToggleSlotEnabled(8));
    assert!(!state.slots[8].enabled);

    let source_pt = Vec2::new(
        row0.source_rect.origin.x + 10.0,
        row0.source_rect.origin.y + 8.0,
    );
    assert_eq!(
        hit_test_action(&state, bounds, source_pt),
        Some(GranularModMatrixAction::CycleSlotSource(8))
    );
    let prev_src = state.slots[8].source;
    apply_granular_mod_matrix_action(&mut state, &GranularModMatrixAction::CycleSlotSource(8));
    assert_eq!(state.slots[8].source, prev_src.next());

    let target_pt = Vec2::new(
        row0.target_rect.origin.x + 10.0,
        row0.target_rect.origin.y + 8.0,
    );
    assert_eq!(
        hit_test_action(&state, bounds, target_pt),
        Some(GranularModMatrixAction::CycleSlotTarget(8))
    );
    let prev_dst = state.slots[8].target;
    apply_granular_mod_matrix_action(&mut state, &GranularModMatrixAction::CycleSlotTarget(8));
    assert_eq!(state.slots[8].target, prev_dst.next());

    let depth_before = state.slots[8].depth;
    let invert_pt = Vec2::new(
        row0.invert_rect.origin.x + 8.0,
        row0.invert_rect.origin.y + 8.0,
    );
    assert_eq!(
        hit_test_action(&state, bounds, invert_pt),
        Some(GranularModMatrixAction::InvertSlotPolarity(8))
    );
    apply_granular_mod_matrix_action(&mut state, &GranularModMatrixAction::InvertSlotPolarity(8));
    assert!((state.slots[8].depth + depth_before).abs() < 1e-5);

    let depth_pt = Vec2::new(
        row0.depth_bar_rect.origin.x + 4.0,
        row0.depth_bar_rect.origin.y + 8.0,
    );
    if let Some(action) = hit_test_action(&state, bounds, depth_pt) {
        apply_granular_mod_matrix_action(&mut state, &action);
        assert!(state.slots[8].depth < 0.0);
        assert!(state.slots[8].enabled);
    } else {
        unreachable!("depth bar hit test must return action");
    }

    let delete_pt = Vec2::new(
        row0.delete_rect.origin.x + 8.0,
        row0.delete_rect.origin.y + 8.0,
    );
    assert_eq!(
        hit_test_action(&state, bounds, delete_pt),
        Some(GranularModMatrixAction::DeleteSlot(8))
    );
    apply_granular_mod_matrix_action(&mut state, &GranularModMatrixAction::DeleteSlot(8));
    assert!(!state.slots[8].enabled);
    assert!((state.slots[8].depth - 0.0).abs() < 1e-5);

    let win_pt = Vec2::new(
        layout.window_pill_rects[3].origin.x + 10.0,
        layout.window_pill_rects[3].origin.y + 10.0,
    );
    assert_eq!(
        hit_test_action(&state, bounds, win_pt),
        Some(GranularModMatrixAction::SelectWindowKind(
            GrainWindowKind::Gaussian
        ))
    );
    apply_granular_mod_matrix_action(
        &mut state,
        &GranularModMatrixAction::SelectWindowKind(GrainWindowKind::Gaussian),
    );
    assert_eq!(state.summary.window_kind, GrainWindowKind::Gaussian);

    let formant_pt = Vec2::new(
        layout.formant_toggle_rect.origin.x + 10.0,
        layout.formant_toggle_rect.origin.y + 10.0,
    );
    assert_eq!(
        hit_test_action(&state, bounds, formant_pt),
        Some(GranularModMatrixAction::ToggleFormantPreserve)
    );
    let prev_formant = state.summary.formant_preserve;
    apply_granular_mod_matrix_action(&mut state, &GranularModMatrixAction::ToggleFormantPreserve);
    assert_eq!(state.summary.formant_preserve, !prev_formant);

    apply_granular_mod_matrix_action(&mut state, &GranularModMatrixAction::ClearAllRoutes);
    assert_eq!(state.active_slot_count(), 0);

    apply_granular_mod_matrix_action(&mut state, &GranularModMatrixAction::ResetDefaultRoutes);
    assert_eq!(state.active_slot_count(), MOD_SLOT_COUNT);
    assert_eq!(state.slots[0].source, ModSource::Macro1);
    assert_eq!(state.slots[0].target, ModTarget::GrainDensity);
}

#[test]
fn offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("GRANULAR_MOD_MATRIX_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create granular mod matrix capture dir");
    }

    let mut warm_state = GranularModMatrixState::demo_full_load(DawThemeId::WarmAnalog);
    apply_granular_mod_matrix_action(&mut warm_state, &GranularModMatrixAction::SelectMacro(2));
    apply_granular_mod_matrix_action(
        &mut warm_state,
        &GranularModMatrixAction::SelectWindowKind(GrainWindowKind::Blackman),
    );

    let mut hc_state = GranularModMatrixState::demo_full_load(DawThemeId::HighContrast);
    apply_granular_mod_matrix_action(
        &mut hc_state,
        &GranularModMatrixAction::SetMatrixPage(MatrixPage::SecondHalf),
    );
    apply_granular_mod_matrix_action(&mut hc_state, &GranularModMatrixAction::SelectMacro(5));
    apply_granular_mod_matrix_action(
        &mut hc_state,
        &GranularModMatrixAction::SelectWindowKind(GrainWindowKind::Gaussian),
    );

    let cases = [
        (
            "granular_mod_matrix_dark_1280x800",
            DawThemeId::Dark,
            GranularModMatrixState::demo_full_load(DawThemeId::Dark),
        ),
        (
            "granular_mod_matrix_light_1280x800",
            DawThemeId::Light,
            GranularModMatrixState::demo_full_load(DawThemeId::Light),
        ),
        (
            "granular_mod_matrix_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            warm_state,
        ),
        (
            "granular_mod_matrix_high_contrast_1280x800",
            DawThemeId::HighContrast,
            hc_state,
        ),
    ];

    let width = 1280u32;
    let height = 800u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id, state) in cases {
        let app = GranularModMatrixHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render granular mod matrix frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_GRANULAR_MOD_MATRIX_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_GRANULAR_MOD_MATRIX_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save granular mod matrix png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[2], full_rect, 4) > 0.10);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.10);
    }
}
