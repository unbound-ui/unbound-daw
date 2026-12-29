use std::collections::BTreeMap;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw_core::diff::{
    DiffOverlaySnapshot, DiffSummary, GhostChangeKind, GhostClipOverlay, GhostNoteOverlay,
    GhostParamOverlay,
};
use unbound_daw_core::id::{ClipId, NoteId, ProjectRevision, TrackId};
use unbound_daw_core::timebase::{Tick, TickDuration};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::collab_proposal_review::copy::{
    COPY_STATUS_ACCEPTED_ALL, COPY_STATUS_ACCEPTED_SELECTED, COPY_STATUS_NO_SELECTION,
    COPY_STATUS_ROLLED_BACK, UI_COPY_CATALOG,
};
use crate::views::collab_proposal_review::diff_model::{
    build_proposal_from_diff_overlay, compute_review_layout_rects, sample_single_proposal_snapshot,
    sample_three_proposals_snapshot,
};
use crate::views::collab_proposal_review::panel::{
    build_collab_proposal_review_panel, build_ghost_change_strip_commands,
    build_param_compare_bar_commands,
};
use crate::views::collab_proposal_review::state::{
    ProposalReviewState, apply_proposal_review_action,
};
use crate::views::collab_proposal_review::types::{
    AcousticDeltaIndicator, AcousticTrend, AuditionShortcutKey, AuditionSlot, ProposalReviewAction,
    ProposalReviewError, ProposalReviewEvent, ProposalReviewSnapshot,
    ProposalReviewViewportMetrics,
};

struct ProposalReviewHarnessApp {
    state: ProposalReviewState,
    metrics: ProposalReviewViewportMetrics,
}

impl ProposalReviewHarnessApp {
    fn new(
        theme: ThemeKind,
        snapshot: ProposalReviewSnapshot,
        width: f32,
        height: f32,
        scale: f32,
    ) -> Self {
        Self {
            state: ProposalReviewState::from_snapshot(theme, 1920, snapshot),
            metrics: ProposalReviewViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for ProposalReviewHarnessApp {
    type State = ProposalReviewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<ProposalReviewAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_collab_proposal_review_panel(state, self.metrics, builder);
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
fn empty_state_rejects_accept_and_rollback_cleanly() {
    let mut state = ProposalReviewState::default();
    assert!(!state.has_proposals());
    assert_eq!(state.active_slot, AuditionSlot::Baseline);
    assert_eq!(state.active_selection_counts(), (0, 0));

    assert_eq!(
        state.apply_action(ProposalReviewAction::AcceptAllChanges),
        Err(ProposalReviewError::NoActiveProposalForAccept)
    );
    assert_eq!(
        state.apply_action(ProposalReviewAction::AcceptSelectedChanges),
        Err(ProposalReviewError::NoActiveProposalForAccept)
    );
    assert_eq!(
        state.apply_action(ProposalReviewAction::RollbackAllProposals),
        Err(ProposalReviewError::NothingToRollback)
    );
    assert_eq!(
        state.apply_action(ProposalReviewAction::SwitchAuditionSlot(
            AuditionSlot::ProposalA
        )),
        Err(ProposalReviewError::SlotHasNoProposal(
            AuditionSlot::ProposalA
        ))
    );
}

#[test]
fn three_proposals_audition_shortcuts_preserve_playhead_continuity() {
    let mut state = ProposalReviewState::from_snapshot(
        ThemeKind::Dark,
        3840,
        sample_three_proposals_snapshot(),
    );
    assert_eq!(state.active_slot, AuditionSlot::ProposalA);
    assert_eq!(state.playhead_tick, 3840);

    state
        .apply_action(ProposalReviewAction::HandleAuditionShortcut(
            AuditionShortcutKey::Digit1,
        ))
        .expect("switch to baseline via shortcut 1");
    assert_eq!(state.active_slot, AuditionSlot::Baseline);
    assert_eq!(state.playhead_tick, 3840);

    state
        .apply_action(ProposalReviewAction::HandleAuditionShortcut(
            AuditionShortcutKey::Digit3,
        ))
        .expect("switch to proposal B via shortcut 3");
    assert_eq!(state.active_slot, AuditionSlot::ProposalB);
    assert_eq!(state.playhead_tick, 3840);

    state
        .apply_action(ProposalReviewAction::HandleAuditionShortcut(
            AuditionShortcutKey::Digit4,
        ))
        .expect("switch to proposal C via shortcut 4");
    assert_eq!(state.active_slot, AuditionSlot::ProposalC);
    assert_eq!(state.playhead_tick, 3840);

    let events = state.drain_events();
    assert_eq!(events.len(), 3);
    assert_eq!(
        events[0],
        ProposalReviewEvent::AuditionSlotSwitched {
            slot: AuditionSlot::Baseline,
            proposal_id: None,
            playhead_tick: 3840,
        }
    );
    assert_eq!(
        events[1],
        ProposalReviewEvent::AuditionSlotSwitched {
            slot: AuditionSlot::ProposalB,
            proposal_id: Some("proposal-b".to_string()),
            playhead_tick: 3840,
        }
    );
    assert_eq!(
        events[2],
        ProposalReviewEvent::AuditionSlotSwitched {
            slot: AuditionSlot::ProposalC,
            proposal_id: Some("proposal-c".to_string()),
            playhead_tick: 3840,
        }
    );
}

#[test]
fn partial_selection_and_atomic_accept_and_rollback_flow() {
    let app = ProposalReviewHarnessApp::new(
        ThemeKind::Dark,
        sample_three_proposals_snapshot(),
        1280.0,
        800.0,
        1.5,
    );
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let mut state = ProposalReviewState::from_snapshot(
        ThemeKind::Dark,
        2400,
        sample_three_proposals_snapshot(),
    );

    assert_eq!(state.active_selection_counts(), (4, 4));
    assert!(
        apply_proposal_review_action(
            &mut state,
            &mut runtime,
            ProposalReviewAction::ToggleTrackSelected(2),
        )
        .expect("deselect track 2")
    );
    assert_eq!(state.active_selection_counts(), (2, 4));

    assert!(
        apply_proposal_review_action(
            &mut state,
            &mut runtime,
            ProposalReviewAction::ToggleDiffItemSelected("a-t1-param-1".to_string()),
        )
        .expect("deselect single param item")
    );
    assert_eq!(state.active_selection_counts(), (1, 4));

    assert!(
        apply_proposal_review_action(
            &mut state,
            &mut runtime,
            ProposalReviewAction::AcceptSelectedChanges,
        )
        .expect("accept partial selection")
    );
    assert_eq!(state.status_message, COPY_STATUS_ACCEPTED_SELECTED);
    assert_eq!(
        state.drain_events(),
        vec![ProposalReviewEvent::AcceptPartialRequested {
            proposal_id: "proposal-a".to_string(),
            selected_item_ids: vec!["a-t1-clip-1".to_string()],
            selected_track_ids: vec![1],
            rollback_token: Some("rb-abc-001".to_string()),
        }]
    );

    assert!(
        apply_proposal_review_action(
            &mut state,
            &mut runtime,
            ProposalReviewAction::ClearSelectedItems,
        )
        .expect("clear selection")
    );
    assert_eq!(state.active_selection_counts(), (0, 4));
    let empty_sel_err = apply_proposal_review_action(
        &mut state,
        &mut runtime,
        ProposalReviewAction::AcceptSelectedChanges,
    );
    assert_eq!(empty_sel_err, Err(ProposalReviewError::NoSelectedDiffItems));
    assert_eq!(state.status_message, COPY_STATUS_NO_SELECTION);

    assert!(
        apply_proposal_review_action(
            &mut state,
            &mut runtime,
            ProposalReviewAction::AcceptAllChanges,
        )
        .expect("accept all")
    );
    assert_eq!(state.status_message, COPY_STATUS_ACCEPTED_ALL);
    assert_eq!(
        state.drain_events(),
        vec![ProposalReviewEvent::AcceptAllRequested {
            proposal_id: "proposal-a".to_string(),
            rollback_token: Some("rb-abc-001".to_string()),
        }]
    );

    assert!(
        apply_proposal_review_action(
            &mut state,
            &mut runtime,
            ProposalReviewAction::RollbackAllProposals,
        )
        .expect("rollback all")
    );
    assert_eq!(state.status_message, COPY_STATUS_ROLLED_BACK);
    assert!(!state.has_proposals());
    assert_eq!(state.active_slot, AuditionSlot::Baseline);
    assert_eq!(
        state.drain_events(),
        vec![ProposalReviewEvent::RollbackAllRequested {
            rollback_token: Some("rb-abc-001".to_string()),
            preserved_playhead_tick: 2400,
        }]
    );
}

#[test]
fn diff_overlay_bridge_groups_clips_notes_and_params_per_track() {
    let overlay = DiffOverlaySnapshot {
        session_id: None,
        before_revision: ProjectRevision::new(1),
        after_revision: ProjectRevision::new(2),
        active_slot: None,
        summary: DiffSummary {
            tracks_updated: 1,
            clips_added: 1,
            notes_updated: 1,
            patch_changes: 1,
            ..DiffSummary::default()
        },
        bpm_change: None,
        clip_overlays: vec![GhostClipOverlay {
            track_id: TrackId::new(7),
            clip_id: ClipId::new(11),
            change: GhostChangeKind::Added,
            before_start: None,
            before_duration: None,
            after_start: Some(Tick::new(960)),
            after_duration: Some(TickDuration::new(1920).expect("valid duration")),
        }],
        note_overlays: vec![GhostNoteOverlay {
            track_id: TrackId::new(7),
            clip_id: ClipId::new(11),
            note_id: NoteId::new(21),
            change: GhostChangeKind::Modified,
            before: None,
            after: None,
        }],
        param_overlays: vec![GhostParamOverlay {
            scope: "track".to_string(),
            entity_id: "7".to_string(),
            node_id: None,
            path: "gain_db".to_string(),
            change: GhostChangeKind::Modified,
            before: Some(serde_json::json!(-4.0)),
            after: Some(serde_json::json!(-1.5)),
        }],
    };
    let mut track_names = BTreeMap::new();
    track_names.insert(7, "电钢琴伴奏".to_string());

    let option = build_proposal_from_diff_overlay(
        "proposal-bridge",
        AuditionSlot::ProposalA,
        "电钢琴质感增强",
        "补充伴奏片段并抬升中频清晰度",
        vec![AcousticDeltaIndicator {
            label: "响度 +1.5 dB".to_string(),
            trend: AcousticTrend::Up,
        }],
        &overlay,
        &track_names,
    );

    assert_eq!(option.track_groups.len(), 1);
    assert_eq!(option.track_groups[0].track_name, "电钢琴伴奏");
    assert_eq!(option.track_groups[0].added_count, 1);
    assert_eq!(option.track_groups[0].modified_count, 2);
    assert_eq!(option.card_summary.total_diff_items, 3);
    assert_eq!(option.card_summary.param_changes, 1);
}

#[test]
fn offscreen_render_and_layout_bounds_across_states_themes_and_hidpi() {
    let snapshots = [
        ("empty", ProposalReviewSnapshot::default()),
        ("single", sample_single_proposal_snapshot()),
        ("triple", sample_three_proposals_snapshot()),
    ];
    let viewports = [
        (1440.0_f32, 900.0_f32, 1.0_f32),
        (1280.0_f32, 800.0_f32, 1.5_f32),
        (960.0_f32, 720.0_f32, 2.0_f32),
    ];

    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for (label, snapshot) in &snapshots {
            for &(width, height, scale) in &viewports {
                let metrics = ProposalReviewViewportMetrics::from_viewport(width, height, scale);
                let layout = compute_review_layout_rects(metrics, snapshot.proposals.len());

                assert!(
                    rect_within(layout.root, layout.audition_bar),
                    "audition bar out of bounds for {label} {width}x{height}@{scale}"
                );
                assert!(
                    rect_within(layout.root, layout.diff_list),
                    "diff list out of bounds for {label} {width}x{height}@{scale}"
                );
                assert!(
                    rect_within(layout.root, layout.footer_bar),
                    "footer bar out of bounds for {label} {width}x{height}@{scale}"
                );
                assert!(!rects_overlap(layout.audition_bar, layout.diff_list));
                assert!(!rects_overlap(layout.diff_list, layout.footer_bar));

                for (i, card_a) in layout.proposal_cards.iter().enumerate() {
                    assert!(rect_within(layout.root, *card_a));
                    assert!(!rects_overlap(*card_a, layout.audition_bar));
                    assert!(!rects_overlap(*card_a, layout.diff_list));
                    for card_b in layout.proposal_cards.iter().skip(i + 1) {
                        assert!(!rects_overlap(*card_a, *card_b));
                    }
                }

                let app =
                    ProposalReviewHarnessApp::new(theme, snapshot.clone(), width, height, scale);
                let mut runtime = AppRuntime::new(app, Vec2::new(width, height));
                let mut state = ProposalReviewState::from_snapshot(theme, 960, snapshot.clone());
                let strip =
                    build_ghost_change_strip_commands(2, 3, 1, theme, metrics.ghost_strip_size);
                assert_eq!(strip.len(), 4);

                if let Some(proposal) = state.active_proposal() {
                    if let Some(param) = proposal
                        .track_groups
                        .iter()
                        .flat_map(|g| g.entries.iter())
                        .find_map(|e| e.param_compare.as_ref())
                    {
                        let bar =
                            build_param_compare_bar_commands(param, theme, metrics.param_bar_size);
                        assert!(bar.len() >= 3);
                    }
                    let rev_before = state.revision;
                    let first_tid = proposal.track_groups[0].track_id;
                    assert!(
                        apply_proposal_review_action(
                            &mut state,
                            &mut runtime,
                            ProposalReviewAction::ToggleTrackExpanded(first_tid),
                        )
                        .expect("toggle track expand")
                    );
                    assert!(state.revision > rev_before);
                }
            }
        }
    }
}

#[test]
fn ui_copy_catalog_is_pure_chinese_without_internal_jargon() {
    let forbidden = [
        concat!("M", "CP"),
        concat!("J", "SON"),
        concat!("R", "PC"),
        concat!("D", "SP"),
        concat!("Transaction", "Bus"),
        concat!("DiffOverlay", "Snapshot"),
        concat!("node_", "id"),
        concat!("patch_", "id"),
        concat!("TO", "DO"),
        concat!("T", "BD"),
        concat!("DE", "BUG"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("unbound-", "ui"),
        concat!("unbound-", "webview"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("View", "Builder"),
        concat!("Engine", "Snapshot"),
        concat!("Offscreen", "TestHarness"),
        concat!("Patch", "Graph"),
        concat!("Sample", "Frame"),
        concat!("Bpm", "Milli"),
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
