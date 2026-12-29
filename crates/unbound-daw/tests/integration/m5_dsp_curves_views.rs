use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::dsp_curves::{
    CompressorCurveAction, DspCurvesAction, DspCurvesViewportMetrics, DspCurvesWorkspaceState,
    EqCurveAction, EqKeyboardNudge, GrHistoryAction, KEY_COMP_CURVE_CANVAS, KEY_EQ_CURVE_CANVAS,
    KEY_GR_HISTORY_CANVAS, apply_dsp_curves_action, build_dsp_curves_workspace,
    evaluate_composite_response_db, evaluate_compressor_gain_reduction_db,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

struct IntegrationDspCurvesApp {
    state: DspCurvesWorkspaceState,
    metrics: DspCurvesViewportMetrics,
    spectrum: Vec<f32>,
}

impl IntegrationDspCurvesApp {
    fn populated(theme: ThemeKind, width: f32, height: f32) -> Self {
        let mut state = DspCurvesWorkspaceState::new(theme);
        let _ = state.apply_action(DspCurvesAction::Eq(EqCurveAction::SetBandFreqGain {
            band_id: 2,
            frequency_hz: 110.0,
            gain_db: 4.5,
        }));
        let _ = state.apply_action(DspCurvesAction::Eq(EqCurveAction::SetBandFreqGain {
            band_id: 3,
            frequency_hz: 1_200.0,
            gain_db: -3.5,
        }));
        let _ = state.apply_action(DspCurvesAction::Eq(EqCurveAction::SetBandFreqGain {
            band_id: 5,
            frequency_hz: 7_500.0,
            gain_db: 3.0,
        }));
        let _ = state.apply_action(DspCurvesAction::Compressor(
            CompressorCurveAction::SetThresholdDb(-20.0),
        ));
        let _ = state.apply_action(DspCurvesAction::Compressor(
            CompressorCurveAction::SetRatio(5.0),
        ));
        let _ = state.apply_action(DspCurvesAction::Compressor(
            CompressorCurveAction::SetKneeDb(6.0),
        ));
        for i in 0..48 {
            let phase = i as f64 * 0.28;
            let in_db = -26.0 + phase.sin() * 14.0 + (phase * 0.5).cos() * 6.0;
            state.push_compressor_sample(in_db);
        }
        let spectrum: Vec<f32> = (0..64)
            .map(|i| {
                let x = i as f32 * 0.18;
                (-66.0 + x.sin() * 18.0 + (x * 0.45).cos() * 14.0 + 18.0).clamp(-92.0, -4.0)
            })
            .collect();
        Self {
            state,
            metrics: DspCurvesViewportMetrics::from_viewport(width, height, 1.5),
            spectrum,
        }
    }
}

impl Application for IntegrationDspCurvesApp {
    type State = DspCurvesWorkspaceState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<DspCurvesAction>(ctx)
            && state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_dsp_curves_workspace(state, Some(&self.spectrum), self.metrics, builder);
    }
}

#[test]
fn dsp_curves_end_to_end_workspace_interaction_and_dsp_alignment() {
    let metrics = DspCurvesViewportMetrics::from_viewport(1_280.0, 800.0, 1.5);
    let mut state = DspCurvesWorkspaceState::new(ThemeKind::Dark);
    let app = IntegrationDspCurvesApp {
        state: state.clone(),
        metrics,
        spectrum: vec![-72.0, -54.0, -36.0, -28.0, -40.0, -58.0, -70.0],
    };
    let mut runtime = AppRuntime::new(app, Vec2::new(1_280.0, 800.0));

    assert!(apply_dsp_curves_action(
        &mut state,
        &mut runtime,
        DspCurvesAction::Eq(EqCurveAction::SetBandFreqGain {
            band_id: 3,
            frequency_hz: 1_000.0,
            gain_db: 5.0,
        }),
    ));
    let response_1k = evaluate_composite_response_db(&state.eq.bands, 1_000.0, 48_000.0);
    assert!((response_1k - 5.0).abs() < 0.25);

    assert!(apply_dsp_curves_action(
        &mut state,
        &mut runtime,
        DspCurvesAction::Eq(EqCurveAction::KeyboardNudge {
            nudge: EqKeyboardNudge::ResetGain,
            fine_tune: false,
        }),
    ));
    let response_after_reset = evaluate_composite_response_db(&state.eq.bands, 1_000.0, 48_000.0);
    assert!(response_after_reset.abs() < 0.1);

    assert!(apply_dsp_curves_action(
        &mut state,
        &mut runtime,
        DspCurvesAction::Compressor(CompressorCurveAction::SetThresholdDb(-20.0)),
    ));
    assert!(apply_dsp_curves_action(
        &mut state,
        &mut runtime,
        DspCurvesAction::Compressor(CompressorCurveAction::SetRatio(6.0)),
    ));
    assert!(apply_dsp_curves_action(
        &mut state,
        &mut runtime,
        DspCurvesAction::Compressor(CompressorCurveAction::SetKneeDb(0.0)),
    ));

    state.push_compressor_sample(-8.0);
    let expected_gr = evaluate_compressor_gain_reduction_db(-8.0, -20.0, 6.0, 0.0);
    assert!((expected_gr - 10.0).abs() < 1e-6);
    assert!((state.gr_history.peak_gr_db() - 10.0).abs() < 0.05);

    assert!(apply_dsp_curves_action(
        &mut state,
        &mut runtime,
        DspCurvesAction::GrHistory(GrHistoryAction::ResetPeakHold),
    ));
    assert!(apply_dsp_curves_action(
        &mut state,
        &mut runtime,
        DspCurvesAction::SetTheme(ThemeKind::Light),
    ));
}

#[test]
fn m5_dsp_curves_offscreen_render_dual_theme_standard_and_narrow() {
    let capture_dir = std::env::var_os("DSP_CURVES_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        ("standard_1280x800_dark", 1280u32, 800u32, ThemeKind::Dark),
        ("standard_1280x800_light", 1280u32, 800u32, ThemeKind::Light),
        ("narrow_1024x720_dark", 1024u32, 720u32, ThemeKind::Dark),
        ("narrow_1024x720_light", 1024u32, 720u32, ThemeKind::Light),
    ];

    let mut standard_dark_img = None;
    for (name, w, h, theme) in cases {
        let app = IntegrationDspCurvesApp::populated(theme, w as f32, h as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render offscreen frame");

        let eq_rect = harness
            .runtime_mut()
            .widget_rect(KEY_EQ_CURVE_CANVAS)
            .expect("eq canvas rect");
        let comp_rect = harness
            .runtime_mut()
            .widget_rect(KEY_COMP_CURVE_CANVAS)
            .expect("comp canvas rect");
        let gr_rect = harness
            .runtime_mut()
            .widget_rect(KEY_GR_HISTORY_CANVAS)
            .expect("gr canvas rect");

        assert!(eq_rect.size.x >= 220.0);
        assert!(comp_rect.size.x >= 180.0);
        assert!(gr_rect.size.x >= 220.0);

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
