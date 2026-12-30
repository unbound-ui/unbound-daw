use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dColor;

use crate::views::show_lighting_universe_hud_ui::{
    DMX_UNIVERSE_CHANNELS, HudDrawOp, SHOW_LIGHTING_HUD_PRIMITIVE_BUDGET, SyncHealthBadge,
    UI_COPY_CATALOG, UniverseHudPalette, UniverseHudViewModel, build_hud_draw_plan,
    build_hud_draw_plan_with_theme, estimate_hud_primitives,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn has_han_char(s: &str) -> bool {
    s.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

#[test]
fn estimate_and_plan_within_budget_for_full_512_channels_and_conflicts() {
    let vm = UniverseHudViewModel {
        universe_id: 3,
        protocol_label: "以太网灯光协议四代",
        fps_x10: 440,
        conflict_count: 512,
        sync_badge: SyncHealthBadge::DriftWarning,
        channel_levels: [255; DMX_UNIVERSE_CHANNELS],
        conflict_mask: [true; DMX_UNIVERSE_CHANNELS],
    };

    let estimated = estimate_hud_primitives(&vm);
    let plan = build_hud_draw_plan(&vm, 1280.0, 720.0);

    assert!(estimated <= SHOW_LIGHTING_HUD_PRIMITIVE_BUDGET);
    assert_eq!(plan.len(), estimated);

    let cell_count = plan
        .iter()
        .filter(|op| matches!(op, HudDrawOp::ChannelCell { .. }))
        .count();
    assert_eq!(cell_count, DMX_UNIVERSE_CHANNELS);
}

#[test]
fn all_four_daw_themes_cover_palette_and_plans() {
    let mut vm = UniverseHudViewModel::default();
    vm.channel_levels[0] = 64;
    vm.channel_levels[10] = 160;
    vm.channel_levels[20] = 240;
    vm.conflict_mask[5] = true;
    vm.conflict_count = 1;

    let mut panel_bgs = Vec::new();
    for theme_id in DawThemeId::ALL {
        let palette = UniverseHudPalette::from_theme(theme_id);
        assert_eq!(palette.theme_id, theme_id);
        assert_eq!(palette.transparent, Draw2dColor::Token(Token::NONE));
        panel_bgs.push(palette.panel_bg);

        let plan = build_hud_draw_plan_with_theme(&vm, 960.0, 540.0, theme_id);
        assert_eq!(plan.len(), estimate_hud_primitives(&vm));
        assert!(plan.len() <= SHOW_LIGHTING_HUD_PRIMITIVE_BUDGET);
    }

    assert_ne!(panel_bgs[0], panel_bgs[1]);
    assert_ne!(panel_bgs[0], panel_bgs[2]);
    assert_ne!(panel_bgs[0], panel_bgs[3]);
}

#[test]
fn ui_copy_catalog_is_simplified_chinese_and_non_empty() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let traditional_chars = ['鎖', '脈', '幀', '無', '運', '協', '設', '顯', '線'];
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(has_han_char(entry), "missing Han characters in: {entry}");
        for bad in traditional_chars {
            assert!(
                !entry.contains(bad),
                "found traditional char {bad} in: {entry}"
            );
        }
    }
}

#[test]
fn sync_badges_and_conflict_cells_render_expected_states() {
    let mut vm = UniverseHudViewModel {
        universe_id: 1,
        protocol_label: "流式控制协议",
        fps_x10: 439,
        conflict_count: 1,
        sync_badge: SyncHealthBadge::Locked,
        channel_levels: [0; DMX_UNIVERSE_CHANNELS],
        conflict_mask: [false; DMX_UNIVERSE_CHANNELS],
    };
    vm.conflict_mask[42] = true;
    vm.channel_levels[42] = 200;

    let palette = UniverseHudPalette::from_theme(DawThemeId::Dark);
    let locked_plan = build_hud_draw_plan_with_theme(&vm, 800.0, 480.0, DawThemeId::Dark);
    let locked_cell = locked_plan.iter().find_map(|op| match op {
        HudDrawOp::ChannelCell {
            channel_index,
            has_conflict,
            stroke,
            ..
        } if *channel_index == 42 => Some((*has_conflict, *stroke)),
        _ => None,
    });
    assert_eq!(locked_cell, Some((true, palette.status_error)));

    let normal_cell = locked_plan.iter().find_map(|op| match op {
        HudDrawOp::ChannelCell {
            channel_index,
            has_conflict,
            stroke,
            ..
        } if *channel_index == 0 => Some((*has_conflict, *stroke)),
        _ => None,
    });
    assert_eq!(normal_cell, Some((false, Draw2dColor::Token(Token::NONE))));

    assert_ne!(
        palette.sync_colors(SyncHealthBadge::Locked),
        palette.sync_colors(SyncHealthBadge::DriftWarning)
    );
    assert_ne!(
        palette.sync_colors(SyncHealthBadge::DriftWarning),
        palette.sync_colors(SyncHealthBadge::FreeRunning)
    );
}

#[test]
fn viewport_edge_cases_produce_finite_non_negative_geometry() {
    let vm = UniverseHudViewModel::default();
    for (w, h) in [(0.0, 0.0), (1.0, 1.0), (320.0, 200.0), (1920.0, 1080.0)] {
        let plan = build_hud_draw_plan(&vm, w, h);
        assert!(plan.len() <= SHOW_LIGHTING_HUD_PRIMITIVE_BUDGET);
        for op in plan {
            match op {
                HudDrawOp::Rect { x, y, w, h, .. } => {
                    assert!(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite());
                    assert!(w >= 0.0 && h >= 0.0);
                }
                HudDrawOp::ChannelCell { x, y, w, h, .. } => {
                    assert!(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite());
                    assert!(w > 0.0 && h > 0.0);
                }
                HudDrawOp::Text { x, y, size, .. } => {
                    assert!(x.is_finite() && y.is_finite() && size.is_finite());
                    assert!(size > 0.0);
                }
            }
        }
    }
}

#[test]
fn view_model_metrics_and_fps_format() {
    let mut vm = UniverseHudViewModel::default();
    vm.fps_x10 = 440;
    vm.channel_levels[0] = 10;
    vm.channel_levels[511] = 220;
    vm.conflict_mask[3] = true;
    vm.conflict_mask[4] = true;
    vm.conflict_count = 1;

    assert_eq!(vm.active_channel_count(), 2);
    assert_eq!(vm.masked_conflict_count(), 2);
    assert_eq!(vm.effective_conflict_count(), 2);
    assert_eq!(vm.peak_level(), 220);
    assert_eq!(vm.format_fps(), "44.0");
}
