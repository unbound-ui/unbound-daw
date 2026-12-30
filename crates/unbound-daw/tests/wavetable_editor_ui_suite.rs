use std::collections::BTreeSet;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

#[path = "../src/views/wavetable_editor_ui/mod.rs"]
mod wavetable_editor_ui_impl;

mod views {
    pub(crate) use crate::wavetable_editor_ui_impl as wavetable_editor_ui;
    pub use unbound_daw::views::studio_theme;
}

use views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use views::wavetable_editor_ui::copy::{
    COPY_BTN_PRESET_NEXT, COPY_BTN_PRESET_PREV, COPY_EDITOR_TITLE, COPY_FOOTER_HINT,
    COPY_SECTION_FRAME_STRIP, COPY_SECTION_MORPH, COPY_SECTION_PREVIEW, UI_COPY_CATALOG,
    format_frame_badge_zh, format_frame_slot_label_zh, format_morph_blend_zh,
    format_morph_percent_zh,
};
use views::wavetable_editor_ui::{
    WAVETABLE_EDITOR_MAX_PRIMITIVES, WAVETABLE_FRAME_COUNT, WAVETABLE_PRESET_COUNT,
    WAVETABLE_PREVIEW_SAMPLES, WavetableEditorAction, WavetableEditorColors,
    WavetableEditorHitTarget, WavetableEditorLayout, WavetableEditorState, WavetablePresetKind,
    build_wavetable_editor_commands, build_wavetable_editor_commands_with_stats,
    handle_pointer_down, handle_pointer_move, handle_pointer_up, theme_label_zh,
};

fn rect_center(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn default_viewport() -> Rect {
    Rect::new(0.0, 0.0, 960.0, 540.0)
}

fn assert_rect_finite_and_non_negative(rect: Rect) {
    assert!(rect.origin.x.is_finite());
    assert!(rect.origin.y.is_finite());
    assert!(rect.size.x.is_finite());
    assert!(rect.size.y.is_finite());
    assert!(rect.size.x >= 0.0);
    assert!(rect.size.y >= 0.0);
}

fn assert_commands_geometrically_valid(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect {
                rect,
                stroke_width,
                opacity,
                ..
            } => {
                assert_rect_finite_and_non_negative(*rect);
                assert!(stroke_width.is_finite() && *stroke_width >= 0.0);
                assert!((0.0..=1.0).contains(opacity));
            }
            Draw2dCommand::RoundedRect {
                rect,
                radii,
                stroke_width,
                opacity,
                ..
            } => {
                assert_rect_finite_and_non_negative(*rect);
                for r in radii {
                    assert!(r.is_finite() && *r >= 0.0);
                }
                assert!(stroke_width.is_finite() && *stroke_width >= 0.0);
                assert!((0.0..=1.0).contains(opacity));
            }
            Draw2dCommand::Line {
                start,
                end,
                width,
                opacity,
                ..
            } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
                assert!(width.is_finite() && *width >= 0.0);
                assert!((0.0..=1.0).contains(opacity));
            }
            Draw2dCommand::Circle {
                center,
                radius,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(center.x.is_finite() && center.y.is_finite());
                assert!(radius.is_finite() && *radius >= 0.0);
                assert!(stroke_width.is_finite() && *stroke_width >= 0.0);
                assert!((0.0..=1.0).contains(opacity));
            }
            Draw2dCommand::Text {
                bounds, font_size, ..
            } => {
                assert_rect_finite_and_non_negative(*bounds);
                assert!(font_size.is_finite() && *font_size > 0.0);
            }
            _ => {}
        }
    }
}

#[test]
fn four_theme_render_budget_and_token_parity() {
    let viewports = [
        Rect::new(0.0, 0.0, 360.0, 320.0),
        default_viewport(),
        Rect::new(0.0, 0.0, 1920.0, 1080.0),
    ];

    for viewport in viewports {
        let mut expected_count: Option<usize> = None;
        let mut canvas_fills = Vec::new();
        for theme_id in DawThemeId::ALL {
            let tokens = StudioThemeTokens::for_theme(theme_id);
            let colors = WavetableEditorColors::for_theme(theme_id);
            assert_eq!(colors.theme_id, theme_id);
            assert_eq!(colors.canvas_bg, tokens.surface.canvas);
            assert_eq!(colors.panel_bg, tokens.surface.panel);
            assert_eq!(colors.card_bg, tokens.surface.card);
            assert_eq!(colors.overlay_bg, tokens.surface.overlay);
            assert_eq!(colors.border_subtle, tokens.border.subtle);
            assert_eq!(colors.border_strong, tokens.border.strong);
            assert_eq!(colors.control_border, tokens.border.control_border);
            assert_eq!(colors.divider, tokens.border.divider);
            assert_eq!(colors.focus_ring, tokens.border.focus_ring);
            assert_eq!(colors.text_primary, tokens.text.primary);
            assert_eq!(colors.text_secondary, tokens.text.secondary);
            assert_eq!(colors.text_disabled, tokens.text.disabled);
            assert_eq!(colors.text_on_accent, tokens.text.on_accent);
            assert_eq!(colors.accent_primary, tokens.accent.primary);
            assert_eq!(colors.accent_hover, tokens.accent.hover);
            assert_eq!(colors.accent_soft, tokens.accent.soft);
            assert_eq!(colors.selection_fill, tokens.accent.selection_fill);
            assert_eq!(colors.selection_border, tokens.accent.selection_border);
            assert_eq!(colors.waveform_fill, tokens.waveform.fill);
            assert_eq!(colors.waveform_stroke, tokens.waveform.peak_stroke);
            assert_eq!(colors.waveform_grid, tokens.timeline.grid_subdivision);
            assert_eq!(colors.playhead, tokens.timeline.playhead);
            assert_eq!(colors.lcd_bg, tokens.lcd.background);
            assert_eq!(colors.lcd_border, tokens.lcd.border);
            assert_eq!(colors.lcd_digits, tokens.lcd.primary_digits);
            assert_eq!(colors.frame_accent_even, tokens.tracks[2].accent_bar);
            assert_eq!(colors.frame_accent_odd, tokens.tracks[5].accent_bar);

            let mut state = WavetableEditorState::new(theme_id);
            state.set_morph(0.42);
            let (cmds, stats) = build_wavetable_editor_commands_with_stats(&state, viewport);
            let cmds_direct = build_wavetable_editor_commands(&state, viewport);

            assert_eq!(cmds.len(), cmds_direct.len());
            assert_eq!(stats.total_commands, cmds.len());
            assert_eq!(stats.frame_slots_drawn, WAVETABLE_FRAME_COUNT);
            assert_eq!(stats.preview_segments_drawn, WAVETABLE_PREVIEW_SAMPLES - 1);
            assert!(cmds.len() <= WAVETABLE_EDITOR_MAX_PRIMITIVES);
            assert!(!stats.capped);
            assert_commands_geometrically_valid(&cmds);

            match expected_count {
                None => expected_count = Some(cmds.len()),
                Some(count) => assert_eq!(cmds.len(), count),
            }

            if let Some(Draw2dCommand::Rect { fill, .. }) = cmds.first() {
                assert_eq!(*fill, WavetableEditorColors::draw2d(tokens.surface.canvas));
                canvas_fills.push(*fill);
            } else {
                panic!("first command must be canvas background Rect");
            }
        }

        assert_eq!(canvas_fills.len(), 4);
        assert_ne!(canvas_fills[0], canvas_fills[1]);
        assert_ne!(canvas_fills[0], canvas_fills[2]);
        assert_ne!(canvas_fills[0], canvas_fills[3]);
        assert_ne!(canvas_fills[1], canvas_fills[2]);
    }
}

#[test]
fn interactive_state_machine_covers_all_targets_and_transitions() {
    let viewport = default_viewport();
    let layout = WavetableEditorLayout::compute(viewport);
    let mut state = WavetableEditorState::default();

    assert_eq!(state.theme_id, DawThemeId::Dark);
    assert_eq!(state.preset, WavetablePresetKind::BasicAnalog);
    assert_eq!(state.active_frame, 0);
    assert_eq!(state.morph, 0.0);
    assert_eq!(state.hovered, WavetableEditorHitTarget::None);
    assert!(!state.dragging_morph);
    assert_eq!(handle_pointer_up(&mut state), None);

    for idx in 0..WAVETABLE_FRAME_COUNT {
        let pt = rect_center(layout.frame_slot_rects[idx]);
        let hover_act = handle_pointer_move(&mut state, &layout, pt);
        assert_eq!(
            hover_act,
            Some(WavetableEditorAction::HoverChanged(
                WavetableEditorHitTarget::FrameSlot(idx)
            ))
        );
        assert_eq!(handle_pointer_move(&mut state, &layout, pt), None);

        let down_act = handle_pointer_down(&mut state, &layout, pt);
        assert_eq!(down_act, Some(WavetableEditorAction::SelectFrame(idx)));
        assert_eq!(state.active_frame, idx);
        let expected_morph = idx as f32 / (WAVETABLE_FRAME_COUNT - 1) as f32;
        assert!((state.morph - expected_morph).abs() < 1e-5);
    }

    for (idx, expected_preset) in WavetablePresetKind::ALL.iter().enumerate() {
        let pt = rect_center(layout.preset_pill_rects[idx]);
        assert_eq!(
            layout.hit_test(pt, state.morph),
            WavetableEditorHitTarget::PresetPill(idx)
        );
        let act = handle_pointer_down(&mut state, &layout, pt);
        assert_eq!(act, Some(WavetableEditorAction::SelectPreset(*expected_preset)));
        assert_eq!(state.preset, *expected_preset);
    }

    let next_pt = rect_center(layout.preset_next_rect);
    let prev_pt = rect_center(layout.preset_prev_rect);
    state.select_preset(WavetablePresetKind::HarmonicSeries);
    assert_eq!(
        handle_pointer_down(&mut state, &layout, next_pt),
        Some(WavetableEditorAction::NextPreset)
    );
    assert_eq!(state.preset, WavetablePresetKind::BasicAnalog);
    assert_eq!(
        handle_pointer_down(&mut state, &layout, prev_pt),
        Some(WavetableEditorAction::PreviousPreset)
    );
    assert_eq!(state.preset, WavetablePresetKind::HarmonicSeries);

    for (idx, expected_theme) in DawThemeId::ALL.iter().enumerate() {
        let pt = rect_center(layout.theme_pill_rects[idx]);
        assert_eq!(
            layout.hit_test(pt, state.morph),
            WavetableEditorHitTarget::ThemePill(idx)
        );
        let act = handle_pointer_down(&mut state, &layout, pt);
        assert_eq!(act, Some(WavetableEditorAction::SelectTheme(*expected_theme)));
        assert_eq!(state.theme_id, *expected_theme);
    }

    let preview_pt = rect_center(layout.preview_plot_rect);
    assert_eq!(
        layout.hit_test(preview_pt, state.morph),
        WavetableEditorHitTarget::PreviewPlot
    );
    assert_eq!(handle_pointer_down(&mut state, &layout, preview_pt), None);

    let outside_pt = Vec2::new(-120.0, -80.0);
    assert_eq!(
        layout.hit_test(outside_pt, state.morph),
        WavetableEditorHitTarget::None
    );
    assert_eq!(handle_pointer_down(&mut state, &layout, outside_pt), None);

    let thumb_pt = layout.morph_thumb_center(state.morph);
    assert_eq!(
        layout.hit_test(thumb_pt, state.morph),
        WavetableEditorHitTarget::MorphThumb
    );
    let start_drag = handle_pointer_down(&mut state, &layout, thumb_pt);
    assert!(matches!(start_drag, Some(WavetableEditorAction::BeginMorphDrag(_))));
    assert!(state.dragging_morph);

    let far_left = Vec2::new(layout.morph_track_rect.origin.x - 500.0, thumb_pt.y);
    let left_move = handle_pointer_move(&mut state, &layout, far_left);
    assert_eq!(left_move, Some(WavetableEditorAction::SetMorph(0.0)));
    assert_eq!(state.morph, 0.0);
    assert_eq!(state.active_frame, 0);
    assert!(state.dragging_morph);

    let far_right = Vec2::new(
        layout.morph_track_rect.origin.x + layout.morph_track_rect.size.x + 500.0,
        thumb_pt.y,
    );
    let right_move = handle_pointer_move(&mut state, &layout, far_right);
    assert_eq!(right_move, Some(WavetableEditorAction::SetMorph(1.0)));
    assert_eq!(state.morph, 1.0);
    assert_eq!(state.active_frame, WAVETABLE_FRAME_COUNT - 1);
    assert!(state.dragging_morph);

    let end_drag = handle_pointer_up(&mut state);
    assert_eq!(end_drag, Some(WavetableEditorAction::EndMorphDrag));
    assert!(!state.dragging_morph);
    assert_eq!(handle_pointer_up(&mut state), None);
}

#[test]
fn boundary_clamping_handles_extreme_and_non_finite_inputs() {
    let mut state = WavetableEditorState::default();

    for extreme in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -99.5, 99.5] {
        state.set_morph(extreme);
        assert!(state.morph.is_finite());
        assert!((0.0..=1.0).contains(&state.morph));
        assert!(state.active_frame < WAVETABLE_FRAME_COUNT);
    }

    state.select_frame(999);
    assert_eq!(state.active_frame, WAVETABLE_FRAME_COUNT - 1);
    assert_eq!(state.morph, 1.0);

    state.select_frame(usize::MAX);
    assert_eq!(state.active_frame, WAVETABLE_FRAME_COUNT - 1);
    assert_eq!(state.morph, 1.0);

    assert_eq!(WavetablePresetKind::ALL.len(), WAVETABLE_PRESET_COUNT);
    let wrapped = WavetablePresetKind::from_index(usize::MAX);
    assert!(WavetablePresetKind::ALL.contains(&wrapped));

    let edge_phases = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -5.25, 0.0, 0.5, 1.0, 12.75];
    for preset in WavetablePresetKind::ALL {
        state.select_preset(preset);
        for morph in [0.0_f32, 0.5, 1.0, f32::NAN, f32::INFINITY, -2.0, 2.0] {
            state.morph = morph;
            for phase in edge_phases {
                let sample = state.sample_morphed(phase);
                assert!(sample.is_finite());
                assert!((-1.0..=1.0).contains(&sample));

                let direct = preset.sample(usize::MAX, phase);
                assert!(direct.is_finite());
                assert!((-1.0..=1.0).contains(&direct));
            }
        }
    }

    let degenerate_viewports = [
        Rect::new(0.0, 0.0, 0.0, 0.0),
        Rect::new(-50.0, -50.0, 100.0, 80.0),
        Rect::new(10.0, 20.0, 200.0, 150.0),
    ];
    for vp in degenerate_viewports {
        let layout = WavetableEditorLayout::compute(vp);
        assert!(layout.root_rect.size.x >= 360.0);
        assert!(layout.root_rect.size.y >= 320.0);
        assert_rect_finite_and_non_negative(layout.preview_plot_rect);
        assert_rect_finite_and_non_negative(layout.morph_track_rect);
        for slot in layout.frame_slot_rects {
            assert!(slot.size.x > 0.0 && slot.size.y > 0.0);
        }
        for pill in layout.preset_pill_rects {
            assert!(pill.size.x > 0.0 && pill.size.y > 0.0);
        }
        for pill in layout.theme_pill_rects {
            assert!(pill.size.x > 0.0 && pill.size.y > 0.0);
        }

        for m in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -3.0, 3.0] {
            let c = layout.morph_thumb_center(m);
            assert!(c.x.is_finite() && c.y.is_finite());
            assert!(c.x >= layout.morph_track_rect.origin.x);
            assert!(c.x <= layout.morph_track_rect.origin.x + layout.morph_track_rect.size.x);
        }

        assert_eq!(layout.morph_from_x(f32::NAN), 0.0);
        assert_eq!(layout.morph_from_x(f32::NEG_INFINITY), 0.0);
        assert_eq!(layout.morph_from_x(f32::INFINITY), 0.0);
        assert_eq!(layout.morph_from_x(-10_000.0), 0.0);
        assert_eq!(layout.morph_from_x(10_000.0), 1.0);
        assert_eq!(
            layout.hit_test(Vec2::new(f32::NAN, 10.0), 0.5),
            WavetableEditorHitTarget::None
        );
        assert_eq!(
            layout.hit_test(Vec2::new(10.0, f32::INFINITY), 0.5),
            WavetableEditorHitTarget::None
        );
    }

    assert_eq!(format_frame_badge_zh(usize::MAX, 0), "第 1/1 帧");
    assert_eq!(format_frame_badge_zh(0, 8), "第 1/8 帧");
    assert_eq!(format_frame_badge_zh(99, 8), "第 8/8 帧");
    assert_eq!(format_frame_slot_label_zh(0), "帧 1");
    assert_eq!(format_frame_slot_label_zh(7), "帧 8");
    assert_eq!(format_morph_percent_zh(f32::NAN), "变形进度 0%");
    assert_eq!(format_morph_percent_zh(f32::NEG_INFINITY), "变形进度 0%");
    assert_eq!(format_morph_percent_zh(f32::INFINITY), "变形进度 0%");
    assert_eq!(format_morph_percent_zh(-2.0), "变形进度 0%");
    assert_eq!(format_morph_percent_zh(2.0), "变形进度 100%");
    assert_eq!(format_morph_blend_zh(0.5, 0), "单帧锁定");
    assert_eq!(format_morph_blend_zh(0.5, 1), "单帧锁定");
    assert_eq!(format_morph_blend_zh(f32::NAN, 8), "锁定第 1 帧");
    assert_eq!(format_morph_blend_zh(2.0, 8), "锁定第 8 帧");
}

#[test]
fn simplified_chinese_copy_has_zero_leaks_across_catalog_and_render() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let mut seen = BTreeSet::new();
    let forbidden_tokens = ["TODO", "FIXME", "TBD", "N/A", "null", "undefined"];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(seen.insert(*entry));
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert!(!entry.contains('{') && !entry.contains('}'));
        for bad in forbidden_tokens {
            assert!(!entry.contains(bad));
        }
    }

    for preset in WavetablePresetKind::ALL {
        assert!(seen.contains(preset.label_zh()));
    }
    for theme_id in DawThemeId::ALL {
        assert!(seen.contains(theme_label_zh(theme_id)));
    }

    let viewport = default_viewport();
    for theme_id in DawThemeId::ALL {
        let mut state = WavetableEditorState::new(theme_id);
        for preset in WavetablePresetKind::ALL {
            state.select_preset(preset);
            for morph in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
                state.set_morph(morph);
                let cmds = build_wavetable_editor_commands(&state, viewport);
                let mut rendered_texts = BTreeSet::new();
                for cmd in &cmds {
                    if let Draw2dCommand::Text { text, .. } = cmd {
                        assert!(!text.trim().is_empty());
                        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
                        assert!(!text.contains('{') && !text.contains('}'));
                        rendered_texts.insert(text.as_str());
                    }
                }
                assert!(rendered_texts.contains(COPY_EDITOR_TITLE));
                assert!(rendered_texts.contains(COPY_SECTION_PREVIEW));
                assert!(rendered_texts.contains(COPY_SECTION_FRAME_STRIP));
                assert!(rendered_texts.contains(COPY_SECTION_MORPH));
                assert!(rendered_texts.contains(COPY_BTN_PRESET_PREV));
                assert!(rendered_texts.contains(COPY_BTN_PRESET_NEXT));
                assert!(rendered_texts.contains(COPY_FOOTER_HINT));
                assert!(rendered_texts.contains(preset.label_zh()));
                assert!(rendered_texts.contains(theme_label_zh(theme_id)));
            }
        }
    }
}
