use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;

use crate::views::loop_editor_autosampler_ui::LoopEditorAutoSamplerHarnessApp;
use crate::views::loop_editor_autosampler_ui::copy::{UI_COPY_CATALOG, format_macro_value_zh};
use crate::views::loop_editor_autosampler_ui::loop_seam_view::decimate_overview_peaks;
use crate::views::loop_editor_autosampler_ui::render::{
    build_loop_editor_autosampler_draw_commands, compute_canvas_layout,
    hit_test_loop_editor_autosampler,
};
use crate::views::loop_editor_autosampler_ui::state::{
    AutoSamplerWizardPhase, INSTRUMENT_BUILDER_COMBINED_MAX_PRIMITIVES, KEY_AUTOSAMP_CANVAS,
    KEY_AUTOSAMP_FOOTER, KEY_AUTOSAMP_HEADER, KEY_AUTOSAMP_ROOT,
    KEYZONE_MAPPER_MAX_PRIMITIVES_BUDGET, LOOP_EDITOR_AUTOSAMPLER_MAX_PRIMITIVES,
    LoopEditorAutoSamplerAction, LoopEditorAutoSamplerUiState, MIN_LOOP_SPAN_NORM,
    OVERVIEW_MAX_BINS,
};
use crate::views::loop_editor_autosampler_ui::theme_bridge::audit_loop_editor_theme_contrast;
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn loop_editor_state_actions_and_invariants() {
    let mut state = LoopEditorAutoSamplerUiState::new_full_load_sample(DawThemeId::Dark);
    assert!(state.loop_editor.seam_correlation > 0.98);
    assert!(state.loop_editor.seam_discontinuity() >= 0.0);

    assert!(
        state.apply_action(LoopEditorAutoSamplerAction::SetLoopBoundsNorm {
            start_norm: 0.90,
            end_norm: 0.91,
        })
    );
    let (s, e) = state.loop_editor.sanitized_loop_bounds();
    assert!(e - s >= MIN_LOOP_SPAN_NORM - 1e-4);

    assert!(state.apply_action(LoopEditorAutoSamplerAction::SetCrossfadeMs(80.0)));
    assert!((state.loop_editor.crossfade_ms - 80.0).abs() < 1e-4);
    assert!(!state.apply_action(LoopEditorAutoSamplerAction::SetCrossfadeMs(80.0)));

    assert!(state.apply_action(LoopEditorAutoSamplerAction::TriggerAutoBestLoop));
    assert!(state.loop_editor.seam_correlation >= 0.99);

    assert!(state.apply_action(LoopEditorAutoSamplerAction::TriggerYinAutoTune));
    assert_eq!(state.loop_editor.fine_tune_cents, 0);

    assert!(state.apply_action(LoopEditorAutoSamplerAction::CancelAutoSamplerCapture));
    assert_eq!(state.wizard.phase, AutoSamplerWizardPhase::Cancelled);

    assert!(state.apply_action(LoopEditorAutoSamplerAction::StartAutoSamplerCapture));
    assert_eq!(state.wizard.phase, AutoSamplerWizardPhase::Capturing);

    assert!(state.apply_action(LoopEditorAutoSamplerAction::TriggerExportSfz2));
    assert_eq!(state.wizard.phase, AutoSamplerWizardPhase::Completed);
    assert_eq!(state.wizard.completed_jobs, state.wizard.total_jobs);
    assert!((state.wizard.progress_norm() - 1.0).abs() < 1e-5);

    assert!(state.apply_action(LoopEditorAutoSamplerAction::SelectFilterMode(2)));
    assert_eq!(state.synth_macro.filter_mode_index, 2);
    assert!(!state.apply_action(LoopEditorAutoSamplerAction::SelectFilterMode(2)));

    let prev_legato = state.synth_macro.legato_enabled;
    assert!(state.apply_action(LoopEditorAutoSamplerAction::ToggleLegatoGlide));
    assert_eq!(state.synth_macro.legato_enabled, !prev_legato);

    for idx in 0..8u8 {
        assert!(
            state.apply_action(LoopEditorAutoSamplerAction::SetMacroParam {
                param_index: idx,
                value_norm: 0.55,
            })
        );
        assert!((state.synth_macro.macro_value(idx) - 0.55).abs() < 1e-4);
        assert!(!format_macro_value_zh(idx, 0.55).is_empty());
    }
    assert_eq!(state.macro_summary_map().len(), 8);
}

#[test]
fn loop_editor_hit_test_and_peak_decimation() {
    let state = LoopEditorAutoSamplerUiState::new_full_load_sample(DawThemeId::Dark);
    let layout = compute_canvas_layout(1280.0, 720.0);

    let start_center = (
        layout.wizard_start_btn.origin.x + layout.wizard_start_btn.size.x * 0.5,
        layout.wizard_start_btn.origin.y + layout.wizard_start_btn.size.y * 0.5,
    );
    assert_eq!(
        hit_test_loop_editor_autosampler(&state, 1280.0, 720.0, start_center.0, start_center.1),
        Some(LoopEditorAutoSamplerAction::StartAutoSamplerCapture)
    );

    let export_center = (
        layout.wizard_export_btn.origin.x + layout.wizard_export_btn.size.x * 0.5,
        layout.wizard_export_btn.origin.y + layout.wizard_export_btn.size.y * 0.5,
    );
    assert_eq!(
        hit_test_loop_editor_autosampler(&state, 1280.0, 720.0, export_center.0, export_center.1),
        Some(LoopEditorAutoSamplerAction::TriggerExportSfz2)
    );

    let filter3 = layout.filter_mode_rects[3];
    assert_eq!(
        hit_test_loop_editor_autosampler(
            &state,
            1280.0,
            720.0,
            filter3.origin.x + filter3.size.x * 0.5,
            filter3.origin.y + filter3.size.y * 0.5,
        ),
        Some(LoopEditorAutoSamplerAction::SelectFilterMode(3))
    );

    let slider5 = layout.macro_slider_rects[5];
    let slider_hit = hit_test_loop_editor_autosampler(
        &state,
        1280.0,
        720.0,
        slider5.origin.x + slider5.size.x * 0.75,
        slider5.origin.y + slider5.size.y * 0.5,
    );
    assert!(matches!(
        slider_hit,
        Some(LoopEditorAutoSamplerAction::SetMacroParam { param_index: 5, .. })
    ));

    let raw_peaks = vec![0.4_f32; 256];
    let decimated = decimate_overview_peaks(&raw_peaks, OVERVIEW_MAX_BINS);
    assert_eq!(decimated.len(), OVERVIEW_MAX_BINS);
}

#[test]
fn all_four_daw_themes_pass_wcag_contrast_audit() {
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let audit = audit_loop_editor_theme_contrast(theme_id);
        assert!(
            audit.all_passed,
            "theme {:?} failed WCAG contrast audit: {:?}",
            theme_id, audit
        );
    }
}

#[test]
fn full_load_primitive_budget_strictly_within_1050_and_combined_2400() {
    const {
        assert!(LOOP_EDITOR_AUTOSAMPLER_MAX_PRIMITIVES <= 1050);
        assert!(
            KEYZONE_MAPPER_MAX_PRIMITIVES_BUDGET + LOOP_EDITOR_AUTOSAMPLER_MAX_PRIMITIVES <= 2350
        );
        assert!(
            KEYZONE_MAPPER_MAX_PRIMITIVES_BUDGET + LOOP_EDITOR_AUTOSAMPLER_MAX_PRIMITIVES
                <= INSTRUMENT_BUILDER_COMBINED_MAX_PRIMITIVES
        );
    }

    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = LoopEditorAutoSamplerUiState::new_full_load_sample(theme_id);
        let (cmds, stats) = build_loop_editor_autosampler_draw_commands(&state, 1280.0, 720.0);
        if theme_id == DawThemeId::Dark {
            eprintln!(
                "AUTOSAMP-W5 primitives: total={}, seam={}, wizard={}, macro={}",
                stats.total_primitives,
                stats.seam_editor_primitives,
                stats.wizard_primitives,
                stats.macro_panel_primitives
            );
        }
        assert_eq!(cmds.len(), stats.total_primitives);
        assert!(
            stats.total_primitives <= LOOP_EDITOR_AUTOSAMPLER_MAX_PRIMITIVES,
            "total primitives {} exceeded cap {}",
            stats.total_primitives,
            LOOP_EDITOR_AUTOSAMPLER_MAX_PRIMITIVES
        );
        assert!(
            KEYZONE_MAPPER_MAX_PRIMITIVES_BUDGET + stats.total_primitives <= 2350,
            "combined primitives exceeded 2350"
        );
        assert!(stats.seam_editor_primitives > 0);
        assert!(stats.wizard_primitives > 0);
        assert!(stats.macro_panel_primitives > 0);
        assert_eq!(
            stats.total_primitives,
            1 + stats.seam_editor_primitives
                + stats.wizard_primitives
                + stats.macro_panel_primitives
        );
    }
}

#[test]
fn source_hygiene_zero_hardcoded_rgba_zero_comments_zero_forbidden_constructs() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("loop_editor_autosampler_ui");

    let forbidden_rgba = concat!("Draw2dColor", "::Rgba");
    let forbidden_dark_fn = concat!("is_dark", "_theme");
    let forbidden_if_dark = concat!("if ", "dark");
    let forbidden_hash_map = concat!("Hash", "Map");
    let forbidden_hash_set = concat!("Hash", "Set");
    let forbidden_u_kw = concat!("un", "safe");
    let forbidden_e_kw = concat!("ex", "tern");
    let forbidden_line_comment = concat!("/", "/");
    let forbidden_block_comment = concat!("/", "*");
    let forbidden_unwrap = concat!(".un", "wrap(");
    let forbidden_expect = concat!(".ex", "pect(");
    let forbidden_panic = concat!("pan", "ic!(");
    let forbidden_todo = concat!("to", "do!(");
    let forbidden_unimpl = concat!("unimplem", "ented!(");

    let mut checked = 0usize;
    for entry in fs::read_dir(&dir).expect("read module dir") {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let content = fs::read_to_string(&path).expect("read source file");
        checked += 1;

        assert!(
            !content.contains(forbidden_rgba),
            "hardcoded rgba found in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_dark_fn),
            "forbidden dark branch helper in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_if_dark),
            "forbidden dark branch in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_hash_map),
            "forbidden map in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_hash_set),
            "forbidden set in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_u_kw),
            "forbidden u-keyword in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_e_kw),
            "forbidden e-keyword in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_line_comment),
            "forbidden line comment in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_block_comment),
            "forbidden block comment in {}",
            path.display()
        );

        if file_name != "tests.rs" {
            assert!(
                !content.contains(forbidden_unwrap),
                "unwrap in production file {}",
                path.display()
            );
            assert!(
                !content.contains(forbidden_expect),
                "expect in production file {}",
                path.display()
            );
            assert!(
                !content.contains(forbidden_panic),
                "panic in production file {}",
                path.display()
            );
            assert!(
                !content.contains(forbidden_todo),
                "todo in production file {}",
                path.display()
            );
            assert!(
                !content.contains(forbidden_unimpl),
                "unimplemented in production file {}",
                path.display()
            );
        }
    }
    assert!(checked >= 8);
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("L", "OD"),
        concat!("Dirty", "Rect"),
        concat!("Draw", "2d"),
        concat!("To", "ken"),
        concat!("BTree", "Map"),
        concat!("JS", "ON"),
        concat!("TO", "DO"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("R", "FC"),
        concat!("P", "R"),
        concat!("AUTOSAMP", "-W"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
        concat!("Loop", "Editor"),
        concat!("Auto", "Sampler"),
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Simplified Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}

#[test]
fn loop_editor_autosampler_offscreen_render_dark_and_light_two_viewports() {
    let out_dir = std::env::var_os("UNBOUND_LOOP_AUTOSAMPLER_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let viewports = [("1280x800", 1280u32, 800u32), ("1024x720", 1024u32, 720u32)];

    for (vp_slug, width, height) in viewports {
        let mut rendered_samples = Vec::new();
        for (theme_id, theme_slug) in [(DawThemeId::Dark, "dark"), (DawThemeId::Light, "light")] {
            let state = LoopEditorAutoSamplerUiState::new_full_load_sample(theme_id);
            let app = LoopEditorAutoSamplerHarnessApp::new(state, width as f32, height as f32);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
                continue;
            };
            harness.runtime_mut().set_theme(theme_id.theme_kind());
            let img = harness.render_frame(0.0).expect("render offscreen frame");
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);

            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_AUTOSAMP_ROOT)
                    .is_some()
            );
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_AUTOSAMP_HEADER)
                    .is_some()
            );
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_AUTOSAMP_CANVAS)
                    .is_some()
            );
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_AUTOSAMP_FOOTER)
                    .is_some()
            );
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!(
                    "loop-editor-autosampler-{vp_slug}-{theme_slug}.png"
                ));
                img.save_png(&png_path).expect("save screenshot png");
            }

            let mut sample_pixels = Vec::with_capacity(64);
            for gy in 0..8 {
                for gx in 0..8 {
                    let px = (gx * width / 8).min(width.saturating_sub(1));
                    let py = (gy * height / 8).min(height.saturating_sub(1));
                    sample_pixels.push(img.pixel(px, py));
                }
            }
            rendered_samples.push(sample_pixels);
        }
        if rendered_samples.len() == 2 {
            assert_ne!(
                rendered_samples[0], rendered_samples[1],
                "dark and light renders must differ visually for {vp_slug}"
            );
        }
    }
}
