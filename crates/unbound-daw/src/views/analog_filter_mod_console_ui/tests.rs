use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::analog_filter_mod_console_ui::circuit_knobs::{
    CIRCUIT_MOD_SECTION_MAX_PRIMITIVES, KNOB_SECTION_MAX_PRIMITIVES,
};
use crate::views::analog_filter_mod_console_ui::copy::{
    COPY_CIRCUIT_NAMES, COPY_CIRCUIT_SUBTITLES, COPY_KNOB_LABELS, COPY_NODE_NAMES,
    COPY_PRESET_CATEGORIES, COPY_PRESET_NAMES, COPY_RESPONSE_NAMES, COPY_ROUTING_NAMES,
    UI_COPY_CATALOG, format_knob_value_zh,
};
use crate::views::analog_filter_mod_console_ui::preset_routing_bar::PRESET_ROUTING_BAR_MAX_PRIMITIVES;
use crate::views::analog_filter_mod_console_ui::{
    ANAFILT_CONSOLE_CIRCUIT_COUNT, ANAFILT_CONSOLE_KNOB_COUNT, ANAFILT_CONSOLE_NODE_COUNT,
    ANAFILT_CONSOLE_PRESET_COUNT, ANAFILT_CONSOLE_RESPONSE_COUNT, ANAFILT_CONSOLE_ROUTING_COUNT,
    ANAFILT_W4_W5_COMBINED_BUDGET, ANAFILT_W5_MAX_PRIMITIVES, AnalogFilterConsoleAction,
    AnalogFilterConsoleHarnessApp, AnalogFilterConsoleLayout, AnalogFilterConsoleThemeColors,
    AnalogFilterConsoleViewState, ConsoleAbSlot, ConsoleCircuitKind, ConsoleKnobId,
    ConsoleResponseKind, ConsoleRoutingKind, KEY_ANAFILT_CONSOLE_CANVAS, KEY_ANAFILT_CONSOLE_ROOT,
    apply_analog_filter_console_action, build_analog_filter_console_commands,
    build_analog_filter_console_commands_with_stats, hit_test_analog_filter_console,
    knob_double_click_reset_action, knob_drag_action,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/analog_filter_mod_console_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read analog_filter_mod_console_ui dir");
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
    a.origin.x < b.origin.x + b.size.x
        && a.origin.x + a.size.x > b.origin.x
        && a.origin.y < b.origin.y + b.size.y
        && a.origin.y + a.size.y > b.origin.y
}

fn center_of(rect: Rect) -> (f32, f32) {
    (
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn primitive_count_within_1050_all_themes_and_viewports() {
    const _: () = assert!(
        1300 + ANAFILT_W5_MAX_PRIMITIVES <= ANAFILT_W4_W5_COMBINED_BUDGET
            && ANAFILT_W4_W5_COMBINED_BUDGET <= 2400
    );

    let viewports = [(1280.0_f32, 720.0_f32), (1024.0_f32, 640.0_f32)];
    let state = AnalogFilterConsoleViewState::full_load_showcase();
    for theme_id in DawThemeId::ALL {
        for viewport in viewports {
            let layout = AnalogFilterConsoleLayout::compute(viewport);
            assert!(!rects_overlap(
                layout.preset_bar_rect,
                layout.mid_panel_rect
            ));
            assert!(!rects_overlap(
                layout.mid_panel_rect,
                layout.knob_panel_rect
            ));
            for i in 0..layout.knob_cards.len() {
                for j in (i + 1)..layout.knob_cards.len() {
                    assert!(!rects_overlap(layout.knob_cards[i], layout.knob_cards[j]));
                }
            }
            for i in 0..layout.circuit_btns.len() {
                for j in (i + 1)..layout.circuit_btns.len() {
                    assert!(!rects_overlap(
                        layout.circuit_btns[i],
                        layout.circuit_btns[j]
                    ));
                }
            }

            let (cmds, stats) =
                build_analog_filter_console_commands_with_stats(&state, theme_id, viewport);
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(stats.preset_routing_primitives <= PRESET_ROUTING_BAR_MAX_PRIMITIVES);
            assert!(stats.circuit_mod_primitives <= CIRCUIT_MOD_SECTION_MAX_PRIMITIVES);
            assert!(stats.knob_section_primitives <= KNOB_SECTION_MAX_PRIMITIVES);
            assert!(
                stats.total_primitives <= ANAFILT_W5_MAX_PRIMITIVES,
                "theme {:?} {}x{} primitives {} > {}",
                theme_id,
                viewport.0,
                viewport.1,
                stats.total_primitives,
                ANAFILT_W5_MAX_PRIMITIVES
            );
            println!(
                "[ANAFILT_CONSOLE_STATS] {:?} {}x{}: total={} (preset_routing={}, circuit_mod={}, knobs={})",
                theme_id,
                viewport.0 as u32,
                viewport.1 as u32,
                stats.total_primitives,
                stats.preset_routing_primitives,
                stats.circuit_mod_primitives,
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
        assert!(!content.contains(color_ctor_from), "{file_name}");
    }

    for theme_id in DawThemeId::ALL {
        let colors = AnalogFilterConsoleThemeColors::for_theme(theme_id);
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
        for accent in colors.node_accents {
            assert!(
                contrast_ratio(colors.best_readable_text_on(accent), accent) >= min_ui,
                "node accent contrast failed for {:?}",
                theme_id
            );
        }
        for accent in colors.circuit_accents {
            assert!(
                contrast_ratio(colors.best_readable_text_on(accent), accent) >= min_ui,
                "circuit accent contrast failed for {:?}",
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
    assert_eq!(COPY_PRESET_NAMES.len(), ANAFILT_CONSOLE_PRESET_COUNT);
    assert_eq!(COPY_ROUTING_NAMES.len(), ANAFILT_CONSOLE_ROUTING_COUNT);
    assert_eq!(COPY_NODE_NAMES.len(), ANAFILT_CONSOLE_NODE_COUNT);
    assert_eq!(COPY_CIRCUIT_NAMES.len(), ANAFILT_CONSOLE_CIRCUIT_COUNT);
    assert_eq!(COPY_RESPONSE_NAMES.len(), ANAFILT_CONSOLE_RESPONSE_COUNT);
    assert_eq!(COPY_KNOB_LABELS.len(), ANAFILT_CONSOLE_KNOB_COUNT);

    let forbidden = [
        "ANAFILT", "RFC", "M12", "W5", "ZDF", "SVF", "ADAA", "LFO", "Moog", "MS20", "SEM",
        "Draw2d", "Rgba", "NaN", "TODO", "FIXME", "ADR", "Preset", "Bypass", "Solo", "Mute",
    ];

    let mut all_texts: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_string()).collect();
    for item in COPY_PRESET_CATEGORIES {
        all_texts.push(item.to_string());
    }
    for item in COPY_PRESET_NAMES {
        all_texts.push(item.to_string());
    }
    for item in COPY_ROUTING_NAMES {
        all_texts.push(item.to_string());
    }
    for item in COPY_NODE_NAMES {
        all_texts.push(item.to_string());
    }
    for item in COPY_CIRCUIT_NAMES {
        all_texts.push(item.to_string());
    }
    for item in COPY_CIRCUIT_SUBTITLES {
        all_texts.push(item.to_string());
    }
    for item in COPY_RESPONSE_NAMES {
        all_texts.push(item.to_string());
    }
    for item in COPY_KNOB_LABELS {
        all_texts.push(item.to_string());
    }

    let state = AnalogFilterConsoleViewState::full_load_showcase();
    for theme_id in DawThemeId::ALL {
        let cmds = build_analog_filter_console_commands(&state, theme_id, (1280.0, 720.0));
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
fn hit_test_preset_routing_circuit_response_mod_toggles_and_knobs() {
    let viewport = (1280.0_f32, 720.0_f32);
    let mut state = AnalogFilterConsoleViewState::full_load_showcase();
    let layout = AnalogFilterConsoleLayout::compute(viewport);

    let (x, y) = center_of(layout.category_pills[3]);
    assert_eq!(
        hit_test_analog_filter_console(&state, viewport, x, y),
        Some(AnalogFilterConsoleAction::SelectCategory(3))
    );
    apply_analog_filter_console_action(&mut state, AnalogFilterConsoleAction::SelectCategory(3));
    assert_eq!(state.active_category_index, 3);
    assert_eq!(state.active_preset_id, 12);

    let (x, y) = center_of(layout.next_preset_btn);
    assert_eq!(
        hit_test_analog_filter_console(&state, viewport, x, y),
        Some(AnalogFilterConsoleAction::NextPreset)
    );
    apply_analog_filter_console_action(&mut state, AnalogFilterConsoleAction::NextPreset);
    assert_eq!(state.active_preset_id, 13);

    let (x, y) = center_of(layout.prev_preset_btn);
    assert_eq!(
        hit_test_analog_filter_console(&state, viewport, x, y),
        Some(AnalogFilterConsoleAction::PrevPreset)
    );
    apply_analog_filter_console_action(&mut state, AnalogFilterConsoleAction::PrevPreset);
    assert_eq!(state.active_preset_id, 12);

    let (x, y) = center_of(layout.slot_b_btn);
    assert_eq!(
        hit_test_analog_filter_console(&state, viewport, x, y),
        Some(AnalogFilterConsoleAction::SwitchAbSlot(
            ConsoleAbSlot::SlotB
        ))
    );
    apply_analog_filter_console_action(
        &mut state,
        AnalogFilterConsoleAction::SwitchAbSlot(ConsoleAbSlot::SlotB),
    );
    assert_eq!(state.active_slot, ConsoleAbSlot::SlotB);

    let (x, y) = center_of(layout.copy_slot_btn);
    assert_eq!(
        hit_test_analog_filter_console(&state, viewport, x, y),
        Some(AnalogFilterConsoleAction::CopyActiveSlotToOther)
    );
    apply_analog_filter_console_action(
        &mut state,
        AnalogFilterConsoleAction::CopyActiveSlotToOther,
    );
    assert_eq!(state.active_slot, ConsoleAbSlot::SlotA);

    for (idx, kind) in ConsoleRoutingKind::ALL.iter().enumerate() {
        let (x, y) = center_of(layout.routing_btns[idx]);
        assert_eq!(
            hit_test_analog_filter_console(&state, viewport, x, y),
            Some(AnalogFilterConsoleAction::SelectRouting(*kind))
        );
    }
    apply_analog_filter_console_action(
        &mut state,
        AnalogFilterConsoleAction::SelectRouting(ConsoleRoutingKind::MidSideMatrix),
    );
    assert_eq!(state.routing, ConsoleRoutingKind::MidSideMatrix);

    for idx in 0..ANAFILT_CONSOLE_NODE_COUNT {
        let (px, py) = center_of(layout.node_enable_pills[idx]);
        assert_eq!(
            hit_test_analog_filter_console(&state, viewport, px, py),
            Some(AnalogFilterConsoleAction::ToggleNodeEnabled(idx as u8))
        );
        let tab = layout.node_tabs[idx];
        let tx = tab.origin.x + 24.0;
        let ty = tab.origin.y + tab.size.y * 0.5;
        assert_eq!(
            hit_test_analog_filter_console(&state, viewport, tx, ty),
            Some(AnalogFilterConsoleAction::SelectNode(idx as u8))
        );
    }
    apply_analog_filter_console_action(&mut state, AnalogFilterConsoleAction::SelectNode(2));
    assert_eq!(state.selected_node, 2);
    apply_analog_filter_console_action(&mut state, AnalogFilterConsoleAction::ToggleNodeEnabled(2));
    assert!(!state.node_enabled[2]);

    for (idx, kind) in ConsoleCircuitKind::ALL.iter().enumerate() {
        let (x, y) = center_of(layout.circuit_btns[idx]);
        assert_eq!(
            hit_test_analog_filter_console(&state, viewport, x, y),
            Some(AnalogFilterConsoleAction::SelectCircuit(*kind))
        );
    }
    apply_analog_filter_console_action(
        &mut state,
        AnalogFilterConsoleAction::SelectCircuit(ConsoleCircuitKind::TripleFormantVowel),
    );
    assert_eq!(state.circuit, ConsoleCircuitKind::TripleFormantVowel);

    for (idx, kind) in ConsoleResponseKind::ALL.iter().enumerate() {
        let (x, y) = center_of(layout.response_btns[idx]);
        assert_eq!(
            hit_test_analog_filter_console(&state, viewport, x, y),
            Some(AnalogFilterConsoleAction::SelectResponse(*kind))
        );
    }
    apply_analog_filter_console_action(
        &mut state,
        AnalogFilterConsoleAction::SelectResponse(ConsoleResponseKind::Notch),
    );
    assert_eq!(state.response, ConsoleResponseKind::Notch);

    let (x, y) = center_of(layout.mod_toggle_btns[0]);
    assert_eq!(
        hit_test_analog_filter_console(&state, viewport, x, y),
        Some(AnalogFilterConsoleAction::ToggleEnvelopeMod)
    );
    let (x, y) = center_of(layout.mod_toggle_btns[1]);
    assert_eq!(
        hit_test_analog_filter_console(&state, viewport, x, y),
        Some(AnalogFilterConsoleAction::ToggleLfoMod)
    );
    let (x, y) = center_of(layout.mod_toggle_btns[2]);
    assert_eq!(
        hit_test_analog_filter_console(&state, viewport, x, y),
        Some(AnalogFilterConsoleAction::ToggleStepSeqMod)
    );
    apply_analog_filter_console_action(&mut state, AnalogFilterConsoleAction::ToggleEnvelopeMod);
    apply_analog_filter_console_action(&mut state, AnalogFilterConsoleAction::ToggleLfoMod);
    apply_analog_filter_console_action(&mut state, AnalogFilterConsoleAction::ToggleStepSeqMod);
    assert!(!state.env_enabled);
    assert!(!state.lfo_enabled);
    assert!(!state.step_enabled);

    for (idx, knob) in ConsoleKnobId::ALL.iter().enumerate() {
        let (x, y) = center_of(layout.knob_cards[idx]);
        let hit = hit_test_analog_filter_console(&state, viewport, x, y);
        assert!(matches!(
            hit,
            Some(AnalogFilterConsoleAction::AdjustKnob { knob: k, .. }) if k == *knob
        ));

        let (min_v, max_v) = knob.bounds();
        let up = knob_drag_action(&state, *knob, -500.0);
        apply_analog_filter_console_action(&mut state, up);
        assert!((state.knob_value(*knob) - max_v).abs() < 1e-2);

        let down = knob_drag_action(&state, *knob, 500.0);
        apply_analog_filter_console_action(&mut state, down);
        assert!((state.knob_value(*knob) - min_v).abs() < 1e-2);

        let reset = knob_double_click_reset_action(*knob);
        apply_analog_filter_console_action(&mut state, reset);
        assert!((state.knob_value(*knob) - knob.default_value()).abs() < 1e-2);
    }
}

#[test]
fn knob_value_formatting_uses_pure_simplified_chinese_units() {
    assert_eq!(
        format_knob_value_zh(ConsoleKnobId::CutoffHz, 1250.0),
        "1.25 千赫"
    );
    assert_eq!(
        format_knob_value_zh(ConsoleKnobId::CutoffHz, 420.0),
        "420 赫兹"
    );
    assert_eq!(format_knob_value_zh(ConsoleKnobId::Resonance, 0.68), "68%");
    assert_eq!(
        format_knob_value_zh(ConsoleKnobId::AnalogDriveDb, 8.5),
        "+8.5 分贝"
    );
    assert_eq!(
        format_knob_value_zh(ConsoleKnobId::FeedbackAmount, 0.35),
        "正反馈 +35%"
    );
    assert_eq!(
        format_knob_value_zh(ConsoleKnobId::FeedbackAmount, -0.40),
        "负反馈 -40%"
    );
    assert_eq!(
        format_knob_value_zh(ConsoleKnobId::FeedbackAmount, 0.0),
        "中性 0%"
    );
    assert_eq!(
        format_knob_value_zh(ConsoleKnobId::EnvelopeDepth, 0.56),
        "正向 +56%"
    );
    assert_eq!(
        format_knob_value_zh(ConsoleKnobId::EnvelopeDepth, -0.25),
        "反向 -25%"
    );
    assert_eq!(
        format_knob_value_zh(ConsoleKnobId::DryWetMix, 0.85),
        "湿声 85%"
    );
    assert_eq!(
        format_knob_value_zh(ConsoleKnobId::CutoffHz, f32::NAN),
        "1.25 千赫"
    );
}

#[test]
fn offscreen_harness_4_theme_webp_render() {
    let capture_dir = std::env::var_os("ANAFILT_CONSOLE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create analog filter console capture dir");
    }

    let cases = [
        ("analog_filter_console_dark_1280x720", DawThemeId::Dark),
        ("analog_filter_console_light_1280x720", DawThemeId::Light),
        (
            "analog_filter_console_warm_analog_1280x720",
            DawThemeId::WarmAnalog,
        ),
        (
            "analog_filter_console_high_contrast_1280x720",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 720_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = AnalogFilterConsoleViewState::full_load_showcase();
        let app =
            AnalogFilterConsoleHarnessApp::new(state, theme_id, (width as f32, height as f32));
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render analog filter console frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ANAFILT_CONSOLE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ANAFILT_CONSOLE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save analog filter console png");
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
