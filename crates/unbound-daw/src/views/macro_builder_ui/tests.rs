use unbound_ui::math::{Rect, Vec2};

use crate::views::macro_builder_ui::copy::UI_COPY_CATALOG;
use crate::views::macro_builder_ui::{
    MACRO_BUILDER_PRIMITIVE_BUDGET, MacroBuilderColors, MacroBuilderHit, MacroBuilderLayout,
    MacroBuilderScope, MacroBuilderViewSnapshot, MacroGuardBadge, MacroStepItem, MacroSummaryItem,
    render_macro_builder,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn center_of(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn ui_copy_catalog_is_non_empty_and_simplified_chinese_only() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn all_four_themes_drive_distinct_tokens_and_pass_contrast() {
    let mut canvas_bgs = Vec::new();
    for theme in DawThemeId::ALL {
        let colors = MacroBuilderColors::for_theme(theme);
        assert_eq!(colors.theme_id, theme);
        assert!(colors.audit_contrast());
        canvas_bgs.push(colors.canvas_bg);
    }
    assert_eq!(canvas_bgs.len(), 4);
    assert!(canvas_bgs[0] != canvas_bgs[1] || canvas_bgs[0] != canvas_bgs[2]);
}

#[test]
fn empty_snapshot_renders_within_budget() {
    let snapshot = MacroBuilderViewSnapshot::empty(DawThemeId::Dark);
    let bounds = Rect::new(0.0, 0.0, 960.0, 640.0);
    let mut draw = Vec::new();
    let (layout, report) = render_macro_builder(&mut draw, bounds, &snapshot);

    assert!(layout.macro_items.is_empty());
    assert!(layout.step_cards.is_empty());
    assert_eq!(draw.len(), report.total_primitives);
    assert!(report.total_primitives <= MACRO_BUILDER_PRIMITIVE_BUDGET);
    assert_eq!(
        layout.hit_test(center_of(layout.add_step_rect)),
        Some(MacroBuilderHit::AddStepButton)
    );
}

#[test]
fn default_snapshot_renders_across_all_themes_within_budget() {
    let bounds = Rect::new(0.0, 0.0, 1024.0, 720.0);
    for theme in DawThemeId::ALL {
        let mut snapshot = MacroBuilderViewSnapshot::default();
        snapshot.theme_id = theme;
        let mut draw = Vec::new();
        let (layout, report) = render_macro_builder(&mut draw, bounds, &snapshot);

        assert_eq!(layout.macro_items.len(), 2);
        assert_eq!(layout.step_cards.len(), 3);
        assert_eq!(draw.len(), report.total_primitives);
        assert!(report.total_primitives <= MACRO_BUILDER_PRIMITIVE_BUDGET);
    }
}

#[test]
fn max_capacity_snapshot_stays_within_primitive_budget() {
    let mut snapshot = MacroBuilderViewSnapshot::empty(DawThemeId::WarmAnalog);
    for idx in 0..20usize {
        snapshot.macros.push(MacroSummaryItem {
            macro_id: format!("m-{idx}"),
            name: format!("宏命令 {idx}"),
            scope: MacroBuilderScope::Global,
            enabled: idx % 2 == 0,
            step_count: 24,
            guard_count: 4,
            warning_count: idx % 3,
        });
    }
    for idx in 0..24usize {
        snapshot.steps.push(MacroStepItem {
            step_id: format!("s-{idx}"),
            label: format!("步骤 {idx}"),
            command_id: format!("cmd.action_{idx}"),
            param_summary: format!("值: {idx}"),
            enabled: idx % 2 == 0,
            continue_on_error: idx % 3 == 0,
            has_warning: idx % 4 == 0,
            warning_text: "参数需检查".to_string(),
        });
    }
    snapshot.guards = vec![
        MacroGuardBadge::RequiresSelection,
        MacroGuardBadge::RequiresStoppedTransport,
        MacroGuardBadge::RequiresTrackCountAtLeast(2),
        MacroGuardBadge::RequiresScope(MacroBuilderScope::Mixer),
    ];
    snapshot.validation_messages.push("发现重入风险".to_string());

    let bounds = Rect::new(0.0, 0.0, 1280.0, 1400.0);
    let mut draw = Vec::new();
    let (_layout, report) = render_macro_builder(&mut draw, bounds, &snapshot);

    assert_eq!(draw.len(), report.total_primitives);
    assert!(report.total_primitives <= MACRO_BUILDER_PRIMITIVE_BUDGET);
}

#[test]
fn step_toggle_and_reorder_update_state_and_selection() {
    let mut snapshot = MacroBuilderViewSnapshot::default();
    assert!(snapshot.steps[0].enabled);
    assert_eq!(snapshot.toggle_step_enabled(0), Some(false));
    assert!(!snapshot.steps[0].enabled);
    assert_eq!(snapshot.toggle_step_enabled(99), None);

    assert!(!snapshot.move_step_up(0));
    assert!(!snapshot.move_step_down(snapshot.steps.len() - 1));

    let first_id = snapshot.steps[0].step_id.clone();
    let second_id = snapshot.steps[1].step_id.clone();
    assert!(snapshot.move_step_down(0));
    assert_eq!(snapshot.steps[0].step_id, second_id);
    assert_eq!(snapshot.steps[1].step_id, first_id);
    assert_eq!(snapshot.selected_step_index, Some(1));

    assert!(snapshot.move_step_up(1));
    assert_eq!(snapshot.steps[0].step_id, first_id);
    assert_eq!(snapshot.selected_step_index, Some(0));
}

#[test]
fn hit_testing_distinguishes_all_interactive_regions() {
    let snapshot = MacroBuilderViewSnapshot::default();
    let bounds = Rect::new(0.0, 0.0, 1024.0, 720.0);
    let layout = MacroBuilderLayout::compute(bounds, &snapshot);

    let first_card = layout.step_cards[0];
    assert_eq!(
        layout.hit_test(center_of(first_card.toggle_rect)),
        Some(MacroBuilderHit::StepToggle(0))
    );
    assert_eq!(
        layout.hit_test(center_of(first_card.move_up_rect)),
        Some(MacroBuilderHit::StepMoveUp(0))
    );
    assert_eq!(
        layout.hit_test(center_of(first_card.move_down_rect)),
        Some(MacroBuilderHit::StepMoveDown(0))
    );
    assert_eq!(
        layout.hit_test(center_of(first_card.delete_rect)),
        Some(MacroBuilderHit::StepDelete(0))
    );
    assert_eq!(
        layout.hit_test(Vec2::new(
            first_card.card_rect.origin.x + 12.0,
            first_card.card_rect.origin.y + 12.0,
        )),
        Some(MacroBuilderHit::StepCard(0))
    );

    let first_macro = layout.macro_items[0];
    assert_eq!(
        layout.hit_test(center_of(first_macro.toggle_rect)),
        Some(MacroBuilderHit::MacroToggle(0))
    );
    assert_eq!(
        layout.hit_test(Vec2::new(
            first_macro.row_rect.origin.x + 10.0,
            first_macro.row_rect.origin.y + 10.0,
        )),
        Some(MacroBuilderHit::MacroListItem(0))
    );

    assert_eq!(
        layout.hit_test(center_of(layout.add_step_rect)),
        Some(MacroBuilderHit::AddStepButton)
    );
    assert_eq!(layout.hit_test(Vec2::new(-10.0, -10.0)), None);
    assert_eq!(layout.hit_test(Vec2::new(f32::NAN, 10.0)), None);
}

#[test]
fn degenerate_bounds_render_safely_without_panic() {
    let snapshot = MacroBuilderViewSnapshot::default();
    let degenerate = Rect::new(f32::NAN, -5.0, 0.0, -10.0);
    let mut draw = Vec::new();
    let (layout, report) = render_macro_builder(&mut draw, degenerate, &snapshot);

    assert!(layout.step_cards.is_empty());
    assert!(layout.macro_items.is_empty());
    assert_eq!(report.total_primitives, 0);
    assert!(draw.is_empty());
}
