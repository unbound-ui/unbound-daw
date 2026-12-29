use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::visualizers::{
    FftSpectrumState, GoniometerState, LUFS_SILENCE_FLOOR, LoudnessTargetPreset,
    LufsMasterMeterState, MAX_STUDIO_VISUALIZERS_DRAW_COMMANDS, PhaseCorrelationZone,
    RealtimeAcousticAnalyzer, RealtimeAcousticFrame, SPECTRUM_BIN_COUNT, SPECTRUM_FLOOR_DB,
    SpectrumSlope, SpectrumSmoothing, StudioVisualizersAction, StudioVisualizersState,
    StudioVisualizersViewportMetrics, UI_COPY_CATALOG, apply_slope_db,
    build_fft_spectrum_draw_commands, build_goniometer_draw_commands,
    build_lufs_meter_draw_commands, freq_hz_to_norm_x, frequency_to_nearest_note,
    generate_antiphase_sine_block, generate_clipping_block, generate_nan_inf_block,
    generate_pink_noise_block, generate_sine_block, norm_x_to_freq_hz, spectrum_bin_frequency_hz,
    stereo_to_ms_point,
};

fn assert_all_commands_finite(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect {
                rect,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(rect.x.is_finite() && rect.y.is_finite());
                assert!(rect.width.is_finite() && rect.height.is_finite());
                assert!(stroke_width.is_finite() && opacity.is_finite());
            }
            Draw2dCommand::RoundedRect {
                rect,
                radii,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(rect.x.is_finite() && rect.y.is_finite());
                assert!(rect.width.is_finite() && rect.height.is_finite());
                assert!(radii.iter().all(|r| r.is_finite()));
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
            _ => {}
        }
    }
}

#[test]
fn fft_analyzer_locates_440hz_sine_and_maps_12tet_notes() {
    let mut analyzer = RealtimeAcousticAnalyzer::new(48_000);
    let (l, r) = generate_sine_block(440.0, 48_000, 4096, 0.7, 0.0);
    let frame = analyzer.push_stereo_block(&l, &r);
    assert!(frame.is_all_finite());

    let (peak_idx, peak_db) = frame
        .spectrum_db
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("spectrum bin");
    let peak_freq = spectrum_bin_frequency_hz(peak_idx);
    assert!(peak_db > -20.0);
    assert!((peak_freq - 440.0).abs() < 75.0);

    let (note_a4, cents_a4) = frequency_to_nearest_note(440.0);
    assert_eq!(note_a4, "A4");
    assert_eq!(cents_a4, 0);

    let (note_c4, cents_c4) = frequency_to_nearest_note(261.6256);
    assert_eq!(note_c4, "C4");
    assert!(cents_c4.abs() <= 1);

    let (note_bad, _) = frequency_to_nearest_note(f32::NAN);
    assert_eq!(note_bad, "--");
}

#[test]
fn fft_slope_smoothing_peak_hold_and_hover_readout_behave_accurately() {
    let flat_hi = apply_slope_db(-30.0, 4000.0, SpectrumSlope::Flat0);
    let pink_hi = apply_slope_db(-30.0, 4000.0, SpectrumSlope::Pink3);
    let studio_hi = apply_slope_db(-30.0, 4000.0, SpectrumSlope::Studio45);
    assert!(studio_hi > pink_hi && pink_hi > flat_hi);

    let mut analyzer = RealtimeAcousticAnalyzer::new(48_000);
    let (l, r) = generate_sine_block(1000.0, 48_000, 4096, 0.8, 0.0);
    let loud_frame = analyzer.push_stereo_block(&l, &r);

    let mut fft = FftSpectrumState::default();
    fft.ingest_frame(&loud_frame, 1.0 / 60.0);
    let peak_before = fft
        .peak_hold_db
        .iter()
        .copied()
        .fold(SPECTRUM_FLOOR_DB, f32::max);
    assert!(peak_before > -30.0);

    let silent = RealtimeAcousticFrame::silence(48_000);
    for _ in 0..20 {
        fft.ingest_frame(&silent, 1.0 / 60.0);
    }
    let peak_held = fft
        .peak_hold_db
        .iter()
        .copied()
        .fold(SPECTRUM_FLOOR_DB, f32::max);
    assert!((peak_held - peak_before).abs() < 1e-4);

    fft.reset_peak_hold();
    let peak_after_reset = fft
        .peak_hold_db
        .iter()
        .copied()
        .fold(SPECTRUM_FLOOR_DB, f32::max);
    assert!(peak_after_reset < peak_before - 5.0);

    let nx_440 = freq_hz_to_norm_x(440.0);
    let roundtrip = norm_x_to_freq_hz(nx_440);
    assert!((roundtrip - 440.0).abs() < 1.0);

    fft.hover_norm = Some(Vec2::new(nx_440, 0.5));
    let readout = fft.hover_readout().expect("hover readout");
    assert_eq!(readout.note_name, "A4");
    assert!((readout.freq_hz - 440.0).abs() < 1.5);
}

#[test]
fn goniometer_45deg_ms_rotation_and_phase_correlation_zones() {
    let mono = stereo_to_ms_point(0.7, 0.7);
    assert!(mono.x.abs() < 1e-5);
    assert!(mono.y > 0.9);

    let anti = stereo_to_ms_point(0.7, -0.7);
    assert!(anti.x < -0.9);
    assert!(anti.y.abs() < 1e-5);

    let pure_left = stereo_to_ms_point(1.0, 0.0);
    assert!(pure_left.x < -0.6 && pure_left.y > 0.6);

    let pure_right = stereo_to_ms_point(0.0, 1.0);
    assert!(pure_right.x > 0.6 && pure_right.y > 0.6);

    let mut analyzer = RealtimeAcousticAnalyzer::new(48_000);
    let (l_in, r_in) = generate_sine_block(440.0, 48_000, 4096, 0.5, 0.0);
    let frame_in = analyzer.push_stereo_block(&l_in, &r_in);
    assert!(frame_in.phase_correlation > 0.95);

    let mut gonio = GoniometerState::default();
    for _ in 0..30 {
        gonio.ingest_frame(&frame_in, 1.0 / 60.0);
    }
    assert_eq!(gonio.correlation_zone(), PhaseCorrelationZone::InPhase);

    let (l_anti, r_anti) = generate_antiphase_sine_block(440.0, 48_000, 4096, 0.5);
    let frame_anti = analyzer.push_stereo_block(&l_anti, &r_anti);
    assert!(frame_anti.phase_correlation < -0.95);

    for _ in 0..40 {
        gonio.ingest_frame(&frame_anti, 1.0 / 60.0);
    }
    assert_eq!(
        gonio.correlation_zone(),
        PhaseCorrelationZone::AntiPhaseWarning
    );
}

#[test]
fn lufs_master_meter_targets_clip_latch_and_reset() {
    let mut analyzer = RealtimeAcousticAnalyzer::new(48_000);
    let (pl, pr) = generate_pink_noise_block(24_000, 0.65, 42);
    let frame = analyzer.push_stereo_block(&pl, &pr);
    assert!(frame.momentary_lufs > LUFS_SILENCE_FLOOR);
    assert!(frame.integrated_lufs > LUFS_SILENCE_FLOOR);

    let mut meter = LufsMasterMeterState::default();
    meter.ingest_frame(&frame);
    assert_eq!(meter.target_preset, LoudnessTargetPreset::Streaming14);
    assert_eq!(meter.target_preset.target_lufs(), -14.0);
    assert_eq!(meter.target_preset.next(), LoudnessTargetPreset::Broadcast23);
    assert_eq!(
        LoudnessTargetPreset::Broadcast23.next(),
        LoudnessTargetPreset::Release9
    );

    let (cl, cr) = generate_clipping_block(4096, 1.35);
    let clip_frame = analyzer.push_stereo_block(&cl, &cr);
    meter.ingest_frame(&clip_frame);
    assert!(meter.is_any_clip_latched());

    meter.reset_integrated_and_clips();
    assert!(!meter.is_any_clip_latched());
    assert_eq!(meter.integrated_lufs, LUFS_SILENCE_FLOOR);
}

#[test]
fn silence_and_nan_inf_inputs_remain_finite_with_bounded_draw_commands() {
    let mut analyzer = RealtimeAcousticAnalyzer::new(48_000);
    let (nl, nr) = generate_nan_inf_block(2048);
    let bad_frame = analyzer.push_stereo_block(&nl, &nr);
    assert!(bad_frame.is_all_finite());

    let mut state = StudioVisualizersState::default();
    state.ingest_frame(bad_frame, f32::NAN);
    assert!(state.latest_frame.is_all_finite());

    let metrics_1280 = StudioVisualizersViewportMetrics::from_viewport(1280.0, 800.0, 1.5);
    let metrics_1024 = StudioVisualizersViewportMetrics::from_viewport(1024.0, 720.0, 1.5);
    assert!(!metrics_1280.compact);
    assert!(metrics_1024.compact);

    for metrics in [metrics_1280, metrics_1024] {
        for dark in [true, false] {
            let fft_cmds =
                build_fft_spectrum_draw_commands(&state.fft, metrics.fft_canvas_size, dark);
            let gonio_cmds = build_goniometer_draw_commands(
                &state.goniometer,
                metrics.goniometer_canvas_size,
                dark,
            );
            let lufs_cmds =
                build_lufs_meter_draw_commands(&state.lufs, metrics.lufs_canvas_size, dark);
            assert_all_commands_finite(&fft_cmds);
            assert_all_commands_finite(&gonio_cmds);
            assert_all_commands_finite(&lufs_cmds);
            assert!(
                fft_cmds.len() + gonio_cmds.len() + lufs_cmds.len()
                    <= MAX_STUDIO_VISUALIZERS_DRAW_COMMANDS
            );
        }
    }
}

#[test]
fn studio_visualizers_actions_and_ui_copy_catalog_are_clean() {
    let mut state = StudioVisualizersState::with_demo_signal(ThemeKind::Dark);
    assert_eq!(state.fft.smoothed_db.len(), SPECTRUM_BIN_COUNT);

    assert!(state.apply_action(&StudioVisualizersAction::CycleSpectrumSlope));
    assert_eq!(state.fft.slope, SpectrumSlope::Studio45);
    assert!(state.apply_action(&StudioVisualizersAction::CycleSpectrumSmoothing));
    assert_eq!(state.fft.smoothing, SpectrumSmoothing::Slow);
    assert!(state.apply_action(&StudioVisualizersAction::TogglePeakHold));
    assert!(!state.fft.peak_hold_enabled);
    assert!(state.apply_action(&StudioVisualizersAction::ToggleGoniometerPersistence));
    assert!(!state.goniometer.persistence_enabled);
    assert!(state.apply_action(&StudioVisualizersAction::CycleLoudnessTarget));
    assert_eq!(state.lufs.target_preset, LoudnessTargetPreset::Broadcast23);
    assert!(
        state.apply_action(&StudioVisualizersAction::UpdateSpectrumHover(Some(
            Vec2::new(0.5, 0.5)
        )))
    );
    assert!(state.fft.hover_readout().is_some());

    let banned = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "unbound-webview",
        "Vulkan",
        "FFI",
        "MCP",
        "Consolidator",
        "PatchGraph",
        "BpmMilli",
        "SampleFrame",
        "PPQ",
        "EngineSnapshot",
        "ViewBuilder",
        "OffscreenTestHarness",
        "Lavapipe",
        "WinVDD",
        "DSP",
        "DTO",
        "RPC",
        "LockFree",
    ];
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for term in banned {
            assert!(!entry.contains(term), "forbidden term {term} in {entry}");
        }
    }
}
