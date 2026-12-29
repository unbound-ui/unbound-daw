use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::views::collab_proposal_review::{
    AuditionShortcutKey, AuditionSlot, ProposalReviewAction, ProposalReviewEvent,
    ProposalReviewState, ProposalReviewViewportMetrics, apply_proposal_review_action,
    build_collab_proposal_review_panel, compute_review_layout_rects,
    sample_three_proposals_snapshot,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

struct IntegrationReviewApp {
    state: ProposalReviewState,
    metrics: ProposalReviewViewportMetrics,
}

impl Application for IntegrationReviewApp {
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

#[test]
fn m8_collab_proposal_review_end_to_end_audition_partial_accept_and_rollback() {
    let snapshot = sample_three_proposals_snapshot();
    let metrics = ProposalReviewViewportMetrics::from_viewport(1280.0, 800.0, 1.5);
    let layout = compute_review_layout_rects(metrics, snapshot.proposals.len());
    assert_eq!(layout.proposal_cards.len(), 3);

    let initial_state = ProposalReviewState::from_snapshot(ThemeKind::Dark, 4800, snapshot.clone());
    let app = IntegrationReviewApp {
        state: initial_state.clone(),
        metrics,
    };
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let mut state = initial_state;

    apply_proposal_review_action(
        &mut state,
        &mut runtime,
        ProposalReviewAction::HandleAuditionShortcut(AuditionShortcutKey::Digit3),
    )
    .expect("switch to proposal B");
    assert_eq!(state.active_slot, AuditionSlot::ProposalB);
    assert_eq!(state.playhead_tick, 4800);

    apply_proposal_review_action(
        &mut state,
        &mut runtime,
        ProposalReviewAction::ToggleTrackSelected(3),
    )
    .expect("toggle track 3 off");
    assert_eq!(state.active_selection_counts(), (1, 3));

    apply_proposal_review_action(
        &mut state,
        &mut runtime,
        ProposalReviewAction::AcceptSelectedChanges,
    )
    .expect("accept partial proposal B");

    let events = state.drain_events();
    assert_eq!(events.len(), 2);
    assert_eq!(
        events[1],
        ProposalReviewEvent::AcceptPartialRequested {
            proposal_id: "proposal-b".to_string(),
            selected_item_ids: vec!["b-t1-param-1".to_string()],
            selected_track_ids: vec![1],
            rollback_token: Some("rb-abc-001".to_string()),
        }
    );

    apply_proposal_review_action(
        &mut state,
        &mut runtime,
        ProposalReviewAction::RollbackAllProposals,
    )
    .expect("rollback all proposals");
    assert!(!state.has_proposals());
    assert_eq!(state.active_slot, AuditionSlot::Baseline);
    assert_eq!(state.playhead_tick, 4800);
}
