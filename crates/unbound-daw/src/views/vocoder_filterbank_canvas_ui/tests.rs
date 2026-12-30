use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocoder_filterbank_canvas_ui::band_matrix_canvas::{
    FORMANT_MAP_MAX_PRIMITIVES, SPECTRUM_MAX_PRIMITIVES,
};
use crate::views::vocoder_filterbank_canvas_ui::copy::{
    COPY_DB_TICKS, COPY_FORMANT_NAMES, COPY_FREQ_TICKS, COPY_MAP_AXIS_TICKS, COPY_TRACT_FREQ_TICKS,
    UI_COPY_CATALOG, format_footer_summary_zh, format_formant_peak_zh, format_formant_shift_zh,
    format_freq_hz_zh, format_gain_db_zh, format_selected_band_readout_zh, format_sibilance_pct_zh,
    theme_name_zh,
};
use crate::views::vocoder_filterbank_canvas_ui::formant_lpc_canvas::TRACT_PANEL_MAX_PRIMITIVES;
use crate::views::vocoder_filterbank_canvas_ui::render::{
    VocoderCanvasHarnessApp, VocoderCanvasLayout, build_vocoder_canvas_commands,
    build_vocoder_canvas_commands_with_stats, hit_test_vocoder_canvas,
};
use crate::views::vocoder_filterbank_canvas_ui::state::{
    KEY_VOCODER_CANVAS_DRAW, KEY_VOCODER_CANVAS_ROOT, VOCODER_CANVAS_LPC_BINS,
    VOCODER_CANVAS_MAX_BANDS, VOCODER_FORMANT_SHIFT_MAX_ST, VOCODER_FORMANT_SHIFT_MIN_ST,
    VOCODER_GAIN_MAX_DB, VOCODER_GAIN_MIN_DB, VocoderCanvasAction, VocoderCanvasViewState,
    W4_MAX_PRIMITIVES, apply_vocoder_canvas_action,
};
use crate::views::vocoder_filterbank_canvas_ui::theme_bridge::VocoderCanvasColors;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/vocoder_filterbank_canvas_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read vocoder_filterbank_canvas_ui dir");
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
                "rect origin out of bounds: {:?}",
                rect
            );
            assert!(
                rect.origin.x + rect.size.x <= width + eps
                    && rect.origin.y + rect.size.y <= height + eps,
                "rect extent out of bounds: {:?} in {}x{}",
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
fn primitive_count_within_1300_all_themes() {
    let viewports = [(1280.0_f32, 720.0_f32), (1024.0_f32, 640.0_f32)];
    let state = VocoderCanvasViewState::full_load_showcase();
    for theme_id in DawThemeId::ALL {
        for (w, h) in viewports {
            let (cmds, stats) = build_vocoder_canvas_commands_with_stats(&state, theme_id, (w, h));
            println!(
                "vocoder_filterbank_canvas_stats theme={:?} {}x{} total={} chrome={} spectrum={} formant_map={} tract={}",
                theme_id,
                w as u32,
                h as u32,
                stats.total_primitives,
                stats.chrome_primitives,
                stats.spectrum_stats.total_primitives,
                stats.formant_map_stats.total_primitives,
                stats.tract_stats.total_primitives,
            );
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert_eq!(
                stats.spectrum_stats.rendered_bands,
                VOCODER_CANVAS_MAX_BANDS
            );
            assert_eq!(
                stats.spectrum_stats.gain_curve_segments,
                VOCODER_CANVAS_MAX_BANDS - 1
            );
            assert_eq!(
                stats.formant_map_stats.curve_segments,
                VOCODER_CANVAS_MAX_BANDS - 1
            );
            assert_eq!(
                stats.tract_stats.envelope_segments,
                VOCODER_CANVAS_LPC_BINS - 1
            );
            assert_eq!(stats.tract_stats.formant_markers, 4);
            assert!(stats.spectrum_stats.total_primitives <= SPECTRUM_MAX_PRIMITIVES);
            assert!(stats.formant_map_stats.total_primitives <= FORMANT_MAP_MAX_PRIMITIVES);
            assert!(stats.tract_stats.total_primitives <= TRACT_PANEL_MAX_PRIMITIVES);
            assert!(
                stats.total_primitives <= W4_MAX_PRIMITIVES,
                "theme {:?} {}x{} primitives {} > {}",
                theme_id,
                w,
                h,
                stats.total_primitives,
                W4_MAX_PRIMITIVES
            );
            for cmd in &cmds {
                assert_command_within_viewport(cmd, w, h);
            }
        }
    }
}

#[test]
fn zero_hardcoded_rgba_all_tokens_from_ssot_and_wcag_contrast() {
    for theme_id in DawThemeId::ALL {
        let colors = VocoderCanvasColors::for_theme(theme_id);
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
            contrast_ratio(colors.text_primary, colors.overlay_bg) >= min_body,
            "primary on overlay failed for {:?}",
            theme_id
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.plot_bg) >= min_body,
            "primary on plot failed for {:?}",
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
            contrast_ratio(colors.text_secondary, colors.plot_bg) >= min_ui,
            "secondary on plot failed for {:?}",
            theme_id
        );

        let on_accent = colors.best_readable_text_on(colors.accent_primary);
        assert!(
            contrast_ratio(on_accent, colors.accent_primary) >= min_body,
            "pill text on accent failed for {:?}",
            theme_id
        );

        let on_warning = colors.best_readable_text_on(colors.status_warning);
        assert!(
            contrast_ratio(on_warning, colors.status_warning) >= min_body,
            "solo text on warning failed for {:?}",
            theme_id
        );

        let on_danger = colors.best_readable_text_on(colors.status_danger);
        assert!(
            contrast_ratio(on_danger, colors.status_danger) >= min_body,
            "mute text on danger failed for {:?}",
            theme_id
        );

        for idx in 0..4 {
            let fill = colors.formant_fill(idx);
            let label = colors.formant_label_on_fill(idx);
            assert!(
                contrast_ratio(label, fill) >= min_body,
                "formant {idx} label contrast failed for {:?}",
                theme_id
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden_terms = [
        "VOCODER", "RFC", "M12", "W4", "LPC", "ERB", "Bark", "SVF", "ZDF", "FFT", "Draw2d", "Rgba",
        "NaN", "TODO", "FIXME",
    ];

    let mut texts: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_owned()).collect();
    texts.extend(COPY_FORMANT_NAMES.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_FREQ_TICKS.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_DB_TICKS.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_TRACT_FREQ_TICKS.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_MAP_AXIS_TICKS.iter().map(|s| (*s).to_owned()));
    for theme_id in DawThemeId::ALL {
        texts.push(theme_name_zh(theme_id).to_owned());
    }
    texts.push(format_freq_hz_zh(520.0));
    texts.push(format_freq_hz_zh(3_820.0));
    texts.push(format_gain_db_zh(3.2));
    texts.push(format_gain_db_zh(-6.4));
    texts.push(format_selected_band_readout_zh(
        12, 1_120.0, 2.4, false, true,
    ));
    texts.push(format_formant_shift_zh(2.4, 1.15));
    for idx in 0..4 {
        texts.push(format_formant_peak_zh(idx, 520.0 + (idx as f32) * 900.0));
    }
    texts.push(format_sibilance_pct_zh(0.68));
    texts.push(format_footer_summary_zh(32, 12, true, 2.4));

    let state = VocoderCanvasViewState::full_load_showcase();
    for theme_id in DawThemeId::ALL {
        for cmd in build_vocoder_canvas_commands(&state, theme_id, (1280.0, 720.0)) {
            if let Draw2dCommand::Text { text, .. } = cmd {
                texts.push(text);
            }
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
fn hit_test_band_selection_gain_drag_formant_and_freeze() {
    let mut state = VocoderCanvasViewState::full_load_showcase();
    let viewport = (1280.0_f32, 720.0_f32);
    let layout = VocoderCanvasLayout::compute(viewport.0, viewport.1);

    let freeze_r = layout.spectrum_layout.freeze_rect;
    let before_freeze = state.freeze_enabled;
    let freeze_action = hit_test_vocoder_canvas(
        &state,
        viewport,
        freeze_r.origin.x + freeze_r.size.x * 0.5,
        freeze_r.origin.y + freeze_r.size.y * 0.5,
    )
    .expect("freeze button hit");
    assert_eq!(freeze_action, VocoderCanvasAction::ToggleFreeze);
    apply_vocoder_canvas_action(&mut state, freeze_action);
    assert_eq!(state.freeze_enabled, !before_freeze);

    let col5 = layout
        .spectrum_layout
        .band_column_rect(5, state.clamped_active_bands());
    let sel_action = hit_test_vocoder_canvas(
        &state,
        viewport,
        col5.origin.x + col5.size.x * 0.5,
        col5.origin.y + col5.size.y - 8.0,
    )
    .expect("band 5 column hit");
    assert_eq!(sel_action, VocoderCanvasAction::SelectBand(5));
    apply_vocoder_canvas_action(&mut state, sel_action);
    assert_eq!(state.selected_band, 5);

    let solo_r = layout.spectrum_layout.solo_rect;
    let solo_action = hit_test_vocoder_canvas(
        &state,
        viewport,
        solo_r.origin.x + solo_r.size.x * 0.5,
        solo_r.origin.y + solo_r.size.y * 0.5,
    )
    .expect("solo button hit");
    assert_eq!(solo_action, VocoderCanvasAction::ToggleBandSolo(5));
    apply_vocoder_canvas_action(&mut state, solo_action);
    assert!(state.bands[5].solo);

    let mute_r = layout.spectrum_layout.mute_rect;
    let mute_action = hit_test_vocoder_canvas(
        &state,
        viewport,
        mute_r.origin.x + mute_r.size.x * 0.5,
        mute_r.origin.y + mute_r.size.y * 0.5,
    )
    .expect("mute button hit");
    assert_eq!(mute_action, VocoderCanvasAction::ToggleBandMute(5));
    apply_vocoder_canvas_action(&mut state, mute_action);
    assert!(state.bands[5].mute);
    assert!(!state.bands[5].solo);

    let handle_10 = layout.spectrum_layout.band_gain_handle_center(
        10,
        state.clamped_active_bands(),
        state.bands[10].gain_db,
    );
    let gain_action =
        hit_test_vocoder_canvas(&state, viewport, handle_10.x, handle_10.y).expect("gain handle");
    match gain_action {
        VocoderCanvasAction::SetBandGainDb {
            band_index,
            gain_db,
        } => {
            assert_eq!(band_index, 10);
            assert!((VOCODER_GAIN_MIN_DB..=VOCODER_GAIN_MAX_DB).contains(&gain_db));
            apply_vocoder_canvas_action(&mut state, gain_action);
            assert_eq!(state.selected_band, 10);
        }
        other => panic!("unexpected gain action: {:?}", other),
    }

    let map_handle = layout.formant_map_layout.center_handle_pos(&state);
    let map_action = hit_test_vocoder_canvas(&state, viewport, map_handle.x, map_handle.y - 12.0)
        .expect("formant map hit");
    match map_action {
        VocoderCanvasAction::DragFormantShift(st) => {
            assert!((VOCODER_FORMANT_SHIFT_MIN_ST..=VOCODER_FORMANT_SHIFT_MAX_ST).contains(&st));
            apply_vocoder_canvas_action(&mut state, map_action);
            assert!((state.formant_shift_semitones - st).abs() < 1e-4);
        }
        other => panic!("unexpected formant shift action: {:?}", other),
    }

    apply_vocoder_canvas_action(
        &mut state,
        VocoderCanvasAction::SetBandGainDb {
            band_index: 99,
            gain_db: 99.0,
        },
    );
    assert!((state.bands[31].gain_db - VOCODER_GAIN_MAX_DB).abs() < 1e-5);

    apply_vocoder_canvas_action(&mut state, VocoderCanvasAction::DragFormantShift(-99.0));
    assert!((state.formant_shift_semitones - VOCODER_FORMANT_SHIFT_MIN_ST).abs() < 1e-5);
}

#[test]
fn offscreen_harness_4_theme_webp_render() {
    let capture_dir = std::env::var_os("VOCODER_CANVAS_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create vocoder canvas capture dir");
    }

    let cases = [
        ("vocoder_filterbank_canvas_dark_1280x720", DawThemeId::Dark),
        (
            "vocoder_filterbank_canvas_light_1280x720",
            DawThemeId::Light,
        ),
        (
            "vocoder_filterbank_canvas_warm_analog_1280x720",
            DawThemeId::WarmAnalog,
        ),
        (
            "vocoder_filterbank_canvas_high_contrast_1280x720",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 720_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = VocoderCanvasViewState::full_load_showcase();
        let app = VocoderCanvasHarnessApp::new(state, theme_id, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render vocoder filterbank canvas frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCODER_CANVAS_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCODER_CANVAS_DRAW)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save vocoder filterbank canvas png");
        }
        rendered.push(img);
    }

    if rendered.len() >= 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[2], full_rect, 4) > 0.05);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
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
    let hardcoded_rgba_fn = concat!("Draw2d", "Color::", "rgba");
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
            !content.contains(hardcoded_rgba_fn),
            "hardcoded color {hardcoded_rgba_fn} in {file_name}"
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
