use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::fm_matrix_harmonic_canvas_ui::copy::{
    COPY_OPERATOR_FULL, COPY_OPERATOR_SHORT, UI_COPY_CATALOG, format_active_voices_zh,
    format_carrier_pct_zh, format_formant_q_zh, format_formant_shift_zh, format_peak_db_zh,
    format_prism_amount_zh, format_selected_op_badge_zh, mod_mode_full_zh, mod_mode_short_zh,
    theme_name_zh,
};
use crate::views::fm_matrix_harmonic_canvas_ui::harmonic_canvas::{
    FORMANT_SHIFT_MAX_SEMITONES, FORMANT_SHIFT_MIN_SEMITONES,
};
use crate::views::fm_matrix_harmonic_canvas_ui::state::{
    CanvasModMode, FM_CANVAS_HARMONIC_COUNT, FM_CANVAS_MAX_PRIMITIVES, FM_CANVAS_OPERATOR_COUNT,
    FM_MATRIX_DEPTH_MAX, FM_MATRIX_DEPTH_MIN, FmCanvasIntent, FmCanvasLayout,
    FmMatrixHarmonicCanvasHarnessApp, FmMatrixHarmonicCanvasState, KEY_FM_CANVAS_DRAW,
    KEY_FM_CANVAS_ROOT, apply_fm_canvas_intent, hit_test_fm_canvas,
    render_fm_matrix_harmonic_canvas, render_fm_matrix_harmonic_canvas_with_stats,
};
use crate::views::fm_matrix_harmonic_canvas_ui::theme_binding::FmCanvasColors;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/fm_matrix_harmonic_canvas_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read fm_matrix_harmonic_canvas_ui dir");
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
fn full_load_primitive_budget_four_themes_dual_res() {
    let viewports = [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)];
    for theme_id in DawThemeId::ALL {
        let state = FmMatrixHarmonicCanvasState::full_load_showcase(theme_id);
        for (w, h) in viewports {
            let (cmds, stats) = render_fm_matrix_harmonic_canvas_with_stats(&state, w, h);
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert_eq!(stats.matrix_stats.rendered_cells, 64);
            assert_eq!(stats.matrix_stats.rendered_carriers, 8);
            assert_eq!(stats.harmonic_stats.harmonic_bars, FM_CANVAS_HARMONIC_COUNT);
            assert_eq!(stats.scope_stats.trace_segments, 63);
            assert!(
                stats.total_primitives <= FM_CANVAS_MAX_PRIMITIVES,
                "theme {:?} {}x{} primitives {} > {}",
                theme_id,
                w,
                h,
                stats.total_primitives,
                FM_CANVAS_MAX_PRIMITIVES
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
        let colors = FmCanvasColors::for_theme(theme_id);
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
            contrast_ratio(colors.text_primary, colors.meter_track_bg) >= min_body,
            "primary on meter track failed for {:?}",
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
            contrast_ratio(colors.text_secondary, colors.meter_track_bg) >= min_ui,
            "secondary on scope track failed for {:?}",
            theme_id
        );

        let on_accent = colors.best_readable_text_on(colors.accent_primary);
        assert!(
            contrast_ratio(on_accent, colors.accent_primary) >= min_body,
            "badge text on accent failed for {:?}",
            theme_id
        );

        for op_accent in colors.operator_accents {
            let fg = colors.best_readable_text_on(op_accent);
            assert!(
                contrast_ratio(fg, op_accent) >= min_ui,
                "operator selected label contrast failed for {:?}",
                theme_id
            );
        }
    }
}

#[test]
fn interactive_hit_testing_matrix_carrier_harmonics_formant() {
    let mut state = FmMatrixHarmonicCanvasState::full_load_showcase(DawThemeId::Dark);
    let w = 1280.0_f32;
    let h = 800.0_f32;
    let layout = FmCanvasLayout::compute(w, h);

    for row in 0..FM_CANVAS_OPERATOR_COUNT {
        let sel_r = layout.matrix_layout.row_select_rects[row];
        let intent = hit_test_fm_canvas(
            &state,
            w,
            h,
            sel_r.origin.x + sel_r.size.x * 0.5,
            sel_r.origin.y + sel_r.size.y * 0.5,
        )
        .expect("row select hit");
        assert_eq!(intent, FmCanvasIntent::SelectOperator(row as u8));
        apply_fm_canvas_intent(&mut state, intent);
        assert_eq!(state.selected_operator, row as u8);

        let mode_r = layout.matrix_layout.row_mode_rects[row];
        let before_mode = state.operator_modes[row];
        let mode_intent = hit_test_fm_canvas(
            &state,
            w,
            h,
            mode_r.origin.x + mode_r.size.x * 0.5,
            mode_r.origin.y + mode_r.size.y * 0.5,
        )
        .expect("row mode hit");
        assert_eq!(mode_intent, FmCanvasIntent::CycleOperatorModMode(row as u8));
        apply_fm_canvas_intent(&mut state, mode_intent);
        assert_eq!(state.operator_modes[row], before_mode.next());

        let carrier_r = layout.matrix_layout.carrier_rects[row];
        let carrier_intent = hit_test_fm_canvas(
            &state,
            w,
            h,
            carrier_r.origin.x + carrier_r.size.x * 0.75,
            carrier_r.origin.y + carrier_r.size.y * 0.5,
        )
        .expect("carrier hit");
        match carrier_intent {
            FmCanvasIntent::SetCarrierMix { op, mix } => {
                assert_eq!(op, row as u8);
                assert!((mix - 0.75).abs() < 0.05);
            }
            other => panic!("unexpected carrier intent: {:?}", other),
        }

        for (col, &cell) in layout.matrix_layout.cell_rects[row]
            .iter()
            .enumerate()
            .take(FM_CANVAS_OPERATOR_COUNT)
        {
            let cell_intent = hit_test_fm_canvas(
                &state,
                w,
                h,
                cell.origin.x + cell.size.x * 0.75,
                cell.origin.y + cell.size.y * 0.5,
            )
            .expect("matrix cell hit");
            match cell_intent {
                FmCanvasIntent::SetMatrixDepth { src, dst, depth } => {
                    assert_eq!(src, row as u8);
                    assert_eq!(dst, col as u8);
                    assert!((FM_MATRIX_DEPTH_MIN..=FM_MATRIX_DEPTH_MAX).contains(&depth));
                }
                other => panic!("unexpected cell intent: {:?}", other),
            }
        }
    }

    let sr = layout.harmonic_layout.spectrum_rect;
    let bin_intent = hit_test_fm_canvas(
        &state,
        w,
        h,
        sr.origin.x + sr.size.x * 0.25,
        sr.origin.y + sr.size.y * 0.80,
    )
    .expect("harmonic bin hit");
    match bin_intent {
        FmCanvasIntent::PaintHarmonicBin { index, amplitude } => {
            assert!((index as usize) < FM_CANVAS_HARMONIC_COUNT);
            assert!((0.0..=1.0).contains(&amplitude));
        }
        other => panic!("unexpected harmonic intent: {:?}", other),
    }

    let handle = layout
        .harmonic_layout
        .formant_handle_center(state.formant_shift_semitones);
    let handle_intent =
        hit_test_fm_canvas(&state, w, h, handle.x, handle.y).expect("formant handle hit");
    match handle_intent {
        FmCanvasIntent::SetFormantShiftSemitones(st) => {
            assert!((FORMANT_SHIFT_MIN_SEMITONES..=FORMANT_SHIFT_MAX_SEMITONES).contains(&st));
        }
        other => panic!("unexpected formant handle intent: {:?}", other),
    }

    let f_slider = layout.harmonic_layout.formant_slider_rect;
    let f_intent = hit_test_fm_canvas(
        &state,
        w,
        h,
        f_slider.origin.x + f_slider.size.x * 0.25,
        f_slider.origin.y + f_slider.size.y * 0.5,
    )
    .expect("formant slider hit");
    match f_intent {
        FmCanvasIntent::SetFormantShiftSemitones(st) => {
            assert!((st - (-12.0)).abs() < 1.0);
        }
        other => panic!("unexpected formant slider intent: {:?}", other),
    }

    let p_slider = layout.harmonic_layout.prism_slider_rect;
    let p_intent = hit_test_fm_canvas(
        &state,
        w,
        h,
        p_slider.origin.x + p_slider.size.x * 0.80,
        p_slider.origin.y + p_slider.size.y * 0.5,
    )
    .expect("prism slider hit");
    match p_intent {
        FmCanvasIntent::SetPrismAmount(p) => {
            assert!((p - 0.6).abs() < 0.05);
        }
        other => panic!("unexpected prism slider intent: {:?}", other),
    }

    apply_fm_canvas_intent(
        &mut state,
        FmCanvasIntent::SetMatrixDepth {
            src: 99,
            dst: 99,
            depth: 99.0,
        },
    );
    assert!((state.mod_depths[7][7] - FM_MATRIX_DEPTH_MAX).abs() < 1e-5);
    apply_fm_canvas_intent(&mut state, FmCanvasIntent::SetFormantShiftSemitones(99.0));
    assert!((state.formant_shift_semitones - FORMANT_SHIFT_MAX_SEMITONES).abs() < 1e-5);
    apply_fm_canvas_intent(&mut state, FmCanvasIntent::SetPrismAmount(-9.0));
    assert!((state.prism_amount - (-1.0)).abs() < 1e-5);
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden_terms = [
        "FMADD",
        "M12",
        "W4",
        "W5",
        "Draw2d",
        "CanvasModMode",
        "FmCanvasIntent",
        "Lissajous",
        "Formant",
        "Prism",
        "Carrier",
        "Operator",
        "Matrix",
        "Harmonic",
        "ThruZero",
        "PhaseMod",
        "RingMod",
        "TODO",
        "FIXME",
    ];

    let mut texts: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_owned()).collect();
    texts.extend(COPY_OPERATOR_SHORT.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_OPERATOR_FULL.iter().map(|s| (*s).to_owned()));
    for theme_id in DawThemeId::ALL {
        texts.push(theme_name_zh(theme_id).to_owned());
    }
    for mode in CanvasModMode::ALL {
        texts.push(mod_mode_short_zh(mode).to_owned());
        texts.push(mod_mode_full_zh(mode).to_owned());
        texts.push(format_selected_op_badge_zh(0, mode));
    }
    texts.push(format_active_voices_zh(14, 32));
    texts.push(format_formant_shift_zh(4.5));
    texts.push(format_prism_amount_zh(0.28));
    texts.push(format_peak_db_zh("左峰值", -3.2));
    texts.push(format_formant_q_zh(3.4));
    texts.push(format_carrier_pct_zh(0.85));

    let state = FmMatrixHarmonicCanvasState::full_load_showcase(DawThemeId::Dark);
    for cmd in render_fm_matrix_harmonic_canvas(&state, 1280.0, 800.0) {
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
    let capture_dir = std::env::var_os("FM_MATRIX_HARMONIC_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create fm matrix harmonic capture dir");
    }

    let cases = [
        ("fm_matrix_harmonic_canvas_dark_1280x800", DawThemeId::Dark),
        (
            "fm_matrix_harmonic_canvas_light_1280x800",
            DawThemeId::Light,
        ),
        (
            "fm_matrix_harmonic_canvas_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
        ),
        (
            "fm_matrix_harmonic_canvas_high_contrast_1280x800",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 800_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = FmMatrixHarmonicCanvasState::full_load_showcase(theme_id);
        let app = FmMatrixHarmonicCanvasHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render fm matrix harmonic canvas frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_FM_CANVAS_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_FM_CANVAS_DRAW)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save fm matrix harmonic canvas png");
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
