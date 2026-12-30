use std::collections::BTreeSet;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::startup_launchpad_ui::copy::UI_COPY_CATALOG;
use crate::views::startup_launchpad_ui::launchpad_cards::LaunchpadHitTarget;
use crate::views::startup_launchpad_ui::render::{
    LaunchpadLayoutMetrics, build_startup_launchpad_commands, hit_test_launchpad,
};
use crate::views::startup_launchpad_ui::state::{
    DemoBootstrapStage, LaunchpadNavSection, MAX_VISIBLE_GALLERY_CARDS,
    STARTUP_LAUNCHPAD_MAX_PRIMITIVES, StartupLaunchpadAction, StartupLaunchpadCommand,
    StartupLaunchpadState, TemplateCategoryFilter,
};
use crate::views::startup_launchpad_ui::theme_bridge::LaunchpadThemeColors;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn rects_overlap(a: Rect, b: Rect) -> bool {
    let a_right = a.origin.x + a.size.x;
    let a_bottom = a.origin.y + a.size.y;
    let b_right = b.origin.x + b.size.x;
    let b_bottom = b.origin.y + b.size.y;
    a.origin.x < b_right && a_right > b.origin.x && a.origin.y < b_bottom && a_bottom > b.origin.y
}

fn rect_inside(inner: Rect, outer: Rect) -> bool {
    inner.origin.x >= outer.origin.x - 0.5
        && inner.origin.y >= outer.origin.y - 0.5
        && inner.origin.x + inner.size.x <= outer.origin.x + outer.size.x + 0.5
        && inner.origin.y + inner.size.y <= outer.origin.y + outer.size.y + 0.5
}

#[test]
fn all_four_themes_render_distinctly_within_primitive_budget() {
    let mut root_fills = BTreeSet::new();
    for theme_id in DawThemeId::ALL {
        let state = StartupLaunchpadState::full_load_benchmark_state(theme_id);
        assert_eq!(state.filtered_templates().len(), MAX_VISIBLE_GALLERY_CARDS);
        let (cmds, hits, stats) =
            build_startup_launchpad_commands(&state, Vec2::new(1920.0, 1080.0), theme_id);
        assert_eq!(cmds.len(), stats.total_primitives);
        assert!(
            stats.total_primitives <= STARTUP_LAUNCHPAD_MAX_PRIMITIVES,
            "theme {:?} exceeded primitive budget: {} > {}",
            theme_id,
            stats.total_primitives,
            STARTUP_LAUNCHPAD_MAX_PRIMITIVES
        );
        assert!(stats.total_primitives >= 120);
        assert!(!hits.is_empty());

        if let Some(Draw2dCommand::RoundedRect { fill, .. }) = cmds.first() {
            root_fills.insert(format!("{:?}", fill));
        }
    }
    assert_eq!(root_fills.len(), 4);
}

#[test]
fn responsive_three_zone_layout_non_overlapping_from_720p_to_4k() {
    let viewports = [
        (1280.0, 720.0, 2usize),
        (1920.0, 1080.0, 3usize),
        (2560.0, 1440.0, 4usize),
        (3840.0, 2160.0, 4usize),
    ];
    for (w, h, expected_cols) in viewports {
        let layout = LaunchpadLayoutMetrics::compute(Rect::new(0.0, 0.0, w, h));
        assert_eq!(layout.gallery_columns, expected_cols);
        assert!(rect_inside(layout.header_rect, layout.root_rect));
        assert!(rect_inside(layout.left_nav_rect, layout.root_rect));
        assert!(rect_inside(layout.center_gallery_rect, layout.root_rect));
        assert!(rect_inside(layout.right_detail_rect, layout.root_rect));
        assert!(!rects_overlap(layout.header_rect, layout.left_nav_rect));
        assert!(!rects_overlap(
            layout.header_rect,
            layout.center_gallery_rect
        ));
        assert!(!rects_overlap(layout.header_rect, layout.right_detail_rect));
        assert!(!rects_overlap(
            layout.left_nav_rect,
            layout.center_gallery_rect
        ));
        assert!(!rects_overlap(
            layout.center_gallery_rect,
            layout.right_detail_rect
        ));
        assert!(!rects_overlap(
            layout.left_nav_rect,
            layout.right_detail_rect
        ));

        let state = StartupLaunchpadState::full_load_benchmark_state(DawThemeId::Dark);
        let (_, _, stats) =
            build_startup_launchpad_commands(&state, Vec2::new(w, h), DawThemeId::Dark);
        assert!(stats.total_primitives <= STARTUP_LAUNCHPAD_MAX_PRIMITIVES);
    }
}

#[test]
fn four_theme_wcag_contrast_meets_commercial_standard() {
    for theme_id in DawThemeId::ALL {
        let colors = LaunchpadThemeColors::for_theme(theme_id);
        let min_body = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        let ratio_panel = contrast_ratio(colors.text_primary, colors.panel_bg);
        let ratio_card = contrast_ratio(colors.text_primary, colors.card_bg);
        let ratio_canvas = contrast_ratio(colors.text_primary, colors.canvas_bg);
        assert!(
            ratio_panel >= min_body,
            "{:?} panel contrast {:.2} < {:.1}",
            theme_id,
            ratio_panel,
            min_body
        );
        assert!(
            ratio_card >= min_body,
            "{:?} card contrast {:.2} < {:.1}",
            theme_id,
            ratio_card,
            min_body
        );
        assert!(
            ratio_canvas >= min_body,
            "{:?} canvas contrast {:.2} < {:.1}",
            theme_id,
            ratio_canvas,
            min_body
        );
    }
}

#[test]
fn static_source_guard_enforces_zero_hardcoded_rgba_comments_and_forbidden_constructs() {
    let prod_files: [(&str, &str); 6] = [
        ("mod.rs", include_str!("mod.rs")),
        ("state.rs", include_str!("state.rs")),
        ("copy.rs", include_str!("copy.rs")),
        ("theme_bridge.rs", include_str!("theme_bridge.rs")),
        ("launchpad_cards.rs", include_str!("launchpad_cards.rs")),
        ("render.rs", include_str!("render.rs")),
    ];
    let all_files: [(&str, &str); 7] = [
        prod_files[0],
        prod_files[1],
        prod_files[2],
        prod_files[3],
        prod_files[4],
        prod_files[5],
        ("tests.rs", include_str!("tests.rs")),
    ];

    let rgba_needle = concat!("Draw2dColor", "::", "Rgba");
    let line_comment = concat!("/", "/");
    let block_open = concat!("/", "*");
    let block_close = concat!("*", "/");
    let hashmap_needle = concat!("Hash", "Map");
    let hashset_needle = concat!("Hash", "Set");
    let unsafe_needle = concat!("un", "safe ");
    let extern_needle = concat!("ex", "tern ");
    let unwrap_needle = concat!(".un", "wrap(");
    let expect_needle = concat!(".ex", "pect(");
    let panic_needle = concat!("pan", "ic!(");

    for (name, src) in all_files {
        assert!(
            !src.contains(rgba_needle),
            "{} contains hardcoded Rgba",
            name
        );
        assert!(
            !src.contains(line_comment),
            "{} contains line comment",
            name
        );
        assert!(
            !src.contains(block_open),
            "{} contains block comment open",
            name
        );
        assert!(
            !src.contains(block_close),
            "{} contains block comment close",
            name
        );
        assert!(
            !src.contains(hashmap_needle),
            "{} contains forbidden hash map",
            name
        );
        assert!(
            !src.contains(hashset_needle),
            "{} contains forbidden hash set",
            name
        );
        assert!(
            !src.contains(unsafe_needle),
            "{} contains forbidden keyword",
            name
        );
        assert!(
            !src.contains(extern_needle),
            "{} contains forbidden ffi keyword",
            name
        );
    }

    for (name, src) in prod_files {
        assert!(!src.contains(unwrap_needle), "{} contains unwrap()", name);
        assert!(!src.contains(expect_needle), "{} contains expect()", name);
        assert!(!src.contains(panic_needle), "{} contains panic!()", name);
    }
}

#[test]
fn copy_catalog_is_natural_simplified_chinese_without_jargon() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_terms = [
        "draw2d",
        "json",
        "extra_fields",
        "bpm_milli",
        "unwrap",
        "panic",
        "todo",
        "fixme",
        "debug",
        "stub",
        "mock",
        "widget",
        "viewport",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry lacks Simplified Chinese characters: {}",
            entry
        );
        let lower = entry.to_lowercase();
        for term in forbidden_terms {
            assert!(
                !lower.contains(term),
                "copy entry '{}' contains forbidden jargon '{}'",
                entry,
                term
            );
        }
    }
}

#[test]
fn template_category_search_pin_and_create_flow() {
    let mut state = StartupLaunchpadState::default();
    assert_eq!(state.filtered_templates().len(), 12);

    state.apply_action(StartupLaunchpadAction::SelectCategory(
        TemplateCategoryFilter::FilmScoring,
    ));
    let film_list = state.filtered_templates();
    assert_eq!(film_list.len(), 2);
    assert!(
        film_list
            .iter()
            .all(|t| t.category == TemplateCategoryFilter::FilmScoring)
    );

    state.apply_action(StartupLaunchpadAction::SelectCategory(
        TemplateCategoryFilter::All,
    ));
    state.apply_action(StartupLaunchpadAction::SetSearchQuery("母带".to_string()));
    let search_list = state.filtered_templates();
    assert_eq!(search_list.len(), 1);
    assert_eq!(search_list[0].template_id, "tpl_mastering_suite_4");

    state.apply_action(StartupLaunchpadAction::ClearSearchQuery);
    assert_eq!(state.filtered_templates().len(), 12);

    assert!(!state.is_template_pinned("tpl_blank_minimal"));
    state.apply_action(StartupLaunchpadAction::TogglePinTemplate(
        "tpl_blank_minimal".to_string(),
    ));
    assert!(state.is_template_pinned("tpl_blank_minimal"));
    assert_eq!(
        state.filtered_templates()[0].template_id,
        "tpl_blank_minimal"
    );

    state.apply_action(StartupLaunchpadAction::CreateProjectFromTemplate(
        "tpl_electronic_pulse_12".to_string(),
    ));
    let cmds = state.drain_commands();
    assert_eq!(
        cmds,
        vec![StartupLaunchpadCommand::InstantiateTemplate {
            template_id: "tpl_electronic_pulse_12".to_string(),
        }]
    );
}

#[test]
fn demo_bootstrap_audition_and_startup_toggle_flow() {
    let mut state = StartupLaunchpadState::default();
    state.apply_action(StartupLaunchpadAction::SelectNavSection(
        LaunchpadNavSection::DemoProjects,
    ));
    assert_eq!(state.filtered_demos().len(), 3);

    state.apply_action(StartupLaunchpadAction::StartDemoBootstrap(
        "demo_lofi_study_groove".to_string(),
    ));
    assert_eq!(state.demo_bootstrap.stage, DemoBootstrapStage::Synthesizing);
    assert_eq!(state.demo_bootstrap.progress_percent, 25);

    state.apply_action(StartupLaunchpadAction::UpdateDemoBootstrapProgress {
        demo_id: "demo_lofi_study_groove".to_string(),
        stage: DemoBootstrapStage::Ready,
        progress_percent: 100,
        playhead_norm: 0.0,
    });
    assert_eq!(state.demo_bootstrap.stage, DemoBootstrapStage::Ready);
    assert_eq!(state.demo_bootstrap.progress_percent, 100);

    state.apply_action(StartupLaunchpadAction::ToggleDemoAudition(
        "demo_lofi_study_groove".to_string(),
    ));
    assert!(state.demo_bootstrap.audition_playing);
    assert_eq!(state.demo_bootstrap.stage, DemoBootstrapStage::Playing);

    state.apply_action(StartupLaunchpadAction::ToggleDemoAudition(
        "demo_lofi_study_groove".to_string(),
    ));
    assert!(!state.demo_bootstrap.audition_playing);
    assert_eq!(state.demo_bootstrap.stage, DemoBootstrapStage::Ready);

    assert!(state.show_launchpad_on_startup);
    state.apply_action(StartupLaunchpadAction::ToggleShowOnStartup);
    assert!(!state.show_launchpad_on_startup);

    let cmds = state.drain_commands();
    assert_eq!(
        cmds,
        vec![
            StartupLaunchpadCommand::BootstrapDemoProject {
                demo_id: "demo_lofi_study_groove".to_string(),
            },
            StartupLaunchpadCommand::StartDemoAudition {
                demo_id: "demo_lofi_study_groove".to_string(),
            },
            StartupLaunchpadCommand::StopDemoAudition {
                demo_id: "demo_lofi_study_groove".to_string(),
            },
            StartupLaunchpadCommand::SetShowOnStartup { enabled: false },
        ]
    );
}

#[test]
fn hit_test_dispatches_category_pin_create_and_demo_bootstrap_actions() {
    let mut state = StartupLaunchpadState::default();
    let (_, hits, _) =
        build_startup_launchpad_commands(&state, Vec2::new(1920.0, 1080.0), DawThemeId::Dark);

    let demo_nav = hits
        .iter()
        .find(|h| h.target == LaunchpadHitTarget::NavSection(LaunchpadNavSection::DemoProjects));
    assert!(demo_nav.is_some());
    if let Some(region) = demo_nav {
        let center = Vec2::new(
            region.rect.origin.x + region.rect.size.x * 0.5,
            region.rect.origin.y + region.rect.size.y * 0.5,
        );
        let action = hit_test_launchpad(&hits, center);
        assert_eq!(
            action,
            Some(StartupLaunchpadAction::SelectNavSection(
                LaunchpadNavSection::DemoProjects
            ))
        );
        if let Some(act) = action {
            state.apply_action(act);
        }
    }

    let (_, demo_hits, demo_stats) =
        build_startup_launchpad_commands(&state, Vec2::new(1920.0, 1080.0), DawThemeId::WarmAnalog);
    assert!(demo_stats.total_primitives <= STARTUP_LAUNCHPAD_MAX_PRIMITIVES);

    let bootstrap_hit = demo_hits
        .iter()
        .find(|h| matches!(h.target, LaunchpadHitTarget::BootstrapDemoProject(_)));
    assert!(bootstrap_hit.is_some());
    if let Some(region) = bootstrap_hit {
        let center = Vec2::new(
            region.rect.origin.x + region.rect.size.x * 0.5,
            region.rect.origin.y + region.rect.size.y * 0.5,
        );
        if let Some(action) = hit_test_launchpad(&demo_hits, center) {
            state.apply_action(action);
        }
    }
    let cmds = state.drain_commands();
    assert_eq!(cmds.len(), 1);
    assert!(matches!(
        cmds[0],
        StartupLaunchpadCommand::BootstrapDemoProject { .. }
    ));
}
