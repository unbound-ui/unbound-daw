use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::audition_deck_ui::copy::UI_COPY_CATALOG;
use crate::views::audition_deck_ui::state::{
    AuditionDeckState, KEY_AUDITION_CANVAS, KEY_AUDITION_CONTROLS, KEY_AUDITION_FOOTER,
    KEY_AUDITION_HEADER, KEY_AUDITION_ROOT,
};
use crate::views::audition_deck_ui::theme_bridge::audit_audition_deck_theme_contrast;
use crate::views::audition_deck_ui::types::{
    AUDITION_DECK_MAX_FRAME_PRIMITIVES, AuditionDeckAction, AuditionQuantizeMode,
    AuditionSendTarget, AuditionWaveformHit, DAW_FRAME_PRIMITIVE_CEILING,
    LIBRARY_BROWSER_MAX_FRAME_PRIMITIVES, LIBRARY_COMBINED_MAX_FRAME_PRIMITIVES, LoopHandleKind,
    LoopSliceRange, MAX_AUDITION_VOLUME_DB, MAX_WAVEFORM_BAR_BINS, MIN_AUDITION_VOLUME_DB,
    MIN_LOOP_SLICE_SPAN_NORM,
};
use crate::views::audition_deck_ui::waveform::{
    compute_waveform_hit_regions, decimate_waveform_peaks, hit_test_waveform_canvas,
};
use crate::views::audition_deck_ui::{
    AuditionDeckHarnessApp, build_audition_deck_view, count_audition_deck_frame_primitives,
};
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn audition_deck_state_actions_and_loop_handle_dragging() {
    let mut state = AuditionDeckState::new_full_load_sample();
    assert!(state.is_playing);
    assert!(state.apply_action(AuditionDeckAction::Stop));
    assert!(!state.is_playing);
    assert!(!state.waiting_for_bar);

    assert!(!state.apply_action(AuditionDeckAction::SetQuantizeMode(
        AuditionQuantizeMode::OneBar
    )));
    assert_eq!(state.quantize_label, "1小节");
    assert!(state.apply_action(AuditionDeckAction::TogglePlay));
    assert!(state.is_playing);
    assert!(state.waiting_for_bar);

    assert!(state.apply_action(AuditionDeckAction::SetQuantizeMode(
        AuditionQuantizeMode::Immediate
    )));
    assert_eq!(state.quantize_label, "即时");
    assert!(state.apply_action(AuditionDeckAction::CycleQuantizeMode));
    assert_eq!(state.quantize_mode, AuditionQuantizeMode::HalfBeat);
    assert_eq!(state.quantize_label, "半拍");
    assert!(state.apply_action(AuditionDeckAction::CycleQuantizeMode));
    assert_eq!(state.quantize_mode, AuditionQuantizeMode::OneBeat);
    assert_eq!(state.quantize_label, "1拍");

    assert!(state.apply_action(AuditionDeckAction::ToggleAutoAudition));
    assert!(!state.auto_audition_enabled);
    assert!(state.apply_action(AuditionDeckAction::ToggleSyncBpm));
    assert!(!state.sync_bpm_enabled);
    assert!(state.apply_action(AuditionDeckAction::ToggleSyncKey));
    assert!(!state.sync_key_enabled);
    assert!(state.apply_action(AuditionDeckAction::ToggleLoudnessMatch));
    assert!(!state.loudness_match_enabled);
    assert!((state.loudness_gain_compensation_db() - 0.0).abs() < 1e-4);

    assert!(state.apply_action(AuditionDeckAction::SetVolumeDb(99.0)));
    assert!((state.volume_db - MAX_AUDITION_VOLUME_DB).abs() < 1e-4);
    assert!(state.apply_action(AuditionDeckAction::SetVolumeDb(-120.0)));
    assert!((state.volume_db - MIN_AUDITION_VOLUME_DB).abs() < 1e-4);

    assert!(state.apply_action(AuditionDeckAction::BeginLoopHandleDrag(
        LoopHandleKind::Start
    )));
    assert!(state.apply_action(AuditionDeckAction::UpdateLoopHandleDrag(0.95)));
    assert!(
        state.loop_range.end_norm - state.loop_range.start_norm >= MIN_LOOP_SLICE_SPAN_NORM - 1e-4
    );
    assert!(state.apply_action(AuditionDeckAction::EndLoopHandleDrag));
    assert!(state.apply_action(AuditionDeckAction::ResetLoopRange));
    assert_eq!(state.loop_range, LoopSliceRange::default());

    assert!(state.apply_action(AuditionDeckAction::SelectTransient(2)));
    assert_eq!(state.selected_transient_index, Some(2));

    assert!(state.apply_action(AuditionDeckAction::SendToSampler));
    assert_eq!(state.send_target, AuditionSendTarget::Sampler);
    assert!(
        state
            .last_sent_notice
            .as_deref()
            .is_some_and(|n| n.contains("发送到采样器"))
    );

    assert!(state.apply_action(AuditionDeckAction::SendToAudioTrack));
    assert_eq!(state.send_target, AuditionSendTarget::AudioTrack);
    assert!(
        state
            .last_sent_notice
            .as_deref()
            .is_some_and(|n| n.contains("发送到音轨"))
    );

    assert!(state.apply_action(AuditionDeckAction::EndDragToTrack));
    assert!(!state.drag_to_track_active);
    assert!(
        state.apply_action(AuditionDeckAction::BeginDragToTrack(Some(
            "目标音轨：主鼓组".to_string()
        )))
    );
    assert!(state.drag_to_track_active);
}

#[test]
fn waveform_decimation_and_hit_testing_are_deterministic() {
    let mut raw_peaks = Vec::with_capacity(4096);
    for i in 0..4096 {
        if i % 97 == 0 {
            raw_peaks.push((f32::NAN, f32::INFINITY));
        } else {
            let v = ((i as f32) * 0.013).sin();
            raw_peaks.push((-v.abs(), v.abs()));
        }
    }
    let bins = decimate_waveform_peaks(&raw_peaks, MAX_WAVEFORM_BAR_BINS);
    assert_eq!(bins.len(), MAX_WAVEFORM_BAR_BINS);
    for &(lo, hi) in &bins {
        assert!(lo.is_finite() && hi.is_finite());
        assert!(lo <= hi);
        assert!((-1.0..=1.0).contains(&lo));
        assert!((-1.0..=1.0).contains(&hi));
    }

    let wave_rect = Rect::new(20.0, 40.0, 800.0, 100.0);
    let vol_rect = Rect::new(600.0, 160.0, 120.0, 12.0);
    let loop_range = LoopSliceRange::new(0.2, 0.8);
    let regions = compute_waveform_hit_regions(wave_rect, loop_range, vol_rect);
    let transients = [0.1, 0.5, 0.9];

    assert_eq!(
        hit_test_waveform_canvas(Vec2::new(20.0 + 0.2 * 800.0, 80.0), &regions, &transients),
        AuditionWaveformHit::LoopHandle(LoopHandleKind::Start)
    );
    assert_eq!(
        hit_test_waveform_canvas(Vec2::new(20.0 + 0.8 * 800.0, 80.0), &regions, &transients),
        AuditionWaveformHit::LoopHandle(LoopHandleKind::End)
    );
    assert_eq!(
        hit_test_waveform_canvas(Vec2::new(20.0 + 0.5 * 800.0, 80.0), &regions, &transients),
        AuditionWaveformHit::Transient(1)
    );
    assert!(matches!(
        hit_test_waveform_canvas(Vec2::new(20.0 + 0.35 * 800.0, 80.0), &regions, &transients),
        AuditionWaveformHit::WaveformSeek(x) if (x - 0.35).abs() < 0.01
    ));
    assert!(matches!(
        hit_test_waveform_canvas(Vec2::new(660.0, 165.0), &regions, &transients),
        AuditionWaveformHit::VolumeFader(v) if (v - 0.5).abs() < 0.02
    ));
}

#[test]
fn audition_deck_primitive_budget_strictly_under_1000_and_combined_limit() {
    let mut heavy = AuditionDeckState::new_full_load_sample();
    heavy.waveform_peaks = (0..4096)
        .map(|i| {
            let a = (((i % 64) as f32) / 64.0).clamp(0.1, 0.95);
            (-a, a)
        })
        .collect();
    heavy.beat_positions_norm = (0..256).map(|i| (i as f32) / 256.0).collect();
    heavy.transient_positions_norm = (0..256).map(|i| (i as f32) / 256.0).collect();
    heavy.waiting_for_bar = true;
    heavy.drag_to_track_active = true;
    heavy.peak_meter_l = 0.98;
    heavy.peak_meter_r = 0.95;

    let rects = [
        Rect::new(0.0, 0.0, 1280.0, 220.0),
        Rect::new(0.0, 0.0, 1024.0, 190.0),
        Rect::new(0.0, 0.0, 1920.0, 260.0),
    ];

    for theme in DawThemeId::ALL {
        for rect in rects {
            let cmds = build_audition_deck_view(&heavy, rect, theme);
            let count = count_audition_deck_frame_primitives(&heavy, rect, theme);
            assert_eq!(cmds.len(), count);
            assert!(
                count > 40,
                "expected rich audition deck primitives, got {count}"
            );
            assert!(
                count <= AUDITION_DECK_MAX_FRAME_PRIMITIVES,
                "audition deck primitives {count} exceeded cap {AUDITION_DECK_MAX_FRAME_PRIMITIVES}"
            );
            let combined = LIBRARY_BROWSER_MAX_FRAME_PRIMITIVES + count;
            assert!(
                combined <= LIBRARY_COMBINED_MAX_FRAME_PRIMITIVES,
                "combined library primitives {combined} exceeded {LIBRARY_COMBINED_MAX_FRAME_PRIMITIVES}"
            );
            assert!(combined <= DAW_FRAME_PRIMITIVE_CEILING);
            assert!(
                cmds.iter()
                    .any(|c| matches!(c, Draw2dCommand::Polyline { .. }))
            );
            assert!(cmds.iter().any(|c| matches!(c, Draw2dCommand::Line { .. })));
        }
    }
}

#[test]
fn all_four_daw_themes_pass_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let report = audit_audition_deck_theme_contrast(theme_id);
        assert!(
            report.all_passed,
            "theme {:?} failed contrast audit: ssot={} panel={:.2} card={:.2} secondary={:.2} wave={:.2} playhead={:.2} accent_text={:.2} border={:.2}",
            theme_id,
            report.ssot_passed,
            report.text_on_panel_ratio,
            report.text_on_card_ratio,
            report.secondary_on_card_ratio,
            report.waveform_peak_on_bg_ratio,
            report.playhead_on_bg_ratio,
            report.text_on_accent_ratio,
            report.control_border_ratio
        );
    }
}

#[test]
fn audition_deck_ui_redline_guard() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/views/audition_deck_ui");
    let forbidden_rgba = concat!("Draw2dColor", "::Rgba");
    let forbidden_hash_map = concat!("Hash", "Map");
    let forbidden_hash_set = concat!("Hash", "Set");
    let forbidden_u_kw = concat!("un", "safe ");
    let forbidden_e_kw = concat!("ex", "tern ");
    let forbidden_unwrap = concat!(".un", "wrap(");
    let forbidden_expect = concat!(".ex", "pect(");
    let forbidden_panic = concat!("pa", "nic!(");
    let forbidden_line_comment = concat!("/", "/");
    let forbidden_block_comment = concat!("/", "*");

    let entries = fs::read_dir(&dir).expect("read audition_deck_ui dir");
    let mut checked = 0usize;
    for entry in entries {
        let path = entry.expect("dir entry").path();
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
            "found hardcoded rgba in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_hash_map),
            "found forbidden map in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_hash_set),
            "found forbidden set in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_u_kw),
            "found forbidden u-keyword in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_e_kw),
            "found forbidden e-keyword in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_line_comment),
            "found forbidden line comment in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_block_comment),
            "found forbidden block comment in {}",
            path.display()
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(forbidden_unwrap),
                "found unwrap in production file {}",
                path.display()
            );
            assert!(
                !content.contains(forbidden_expect),
                "found expect in production file {}",
                path.display()
            );
            assert!(
                !content.contains(forbidden_panic),
                "found panic in production file {}",
                path.display()
            );
        }
    }
    assert!(checked >= 7);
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
        concat!("LIBRARY", "-W"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
        concat!("Audition", "Deck"),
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
fn audition_deck_offscreen_render_dark_and_light_two_viewports() {
    let out_dir = std::env::var_os("UNBOUND_AUDITION_DECK_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let viewports = [
        ("1280x800", 1280u32, 800u32, 1.0_f32),
        ("1024x720", 1024u32, 720u32, 1.0_f32),
    ];

    for (vp_slug, width, height, scale) in viewports {
        let mut rendered_samples = Vec::new();
        for (theme_id, theme_slug) in [(DawThemeId::Dark, "dark"), (DawThemeId::Light, "light")] {
            let state = AuditionDeckState::new_full_load_sample();
            let app =
                AuditionDeckHarnessApp::new(state, width as f32, height as f32, scale, theme_id);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
                continue;
            };
            harness.runtime_mut().set_theme(theme_id.theme_kind());
            let img = harness.render_frame(0.0).expect("render offscreen frame");
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_AUDITION_ROOT)
                    .is_some()
            );
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_AUDITION_HEADER)
                    .is_some()
            );
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_AUDITION_CONTROLS)
                    .is_some()
            );
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_AUDITION_CANVAS)
                    .is_some()
            );
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_AUDITION_FOOTER)
                    .is_some()
            );
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!("audition-deck-{vp_slug}-{theme_slug}.png"));
                img.save_png(&png_path).expect("save audition deck png");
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
