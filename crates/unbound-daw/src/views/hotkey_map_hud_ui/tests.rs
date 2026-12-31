use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

use super::*;

#[test]
fn all_four_themes_render_distinctly_within_primitive_budget() {
    let snapshot = HotkeyMapHudSnapshot::waiting_chord_sample();
    let mut previous_outputs: Vec<Vec<Draw2dCommand>> = Vec::new();

    for theme_id in DawThemeId::ALL {
        let output = HotkeyMapHudView::render_snapshot(
            &snapshot,
            Rect::new(0.0, 0.0, 1280.0, 720.0),
            StudioThemeTokens::for_theme(theme_id),
        );
        assert!(output.stats.total_primitives > 64);
        assert!(output.stats.total_primitives <= HOTKEY_MAP_HUD_MAX_PRIMITIVES);
        assert_eq!(output.commands.len(), output.stats.total_primitives);
        assert_eq!(output.hit_zones.len(), output.stats.hit_zone_count);

        for prev in &previous_outputs {
            assert_ne!(prev, &output.commands);
        }
        previous_outputs.push(output.commands);
    }

    assert_eq!(previous_outputs.len(), 4);
}

#[test]
fn idle_waiting_and_conflict_snapshots_stay_within_budget() {
    let snapshots = [
        HotkeyMapHudSnapshot::idle_sample(),
        HotkeyMapHudSnapshot::waiting_chord_sample(),
        HotkeyMapHudSnapshot::conflict_alert_sample(),
    ];

    for snapshot in &snapshots {
        let cmds =
            build_hotkey_map_hud_commands(snapshot, Vec2::new(1280.0, 720.0), DawThemeId::Dark);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= HOTKEY_MAP_HUD_MAX_PRIMITIVES);
    }
}

#[test]
fn stress_snapshot_is_capped_under_900_primitives() {
    let groups: Vec<HotkeyGroupSection> = (0..10)
        .map(|g| HotkeyGroupSection {
            group_id: format!("g{g}"),
            title: format!("分组 {g}"),
            scope: COPY_SCOPE_GLOBAL.to_string(),
            entries: (0..16)
                .map(|e| HotkeyShortcutEntry {
                    binding_id: format!("b{g}_{e}"),
                    chord_display: format!("Ctrl+{g} {e}"),
                    action_label: "测试动作".to_string(),
                    target_kind: if e % 2 == 0 {
                        HotkeyBindingKind::Command
                    } else {
                        HotkeyBindingKind::Macro
                    },
                    has_conflict: e == 0,
                    enabled: e != 1,
                })
                .collect(),
        })
        .collect();

    let snapshot = HotkeyMapHudSnapshot {
        theme_id: DawThemeId::HighContrast,
        active_scope: COPY_SCOPE_ARRANGE.to_string(),
        chord_buffer: vec![
            "Ctrl+K".to_string(),
            "Alt+1".to_string(),
            "Shift+B".to_string(),
            "X".to_string(),
            "Y".to_string(),
        ],
        remaining_timeout_ms: 950,
        timeout_budget_ms: 1200,
        pending_candidates: (0..12)
            .map(|i| HotkeyCandidateItem {
                binding_id: format!("cand_{i}"),
                chord_display: format!("Ctrl+K {i}"),
                action_label: "候选命令".to_string(),
                target_kind: HotkeyBindingKind::Command,
                scope: COPY_SCOPE_GLOBAL.to_string(),
            })
            .collect(),
        conflicts: (0..10)
            .map(|i| HotkeyConflictItem {
                kind: if i % 2 == 0 {
                    HotkeyConflictKind::Exact
                } else {
                    HotkeyConflictKind::PrefixShadow
                },
                scope: COPY_SCOPE_MIXER.to_string(),
                lhs_chord: "Ctrl+S".to_string(),
                lhs_label: "保存".to_string(),
                rhs_label: "分割".to_string(),
            })
            .collect(),
        groups,
        compact_mode: false,
        selected_group_index: Some(0),
    };

    let output = HotkeyMapHudView::render_snapshot(
        &snapshot,
        Rect::new(0.0, 0.0, 1440.0, 900.0),
        StudioThemeTokens::for_theme(DawThemeId::HighContrast),
    );
    assert!(output.stats.total_primitives <= HOTKEY_MAP_HUD_MAX_PRIMITIVES);
}

#[test]
fn hit_test_finds_header_buffer_and_conflict_targets() {
    let snapshot = HotkeyMapHudSnapshot::conflict_alert_sample();
    let output = HotkeyMapHudView::render_snapshot(
        &snapshot,
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        StudioThemeTokens::for_theme(DawThemeId::Dark),
    );

    let close_zone = output
        .hit_zones
        .iter()
        .find(|z| z.target == HotkeyHudHitTarget::CloseHud);
    assert!(close_zone.is_some());
    if let Some(zone) = close_zone {
        let center = Vec2::new(
            zone.rect.origin.x + zone.rect.size.x * 0.5,
            zone.rect.origin.y + zone.rect.size.y * 0.5,
        );
        assert_eq!(output.hit_test(center), Some(&HotkeyHudHitTarget::CloseHud));
    }

    let reset_zone = output
        .hit_zones
        .iter()
        .find(|z| z.target == HotkeyHudHitTarget::ResetChordBuffer);
    assert!(reset_zone.is_some());

    let conflict_zone = output
        .hit_zones
        .iter()
        .find(|z| z.target == HotkeyHudHitTarget::OpenConflict(0));
    assert!(conflict_zone.is_some());
}

#[test]
fn copy_catalog_is_simplified_chinese_only() {
    for entry in copy::UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}
