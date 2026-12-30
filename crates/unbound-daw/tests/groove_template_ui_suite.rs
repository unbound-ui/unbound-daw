mod views {
    pub use unbound_daw::views::studio_theme;
    #[path = "../src/views/groove_template_ui/mod.rs"]
    pub mod groove_template_ui;
}

use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_daw_core::groove_pool::GrooveGrid;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use views::groove_template_ui::copy::{
    COPY_STATUS_GRID_CHANGED, COPY_STATUS_PRESET_APPLIED, COPY_STATUS_READY, COPY_STATUS_STEP_DRAG,
    COPY_STATUS_SWING_DRAG, COPY_STATUS_TIMING_DRAG, UI_COPY_CATALOG, format_step_offset_badge,
    format_swing_percent, format_timing_percent, groove_grid_label,
};
use views::groove_template_ui::{
    GROOVE_GRID_COUNT, GROOVE_PRESET_COUNT, GROOVE_STEP_COUNT, GrooveDragTarget, GrooveHitTarget,
    GroovePresetId, GrooveTemplateIntent, GrooveTemplateLayout, GrooveTemplateState,
    GrooveTemplateView, GrooveThemeColors, KEY_GROOVE_TEMPLATE_CANVAS, KEY_GROOVE_TEMPLATE_ROOT,
    MAX_MICRO_OFFSET_TICKS, MAX_SWING_PERCENT, MIN_SWING_PERCENT, MIN_VIEW_HEIGHT_PX,
    MIN_VIEW_WIDTH_PX, build_groove_template_commands,
};

fn default_rect() -> Rect {
    Rect::new(0.0, 0.0, 960.0, 420.0)
}

fn rect_is_finite(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
}

fn rect_center(rect: Rect) -> [f32; 2] {
    [
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    ]
}

fn rect_within(inner: Rect, outer: Rect) -> bool {
    inner.origin.x >= outer.origin.x - 1e-3
        && inner.origin.y >= outer.origin.y - 1e-3
        && inner.origin.x + inner.size.x <= outer.origin.x + outer.size.x + 1e-3
        && inner.origin.y + inner.size.y <= outer.origin.y + outer.size.y + 1e-3
}

fn rects_overlap(lhs: Rect, rhs: Rect) -> bool {
    lhs.origin.x < rhs.origin.x + rhs.size.x - 1e-3
        && lhs.origin.x + lhs.size.x > rhs.origin.x + 1e-3
        && lhs.origin.y < rhs.origin.y + rhs.size.y - 1e-3
        && lhs.origin.y + lhs.size.y > rhs.origin.y + 1e-3
}

fn has_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn leaked_dev_tokens() -> [&'static str; 18] {
    [
        concat!("TO", "DO"),
        concat!("TB", "D"),
        concat!("FIX", "ME"),
        concat!("ADR", "-"),
        concat!("PR", " #"),
        concat!("Issue", " #"),
        concat!("RF", "C"),
        concat!("CP", "U"),
        concat!("DS", "P"),
        concat!("Draw", "2d"),
        concat!("To", "ken"),
        concat!("un", "safe"),
        concat!("pan", "ic"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!(".r", "s"),
        concat!("cra", "tes/"),
        concat!("sr", "c/"),
    ]
}

fn assert_no_leaked_dev_copy(text: &str) {
    for token in leaked_dev_tokens() {
        assert!(!text.contains(token), "leaked token '{token}' in: {text}");
    }
}

fn assert_commands_finite_and_clean(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::RoundedRect {
                rect,
                radii,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(rect_is_finite(*rect));
                for r in radii {
                    assert!(r.is_finite() && *r >= 0.0);
                }
                assert!(stroke_width.is_finite() && *stroke_width >= 0.0);
                assert!(opacity.is_finite() && *opacity >= 0.0 && *opacity <= 1.0);
            }
            Draw2dCommand::Text { bounds, text, .. } => {
                assert!(rect_is_finite(*bounds));
                assert!(!text.trim().is_empty());
                assert_no_leaked_dev_copy(text);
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
                assert!(opacity.is_finite() && *opacity >= 0.0 && *opacity <= 1.0);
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
                assert!(opacity.is_finite() && *opacity >= 0.0 && *opacity <= 1.0);
            }
            _ => {}
        }
    }
}

#[test]
fn four_themes_render_distinct_palettes_and_consistent_stats() {
    assert_ne!(KEY_GROOVE_TEMPLATE_ROOT, KEY_GROOVE_TEMPLATE_CANVAS);
    let rect = default_rect();
    let state = GrooveTemplateState::default();

    let mut canvas_colors = Vec::new();
    let mut panel_colors = Vec::new();
    let mut counts = Vec::new();

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let colors = GrooveThemeColors::from_tokens(tokens);
        assert_eq!(colors.theme_id, theme_id);
        assert_eq!(colors, GrooveThemeColors::for_theme(theme_id));
        canvas_colors.push(colors.canvas_bg);
        panel_colors.push(colors.panel_bg);

        let mut cmds = Vec::new();
        let stats = GrooveTemplateView::render_with_stats(&mut cmds, rect, tokens, &state);
        assert!(stats.header_primitives > 0);
        assert!(stats.control_primitives > 0);
        assert!(stats.preset_primitives > 0);
        assert!(stats.bar_chart_primitives > 0);
        assert!(stats.footer_primitives > 0);
        assert_eq!(
            stats.header_primitives
                + stats.control_primitives
                + stats.preset_primitives
                + stats.bar_chart_primitives
                + stats.footer_primitives,
            stats.total_primitives
        );
        assert_eq!(stats.total_primitives, cmds.len());
        assert_commands_finite_and_clean(&cmds);

        let helper_cmds = build_groove_template_commands(rect, theme_id, &state);
        assert_eq!(helper_cmds.len(), cmds.len());
        counts.push(cmds.len());
    }

    assert_eq!(DawThemeId::ALL.len(), 4);
    assert_eq!(canvas_colors.len(), 4);
    assert_eq!(panel_colors.len(), 4);
    assert!(counts.iter().all(|c| *c == counts[0]));

    for i in 0..canvas_colors.len() {
        for j in (i + 1)..canvas_colors.len() {
            assert_ne!(canvas_colors[i], canvas_colors[j]);
        }
    }
}

#[test]
fn sixteen_step_bar_layout_is_ordered_disjoint_and_inside_chart() {
    let rect = default_rect();
    let layout = GrooveTemplateLayout::compute(rect);

    assert_eq!(layout.step_bar_rects.len(), GROOVE_STEP_COUNT);
    assert!(layout.zero_line_y.is_finite());

    for step in 0..GROOVE_STEP_COUNT {
        let bar = layout.step_bar_rects[step];
        assert!(rect_is_finite(bar));
        assert!(bar.size.x > 0.0);
        assert!(bar.size.y > 0.0);
        assert!(rect_within(bar, layout.chart_rect));
        assert!(layout.zero_line_y > bar.origin.y);
        assert!(layout.zero_line_y < bar.origin.y + bar.size.y);

        if step > 0 {
            let prev = layout.step_bar_rects[step - 1];
            assert!(bar.origin.x > prev.origin.x);
            assert!(!rects_overlap(prev, bar));
        }
    }
}

#[test]
fn sixteen_step_bar_hit_test_and_drag_clamping() {
    let rect = default_rect();
    let layout = GrooveTemplateLayout::compute(rect);
    let mut state = GrooveTemplateState::default();

    for step in 0..GROOVE_STEP_COUNT {
        let bar = layout.step_bar_rects[step];
        let x = bar.origin.x + bar.size.x * 0.5;
        let top_probe = [x, bar.origin.y + 1.0];
        let zero_probe = [x, layout.zero_line_y];
        let bottom_probe = [x, bar.origin.y + bar.size.y - 1.0];

        assert_eq!(
            GrooveTemplateView::hit_test(rect, top_probe),
            Some(GrooveHitTarget::StepBar(step))
        );
        assert_eq!(
            GrooveTemplateView::hit_test(rect, zero_probe),
            Some(GrooveHitTarget::StepBar(step))
        );
        assert_eq!(
            GrooveTemplateView::hit_test(rect, bottom_probe),
            Some(GrooveHitTarget::StepBar(step))
        );
    }

    let step = 7;
    let bar = layout.step_bar_rects[step];
    let x = bar.origin.x + bar.size.x * 0.5;

    let intents = GrooveTemplateView::handle_pointer_down(rect, [x, layout.zero_line_y], &mut state);
    assert_eq!(
        intents,
        vec![GrooveTemplateIntent::SetStepOffset {
            step,
            offset_ticks: 0,
        }]
    );
    assert_eq!(state.drag_target, GrooveDragTarget::StepBar(step));
    assert_eq!(state.selected_step, Some(step));

    let _ = GrooveTemplateView::handle_pointer_move(rect, [x, bar.origin.y - 120.0], &mut state);
    assert_eq!(state.step_offsets[step], -MAX_MICRO_OFFSET_TICKS);

    let _ = GrooveTemplateView::handle_pointer_move(
        rect,
        [x, bar.origin.y + bar.size.y + 120.0],
        &mut state,
    );
    assert_eq!(state.step_offsets[step], MAX_MICRO_OFFSET_TICKS);

    let _ = GrooveTemplateView::handle_pointer_move(rect, [x, layout.zero_line_y], &mut state);
    assert_eq!(state.step_offsets[step], 0);

    GrooveTemplateView::handle_pointer_up(&mut state);
    assert_eq!(state.drag_target, GrooveDragTarget::None);
    assert_eq!(state.status_message, COPY_STATUS_READY);

    state.apply_intent(&GrooveTemplateIntent::SetStepOffset {
        step: 3,
        offset_ticks: i16::MIN,
    });
    assert_eq!(state.step_offsets[3], -MAX_MICRO_OFFSET_TICKS);

    state.apply_intent(&GrooveTemplateIntent::SetStepOffset {
        step: 3,
        offset_ticks: i16::MAX,
    });
    assert_eq!(state.step_offsets[3], MAX_MICRO_OFFSET_TICKS);

    let snapshot = state.step_offsets;
    state.apply_intent(&GrooveTemplateIntent::SetStepOffset {
        step: GROOVE_STEP_COUNT,
        offset_ticks: 15,
    });
    assert_eq!(state.step_offsets, snapshot);

    state.apply_intent(&GrooveTemplateIntent::SelectStep(Some(GROOVE_STEP_COUNT)));
    assert_eq!(state.selected_step, None);
    state.apply_intent(&GrooveTemplateIntent::SelectStep(Some(2)));
    assert_eq!(state.selected_step, Some(2));
}

#[test]
fn grid_buttons_and_preset_chips_hit_test_and_update_state() {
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
        let center = rect_center(layout.grid_button_rects[idx]);
        assert_eq!(
            GrooveTemplateView::hit_test(rect, center),
            Some(GrooveHitTarget::GridButton(grids[idx]))
        );
        let intents = GrooveTemplateView::handle_pointer_down(rect, center, &mut state);
        assert_eq!(intents, vec![GrooveTemplateIntent::SetGrid(grids[idx])]);
        assert_eq!(state.grid, grids[idx]);
        assert_eq!(state.status_message, COPY_STATUS_GRID_CHANGED);
    }

    for idx in 0..GROOVE_PRESET_COUNT {
        let preset = GroovePresetId::ALL[idx];
        let center = rect_center(layout.preset_chip_rects[idx]);
        assert_eq!(
            GrooveTemplateView::hit_test(rect, center),
            Some(GrooveHitTarget::PresetChip(preset))
        );
        let intents = GrooveTemplateView::handle_pointer_down(rect, center, &mut state);
        assert_eq!(intents, vec![GrooveTemplateIntent::ApplyPreset(preset)]);
        assert_eq!(state.active_preset, preset);
        assert_eq!(state.grid, preset.default_grid());
        assert!((state.swing_percent - preset.default_swing_percent()).abs() < 1e-4);
        assert_eq!(state.step_offsets, preset.default_offsets());
        assert_eq!(state.status_message, COPY_STATUS_PRESET_APPLIED);
    }
}

#[test]
fn swing_and_timing_clamping_handles_bounds_and_non_finite() {
    let rect = default_rect();
    let layout = GrooveTemplateLayout::compute(rect);
    let mut state = GrooveTemplateState::from_preset(GroovePresetId::Straight16);

    state.apply_intent(&GrooveTemplateIntent::SetStepOffset {
        step: 0,
        offset_ticks: -9,
    });
    state.apply_intent(&GrooveTemplateIntent::SetSwingPercent(-10.0));
    assert!((state.swing_percent - MIN_SWING_PERCENT).abs() < 1e-4);
    assert_eq!(state.step_offsets[0], -9);
    for idx in (1..GROOVE_STEP_COUNT).step_by(2) {
        assert_eq!(state.step_offsets[idx], 0);
    }

    state.apply_intent(&GrooveTemplateIntent::SetSwingPercent(62.5));
    assert!((state.swing_percent - 62.5).abs() < 1e-4);
    for idx in (1..GROOVE_STEP_COUNT).step_by(2) {
        assert_eq!(state.step_offsets[idx], 30);
    }

    state.apply_intent(&GrooveTemplateIntent::SetSwingPercent(120.0));
    assert!((state.swing_percent - MAX_SWING_PERCENT).abs() < 1e-4);
    for idx in (1..GROOVE_STEP_COUNT).step_by(2) {
        assert_eq!(state.step_offsets[idx], MAX_MICRO_OFFSET_TICKS);
    }

    let before_non_finite = state.clone();
    state.apply_intent(&GrooveTemplateIntent::SetSwingPercent(f32::NAN));
    state.apply_intent(&GrooveTemplateIntent::SetSwingPercent(f32::INFINITY));
    state.apply_intent(&GrooveTemplateIntent::SetSwingPercent(f32::NEG_INFINITY));
    assert_eq!(state.swing_percent, before_non_finite.swing_percent);
    assert_eq!(state.step_offsets, before_non_finite.step_offsets);

    let swing_center = rect_center(layout.swing_track_rect);
    assert_eq!(
        GrooveTemplateView::hit_test(rect, swing_center),
        Some(GrooveHitTarget::SwingSlider)
    );
    let _ = GrooveTemplateView::handle_pointer_down(rect, swing_center, &mut state);
    assert_eq!(state.drag_target, GrooveDragTarget::SwingSlider);
    assert_eq!(state.status_message, COPY_STATUS_SWING_DRAG);

    let _ = GrooveTemplateView::handle_pointer_move(
        rect,
        [layout.swing_track_rect.origin.x - 200.0, swing_center[1]],
        &mut state,
    );
    assert!((state.swing_percent - MIN_SWING_PERCENT).abs() < 1e-4);
    let _ = GrooveTemplateView::handle_pointer_move(
        rect,
        [
            layout.swing_track_rect.origin.x + layout.swing_track_rect.size.x + 200.0,
            swing_center[1],
        ],
        &mut state,
    );
    assert!((state.swing_percent - MAX_SWING_PERCENT).abs() < 1e-4);
    GrooveTemplateView::handle_pointer_up(&mut state);

    let timing_center = rect_center(layout.timing_track_rect);
    assert_eq!(
        GrooveTemplateView::hit_test(rect, timing_center),
        Some(GrooveHitTarget::TimingSlider)
    );
    let _ = GrooveTemplateView::handle_pointer_down(rect, timing_center, &mut state);
    assert_eq!(state.drag_target, GrooveDragTarget::TimingSlider);
    assert_eq!(state.status_message, COPY_STATUS_TIMING_DRAG);
    assert!((state.timing_amount - 0.5).abs() < 0.02);

    state.apply_intent(&GrooveTemplateIntent::SetTimingAmount(-0.5));
    assert!((state.timing_amount - 0.0).abs() < 1e-4);
    state.apply_intent(&GrooveTemplateIntent::SetTimingAmount(1.8));
    assert!((state.timing_amount - 1.0).abs() < 1e-4);
    state.apply_intent(&GrooveTemplateIntent::SetTimingAmount(f32::NAN));
    assert!((state.timing_amount - 1.0).abs() < 1e-4);
    GrooveTemplateView::handle_pointer_up(&mut state);

    assert_eq!(format_swing_percent(f32::NAN), "50%");
    assert_eq!(format_swing_percent(f32::INFINITY), "50%");
    assert_eq!(format_swing_percent(12.0), "50%");
    assert_eq!(format_swing_percent(99.0), "75%");
    assert_eq!(format_timing_percent(f32::NAN), "0%");
    assert_eq!(format_timing_percent(-0.2), "0%");
    assert_eq!(format_timing_percent(1.5), "100%");
}

#[test]
fn non_finite_inputs_and_tiny_viewport_remain_safe() {
    let tiny = Rect::new(f32::NAN, f32::NEG_INFINITY, 12.0, 12.0);
    let layout = GrooveTemplateLayout::compute(tiny);
    assert!(rect_is_finite(layout.root_rect));
    assert!(layout.root_rect.size.x >= MIN_VIEW_WIDTH_PX);
    assert!(layout.root_rect.size.y >= MIN_VIEW_HEIGHT_PX);

    let mut state = GrooveTemplateState::default();
    let cmds = build_groove_template_commands(tiny, DawThemeId::HighContrast, &state);
    assert!(!cmds.is_empty());
    assert_commands_finite_and_clean(&cmds);

    assert_eq!(GrooveTemplateView::hit_test(default_rect(), [-10.0, -10.0]), None);
    assert_eq!(GrooveTemplateView::hit_test(default_rect(), [f32::NAN, 20.0]), None);
    assert_eq!(GrooveTemplateView::hit_test(default_rect(), [20.0, f32::INFINITY]), None);

    state.drag_target = GrooveDragTarget::SwingSlider;
    let moved = GrooveTemplateView::handle_pointer_move(default_rect(), [f32::NAN, 20.0], &mut state);
    assert!(moved.is_empty());
    GrooveTemplateView::handle_pointer_up(&mut state);
    assert_eq!(state.drag_target, GrooveDragTarget::None);
}

#[test]
fn simplified_chinese_copy_has_no_ascii_or_dev_leaks() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(has_cjk(entry), "missing CJK characters in: {entry}");
        assert!(
            entry.chars().all(|ch| !ch.is_ascii_alphabetic()),
            "ascii letter found in: {entry}"
        );
        assert_no_leaked_dev_copy(entry);
    }

    let grids = [
        GrooveGrid::Eighth,
        GrooveGrid::Sixteenth,
        GrooveGrid::SixteenthTriplet,
        GrooveGrid::ThirtySecond,
    ];
    for idx in 0..grids.len() {
        let label = groove_grid_label(grids[idx]);
        assert!(has_cjk(label));
        assert!(label.chars().all(|ch| !ch.is_ascii_alphabetic()));
        for other in (idx + 1)..grids.len() {
            assert_ne!(label, groove_grid_label(grids[other]));
        }
    }

    for idx in 0..GroovePresetId::ALL.len() {
        let label = GroovePresetId::ALL[idx].label();
        assert!(has_cjk(label));
        assert!(label.chars().all(|ch| !ch.is_ascii_alphabetic()));
        for other in (idx + 1)..GroovePresetId::ALL.len() {
            assert_ne!(label, GroovePresetId::ALL[other].label());
        }
    }

    assert_no_leaked_dev_copy(COPY_STATUS_STEP_DRAG);
    assert_eq!(format_step_offset_badge(0, 18), "第1步 延迟+18");
    assert_eq!(format_step_offset_badge(1, -12), "第2步 提前-12");
    assert_eq!(format_step_offset_badge(15, 0), "第16步 准拍0");
}

#[test]
fn suite_and_module_sources_satisfy_redlines() {
    let sources = [
        include_str!("groove_template_ui_suite.rs"),
        include_str!("../src/views/groove_template_ui/mod.rs"),
        include_str!("../src/views/groove_template_ui/copy.rs"),
        include_str!("../src/views/groove_template_ui/tests.rs"),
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
