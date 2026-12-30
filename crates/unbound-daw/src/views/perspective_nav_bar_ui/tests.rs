use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::adaptive_layout_solver::{
    NAV_CHROME_PRIMITIVE_CEILING, WORKSPACE_TOTAL_PRIMITIVE_CEILING,
};
use unbound_daw_core::workspace_perspective::{
    ActiveStudioSlotId, CommercialPerspectiveId, DrawerDomainId,
};
use unbound_ui::math::Rect;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::DawThemeId;

use super::{
    ExclusiveDrawerRenderGate, PerspectiveNavBarAction, PerspectiveNavBarEvent,
    PerspectiveNavBarHarnessApp, PerspectiveNavBarState, UI_COPY_CATALOG,
    build_drawer_rail_commands, build_perspective_nav_bar_commands_with_stats,
    build_top_bar_commands,
};

fn rects_overlap(a: Rect, b: Rect) -> bool {
    if a.size.x <= 0.0 || a.size.y <= 0.0 || b.size.x <= 0.0 || b.size.y <= 0.0 {
        return false;
    }
    const EPS: f32 = 1e-3;
    a.origin.x < b.origin.x + b.size.x - EPS
        && a.origin.x + a.size.x > b.origin.x + EPS
        && a.origin.y < b.origin.y + b.size.y - EPS
        && a.origin.y + a.size.y > b.origin.y + EPS
}

#[test]
fn perspective_nav_bar_four_themes_zero_hardcoded_rgba_and_within_420_ceiling() {
    let viewports = [(1024.0_f32, 720.0_f32, 1.0_f32), (3840.0, 2160.0, 2.0)];
    for theme in DawThemeId::ALL {
        for (w, h, scale) in viewports {
            let state = PerspectiveNavBarState::for_theme(theme).with_viewport(w, h, scale);
            let (cmds, stats, grid) = build_perspective_nav_bar_commands_with_stats(&state);
            assert!(stats.within_nav_ceiling);
            assert!(stats.total_primitives <= NAV_CHROME_PRIMITIVE_CEILING);
            assert!(!grid.has_overlap());
            assert!(grid.all_within_viewport());
            for cmd in &cmds {
                match cmd {
                    Draw2dCommand::RoundedRect {
                        rect, fill, stroke, ..
                    } => {
                        assert!(matches!(fill, Draw2dColor::Token(_)));
                        assert!(matches!(stroke, Draw2dColor::Token(_)));
                        assert!(rect.origin.x >= -0.01 && rect.origin.y >= -0.01);
                        assert!(rect.origin.x + rect.size.x <= w + 0.01);
                        assert!(rect.origin.y + rect.size.y <= h + 0.01);
                    }
                    Draw2dCommand::Text { bounds, color, .. } => {
                        assert!(matches!(color, Draw2dColor::Token(_)));
                        assert!(bounds.origin.x >= -0.01 && bounds.origin.y >= -0.01);
                        assert!(bounds.origin.x + bounds.size.x <= w + 0.01);
                        assert!(bounds.origin.y + bounds.size.y <= h + 0.01);
                    }
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn top_bar_and_drawer_rail_have_zero_capsule_overlap_at_1024_and_3840() {
    for (w, h, scale) in [(1024.0_f32, 720.0_f32, 1.0_f32), (3840.0, 2160.0, 2.0)] {
        let mut state =
            PerspectiveNavBarState::for_theme(DawThemeId::Dark).with_viewport(w, h, scale);
        state.apply_action(PerspectiveNavBarAction::SelectDomain(
            DrawerDomainId::Mixing,
        ));
        let grid = state.solved_grid();
        let (_, top) = build_top_bar_commands(&state, &grid);
        let (_, rail) = build_drawer_rail_commands(&state, &grid);

        for i in 0..top.capsule_rects.len() {
            assert!(!rects_overlap(
                top.capsule_rects[i],
                top.command_button_rect
            ));
            for j in (i + 1)..top.capsule_rects.len() {
                assert!(!rects_overlap(top.capsule_rects[i], top.capsule_rects[j]));
            }
        }

        for i in 0..rail.domain_rects.len() {
            for j in (i + 1)..rail.domain_rects.len() {
                assert!(!rects_overlap(rail.domain_rects[i], rail.domain_rects[j]));
            }
        }

        for i in 0..rail.studio_rects.len() {
            for j in (i + 1)..rail.studio_rects.len() {
                assert!(!rects_overlap(rail.studio_rects[i], rail.studio_rects[j]));
            }
            if let Some(ov) = rail.overflow_button_rect {
                assert!(!rects_overlap(rail.studio_rects[i], ov));
            }
        }
    }
}

#[test]
fn narrow_viewport_folds_excess_studios_into_overflow_button() {
    let mut state =
        PerspectiveNavBarState::for_theme(DawThemeId::Dark).with_viewport(760.0, 640.0, 1.0);
    state.apply_action(PerspectiveNavBarAction::SelectDomain(
        DrawerDomainId::Mixing,
    ));
    let grid = state.solved_grid();
    let (_, rail) = build_drawer_rail_commands(&state, &grid);
    assert!(rail.overflow_studio_count > 0);
    assert!(rail.overflow_button_rect.is_some());
}

#[test]
fn exclusive_drawer_render_gate_guarantees_zero_primitives_for_inactive_slots() {
    let state = PerspectiveNavBarState::for_theme(DawThemeId::WarmAnalog);
    let budget = state.viewport_budget();
    let gate = ExclusiveDrawerRenderGate::new(ActiveStudioSlotId::ControlRoom, budget);

    let active_cmds = gate.render_slot_guarded(ActiveStudioSlotId::ControlRoom, |_| {
        vec![Draw2dCommand::text(
            Rect::new(0.0, 0.0, 100.0, 20.0),
            "监听",
            12.0,
            Draw2dColor::Token(unbound_ui::theme::Token::TEXT_PRIMARY),
        )]
    });
    assert_eq!(active_cmds.len(), 1);

    for slot in ActiveStudioSlotId::ALL {
        if slot != ActiveStudioSlotId::ControlRoom {
            assert!(!gate.should_render_slot(slot));
            assert_eq!(gate.slot_primitive_contribution(slot, 1200), 0);
            let skipped = gate.render_slot_guarded(slot, |_| {
                panic!("inactive slot closure must not run");
            });
            assert!(skipped.is_empty());
        }
    }

    let audit = gate.audit_frame_total(380, 320, 1600);
    assert!(audit.within_hard_ceiling);
    assert!(audit.combined_primitives <= WORKSPACE_TOTAL_PRIMITIVE_CEILING);
}

#[test]
fn nav_bar_actions_emit_expected_events() {
    let mut state = PerspectiveNavBarState::default();
    assert!(
        state.apply_action(PerspectiveNavBarAction::SwitchPerspective(
            CommercialPerspectiveId::Mastering
        ))
    );
    assert!(state.apply_action(PerspectiveNavBarAction::ToggleOverflowDrawer));
    assert!(state.apply_action(PerspectiveNavBarAction::TriggerQuickPalette));
    let events = state.drain_events();
    assert!(events.contains(&PerspectiveNavBarEvent::PerspectiveChanged(
        CommercialPerspectiveId::Mastering
    )));
    assert!(events.contains(&PerspectiveNavBarEvent::OverflowToggled(true)));
    assert!(events.contains(&PerspectiveNavBarEvent::QuickPaletteRequested));
}

#[test]
fn nav_bar_copy_is_simplified_chinese_without_internal_jargon() {
    let forbidden = [
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("R", "FC"),
        concat!("P", "R"),
        concat!("NAV", "-W"),
        concat!("Draw", "2d"),
        concat!("To", "ken"),
        concat!("BTree", "Map"),
    ];
    for copy in UI_COPY_CATALOG {
        assert!(!copy.trim().is_empty());
        assert!(copy.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        for bad in forbidden {
            assert!(!copy.contains(bad), "unexpected jargon {bad} in {copy}");
        }
    }
}

#[test]
fn nav_bar_offscreen_render_four_themes_succeeds() {
    for theme in DawThemeId::ALL {
        let state = PerspectiveNavBarState::for_theme(theme).with_viewport(1280.0, 720.0, 1.0);
        let app = PerspectiveNavBarHarnessApp::new(state);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 720) else {
            continue;
        };
        harness.runtime_mut().set_theme(theme.theme_kind());
        let img = harness.render_frame(0.0).expect("render nav bar frame");
        assert!(!img.region_is_uniform(Rect::new(0.0, 0.0, 1280.0, 720.0)));
    }
}
