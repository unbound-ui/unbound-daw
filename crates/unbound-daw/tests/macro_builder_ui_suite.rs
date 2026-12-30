use std::collections::BTreeSet;

use unbound_daw::views::studio_theme::contrast::contrast_ratio;
use unbound_daw::views::studio_theme::palette::Rgba8;
use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

mod views {
    pub mod studio_theme {
        pub use unbound_daw::views::studio_theme::contrast;
        pub use unbound_daw::views::studio_theme::palette;
        pub use unbound_daw::views::studio_theme::ssot;
    }

    #[path = "../src/views/macro_builder_ui/mod.rs"]
    pub mod macro_builder_ui;
}

use views::macro_builder_ui::copy::{
    COPY_ADD_STEP, COPY_EMPTY_MACROS, COPY_EMPTY_STEPS, COPY_GUARD_SCOPE, COPY_GUARD_SELECTION,
    COPY_GUARD_STOPPED, COPY_GUARD_TRACK_COUNT, COPY_GUARDS_TITLE, COPY_SIDEBAR_TITLE,
    COPY_STEPS_TITLE, COPY_VALIDATION_OK, COPY_VIEW_TITLE, UI_COPY_CATALOG, format_guard_count_zh,
    format_step_count_zh, format_step_index_zh, format_validation_count_zh, theme_name_zh,
};
use views::macro_builder_ui::{
    MACRO_BUILDER_PRIMITIVE_BUDGET, MAX_VISIBLE_MACROS, MAX_VISIBLE_STEPS, MacroBuilderColors,
    MacroBuilderHit, MacroBuilderLayout, MacroBuilderScope, MacroBuilderViewSnapshot,
    MacroGuardBadge, MacroStepItem, MacroSummaryItem, render_macro_builder,
};

fn center_of(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn rgba_key(color: Rgba8) -> (u8, u8, u8, u8) {
    (color.r, color.g, color.b, color.a)
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn make_max_capacity_snapshot(theme_id: DawThemeId) -> MacroBuilderViewSnapshot {
    let mut snapshot = MacroBuilderViewSnapshot::empty(theme_id);
    for idx in 0..20usize {
        snapshot.macros.push(MacroSummaryItem {
            macro_id: format!("macro-{idx}"),
            name: format!("宏命令 {idx}"),
            scope: match idx % 6 {
                0 => MacroBuilderScope::Global,
                1 => MacroBuilderScope::Arrange,
                2 => MacroBuilderScope::Mixer,
                3 => MacroBuilderScope::PianoRoll,
                4 => MacroBuilderScope::Transport,
                _ => MacroBuilderScope::Studio,
            },
            enabled: idx % 2 == 0,
            step_count: 24,
            guard_count: 4,
            warning_count: idx % 3,
        });
    }
    for idx in 0..24usize {
        snapshot.steps.push(MacroStepItem {
            step_id: format!("step-{idx}"),
            label: format!("步骤 {idx}"),
            command_id: format!("cmd.action_{idx}"),
            param_summary: format!("参数: {idx}"),
            enabled: idx % 2 == 0,
            continue_on_error: idx % 3 == 0,
            has_warning: idx % 4 == 0,
            warning_text: if idx % 8 == 0 {
                "参数越界告警".to_string()
            } else {
                String::new()
            },
        });
    }
    snapshot.guards = vec![
        MacroGuardBadge::RequiresSelection,
        MacroGuardBadge::RequiresStoppedTransport,
        MacroGuardBadge::RequiresTrackCountAtLeast(2),
        MacroGuardBadge::RequiresScope(MacroBuilderScope::Mixer),
        MacroGuardBadge::RequiresTrackCountAtLeast(8),
        MacroGuardBadge::RequiresScope(MacroBuilderScope::PianoRoll),
    ];
    snapshot.validation_messages = vec![
        "发现重入风险".to_string(),
        "步骤参数待校验".to_string(),
        "守卫条件冲突".to_string(),
    ];
    snapshot
}

fn collect_text_commands(commands: &[Draw2dCommand]) -> Vec<&str> {
    let mut texts = Vec::new();
    for command in commands {
        if let Draw2dCommand::Text { text, .. } = command {
            texts.push(text.as_str());
        }
    }
    texts
}

#[test]
fn four_themes_pass_contrast_audit_and_have_distinct_surfaces() {
    assert_eq!(DawThemeId::ALL.len(), 4);
    let mut canvas_bgs = BTreeSet::new();
    let mut panel_bgs = BTreeSet::new();
    let bounds = Rect::new(0.0, 0.0, 1024.0, 720.0);

    for theme in DawThemeId::ALL {
        let colors = MacroBuilderColors::for_theme(theme);
        assert_eq!(colors.theme_id, theme);
        assert!(colors.audit_contrast());

        let min_ratio = theme.min_body_contrast_ratio();
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_ratio);
        let accent_fg = colors.best_readable_text_on(colors.accent_primary);
        assert!(contrast_ratio(accent_fg, colors.accent_primary) >= min_ratio);

        canvas_bgs.insert(rgba_key(colors.canvas_bg));
        panel_bgs.insert(rgba_key(colors.panel_bg));

        let mut snapshot = MacroBuilderViewSnapshot::default();
        snapshot.theme_id = theme;
        let mut draw = Vec::new();
        let (_layout, report) = render_macro_builder(&mut draw, bounds, &snapshot);
        assert_eq!(draw.len(), report.total_primitives);
        assert!(matches!(
            draw.first(),
            Some(Draw2dCommand::Rect { fill, .. }) if *fill == MacroBuilderColors::draw2d(colors.canvas_bg)
        ));
    }

    assert!(canvas_bgs.len() >= 3);
    assert!(panel_bgs.len() >= 3);
}

#[test]
fn primitive_budget_holds_for_empty_default_and_compact_layouts() {
    let empty_snapshot = MacroBuilderViewSnapshot::empty(DawThemeId::Dark);
    let mut empty_draw = Vec::new();
    let (empty_layout, empty_report) = render_macro_builder(
        &mut empty_draw,
        Rect::new(0.0, 0.0, 960.0, 640.0),
        &empty_snapshot,
    );
    assert!(empty_layout.macro_items.is_empty());
    assert!(empty_layout.step_cards.is_empty());
    assert!(empty_report.chrome_primitives > 0);
    assert!(empty_report.sidebar_primitives > 0);
    assert!(empty_report.step_list_primitives > 0);
    assert!(empty_report.status_primitives > 0);
    assert_eq!(
        empty_report.chrome_primitives
            + empty_report.sidebar_primitives
            + empty_report.step_list_primitives
            + empty_report.status_primitives,
        empty_report.total_primitives
    );
    assert_eq!(empty_draw.len(), empty_report.total_primitives);
    assert!(empty_report.total_primitives <= MACRO_BUILDER_PRIMITIVE_BUDGET);

    let bounds = Rect::new(0.0, 0.0, 1024.0, 720.0);
    for theme in DawThemeId::ALL {
        let mut snapshot = MacroBuilderViewSnapshot::default();
        snapshot.theme_id = theme;
        let mut draw = Vec::new();
        let (layout, report) = render_macro_builder(&mut draw, bounds, &snapshot);
        assert_eq!(layout.macro_items.len(), 2);
        assert_eq!(layout.step_cards.len(), 3);
        assert_eq!(
            report.chrome_primitives
                + report.sidebar_primitives
                + report.step_list_primitives
                + report.status_primitives,
            report.total_primitives
        );
        assert_eq!(draw.len(), report.total_primitives);
        assert!(report.total_primitives <= MACRO_BUILDER_PRIMITIVE_BUDGET);
    }

    let compact_snapshot = MacroBuilderViewSnapshot::default();
    let mut compact_draw = Vec::new();
    let (compact_layout, compact_report) = render_macro_builder(
        &mut compact_draw,
        Rect::new(0.0, 0.0, 320.0, 480.0),
        &compact_snapshot,
    );
    assert_eq!(compact_layout.sidebar_rect.size.x, 0.0);
    assert!(compact_layout.macro_items.is_empty());
    assert_eq!(compact_report.sidebar_primitives, 0);
    assert_eq!(compact_draw.len(), compact_report.total_primitives);
    assert!(compact_report.total_primitives <= MACRO_BUILDER_PRIMITIVE_BUDGET);
}

#[test]
fn primitive_budget_holds_at_max_capacity_and_with_scroll_offsets() {
    let bounds = Rect::new(0.0, 0.0, 1280.0, 1400.0);
    for theme in DawThemeId::ALL {
        let snapshot = make_max_capacity_snapshot(theme);
        let expected_step_warnings = snapshot.steps.iter().filter(|step| step.has_warning).count();
        assert_eq!(
            snapshot.total_warning_count(),
            snapshot.validation_messages.len() + expected_step_warnings
        );

        let mut draw = Vec::new();
        let (layout, report) = render_macro_builder(&mut draw, bounds, &snapshot);
        assert!(layout.macro_items.len() <= MAX_VISIBLE_MACROS);
        assert!(layout.step_cards.len() <= MAX_VISIBLE_STEPS);
        assert_eq!(draw.len(), report.total_primitives);
        assert!(report.total_primitives <= MACRO_BUILDER_PRIMITIVE_BUDGET);
    }

    let mut scrolled = make_max_capacity_snapshot(DawThemeId::WarmAnalog);
    scrolled.macro_scroll_offset = 5;
    scrolled.step_scroll_offset = 8;
    let mut draw = Vec::new();
    let (layout, report) = render_macro_builder(&mut draw, bounds, &scrolled);
    assert_eq!(layout.macro_items.first().map(|item| item.macro_index), Some(5));
    assert_eq!(layout.step_cards.first().map(|card| card.step_index), Some(8));
    assert_eq!(draw.len(), report.total_primitives);
    assert!(report.total_primitives <= MACRO_BUILDER_PRIMITIVE_BUDGET);
}

#[test]
fn degenerate_bounds_render_safely_with_zero_primitives() {
    let snapshot = MacroBuilderViewSnapshot::default();
    let cases = [
        Rect::new(f32::NAN, -5.0, 0.0, -10.0),
        Rect::new(0.0, 0.0, 0.0, 0.0),
        Rect::new(f32::INFINITY, 0.0, f32::NEG_INFINITY, 100.0),
    ];

    for bounds in cases {
        let mut draw = Vec::new();
        let (layout, report) = render_macro_builder(&mut draw, bounds, &snapshot);
        assert!(layout.macro_items.is_empty());
        assert!(layout.step_cards.is_empty());
        assert_eq!(report.total_primitives, 0);
        assert!(draw.is_empty());
        assert_eq!(layout.hit_test(Vec2::new(0.0, 0.0)), None);
    }
}

#[test]
fn toggle_enable_disable_and_hit_testing_stay_consistent() {
    let mut snapshot = MacroBuilderViewSnapshot::default();
    let bounds = Rect::new(0.0, 0.0, 1024.0, 720.0);

    assert!(snapshot.select_macro(1));
    assert_eq!(snapshot.selected_macro_index, 1);
    assert!(!snapshot.select_macro(99));
    assert_eq!(snapshot.toggle_macro_enabled(0), Some(false));
    assert!(!snapshot.macros[0].enabled);
    assert_eq!(snapshot.toggle_macro_enabled(0), Some(true));
    assert!(snapshot.macros[0].enabled);
    assert_eq!(snapshot.toggle_macro_enabled(99), None);

    assert!(snapshot.select_step(2));
    assert_eq!(snapshot.selected_step_index, Some(2));
    assert!(!snapshot.select_step(99));
    assert_eq!(snapshot.toggle_step_enabled(0), Some(false));
    assert!(!snapshot.steps[0].enabled);
    assert_eq!(snapshot.toggle_step_enabled(2), Some(true));
    assert!(snapshot.steps[2].enabled);
    assert_eq!(snapshot.toggle_step_enabled(99), None);

    let mut draw = Vec::new();
    let (layout, report) = render_macro_builder(&mut draw, bounds, &snapshot);
    assert_eq!(draw.len(), report.total_primitives);
    assert!(report.total_primitives <= MACRO_BUILDER_PRIMITIVE_BUDGET);

    assert_eq!(
        layout.hit_test(center_of(layout.add_step_rect)),
        Some(MacroBuilderHit::AddStepButton)
    );

    for card in &layout.step_cards {
        assert_eq!(
            layout.hit_test(center_of(card.toggle_rect)),
            Some(MacroBuilderHit::StepToggle(card.step_index))
        );
        assert_eq!(
            layout.hit_test(center_of(card.move_up_rect)),
            Some(MacroBuilderHit::StepMoveUp(card.step_index))
        );
        assert_eq!(
            layout.hit_test(center_of(card.move_down_rect)),
            Some(MacroBuilderHit::StepMoveDown(card.step_index))
        );
        assert_eq!(
            layout.hit_test(center_of(card.delete_rect)),
            Some(MacroBuilderHit::StepDelete(card.step_index))
        );
        assert_eq!(
            layout.hit_test(Vec2::new(
                card.card_rect.origin.x + 12.0,
                card.card_rect.origin.y + 12.0,
            )),
            Some(MacroBuilderHit::StepCard(card.step_index))
        );
    }

    for item in &layout.macro_items {
        assert_eq!(
            layout.hit_test(center_of(item.toggle_rect)),
            Some(MacroBuilderHit::MacroToggle(item.macro_index))
        );
        assert_eq!(
            layout.hit_test(Vec2::new(
                item.row_rect.origin.x + 10.0,
                item.row_rect.origin.y + 10.0,
            )),
            Some(MacroBuilderHit::MacroListItem(item.macro_index))
        );
    }

    assert_eq!(layout.hit_test(Vec2::new(-1.0, -1.0)), None);
    assert_eq!(layout.hit_test(Vec2::new(2000.0, 2000.0)), None);
    assert_eq!(layout.hit_test(Vec2::new(f32::NAN, 10.0)), None);
    assert_eq!(layout.hit_test(Vec2::new(10.0, f32::INFINITY)), None);
}

#[test]
fn reorder_add_remove_and_scrolled_hit_testing() {
    let mut snapshot = MacroBuilderViewSnapshot::default();
    let id0 = snapshot.steps[0].step_id.clone();
    let id1 = snapshot.steps[1].step_id.clone();
    let id2 = snapshot.steps[2].step_id.clone();

    assert!(!snapshot.move_step_up(0));
    assert!(!snapshot.move_step_up(99));
    assert!(!snapshot.move_step_down(snapshot.steps.len() - 1));

    snapshot.selected_step_index = Some(0);
    assert!(snapshot.move_step_down(0));
    assert_eq!(snapshot.steps[0].step_id, id1);
    assert_eq!(snapshot.steps[1].step_id, id0);
    assert_eq!(snapshot.selected_step_index, Some(1));

    assert!(snapshot.move_step_down(0));
    assert_eq!(snapshot.steps[0].step_id, id0);
    assert_eq!(snapshot.steps[1].step_id, id1);
    assert_eq!(snapshot.selected_step_index, Some(0));

    snapshot.selected_step_index = Some(2);
    assert!(snapshot.move_step_up(2));
    assert_eq!(snapshot.steps[1].step_id, id2);
    assert_eq!(snapshot.steps[2].step_id, id1);
    assert_eq!(snapshot.selected_step_index, Some(1));

    snapshot.add_step(MacroStepItem {
        step_id: "step-4".to_string(),
        label: "导出预览音频".to_string(),
        command_id: "export.preview".to_string(),
        param_summary: "格式: 无损".to_string(),
        enabled: true,
        continue_on_error: false,
        has_warning: false,
        warning_text: String::new(),
    });
    assert_eq!(snapshot.steps.len(), 4);
    assert_eq!(snapshot.selected_step_index, Some(3));

    assert_eq!(snapshot.remove_step(99), None);
    assert!(snapshot.remove_step(3).is_some());
    assert_eq!(snapshot.selected_step_index, Some(2));
    while !snapshot.steps.is_empty() {
        assert!(snapshot.remove_step(0).is_some());
    }
    assert_eq!(snapshot.selected_step_index, None);

    let mut scrolled = make_max_capacity_snapshot(DawThemeId::Light);
    scrolled.macro_scroll_offset = 2;
    scrolled.step_scroll_offset = 3;
    let layout = MacroBuilderLayout::compute(Rect::new(0.0, 0.0, 1024.0, 720.0), &scrolled);
    let first_macro = layout.macro_items[0];
    let first_card = layout.step_cards[0];
    assert_eq!(first_macro.macro_index, 2);
    assert_eq!(first_card.step_index, 3);
    assert_eq!(
        layout.hit_test(center_of(first_macro.toggle_rect)),
        Some(MacroBuilderHit::MacroToggle(2))
    );
    assert_eq!(
        layout.hit_test(Vec2::new(
            first_macro.row_rect.origin.x + 10.0,
            first_macro.row_rect.origin.y + 10.0,
        )),
        Some(MacroBuilderHit::MacroListItem(2))
    );
    assert_eq!(
        layout.hit_test(center_of(first_card.toggle_rect)),
        Some(MacroBuilderHit::StepToggle(3))
    );
    assert_eq!(
        layout.hit_test(center_of(first_card.move_up_rect)),
        Some(MacroBuilderHit::StepMoveUp(3))
    );
    assert_eq!(
        layout.hit_test(center_of(first_card.move_down_rect)),
        Some(MacroBuilderHit::StepMoveDown(3))
    );
    assert_eq!(
        layout.hit_test(center_of(first_card.delete_rect)),
        Some(MacroBuilderHit::StepDelete(3))
    );
    assert_eq!(
        layout.hit_test(Vec2::new(
            first_card.card_rect.origin.x + 12.0,
            first_card.card_rect.origin.y + 12.0,
        )),
        Some(MacroBuilderHit::StepCard(3))
    );
}

#[test]
fn ui_copy_catalog_is_unique_non_empty_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let mut seen = BTreeSet::new();
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert!(contains_cjk(entry));
        assert!(seen.insert(*entry));
    }
}

#[test]
fn theme_scope_guard_and_formatters_emit_simplified_chinese() {
    let mut theme_names = BTreeSet::new();
    for theme in DawThemeId::ALL {
        let name = theme_name_zh(theme);
        assert!(UI_COPY_CATALOG.contains(&name));
        assert!(contains_cjk(name));
        assert!(theme_names.insert(name));
    }

    let scopes = [
        MacroBuilderScope::Global,
        MacroBuilderScope::Arrange,
        MacroBuilderScope::Mixer,
        MacroBuilderScope::PianoRoll,
        MacroBuilderScope::Transport,
        MacroBuilderScope::Studio,
    ];
    let mut scope_names = BTreeSet::new();
    for scope in scopes {
        let label = scope.label_zh();
        assert!(UI_COPY_CATALOG.contains(&label));
        assert!(contains_cjk(label));
        assert!(scope_names.insert(label));
    }

    let guard_sel = MacroGuardBadge::RequiresSelection.label_zh();
    let guard_stop = MacroGuardBadge::RequiresStoppedTransport.label_zh();
    let guard_trk = MacroGuardBadge::RequiresTrackCountAtLeast(4).label_zh();
    let guard_scope = MacroGuardBadge::RequiresScope(MacroBuilderScope::Arrange).label_zh();
    assert_eq!(guard_sel, COPY_GUARD_SELECTION);
    assert_eq!(guard_stop, COPY_GUARD_STOPPED);
    assert!(guard_trk.contains(COPY_GUARD_TRACK_COUNT));
    assert!(guard_trk.contains('4'));
    assert!(guard_scope.contains(COPY_GUARD_SCOPE));
    assert!(guard_scope.contains(MacroBuilderScope::Arrange.label_zh()));

    assert_eq!(format_step_index_zh(0), "第 1 步");
    assert!(contains_cjk(&format_step_index_zh(usize::MAX)));
    assert_eq!(format_step_count_zh(3), "共 3 步");
    assert_eq!(format_validation_count_zh(0), COPY_VALIDATION_OK);
    assert_eq!(format_validation_count_zh(2), "2 项告警");
    assert_eq!(format_guard_count_zh(4), "4 项守卫");

    let empty = MacroBuilderViewSnapshot::empty(DawThemeId::HighContrast);
    let mut empty_draw = Vec::new();
    let _ = render_macro_builder(&mut empty_draw, Rect::new(0.0, 0.0, 960.0, 640.0), &empty);
    let empty_texts = collect_text_commands(&empty_draw);
    assert!(empty_texts.contains(&COPY_VIEW_TITLE));
    assert!(empty_texts.contains(&COPY_SIDEBAR_TITLE));
    assert!(empty_texts.contains(&COPY_ADD_STEP));
    assert!(empty_texts.contains(&COPY_EMPTY_MACROS));
    assert!(empty_texts.contains(&COPY_EMPTY_STEPS));
    assert!(empty_texts.iter().any(|text| text.contains(COPY_STEPS_TITLE)));
    assert!(empty_texts.iter().any(|text| text.contains(COPY_GUARDS_TITLE)));
    assert!(empty_texts.iter().any(|text| text.contains(COPY_VALIDATION_OK)));
}
