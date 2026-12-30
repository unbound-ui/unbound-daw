use unbound_daw_audio::telemetry_fft::{
    MAX_FFT_BINS, TelemetryFftSnapshot, TrackGainReductionSnapshot,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::dsp_curves::biquad_response::{
    EQ_MAX_FREQ_HZ, EQ_MAX_Q, EQ_MIN_FREQ_HZ, EQ_MIN_Q, EqBandKind,
};
use crate::views::dsp_curves::compressor_curve::CompressorCurveAction;
use crate::views::dsp_curves::gr_history::GrHistoryAction;
use crate::views::eq_dynamics_panel::copy::UI_COPY_CATALOG;
use crate::views::eq_dynamics_panel::dynamics_panel::DynamicsPanelAction;
use crate::views::eq_dynamics_panel::eq_canvas::{
    InteractiveEqAction, InteractiveEqState, InteractiveEqViewProps, PANEL_EQ_MAX_GAIN_DB,
    PANEL_EQ_MIN_GAIN_DB, PanelEqKeyboardNudge, PanelEqParamField, PanelEqPlotBounds,
    build_interactive_eq_canvas_commands, evaluate_panel_composite_response_db, panel_gain_db_to_y,
    panel_y_to_gain_db,
};
use crate::views::eq_dynamics_panel::telemetry::{
    PANEL_SPECTRUM_BAND_COUNT, PANEL_SPECTRUM_FLOOR_DB, SpectrumOverlayMode,
};
use crate::views::eq_dynamics_panel::{
    EqDynamicsPanelAction, EqDynamicsPanelState, EqDynamicsViewportMetrics,
};

fn sample_fft_snapshot(
    sequence: u64,
    peak_bin: usize,
    peak_db: f32,
    track_id: u64,
    gr_db: f32,
) -> TelemetryFftSnapshot {
    let mut snap = TelemetryFftSnapshot::initial(48_000, 2048);
    snap.sequence = sequence;
    for idx in 1..snap.bin_count.min(MAX_FFT_BINS) {
        let dist = (idx as f32 - peak_bin as f32).abs();
        let val = (peak_db - dist * 0.45).max(-86.0);
        snap.spectrum_dbfs[idx] = val;
        snap.spectrum_peak_hold_dbfs[idx] = (val + 3.0).min(0.0);
    }
    snap.track_gr_count = 1;
    snap.track_gain_reductions[0] = TrackGainReductionSnapshot {
        track_id,
        gain_reduction_db: gr_db,
        peak_hold_db: gr_db + 1.5,
        active: true,
    };
    snap
}

#[test]
fn band_drag_covers_20hz_to_20khz_and_plus_minus_24db() {
    let mut eq = InteractiveEqState::default();
    let canvas_size = Vec2::new(640.0, 260.0);
    let bounds = PanelEqPlotBounds::from_canvas_size(canvas_size);

    let band3 = eq.band_by_id(3).copied().expect("band 3");
    let start_pos = eq.band_handle_position(band3, bounds);
    assert!(eq.apply_action(InteractiveEqAction::PointerDown {
        pos: start_pos,
        canvas_size,
    }));
    assert_eq!(eq.selected_band_id, 3);
    assert!(eq.active_drag.is_some());

    let top_right = Vec2::new(bounds.left + bounds.width, bounds.top);
    assert!(eq.apply_action(InteractiveEqAction::PointerMove {
        pos: top_right,
        canvas_size,
        shift_fine: false,
    }));
    let dragged_high = eq.band_by_id(3).copied().expect("band 3");
    assert!((dragged_high.frequency_hz - EQ_MAX_FREQ_HZ).abs() < 1.0);
    assert!((dragged_high.gain_db - PANEL_EQ_MAX_GAIN_DB).abs() < 0.05);

    let bottom_left = Vec2::new(bounds.left, bounds.top + bounds.height);
    assert!(eq.apply_action(InteractiveEqAction::PointerMove {
        pos: bottom_left,
        canvas_size,
        shift_fine: false,
    }));
    let dragged_low = eq.band_by_id(3).copied().expect("band 3");
    assert!((dragged_low.frequency_hz - EQ_MIN_FREQ_HZ).abs() < 0.5);
    assert!((dragged_low.gain_db - PANEL_EQ_MIN_GAIN_DB).abs() < 0.05);

    assert!(eq.apply_action(InteractiveEqAction::PointerUp));
    assert!(eq.active_drag.is_none());
    let events = eq.drain_transaction_events();
    assert!(
        events
            .iter()
            .any(|e| e.field == PanelEqParamField::FrequencyHz)
    );
    assert!(events.iter().any(|e| e.field == PanelEqParamField::GainDb));
}

#[test]
fn wheel_q_adjustment_supports_shift_10x_fine_tune() {
    let mut eq_normal = InteractiveEqState::default();
    let mut eq_fine = InteractiveEqState::default();
    let canvas_size = Vec2::new(600.0, 240.0);
    let bounds = PanelEqPlotBounds::from_canvas_size(canvas_size);
    let band3 = eq_normal.band_by_id(3).copied().expect("band 3");
    let pos = eq_normal.band_handle_position(band3, bounds);

    assert!(eq_normal.apply_action(InteractiveEqAction::PointerWheel {
        pos,
        canvas_size,
        delta_steps: 1.0,
        shift_fine: false,
    }));
    for _ in 0..10 {
        assert!(eq_fine.apply_action(InteractiveEqAction::PointerWheel {
            pos,
            canvas_size,
            delta_steps: 1.0,
            shift_fine: true,
        }));
    }

    let q_normal = eq_normal.band_by_id(3).expect("normal band 3").q;
    let q_fine = eq_fine.band_by_id(3).expect("fine band 3").q;
    assert!((q_normal - q_fine).abs() < 1e-6);

    assert!(eq_normal.apply_action(InteractiveEqAction::AdjustBandQ {
        band_id: 3,
        wheel_steps: 32.0,
        shift_fine: false,
    }));
    assert!((eq_normal.band_by_id(3).expect("max q").q - EQ_MAX_Q).abs() < 1e-6);

    assert!(eq_normal.apply_action(InteractiveEqAction::AdjustBandQ {
        band_id: 3,
        wheel_steps: -32.0,
        shift_fine: false,
    }));
    assert!((eq_normal.band_by_id(3).expect("min q").q - EQ_MIN_Q).abs() < 1e-6);
}

#[test]
fn double_click_resets_band_gain_and_q() {
    let mut eq = InteractiveEqState::default();
    let canvas_size = Vec2::new(600.0, 240.0);
    let bounds = PanelEqPlotBounds::from_canvas_size(canvas_size);

    assert!(eq.apply_action(InteractiveEqAction::SetBandFreqGain {
        band_id: 3,
        frequency_hz: 1_000.0,
        gain_db: 12.0,
    }));
    assert!(eq.apply_action(InteractiveEqAction::AdjustBandQ {
        band_id: 3,
        wheel_steps: 4.0,
        shift_fine: false,
    }));
    let modified = eq.band_by_id(3).copied().expect("band 3");
    assert!(modified.gain_db > 10.0);
    assert!(modified.q > 1.5);

    let handle_pos = eq.band_handle_position(modified, bounds);
    assert!(eq.apply_action(InteractiveEqAction::PointerDoubleClick {
        pos: handle_pos,
        canvas_size,
    }));

    let reset = eq.band_by_id(3).copied().expect("reset band 3");
    assert!(reset.gain_db.abs() < 1e-6);
    assert!((reset.q - eq.default_q_for_band(3)).abs() < 1e-6);
}

#[test]
fn band_solo_and_bypass_govern_audition_and_composite_response() {
    let mut eq = InteractiveEqState::default();
    assert!(eq.apply_action(InteractiveEqAction::SetBandFreqGain {
        band_id: 3,
        frequency_hz: 1_000.0,
        gain_db: 9.0,
    }));
    assert!(eq.apply_action(InteractiveEqAction::SetBandFreqGain {
        band_id: 4,
        frequency_hz: 4_000.0,
        gain_db: -6.0,
    }));

    assert!(eq.is_band_audible(3));
    assert!(eq.is_band_audible(4));

    assert!(eq.apply_action(InteractiveEqAction::ToggleBandSolo(3)));
    assert_eq!(eq.solo_band_id, Some(3));
    assert!(eq.is_band_audible(3));
    assert!(!eq.is_band_audible(4));
    let audition = eq.effective_audition_bands();
    assert_eq!(audition.len(), 1);
    assert_eq!(audition[0].id, 3);

    assert!(eq.apply_action(InteractiveEqAction::ToggleBandBypass(3)));
    assert!(!eq.band_by_id(3).expect("band 3").enabled);
    assert_eq!(eq.solo_band_id, None);
    let response_1k = evaluate_panel_composite_response_db(&eq.bands, 1_000.0, 48_000.0);
    assert!(response_1k.abs() < 1.0);

    assert!(eq.apply_action(InteractiveEqAction::ToggleBandSolo(3)));
    assert!(eq.band_by_id(3).expect("band 3 re-enabled on solo").enabled);
    assert_eq!(eq.solo_band_id, Some(3));
    assert!(eq.apply_action(InteractiveEqAction::ToggleBandSolo(3)));
    assert_eq!(eq.solo_band_id, None);
}

#[test]
fn spectrum_mode_switch_and_fft_snapshot_64_band_ingestion() {
    let mut panel = EqDynamicsPanelState::new(ThemeKind::Dark);
    assert_eq!(panel.eq.spectrum.mode, SpectrumOverlayMode::DualCompare);

    assert!(panel.apply_action(EqDynamicsPanelAction::Eq(
        InteractiveEqAction::SetBandFreqGain {
            band_id: 3,
            frequency_hz: 1_000.0,
            gain_db: 10.0,
        }
    )));

    let pre = sample_fft_snapshot(1, 43, -18.0, 7, 5.5);
    panel.ingest_telemetry_snapshot(&pre, None, Some(-14.0));
    assert!(panel.eq.spectrum.pre_eq.has_signal);
    assert!(panel.eq.spectrum.post_eq.has_signal);
    assert_eq!(
        panel.eq.spectrum.pre_eq.smoothed_db.len(),
        PANEL_SPECTRUM_BAND_COUNT
    );

    let max_pre = panel
        .eq
        .spectrum
        .pre_eq
        .smoothed_db
        .iter()
        .copied()
        .fold(PANEL_SPECTRUM_FLOOR_DB, f32::max);
    let max_post = panel
        .eq
        .spectrum
        .post_eq
        .smoothed_db
        .iter()
        .copied()
        .fold(PANEL_SPECTRUM_FLOOR_DB, f32::max);
    assert!(max_pre > -40.0);
    assert!(max_post > max_pre + 2.0);

    assert!(panel.apply_action(EqDynamicsPanelAction::Eq(
        InteractiveEqAction::SetSpectrumMode(SpectrumOverlayMode::PreEq)
    )));
    assert_eq!(panel.eq.spectrum.mode, SpectrumOverlayMode::PreEq);
    assert!(panel.apply_action(EqDynamicsPanelAction::Eq(
        InteractiveEqAction::CycleSpectrumMode
    )));
    assert_eq!(panel.eq.spectrum.mode, SpectrumOverlayMode::PostEq);
    assert!(panel.apply_action(EqDynamicsPanelAction::Eq(
        InteractiveEqAction::CycleSpectrumMode
    )));
    assert_eq!(panel.eq.spectrum.mode, SpectrumOverlayMode::DualCompare);
    assert!(panel.apply_action(EqDynamicsPanelAction::Eq(
        InteractiveEqAction::CycleSpectrumMode
    )));
    assert_eq!(panel.eq.spectrum.mode, SpectrumOverlayMode::Off);
    assert!(panel.apply_action(EqDynamicsPanelAction::Eq(
        InteractiveEqAction::ResetPeakHold
    )));
}

#[test]
fn track_gain_reduction_snapshot_drives_operating_point_and_gr_history() {
    let mut panel = EqDynamicsPanelState::new(ThemeKind::Dark);
    assert!(panel.apply_action(EqDynamicsPanelAction::Dynamics(
        DynamicsPanelAction::SetTargetTrackId(Some(42))
    )));
    assert!(panel.apply_action(EqDynamicsPanelAction::Dynamics(
        DynamicsPanelAction::Compressor(CompressorCurveAction::SetThresholdDb(-20.0))
    )));
    assert!(panel.apply_action(EqDynamicsPanelAction::Dynamics(
        DynamicsPanelAction::Compressor(CompressorCurveAction::SetRatio(6.0))
    )));

    let gr_snap = TrackGainReductionSnapshot {
        track_id: 42,
        gain_reduction_db: 6.0,
        peak_hold_db: 8.5,
        active: true,
    };
    panel.ingest_track_gain_reduction(gr_snap, None);
    assert!(panel.dynamics.operating_point.active);
    assert!((panel.dynamics.operating_point.gain_reduction_db - 6.0).abs() < 1e-4);
    assert!((panel.dynamics.operating_point.peak_hold_db - 8.5).abs() < 1e-4);
    assert!(panel.dynamics.operating_point.input_db > -20.0);
    assert!(panel.dynamics.operating_point.output_db < panel.dynamics.operating_point.input_db);
    assert_eq!(panel.dynamics.gr_history.len(), 1);
    assert!((panel.dynamics.gr_history.instant_gr_db() - 6.0).abs() < 1e-4);

    assert!(panel.apply_action(EqDynamicsPanelAction::Dynamics(
        DynamicsPanelAction::GrHistory(GrHistoryAction::ResetPeakHold)
    )));
    assert!((panel.dynamics.operating_point.peak_hold_db - 6.0).abs() < 1e-4);
}

#[test]
fn canvas_commands_and_keyboard_nudges_work_in_both_themes() {
    let mut panel = EqDynamicsPanelState::new(ThemeKind::Dark);
    let pre = sample_fft_snapshot(2, 43, -15.0, 1, 4.0);
    panel.ingest_telemetry_snapshot(&pre, None, Some(-12.0));

    assert!(panel.apply_action(EqDynamicsPanelAction::Eq(
        InteractiveEqAction::KeyboardNudge {
            nudge: PanelEqKeyboardNudge::GainUp,
            shift_fine: false,
        }
    )));
    assert!(
        panel.apply_action(EqDynamicsPanelAction::Eq(
            InteractiveEqAction::SetBandKind {
                band_id: 3,
                kind: EqBandKind::Peak,
            }
        )) || panel.eq.band_by_id(3).expect("band 3").kind == EqBandKind::Peak
    );

    let y_roundtrip = panel_y_to_gain_db(panel_gain_db_to_y(18.0, 14.0, 200.0), 14.0, 200.0);
    assert!((y_roundtrip - 18.0).abs() < 1e-4);

    let metrics = EqDynamicsViewportMetrics::from_viewport(1_280.0, 800.0, 1.5);
    let dark_cmds = build_interactive_eq_canvas_commands(
        &panel.eq,
        InteractiveEqViewProps {
            theme: ThemeKind::Dark,
            canvas_size: metrics.eq_canvas_size,
            scale_factor: metrics.scale_factor,
        },
    );
    let light_cmds = build_interactive_eq_canvas_commands(
        &panel.eq,
        InteractiveEqViewProps {
            theme: ThemeKind::Light,
            canvas_size: metrics.eq_canvas_size,
            scale_factor: metrics.scale_factor,
        },
    );
    assert!(dark_cmds.len() > 60);
    assert_eq!(dark_cmds.len(), light_cmds.len());
}

#[test]
fn ui_copy_catalog_is_natural_chinese_without_jargon() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "Vulkan",
        "FFI",
        "MCP",
        "ViewBuilder",
        "OffscreenTestHarness",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "UI copy entry must contain natural Chinese: {entry}"
        );
        for bad in forbidden {
            assert!(!entry.contains(bad), "forbidden jargon {bad} in {entry}");
        }
    }
}
