use unbound_daw_core::studio_registry::StudioRegistry;
use unbound_daw_core::window_layout_model::WindowLayoutPresetKind;
use unbound_ui::math::Vec2;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::DawThemeId;

use super::{
    DOCK_HOST_HARD_CEILING_PRIMITIVES, StudioDockHostState, UI_COPY_CATALOG,
    build_studio_dock_host_commands_with_stats, compute_dock_host_geometry,
};

#[test]
fn all_four_themes_including_warm_analog_propagate_without_loss() {
    let mut state = StudioDockHostState::for_theme(DawThemeId::Dark);
    for theme in DawThemeId::ALL {
        state.propagate_theme(theme);
        assert_eq!(state.theme_id, theme);
        assert_eq!(state.active_studio_theme_mirror, theme);
        assert_eq!(state.resolve_tokens().id, theme);
    }
    state.propagate_theme(DawThemeId::WarmAnalog);
    assert_eq!(state.theme_id, DawThemeId::WarmAnalog);
    assert_eq!(state.resolve_tokens().id, DawThemeId::WarmAnalog);
}

#[test]
fn responsive_viewports_have_zero_overflow_and_zero_hardcoded_rgba() {
    let registry = match StudioRegistry::with_builtin_catalog() {
        Ok(r) => r,
        Err(err) => panic!("registry init failed: {err}"),
    };
    let viewports = [
        Vec2::new(1280.0, 720.0),
        Vec2::new(1366.0, 768.0),
        Vec2::new(1600.0, 900.0),
        Vec2::new(1920.0, 1080.0),
        Vec2::new(2560.0, 1440.0),
        Vec2::new(3840.0, 2160.0),
    ];

    for theme in DawThemeId::ALL {
        for preset in WindowLayoutPresetKind::ALL {
            let state = StudioDockHostState::with_preset(theme, preset);
            for vp in viewports {
                let geom = compute_dock_host_geometry(&state.layout, state.active_monitor, vp);
                assert!(geom.header_rect.size.x >= 0.0 && geom.header_rect.size.y >= 0.0);
                assert!(geom.body_rect.size.x >= 0.0 && geom.body_rect.size.y >= 0.0);
                assert!(geom.status_rect.size.x >= 0.0 && geom.status_rect.size.y >= 0.0);
                for pane in &geom.panes {
                    assert!(pane.rect.size.x >= 0.0 && pane.rect.size.y >= 0.0);
                    assert!(pane.rect.origin.x + pane.rect.size.x <= vp.x + 0.01);
                    assert!(pane.rect.origin.y + pane.rect.size.y <= vp.y + 0.01);
                }

                let (cmds, stats) =
                    build_studio_dock_host_commands_with_stats(&state, &registry, vp);
                assert!(stats.total_primitives <= DOCK_HOST_HARD_CEILING_PRIMITIVES);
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
}

#[test]
fn ui_copy_is_simplified_chinese_only() {
    for copy in UI_COPY_CATALOG {
        assert!(!copy.trim().is_empty());
        assert!(copy.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
