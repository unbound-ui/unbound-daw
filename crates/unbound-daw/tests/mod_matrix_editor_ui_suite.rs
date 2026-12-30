#[path = "../src/views/mod_matrix_editor_ui/mod.rs"]
mod mod_matrix_editor_ui_impl;

mod views {
    pub mod studio_theme {
        pub use unbound_daw::views::studio_theme::palette;
        pub use unbound_daw::views::studio_theme::ssot;
    }

    pub use super::mod_matrix_editor_ui_impl as mod_matrix_editor_ui;
}

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use views::mod_matrix_editor_ui::copy::{
    COPY_BTN_CLEAR_ALL, COPY_BTN_DELETE, COPY_BTN_INVERT, COPY_BTN_INVERTED, COPY_BTN_NEXT_PAGE,
    COPY_BTN_PREV_PAGE, COPY_BTN_RESET_DEFAULT, COPY_COL_ACTIONS, COPY_COL_CURVE, COPY_COL_DEPTH,
    COPY_COL_ENABLE, COPY_COL_POLARITY, COPY_COL_SLOT, COPY_COL_SOURCE, COPY_COL_TARGET,
    COPY_EMPTY_HINT, COPY_EMPTY_TITLE, COPY_FILTER_ACTIVE, COPY_FILTER_ALL, COPY_FILTER_MUTED,
    COPY_FOOTER_RANGE_MINUS, COPY_FOOTER_RANGE_PLUS, COPY_FOOTER_RANGE_ZERO, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_STATE_ENABLED, COPY_STATE_MUTED, COPY_THEME_DARK,
    COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT, COPY_THEME_WARM, UI_COPY_CATALOG,
    format_budget_readout, format_page_indicator, format_signed_depth_percent, format_slot_number,
    format_source_label, format_summary_counts,
};
use views::mod_matrix_editor_ui::{
    MAX_MOD_MATRIX_SLOTS, MIN_VIEWPORT_HEIGHT, MIN_VIEWPORT_WIDTH,
    MOD_MATRIX_EDITOR_MAX_PRIMITIVES, MOD_MATRIX_PAGE_SIZE, ModCurveShape, ModMatrixHitRegion,
    ModMatrixHitTarget, ModMatrixSlotSnapshot, ModMatrixViewSnapshot, ModPolarity, ModSlotFilter,
    ModSourceKind, build_sample_snapshot, depth_from_bar_point, hit_test, rect_contains,
    render_mod_matrix_editor, sanitize_depth, sanitize_viewport, theme_label,
};
use views::studio_theme::ssot::DawThemeId;

fn center_of(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn is_token_color(color: &Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
}

fn all_commands_use_theme_tokens(commands: &[Draw2dCommand]) -> bool {
    commands.iter().all(|cmd| match cmd {
        Draw2dCommand::Rect { fill, stroke, .. }
        | Draw2dCommand::RoundedRect { fill, stroke, .. }
        | Draw2dCommand::Circle { fill, stroke, .. } => {
            is_token_color(fill) && is_token_color(stroke)
        }
        Draw2dCommand::Line { color, .. }
        | Draw2dCommand::Polyline { color, .. }
        | Draw2dCommand::Glyph { color, .. }
        | Draw2dCommand::Text { color, .. } => is_token_color(color),
        Draw2dCommand::FillPolygon { .. }
        | Draw2dCommand::GradientRect { .. }
        | Draw2dCommand::CheckerboardRect { .. }
        | Draw2dCommand::SolidRectRgba { .. }
        | Draw2dCommand::SolidRectRgbaRadii { .. } => false,
        Draw2dCommand::ExternalImage { .. } | Draw2dCommand::AssetImage { .. } => true,
    })
}

fn collect_texts(commands: &[Draw2dCommand]) -> Vec<String> {
    let mut texts = Vec::new();
    for cmd in commands {
        if let Draw2dCommand::Text { text, .. } = cmd {
            texts.push(text.clone());
        }
    }
    texts
}

fn has_exact_text(texts: &[String], target: &str) -> bool {
    texts.iter().any(|entry| entry == target)
}

fn find_region(
    regions: &[ModMatrixHitRegion],
    target: ModMatrixHitTarget,
) -> Option<&ModMatrixHitRegion> {
    regions.iter().find(|region| region.target == target)
}

#[test]
fn four_themes_render_distinct_token_driven_outputs() {
    let snapshot = build_sample_snapshot(MAX_MOD_MATRIX_SLOTS);
    let viewports = [Vec2::new(1280.0, 720.0), Vec2::new(960.0, 540.0)];
    let theme_labels = [
        (DawThemeId::Dark, COPY_THEME_DARK),
        (DawThemeId::Light, COPY_THEME_LIGHT),
        (DawThemeId::WarmAnalog, COPY_THEME_WARM),
        (DawThemeId::HighContrast, COPY_THEME_HIGH_CONTRAST),
    ];

    for (theme_id, label) in theme_labels {
        assert_eq!(theme_label(theme_id), label);
        assert!(contains_cjk(label));
    }

    for viewport in viewports {
        let mut by_theme = Vec::with_capacity(DawThemeId::ALL.len());
        for theme_id in DawThemeId::ALL {
            let output = render_mod_matrix_editor(&snapshot, viewport, theme_id);
            assert_eq!(output.theme_id, theme_id);
            assert_eq!(output.primitive_count, output.commands.len());
            assert!(output.primitive_count > 0);
            assert!(output.primitive_count <= MOD_MATRIX_EDITOR_MAX_PRIMITIVES);
            assert!(all_commands_use_theme_tokens(&output.commands));
            let texts = collect_texts(&output.commands);
            assert!(has_exact_text(&texts, theme_label(theme_id)));
            by_theme.push(output.commands);
        }

        assert_eq!(by_theme.len(), 4);
        for i in 0..by_theme.len() {
            for j in (i + 1)..by_theme.len() {
                assert_ne!(by_theme[i], by_theme[j]);
            }
        }
    }
}

#[test]
fn primitive_budget_holds_across_empty_full_and_edge_viewports() {
    assert_eq!(MOD_MATRIX_EDITOR_MAX_PRIMITIVES, 1150);

    let empty = ModMatrixViewSnapshot::default();
    let full = build_sample_snapshot(MAX_MOD_MATRIX_SLOTS);
    let mut overflow = build_sample_snapshot(MAX_MOD_MATRIX_SLOTS);
    for extra in 0..16 {
        overflow.slots.push(ModMatrixSlotSnapshot {
            slot_id: (MAX_MOD_MATRIX_SLOTS + extra + 1) as u32,
            source_kind: ModSourceKind::Lfo,
            source_index: 0,
            target_label: "滤波截止".to_string(),
            depth: 0.5,
            polarity: ModPolarity::Bipolar,
            curve: ModCurveShape::Linear,
            muted: false,
            inverted: false,
            live_value: 0.25,
        });
    }

    let viewports = [
        Vec2::new(1920.0, 1080.0),
        Vec2::new(1280.0, 720.0),
        Vec2::new(960.0, 540.0),
        Vec2::new(320.0, 240.0),
        Vec2::new(f32::NAN, -50.0),
    ];

    for snapshot in [&empty, &full, &overflow] {
        for theme_id in DawThemeId::ALL {
            for viewport in viewports {
                let output = render_mod_matrix_editor(snapshot, viewport, theme_id);
                assert_eq!(output.primitive_count, output.commands.len());
                assert!(output.primitive_count <= MOD_MATRIX_EDITOR_MAX_PRIMITIVES);
                assert!(output.visible_slot_count <= MOD_MATRIX_PAGE_SIZE);
                assert!(all_commands_use_theme_tokens(&output.commands));
            }
        }
    }

    let full_output = render_mod_matrix_editor(&full, Vec2::new(1280.0, 720.0), DawThemeId::Dark);
    let full_texts = collect_texts(&full_output.commands);
    assert!(full_texts.iter().any(|entry| {
        entry.starts_with("图元 ")
            && entry.ends_with(&format!("/{MOD_MATRIX_EDITOR_MAX_PRIMITIVES}"))
    }));
}

#[test]
fn pagination_and_filtering_cover_boundaries_and_empty_states() {
    let mut snapshot = build_sample_snapshot(MAX_MOD_MATRIX_SLOTS);
    assert_eq!(snapshot.active_count(), 51);
    assert_eq!(snapshot.muted_count(), 13);
    assert_eq!(snapshot.total_pages(), 8);

    snapshot.page_index = 0;
    let first = render_mod_matrix_editor(&snapshot, Vec2::new(1280.0, 720.0), DawThemeId::Dark);
    assert_eq!(first.visible_slot_count, MOD_MATRIX_PAGE_SIZE);
    assert_eq!(first.page_index, 0);
    assert_eq!(first.total_pages, 8);
    assert!(find_region(&first.hit_regions, ModMatrixHitTarget::SlotRow(1)).is_some());
    assert!(find_region(&first.hit_regions, ModMatrixHitTarget::SlotRow(8)).is_some());
    assert!(find_region(&first.hit_regions, ModMatrixHitTarget::SlotRow(9)).is_none());
    assert!(has_exact_text(
        &collect_texts(&first.commands),
        &format_page_indicator(0, 8)
    ));

    snapshot.page_index = 999;
    let clamped = render_mod_matrix_editor(&snapshot, Vec2::new(1280.0, 720.0), DawThemeId::Dark);
    assert_eq!(clamped.page_index, 7);
    assert_eq!(clamped.visible_slot_count, MOD_MATRIX_PAGE_SIZE);
    assert!(find_region(&clamped.hit_regions, ModMatrixHitTarget::SlotRow(57)).is_some());
    assert!(find_region(&clamped.hit_regions, ModMatrixHitTarget::SlotRow(64)).is_some());
    assert!(find_region(&clamped.hit_regions, ModMatrixHitTarget::SlotRow(1)).is_none());

    snapshot.filter = ModSlotFilter::ActiveOnly;
    snapshot.page_index = 6;
    let active_last =
        render_mod_matrix_editor(&snapshot, Vec2::new(1280.0, 720.0), DawThemeId::Light);
    assert_eq!(active_last.active_count, 51);
    assert_eq!(active_last.muted_count, 13);
    assert_eq!(active_last.total_pages, 7);
    assert_eq!(active_last.page_index, 6);
    assert_eq!(active_last.visible_slot_count, 3);
    assert!(has_exact_text(
        &collect_texts(&active_last.commands),
        &format_page_indicator(6, 7)
    ));
    for slot in snapshot.slots.iter().filter(|entry| entry.muted) {
        assert!(
            find_region(
                &active_last.hit_regions,
                ModMatrixHitTarget::SlotRow(slot.slot_id)
            )
            .is_none()
        );
    }

    snapshot.filter = ModSlotFilter::MutedOnly;
    snapshot.page_index = 1;
    let muted_last =
        render_mod_matrix_editor(&snapshot, Vec2::new(1280.0, 720.0), DawThemeId::WarmAnalog);
    assert_eq!(muted_last.total_pages, 2);
    assert_eq!(muted_last.page_index, 1);
    assert_eq!(muted_last.visible_slot_count, 5);
    for slot in snapshot.slots.iter().filter(|entry| !entry.muted) {
        assert!(
            find_region(
                &muted_last.hit_regions,
                ModMatrixHitTarget::SlotRow(slot.slot_id)
            )
            .is_none()
        );
    }

    let mut all_active = build_sample_snapshot(4);
    for slot in &mut all_active.slots {
        slot.muted = false;
    }
    all_active.filter = ModSlotFilter::MutedOnly;
    let empty_filtered = render_mod_matrix_editor(
        &all_active,
        Vec2::new(1280.0, 720.0),
        DawThemeId::HighContrast,
    );
    assert_eq!(empty_filtered.visible_slot_count, 0);
    assert_eq!(empty_filtered.total_pages, 1);
    assert_eq!(empty_filtered.page_index, 0);
    let empty_texts = collect_texts(&empty_filtered.commands);
    assert!(has_exact_text(&empty_texts, COPY_EMPTY_TITLE));
    assert!(has_exact_text(&empty_texts, COPY_EMPTY_HINT));
}

#[test]
fn hit_testing_and_geometry_helpers_validate_controls_and_edges() {
    let snapshot = build_sample_snapshot(4);
    let output = render_mod_matrix_editor(
        &snapshot,
        Vec2::new(1280.0, 720.0),
        DawThemeId::HighContrast,
    );

    let global_targets = [
        ModMatrixHitTarget::FilterTab(ModSlotFilter::All),
        ModMatrixHitTarget::FilterTab(ModSlotFilter::ActiveOnly),
        ModMatrixHitTarget::FilterTab(ModSlotFilter::MutedOnly),
        ModMatrixHitTarget::ClearAll,
        ModMatrixHitTarget::ResetDefault,
        ModMatrixHitTarget::PrevPage,
        ModMatrixHitTarget::NextPage,
    ];
    for target in global_targets {
        let region = find_region(&output.hit_regions, target);
        assert!(region.is_some());
        if let Some(hit_region) = region {
            assert_eq!(
                hit_test(&output.hit_regions, center_of(hit_region.rect)),
                Some(target)
            );
        }
    }

    for slot_id in 1..=4 {
        let row_region = find_region(&output.hit_regions, ModMatrixHitTarget::SlotRow(slot_id));
        assert!(row_region.is_some());
        let row_actions = [
            ModMatrixHitTarget::ToggleMute(slot_id),
            ModMatrixHitTarget::SourcePicker(slot_id),
            ModMatrixHitTarget::TargetPicker(slot_id),
            ModMatrixHitTarget::DepthBar(slot_id),
            ModMatrixHitTarget::TogglePolarity(slot_id),
            ModMatrixHitTarget::CycleCurve(slot_id),
            ModMatrixHitTarget::ToggleInvert(slot_id),
            ModMatrixHitTarget::RemoveSlot(slot_id),
        ];
        for target in row_actions {
            let found = find_region(&output.hit_regions, target);
            assert!(found.is_some());
            if let (Some(row), Some(region)) = (row_region, found) {
                assert!(rect_contains(row.rect, center_of(region.rect)));
                assert_eq!(
                    hit_test(&output.hit_regions, center_of(region.rect)),
                    Some(target)
                );
            }
        }
    }

    assert_eq!(hit_test(&output.hit_regions, Vec2::new(-1.0, -1.0)), None);
    assert_eq!(
        hit_test(&output.hit_regions, Vec2::new(5000.0, 5000.0)),
        None
    );
    assert_eq!(
        hit_test(&output.hit_regions, Vec2::new(f32::NAN, 10.0)),
        None
    );
    assert_eq!(
        hit_test(&output.hit_regions, Vec2::new(10.0, f32::INFINITY)),
        None
    );
    assert_eq!(
        hit_test(&output.hit_regions, Vec2::new(f32::NEG_INFINITY, 10.0)),
        None
    );

    let box_rect = Rect::new(10.0, 20.0, 100.0, 40.0);
    assert!(rect_contains(box_rect, Vec2::new(10.0, 20.0)));
    assert!(rect_contains(box_rect, Vec2::new(110.0, 60.0)));
    assert!(!rect_contains(box_rect, Vec2::new(9.9, 20.0)));
    assert!(!rect_contains(box_rect, Vec2::new(110.1, 60.0)));

    let bar = Rect::new(100.0, 10.0, 200.0, 20.0);
    assert_eq!(depth_from_bar_point(bar, 100.0), Some(-1.0));
    assert_eq!(depth_from_bar_point(bar, 200.0), Some(0.0));
    assert_eq!(depth_from_bar_point(bar, 300.0), Some(1.0));
    assert_eq!(depth_from_bar_point(bar, 20.0), Some(-1.0));
    assert_eq!(depth_from_bar_point(bar, 400.0), Some(1.0));
    assert_eq!(depth_from_bar_point(bar, f32::NAN), None);
    assert_eq!(depth_from_bar_point(bar, f32::INFINITY), None);
    assert_eq!(
        depth_from_bar_point(Rect::new(0.0, 0.0, 0.0, 10.0), 0.0),
        None
    );

    assert_eq!(sanitize_depth(f32::NAN), 0.0);
    assert_eq!(sanitize_depth(f32::INFINITY), 0.0);
    assert_eq!(sanitize_depth(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_depth(1.0e-25), 0.0);
    assert_eq!(sanitize_depth(1.8), 1.0);
    assert_eq!(sanitize_depth(-1.8), -1.0);
    assert_eq!(
        sanitize_viewport(Vec2::new(10.0, 10.0)),
        Vec2::new(MIN_VIEWPORT_WIDTH, MIN_VIEWPORT_HEIGHT)
    );

    let sample_slot = ModMatrixSlotSnapshot {
        slot_id: 7,
        source_kind: ModSourceKind::Envelope,
        source_index: 1,
        target_label: "音高偏移".to_string(),
        depth: 0.65,
        polarity: ModPolarity::Bipolar,
        curve: ModCurveShape::SCurve,
        muted: false,
        inverted: true,
        live_value: 0.3,
    };
    assert_eq!(sample_slot.effective_depth(), -0.65);
}

#[test]
fn simplified_chinese_copy_and_rendered_labels_are_complete() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(contains_cjk(entry));
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
    }

    for kind in ModSourceKind::ALL {
        assert!(UI_COPY_CATALOG.contains(&kind.label()));
    }
    for curve in ModCurveShape::ALL {
        assert!(UI_COPY_CATALOG.contains(&curve.label()));
    }
    for filter in ModSlotFilter::ALL {
        assert!(UI_COPY_CATALOG.contains(&filter.label()));
    }
    for polarity in [ModPolarity::Unipolar, ModPolarity::Bipolar] {
        assert!(UI_COPY_CATALOG.contains(&polarity.label()));
    }
    for theme_id in DawThemeId::ALL {
        assert!(UI_COPY_CATALOG.contains(&theme_label(theme_id)));
    }

    let snapshot = build_sample_snapshot(MAX_MOD_MATRIX_SLOTS);
    let output = render_mod_matrix_editor(&snapshot, Vec2::new(1280.0, 720.0), DawThemeId::Dark);
    let texts = collect_texts(&output.commands);

    let required_texts = [
        COPY_PANEL_TITLE,
        COPY_PANEL_SUBTITLE,
        COPY_FILTER_ALL,
        COPY_FILTER_ACTIVE,
        COPY_FILTER_MUTED,
        COPY_BTN_PREV_PAGE,
        COPY_BTN_NEXT_PAGE,
        COPY_BTN_CLEAR_ALL,
        COPY_BTN_RESET_DEFAULT,
        COPY_COL_SLOT,
        COPY_COL_ENABLE,
        COPY_COL_SOURCE,
        COPY_COL_TARGET,
        COPY_COL_DEPTH,
        COPY_COL_POLARITY,
        COPY_COL_CURVE,
        COPY_COL_ACTIONS,
        COPY_STATE_ENABLED,
        COPY_STATE_MUTED,
        COPY_BTN_INVERT,
        COPY_BTN_INVERTED,
        COPY_BTN_DELETE,
    ];
    for target in required_texts {
        assert!(has_exact_text(&texts, target), "缺少文案: {target}");
    }

    let legend =
        format!("{COPY_FOOTER_RANGE_MINUS} · {COPY_FOOTER_RANGE_ZERO} · {COPY_FOOTER_RANGE_PLUS}");
    assert!(has_exact_text(&texts, &legend));
    assert!(has_exact_text(&texts, &format_summary_counts(51, 13, 64)));
    assert_eq!(format_slot_number(3), "槽03");
    assert_eq!(format_signed_depth_percent(0.42), "+42%");
    assert_eq!(format_signed_depth_percent(-0.35), "-35%");
    assert_eq!(format_signed_depth_percent(0.0), "0%");
    assert_eq!(format_page_indicator(0, 0), "第 1/1 页");
    assert_eq!(format_budget_readout(200, 1150), "图元 200/1150");
    assert_eq!(format_source_label("低频振荡", 0), "低频振荡 1");

    for entry in &texts {
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn integration_suite_and_module_respect_redlines() {
    let files = [
        (
            "mod_matrix_editor_ui_suite.rs",
            include_str!("mod_matrix_editor_ui_suite.rs"),
        ),
        (
            "mod.rs",
            include_str!("../src/views/mod_matrix_editor_ui/mod.rs"),
        ),
        (
            "copy.rs",
            include_str!("../src/views/mod_matrix_editor_ui/copy.rs"),
        ),
    ];
    let forbidden = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("pan", "ic!"),
        concat!("Draw2dColor", "::Rgba"),
    ];
    for (name, content) in files {
        for needle in forbidden {
            assert!(!content.contains(needle), "{name} 包含禁用符号 {needle}");
        }
    }
}
