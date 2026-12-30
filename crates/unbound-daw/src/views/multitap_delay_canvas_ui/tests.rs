use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::multitap_delay_canvas_ui::copy::{
    COPY_DB_TICKS, COPY_FILTER_DB_TICKS, COPY_FREQ_TICKS, COPY_LABEL_HIGH_CUT, COPY_LABEL_LOW_CUT,
    COPY_TIMELINE_MS_TICKS, COPY_TIMELINE_SYNC_TICKS, UI_COPY_CATALOG, format_active_taps_zh,
    format_correlation_zh, format_diffusion_pct_zh, format_ducking_db_zh, format_freq_hz_zh,
    format_resonance_q_zh, format_tap_delay_zh, format_tap_gain_zh, format_tap_pan_zh,
    format_tap_title_zh, rhythm_preset_label_zh, theme_name_zh, time_mode_label_zh,
};
use crate::views::multitap_delay_canvas_ui::render::{
    MultiTapDelayCanvasHarnessApp, MultiTapDelayCanvasLayout, hit_test_multitap_delay_canvas,
    render_multitap_delay_canvas, render_multitap_delay_canvas_with_stats,
};
use crate::views::multitap_delay_canvas_ui::state::{
    CanvasRhythmPreset, CanvasTimeDisplayMode, DelayCanvasIntent, KEY_MODFX_CANVAS_DRAW,
    KEY_MODFX_CANVAS_ROOT, MODFX_CANVAS_FREQ_BINS, MODFX_CANVAS_LISSAJOUS_POINTS,
    MODFX_CANVAS_MAX_PRIMITIVES, MODFX_CANVAS_TAP_COUNT, MODFX_MAX_FREQ_HZ, MODFX_MAX_GAIN_DB,
    MODFX_MAX_RESONANCE_Q, MODFX_MIN_FREQ_HZ, MODFX_MIN_GAIN_DB, MODFX_MIN_RESONANCE_Q,
    MultiTapDelayCanvasState, apply_multitap_delay_canvas_intent,
};
use crate::views::multitap_delay_canvas_ui::theme_bridge::DelayCanvasColors;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/multitap_delay_canvas_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read multitap_delay_canvas_ui dir");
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
        let state = MultiTapDelayCanvasState::full_load_showcase(theme_id);
        for (w, h) in viewports {
            let (cmds, stats) = render_multitap_delay_canvas_with_stats(&state, w, h);
            println!(
                "multitap_delay_canvas_stats theme={:?} {}x{} total={} chrome={} timeline={} filter={} phase={}",
                theme_id,
                w as u32,
                h as u32,
                stats.total_primitives,
                stats.chrome_primitives,
                stats.timeline_stats.total_primitives,
                stats.filter_stats.total_primitives,
                stats.phase_stats.total_primitives,
            );
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert_eq!(stats.timeline_stats.rendered_taps, MODFX_CANVAS_TAP_COUNT);
            assert_eq!(
                stats.timeline_stats.envelope_segments,
                MODFX_CANVAS_TAP_COUNT - 1
            );
            assert_eq!(
                stats.filter_stats.curve_segments,
                MODFX_CANVAS_FREQ_BINS - 1
            );
            assert_eq!(
                stats.phase_stats.trace_segments,
                MODFX_CANVAS_LISSAJOUS_POINTS - 1
            );
            assert!(stats.chrome_primitives <= 90);
            assert!(stats.timeline_stats.total_primitives <= 680);
            assert!(stats.filter_stats.total_primitives <= 290);
            assert!(stats.phase_stats.total_primitives <= 220);
            assert!(
                stats.total_primitives <= MODFX_CANVAS_MAX_PRIMITIVES,
                "theme {:?} {}x{} primitives {} > {}",
                theme_id,
                w,
                h,
                stats.total_primitives,
                MODFX_CANVAS_MAX_PRIMITIVES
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
        let colors = DelayCanvasColors::for_theme(theme_id);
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
            "secondary on plot bg failed for {:?}",
            theme_id
        );

        let on_accent = colors.best_readable_text_on(colors.accent_primary);
        assert!(
            contrast_ratio(on_accent, colors.accent_primary) >= min_body,
            "rhythm/mode pill text on accent failed for {:?}",
            theme_id
        );

        let on_warning = colors.best_readable_text_on(colors.status_warning);
        assert!(
            contrast_ratio(on_warning, colors.status_warning) >= min_body,
            "polarity badge text on warning failed for {:?}",
            theme_id
        );

        for idx in 0..MODFX_CANVAS_TAP_COUNT {
            let fill = colors.tap_fill(idx);
            let label = colors.tap_label_on_fill(idx);
            assert!(
                contrast_ratio(label, fill) >= min_body,
                "tap {idx} badge contrast failed for {:?}",
                theme_id
            );
        }
    }
}

#[test]
fn interactive_hit_testing_taps_filter_and_rhythm() {
    let mut state = MultiTapDelayCanvasState::full_load_showcase(DawThemeId::Dark);
    let w = 1280.0_f32;
    let h = 800.0_f32;
    let layout = MultiTapDelayCanvasLayout::compute(w, h);

    for (idx, mode) in CanvasTimeDisplayMode::ALL.iter().enumerate() {
        let r = layout.time_mode_rects[idx];
        let intent = hit_test_multitap_delay_canvas(
            &state,
            w,
            h,
            r.origin.x + r.size.x * 0.5,
            r.origin.y + r.size.y * 0.5,
        )
        .expect("time mode hit");
        assert_eq!(intent, DelayCanvasIntent::SetTimeDisplayMode(*mode));
        apply_multitap_delay_canvas_intent(&mut state, intent);
        assert_eq!(state.time_mode, *mode);
    }

    for (idx, preset) in CanvasRhythmPreset::ALL.iter().enumerate() {
        let r = layout.rhythm_preset_rects[idx];
        let intent = hit_test_multitap_delay_canvas(
            &state,
            w,
            h,
            r.origin.x + r.size.x * 0.5,
            r.origin.y + r.size.y * 0.5,
        )
        .expect("rhythm preset hit");
        assert_eq!(intent, DelayCanvasIntent::ApplyRhythmPreset(*preset));
        apply_multitap_delay_canvas_intent(&mut state, intent);
        assert_eq!(state.active_rhythm, *preset);
    }

    for idx in 0..MODFX_CANVAS_TAP_COUNT {
        let tap = state.taps[idx];
        let c = layout
            .timeline_layout
            .tap_handle_center(tap.delay_norm, tap.gain_db);
        let move_intent =
            hit_test_multitap_delay_canvas(&state, w, h, c.x, c.y).expect("tap handle hit");
        match move_intent {
            DelayCanvasIntent::MoveTap {
                tap_index,
                delay_norm,
                gain_db,
            } => {
                assert_eq!(tap_index, idx as u8);
                assert!((0.0..=1.0).contains(&delay_norm));
                assert!((MODFX_MIN_GAIN_DB..=MODFX_MAX_GAIN_DB).contains(&gain_db));
            }
            other => panic!("unexpected tap handle intent: {:?}", other),
        }

        let en_r = layout.timeline_layout.enable_rects[idx];
        let before_en = state.taps[idx].enabled;
        let en_intent = hit_test_multitap_delay_canvas(
            &state,
            w,
            h,
            en_r.origin.x + en_r.size.x * 0.5,
            en_r.origin.y + en_r.size.y * 0.5,
        )
        .expect("tap enable hit");
        assert_eq!(en_intent, DelayCanvasIntent::ToggleTapEnabled(idx as u8));
        apply_multitap_delay_canvas_intent(&mut state, en_intent);
        assert_eq!(state.taps[idx].enabled, !before_en);

        let pol_r = layout.timeline_layout.polarity_rects[idx];
        let before_pol = state.taps[idx].invert_polarity;
        let pol_intent = hit_test_multitap_delay_canvas(
            &state,
            w,
            h,
            pol_r.origin.x + pol_r.size.x * 0.5,
            pol_r.origin.y + pol_r.size.y * 0.5,
        )
        .expect("tap polarity hit");
        assert_eq!(pol_intent, DelayCanvasIntent::ToggleTapPolarity(idx as u8));
        apply_multitap_delay_canvas_intent(&mut state, pol_intent);
        assert_eq!(state.taps[idx].invert_polarity, !before_pol);

        let pan_r = layout.timeline_layout.pan_rects[idx];
        let pan_intent = hit_test_multitap_delay_canvas(
            &state,
            w,
            h,
            pan_r.origin.x + pan_r.size.x * 0.8,
            pan_r.origin.y + pan_r.size.y * 0.5,
        )
        .expect("tap pan hit");
        match pan_intent {
            DelayCanvasIntent::SetTapPan { tap_index, pan } => {
                assert_eq!(tap_index, idx as u8);
                assert!((-1.0..=1.0).contains(&pan));
            }
            other => panic!("unexpected pan intent: {:?}", other),
        }
    }

    let low_c = layout
        .filter_layout
        .low_cut_handle_center(state.feedback_low_cut_hz);
    match hit_test_multitap_delay_canvas(&state, w, h, low_c.x, low_c.y).expect("low cut hit") {
        DelayCanvasIntent::SetFeedbackLowCutHz(hz) => {
            assert!((MODFX_MIN_FREQ_HZ..=MODFX_MAX_FREQ_HZ).contains(&hz));
        }
        other => panic!("unexpected low cut intent: {:?}", other),
    }

    let high_c = layout
        .filter_layout
        .high_cut_handle_center(state.feedback_high_cut_hz);
    match hit_test_multitap_delay_canvas(&state, w, h, high_c.x, high_c.y).expect("high cut hit") {
        DelayCanvasIntent::SetFeedbackHighCutHz(hz) => {
            assert!((MODFX_MIN_FREQ_HZ..=MODFX_MAX_FREQ_HZ).contains(&hz));
        }
        other => panic!("unexpected high cut intent: {:?}", other),
    }

    let res_c = layout.filter_layout.resonance_handle_center(
        state.feedback_low_cut_hz,
        state.feedback_high_cut_hz,
        state.feedback_resonance_q,
    );
    match hit_test_multitap_delay_canvas(&state, w, h, res_c.x, res_c.y).expect("resonance hit") {
        DelayCanvasIntent::SetFeedbackResonanceQ(q) => {
            assert!((MODFX_MIN_RESONANCE_Q..=MODFX_MAX_RESONANCE_Q).contains(&q));
        }
        other => panic!("unexpected resonance intent: {:?}", other),
    }

    apply_multitap_delay_canvas_intent(
        &mut state,
        DelayCanvasIntent::MoveTap {
            tap_index: 99,
            delay_norm: 5.0,
            gain_db: 12.0,
        },
    );
    assert!((state.taps[15].delay_norm - 1.0).abs() < 1e-5);
    assert!((state.taps[15].gain_db - MODFX_MAX_GAIN_DB).abs() < 1e-5);

    apply_multitap_delay_canvas_intent(
        &mut state,
        DelayCanvasIntent::SetTapPan {
            tap_index: 99,
            pan: -9.0,
        },
    );
    assert!((state.taps[15].pan - (-1.0)).abs() < 1e-5);

    apply_multitap_delay_canvas_intent(&mut state, DelayCanvasIntent::SetFeedbackResonanceQ(99.0));
    assert!((state.feedback_resonance_q - MODFX_MAX_RESONANCE_Q).abs() < 1e-5);
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden_terms = [
        "MODFX",
        "M12",
        "W4",
        "W5",
        "Draw2d",
        "Lissajous",
        "Feedback",
        "Diffusion",
        "Ducking",
        "Tap",
        "DelayCanvasIntent",
        "CanvasRhythmPreset",
        "CanvasTimeDisplayMode",
        "TODO",
        "FIXME",
    ];

    let mut texts: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_owned()).collect();
    texts.extend(COPY_FREQ_TICKS.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_TIMELINE_SYNC_TICKS.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_TIMELINE_MS_TICKS.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_DB_TICKS.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_FILTER_DB_TICKS.iter().map(|s| (*s).to_owned()));
    for theme_id in DawThemeId::ALL {
        texts.push(theme_name_zh(theme_id).to_owned());
    }
    for mode in CanvasTimeDisplayMode::ALL {
        texts.push(time_mode_label_zh(mode).to_owned());
        texts.push(format_tap_delay_zh(mode, 0.25, 500.0));
    }
    for preset in CanvasRhythmPreset::ALL {
        texts.push(rhythm_preset_label_zh(preset).to_owned());
    }
    texts.push(format_active_taps_zh(16, 16));
    texts.push(format_tap_title_zh(3, true));
    texts.push(format_tap_gain_zh(-4.5));
    texts.push(format_tap_pan_zh(-0.42));
    texts.push(format_tap_pan_zh(0.0));
    texts.push(format_tap_pan_zh(0.55));
    texts.push(format_freq_hz_zh(COPY_LABEL_LOW_CUT, 120.0));
    texts.push(format_freq_hz_zh(COPY_LABEL_HIGH_CUT, 6800.0));
    texts.push(format_resonance_q_zh(2.4));
    texts.push(format_diffusion_pct_zh(0.42));
    texts.push(format_correlation_zh(0.76));
    texts.push(format_ducking_db_zh(-4.6));

    let state = MultiTapDelayCanvasState::full_load_showcase(DawThemeId::Dark);
    for cmd in render_multitap_delay_canvas(&state, 1280.0, 800.0) {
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
    let capture_dir = std::env::var_os("MULTITAP_DELAY_CANVAS_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create multitap delay canvas capture dir");
    }

    let cases = [
        ("multitap_delay_canvas_dark_1280x800", DawThemeId::Dark),
        ("multitap_delay_canvas_light_1280x800", DawThemeId::Light),
        (
            "multitap_delay_canvas_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
        ),
        (
            "multitap_delay_canvas_high_contrast_1280x800",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 800_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = MultiTapDelayCanvasState::full_load_showcase(theme_id);
        let app = MultiTapDelayCanvasHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render multitap delay canvas frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MODFX_CANVAS_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MODFX_CANVAS_DRAW)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save multitap delay canvas png");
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
