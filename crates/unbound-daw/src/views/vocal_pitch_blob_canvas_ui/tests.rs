use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_pitch_blob_canvas_ui::copy::{
    UI_COPY_CATALOG, format_beat_marker_zh, format_blob_readout_zh, format_midi_note_name,
    format_scale_badge_zh, voice_label_zh,
};
use crate::views::vocal_pitch_blob_canvas_ui::render::{
    KEY_VOCAL_BLOB_CANVAS, KEY_VOCAL_BLOB_ROOT, VocalPitchBlobCanvasHarnessApp,
    handle_vocal_pitch_blob_pointer, render_vocal_pitch_blob_canvas,
    render_vocal_pitch_blob_canvas_with_stats,
};
use crate::views::vocal_pitch_blob_canvas_ui::state::{
    BlobEditTool, DRIFT_CENTS_MAX, DRIFT_CENTS_MIN, FORMANT_SHIFT_CENTS_MAX,
    FORMANT_SHIFT_CENTS_MIN, MIDI_MAX_CLAMP, MIDI_MIN_CLAMP, PointerPhase, VIBRATO_DEPTH_PCT_MAX,
    VIBRATO_DEPTH_PCT_MIN, VOCAL_BLOB_CANVAS_MAX_PRIMITIVES, VOCAL_BLOB_CANVAS_VOICE_LAYERS,
    VocalPitchBlobCanvasAction, VocalPitchBlobCanvasLayout, VocalPitchBlobCanvasState,
    apply_vocal_pitch_blob_action, is_pitch_in_scale,
};
use crate::views::vocal_pitch_blob_canvas_ui::theme_bridge::VocalPitchBlobCanvasColors;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/vocal_pitch_blob_canvas_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read vocal_pitch_blob_canvas_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn assert_command_within_viewport(cmd: &Draw2dCommand, viewport: Vec2) {
    let eps = 1.0_f32;
    match cmd {
        Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
            assert!(rect.origin.x >= -eps && rect.origin.y >= -eps);
            assert!(rect.origin.x + rect.size.x <= viewport.x + eps);
            assert!(rect.origin.y + rect.size.y <= viewport.y + eps);
        }
        Draw2dCommand::Line { start, end, .. } => {
            assert!(start.x >= -eps && start.x <= viewport.x + eps);
            assert!(start.y >= -eps && start.y <= viewport.y + eps);
            assert!(end.x >= -eps && end.x <= viewport.x + eps);
            assert!(end.y >= -eps && end.y <= viewport.y + eps);
        }
        Draw2dCommand::Circle { center, radius, .. } => {
            assert!(center.x - *radius >= -eps);
            assert!(center.y - *radius >= -eps);
            assert!(center.x + *radius <= viewport.x + eps);
            assert!(center.y + *radius <= viewport.y + eps);
        }
        Draw2dCommand::Text { bounds, .. } => {
            assert!(bounds.origin.x >= -eps && bounds.origin.y >= -eps);
            assert!(bounds.origin.x + bounds.size.x <= viewport.x + eps);
            assert!(bounds.origin.y + bounds.size.y <= viewport.y + eps);
        }
        _ => {}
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

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "TODO",
        "FIXME",
        "VOCALBLOB",
        "M12",
        "W4",
        "RFC",
        "DSP",
        "Pitch Blob",
        "Formant",
        "Vibrato",
        "Sibilance",
        "Overlay",
        "Draw2dCommand",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        concat!("un", "wrap"),
        concat!("pa", "nic"),
        concat!("Hash", "Map"),
    ];
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "forbidden jargon {token} found in copy entry: {entry}"
            );
        }
    }

    let state = VocalPitchBlobCanvasState::full_load_showcase(DawThemeId::Dark);
    let cmds = render_vocal_pitch_blob_canvas(&state, 1280.0, 800.0);
    for cmd in &cmds {
        if let Draw2dCommand::Text { text, .. } = cmd {
            for token in forbidden {
                assert!(
                    !text.contains(token),
                    "forbidden jargon {token} leaked into rendered text: {text}"
                );
            }
        }
    }

    assert_eq!(format_midi_note_name(60), "C4");
    assert_eq!(format_beat_marker_zh(1), "第1拍");
    assert_eq!(format_scale_badge_zh(0, 0x0ab5), "调式 C 自然大调");
    assert_eq!(voice_label_zh(0), "高音声部");
    assert!(format_blob_readout_zh(60.0, 12.0, 65.0, 100.0, false).contains("共振峰 +100音分"));
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = VocalPitchBlobCanvasColors::for_theme(theme_id);
        let min_body = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };

        let text_on_panel = contrast_ratio(colors.text_primary, colors.panel_bg);
        let text_on_card = contrast_ratio(colors.text_primary, colors.card_bg);
        let text_on_plot = contrast_ratio(colors.text_primary, colors.plot_bg);
        let text_on_white_key = contrast_ratio(colors.text_primary, colors.white_key_bg);
        let text_on_black_key = contrast_ratio(colors.text_primary, colors.black_key_bg);
        let accent_on_plot = contrast_ratio(colors.accent_primary, colors.plot_bg);
        let drift_handle_on_plot = contrast_ratio(colors.handle_drift, colors.plot_bg);
        let vibrato_handle_on_plot = contrast_ratio(colors.handle_vibrato, colors.plot_bg);
        let formant_handle_on_plot = contrast_ratio(colors.handle_formant, colors.plot_bg);

        assert!(
            text_on_panel >= min_body,
            "text_on_panel failed for {theme_id:?}: {text_on_panel} < {min_body}"
        );
        assert!(
            text_on_card >= min_body,
            "text_on_card failed for {theme_id:?}: {text_on_card} < {min_body}"
        );
        assert!(
            text_on_plot >= min_body,
            "text_on_plot failed for {theme_id:?}: {text_on_plot} < {min_body}"
        );
        assert!(
            text_on_white_key >= min_body,
            "text_on_white_key failed for {theme_id:?}: {text_on_white_key} < {min_body}"
        );
        assert!(
            text_on_black_key >= min_body,
            "text_on_black_key failed for {theme_id:?}: {text_on_black_key} < {min_body}"
        );
        assert!(
            accent_on_plot >= 3.0,
            "accent_on_plot failed for {theme_id:?}: {accent_on_plot}"
        );
        assert!(
            drift_handle_on_plot >= 3.0,
            "drift_handle_on_plot failed for {theme_id:?}: {drift_handle_on_plot}"
        );
        assert!(
            vibrato_handle_on_plot >= 3.0,
            "vibrato_handle_on_plot failed for {theme_id:?}: {vibrato_handle_on_plot}"
        );
        assert!(
            formant_handle_on_plot >= 3.0,
            "formant_handle_on_plot failed for {theme_id:?}: {formant_handle_on_plot}"
        );
    }
}

#[test]
fn full_load_primitive_budget_four_themes_dual_res() {
    let viewports = [Vec2::new(1280.0, 800.0), Vec2::new(1024.0, 720.0)];

    for theme_id in DawThemeId::ALL {
        let state = VocalPitchBlobCanvasState::full_load_showcase(theme_id);
        assert!(state.blobs.len() >= 32);
        assert!(!state.harmony_overlays.is_empty());

        for viewport in viewports {
            let layout = VocalPitchBlobCanvasLayout::compute(viewport);
            assert!(
                layout.header_rect.origin.y + layout.header_rect.size.y
                    < layout.beat_ruler_rect.origin.y
            );
            assert!(
                layout.canvas_plot_rect.origin.y + layout.canvas_plot_rect.size.y
                    < layout.footer_rect.origin.y
            );
            assert!(layout.footer_rect.origin.y + layout.footer_rect.size.y <= viewport.y);

            let (cmds, stats) = render_vocal_pitch_blob_canvas_with_stats(&state, viewport);
            let direct = render_vocal_pitch_blob_canvas(&state, viewport.x, viewport.y);
            assert_eq!(cmds.len(), direct.len());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(
                stats.total_primitives <= VOCAL_BLOB_CANVAS_MAX_PRIMITIVES,
                "primitive budget exceeded for {theme_id:?} @ {viewport:?}: {} > {}",
                stats.total_primitives,
                VOCAL_BLOB_CANVAS_MAX_PRIMITIVES
            );
            assert!(stats.total_primitives >= 400);
            assert!(stats.harmony_overlay_primitives > 0);
            assert!(stats.blob_and_curve_primitives > 200);
            assert!(stats.handle_primitives >= 10);

            for cmd in &cmds {
                assert_command_within_viewport(cmd, viewport);
            }
        }
    }
}

#[test]
fn interactive_hit_testing_and_state_transitions() {
    let viewport = Vec2::new(1280.0, 800.0);
    let layout = VocalPitchBlobCanvasLayout::compute(viewport);
    let mut state = VocalPitchBlobCanvasState::full_load_showcase(DawThemeId::Dark);

    assert!(is_pitch_in_scale(60, 0, 0x0ab5));
    assert!(!is_pitch_in_scale(61, 0, 0x0ab5));

    for (idx, expected_tool) in BlobEditTool::ALL.iter().enumerate() {
        let rect = layout.tool_pill_rects[idx];
        let pt = Vec2::new(rect.origin.x + rect.size.x * 0.5, rect.origin.y + 12.0);
        let actions = handle_vocal_pitch_blob_pointer(&state, viewport, pt, PointerPhase::Down);
        assert_eq!(
            actions,
            vec![VocalPitchBlobCanvasAction::SelectTool(*expected_tool)]
        );
        for action in &actions {
            apply_vocal_pitch_blob_action(&mut state, action);
        }
        assert_eq!(state.active_tool, *expected_tool);
    }

    let harmony_pt = Vec2::new(
        layout.toggle_harmony_rect.origin.x + 12.0,
        layout.toggle_harmony_rect.origin.y + 12.0,
    );
    let actions = handle_vocal_pitch_blob_pointer(&state, viewport, harmony_pt, PointerPhase::Down);
    assert_eq!(
        actions,
        vec![VocalPitchBlobCanvasAction::ToggleHarmonyOverlay]
    );
    apply_vocal_pitch_blob_action(&mut state, &actions[0]);
    assert!(!state.show_harmony_overlay);
    apply_vocal_pitch_blob_action(
        &mut state,
        &VocalPitchBlobCanvasAction::ToggleHarmonyOverlay,
    );
    assert!(state.show_harmony_overlay);

    let raw_pt = Vec2::new(
        layout.toggle_raw_curve_rect.origin.x + 12.0,
        layout.toggle_raw_curve_rect.origin.y + 12.0,
    );
    let raw_actions = handle_vocal_pitch_blob_pointer(&state, viewport, raw_pt, PointerPhase::Down);
    assert_eq!(
        raw_actions,
        vec![VocalPitchBlobCanvasAction::ToggleRawPitchCurve]
    );
    apply_vocal_pitch_blob_action(&mut state, &raw_actions[0]);
    assert!(!state.show_raw_pitch_curve);

    let sib_pt = Vec2::new(
        layout.toggle_sibilance_rect.origin.x + 12.0,
        layout.toggle_sibilance_rect.origin.y + 12.0,
    );
    let sib_actions = handle_vocal_pitch_blob_pointer(&state, viewport, sib_pt, PointerPhase::Down);
    assert_eq!(
        sib_actions,
        vec![VocalPitchBlobCanvasAction::ToggleSibilanceZones]
    );
    apply_vocal_pitch_blob_action(&mut state, &sib_actions[0]);
    assert!(!state.show_sibilance_zones);

    for (voice, &rect) in layout
        .voice_focus_rects
        .iter()
        .enumerate()
        .take(VOCAL_BLOB_CANVAS_VOICE_LAYERS)
    {
        let pt = Vec2::new(rect.origin.x + 10.0, rect.origin.y + 10.0);
        let v_actions = handle_vocal_pitch_blob_pointer(&state, viewport, pt, PointerPhase::Down);
        assert_eq!(
            v_actions,
            vec![VocalPitchBlobCanvasAction::FocusHarmonyVoice(Some(
                voice as u8
            ))]
        );
        apply_vocal_pitch_blob_action(&mut state, &v_actions[0]);
        assert_eq!(state.focused_harmony_voice, Some(voice as u8));
    }

    let all_pt = Vec2::new(
        layout.voice_all_rect.origin.x + 10.0,
        layout.voice_all_rect.origin.y + 10.0,
    );
    let all_actions = handle_vocal_pitch_blob_pointer(&state, viewport, all_pt, PointerPhase::Down);
    assert_eq!(
        all_actions,
        vec![VocalPitchBlobCanvasAction::FocusHarmonyVoice(None)]
    );
    apply_vocal_pitch_blob_action(&mut state, &all_actions[0]);
    assert_eq!(state.focused_harmony_voice, None);

    let target_blob = state.blobs[2].clone();
    let blob_rect = layout
        .blob_rect(
            target_blob.start_beat,
            target_blob.duration_beats,
            target_blob.target_midi,
            &state,
        )
        .expect("target blob rect");
    let click_pt = Vec2::new(
        blob_rect.origin.x + blob_rect.size.x * 0.5,
        blob_rect.origin.y + blob_rect.size.y * 0.5,
    );
    let sel_actions =
        handle_vocal_pitch_blob_pointer(&state, viewport, click_pt, PointerPhase::Down);
    assert_eq!(
        sel_actions,
        vec![VocalPitchBlobCanvasAction::SelectBlob(Some(
            target_blob.blob_id
        ))]
    );
    apply_vocal_pitch_blob_action(&mut state, &sel_actions[0]);
    assert_eq!(state.selected_blob_id, Some(target_blob.blob_id));

    apply_vocal_pitch_blob_action(
        &mut state,
        &VocalPitchBlobCanvasAction::NudgeSelectedPitchCents(10_000.0),
    );
    assert!((state.selected_blob().expect("selected").target_midi - MIDI_MAX_CLAMP).abs() < 1e-4);
    apply_vocal_pitch_blob_action(
        &mut state,
        &VocalPitchBlobCanvasAction::NudgeSelectedPitchCents(-20_000.0),
    );
    assert!((state.selected_blob().expect("selected").target_midi - MIDI_MIN_CLAMP).abs() < 1e-4);

    apply_vocal_pitch_blob_action(
        &mut state,
        &VocalPitchBlobCanvasAction::AdjustSelectedDriftCents(500.0),
    );
    assert!((state.selected_blob().expect("selected").drift_cents - DRIFT_CENTS_MAX).abs() < 1e-4);
    apply_vocal_pitch_blob_action(
        &mut state,
        &VocalPitchBlobCanvasAction::AdjustSelectedDriftCents(-900.0),
    );
    assert!((state.selected_blob().expect("selected").drift_cents - DRIFT_CENTS_MIN).abs() < 1e-4);

    apply_vocal_pitch_blob_action(
        &mut state,
        &VocalPitchBlobCanvasAction::AdjustSelectedVibratoPct(500.0),
    );
    assert!(
        (state.selected_blob().expect("selected").vibrato_depth_pct - VIBRATO_DEPTH_PCT_MAX).abs()
            < 1e-4
    );
    apply_vocal_pitch_blob_action(
        &mut state,
        &VocalPitchBlobCanvasAction::AdjustSelectedVibratoPct(-500.0),
    );
    assert!(
        (state.selected_blob().expect("selected").vibrato_depth_pct - VIBRATO_DEPTH_PCT_MIN).abs()
            < 1e-4
    );

    apply_vocal_pitch_blob_action(
        &mut state,
        &VocalPitchBlobCanvasAction::AdjustSelectedFormantCents(5000.0),
    );
    assert!(
        (state.selected_blob().expect("selected").formant_shift_cents - FORMANT_SHIFT_CENTS_MAX)
            .abs()
            < 1e-4
    );
    apply_vocal_pitch_blob_action(
        &mut state,
        &VocalPitchBlobCanvasAction::AdjustSelectedFormantCents(-5000.0),
    );
    assert!(
        (state.selected_blob().expect("selected").formant_shift_cents - FORMANT_SHIFT_CENTS_MIN)
            .abs()
            < 1e-4
    );

    let prev_midi = state.selected_blob().expect("selected").target_midi;
    apply_vocal_pitch_blob_action(
        &mut state,
        &VocalPitchBlobCanvasAction::NudgeSelectedPitchCents(f32::NAN),
    );
    assert!((state.selected_blob().expect("selected").target_midi - prev_midi).abs() < 1e-6);

    apply_vocal_pitch_blob_action(
        &mut state,
        &VocalPitchBlobCanvasAction::SelectBlob(Some(16)),
    );
    let locked_midi = state.selected_blob().expect("locked blob").target_midi;
    apply_vocal_pitch_blob_action(
        &mut state,
        &VocalPitchBlobCanvasAction::NudgeSelectedPitchCents(200.0),
    );
    assert!((state.selected_blob().expect("locked blob").target_midi - locked_midi).abs() < 1e-6);
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("VOCAL_BLOB_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create vocal blob capture dir");
    }

    let cases = [
        (
            "vocal_pitch_blob_canvas_dark_1280x800",
            DawThemeId::Dark,
            BlobEditTool::PitchCenter,
            Some(0_u8),
        ),
        (
            "vocal_pitch_blob_canvas_light_1280x800",
            DawThemeId::Light,
            BlobEditTool::PitchDrift,
            Some(1_u8),
        ),
        (
            "vocal_pitch_blob_canvas_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            BlobEditTool::VibratoDepth,
            Some(2_u8),
        ),
        (
            "vocal_pitch_blob_canvas_high_contrast_1280x800",
            DawThemeId::HighContrast,
            BlobEditTool::FormantShift,
            None,
        ),
    ];

    let width = 1280_u32;
    let height = 800_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id, tool, focused_voice) in cases {
        let mut state = VocalPitchBlobCanvasState::full_load_showcase(theme_id);
        apply_vocal_pitch_blob_action(&mut state, &VocalPitchBlobCanvasAction::SelectTool(tool));
        apply_vocal_pitch_blob_action(
            &mut state,
            &VocalPitchBlobCanvasAction::FocusHarmonyVoice(focused_voice),
        );
        let app = VocalPitchBlobCanvasHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render vocal pitch blob canvas frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCAL_BLOB_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCAL_BLOB_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save vocal pitch blob canvas png");
        }
        rendered.push(img);
    }

    if rendered.len() >= 2 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}
