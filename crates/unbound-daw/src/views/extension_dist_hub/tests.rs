use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    EXTENSION_HUB_MAX_PRIMITIVES, EXTENSION_HUB_PACK_COMBINED_MAX_PRIMITIVES,
    ExtensionDistHubAction, ExtensionDistHubState, ExtensionDistHubTab, ExtensionDistHubView,
    ExtensionItemVm, ExtensionTrustStatus, PassphraseStrength, SandboxHealthStatus,
    UI_COPY_CATALOG, apply_extension_hub_action, build_extension_dist_hub_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn assert_all_colors_are_tokens(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                assert!(matches!(fill, Draw2dColor::Token(_)));
                assert!(matches!(stroke, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Text { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            _ => {}
        }
    }
}

#[test]
fn four_themes_and_all_tabs_stay_within_1100_primitives_and_use_tokens() {
    let mut state = ExtensionDistHubState::demo();
    for idx in 0..40_usize {
        state.extensions.push(ExtensionItemVm {
            extension_id: format!("stress.ext.{idx:03}"),
            display_name_zh: format!("压测白盒扩展 #{idx}"),
            publisher_zh: "无界官方音频工坊".to_string(),
            version_label: "1.0.0".to_string(),
            trust_status: ExtensionTrustStatus::Verified,
            sandbox_status: SandboxHealthStatus::Healthy,
            missing_for_project: idx % 3 == 0,
            fault_count: 0,
        });
    }

    let rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        for tab in ExtensionDistHubTab::ALL {
            state.active_tab = tab;
            let mut cmds = Vec::new();
            let stats = ExtensionDistHubView::render_with_stats(&mut cmds, rect, theme, &state);
            assert!(stats.total_primitives > 0);
            assert!(stats.total_primitives <= EXTENSION_HUB_MAX_PRIMITIVES);
            assert!(EXTENSION_HUB_MAX_PRIMITIVES <= EXTENSION_HUB_PACK_COMBINED_MAX_PRIMITIVES);
            assert_all_colors_are_tokens(&cmds);
            let built =
                build_extension_dist_hub_commands(&state, Vec2::new(1280.0, 800.0), theme_id);
            assert_eq!(built.len(), stats.total_primitives);
        }
    }
}

#[test]
fn state_machine_covers_tabs_sandbox_trust_and_archive() {
    let mut state = ExtensionDistHubState::demo();

    apply_extension_hub_action(&mut state, ExtensionDistHubAction::SelectExtensionRow(1));
    assert_eq!(state.selected_ext_index, 1);
    apply_extension_hub_action(&mut state, ExtensionDistHubAction::RecoverSelectedSandbox);
    if let Some(ext) = state.selected_extension() {
        assert_eq!(ext.sandbox_status, SandboxHealthStatus::Healthy);
    } else {
        assert!(false);
    }

    apply_extension_hub_action(&mut state, ExtensionDistHubAction::ToggleSelectedBypass);
    if let Some(ext) = state.selected_extension() {
        assert_eq!(ext.sandbox_status, SandboxHealthStatus::SafeBypass);
    } else {
        assert!(false);
    }

    apply_extension_hub_action(
        &mut state,
        ExtensionDistHubAction::SelectTab(ExtensionDistHubTab::SecurityTrust),
    );
    let seq_before = state.crl_sequence;
    apply_extension_hub_action(&mut state, ExtensionDistHubAction::RevokeSelectedKey);
    assert_eq!(state.crl_sequence, seq_before + 1);
    if let Some(key) = state.selected_key() {
        assert!(key.revoked);
    } else {
        assert!(false);
    }
    apply_extension_hub_action(&mut state, ExtensionDistHubAction::RestoreSelectedKey);
    if let Some(key) = state.selected_key() {
        assert!(!key.revoked);
    } else {
        assert!(false);
    }

    apply_extension_hub_action(
        &mut state,
        ExtensionDistHubAction::SelectTab(ExtensionDistHubTab::ProjectArchive),
    );
    apply_extension_hub_action(
        &mut state,
        ExtensionDistHubAction::SetPassphraseStrength(PassphraseStrength::Weak),
    );
    apply_extension_hub_action(&mut state, ExtensionDistHubAction::SealArchive);
    assert_eq!(state.passphrase_strength, PassphraseStrength::Weak);

    apply_extension_hub_action(
        &mut state,
        ExtensionDistHubAction::SetPassphraseStrength(PassphraseStrength::Strong),
    );
    apply_extension_hub_action(&mut state, ExtensionDistHubAction::OpenArchive);

    apply_extension_hub_action(&mut state, ExtensionDistHubAction::FocusNext);
    assert_eq!(state.focus_index, 1);
    apply_extension_hub_action(&mut state, ExtensionDistHubAction::FocusPrev);
    assert_eq!(state.focus_index, 0);
}

#[test]
fn ui_copy_catalog_is_100_percent_simplified_chinese_without_ascii_letters() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
        assert!(
            !entry.chars().any(|c| c.is_ascii_alphabetic()),
            "ascii letter found in copy: {entry}"
        );
        assert!(seen.insert(entry), "duplicate copy entry: {entry}");
    }
}

#[test]
fn source_hygiene_redline_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/extension_dist_hub");
    let Ok(entries) = fs::read_dir(&dir) else {
        assert!(false);
        return;
    };
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let hash_map = ["Hash", "Map"].concat();
    let hash_set = ["Hash", "Set"].concat();
    let draw_rgba = ["Draw2dColor", "::", "Rgba"].concat();
    let kw_unsafe = ["un", "safe"].concat();
    let kw_extern = ["ex", "tern"].concat();
    let kw_transmute = ["trans", "mute"].concat();
    let kw_unwrap = [".un", "wrap("].concat();
    let kw_expect = [".ex", "pect("].concat();
    let kw_panic = ["pan", "ic!"].concat();
    let kw_todo = ["to", "do!"].concat();
    let kw_unimpl = ["unimple", "mented!"].concat();
    let kw_unreach = ["unreach", "able!"].concat();

    let mut checked = 0_usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            assert!(false);
            return;
        };
        assert!(!content.contains(&slash_slash));
        assert!(!content.contains(&slash_star));
        assert!(!content.contains(&hash_map));
        assert!(!content.contains(&hash_set));
        assert!(!content.contains(&draw_rgba));
        assert!(!content.contains(&kw_unsafe));
        assert!(!content.contains(&kw_extern));
        assert!(!content.contains(&kw_transmute));
        assert!(!content.contains(&kw_unwrap));
        assert!(!content.contains(&kw_expect));
        assert!(!content.contains(&kw_panic));
        assert!(!content.contains(&kw_todo));
        assert!(!content.contains(&kw_unimpl));
        assert!(!content.contains(&kw_unreach));
        checked += 1;
    }
    assert_eq!(checked, 5);
}
