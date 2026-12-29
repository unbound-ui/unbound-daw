use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::views::dsp_curves::{
    CompressorCurveAction, DspCurvesAction, DspCurvesViewportMetrics, DspCurvesWorkspaceState,
    EqCurveAction, EqKeyboardNudge, GrHistoryAction, apply_dsp_curves_action,
    build_dsp_curves_workspace, evaluate_composite_response_db,
    evaluate_compressor_gain_reduction_db,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

struct IntegrationDspCurvesApp {
    state: DspCurvesWorkspaceState,
    metrics: DspCurvesViewportMetrics,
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
        let bins = [-72.0_f32, -54.0, -36.0, -28.0, -40.0, -58.0, -70.0];
        build_dsp_curves_workspace(state, Some(&bins), self.metrics, builder);
    }
}

#[test]
fn dsp_curves_end_to_end_workspace_interaction_and_dsp_alignment() {
    let metrics = DspCurvesViewportMetrics::from_viewport(1_280.0, 800.0, 1.5);
    let mut state = DspCurvesWorkspaceState::new(ThemeKind::Dark);
    let app = IntegrationDspCurvesApp {
        state: state.clone(),
        metrics,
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
