use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::views::visualizers::{
    KEY_VIS_LUFS_RESET_BTN, KEY_VIS_PEAK_HOLD_RESET_BTN, KEY_VIS_PEAK_HOLD_TOGGLE_BTN,
    KEY_VIS_PERSISTENCE_TOGGLE_BTN, KEY_VIS_SLOPE_CYCLE_BTN, KEY_VIS_SMOOTHING_CYCLE_BTN,
    KEY_VIS_TARGET_CYCLE_BTN, LoudnessTargetPreset, MAX_STUDIO_VISUALIZERS_DRAW_COMMANDS,
    PhaseCorrelationZone, RealtimeAcousticAnalyzer, SpectrumSlope, SpectrumSmoothing,
    StudioVisualizersAction, StudioVisualizersState, StudioVisualizersViewportMetrics,
    UI_COPY_CATALOG, build_studio_visualizers_panel, generate_antiphase_sine_block,
    generate_clipping_block, generate_nan_inf_block, generate_pink_noise_block,
    generate_sine_block,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

struct VisualizersHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
    viewport_height: f32,
    scale_factor: f32,
}

struct VisualizersHarnessState {
    vis: StudioVisualizersState,
    received_actions: Vec<StudioVisualizersAction>,
}

impl Application for VisualizersHarnessApp {
    type State = VisualizersHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        VisualizersHarnessState {
            vis: StudioVisualizersState::with_demo_signal(self.initial_theme),
            received_actions: Vec::new(),
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.vis.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<StudioVisualizersAction>(ctx) {
            state.received_actions.push(action.clone());
            if state.vis.apply_action(&action) {
                return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
            }
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let metrics = StudioVisualizersViewportMetrics::from_viewport(
            self.viewport_width,
            self.viewport_height,
            self.scale_factor,
        );
        build_studio_visualizers_panel(&state.vis, metrics, view);
    }
}

#[test]
fn m5_visualizers_dark_light_hidpi_viewports_and_interactive_controls() {
    let mut runtime = AppRuntime::new(
        VisualizersHarnessApp {
            initial_theme: ThemeKind::Dark,
            viewport_width: 1280.0,
            viewport_height: 800.0,
            scale_factor: 1.5,
        },
        Vec2::new(1280.0, 800.0),
    );
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    runtime.set_theme(ThemeKind::Light);
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    let click_keys = [
        KEY_VIS_SLOPE_CYCLE_BTN,
        KEY_VIS_SMOOTHING_CYCLE_BTN,
        KEY_VIS_PEAK_HOLD_TOGGLE_BTN,
        KEY_VIS_PEAK_HOLD_RESET_BTN,
        KEY_VIS_PERSISTENCE_TOGGLE_BTN,
        KEY_VIS_TARGET_CYCLE_BTN,
        KEY_VIS_LUFS_RESET_BTN,
    ];
    for key in click_keys {
        runtime.dispatch(AppEvent::Click {
            node: key,
            pos: Vec2::ZERO,
            count: 1,
        });
        runtime.invalidate();
        assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    }

    let state = runtime.state();
    assert_eq!(state.received_actions.len(), click_keys.len());
    assert_eq!(state.vis.fft.slope, SpectrumSlope::Studio45);
    assert_eq!(state.vis.fft.smoothing, SpectrumSmoothing::Slow);
    assert!(!state.vis.fft.peak_hold_enabled);
    assert!(!state.vis.goniometer.persistence_enabled);
    assert_eq!(
        state.vis.lufs.target_preset,
        LoudnessTargetPreset::Broadcast23
    );

    let mut compact_runtime = AppRuntime::new(
        VisualizersHarnessApp {
            initial_theme: ThemeKind::Dark,
            viewport_width: 1024.0,
            viewport_height: 720.0,
            scale_factor: 1.5,
        },
        Vec2::new(1024.0, 720.0),
    );
    assert!(compact_runtime.frame(1.0 / 60.0).primitives > 0);
    compact_runtime.set_theme(ThemeKind::Light);
    assert!(compact_runtime.frame(1.0 / 60.0).primitives > 0);
}

#[test]
fn m5_visualizers_60fps_stream_resilience_and_bounded_draw_budget() {
    let mut analyzer = RealtimeAcousticAnalyzer::new(48_000);
    let mut state = StudioVisualizersState::default();
    let metrics = StudioVisualizersViewportMetrics::from_viewport(1280.0, 800.0, 1.5);

    for step in 0..60_u64 {
        let (l, r) = match step {
            0..=9 => (vec![0.0; 1024], vec![0.0; 1024]),
            10..=24 => generate_sine_block(440.0, 48_000, 1024, 0.7, 0.0),
            25..=39 => generate_pink_noise_block(1024, 0.6, 100 + step),
            40..=49 => generate_antiphase_sine_block(220.0, 48_000, 1024, 0.6),
            50..=54 => generate_clipping_block(1024, 1.4),
            _ => generate_nan_inf_block(1024),
        };
        let frame = analyzer.push_stereo_block(&l, &r);
        state.ingest_frame(frame, 1.0 / 60.0);
        assert!(state.latest_frame.is_all_finite());
        assert!(state.total_draw_command_count(metrics) <= MAX_STUDIO_VISUALIZERS_DRAW_COMMANDS);
        if step == 49 {
            assert_eq!(
                state.goniometer.correlation_zone(),
                PhaseCorrelationZone::AntiPhaseWarning
            );
        }
        if step == 54 {
            assert!(state.lufs.is_any_clip_latched());
        }
    }

    assert!(state.apply_action(&StudioVisualizersAction::ResetIntegratedAndClips));
    assert!(!state.lufs.is_any_clip_latched());
    assert!(
        state.apply_action(&StudioVisualizersAction::UpdateSpectrumHover(Some(
            Vec2::new(0.45, 0.4)
        )))
    );
    assert!(state.fft.hover_readout().is_some());
    assert!(state.total_draw_command_count(metrics) <= MAX_STUDIO_VISUALIZERS_DRAW_COMMANDS);
}

#[test]
fn m5_visualizers_ui_copy_has_zero_jargon() {
    let banned = "ADR,MCP,RPC,DSP,Issue,PR,unbound-ui,unbound-webview,Vulkan,FFI,Consolidator,PatchGraph,BpmMilli,SampleFrame,PPQ,EngineSnapshot,ViewBuilder,OffscreenTestHarness,Lavapipe,WinVDD";
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(banned.split(',').all(|term| !entry.contains(term)));
    }
}
