use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::mod_fx_routing_console_ui::copy::{
    COPY_FACTORY_PRESETS, COPY_PRESET_CATEGORIES, UI_COPY_CATALOG,
};
use crate::views::mod_fx_routing_console_ui::state::{
    ConsoleColorMode, ConsoleModInsertion, ConsoleModKind, MODFX_COMBINED_BUDGET_CAP,
    MODFX_CONSOLE_MAX_PRIMITIVES, MODFX_CONSOLE_PRESET_COUNT, ModConsoleIntent, ModFxConsoleLayout,
    ModFxRoutingConsoleState, apply_mod_console_intent,
};
use crate::views::mod_fx_routing_console_ui::theme_bridge::ModFxThemeColors;
use crate::views::mod_fx_routing_console_ui::{
    KEY_MODFX_CONSOLE_CANVAS, KEY_MODFX_CONSOLE_ROOT, ModFxConsoleHarnessApp,
    hit_test_mod_fx_routing_console, render_mod_fx_routing_console,
    render_mod_fx_routing_console_with_stats,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/mod_fx_routing_console_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read mod_fx_routing_console_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn assert_command_within_viewport(cmd: &Draw2dCommand, width: f32, height: f32) {
    let eps = 1.0_f32;
    match cmd {
        Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
            assert!(rect.origin.x >= -eps && rect.origin.y >= -eps);
            assert!(rect.origin.x + rect.size.x <= width + eps);
            assert!(rect.origin.y + rect.size.y <= height + eps);
        }
        Draw2dCommand::Line { start, end, .. } => {
            assert!(start.x >= -eps && start.x <= width + eps);
            assert!(start.y >= -eps && start.y <= height + eps);
            assert!(end.x >= -eps && end.x <= width + eps);
            assert!(end.y >= -eps && end.y <= height + eps);
        }
        Draw2dCommand::Polyline { points, .. } => {
            for pt in points {
                assert!(pt.x >= -eps && pt.x <= width + eps);
                assert!(pt.y >= -eps && pt.y <= height + eps);
            }
        }
        Draw2dCommand::Circle { center, radius, .. } => {
            assert!(center.x - *radius >= -eps);
            assert!(center.y - *radius >= -eps);
            assert!(center.x + *radius <= width + eps);
            assert!(center.y + *radius <= height + eps);
        }
        Draw2dCommand::Text { bounds, .. } => {
            assert!(bounds.origin.x >= -eps && bounds.origin.y >= -eps);
            assert!(bounds.origin.x + bounds.size.x <= width + eps);
            assert!(bounds.origin.y + bounds.size.y <= height + eps);
        }
        _ => {}
    }
}

fn center_of(rect: Rect) -> (f32, f32) {
    (
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn full_load_primitive_budget_four_themes_dual_res() {
    const _: () = assert!(1300 + MODFX_CONSOLE_MAX_PRIMITIVES <= MODFX_COMBINED_BUDGET_CAP);
    const _: () = assert!(MODFX_COMBINED_BUDGET_CAP <= 2400);

    let viewports = [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)];
    for theme_id in DawThemeId::ALL {
        let state = ModFxRoutingConsoleState::full_load_showcase(theme_id);
        for (w, h) in viewports {
            let (cmds, stats) = render_mod_fx_routing_console_with_stats(&state, w, h);
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(stats.preset_bar_primitives <= 180);
            assert!(stats.color_section_primitives <= 310);
            assert!(stats.mod_matrix_primitives <= 360);
            assert!(stats.ducking_bar_primitives <= 170);
            assert!(
                stats.total_primitives <= MODFX_CONSOLE_MAX_PRIMITIVES,
                "theme {:?} {}x{} primitives {} > {}",
                theme_id,
                w,
                h,
                stats.total_primitives,
                MODFX_CONSOLE_MAX_PRIMITIVES
            );
            println!(
                "[MODFX_CONSOLE_STATS] {:?} {}x{}: total={} (header={}, preset={}, color={}, mod_matrix={}, ducking={})",
                theme_id,
                w as u32,
                h as u32,
                stats.total_primitives,
                stats.header_primitives,
                stats.preset_bar_primitives,
                stats.color_section_primitives,
                stats.mod_matrix_primitives,
                stats.ducking_bar_primitives
            );
            for cmd in &cmds {
                assert_command_within_viewport(cmd, w, h);
            }
        }
    }
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = ModFxThemeColors::for_theme(theme_id);
        let min_body = theme_id.min_body_contrast_ratio();
        let min_ui = theme_id.min_ui_contrast_ratio();

        assert!(
            contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_body,
            "primary on canvas failed for {:?}",
            theme_id
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.panel_bg) >= min_body,
            "primary on panel failed for {:?}",
            theme_id
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.card_bg) >= min_body,
            "primary on card failed for {:?}",
            theme_id
        );
        assert!(
            contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= min_body,
            "lcd digits on lcd bg failed for {:?}",
            theme_id
        );
        assert!(
            contrast_ratio(
                colors.best_readable_text_on(colors.accent_primary),
                colors.accent_primary
            ) >= min_body,
            "accent pill text contrast failed for {:?}",
            theme_id
        );
        for accent in colors.color_mode_accents {
            assert!(
                contrast_ratio(colors.best_readable_text_on(accent), accent) >= min_ui,
                "color mode accent contrast failed for {:?}",
                theme_id
            );
        }
        for accent in colors.stage_accents {
            assert!(
                contrast_ratio(colors.best_readable_text_on(accent), accent) >= min_ui,
                "stage accent contrast failed for {:?}",
                theme_id
            );
        }
        assert!(
            contrast_ratio(
                colors.best_readable_text_on(colors.status_warning),
                colors.status_warning
            ) >= min_ui,
            "status warning badge contrast failed for {:?}",
            theme_id
        );
        assert!(
            contrast_ratio(
                colors.best_readable_text_on(colors.status_success),
                colors.status_success
            ) >= min_ui,
            "status success badge contrast failed for {:?}",
            theme_id
        );
        assert!(
            contrast_ratio(
                colors.best_readable_text_on(colors.status_danger),
                colors.status_danger
            ) >= min_ui,
            "status danger badge contrast failed for {:?}",
            theme_id
        );
    }
}

#[test]
fn interactive_hit_testing_color_routing_ducking_presets() {
    let w = 1280.0_f32;
    let h = 800.0_f32;
    let mut state = ModFxRoutingConsoleState::full_load_showcase(DawThemeId::Dark);
    let layout = ModFxConsoleLayout::compute(w, h);

    let (x, y) = center_of(layout.category_pills[3]);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::SelectPresetCategory(3))
    );
    apply_mod_console_intent(&mut state, ModConsoleIntent::SelectPresetCategory(3));
    assert_eq!(state.preset_category_index, 3);
    assert_eq!(state.preset_index, 12);

    let (x, y) = center_of(layout.next_preset_btn);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::StepPreset(1))
    );
    let (x, y) = center_of(layout.prev_preset_btn);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::StepPreset(-1))
    );

    let (x, y) = center_of(layout.slot_ab_btn);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::ToggleSlotAb)
    );
    let (x, y) = center_of(layout.copy_a_to_b_btn);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::CopySlotAToB)
    );
    let (x, y) = center_of(layout.dry_wet_lock_btn);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::ToggleDryWetLock)
    );
    let (x, y) = center_of(layout.bypass_btn);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::ToggleBypass)
    );

    for (idx, mode) in ConsoleColorMode::ALL.iter().enumerate() {
        let (x, y) = center_of(layout.color_mode_btns[idx]);
        assert_eq!(
            hit_test_mod_fx_routing_console(&state, w, h, x, y),
            Some(ModConsoleIntent::SetColorMode(*mode))
        );
    }
    let (x, y) = center_of(layout.bbd_stages_btn);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::CycleBbdStages)
    );
    apply_mod_console_intent(&mut state, ModConsoleIntent::CycleBbdStages);
    assert_eq!(state.bbd_stages, 2048);

    let (x, y) = center_of(layout.color_sliders[0]);
    assert!(matches!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::SetDriveDb(_))
    ));
    let (x, y) = center_of(layout.color_sliders[6]);
    assert!(matches!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::SetDryWetMix(_))
    ));

    let s0 = &layout.stage_cards[0];
    let (x, y) = center_of(s0.enable_btn);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::ToggleModStageEnabled(0))
    );
    let (x, y) = center_of(s0.sync_btn);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::ToggleModStageSync(0))
    );
    let (x, y) = center_of(s0.phaser_stages_btn);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::CycleModPhaserStages(0))
    );
    let (x, y) = center_of(s0.thru_zero_btn);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::ToggleModThruZero(0))
    );
    let (x, y) = center_of(s0.kind_btns[2]);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::SetModStageKind {
            stage: 0,
            kind: ConsoleModKind::BbdChorusDimension,
        })
    );
    let (x, y) = center_of(s0.insertion_btns[0]);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::SetModStageInsertion {
            stage: 0,
            insertion: ConsoleModInsertion::PreDelay,
        })
    );
    let (x, y) = center_of(s0.depth_slider);
    assert!(matches!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::SetModStageDepth { stage: 0, .. })
    ));
    let (x, y) = center_of(s0.feedback_slider);
    assert!(matches!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::SetModStageFeedback { stage: 0, .. })
    ));

    let (x, y) = center_of(layout.duck_enable_btn);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::ToggleDuckingEnabled)
    );
    let (x, y) = center_of(layout.duck_sidechain_btn);
    assert_eq!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::ToggleDuckingExternalSidechain)
    );
    let (x, y) = center_of(layout.duck_sliders[0]);
    assert!(matches!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::SetDuckingThresholdDb(_))
    ));
    let (x, y) = center_of(layout.duck_sliders[4]);
    assert!(matches!(
        hit_test_mod_fx_routing_console(&state, w, h, x, y),
        Some(ModConsoleIntent::SetDuckingReleaseMs(_))
    ));
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert_eq!(COPY_FACTORY_PRESETS.len(), MODFX_CONSOLE_PRESET_COUNT);
    let forbidden = [
        "MODFX",
        "M12",
        "W5",
        "BBD",
        "Phaser",
        "Chorus",
        "Flanger",
        "Ducking",
        "Sidechain",
        "Preset",
        "RFC",
        "TODO",
        "FIXME",
        "ADR",
        "mod_fx",
        "Draw2d",
        "ConsoleColorMode",
    ];

    let mut all_texts: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_string()).collect();
    for item in COPY_PRESET_CATEGORIES {
        all_texts.push(item.to_string());
    }
    for item in COPY_FACTORY_PRESETS {
        all_texts.push(item.to_string());
    }

    for theme_id in DawThemeId::ALL {
        let state = ModFxRoutingConsoleState::full_load_showcase(theme_id);
        let cmds = render_mod_fx_routing_console(&state, 1280.0, 800.0);
        for cmd in cmds {
            if let Draw2dCommand::Text { text, .. } = cmd {
                all_texts.push(text);
            }
        }
    }

    for text in &all_texts {
        let lower = text.to_ascii_lowercase();
        for bad in forbidden {
            assert!(
                !lower.contains(&bad.to_ascii_lowercase()),
                "forbidden jargon '{bad}' leaked in UI copy: '{text}'"
            );
        }
        let has_ascii_word = text
            .split(|c: char| !c.is_ascii_alphabetic())
            .any(|tok| tok.len() >= 2);
        assert!(
            !has_ascii_word,
            "untranslated ASCII token found in UI copy: '{text}'"
        );
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("MODFX_CONSOLE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create modfx console capture dir");
    }

    let cases = [
        ("mod_fx_console_dark_1280x800", DawThemeId::Dark),
        ("mod_fx_console_light_1280x800", DawThemeId::Light),
        (
            "mod_fx_console_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
        ),
        (
            "mod_fx_console_high_contrast_1280x800",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 800_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = ModFxRoutingConsoleState::full_load_showcase(theme_id);
        let app = ModFxConsoleHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render modfx console frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MODFX_CONSOLE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MODFX_CONSOLE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save modfx console png");
        }
        rendered.push(img);
    }

    if rendered.len() >= 2 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}

#[test]
fn source_hygiene_guard() {
    let files = source_files();
    assert_eq!(files.len(), 9);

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
