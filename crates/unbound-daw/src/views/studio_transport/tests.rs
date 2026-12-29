use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::studio_transport::copy::UI_COPY_CATALOG;
use crate::views::studio_transport::metronome::{
    CountInBars, MetronomeState, build_metronome_led_commands, compute_beat_led_snapshot,
};
use crate::views::studio_transport::state::{
    StudioTransportAction, StudioTransportEvent, StudioTransportState, StudioViewportMetrics,
    apply_studio_transport_action,
};
use crate::views::studio_transport::status_bar::{
    StatusLoadLevel, build_status_load_bar_commands, build_studio_workspace_preview,
    classify_status_load,
};
use crate::views::studio_transport::tap_tempo::{
    TAP_MAX_BPM_MILLI, TAP_MIN_BPM_MILLI, TapTempoEngine,
};
use crate::views::studio_transport::timecode::{
    PrimaryTimebase, TimeSignatureSpec, compute_dual_timebase_readout, compute_musical_position,
    compute_physical_timecode, format_musical_position, format_physical_timecode,
};
use crate::views::studio_transport::transport_bar::{LcdRenderSpec, build_lcd_draw_commands};

struct StudioTransportHarnessApp {
    state: StudioTransportState,
    metrics: StudioViewportMetrics,
}

impl StudioTransportHarnessApp {
    fn new(theme: ThemeKind, width: f32, height: f32, scale: f32) -> Self {
        Self {
            state: StudioTransportState::new(theme),
            metrics: StudioViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for StudioTransportHarnessApp {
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
fn dual_timebase_exact_math_across_time_signatures_and_non_integer_bpm() {
    let pos_4_4 = compute_musical_position(4 * 960 + 960 + 240, TimeSignatureSpec::four_four());
    assert_eq!(pos_4_4.bar, 2);
    assert_eq!(pos_4_4.beat, 2);
    assert_eq!(pos_4_4.sub_tick, 240);
    assert_eq!(format_musical_position(pos_4_4), "002:2:240");

    let pos_3_4 = compute_musical_position(3 * 960 + 2 * 960 + 120, TimeSignatureSpec::new(3, 4));
    assert_eq!(pos_3_4.bar, 2);
    assert_eq!(pos_3_4.beat, 3);
    assert_eq!(pos_3_4.sub_tick, 120);

    let pos_6_8 = compute_musical_position(6 * 480 + 4 * 480 + 60, TimeSignatureSpec::new(6, 8));
    assert_eq!(pos_6_8.bar, 2);
    assert_eq!(pos_6_8.beat, 5);
    assert_eq!(pos_6_8.sub_tick, 60);

    let pos_5_4 = compute_musical_position(10 * 960, TimeSignatureSpec::new(5, 4));
    assert_eq!(pos_5_4.bar, 3);
    assert_eq!(pos_5_4.beat, 1);
    assert_eq!(pos_5_4.sub_tick, 0);

    let pos_7_8 = compute_musical_position(7 * 480 + 480, TimeSignatureSpec::new(7, 8));
    assert_eq!(pos_7_8.bar, 2);
    assert_eq!(pos_7_8.beat, 2);

    let tc_120 = compute_physical_timecode(4 * 960, 120_000, 48_000);
    assert_eq!(tc_120.total_millis, 2_000);
    assert_eq!(tc_120.sample_frame, 96_000);
    assert_eq!(format_physical_timecode(tc_120), "00:02.000");

    let tc_fractional = compute_physical_timecode(1_000 * 4 * 960, 128_750, 48_000);
    assert_eq!(tc_fractional.total_millis, 1_864_078);
    assert_eq!(tc_fractional.minutes, 31);
    assert_eq!(tc_fractional.seconds, 4);
    assert_eq!(tc_fractional.millis, 78);

    let readout = compute_dual_timebase_readout(
        4 * 960,
        120_000,
        TimeSignatureSpec::four_four(),
        48_000,
        Some((0, 4 * 4 * 960)),
    );
    assert_eq!(readout.musical_display, "002:1:000");
    assert_eq!(readout.physical_display, "00:02.000");
    assert!(readout.loop_range_display.is_some());
}

#[test]
fn tap_tempo_smoothing_outlier_rejection_timeout_and_clamping() {
    let mut engine = TapTempoEngine::new();
    let u1 = engine.record_tap(1_000);
    assert_eq!(u1.tap_count, 1);
    assert!(u1.candidate_bpm_milli.is_none());

    let u2 = engine.record_tap(1_500);
    assert_eq!(u2.candidate_bpm_milli, Some(120_000));
    assert!(u2.committed_bpm_milli.is_none());

    let _u3 = engine.record_tap(2_000);
    let u4 = engine.record_tap(2_500);
    assert_eq!(u4.committed_bpm_milli, Some(120_000));

    let u5 = engine.record_tap(3_450);
    assert_eq!(u5.candidate_bpm_milli, Some(120_000));

    let timeout_tap = engine.record_tap(7_000);
    assert!(timeout_tap.reset_due_to_timeout);
    assert_eq!(timeout_tap.tap_count, 1);
    assert!(timeout_tap.candidate_bpm_milli.is_none());

    let fast = engine.record_tap(7_050);
    assert_eq!(fast.candidate_bpm_milli, Some(TAP_MAX_BPM_MILLI));

    engine.reset();
    let _ = engine.record_tap(1_000);
    let slow = engine.record_tap(3_400);
    assert!(slow.candidate_bpm_milli.unwrap_or(0) >= TAP_MIN_BPM_MILLI);

    engine.decay_pulse(180);
    assert!(engine.pulse_strength() < 1.0 && engine.pulse_strength() > 0.0);
    engine.decay_pulse(500);
    assert_eq!(engine.pulse_strength(), 0.0);
}

#[test]
fn metronome_count_in_cycle_volume_clamp_and_led_draw_commands() {
    let mut metro = MetronomeState::default();
    assert!(!metro.enabled);
    assert_eq!(metro.count_in, CountInBars::Off);

    metro.toggle();
    assert!(metro.enabled);

    metro.cycle_count_in();
    assert_eq!(metro.count_in, CountInBars::OneBar);
    metro.cycle_count_in();
    assert_eq!(metro.count_in, CountInBars::TwoBars);
    metro.cycle_count_in();
    assert_eq!(metro.count_in, CountInBars::Off);

    metro.set_volume(1.8);
    assert_eq!(metro.volume, 1.0);
    metro.set_volume(-0.4);
    assert_eq!(metro.volume, 0.0);

    let pos_downbeat = compute_musical_position(0, TimeSignatureSpec::four_four());
    let snap_downbeat =
        compute_beat_led_snapshot(&metro, true, pos_downbeat, TimeSignatureSpec::four_four());
    assert_eq!(snap_downbeat.active_beat, Some(0));
    assert!(snap_downbeat.is_downbeat);
    assert!(!snap_downbeat.is_count_in);

    let cmds = build_metronome_led_commands(snap_downbeat, true, 82.0, 24.0);
    assert_eq!(cmds.len(), 5);

    metro.set_count_in(CountInBars::OneBar);
    metro.begin_count_in(4);
    assert_eq!(metro.count_in_remaining_beats, 4);
    let snap_count_in =
        compute_beat_led_snapshot(&metro, true, pos_downbeat, TimeSignatureSpec::four_four());
    assert!(snap_count_in.is_count_in);
    assert!(metro.advance_count_in_beat());
    assert_eq!(metro.count_in_remaining_beats, 3);
}

#[test]
fn status_bar_load_thresholds_and_interactive_quick_actions() {
    assert_eq!(classify_status_load(22.0, 0), StatusLoadLevel::Normal);
    assert_eq!(classify_status_load(70.0, 0), StatusLoadLevel::Warning);
    assert_eq!(classify_status_load(88.0, 0), StatusLoadLevel::Critical);
    assert_eq!(classify_status_load(15.0, 1), StatusLoadLevel::Critical);

    let bar_cmds = build_status_load_bar_commands(72.0, StatusLoadLevel::Warning, true, 104.0, 14.0);
    assert_eq!(bar_cmds.len(), 3);

    let mut state = StudioTransportState::new(ThemeKind::Dark);
    assert!(state.apply_action(StudioTransportAction::OpenCommandPalette));
    assert!(state.apply_action(StudioTransportAction::OpenPerfDetail));
    assert_eq!(state.command_palette_open_count, 1);
    assert_eq!(state.perf_detail_open_count, 1);
    assert_eq!(
        state.drain_events(),
        vec![
            StudioTransportEvent::CommandPaletteRequested,
            StudioTransportEvent::PerfDetailRequested,
        ]
    );
}

#[test]
fn ui_copy_catalog_is_pure_natural_chinese_without_internal_jargon() {
    let forbidden = [
        concat!("Vul", "kan"),
        concat!("unbound-", "ui"),
        concat!("unbound-", "webview"),
        concat!("View", "Builder"),
        concat!("Engine", "Snapshot"),
        concat!("Offscreen", "TestHarness"),
        concat!("Patch", "Graph"),
        concat!("Sample", "Frame"),
        concat!("Bpm", "Milli"),
        concat!("P", "PQ"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        "XRUN",
        "LUFS",
        "dBTP",
        "CPU",
        "HUD",
        "p99",
        "kHz",
        "Tick",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "文案必须包含中文字符：{entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "文案中不得出现内部开发词汇 {token}：{entry}"
            );
        }
    }
}

#[test]
fn studio_transport_and_status_bar_build_dark_and_light_at_wide_and_narrow_hidpi() {
    let viewports = [(1280.0_f32, 800.0_f32, 1.5_f32), (1024.0, 720.0, 1.5)];
    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for (width, height, scale) in viewports {
            let app = StudioTransportHarnessApp::new(theme, width, height, scale);
            let mut runtime = AppRuntime::new(app, Vec2::new(width, height));
            let metrics = StudioViewportMetrics::from_viewport(width, height, scale);
            let mut state = StudioTransportState::new(theme);

            let readout = compute_dual_timebase_readout(
                2 * 960,
                state.transport.bpm_milli,
                state.transport.time_sig,
                state.transport.sample_rate_hz,
                state.transport.loop_range_ticks,
            );
            let lcd_cmds = build_lcd_draw_commands(
                &readout,
                LcdRenderSpec {
                    primary_timebase: state.primary_timebase,
                    bpm_milli: state.transport.bpm_milli,
                    time_sig: state.transport.time_sig,
                    is_playing: true,
                    is_recording: false,
                    dark: theme == ThemeKind::Dark,
                    size: metrics.lcd_size,
                },
            );
            assert!(lcd_cmds.len() >= 8);

            let rev_before = state.revision;
            assert!(apply_studio_transport_action(
                &mut state,
                &mut runtime,
                StudioTransportAction::TogglePrimaryTimebase,
            ));
            assert_eq!(state.primary_timebase, PrimaryTimebase::Physical);
            assert!(state.revision > rev_before);
        }
    }
}
