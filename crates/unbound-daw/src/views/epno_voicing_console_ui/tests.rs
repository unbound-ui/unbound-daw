use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::epno_voicing_console_ui::copy::{
    COPY_CATEGORY_NAMES, COPY_KNOB_LABELS, COPY_MODEL_NAMES, COPY_PICKUP_SWITCH_NAMES,
    COPY_PRESET_NAMES, COPY_TREMOLO_MODE_NAMES, UI_COPY_CATALOG, format_knob_value_zh,
};
use crate::views::epno_voicing_console_ui::{
    EPNO_CATEGORY_COUNT, EPNO_KNOB_COUNT, EPNO_MODEL_COUNT, EPNO_PICKUP_SWITCH_COUNT,
    EPNO_PRESET_COUNT, EPNO_TREMOLO_MODE_COUNT, EPNO_W4_PRIMITIVE_BUDGET,
    EPNO_W4_W5_COMBINED_BUDGET, EPNO_W5_PRIMITIVE_BUDGET, EpnoAbSlot, EpnoConsoleHarnessApp,
    EpnoConsoleIntent, EpnoConsoleLayout, EpnoConsoleState, EpnoConsoleThemeColors, EpnoKnobId,
    EpnoModelKind, EpnoPickupSwitchMode, EpnoTremoloMode, KEY_EPNO_CONSOLE_CANVAS,
    KEY_EPNO_CONSOLE_ROOT, MODEL_PRESET_BAR_MAX_PRIMITIVES, SWITCH_TREMOLO_BAR_MAX_PRIMITIVES,
    VOICING_KNOBS_MAX_PRIMITIVES, apply_epno_console_intent, build_epno_voicing_console_commands,
    build_epno_voicing_console_commands_with_stats, commercial_epno_presets,
    hit_test_epno_voicing_console, knob_double_click_reset_intent, knob_drag_intent,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/epno_voicing_console_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read epno_voicing_console_ui dir");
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

fn center_of(rect: Rect) -> (f32, f32) {
    (
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn default_console_state_stays_within_1050_primitive_budget() {
    let viewports = [Vec2::new(1280.0, 440.0), Vec2::new(1024.0, 380.0)];
    for theme_id in DawThemeId::ALL {
        let mut state = EpnoConsoleState::full_load_showcase(theme_id);
        state.theme_id = theme_id;
        for size in viewports {
            let (cmds, stats) = build_epno_voicing_console_commands_with_stats(&state, size);
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(stats.model_preset_bar_primitives <= MODEL_PRESET_BAR_MAX_PRIMITIVES);
            assert!(stats.switch_tremolo_bar_primitives <= SWITCH_TREMOLO_BAR_MAX_PRIMITIVES);
            assert!(stats.knob_section_primitives <= VOICING_KNOBS_MAX_PRIMITIVES);
            assert!(
                stats.total_primitives <= EPNO_W5_PRIMITIVE_BUDGET,
                "theme {:?} {}x{} primitives {} > {}",
                theme_id,
                size.x,
                size.y,
                stats.total_primitives,
                EPNO_W5_PRIMITIVE_BUDGET
            );
            println!(
                "[EPNO_CONSOLE_STATS] {:?} {}x{}: total={} (top={}, mid={}, knobs={})",
                theme_id,
                size.x as u32,
                size.y as u32,
                stats.total_primitives,
                stats.model_preset_bar_primitives,
                stats.switch_tremolo_bar_primitives,
                stats.knob_section_primitives
            );
            for cmd in &cmds {
                assert_command_within_viewport(cmd, size.x, size.y);
            }
        }
    }
}

#[test]
fn combined_w4_w5_budget_sums_under_2400() {
    assert_eq!(EPNO_W4_PRIMITIVE_BUDGET, 1300);
    assert_eq!(EPNO_W5_PRIMITIVE_BUDGET, 1050);
    assert_eq!(
        EPNO_W4_PRIMITIVE_BUDGET + EPNO_W5_PRIMITIVE_BUDGET,
        EPNO_W4_W5_COMBINED_BUDGET
    );
    const _: () = assert!(EPNO_W4_W5_COMBINED_BUDGET <= 2400);

    let state = EpnoConsoleState::default();
    let (_, stats) =
        build_epno_voicing_console_commands_with_stats(&state, Vec2::new(1280.0, 440.0));
    assert!(EPNO_W4_PRIMITIVE_BUDGET + stats.total_primitives <= 2400);
}

#[test]
fn preset_category_filter_and_ab_slot_toggle_work() {
    let presets = commercial_epno_presets();
    assert_eq!(presets.len(), EPNO_PRESET_COUNT);

    let size = Vec2::new(1280.0, 440.0);
    let layout = EpnoConsoleLayout::compute(size);
    let mut state = EpnoConsoleState::default();

    for (cat, &pill) in layout
        .category_pills
        .iter()
        .enumerate()
        .take(EPNO_CATEGORY_COUNT)
    {
        let (x, y) = center_of(pill);
        assert_eq!(
            hit_test_epno_voicing_console(&state, size, x, y),
            Some(EpnoConsoleIntent::SelectCategory(cat))
        );
        apply_epno_console_intent(&mut state, EpnoConsoleIntent::SelectCategory(cat));
        assert_eq!(state.active().active_category, cat);
        assert_eq!(state.active().active_preset_index, cat * 4);
        let filtered = state.filtered_presets();
        assert_eq!(filtered.len(), 4);
        assert!(filtered.iter().all(|p| p.category_index == cat));
    }

    let (x, y) = center_of(layout.next_preset_btn);
    assert_eq!(
        hit_test_epno_voicing_console(&state, size, x, y),
        Some(EpnoConsoleIntent::StepPreset(1))
    );
    apply_epno_console_intent(&mut state, EpnoConsoleIntent::StepPreset(1));
    assert_eq!(state.active().active_preset_index, 21);

    let (x, y) = center_of(layout.prev_preset_btn);
    assert_eq!(
        hit_test_epno_voicing_console(&state, size, x, y),
        Some(EpnoConsoleIntent::StepPreset(-1))
    );
    apply_epno_console_intent(&mut state, EpnoConsoleIntent::StepPreset(-22));
    assert_eq!(state.active().active_preset_index, 23);

    let (x, y) = center_of(layout.slot_b_btn);
    assert_eq!(
        hit_test_epno_voicing_console(&state, size, x, y),
        Some(EpnoConsoleIntent::SwitchAbSlot(EpnoAbSlot::SlotB))
    );
    apply_epno_console_intent(
        &mut state,
        EpnoConsoleIntent::SwitchAbSlot(EpnoAbSlot::SlotB),
    );
    assert_eq!(state.active_slot, EpnoAbSlot::SlotB);

    apply_epno_console_intent(
        &mut state,
        EpnoConsoleIntent::SelectModel(EpnoModelKind::ClavinetD6Funk),
    );
    assert_eq!(state.slot_b.model, EpnoModelKind::ClavinetD6Funk);

    let (x, y) = center_of(layout.copy_slot_btn);
    assert_eq!(
        hit_test_epno_voicing_console(&state, size, x, y),
        Some(EpnoConsoleIntent::CopyActiveSlotToOther)
    );
    apply_epno_console_intent(&mut state, EpnoConsoleIntent::CopyActiveSlotToOther);
    assert_eq!(state.slot_a, state.slot_b);

    for (idx, mode) in EpnoPickupSwitchMode::ALL.iter().enumerate() {
        let (x, y) = center_of(layout.pickup_btns[idx]);
        assert_eq!(
            hit_test_epno_voicing_console(&state, size, x, y),
            Some(EpnoConsoleIntent::SelectPickupSwitch(*mode))
        );
    }
    for (idx, mode) in EpnoTremoloMode::ALL.iter().enumerate() {
        let (x, y) = center_of(layout.tremolo_btns[idx]);
        assert_eq!(
            hit_test_epno_voicing_console(&state, size, x, y),
            Some(EpnoConsoleIntent::SelectTremoloMode(*mode))
        );
    }

    let (sx, sy) = center_of(layout.sustain_btn);
    assert_eq!(
        hit_test_epno_voicing_console(&state, size, sx, sy),
        Some(EpnoConsoleIntent::ToggleSustainPedal)
    );
    apply_epno_console_intent(&mut state, EpnoConsoleIntent::ToggleSustainPedal);
    assert!(state.active().sustain_pedal_down);

    let (ax, ay) = center_of(layout.audition_btn);
    assert_eq!(
        hit_test_epno_voicing_console(&state, size, ax, ay),
        Some(EpnoConsoleIntent::TriggerAuditionNote(state.audition_note))
    );
    apply_epno_console_intent(&mut state, EpnoConsoleIntent::TriggerAuditionNote(64));
    assert!(state.audition_active);
    assert_eq!(state.audition_note, 64);
}

#[test]
fn knob_drag_clamps_ranges_and_double_click_resets() {
    let size = Vec2::new(1280.0, 440.0);
    let layout = EpnoConsoleLayout::compute(size);
    let mut state = EpnoConsoleState::default();

    for knob in EpnoKnobId::ALL {
        let (min_v, max_v) = knob.bounds();
        let up = knob_drag_intent(&state, knob, -600.0);
        apply_epno_console_intent(&mut state, up);
        assert!((state.active().knob_value(knob) - max_v).abs() < 1e-4);

        let down = knob_drag_intent(&state, knob, 600.0);
        apply_epno_console_intent(&mut state, down);
        assert!((state.active().knob_value(knob) - min_v).abs() < 1e-4);

        apply_epno_console_intent(
            &mut state,
            EpnoConsoleIntent::SetKnobValue {
                knob,
                value: f32::NAN,
            },
        );
        assert!((state.active().knob_value(knob) - knob.default_value()).abs() < 1e-4);

        let reset = knob_double_click_reset_intent(knob);
        apply_epno_console_intent(&mut state, reset);
        assert!((state.active().knob_value(knob) - knob.default_value()).abs() < 1e-4);
    }

    assert_eq!(format_knob_value_zh(EpnoKnobId::TremoloDepth, 0.65), "65%");
    assert_eq!(
        format_knob_value_zh(EpnoKnobId::PreampDriveDb, 6.0),
        "+6.0 分贝"
    );
    assert_eq!(
        format_knob_value_zh(EpnoKnobId::TremoloRateHz, 4.8),
        "4.8 赫兹"
    );

    for (idx, card) in layout.knob_cards.iter().enumerate() {
        let (x, y) = center_of(*card);
        let hit = hit_test_epno_voicing_console(&state, size, x, y);
        assert!(hit.is_some(), "knob card {idx} hit test returned None");
    }
}

#[test]
fn all_user_facing_copy_is_simplified_chinese_without_jargon() {
    assert_eq!(COPY_MODEL_NAMES.len(), EPNO_MODEL_COUNT);
    assert_eq!(COPY_CATEGORY_NAMES.len(), EPNO_CATEGORY_COUNT);
    assert_eq!(COPY_PRESET_NAMES.len(), EPNO_PRESET_COUNT);
    assert_eq!(COPY_PICKUP_SWITCH_NAMES.len(), EPNO_PICKUP_SWITCH_COUNT);
    assert_eq!(COPY_TREMOLO_MODE_NAMES.len(), EPNO_TREMOLO_MODE_COUNT);
    assert_eq!(COPY_KNOB_LABELS.len(), EPNO_KNOB_COUNT);

    let forbidden = [
        "EPNO", "RFC", "M12", "W5", "EQ", "dB", "Hz", "Draw2d", "Rgba", "NaN", "TODO", "FIXME",
        "ADR", "MIDI", "ADAA", "Preset", "Bypass", "Solo", "Mute",
    ];

    let mut all_texts: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_string()).collect();
    for item in COPY_MODEL_NAMES {
        all_texts.push(item.to_string());
    }
    for item in COPY_CATEGORY_NAMES {
        all_texts.push(item.to_string());
    }
    for item in COPY_PRESET_NAMES {
        all_texts.push(item.to_string());
    }
    for item in COPY_PICKUP_SWITCH_NAMES {
        all_texts.push(item.to_string());
    }
    for item in COPY_TREMOLO_MODE_NAMES {
        all_texts.push(item.to_string());
    }
    for item in COPY_KNOB_LABELS {
        all_texts.push(item.to_string());
    }

    for theme_id in DawThemeId::ALL {
        let state = EpnoConsoleState::full_load_showcase(theme_id);
        let cmds = build_epno_voicing_console_commands(&state, Vec2::new(1280.0, 440.0));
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
fn zero_hardcoded_rgba_and_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = EpnoConsoleThemeColors::for_theme(theme_id);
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
        for accent in colors.model_accents {
            assert!(
                contrast_ratio(colors.best_readable_text_on(accent), accent) >= min_ui,
                "model accent contrast failed for {:?}",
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
    }
}

#[test]
fn offscreen_render_four_themes_webp_non_empty() {
    let capture_dir = std::env::var_os("EPNO_CONSOLE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create epno console capture dir");
    }

    let cases = [
        ("epno_voicing_console_dark_1280x440", DawThemeId::Dark),
        ("epno_voicing_console_light_1280x440", DawThemeId::Light),
        (
            "epno_voicing_console_warm_analog_1280x440",
            DawThemeId::WarmAnalog,
        ),
        (
            "epno_voicing_console_high_contrast_1280x440",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 440_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = EpnoConsoleState::full_load_showcase(theme_id);
        let app = EpnoConsoleHarnessApp::new(state, Vec2::new(width as f32, height as f32));
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render epno voicing console frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_EPNO_CONSOLE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_EPNO_CONSOLE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save epno console png");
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
    let color_ctor_rgb_fn = concat!("from_", "rgb(");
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
            !content.contains(color_ctor_rgb_fn),
            "hardcoded color ctor {color_ctor_rgb_fn} in {file_name}"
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
