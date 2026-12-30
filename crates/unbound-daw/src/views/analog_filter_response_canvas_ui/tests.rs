use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::analog_filter_response_canvas_ui::copy::{
    COPY_DB_TICKS, COPY_FREQ_TICKS, COPY_NODE_BADGES, COPY_NODE_NAMES, COPY_STEP_NUMBERS,
    COPY_VOWEL_LABELS, UI_COPY_CATALOG, format_footer_summary_zh, format_freq_hz_zh,
    format_mod_telemetry_zh, format_node_readout_zh, format_resonance_pct_zh,
    format_vowel_readout_zh, node_name_zh, theme_name_zh,
};
use crate::views::analog_filter_response_canvas_ui::response_canvas::RESPONSE_MAX_PRIMITIVES;
use crate::views::analog_filter_response_canvas_ui::step_mod_canvas::{
    MOD_VOWEL_MAX_PRIMITIVES, STEP_SEQ_MAX_PRIMITIVES,
};
use crate::views::analog_filter_response_canvas_ui::{
    ANAFILT_CANVAS_MOD_POINTS, ANAFILT_CANVAS_NODE_COUNT, ANAFILT_CANVAS_RESPONSE_BINS,
    ANAFILT_CANVAS_STEP_COUNT, ANAFILT_W4_MAX_PRIMITIVES, AnalogFilterCanvasAction,
    AnalogFilterCanvasColors, AnalogFilterCanvasHarnessApp, AnalogFilterCanvasLayout,
    AnalogFilterCanvasViewState, KEY_ANAFILT_CANVAS_DRAW, KEY_ANAFILT_CANVAS_ROOT,
    apply_analog_filter_canvas_action, build_analog_filter_canvas_commands,
    build_analog_filter_canvas_commands_with_stats, hit_test_analog_filter_canvas,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/analog_filter_response_canvas_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read analog_filter_response_canvas_ui dir");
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
            assert!(
                bounds.origin.x >= -eps && bounds.origin.y >= -eps,
                "text origin out of bounds: {:?}",
                bounds
            );
            assert!(
                bounds.origin.x + bounds.size.x <= width + eps
                    && bounds.origin.y + bounds.size.y <= height + eps,
                "text extent out of bounds: {:?} in {}x{}",
                bounds,
                width,
                height
            );
        }
        _ => {}
    }
}

#[test]
fn primitive_count_within_1300_all_themes_and_viewports() {
    let viewports = [(1280.0_f32, 720.0_f32), (1024.0_f32, 640.0_f32)];
    let state = AnalogFilterCanvasViewState::full_load_showcase();
    for theme_id in DawThemeId::ALL {
        for (w, h) in viewports {
            let (cmds, stats) =
                build_analog_filter_canvas_commands_with_stats(&state, theme_id, (w, h));
            println!(
                "analog_filter_canvas_stats theme={:?} {}x{} total={} chrome={} response={} step_seq={} mod_vowel={}",
                theme_id,
                w as u32,
                h as u32,
                stats.total_primitives,
                stats.chrome_primitives,
                stats.response_stats.total_primitives,
                stats.step_seq_stats.total_primitives,
                stats.mod_vowel_stats.total_primitives,
            );
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert_eq!(
                stats.response_stats.response_segments,
                ANAFILT_CANVAS_RESPONSE_BINS - 1
            );
            assert_eq!(
                stats.response_stats.rendered_nodes,
                ANAFILT_CANVAS_NODE_COUNT
            );
            assert_eq!(
                stats.step_seq_stats.rendered_steps,
                ANAFILT_CANVAS_STEP_COUNT
            );
            assert_eq!(
                stats.step_seq_stats.glide_segments,
                ANAFILT_CANVAS_STEP_COUNT - 1
            );
            assert_eq!(
                stats.mod_vowel_stats.scope_segments,
                ANAFILT_CANVAS_MOD_POINTS - 1
            );
            assert_eq!(stats.mod_vowel_stats.rendered_meters, 4);
            assert!(stats.response_stats.total_primitives <= RESPONSE_MAX_PRIMITIVES);
            assert!(stats.step_seq_stats.total_primitives <= STEP_SEQ_MAX_PRIMITIVES);
            assert!(stats.mod_vowel_stats.total_primitives <= MOD_VOWEL_MAX_PRIMITIVES);
            assert!(
                stats.total_primitives <= ANAFILT_W4_MAX_PRIMITIVES,
                "theme {:?} {}x{} primitives {} > {}",
                theme_id,
                w,
                h,
                stats.total_primitives,
                ANAFILT_W4_MAX_PRIMITIVES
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
        let colors = AnalogFilterCanvasColors::for_theme(theme_id);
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

        for idx in 0..ANAFILT_CANVAS_NODE_COUNT {
            let fill = colors.node_fill(idx);
            let label = colors.node_label_on_fill(idx);
            assert!(
                contrast_ratio(label, fill) >= min_body,
                "node {idx} label contrast failed for {:?}",
                theme_id
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden_terms = [
        "ANAFILT", "RFC", "M12", "W4", "ZDF", "SVF", "ADAA", "LFO", "Moog", "MS20", "SEM",
        "Draw2d", "Rgba", "NaN", "TODO", "FIXME",
    ];

    let mut texts: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_owned()).collect();
    texts.extend(COPY_NODE_NAMES.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_NODE_BADGES.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_VOWEL_LABELS.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_FREQ_TICKS.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_DB_TICKS.iter().map(|s| (*s).to_owned()));
    texts.extend(COPY_STEP_NUMBERS.iter().map(|s| (*s).to_owned()));
    for theme_id in DawThemeId::ALL {
        texts.push(theme_name_zh(theme_id).to_owned());
    }
    for idx in 0..ANAFILT_CANVAS_NODE_COUNT {
        texts.push(node_name_zh(idx).to_owned());
        texts.push(format_node_readout_zh(idx, 1_250.0, 0.65));
        texts.push(format_footer_summary_zh(idx, 880.0, 0.42, 4));
    }
    texts.push(format_freq_hz_zh(120.0));
    texts.push(format_freq_hz_zh(4_800.0));
    texts.push(format_resonance_pct_zh(0.73));
    texts.push(format_mod_telemetry_zh(0.68, -0.35));
    texts.push(format_vowel_readout_zh(2.35));

    let state = AnalogFilterCanvasViewState::full_load_showcase();
    for theme_id in DawThemeId::ALL {
        for cmd in build_analog_filter_canvas_commands(&state, theme_id, (1280.0, 720.0)) {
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
fn hit_test_node_drag_step_edit_and_vowel_morph() {
    let mut state = AnalogFilterCanvasViewState::full_load_showcase();
    let viewport = (1280.0_f32, 720.0_f32);
    let layout = AnalogFilterCanvasLayout::compute(viewport.0, viewport.1);

    for idx in 0..ANAFILT_CANVAS_NODE_COUNT {
        let pill = layout.response_layout.node_pill_rect(idx);
        let action = hit_test_analog_filter_canvas(
            &state,
            viewport,
            pill.origin.x + pill.size.x * 0.5,
            pill.origin.y + pill.size.y * 0.5,
        )
        .expect("node pill hit");
        assert_eq!(action, AnalogFilterCanvasAction::SelectNode(idx as u8));
        apply_analog_filter_canvas_action(&mut state, action);
        assert_eq!(state.selected_node, idx as u8);
    }

    let target_x = layout.response_layout.freq_to_x(1_850.0);
    let target_y = layout.response_layout.resonance_to_y(0.72);
    let drag_action =
        hit_test_analog_filter_canvas(&state, viewport, target_x, target_y).expect("drag hit");
    match drag_action {
        AnalogFilterCanvasAction::DragNodeCutoffResonance {
            node_index,
            cutoff_hz,
            resonance,
        } => {
            assert_eq!(node_index, 3);
            assert!((cutoff_hz - 1_850.0).abs() < 40.0);
            assert!((resonance - 0.72).abs() < 0.05);
            apply_analog_filter_canvas_action(&mut state, drag_action);
            assert!((state.nodes[3].cutoff_hz - cutoff_hz).abs() < 1e-3);
            assert!((state.nodes[3].resonance - resonance).abs() < 1e-3);
        }
        other => panic!("unexpected drag action: {:?}", other),
    }

    let step_slot = layout.step_seq_layout.step_slot_rect(7);
    let step_y = layout.step_seq_layout.value_to_y(0.65);
    let step_action = hit_test_analog_filter_canvas(
        &state,
        viewport,
        step_slot.origin.x + step_slot.size.x * 0.5,
        step_y,
    )
    .expect("step bar hit");
    match step_action {
        AnalogFilterCanvasAction::SetStepValue { step_index, value } => {
            assert_eq!(step_index, 7);
            assert!((value - 0.65).abs() < 0.06);
            apply_analog_filter_canvas_action(&mut state, step_action);
            assert!((state.step_values[7] - value).abs() < 1e-3);
        }
        other => panic!("unexpected step action: {:?}", other),
    }

    let vowel_x = layout.mod_vowel_layout.vowel_morph_to_x(2.8);
    let vowel_y = layout.mod_vowel_layout.vowel_track_rect.origin.y
        + layout.mod_vowel_layout.vowel_track_rect.size.y * 0.5;
    let vowel_action =
        hit_test_analog_filter_canvas(&state, viewport, vowel_x, vowel_y).expect("vowel hit");
    match vowel_action {
        AnalogFilterCanvasAction::DragVowelMorph(morph) => {
            assert!((morph - 2.8).abs() < 0.08);
            apply_analog_filter_canvas_action(&mut state, vowel_action);
            assert!((state.selected_vowel_morph() - morph).abs() < 1e-3);
        }
        other => panic!("unexpected vowel action: {:?}", other),
    }
}

#[test]
fn all_four_nodes_and_active_step_render_distinct_geometry() {
    let base_state = AnalogFilterCanvasViewState::full_load_showcase();
    let cmds_a =
        build_analog_filter_canvas_commands(&base_state, DawThemeId::Dark, (1280.0, 720.0));

    let mut alt_state = base_state.clone();
    alt_state.selected_node = 2;
    alt_state.active_step = 11;
    let cmds_b = build_analog_filter_canvas_commands(&alt_state, DawThemeId::Dark, (1280.0, 720.0));

    assert_ne!(cmds_a, cmds_b);

    let circle_centers: Vec<(i32, i32)> = cmds_a
        .iter()
        .filter_map(|cmd| match cmd {
            Draw2dCommand::Circle { center, radius, .. } if *radius >= 8.0 => {
                Some((center.x.round() as i32, center.y.round() as i32))
            }
            _ => None,
        })
        .collect();
    assert_eq!(circle_centers.len(), ANAFILT_CANVAS_NODE_COUNT);
    for i in 0..circle_centers.len() {
        for j in (i + 1)..circle_centers.len() {
            assert_ne!(circle_centers[i], circle_centers[j]);
        }
    }
}

#[test]
fn offscreen_harness_4_theme_webp_render() {
    let capture_dir = std::env::var_os("ANALOG_FILTER_CANVAS_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create analog filter canvas capture dir");
    }

    let cases = [
        ("analog_filter_canvas_dark_1280x720", DawThemeId::Dark),
        ("analog_filter_canvas_light_1280x720", DawThemeId::Light),
        (
            "analog_filter_canvas_warm_analog_1280x720",
            DawThemeId::WarmAnalog,
        ),
        (
            "analog_filter_canvas_high_contrast_1280x720",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 720_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = AnalogFilterCanvasViewState::full_load_showcase();
        let app = AnalogFilterCanvasHarnessApp::new(state, theme_id, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render analog filter canvas frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ANAFILT_CANVAS_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ANAFILT_CANVAS_DRAW)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save analog filter canvas png");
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
