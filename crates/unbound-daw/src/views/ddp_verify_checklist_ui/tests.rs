use unbound_ui::math::Vec2;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::DawThemeId;

use super::copy::UI_COPY_CATALOG;
use super::layout::{DdpVerifyHitTarget, compute_ddp_verify_layout, hit_test_ddp_verify_panel};
use super::render::build_ddp_verify_checklist_commands_with_stats;
use super::state::{
    ChecklistGateVerdict, ChecklistIssueSeverity, ChecklistVerdict, DDP_EXPECTED_FILE_COUNT,
    DDP_PLATFORM_TARGET_COUNT, DDP_VERIFY_CHECKLIST_MAX_PRIMITIVES,
    DDP_VERIFY_COMBINED_BUDGET_LIMIT, DdpFileKind, DdpVerifyAction, DdpVerifyChecklistState,
    DdpVerifyEvent, DeliveryPlatformTarget, FindingFilterMode, MASTER_DELIVERY_CONSOLE_BUDGET_REF,
};

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn copy_catalog_contains_simplified_chinese_labels() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(contains_cjk(entry));
    }
}

#[test]
fn ddp_file_manifest_covers_five_authoritative_files() {
    let state = DdpVerifyChecklistState::sample_passing();
    assert_eq!(state.files.len(), DDP_EXPECTED_FILE_COUNT);
    let expected = [
        DdpFileKind::DdpId,
        DdpFileKind::DdpMs,
        DdpFileKind::PqDescr,
        DdpFileKind::CdTextBin,
        DdpFileKind::ImageDat,
    ];
    for (idx, kind) in expected.into_iter().enumerate() {
        assert_eq!(state.files[idx].kind, kind);
        assert!(state.files[idx].is_verified());
    }
    assert_eq!(state.sha256_manifest_map().len(), DDP_EXPECTED_FILE_COUNT);
}

#[test]
fn platform_targets_cover_eight_profiles_and_roundtrip_verdicts() {
    let state = DdpVerifyChecklistState::sample_passing();
    assert_eq!(state.platforms.len(), DDP_PLATFORM_TARGET_COUNT);
    assert_eq!(DeliveryPlatformTarget::ALL.len(), DDP_PLATFORM_TARGET_COUNT);

    for (verdict, gate, severity) in [
        (
            ChecklistVerdict::Pass,
            ChecklistGateVerdict::Pass,
            ChecklistIssueSeverity::Info,
        ),
        (
            ChecklistVerdict::Warn,
            ChecklistGateVerdict::Warning,
            ChecklistIssueSeverity::Warning,
        ),
        (
            ChecklistVerdict::Fail,
            ChecklistGateVerdict::Reject,
            ChecklistIssueSeverity::Blocker,
        ),
    ] {
        assert_eq!(verdict.to_gate(), gate);
        assert_eq!(gate.to_verdict(), verdict);
        assert_eq!(verdict.to_severity(), severity);
        assert_eq!(severity.to_verdict(), verdict);
    }
}

#[test]
fn blockers_hard_block_approval_and_package_sealing() {
    let mut blocked = DdpVerifyChecklistState::sample_with_blockers();
    assert!(blocked.blocker_count() >= 4);
    assert!(!blocked.can_approve_release());
    assert!(!blocked.can_seal_package());

    blocked.apply_action(DdpVerifyAction::ApproveRelease);
    assert!(!blocked.approved_for_release);
    assert!(matches!(
        blocked.pending_events.last(),
        Some(DdpVerifyEvent::ReleaseBlocked { .. })
    ));

    blocked.apply_action(DdpVerifyAction::SealPackage);
    assert!(!blocked.package_sealed);
    assert!(matches!(
        blocked.pending_events.last(),
        Some(DdpVerifyEvent::PackageSealBlocked { .. })
    ));

    let mut clean = DdpVerifyChecklistState::sample_passing();
    assert_eq!(clean.blocker_count(), 0);
    assert!(clean.can_approve_release());
    clean.apply_action(DdpVerifyAction::ApproveRelease);
    assert!(clean.approved_for_release);
    clean.apply_action(DdpVerifyAction::SealPackage);
    assert!(clean.package_sealed);
}

#[test]
fn filter_and_md5_sidecar_actions_update_state() {
    let mut state = DdpVerifyChecklistState::sample_with_blockers();
    assert_eq!(state.filtered_findings().len(), 5);
    state.apply_action(DdpVerifyAction::SetFilter(
        FindingFilterMode::WarningAndBlocker,
    ));
    assert_eq!(state.filtered_findings().len(), 4);
    state.apply_action(DdpVerifyAction::SetFilter(FindingFilterMode::BlockerOnly));
    assert_eq!(state.filtered_findings().len(), 3);
    state.apply_action(DdpVerifyAction::CycleFilter);
    assert_eq!(state.filter, FindingFilterMode::All);

    assert!(!state.md5_sidecar_enabled);
    state.apply_action(DdpVerifyAction::ToggleMd5Sidecar);
    assert!(state.md5_sidecar_enabled);
}

#[test]
fn layout_hit_testing_covers_controls() {
    let layout = compute_ddp_verify_layout(920.0, 680.0);
    let center = |x: f32, y: f32, w: f32, h: f32| Vec2::new(x + w * 0.5, y + h * 0.5);
    assert_eq!(
        hit_test_ddp_verify_panel(
            &layout,
            center(
                layout.btn_verify_all.origin.x,
                layout.btn_verify_all.origin.y,
                layout.btn_verify_all.size.x,
                layout.btn_verify_all.size.y,
            ),
        ),
        Some(DdpVerifyHitTarget::VerifyAllButton)
    );
    assert_eq!(
        hit_test_ddp_verify_panel(
            &layout,
            center(
                layout.btn_seal.origin.x,
                layout.btn_seal.origin.y,
                layout.btn_seal.size.x,
                layout.btn_seal.size.y,
            ),
        ),
        Some(DdpVerifyHitTarget::SealPackageButton)
    );
    assert_eq!(
        hit_test_ddp_verify_panel(
            &layout,
            center(
                layout.file_rows[2].origin.x,
                layout.file_rows[2].origin.y,
                layout.file_rows[2].size.x,
                layout.file_rows[2].size.y,
            ),
        ),
        Some(DdpVerifyHitTarget::FileRow(2))
    );
    assert_eq!(
        hit_test_ddp_verify_panel(
            &layout,
            center(
                layout.platform_cards[7].origin.x,
                layout.platform_cards[7].origin.y,
                layout.platform_cards[7].size.x,
                layout.platform_cards[7].size.y,
            ),
        ),
        Some(DdpVerifyHitTarget::PlatformCard(7))
    );
}

#[test]
fn render_budget_and_four_theme_differentiation_hold() {
    let state = DdpVerifyChecklistState::sample_with_blockers();
    let mut signatures = Vec::with_capacity(DawThemeId::ALL.len());
    for theme in DawThemeId::ALL {
        let (cmds, stats) =
            build_ddp_verify_checklist_commands_with_stats(&state, 920.0, 680.0, theme);
        assert!(!stats.truncated);
        assert!(stats.command_count > 0);
        assert!(stats.command_count <= DDP_VERIFY_CHECKLIST_MAX_PRIMITIVES);
        assert!(
            stats.command_count + MASTER_DELIVERY_CONSOLE_BUDGET_REF
                <= DDP_VERIFY_COMBINED_BUDGET_LIMIT
        );
        let first_fill = cmds.iter().find_map(|cmd| match cmd {
            Draw2dCommand::RoundedRect { fill, .. } => Some(format!("{fill:?}")),
            _ => None,
        });
        signatures.push(first_fill);
    }
    for i in 0..signatures.len() {
        for j in (i + 1)..signatures.len() {
            assert_ne!(signatures[i], signatures[j]);
        }
    }
}
