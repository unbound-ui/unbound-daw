use std::collections::BTreeSet;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::copilot_studio::copy::UI_COPY_CATALOG;
use crate::views::copilot_studio::panel::{
    build_acoustic_delta_bar_commands, build_copilot_studio_panel, build_risk_meter_commands,
};
use crate::views::copilot_studio::state::{
    CopilotStudioUiState, apply_copilot_studio_action, compute_studio_layout_rects,
    sample_copilot_studio_state,
};
use crate::views::copilot_studio::types::{
    AccompStyle, AcousticMetricsDelta, AffectedChangeItem, AuditionSlot, BassPocketMode,
    ChangeTargetKind, ChordProgressionPreset, ConfirmationStage, CopilotStudioAction,
    CopilotStudioError, CopilotStudioEvent, CopilotStudioTab, CopilotStudioViewportMetrics,
    DryRunProposal, HarmonyTexture, MixDoctorCategory, MusicalKeyRoot, MusicalScaleMode,
    PromptPreset, RiskLevel, SafetyGateStatus, TimeSignaturePreset,
};

struct CopilotStudioHarnessApp {
    state: CopilotStudioUiState,
    metrics: CopilotStudioViewportMetrics,
}

impl CopilotStudioHarnessApp {
    fn new(state: CopilotStudioUiState, width: f32, height: f32, scale: f32) -> Self {
        Self {
            state,
            metrics: CopilotStudioViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for CopilotStudioHarnessApp {
    type State = CopilotStudioUiState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<CopilotStudioAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_copilot_studio_panel(state, self.metrics, builder);
    }
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.origin.x < b.origin.x + b.width()
        && a.origin.x + a.width() > b.origin.x
        && a.origin.y < b.origin.y + b.height()
        && a.origin.y + a.height() > b.origin.y
}

fn rect_within(outer: Rect, inner: Rect) -> bool {
    inner.origin.x >= outer.origin.x - 0.5
        && inner.origin.y >= outer.origin.y - 0.5
        && inner.origin.x + inner.width() <= outer.origin.x + outer.width() + 0.5
        && inner.origin.y + inner.height() <= outer.origin.y + outer.height() + 0.5
}

#[test]
fn default_state_rejects_commit_and_rollback_cleanly() {
    let mut state = CopilotStudioUiState::default();
    assert_eq!(state.active_slot, AuditionSlot::Baseline);
    assert_eq!(state.confirmation_stage, ConfirmationStage::Idle);
    assert_eq!(state.active_selection_summary(), (0, 0, 0));
    assert!(!state.can_rollback());
    assert_eq!(
        state.apply_action(CopilotStudioAction::ArmStepConfirmation),
        Err(CopilotStudioError::NoActiveProposal)
    );
    assert_eq!(
        state.apply_action(CopilotStudioAction::ConfirmCommitSelected),
        Err(CopilotStudioError::StepConfirmationRequired)
    );
    assert_eq!(
        state.apply_action(CopilotStudioAction::TriggerOneClickRollback),
        Err(CopilotStudioError::RollbackUnavailable)
    );
}

#[test]
fn prompt_input_validates_empty_and_prepares_dry_run_proposal() {
    let mut state = CopilotStudioUiState::default();
    assert_eq!(
        state.apply_action(CopilotStudioAction::UpdatePromptDraft(String::from("   "))),
        Ok(None)
    );
    assert_eq!(
        state.apply_action(CopilotStudioAction::SubmitPromptDryRun),
        Err(CopilotStudioError::EmptyPrompt)
    );
    assert!(state.prompt_error.is_some());

    assert_eq!(
        state.apply_action(CopilotStudioAction::ApplyPromptPreset(
            PromptPreset::CleanLowEndMasking
        )),
        Ok(None)
    );
    assert!(state.prompt_error.is_none());
    assert!(!state.prompt_draft.is_empty());

    let outcome = state.apply_action(CopilotStudioAction::SubmitPromptDryRun);
    assert!(matches!(
        outcome,
        Ok(Some(CopilotStudioEvent::DryRunPrepared {
            slot: AuditionSlot::ProposalA,
            change_count: 3,
            ..
        }))
    ));
    assert_eq!(state.active_slot, AuditionSlot::ProposalA);
    assert_eq!(state.confirmation_stage, ConfirmationStage::PreviewReady);
    assert_eq!(state.active_selection_summary(), (3, 3, 1));

    assert_eq!(
        state.apply_action(CopilotStudioAction::ClearPromptDraft),
        Ok(None)
    );
    assert!(state.prompt_draft.is_empty());
}

#[test]
fn audition_slot_switching_and_shortcuts_guard_unavailable_slots() {
    let mut state = sample_copilot_studio_state(ThemeKind::Dark);
    assert_eq!(state.active_slot, AuditionSlot::ProposalA);

    assert_eq!(
        state.apply_action(CopilotStudioAction::HandleShortcutDigit(1)),
        Ok(Some(CopilotStudioEvent::AuditionSwitched(
            AuditionSlot::Baseline
        )))
    );
    assert_eq!(state.active_slot, AuditionSlot::Baseline);

    assert_eq!(
        state.apply_action(CopilotStudioAction::SwitchAuditionSlot(
            AuditionSlot::ProposalB
        )),
        Err(CopilotStudioError::SlotUnavailable(AuditionSlot::ProposalB))
    );

    assert_eq!(
        state.apply_action(CopilotStudioAction::HandleShortcutDigit(2)),
        Ok(Some(CopilotStudioEvent::AuditionSwitched(
            AuditionSlot::ProposalA
        )))
    );
    assert_eq!(
        state.apply_action(CopilotStudioAction::HandleShortcutDigit(9)),
        Ok(None)
    );
}

#[test]
fn toggling_dependent_item_auto_links_prerequisite_and_deselect_cascades() {
    let mut state = sample_copilot_studio_state(ThemeKind::Dark);
    assert_eq!(
        state.apply_action(CopilotStudioAction::ClearAllChanges),
        Ok(None)
    );
    assert_eq!(state.active_selection_summary().0, 0);

    let notch_id = String::from("dryrun-1-eq-notch");
    let insert_id = String::from("dryrun-1-eq-insert");

    let link_res = state.apply_action(CopilotStudioAction::ToggleChangeItem(notch_id.clone()));
    assert!(matches!(
        link_res,
        Ok(Some(CopilotStudioEvent::DependenciesAutoLinked {
            ref trigger_item_id,
            ref linked_item_ids,
        })) if trigger_item_id == &notch_id && linked_item_ids.contains(&insert_id)
    ));
    assert_eq!(state.active_selection_summary().0, 2);

    assert_eq!(
        state.apply_action(CopilotStudioAction::ToggleChangeItem(insert_id)),
        Ok(None)
    );
    assert_eq!(state.active_selection_summary().0, 0);
}

#[test]
fn track_level_toggle_and_select_all_clear_all_update_selection_counts() {
    let mut state = sample_copilot_studio_state(ThemeKind::Dark);
    assert_eq!(state.active_selection_summary(), (3, 3, 1));

    assert_eq!(
        state.apply_action(CopilotStudioAction::ToggleTrackChanges(2)),
        Ok(None)
    );
    assert_eq!(state.active_selection_summary(), (0, 3, 0));

    assert_eq!(
        state.apply_action(CopilotStudioAction::ToggleTrackChanges(2)),
        Ok(None)
    );
    assert_eq!(state.active_selection_summary(), (3, 3, 1));

    assert_eq!(
        state.apply_action(CopilotStudioAction::ToggleTrackChanges(999)),
        Err(CopilotStudioError::ItemNotFound(String::from("track-999")))
    );
}

#[test]
fn step_by_step_confirmation_arms_cancels_and_commits_cleanly() {
    let mut state = sample_copilot_studio_state(ThemeKind::Dark);
    assert_eq!(
        state.apply_action(CopilotStudioAction::ConfirmCommitSelected),
        Err(CopilotStudioError::StepConfirmationRequired)
    );

    let arm_res = state.apply_action(CopilotStudioAction::ArmStepConfirmation);
    assert!(matches!(
        arm_res,
        Ok(Some(CopilotStudioEvent::StepConfirmationArmed {
            selected_count: 3,
            ..
        }))
    ));
    assert_eq!(
        state.confirmation_stage,
        ConfirmationStage::StepConfirmArmed
    );

    assert_eq!(
        state.apply_action(CopilotStudioAction::CancelStepConfirmation),
        Ok(None)
    );
    assert_eq!(state.confirmation_stage, ConfirmationStage::PreviewReady);

    assert!(
        state
            .apply_action(CopilotStudioAction::ArmStepConfirmation)
            .is_ok()
    );
    let commit_res = state.apply_action(CopilotStudioAction::ConfirmCommitSelected);
    assert!(matches!(
        commit_res,
        Ok(Some(CopilotStudioEvent::ChangesCommitted {
            ref committed_item_ids,
            ..
        })) if committed_item_ids.len() == 3
    ));
    assert_eq!(state.confirmation_stage, ConfirmationStage::Committed);
    assert!(state.last_committed_proposal_id.is_some());
    assert_eq!(state.last_committed_items.len(), 3);
}

#[test]
fn hard_safety_gate_locks_arm_and_commit() {
    let mut state = CopilotStudioUiState::default();
    state.insert_proposal(DryRunProposal {
        proposal_id: String::from("blocked-plan"),
        slot: AuditionSlot::ProposalA,
        title: String::from("异常增益提案"),
        summary: String::from("存在削波风险"),
        source_prompt: String::from("极限提升响度"),
        overall_risk: RiskLevel::Blocked,
        safety_gate: SafetyGateStatus::HardBlocked {
            reason: String::from("检测到真峰值超过 0 分贝削波阈值"),
        },
        acoustic_delta: AcousticMetricsDelta {
            integrated_lufs_before: -14.0,
            integrated_lufs_after: -6.0,
            true_peak_dbtp_before: -1.0,
            true_peak_dbtp_after: 2.4,
            masking_score_before: 0.5,
            masking_score_after: 0.6,
            stereo_correlation_before: 0.8,
            stereo_correlation_after: 0.4,
        },
        changes: vec![AffectedChangeItem {
            item_id: String::from("bad-gain"),
            track_id: 1,
            track_name: String::from("母带总线"),
            target_kind: ChangeTargetKind::TrackParameter,
            parameter_name: String::from("总线驱动"),
            before_value: String::from("0 分贝"),
            after_value: String::from("+12 分贝"),
            summary: String::from("过高增益导致削波"),
            risk_level: RiskLevel::Blocked,
            depends_on: BTreeSet::new(),
        }],
    });

    assert_eq!(state.active_effective_risk(), RiskLevel::Blocked);
    assert!(matches!(
        state.apply_action(CopilotStudioAction::ArmStepConfirmation),
        Err(CopilotStudioError::HardSafetyBlocked(_))
    ));
    assert_eq!(state.confirmation_stage, ConfirmationStage::PreviewReady);
}

#[test]
fn soft_warning_requires_explicit_acknowledgment_before_arming() {
    let mut state = CopilotStudioUiState::default();
    assert!(
        state
            .apply_action(CopilotStudioAction::ApplyPromptPreset(
                PromptPreset::MasteringLoudnessCheck
            ))
            .is_ok()
    );
    assert!(
        state
            .apply_action(CopilotStudioAction::SubmitPromptDryRun)
            .is_ok()
    );

    assert!(matches!(
        state.apply_action(CopilotStudioAction::ArmStepConfirmation),
        Err(CopilotStudioError::SoftWarningUnacknowledged(_))
    ));

    assert_eq!(
        state.apply_action(CopilotStudioAction::AcknowledgeSoftWarning(true)),
        Ok(None)
    );
    assert!(
        state
            .apply_action(CopilotStudioAction::ArmStepConfirmation)
            .is_ok()
    );
    assert!(
        state
            .apply_action(CopilotStudioAction::ConfirmCommitSelected)
            .is_ok()
    );
    assert_eq!(state.confirmation_stage, ConfirmationStage::Committed);
}

#[test]
fn one_click_rollback_discards_pending_or_reverts_committed_snapshot() {
    let mut pending = sample_copilot_studio_state(ThemeKind::Dark);
    let discard_res = pending.apply_action(CopilotStudioAction::TriggerOneClickRollback);
    assert!(matches!(
        discard_res,
        Ok(Some(CopilotStudioEvent::RolledBack {
            reverted_commit: false,
            ..
        }))
    ));
    assert_eq!(pending.confirmation_stage, ConfirmationStage::Idle);
    assert!(pending.proposals.is_empty());

    let mut committed = sample_copilot_studio_state(ThemeKind::Dark);
    assert!(
        committed
            .apply_action(CopilotStudioAction::ArmStepConfirmation)
            .is_ok()
    );
    assert!(
        committed
            .apply_action(CopilotStudioAction::ConfirmCommitSelected)
            .is_ok()
    );
    let revert_res = committed.apply_action(CopilotStudioAction::TriggerOneClickRollback);
    assert!(matches!(
        revert_res,
        Ok(Some(CopilotStudioEvent::RolledBack {
            reverted_commit: true,
            ..
        }))
    ));
    assert_eq!(committed.confirmation_stage, ConfirmationStage::RolledBack);
    assert_eq!(committed.active_slot, AuditionSlot::Baseline);
    assert!(committed.last_committed_proposal_id.is_none());
}

#[test]
fn mix_doctor_filtering_selection_and_staging_produces_dependency_linked_proposal() {
    let mut state = sample_copilot_studio_state(ThemeKind::Dark);
    assert_eq!(state.filtered_mix_doctor_suggestions().len(), 4);
    assert_eq!(state.selected_mix_doctor_count(), 2);

    assert_eq!(
        state.apply_action(CopilotStudioAction::FilterMixDoctorCategory(
            MixDoctorCategory::SpectralMasking
        )),
        Ok(None)
    );
    assert_eq!(state.filtered_mix_doctor_suggestions().len(), 1);

    assert_eq!(
        state.apply_action(CopilotStudioAction::ToggleMixDoctorSuggestion(
            String::from("rx-low-phase")
        )),
        Ok(None)
    );
    assert_eq!(state.selected_mix_doctor_count(), 3);

    let stage_res = state.apply_action(CopilotStudioAction::StageSelectedMixDoctorPrescriptions);
    assert_eq!(
        stage_res,
        Ok(Some(CopilotStudioEvent::MixDoctorStaged {
            prescription_count: 3
        }))
    );
    assert_eq!(state.active_tab, CopilotStudioTab::Workspace);
    assert_eq!(state.active_selection_summary().1, 6);
}

#[test]
fn mix_doctor_staging_rejects_empty_selection() {
    let mut state = CopilotStudioUiState::default();
    assert_eq!(
        state.apply_action(CopilotStudioAction::StageSelectedMixDoctorPrescriptions),
        Err(CopilotStudioError::NoMixDoctorSelected)
    );
}

#[test]
fn symbolic_accomp_selector_updates_and_generates_three_blind_audition_variants() {
    let mut state = sample_copilot_studio_state(ThemeKind::Dark);
    assert!(
        state
            .apply_action(CopilotStudioAction::SetAccompStyle(AccompStyle::Jazz))
            .is_ok()
    );
    assert!(
        state
            .apply_action(CopilotStudioAction::SetHarmonyTexture(
                HarmonyTexture::ArpeggioUpDown
            ))
            .is_ok()
    );
    assert!(
        state
            .apply_action(CopilotStudioAction::SetBassPocketMode(
                BassPocketMode::WalkingPassing
            ))
            .is_ok()
    );
    assert!(
        state
            .apply_action(CopilotStudioAction::SetMusicalKeyRoot(MusicalKeyRoot::D))
            .is_ok()
    );
    assert!(
        state
            .apply_action(CopilotStudioAction::SetMusicalScaleMode(
                MusicalScaleMode::Dorian
            ))
            .is_ok()
    );
    assert!(
        state
            .apply_action(CopilotStudioAction::SetTimeSignature(
                TimeSignaturePreset::SevenEight
            ))
            .is_ok()
    );
    assert!(
        state
            .apply_action(CopilotStudioAction::SetChordPreset(
                ChordProgressionPreset::JazzTurnaround
            ))
            .is_ok()
    );
    assert!(
        state
            .apply_action(CopilotStudioAction::SetAccompBars(120))
            .is_ok()
    );
    assert_eq!(state.accomp_config.bar_count, 64);
    let seed_before = state.accomp_config.seed;
    assert!(
        state
            .apply_action(CopilotStudioAction::StepAccompSeed)
            .is_ok()
    );
    assert_ne!(state.accomp_config.seed, seed_before);

    let gen_res = state.apply_action(CopilotStudioAction::GenerateAccompProposals);
    assert_eq!(
        gen_res,
        Ok(Some(CopilotStudioEvent::AccompProposalsGenerated {
            variant_count: 3,
            style: AccompStyle::Jazz,
        }))
    );
    assert!(state.proposals.contains_key(&AuditionSlot::ProposalA));
    assert!(state.proposals.contains_key(&AuditionSlot::ProposalB));
    assert!(state.proposals.contains_key(&AuditionSlot::ProposalC));

    assert_eq!(
        state.apply_action(CopilotStudioAction::HandleShortcutDigit(3)),
        Ok(Some(CopilotStudioEvent::AuditionSwitched(
            AuditionSlot::ProposalB
        )))
    );
    assert_eq!(
        state.apply_action(CopilotStudioAction::HandleShortcutDigit(4)),
        Ok(Some(CopilotStudioEvent::AuditionSwitched(
            AuditionSlot::ProposalC
        )))
    );
}

#[test]
fn responsive_layout_rects_stay_within_bounds_and_never_overlap() {
    let viewports = [
        (1280.0_f32, 800.0_f32, 1.0_f32),
        (1440.0_f32, 900.0_f32, 2.0_f32),
        (960.0_f32, 640.0_f32, 1.0_f32),
    ];
    for (w, h, scale) in viewports {
        let metrics = CopilotStudioViewportMetrics::from_viewport(w, h, scale);
        let rects = compute_studio_layout_rects(metrics);
        assert!(rect_within(rects.root, rects.header_bar));
        assert!(rect_within(rects.root, rects.prompt_bar));
        assert!(rect_within(rects.root, rects.left_column));
        assert!(rect_within(rects.root, rects.right_column));
        assert!(rect_within(rects.root, rects.footer_bar));
        assert!(!rects_overlap(rects.header_bar, rects.prompt_bar));
        assert!(!rects_overlap(rects.prompt_bar, rects.left_column));
        assert!(!rects_overlap(rects.left_column, rects.right_column));
        assert!(!rects_overlap(rects.right_column, rects.footer_bar));
    }
}

#[test]
fn headless_runtime_renders_all_tabs_across_dark_and_light_themes() {
    let themes = [ThemeKind::Dark, ThemeKind::Light];
    let sizes = [(1280.0_f32, 800.0_f32), (960.0_f32, 640.0_f32)];

    for theme in themes {
        for (w, h) in sizes {
            let mut state = sample_copilot_studio_state(theme);
            let app = CopilotStudioHarnessApp::new(state.clone(), w, h, 1.0);
            let mut runtime = AppRuntime::new(app, Vec2::new(w, h));

            for tab in [
                CopilotStudioTab::MixDoctor,
                CopilotStudioTab::SymbolicAccomp,
                CopilotStudioTab::Workspace,
            ] {
                let changed = apply_copilot_studio_action(
                    &mut state,
                    &mut runtime,
                    CopilotStudioAction::SelectTab(tab),
                );
                assert_eq!(changed, Ok(true));
                assert_eq!(state.active_tab, tab);
            }
        }
    }
}

#[test]
fn canvas_commands_for_risk_meter_and_acoustic_delta_are_deterministic() {
    let delta = AcousticMetricsDelta {
        integrated_lufs_before: -15.5,
        integrated_lufs_after: -14.1,
        true_peak_dbtp_before: -0.7,
        true_peak_dbtp_after: -1.2,
        masking_score_before: 0.72,
        masking_score_after: 0.36,
        stereo_correlation_before: 0.65,
        stereo_correlation_after: 0.88,
    };
    assert!((delta.lufs_delta() - 1.4).abs() < 0.01);
    assert!((delta.masking_reduction_pct() - 50.0).abs() < 0.1);

    let size = Vec2::new(160.0, 16.0);
    let m1 = build_risk_meter_commands(RiskLevel::High, ThemeKind::Dark, size);
    let m2 = build_risk_meter_commands(RiskLevel::High, ThemeKind::Dark, size);
    assert_eq!(m1.len(), 5);
    assert_eq!(m1, m2);

    let d1 = build_acoustic_delta_bar_commands(&delta, ThemeKind::Light, size);
    let d2 = build_acoustic_delta_bar_commands(&delta, ThemeKind::Light, size);
    assert_eq!(d1.len(), 4);
    assert_eq!(d1, d2);
}

#[test]
fn ui_copy_catalog_is_pure_chinese_without_internal_jargon() {
    let forbidden = [
        concat!("M", "CP"),
        concat!("J", "SON"),
        concat!("R", "PC"),
        concat!("D", "SP"),
        concat!("Sche", "ma"),
        concat!("TO", "DO"),
        concat!("T", "BD"),
        concat!("DE", "BUG"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("unbound-", "ui"),
        concat!("View", "Builder"),
        concat!("Plan", "Sandbox"),
    ];
    for entry in UI_COPY_CATALOG {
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
fn double_run_dry_run_and_accomp_generation_are_bit_identical() {
    let mut a = sample_copilot_studio_state(ThemeKind::Dark);
    let mut b = sample_copilot_studio_state(ThemeKind::Dark);
    assert!(
        a.apply_action(CopilotStudioAction::GenerateAccompProposals)
            .is_ok()
    );
    assert!(
        b.apply_action(CopilotStudioAction::GenerateAccompProposals)
            .is_ok()
    );
    assert_eq!(a.proposals, b.proposals);
    assert_eq!(a.selected_changes, b.selected_changes);
}

#[test]
fn selecting_same_tab_or_slot_is_noop_without_bumping_revision() {
    let mut state = sample_copilot_studio_state(ThemeKind::Dark);
    let rev = state.revision;
    assert_eq!(
        state.apply_action(CopilotStudioAction::SelectTab(CopilotStudioTab::Workspace)),
        Ok(None)
    );
    assert_eq!(
        state.apply_action(CopilotStudioAction::SwitchAuditionSlot(
            AuditionSlot::ProposalA
        )),
        Ok(None)
    );
    assert_eq!(state.revision, rev);
}
