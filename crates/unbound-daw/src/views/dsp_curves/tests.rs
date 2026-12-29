use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw_dsp::nodes::compressor::CompressorParams;
use unbound_daw_dsp::nodes::parametric_eq::ParametricEqParams;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::dsp_curves::biquad_response::{
    BiquadCoeffs, DEFAULT_SAMPLE_RATE_HZ, EQ_MAX_FREQ_HZ, EQ_MAX_GAIN_DB, EQ_MAX_Q, EQ_MIN_FREQ_HZ,
    EQ_MIN_GAIN_DB, EQ_MIN_Q, EqBandKind, EqBandSpec, evaluate_band_response_db,
    evaluate_composite_response_db, freq_hz_to_x, gain_db_to_y, sample_composite_curve,
    x_to_freq_hz, y_to_gain_db,
};
use crate::views::dsp_curves::compressor_curve::{
    COMP_MAX_RATIO, COMP_MIN_RATIO, COMP_MIN_THRESHOLD_DB, COMP_TRAIL_CAPACITY,
    CompressorCurveAction, CompressorCurveState, CompressorCurveViewProps, CompressorDragHandle,
    CompressorPlotBounds, build_compressor_curve_canvas_commands,
    evaluate_compressor_gain_reduction_db, evaluate_compressor_output_db,
};
use crate::views::dsp_curves::copy::UI_COPY_CATALOG;
use crate::views::dsp_curves::eq_curve::{
    EqCurveAction, EqCurveState, EqCurveViewProps, EqKeyboardNudge, EqParamField, EqPlotBounds,
    build_eq_curve_canvas_commands,
};
use crate::views::dsp_curves::gr_history::{
    GR_DISPLAY_FLOOR_DB, GR_MAX_REDUCTION_DB, GrHistoryAction, GrHistoryBuffer, GrHistorySample,
    GrHistoryViewProps, build_gr_history_canvas_commands,
};
use crate::views::dsp_curves::{
    DspCurvesAction, DspCurvesViewportMetrics, DspCurvesWorkspaceState, apply_dsp_curves_action,
    build_dsp_curves_workspace,
};

struct DspCurvesHarnessApp {
    state: DspCurvesWorkspaceState,
    metrics: DspCurvesViewportMetrics,
    spectrum: Vec<f32>,
}

impl DspCurvesHarnessApp {
    fn new(theme: ThemeKind, width: f32, height: f32, scale: f32) -> Self {
        let mut state = DspCurvesWorkspaceState::new(theme);
        for step in 0..32 {
            let input_db = -32.0 + (step as f64) * 0.9;
            state.push_compressor_sample(input_db);
        }
        let spectrum = (0..64)
            .map(|i| -72.0 + ((i as f32 * 0.25).sin() * 24.0 + 24.0))
            .collect();
        Self {
            state,
            metrics: DspCurvesViewportMetrics::from_viewport(width, height, scale),
            spectrum,
        }
    }
}

impl Application for DspCurvesHarnessApp {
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
        if let Some(action) = event.action::<EqCurveAction>(ctx)
            && state.apply_action(DspCurvesAction::Eq(action))
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        if let Some(action) = event.action::<CompressorCurveAction>(ctx)
            && state.apply_action(DspCurvesAction::Compressor(action))
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        if let Some(action) = event.action::<GrHistoryAction>(ctx)
            && state.apply_action(DspCurvesAction::GrHistory(action))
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
fn biquad_low_shelf_peak_high_shelf_response_and_composite_accuracy() {
    let sr = DEFAULT_SAMPLE_RATE_HZ;
    let low = EqBandSpec::new(1, EqBandKind::LowShelf, 100.0, 6.0, 0.707);
    let mid = EqBandSpec::new(2, EqBandKind::Peak, 1_000.0, -4.5, 2.0);
    let high = EqBandSpec::new(3, EqBandKind::HighShelf, 8_000.0, 3.5, 0.707);

    let low_dc = evaluate_band_response_db(low, 20.0, sr);
    let low_hi = evaluate_band_response_db(low, 12_000.0, sr);
    assert!((low_dc - 6.0).abs() < 0.35, "low_dc={low_dc}");
    assert!(low_hi.abs() < 0.15, "low_hi={low_hi}");

    let mid_center = evaluate_band_response_db(mid, 1_000.0, sr);
    let mid_far = evaluate_band_response_db(mid, 80.0, sr);
    assert!(
        (mid_center - (-4.5)).abs() < 0.05,
        "mid_center={mid_center}"
    );
    assert!(mid_far.abs() < 0.15, "mid_far={mid_far}");

    let high_top = evaluate_band_response_db(high, 18_000.0, sr);
    let high_lo = evaluate_band_response_db(high, 50.0, sr);
    assert!((high_top - 3.5).abs() < 0.55, "high_top={high_top}");
    assert!(high_lo.abs() < 0.15, "high_lo={high_lo}");

    let bands = [low, mid, high];
    for freq in [30.0, 100.0, 500.0, 1_000.0, 4_000.0, 12_000.0] {
        let sum = evaluate_band_response_db(low, freq, sr)
            + evaluate_band_response_db(mid, freq, sr)
            + evaluate_band_response_db(high, freq, sr);
        let composite = evaluate_composite_response_db(&bands, freq, sr);
        assert!((sum - composite).abs() < 1e-6);
    }

    let hp = EqBandSpec::new(4, EqBandKind::HighPass, 200.0, 0.0, 0.707);
    assert!(evaluate_band_response_db(hp, 25.0, sr) < -18.0);
    assert!(evaluate_band_response_db(hp, 4_000.0, sr).abs() < 0.1);

    let lp = EqBandSpec::new(5, EqBandKind::LowPass, 2_000.0, 0.0, 0.707);
    assert!(evaluate_band_response_db(lp, 12_000.0, sr) < -18.0);
    assert!(evaluate_band_response_db(lp, 100.0, sr).abs() < 0.1);
}

#[test]
fn eq_coordinate_roundtrip_drag_wheel_q_clamping_and_double_click_reset() {
    let canvas_size = Vec2::new(600.0, 260.0);
    let bounds = EqPlotBounds::from_canvas_size(canvas_size);
    for freq in [20.0, 63.0, 250.0, 1_000.0, 4_500.0, 16_000.0, 20_000.0] {
        let x = freq_hz_to_x(freq, bounds.left, bounds.width);
        let recovered = x_to_freq_hz(x, bounds.left, bounds.width);
        assert!(
            ((recovered - freq) / freq).abs() < 1e-3,
            "freq={freq}, recovered={recovered}"
        );
    }
    for gain in [-18.0, -9.5, 0.0, 4.25, 18.0] {
        let y = gain_db_to_y(gain, bounds.top, bounds.height);
        let recovered = y_to_gain_db(y, bounds.top, bounds.height);
        assert!((recovered - gain).abs() < 1e-2);
    }

    let mut state = EqCurveState::from_parametric_eq_params(
        ParametricEqParams {
            mid_freq_hz: 1_000.0,
            mid_gain_db: 0.0,
            mid_q: 1.0,
            ..ParametricEqParams::default()
        },
        DEFAULT_SAMPLE_RATE_HZ,
    );
    let mid_band = *state.bands.iter().find(|b| b.id == 2).expect("mid band");
    let start_pos = state.band_handle_position(mid_band, bounds);

    assert!(state.apply_action(EqCurveAction::PointerDown {
        pos: start_pos,
        canvas_size,
    }));
    let target_pos = Vec2::new(
        freq_hz_to_x(2_500.0, bounds.left, bounds.width),
        gain_db_to_y(6.0, bounds.top, bounds.height),
    );
    assert!(state.apply_action(EqCurveAction::PointerMove {
        pos: target_pos,
        canvas_size,
        fine_tune: false,
    }));
    let moved = *state.bands.iter().find(|b| b.id == 2).expect("mid band");
    assert!((moved.frequency_hz - 2_500.0).abs() < 40.0);
    assert!((moved.gain_db - 6.0).abs() < 0.25);

    assert!(state.apply_action(EqCurveAction::PointerUp));
    let events = state.drain_transaction_events();
    assert!(
        events
            .iter()
            .any(|e| e.field == EqParamField::FrequencyHz && !e.gesture_active)
    );
    assert!(
        events
            .iter()
            .any(|e| e.field == EqParamField::GainDb && !e.gesture_active)
    );

    assert!(state.apply_action(EqCurveAction::PointerWheel {
        pos: target_pos,
        canvas_size,
        delta_steps: 50.0,
        fine_tune: false,
    }));
    let q_high = state.bands.iter().find(|b| b.id == 2).expect("mid band").q;
    assert!((q_high - EQ_MAX_Q).abs() < 1e-6);

    assert!(state.apply_action(EqCurveAction::PointerWheel {
        pos: target_pos,
        canvas_size,
        delta_steps: -50.0,
        fine_tune: false,
    }));
    let q_low = state.bands.iter().find(|b| b.id == 2).expect("mid band").q;
    assert!((q_low - EQ_MIN_Q).abs() < 1e-6);

    let current_pos = state.band_handle_position(
        *state.bands.iter().find(|b| b.id == 2).expect("mid band"),
        bounds,
    );
    assert!(state.apply_action(EqCurveAction::PointerDoubleClick {
        pos: current_pos,
        canvas_size,
    }));
    let after_reset = state
        .bands
        .iter()
        .find(|b| b.id == 2)
        .expect("mid band")
        .gain_db;
    assert!(after_reset.abs() < 1e-6);

    assert!(state.apply_action(EqCurveAction::KeyboardNudge {
        nudge: EqKeyboardNudge::GainUp,
        fine_tune: true,
    }));
    let after_nudge = state
        .bands
        .iter()
        .find(|b| b.id == 2)
        .expect("mid band")
        .gain_db;
    assert!((after_nudge - 0.1).abs() < 1e-6);
}

#[test]
fn compressor_hard_and_soft_knee_math_and_handle_drag() {
    let hard_gr_below = evaluate_compressor_gain_reduction_db(-24.0, -18.0, 4.0, 0.0);
    assert!(hard_gr_below.abs() < 1e-6);

    let hard_gr_above = evaluate_compressor_gain_reduction_db(-6.0, -18.0, 4.0, 0.0);
    assert!((hard_gr_above - 9.0).abs() < 1e-6);

    let soft_gr_at_thr = evaluate_compressor_gain_reduction_db(-18.0, -18.0, 4.0, 8.0);
    let expected_at_thr = (4.0 * 4.0 / (2.0 * 8.0)) * (1.0 - 1.0 / 4.0);
    assert!((soft_gr_at_thr - expected_at_thr).abs() < 1e-6);

    let soft_gr_below = evaluate_compressor_gain_reduction_db(-23.0, -18.0, 4.0, 8.0);
    assert!(soft_gr_below.abs() < 1e-6);

    let soft_gr_above = evaluate_compressor_gain_reduction_db(-6.0, -18.0, 4.0, 8.0);
    assert!((soft_gr_above - 9.0).abs() < 1e-6);

    let params = CompressorParams {
        threshold_db: -18.0,
        ratio: 4.0,
        knee_db: 0.0,
        makeup_gain_db: 3.0,
        ..CompressorParams::default()
    };
    let out_db = evaluate_compressor_output_db(-6.0, params);
    assert!((out_db - (-12.0)).abs() < 1e-6);

    let canvas_size = Vec2::new(320.0, 260.0);
    let bounds = CompressorPlotBounds::from_canvas_size(canvas_size);
    let mut state = CompressorCurveState::from_params(params);
    let thr_pos = state.threshold_handle_pos(bounds);
    assert_eq!(
        state.hit_test_handle(thr_pos, canvas_size),
        Some(CompressorDragHandle::Threshold)
    );
    assert!(state.apply_action(CompressorCurveAction::PointerDown {
        pos: thr_pos,
        canvas_size,
    }));
    let drag_target = Vec2::new(thr_pos.x - 40.0, thr_pos.y);
    assert!(state.apply_action(CompressorCurveAction::PointerMove {
        pos: drag_target,
        canvas_size,
        fine_tune: false,
    }));
    assert!(state.params.threshold_db < -18.0);
    assert!(state.params.threshold_db >= COMP_MIN_THRESHOLD_DB);
    assert!(state.apply_action(CompressorCurveAction::PointerUp));

    for i in 0..(COMP_TRAIL_CAPACITY + 10) {
        let in_db = -30.0 + (i as f64) * 0.5;
        let _ = state.apply_action(CompressorCurveAction::PushLiveOperatingPoint {
            input_db: in_db,
            output_db: evaluate_compressor_output_db(in_db, state.params),
        });
    }
    assert_eq!(state.trail_points.len(), COMP_TRAIL_CAPACITY);
}

#[test]
fn gr_history_ring_buffer_scroll_and_peak_hold() {
    let mut buf = GrHistoryBuffer::new(16);
    assert_eq!(buf.capacity(), 16);
    assert!(buf.is_empty());

    for i in 0..24 {
        let gr = if i == 10 { 14.5 } else { (i % 6) as f32 };
        buf.push(GrHistorySample::sanitized(-20.0, -20.0 - gr, gr));
    }
    assert_eq!(buf.len(), 16);
    assert!((buf.peak_gr_db() - 14.5).abs() < 1e-5);

    let ordered = buf.ordered_samples();
    assert_eq!(ordered.len(), 16);
    assert!((ordered[2].reduction_db - 14.5).abs() < 1e-5);
    assert!((ordered[15].reduction_db - 5.0).abs() < 1e-5);

    buf.reset_peak();
    assert!((buf.peak_gr_db() - buf.instant_gr_db()).abs() < 1e-5);

    buf.clear();
    assert!(buf.is_empty());
    assert!(buf.peak_gr_db().abs() < 1e-6);
}

#[test]
fn nan_inf_and_extreme_boundaries_never_panic_or_diverge() {
    let bad_band = EqBandSpec {
        id: 1,
        kind: EqBandKind::Peak,
        frequency_hz: f64::NAN,
        gain_db: f64::INFINITY,
        q: -5.0,
        enabled: true,
    };
    let db = evaluate_band_response_db(bad_band, f64::NEG_INFINITY, f64::NAN);
    assert!(db.is_finite());

    let coeffs = BiquadCoeffs::peak(0.0, 999.0, 0.0, -100.0);
    assert!(coeffs.magnitude_db(1_000.0, 48_000.0).is_finite());

    let curve = sample_composite_curve(&[bad_band], 4, f64::NAN);
    assert!(curve.iter().all(|(f, g)| f.is_finite() && g.is_finite()));

    let clamped_x = freq_hz_to_x(f64::NAN, f32::NAN, -10.0);
    assert!(clamped_x.is_finite());
    let clamped_f = x_to_freq_hz(f32::INFINITY, 0.0, 100.0);
    assert!((EQ_MIN_FREQ_HZ..=EQ_MAX_FREQ_HZ).contains(&clamped_f));
    let clamped_g = y_to_gain_db(f32::NEG_INFINITY, 0.0, 100.0);
    assert!((EQ_MIN_GAIN_DB..=EQ_MAX_GAIN_DB).contains(&clamped_g));

    let bad_gr = evaluate_compressor_gain_reduction_db(f64::NAN, f64::INFINITY, -2.0, f64::NAN);
    assert!(bad_gr.is_finite());
    let bad_out = evaluate_compressor_output_db(
        f64::INFINITY,
        CompressorParams {
            threshold_db: f64::NAN,
            ratio: f64::NEG_INFINITY,
            knee_db: -4.0,
            makeup_gain_db: f64::INFINITY,
            ..CompressorParams::default()
        },
    );
    assert!(bad_out.is_finite());

    let mut comp_state = CompressorCurveState::default();
    assert!(!comp_state.apply_action(CompressorCurveAction::SetRatio(f64::NAN)));
    assert!(comp_state.apply_action(CompressorCurveAction::SetRatio(999.0)));
    assert!((comp_state.params.ratio - COMP_MAX_RATIO).abs() < 1e-6);
    assert!(comp_state.apply_action(CompressorCurveAction::SetRatio(0.1)));
    assert!((comp_state.params.ratio - COMP_MIN_RATIO).abs() < 1e-6);

    let bad_sample = GrHistorySample::sanitized(f32::NAN, f32::INFINITY, f32::INFINITY);
    assert!((bad_sample.input_db - GR_DISPLAY_FLOOR_DB).abs() < 1e-5);
    assert!((bad_sample.output_db - GR_DISPLAY_FLOOR_DB).abs() < 1e-5);
    assert!(bad_sample.reduction_db.abs() < 1e-5);
    let max_sample = GrHistorySample::sanitized(5.0, 5.0, 99.0);
    assert!((max_sample.reduction_db - GR_MAX_REDUCTION_DB).abs() < 1e-5);
}

#[test]
fn offscreen_view_renders_dark_and_light_hidpi_and_invalidates_on_interaction() {
    let spectrum: Vec<f32> = (0..64).map(|i| -64.0 + (i as f32 * 0.6)).collect();
    for (theme, scale) in [(ThemeKind::Dark, 1.5_f32), (ThemeKind::Light, 2.0_f32)] {
        let app = DspCurvesHarnessApp::new(theme, 1_280.0, 800.0, scale);
        let mut runtime = AppRuntime::new(app, Vec2::new(1_280.0, 800.0));
        let mut state = DspCurvesWorkspaceState::new(theme);
        state.push_compressor_sample(-10.0);
        state.push_compressor_sample(-6.0);

        let metrics = DspCurvesViewportMetrics::from_viewport(1_280.0, 800.0, scale);
        let eq_cmds = build_eq_curve_canvas_commands(
            &state.eq,
            &EqCurveViewProps {
                spectrum_bins_db: Some(&spectrum),
                theme,
                canvas_size: metrics.eq_canvas_size,
                scale_factor: scale,
            },
        );
        assert!(eq_cmds.len() > 20);

        let comp_cmds = build_compressor_curve_canvas_commands(
            &state.compressor,
            CompressorCurveViewProps {
                theme,
                canvas_size: metrics.compressor_canvas_size,
                scale_factor: scale,
            },
        );
        assert!(comp_cmds.len() > 12);

        let gr_samples = state.gr_history.ordered_samples();
        let gr_cmds = build_gr_history_canvas_commands(&GrHistoryViewProps {
            samples: &gr_samples,
            instant_gr_db: state.gr_history.instant_gr_db(),
            peak_gr_db: state.gr_history.peak_gr_db(),
            attack_ms: state.compressor.params.attack_ms,
            release_ms: state.compressor.params.release_ms,
            theme,
            canvas_size: metrics.gr_canvas_size,
            scale_factor: scale,
        });
        assert!(gr_cmds.len() > 10);

        let rev_before = state.revision;
        assert!(apply_dsp_curves_action(
            &mut state,
            &mut runtime,
            DspCurvesAction::Eq(EqCurveAction::SetBandFreqGain {
                band_id: 3,
                frequency_hz: 1_500.0,
                gain_db: 4.0,
            }),
        ));
        assert!(state.revision > rev_before);

        assert!(apply_dsp_curves_action(
            &mut state,
            &mut runtime,
            DspCurvesAction::GrHistory(GrHistoryAction::ResetPeakHold),
        ));
    }
}

#[test]
fn ui_copy_catalog_is_natural_chinese_without_internal_jargon() {
    let forbidden = [
        concat!("Vul", "kan"),
        concat!("Ad", "r"),
        concat!("Iss", "ue"),
        concat!("Biq", "uad"),
        concat!("FF", "T"),
        concat!("View", "Builder"),
        concat!("Draw2d", "Command"),
        concat!("Offscreen", "Test"),
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy entry must contain Chinese: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "forbidden token {token} found in {entry}"
            );
        }
    }
}
