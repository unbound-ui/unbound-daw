use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::acoustic_drum_bleed_console_ui::bleed_mixer_knobs::{
    BLEED_MIXER_SECTION_MAX_PRIMITIVES, KNOB_SECTION_MAX_PRIMITIVES,
};
use crate::views::acoustic_drum_bleed_console_ui::copy::{
    COPY_KNOB_LABELS, COPY_MIC_BUS_NAMES, COPY_PRESET_CATEGORIES, COPY_PRESET_NAMES,
    COPY_ROOM_PROFILES, COPY_SHELL_MATERIALS, UI_COPY_CATALOG, format_knob_value_zh,
    format_mic_bleed_zh, format_preset_readout_zh,
};
use crate::views::acoustic_drum_bleed_console_ui::preset_material_bar::PRESET_MATERIAL_BAR_MAX_PRIMITIVES;
use crate::views::acoustic_drum_bleed_console_ui::{
    ACDRUM_CONSOLE_CATEGORY_COUNT, ACDRUM_CONSOLE_KNOB_COUNT, ACDRUM_CONSOLE_MATERIAL_COUNT,
    ACDRUM_CONSOLE_MIC_COUNT, ACDRUM_CONSOLE_PRESET_COUNT, ACDRUM_CONSOLE_ROOM_COUNT,
    ACDRUM_W4_W5_COMBINED_BUDGET, ACDRUM_W5_MAX_PRIMITIVES, AcousticDrumConsoleHarnessApp,
    AcousticDrumConsoleHit, AcousticDrumConsoleLayout, AcousticDrumConsoleThemeColors,
    AcousticDrumConsoleViewState, ConsoleAbSlot, DrumKnobId, DrumRoomProfile, DrumShellMaterial,
    KEY_ACDRUM_CONSOLE_CANVAS, KEY_ACDRUM_CONSOLE_ROOT, apply_acoustic_drum_console_hit,
    build_acoustic_drum_console_commands_with_report, hit_test_acoustic_drum_console,
    render_acoustic_drum_console,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/acoustic_drum_bleed_console_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read acoustic_drum_bleed_console_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn center_of(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.origin.x < b.origin.x + b.size.x
        && a.origin.x + a.size.x > b.origin.x
        && a.origin.y < b.origin.y + b.size.y
        && a.origin.y + a.size.y > b.origin.y
}

fn assert_command_within_bounds(cmd: &Draw2dCommand, bounds: Rect) {
    let eps = 3.0_f32;
    let min_x = bounds.origin.x - eps;
    let min_y = bounds.origin.y - eps;
    let max_x = bounds.origin.x + bounds.size.x + eps;
    let max_y = bounds.origin.y + bounds.size.y + eps;
    match cmd {
        Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
            assert!(rect.origin.x >= min_x && rect.origin.y >= min_y);
            assert!(rect.origin.x + rect.size.x <= max_x && rect.origin.y + rect.size.y <= max_y);
        }
        Draw2dCommand::Line { start, end, .. } => {
            assert!(start.x >= min_x && start.x <= max_x);
            assert!(start.y >= min_y && start.y <= max_y);
            assert!(end.x >= min_x && end.x <= max_x);
            assert!(end.y >= min_y && end.y <= max_y);
        }
        Draw2dCommand::Polyline { points, .. } => {
            for pt in points {
                assert!(pt.x >= min_x && pt.x <= max_x);
                assert!(pt.y >= min_y && pt.y <= max_y);
            }
        }
        Draw2dCommand::Circle { center, radius, .. } => {
            assert!(center.x - *radius >= min_x);
            assert!(center.y - *radius >= min_y);
            assert!(center.x + *radius <= max_x);
            assert!(center.y + *radius <= max_y);
        }
        Draw2dCommand::Text { bounds: tb, .. } => {
            assert!(tb.origin.x >= min_x && tb.origin.y >= min_y);
            assert!(tb.origin.x + tb.size.x <= max_x && tb.origin.y + tb.size.y <= max_y);
        }
        _ => {}
    }
}

#[test]
fn primitive_budget_stays_within_1050_across_all_4_themes() {
    const _: () = assert!(
        1300 + ACDRUM_W5_MAX_PRIMITIVES <= ACDRUM_W4_W5_COMBINED_BUDGET
            && ACDRUM_W4_W5_COMBINED_BUDGET <= 2400
    );

    let viewports = [
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        Rect::new(0.0, 0.0, 1024.0, 640.0),
    ];
    let state = AcousticDrumConsoleViewState::full_load_showcase();

    for theme_id in DawThemeId::ALL {
        for bounds in viewports {
            let layout = AcousticDrumConsoleLayout::compute(bounds);
            assert!(!rects_overlap(
                layout.preset_bar_rect,
                layout.bleed_panel_rect
            ));
            assert!(!rects_overlap(
                layout.bleed_panel_rect,
                layout.knob_panel_rect
            ));
            for i in 0..layout.mic_strips.len() {
                for j in (i + 1)..layout.mic_strips.len() {
                    assert!(!rects_overlap(layout.mic_strips[i], layout.mic_strips[j]));
                }
            }
            for i in 0..layout.knob_cards.len() {
                for j in (i + 1)..layout.knob_cards.len() {
                    assert!(!rects_overlap(layout.knob_cards[i], layout.knob_cards[j]));
                }
            }

            let (cmds, report) =
                build_acoustic_drum_console_commands_with_report(&state, theme_id, bounds);
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), report.total_primitives);
            assert!(report.preset_material_primitives <= PRESET_MATERIAL_BAR_MAX_PRIMITIVES);
            assert!(report.bleed_mixer_primitives <= BLEED_MIXER_SECTION_MAX_PRIMITIVES);
            assert!(report.knob_section_primitives <= KNOB_SECTION_MAX_PRIMITIVES);
            assert!(
                report.total_primitives <= ACDRUM_W5_MAX_PRIMITIVES,
                "theme {:?} primitives {} > {}",
                theme_id,
                report.total_primitives,
                ACDRUM_W5_MAX_PRIMITIVES
            );
            println!(
                "[ACDRUM_CONSOLE_STATS] {:?} {}x{}: total={} (preset_material={}, bleed_mixer={}, knobs={})",
                theme_id,
                bounds.size.x as u32,
                bounds.size.y as u32,
                report.total_primitives,
                report.preset_material_primitives,
                report.bleed_mixer_primitives,
                report.knob_section_primitives
            );
            for cmd in &cmds {
                assert_command_within_bounds(cmd, bounds);
            }
        }
    }
}

#[test]
fn zero_hardcoded_rgba_in_production_sources() {
    let files = source_files();
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");
    let color_ctor_rgba = concat!("Draw2d", "Color::", "rgba");
    let color_ctor_new = concat!("Rgba8", "::new(");
    let color_ctor_rgb = concat!("Rgba8", "::rgb(");
    let color_ctor_from = concat!("from_", "rgba");
    let rgba_new = concat!("Rgba", "::new(");
    let rgba_from = concat!("Rgba", "::from_");

    for path in files {
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if file_name == "tests.rs" {
            continue;
        }
        let content = fs::read_to_string(&path).expect("read production source");
        assert!(!content.contains(hardcoded_rgba), "{file_name}");
        assert!(!content.contains(color_ctor_rgba), "{file_name}");
        assert!(!content.contains(color_ctor_new), "{file_name}");
        assert!(!content.contains(color_ctor_rgb), "{file_name}");
        assert!(!content.contains(color_ctor_from), "{file_name}");
        assert!(!content.contains(rgba_new), "{file_name}");
        assert!(!content.contains(rgba_from), "{file_name}");
    }
}

#[test]
fn wcag_contrast_audit_passes_all_4_themes() {
    for theme_id in DawThemeId::ALL {
        let colors = AcousticDrumConsoleThemeColors::for_theme(theme_id);
        let min_body = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        let min_ui = 3.0;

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
                colors.high_contrast_border_on(colors.panel_bg),
                colors.panel_bg
            ) >= min_ui,
            "panel border contrast failed for {:?}",
            theme_id
        );
        assert!(
            contrast_ratio(
                colors.high_contrast_border_on(colors.card_bg),
                colors.card_bg
            ) >= min_ui,
            "card border contrast failed for {:?}",
            theme_id
        );
        assert!(
            contrast_ratio(colors.knob_track_color(), colors.card_bg) >= min_ui,
            "knob track contrast failed for {:?}",
            theme_id
        );
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert_eq!(COPY_PRESET_CATEGORIES.len(), ACDRUM_CONSOLE_CATEGORY_COUNT);
    assert_eq!(COPY_PRESET_NAMES.len(), ACDRUM_CONSOLE_PRESET_COUNT);
    assert_eq!(COPY_SHELL_MATERIALS.len(), ACDRUM_CONSOLE_MATERIAL_COUNT);
    assert_eq!(COPY_MIC_BUS_NAMES.len(), ACDRUM_CONSOLE_MIC_COUNT);
    assert_eq!(COPY_ROOM_PROFILES.len(), ACDRUM_CONSOLE_ROOM_COUNT);
    assert_eq!(COPY_KNOB_LABELS.len(), ACDRUM_CONSOLE_KNOB_COUNT);

    let forbidden = [
        concat!("AC", "DRUM"),
        concat!("sch", "ema"),
        concat!("D", "SP"),
        concat!("D", "TO"),
        concat!("RoomProfile", "Kind"),
        concat!("ShellMaterial", "Kind"),
        concat!("Wave", "-1"),
        concat!("R", "FC"),
    ];

    for text in UI_COPY_CATALOG.iter().chain(COPY_PRESET_NAMES.iter()) {
        assert!(!text.is_empty());
        assert!(
            text.chars().all(|c| !c.is_ascii_alphabetic()),
            "unexpected ascii latin letter in UI copy: {text}"
        );
        for banned in forbidden {
            assert!(!text.contains(banned), "jargon {banned} leaked in {text}");
        }
    }

    for preset_idx in 0..ACDRUM_CONSOLE_PRESET_COUNT {
        let readout = format_preset_readout_zh(preset_idx);
        assert!(readout.chars().all(|c| !c.is_ascii_alphabetic()));
    }
    for knob in DrumKnobId::ALL {
        let s = format_knob_value_zh(knob, 0.5);
        assert!(s.chars().all(|c| !c.is_ascii_alphabetic()));
    }
    let bleed_str = format_mic_bleed_zh(0.42);
    assert!(bleed_str.chars().all(|c| !c.is_ascii_alphabetic()));
}

#[test]
fn hit_test_detects_presets_ab_and_5_shell_materials() {
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let layout = AcousticDrumConsoleLayout::compute(bounds);
    let mut state = AcousticDrumConsoleViewState::default();

    for (idx, &pill) in layout
        .category_pills
        .iter()
        .enumerate()
        .take(ACDRUM_CONSOLE_CATEGORY_COUNT)
    {
        let hit = hit_test_acoustic_drum_console(bounds, center_of(pill), &state);
        assert_eq!(hit, Some(AcousticDrumConsoleHit::SelectCategory(idx as u8)));
        apply_acoustic_drum_console_hit(&mut state, hit.expect("category hit"));
        assert_eq!(state.active_category_index, idx as u8);
    }

    let next_hit =
        hit_test_acoustic_drum_console(bounds, center_of(layout.next_preset_btn), &state);
    assert_eq!(next_hit, Some(AcousticDrumConsoleHit::NextPreset));
    apply_acoustic_drum_console_hit(&mut state, next_hit.expect("next hit"));

    let prev_hit =
        hit_test_acoustic_drum_console(bounds, center_of(layout.prev_preset_btn), &state);
    assert_eq!(prev_hit, Some(AcousticDrumConsoleHit::PrevPreset));
    apply_acoustic_drum_console_hit(&mut state, prev_hit.expect("prev hit"));

    let slot_b_hit = hit_test_acoustic_drum_console(bounds, center_of(layout.slot_b_btn), &state);
    assert_eq!(
        slot_b_hit,
        Some(AcousticDrumConsoleHit::SwitchAbSlot(ConsoleAbSlot::SlotB))
    );
    apply_acoustic_drum_console_hit(&mut state, slot_b_hit.expect("slot b"));
    assert_eq!(state.active_slot, ConsoleAbSlot::SlotB);

    let slot_a_hit = hit_test_acoustic_drum_console(bounds, center_of(layout.slot_a_btn), &state);
    assert_eq!(
        slot_a_hit,
        Some(AcousticDrumConsoleHit::SwitchAbSlot(ConsoleAbSlot::SlotA))
    );
    apply_acoustic_drum_console_hit(&mut state, slot_a_hit.expect("slot a"));
    assert_eq!(state.active_slot, ConsoleAbSlot::SlotA);

    let copy_hit = hit_test_acoustic_drum_console(bounds, center_of(layout.copy_slot_btn), &state);
    assert_eq!(
        copy_hit,
        Some(AcousticDrumConsoleHit::CopyActiveSlotToOther)
    );
    apply_acoustic_drum_console_hit(&mut state, copy_hit.expect("copy slot"));
    assert_eq!(state.slot_a, state.slot_b);

    for (idx, material) in DrumShellMaterial::ALL.iter().enumerate() {
        let hit =
            hit_test_acoustic_drum_console(bounds, center_of(layout.material_pills[idx]), &state);
        assert_eq!(
            hit,
            Some(AcousticDrumConsoleHit::SelectShellMaterial(*material))
        );
        apply_acoustic_drum_console_hit(&mut state, hit.expect("material hit"));
        assert_eq!(state.shell_material, *material);
    }
}

#[test]
fn hit_test_detects_8_mic_toggles_and_4_room_profiles() {
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let layout = AcousticDrumConsoleLayout::compute(bounds);
    let mut state = AcousticDrumConsoleViewState::default();

    for (idx, room) in DrumRoomProfile::ALL.iter().enumerate() {
        let hit = hit_test_acoustic_drum_console(bounds, center_of(layout.room_btns[idx]), &state);
        assert_eq!(hit, Some(AcousticDrumConsoleHit::SelectRoomProfile(*room)));
        apply_acoustic_drum_console_hit(&mut state, hit.expect("room hit"));
        assert_eq!(state.room_profile, *room);
    }

    for idx in 0..ACDRUM_CONSOLE_MIC_COUNT {
        let phase_hit =
            hit_test_acoustic_drum_console(bounds, center_of(layout.mic_phase_btns[idx]), &state);
        assert_eq!(phase_hit, Some(AcousticDrumConsoleHit::ToggleMicPhase(idx)));
        apply_acoustic_drum_console_hit(&mut state, phase_hit.expect("phase hit"));
        assert!(state.mic_channels[idx].phase_inverted);

        let mute_hit =
            hit_test_acoustic_drum_console(bounds, center_of(layout.mic_mute_btns[idx]), &state);
        assert_eq!(mute_hit, Some(AcousticDrumConsoleHit::ToggleMicMute(idx)));
        apply_acoustic_drum_console_hit(&mut state, mute_hit.expect("mute hit"));
        assert!(state.mic_channels[idx].muted);

        let solo_hit =
            hit_test_acoustic_drum_console(bounds, center_of(layout.mic_solo_btns[idx]), &state);
        assert_eq!(solo_hit, Some(AcousticDrumConsoleHit::ToggleMicSolo(idx)));
        apply_acoustic_drum_console_hit(&mut state, solo_hit.expect("solo hit"));
        assert!(state.mic_channels[idx].soloed);
    }
}

#[test]
fn hit_test_detects_all_6_precision_knobs() {
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let layout = AcousticDrumConsoleLayout::compute(bounds);
    let state = AcousticDrumConsoleViewState::full_load_showcase();

    for (idx, knob) in DrumKnobId::ALL.iter().enumerate() {
        let hit = hit_test_acoustic_drum_console(bounds, center_of(layout.knob_cards[idx]), &state);
        assert_eq!(hit, Some(AcousticDrumConsoleHit::SelectKnob(*knob)));
        assert_eq!(knob.index(), idx);
    }
}

#[test]
fn nan_and_out_of_range_knob_values_render_safely() {
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let mut state = AcousticDrumConsoleViewState::full_load_showcase();
    state.knob_normalized = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -42.0,
        99.5,
        f32::NAN,
    ];
    for (idx, ch) in state.mic_channels.iter_mut().enumerate() {
        ch.fader_level = if idx % 2 == 0 { f32::NAN } else { 5.0 };
        ch.bleed_amount = if idx % 2 == 0 {
            f32::NEG_INFINITY
        } else {
            -3.0
        };
    }

    for theme_id in DawThemeId::ALL {
        let mut cmds = Vec::new();
        let report = render_acoustic_drum_console(&mut cmds, bounds, &state, theme_id);
        assert!(report.total_primitives > 0);
        assert!(report.total_primitives <= ACDRUM_W5_MAX_PRIMITIVES);
        for cmd in &cmds {
            assert_command_within_bounds(cmd, bounds);
        }
    }
}

#[test]
fn offscreen_harness_renders_4_distinct_theme_webps() {
    let capture_dir = std::env::var_os("ACDRUM_CONSOLE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create acoustic drum console capture dir");
    }

    let cases = [
        ("acoustic_drum_console_dark_1280x720", DawThemeId::Dark),
        ("acoustic_drum_console_light_1280x720", DawThemeId::Light),
        (
            "acoustic_drum_console_warm_analog_1280x720",
            DawThemeId::WarmAnalog,
        ),
        (
            "acoustic_drum_console_high_contrast_1280x720",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 720_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = AcousticDrumConsoleViewState::full_load_showcase();
        let app =
            AcousticDrumConsoleHarnessApp::new(state, theme_id, (width as f32, height as f32));
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render acoustic drum console frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ACDRUM_CONSOLE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ACDRUM_CONSOLE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save acoustic drum console png");
        }
        rendered.push(img);
    }

    assert_eq!(rendered.len(), 4);
    for i in 0..rendered.len() {
        for j in (i + 1)..rendered.len() {
            assert!(
                rendered[i].diff_region_ratio(&rendered[j], full_rect, 4) > 0.05,
                "themes {i} and {j} rendered too similarly"
            );
        }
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
