use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::onboarding_journey_engine::error::OnboardingJourneyError;
use crate::onboarding_journey_engine::steps::{
    OnboardingStepSpec, OnboardingTrackKind, default_onboarding_steps,
};

pub const ONBOARDING_JOURNEY_EXT_KEY: &str = "onboarding_journey_v1";
pub const ONBOARDING_SCHEMA_V1: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StepCompletionState {
    Pending,
    Active,
    Completed,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingJourneyState {
    pub schema_version: u32,
    pub show_launchpad_on_startup: bool,
    pub active_track: Option<OnboardingTrackKind>,
    pub step_states: BTreeMap<String, StepCompletionState>,
    pub completed_milestone_count: u32,
    pub dismissed_forever: bool,
}

impl OnboardingJourneyState {
    #[must_use]
    pub fn new_default_for_catalog(catalog: &[OnboardingStepSpec]) -> Self {
        let mut step_states = BTreeMap::new();
        for spec in catalog {
            step_states.insert(spec.step_id.clone(), StepCompletionState::Pending);
        }
        Self {
            schema_version: ONBOARDING_SCHEMA_V1,
            show_launchpad_on_startup: true,
            active_track: None,
            step_states,
            completed_milestone_count: 0,
            dismissed_forever: false,
        }
    }
}

pub struct OnboardingJourneyEngine {
    pub state: OnboardingJourneyState,
    pub catalog: Vec<OnboardingStepSpec>,
}

impl OnboardingJourneyEngine {
    #[must_use]
    pub fn new_default() -> Self {
        let catalog = default_onboarding_steps();
        let state = OnboardingJourneyState::new_default_for_catalog(&catalog);
        Self { state, catalog }
    }

    pub fn from_state(state: OnboardingJourneyState) -> Result<Self, OnboardingJourneyError> {
        if state.schema_version != ONBOARDING_SCHEMA_V1 {
            return Err(OnboardingJourneyError::UnsupportedSchemaVersion {
                expected: ONBOARDING_SCHEMA_V1,
                found: state.schema_version,
            });
        }
        let catalog = default_onboarding_steps();
        let mut normalized_state = state;
        for spec in &catalog {
            normalized_state
                .step_states
                .entry(spec.step_id.clone())
                .or_insert(StepCompletionState::Pending);
        }
        Ok(Self {
            state: normalized_state,
            catalog,
        })
    }

    pub fn start_track(&mut self, track: OnboardingTrackKind) -> Option<&OnboardingStepSpec> {
        self.state.active_track = Some(track);
        self.state.dismissed_forever = false;

        let mut existing_active_id: Option<String> = None;
        for spec in &self.catalog {
            let current = self
                .state
                .step_states
                .get(&spec.step_id)
                .copied()
                .unwrap_or(StepCompletionState::Pending);
            if current == StepCompletionState::Active {
                if spec.track == track && existing_active_id.is_none() {
                    existing_active_id = Some(spec.step_id.clone());
                } else {
                    self.state
                        .step_states
                        .insert(spec.step_id.clone(), StepCompletionState::Pending);
                }
            }
        }

        if let Some(active_id) = existing_active_id {
            return self.catalog.iter().find(|spec| spec.step_id == active_id);
        }

        let next_pending_id = self
            .catalog
            .iter()
            .find(|spec| {
                spec.track == track
                    && self
                        .state
                        .step_states
                        .get(&spec.step_id)
                        .copied()
                        .unwrap_or(StepCompletionState::Pending)
                        == StepCompletionState::Pending
            })
            .map(|spec| spec.step_id.clone())?;

        self.state
            .step_states
            .insert(next_pending_id.clone(), StepCompletionState::Active);
        self.catalog
            .iter()
            .find(|spec| spec.step_id == next_pending_id)
    }

    pub fn report_user_event(&mut self, trigger_event_key: &str) -> Vec<String> {
        let key = trigger_event_key.trim();
        if key.is_empty() {
            return Vec::new();
        }

        let mut completed_ids = Vec::new();
        let mut tracks_to_advance = Vec::new();

        for spec in &self.catalog {
            if spec.trigger_event_key != key {
                continue;
            }
            let current = self
                .state
                .step_states
                .get(&spec.step_id)
                .copied()
                .unwrap_or(StepCompletionState::Pending);
            if current == StepCompletionState::Active {
                self.state
                    .step_states
                    .insert(spec.step_id.clone(), StepCompletionState::Completed);
                self.state.completed_milestone_count =
                    self.state.completed_milestone_count.saturating_add(1);
                completed_ids.push(spec.step_id.clone());
                if !tracks_to_advance.contains(&spec.track) {
                    tracks_to_advance.push(spec.track);
                }
            }
        }

        for track in tracks_to_advance {
            let has_active = self.catalog.iter().any(|spec| {
                spec.track == track
                    && self
                        .state
                        .step_states
                        .get(&spec.step_id)
                        .copied()
                        .unwrap_or(StepCompletionState::Pending)
                        == StepCompletionState::Active
            });
            if !has_active {
                let next_pending = self
                    .catalog
                    .iter()
                    .find(|spec| {
                        spec.track == track
                            && self
                                .state
                                .step_states
                                .get(&spec.step_id)
                                .copied()
                                .unwrap_or(StepCompletionState::Pending)
                                == StepCompletionState::Pending
                    })
                    .map(|spec| spec.step_id.clone());
                if let Some(next_id) = next_pending {
                    self.state
                        .step_states
                        .insert(next_id, StepCompletionState::Active);
                    self.state.active_track = Some(track);
                } else if self.state.active_track == Some(track) {
                    self.state.active_track = None;
                }
            }
        }

        completed_ids
    }

    pub fn skip_active_step(&mut self) -> Option<&OnboardingStepSpec> {
        let active_spec_info = self
            .active_step()
            .map(|spec| (spec.step_id.clone(), spec.track))?;

        let (active_id, active_track) = active_spec_info;
        self.state
            .step_states
            .insert(active_id, StepCompletionState::Skipped);

        let next_pending_id = self
            .catalog
            .iter()
            .find(|spec| {
                spec.track == active_track
                    && self
                        .state
                        .step_states
                        .get(&spec.step_id)
                        .copied()
                        .unwrap_or(StepCompletionState::Pending)
                        == StepCompletionState::Pending
            })
            .map(|spec| spec.step_id.clone());

        if let Some(next_id) = next_pending_id {
            self.state
                .step_states
                .insert(next_id.clone(), StepCompletionState::Active);
            self.state.active_track = Some(active_track);
            self.catalog.iter().find(|spec| spec.step_id == next_id)
        } else {
            if self.state.active_track == Some(active_track) {
                self.state.active_track = None;
            }
            None
        }
    }

    #[must_use]
    pub fn completion_ratio_bps(&self, track: OnboardingTrackKind) -> u16 {
        let mut total: u64 = 0;
        let mut completed: u64 = 0;
        for spec in &self.catalog {
            if spec.track != track {
                continue;
            }
            total = total.saturating_add(1);
            if self.state.step_states.get(&spec.step_id).copied()
                == Some(StepCompletionState::Completed)
            {
                completed = completed.saturating_add(1);
            }
        }
        if total == 0 {
            return 0;
        }
        let ratio = completed.saturating_mul(10_000) / total;
        u16::try_from(ratio).unwrap_or(10_000)
    }

    #[must_use]
    pub fn active_step(&self) -> Option<&OnboardingStepSpec> {
        if let Some(track) = self.state.active_track {
            let found = self.catalog.iter().find(|spec| {
                spec.track == track
                    && self.state.step_states.get(&spec.step_id).copied()
                        == Some(StepCompletionState::Active)
            });
            if found.is_some() {
                return found;
            }
        }
        self.catalog.iter().find(|spec| {
            self.state.step_states.get(&spec.step_id).copied() == Some(StepCompletionState::Active)
        })
    }

    #[must_use]
    pub fn step_state(&self, step_id: &str) -> Option<StepCompletionState> {
        self.state.step_states.get(step_id).copied()
    }

    pub fn reset_progress(&mut self) {
        self.state = OnboardingJourneyState::new_default_for_catalog(&self.catalog);
    }

    pub fn dismiss_forever(&mut self) {
        if let Some(active_id) = self.active_step().map(|spec| spec.step_id.clone()) {
            self.state
                .step_states
                .insert(active_id, StepCompletionState::Pending);
        }
        self.state.active_track = None;
        self.state.dismissed_forever = true;
    }

    pub fn set_show_launchpad_on_startup(&mut self, show: bool) {
        self.state.show_launchpad_on_startup = show;
    }
}
