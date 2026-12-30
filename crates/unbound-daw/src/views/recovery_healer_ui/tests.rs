use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use unbound_ui::math::{Rect, Vec2};

use crate::views::pack_manager::{
    PACK_RECOVERY_COMBINED_MAX_PRIMITIVES, PackManagerView, PackManagerViewState,
};
use crate::views::recovery_healer_ui::{
    DriverBannerLevel, RECOVERY_HEALER_MAX_PRIMITIVES, RecoveryHealerAction,
    RecoveryHealerLayoutMetrics, RecoveryHealerView, RecoveryHealerWizardState, RecoveryWizardTab,
    UI_COPY_CATALOG, apply_recovery_healer_action, build_recovery_healer_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[test]
fn four_themes_budget_and_combined_w4_w5_under_2350() {
    let pack_state = PackManagerViewState::demo();
    let healer_state = RecoveryHealerWizardState::demo();
    let rect = Rect::new(0.0, 0.0, 1280.0, 800.0);

    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let mut healer_cmds = Vec::new();
        let healer_stats =
            RecoveryHealerView::render_with_stats(&mut healer_cmds, rect, theme, &healer_state);
        assert!(healer_stats.total_primitives > 0);
        assert!(healer_stats.total_primitives <= RECOVERY_HEALER_MAX_PRIMITIVES);

        let mut pack_cmds = Vec::new();
        let pack_stats =
            PackManagerView::render_with_stats(&mut pack_cmds, rect, theme, &pack_state);
        let combined = pack_stats.total_primitives + healer_stats.total_primitives;
        assert!(combined <= PACK_RECOVERY_COMBINED_MAX_PRIMITIVES);
        assert!(combined <= 2400);

        let built =
            build_recovery_healer_commands(&healer_state, Vec2::new(1280.0, 800.0), theme_id);
        assert_eq!(built.len(), healer_stats.total_primitives);
    }
}

#[test]
fn viewport_layout_1280x800_and_1024x720_hidpi_no_overlap() {
    for (w, h) in [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)] {
        let rect = Rect::new(0.0, 0.0, w, h);
        let layout = RecoveryHealerLayoutMetrics::compute(rect, true);
        assert!(layout.banner_rect.size.x > 0.0 && layout.banner_rect.size.y > 0.0);
        assert!(
            layout.tabs_rect.origin.y >= layout.banner_rect.origin.y + layout.banner_rect.size.y
        );
        assert!(layout.body_rect.origin.y >= layout.tabs_rect.origin.y + layout.tabs_rect.size.y);
        assert!(layout.footer_rect.origin.y >= layout.body_rect.origin.y + layout.body_rect.size.y);
    }
}

#[test]
fn four_compound_states_and_keyboard_navigation() {
    let mut state = RecoveryHealerWizardState::demo();
    state.driver_level = DriverBannerLevel::SilentClockMode;
    state.active_tab = RecoveryWizardTab::DriverHeal;
    let theme = StudioThemeTokens::for_theme(DawThemeId::Dark);
    let rect = Rect::new(0.0, 0.0, 1280.0, 800.0);

    for tab in RecoveryWizardTab::ALL {
        apply_recovery_healer_action(&mut state, RecoveryHealerAction::SelectTab(tab));
        let mut cmds = Vec::new();
        let stats = RecoveryHealerView::render_with_stats(&mut cmds, rect, theme, &state);
        assert!(stats.total_primitives <= RECOVERY_HEALER_MAX_PRIMITIVES);
    }

    state.focus_index = 0;
    apply_recovery_healer_action(&mut state, RecoveryHealerAction::ActivateFocused);
    assert_eq!(state.driver_level, DriverBannerLevel::Healthy);

    apply_recovery_healer_action(&mut state, RecoveryHealerAction::FocusNext);
    assert_eq!(state.focus_index, 1);
    apply_recovery_healer_action(&mut state, RecoveryHealerAction::FocusPrev);
    assert_eq!(state.focus_index, 0);

    apply_recovery_healer_action(
        &mut state,
        RecoveryHealerAction::SelectTab(RecoveryWizardTab::ProjectRepair),
    );
    apply_recovery_healer_action(&mut state, RecoveryHealerAction::ApplyOneClickRepair);
    assert!(state.repair_diff.as_ref().unwrap().repaired_applied);

    apply_recovery_healer_action(
        &mut state,
        RecoveryHealerAction::SelectTab(RecoveryWizardTab::CacheCleanup),
    );
    apply_recovery_healer_action(&mut state, RecoveryHealerAction::CleanOrphanCache);
    assert_eq!(state.reclaimable_files, 0);
    assert_eq!(state.reclaimable_bytes, 0);

    apply_recovery_healer_action(&mut state, RecoveryHealerAction::EscapeCancel);
    assert!(state.banner_dismissed);
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "Ed25519",
        "SHA-256",
        "Merkle",
        "JSON",
        "TLV",
        "Schema",
        "Sandbox",
        "Panic",
        "NullClock",
        "Quarantine",
        "L1/L2/L3",
        "Lease",
        "PACK-W",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        "Rgba",
        "RFC",
        "ADR",
    ];
    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
        for term in forbidden {
            assert!(
                !entry.contains(term),
                "forbidden jargon `{term}` in copy: {entry}"
            );
        }
        seen.insert(entry);
    }
    assert_eq!(seen.len(), UI_COPY_CATALOG.len());
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/recovery_healer_ui");
    let entries = fs::read_dir(&dir).unwrap();
    let mut checked = BTreeSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).unwrap();
        assert!(!content.contains(concat!("/", "/")), "comment in {name}");
        assert!(
            !content.contains(concat!("/", "*")),
            "block comment in {name}"
        );
        if name != "tests.rs" {
            for forbidden in [
                "unsafe",
                "extern ",
                concat!("Hash", "Map"),
                concat!("Hash", "Set"),
                ".unwrap(",
                ".expect(",
                "panic!(",
                "Rgba8::new",
                "Draw2dColor::rgba",
            ] {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token {forbidden} in {name}"
                );
            }
        }
        checked.insert(name);
    }
    assert!(checked.len() >= 7);
}
