use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::bridge::{EngineStatus, TransportState};
use unbound_daw::views::studio_transport::{
    CountInBars, PrimaryTimebase, StatusLoadLevel, StudioTransportAction, StudioTransportEvent,
    StudioTransportState, StudioViewportMetrics, TimeSignatureSpec, apply_studio_transport_action,
    build_studio_workspace_preview, classify_status_load, compute_dual_timebase_readout,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

struct IntegrationStudioApp {
    state: StudioTransportState,
    metrics: StudioViewportMetrics,
}

impl IntegrationStudioApp {
    fn new(theme: ThemeKind, width: f32, height: f32, scale: f32) -> Self {
        Self {
            state: StudioTransportState::new(theme),
            metrics: StudioViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for IntegrationStudioApp {
    type State = StudioTransportState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<StudioTransportAction>(ctx) {
            if state.apply_action(action) {
                return EventOutcome::new(DirtyFlags::ALL);
            }
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_studio_workspace_preview(state, self.metrics, builder);
    }
}

#[test]
fn m5_studio_transport_playback_timebase_and_bpm_actions_invalidate_runtime() {
    let app = IntegrationStudioApp::new(ThemeKind::Dark, 1280.0, 800.0, 1.5);
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let mut state = StudioTransportState::new(ThemeKind::Dark);

    assert!(apply_studio_transport_action(
        &mut state,
        &mut runtime,
        StudioTransportAction::TogglePlay,
    ));
    assert_eq!(state.transport.transport, TransportState::Playing);

    assert!(apply_studio_transport_action(
        &mut state,
        &mut runtime,
        StudioTransportAction::TogglePrimaryTimebase,
    ));
    assert_eq!(state.primary_timebase, PrimaryTimebase::Physical);

    assert!(apply_studio_transport_action(
        &mut state,
        &mut runtime,
        StudioTransportAction::AdjustBpmMilli(5_000),
    ));
    assert_eq!(state.transport.bpm_milli, 125_000);

    assert!(apply_studio_transport_action(
        &mut state,
        &mut runtime,
        StudioTransportAction::Stop,
    ));
    assert_eq!(state.transport.transport, TransportState::Stopped);
    assert_eq!(state.transport.playhead_tick, 0);

    let events = state.drain_events();
    assert_eq!(
        events,
        vec![
            StudioTransportEvent::PlayToggled(true),
            StudioTransportEvent::BpmChanged(125_000),
            StudioTransportEvent::Stopped,
        ]
    );
}

#[test]
fn m5_studio_transport_tap_tempo_and_metronome_workflow() {
    let app = IntegrationStudioApp::new(ThemeKind::Light, 1280.0, 800.0, 1.5);
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let mut state = StudioTransportState::new(ThemeKind::Light);

    for step in 0..4_u64 {
        assert!(apply_studio_transport_action(
            &mut state,
            &mut runtime,
            StudioTransportAction::TapTempoAtMs(1_000 + step * 461),
        ));
    }
    assert!((state.transport.bpm_milli as i32 - 130_152).abs() <= 5);

    assert!(apply_studio_transport_action(
        &mut state,
        &mut runtime,
        StudioTransportAction::ToggleMetronome,
    ));
    assert!(state.metronome.enabled);

    assert!(apply_studio_transport_action(
        &mut state,
        &mut runtime,
        StudioTransportAction::CycleCountIn,
    ));
    assert_eq!(state.metronome.count_in, CountInBars::OneBar);

    assert!(apply_studio_transport_action(
        &mut state,
        &mut runtime,
        StudioTransportAction::SetMetronomeVolume(0.85),
    ));
    assert!((state.metronome.volume - 0.85).abs() < 1e-5);
}

#[test]
fn m5_studio_status_bar_alert_states_and_quick_entries() {
    let app = IntegrationStudioApp::new(ThemeKind::Dark, 1024.0, 720.0, 1.5);
    let mut runtime = AppRuntime::new(app, Vec2::new(1024.0, 720.0));
    let mut state = StudioTransportState::new(ThemeKind::Dark);

    state.status_bar.engine_status = EngineStatus::Offline;
    state.status_bar.load_percent = 89.0;
    state.status_bar.underrun_count = 2;
    assert_eq!(
        classify_status_load(
            state.status_bar.load_percent,
            state.status_bar.underrun_count,
        ),
        StatusLoadLevel::Critical
    );

    assert!(apply_studio_transport_action(
        &mut state,
        &mut runtime,
        StudioTransportAction::OpenPerfDetail,
    ));
    assert!(apply_studio_transport_action(
        &mut state,
        &mut runtime,
        StudioTransportAction::OpenCommandPalette,
    ));
    assert_eq!(state.perf_detail_open_count, 1);
    assert_eq!(state.command_palette_open_count, 1);
}

#[test]
fn m5_studio_transport_renders_dark_light_wide_and_narrow_viewports() {
    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for (width, height) in [(1280.0_f32, 800.0_f32), (1024.0, 720.0)] {
            let app = IntegrationStudioApp::new(theme, width, height, 1.5);
            let mut runtime = AppRuntime::new(app, Vec2::new(width, height));
            let mut state = StudioTransportState::new(theme);
            let readout = compute_dual_timebase_readout(
                8 * 960,
                128_000,
                TimeSignatureSpec::new(6, 8),
                48_000,
                Some((0, 16 * 960)),
            );
            assert!(!readout.musical_display.is_empty());
            assert!(!readout.physical_display.is_empty());
            assert!(apply_studio_transport_action(
                &mut state,
                &mut runtime,
                StudioTransportAction::ToggleRecord,
            ));
            assert!(state.transport.recording);
        }
    }
}
