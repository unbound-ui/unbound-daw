use unbound_daw_core::groove_pool::GrooveGrid;
use unbound_ui::math::Rect;

use crate::views::groove_template_ui::copy::{
    UI_COPY_CATALOG, format_step_offset_badge, format_swing_percent, groove_grid_label,
};
use crate::views::groove_template_ui::{
    GROOVE_GRID_COUNT, GROOVE_PRESET_COUNT, GROOVE_STEP_COUNT, GrooveDragTarget, GrooveHitTarget,
    GroovePresetId, GrooveTemplateIntent, GrooveTemplateLayout, GrooveTemplateState,
    GrooveTemplateView, GrooveThemeColors, MAX_MICRO_OFFSET_TICKS, MAX_SWING_PERCENT,
    MIN_SWING_PERCENT, build_groove_template_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn default_rect() -> Rect {
    Rect::new(0.0, 0.0, 960.0, 420.0)
}

#[test]
fn renders_all_four_themes_with_distinct_colors() {
    let rect = default_rect();
    let state = GrooveTemplateState::default();
    let mut canvas_colors = Vec::new();
    let mut command_counts = Vec::new();

    for theme_id in DawThemeId::ALL {
        let colors = GrooveThemeColors::from_tokens(StudioThemeTokens::for_theme(theme_id));
        canvas_colors.push(colors.canvas_bg);
        let cmds = build_groove_template_commands(rect, theme_id, &state);
        assert!(!cmds.is_empty());
        command_counts.push(cmds.len());
    }

    assert_eq!(canvas_colors.len(), 4);
    assert!(command_counts.iter().all(|count| *count == command_counts[0]));
    assert_ne!(canvas_colors[0], canvas_colors[1]);
    assert_ne!(canvas_colors[0], canvas_colors[2]);
    assert_ne!(canvas_colors[0], canvas_colors[3]);
}

#[test]
fn hit_tests_grid_buttons_and_switches_grid() {
    let rect = default_rect();
    let layout = GrooveTemplateLayout::compute(rect);
    let mut state = GrooveTemplateState::default();

    let grids = [
        GrooveGrid::Eighth,
        GrooveGrid::Sixteenth,
        GrooveGrid::SixteenthTriplet,
        GrooveGrid::ThirtySecond,
    ];
    for idx in 0..GROOVE_GRID_COUNT {
        let btn = layout.grid_button_rects[idx];
        let center = [btn.origin.x + btn.size.x * 0.5, btn.origin.y + btn.size.y * 0.5];
        assert_eq!(
            GrooveTemplateView::hit_test(rect, center),
            Some(GrooveHitTarget::GridButton(grids[idx]))
        );
        let intents = GrooveTemplateView::handle_pointer_down(rect, center, &mut state);
        assert_eq!(intents, vec![GrooveTemplateIntent::SetGrid(grids[idx])]);
        assert_eq!(state.grid, grids[idx]);
    }
}

#[test]
fn hit_tests_and_drags_swing_and_timing_sliders() {
    let rect = default_rect();
    let layout = GrooveTemplateLayout::compute(rect);
    let mut state = GrooveTemplateState::default();

    let swing_right = [
        layout.swing_track_rect.origin.x + layout.swing_track_rect.size.x,
        layout.swing_track_rect.origin.y + layout.swing_track_rect.size.y * 0.5,
    ];
    assert_eq!(
        GrooveTemplateView::hit_test(rect, swing_right),
        Some(GrooveHitTarget::SwingSlider)
    );
    let _ = GrooveTemplateView::handle_pointer_down(rect, swing_right, &mut state);
    assert_eq!(state.drag_target, GrooveDragTarget::SwingSlider);
    assert!((state.swing_percent - MAX_SWING_PERCENT).abs() < 0.01);
    assert_eq!(state.step_offsets[1], MAX_MICRO_OFFSET_TICKS);

    let swing_far_left = [layout.swing_track_rect.origin.x - 100.0, swing_right[1]];
    let _ = GrooveTemplateView::handle_pointer_move(rect, swing_far_left, &mut state);
    assert!((state.swing_percent - MIN_SWING_PERCENT).abs() < 0.01);
    GrooveTemplateView::handle_pointer_up(&mut state);
    assert_eq!(state.drag_target, GrooveDragTarget::None);

    let timing_mid = [
        layout.timing_track_rect.origin.x + layout.timing_track_rect.size.x * 0.5,
        layout.timing_track_rect.origin.y + layout.timing_track_rect.size.y * 0.5,
    ];
    assert_eq!(
        GrooveTemplateView::hit_test(rect, timing_mid),
        Some(GrooveHitTarget::TimingSlider)
    );
    let _ = GrooveTemplateView::handle_pointer_down(rect, timing_mid, &mut state);
    assert!((state.timing_amount - 0.5).abs() < 0.02);
    GrooveTemplateView::handle_pointer_up(&mut state);
}

#[test]
fn hit_tests_presets_and_updates_offsets() {
    let rect = default_rect();
    let layout = GrooveTemplateLayout::compute(rect);
    let mut state = GrooveTemplateState::default();

    for idx in 0..GROOVE_PRESET_COUNT {
        let preset = GroovePresetId::ALL[idx];
        let chip = layout.preset_chip_rects[idx];
        let center = [chip.origin.x + chip.size.x * 0.5, chip.origin.y + chip.size.y * 0.5];
        assert_eq!(
            GrooveTemplateView::hit_test(rect, center),
            Some(GrooveHitTarget::PresetChip(preset))
        );
        let intents = GrooveTemplateView::handle_pointer_down(rect, center, &mut state);
        assert_eq!(intents, vec![GrooveTemplateIntent::ApplyPreset(preset)]);
        assert_eq!(state.active_preset, preset);
        assert_eq!(state.grid, preset.default_grid());
        assert_eq!(state.step_offsets, preset.default_offsets());
    }
}

#[test]
fn hit_tests_all_sixteen_step_bars_and_clamps_drag() {
    let rect = default_rect();
    let layout = GrooveTemplateLayout::compute(rect);
    let mut state = GrooveTemplateState::default();

    for step in 0..GROOVE_STEP_COUNT {
        let bar = layout.step_bar_rects[step];
        let center = [bar.origin.x + bar.size.x * 0.5, layout.zero_line_y];
        assert_eq!(
            GrooveTemplateView::hit_test(rect, center),
            Some(GrooveHitTarget::StepBar(step))
        );
    }

    let target_step = 4;
    let bar = layout.step_bar_rects[target_step];
    let top_pos = [bar.origin.x + bar.size.x * 0.5, bar.origin.y - 40.0];
    let start_pos = [bar.origin.x + bar.size.x * 0.5, layout.zero_line_y];
    let _ = GrooveTemplateView::handle_pointer_down(rect, start_pos, &mut state);
    assert_eq!(state.drag_target, GrooveDragTarget::StepBar(target_step));
    let _ = GrooveTemplateView::handle_pointer_move(rect, top_pos, &mut state);
    assert_eq!(state.step_offsets[target_step], -MAX_MICRO_OFFSET_TICKS);

    let bottom_pos = [bar.origin.x + bar.size.x * 0.5, bar.origin.y + bar.size.y + 40.0];
    let _ = GrooveTemplateView::handle_pointer_move(rect, bottom_pos, &mut state);
    assert_eq!(state.step_offsets[target_step], MAX_MICRO_OFFSET_TICKS);
    GrooveTemplateView::handle_pointer_up(&mut state);
}

#[test]
fn handles_non_finite_coordinates_and_tiny_viewport() {
    let tiny = Rect::new(f32::NAN, f32::INFINITY, 10.0, 10.0);
    let state = GrooveTemplateState::default();
    let cmds = build_groove_template_commands(tiny, DawThemeId::Dark, &state);
    assert!(!cmds.is_empty());

    assert_eq!(GrooveTemplateView::hit_test(default_rect(), [f32::NAN, 10.0]), None);
    assert_eq!(GrooveTemplateView::hit_test(default_rect(), [10.0, f32::INFINITY]), None);
}

#[test]
fn ui_copy_catalog_is_simplified_chinese_without_ascii_words() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
    assert_eq!(groove_grid_label(GrooveGrid::Sixteenth), "十六分");
    assert_eq!(format_swing_percent(f32::NAN), "50%");
    assert_eq!(format_step_offset_badge(0, 12), "第1步 延迟+12");
}

#[test]
fn module_source_satisfies_redline_constraints() {
    let sources = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("tests.rs"),
    ];
    let forbidden_tokens = [
        ["Draw2dColor", "::Rgba"].concat(),
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap"].concat(),
        ["ex", "pect"].concat(),
        ["pan", "ic!"].concat(),
        ["/", "/"].concat(),
        ["/", "*"].concat(),
    ];
    for source in sources {
        for token in &forbidden_tokens {
            assert!(!source.contains(token.as_str()));
        }
    }
}
