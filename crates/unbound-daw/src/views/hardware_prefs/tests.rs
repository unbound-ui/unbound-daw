use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw_audio::hardware_prefs::{HardwareBufferFrames, HardwareSampleRate};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::hardware_prefs::copy::UI_COPY_CATALOG;
use crate::views::hardware_prefs::state::{HardwarePrefsViewState, apply_hardware_prefs_action};
use crate::views::hardware_prefs::types::{
    HardwarePrefsNavKey, HardwarePrefsViewAction, HardwarePrefsViewEvent,
    HardwarePrefsViewportMetrics, KEY_HW_PREFS_TONE_TRIGGER_BTN,
};
use crate::views::hardware_prefs::view::{
    build_hardware_prefs_view, build_latency_bar_commands, build_tone_meter_commands,
};

struct HardwarePrefsHarnessApp {
    state: HardwarePrefsViewState,
    metrics: HardwarePrefsViewportMetrics,
}

impl HardwarePrefsHarnessApp {
    fn new(theme: ThemeKind, width: f32, height: f32, scale: f32) -> Self {
        let mut state = HardwarePrefsViewState::default();
        state.theme = theme;
        Self {
            state,
            metrics: HardwarePrefsViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for HardwarePrefsHarnessApp {
    type State = HardwarePrefsViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<HardwarePrefsViewAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_hardware_prefs_view(state, self.metrics, builder);
    }
}

#[test]
fn hardware_prefs_view_renders_dark_and_light_at_standard_and_narrow_viewports() {
    let viewports = [(1280.0_f32, 800.0_f32, 1.5_f32), (1024.0, 720.0, 1.5)];
    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for (width, height, scale) in viewports {
            let app = HardwarePrefsHarnessApp::new(theme, width, height, scale);
            let mut runtime = AppRuntime::new(app, Vec2::new(width, height));
            let metrics = HardwarePrefsViewportMetrics::from_viewport(width, height, scale);
            let mut state = HardwarePrefsViewState::default();
            state.theme = theme;

            let lat_cmds = build_latency_bar_commands(
                &state,
                metrics.latency_bar_size.x,
                metrics.latency_bar_size.y,
            );
            assert!(!lat_cmds.is_empty());

            let meter_cmds = build_tone_meter_commands(
                &state,
                metrics.tone_meter_size.x,
                metrics.tone_meter_size.y,
            );
            assert!(!meter_cmds.is_empty());

            assert!(apply_hardware_prefs_action(
                &mut state,
                &mut runtime,
                HardwarePrefsViewAction::SelectSampleRate(HardwareSampleRate::Hz96000),
            ));
            assert!(apply_hardware_prefs_action(
                &mut state,
                &mut runtime,
                HardwarePrefsViewAction::SelectBufferFrames(HardwareBufferFrames::Frames128),
            ));
            assert!(apply_hardware_prefs_action(
                &mut state,
                &mut runtime,
                HardwarePrefsViewAction::FocusWidget(KEY_HW_PREFS_TONE_TRIGGER_BTN),
            ));
            assert!(apply_hardware_prefs_action(
                &mut state,
                &mut runtime,
                HardwarePrefsViewAction::NavigateFocus(HardwarePrefsNavKey::Enter),
            ));

            let events = state.drain_events();
            assert_eq!(
                events,
                vec![
                    HardwarePrefsViewEvent::SampleRateSelected(96_000),
                    HardwarePrefsViewEvent::BufferFramesSelected(128),
                    HardwarePrefsViewEvent::CalibrationToneTriggered,
                ]
            );
        }
    }
}

#[test]
fn hardware_prefs_ui_copy_catalog_is_pure_chinese_without_internal_jargon() {
    let forbidden = [
        concat!("Vul", "kan"),
        concat!("unbound-", "ui"),
        concat!("unbound-", "webview"),
        concat!("View", "Builder"),
        concat!("Engine", "Snapshot"),
        concat!("Offscreen", "TestHarness"),
        concat!("Patch", "Graph"),
        concat!("Sample", "Frame"),
        concat!("Bpm", "Milli"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("Con", "solidator"),
        concat!("Lava", "pipe"),
        concat!("Win", "VDD"),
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
