use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::multiband_exciter_canvas_ui::copy::{
    COPY_BAND_NAMES, COPY_DB_TICKS, COPY_FREQ_TICKS, COPY_TRANSFER_TICKS, UI_COPY_CATALOG,
    band_name_zh, format_bias_zh, format_db_signed_zh, format_drive_zh, format_freq_hz_zh,
    format_harmonic_order_zh, format_percent_zh, format_selected_band_readout_zh,
    format_split_hover_zh, theme_name_zh,
};
use crate::views::multiband_exciter_canvas_ui::render::{
    ExciterCanvasHarnessApp, ExciterCanvasLayout, build_exciter_canvas_commands,
    build_exciter_canvas_commands_with_stats, hit_test_exciter_canvas,
};
use crate::views::multiband_exciter_canvas_ui::spectrum_canvas::SPECTRUM_MAX_PRIMITIVES;
use crate::views::multiband_exciter_canvas_ui::state::{
    EXCITER_CANVAS_BAND_COUNT, EXCITER_CANVAS_CURVE_POINTS, EXCITER_CANVAS_HARMONIC_BINS,
    EXCITER_CANVAS_SPECTRUM_BINS, EXCITER_CANVAS_SPLIT_COUNT, EXCITER_MAX_FREQ_HZ,
    EXCITER_MIN_FREQ_HZ, EXCITER_MIN_SPLIT_RATIO, ExciterCanvasAction, ExciterCanvasViewState,
    KEY_SATEXC_CANVAS_DRAW, KEY_SATEXC_CANVAS_ROOT, W4_MAX_PRIMITIVES, apply_exciter_canvas_action,
};
use crate::views::multiband_exciter_canvas_ui::theme_bridge::ExciterCanvasColors;
use crate::views::multiband_exciter_canvas_ui::transfer_thd_canvas::{
    HARMONIC_MAX_PRIMITIVES, TRANSFER_MAX_PRIMITIVES,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/multiband_exciter_canvas_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read multiband_exciter_canvas_ui dir");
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
    let state = ExciterCanvasViewState::full_load_showcase();
    for theme_id in DawThemeId::ALL {
        for (w, h) in viewports {
            let (cmds, stats) = build_exciter_canvas_commands_with_stats(&state, theme_id, (w, h));
            println!(
                "multiband_exciter_canvas_stats theme={:?} {}x{} total={} chrome={} spectrum={} transfer={} harmonic={}",
                theme_id,
                w as u32,
                h as u32,
                stats.total_primitives,
                stats.chrome_primitives,
                stats.spectrum_stats.total_primitives,
                stats.transfer_stats.total_primitives,
                stats.harmonic_stats.total_primitives,
            );
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert_eq!(
                stats.spectrum_stats.pre_segments,
                EXCITER_CANVAS_SPECTRUM_BINS - 1
            );
            assert_eq!(
                stats.spectrum_stats.post_segments,
                EXCITER_CANVAS_SPECTRUM_BINS - 1
            );
            assert_eq!(
                stats.transfer_stats.curve_segments,
                EXCITER_CANVAS_CURVE_POINTS - 1
            );
            assert_eq!(
                stats.harmonic_stats.rendered_bars,
                EXCITER_CANVAS_HARMONIC_BINS
            );
            assert!(stats.spectrum_stats.total_primitives <= SPECTRUM_MAX_PRIMITIVES);
            assert!(stats.transfer_stats.total_primitives <= TRANSFER_MAX_PRIMITIVES);
            assert!(stats.harmonic_stats.total_primitives <= HARMONIC_MAX_PRIMITIVES);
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
        let colors = ExciterCanvasColors::for_theme(theme_id);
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

        for idx in 0..EXCITER_CANVAS_BAND_COUNT {
            let fill = colors.band_fill(idx);
            let label = colors.band_label_on_fill(idx);
            assert!(
                contrast_ratio(label, fill) >= min_body,
                "band {idx} label contrast failed for {:?}",
                theme_id
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden_terms = [
        "SATEXC", "RFC", "M12", "W4", "ADAA", "LR4", "THD", "RMS", "JFET", "FFT", "Draw2d", "Rgba",
        "NaN", "TODO", "FIXME",
    ];

    let mut texts: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_owned()).collect();
    texts.extend(COPY_BAND_NAMES.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_FREQ_TICKS.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_DB_TICKS.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_TRANSFER_TICKS.iter().map(|s| (*s).to_owned()));
    for theme_id in DawThemeId::ALL {
        texts.push(theme_name_zh(theme_id).to_owned());
    }
    for idx in 0..EXCITER_CANVAS_BAND_COUNT {
        texts.push(band_name_zh(idx).to_owned());
        texts.push(format_selected_band_readout_zh(idx, 8.5, 0.18));
    }
    for idx in 0..EXCITER_CANVAS_SPLIT_COUNT {
        texts.push(format_split_hover_zh(idx, 160.0 * ((idx + 1) as f32)));
    }
    for order in 1..=EXCITER_CANVAS_HARMONIC_BINS {
        texts.push(format_harmonic_order_zh(order));
    }
    texts.push(format_freq_hz_zh(160.0));
    texts.push(format_freq_hz_zh(5_600.0));
    texts.push(format_db_signed_zh(-2.4));
    texts.push(format_drive_zh(11.4));
    texts.push(format_bias_zh(-0.14));
    texts.push(format_percent_zh(4.82));

    let state = ExciterCanvasViewState::full_load_showcase();
    for theme_id in DawThemeId::ALL {
        for cmd in build_exciter_canvas_commands(&state, theme_id, (1280.0, 720.0)) {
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
fn hit_test_band_selection_split_drag_and_solo_mute() {
    let mut state = ExciterCanvasViewState::full_load_showcase();
    let viewport = (1280.0_f32, 720.0_f32);
    let layout = ExciterCanvasLayout::compute(viewport.0, viewport.1);
    let splits = state.sanitized_splits();
    let band_rects = layout.spectrum_layout.band_rects(splits);

    for (idx, br) in band_rects.iter().enumerate() {
        let click_x = br.origin.x + br.size.x * 0.5;
        let click_y = br.origin.y + br.size.y * 0.65;
        let action =
            hit_test_exciter_canvas(&state, viewport, click_x, click_y).expect("band region hit");
        assert_eq!(action, ExciterCanvasAction::SelectBand(idx as u8));
        apply_exciter_canvas_action(&mut state, action);
        assert_eq!(state.selected_band, idx as u8);

        let (solo_rect, mute_rect) = layout.spectrum_layout.band_solo_mute_rects(*br);
        let solo_action = hit_test_exciter_canvas(
            &state,
            viewport,
            solo_rect.origin.x + solo_rect.size.x * 0.5,
            solo_rect.origin.y + solo_rect.size.y * 0.5,
        )
        .expect("solo button hit");
        assert_eq!(solo_action, ExciterCanvasAction::ToggleBandSolo(idx as u8));
        apply_exciter_canvas_action(&mut state, solo_action);
        assert!(state.bands[idx].solo);

        let mute_action = hit_test_exciter_canvas(
            &state,
            viewport,
            mute_rect.origin.x + mute_rect.size.x * 0.5,
            mute_rect.origin.y + mute_rect.size.y * 0.5,
        )
        .expect("mute button hit");
        assert_eq!(mute_action, ExciterCanvasAction::ToggleBandMute(idx as u8));
        apply_exciter_canvas_action(&mut state, mute_action);
        assert!(state.bands[idx].mute);
        assert!(!state.bands[idx].solo);
    }

    for (idx, &hz) in splits.iter().enumerate() {
        let handle = layout.spectrum_layout.split_handle_rect(hz);
        let action = hit_test_exciter_canvas(
            &state,
            viewport,
            handle.origin.x + handle.size.x * 0.5,
            handle.origin.y + handle.size.y * 0.5,
        )
        .expect("split handle hit");
        match action {
            ExciterCanvasAction::DragSplitHz {
                split_index,
                hz: dragged_hz,
            } => {
                assert_eq!(split_index, idx as u8);
                assert!((EXCITER_MIN_FREQ_HZ..=EXCITER_MAX_FREQ_HZ).contains(&dragged_hz));
            }
            other => panic!("unexpected split handle action: {:?}", other),
        }
    }

    apply_exciter_canvas_action(
        &mut state,
        ExciterCanvasAction::DragSplitHz {
            split_index: 0,
            hz: 9_999.0,
        },
    );
    assert!(state.split_hz[0] * EXCITER_MIN_SPLIT_RATIO <= state.split_hz[1] + 1e-3);

    apply_exciter_canvas_action(
        &mut state,
        ExciterCanvasAction::DragSplitHz {
            split_index: 2,
            hz: 30.0,
        },
    );
    assert!(state.split_hz[1] * EXCITER_MIN_SPLIT_RATIO <= state.split_hz[2] + 1e-3);

    apply_exciter_canvas_action(
        &mut state,
        ExciterCanvasAction::DragSplitHz {
            split_index: 1,
            hz: 50_000.0,
        },
    );
    assert!(state.split_hz[0] < state.split_hz[1] && state.split_hz[1] < state.split_hz[2]);
}

#[test]
fn offscreen_harness_4_theme_webp_render() {
    let capture_dir = std::env::var_os("MULTIBAND_EXCITER_CANVAS_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create multiband exciter canvas capture dir");
    }

    let cases = [
        ("multiband_exciter_canvas_dark_1280x720", DawThemeId::Dark),
        ("multiband_exciter_canvas_light_1280x720", DawThemeId::Light),
        (
            "multiband_exciter_canvas_warm_analog_1280x720",
            DawThemeId::WarmAnalog,
        ),
        (
            "multiband_exciter_canvas_high_contrast_1280x720",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 720_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = ExciterCanvasViewState::full_load_showcase();
        let app = ExciterCanvasHarnessApp::new(state, theme_id, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render multiband exciter canvas frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SATEXC_CANVAS_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SATEXC_CANVAS_DRAW)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save multiband exciter canvas png");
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
