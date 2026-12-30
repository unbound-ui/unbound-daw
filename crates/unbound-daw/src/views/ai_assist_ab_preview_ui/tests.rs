use std::fs;
use std::path::PathBuf;

use unbound_ui::math::{Rect, Vec2};

use crate::views::ai_assist_ab_preview_ui::{
    AB_SWITCH_BAR_BUDGET, ACTION_BAR_BUDGET, AiAssistAbColors, AiAssistAbLayout,
    COMBINED_UI_BUDGET_CEILING, COMBINED_W4_BUDGET_ALLOCATION, DIFF_TABLE_BUDGET,
    MIN_VIEWPORT_HEIGHT, MIN_VIEWPORT_WIDTH, MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET,
    MixAbActionOutcome, MixAbHitTarget, MixAbRollbackEvent, MixAbRollbackViewModel,
    MixAbSlotDisplay, TIMELINE_BUDGET, UI_COPY_CATALOG, build_ai_assist_ab_preview_commands,
    render_mix_ab_rollback_panel, sample_demo_view_model,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn all_four_themes_render_without_panic_and_within_budget() {
    let vm = sample_demo_view_model();
    for theme_id in DawThemeId::ALL {
        let count = render_mix_ab_rollback_panel(&vm, theme_id, 1280.0, 720.0);
        assert!(count > 0);
        assert!(
            count <= MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET,
            "theme {theme_id:?} rendered {count} primitives > {MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET}"
        );
    }
}

#[test]
fn combined_budget_safety_margin_with_w4_allocation() {
    let vm = sample_demo_view_model();
    let w5_count = render_mix_ab_rollback_panel(&vm, DawThemeId::Dark, 1440.0, 900.0);
    assert!(w5_count <= MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET);
    assert!(COMBINED_W4_BUDGET_ALLOCATION + w5_count <= COMBINED_UI_BUDGET_CEILING);
    assert!(
        COMBINED_W4_BUDGET_ALLOCATION + MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET
            <= COMBINED_UI_BUDGET_CEILING
    );
}

#[test]
fn render_sub_budgets_match_rfc_caps() {
    let vm = sample_demo_view_model();
    let (cmds, stats) =
        build_ai_assist_ab_preview_commands(&vm, DawThemeId::WarmAnalog, 1280.0, 760.0);
    assert_eq!(cmds.len(), stats.total_primitives);
    assert!(stats.switch_bar_primitives <= AB_SWITCH_BAR_BUDGET);
    assert!(stats.diff_table_primitives <= DIFF_TABLE_BUDGET);
    assert!(stats.timeline_primitives <= TIMELINE_BUDGET);
    assert!(stats.action_bar_primitives <= ACTION_BAR_BUDGET);
    assert!(stats.total_primitives <= MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET);
}

#[test]
fn compact_standard_and_4k_viewports_clamp_and_fit() {
    let vm = sample_demo_view_model();
    for (w, h) in [(320.0, 240.0), (1280.0, 720.0), (3840.0, 2160.0)] {
        let layout = AiAssistAbLayout::compute(
            Rect::new(0.0, 0.0, w, h),
            vm.visible_diff_count(),
            vm.visible_snapshot_count(),
        );
        assert!(layout.root_rect.size.x >= MIN_VIEWPORT_WIDTH);
        assert!(layout.root_rect.size.y >= MIN_VIEWPORT_HEIGHT);
        assert!(
            layout.action_bar_rect.origin.y + layout.action_bar_rect.size.y
                <= layout.root_rect.size.y
        );
        assert!(layout.switch_bar_rect.origin.x >= layout.root_rect.origin.x);
    }
}

#[test]
fn ab_slot_switching_and_loudness_match_events() {
    let mut vm = sample_demo_view_model();
    let out_a = vm.apply_event(MixAbRollbackEvent::SwitchSlot(MixAbSlotDisplay::BaselineA));
    assert!(matches!(out_a, MixAbActionOutcome::StateChanged { .. }));
    assert_eq!(vm.active_slot, MixAbSlotDisplay::BaselineA);

    let out_b = vm.apply_event(MixAbRollbackEvent::SwitchSlot(MixAbSlotDisplay::TweakedB));
    assert!(matches!(out_b, MixAbActionOutcome::StateChanged { .. }));
    assert_eq!(vm.active_slot, MixAbSlotDisplay::TweakedB);

    let initial_match = vm.loudness_match_enabled;
    let out_toggle = vm.apply_event(MixAbRollbackEvent::ToggleLoudnessMatch);
    assert!(matches!(
        out_toggle,
        MixAbActionOutcome::StateChanged { .. }
    ));
    assert_eq!(vm.loudness_match_enabled, !initial_match);
}

#[test]
fn commit_draft_event_respects_can_commit_flag() {
    let mut vm = sample_demo_view_model();
    vm.can_commit_draft = false;
    assert!(matches!(
        vm.apply_event(MixAbRollbackEvent::CommitDraft),
        MixAbActionOutcome::Blocked { .. }
    ));

    vm.can_commit_draft = true;
    assert!(matches!(
        vm.apply_event(MixAbRollbackEvent::CommitDraft),
        MixAbActionOutcome::CommitRequested { .. }
    ));
}

#[test]
fn snapshot_selection_and_restore_event_flow() {
    let mut vm = sample_demo_view_model();
    vm.selected_snapshot_id = None;
    assert!(matches!(
        vm.apply_event(MixAbRollbackEvent::RestoreSelectedSnapshot),
        MixAbActionOutcome::Blocked { .. }
    ));

    assert!(matches!(
        vm.apply_event(MixAbRollbackEvent::SelectSnapshot(99)),
        MixAbActionOutcome::Blocked { .. }
    ));

    assert!(matches!(
        vm.apply_event(MixAbRollbackEvent::SelectSnapshot(2)),
        MixAbActionOutcome::StateChanged { .. }
    ));
    assert_eq!(vm.selected_snapshot_id.as_deref(), Some("snap-03"));
    assert!(matches!(
        vm.apply_event(MixAbRollbackEvent::RestoreSelectedSnapshot),
        MixAbActionOutcome::RestoreRequested {
            snapshot_index: 2,
            ..
        }
    ));
}

#[test]
fn empty_and_overflow_lists_stay_within_primitive_budget() {
    let empty_vm = MixAbRollbackViewModel::default();
    let empty_count = render_mix_ab_rollback_panel(&empty_vm, DawThemeId::Light, 1024.0, 640.0);
    assert!(empty_count > 0);
    assert!(empty_count <= MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET);

    let mut overflow_vm = sample_demo_view_model();
    let extra_entry = overflow_vm.diff_entries.first().cloned();
    if let Some(item) = extra_entry {
        for _ in 0..12 {
            overflow_vm.diff_entries.push(item.clone());
        }
    }
    assert_eq!(overflow_vm.visible_diff_count(), 10);
    assert!(overflow_vm.overflow_diff_count() >= 10);
    let overflow_count =
        render_mix_ab_rollback_panel(&overflow_vm, DawThemeId::HighContrast, 1280.0, 720.0);
    assert!(overflow_count <= MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET);
}

#[test]
fn hit_test_maps_controls_and_guards_nan_and_outside() {
    let vm = sample_demo_view_model();
    let layout = AiAssistAbLayout::compute(
        Rect::new(0.0, 0.0, 1280.0, 760.0),
        vm.visible_diff_count(),
        vm.visible_snapshot_count(),
    );
    let center = |rect: Rect| {
        Vec2::new(
            rect.origin.x + rect.size.x * 0.5,
            rect.origin.y + rect.size.y * 0.5,
        )
    };
    assert_eq!(
        layout.hit_test(center(layout.slot_a_rect)),
        Some(MixAbHitTarget::SlotBaselineA)
    );
    assert_eq!(
        layout.hit_test(center(layout.slot_b_rect)),
        Some(MixAbHitTarget::SlotTweakedB)
    );
    assert_eq!(
        layout.hit_test(center(layout.loudness_toggle_rect)),
        Some(MixAbHitTarget::LoudnessMatchToggle)
    );
    assert_eq!(
        layout.hit_test(center(layout.commit_button_rect)),
        Some(MixAbHitTarget::CommitDraftButton)
    );
    assert_eq!(
        layout.hit_test(center(layout.restore_button_rect)),
        Some(MixAbHitTarget::RestoreSelectedButton)
    );
    assert_eq!(layout.hit_test(Vec2::new(f32::NAN, 10.0)), None);
    assert_eq!(layout.hit_test(Vec2::new(-10.0, -10.0)), None);
    assert_eq!(layout.hit_test(Vec2::new(5000.0, 5000.0)), None);
}

#[test]
fn theme_bridge_distinguishes_all_four_themes_and_keeps_contrast() {
    let palettes: Vec<AiAssistAbColors> = DawThemeId::ALL
        .into_iter()
        .map(AiAssistAbColors::for_theme)
        .collect();
    for palette in &palettes {
        let primary_ratio = contrast_ratio(palette.text_primary, palette.panel_bg);
        assert!(
            primary_ratio >= 4.5,
            "theme {:?} text contrast too low: {primary_ratio:.2}",
            palette.theme_id
        );
    }
    assert_ne!(palettes[0].canvas_bg, palettes[1].canvas_bg);
    assert_ne!(palettes[0].canvas_bg, palettes[2].canvas_bg);
    assert_ne!(palettes[0].canvas_bg, palettes[3].canvas_bg);
}

#[test]
fn copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.trim().is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry {key} missing Chinese text: {value}"
        );
    }
}

#[test]
fn source_files_satisfy_repo_redlines() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("ai_assist_ab_preview_ui");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let Ok(read_dir) = entries else {
        return;
    };
    let forbidden_rgba = ["Draw2dColor", "::", "Rgba"].concat();
    let forbidden_unsafe = ["un", "safe"].concat();
    let forbidden_extern = ["ex", "tern"].concat();
    let forbidden_hash_map = ["Hash", "Map"].concat();
    let forbidden_hash_set = ["Hash", "Set"].concat();
    let forbidden_unwrap = ["un", "wrap("].concat();
    let forbidden_expect = ["ex", "pect("].concat();
    let forbidden_panic = ["pa", "nic!("].concat();
    let forbidden_slash = ["/", "/"].concat();
    let forbidden_block = ["/", "*"].concat();

    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        for needle in [
            forbidden_rgba.as_str(),
            forbidden_unsafe.as_str(),
            forbidden_extern.as_str(),
            forbidden_hash_map.as_str(),
            forbidden_hash_set.as_str(),
            forbidden_unwrap.as_str(),
            forbidden_expect.as_str(),
            forbidden_panic.as_str(),
            forbidden_slash.as_str(),
            forbidden_block.as_str(),
        ] {
            assert!(
                !content.contains(needle),
                "forbidden token {needle:?} found in {}",
                path.display()
            );
        }
    }
}
