use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::wavetable_editor_ui::copy::{
    UI_COPY_CATALOG, format_frame_badge_zh, format_frame_slot_label_zh, format_morph_blend_zh,
    format_morph_percent_zh,
};
use crate::views::wavetable_editor_ui::{
    WAVETABLE_EDITOR_MAX_PRIMITIVES, WAVETABLE_FRAME_COUNT, WAVETABLE_PRESET_COUNT,
    WavetableEditorAction, WavetableEditorColors, WavetableEditorHitTarget,
    WavetableEditorLayout, WavetableEditorState, WavetablePresetKind,
    build_wavetable_editor_commands_with_stats, handle_pointer_down, handle_pointer_move,
    handle_pointer_up,
};

fn default_viewport() -> Rect {
    Rect::new(0.0, 0.0, 960.0, 540.0)
}

#[test]
fn copy_catalog_is_non_empty_and_simplified_chinese_only() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn copy_formatters_produce_expected_chinese_strings() {
    assert_eq!(format_frame_badge_zh(0, 8), "第 1/8 帧");
    assert_eq!(format_frame_badge_zh(99, 8), "第 8/8 帧");
    assert_eq!(format_frame_slot_label_zh(2), "帧 3");
    assert_eq!(format_morph_percent_zh(0.5), "变形进度 50%");
    assert_eq!(format_morph_percent_zh(f32::NAN), "变形进度 0%");
    assert_eq!(format_morph_blend_zh(0.0, 8), "锁定第 1 帧");
    assert_eq!(format_morph_blend_zh(1.0, 8), "锁定第 8 帧");
}

#[test]
fn all_four_themes_drive_colors_from_studio_theme_tokens() {
    let dark = WavetableEditorColors::for_theme(DawThemeId::Dark);
    let light = WavetableEditorColors::for_theme(DawThemeId::Light);
    let warm = WavetableEditorColors::for_theme(DawThemeId::WarmAnalog);
    let hc = WavetableEditorColors::for_theme(DawThemeId::HighContrast);

    assert_ne!(dark.canvas_bg, light.canvas_bg);
    assert_ne!(dark.canvas_bg, warm.canvas_bg);
    assert_ne!(dark.accent_primary, hc.accent_primary);

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let colors = WavetableEditorColors::for_theme(theme_id);
        assert_eq!(colors.canvas_bg, tokens.surface.canvas);
        assert_eq!(colors.panel_bg, tokens.surface.panel);
        assert_eq!(colors.accent_primary, tokens.accent.primary);
        assert_eq!(colors.text_primary, tokens.text.primary);
    }
}

#[test]
fn preset_switching_and_waveform_sampling_are_bounded() {
    let mut state = WavetableEditorState::default();
    assert_eq!(state.preset, WavetablePresetKind::BasicAnalog);
    state.previous_preset();
    assert_eq!(state.preset, WavetablePresetKind::HarmonicSeries);
    state.next_preset();
    assert_eq!(state.preset, WavetablePresetKind::BasicAnalog);

    for preset in WavetablePresetKind::ALL {
        for frame in 0..WAVETABLE_FRAME_COUNT {
            for step in 0..16 {
                let phase = step as f32 / 15.0;
                let s = preset.sample(frame, phase);
                assert!(s.is_finite());
                assert!((-1.0..=1.0).contains(&s));
            }
        }
    }
    assert_eq!(WavetablePresetKind::ALL.len(), WAVETABLE_PRESET_COUNT);
}

#[test]
fn hit_testing_and_pointer_drag_lifecycle_work() {
    let viewport = default_viewport();
    let layout = WavetableEditorLayout::compute(viewport);
    let mut state = WavetableEditorState::default();

    let slot_rect = layout.frame_slot_rects[3];
    let slot_center = Vec2::new(
        slot_rect.origin.x + slot_rect.size.x * 0.5,
        slot_rect.origin.y + slot_rect.size.y * 0.5,
    );
    assert_eq!(
        layout.hit_test(slot_center, state.morph),
        WavetableEditorHitTarget::FrameSlot(3)
    );
    let frame_act = handle_pointer_down(&mut state, &layout, slot_center);
    assert_eq!(frame_act, Some(WavetableEditorAction::SelectFrame(3)));
    assert_eq!(state.active_frame, 3);

    let preset_rect = layout.preset_pill_rects[2];
    let preset_center = Vec2::new(
        preset_rect.origin.x + preset_rect.size.x * 0.5,
        preset_rect.origin.y + preset_rect.size.y * 0.5,
    );
    assert_eq!(
        layout.hit_test(preset_center, state.morph),
        WavetableEditorHitTarget::PresetPill(2)
    );
    let preset_act = handle_pointer_down(&mut state, &layout, preset_center);
    assert_eq!(
        preset_act,
        Some(WavetableEditorAction::SelectPreset(WavetablePresetKind::Formant))
    );
    assert_eq!(state.preset, WavetablePresetKind::Formant);

    let prev_center = Vec2::new(
        layout.preset_prev_rect.origin.x + layout.preset_prev_rect.size.x * 0.5,
        layout.preset_prev_rect.origin.y + layout.preset_prev_rect.size.y * 0.5,
    );
    assert_eq!(
        handle_pointer_down(&mut state, &layout, prev_center),
        Some(WavetableEditorAction::PreviousPreset)
    );
    assert_eq!(state.preset, WavetablePresetKind::PwmSync);

    let next_center = Vec2::new(
        layout.preset_next_rect.origin.x + layout.preset_next_rect.size.x * 0.5,
        layout.preset_next_rect.origin.y + layout.preset_next_rect.size.y * 0.5,
    );
    assert_eq!(
        handle_pointer_down(&mut state, &layout, next_center),
        Some(WavetableEditorAction::NextPreset)
    );
    assert_eq!(state.preset, WavetablePresetKind::Formant);

    let track_mid = Vec2::new(
        layout.morph_track_rect.origin.x + layout.morph_track_rect.size.x * 0.75,
        layout.morph_track_rect.origin.y + layout.morph_track_rect.size.y * 0.5,
    );
    let drag_start = handle_pointer_down(&mut state, &layout, track_mid);
    assert!(matches!(drag_start, Some(WavetableEditorAction::BeginMorphDrag(_))));
    assert!(state.dragging_morph);
    assert!((state.morph - 0.75).abs() < 0.02);

    let drag_end_pt = Vec2::new(
        layout.morph_track_rect.origin.x + layout.morph_track_rect.size.x,
        layout.morph_track_rect.origin.y + layout.morph_track_rect.size.y * 0.5,
    );
    let drag_move = handle_pointer_move(&mut state, &layout, drag_end_pt);
    assert!(matches!(drag_move, Some(WavetableEditorAction::SetMorph(_))));
    assert!((state.morph - 1.0).abs() < 0.01);
    assert_eq!(state.active_frame, WAVETABLE_FRAME_COUNT - 1);

    let drag_up = handle_pointer_up(&mut state);
    assert_eq!(drag_up, Some(WavetableEditorAction::EndMorphDrag));
    assert!(!state.dragging_morph);
}

#[test]
fn render_commands_stay_within_budget_across_all_themes() {
    let viewport = default_viewport();
    for theme_id in DawThemeId::ALL {
        let mut state = WavetableEditorState::new(theme_id);
        state.set_morph(0.35);
        let (cmds, stats) = build_wavetable_editor_commands_with_stats(&state, viewport);
        assert!(!cmds.is_empty());
        assert_eq!(stats.total_commands, cmds.len());
        assert_eq!(stats.frame_slots_drawn, WAVETABLE_FRAME_COUNT);
        assert!(stats.preview_segments_drawn > 0);
        assert!(cmds.len() <= WAVETABLE_EDITOR_MAX_PRIMITIVES);
        assert!(!stats.capped);
    }
}
