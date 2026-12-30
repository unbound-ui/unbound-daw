use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::fm_mseg_operator_console_ui::copy::{
    COPY_CHANNEL_LABELS, COPY_FACTORY_PRESETS, COPY_PRESET_CATEGORIES, COPY_WAVEFORM_NAMES,
    UI_COPY_CATALOG, format_detune_zh, format_feedback_zh, format_fixed_hz_zh,
    format_header_summary_zh, format_operator_badge_zh, format_percent_zh, format_point_summary_zh,
    format_preset_readout_zh, format_ratio_zh, format_time_sec_zh, format_waveform_btn_zh,
    loop_mode_zh, mod_mode_zh, oversample_zh, theme_name_zh,
};
use crate::views::fm_mseg_operator_console_ui::mseg_editor::{
    mseg_point_to_screen, mseg_tension_handle_pos,
};
use crate::views::fm_mseg_operator_console_ui::state::{
    ConsoleLoopMode, ConsoleModMode, ConsoleOversample, FM_CONSOLE_MAX_PRIMITIVES,
    FM_CONSOLE_PRESET_COUNT, FmConsoleIntent, FmConsoleLayout, FmMsegOperatorConsoleState,
    apply_fm_console_intent,
};
use crate::views::fm_mseg_operator_console_ui::theme_binding::FmConsoleThemeColors;
use crate::views::fm_mseg_operator_console_ui::{
    FmConsoleHarnessApp, KEY_FM_CONSOLE_CANVAS, KEY_FM_CONSOLE_ROOT, hit_test_fm_console,
    render_fm_mseg_operator_console, render_fm_mseg_operator_console_with_stats,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/fm_mseg_operator_console_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read fm_mseg_operator_console_ui dir");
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

#[test]
fn full_load_primitive_budget_four_themes_dual_res() {
    let viewports = [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)];
    for theme_id in DawThemeId::ALL {
        let state = FmMsegOperatorConsoleState::full_load_showcase(theme_id);
        assert_eq!(state.active_channel().clamped_point_count(), 32);
        for (w, h) in viewports {
            let (cmds, stats) = render_fm_mseg_operator_console_with_stats(&state, w, h);
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(
                stats.total_primitives <= FM_CONSOLE_MAX_PRIMITIVES,
                "theme {:?} {}x{} primitives {} > {}",
                theme_id,
                w,
                h,
                stats.total_primitives,
                FM_CONSOLE_MAX_PRIMITIVES
            );
            println!(
                "[FM_CONSOLE_STATS] {:?} {}x{}: total={} (header={}, preset={}, mseg={}, operator={})",
                theme_id,
                w as u32,
                h as u32,
                stats.total_primitives,
                stats.header_primitives,
                stats.preset_bar_primitives,
                stats.mseg_primitives,
                stats.operator_primitives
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
        let colors = FmConsoleThemeColors::for_theme(theme_id);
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
            contrast_ratio(colors.text_secondary, colors.panel_bg) >= min_ui,
            "secondary on panel failed for {:?}",
            theme_id
        );
        assert!(
            contrast_ratio(colors.text_secondary, colors.card_bg) >= min_ui,
            "secondary on card failed for {:?}",
            theme_id
        );
        assert!(
            contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= min_body,
            "lcd digits on lcd bg failed for {:?}",
            theme_id
        );

        let on_accent = colors.best_readable_text_on(colors.accent_primary);
        assert!(
            contrast_ratio(on_accent, colors.accent_primary) >= min_body,
            "pill text on accent failed for {:?}",
            theme_id
        );

        let on_success = colors.best_readable_text_on(colors.status_success);
        assert!(
            contrast_ratio(on_success, colors.status_success) >= min_body,
            "badge text on success failed for {:?}",
            theme_id
        );

        let on_warning = colors.best_readable_text_on(colors.status_warning);
        assert!(
            contrast_ratio(on_warning, colors.status_warning) >= min_body,
            "badge text on warning failed for {:?}",
            theme_id
        );

        for (ch_idx, ch_bg) in colors.channel_accents.iter().enumerate() {
            let fg = colors.best_readable_text_on(*ch_bg);
            assert!(
                contrast_ratio(fg, *ch_bg) >= min_body,
                "channel {ch_idx} pill contrast failed for {:?}",
                theme_id
            );
        }
    }
}

#[test]
fn interactive_hit_testing_mseg_operator_and_presets() {
    let mut state = FmMsegOperatorConsoleState::full_load_showcase(DawThemeId::Dark);
    let w = 1280.0_f32;
    let h = 800.0_f32;
    let layout = FmConsoleLayout::compute(w, h);
    let center = |r: Rect| Vec2::new(r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5);

    let ch3_pos = center(layout.mseg_channel_pills[3]);
    let intent = hit_test_fm_console(&state, w, h, ch3_pos.x, ch3_pos.y).expect("channel 3 hit");
    assert_eq!(intent, FmConsoleIntent::SelectMsegChannel(3));
    apply_fm_console_intent(&mut state, intent);
    assert_eq!(state.active_mseg_channel, 3);

    let loop_pos = center(layout.mseg_loop_btn);
    let intent = hit_test_fm_console(&state, w, h, loop_pos.x, loop_pos.y).expect("loop hit");
    assert_eq!(intent, FmConsoleIntent::CycleMsegLoopMode);
    apply_fm_console_intent(&mut state, intent);
    assert_eq!(state.active_channel().loop_mode, ConsoleLoopMode::FreeLoop);

    let sync_pos = center(layout.mseg_sync_btn);
    let prev_sync = state.active_channel().tempo_sync;
    let intent = hit_test_fm_console(&state, w, h, sync_pos.x, sync_pos.y).expect("sync hit");
    assert_eq!(intent, FmConsoleIntent::ToggleMsegTempoSync);
    apply_fm_console_intent(&mut state, intent);
    assert_eq!(state.active_channel().tempo_sync, !prev_sync);

    let pt1 = state.active_channel().points[1];
    let pt1_pos = mseg_point_to_screen(
        layout.mseg_plot_rect,
        pt1.time_sec,
        pt1.level,
        state.active_channel().max_time_sec(),
    );
    let intent = hit_test_fm_console(&state, w, h, pt1_pos.x, pt1_pos.y).expect("mseg point hit");
    assert_eq!(intent, FmConsoleIntent::SelectMsegPoint(Some(1)));
    apply_fm_console_intent(&mut state, intent);
    assert_eq!(state.selected_mseg_point, Some(1));

    let ten_pos =
        mseg_tension_handle_pos(layout.mseg_plot_rect, state.active_channel(), 2).expect("ten pos");
    let intent = hit_test_fm_console(&state, w, h, ten_pos.x, ten_pos.y).expect("tension hit");
    assert!(matches!(
        intent,
        FmConsoleIntent::SetMsegTension { index: 2, .. }
    ));
    apply_fm_console_intent(&mut state, intent);

    let count_before_add = state.active_channel().clamped_point_count();
    let add_pos = center(layout.mseg_add_btn);
    let intent = hit_test_fm_console(&state, w, h, add_pos.x, add_pos.y).expect("add point hit");
    assert!(matches!(intent, FmConsoleIntent::AddMsegPoint { .. }));
    apply_fm_console_intent(&mut state, intent);
    assert_eq!(
        state.active_channel().clamped_point_count(),
        count_before_add + 1
    );

    let rem_pos = center(layout.mseg_remove_btn);
    let intent = hit_test_fm_console(&state, w, h, rem_pos.x, rem_pos.y).expect("remove hit");
    assert!(matches!(intent, FmConsoleIntent::RemoveMsegPoint(_)));
    apply_fm_console_intent(&mut state, intent);
    assert_eq!(
        state.active_channel().clamped_point_count(),
        count_before_add
    );

    let wf_pos = center(layout.op_waveform_btn);
    let intent = hit_test_fm_console(&state, w, h, wf_pos.x, wf_pos.y).expect("waveform hit");
    assert_eq!(intent, FmConsoleIntent::CycleOperatorWaveform);
    apply_fm_console_intent(&mut state, intent);
    assert_eq!(state.operator.waveform_index, 1);

    let ring_pos = center(layout.op_mod_mode_pills[2]);
    let intent = hit_test_fm_console(&state, w, h, ring_pos.x, ring_pos.y).expect("ring mod hit");
    assert_eq!(
        intent,
        FmConsoleIntent::SetOperatorModMode(ConsoleModMode::RingMod)
    );
    apply_fm_console_intent(&mut state, intent);
    assert_eq!(state.operator.mod_mode, ConsoleModMode::RingMod);

    let freq_pos = center(layout.op_freq_mode_btn);
    let intent = hit_test_fm_console(&state, w, h, freq_pos.x, freq_pos.y).expect("freq mode hit");
    assert_eq!(intent, FmConsoleIntent::ToggleOperatorFreqMode);
    apply_fm_console_intent(&mut state, intent);
    assert!(state.operator.fixed_freq_mode);

    let ratio_pos = center(layout.op_ratio_track);
    let intent = hit_test_fm_console(&state, w, h, ratio_pos.x, ratio_pos.y).expect("ratio hit");
    assert!(matches!(intent, FmConsoleIntent::SetOperatorRatio(_)));
    apply_fm_console_intent(&mut state, intent);

    let detune_pos = center(layout.op_detune_track);
    let intent = hit_test_fm_console(&state, w, h, detune_pos.x, detune_pos.y).expect("detune hit");
    assert!(matches!(intent, FmConsoleIntent::SetOperatorDetuneCents(_)));
    apply_fm_console_intent(&mut state, intent);

    let fb_pos = center(layout.op_feedback_track);
    let intent = hit_test_fm_console(&state, w, h, fb_pos.x, fb_pos.y).expect("feedback hit");
    assert!(matches!(intent, FmConsoleIntent::SetOperatorFeedback(_)));
    apply_fm_console_intent(&mut state, intent);

    let damp_pos = center(layout.op_damping_track);
    let intent = hit_test_fm_console(&state, w, h, damp_pos.x, damp_pos.y).expect("damping hit");
    assert!(matches!(
        intent,
        FmConsoleIntent::SetOperatorFeedbackDamping(_)
    ));
    apply_fm_console_intent(&mut state, intent);

    let cat_pos = center(layout.category_pills[5]);
    let intent = hit_test_fm_console(&state, w, h, cat_pos.x, cat_pos.y).expect("cat 5 hit");
    assert_eq!(intent, FmConsoleIntent::SelectPresetCategory(5));
    apply_fm_console_intent(&mut state, intent);
    assert_eq!(state.preset_category_index, 5);
    assert_eq!(state.preset_index, 20);

    let next_pos = center(layout.preset_next_btn);
    let intent = hit_test_fm_console(&state, w, h, next_pos.x, next_pos.y).expect("next preset");
    assert_eq!(intent, FmConsoleIntent::StepPreset(1));
    apply_fm_console_intent(&mut state, intent);
    assert_eq!(state.preset_index, 21);

    let prev_pos = center(layout.preset_prev_btn);
    let intent = hit_test_fm_console(&state, w, h, prev_pos.x, prev_pos.y).expect("prev preset");
    assert_eq!(intent, FmConsoleIntent::StepPreset(-1));
    apply_fm_console_intent(&mut state, intent);
    assert_eq!(state.preset_index, 20);

    let morph_pos = Vec2::new(
        layout.morph_track_rect.origin.x + layout.morph_track_rect.size.x * 0.75,
        layout.morph_track_rect.origin.y + layout.morph_track_rect.size.y * 0.5,
    );
    let intent = hit_test_fm_console(&state, w, h, morph_pos.x, morph_pos.y).expect("morph hit");
    assert!(matches!(intent, FmConsoleIntent::SetMorphPosition(_)));
    apply_fm_console_intent(&mut state, intent);
    assert!((state.morph_position - 0.75).abs() < 0.05);

    let os_pos = center(layout.oversample_pills[1]);
    let intent = hit_test_fm_console(&state, w, h, os_pos.x, os_pos.y).expect("oversample hit");
    assert_eq!(
        intent,
        FmConsoleIntent::SetOversample(ConsoleOversample::X2)
    );
    apply_fm_console_intent(&mut state, intent);
    assert_eq!(state.oversample, ConsoleOversample::X2);
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert_eq!(COPY_FACTORY_PRESETS.len(), FM_CONSOLE_PRESET_COUNT);
    let forbidden_terms = [
        "FMADD",
        "M12",
        "W5",
        "W4",
        "MSEG",
        "Morph",
        "Thru-Zero",
        "Oversample",
        "PhaseMod",
        "RingMod",
        "OneShot",
        "SustainLoop",
        "FreeLoop",
        "Draw2d",
        "FmConsoleIntent",
        "TODO",
        "FIXME",
    ];

    let mut texts: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_owned()).collect();
    texts.extend(COPY_CHANNEL_LABELS.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_WAVEFORM_NAMES.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_PRESET_CATEGORIES.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_FACTORY_PRESETS.iter().map(|s| (*s).to_owned()));
    for theme_id in DawThemeId::ALL {
        texts.push(theme_name_zh(theme_id).to_owned());
    }
    for mode in ConsoleLoopMode::ALL {
        texts.push(loop_mode_zh(mode).to_owned());
    }
    for mode in ConsoleModMode::ALL {
        texts.push(mod_mode_zh(mode).to_owned());
    }
    for factor in ConsoleOversample::ALL {
        texts.push(oversample_zh(factor).to_owned());
    }
    texts.push(format_operator_badge_zh(0, true));
    texts.push(format_operator_badge_zh(3, false));
    texts.push(format_waveform_btn_zh(2));
    texts.push(format_ratio_zh(2.5));
    texts.push(format_fixed_hz_zh(440.0));
    texts.push(format_detune_zh(-12.5));
    texts.push(format_feedback_zh(1.25));
    texts.push(format_percent_zh(0.62));
    texts.push(format_preset_readout_zh(1, 4));
    texts.push(format_time_sec_zh(4.0));
    texts.push(format_point_summary_zh(Some(5), 32, 1.25, 0.72, -0.3));
    texts.push(format_point_summary_zh(None, 32, 0.0, 0.0, 0.0));
    texts.push(format_header_summary_zh(0, 4, ConsoleOversample::X4));

    let state = FmMsegOperatorConsoleState::full_load_showcase(DawThemeId::Dark);
    for cmd in render_fm_mseg_operator_console(&state, 1280.0, 800.0) {
        if let Draw2dCommand::Text { text, .. } = cmd {
            texts.push(text);
        }
    }

    for text in &texts {
        let lower = text.to_ascii_lowercase();
        for term in &forbidden_terms {
            assert!(
                !lower.contains(&term.to_ascii_lowercase()),
                "forbidden jargon '{term}' found in UI text '{text}'"
            );
        }
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("FM_MSEG_CONSOLE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create fm mseg console capture dir");
    }

    let cases = [
        ("fm_mseg_console_dark_1280x800", DawThemeId::Dark),
        ("fm_mseg_console_light_1280x800", DawThemeId::Light),
        (
            "fm_mseg_console_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
        ),
        (
            "fm_mseg_console_high_contrast_1280x800",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 800_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = FmMsegOperatorConsoleState::full_load_showcase(theme_id);
        let app = FmConsoleHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render fm mseg console frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_FM_CONSOLE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_FM_CONSOLE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save fm mseg console png");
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
