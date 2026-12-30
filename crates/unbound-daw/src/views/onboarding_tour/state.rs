use unbound_ui::theme::ThemeKind;

use super::copy::{
    COPY_STATUS_AUDIO_READY, COPY_STATUS_COMPLETED_BANNER, COPY_STATUS_DISMISSED_BANNER,
    COPY_STATUS_PAUSED_BANNER, COPY_STATUS_TONE_PLAYED, COPY_TOUR_HEADER_SUBTITLE,
};
use super::lessons::{build_builtin_lessons, default_workspace_anchors};
use super::types::{
    AnchorBoundsMap, AudioDeviceCheckStatus, AudioQuickCheckCard, CoachCardGeometry,
    CoachCardPlacement, OnboardingLesson, OnboardingLessonId, OnboardingMode, OnboardingState,
    OnboardingTourAction, OnboardingTourEvent, OnboardingViewportMetrics, QuickStartChoice,
    SpotlightRect, StepCompletionEvent, TourAnchorId, TourStep,
};

#[derive(Debug, Clone)]
pub struct OnboardingTourState {
    pub theme: ThemeKind,
    pub persisted: OnboardingState,
    pub lessons: Vec<OnboardingLesson>,
    pub audio_check: AudioQuickCheckCard,
    pub spotlight_enabled: bool,
    pub anchors: AnchorBoundsMap,
    pub status_banner: String,
    pub revision: u64,
    pending_events: Vec<OnboardingTourEvent>,
}

impl Default for OnboardingTourState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark)
    }
}

impl OnboardingTourState {
    pub fn new(theme: ThemeKind) -> Self {
        Self::from_persisted(theme, OnboardingState::default())
    }

    pub fn from_persisted(theme: ThemeKind, persisted: OnboardingState) -> Self {
        let lessons = build_builtin_lessons();
        let mut state = Self {
            theme,
            persisted,
            lessons,
            audio_check: AudioQuickCheckCard::default(),
            spotlight_enabled: true,
            anchors: default_workspace_anchors(680.0, 460.0),
            status_banner: COPY_TOUR_HEADER_SUBTITLE.to_owned(),
            revision: 0,
            pending_events: Vec::new(),
        };
        state.clamp_active_step();
        state.sync_status_banner();
        state
    }

    pub fn for_returning_user(theme: ThemeKind) -> Self {
        Self::from_persisted(theme, OnboardingState::for_returning_user())
    }

    pub const fn blocks_transport_or_shortcuts(&self) -> bool {
        false
    }

    pub const fn mode(&self) -> OnboardingMode {
        self.persisted.mode
    }

    pub const fn is_active(&self) -> bool {
        matches!(self.persisted.mode, OnboardingMode::Active)
    }

    pub const fn should_auto_launch(&self) -> bool {
        self.persisted.should_auto_launch()
    }

    pub fn export_state(&self) -> OnboardingState {
        self.persisted.clone()
    }

    pub fn restore_from_state(&mut self, persisted: OnboardingState) {
        self.persisted = persisted;
        self.clamp_active_step();
        self.sync_status_banner();
        self.bump_revision();
    }

    pub fn update_anchors(&mut self, anchors: AnchorBoundsMap) {
        self.anchors = anchors;
        self.bump_revision();
    }

    pub fn set_anchor_bounds(&mut self, anchor: TourAnchorId, rect: SpotlightRect) {
        self.anchors.insert(anchor, rect);
        self.bump_revision();
    }

    pub fn drain_events(&mut self) -> Vec<OnboardingTourEvent> {
        std::mem::take(&mut self.pending_events)
    }

    pub fn active_lesson(&self) -> &OnboardingLesson {
        self.lessons
            .iter()
            .find(|lesson| lesson.id == self.persisted.active_lesson)
            .unwrap_or(&self.lessons[0])
    }

    pub fn current_step(&self) -> Option<&TourStep> {
        self.active_lesson()
            .steps
            .get(self.persisted.active_step_index)
    }

    pub fn active_step_count(&self) -> usize {
        self.active_lesson().steps.len()
    }

    pub fn active_lesson_completed_count(&self) -> usize {
        self.active_lesson()
            .steps
            .iter()
            .filter(|step| self.persisted.is_step_completed(step.id))
            .count()
    }

    pub fn total_step_count(&self) -> usize {
        self.lessons.iter().map(|lesson| lesson.steps.len()).sum()
    }

    pub fn progress_ratio(&self) -> f32 {
        let total = self.active_step_count();
        if total == 0 {
            return 0.0;
        }
        ((self.persisted.active_step_index + 1).min(total) as f32) / (total as f32)
    }

    pub fn current_spotlight(&self) -> Option<SpotlightRect> {
        if !self.spotlight_enabled || !self.is_active() {
            return None;
        }
        let step = self.current_step()?;
        self.anchors.get(&step.anchor).copied()
    }

    pub fn can_go_back(&self) -> bool {
        self.persisted.active_step_index > 0
    }

    pub fn is_last_step(&self) -> bool {
        let count = self.active_step_count();
        count == 0 || self.persisted.active_step_index + 1 >= count
    }

    pub fn compute_coach_card_geometry(
        &self,
        metrics: OnboardingViewportMetrics,
    ) -> CoachCardGeometry {
        let margin = 16.0_f32;
        let card_w = metrics
            .coach_card_width
            .min((metrics.viewport_width - margin * 2.0).max(260.0));
        let card_h = metrics
            .coach_card_max_height
            .min((metrics.viewport_height - margin * 2.0).max(220.0));
        let max_x = (metrics.viewport_width - card_w - margin).max(0.0);
        let max_y = (metrics.viewport_height - card_h - margin).max(0.0);

        let Some(spot) = self.current_spotlight() else {
            return CoachCardGeometry {
                origin_x: ((metrics.viewport_width - card_w) * 0.5)
                    .clamp(margin, max_x.max(margin)),
                origin_y: ((metrics.viewport_height - card_h) * 0.5)
                    .clamp(margin, max_y.max(margin)),
                width: card_w,
                height: card_h,
                placement: CoachCardPlacement::Center,
            };
        };

        let gap = 14.0_f32;
        let space_below = metrics.viewport_height - spot.bottom() - margin;
        let space_above = spot.origin_y - margin;
        let space_right = metrics.viewport_width - spot.right() - margin;
        let space_left = spot.origin_x - margin;

        let (raw_x, raw_y, placement) = if space_below >= card_h + gap {
            (
                spot.center_x() - card_w * 0.5,
                spot.bottom() + gap,
                CoachCardPlacement::Bottom,
            )
        } else if space_right >= card_w + gap {
            (
                spot.right() + gap,
                spot.center_y() - card_h * 0.5,
                CoachCardPlacement::Right,
            )
        } else if space_above >= card_h + gap {
            (
                spot.center_x() - card_w * 0.5,
                spot.origin_y - card_h - gap,
                CoachCardPlacement::Top,
            )
        } else if space_left >= card_w + gap {
            (
                spot.origin_x - card_w - gap,
                spot.center_y() - card_h * 0.5,
                CoachCardPlacement::Left,
            )
        } else {
            (
                (metrics.viewport_width - card_w) * 0.5,
                (metrics.viewport_height - card_h) * 0.5,
                CoachCardPlacement::Center,
            )
        };

        CoachCardGeometry {
            origin_x: raw_x.clamp(margin.min(max_x), max_x),
            origin_y: raw_y.clamp(margin.min(max_y), max_y),
            width: card_w,
            height: card_h,
            placement,
        }
    }

    pub fn apply_action(&mut self, action: OnboardingTourAction) -> bool {
        match action {
            OnboardingTourAction::Start => {
                self.persisted.mode = OnboardingMode::Active;
                self.persisted.silent_skip_for_returning_user = false;
                self.clamp_active_step();
                self.sync_status_banner();
                self.bump_revision();
                true
            }
            OnboardingTourAction::StartLesson(lesson_id) => {
                self.persisted.active_lesson = lesson_id;
                self.persisted.active_step_index = 0;
                self.persisted.mode = OnboardingMode::Active;
                self.persisted.silent_skip_for_returning_user = false;
                self.clamp_active_step();
                self.sync_status_banner();
                self.pending_events.push(OnboardingTourEvent::StepAdvanced {
                    lesson_id,
                    step_index: 0,
                });
                self.bump_revision();
                true
            }
            OnboardingTourAction::Next => self.advance_step(true),
            OnboardingTourAction::Back => {
                if self.persisted.active_step_index == 0 {
                    return false;
                }
                self.persisted.active_step_index -= 1;
                self.persisted.mode = OnboardingMode::Active;
                self.sync_status_banner();
                self.pending_events.push(OnboardingTourEvent::StepAdvanced {
                    lesson_id: self.persisted.active_lesson,
                    step_index: self.persisted.active_step_index,
                });
                self.bump_revision();
                true
            }
            OnboardingTourAction::SkipStep => self.advance_step(false),
            OnboardingTourAction::JumpToStep(index) => {
                let count = self.active_step_count();
                if index >= count {
                    return false;
                }
                self.persisted.active_step_index = index;
                self.persisted.mode = OnboardingMode::Active;
                self.sync_status_banner();
                self.pending_events.push(OnboardingTourEvent::StepAdvanced {
                    lesson_id: self.persisted.active_lesson,
                    step_index: index,
                });
                self.bump_revision();
                true
            }
            OnboardingTourAction::Pause => {
                if self.persisted.mode == OnboardingMode::Paused {
                    return false;
                }
                self.persisted.mode = OnboardingMode::Paused;
                self.status_banner = COPY_STATUS_PAUSED_BANNER.to_owned();
                self.bump_revision();
                true
            }
            OnboardingTourAction::Resume => {
                if self.persisted.mode == OnboardingMode::Active {
                    return false;
                }
                self.persisted.mode = OnboardingMode::Active;
                self.clamp_active_step();
                self.sync_status_banner();
                self.bump_revision();
                true
            }
            OnboardingTourAction::Dismiss => {
                self.persisted.mode = OnboardingMode::Dismissed;
                self.persisted.silent_skip_for_returning_user = true;
                self.status_banner = COPY_STATUS_DISMISSED_BANNER.to_owned();
                self.pending_events.push(OnboardingTourEvent::TourDismissed);
                self.bump_revision();
                true
            }
            OnboardingTourAction::Replay => {
                self.persisted.mode = OnboardingMode::Active;
                self.persisted.active_step_index = 0;
                self.persisted.silent_skip_for_returning_user = false;
                self.persisted.replay_count = self.persisted.replay_count.saturating_add(1);
                self.sync_status_banner();
                self.pending_events.push(OnboardingTourEvent::TourReplayed);
                self.bump_revision();
                true
            }
            OnboardingTourAction::ResetAll => {
                let replay_count = self.persisted.replay_count.saturating_add(1);
                self.persisted = OnboardingState {
                    replay_count,
                    ..OnboardingState::default()
                };
                self.audio_check = AudioQuickCheckCard::default();
                self.spotlight_enabled = true;
                self.sync_status_banner();
                self.pending_events.push(OnboardingTourEvent::TourReplayed);
                self.bump_revision();
                true
            }
            OnboardingTourAction::RunAudioCheck => {
                self.audio_check.status = AudioDeviceCheckStatus::Ready;
                self.audio_check.recompute_latency_ms();
                self.persisted.audio_check_completed = true;
                self.status_banner = COPY_STATUS_AUDIO_READY.to_owned();
                self.pending_events
                    .push(OnboardingTourEvent::RequestAudioDeviceProbe);
                self.complete_if_matches(StepCompletionEvent::AudioCheckPassed);
                self.bump_revision();
                true
            }
            OnboardingTourAction::TriggerTestTone => {
                self.audio_check.test_tone_played = true;
                self.audio_check.status = AudioDeviceCheckStatus::Ready;
                self.persisted.audio_check_completed = true;
                self.status_banner = COPY_STATUS_TONE_PLAYED.to_owned();
                self.pending_events
                    .push(OnboardingTourEvent::RequestPlayTestTone);
                self.complete_if_matches(StepCompletionEvent::AudioCheckPassed);
                self.complete_if_matches(StepCompletionEvent::TestToneAuditioned);
                self.bump_revision();
                true
            }
            OnboardingTourAction::SelectQuickStart(choice) => {
                self.persisted.selected_quick_start = Some(choice);
                self.pending_events
                    .push(OnboardingTourEvent::RequestQuickStart(choice));
                self.complete_if_matches(StepCompletionEvent::ProjectCreatedOrDemoLoaded);
                self.bump_revision();
                true
            }
            OnboardingTourAction::RecordCompletionEvent(event) => {
                self.handle_completion_event(event)
            }
            OnboardingTourAction::ToggleSpotlight(enabled) => {
                if self.spotlight_enabled == enabled {
                    return false;
                }
                self.spotlight_enabled = enabled;
                self.bump_revision();
                true
            }
        }
    }

    pub fn handle_completion_event(&mut self, event: StepCompletionEvent) -> bool {
        if !self.is_active() {
            return false;
        }
        let Some(step) = self.current_step() else {
            return false;
        };
        if step.completion_event != event {
            return false;
        }
        let step_id = step.id;
        self.persisted.mark_step_completed(step_id);
        self.bump_revision();
        true
    }

    fn complete_if_matches(&mut self, event: StepCompletionEvent) {
        if let Some(step) = self.current_step()
            && step.completion_event == event
        {
            let step_id = step.id;
            self.persisted.mark_step_completed(step_id);
        }
    }

    fn advance_step(&mut self, mark_completed: bool) -> bool {
        let Some(step) = self.current_step() else {
            return false;
        };
        let step_id = step.id;
        let skippable = step.skippable;
        if mark_completed {
            self.persisted.mark_step_completed(step_id);
        } else if skippable {
            self.persisted.mark_step_skipped(step_id);
        } else {
            return false;
        }

        let total = self.active_step_count();
        if self.persisted.active_step_index + 1 < total {
            self.persisted.active_step_index += 1;
            self.persisted.mode = OnboardingMode::Active;
            self.sync_status_banner();
            self.pending_events.push(OnboardingTourEvent::StepAdvanced {
                lesson_id: self.persisted.active_lesson,
                step_index: self.persisted.active_step_index,
            });
        } else {
            let lesson_id = self.persisted.active_lesson;
            self.persisted.mark_lesson_completed(lesson_id);
            self.persisted.mode = OnboardingMode::Completed;
            self.status_banner = COPY_STATUS_COMPLETED_BANNER.to_owned();
            self.pending_events
                .push(OnboardingTourEvent::TourCompleted(lesson_id));
        }
        self.bump_revision();
        true
    }

    fn clamp_active_step(&mut self) {
        let total = self.active_step_count();
        if total == 0 {
            self.persisted.active_step_index = 0;
        } else if self.persisted.active_step_index >= total {
            self.persisted.active_step_index = total - 1;
        }
    }

    fn sync_status_banner(&mut self) {
        self.status_banner = match self.persisted.mode {
            OnboardingMode::Active => COPY_TOUR_HEADER_SUBTITLE.to_owned(),
            OnboardingMode::Paused => COPY_STATUS_PAUSED_BANNER.to_owned(),
            OnboardingMode::Completed => COPY_STATUS_COMPLETED_BANNER.to_owned(),
            OnboardingMode::Dismissed => COPY_STATUS_DISMISSED_BANNER.to_owned(),
        };
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }
}

pub fn quick_start_choices() -> [QuickStartChoice; 4] {
    QuickStartChoice::ALL
}

pub fn all_lesson_ids() -> [OnboardingLessonId; 3] {
    OnboardingLessonId::ALL
}
