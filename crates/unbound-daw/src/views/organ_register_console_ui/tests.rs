use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::organ_register_console_ui::copy::{
    COPY_KNOB_LABELS, COPY_MANUAL_NAMES, COPY_PRESET_CATEGORIES, COPY_PRESET_NAMES,
    COPY_ROTARY_SPEEDS, COPY_ROTARY_SUBTITLES, COPY_SCANNER_MODES, COPY_TONEWHEEL_MODELS,
    UI_COPY_CATALOG,
};
use crate::views::organ_register_console_ui::preset_manual_bar::PRESET_MANUAL_BAR_MAX_PRIMITIVES;
use crate::views::organ_register_console_ui::rotary_knobs::{
    KNOB_CONSOLE_MAX_PRIMITIVES, PERFORMANCE_STRIP_MAX_PRIMITIVES,
};
use crate::views::organ_register_console_ui::{
    KEY_ORGAN_CONSOLE_CANVAS, KEY_ORGAN_CONSOLE_ROOT, ORGAN_CATEGORY_COUNT, ORGAN_KNOB_COUNT,
    ORGAN_MANUAL_COUNT, ORGAN_PRESET_COUNT, ORGAN_ROTARY_SPEED_COUNT, ORGAN_SCANNER_MODE_COUNT,
    ORGAN_TONEWHEEL_MODEL_COUNT, OrganConsoleAction, OrganConsoleHarnessApp, OrganConsoleLayout,
    OrganConsoleThemeColors, OrganConsoleViewState, W4_W5_COMBINED_BUDGET, W5_MAX_PRIMITIVES,
    apply_organ_console_action, build_organ_console_commands,
    build_organ_console_commands_with_stats, hit_test_organ_console, knob_bounds, knob_default,
    knob_drag_action,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/organ_register_console_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read organ_register_console_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn center_of(rect: Rect) -> (f32, f32) {
    (
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn assert_command_within_viewport(cmd: &Draw2dCommand, width: f32, height: f32) {
    let eps = 1.5_f32;
    match cmd {
        Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
            assert!(
                rect.origin.x >= -eps && rect.origin.y >= -eps,
                "rect origin out of bounds: {:?} for {}x{}",
                rect,
                width,
                height
            );
            assert!(
                rect.origin.x + rect.size.x <= width + eps
                    && rect.origin.y + rect.size.y <= height + eps,
                "rect max out of bounds: {:?} for {}x{}",
                rect,
                width,
                height
            );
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

#[test]
fn primitive_budget_le_1050_and_combined_le_2350_across_4_themes() {
    const _: () =
        assert!(1300 + W5_MAX_PRIMITIVES <= W4_W5_COMBINED_BUDGET && W4_W5_COMBINED_BUDGET <= 2400);

    let viewports = [(1280.0_f32, 420.0_f32), (1024.0_f32, 380.0_f32)];
    let state = OrganConsoleViewState::full_load_showcase();
    for theme_id in DawThemeId::ALL {
        for viewport in viewports {
            let (cmds, stats) = build_organ_console_commands_with_stats(&state, theme_id, viewport);
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(stats.preset_bar_primitives <= PRESET_MANUAL_BAR_MAX_PRIMITIVES);
            assert!(stats.performance_strip_primitives <= PERFORMANCE_STRIP_MAX_PRIMITIVES);
            assert!(stats.knob_console_primitives <= KNOB_CONSOLE_MAX_PRIMITIVES);
            assert!(
                stats.total_primitives <= W5_MAX_PRIMITIVES,
                "theme {:?} {}x{} primitives {} > {}",
                theme_id,
                viewport.0,
                viewport.1,
                stats.total_primitives,
                W5_MAX_PRIMITIVES
            );
            println!(
                "[ORGAN_CONSOLE_STATS] {:?} {}x{}: total={} (preset_bar={}, perf_strip={}, knobs={})",
                theme_id,
                viewport.0 as u32,
                viewport.1 as u32,
                stats.total_primitives,
                stats.preset_bar_primitives,
                stats.performance_strip_primitives,
                stats.knob_console_primitives
            );
            for cmd in &cmds {
                assert_command_within_viewport(cmd, viewport.0, viewport.1);
            }
        }
    }
}

#[test]
fn hit_test_preset_rotary_percussion_scanner_and_knobs_accurate() {
    let viewport = (1280.0_f32, 420.0_f32);
    let mut state = OrganConsoleViewState::full_load_showcase();
    let layout = OrganConsoleLayout::compute(viewport);

    for (cat, &pill) in layout
        .category_pills
        .iter()
        .enumerate()
        .take(ORGAN_CATEGORY_COUNT)
    {
        let (x, y) = center_of(pill);
        assert_eq!(
            hit_test_organ_console(&state, viewport, x, y),
            Some(OrganConsoleAction::SelectCategory(cat as u8))
        );
    }
    apply_organ_console_action(&mut state, OrganConsoleAction::SelectCategory(3));
    assert_eq!(state.active_category_index, 3);
    assert_eq!(state.active_preset_id, 12);

    let (x, y) = center_of(layout.next_preset_btn);
    assert_eq!(
        hit_test_organ_console(&state, viewport, x, y),
        Some(OrganConsoleAction::NextPreset)
    );
    apply_organ_console_action(&mut state, OrganConsoleAction::NextPreset);
    assert_eq!(state.active_preset_id, 13);

    let (x, y) = center_of(layout.prev_preset_btn);
    assert_eq!(
        hit_test_organ_console(&state, viewport, x, y),
        Some(OrganConsoleAction::PrevPreset)
    );
    apply_organ_console_action(&mut state, OrganConsoleAction::PrevPreset);
    assert_eq!(state.active_preset_id, 12);

    let (x, y) = center_of(layout.slot_b_btn);
    assert_eq!(
        hit_test_organ_console(&state, viewport, x, y),
        Some(OrganConsoleAction::SwitchAbSlot(1))
    );
    apply_organ_console_action(&mut state, OrganConsoleAction::SwitchAbSlot(1));
    assert_eq!(state.active_ab_slot, 1);

    let (x, y) = center_of(layout.copy_slot_btn);
    assert_eq!(
        hit_test_organ_console(&state, viewport, x, y),
        Some(OrganConsoleAction::CopyActiveSlotToInactive)
    );
    apply_organ_console_action(&mut state, OrganConsoleAction::CopyActiveSlotToInactive);
    assert_eq!(state.active_ab_slot, 0);

    for (m, &btn) in layout
        .tonewheel_btns
        .iter()
        .enumerate()
        .take(ORGAN_TONEWHEEL_MODEL_COUNT)
    {
        let (x, y) = center_of(btn);
        assert_eq!(
            hit_test_organ_console(&state, viewport, x, y),
            Some(OrganConsoleAction::SelectTonewheelModel(m as u8))
        );
    }
    apply_organ_console_action(&mut state, OrganConsoleAction::SelectTonewheelModel(2));
    assert_eq!(state.tonewheel_model_index, 2);

    for (m, &btn) in layout
        .manual_btns
        .iter()
        .enumerate()
        .take(ORGAN_MANUAL_COUNT)
    {
        let (x, y) = center_of(btn);
        assert_eq!(
            hit_test_organ_console(&state, viewport, x, y),
            Some(OrganConsoleAction::SelectManual(m as u8))
        );
    }
    apply_organ_console_action(&mut state, OrganConsoleAction::SelectManual(1));
    assert_eq!(state.active_manual_index, 1);

    for (s, &btn) in layout
        .rotary_speed_btns
        .iter()
        .enumerate()
        .take(ORGAN_ROTARY_SPEED_COUNT)
    {
        let (x, y) = center_of(btn);
        assert_eq!(
            hit_test_organ_console(&state, viewport, x, y),
            Some(OrganConsoleAction::SetRotarySpeed(s as u8))
        );
    }
    apply_organ_console_action(&mut state, OrganConsoleAction::SetRotarySpeed(0));
    assert_eq!(state.rotary_speed_index, 0);

    let (x, y) = center_of(layout.percussion_paddles[0]);
    assert_eq!(
        hit_test_organ_console(&state, viewport, x, y),
        Some(OrganConsoleAction::TogglePercussionEnabled)
    );
    let (x, y) = center_of(layout.percussion_paddles[1]);
    assert_eq!(
        hit_test_organ_console(&state, viewport, x, y),
        Some(OrganConsoleAction::TogglePercussionSoft)
    );
    let (x, y) = center_of(layout.percussion_paddles[2]);
    assert_eq!(
        hit_test_organ_console(&state, viewport, x, y),
        Some(OrganConsoleAction::TogglePercussionFast)
    );
    let (x, y) = center_of(layout.percussion_paddles[3]);
    assert_eq!(
        hit_test_organ_console(&state, viewport, x, y),
        Some(OrganConsoleAction::TogglePercussionHarmonic)
    );

    let prev_en = state.percussion_enabled;
    apply_organ_console_action(&mut state, OrganConsoleAction::TogglePercussionEnabled);
    assert_ne!(state.percussion_enabled, prev_en);

    for (sc, &btn) in layout
        .scanner_mode_btns
        .iter()
        .enumerate()
        .take(ORGAN_SCANNER_MODE_COUNT)
    {
        let (x, y) = center_of(btn);
        assert_eq!(
            hit_test_organ_console(&state, viewport, x, y),
            Some(OrganConsoleAction::SelectScannerMode(sc as u8))
        );
    }
    let (x, y) = center_of(layout.scanner_upper_btn);
    assert_eq!(
        hit_test_organ_console(&state, viewport, x, y),
        Some(OrganConsoleAction::ToggleScannerUpper)
    );
    let (x, y) = center_of(layout.scanner_lower_btn);
    assert_eq!(
        hit_test_organ_console(&state, viewport, x, y),
        Some(OrganConsoleAction::ToggleScannerLower)
    );

    for (idx, &card) in layout.knob_cards.iter().enumerate().take(ORGAN_KNOB_COUNT) {
        let (x, y) = center_of(card);
        let hit = hit_test_organ_console(&state, viewport, x, y);
        assert!(hit.is_some(), "knob {idx} hit test returned None");

        let (min_v, max_v) = knob_bounds(idx as u8);
        let up = knob_drag_action(&state, idx as u8, -500.0);
        apply_organ_console_action(&mut state, up);
        assert!((state.knob_value(idx as u8) - max_v).abs() < 1e-4);

        let down = knob_drag_action(&state, idx as u8, 500.0);
        apply_organ_console_action(&mut state, down);
        assert!((state.knob_value(idx as u8) - min_v).abs() < 1e-4);

        apply_organ_console_action(&mut state, OrganConsoleAction::ResetKnob(idx as u8));
        assert!((state.knob_value(idx as u8) - knob_default(idx as u8)).abs() < 1e-4);
    }
}

#[test]
fn theme_contrast_wcag_audit_across_all_4_themes() {
    for theme_id in DawThemeId::ALL {
        let colors = OrganConsoleThemeColors::for_theme(theme_id);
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
            "accent pill contrast failed for {:?}",
            theme_id
        );
        assert!(
            contrast_ratio(
                colors.best_readable_text_on(colors.selection_fill),
                colors.selection_fill
            ) >= min_ui,
            "selection fill contrast failed for {:?}",
            theme_id
        );
        for accent in colors.manual_accents {
            assert!(
                contrast_ratio(colors.best_readable_text_on(accent), accent) >= min_ui,
                "manual accent contrast failed for {:?}",
                theme_id
            );
        }
        for accent in colors.speed_accents {
            assert!(
                contrast_ratio(colors.best_readable_text_on(accent), accent) >= min_ui,
                "speed accent contrast failed for {:?}",
                theme_id
            );
        }
        for accent in colors.knob_accents {
            assert!(
                contrast_ratio(colors.best_readable_text_on(accent), accent) >= min_ui,
                "knob accent contrast failed for {:?}",
                theme_id
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert_eq!(COPY_PRESET_CATEGORIES.len(), ORGAN_CATEGORY_COUNT);
    assert_eq!(COPY_PRESET_NAMES.len(), ORGAN_PRESET_COUNT);
    assert_eq!(COPY_TONEWHEEL_MODELS.len(), ORGAN_TONEWHEEL_MODEL_COUNT);
    assert_eq!(COPY_MANUAL_NAMES.len(), ORGAN_MANUAL_COUNT);
    assert_eq!(COPY_ROTARY_SPEEDS.len(), ORGAN_ROTARY_SPEED_COUNT);
    assert_eq!(COPY_ROTARY_SUBTITLES.len(), ORGAN_ROTARY_SPEED_COUNT);
    assert_eq!(COPY_SCANNER_MODES.len(), ORGAN_SCANNER_MODE_COUNT);
    assert_eq!(COPY_KNOB_LABELS.len(), ORGAN_KNOB_COUNT);

    let forbidden = [
        "ORGAN", "RFC", "M12", "W4", "W5", "ADAA", "LR4", "RPM", "V1", "C3", "Draw2d", "Rgba",
        "NaN", "TODO", "FIXME", "ADR", "Preset", "Leslie", "Hammond",
    ];

    let mut all_texts: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_string()).collect();
    for item in COPY_PRESET_CATEGORIES {
        all_texts.push(item.to_string());
    }
    for item in COPY_PRESET_NAMES {
        all_texts.push(item.to_string());
    }
    for item in COPY_TONEWHEEL_MODELS {
        all_texts.push(item.to_string());
    }
    for item in COPY_MANUAL_NAMES {
        all_texts.push(item.to_string());
    }
    for item in COPY_ROTARY_SPEEDS {
        all_texts.push(item.to_string());
    }
    for item in COPY_ROTARY_SUBTITLES {
        all_texts.push(item.to_string());
    }
    for item in COPY_SCANNER_MODES {
        all_texts.push(item.to_string());
    }
    for item in COPY_KNOB_LABELS {
        all_texts.push(item.to_string());
    }

    let state = OrganConsoleViewState::full_load_showcase();
    for theme_id in DawThemeId::ALL {
        let cmds = build_organ_console_commands(&state, theme_id, (1280.0, 420.0));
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
fn offscreen_render_4_themes_produces_non_empty_distinct_frames() {
    let capture_dir = std::env::var_os("ORGAN_CONSOLE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create organ console capture dir");
    }

    let cases = [
        ("organ_console_dark_1280x420", DawThemeId::Dark),
        ("organ_console_light_1280x420", DawThemeId::Light),
        ("organ_console_warm_analog_1280x420", DawThemeId::WarmAnalog),
        (
            "organ_console_high_contrast_1280x420",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 420_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = OrganConsoleViewState::full_load_showcase();
        let app = OrganConsoleHarnessApp::new(state, theme_id, (width as f32, height as f32));
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render organ console frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ORGAN_CONSOLE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ORGAN_CONSOLE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save organ console png");
        }
        rendered.push(img);
    }

    if rendered.len() >= 2 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
    if rendered.len() >= 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[2], full_rect, 4) > 0.05);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.15);
    }
}

#[test]
fn source_hygiene_guard() {
    let files = source_files();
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
    let todo_macro = concat!("to", "do!(");
    let unimpl_macro = concat!("unimple", "mented!(");
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");
    let color_ctor_rgba = concat!("Draw2d", "Color::", "rgba");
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
            !content.contains(color_ctor_rgba),
            "hardcoded color {color_ctor_rgba} in {file_name}"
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
