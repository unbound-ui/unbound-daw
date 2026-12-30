use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::dsp_curves::{
    CompressorCurveAction, GrHistoryAction, KEY_COMP_CURVE_CANVAS, KEY_GR_HISTORY_CANVAS,
};
use unbound_daw::views::eq_dynamics_panel::{
    DynamicsPanelAction, EqDynamicsPanelAction, EqDynamicsPanelState, EqDynamicsViewportMetrics,
    InteractiveEqAction, KEY_EQ_DYN_DYNAMICS_ROOT, KEY_EQ_DYN_EQ_CANVAS,
    KEY_EQ_DYNAMICS_PANEL_ROOT, PANEL_EQ_MAX_GAIN_DB, PANEL_EQ_MIN_GAIN_DB, PanelEqPlotBounds,
    SpectrumOverlayMode, UI_COPY_CATALOG, apply_eq_dynamics_panel_action, build_eq_dynamics_panel,
    evaluate_panel_composite_response_db,
};
use unbound_daw_audio::telemetry_fft::{
    MAX_FFT_BINS, TelemetryFftSnapshot, TrackGainReductionSnapshot,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

fn make_telemetry_snapshot(sequence: u64, peak_bin: usize, gr_db: f32) -> TelemetryFftSnapshot {
    let mut snap = TelemetryFftSnapshot::initial(48_000, 2048);
    snap.sequence = sequence;
    for idx in 1..snap.bin_count.min(MAX_FFT_BINS) {
        let dist = (idx as f32 - peak_bin as f32).abs();
        let val = (-14.0 - dist * 0.35 + (idx as f32 * 0.12).sin() * 4.0).clamp(-88.0, -3.0);
        snap.spectrum_dbfs[idx] = val;
        snap.spectrum_peak_hold_dbfs[idx] = (val + 3.5).min(0.0);
    }
    snap.track_gr_count = 1;
    snap.track_gain_reductions[0] = TrackGainReductionSnapshot {
        track_id: 1,
        gain_reduction_db: gr_db,
        peak_hold_db: gr_db + 2.0,
        active: true,
    };
    snap
}

struct IntegrationEqDynamicsApp {
    state: EqDynamicsPanelState,
    metrics: EqDynamicsViewportMetrics,
}

impl IntegrationEqDynamicsApp {
    fn populated(theme: ThemeKind, width: f32, height: f32, scale_factor: f32) -> Self {
        let mut state = EqDynamicsPanelState::new(theme);
        let _ = state.apply_action(EqDynamicsPanelAction::Eq(
            InteractiveEqAction::SetBandFreqGain {
                band_id: 2,
                frequency_hz: 110.0,
                gain_db: 5.5,
            },
        ));
        let _ = state.apply_action(EqDynamicsPanelAction::Eq(
            InteractiveEqAction::SetBandFreqGain {
                band_id: 3,
                frequency_hz: 900.0,
                gain_db: -4.5,
            },
        ));
        let _ = state.apply_action(EqDynamicsPanelAction::Eq(
            InteractiveEqAction::SetBandFreqGain {
                band_id: 5,
                frequency_hz: 7_800.0,
                gain_db: 4.0,
            },
        ));
        let _ = state.apply_action(EqDynamicsPanelAction::Dynamics(
            DynamicsPanelAction::Compressor(CompressorCurveAction::SetThresholdDb(-18.0)),
        ));
        let _ = state.apply_action(EqDynamicsPanelAction::Dynamics(
            DynamicsPanelAction::Compressor(CompressorCurveAction::SetRatio(4.5)),
        ));
        let _ = state.apply_action(EqDynamicsPanelAction::Dynamics(
            DynamicsPanelAction::Compressor(CompressorCurveAction::SetKneeDb(6.0)),
        ));
        for step in 0..36_u64 {
            let phase = step as f32 * 0.25;
            let gr_db = (4.5 + phase.sin() * 3.0).clamp(0.5, 14.0);
            let snap = make_telemetry_snapshot(step + 1, 42, gr_db);
            state.ingest_telemetry_snapshot(&snap, None, None);
        }
        Self {
            state,
            metrics: EqDynamicsViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for IntegrationEqDynamicsApp {
    type State = EqDynamicsPanelState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<EqDynamicsPanelAction>(ctx)
            && state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        if let Some(eq_action) = event.action::<InteractiveEqAction>(ctx)
            && state.apply_action(EqDynamicsPanelAction::Eq(eq_action))
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        if let Some(dyn_action) = event.action::<DynamicsPanelAction>(ctx)
            && state.apply_action(EqDynamicsPanelAction::Dynamics(dyn_action))
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_eq_dynamics_panel(state, self.metrics, builder);
    }
}

#[test]
fn m9_eq_dynamics_end_to_end_interactions_and_telemetry_pipeline() {
    let metrics = EqDynamicsViewportMetrics::from_viewport(1_280.0, 800.0, 1.5);
    let mut state = EqDynamicsPanelState::new(ThemeKind::Dark);
    let app = IntegrationEqDynamicsApp {
        state: state.clone(),
        metrics,
    };
    let mut runtime = AppRuntime::new(app, Vec2::new(1_280.0, 800.0));

    let canvas = metrics.eq_canvas_size;
    let bounds = PanelEqPlotBounds::from_canvas_size(canvas);
    let band3 = state.eq.band_by_id(3).copied().expect("band 3");
    let start_pos = state.eq.band_handle_position(band3, bounds);

    assert!(apply_eq_dynamics_panel_action(
        &mut state,
        &mut runtime,
        EqDynamicsPanelAction::Eq(InteractiveEqAction::PointerDown {
            pos: start_pos,
            canvas_size: canvas,
        }),
    ));
    assert!(apply_eq_dynamics_panel_action(
        &mut state,
        &mut runtime,
        EqDynamicsPanelAction::Eq(InteractiveEqAction::PointerMove {
            pos: Vec2::new(bounds.left + bounds.width * 0.65, bounds.top),
            canvas_size: canvas,
            shift_fine: false,
        }),
    ));
    assert!(apply_eq_dynamics_panel_action(
        &mut state,
        &mut runtime,
        EqDynamicsPanelAction::Eq(InteractiveEqAction::PointerUp),
    ));
    let dragged = state.eq.band_by_id(3).copied().expect("dragged band 3");
    assert!((dragged.gain_db - PANEL_EQ_MAX_GAIN_DB).abs() < 0.1);
    assert!(
        evaluate_panel_composite_response_db(&state.eq.bands, dragged.frequency_hz, 48_000.0)
            > 20.0
    );

    let q_before = dragged.q;
    let dragged_pos = state.eq.band_handle_position(dragged, bounds);
    assert!(apply_eq_dynamics_panel_action(
        &mut state,
        &mut runtime,
        EqDynamicsPanelAction::Eq(InteractiveEqAction::PointerWheel {
            pos: dragged_pos,
            canvas_size: canvas,
            delta_steps: 2.0,
            shift_fine: true,
        }),
    ));
    let q_after_fine = state.eq.band_by_id(3).expect("band 3 after fine Q").q;
    assert!(q_after_fine > q_before);

    assert!(apply_eq_dynamics_panel_action(
        &mut state,
        &mut runtime,
        EqDynamicsPanelAction::Eq(InteractiveEqAction::PointerDoubleClick {
            pos: dragged_pos,
            canvas_size: canvas,
        }),
    ));
    assert!(state.eq.band_by_id(3).expect("reset band 3").gain_db.abs() < 1e-6);

    assert!(apply_eq_dynamics_panel_action(
        &mut state,
        &mut runtime,
        EqDynamicsPanelAction::Eq(InteractiveEqAction::SetBandFreqGain {
            band_id: 3,
            frequency_hz: 1_000.0,
            gain_db: PANEL_EQ_MIN_GAIN_DB,
        }),
    ));
    assert!(
        (state.eq.band_by_id(3).expect("min gain").gain_db - PANEL_EQ_MIN_GAIN_DB).abs() < 1e-6
    );

    assert!(apply_eq_dynamics_panel_action(
        &mut state,
        &mut runtime,
        EqDynamicsPanelAction::Eq(InteractiveEqAction::ToggleBandSolo(3)),
    ));
    assert_eq!(state.eq.solo_band_id, Some(3));
    assert!(apply_eq_dynamics_panel_action(
        &mut state,
        &mut runtime,
        EqDynamicsPanelAction::Eq(InteractiveEqAction::ToggleBandBypass(3)),
    ));
    assert!(!state.eq.band_by_id(3).expect("bypassed band 3").enabled);

    assert!(apply_eq_dynamics_panel_action(
        &mut state,
        &mut runtime,
        EqDynamicsPanelAction::Eq(InteractiveEqAction::SetSpectrumMode(
            SpectrumOverlayMode::PreEq
        )),
    ));
    assert!(apply_eq_dynamics_panel_action(
        &mut state,
        &mut runtime,
        EqDynamicsPanelAction::Eq(InteractiveEqAction::SetSpectrumMode(
            SpectrumOverlayMode::PostEq
        )),
    ));
    assert!(apply_eq_dynamics_panel_action(
        &mut state,
        &mut runtime,
        EqDynamicsPanelAction::Eq(InteractiveEqAction::SetSpectrumMode(
            SpectrumOverlayMode::DualCompare
        )),
    ));

    let snap = make_telemetry_snapshot(10, 44, 7.2);
    state.ingest_telemetry_snapshot(&snap, None, None);
    assert!(state.eq.spectrum.pre_eq.has_signal);
    assert!(state.eq.spectrum.post_eq.has_signal);
    assert!((state.dynamics.operating_point.gain_reduction_db - 7.2).abs() < 1e-4);
    assert_eq!(state.dynamics.gr_history.len(), 1);

    assert!(apply_eq_dynamics_panel_action(
        &mut state,
        &mut runtime,
        EqDynamicsPanelAction::Dynamics(DynamicsPanelAction::GrHistory(
            GrHistoryAction::ResetPeakHold
        )),
    ));
    assert!(apply_eq_dynamics_panel_action(
        &mut state,
        &mut runtime,
        EqDynamicsPanelAction::SetTheme(ThemeKind::Light),
    ));
}

#[test]
fn m9_eq_dynamics_offscreen_render_dual_theme_hidpi() {
    let capture_dir =
        std::env::var_os("EQ_DYNAMICS_PANEL_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "standard_1280x800_dark",
            1280u32,
            800u32,
            1.5_f32,
            ThemeKind::Dark,
        ),
        (
            "standard_1280x800_light",
            1280u32,
            800u32,
            1.5_f32,
            ThemeKind::Light,
        ),
        (
            "narrow_1024x720_dark",
            1024u32,
            720u32,
            1.5_f32,
            ThemeKind::Dark,
        ),
        (
            "narrow_1024x720_light",
            1024u32,
            720u32,
            1.5_f32,
            ThemeKind::Light,
        ),
    ];

    let mut standard_dark_img = None;
    for (name, w, h, scale, theme) in cases {
        let app = IntegrationEqDynamicsApp::populated(theme, w as f32, h as f32, scale);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render offscreen frame");

        let root_rect = harness
            .runtime_mut()
            .widget_rect(KEY_EQ_DYNAMICS_PANEL_ROOT)
            .expect("panel root rect");
        let eq_rect = harness
            .runtime_mut()
            .widget_rect(KEY_EQ_DYN_EQ_CANVAS)
            .expect("eq canvas rect");
        let dyn_rect = harness
            .runtime_mut()
            .widget_rect(KEY_EQ_DYN_DYNAMICS_ROOT)
            .expect("dynamics section rect");
        let comp_rect = harness
            .runtime_mut()
            .widget_rect(KEY_COMP_CURVE_CANVAS)
            .expect("comp canvas rect");
        let gr_rect = harness
            .runtime_mut()
            .widget_rect(KEY_GR_HISTORY_CANVAS)
            .expect("gr history canvas rect");

        assert!(root_rect.size.x >= 600.0);
        assert!(eq_rect.size.x >= 240.0);
        assert!(dyn_rect.size.x >= 220.0);
        assert!(comp_rect.size.x >= 180.0);
        assert!(gr_rect.size.x >= 180.0);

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

#[test]
fn m9_eq_dynamics_ui_copy_catalog_chinese_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "expected natural Chinese UI copy: {entry}"
        );
    }
}
