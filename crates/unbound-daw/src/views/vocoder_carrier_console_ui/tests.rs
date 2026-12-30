use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocoder_carrier_console_ui::carrier_knobs::{
    CARRIER_SECTION_MAX_PRIMITIVES, KNOB_SECTION_MAX_PRIMITIVES,
};
use crate::views::vocoder_carrier_console_ui::copy::{
    COPY_BAND_PRESETS, COPY_CARRIER_NAMES, COPY_CARRIER_SUBTITLES, COPY_ENGINE_MODES,
    COPY_KNOB_LABELS, COPY_PRESET_CATEGORIES, COPY_PRESET_NAMES, COPY_SIBILANCE_MODES,
    UI_COPY_CATALOG,
};
use crate::views::vocoder_carrier_console_ui::preset_mode_bar::PRESET_MODE_BAR_MAX_PRIMITIVES;
use crate::views::vocoder_carrier_console_ui::{
    CONSOLE_BAND_PRESET_COUNT, CONSOLE_CARRIER_COUNT, CONSOLE_CATEGORY_COUNT, CONSOLE_KNOB_COUNT,
    CONSOLE_MODE_COUNT, CONSOLE_OCTAVE_COUNT, CONSOLE_PRESET_COUNT, CONSOLE_SIBILANCE_COUNT,
    KEY_VOCODER_CONSOLE_CANVAS, KEY_VOCODER_CONSOLE_ROOT, VocoderConsoleAction,
    VocoderConsoleHarnessApp, VocoderConsoleLayout, VocoderConsoleThemeColors,
    VocoderConsoleViewState, VocoderKnobKind, W4_W5_COMBINED_BUDGET, W5_MAX_PRIMITIVES,
    apply_vocoder_console_action, build_vocoder_console_commands,
    build_vocoder_console_commands_with_stats, hit_test_vocoder_console,
    knob_double_click_reset_action, knob_drag_action,
};

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/vocoder_carrier_console_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read vocoder_carrier_console_ui dir");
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

fn rects_overlap(a: Rect, b: Rect) -> bool {
    let eps = 0.25_f32;
    a.origin.x + eps < b.origin.x + b.size.x
        && b.origin.x + eps < a.origin.x + a.size.x
        && a.origin.y + eps < b.origin.y + b.size.y
        && b.origin.y + eps < a.origin.y + a.size.y
}

fn center_of(rect: Rect) -> (f32, f32) {
    (
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn primitive_count_within_1050_all_themes_and_combined_budget() {
    const _: () =
        assert!(1300 + W5_MAX_PRIMITIVES <= W4_W5_COMBINED_BUDGET && W4_W5_COMBINED_BUDGET <= 2400);

    let viewports = [(1280.0_f32, 420.0_f32), (1024.0_f32, 380.0_f32)];
    let state = VocoderConsoleViewState::full_load_showcase();
    for theme_id in DawThemeId::ALL {
        for viewport in viewports {
            let layout = VocoderConsoleLayout::compute(viewport);
            assert!(!rects_overlap(
                layout.preset_bar_rect,
                layout.mid_panel_rect
            ));
            assert!(!rects_overlap(
                layout.mid_panel_rect,
                layout.knob_panel_rect
            ));
            assert!(!rects_overlap(
                layout.preset_bar_rect,
                layout.knob_panel_rect
            ));

            let (cmds, stats) =
                build_vocoder_console_commands_with_stats(&state, theme_id, viewport);
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(stats.preset_mode_bar_primitives <= PRESET_MODE_BAR_MAX_PRIMITIVES);
            assert!(stats.carrier_section_primitives <= CARRIER_SECTION_MAX_PRIMITIVES);
            assert!(stats.knob_section_primitives <= KNOB_SECTION_MAX_PRIMITIVES);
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
                "[VOCODER_CONSOLE_STATS] {:?} {}x{}: total={} (preset_mode={}, carrier={}, knobs={})",
                theme_id,
                viewport.0 as u32,
                viewport.1 as u32,
                stats.total_primitives,
                stats.preset_mode_bar_primitives,
                stats.carrier_section_primitives,
                stats.knob_section_primitives
            );
            for cmd in &cmds {
                assert_command_within_viewport(cmd, viewport.0, viewport.1);
            }
        }
    }
}

#[test]
fn zero_hardcoded_rgba_all_tokens_from_ssot_and_wcag_contrast() {
    let files = source_files();
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");
    let color_ctor_rgba = concat!("Draw2d", "Color::", "rgba");
    let color_ctor_new = concat!("Rgba8", "::new(");
    let color_ctor_rgb = concat!("Rgba8", "::rgb(");
    let color_ctor_rgba_new = concat!("Rgba", "::new(");
    let color_ctor_from = concat!("from_", "rgba");

    for path in files {
        let content = fs::read_to_string(&path).expect("read source file");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(!content.contains(hardcoded_rgba), "{file_name}");
        assert!(!content.contains(color_ctor_rgba), "{file_name}");
        assert!(!content.contains(color_ctor_new), "{file_name}");
        assert!(!content.contains(color_ctor_rgb), "{file_name}");
        assert!(!content.contains(color_ctor_rgba_new), "{file_name}");
        assert!(!content.contains(color_ctor_from), "{file_name}");
    }

    for theme_id in DawThemeId::ALL {
        let colors = VocoderConsoleThemeColors::for_theme(theme_id);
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
        for accent in colors.mode_accents {
            assert!(
                contrast_ratio(colors.best_readable_text_on(accent), accent) >= min_ui,
                "mode accent contrast failed for {:?}",
                theme_id
            );
        }
        for accent in colors.carrier_accents {
            assert!(
                contrast_ratio(colors.best_readable_text_on(accent), accent) >= min_ui,
                "carrier accent contrast failed for {:?}",
                theme_id
            );
        }
        assert!(
            contrast_ratio(
                colors.best_readable_text_on(colors.status_success),
                colors.status_success
            ) >= min_ui
        );
        assert!(
            contrast_ratio(
                colors.best_readable_text_on(colors.status_warning),
                colors.status_warning
            ) >= min_ui
        );
        assert!(
            contrast_ratio(
                colors.best_readable_text_on(colors.status_danger),
                colors.status_danger
            ) >= min_ui
        );
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert_eq!(COPY_PRESET_CATEGORIES.len(), CONSOLE_CATEGORY_COUNT);
    assert_eq!(COPY_PRESET_NAMES.len(), CONSOLE_PRESET_COUNT);
    assert_eq!(COPY_ENGINE_MODES.len(), CONSOLE_MODE_COUNT);
    assert_eq!(COPY_BAND_PRESETS.len(), CONSOLE_BAND_PRESET_COUNT);
    assert_eq!(COPY_CARRIER_NAMES.len(), CONSOLE_CARRIER_COUNT);
    assert_eq!(COPY_CARRIER_SUBTITLES.len(), CONSOLE_CARRIER_COUNT);
    assert_eq!(COPY_SIBILANCE_MODES.len(), CONSOLE_SIBILANCE_COUNT);
    assert_eq!(COPY_KNOB_LABELS.len(), CONSOLE_KNOB_COUNT);

    let forbidden = [
        "VOCODER", "RFC", "M12", "W5", "LPC", "ERB", "Bark", "SVF", "ZDF", "PolyBLEP", "PWM",
        "FFT", "Draw2d", "Rgba", "NaN", "TODO", "FIXME", "ADR", "Preset", "Bypass", "Solo", "Mute",
    ];

    let mut all_texts: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_string()).collect();
    for item in COPY_PRESET_CATEGORIES {
        all_texts.push(item.to_string());
    }
    for item in COPY_PRESET_NAMES {
        all_texts.push(item.to_string());
    }
    for item in COPY_ENGINE_MODES {
        all_texts.push(item.to_string());
    }
    for item in COPY_BAND_PRESETS {
        all_texts.push(item.to_string());
    }
    for item in COPY_CARRIER_NAMES {
        all_texts.push(item.to_string());
    }
    for item in COPY_CARRIER_SUBTITLES {
        all_texts.push(item.to_string());
    }
    for item in COPY_SIBILANCE_MODES {
        all_texts.push(item.to_string());
    }
    for item in COPY_KNOB_LABELS {
        all_texts.push(item.to_string());
    }

    let state = VocoderConsoleViewState::full_load_showcase();
    for theme_id in DawThemeId::ALL {
        let cmds = build_vocoder_console_commands(&state, theme_id, (1280.0, 420.0));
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
fn hit_test_modes_carrier_knobs_and_preset_ab_actions() {
    let viewport = (1280.0_f32, 420.0_f32);
    let mut state = VocoderConsoleViewState::full_load_showcase();
    let layout = VocoderConsoleLayout::compute(viewport);

    for (cat_idx, &pill) in layout
        .category_pills
        .iter()
        .enumerate()
        .take(CONSOLE_CATEGORY_COUNT)
    {
        let (x, y) = center_of(pill);
        assert_eq!(
            hit_test_vocoder_console(&state, viewport, x, y),
            Some(VocoderConsoleAction::SelectCategory(cat_idx as u8))
        );
    }
    apply_vocoder_console_action(&mut state, VocoderConsoleAction::SelectCategory(3));
    assert_eq!(state.active_category_index, 3);
    assert_eq!(state.active_preset_id, 12);

    let (x, y) = center_of(layout.next_preset_btn);
    assert_eq!(
        hit_test_vocoder_console(&state, viewport, x, y),
        Some(VocoderConsoleAction::StepPreset(1))
    );
    apply_vocoder_console_action(&mut state, VocoderConsoleAction::StepPreset(1));
    assert_eq!(state.active_preset_id, 13);

    let (x, y) = center_of(layout.prev_preset_btn);
    assert_eq!(
        hit_test_vocoder_console(&state, viewport, x, y),
        Some(VocoderConsoleAction::StepPreset(-1))
    );
    apply_vocoder_console_action(&mut state, VocoderConsoleAction::StepPreset(-14));
    assert_eq!(state.active_preset_id, 23);

    let (x, y) = center_of(layout.slot_b_btn);
    assert_eq!(
        hit_test_vocoder_console(&state, viewport, x, y),
        Some(VocoderConsoleAction::SwitchAbSlot(1))
    );
    apply_vocoder_console_action(&mut state, VocoderConsoleAction::SwitchAbSlot(1));
    assert_eq!(state.active_ab_slot, 1);

    let (x, y) = center_of(layout.copy_slot_btn);
    assert_eq!(
        hit_test_vocoder_console(&state, viewport, x, y),
        Some(VocoderConsoleAction::CopyActiveSlotToOther)
    );
    apply_vocoder_console_action(&mut state, VocoderConsoleAction::CopyActiveSlotToOther);
    assert_eq!(state.active_ab_slot, 0);

    for (mode_idx, &btn) in layout.mode_btns.iter().enumerate().take(CONSOLE_MODE_COUNT) {
        let (x, y) = center_of(btn);
        assert_eq!(
            hit_test_vocoder_console(&state, viewport, x, y),
            Some(VocoderConsoleAction::SetEngineMode(mode_idx as u8))
        );
    }
    apply_vocoder_console_action(&mut state, VocoderConsoleAction::SetEngineMode(2));
    assert_eq!(state.active_mode_index, 2);

    for (band_idx, &btn) in layout
        .band_btns
        .iter()
        .enumerate()
        .take(CONSOLE_BAND_PRESET_COUNT)
    {
        let (x, y) = center_of(btn);
        assert_eq!(
            hit_test_vocoder_console(&state, viewport, x, y),
            Some(VocoderConsoleAction::SetBandCountPreset(band_idx as u8))
        );
    }
    apply_vocoder_console_action(&mut state, VocoderConsoleAction::SetBandCountPreset(3));
    assert_eq!(state.active_band_preset_index, 3);

    for (carrier_idx, &card) in layout
        .carrier_cards
        .iter()
        .enumerate()
        .take(CONSOLE_CARRIER_COUNT)
    {
        let (x, y) = center_of(card);
        assert_eq!(
            hit_test_vocoder_console(&state, viewport, x, y),
            Some(VocoderConsoleAction::SetCarrierSource(carrier_idx as u8))
        );
    }
    apply_vocoder_console_action(&mut state, VocoderConsoleAction::SetCarrierSource(4));
    assert_eq!(state.active_carrier_index, 4);

    for (oct_idx, &btn) in layout
        .octave_btns
        .iter()
        .enumerate()
        .take(CONSOLE_OCTAVE_COUNT)
    {
        let (x, y) = center_of(btn);
        assert_eq!(
            hit_test_vocoder_console(&state, viewport, x, y),
            Some(VocoderConsoleAction::SetCarrierOctave((oct_idx as i8) - 2))
        );
    }
    apply_vocoder_console_action(&mut state, VocoderConsoleAction::SetCarrierOctave(-2));
    assert_eq!(state.carrier_octave_shift, -2);

    let (x, y) = center_of(layout.chord_hold_btn);
    assert_eq!(
        hit_test_vocoder_console(&state, viewport, x, y),
        Some(VocoderConsoleAction::ToggleChordHold)
    );
    let prev_chord = state.chord_hold_enabled;
    apply_vocoder_console_action(&mut state, VocoderConsoleAction::ToggleChordHold);
    assert_eq!(state.chord_hold_enabled, !prev_chord);

    for (sib_idx, &btn) in layout
        .sibilance_btns
        .iter()
        .enumerate()
        .take(CONSOLE_SIBILANCE_COUNT)
    {
        let (x, y) = center_of(btn);
        assert_eq!(
            hit_test_vocoder_console(&state, viewport, x, y),
            Some(VocoderConsoleAction::SetSibilanceMode(sib_idx as u8))
        );
    }
    apply_vocoder_console_action(&mut state, VocoderConsoleAction::SetSibilanceMode(2));
    assert_eq!(state.active_sibilance_index, 2);

    let (x, y) = center_of(layout.freeze_btn);
    assert_eq!(
        hit_test_vocoder_console(&state, viewport, x, y),
        Some(VocoderConsoleAction::ToggleFreeze)
    );
    apply_vocoder_console_action(&mut state, VocoderConsoleAction::ToggleFreeze);
    assert!(state.freeze_enabled);

    let (x, y) = center_of(layout.reset_matrix_btn);
    assert_eq!(
        hit_test_vocoder_console(&state, viewport, x, y),
        Some(VocoderConsoleAction::ResetBandMatrix)
    );
    apply_vocoder_console_action(&mut state, VocoderConsoleAction::ResetBandMatrix);
    assert!(!state.freeze_enabled);

    for kind in VocoderKnobKind::ALL {
        let (min_v, max_v) = kind.bounds();
        let up_action = knob_drag_action(&state, kind, -500.0);
        apply_vocoder_console_action(&mut state, up_action);
        assert!((state.knob_value(kind) - max_v).abs() < 1e-4);

        let down_action = knob_drag_action(&state, kind, 500.0);
        apply_vocoder_console_action(&mut state, down_action);
        assert!((state.knob_value(kind) - min_v).abs() < 1e-4);

        let reset_action = knob_double_click_reset_action(kind);
        apply_vocoder_console_action(&mut state, reset_action);
        assert!((state.knob_value(kind) - kind.default_value()).abs() < 1e-4);
    }

    for (idx, card) in layout.knob_cards.iter().enumerate() {
        let (x, y) = center_of(*card);
        let hit = hit_test_vocoder_console(&state, viewport, x, y);
        assert!(hit.is_some(), "knob card {idx} hit test returned None");
    }
}

#[test]
fn offscreen_harness_4_theme_webp_render() {
    let capture_dir = std::env::var_os("VOCODER_CONSOLE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create vocoder console capture dir");
    }

    let cases = [
        ("vocoder_console_dark_1280x420", DawThemeId::Dark),
        ("vocoder_console_light_1280x420", DawThemeId::Light),
        (
            "vocoder_console_warm_analog_1280x420",
            DawThemeId::WarmAnalog,
        ),
        (
            "vocoder_console_high_contrast_1280x420",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 420_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = VocoderConsoleViewState::full_load_showcase();
        let app = VocoderConsoleHarnessApp::new(state, theme_id, (width as f32, height as f32));
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render vocoder console frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCODER_CONSOLE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCODER_CONSOLE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save vocoder console png");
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
    let color_ctor_rgba = concat!("Draw2d", "Color::", "rgba");
    let color_ctor_from = concat!("from_", "rgba");
    let color_ctor_new = concat!("Rgba8", "::new(");
    let color_ctor_rgb = concat!("Rgba8", "::rgb(");
    let color_ctor_rgba_new = concat!("Rgba", "::new(");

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
        assert!(
            !content.contains(color_ctor_rgba_new),
            "hardcoded color ctor {color_ctor_rgba_new} in {file_name}"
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
