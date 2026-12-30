pub mod copy;
pub mod lessons;
pub mod render;
pub mod state;
pub mod types;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use lessons::{
    build_builtin_lessons, default_workspace_anchors, lesson_by_id, total_builtin_step_count,
};
pub use render::{
    KEY_ONBOARDING_AUDIO_CARD, KEY_ONBOARDING_BACK_BTN, KEY_ONBOARDING_COACH_CARD,
    KEY_ONBOARDING_DISMISS_BTN, KEY_ONBOARDING_NEXT_BTN, KEY_ONBOARDING_PROGRESS_PILL,
    KEY_ONBOARDING_QUICKSTART_CARD, KEY_ONBOARDING_REPLAY_BTN, KEY_ONBOARDING_ROOT,
    KEY_ONBOARDING_SKIP_STEP_BTN, KEY_ONBOARDING_SPOTLIGHT_CANVAS, KEY_ONBOARDING_TEST_TONE_BTN,
    build_onboarding_tour_view, build_spotlight_overlay_commands,
};
pub use state::OnboardingTourState;
pub use types::{
    AnchorBoundsMap, AudioDeviceCheckStatus, AudioQuickCheckCard, CoachCardGeometry,
    CoachCardPlacement, ONBOARDING_STATE_VERSION, OnboardingHostBridge, OnboardingLesson,
    OnboardingLessonId, OnboardingMode, OnboardingPersistenceError, OnboardingState,
    OnboardingTourAction, OnboardingTourEvent, OnboardingViewportMetrics, QuickStartChoice,
    SpotlightRect, StepCompletionEvent, TourAnchorId, TourStep,
};
