use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::synth_visualizers::{
    FM_TOPOLOGY_MAX_PRIMITIVES, FmTopologyAction, GRANULAR_CLOUD_MAX_PRIMITIVES,
    GranularCloudAction, KEY_FM_TOPOLOGY_CANVAS, KEY_GRANULAR_CANVAS, KEY_WAVETABLE_CANVAS,
    SynthVisualizerTab, SynthVisualizersAction, SynthVisualizersViewportMetrics,
    SynthVisualizersWorkspaceState, WAVETABLE_3D_MAX_PRIMITIVES, WavetableRenderMode,
    WavetableVisualizerAction, apply_synth_visualizers_action, build_fm_topology_draw_commands,
    build_granular_draw_commands, build_synth_visualizers_workspace, build_wavetable_draw_commands,
};
use unbound_daw_dsp::nodes::NoteSource;
use unbound_daw_dsp::nodes::fm_synth::FmAlgorithm;
use unbound_daw_dsp::nodes::granular::{GranularParams, GranularSynth, GranularWindowKind};
use unbound_daw_dsp::nodes::wavetable::{WarpMode, WavetableBankKind};
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

struct IntegrationSynthVisualizersApp {
    state: SynthVisualizersWorkspaceState,
    metrics: SynthVisualizersViewportMetrics,
}

impl IntegrationSynthVisualizersApp {
    fn populated(theme: ThemeKind, width: f32, height: f32) -> Self {
        let mut state = SynthVisualizersWorkspaceState::new(theme);
        let _ = state.apply_action(SynthVisualizersAction::Wavetable(
            WavetableVisualizerAction::SetBank(WavetableBankKind::Formant),
        ));
        let _ = state.apply_action(SynthVisualizersAction::Wavetable(
            WavetableVisualizerAction::SetRenderMode(WavetableRenderMode::Isometric3D),
        ));
        let _ = state.apply_action(SynthVisualizersAction::Wavetable(
            WavetableVisualizerAction::SetMorph(0.42),
        ));
        let _ = state.apply_action(SynthVisualizersAction::Wavetable(
            WavetableVisualizerAction::SetModulatedMorph(Some(0.68)),
        ));
        let _ = state.apply_action(SynthVisualizersAction::Wavetable(
            WavetableVisualizerAction::SetWarpMode(WarpMode::Fold),
        ));
        let _ = state.apply_action(SynthVisualizersAction::Wavetable(
            WavetableVisualizerAction::SetWarpAmount(0.38),
        ));

        let _ = state.apply_action(SynthVisualizersAction::Fm(
            FmTopologyAction::SelectAlgorithm(FmAlgorithm::SingleSourceSplit),
        ));
        let _ = state.apply_action(SynthVisualizersAction::Fm(FmTopologyAction::FocusOperator(
            2,
        )));
        let _ = state.apply_action(SynthVisualizersAction::Fm(FmTopologyAction::SetFeedback(
            0.65,
        )));

        let mut synth = GranularSynth::new(GranularParams::default(), 48_000.0, RenderSeed::new(9));
        synth.note_on(60, 110, NoteSource::Sequence);
        let mut out_l = [0.0; BLOCK_FRAMES];
        let mut out_r = [0.0; BLOCK_FRAMES];
        for _ in 0..24 {
            synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        }
        let snapshot = synth.capture_grain_snapshot();
        let _ = state.apply_action(SynthVisualizersAction::Granular(
            GranularCloudAction::UpdateCloudSnapshot(Box::new(snapshot)),
        ));
        let _ = state.apply_action(SynthVisualizersAction::Granular(
            GranularCloudAction::SetWindowKind(GranularWindowKind::Gaussian),
        ));

        Self {
            state,
            metrics: SynthVisualizersViewportMetrics::from_viewport(width, height, 1.5),
        }
    }
}

impl Application for IntegrationSynthVisualizersApp {
    type State = SynthVisualizersWorkspaceState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<SynthVisualizersAction>(ctx)
            && state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_synth_visualizers_workspace(state, self.metrics, builder);
    }
}

#[test]
fn m9_synth_visualizers_end_to_end_interactions_and_primitive_budget() {
    let metrics = SynthVisualizersViewportMetrics::from_viewport(1_280.0, 800.0, 1.5);
    let mut state = SynthVisualizersWorkspaceState::new(ThemeKind::Dark);
    let app = IntegrationSynthVisualizersApp {
        state: state.clone(),
        metrics,
    };
    let mut runtime = AppRuntime::new(app, Vec2::new(1_280.0, 800.0));

    let wt_rect = Rect::new(0.0, 0.0, 560.0, 260.0);
    assert!(apply_synth_visualizers_action(
        &mut state,
        &mut runtime,
        SynthVisualizersAction::Wavetable(WavetableVisualizerAction::BeginCanvasDrag {
            pointer: Vec2::new(140.0, 180.0),
            canvas_rect: wt_rect,
        }),
    ));
    assert!(apply_synth_visualizers_action(
        &mut state,
        &mut runtime,
        SynthVisualizersAction::Wavetable(WavetableVisualizerAction::UpdateCanvasDrag {
            pointer: Vec2::new(280.0, 100.0),
            canvas_rect: wt_rect,
            fine_tune: false,
        }),
    ));
    assert!(apply_synth_visualizers_action(
        &mut state,
        &mut runtime,
        SynthVisualizersAction::Wavetable(WavetableVisualizerAction::EndCanvasDrag),
    ));
    let wt_cmds =
        build_wavetable_draw_commands(&state.wavetable, metrics.wavetable_canvas_size, state.theme);
    assert!(wt_cmds.len() < WAVETABLE_3D_MAX_PRIMITIVES);

    assert!(apply_synth_visualizers_action(
        &mut state,
        &mut runtime,
        SynthVisualizersAction::Fm(FmTopologyAction::SelectAlgorithm(FmAlgorithm::OneToThree)),
    ));
    assert!(apply_synth_visualizers_action(
        &mut state,
        &mut runtime,
        SynthVisualizersAction::Fm(FmTopologyAction::FocusOperator(3)),
    ));
    let fm_cmds = build_fm_topology_draw_commands(&state.fm, metrics.fm_canvas_size, state.theme);
    assert!(fm_cmds.len() <= FM_TOPOLOGY_MAX_PRIMITIVES);

    assert!(apply_synth_visualizers_action(
        &mut state,
        &mut runtime,
        SynthVisualizersAction::Granular(GranularCloudAction::ToggleFreeze),
    ));
    let gr_cmds =
        build_granular_draw_commands(&state.granular, metrics.granular_canvas_size, state.theme);
    assert!(gr_cmds.len() <= GRANULAR_CLOUD_MAX_PRIMITIVES);

    assert!(apply_synth_visualizers_action(
        &mut state,
        &mut runtime,
        SynthVisualizersAction::SelectTab(SynthVisualizerTab::Wavetable),
    ));
    assert!(apply_synth_visualizers_action(
        &mut state,
        &mut runtime,
        SynthVisualizersAction::SetTheme(ThemeKind::Light),
    ));
}

#[test]
fn m9_synth_visualizers_offscreen_render_dual_theme_hidpi() {
    let capture_dir =
        std::env::var_os("SYNTH_VISUALIZERS_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        ("standard_1280x800_dark", 1280_u32, 800_u32, ThemeKind::Dark),
        (
            "standard_1280x800_light",
            1280_u32,
            800_u32,
            ThemeKind::Light,
        ),
        ("narrow_1024x720_dark", 1024_u32, 720_u32, ThemeKind::Dark),
        ("narrow_1024x720_light", 1024_u32, 720_u32, ThemeKind::Light),
    ];

    let mut standard_dark_img = None;
    for (name, w, h, theme) in cases {
        let app = IntegrationSynthVisualizersApp::populated(theme, w as f32, h as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render offscreen frame");

        let wt_rect = harness
            .runtime_mut()
            .widget_rect(KEY_WAVETABLE_CANVAS)
            .expect("wavetable canvas rect");
        let fm_rect = harness
            .runtime_mut()
            .widget_rect(KEY_FM_TOPOLOGY_CANVAS)
            .expect("fm topology canvas rect");
        let gr_rect = harness
            .runtime_mut()
            .widget_rect(KEY_GRANULAR_CANVAS)
            .expect("granular canvas rect");

        assert!(wt_rect.size.x >= 220.0);
        assert!(fm_rect.size.x >= 220.0);
        assert!(gr_rect.size.x >= 280.0);

        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save screenshot png");
        }

        if name == "standard_1280x800_dark" {
            standard_dark_img = Some(img);
        } else if name == "standard_1280x800_light"
            && let Some(dark_img) = &standard_dark_img
        {
            assert!(img.diff_region_ratio(dark_img, full_rect, 4) > 0.01);
        }
    }
}
