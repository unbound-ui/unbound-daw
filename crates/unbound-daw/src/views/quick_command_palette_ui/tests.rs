use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::adaptive_layout_solver::OVERLAY_PRIMITIVE_CEILING;
use unbound_daw_core::command_palette_index::PaletteActionTarget;
use unbound_daw_core::workspace_perspective::ActiveStudioSlotId;
use unbound_ui::math::Rect;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::perspective_nav_bar_ui::PerspectiveNavBarState;
use crate::views::studio_theme::ssot::DawThemeId;

use super::{
    M14aNavShowcaseHarnessApp, QuickCommandPaletteAction, QuickCommandPaletteEvent,
    QuickCommandPaletteState, UI_COPY_CATALOG, build_quick_command_palette_commands_with_stats,
    elide_title_ellipsis,
};

#[test]
fn palette_keyboard_navigation_wraparound_empty_and_escape_dismiss() {
    let mut state = QuickCommandPaletteState::for_theme(DawThemeId::Dark);
    assert!(state.is_open);
    let len = state.hits.len();
    assert!(len >= 4);

    assert!(state.apply_action(QuickCommandPaletteAction::MovePrev));
    assert_eq!(state.selected_index, len - 1);
    assert!(state.apply_action(QuickCommandPaletteAction::MoveNext));
    assert_eq!(state.selected_index, 0);

    assert!(state.apply_action(QuickCommandPaletteAction::SetQuery("kzs".to_owned())));
    assert!(!state.hits.is_empty());
    assert!(state.apply_action(QuickCommandPaletteAction::ConfirmSelection));
    assert!(!state.is_open);
    let events = state.drain_events();
    assert!(events.iter().any(|e| matches!(
        e,
        QuickCommandPaletteEvent::Dispatched {
            target: PaletteActionTarget::OpenStudioSlot(ActiveStudioSlotId::ControlRoom),
            ..
        }
    )));

    assert!(state.apply_action(QuickCommandPaletteAction::Open));
    assert!(state.apply_action(QuickCommandPaletteAction::SetQuery(
        "完全不存在的命令xyz".to_owned()
    )));
    assert!(state.hits.is_empty());
    assert!(!state.apply_action(QuickCommandPaletteAction::MoveNext));
    assert!(!state.apply_action(QuickCommandPaletteAction::MovePrev));
    assert!(!state.apply_action(QuickCommandPaletteAction::ConfirmSelection));
    assert_eq!(state.selected_index, 0);

    assert!(state.apply_action(QuickCommandPaletteAction::Dismiss));
    assert!(!state.is_open);
    assert!(
        state
            .drain_events()
            .contains(&QuickCommandPaletteEvent::Dismissed)
    );
}

#[test]
fn long_title_elides_cleanly_with_ellipsis() {
    assert_eq!(elide_title_ellipsis("控制室监听", 10), "控制室监听");
    assert_eq!(
        elide_title_ellipsis("这是一个非常非常长的商业工作台标题", 8),
        "这是一个非常非…"
    );
    assert_eq!(elide_title_ellipsis("测试", 1), "…");
    assert_eq!(elide_title_ellipsis("测试", 0), "");
}

#[test]
fn palette_and_badge_four_themes_zero_rgba_and_within_380_ceiling() {
    let viewports = [(1024.0_f32, 720.0_f32, 1.0_f32), (3840.0, 2160.0, 2.0)];
    for theme in DawThemeId::ALL {
        for (w, h, scale) in viewports {
            let state = QuickCommandPaletteState::for_theme(theme).with_viewport(w, h, scale);
            let (cmds, stats, _) = build_quick_command_palette_commands_with_stats(&state);
            assert!(stats.within_overlay_ceiling);
            assert!(stats.total_primitives <= OVERLAY_PRIMITIVE_CEILING);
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
fn palette_copy_is_simplified_chinese_without_internal_jargon() {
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
fn m14a_nav_showcase_four_themes_offscreen_render_and_visual_diff() {
    let out_dir = std::env::var_os("UNBOUND_M14A_NAV_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let width = 1680u32;
    let height = 760u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (theme, slug) in [
        (DawThemeId::Dark, "dark"),
        (DawThemeId::Light, "light"),
        (DawThemeId::WarmAnalog, "warm_analog"),
        (DawThemeId::HighContrast, "high_contrast"),
    ] {
        let nav = PerspectiveNavBarState::for_theme(theme).with_viewport(
            width as f32,
            height as f32,
            1.0,
        );
        let mut palette = QuickCommandPaletteState::for_theme(theme).with_viewport(
            width as f32,
            height as f32,
            1.0,
        );
        palette.apply_action(QuickCommandPaletteAction::SetQuery("kzs".to_owned()));

        let app = M14aNavShowcaseHarnessApp::new(nav, palette);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            continue;
        };
        harness.runtime_mut().set_theme(theme.theme_kind());
        let img = harness.render_frame(0.0).expect("render showcase frame");
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &out_dir {
            let png_path = dir.join(format!("m14a-nav-1680x760-{slug}.png"));
            img.save_png(&png_path).expect("save m14a nav png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}
