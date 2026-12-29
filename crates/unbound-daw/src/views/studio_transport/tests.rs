use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc,
    ThemeKind, ui_key,
};
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::Vec2;
use unbound_ui::theme::Token;

use crate::bridge::{EngineStatus, LOOP_LENGTH_TICKS, TransportState};
use crate::views::studio_transport::copy::{
    UI_COPY_CATALOG, format_audio_mode_capsule, format_bpm_readout, format_load_xrun_capsule,
    format_sample_rate_buffer_capsule, format_tap_candidate_badge, format_voices_history_capsule,
};
use crate::views::studio_transport::metronome::{
    CountInBars, MetronomeBeatKind, MetronomeState, build_metronome_led_commands,
};
use crate::views::studio_transport::state::{
    KEY_STUDIO_COUNT_IN_BTN, KEY_STUDIO_LCD_CANVAS, KEY_STUDIO_LCD_TOGGLE_BTN,
    KEY_STUDIO_METRONOME_LED_CANVAS, KEY_STUDIO_METRONOME_TOGGLE_BTN,
    KEY_STUDIO_METRONOME_VOL_UP_BTN, KEY_STUDIO_PLAY_BTN, KEY_STUDIO_STATUS_BAR,
    KEY_STUDIO_STATUS_CMD_PALETTE_BTN, KEY_STUDIO_STATUS_LOAD_CANVAS, KEY_STUDIO_STATUS_PERF_BTN,
    KEY_STUDIO_TAP_APPLY_BTN, KEY_STUDIO_TAP_TEMPO_BTN, KEY_STUDIO_TRANSPORT_BAR, LoadAlertTier,
    StudioStatusBarProps, StudioTransportAction, StudioTransportProps, StudioTransportState,
};
use crate::views::studio_transport::status_bar::{
    StudioStatusBarLayoutSpec, build_load_capsule_commands, build_studio_status_bar,
    classify_load_alert, load_tier_label,
};
use crate::views::studio_transport::tap_tempo::{
    TAP_TEMPO_MAX_BPM_MILLI, TAP_TEMPO_MIN_BPM_MILLI, TAP_TEMPO_TIMEOUT_MS, TapTempoEngine,
};
use crate::views::studio_transport::timecode::{
    DualTimecodeReadout, MusicalTimecode, PhysicalTimecode, TimebaseDisplayPriority,
    build_dual_timecode_lcd_commands,
};
use crate::views::studio_transport::transport_bar::{
    StudioTransportLayoutSpec, build_studio_transport_bar,
};

struct StudioTransportHarnessApp {
    state: StudioTransportState,
    bpm_milli: u32,
    transport: TransportState,
    loop_enabled: bool,
    is_recording: bool,
    playhead_tick: u64,
    cpu_load_percent: f32,
    xrun_count: u64,
    theme: ThemeKind,
    viewport_width: f32,
    forwarded_actions: Vec<StudioTransportAction>,
}

impl StudioTransportHarnessApp {
    fn new(viewport_width: f32, theme: ThemeKind) -> Self {
        Self {
            state: StudioTransportState::new(),
            bpm_milli: 120_000,
            transport: TransportState::Playing,
            loop_enabled: true,
            is_recording: false,
            playhead_tick: 4 * PPQ + PPQ / 2,
            cpu_load_percent: 28.0,
            xrun_count: 0,
            theme,
            viewport_width,
            forwarded_actions: Vec::new(),
        }
    }
}

impl Application for StudioTransportHarnessApp {
    type State = ();

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {}

    fn view(&mut self, _state: &Self::State, view: &mut ViewBuilder<'_>) {
        let root_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .height(Dim::percent(100.0))
            .fill(Token::SURFACE.raw())
            .gap(8.0);
        let t_props = StudioTransportProps {
            transport: self.transport,
            loop_enabled: self.loop_enabled,
            is_recording: self.is_recording,
            playhead_tick: self.playhead_tick,
            loop_start_tick: 0,
            loop_end_tick: LOOP_LENGTH_TICKS,
            bpm_milli: self.bpm_milli,
            sample_rate_hz: 48_000,
            time_sig_numerator: 4,
            time_sig_denominator: 4,
            theme: self.theme,
            viewport_width: self.viewport_width,
            project_title: "测试工程",
        };
        let s_props = StudioStatusBarProps {
            engine_status: EngineStatus::Ready,
            audio_device_name: "默认音频输出",
            sample_rate_hz: 48_000,
            buffer_frames: 256,
            cpu_load_percent: self.cpu_load_percent,
            xrun_count: self.xrun_count,
            active_voices: 12,
            undo_depth: 5,
            redo_depth: 2,
            status_notice: Some("运行稳定"),
            theme: self.theme,
            viewport_width: self.viewport_width,
        };
        view.container(ui_key!("studio_harness_root"), root_desc, |root| {
            build_studio_transport_bar(&self.state, &t_props, root);
            build_studio_status_bar(&s_props, root);
        });
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<StudioTransportAction>(ctx) {
            if let Some(forwarded) = self.state.apply_action(action) {
                if let StudioTransportAction::SetBpmMilli(bpm) = forwarded {
                    self.bpm_milli = bpm;
                }
                self.forwarded_actions.push(forwarded);
            }
            return EventOutcome::new(DirtyFlags::LAYOUT | DirtyFlags::PAINT);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }
}

#[test]
fn dual_timebase_conversions_are_exact_across_meters_and_fractional_bpm() {
    let pos_4_4 = MusicalTimecode::from_tick(4 * PPQ + 2 * PPQ + 480, 4, 4);
    assert_eq!(pos_4_4.bar, 2);
    assert_eq!(pos_4_4.beat, 3);
    assert_eq!(pos_4_4.tick, 480);
    assert_eq!(pos_4_4.format_lcd(), "002:3:480");
    assert_eq!(pos_4_4.format_time_signature(), "4/4");

    let pos_3_4 = MusicalTimecode::from_tick(3 * PPQ * 3 + PPQ, 3, 4);
    assert_eq!(pos_3_4.bar, 4);
    assert_eq!(pos_3_4.beat, 2);
    assert_eq!(pos_3_4.tick, 0);
    assert_eq!(pos_3_4.format_lcd(), "004:2:000");

    let eighth_tick = PPQ / 2;
    let pos_6_8 = MusicalTimecode::from_tick(6 * eighth_tick * 2 + 4 * eighth_tick + 120, 6, 8);
    assert_eq!(pos_6_8.bar, 3);
    assert_eq!(pos_6_8.beat, 5);
    assert_eq!(pos_6_8.tick, 120);
    assert_eq!(pos_6_8.format_lcd(), "003:5:120");
    assert_eq!(pos_6_8.format_time_signature(), "6/8");

    let phys_120 = PhysicalTimecode::from_tick_exact(120 * PPQ, 120_000, 48_000);
    assert_eq!(phys_120.total_millis, 60_000);
    assert_eq!(phys_120.sample_frame, 2_880_000);
    assert_eq!(phys_120.format_lcd(), "01:00.000");

    let phys_frac = PhysicalTimecode::from_tick_exact(1_275 * PPQ, 127_500, 48_000);
    assert_eq!(phys_frac.total_millis, 600_000);
    assert_eq!(phys_frac.sample_frame, 28_800_000);
    assert_eq!(phys_frac.format_lcd(), "10:00.000");

    let long_bar_tick = 1_000 * 4 * PPQ;
    let phys_long = PhysicalTimecode::from_tick_exact(long_bar_tick, 120_000, 48_000);
    assert_eq!(phys_long.total_millis, 2_000_000);
    assert_eq!(phys_long.sample_frame, 96_000_000);

    let from_frame = PhysicalTimecode::from_sample_frame(48_000 * 65 + 24_000, 48_000);
    assert_eq!(from_frame.format_lcd(), "01:05.500");
}

#[test]
fn dual_timecode_priority_toggle_and_lcd_draw_commands() {
    let readout = DualTimecodeReadout::compute(
        2 * PPQ,
        120_000,
        48_000,
        4,
        4,
        0,
        LOOP_LENGTH_TICKS,
        true,
        TimebaseDisplayPriority::MusicalPrimary,
    );
    assert_eq!(readout.primary_text(), "001:3:000");
    assert_eq!(readout.secondary_text(), "00:01.000");
    assert_eq!(readout.loop_range_text(), "001–005");

    let flipped = DualTimecodeReadout::compute(
        2 * PPQ,
        120_000,
        48_000,
        4,
        4,
        0,
        LOOP_LENGTH_TICKS,
        false,
        TimebaseDisplayPriority::MusicalPrimary.toggled(),
    );
    assert_eq!(flipped.primary_text(), "00:01.000");
    assert_eq!(flipped.secondary_text(), "001:3:000");

    let dark_cmds =
        build_dual_timecode_lcd_commands(&readout, 120_000, true, false, true, 264.0, 42.0);
    let light_cmds =
        build_dual_timecode_lcd_commands(&flipped, 120_000, false, true, false, 196.0, 40.0);
    assert!(dark_cmds.len() >= 9);
    assert!(light_cmds.len() >= 9);
}

#[test]
fn tap_tempo_steady_state_timeout_outlier_rejection_and_clamping() {
    let mut engine = TapTempoEngine::new();
    assert_eq!(engine.register_tap(1_000), None);
    assert_eq!(engine.tap_count(), 1);
    assert_eq!(engine.register_tap(1_500), Some(120_000));
    assert_eq!(engine.register_tap(2_000), Some(120_000));
    assert_eq!(engine.register_tap(2_500), Some(120_000));
    assert_eq!(engine.candidate_bpm_milli(), Some(120_000));
    assert!(engine.pulse_strength() > 0.9);

    let mut jitter = TapTempoEngine::new();
    jitter.register_tap(0);
    jitter.register_tap(500);
    jitter.register_tap(1_000);
    jitter.register_tap(1_080);
    jitter.register_tap(1_580);
    jitter.register_tap(2_080);
    let estimated = jitter.candidate_bpm_milli().expect("candidate bpm");
    assert!(
        (118_000..=122_000).contains(&estimated),
        "outlier should be suppressed, got {estimated}"
    );

    let mut timeout_engine = TapTempoEngine::new();
    timeout_engine.register_tap(1_000);
    timeout_engine.register_tap(1_500);
    assert_eq!(timeout_engine.candidate_bpm_milli(), Some(120_000));
    let after_timeout = timeout_engine.register_tap(1_500 + TAP_TEMPO_TIMEOUT_MS + 100);
    assert_eq!(after_timeout, None);
    assert_eq!(timeout_engine.tap_count(), 1);
    let next_est = timeout_engine.register_tap(1_500 + TAP_TEMPO_TIMEOUT_MS + 700);
    assert_eq!(next_est, Some(100_000));

    let mut clamp_engine = TapTempoEngine::new();
    clamp_engine.register_tap(100);
    assert_eq!(
        clamp_engine.register_tap(150),
        Some(TAP_TEMPO_MAX_BPM_MILLI)
    );

    let mut slow_engine = TapTempoEngine::new();
    slow_engine.register_tap(0);
    let slow_bpm = slow_engine.register_tap(2_500).expect("slow bpm");
    assert_eq!(slow_bpm, 24_000);
    assert!(slow_bpm >= TAP_TEMPO_MIN_BPM_MILLI);

    timeout_engine.tick_decay(10_000, 1.0);
    assert_eq!(timeout_engine.pulse_strength(), 0.0);
    assert_eq!(timeout_engine.tap_count(), 0);
}

#[test]
fn metronome_and_count_in_state_machine_and_led_commands() {
    let mut metro = MetronomeState::default();
    assert!(!metro.enabled);
    assert_eq!(metro.count_in, CountInBars::Off);
    assert_eq!(metro.volume_percent, 75);

    metro.toggle_enabled();
    assert!(metro.enabled);
    assert_eq!(metro.cycle_count_in(), CountInBars::OneBar);
    assert_eq!(metro.count_in.bars(), 1);
    assert_eq!(metro.cycle_count_in(), CountInBars::TwoBars);
    assert_eq!(metro.count_in.bars(), 2);
    assert_eq!(metro.cycle_count_in(), CountInBars::Off);
    assert_eq!(metro.count_in.bars(), 0);

    metro.set_count_in(CountInBars::OneBar);
    metro.start_count_in(4);
    assert_eq!(metro.count_in_remaining_beats, 4);
    assert_eq!(metro.active_beat, MetronomeBeatKind::Downbeat);
    assert!(metro.advance_count_in_beat(4));
    assert_eq!(metro.active_beat, MetronomeBeatKind::Subbeat);
    assert!(metro.advance_count_in_beat(4));
    assert!(metro.advance_count_in_beat(4));
    assert!(!metro.advance_count_in_beat(4));
    assert_eq!(metro.active_beat, MetronomeBeatKind::Silent);

    metro.step_volume(50);
    assert_eq!(metro.volume_percent, 100);
    assert!((metro.volume_gain() - 1.0).abs() < 1e-6);
    metro.step_volume(-120);
    assert_eq!(metro.volume_percent, 0);
    metro.set_volume_percent(60);
    assert_eq!(metro.volume_percent, 60);

    let downbeat = MusicalTimecode::from_tick(0, 4, 4);
    metro.sync_from_musical_position(&downbeat, true);
    assert_eq!(metro.active_beat, MetronomeBeatKind::Downbeat);
    let led_cmds = build_metronome_led_commands(&metro, 4, true, 56.0, 20.0);
    assert_eq!(led_cmds.len(), 5);

    let beat2 = MusicalTimecode::from_tick(PPQ, 4, 4);
    metro.sync_from_musical_position(&beat2, true);
    assert_eq!(metro.active_beat, MetronomeBeatKind::Subbeat);
    assert_eq!(metro.current_beat_index, 2);
}

#[test]
fn status_bar_alert_tiers_and_narrow_responsive_layout() {
    assert_eq!(classify_load_alert(22.0, 0), LoadAlertTier::Normal);
    assert_eq!(classify_load_alert(60.0, 0), LoadAlertTier::Warning);
    assert_eq!(classify_load_alert(84.9, 0), LoadAlertTier::Warning);
    assert_eq!(classify_load_alert(85.0, 0), LoadAlertTier::Critical);
    assert_eq!(classify_load_alert(15.0, 1), LoadAlertTier::Critical);

    let wide_t = StudioTransportLayoutSpec::for_viewport(1280.0);
    let narrow_t = StudioTransportLayoutSpec::for_viewport(1024.0);
    assert!(!wide_t.narrow);
    assert!(narrow_t.narrow);
    assert!(narrow_t.lcd_width_px < wide_t.lcd_width_px);

    let wide_s = StudioStatusBarLayoutSpec::for_viewport(1280.0);
    let narrow_s = StudioStatusBarLayoutSpec::for_viewport(1024.0);
    assert!(!wide_s.narrow);
    assert!(narrow_s.narrow);
    assert!(wide_s.show_notice_text);
    assert!(!narrow_s.show_notice_text);

    let normal_cmds =
        build_load_capsule_commands(25.0, 0, LoadAlertTier::Normal, false, true, 164.0, 22.0);
    let crit_cmds =
        build_load_capsule_commands(91.0, 2, LoadAlertTier::Critical, true, false, 132.0, 22.0);
    assert!(normal_cmds.len() >= 4);
    assert!(crit_cmds.len() >= 4);

    assert_eq!(
        format_sample_rate_buffer_capsule(48_000, 256, false),
        "48 kHz · 256 帧"
    );
    assert_eq!(
        format_sample_rate_buffer_capsule(44_100, 128, true),
        "44.1 kHz·128帧"
    );
    assert_eq!(
        format_load_xrun_capsule(24.0, 0, load_tier_label(LoadAlertTier::Normal), false),
        "负载 24% · 平稳"
    );
    assert_eq!(
        format_load_xrun_capsule(88.0, 3, load_tier_label(LoadAlertTier::Critical), true),
        "负载88%·欠载3"
    );
    assert_eq!(
        format_voices_history_capsule(12, 4, 1, false),
        "12 声部 · 撤销 4 / 重做 1"
    );
    assert_eq!(
        format_voices_history_capsule(12, 4, 1, true),
        "12声·撤4/重1"
    );
}

#[test]
fn ui_copy_catalog_contains_pure_chinese_without_internal_jargon() {
    let mut samples: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_string()).collect();
    samples.push(format_bpm_readout(124_500));
    samples.push(format_tap_candidate_badge(128_000, 4, false));
    samples.push(format_tap_candidate_badge(128_000, 4, true));
    samples.push(format_audio_mode_capsule(true, "默认输出", false));
    samples.push(format_audio_mode_capsule(false, "", true));
    samples.push(format_sample_rate_buffer_capsule(48_000, 256, false));
    samples.push(format_load_xrun_capsule(
        72.0,
        0,
        load_tier_label(LoadAlertTier::Warning),
        false,
    ));
    samples.push(format_voices_history_capsule(8, 3, 1, false));

    let forbidden = [
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("unbound-", "ui"),
        concat!("P", "PQ"),
        concat!("Bpm", "Milli"),
        concat!("XR", "UN"),
        concat!("C", "PU"),
        concat!("L", "CD"),
        concat!("T", "ap"),
        concat!("Stud", "io"),
        concat!("View", "Builder"),
    ];

    for text in &samples {
        assert!(!text.trim().is_empty());
        for token in forbidden {
            assert!(
                !text.contains(token),
                "unexpected internal term `{token}` in `{text}`"
            );
        }
    }
}

#[test]
fn interactive_runtime_mounts_and_dispatches_in_standard_and_narrow_viewports() {
    for (width, height, theme) in [
        (1280.0_f32, 800.0_f32, ThemeKind::Dark),
        (1280.0_f32, 800.0_f32, ThemeKind::Light),
        (1024.0_f32, 720.0_f32, ThemeKind::Dark),
        (1024.0_f32, 720.0_f32, ThemeKind::Light),
    ] {
        let app = StudioTransportHarnessApp::new(width, theme);
        let mut runtime = AppRuntime::new(app, Vec2::new(width, height));
        runtime.enable_debug_sanitizers(true);
        let frame = runtime.frame(0.0);
        assert!(frame.primitives > 0);

        let transport_rect = runtime
            .widget_rect(KEY_STUDIO_TRANSPORT_BAR)
            .expect("transport bar mounted");
        let lcd_rect = runtime
            .widget_rect(KEY_STUDIO_LCD_CANVAS)
            .expect("lcd canvas mounted");
        let led_rect = runtime
            .widget_rect(KEY_STUDIO_METRONOME_LED_CANVAS)
            .expect("metronome leds mounted");
        let status_rect = runtime
            .widget_rect(KEY_STUDIO_STATUS_BAR)
            .expect("status bar mounted");
        let load_rect = runtime
            .widget_rect(KEY_STUDIO_STATUS_LOAD_CANVAS)
            .expect("load capsule mounted");

        assert!(transport_rect.size.x <= width + 0.5);
        assert!(status_rect.size.x <= width + 0.5);
        assert!(lcd_rect.size.x >= 168.0 && lcd_rect.size.y >= 38.0);
        assert!(led_rect.size.x >= 40.0 && led_rect.size.y >= 16.0);
        assert!(load_rect.size.x >= 112.0 && load_rect.size.y >= 20.0);

        let _ = runtime.dispatch(AppEvent::Click {
            node: KEY_STUDIO_LCD_TOGGLE_BTN,
            pos: Vec2::new(4.0, 4.0),
            count: 1,
        });
        let _ = runtime.dispatch(AppEvent::Click {
            node: KEY_STUDIO_METRONOME_TOGGLE_BTN,
            pos: Vec2::new(4.0, 4.0),
            count: 1,
        });
        let _ = runtime.dispatch(AppEvent::Click {
            node: KEY_STUDIO_COUNT_IN_BTN,
            pos: Vec2::new(4.0, 4.0),
            count: 1,
        });
        let _ = runtime.dispatch(AppEvent::Click {
            node: KEY_STUDIO_METRONOME_VOL_UP_BTN,
            pos: Vec2::new(4.0, 4.0),
            count: 1,
        });
        let _ = runtime.dispatch(AppEvent::Click {
            node: KEY_STUDIO_PLAY_BTN,
            pos: Vec2::new(4.0, 4.0),
            count: 1,
        });
        let _ = runtime.dispatch(AppEvent::Click {
            node: KEY_STUDIO_STATUS_CMD_PALETTE_BTN,
            pos: Vec2::new(4.0, 4.0),
            count: 1,
        });
        let _ = runtime.dispatch(AppEvent::Click {
            node: KEY_STUDIO_STATUS_PERF_BTN,
            pos: Vec2::new(4.0, 4.0),
            count: 1,
        });
        let _ = runtime.frame(0.016);

        {
            let (app_mut, _) = runtime.application_and_state_mut();
            assert_eq!(
                app_mut.state.timebase_priority,
                TimebaseDisplayPriority::PhysicalPrimary
            );
            assert!(app_mut.state.metronome.enabled);
            assert_eq!(app_mut.state.metronome.count_in, CountInBars::OneBar);
            assert_eq!(app_mut.state.metronome.volume_percent, 85);
            assert!(
                app_mut
                    .forwarded_actions
                    .contains(&StudioTransportAction::TogglePlay)
            );
            assert!(
                app_mut
                    .forwarded_actions
                    .contains(&StudioTransportAction::OpenCommandPalette)
            );
            assert!(
                app_mut
                    .forwarded_actions
                    .contains(&StudioTransportAction::OpenPerformanceDetails)
            );

            app_mut.state.advance_clock(1_000);
            app_mut
                .state
                .apply_action(StudioTransportAction::TapTempo { now_ms: 1_000 });
            app_mut
                .state
                .apply_action(StudioTransportAction::TapTempo { now_ms: 1_480 });
            app_mut
                .state
                .apply_action(StudioTransportAction::TapTempo { now_ms: 1_960 });
        }

        runtime.invalidate();
        let _ = runtime.frame(0.032);
        assert!(runtime.widget_rect(KEY_STUDIO_TAP_TEMPO_BTN).is_some());
        assert!(runtime.widget_rect(KEY_STUDIO_TAP_APPLY_BTN).is_some());
        let _ = runtime.dispatch(AppEvent::Click {
            node: KEY_STUDIO_TAP_APPLY_BTN,
            pos: Vec2::new(4.0, 4.0),
            count: 1,
        });
        let _ = runtime.frame(0.048);

        let (app_mut, _) = runtime.application_and_state_mut();
        assert_eq!(app_mut.bpm_milli, 125_000);
    }
}
