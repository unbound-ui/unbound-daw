use unbound_daw_core::studio_registry::{MIN_COMMERCIAL_CATALOG_CAPACITY, StudioCategory};
use unbound_daw_core::window_layout_model::WindowLayoutPresetKind;
use unbound_ui::math::Vec2;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::DawThemeId;

use super::{
    LAUNCHER_HUB_HARD_CEILING_PRIMITIVES, StudioLauncherAction, StudioLauncherEvent,
    StudioLauncherHubState, UI_COPY_CATALOG, build_studio_launcher_hub_commands_with_stats,
};

#[test]
fn launcher_hub_search_filter_pin_and_preset_actions() {
    let mut state = StudioLauncherHubState::for_theme(DawThemeId::WarmAnalog);
    assert!(state.registry.len() >= MIN_COMMERCIAL_CATALOG_CAPACITY);
    assert_eq!(state.theme_id, DawThemeId::WarmAnalog);

    assert!(
        state.apply_action(StudioLauncherAction::SelectCategory(Some(
            StudioCategory::SpatialAndReverb
        )))
    );
    let spatial_hits = state.filtered_studios();
    assert!(!spatial_hits.is_empty());
    assert!(
        spatial_hits
            .iter()
            .all(|m| m.category == StudioCategory::SpatialAndReverb)
    );

    assert!(state.apply_action(StudioLauncherAction::SetSearchText("混响".to_owned())));
    assert!(
        state
            .filtered_studios()
            .iter()
            .any(|m| m.id.as_str() == "spatial_reverb_studio")
    );

    assert!(state.apply_action(StudioLauncherAction::SelectPreset(
        WindowLayoutPresetKind::TripleScreenMastering
    )));
    assert!(state.apply_action(StudioLauncherAction::LaunchSelectedStudio));
    let events = state.drain_events();
    assert!(events.iter().any(|e| matches!(
        e,
        StudioLauncherEvent::PresetSwitched {
            preset: WindowLayoutPresetKind::TripleScreenMastering
        }
    )));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, StudioLauncherEvent::StudioLaunched { .. }))
    );

    assert!(state.apply_action(StudioLauncherAction::ClearSearch));
    assert_eq!(state.filtered_studios().len(), state.registry.len());
}

#[test]
fn launcher_hub_all_themes_and_viewports_respect_bounds_and_budget() {
    let viewports = [
        Vec2::new(1280.0, 720.0),
        Vec2::new(1600.0, 900.0),
        Vec2::new(1920.0, 1080.0),
        Vec2::new(2560.0, 1440.0),
        Vec2::new(3840.0, 2160.0),
    ];

    for theme in DawThemeId::ALL {
        let state = StudioLauncherHubState::for_theme(theme);
        for vp in viewports {
            let (cmds, stats) = build_studio_launcher_hub_commands_with_stats(&state, vp);
            assert!(stats.total_primitives <= LAUNCHER_HUB_HARD_CEILING_PRIMITIVES);
            assert!(stats.rendered_cards > 0);
            for cmd in &cmds {
                match cmd {
                    Draw2dCommand::RoundedRect {
                        rect, fill, stroke, ..
                    } => {
                        assert!(rect.size.x >= 0.0 && rect.size.y >= 0.0);
                        assert!(rect.origin.x >= -0.01 && rect.origin.y >= -0.01);
                        assert!(rect.origin.x + rect.size.x <= vp.x + 0.01);
                        assert!(rect.origin.y + rect.size.y <= vp.y + 0.01);
                        assert!(matches!(fill, Draw2dColor::Token(_)));
                        assert!(matches!(stroke, Draw2dColor::Token(_)));
                    }
                    Draw2dCommand::Text { bounds, color, .. } => {
                        assert!(bounds.size.x >= 0.0 && bounds.size.y >= 0.0);
                        assert!(bounds.origin.x + bounds.size.x <= vp.x + 0.01);
                        assert!(bounds.origin.y + bounds.size.y <= vp.y + 0.01);
                        assert!(matches!(color, Draw2dColor::Token(_)));
                    }
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn launcher_hub_copy_is_simplified_chinese_only() {
    for copy in UI_COPY_CATALOG {
        assert!(!copy.trim().is_empty());
        assert!(copy.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
