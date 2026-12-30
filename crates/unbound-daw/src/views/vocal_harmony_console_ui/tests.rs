use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_harmony_console_ui::copy::{
    COPY_ROOT_NAMES, COPY_VOICE_ROLES, UI_COPY_CATALOG, audition_mode_zh, format_follow_track_zh,
    format_formant_zh, format_gain_db_zh, format_guide_track_zh, format_interval_zh,
    format_key_summary_zh, format_mean_after_zh, format_mean_before_zh, format_pan_zh,
    format_percent_zh, format_retune_ms_zh, format_root_selector_zh, format_scale_selector_zh,
    format_tighten_ratio_zh, scale_name_zh, theme_name_zh,
};
use crate::views::vocal_harmony_console_ui::render::{
    KEY_VOCAL_CONSOLE_CANVAS, KEY_VOCAL_CONSOLE_ROOT, VocalHarmonyConsoleHarnessApp,
    hit_test_console_pointer, render_vocal_harmony_console,
    render_vocal_harmony_console_with_stats,
};
use crate::views::vocal_harmony_console_ui::state::{
    AlignAuditionMode, ConsoleScalePreset, RETUNE_SPEED_MAX_MS, VOCAL_CONSOLE_MAX_PRIMITIVES,
    VOICE_GAIN_MAX_DB, VOICE_GAIN_MIN_DB, VOICE_INTERVAL_MAX_ST, VOICE_INTERVAL_MIN_ST,
    VocalHarmonyConsoleAction, VocalHarmonyConsoleLayout, VocalHarmonyConsoleState,
    apply_console_action,
};
use crate::views::vocal_harmony_console_ui::theme_bridge::VocalHarmonyConsoleColors;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/vocal_harmony_console_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read vocal_harmony_console_ui dir");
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
        let state = VocalHarmonyConsoleState::full_load_showcase(theme_id);
        for (w, h) in viewports {
            let (cmds, stats) = render_vocal_harmony_console_with_stats(&state, w, h);
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(
                stats.total_primitives <= VOCAL_CONSOLE_MAX_PRIMITIVES,
                "theme {:?} {}x{} primitives {} > {}",
                theme_id,
                w,
                h,
                stats.total_primitives,
                VOCAL_CONSOLE_MAX_PRIMITIVES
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
        let colors = VocalHarmonyConsoleColors::for_theme(theme_id);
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

        let on_accent = colors.best_readable_text_on(colors.accent_primary);
        assert!(
            contrast_ratio(on_accent, colors.accent_primary) >= min_body,
            "button text on accent failed for {:?}",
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

        let on_danger = colors.best_readable_text_on(colors.status_danger);
        assert!(
            contrast_ratio(on_danger, colors.status_danger) >= min_body,
            "badge text on danger failed for {:?}",
            theme_id
        );
    }
}

#[test]
fn interactive_hit_testing_and_state_transitions() {
    let mut state = VocalHarmonyConsoleState::full_load_showcase(DawThemeId::Dark);
    let w = 1280.0_f32;
    let h = 800.0_f32;
    let layout = VocalHarmonyConsoleLayout::compute(w, h);

    let center = |r: Rect| Vec2::new(r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5);

    let act =
        hit_test_console_pointer(w, h, center(layout.root_btn_rect)).expect("root button hit");
    assert_eq!(act, VocalHarmonyConsoleAction::CycleRootPitchClass);
    apply_console_action(&mut state, &act);
    assert_eq!(state.root_pc, 1);

    let act =
        hit_test_console_pointer(w, h, center(layout.scale_btn_rect)).expect("scale button hit");
    assert_eq!(act, VocalHarmonyConsoleAction::CycleScalePreset);
    apply_console_action(&mut state, &act);
    assert_eq!(state.scale_preset, ConsoleScalePreset::NaturalMinor);

    let act =
        hit_test_console_pointer(w, h, center(layout.snap_btn_rect)).expect("snap button hit");
    assert_eq!(act, VocalHarmonyConsoleAction::SnapAllToScale);
    apply_console_action(&mut state, &act);
    assert_eq!(state.correction_strength_pct, 100);

    apply_console_action(
        &mut state,
        &VocalHarmonyConsoleAction::SetCorrectionStrength(150),
    );
    assert_eq!(state.correction_strength_pct, 100);
    apply_console_action(
        &mut state,
        &VocalHarmonyConsoleAction::SetRetuneSpeedMs(999),
    );
    assert_eq!(state.retune_speed_ms, RETUNE_SPEED_MAX_MS);
    apply_console_action(
        &mut state,
        &VocalHarmonyConsoleAction::SetVibratoPreserve(250),
    );
    assert_eq!(state.vibrato_preserve_pct, 100);
    apply_console_action(&mut state, &VocalHarmonyConsoleAction::SetNaturalDrift(200));
    assert_eq!(state.natural_drift_pct, 100);
    apply_console_action(
        &mut state,
        &VocalHarmonyConsoleAction::SetSibilanceSensitivity(180),
    );
    assert_eq!(state.sibilance_sensitivity_pct, 100);

    let strip0 = layout.voice_strips[0];
    let en_act = hit_test_console_pointer(w, h, center(strip0.enable_btn)).expect("enable hit");
    apply_console_action(&mut state, &en_act);
    assert!(!state.voices[0].enabled);

    let mute_act = hit_test_console_pointer(w, h, center(strip0.mute_btn)).expect("mute hit");
    apply_console_action(&mut state, &mute_act);
    assert!(state.voices[0].mute);

    let solo_act = hit_test_console_pointer(w, h, center(strip0.solo_btn)).expect("solo hit");
    apply_console_action(&mut state, &solo_act);
    assert!(state.voices[0].solo);

    let inc_act = hit_test_console_pointer(w, h, center(strip0.interval_inc_btn)).expect("inc hit");
    let before_st = state.voices[0].interval_semitones;
    apply_console_action(&mut state, &inc_act);
    assert_eq!(state.voices[0].interval_semitones, before_st + 1);

    apply_console_action(
        &mut state,
        &VocalHarmonyConsoleAction::NudgeVoiceInterval {
            voice_index: 0,
            delta: 50,
        },
    );
    assert_eq!(state.voices[0].interval_semitones, VOICE_INTERVAL_MAX_ST);
    apply_console_action(
        &mut state,
        &VocalHarmonyConsoleAction::NudgeVoiceInterval {
            voice_index: 0,
            delta: -90,
        },
    );
    assert_eq!(state.voices[0].interval_semitones, VOICE_INTERVAL_MIN_ST);

    apply_console_action(
        &mut state,
        &VocalHarmonyConsoleAction::SetVoiceGainDb {
            voice_index: 1,
            gain_db: 20.0,
        },
    );
    assert!((state.voices[1].gain_db - VOICE_GAIN_MAX_DB).abs() < 1e-5);
    apply_console_action(
        &mut state,
        &VocalHarmonyConsoleAction::SetVoiceGainDb {
            voice_index: 1,
            gain_db: -80.0,
        },
    );
    assert!((state.voices[1].gain_db - VOICE_GAIN_MIN_DB).abs() < 1e-5);

    apply_console_action(
        &mut state,
        &VocalHarmonyConsoleAction::SetVoicePan {
            voice_index: 2,
            pan: 3.0,
        },
    );
    assert!((state.voices[2].pan - 1.0).abs() < 1e-5);

    let run_act = hit_test_console_pointer(w, h, center(layout.align_run_btn)).expect("align hit");
    assert_eq!(run_act, VocalHarmonyConsoleAction::RunMultitrackAlign);
    apply_console_action(
        &mut state,
        &VocalHarmonyConsoleAction::SetAlignTimeTightness(95),
    );
    apply_console_action(
        &mut state,
        &VocalHarmonyConsoleAction::SetAlignPitchTightness(90),
    );
    apply_console_action(&mut state, &run_act);
    assert!(state.align_panel.aligned_ready);
    assert!(state.align_panel.mean_after_ms < state.align_panel.mean_before_ms);

    let orig_act = hit_test_console_pointer(w, h, center(layout.align_audition_btns[0]))
        .expect("audition original hit");
    apply_console_action(&mut state, &orig_act);
    assert_eq!(state.align_panel.audition_mode, AlignAuditionMode::Original);

    let aligned_act = hit_test_console_pointer(w, h, center(layout.align_audition_btns[1]))
        .expect("audition aligned hit");
    apply_console_action(&mut state, &aligned_act);
    assert_eq!(state.align_panel.audition_mode, AlignAuditionMode::Aligned);
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden_terms = [
        "VOCALBLOB",
        "VOCALHARM",
        "M12",
        "W5",
        "W4",
        "Retune",
        "Formant",
        "Tightness",
        "Guide Track",
        "Audition",
        "Vibrato",
        "Sibilance",
        "Draw2d",
        "ConsoleScalePreset",
        "AlignAuditionMode",
        "MultitrackAlign",
        "TODO",
        "FIXME",
    ];

    let mut texts: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_owned()).collect();
    texts.extend(COPY_VOICE_ROLES.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_ROOT_NAMES.iter().map(|s| (*s).to_owned()));
    for theme_id in DawThemeId::ALL {
        texts.push(theme_name_zh(theme_id).to_owned());
    }
    for preset in ConsoleScalePreset::ALL {
        texts.push(scale_name_zh(preset).to_owned());
        texts.push(format_key_summary_zh(0, preset));
        texts.push(format_scale_selector_zh(preset));
    }
    for mode in AlignAuditionMode::ALL {
        texts.push(audition_mode_zh(mode).to_owned());
    }
    texts.push(format_root_selector_zh(3));
    texts.push(format_percent_zh(85));
    texts.push(format_retune_ms_zh(25));
    texts.push(format_interval_zh(4));
    texts.push(format_formant_zh(-120));
    texts.push(format_pan_zh(-0.35));
    texts.push(format_gain_db_zh(-3.5));
    texts.push(format_guide_track_zh(0));
    texts.push(format_follow_track_zh(1, 6));
    texts.push(format_mean_before_zh(28.4));
    texts.push(format_mean_after_zh(2.6));
    texts.push(format_tighten_ratio_zh(28.4, 2.6));

    let state = VocalHarmonyConsoleState::full_load_showcase(DawThemeId::Dark);
    for cmd in render_vocal_harmony_console(&state, 1280.0, 800.0) {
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
    let capture_dir = std::env::var_os("VOCAL_HARMONY_CONSOLE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create vocal harmony console capture dir");
    }

    let cases = [
        ("vocal_harmony_console_dark_1280x800", DawThemeId::Dark),
        ("vocal_harmony_console_light_1280x800", DawThemeId::Light),
        (
            "vocal_harmony_console_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
        ),
        (
            "vocal_harmony_console_high_contrast_1280x800",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 800_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = VocalHarmonyConsoleState::full_load_showcase(theme_id);
        let app = VocalHarmonyConsoleHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render vocal harmony console frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCAL_CONSOLE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCAL_CONSOLE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save vocal harmony console png");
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
