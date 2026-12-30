use std::fs;
use std::path::PathBuf;

use unbound_daw::views::perspective_nav_bar_ui::{
    ExclusiveDrawerRenderGate, PerspectiveNavBarAction, PerspectiveNavBarState,
    build_perspective_nav_bar_commands_with_stats,
};
use unbound_daw::views::quick_command_palette_ui::{
    QuickCommandPaletteAction, QuickCommandPaletteState,
    build_quick_command_palette_commands_with_stats,
};
use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_daw_core::adaptive_layout_solver::WORKSPACE_TOTAL_PRIMITIVE_CEILING;
use unbound_daw_core::workspace_perspective::{ActiveStudioSlotId, CommercialPerspectiveId};

#[test]
fn m14a_ui_combined_workspace_budget_never_exceeds_2400_across_themes_and_perspectives() {
    for theme in DawThemeId::ALL {
        for perspective in CommercialPerspectiveId::ALL {
            for (w, h, scale) in [
                (1024.0_f32, 720.0_f32, 1.0_f32),
                (1280.0, 800.0, 1.5),
                (1920.0, 1080.0, 1.25),
                (3840.0, 2160.0, 2.0),
            ] {
                let mut nav = PerspectiveNavBarState::for_theme(theme).with_viewport(w, h, scale);
                nav.apply_action(PerspectiveNavBarAction::SwitchPerspective(perspective));
                let mut palette =
                    QuickCommandPaletteState::for_theme(theme).with_viewport(w, h, scale);
                palette.apply_action(QuickCommandPaletteAction::SetQuery("kzs".to_owned()));

                let (_, nav_stats, grid) = build_perspective_nav_bar_commands_with_stats(&nav);
                let (_, overlay_stats, _) =
                    build_quick_command_palette_commands_with_stats(&palette);

                assert!(!grid.has_overlap());
                assert!(grid.all_within_viewport());
                assert!(nav_stats.within_nav_ceiling);
                assert!(overlay_stats.within_overlay_ceiling);

                let budget = nav.viewport_budget();
                let gate = ExclusiveDrawerRenderGate::new(nav.perspective.active_slot, budget);
                let audit = gate.audit_frame_total(
                    nav_stats.total_primitives,
                    overlay_stats.total_primitives,
                    budget.active_studio_budget,
                );
                assert!(audit.within_hard_ceiling);
                assert!(audit.combined_primitives <= WORKSPACE_TOTAL_PRIMITIVE_CEILING);
                for slot in ActiveStudioSlotId::ALL {
                    if slot != nav.perspective.active_slot {
                        assert_eq!(gate.slot_primitive_contribution(slot, 1000), 0);
                    }
                }
            }
        }
    }
}

#[test]
fn m14a_nav_production_sources_obey_all_hard_redlines() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/workspace_perspective/mod.rs",
        "crates/unbound-daw-core/src/workspace_perspective/model.rs",
        "crates/unbound-daw-core/src/workspace_perspective/registry.rs",
        "crates/unbound-daw-core/src/workspace_perspective/persistence.rs",
        "crates/unbound-daw-core/src/adaptive_layout_solver/mod.rs",
        "crates/unbound-daw-core/src/adaptive_layout_solver/tier.rs",
        "crates/unbound-daw-core/src/adaptive_layout_solver/solver.rs",
        "crates/unbound-daw-core/src/adaptive_layout_solver/budget.rs",
        "crates/unbound-daw-core/src/command_palette_index/mod.rs",
        "crates/unbound-daw-core/src/command_palette_index/index.rs",
        "crates/unbound-daw-core/src/command_palette_index/matcher.rs",
        "crates/unbound-daw-core/src/command_palette_index/shortcuts.rs",
        "crates/unbound-daw/src/views/perspective_nav_bar_ui/mod.rs",
        "crates/unbound-daw/src/views/perspective_nav_bar_ui/state.rs",
        "crates/unbound-daw/src/views/perspective_nav_bar_ui/top_bar.rs",
        "crates/unbound-daw/src/views/perspective_nav_bar_ui/drawer_rail.rs",
        "crates/unbound-daw/src/views/perspective_nav_bar_ui/exclusive_gate.rs",
        "crates/unbound-daw/src/views/quick_command_palette_ui/mod.rs",
        "crates/unbound-daw/src/views/quick_command_palette_ui/state.rs",
        "crates/unbound-daw/src/views/quick_command_palette_ui/palette_view.rs",
        "crates/unbound-daw/src/views/quick_command_palette_ui/layout_badge.rs",
    ];

    let slash_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let forbidden_unsafe = concat!("un", "safe ");
    let forbidden_extern = concat!("ex", "tern ");
    let forbidden_hashmap = concat!("Hash", "Map");
    let forbidden_hashset = concat!("Hash", "Set");
    let forbidden_unwrap = concat!(".un", "wrap(");
    let forbidden_expect = concat!(".ex", "pect(");
    let forbidden_panic = concat!("pa", "nic!(");
    let forbidden_rgba = concat!("Draw2dColor::", "Rgba");

    for rel in prod_files {
        let path = workspace_root.join(rel);
        let content = fs::read_to_string(&path).expect("read prod file");
        assert!(!content.contains(slash_comment), "comment in {rel}");
        assert!(!content.contains(block_comment), "block comment in {rel}");
        assert!(!content.contains(forbidden_unsafe), "unsafe in {rel}");
        assert!(!content.contains(forbidden_extern), "extern in {rel}");
        assert!(!content.contains(forbidden_hashmap), "HashMap in {rel}");
        assert!(!content.contains(forbidden_hashset), "HashSet in {rel}");
        assert!(!content.contains(forbidden_unwrap), "unwrap in {rel}");
        assert!(!content.contains(forbidden_expect), "expect in {rel}");
        assert!(!content.contains(forbidden_panic), "panic in {rel}");
        assert!(!content.contains(forbidden_rgba), "Rgba in {rel}");
    }
}
