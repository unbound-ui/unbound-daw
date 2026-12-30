use std::collections::BTreeSet;

use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw::views::timestretch_editor_ui::copy::{
    COPY_BADGE_ACTIVE, COPY_BADGE_BYPASS, COPY_EMPTY_ANCHORS, COPY_EMPTY_WAVEFORM,
    COPY_TOGGLE_FORMANT_OFF, COPY_TOGGLE_FORMANT_ON, COPY_TOGGLE_GUARD_OFF, COPY_TOGGLE_GUARD_ON,
    UI_COPY_CATALOG, format_anchor_summary, format_latency_label, format_ratio_label,
};
use unbound_daw::views::timestretch_editor_ui::{
    MAX_STRETCH_RATIO, MAX_TIMESTRETCH_EDITOR_PRIMITIVES, MAX_VISIBLE_ANCHORS,
    MAX_VISIBLE_WAVEFORM_BARS, MIN_STRETCH_RATIO, STRETCH_PRESET_COUNT, STRETCH_PRESET_RATIOS,
    TimeStretchEditorViewModel, TimeStretchHitTarget, TransientAnchorMarker,
    build_timestretch_editor_draw_list, clamp_stretch_ratio, compute_layout, hit_test,
    normalized_to_ratio, ratio_to_normalized, render_timestretch_editor, sanitize_viewport,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

fn center_of(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn rect_is_finite(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
}

fn assert_all_commands_finite(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect_is_finite(*rect));
            }
            Draw2dCommand::Text { bounds, .. } => {
                assert!(rect_is_finite(*bounds));
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
            }
            Draw2dCommand::Circle { center, radius, .. } => {
                assert!(center.x.is_finite() && center.y.is_finite());
                assert!(radius.is_finite() && *radius >= 0.0);
            }
            Draw2dCommand::Polyline { points, .. } => {
                for pt in points {
                    assert!(pt.x.is_finite() && pt.y.is_finite());
                }
            }
            _ => {}
        }
    }
}

fn assert_no_rgba_colors(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(!format!("{fill:?}").contains("Rgba"));
                assert!(!format!("{stroke:?}").contains("Rgba"));
            }
            Draw2dCommand::Line { color, .. } | Draw2dCommand::Text { color, .. } => {
                assert!(!format!("{color:?}").contains("Rgba"));
            }
            _ => {}
        }
    }
}

fn collect_texts(commands: &[Draw2dCommand]) -> Vec<&str> {
    let mut out = Vec::new();
    for cmd in commands {
        if let Draw2dCommand::Text { text, .. } = cmd {
            out.push(text.as_str());
        }
    }
    out
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn sample_loaded_vm(theme_id: DawThemeId) -> TimeStretchEditorViewModel {
    let anchors = (0..24)
        .map(|i| {
            let pos = (i as f32) / 23.0;
            TransientAnchorMarker {
                source_pos: pos,
                target_pos: (pos * 0.90 + 0.05).clamp(0.0, 1.0),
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
fn four_themes_render_distinct_palettes_within_budget() {
    let viewports = [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32), (640.0_f32, 420.0_f32)];
    let mut canvas_fills = BTreeSet::new();

    for theme_id in DawThemeId::ALL {
        let vm = sample_loaded_vm(theme_id);
        for (w, h) in viewports {
            let (cmds, layout, stats) = render_timestretch_editor(&vm, w, h);
            let draw_list = build_timestretch_editor_draw_list(&vm, w, h);
            assert_eq!(cmds.len(), draw_list.len());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(stats.budget_ok);
            assert!(stats.total_primitives <= MAX_TIMESTRETCH_EDITOR_PRIMITIVES);
            assert_eq!(stats.visible_anchors, MAX_VISIBLE_ANCHORS);
            assert_eq!(stats.visible_waveform_bars, MAX_VISIBLE_WAVEFORM_BARS * 2);
            assert_eq!(layout.viewport_w, w);
            assert_eq!(layout.viewport_h, h);
            assert_all_commands_finite(&cmds);
            assert_no_rgba_colors(&cmds);

            if let Some(Draw2dCommand::Rect { fill, .. }) = cmds.first() {
                canvas_fills.insert(format!("{fill:?}"));
            }
        }
    }

    assert_eq!(canvas_fills.len(), DawThemeId::ALL.len());
}

#[test]
fn empty_and_state_toggles_render_expected_chinese_labels() {
    let empty_vm = TimeStretchEditorViewModel::default();
    let (empty_cmds, empty_layout, empty_stats) =
        render_timestretch_editor(&empty_vm, 1280.0, 800.0);
    assert!(empty_stats.budget_ok);
    assert_eq!(empty_stats.visible_anchors, 0);
    assert_eq!(empty_stats.visible_waveform_bars, 0);
    assert!(empty_layout.anchor_hits.is_empty());
    let empty_texts = collect_texts(&empty_cmds);
    assert!(empty_texts.contains(&COPY_EMPTY_ANCHORS));
    assert!(empty_texts.contains(&COPY_EMPTY_WAVEFORM));
    assert!(empty_texts.contains(&COPY_BADGE_ACTIVE));
    assert!(empty_texts.contains(&COPY_TOGGLE_FORMANT_ON));
    assert!(empty_texts.contains(&COPY_TOGGLE_GUARD_ON));

    let bypass_vm = TimeStretchEditorViewModel {
        theme_id: DawThemeId::WarmAnalog,
        clip_display_name: "吉他轨".to_string(),
        preserve_formants: false,
        transient_guard_enabled: false,
        bypass: true,
        original_peaks: vec![0.2, 0.5, 0.8],
        stretched_peaks: Vec::new(),
        ..TimeStretchEditorViewModel::default()
    };
    let (bypass_cmds, _layout, bypass_stats) =
        render_timestretch_editor(&bypass_vm, 1280.0, 800.0);
    assert!(bypass_stats.budget_ok);
    assert_eq!(bypass_stats.visible_waveform_bars, 3);
    let bypass_texts = collect_texts(&bypass_cmds);
    assert!(bypass_texts.contains(&COPY_BADGE_BYPASS));
    assert!(bypass_texts.contains(&COPY_TOGGLE_FORMANT_OFF));
    assert!(bypass_texts.contains(&COPY_TOGGLE_GUARD_OFF));
    assert!(!bypass_texts.contains(&COPY_EMPTY_WAVEFORM));
    assert!(bypass_texts.iter().any(|t| t.contains("吉他轨")));
}

#[test]
fn anchor_track_caps_visible_markers_and_clamps_positions() {
    let mut anchors = Vec::new();
    for i in 0..24 {
        let pos = match i {
            0 => -0.5,
            1 => 1.5,
            2 => f32::NAN,
            3 => f32::INFINITY,
            4 => f32::NEG_INFINITY,
            _ => (i as f32) / 23.0,
        };
        anchors.push(TransientAnchorMarker {
            source_pos: pos,
            target_pos: pos,
            locked: i % 2 == 0,
            selected: i == 5,
        });
    }
    let vm = TimeStretchEditorViewModel {
        anchors,
        ..TimeStretchEditorViewModel::default()
    };
    let (cmds, layout, stats) = render_timestretch_editor(&vm, 1280.0, 800.0);
    assert!(stats.budget_ok);
    assert_all_commands_finite(&cmds);
    assert_eq!(stats.visible_anchors, MAX_VISIBLE_ANCHORS);
    assert_eq!(layout.anchor_hits.len(), MAX_VISIBLE_ANCHORS);

    let rail = layout.anchor_rail_rect;
    for (idx, anchor_hit) in layout.anchor_hits.iter().enumerate() {
        assert_eq!(anchor_hit.index, idx);
        assert!(rect_is_finite(anchor_hit.rect));
        assert_eq!(anchor_hit.rect.size.x, 20.0);
        assert_eq!(anchor_hit.rect.size.y, rail.size.y);
        assert!(anchor_hit.rect.origin.x >= rail.origin.x);
        assert_eq!(anchor_hit.rect.origin.y, rail.origin.y);
    }
}

#[test]
fn hit_test_covers_all_controls_and_exact_edges() {
    let vm = sample_loaded_vm(DawThemeId::HighContrast);
    let layout = compute_layout(&vm, 1280.0, 800.0);

    let checks = [
        (layout.ratio_slider_rect, TimeStretchHitTarget::RatioSlider),
        (layout.undo_button_rect, TimeStretchHitTarget::UndoButton),
        (layout.redo_button_rect, TimeStretchHitTarget::RedoButton),
        (layout.reset_button_rect, TimeStretchHitTarget::ResetButton),
        (layout.formant_toggle_rect, TimeStretchHitTarget::FormantToggle),
        (layout.guard_toggle_rect, TimeStretchHitTarget::TransientGuardToggle),
    ];
    for (rect, expected) in checks {
        let center = center_of(rect);
        assert_eq!(hit_test(&layout, center.x, center.y), Some(expected));
        assert_eq!(hit_test(&layout, rect.origin.x, rect.origin.y), Some(expected));
        assert_eq!(
            hit_test(&layout, rect.origin.x + rect.size.x, rect.origin.y + rect.size.y),
            Some(expected)
        );
        assert_ne!(hit_test(&layout, rect.origin.x - 0.5, center.y), Some(expected));
        assert_ne!(hit_test(&layout, rect.origin.x + rect.size.x + 0.5, center.y), Some(expected));
        assert_ne!(hit_test(&layout, center.x, rect.origin.y - 0.5), Some(expected));
        assert_ne!(hit_test(&layout, center.x, rect.origin.y + rect.size.y + 0.5), Some(expected));
    }

    for idx in 0..STRETCH_PRESET_COUNT {
        let rect = layout.preset_rects[idx];
        let center = center_of(rect);
        let expected = TimeStretchHitTarget::PresetButton(idx);
        assert_eq!(hit_test(&layout, center.x, center.y), Some(expected));
        assert_eq!(hit_test(&layout, rect.origin.x, center.y), Some(expected));
        assert_eq!(hit_test(&layout, rect.origin.x + rect.size.x, center.y), Some(expected));
    }

    assert!(hit_test(&layout, -10.0, -10.0).is_none());
    assert!(hit_test(&layout, 5000.0, 5000.0).is_none());
    assert!(hit_test(&layout, f32::NAN, 100.0).is_none());
    assert!(hit_test(&layout, 100.0, f32::INFINITY).is_none());
    assert!(hit_test(&layout, f32::NEG_INFINITY, 100.0).is_none());
}

#[test]
fn hit_test_anchor_marker_boundaries_and_overflow() {
    let left_edge_vm = TimeStretchEditorViewModel {
        anchors: vec![TransientAnchorMarker {
            source_pos: 0.0,
            target_pos: 0.0,
            locked: false,
            selected: false,
        }],
        ..TimeStretchEditorViewModel::default()
    };
    let left_layout = compute_layout(&left_edge_vm, 1280.0, 800.0);
    let left_rect = left_layout.anchor_hits[0].rect;
    assert_eq!(left_rect.origin.x, left_layout.anchor_rail_rect.origin.x);
    assert_eq!(
        hit_test(&left_layout, left_rect.origin.x, center_of(left_rect).y),
        Some(TimeStretchHitTarget::AnchorMarker(0))
    );
    assert!(hit_test(&left_layout, left_rect.origin.x - 0.5, center_of(left_rect).y).is_none());

    let center_vm = TimeStretchEditorViewModel {
        anchors: vec![
            TransientAnchorMarker {
                source_pos: 0.5,
                target_pos: 0.5,
                locked: false,
                selected: true,
            },
            TransientAnchorMarker {
                source_pos: 0.5,
                target_pos: 0.5,
                locked: true,
                selected: false,
            },
        ],
        ..TimeStretchEditorViewModel::default()
    };
    let center_layout = compute_layout(&center_vm, 1280.0, 800.0);
    let rect = center_layout.anchor_hits[0].rect;
    let c = center_of(rect);
    assert_eq!(hit_test(&center_layout, c.x, c.y), Some(TimeStretchHitTarget::AnchorMarker(0)));
    assert_eq!(
        hit_test(&center_layout, rect.origin.x, rect.origin.y),
        Some(TimeStretchHitTarget::AnchorMarker(0))
    );
    assert_eq!(
        hit_test(&center_layout, rect.origin.x + rect.size.x, rect.origin.y + rect.size.y),
        Some(TimeStretchHitTarget::AnchorMarker(0))
    );
    assert!(hit_test(&center_layout, rect.origin.x - 0.5, c.y).is_none());
    assert!(hit_test(&center_layout, rect.origin.x + rect.size.x + 0.5, c.y).is_none());
    assert!(hit_test(&center_layout, c.x, rect.origin.y - 0.5).is_none());
    assert!(hit_test(&center_layout, c.x, rect.origin.y + rect.size.y + 0.5).is_none());

    let loaded_vm = sample_loaded_vm(DawThemeId::Dark);
    let loaded_layout = compute_layout(&loaded_vm, 1280.0, 800.0);
    assert_eq!(loaded_layout.anchor_hits.len(), MAX_VISIBLE_ANCHORS);
    for (idx, anchor_hit) in loaded_layout.anchor_hits.iter().enumerate() {
        let pt = center_of(anchor_hit.rect);
        match hit_test(&loaded_layout, pt.x, pt.y) {
            Some(TimeStretchHitTarget::AnchorMarker(hit_idx)) => assert!(hit_idx <= idx),
            other => assert_eq!(other, Some(TimeStretchHitTarget::AnchorMarker(idx))),
        }
    }
}

#[test]
fn ratio_clamping_normalization_and_preset_constants() {
    assert_eq!(MIN_STRETCH_RATIO, 0.25);
    assert_eq!(MAX_STRETCH_RATIO, 4.0);
    assert_eq!(STRETCH_PRESET_COUNT, 6);
    assert_eq!(STRETCH_PRESET_RATIOS.len(), STRETCH_PRESET_COUNT);

    for pair in STRETCH_PRESET_RATIOS.windows(2) {
        assert!(pair[0] < pair[1]);
        assert!(pair[0] >= MIN_STRETCH_RATIO);
        assert!(pair[1] <= MAX_STRETCH_RATIO);
    }

    assert_eq!(clamp_stretch_ratio(f64::NAN), 1.0);
    assert_eq!(clamp_stretch_ratio(f64::INFINITY), 1.0);
    assert_eq!(clamp_stretch_ratio(f64::NEG_INFINITY), 1.0);
    assert_eq!(clamp_stretch_ratio(0.01), MIN_STRETCH_RATIO);
    assert_eq!(clamp_stretch_ratio(10.0), MAX_STRETCH_RATIO);
    assert_eq!(clamp_stretch_ratio(MIN_STRETCH_RATIO), MIN_STRETCH_RATIO);
    assert_eq!(clamp_stretch_ratio(MAX_STRETCH_RATIO), MAX_STRETCH_RATIO);

    assert_eq!(ratio_to_normalized(MIN_STRETCH_RATIO), 0.0);
    assert_eq!(ratio_to_normalized(MAX_STRETCH_RATIO), 1.0);
    assert_eq!(normalized_to_ratio(f32::NAN), MIN_STRETCH_RATIO);
    assert_eq!(normalized_to_ratio(-1.0), MIN_STRETCH_RATIO);
    assert_eq!(normalized_to_ratio(2.0), MAX_STRETCH_RATIO);

    for ratio in STRETCH_PRESET_RATIOS {
        let norm = ratio_to_normalized(ratio);
        assert!((0.0..=1.0).contains(&norm));
        let back = normalized_to_ratio(norm);
        assert!((back - ratio).abs() < 1e-4);
    }
}

#[test]
fn copy_catalog_and_rendered_text_pass_simplified_chinese_audit() {
    assert_eq!(UI_COPY_CATALOG.len(), 28);
    let banned = [
        "ADR",
        "Issue",
        "PR#",
        "PR #",
        "M15",
        "TIMESTRETCH",
        "Draw2d",
        "Warp",
        "FFT",
        "crates/",
        ".rs",
        "TODO",
        "FIXME",
        "ViewModel",
    ];
    let mut keys = BTreeSet::new();
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(keys.insert(*key));
        assert!(!value.trim().is_empty());
        assert!(contains_cjk(value));
        for token in banned {
            assert!(!value.contains(token));
        }
    }

    let vm = sample_loaded_vm(DawThemeId::Light);
    let (cmds, _layout, _stats) = render_timestretch_editor(&vm, 1280.0, 800.0);
    for text in collect_texts(&cmds) {
        assert!(!text.trim().is_empty());
        for token in banned {
            assert!(!text.contains(token));
        }
    }

    assert_eq!(format_ratio_label(1.5), "1.50 倍");
    assert_eq!(format_ratio_label(0.01), "0.25 倍");
    assert_eq!(format_ratio_label(9.0), "4.00 倍");
    assert_eq!(format_ratio_label(f64::NAN), "1.00 倍");

    assert_eq!(format_anchor_summary(16, 20), "显示 16 / 共 20 个锚点");
    assert_eq!(format_anchor_summary(8, 8), "共 8 个锚点");

    assert_eq!(format_latency_label(14.5), "延迟 14.5 毫秒");
    assert_eq!(format_latency_label(-5.0), "延迟 0.0 毫秒");
    assert_eq!(format_latency_label(999.0), "延迟 500.0 毫秒");
    assert_eq!(format_latency_label(f32::INFINITY), "延迟 0.0 毫秒");
}

#[test]
fn extreme_viewports_and_malformed_inputs_never_panic() {
    assert_eq!(sanitize_viewport(0.0, 0.0), (640.0, 420.0));
    assert_eq!(sanitize_viewport(-500.0, -300.0), (640.0, 420.0));
    assert_eq!(sanitize_viewport(f32::NAN, f32::INFINITY), (640.0, 420.0));
    assert_eq!(sanitize_viewport(f32::NEG_INFINITY, f32::NAN), (640.0, 420.0));
    assert_eq!(sanitize_viewport(1920.0, 1080.0), (1920.0, 1080.0));

    let vm = TimeStretchEditorViewModel {
        stretch_ratio: f64::NAN,
        latency_ms: f32::NEG_INFINITY,
        original_peaks: vec![f32::NAN, f32::INFINITY, -10.0, 10.0],
        stretched_peaks: vec![f32::NEG_INFINITY, 0.5, f32::NAN],
        anchors: vec![TransientAnchorMarker {
            source_pos: f32::NAN,
            target_pos: f32::INFINITY,
            locked: true,
            selected: true,
        }],
        ..TimeStretchEditorViewModel::default()
    };

    let viewports = [
        (0.0, 0.0),
        (-500.0, -300.0),
        (100.0, 100.0),
        (f32::NAN, f32::INFINITY),
        (f32::NEG_INFINITY, f32::NAN),
        (3840.0, 2160.0),
    ];
    for (w, h) in viewports {
        let (cmds, layout, stats) = render_timestretch_editor(&vm, w, h);
        assert!(layout.viewport_w >= 640.0);
        assert!(layout.viewport_h >= 420.0);
        assert!(stats.budget_ok);
        assert_all_commands_finite(&cmds);
        assert_no_rgba_colors(&cmds);
    }
}
