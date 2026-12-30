use std::fs;
use std::path::PathBuf;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use super::copy::UI_COPY_CATALOG;
use super::lessons::{build_builtin_lessons, default_workspace_anchors, total_builtin_step_count};
use super::render::{
    KEY_ONBOARDING_COACH_CARD, KEY_ONBOARDING_PROGRESS_PILL, KEY_ONBOARDING_ROOT,
    KEY_ONBOARDING_SPOTLIGHT_CANVAS, build_onboarding_tour_view, build_spotlight_overlay_commands,
};
use super::state::OnboardingTourState;
use super::types::{
    ONBOARDING_STATE_VERSION, OnboardingHostBridge, OnboardingLessonId, OnboardingMode,
    OnboardingPersistenceError, OnboardingState, OnboardingTourAction, OnboardingTourEvent,
    OnboardingViewportMetrics, QuickStartChoice, StepCompletionEvent, TourAnchorId,
};

struct OnboardingHarnessApp {
    state: OnboardingTourState,
    metrics: OnboardingViewportMetrics,
}

impl OnboardingHarnessApp {
    fn new(state: OnboardingTourState, width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            state,
            metrics: OnboardingViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for OnboardingHarnessApp {
    type State = OnboardingTourState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<OnboardingTourAction>(ctx)
            && state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        build_onboarding_tour_view(state, self.metrics, view);
    }
}

struct RecordingBridge {
    events: Vec<OnboardingTourEvent>,
}

impl OnboardingHostBridge for RecordingBridge {
    fn on_onboarding_event(&mut self, event: &OnboardingTourEvent) {
        self.events.push(event.clone());
    }
}

#[test]
fn builtin_lessons_have_at_least_five_quickstart_steps_and_fifteen_total_steps() {
    let lessons = build_builtin_lessons();
    assert_eq!(lessons.len(), 3);
    assert!(lessons[0].steps.len() >= 5);
    assert!(total_builtin_step_count() >= 15);

    let mut seen_ids = std::collections::BTreeSet::new();
    for lesson in &lessons {
        assert!(!lesson.title.trim().is_empty());
        assert!(!lesson.subtitle.trim().is_empty());
        for (idx, step) in lesson.steps.iter().enumerate() {
            assert_eq!(step.step_index, idx);
            assert!(step.id.starts_with("daw_onboarding_"));
            assert!(seen_ids.insert(step.id));
            assert!(!step.title.trim().is_empty());
            assert!(!step.description.trim().is_empty());
            assert!(!step.action_hint.trim().is_empty());
            assert!(!step.anchor.stable_key().is_empty());
        }
    }
}

#[test]
fn state_machine_supports_next_back_skip_pause_resume_dismiss_and_replay() {
    let mut state = OnboardingTourState::new(ThemeKind::Dark);
    assert!(state.should_auto_launch());
    assert!(!state.blocks_transport_or_shortcuts());
    assert_eq!(state.persisted.active_step_index, 0);
    assert!(!state.can_go_back());
    assert!(!state.apply_action(OnboardingTourAction::Back));

    assert!(state.apply_action(OnboardingTourAction::RunAudioCheck));
    assert!(state.persisted.audio_check_completed);
    assert!(state.apply_action(OnboardingTourAction::TriggerTestTone));
    assert!(state.audio_check.test_tone_played);

    assert!(state.apply_action(OnboardingTourAction::Next));
    assert_eq!(state.persisted.active_step_index, 1);
    assert!(state.can_go_back());

    assert!(state.apply_action(OnboardingTourAction::SelectQuickStart(
        QuickStartChoice::LoadDemoNeonNightDrive
    )));
    assert_eq!(
        state.persisted.selected_quick_start,
        Some(QuickStartChoice::LoadDemoNeonNightDrive)
    );

    assert!(state.apply_action(OnboardingTourAction::SkipStep));
    assert_eq!(state.persisted.active_step_index, 2);

    assert!(state.apply_action(OnboardingTourAction::Back));
    assert_eq!(state.persisted.active_step_index, 1);

    assert!(state.apply_action(OnboardingTourAction::Pause));
    assert_eq!(state.mode(), OnboardingMode::Paused);
    assert!(state.apply_action(OnboardingTourAction::Resume));
    assert_eq!(state.mode(), OnboardingMode::Active);

    assert!(state.apply_action(OnboardingTourAction::JumpToStep(4)));
    assert!(state.is_last_step());
    assert!(
        state.apply_action(OnboardingTourAction::RecordCompletionEvent(
            StepCompletionEvent::ExportOpenedOrCompleted
        ))
    );
    assert!(state.apply_action(OnboardingTourAction::Next));
    assert_eq!(state.mode(), OnboardingMode::Completed);
    assert!(
        state
            .persisted
            .completed_lessons
            .contains(&OnboardingLessonId::QuickStartBeat)
    );

    assert!(state.apply_action(OnboardingTourAction::Replay));
    assert_eq!(state.mode(), OnboardingMode::Active);
    assert_eq!(state.persisted.active_step_index, 0);
    assert_eq!(state.persisted.replay_count, 1);

    assert!(state.apply_action(OnboardingTourAction::Dismiss));
    assert_eq!(state.mode(), OnboardingMode::Dismissed);
    assert!(!state.should_auto_launch());

    let mut bridge = RecordingBridge { events: Vec::new() };
    for event in state.drain_events() {
        bridge.on_onboarding_event(&event);
    }
    assert!(
        bridge
            .events
            .iter()
            .any(|event| matches!(event, OnboardingTourEvent::TourCompleted(_)))
    );
    assert!(
        bridge
            .events
            .iter()
            .any(|event| matches!(event, OnboardingTourEvent::TourReplayed))
    );
    assert!(
        bridge
            .events
            .iter()
            .any(|event| matches!(event, OnboardingTourEvent::TourDismissed))
    );
}

#[test]
fn onboarding_state_serialization_roundtrip_and_returning_user_silent_skip() {
    let mut state = OnboardingTourState::new(ThemeKind::Dark);
    assert!(state.apply_action(OnboardingTourAction::RunAudioCheck));
    assert!(state.apply_action(OnboardingTourAction::Next));
    assert!(state.apply_action(OnboardingTourAction::SelectQuickStart(
        QuickStartChoice::LoadDemoMorningRainLofi
    )));
    assert!(state.apply_action(OnboardingTourAction::Next));

    let exported = state.export_state();
    assert_eq!(exported.version, ONBOARDING_STATE_VERSION);
    let serialized = exported
        .to_serialized_string()
        .expect("serialize onboarding state");
    let restored =
        OnboardingState::from_serialized_str(&serialized).expect("deserialize onboarding state");
    assert_eq!(exported, restored);

    let mut cold_state = OnboardingTourState::from_persisted(ThemeKind::Light, restored);
    assert_eq!(cold_state.persisted.active_step_index, 2);
    assert!(cold_state.persisted.audio_check_completed);
    assert_eq!(
        cold_state.persisted.selected_quick_start,
        Some(QuickStartChoice::LoadDemoMorningRainLofi)
    );

    let returning = OnboardingTourState::for_returning_user(ThemeKind::Dark);
    assert!(!returning.should_auto_launch());
    assert_eq!(returning.mode(), OnboardingMode::Dismissed);
    assert!(returning.persisted.silent_skip_for_returning_user);

    let bad_version = serialized.replace("\"version\": 1", "\"version\": 99");
    let err = OnboardingState::from_serialized_str(&bad_version)
        .expect_err("unsupported version must fail");
    assert!(matches!(
        err,
        OnboardingPersistenceError::UnsupportedVersion {
            found: 99,
            expected: 1
        }
    ));

    cold_state.restore_from_state(OnboardingState::for_returning_user());
    assert_eq!(cold_state.mode(), OnboardingMode::Dismissed);
}

#[test]
fn coach_card_geometry_avoids_viewport_overflow_across_all_anchors_and_sizes() {
    let viewports = [
        (1280.0_f32, 800.0_f32, 1.5_f32),
        (1024.0_f32, 720.0_f32, 1.5_f32),
        (1280.0_f32, 720.0_f32, 1.0_f32),
        (1920.0_f32, 1080.0_f32, 1.0_f32),
    ];

    for (w, h, scale) in viewports {
        let metrics = OnboardingViewportMetrics::from_viewport(w, h, scale);
        let mut state = OnboardingTourState::new(ThemeKind::Dark);
        state.update_anchors(default_workspace_anchors(w, h));
        for idx in 0..state.active_step_count() {
            assert!(state.apply_action(OnboardingTourAction::JumpToStep(idx)));
            let geom = state.compute_coach_card_geometry(metrics);
            assert!(
                geom.fits_within(w, h),
                "coach card overflowed viewport {w}x{h} at step {idx}: {geom:?}"
            );
        }
    }
}

#[test]
fn spotlight_overlay_commands_render_cleanly_in_dark_and_light_themes() {
    let anchors = default_workspace_anchors(640.0, 420.0);
    for anchor in TourAnchorId::ALL {
        let spot = anchors.get(&anchor).copied();
        let dark_cmds = build_spotlight_overlay_commands(
            spot,
            Some(anchor),
            Vec2::new(640.0, 420.0),
            ThemeKind::Dark,
        );
        let light_cmds = build_spotlight_overlay_commands(
            spot,
            Some(anchor),
            Vec2::new(640.0, 420.0),
            ThemeKind::Light,
        );
        assert!(dark_cmds.len() >= 18);
        assert_eq!(dark_cmds.len(), light_cmds.len());
    }
}

#[test]
fn ui_copy_catalog_is_natural_chinese_without_internal_jargon() {
    let forbidden = [
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("unbound-", "ui"),
        concat!("unbound-", "webview"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
        concat!("Patch", "Graph"),
        concat!("Engine", "Snapshot"),
        "TODO",
        "FIXME",
    ];
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain natural Chinese: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }

    for lesson in build_builtin_lessons() {
        for step in lesson.steps {
            for field in [
                step.title,
                step.description,
                step.action_hint,
                step.shortcut_hint,
            ] {
                assert!(
                    field
                        .chars()
                        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
                    "step copy must contain natural Chinese: {field}"
                );
                for token in forbidden {
                    assert!(
                        !field.contains(token),
                        "unexpected internal token {token} in step copy: {field}"
                    );
                }
            }
        }
    }
}

#[test]
fn offscreen_render_both_themes_and_viewports_passes_layout_and_pixel_checks() {
    let out_dir = std::env::var_os("ONBOARDING_TOUR_VISUAL_OUT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create onboarding visual output dir");
    }

    let cases = [
        ("standard_1280x800", 1280.0_f32, 800.0_f32, 1.5_f32, 0usize),
        ("narrow_1024x720", 1024.0_f32, 720.0_f32, 1.5_f32, 1usize),
    ];

    for (slug, width, height, scale, step_idx) in cases {
        for (theme, theme_slug) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
            let mut state = OnboardingTourState::new(theme);
            if step_idx == 1 {
                assert!(state.apply_action(OnboardingTourAction::RunAudioCheck));
                assert!(state.apply_action(OnboardingTourAction::Next));
                assert!(state.apply_action(OnboardingTourAction::SelectQuickStart(
                    QuickStartChoice::LoadDemoNeonNightDrive
                )));
            } else {
                assert!(state.apply_action(OnboardingTourAction::RunAudioCheck));
            }

            let layout_app = OnboardingHarnessApp::new(state.clone(), width, height, scale);
            let mut runtime = AppRuntime::new(layout_app, Vec2::new(width, height));
            runtime.set_theme(theme);
            let _ = runtime.frame(0.0);

            for key in [
                KEY_ONBOARDING_ROOT,
                KEY_ONBOARDING_PROGRESS_PILL,
                KEY_ONBOARDING_SPOTLIGHT_CANVAS,
                KEY_ONBOARDING_COACH_CARD,
            ] {
                let rect = runtime
                    .widget_rect(key)
                    .expect("onboarding tour widget must be mounted in headless layout");
                assert!(rect.origin.x >= 0.0);
                assert!(rect.origin.y >= 0.0);
                assert!(rect.size.x > 0.0);
                assert!(rect.size.y > 0.0);
                assert!(rect.origin.x + rect.size.x <= width + 0.5);
                assert!(rect.origin.y + rect.size.y <= height + 0.5);
            }

            let app = OnboardingHarnessApp::new(state, width, height, scale);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, width as u32, height as u32)
            else {
                continue;
            };
            harness.runtime_mut().set_theme(theme);
            let img = harness
                .render_frame(0.0)
                .expect("render onboarding tour offscreen frame");
            let full_rect = Rect::new(0.0, 0.0, width, height);
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!("onboarding_tour_{slug}_{theme_slug}.png"));
                img.save_png(&png_path)
                    .expect("save onboarding tour offscreen png");
            }
        }
    }
}
