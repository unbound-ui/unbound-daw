use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use unbound_ui::math::{Rect, Vec2};

use crate::views::pack_manager::{
    PACK_MANAGER_MAX_PRIMITIVES, PackCategoryFilter, PackConflictChoice, PackListItemVm,
    PackManagerAction, PackManagerView, PackManagerViewState, PackTrustBadge, UI_COPY_CATALOG,
    apply_pack_manager_action, build_pack_manager_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[test]
fn four_themes_and_60_pack_stress_stay_within_1300_primitives() {
    let mut state = PackManagerViewState::demo();
    for idx in 0..60_usize {
        state.items.push(PackListItemVm {
            pack_id: format!("stress.pack.{idx:03}"),
            display_name_zh: format!("批量压测音色扩展包 #{idx}"),
            publisher_zh: "无界官方音色工坊".to_string(),
            version_label: "1.0.0".to_string(),
            category: PackCategoryFilter::Synth,
            tags_zh: BTreeSet::from(["合成器".to_string()]),
            trust_badge: PackTrustBadge::Official,
            installed: idx % 2 == 0,
            disk_bytes: 4 * 1024 * 1024,
            rollback_versions: vec!["0.9.0".to_string()],
        });
    }
    state.conflict_drawer_open = true;
    state.uninstall_confirm_open = true;

    let rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let mut cmds = Vec::new();
        let stats = PackManagerView::render_with_stats(&mut cmds, rect, theme, &state);
        assert!(stats.total_primitives > 0);
        assert!(stats.total_primitives <= PACK_MANAGER_MAX_PRIMITIVES);
        let built = build_pack_manager_commands(&state, Vec2::new(1280.0, 800.0), theme_id);
        assert_eq!(built.len(), stats.total_primitives);
    }
}

#[test]
fn state_machine_actions_cover_filters_install_rollback_conflict_and_uninstall() {
    let mut state = PackManagerViewState::demo();
    apply_pack_manager_action(
        &mut state,
        PackManagerAction::SelectCategory(PackCategoryFilter::DrumKit),
    );
    assert_eq!(state.filtered_indices().len(), 1);
    assert!(!state.selected_item().unwrap().installed);

    let before_bytes = state.used_bytes;
    apply_pack_manager_action(&mut state, PackManagerAction::InstallSelected);
    assert!(state.selected_item().unwrap().installed);
    assert!(state.used_bytes > before_bytes);

    apply_pack_manager_action(&mut state, PackManagerAction::ToggleConflictDrawer);
    assert!(state.conflict_drawer_open);
    apply_pack_manager_action(
        &mut state,
        PackManagerAction::SetConflictChoice(PackConflictChoice::RenameCopy),
    );
    assert!(!state.conflict_drawer_open);
    assert_eq!(state.conflict_choice, PackConflictChoice::RenameCopy);

    apply_pack_manager_action(&mut state, PackManagerAction::RequestUninstall);
    assert!(state.uninstall_confirm_open);
    apply_pack_manager_action(&mut state, PackManagerAction::ConfirmUninstall);
    assert!(!state.uninstall_confirm_open);
    assert!(!state.selected_item().unwrap().installed);
    assert_eq!(state.used_bytes, before_bytes);

    apply_pack_manager_action(
        &mut state,
        PackManagerAction::SelectCategory(PackCategoryFilter::Synth),
    );
    apply_pack_manager_action(&mut state, PackManagerAction::RollbackSelected);
    assert_eq!(state.selected_item().unwrap().version_label, "1.1.0");

    apply_pack_manager_action(&mut state, PackManagerAction::FocusNext);
    assert_eq!(state.focus_index, 1);
    apply_pack_manager_action(&mut state, PackManagerAction::FocusPrev);
    assert_eq!(state.focus_index, 0);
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
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/pack_manager");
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
