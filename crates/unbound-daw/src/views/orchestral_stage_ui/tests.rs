use unbound_ui::widgets::Draw2dCommand;

use crate::views::orchestral_stage_ui::{
    MIC_ARRAY_SPECS, OrchestralStageAction, OrchestralStageColors, OrchestralStageUiState,
    STAGE_MAX_PRIMITIVES, STAGE_X_MAX_METERS, STAGE_X_MIN_METERS, STAGE_Y_MAX_METERS,
    STAGE_Y_MIN_METERS, StageLayoutMode, StageViewportGeometry, compute_early_reflection_ms,
    handle_stage_pointer_down, handle_stage_pointer_drag, handle_stage_pointer_up,
    render_orchestral_stage_view,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

const ALL_THEMES: [DawThemeId; 4] = [
    DawThemeId::Dark,
    DawThemeId::Light,
    DawThemeId::WarmAnalog,
    DawThemeId::HighContrast,
];

#[test]
fn symphonic_default_renders_non_empty_within_budget() {
    let state = OrchestralStageUiState::symphonic_default();
    let cmds = render_orchestral_stage_view(&state, DawThemeId::Dark, 1080.0, 680.0);
    assert!(cmds.len() >= 60);
    assert!(cmds.len() <= STAGE_MAX_PRIMITIVES);
}

#[test]
fn full_32_sections_with_mics_and_rays_stay_within_1350_budget() {
    let mut state = OrchestralStageUiState::full_32_sections();
    state.show_mic_array = true;
    state.show_reflection_rays = true;
    assert_eq!(state.sections.len(), 32);
    for theme in ALL_THEMES {
        let cmds = render_orchestral_stage_view(&state, theme, 1280.0, 760.0);
        assert!(cmds.len() <= STAGE_MAX_PRIMITIVES);
        assert!(cmds.len() >= 150);
    }
}

#[test]
fn all_four_themes_produce_distinct_canvas_colors_and_wcag_contrast() {
    let mut canvas_colors = Vec::new();
    for theme in ALL_THEMES {
        let colors = OrchestralStageColors::for_theme(theme);
        canvas_colors.push(colors.canvas_bg);
        let ratio_panel = contrast_ratio(colors.text_primary, colors.panel_bg);
        let ratio_card = contrast_ratio(colors.text_primary, colors.card_bg);
        assert!(ratio_panel >= 4.5);
        assert!(ratio_card >= 4.5);
    }
    assert_ne!(canvas_colors[0], canvas_colors[1]);
    assert_ne!(canvas_colors[0], canvas_colors[2]);
    assert_ne!(canvas_colors[0], canvas_colors[3]);
}

#[test]
fn stage_coordinate_roundtrip_is_accurate_within_bounds() {
    let geom = StageViewportGeometry::from_viewport(1000.0, 640.0);
    let samples = [(-8.0, 2.0), (0.0, 0.0), (6.5, 11.2), (-4.2, 13.5)];
    for (x, y) in samples {
        let pt = geom.stage_meters_to_canvas(x, y);
        let (rx, ry) = geom.canvas_to_stage_meters(pt.x, pt.y);
        assert!((rx - x).abs() < 0.05);
        assert!((ry - y).abs() < 0.05);
    }
}

#[test]
fn pointer_down_selects_section_and_starts_drag() {
    let mut state = OrchestralStageUiState::symphonic_default();
    let geom = StageViewportGeometry::from_viewport(1000.0, 640.0);
    let cello = state.sections.iter().find(|s| s.section_id == "vc");
    assert!(cello.is_some());
    if let Some(vc) = cello {
        let pt = geom.stage_meters_to_canvas(vc.stage_x_meters, vc.stage_y_meters);
        let action = handle_stage_pointer_down(&mut state, pt.x, pt.y, 1000.0, 640.0);
        assert_eq!(
            action,
            Some(OrchestralStageAction::SelectSection("vc".to_string()))
        );
        assert_eq!(state.selected_section_id.as_deref(), Some("vc"));
        assert_eq!(state.dragging_section_id.as_deref(), Some("vc"));
    }
}

#[test]
fn pointer_drag_moves_section_and_recomputes_early_reflection() {
    let mut state = OrchestralStageUiState::symphonic_default();
    state.dragging_section_id = Some("vln1".to_string());
    let geom = StageViewportGeometry::from_viewport(1000.0, 640.0);
    let target_pt = geom.stage_meters_to_canvas(5.0, 8.0);
    let action = handle_stage_pointer_drag(&mut state, target_pt.x, target_pt.y, 1000.0, 640.0);
    assert!(matches!(
        action,
        Some(OrchestralStageAction::MoveSection { ref section_id, .. }) if section_id == "vln1"
    ));
    if let Some(vln1) = state.sections.iter().find(|s| s.section_id == "vln1") {
        assert!((vln1.stage_x_meters - 5.0).abs() < 0.1);
        assert!((vln1.stage_y_meters - 8.0).abs() < 0.1);
        let expected_ms = compute_early_reflection_ms(vln1.stage_x_meters, vln1.stage_y_meters);
        assert!((vln1.early_reflection_ms - expected_ms).abs() < 0.01);
    }
    handle_stage_pointer_up(&mut state);
    assert!(state.dragging_section_id.is_none());
}

#[test]
fn pointer_drag_clamps_out_of_bounds_coordinates() {
    let mut state = OrchestralStageUiState::symphonic_default();
    state.dragging_section_id = Some("vln1".to_string());
    let action = handle_stage_pointer_drag(&mut state, -500.0, 2000.0, 1000.0, 640.0);
    assert!(action.is_some());
    if let Some(vln1) = state.sections.iter().find(|s| s.section_id == "vln1") {
        assert!((vln1.stage_x_meters - STAGE_X_MIN_METERS).abs() < 0.001);
        assert!((vln1.stage_y_meters - STAGE_Y_MIN_METERS).abs() < 0.001);
    }
    let action2 = handle_stage_pointer_drag(&mut state, 5000.0, -500.0, 1000.0, 640.0);
    assert!(action2.is_some());
    if let Some(vln1) = state.sections.iter().find(|s| s.section_id == "vln1") {
        assert!((vln1.stage_x_meters - STAGE_X_MAX_METERS).abs() < 0.001);
        assert!((vln1.stage_y_meters - STAGE_Y_MAX_METERS).abs() < 0.001);
    }
}

#[test]
fn pointer_drag_handles_non_finite_coordinates_safely() {
    let mut state = OrchestralStageUiState::symphonic_default();
    state.dragging_section_id = Some("vln1".to_string());
    assert!(handle_stage_pointer_drag(&mut state, f32::NAN, 100.0, 1000.0, 640.0).is_none());
    assert!(handle_stage_pointer_drag(&mut state, 100.0, f32::INFINITY, 1000.0, 640.0).is_none());
}

#[test]
fn switch_layout_american_to_german_mirrors_vln2_cello_and_contrabass() {
    let mut state = OrchestralStageUiState::symphonic_default();
    let vln2_before = state
        .sections
        .iter()
        .find(|s| s.section_id == "vln2")
        .map(|s| s.stage_x_meters);
    let vc_before = state
        .sections
        .iter()
        .find(|s| s.section_id == "vc")
        .map(|s| s.stage_x_meters);
    state.apply_action(OrchestralStageAction::SwitchLayout(StageLayoutMode::German));
    assert_eq!(state.layout_mode, StageLayoutMode::German);
    let vln2_after = state
        .sections
        .iter()
        .find(|s| s.section_id == "vln2")
        .map(|s| s.stage_x_meters);
    let vc_after = state
        .sections
        .iter()
        .find(|s| s.section_id == "vc")
        .map(|s| s.stage_x_meters);
    assert_eq!(vln2_after, vln2_before.map(|x| -x));
    assert_eq!(vc_after, vc_before.map(|x| -x));
}

#[test]
fn header_toggle_buttons_trigger_layout_mic_and_ray_actions() {
    let mut state = OrchestralStageUiState::symphonic_default();
    let geom = StageViewportGeometry::from_viewport(1080.0, 680.0);

    let lx = geom.layout_btn_rect.origin.x + 10.0;
    let ly = geom.layout_btn_rect.origin.y + 10.0;
    assert_eq!(
        handle_stage_pointer_down(&mut state, lx, ly, 1080.0, 680.0),
        Some(OrchestralStageAction::SwitchLayout(StageLayoutMode::German))
    );

    let mx = geom.mic_btn_rect.origin.x + 10.0;
    let my = geom.mic_btn_rect.origin.y + 10.0;
    assert_eq!(
        handle_stage_pointer_down(&mut state, mx, my, 1080.0, 680.0),
        Some(OrchestralStageAction::ToggleMicArray(false))
    );

    let rx = geom.rays_btn_rect.origin.x + 10.0;
    let ry = geom.rays_btn_rect.origin.y + 10.0;
    assert_eq!(
        handle_stage_pointer_down(&mut state, rx, ry, 1080.0, 680.0),
        Some(OrchestralStageAction::ToggleReflectionRays(false))
    );
}

#[test]
fn mic_array_and_rays_toggle_changes_primitive_count() {
    let mut state = OrchestralStageUiState::symphonic_default();
    let cmds_all = render_orchestral_stage_view(&state, DawThemeId::Dark, 1080.0, 680.0);
    state.show_mic_array = false;
    state.show_reflection_rays = false;
    let cmds_min = render_orchestral_stage_view(&state, DawThemeId::Dark, 1080.0, 680.0);
    assert!(cmds_all.len() > cmds_min.len());
    assert_eq!(MIC_ARRAY_SPECS.len(), 7);
}

#[test]
fn early_reflection_delay_is_positive_and_monotonic_with_wall_distance() {
    let near_wall = compute_early_reflection_ms(-9.5, 4.0);
    let center = compute_early_reflection_ms(0.0, 4.0);
    assert!(near_wall > 0.0);
    assert!(center > near_wall);
}

#[test]
fn empty_selection_renders_chinese_hint_in_footer() {
    let mut state = OrchestralStageUiState::symphonic_default();
    state.selected_section_id = None;
    let cmds = render_orchestral_stage_view(&state, DawThemeId::Light, 960.0, 620.0);
    let has_hint = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains("点选任意声部圆点"),
        _ => false,
    });
    assert!(has_hint);
}

#[test]
fn rendered_text_is_pure_simplified_chinese_without_english_words() {
    let state = OrchestralStageUiState::full_32_sections();
    let cmds = render_orchestral_stage_view(&state, DawThemeId::WarmAnalog, 1200.0, 720.0);
    for cmd in &cmds {
        if let Draw2dCommand::Text { text, .. } = cmd {
            assert!(
                !text.chars().any(|c| c.is_ascii_alphabetic()),
                "unexpected ascii letters in UI text: {}",
                text
            );
        }
    }
}

#[test]
fn degenerate_viewport_does_not_panic_or_produce_nan() {
    let state = OrchestralStageUiState::symphonic_default();
    let cmds = render_orchestral_stage_view(&state, DawThemeId::HighContrast, 0.0, -10.0);
    assert!(!cmds.is_empty());
    let cmds_nan = render_orchestral_stage_view(&state, DawThemeId::Dark, f32::NAN, f32::INFINITY);
    assert!(!cmds_nan.is_empty());
}

#[test]
fn source_hygiene_zero_comments_zero_rgba_zero_unsafe_zero_hashmap() {
    let files = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("theme_bridge.rs"),
        include_str!("state.rs"),
        include_str!("geometry.rs"),
        include_str!("render.rs"),
    ];
    let slash_slash = format!("{}{}", '/', '/');
    let slash_star = format!("{}{}", '/', '*');
    let rgba_token = format!("{}{}", "Draw2dColor::", "Rgba");
    let unsafe_token = format!("{}{}", "un", "safe ");
    let hashmap_token = format!("{}{}", "Hash", "Map");
    let hashset_token = format!("{}{}", "Hash", "Set");
    let unwrap_token = format!("{}{}", ".un", "wrap(");
    let expect_token = format!("{}{}", ".ex", "pect(");

    for src in files {
        assert!(!src.contains(&slash_slash));
        assert!(!src.contains(&slash_star));
        assert!(!src.contains(&rgba_token));
        assert!(!src.contains(&unsafe_token));
        assert!(!src.contains(&hashmap_token));
        assert!(!src.contains(&hashset_token));
        assert!(!src.contains(&unwrap_token));
        assert!(!src.contains(&expect_token));
    }
}
