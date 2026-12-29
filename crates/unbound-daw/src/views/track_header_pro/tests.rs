use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::id::TrackId;
use unbound_ui::icons::FluentIcon;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::{
    DEFAULT_BPM_MILLI, DEFAULT_SAMPLE_RATE_HZ, EngineSnapshot, EngineStatus, ExportState,
    MeterLevels, SynthParamsSnapshot, TrackSummary, TransportState,
};
use crate::views::meters::{StereoMeterHoldState, TrackMeterReading};
use crate::views::track_header_pro::badges::{TrackBadgeKind, TrackStatusFlags};
use crate::views::track_header_pro::copy::{
    COPY_CONFLICT_FROZEN_RECORD, COPY_CONFLICT_MUTE_SOLO, UI_COPY_CATALOG, format_badge_a11y,
    format_gain_db_compact, format_pan_compact,
};
use crate::views::track_header_pro::height_tier::{
    TRACK_HEIGHT_COMPACT_PX, TRACK_HEIGHT_EXPANDED_PX, TRACK_HEIGHT_STANDARD_PX,
    TrackHeaderViewportMetrics, TrackHeightTier, TrackHeightZoomState,
};
use crate::views::track_header_pro::mini_meter::{MiniMeterInput, build_mini_meter_commands};
use crate::views::track_header_pro::palette_icons::{
    DARK_SURFACE_REFERENCE_RGBA, InstrumentCategory, LIGHT_SURFACE_REFERENCE_RGBA,
    TRACK_PRO_COLOR_COUNT, TRACK_PRO_PALETTE, build_color_strip_commands, contrast_ratio,
    normalize_color_index, track_pro_swatch,
};
use crate::views::track_header_pro::view::{
    PopoverNavKey, TrackHeaderProAction, TrackHeaderProError, TrackHeaderProEvent,
    TrackHeaderProState, apply_track_header_action, build_track_header_pro_panel,
    default_demo_tracks,
};

struct TrackHeaderProHarnessApp {
    state: TrackHeaderProState,
    metrics: TrackHeaderViewportMetrics,
}

impl TrackHeaderProHarnessApp {
    fn new(theme: ThemeKind, tier: TrackHeightTier, width: f32, height: f32, scale: f32) -> Self {
        let mut state = TrackHeaderProState::new(theme, default_demo_tracks());
        state.zoom.set_global_tier(tier, true);
        Self {
            state,
            metrics: TrackHeaderViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for TrackHeaderProHarnessApp {
    type State = TrackHeaderProState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<TrackHeaderProAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_track_header_pro_panel(state, self.metrics, builder);
    }
}

fn sample_engine_snapshot(left_peak: f32, right_peak: f32) -> EngineSnapshot {
    EngineSnapshot {
        project_name: "测试工程".to_string(),
        project_revision: 1,
        transport: TransportState::Playing,
        loop_enabled: true,
        bpm_milli: DEFAULT_BPM_MILLI,
        playhead_tick: 960,
        bar: 1,
        beat: 2,
        tick_in_beat: 0,
        sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
        meters: MeterLevels {
            left_peak,
            right_peak,
            left_rms: left_peak * 0.7,
            right_rms: right_peak * 0.7,
        },
        can_undo: false,
        can_redo: false,
        undo_depth: 0,
        redo_depth: 0,
        status: EngineStatus::Ready,
        active_track_index: 0,
        tracks: vec![TrackSummary {
            id: 1,
            name: "主合成器铺底".to_string(),
            gain_db: -1.5,
            pan: 0.25,
            mute: false,
            solo: true,
            notes: Vec::new(),
        }],
        synth_params: SynthParamsSnapshot::default(),
        export_state: ExportState::Idle,
        last_actor: None,
    }
}

#[test]
fn palette_has_16_calibrated_dual_theme_colors_with_readable_contrast() {
    assert_eq!(TRACK_PRO_PALETTE.len(), TRACK_PRO_COLOR_COUNT);
    assert_eq!(TRACK_PRO_COLOR_COUNT, 16);

    for (idx, swatch) in TRACK_PRO_PALETTE.iter().enumerate() {
        assert_eq!(swatch.index as usize, idx);
        assert_eq!(normalize_color_index(idx as u8), idx as u8);
        assert_eq!(normalize_color_index((idx + 16) as u8), idx as u8);
        assert_eq!(track_pro_swatch(idx as u8), *swatch);

        let dark_cr = contrast_ratio(swatch.dark_rgba, DARK_SURFACE_REFERENCE_RGBA);
        let light_cr = contrast_ratio(swatch.light_rgba, LIGHT_SURFACE_REFERENCE_RGBA);
        assert!(
            dark_cr >= 4.5,
            "dark contrast too low for swatch {}: {dark_cr:.2}",
            swatch.name
        );
        assert!(
            light_cr >= 4.0,
            "light contrast too low for swatch {}: {light_cr:.2}",
            swatch.name
        );

        let cmds_dark = build_color_strip_commands(swatch.index, 64.0, true, true);
        let cmds_light = build_color_strip_commands(swatch.index, 64.0, false, false);
        assert_eq!(cmds_dark.len(), 1);
        assert_eq!(cmds_light.len(), 1);
    }
}

#[test]
fn instrument_categories_map_to_fluent_icons_and_auto_infer_from_track_names() {
    assert_eq!(InstrumentCategory::ALL.len(), 8);
    assert_eq!(InstrumentCategory::Synth.icon(), FluentIcon::Sparkles);
    assert_eq!(InstrumentCategory::Drums.icon(), FluentIcon::DotGrid);
    assert_eq!(InstrumentCategory::Bass.icon(), FluentIcon::Pulse);
    assert_eq!(InstrumentCategory::Piano.icon(), FluentIcon::Keyboard);
    assert_eq!(InstrumentCategory::Guitar.icon(), FluentIcon::Music);
    assert_eq!(InstrumentCategory::Strings.icon(), FluentIcon::Layers);
    assert_eq!(InstrumentCategory::VocalSample.icon(), FluentIcon::Audio);
    assert_eq!(InstrumentCategory::EffectBus.icon(), FluentIcon::Sliders);

    assert_eq!(
        InstrumentCategory::infer_from_track_name("流行鼓组"),
        InstrumentCategory::Drums
    );
    assert_eq!(
        InstrumentCategory::infer_from_track_name("深沉贝斯"),
        InstrumentCategory::Bass
    );
    assert_eq!(
        InstrumentCategory::infer_from_track_name("原声钢琴"),
        InstrumentCategory::Piano
    );
    assert_eq!(
        InstrumentCategory::infer_from_track_name("木吉他分解"),
        InstrumentCategory::Guitar
    );
    assert_eq!(
        InstrumentCategory::infer_from_track_name("大提琴弦乐"),
        InstrumentCategory::Strings
    );
    assert_eq!(
        InstrumentCategory::infer_from_track_name("主唱人声采样"),
        InstrumentCategory::VocalSample
    );
    assert_eq!(
        InstrumentCategory::infer_from_track_name("大厅混响总线"),
        InstrumentCategory::EffectBus
    );
    assert_eq!(
        InstrumentCategory::infer_from_track_name("主旋律合成器"),
        InstrumentCategory::Synth
    );
}

#[test]
fn color_palette_and_instrument_popovers_support_keyboard_navigation_and_escape() {
    let mut state = TrackHeaderProState::default();
    let tid = TrackId::new(1);

    state
        .apply_action(TrackHeaderProAction::OpenColorPalette { track_id: tid })
        .expect("open color palette");
    assert!(state.color_popover.is_some());
    assert!(state.instrument_popover.is_none());

    state
        .apply_action(TrackHeaderProAction::PaletteKeyNav(
            PopoverNavKey::ArrowRight,
        ))
        .expect("move right");
    state
        .apply_action(TrackHeaderProAction::PaletteKeyNav(
            PopoverNavKey::ArrowDown,
        ))
        .expect("move down");
    assert_eq!(state.color_popover.map(|p| p.focused_index), Some(5));

    state
        .apply_action(TrackHeaderProAction::PaletteKeyNav(PopoverNavKey::Confirm))
        .expect("confirm swatch");
    assert!(state.color_popover.is_none());
    assert_eq!(state.track(tid).map(|t| t.color_index), Some(5));
    assert_eq!(
        state.drain_events(),
        vec![TrackHeaderProEvent::TrackColorChanged {
            track_id: tid,
            color_index: 5,
        }]
    );

    state
        .apply_action(TrackHeaderProAction::OpenInstrumentPicker { track_id: tid })
        .expect("open instrument picker");
    assert!(state.instrument_popover.is_some());
    state
        .apply_action(TrackHeaderProAction::InstrumentKeyNav(
            PopoverNavKey::ArrowRight,
        ))
        .expect("next instrument");
    state
        .apply_action(TrackHeaderProAction::InstrumentKeyNav(
            PopoverNavKey::Escape,
        ))
        .expect("escape closes picker");
    assert!(state.instrument_popover.is_none());
}

#[test]
fn height_tier_zoom_supports_global_switch_per_track_override_and_disclosure_rules() {
    assert_eq!(
        TrackHeightTier::Compact.height_px(),
        TRACK_HEIGHT_COMPACT_PX
    );
    assert_eq!(
        TrackHeightTier::Standard.height_px(),
        TRACK_HEIGHT_STANDARD_PX
    );
    assert_eq!(
        TrackHeightTier::Expanded.height_px(),
        TRACK_HEIGHT_EXPANDED_PX
    );

    let compact = TrackHeightTier::Compact.disclosure();
    assert_eq!(compact.row_count, 1);
    assert!(compact.show_core_msr_badges);
    assert!(!compact.show_extended_freeze_monitor_badges);
    assert!(!compact.show_gain_pan_readout);
    assert!(!compact.show_gain_stepper);

    let standard = TrackHeightTier::Standard.disclosure();
    assert_eq!(standard.row_count, 2);
    assert!(standard.show_extended_freeze_monitor_badges);
    assert!(standard.show_gain_pan_readout);
    assert!(!standard.show_gain_stepper);

    let expanded = TrackHeightTier::Expanded.disclosure();
    assert_eq!(expanded.row_count, 3);
    assert!(expanded.show_gain_stepper);
    assert!(expanded.show_record_freeze_status_strip);

    let mut zoom = TrackHeightZoomState::default();
    let t1 = TrackId::new(1);
    let t2 = TrackId::new(2);
    assert_eq!(zoom.effective_tier(t1), TrackHeightTier::Standard);

    assert_eq!(zoom.cycle_track_override(t1), TrackHeightTier::Expanded);
    assert_eq!(zoom.effective_height_px(t1), 96.0);
    assert_eq!(zoom.effective_height_px(t2), 64.0);
    assert!(zoom.has_override(t1));

    assert!(zoom.set_global_tier(TrackHeightTier::Compact, true));
    assert_eq!(zoom.effective_height_px(t1), 40.0);
    assert_eq!(zoom.effective_height_px(t2), 40.0);
    assert!(!zoom.has_override(t1));

    let m_1280 = TrackHeaderViewportMetrics::from_viewport(1280.0, 800.0, 1.5);
    let m_1024 = TrackHeaderViewportMetrics::from_viewport(1024.0, 720.0, 1.5);
    assert!(m_1280.visible_compact_tracks_capacity() >= 16);
    assert!(m_1024.content_width_px >= 180.0);
}

#[test]
fn mini_meter_normalizes_db_bands_handles_mute_desaturation_and_clip_indicator() {
    let mut hold = StereoMeterHoldState::default();
    hold.update(0.95, 1.05, 0.016);
    assert!(hold.right.clipped);

    let active_input = MiniMeterInput::from_telemetry(
        TrackMeterReading {
            track_id: 1,
            peak_l: 0.5,
            peak_r: 1.05,
            rms_l: 0.3,
            rms_r: 0.6,
            clipped: true,
        },
        false,
        Some(hold),
    );
    let sample = active_input.sample();
    assert!(sample.left_norm > 0.6 && sample.left_norm < 0.9);
    assert!((sample.right_norm - 1.0).abs() < 1e-5);
    assert!(sample.any_clipped());
    assert!(!sample.is_silent());

    let active_cmds = build_mini_meter_commands(&active_input, 16.0, 54.0, true);
    assert!(active_cmds.iter().any(|cmd| matches!(
        cmd,
        Draw2dCommand::RoundedRect {
            fill: Draw2dColor::Token(Token::ERROR),
            ..
        }
    )));
    assert!(
        active_cmds
            .iter()
            .any(|cmd| matches!(cmd, Draw2dCommand::Line { .. }))
    );

    let mut muted_input = active_input;
    muted_input.muted = true;
    let muted_cmds = build_mini_meter_commands(&muted_input, 16.0, 54.0, true);
    assert!(!muted_cmds.iter().any(|cmd| matches!(
        cmd,
        Draw2dCommand::Rect {
            fill: Draw2dColor::Token(Token::SUCCESS | Token::WARNING | Token::ERROR),
            ..
        }
    )));
    assert!(muted_cmds.iter().any(|cmd| matches!(
        cmd,
        Draw2dCommand::Rect {
            fill: Draw2dColor::Rgba(_),
            opacity,
            ..
        } if *opacity < 0.6
    )));

    let silent_input = MiniMeterInput::default();
    assert!(silent_input.sample().is_silent());
    assert!(!silent_input.sample().any_clipped());
}

#[test]
fn five_status_badges_emit_actions_and_surface_conflict_hints() {
    assert_eq!(TrackBadgeKind::ALL.len(), 5);
    assert_eq!(TrackBadgeKind::Mute.glyph_label(), "M");
    assert_eq!(TrackBadgeKind::Solo.glyph_label(), "S");
    assert_eq!(TrackBadgeKind::RecordArm.glyph_label(), "R");
    assert_eq!(TrackBadgeKind::Freeze.glyph_label(), "❄");
    assert_eq!(TrackBadgeKind::Monitor.glyph_label(), "I");

    let conflict_ms = TrackStatusFlags {
        mute: true,
        solo: true,
        ..TrackStatusFlags::default()
    };
    assert_eq!(conflict_ms.conflict_hint(), Some(COPY_CONFLICT_MUTE_SOLO));

    let conflict_fr = TrackStatusFlags {
        frozen: true,
        record_arm: true,
        ..TrackStatusFlags::default()
    };
    assert_eq!(
        conflict_fr.conflict_hint(),
        Some(COPY_CONFLICT_FROZEN_RECORD)
    );

    let a11y = format_badge_a11y("主合成器铺底", "静音", true);
    assert!(a11y.contains("主合成器铺底"));
    assert!(a11y.contains("静音"));
    assert!(a11y.contains("已开启"));

    let mut state = TrackHeaderProState::default();
    let tid = TrackId::new(2);
    state
        .apply_action(TrackHeaderProAction::ToggleMute { track_id: tid })
        .expect("mute");
    state
        .apply_action(TrackHeaderProAction::ToggleSolo { track_id: tid })
        .expect("solo");
    state
        .apply_action(TrackHeaderProAction::ToggleRecordArm { track_id: tid })
        .expect("record arm");
    state
        .apply_action(TrackHeaderProAction::ToggleFreeze { track_id: tid })
        .expect("freeze");
    state
        .apply_action(TrackHeaderProAction::ToggleInputMonitor { track_id: tid })
        .expect("monitor");

    let track = state.track(tid).expect("track 2");
    assert!(track.flags.mute);
    assert!(track.flags.solo);
    assert!(track.flags.record_arm);
    assert!(track.flags.frozen);
    assert!(track.flags.input_monitor);
    assert!(track.flags.has_mute_solo_conflict());
    assert!(track.meter.muted);

    let events = state.drain_events();
    assert_eq!(events.len(), 5);
    assert!(matches!(
        events[0],
        TrackHeaderProEvent::TrackMuteToggled {
            track_id,
            mute: true
        } if track_id == tid
    ));
    assert!(matches!(
        events[4],
        TrackHeaderProEvent::TrackInputMonitorToggled {
            track_id,
            monitoring: true
        } if track_id == tid
    ));

    let err = state.apply_action(TrackHeaderProAction::ToggleMute {
        track_id: TrackId::new(999),
    });
    assert!(matches!(err, Err(TrackHeaderProError::TrackNotFound(_))));
}

#[test]
fn sync_engine_snapshot_updates_real_meter_and_clip_reset() {
    let mut state = TrackHeaderProState::default();
    let snapshot = sample_engine_snapshot(0.65, 1.04);

    assert!(
        state
            .apply_action(TrackHeaderProAction::SyncEngineSnapshot {
                snapshot: Box::new(snapshot),
                dt_secs: 0.016,
            })
            .expect("sync snapshot")
    );
    let track = state.track(TrackId::new(1)).expect("track 1");
    assert!(track.flags.solo);
    assert!(track.meter.sample().any_clipped());
    assert_eq!(format_gain_db_compact(track.gain_db), "-1.5 dB");
    assert_eq!(format_pan_compact(track.pan), "右 25");

    assert!(
        state
            .apply_action(TrackHeaderProAction::ResetTrackMeterClip {
                track_id: TrackId::new(1),
            })
            .expect("reset clip")
    );
    let track_after = state.track(TrackId::new(1)).expect("track 1");
    assert!(!track_after.meter.clipped);
}

#[test]
fn offscreen_views_render_dark_and_light_across_three_height_tiers_at_hidpi() {
    let viewports = [(1280.0_f32, 800.0_f32, 1.5_f32), (1024.0, 720.0, 1.5)];
    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for tier in TrackHeightTier::ALL {
            for (width, height, scale) in viewports {
                let app = TrackHeaderProHarnessApp::new(theme, tier, width, height, scale);
                let mut runtime = AppRuntime::new(app, Vec2::new(width, height));
                let mut state = TrackHeaderProState::new(theme, default_demo_tracks());
                state.zoom.set_global_tier(tier, true);

                let rev_before = state.revision;
                assert!(
                    apply_track_header_action(
                        &mut state,
                        &mut runtime,
                        TrackHeaderProAction::OpenColorPalette {
                            track_id: TrackId::new(1),
                        },
                    )
                    .expect("open palette invalidates")
                );
                assert!(state.revision > rev_before);

                assert!(
                    apply_track_header_action(
                        &mut state,
                        &mut runtime,
                        TrackHeaderProAction::SelectTrackColor {
                            track_id: TrackId::new(1),
                            color_index: 9,
                        },
                    )
                    .expect("select color invalidates")
                );
                assert_eq!(state.track(TrackId::new(1)).map(|t| t.color_index), Some(9));

                assert!(
                    apply_track_header_action(
                        &mut state,
                        &mut runtime,
                        TrackHeaderProAction::StepTrackGainDb {
                            track_id: TrackId::new(1),
                            delta_db: 1.0,
                        },
                    )
                    .expect("step gain invalidates")
                );
            }
        }
    }
}

#[test]
fn ui_copy_catalog_is_pure_natural_chinese_without_internal_tokens() {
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
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("Lava", "pipe"),
        concat!("Win", "VDD"),
        concat!("Consol", "idator"),
        concat!("P", "PQ"),
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}

#[test]
fn offscreen_vulkan_capture_dark_and_light_when_gpu_available() {
    let mut dark_app = TrackHeaderProHarnessApp::new(
        ThemeKind::Dark,
        TrackHeightTier::Standard,
        1600.0,
        900.0,
        1.5,
    );
    let _ = dark_app
        .state
        .apply_action(TrackHeaderProAction::OpenColorPalette {
            track_id: TrackId::new(1),
        });
    let Ok(mut dark_harness) = OffscreenTestHarness::try_new(dark_app, 1600, 900) else {
        return;
    };
    let dark_img = dark_harness.render_frame(0.0).expect("render dark frame");
    let full_rect = Rect::new(0.0, 0.0, 1600.0, 900.0);
    assert!(!dark_img.region_is_uniform(full_rect));

    let mut light_app = TrackHeaderProHarnessApp::new(
        ThemeKind::Light,
        TrackHeightTier::Expanded,
        1600.0,
        900.0,
        1.5,
    );
    let _ = light_app
        .state
        .apply_action(TrackHeaderProAction::ToggleMute {
            track_id: TrackId::new(2),
        });
    let _ = light_app
        .state
        .apply_action(TrackHeaderProAction::ToggleSolo {
            track_id: TrackId::new(2),
        });
    let Ok(mut light_harness) = OffscreenTestHarness::try_new(light_app, 1600, 900) else {
        return;
    };
    light_harness.runtime_mut().set_theme(ThemeKind::Light);
    let light_img = light_harness
        .render_frame(1.0 / 60.0)
        .expect("render light frame");
    assert!(light_img.diff_region_ratio(&dark_img, full_rect, 4) > 0.01);

    if let Ok(out_dir) = std::env::var("TRACK_HEADER_PRO_CAPTURE_DIR") {
        let dir = PathBuf::from(out_dir);
        dark_img
            .save_png(dir.join("track_header_pro_dark.png"))
            .expect("save dark png");
        light_img
            .save_png(dir.join("track_header_pro_light.png"))
            .expect("save light png");
    }
}
