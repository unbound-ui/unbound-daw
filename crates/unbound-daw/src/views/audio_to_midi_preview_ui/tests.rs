use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::audio_to_midi_preview_ui::{
    AnalysisStatus, AudioToMidiPreviewAction, AudioToMidiPreviewState, AudioToMidiViewportMetrics,
    AudioToMidiWorkbenchHarnessApp, ConversionMode, DrumHitKind, MAX_CHORD_SEGMENTS,
    MAX_POLYPHONY_CEIL, MAX_POLYPHONY_FLOOR, MIN_NOTE_DURATION_TICKS_CEIL,
    MIN_NOTE_DURATION_TICKS_FLOOR, PREVIEW_OVERLAY_MAX_PRIMITIVES, PreviewColorRoles,
    QuantizeGridOption, UI_COPY_CATALOG, WORKBENCH_TOTAL_MAX_PRIMITIVES,
    compute_preview_canvas_regions, count_preview_overlay_primitives,
    count_workbench_total_primitives, hit_test_chord_segment, hit_test_preview_note,
    theme_id_from_kind,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;

#[test]
fn preview_state_mode_switching_params_and_one_click_commit_are_deterministic() {
    let mut state = AudioToMidiPreviewState::new_full_load_sample(StudioThemeId::MidnightStudio);
    assert_eq!(state.params.mode, ConversionMode::Harmony);
    assert_eq!(state.chord_segments.len(), MAX_CHORD_SEGMENTS);
    assert!(!state.transients.is_empty());
    assert!(!state.preview_notes.is_empty());

    let drum_counts = state.drum_hit_counts();
    assert!(drum_counts.get(&DrumHitKind::Kick).copied().unwrap_or(0) > 0);
    assert!(drum_counts.get(&DrumHitKind::Snare).copied().unwrap_or(0) > 0);

    assert!(state.apply_action(AudioToMidiPreviewAction::SelectMode(ConversionMode::Drums)));
    assert_eq!(state.params.mode, ConversionMode::Drums);
    assert!(state.preview_notes.iter().all(|n| n.pitch <= 47));

    assert!(state.apply_action(AudioToMidiPreviewAction::SelectMode(ConversionMode::Melody)));
    assert_eq!(state.params.mode, ConversionMode::Melody);
    assert!(state.preview_notes.iter().all(|n| n.pitch >= 64));

    assert!(!state.apply_action(AudioToMidiPreviewAction::SetSensitivity(f32::NAN)));
    assert!(
        !state.apply_action(AudioToMidiPreviewAction::AdjustQuantizeStrength(
            f32::INFINITY
        ))
    );

    assert!(state.apply_action(AudioToMidiPreviewAction::SetSensitivity(1.4)));
    assert!((state.params.sensitivity - 1.0).abs() < 1e-6);

    assert!(state.apply_action(AudioToMidiPreviewAction::CycleQuantizeGrid));
    assert_eq!(
        state.params.quantize_grid,
        QuantizeGridOption::EighthTriplet
    );

    assert!(state.apply_action(AudioToMidiPreviewAction::AdjustMinNoteDurationTicks(-999)));
    assert_eq!(
        state.params.min_note_duration_ticks,
        MIN_NOTE_DURATION_TICKS_FLOOR
    );
    assert!(state.apply_action(AudioToMidiPreviewAction::AdjustMinNoteDurationTicks(9999)));
    assert_eq!(
        state.params.min_note_duration_ticks,
        MIN_NOTE_DURATION_TICKS_CEIL
    );

    assert!(state.apply_action(AudioToMidiPreviewAction::SetMaxPolyphony(99)));
    assert_eq!(state.params.max_polyphony, MAX_POLYPHONY_CEIL);
    assert!(state.apply_action(AudioToMidiPreviewAction::SetMaxPolyphony(0)));
    assert_eq!(state.params.max_polyphony, MAX_POLYPHONY_FLOOR);

    let prev_rev = state.analysis_revision;
    assert!(state.apply_action(AudioToMidiPreviewAction::ReanalyzeAudio));
    assert_eq!(state.analysis_revision, prev_rev + 1);

    assert!(state.apply_action(AudioToMidiPreviewAction::CommitToNewMidiTrack));
    assert_eq!(state.committed_track_count, 1);
    assert!(matches!(state.status, AnalysisStatus::Committed { .. }));
}

#[test]
fn overlay_hit_testing_selects_chord_segments_and_preview_notes() {
    let mut state = AudioToMidiPreviewState::new_full_load_sample(StudioThemeId::WarmAnalog);
    let canvas_size = Vec2::new(840.0, 440.0);
    let regions = compute_preview_canvas_regions(canvas_size);

    let chord_pt = Vec2::new(
        regions.chord_ribbon.origin.x + regions.chord_ribbon.size.x * 0.28,
        regions.chord_ribbon.origin.y + regions.chord_ribbon.size.y * 0.6,
    );
    let hit_chord = hit_test_chord_segment(&state, canvas_size, chord_pt);
    assert!(hit_chord.is_some());
    if let Some(idx) = hit_chord {
        assert!(state.apply_action(AudioToMidiPreviewAction::SelectChordSegment(idx)));
        assert_eq!(state.selected_chord_index, Some(idx));
    }

    assert!(hit_test_chord_segment(&state, canvas_size, Vec2::new(-10.0, -10.0)).is_none());

    let first_note = state.preview_notes[0];
    let plot = regions.main_plot;
    let nx =
        plot.origin.x + (first_note.start_ratio + first_note.duration_ratio * 0.5) * plot.size.x;
    let norm_pitch = f32::from(first_note.pitch - 36) / 59.0;
    let note_h = (plot.size.y / 22.0).clamp(6.0, 12.0);
    let usable_h = (plot.size.y - note_h - 16.0).max(20.0);
    let ny = plot.origin.y + 8.0 + (1.0 - norm_pitch) * usable_h + note_h * 0.5;
    let hit_note = hit_test_preview_note(&state, canvas_size, Vec2::new(nx, ny));
    assert!(hit_note.is_some());
    if let Some(note_id) = hit_note {
        assert!(state.apply_action(AudioToMidiPreviewAction::SelectPreviewNote(note_id)));
        assert_eq!(state.selected_note_id, Some(note_id));
    }
}

#[test]
fn full_load_primitive_budgets_hold_across_all_three_themes_and_viewports() {
    let viewports = [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)];
    for (w, h) in viewports {
        for theme_id in StudioThemeId::ALL {
            let state = AudioToMidiPreviewState::new_full_load_sample(theme_id);
            let metrics = AudioToMidiViewportMetrics::from_viewport(w, h, 1.0);
            let overlay_count = count_preview_overlay_primitives(&state, metrics);
            let total_count = count_workbench_total_primitives(&state, metrics);
            assert!(overlay_count > 100);
            assert!(
                overlay_count <= PREVIEW_OVERLAY_MAX_PRIMITIVES,
                "overlay primitives {overlay_count} exceeded {PREVIEW_OVERLAY_MAX_PRIMITIVES}"
            );
            assert!(
                total_count <= WORKBENCH_TOTAL_MAX_PRIMITIVES,
                "workbench primitives {total_count} exceeded {WORKBENCH_TOTAL_MAX_PRIMITIVES}"
            );
        }
    }
}

#[test]
fn zero_hardcoded_draw2d_rgba_literals_in_module_sources() {
    let forbidden_literal = concat!("Draw2dColor", "::", "Rgba");
    let sources: [(&str, &str); 6] = [
        ("mod.rs", include_str!("mod.rs")),
        ("copy.rs", include_str!("copy.rs")),
        ("preview_state.rs", include_str!("preview_state.rs")),
        ("transient_overlay.rs", include_str!("transient_overlay.rs")),
        (
            "midi_preview_panel.rs",
            include_str!("midi_preview_panel.rs"),
        ),
        ("workbench.rs", include_str!("workbench.rs")),
    ];
    for (file, content) in sources {
        assert!(
            !content.contains(forbidden_literal),
            "hardcoded color literal found in {file}"
        );
    }
}

#[test]
fn three_themes_meet_wcag_contrast_thresholds() {
    for theme_id in StudioThemeId::ALL {
        let roles = PreviewColorRoles::for_theme(theme_id);
        let p = roles.palette;
        let body_ratio = contrast_ratio(p.text.primary, p.surface.base);
        assert!(
            body_ratio >= 4.5,
            "theme {:?} primary text contrast {body_ratio:.2} < 4.5",
            theme_id
        );
        let raised_ratio = contrast_ratio(p.text.primary, p.surface.raised);
        assert!(
            raised_ratio >= 4.5,
            "theme {:?} raised text contrast {raised_ratio:.2} < 4.5",
            theme_id
        );
        let accent_ratio = contrast_ratio(p.accent.primary, p.surface.base);
        assert!(
            accent_ratio >= 3.0,
            "theme {:?} accent graphic contrast {accent_ratio:.2} < 3.0",
            theme_id
        );
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("C", "QT"),
        concat!("H", "MM"),
        concat!("Vit", "erbi"),
        concat!("Z", "CR"),
        concat!("BTree", "Map"),
        concat!("Draw", "2d"),
        concat!("JS", "ON"),
        concat!("F", "FT"),
        concat!("D", "SP"),
        concat!("TO", "DO"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("R", "FC"),
        concat!("HARM", "-W"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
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
fn audio_to_midi_preview_offscreen_render_dark_and_light_at_standard_and_narrow_viewports() {
    let out_dir = std::env::var_os("UNBOUND_AUDIO_TO_MIDI_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        std::fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let viewports = [
        ("1280x800", 1280u32, 800u32, 1.0_f32),
        ("1024x720", 1024u32, 720u32, 1.0_f32),
    ];

    for (vp_slug, width, height, scale) in viewports {
        let mut rendered_samples = Vec::new();
        for (theme_kind, theme_slug) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
            let state =
                AudioToMidiPreviewState::new_full_load_sample(theme_id_from_kind(theme_kind));
            let app =
                AudioToMidiWorkbenchHarnessApp::new(state, width as f32, height as f32, scale);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
                continue;
            };
            harness.runtime_mut().set_theme(theme_kind);
            let img = harness.render_frame(0.0).expect("render offscreen frame");
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path =
                    dir.join(format!("audio-to-midi-preview-{vp_slug}-{theme_slug}.png"));
                img.save_png(&png_path).expect("save preview png");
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
