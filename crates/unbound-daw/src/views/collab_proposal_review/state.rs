use std::collections::{BTreeMap, BTreeSet};

use unbound_app::prelude::{AppRuntime, Application};
use unbound_ui::theme::ThemeKind;

use crate::views::collab_proposal_review::copy::{
    COPY_STATUS_ACCEPTED_ALL, COPY_STATUS_ACCEPTED_SELECTED,
    COPY_STATUS_AUDITION_SWITCHED_BASELINE, COPY_STATUS_AUDITION_SWITCHED_PROPOSAL,
    COPY_STATUS_EMPTY, COPY_STATUS_NO_ACTIVE_PROPOSAL, COPY_STATUS_NO_SELECTION, COPY_STATUS_READY,
    COPY_STATUS_ROLLED_BACK, COPY_STATUS_SELECTION_UPDATED, COPY_STATUS_SLOT_EMPTY,
    COPY_STATUS_TRACK_TOGGLED,
};
use crate::views::collab_proposal_review::types::{
    AuditionSlot, DiffItemId, ProposalId, ProposalOption, ProposalReviewAction,
    ProposalReviewError, ProposalReviewEvent, ProposalReviewSnapshot,
};

#[derive(Debug, Clone, PartialEq)]
pub struct ProposalReviewState {
    pub theme: ThemeKind,
    pub active_slot: AuditionSlot,
    pub playhead_tick: u64,
    pub rollback_token: Option<String>,
    pub proposals: Vec<ProposalOption>,
    pub expanded_tracks: BTreeMap<ProposalId, BTreeSet<u64>>,
    pub selected_items: BTreeMap<ProposalId, BTreeSet<DiffItemId>>,
    pub status_message: String,
    pub emitted_events: Vec<ProposalReviewEvent>,
    pub revision: u64,
}

impl Default for ProposalReviewState {
    fn default() -> Self {
        Self {
            theme: ThemeKind::Dark,
            active_slot: AuditionSlot::Baseline,
            playhead_tick: 0,
            rollback_token: None,
            proposals: Vec::new(),
            expanded_tracks: BTreeMap::new(),
            selected_items: BTreeMap::new(),
            status_message: COPY_STATUS_EMPTY.to_string(),
            emitted_events: Vec::new(),
            revision: 0,
        }
    }
}

impl ProposalReviewState {
    pub fn from_snapshot(
        theme: ThemeKind,
        playhead_tick: u64,
        snapshot: ProposalReviewSnapshot,
    ) -> Self {
        let mut state = Self {
            theme,
            playhead_tick,
            ..Self::default()
        };
        state.load_snapshot_internal(snapshot);
        state
    }

    fn load_snapshot_internal(&mut self, snapshot: ProposalReviewSnapshot) {
        self.rollback_token = snapshot.rollback_token;
        self.proposals = snapshot.proposals;
        self.expanded_tracks.clear();
        self.selected_items.clear();

        for proposal in &self.proposals {
            let mut expanded = BTreeSet::new();
            let mut selected = BTreeSet::new();
            for group in &proposal.track_groups {
                expanded.insert(group.track_id);
                for entry in &group.entries {
                    selected.insert(entry.item_id.clone());
                }
            }
            self.expanded_tracks
                .insert(proposal.proposal_id.clone(), expanded);
            self.selected_items
                .insert(proposal.proposal_id.clone(), selected);
        }

        if let Some(first) = self.proposals.first() {
            self.active_slot = first.slot;
            self.status_message = COPY_STATUS_READY.to_string();
        } else {
            self.active_slot = AuditionSlot::Baseline;
            self.status_message = COPY_STATUS_EMPTY.to_string();
        }
    }

    pub fn proposal_for_slot(&self, slot: AuditionSlot) -> Option<&ProposalOption> {
        self.proposals.iter().find(|p| p.slot == slot)
    }

    pub fn active_proposal(&self) -> Option<&ProposalOption> {
        self.proposal_for_slot(self.active_slot)
    }

    pub fn has_proposals(&self) -> bool {
        !self.proposals.is_empty()
    }

    pub fn is_track_expanded(&self, proposal_id: &str, track_id: u64) -> bool {
        self.expanded_tracks
            .get(proposal_id)
            .is_some_and(|set| set.contains(&track_id))
    }

    pub fn is_item_selected(&self, proposal_id: &str, item_id: &str) -> bool {
        self.selected_items
            .get(proposal_id)
            .is_some_and(|set| set.contains(item_id))
    }

    pub fn active_selection_counts(&self) -> (usize, usize) {
        let Some(proposal) = self.active_proposal() else {
            return (0, 0);
        };
        let total = proposal.card_summary.total_diff_items;
        let selected = self
            .selected_items
            .get(&proposal.proposal_id)
            .map(BTreeSet::len)
            .unwrap_or(0);
        (selected, total)
    }

    pub fn track_selection_counts(&self, proposal_id: &str, track_id: u64) -> (usize, usize) {
        let Some(proposal) = self.proposals.iter().find(|p| p.proposal_id == proposal_id) else {
            return (0, 0);
        };
        let Some(group) = proposal
            .track_groups
            .iter()
            .find(|g| g.track_id == track_id)
        else {
            return (0, 0);
        };
        let selected_set = self.selected_items.get(proposal_id);
        let selected = group
            .entries
            .iter()
            .filter(|entry| selected_set.is_some_and(|s| s.contains(&entry.item_id)))
            .count();
        (selected, group.entries.len())
    }

    pub fn drain_events(&mut self) -> Vec<ProposalReviewEvent> {
        std::mem::take(&mut self.emitted_events)
    }

    pub fn apply_action(
        &mut self,
        action: ProposalReviewAction,
    ) -> Result<bool, ProposalReviewError> {
        let changed = match action {
            ProposalReviewAction::LoadSnapshot(snapshot) => {
                self.load_snapshot_internal(snapshot);
                true
            }
            ProposalReviewAction::HandleAuditionShortcut(shortcut) => {
                return self.apply_action(ProposalReviewAction::SwitchAuditionSlot(
                    shortcut.target_slot(),
                ));
            }
            ProposalReviewAction::SwitchAuditionSlot(slot) => {
                if slot != AuditionSlot::Baseline && self.proposal_for_slot(slot).is_none() {
                    self.status_message = COPY_STATUS_SLOT_EMPTY.to_string();
                    return Err(ProposalReviewError::SlotHasNoProposal(slot));
                }
                let diff = self.active_slot != slot;
                self.active_slot = slot;
                let proposal_id = self.proposal_for_slot(slot).map(|p| p.proposal_id.clone());
                self.status_message = if slot == AuditionSlot::Baseline {
                    COPY_STATUS_AUDITION_SWITCHED_BASELINE.to_string()
                } else {
                    COPY_STATUS_AUDITION_SWITCHED_PROPOSAL.to_string()
                };
                self.emitted_events
                    .push(ProposalReviewEvent::AuditionSlotSwitched {
                        slot,
                        proposal_id,
                        playhead_tick: self.playhead_tick,
                    });
                diff || true
            }
            ProposalReviewAction::SetPlayheadTick(tick) => {
                let diff = self.playhead_tick != tick;
                self.playhead_tick = tick;
                diff
            }
            ProposalReviewAction::ToggleTrackExpanded(track_id) => {
                let Some(proposal) = self.active_proposal() else {
                    return Err(ProposalReviewError::NoActiveProposalForAccept);
                };
                if !proposal.track_groups.iter().any(|g| g.track_id == track_id) {
                    return Err(ProposalReviewError::UnknownTrackId(track_id));
                }
                let pid = proposal.proposal_id.clone();
                let set = self.expanded_tracks.entry(pid).or_default();
                if !set.remove(&track_id) {
                    set.insert(track_id);
                }
                self.status_message = COPY_STATUS_TRACK_TOGGLED.to_string();
                true
            }
            ProposalReviewAction::ToggleTrackSelected(track_id) => {
                let Some(proposal) = self.active_proposal() else {
                    return Err(ProposalReviewError::NoActiveProposalForAccept);
                };
                let Some(group) = proposal
                    .track_groups
                    .iter()
                    .find(|g| g.track_id == track_id)
                else {
                    return Err(ProposalReviewError::UnknownTrackId(track_id));
                };
                let pid = proposal.proposal_id.clone();
                let entry_ids: Vec<DiffItemId> =
                    group.entries.iter().map(|e| e.item_id.clone()).collect();
                let set = self.selected_items.entry(pid).or_default();
                let all_selected =
                    !entry_ids.is_empty() && entry_ids.iter().all(|id| set.contains(id));
                if all_selected {
                    for id in &entry_ids {
                        set.remove(id);
                    }
                } else {
                    for id in entry_ids {
                        set.insert(id);
                    }
                }
                self.status_message = COPY_STATUS_SELECTION_UPDATED.to_string();
                true
            }
            ProposalReviewAction::ToggleDiffItemSelected(item_id) => {
                let Some(proposal) = self.active_proposal() else {
                    return Err(ProposalReviewError::NoActiveProposalForAccept);
                };
                let exists = proposal
                    .track_groups
                    .iter()
                    .any(|g| g.entries.iter().any(|e| e.item_id == item_id));
                if !exists {
                    return Err(ProposalReviewError::UnknownDiffItemId(item_id));
                }
                let pid = proposal.proposal_id.clone();
                let set = self.selected_items.entry(pid).or_default();
                if !set.remove(&item_id) {
                    set.insert(item_id);
                }
                self.status_message = COPY_STATUS_SELECTION_UPDATED.to_string();
                true
            }
            ProposalReviewAction::SelectAllItems => {
                let Some(proposal) = self.active_proposal() else {
                    return Err(ProposalReviewError::NoActiveProposalForAccept);
                };
                let pid = proposal.proposal_id.clone();
                let all_ids = proposal.all_item_ids();
                let set = self.selected_items.entry(pid).or_default();
                let before_len = set.len();
                for id in all_ids {
                    set.insert(id);
                }
                self.status_message = COPY_STATUS_SELECTION_UPDATED.to_string();
                set.len() != before_len
            }
            ProposalReviewAction::ClearSelectedItems => {
                let Some(proposal) = self.active_proposal() else {
                    return Err(ProposalReviewError::NoActiveProposalForAccept);
                };
                let pid = proposal.proposal_id.clone();
                let set = self.selected_items.entry(pid).or_default();
                let diff = !set.is_empty();
                set.clear();
                self.status_message = COPY_STATUS_SELECTION_UPDATED.to_string();
                diff
            }
            ProposalReviewAction::AcceptAllChanges => {
                let Some(proposal) = self.active_proposal() else {
                    self.status_message = COPY_STATUS_NO_ACTIVE_PROPOSAL.to_string();
                    return Err(ProposalReviewError::NoActiveProposalForAccept);
                };
                let proposal_id = proposal.proposal_id.clone();
                self.emitted_events
                    .push(ProposalReviewEvent::AcceptAllRequested {
                        proposal_id,
                        rollback_token: self.rollback_token.clone(),
                    });
                self.status_message = COPY_STATUS_ACCEPTED_ALL.to_string();
                true
            }
            ProposalReviewAction::AcceptSelectedChanges => {
                let Some(proposal) = self.active_proposal() else {
                    self.status_message = COPY_STATUS_NO_ACTIVE_PROPOSAL.to_string();
                    return Err(ProposalReviewError::NoActiveProposalForAccept);
                };
                let selected_set = self.selected_items.get(&proposal.proposal_id);
                let mut selected_item_ids = Vec::new();
                let mut selected_track_ids = BTreeSet::new();
                for group in &proposal.track_groups {
                    for entry in &group.entries {
                        if selected_set.is_some_and(|s| s.contains(&entry.item_id)) {
                            selected_item_ids.push(entry.item_id.clone());
                            selected_track_ids.insert(group.track_id);
                        }
                    }
                }
                if selected_item_ids.is_empty() {
                    self.status_message = COPY_STATUS_NO_SELECTION.to_string();
                    return Err(ProposalReviewError::NoSelectedDiffItems);
                }
                let proposal_id = proposal.proposal_id.clone();
                self.emitted_events
                    .push(ProposalReviewEvent::AcceptPartialRequested {
                        proposal_id,
                        selected_item_ids,
                        selected_track_ids: selected_track_ids.into_iter().collect(),
                        rollback_token: self.rollback_token.clone(),
                    });
                self.status_message = COPY_STATUS_ACCEPTED_SELECTED.to_string();
                true
            }
            ProposalReviewAction::RollbackAllProposals => {
                if self.proposals.is_empty() && self.rollback_token.is_none() {
                    self.status_message = COPY_STATUS_EMPTY.to_string();
                    return Err(ProposalReviewError::NothingToRollback);
                }
                let token = self.rollback_token.take();
                self.proposals.clear();
                self.expanded_tracks.clear();
                self.selected_items.clear();
                self.active_slot = AuditionSlot::Baseline;
                self.status_message = COPY_STATUS_ROLLED_BACK.to_string();
                self.emitted_events
                    .push(ProposalReviewEvent::RollbackAllRequested {
                        rollback_token: token,
                        preserved_playhead_tick: self.playhead_tick,
                    });
                true
            }
            ProposalReviewAction::SetTheme(theme) => {
                let diff = self.theme != theme;
                self.theme = theme;
                diff
            }
        };

        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(changed)
    }
}

pub fn apply_proposal_review_action<A: Application>(
    state: &mut ProposalReviewState,
    runtime: &mut AppRuntime<A>,
    action: ProposalReviewAction,
) -> Result<bool, ProposalReviewError> {
    let result = state.apply_action(action);
    if matches!(result, Ok(true)) || result.is_err() {
        runtime.invalidate();
    }
    result
}
