use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;
use unbound_ui::theme::ThemeKind;

use crate::views::crash_recovery_ui::copy::{
    UI_COPY_CATALOG, format_bytes_zh, format_completion_report_zh, format_crash_time_zh,
    format_discard_summary_zh, format_disk_preflight_deficit_zh, format_disk_preflight_passed_zh,
    format_duration_zh, format_export_eta_zh, format_memory_ratio_zh, format_release_result_zh,
    format_version_delta_zh,
};
use crate::views::crash_recovery_ui::{
    CRASH_RECOVERY_MAX_FRAME_PRIMITIVES, CorruptFrameDiagnostic, CorruptFrameReason,
    CrashRecoveryHarnessApp, CrashRecoveryPalette, CrashRecoveryUiAction,
    CrashRecoveryViewportMetrics, CrashRecoveryWorkspaceState, DiskPreflightStatus, ExportStage,
    MemoryBudgetHudState, MemoryPressureLevel, MemoryReleaseCommand, RecoveryDialogEvent,
    RecoveryDialogFsm, RecoveryDialogState, RecoveryErrorKind, RecoveryErrorNotice,
    RecoveryFsmEffect, RecoverySessionCard, RecoverySummary, RecoveryTransitionError,
    RecoveryUserChoice, StemExportProgressItem, StemExportStatus, StreamingExportMonitorState,
    WalIntegrityLevel, count_full_frame_primitives,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn sample_intact_card(id: &str, name: &str) -> RecoverySessionCard {
    RecoverySessionCard {
        session_id: id.to_string(),
        project_name: name.to_string(),
        saved_version: 10,
        wal_recoverable_version: 16,
        delta_transaction_count: 6,
        crash_timestamp_label: "2026-12-30 11:00:00".to_string(),
        crash_timestamp_unix_secs: 1_798_599_600,
        integrity_level: WalIntegrityLevel::Intact,
        tail_frame_healed: false,
        diagnostics: Vec::new(),
    }
}

fn sample_tail_repaired_card(id: &str, name: &str) -> RecoverySessionCard {
    RecoverySessionCard {
        session_id: id.to_string(),
        project_name: name.to_string(),
        saved_version: 22,
        wal_recoverable_version: 31,
        delta_transaction_count: 9,
        crash_timestamp_label: "2026-12-30 11:30:12".to_string(),
        crash_timestamp_unix_secs: 1_798_601_412,
        integrity_level: WalIntegrityLevel::TailRepaired,
        tail_frame_healed: true,
        diagnostics: vec![CorruptFrameDiagnostic {
            frame_index: 31,
            byte_offset: 92_160,
            reason: CorruptFrameReason::TruncatedTail,
            auto_healed: true,
            preserved_prefix_txs: 9,
        }],
    }
}

fn sample_corrupt_card(id: &str, name: &str) -> RecoverySessionCard {
    RecoverySessionCard {
        session_id: id.to_string(),
        project_name: name.to_string(),
        saved_version: 5,
        wal_recoverable_version: 7,
        delta_transaction_count: 2,
        crash_timestamp_label: "2026-12-30 09:12:45".to_string(),
        crash_timestamp_unix_secs: 1_798_593_165,
        integrity_level: WalIntegrityLevel::PartialCorrupt,
        tail_frame_healed: false,
        diagnostics: vec![CorruptFrameDiagnostic {
            frame_index: 6,
            byte_offset: 40_960,
            reason: CorruptFrameReason::ChecksumMismatch,
            auto_healed: false,
            preserved_prefix_txs: 1,
        }],
    }
}

fn prompting_fsm_with_two_cards() -> RecoveryDialogFsm {
    let mut fsm = RecoveryDialogFsm::new();
    let _ = fsm.transition(RecoveryDialogEvent::StartScan);
    let _ = fsm.transition(RecoveryDialogEvent::ScanFinished(vec![
        sample_tail_repaired_card("s1", "管弦母带工程"),
        sample_intact_card("s2", "鼓组采样编曲"),
    ]));
    fsm
}

#[test]
fn zero_hardcoded_rgba_comments_and_redlines_guard() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let module_dir = manifest_dir.join("src/views/crash_recovery_ui");
    let entries = fs::read_dir(&module_dir).expect("read crash_recovery_ui dir");

    let pat_rgba = concat!("Draw2dColor::", "Rgba");
    let pat_u = concat!("uns", "afe ");
    let pat_e = concat!("ext", "ern ");
    let pat_hm = concat!("Hash", "Map");
    let pat_hs = concat!("Hash", "Set");
    let pat_line_comment = concat!("/", "/");
    let pat_block_comment = concat!("/", "*");
    let pat_unwrap = concat!(".unw", "rap()");
    let pat_expect = concat!(".exp", "ect(");
    let pat_panic = concat!("pan", "ic!(");
    let pat_unreach = concat!("unreach", "able!(");

    let mut checked = 0usize;
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let source = fs::read_to_string(&path).expect("read rs file");
        assert!(
            !source.contains(pat_rgba),
            "hardcoded rgba found in {}",
            path.display()
        );
        assert!(
            !source.contains(pat_u),
            "redline u found in {}",
            path.display()
        );
        assert!(
            !source.contains(pat_e),
            "redline e found in {}",
            path.display()
        );
        assert!(
            !source.contains(pat_hm),
            "redline hm found in {}",
            path.display()
        );
        assert!(
            !source.contains(pat_hs),
            "redline hs found in {}",
            path.display()
        );
        assert!(
            !source.contains(pat_line_comment),
            "line comment found in {}",
            path.display()
        );
        assert!(
            !source.contains(pat_block_comment),
            "block comment found in {}",
            path.display()
        );
        if file_name != "tests.rs" {
            assert!(
                !source.contains(pat_unwrap),
                "unwrap found in prod file {}",
                path.display()
            );
            assert!(
                !source.contains(pat_expect),
                "expect found in prod file {}",
                path.display()
            );
            assert!(
                !source.contains(pat_panic),
                "panic found in prod file {}",
                path.display()
            );
            assert!(
                !source.contains(pat_unreach),
                "unreachable found in prod file {}",
                path.display()
            );
        }
        checked += 1;
    }
    assert!(checked >= 6);
}

#[test]
fn crash_recovery_ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("W", "AL"),
        concat!("L", "RU"),
        concat!("O", "OM"),
        concat!("R", "PO"),
        concat!("H", "UD"),
        concat!("L", "SN"),
        concat!("C", "RC"),
        concat!("JS", "ON"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
        concat!("Lava", "pipe"),
        concat!("Tok", "en"),
        concat!("UU", "ID"),
        concat!("/", "tmp"),
        concat!("C:", "\\"),
    ];

    let mut samples: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_string()).collect();
    samples.push(format_bytes_zh(512));
    samples.push(format_bytes_zh(2048));
    samples.push(format_bytes_zh(128 * 1024 * 1024));
    samples.push(format_bytes_zh(2 * 1024 * 1024 * 1024));
    samples.push(format_duration_zh(125.0));
    samples.push(format_version_delta_zh(10, 18, 8));
    samples.push(format_crash_time_zh("2026-12-30 11:42:18"));
    samples.push(format_discard_summary_zh("交响母带", 12));
    samples.push(format_memory_ratio_zh(
        "撤销历史占比",
        64 * 1024 * 1024,
        25.0,
    ));
    samples.push(format_release_result_zh(96 * 1024 * 1024, 60));
    samples.push(format_disk_preflight_passed_zh(
        1024 * 1024 * 1024,
        10 * 1024 * 1024 * 1024,
    ));
    samples.push(format_disk_preflight_deficit_zh(
        10 * 1024 * 1024 * 1024,
        2 * 1024 * 1024 * 1024,
        8 * 1024 * 1024 * 1024,
    ));
    samples.push(format_export_eta_zh(30.0, Some(45.0)));
    samples.push(format_export_eta_zh(15.0, None));
    samples.push(format_completion_report_zh(8, 512 * 1024 * 1024, 92.0));

    for entry in &samples {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}

#[test]
fn four_theme_wcag_contrast_audit_passes() {
    for theme_id in DawThemeId::ALL {
        let palette = CrashRecoveryPalette::from_theme(theme_id);
        let min_body = theme_id.min_body_contrast_ratio();
        let min_ui = theme_id.min_ui_contrast_ratio();
        for (slot, fg, bg, is_body) in palette.contrast_audit_pairs() {
            let ratio = contrast_ratio(fg, bg);
            let required = if is_body { min_body } else { min_ui };
            assert!(
                ratio >= required,
                "theme {:?} slot {slot} contrast {ratio:.2} < {required:.2}",
                theme_id
            );
        }
    }
}

#[test]
fn fsm_01_initial_state_is_hidden_and_non_blocking() {
    let fsm = RecoveryDialogFsm::new();
    assert_eq!(fsm.state(), &RecoveryDialogState::Hidden);
    assert!(!fsm.is_blocking_startup());
    assert!(fsm.is_wal_protected());
    assert_eq!(fsm.selected_session_id(), None);
}

#[test]
fn fsm_02_hidden_to_scanning_legal() {
    let mut fsm = RecoveryDialogFsm::new();
    let eff = fsm
        .transition(RecoveryDialogEvent::StartScan)
        .expect("start scan");
    assert_eq!(eff, RecoveryFsmEffect::BeginStartupScan);
    assert_eq!(fsm.state(), &RecoveryDialogState::Scanning);
    assert!(fsm.is_blocking_startup());
}

#[test]
fn fsm_03_scanning_empty_returns_to_hidden() {
    let mut fsm = RecoveryDialogFsm::new();
    let _ = fsm
        .transition(RecoveryDialogEvent::StartScan)
        .expect("scan");
    let eff = fsm
        .transition(RecoveryDialogEvent::ScanFinished(Vec::new()))
        .expect("empty finish");
    assert_eq!(eff, RecoveryFsmEffect::StartupUnblockedHidden);
    assert_eq!(fsm.state(), &RecoveryDialogState::Hidden);
    assert!(!fsm.is_blocking_startup());
}

#[test]
fn fsm_04_scanning_with_cards_enters_prompting_and_selects_first() {
    let mut fsm = RecoveryDialogFsm::new();
    let _ = fsm
        .transition(RecoveryDialogEvent::StartScan)
        .expect("scan");
    let eff = fsm
        .transition(RecoveryDialogEvent::ScanFinished(vec![
            sample_tail_repaired_card("s1", "主工程"),
            sample_intact_card("s2", "副工程"),
        ]))
        .expect("prompting");
    assert_eq!(eff, RecoveryFsmEffect::PromptReady { candidate_count: 2 });
    assert_eq!(fsm.selected_session_id(), Some("s1"));
    assert!(matches!(fsm.state(), RecoveryDialogState::Prompting(c) if c.len() == 2));
}

#[test]
fn fsm_05_scanning_failed_preserves_wal_and_enters_failed() {
    let mut fsm = RecoveryDialogFsm::new();
    let _ = fsm
        .transition(RecoveryDialogEvent::StartScan)
        .expect("scan");
    let _ = fsm
        .transition(RecoveryDialogEvent::ScanFailed(RecoveryErrorNotice {
            kind: RecoveryErrorKind::IoReadFailure,
            message: RecoveryErrorKind::IoReadFailure
                .default_message()
                .to_string(),
            can_retry_prompting: false,
            wal_preserved: false,
        }))
        .expect("scan failed");
    assert!(fsm.is_wal_protected());
    assert!(matches!(
        fsm.state(),
        RecoveryDialogState::Failed(notice) if notice.wal_preserved
    ));
}

#[test]
fn fsm_06_prompting_select_session_updates_selection() {
    let mut fsm = prompting_fsm_with_two_cards();
    let _ = fsm
        .transition(RecoveryDialogEvent::SelectSession("s2".to_string()))
        .expect("select s2");
    assert_eq!(fsm.selected_session_id(), Some("s2"));
}

#[test]
fn fsm_07_prompting_select_unknown_session_rejected() {
    let mut fsm = prompting_fsm_with_two_cards();
    let err = fsm
        .transition(RecoveryDialogEvent::SelectSession("missing".to_string()))
        .expect_err("unknown session");
    assert_eq!(err, RecoveryTransitionError::SessionNotFound);
    assert_eq!(fsm.selected_session_id(), Some("s1"));
}

#[test]
fn fsm_08_prompting_select_empty_session_rejected() {
    let mut fsm = prompting_fsm_with_two_cards();
    let err = fsm
        .transition(RecoveryDialogEvent::SelectSession("   ".to_string()))
        .expect_err("empty id");
    assert_eq!(err, RecoveryTransitionError::EmptySessionId);
}

#[test]
fn fsm_09_prompting_restore_latest_intact_or_tail_repaired_succeeds() {
    let mut fsm = prompting_fsm_with_two_cards();
    let eff = fsm
        .transition(RecoveryDialogEvent::ChooseRestoreLatest {
            session_id: "s1".to_string(),
        })
        .expect("restore");
    assert_eq!(
        eff,
        RecoveryFsmEffect::DispatchChoice(RecoveryUserChoice::RestoreLatestUnsaved {
            session_id: "s1".to_string(),
        })
    );
    assert!(matches!(
        fsm.state(),
        RecoveryDialogState::ApplyingAction(RecoveryUserChoice::RestoreLatestUnsaved { .. })
    ));
}

#[test]
fn fsm_10_prompting_restore_latest_blocked_on_partial_corrupt() {
    let mut fsm = RecoveryDialogFsm::new();
    let _ = fsm
        .transition(RecoveryDialogEvent::StartScan)
        .expect("scan");
    let _ = fsm
        .transition(RecoveryDialogEvent::ScanFinished(vec![
            sample_corrupt_card("sc", "受损工程"),
        ]))
        .expect("prompting");
    let err = fsm
        .transition(RecoveryDialogEvent::ChooseRestoreLatest {
            session_id: "sc".to_string(),
        })
        .expect_err("must block direct restore on partial corrupt");
    assert_eq!(
        err,
        RecoveryTransitionError::IntegrityRequiresCopyOrDiagnostics
    );
    assert!(matches!(fsm.state(), RecoveryDialogState::Prompting(_)));
}

#[test]
fn fsm_11_prompting_save_as_copy_allowed_even_for_partial_corrupt() {
    let mut fsm = RecoveryDialogFsm::new();
    let _ = fsm
        .transition(RecoveryDialogEvent::StartScan)
        .expect("scan");
    let _ = fsm
        .transition(RecoveryDialogEvent::ScanFinished(vec![
            sample_corrupt_card("sc", "受损工程"),
        ]))
        .expect("prompting");
    let eff = fsm
        .transition(RecoveryDialogEvent::ChooseSaveAsCopy {
            session_id: "sc".to_string(),
        })
        .expect("save as copy");
    assert_eq!(
        eff,
        RecoveryFsmEffect::DispatchChoice(RecoveryUserChoice::SaveAsNewProjectCopy {
            session_id: "sc".to_string(),
        })
    );
}

#[test]
fn fsm_12_prompting_inspect_and_close_diagnostics_drawer() {
    let mut fsm = prompting_fsm_with_two_cards();
    let eff = fsm
        .transition(RecoveryDialogEvent::ChooseInspectDiagnostics {
            session_id: "s1".to_string(),
        })
        .expect("open diag");
    assert_eq!(
        eff,
        RecoveryFsmEffect::DiagnosticsOpened {
            session_id: "s1".to_string()
        }
    );
    assert!(fsm.is_diagnostic_drawer_open());
    assert!(matches!(fsm.state(), RecoveryDialogState::Prompting(_)));

    let close_eff = fsm
        .transition(RecoveryDialogEvent::CloseDiagnostics)
        .expect("close diag");
    assert_eq!(close_eff, RecoveryFsmEffect::DiagnosticsClosed);
    assert!(!fsm.is_diagnostic_drawer_open());
}

#[test]
fn fsm_13_ignore_and_clean_requires_two_step_confirmation() {
    let mut fsm = prompting_fsm_with_two_cards();
    let err = fsm
        .transition(RecoveryDialogEvent::ConfirmIgnoreAndClean {
            session_id: "s1".to_string(),
        })
        .expect_err("cannot confirm before requesting");
    assert_eq!(err, RecoveryTransitionError::DiscardConfirmationRequired);
    assert!(fsm.is_wal_protected());
}

#[test]
fn fsm_14_request_then_cancel_discard_preserves_wal() {
    let mut fsm = prompting_fsm_with_two_cards();
    let req_eff = fsm
        .transition(RecoveryDialogEvent::RequestIgnoreAndClean {
            session_id: "s1".to_string(),
        })
        .expect("request discard");
    assert_eq!(
        req_eff,
        RecoveryFsmEffect::AwaitingDiscardConfirmation {
            session_id: "s1".to_string()
        }
    );
    assert!(fsm.pending_discard_confirmation().is_some());

    let cancel_eff = fsm
        .transition(RecoveryDialogEvent::CancelIgnoreAndClean)
        .expect("cancel discard");
    assert_eq!(cancel_eff, RecoveryFsmEffect::DiscardConfirmationCancelled);
    assert!(fsm.pending_discard_confirmation().is_none());
    assert!(fsm.is_wal_protected());
}

#[test]
fn fsm_15_confirm_discard_with_mismatched_session_rejected() {
    let mut fsm = prompting_fsm_with_two_cards();
    let _ = fsm
        .transition(RecoveryDialogEvent::RequestIgnoreAndClean {
            session_id: "s1".to_string(),
        })
        .expect("request");
    let err = fsm
        .transition(RecoveryDialogEvent::ConfirmIgnoreAndClean {
            session_id: "s2".to_string(),
        })
        .expect_err("mismatch");
    assert_eq!(err, RecoveryTransitionError::DiscardSessionMismatch);
    assert!(fsm.is_wal_protected());
}

#[test]
fn fsm_16_request_then_confirm_discard_dispatches_choice() {
    let mut fsm = prompting_fsm_with_two_cards();
    let _ = fsm
        .transition(RecoveryDialogEvent::RequestIgnoreAndClean {
            session_id: "s1".to_string(),
        })
        .expect("request");
    let eff = fsm
        .transition(RecoveryDialogEvent::ConfirmIgnoreAndClean {
            session_id: "s1".to_string(),
        })
        .expect("confirm");
    assert_eq!(
        eff,
        RecoveryFsmEffect::DispatchChoice(RecoveryUserChoice::IgnoreAndCleanDraft {
            session_id: "s1".to_string(),
        })
    );
    assert!(matches!(
        fsm.state(),
        RecoveryDialogState::ApplyingAction(RecoveryUserChoice::IgnoreAndCleanDraft { .. })
    ));
}

#[test]
fn fsm_17_applying_restore_succeeds_to_completed() {
    let mut fsm = prompting_fsm_with_two_cards();
    let _ = fsm
        .transition(RecoveryDialogEvent::ChooseRestoreLatest {
            session_id: "s1".to_string(),
        })
        .expect("restore");
    let summary = RecoverySummary {
        choice: RecoveryUserChoice::RestoreLatestUnsaved {
            session_id: "s1".to_string(),
        },
        project_name: "管弦母带工程".to_string(),
        restored_version: 31,
        replayed_transactions: 9,
        created_copy: false,
        cleaned_drafts: 0,
        can_enter_workspace: true,
    };
    let eff = fsm
        .transition(RecoveryDialogEvent::ActionSucceeded(summary.clone()))
        .expect("succeeded");
    assert_eq!(
        eff,
        RecoveryFsmEffect::FlowCompleted {
            can_enter_workspace: true
        }
    );
    assert_eq!(fsm.state(), &RecoveryDialogState::Completed(summary));
    assert!(!fsm.is_blocking_startup());
}

#[test]
fn fsm_18_applying_discard_succeeds_marks_wal_cleaned() {
    let mut fsm = prompting_fsm_with_two_cards();
    let _ = fsm
        .transition(RecoveryDialogEvent::RequestIgnoreAndClean {
            session_id: "s1".to_string(),
        })
        .expect("req");
    let _ = fsm
        .transition(RecoveryDialogEvent::ConfirmIgnoreAndClean {
            session_id: "s1".to_string(),
        })
        .expect("confirm");
    let _ = fsm
        .transition(RecoveryDialogEvent::ActionSucceeded(RecoverySummary {
            choice: RecoveryUserChoice::IgnoreAndCleanDraft {
                session_id: "s1".to_string(),
            },
            project_name: "管弦母带工程".to_string(),
            restored_version: 22,
            replayed_transactions: 0,
            created_copy: false,
            cleaned_drafts: 1,
            can_enter_workspace: true,
        }))
        .expect("done");
    assert!(!fsm.is_wal_protected());
}

#[test]
fn fsm_19_applying_failed_preserves_wal_and_retries_safely_to_prompting() {
    let mut fsm = prompting_fsm_with_two_cards();
    let _ = fsm
        .transition(RecoveryDialogEvent::ChooseSaveAsCopy {
            session_id: "s1".to_string(),
        })
        .expect("copy");
    let _ = fsm
        .transition(RecoveryDialogEvent::ActionFailed(RecoveryErrorNotice {
            kind: RecoveryErrorKind::CopyTargetDenied,
            message: RecoveryErrorKind::CopyTargetDenied
                .default_message()
                .to_string(),
            can_retry_prompting: true,
            wal_preserved: false,
        }))
        .expect("failed");
    assert!(fsm.is_wal_protected());
    assert!(!fsm.is_blocking_startup());

    let retry_eff = fsm
        .transition(RecoveryDialogEvent::RetryToPrompting)
        .expect("retry");
    assert_eq!(retry_eff, RecoveryFsmEffect::RecoveredToSafePrompting);
    assert!(matches!(fsm.state(), RecoveryDialogState::Prompting(c) if c.len() == 2));
}

#[test]
fn fsm_20_failed_without_retry_unblocks_startup_to_hidden() {
    let mut fsm = RecoveryDialogFsm::new();
    let _ = fsm
        .transition(RecoveryDialogEvent::StartScan)
        .expect("scan");
    let _ = fsm
        .transition(RecoveryDialogEvent::ScanFailed(RecoveryErrorNotice {
            kind: RecoveryErrorKind::IoReadFailure,
            message: RecoveryErrorKind::IoReadFailure
                .default_message()
                .to_string(),
            can_retry_prompting: false,
            wal_preserved: true,
        }))
        .expect("failed");
    let eff = fsm
        .transition(RecoveryDialogEvent::RetryToPrompting)
        .expect("unblock");
    assert_eq!(eff, RecoveryFsmEffect::StartupUnblockedHidden);
    assert_eq!(fsm.state(), &RecoveryDialogState::Hidden);
    assert!(fsm.is_wal_protected());
}

#[test]
fn fsm_21_safe_skip_from_prompting_never_deletes_wal_and_unblocks() {
    let mut fsm = prompting_fsm_with_two_cards();
    let eff = fsm
        .transition(RecoveryDialogEvent::SafeSkipToWorkspace)
        .expect("skip");
    assert_eq!(eff, RecoveryFsmEffect::StartupUnblockedHidden);
    assert_eq!(fsm.state(), &RecoveryDialogState::Hidden);
    assert!(fsm.is_wal_protected());
    assert!(!fsm.is_blocking_startup());
}

#[test]
fn fsm_22_safe_skip_from_scanning_unblocks_startup() {
    let mut fsm = RecoveryDialogFsm::new();
    let _ = fsm
        .transition(RecoveryDialogEvent::StartScan)
        .expect("scan");
    let eff = fsm
        .transition(RecoveryDialogEvent::SafeSkipToWorkspace)
        .expect("skip from scanning");
    assert_eq!(eff, RecoveryFsmEffect::StartupUnblockedHidden);
    assert_eq!(fsm.state(), &RecoveryDialogState::Hidden);
}

#[test]
fn fsm_23_dismiss_from_completed_returns_to_hidden() {
    let mut fsm = prompting_fsm_with_two_cards();
    let _ = fsm
        .transition(RecoveryDialogEvent::ChooseRestoreLatest {
            session_id: "s1".to_string(),
        })
        .expect("restore");
    let _ = fsm
        .transition(RecoveryDialogEvent::ActionSucceeded(RecoverySummary {
            choice: RecoveryUserChoice::RestoreLatestUnsaved {
                session_id: "s1".to_string(),
            },
            project_name: "管弦母带工程".to_string(),
            restored_version: 31,
            replayed_transactions: 9,
            created_copy: false,
            cleaned_drafts: 0,
            can_enter_workspace: true,
        }))
        .expect("ok");
    let eff = fsm
        .transition(RecoveryDialogEvent::Dismiss)
        .expect("dismiss");
    assert_eq!(eff, RecoveryFsmEffect::StartupUnblockedHidden);
    assert_eq!(fsm.state(), &RecoveryDialogState::Hidden);
}

#[test]
fn fsm_24_illegal_scan_finished_in_hidden_rejected() {
    let mut fsm = RecoveryDialogFsm::new();
    let err = fsm
        .transition(RecoveryDialogEvent::ScanFinished(vec![sample_intact_card(
            "s1", "工程",
        )]))
        .expect_err("illegal in hidden");
    assert_eq!(err, RecoveryTransitionError::InvalidStateForEvent);
}

#[test]
fn fsm_25_illegal_choose_action_during_scanning_rejected() {
    let mut fsm = RecoveryDialogFsm::new();
    let _ = fsm
        .transition(RecoveryDialogEvent::StartScan)
        .expect("scan");
    let err = fsm
        .transition(RecoveryDialogEvent::ChooseRestoreLatest {
            session_id: "s1".to_string(),
        })
        .expect_err("illegal in scanning");
    assert_eq!(err, RecoveryTransitionError::InvalidStateForEvent);
}

#[test]
fn fsm_26_illegal_reentrant_action_while_applying_rejected() {
    let mut fsm = prompting_fsm_with_two_cards();
    let _ = fsm
        .transition(RecoveryDialogEvent::ChooseRestoreLatest {
            session_id: "s1".to_string(),
        })
        .expect("restore");
    let err = fsm
        .transition(RecoveryDialogEvent::ChooseSaveAsCopy {
            session_id: "s2".to_string(),
        })
        .expect_err("no reentrant action");
    assert_eq!(err, RecoveryTransitionError::InvalidStateForEvent);
}

#[test]
fn fsm_27_illegal_start_scan_while_prompting_rejected() {
    let mut fsm = prompting_fsm_with_two_cards();
    let err = fsm
        .transition(RecoveryDialogEvent::StartScan)
        .expect_err("already prompting");
    assert_eq!(err, RecoveryTransitionError::InvalidStateForEvent);
}

#[test]
fn fsm_28_illegal_action_succeeded_in_prompting_rejected() {
    let mut fsm = prompting_fsm_with_two_cards();
    let err = fsm
        .transition(RecoveryDialogEvent::ActionSucceeded(RecoverySummary {
            choice: RecoveryUserChoice::RestoreLatestUnsaved {
                session_id: "s1".to_string(),
            },
            project_name: "管弦母带工程".to_string(),
            restored_version: 31,
            replayed_transactions: 9,
            created_copy: false,
            cleaned_drafts: 0,
            can_enter_workspace: true,
        }))
        .expect_err("must be applying");
    assert_eq!(err, RecoveryTransitionError::InvalidStateForEvent);
}

#[test]
fn fsm_29_illegal_dismiss_while_applying_rejected() {
    let mut fsm = prompting_fsm_with_two_cards();
    let _ = fsm
        .transition(RecoveryDialogEvent::ChooseRestoreLatest {
            session_id: "s1".to_string(),
        })
        .expect("restore");
    let err = fsm
        .transition(RecoveryDialogEvent::Dismiss)
        .expect_err("cannot dismiss mid-apply");
    assert_eq!(err, RecoveryTransitionError::InvalidStateForEvent);
}

#[test]
fn fsm_30_completed_can_restart_new_scan_cycle() {
    let mut fsm = prompting_fsm_with_two_cards();
    let _ = fsm
        .transition(RecoveryDialogEvent::ChooseRestoreLatest {
            session_id: "s1".to_string(),
        })
        .expect("restore");
    let _ = fsm
        .transition(RecoveryDialogEvent::ActionSucceeded(RecoverySummary {
            choice: RecoveryUserChoice::RestoreLatestUnsaved {
                session_id: "s1".to_string(),
            },
            project_name: "管弦母带工程".to_string(),
            restored_version: 31,
            replayed_transactions: 9,
            created_copy: false,
            cleaned_drafts: 0,
            can_enter_workspace: true,
        }))
        .expect("done");
    let eff = fsm
        .transition(RecoveryDialogEvent::StartScan)
        .expect("restart scan");
    assert_eq!(eff, RecoveryFsmEffect::BeginStartupScan);
    assert_eq!(fsm.state(), &RecoveryDialogState::Scanning);
}

#[test]
fn memory_hud_four_pressure_levels_and_compact_release_flow() {
    let mut hud = MemoryBudgetHudState::new(500 * 1024 * 1024, 1_000 * 1024 * 1024);

    hud.apply_telemetry_snapshot(
        250 * 1024 * 1024,
        80 * 1024 * 1024,
        100 * 1024 * 1024,
        24,
        20,
        4,
    );
    assert_eq!(hud.pressure_level, MemoryPressureLevel::Normal);
    assert!(!hud.alert_highlighted);
    assert_eq!(hud.recommended_command, None);

    hud.apply_telemetry_snapshot(
        520 * 1024 * 1024,
        180 * 1024 * 1024,
        220 * 1024 * 1024,
        64,
        40,
        8,
    );
    assert_eq!(hud.pressure_level, MemoryPressureLevel::High);
    assert!(hud.alert_highlighted);
    assert_eq!(
        hud.recommended_command,
        Some(MemoryReleaseCommand::CompactHistoryAndPurgeCache)
    );

    hud.apply_telemetry_snapshot(
        920 * 1024 * 1024,
        360 * 1024 * 1024,
        440 * 1024 * 1024,
        128,
        64,
        8,
    );
    assert_eq!(hud.pressure_level, MemoryPressureLevel::Critical);
    assert!(hud.alert_highlighted);
    assert_eq!(
        hud.recommended_command,
        Some(MemoryReleaseCommand::CompactHistoryAndPurgeCache)
    );

    let result = hud
        .trigger_compact_and_release()
        .expect("should reclaim memory");
    assert!(result.reclaimed_bytes > 0);
    assert!(result.bytes_after < result.bytes_before);
    assert_eq!(hud.cached_asset_count, 8);
    assert!(hud.pressure_level < MemoryPressureLevel::High);
    assert!(!hud.alert_highlighted);
}

#[test]
fn streaming_export_monitor_tracks_preflight_cancel_resume_and_completion() {
    let mut monitor = StreamingExportMonitorState::new();

    monitor.apply_preflight_result(DiskPreflightStatus::InsufficientSpace {
        required_bytes: 4_000_000_000,
        available_bytes: 1_200_000_000,
        deficit_bytes: 2_800_000_000,
    });
    assert_eq!(monitor.stage, ExportStage::BlockedInsufficientDisk);
    assert!(!monitor.can_safe_cancel);
    assert!(!monitor.can_resume_from_checkpoint);

    monitor.apply_preflight_result(DiskPreflightStatus::Passed {
        required_bytes: 4_000_000_000,
        available_bytes: 40_000_000_000,
    });
    monitor.begin_stage(ExportStage::StreamRendering);
    monitor.set_stems(vec![
        StemExportProgressItem {
            stem_name: "母带总输出".to_string(),
            status: StemExportStatus::Completed,
            completed_frames: 1_000,
            total_frames: 1_000,
            in_checkpoint: true,
        },
        StemExportProgressItem {
            stem_name: "弦乐分轨".to_string(),
            status: StemExportStatus::Rendering,
            completed_frames: 400,
            total_frames: 1_000,
            in_checkpoint: false,
        },
    ]);
    monitor.update_stem_progress(1, 500, 1_000, 12.0, 12.0, 24_000_000);
    assert!(monitor.can_safe_cancel);
    assert!(monitor.request_safe_cancel());
    assert_eq!(monitor.stage, ExportStage::Cancelling);
    assert!(!monitor.request_safe_cancel());

    monitor.mark_cancelled_with_checkpoint();
    assert_eq!(monitor.stage, ExportStage::Cancelled);
    assert!(monitor.can_resume_from_checkpoint);
    assert!(monitor.checkpoint_completed_stems.contains("母带总输出"));

    assert!(monitor.resume_from_checkpoint());
    assert_eq!(monitor.stage, ExportStage::StreamRendering);
    assert_eq!(
        monitor.stems[0].status,
        StemExportStatus::SkippedFromCheckpoint
    );
    assert_eq!(monitor.stems[1].status, StemExportStatus::Rendering);

    monitor.mark_completed(true);
    assert_eq!(monitor.stage, ExportStage::Completed);
    let report = monitor
        .completion_report
        .as_ref()
        .expect("completion report");
    assert_eq!(report.completed_stem_count, 2);
    assert_eq!(report.remaining_stem_count, 0);
    assert!(report.loudness_gate_passed);
}

#[test]
fn workspace_actions_drive_all_three_subsystems() {
    let mut state = CrashRecoveryWorkspaceState::sample_full_load(DawThemeId::Dark);
    assert!(state.apply_action(CrashRecoveryUiAction::ToggleDiagnostics));
    assert!(state.dialog_fsm.is_diagnostic_drawer_open());
    assert!(state.apply_action(CrashRecoveryUiAction::ToggleDiagnostics));
    assert!(!state.dialog_fsm.is_diagnostic_drawer_open());

    assert!(state.apply_action(CrashRecoveryUiAction::CompactMemoryAndReleaseCache));
    assert!(state.memory_hud.last_release_result.is_some());

    assert!(state.apply_action(CrashRecoveryUiAction::RequestSafeCancelExport));
    assert_eq!(state.export_monitor.stage, ExportStage::Cancelling);
}

#[test]
fn full_load_draw2d_primitive_budget_strictly_within_900() {
    let viewports = [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)];
    for (w, h) in viewports {
        for theme_id in DawThemeId::ALL {
            let mut state = CrashRecoveryWorkspaceState::sample_full_load(theme_id);
            let _ = state.apply_action(CrashRecoveryUiAction::ToggleDiagnostics);
            let metrics = CrashRecoveryViewportMetrics::from_viewport(w, h, 1.0);
            let total = count_full_frame_primitives(&state, metrics);
            assert!(total > 40, "primitive count {total} unexpectedly low");
            assert!(
                total <= CRASH_RECOVERY_MAX_FRAME_PRIMITIVES,
                "primitive count {total} exceeded limit {CRASH_RECOVERY_MAX_FRAME_PRIMITIVES}"
            );
        }
    }
}

#[test]
fn crash_recovery_offscreen_render_dark_and_light_at_standard_and_narrow_viewports() {
    let out_dir = std::env::var_os("UNBOUND_CRASH_RECOVERY_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let viewports = [
        ("1280x800", 1280u32, 800u32, 1.0_f32),
        ("1024x720", 1024u32, 720u32, 1.0_f32),
    ];

    for (vp_slug, width, height, scale) in viewports {
        let mut rendered_samples = Vec::new();
        for (theme_id, theme_kind, theme_slug) in [
            (DawThemeId::Dark, ThemeKind::Dark, "dark"),
            (DawThemeId::Light, ThemeKind::Light, "light"),
        ] {
            let mut state = CrashRecoveryWorkspaceState::sample_full_load(theme_id);
            let _ = state.apply_action(CrashRecoveryUiAction::ToggleDiagnostics);
            let app = CrashRecoveryHarnessApp::new(state, width as f32, height as f32, scale);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
                continue;
            };
            harness.runtime_mut().set_theme(theme_kind);
            let img = harness.render_frame(0.0).expect("render offscreen frame");
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!("crash-recovery-{vp_slug}-{theme_slug}.png"));
                img.save_png(&png_path).expect("save crash recovery png");
            }

            let mut sample_pixels = Vec::with_capacity(64);
            for gy in 0..8 {
                for gx in 0..8 {
                    let px = (gx * width / 8).min(width.saturating_sub(1));
                    let py = (gy * height / 8).min(height.saturating_sub(1));
                    sample_pixels.push(img.pixel(px, py));
                }
            }
            rendered_samples.push(sample_pixels);
        }
        if rendered_samples.len() == 2 {
            assert_ne!(
                rendered_samples[0], rendered_samples[1],
                "dark and light renders must differ visually for {vp_slug}"
            );
        }
    }
}
