use crate::views::studio_theme::DawThemeId;
use crate::views::timestretch_editor_ui::copy::{
    UI_COPY_CATALOG, format_anchor_summary, format_latency_label, format_ratio_label,
};
use crate::views::timestretch_editor_ui::{
    MAX_STRETCH_RATIO, MAX_TIMESTRETCH_EDITOR_PRIMITIVES, MAX_VISIBLE_ANCHORS,
    MAX_VISIBLE_WAVEFORM_BARS, MIN_STRETCH_RATIO, STRETCH_PRESET_COUNT,
    TimeStretchEditorViewModel, TimeStretchHitTarget, TransientAnchorMarker,
    build_timestretch_editor_draw_list, clamp_stretch_ratio, compute_layout, hit_test,
    normalized_to_ratio, ratio_to_normalized, render_timestretch_editor,
};

fn sample_loaded_vm(theme_id: DawThemeId) -> TimeStretchEditorViewModel {
    let anchors = (0..20)
        .map(|i| {
            let pos = (i as f32) / 19.0;
            TransientAnchorMarker {
                source_pos: pos,
                target_pos: (pos * 0.92 + 0.04).clamp(0.0, 1.0),
                locked: i % 3 == 0,
                selected: i == 2,
            }
        })
        .collect();
    let original_peaks = (0..48)
        .map(|i| 0.15 + ((i * 7) % 10) as f32 * 0.08)
        .collect();
    let stretched_peaks = (0..48)
        .map(|i| 0.12 + ((i * 5) % 10) as f32 * 0.08)
        .collect();
    TimeStretchEditorViewModel {
        theme_id,
        clip_display_name: "主唱轨".to_string(),
        stretch_ratio: 1.25,
        preserve_formants: true,
        transient_guard_enabled: true,
        bypass: false,
        can_undo: true,
        can_redo: false,
        latency_ms: 14.5,
        anchors,
        original_peaks,
        stretched_peaks,
    }
}

#[test]
fn empty_state_renders_within_budget() {
    let vm = TimeStretchEditorViewModel::default();
    let (cmds, _layout, stats) = render_timestretch_editor(&vm, 1280.0, 800.0);
    assert!(!cmds.is_empty());
    assert_eq!(stats.visible_anchors, 0);
    assert_eq!(stats.visible_waveform_bars, 0);
    assert!(stats.budget_ok);
    assert!(stats.total_primitives <= MAX_TIMESTRETCH_EDITOR_PRIMITIVES);
}

#[test]
fn four_themes_by_two_viewports_within_budget() {
    let viewports = [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)];
    for theme_id in DawThemeId::ALL {
        let vm = sample_loaded_vm(theme_id);
        for (w, h) in viewports {
            let (cmds, layout, stats) = render_timestretch_editor(&vm, w, h);
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(stats.budget_ok);
            assert!(stats.total_primitives <= MAX_TIMESTRETCH_EDITOR_PRIMITIVES);
            assert_eq!(stats.visible_anchors, MAX_VISIBLE_ANCHORS);
            assert_eq!(stats.visible_waveform_bars, MAX_VISIBLE_WAVEFORM_BARS * 2);
            assert_eq!(layout.viewport_w, w);
            assert_eq!(layout.viewport_h, h);
        }
    }
}

#[test]
fn draw_list_helper_matches_render_stats() {
    let vm = sample_loaded_vm(DawThemeId::WarmAnalog);
    let list = build_timestretch_editor_draw_list(&vm, 1280.0, 800.0);
    let (cmds, _layout, stats) = render_timestretch_editor(&vm, 1280.0, 800.0);
    assert_eq!(list.len(), cmds.len());
    assert_eq!(list.len(), stats.total_primitives);
}

#[test]
fn ratio_clamp_and_normalization_roundtrip() {
    assert_eq!(clamp_stretch_ratio(f64::NAN), 1.0);
    assert_eq!(clamp_stretch_ratio(f64::INFINITY), 1.0);
    assert_eq!(clamp_stretch_ratio(0.01), MIN_STRETCH_RATIO);
    assert_eq!(clamp_stretch_ratio(9.99), MAX_STRETCH_RATIO);
    let norm = ratio_to_normalized(1.25);
    let back = normalized_to_ratio(norm);
    assert!((back - 1.25).abs() < 1e-4);
}

#[test]
fn hit_test_resolves_controls_and_anchors() {
    let vm = sample_loaded_vm(DawThemeId::HighContrast);
    let layout = compute_layout(&vm, 1280.0, 800.0);

    let slider_center_x = layout.ratio_slider_rect.origin.x + layout.ratio_slider_rect.size.x * 0.5;
    let slider_center_y = layout.ratio_slider_rect.origin.y + layout.ratio_slider_rect.size.y * 0.5;
    assert_eq!(
        hit_test(&layout, slider_center_x, slider_center_y),
        Some(TimeStretchHitTarget::RatioSlider)
    );

    for idx in 0..STRETCH_PRESET_COUNT {
        let r = layout.preset_rects[idx];
        assert_eq!(
            hit_test(&layout, r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5),
            Some(TimeStretchHitTarget::PresetButton(idx))
        );
    }

    let undo = layout.undo_button_rect;
    assert_eq!(
        hit_test(&layout, undo.origin.x + 10.0, undo.origin.y + 10.0),
        Some(TimeStretchHitTarget::UndoButton)
    );
    let redo = layout.redo_button_rect;
    assert_eq!(
        hit_test(&layout, redo.origin.x + 10.0, redo.origin.y + 10.0),
        Some(TimeStretchHitTarget::RedoButton)
    );
    let reset = layout.reset_button_rect;
    assert_eq!(
        hit_test(&layout, reset.origin.x + 10.0, reset.origin.y + 10.0),
        Some(TimeStretchHitTarget::ResetButton)
    );
    let formant = layout.formant_toggle_rect;
    assert_eq!(
        hit_test(&layout, formant.origin.x + 10.0, formant.origin.y + 10.0),
        Some(TimeStretchHitTarget::FormantToggle)
    );
    let guard = layout.guard_toggle_rect;
    assert_eq!(
        hit_test(&layout, guard.origin.x + 10.0, guard.origin.y + 10.0),
        Some(TimeStretchHitTarget::TransientGuardToggle)
    );
    assert!(hit_test(&layout, -10.0, -10.0).is_none());
    assert!(hit_test(&layout, f32::NAN, 100.0).is_none());
}

#[test]
fn hit_test_resolves_anchor_marker() {
    let vm = TimeStretchEditorViewModel {
        anchors: vec![TransientAnchorMarker {
            source_pos: 0.5,
            target_pos: 0.5,
            locked: false,
            selected: true,
        }],
        ..TimeStretchEditorViewModel::default()
    };
    let layout = compute_layout(&vm, 1280.0, 800.0);
    let anchor = &layout.anchor_hits[0];
    let hit = hit_test(
        &layout,
        anchor.rect.origin.x + anchor.rect.size.x * 0.5,
        anchor.rect.origin.y + anchor.rect.size.y * 0.5,
    );
    assert_eq!(hit, Some(TimeStretchHitTarget::AnchorMarker(0)));
}

#[test]
fn copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let banned = ["ADR", "Issue", "PR#", "M15", "TIMESTRETCH", "Draw2d", "Warp", "FFT"];
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.trim().is_empty());
        for token in banned {
            assert!(!value.contains(token));
        }
    }
    assert!(format_ratio_label(1.5).contains("1.50"));
    assert!(format_ratio_label(f64::NAN).contains("1.00"));
    assert!(format_anchor_summary(16, 20).contains("16"));
    assert!(format_latency_label(f32::INFINITY).contains("0.0"));
}

#[test]
fn non_finite_viewport_and_peaks_do_not_panic() {
    let vm = TimeStretchEditorViewModel {
        original_peaks: vec![f32::NAN, f32::INFINITY, -1.0, 2.0],
        stretched_peaks: vec![f32::NEG_INFINITY, 0.5, f32::NAN],
        anchors: vec![TransientAnchorMarker {
            source_pos: f32::NAN,
            target_pos: f32::INFINITY,
            locked: false,
            selected: false,
        }],
        ..TimeStretchEditorViewModel::default()
    };
    let (_cmds, layout, stats) = render_timestretch_editor(&vm, f32::NAN, f32::INFINITY);
    assert!(layout.viewport_w >= 640.0);
    assert!(layout.viewport_h >= 420.0);
    assert!(stats.budget_ok);
}
