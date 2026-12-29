use std::f32::consts::{FRAC_1_SQRT_2, TAU};

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::visualizers::copy::{
    COPY_STATUS_LOUDNESS_RESET, COPY_STATUS_PEAK_RESET, UI_COPY_CATALOG,
};
use crate::views::visualizers::fft_spectrum::{
    FftSpectrumState, MAX_SPECTRUM_DRAW_COMMANDS, SPECTRUM_PEAK_HOLD_SECS, SpectrumHoverCursor,
    SpectrumSmoothingPreset, SpectrumTiltSlope, apply_tilt_slope_db,
    build_fft_spectrum_draw_commands, db_to_norm_y, freq_hz_to_norm_x, freq_to_nearest_note_name,
    norm_x_to_freq_hz,
};
use crate::views::visualizers::goniometer::{
    GONIOMETER_TRAIL_LAYERS, GoniometerState, MAX_GONIOMETER_DRAW_COMMANDS, PhaseHealthStatus,
    build_goniometer_draw_commands, compute_phase_correlation, correlation_bar_color,
    stereo_to_goniometer_point,
};
use crate::views::visualizers::lufs_master_meter::{
    LoudnessTargetPreset, LufsMasterMeterState, MAX_LOUDNESS_DRAW_COMMANDS, TruePeakAlarmState,
    build_lufs_meter_draw_commands, loudness_to_norm,
};
use crate::views::visualizers::telemetry_feed::{
    AcousticTelemetryAnalyzer, LOUDNESS_FLOOR_LUFS, SPECTRUM_BIN_COUNT, SPECTRUM_FLOOR_DB,
    SpectrumBandBins, TestExcitationKind, synthesize_deterministic_frame,
};
use crate::views::visualizers::{
    VisualizerSuiteAction, VisualizerSuiteState, VisualizerViewportMetrics,
    apply_visualizer_action, build_visualizer_suite_view,
};

struct VisualizerHarnessApp {
    state: VisualizerSuiteState,
    metrics: VisualizerViewportMetrics,
}

impl VisualizerHarnessApp {
    fn new(theme: ThemeKind, width: f32, height: f32, scale: f32) -> Self {
        Self {
            state: VisualizerSuiteState::new(theme),
            metrics: VisualizerViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for VisualizerHarnessApp {
    type State = VisualizerSuiteState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<VisualizerSuiteAction>(ctx)
            && state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_visualizer_suite_view(state, self.metrics, builder);
    }
}

fn assert_all_draw_commands_finite(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect {
                rect,
                stroke_width,
                opacity,
                ..
            }
            | Draw2dCommand::RoundedRect {
                rect,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(rect.origin.x.is_finite() && rect.origin.y.is_finite());
                assert!(rect.width().is_finite() && rect.height().is_finite());
                assert!(stroke_width.is_finite() && opacity.is_finite());
            }
            Draw2dCommand::Line {
                start,
                end,
                width,
                opacity,
                ..
            } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
                assert!(width.is_finite() && opacity.is_finite());
            }
            Draw2dCommand::Circle {
                center,
                radius,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(center.x.is_finite() && center.y.is_finite());
                assert!(radius.is_finite() && stroke_width.is_finite() && opacity.is_finite());
            }
            Draw2dCommand::Polyline {
                points,
                width,
                opacity,
                ..
            } => {
                assert!(width.is_finite() && opacity.is_finite());
                for p in points {
                    assert!(p.x.is_finite() && p.y.is_finite());
                }
            }
            _ => {}
        }
    }
}

#[test]
fn log_frequency_mapping_and_tilt_slope_precision() {
    assert!((freq_hz_to_norm_x(20.0) - 0.0).abs() < 1e-5);
    assert!((freq_hz_to_norm_x(20_000.0) - 1.0).abs() < 1e-5);
    for freq in [30.0_f32, 125.0, 440.0, 1_000.0, 4_000.0, 16_000.0] {
        let nx = freq_hz_to_norm_x(freq);
        let back = norm_x_to_freq_hz(nx);
        assert!((back - freq).abs() / freq < 1e-4);
    }

    assert!((apply_tilt_slope_db(-24.0, 1_000.0, SpectrumTiltSlope::Flat) - -24.0).abs() < 1e-4);
    assert!(
        (apply_tilt_slope_db(-24.0, 2_000.0, SpectrumTiltSlope::PinkNoise3Db) - -21.0).abs() < 1e-4
    );
    assert!(
        (apply_tilt_slope_db(-24.0, 500.0, SpectrumTiltSlope::ModernMix4_5Db) - -28.5).abs() < 1e-4
    );
    assert!((db_to_norm_y(0.0) - 0.0).abs() < 1e-5);
    assert!((db_to_norm_y(SPECTRUM_FLOOR_DB) - 1.0).abs() < 1e-5);
}

#[test]
fn nearest_note_name_and_hover_crosshair_readout() {
    assert_eq!(freq_to_nearest_note_name(440.0), "A4");
    assert_eq!(freq_to_nearest_note_name(880.0), "A5");
    assert_eq!(freq_to_nearest_note_name(261.6256), "C4");
    assert_eq!(freq_to_nearest_note_name(0.0), "--");
    assert_eq!(freq_to_nearest_note_name(f32::NAN), "--");

    let mut spectrum = FftSpectrumState::default();
    let nx_440 = freq_hz_to_norm_x(440.0);
    spectrum.set_hover(Some(SpectrumHoverCursor {
        norm_x: nx_440,
        norm_y: 0.2,
    }));
    let readout = spectrum.hover_readout().expect("hover readout");
    assert_eq!(readout.note_name, "A4");
    assert!((readout.freq_hz - 440.0).abs() < 0.5);
    assert!((readout.level_db - -18.0).abs() < 0.2);
    assert!(readout.formatted.contains("A4"));
    assert!(readout.formatted.contains("440"));
}

#[test]
fn spectrum_peak_hold_rises_decays_and_resets() {
    let mut spectrum = FftSpectrumState {
        smoothing: SpectrumSmoothingPreset::Fast,
        ..FftSpectrumState::default()
    };
    let loud = SpectrumBandBins {
        magnitudes_db: [-12.0; SPECTRUM_BIN_COUNT],
    };
    for _ in 0..12 {
        spectrum.ingest(&loud, 1.0 / 60.0);
    }
    let peak_after_loud = spectrum.peak_hold_db[32];
    assert!(peak_after_loud > -14.0);

    let silent = SpectrumBandBins::default();
    spectrum.ingest(&silent, SPECTRUM_PEAK_HOLD_SECS * 0.5);
    assert!((spectrum.peak_hold_db[32] - peak_after_loud).abs() < 1e-4);

    for _ in 0..8 {
        spectrum.ingest(&silent, 0.35);
    }
    assert!(spectrum.peak_hold_db[32] < peak_after_loud - 10.0);

    spectrum.ingest(&loud, 0.05);
    let elevated = spectrum.peak_hold_db[32];
    spectrum.ingest(&silent, 0.2);
    assert!(spectrum.peak_hold_db[32] >= elevated - 1e-4);
    spectrum.reset_peak_hold();
    assert!((spectrum.peak_hold_db[32] - spectrum.smoothed_db[32]).abs() < 1e-5);
}

#[test]
fn goniometer_coordinates_and_phase_correlation_signals() {
    let mid = stereo_to_goniometer_point(0.7, 0.7);
    assert!(mid.side_x.abs() < 1e-5);
    assert!((mid.mid_y - (1.4 * FRAC_1_SQRT_2)).abs() < 1e-4);

    let anti = stereo_to_goniometer_point(0.7, -0.7);
    assert!(anti.mid_y.abs() < 1e-5);
    assert!((anti.side_x - (-1.4 * FRAC_1_SQRT_2)).abs() < 1e-4);

    let left_only = stereo_to_goniometer_point(1.0, 0.0);
    assert!((left_only.side_x - -FRAC_1_SQRT_2).abs() < 1e-4);
    assert!((left_only.mid_y - FRAC_1_SQRT_2).abs() < 1e-4);

    let in_phase = synthesize_deterministic_frame(TestExcitationKind::InPhaseSine440, 1);
    let corr_in = compute_phase_correlation(&in_phase.scope);
    assert!((corr_in - 1.0).abs() < 1e-3);
    assert_eq!(
        PhaseHealthStatus::from_correlation(corr_in),
        PhaseHealthStatus::SafeInPhase
    );

    let anti_phase = synthesize_deterministic_frame(TestExcitationKind::AntiPhaseSine440, 2);
    let corr_anti = compute_phase_correlation(&anti_phase.scope);
    assert!((corr_anti + 1.0).abs() < 1e-3);
    assert_eq!(
        PhaseHealthStatus::from_correlation(corr_anti),
        PhaseHealthStatus::AntiPhaseWarning
    );

    let mono_left = synthesize_deterministic_frame(TestExcitationKind::MonoLeftOnly, 3);
    assert!(compute_phase_correlation(&mono_left.scope).abs() < 1e-5);

    let wide = synthesize_deterministic_frame(TestExcitationKind::WideStereoQuadrature, 4);
    let corr_wide = compute_phase_correlation(&wide.scope);
    assert!(corr_wide.abs() < 0.25);

    let mut gonio = GoniometerState::default();
    for seq in 0..8 {
        let frame = synthesize_deterministic_frame(TestExcitationKind::PinkNoiseProgram, seq);
        gonio.ingest(&frame.scope, 1.0 / 60.0);
    }
    assert_eq!(gonio.trails.len(), GONIOMETER_TRAIL_LAYERS);
    gonio.clear_trails();
    assert!(gonio.trails.is_empty());

    assert_ne!(
        correlation_bar_color(0.8, true),
        correlation_bar_color(-0.6, true)
    );
}

#[test]
fn lufs_master_meter_targets_clip_latch_and_reset() {
    let mut meter = LufsMasterMeterState::default();
    assert_eq!(meter.target, LoudnessTargetPreset::StreamingMinus14);
    assert_eq!(meter.alarm_state(), TruePeakAlarmState::Safe);

    let program = synthesize_deterministic_frame(TestExcitationKind::PinkNoiseProgram, 1);
    meter.ingest(&program.loudness);
    assert_eq!(meter.alarm_state(), TruePeakAlarmState::Safe);
    assert!((meter.delta_to_target_lufs() - -0.3).abs() < 0.2);

    meter.target = LoudnessTargetPreset::BroadcastMinus23;
    assert!(meter.delta_to_target_lufs() > 8.0);
    meter.target = LoudnessTargetPreset::ReleaseMinus9;
    assert!(meter.delta_to_target_lufs() < -4.0);

    let clip_frame = synthesize_deterministic_frame(TestExcitationKind::ClippingTransient, 2);
    meter.ingest(&clip_frame.loudness);
    assert!(meter.clip_latched_l);
    assert!(meter.clip_latched_r);
    assert_eq!(meter.alarm_state(), TruePeakAlarmState::ClipLatched);

    meter.ingest(&program.loudness);
    assert_eq!(meter.alarm_state(), TruePeakAlarmState::ClipLatched);

    meter.reset_integrated_and_clip();
    assert!(!meter.clip_latched_l);
    assert!(!meter.clip_latched_r);
    assert!((meter.integrated_lufs - LOUDNESS_FLOOR_LUFS).abs() < 1e-4);
    assert_eq!(meter.integrated_reset_count, 1);
    assert!(loudness_to_norm(-14.0) > loudness_to_norm(-23.0));
}

#[test]
fn incremental_analyzer_handles_real_audio_and_silence() {
    let mut analyzer = AcousticTelemetryAnalyzer::new(48_000);
    let mut left = vec![0.0_f32; 512];
    let mut right = vec![0.0_f32; 512];
    for i in 0..512 {
        let s = 0.5 * (TAU * 1_000.0 * i as f32 / 48_000.0).sin();
        left[i] = s;
        right[i] = s;
    }
    let frame = analyzer.analyze_block(&left, &right);
    assert_eq!(frame.sequence, 1);
    assert!(frame.loudness.true_peak_l_dbtp > -7.0);
    assert!(frame.loudness.momentary_lufs > LOUDNESS_FLOOR_LUFS);
    assert!((compute_phase_correlation(&frame.scope) - 1.0).abs() < 1e-3);

    analyzer.reset_integrated();
    let empty_frame = analyzer.analyze_block(&[], &[]);
    assert_eq!(empty_frame.loudness.integrated_lufs, LOUDNESS_FLOOR_LUFS);
}

#[test]
fn silence_and_nan_inf_fault_injection_never_panics_and_stays_bounded() {
    let mut suite = VisualizerSuiteState::new(ThemeKind::Dark);
    let silent = synthesize_deterministic_frame(TestExcitationKind::Silence, 1);
    suite.ingest_frame(&silent, 0.0);

    let fault = synthesize_deterministic_frame(TestExcitationKind::NanAndInfFault, 2);
    suite.ingest_frame(&fault, f32::NAN);
    suite.spectrum.set_hover(Some(SpectrumHoverCursor {
        norm_x: f32::NAN,
        norm_y: f32::INFINITY,
    }));

    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        let spec_cmds = build_fft_spectrum_draw_commands(&suite.spectrum, 640.0, 210.0, theme);
        let gonio_cmds = build_goniometer_draw_commands(&suite.goniometer, 320.0, 210.0, theme);
        let lufs_cmds = build_lufs_meter_draw_commands(&suite.loudness, 320.0, 210.0, theme);

        assert!(!spec_cmds.is_empty() && spec_cmds.len() <= MAX_SPECTRUM_DRAW_COMMANDS);
        assert!(!gonio_cmds.is_empty() && gonio_cmds.len() <= MAX_GONIOMETER_DRAW_COMMANDS);
        assert!(!lufs_cmds.is_empty() && lufs_cmds.len() <= MAX_LOUDNESS_DRAW_COMMANDS);

        assert_all_draw_commands_finite(&spec_cmds);
        assert_all_draw_commands_finite(&gonio_cmds);
        assert_all_draw_commands_finite(&lufs_cmds);
    }
}

#[test]
fn offscreen_suite_renders_dual_themes_and_hidpi_viewports() {
    let viewports = [(1280.0_f32, 800.0_f32, 1.5_f32), (1024.0, 720.0, 1.5)];
    for (w, h, scale) in viewports {
        for theme in [ThemeKind::Dark, ThemeKind::Light] {
            let app = VisualizerHarnessApp::new(theme, w, h, scale);
            let mut runtime = AppRuntime::new(app, Vec2::new(w, h));
            let mut state = VisualizerSuiteState::new(theme);
            let frame = synthesize_deterministic_frame(TestExcitationKind::PinkNoiseProgram, 10);
            state.ingest_frame(&frame, 1.0 / 60.0);

            let metrics = VisualizerViewportMetrics::from_viewport(w, h, scale);
            assert!(metrics.spectrum_canvas_size.x <= w);
            assert!(metrics.goniometer_canvas_size.x + metrics.loudness_canvas_size.x <= w);

            let rev0 = state.revision;
            assert!(apply_visualizer_action(
                &mut state,
                &mut runtime,
                VisualizerSuiteAction::SetTiltSlope(SpectrumTiltSlope::ModernMix4_5Db),
            ));
            assert!(state.revision > rev0);

            assert!(apply_visualizer_action(
                &mut state,
                &mut runtime,
                VisualizerSuiteAction::ResetSpectrumPeakHold,
            ));
            assert_eq!(state.status_message, COPY_STATUS_PEAK_RESET);

            assert!(apply_visualizer_action(
                &mut state,
                &mut runtime,
                VisualizerSuiteAction::ResetLoudnessAndClip,
            ));
            assert_eq!(state.status_message, COPY_STATUS_LOUDNESS_RESET);
        }
    }
}

#[test]
fn ui_copy_catalog_is_clean_chinese_without_internal_terms() {
    let banned = [
        concat!("AD", "R"),
        concat!("Iss", "ue"),
        concat!("unb", "ound-ui"),
        concat!("Vul", "kan"),
        concat!("FF", "I"),
        concat!("MC", "P"),
        concat!("View", "Builder"),
        concat!("Patch", "Graph"),
        concat!("Offscreen", "TestHarness"),
        concat!("Lav", "apipe"),
        concat!("Win", "VDD"),
    ];
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for term in banned {
            assert!(
                !entry.contains(term),
                "unexpected internal term {term} in copy: {entry}"
            );
        }
    }
}
