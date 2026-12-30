use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::headphone_cue_ui::copy::{
    HEADPHONE_CUE_UI_COPY_CATALOG, format_binaural_delay_readout, format_correlation_readout,
    format_cutoff_hz_readout, format_db_compact, format_db_readout, format_feed_depth_readout,
    format_head_shadow_readout, format_mix_percent, format_pan_readout,
};
use crate::views::headphone_cue_ui::cue_fader_strip::{
    CueMatrixMetrics, KEY_HEADPHONE_CUE_MATRIX_CANVAS, KEY_HEADPHONE_CUE_MATRIX_PANEL,
    MAX_CUE_MATRIX_PRIMITIVES, build_cue_matrix_draw_commands, hit_test_cue_fader_db,
    hit_test_cue_strip,
};
use crate::views::headphone_cue_ui::head_stage_viz::{
    HeadStageMetrics, KEY_HEADPHONE_STAGE_CANVAS, KEY_HEADPHONE_STAGE_PANEL,
    MAX_HEAD_STAGE_PRIMITIVES, build_head_stage_draw_commands, hit_test_crossfeed_preset,
};
use crate::views::headphone_cue_ui::layout::HeadphoneCueViewportMetrics;
use crate::views::headphone_cue_ui::speaker_curve_viz::{
    KEY_HEADPHONE_SPEAKER_CANVAS, KEY_HEADPHONE_SPEAKER_PANEL, MAX_SPEAKER_CURVE_PRIMITIVES,
    SpeakerCurveMetrics, build_speaker_curve_draw_commands, hit_test_monitor_mode,
};
use crate::views::headphone_cue_ui::theme_bridge::HeadphoneCueColors;
use crate::views::headphone_cue_ui::view_model::{
    CROSSFEED_CUTOFF_MAX_HZ, CROSSFEED_CUTOFF_MIN_HZ, CROSSFEED_DELAY_MAX_US,
    CROSSFEED_DELAY_MIN_US, CROSSFEED_DEPTH_MAX_DB, CROSSFEED_DEPTH_MIN_DB, CUE_BUS_COUNT,
    CUE_LEVEL_MAX_DB, CUE_LEVEL_MIN_DB, CrossfeedPreset, FREQ_MAX_HZ, FREQ_MIN_HZ,
    FREQ_RESPONSE_POINT_COUNT, GAIN_MAX_DB, GAIN_MIN_DB, HeadphoneCueAction, HeadphoneCueState,
    MonitorSimMode,
};
use crate::views::headphone_cue_ui::{
    KEY_HEADPHONE_CUE_ROOT, MAX_HEADPHONE_CUE_FRAME_PRIMITIVES, build_headphone_cue_panel,
    count_headphone_cue_frame_primitives,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::DawThemeId;

struct HeadphoneCueTestApp {
    state: HeadphoneCueState,
    width: f32,
    height: f32,
}

impl HeadphoneCueTestApp {
    fn new(theme_id: DawThemeId, width: f32, height: f32) -> Self {
        let mut state = HeadphoneCueState::new(theme_id);
        state.apply_action(HeadphoneCueAction::SetGlobalTalkbackLive(true));
        state.apply_action(HeadphoneCueAction::SelectMonitorSimMode(
            MonitorSimMode::MainConsole,
        ));
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for HeadphoneCueTestApp {
    type State = HeadphoneCueState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<HeadphoneCueAction>(ctx) {
            state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_headphone_cue_panel(state, self.width, self.height, builder);
    }
}

fn headphone_cue_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/headphone_cue_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read headphone_cue_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn headphone_cue_zero_hardcoded_draw2d_rgba_static_scan() {
    let forbidden = concat!("Draw2d", "Color::", "Rgba");
    let files = headphone_cue_source_files();
    assert_eq!(files.len(), 9);
    let mut hits = Vec::new();
    for path in files {
        let content = fs::read_to_string(&path).expect("read source");
        if content.contains(forbidden) {
            hits.push(path.display().to_string());
        }
    }
    assert!(hits.is_empty(), "hardcoded Draw2d rgba found in: {hits:?}");
}

#[test]
fn headphone_cue_static_hygiene_guard() {
    let files = headphone_cue_source_files();
    let forbidden_tokens = [
        concat!("un", "safe"),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("/", "/"),
        concat!("/", "*"),
    ];
    let mut violations = Vec::new();
    for path in files {
        let content = fs::read_to_string(&path).expect("read source");
        for token in forbidden_tokens {
            if content.contains(token) {
                violations.push(format!("{}: contains `{token}`", path.display()));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "static hygiene violations: {violations:?}"
    );
}

#[test]
fn headphone_cue_four_themes_contrast_audit() {
    assert_eq!(DawThemeId::ALL.len(), 4);
    for theme_id in DawThemeId::ALL {
        let colors = HeadphoneCueColors::for_theme(theme_id);
        assert!(
            contrast_ratio(colors.text_primary, colors.canvas_bg) >= 4.5,
            "primary text vs canvas contrast failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.panel_bg) >= 4.5,
            "primary text vs panel contrast failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.card_bg) >= 4.5,
            "primary text vs card contrast failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5,
            "lcd digits vs lcd bg contrast failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_on_accent, colors.accent_primary) >= 4.5,
            "text on accent contrast failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.curve_direct, colors.lcd_bg) >= 3.0,
            "direct curve contrast failed for {theme_id:?}"
        );
    }

    for legacy_id in StudioThemeId::ALL {
        let bridged = HeadphoneCueColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!HEADPHONE_CUE_UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "DSP",
        "Biquad",
        "ITD",
        "ILD",
        "Buffer",
        "RT",
        "NaN",
        "Node",
        "Crossfeed",
        "FFT",
        "BTreeMap",
        "Draw2d",
        "JSON",
        "ADR",
        "ViewBuilder",
        "OffscreenTestHarness",
    ];
    let mut seen = BTreeSet::new();
    for &entry in HEADPHONE_CUE_UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy must contain Chinese: {entry}"
        );
        for term in forbidden_jargon {
            assert!(
                !entry.contains(term),
                "forbidden jargon `{term}` in copy: {entry}"
            );
        }
        seen.insert(entry);
    }
    assert_eq!(seen.len(), HEADPHONE_CUE_UI_COPY_CATALOG.len());

    assert_eq!(format_db_readout(-60.0), "静音");
    assert_eq!(format_db_readout(f32::NAN), "静音");
    assert!(format_db_readout(2.5).contains("分贝"));
    assert_eq!(format_db_compact(-60.0), "-∞");
    assert_eq!(format_pan_readout(0.0), "居中");
    assert!(format_pan_readout(-0.5).starts_with("左"));
    assert!(format_pan_readout(0.5).starts_with("右"));
    assert!(format_mix_percent(0.75).contains("75%"));
    assert!(format_feed_depth_readout(-6.0, 0.65).contains("分贝"));
    assert!(format_cutoff_hz_readout(700.0).contains("赫兹"));
    assert!(format_binaural_delay_readout(280.0).contains("微秒"));
    assert!(format_head_shadow_readout(8.5).contains("分贝"));
    assert_eq!(format_correlation_readout(0.5), "+0.50");
}

#[test]
fn headphone_cue_state_actions_and_clamping() {
    let mut state = HeadphoneCueState::default();
    assert_eq!(state.cues.len(), CUE_BUS_COUNT);
    assert_eq!(state.talkback_target_mask(), 0b0111);

    state.apply_action(HeadphoneCueAction::ToggleCueEnabled(3));
    assert!(state.cues[3].enabled);
    state.apply_action(HeadphoneCueAction::ToggleCueTalkbackReceive(3));
    assert_eq!(state.talkback_target_mask(), 0b1111);

    state.apply_action(HeadphoneCueAction::SetCueSendLevelDb {
        cue_index: 0,
        level_db: 99.0,
    });
    assert!((state.cues[0].send_level_db - CUE_LEVEL_MAX_DB).abs() < 1e-4);

    state.apply_action(HeadphoneCueAction::SetCueSendLevelDb {
        cue_index: 0,
        level_db: -200.0,
    });
    assert!((state.cues[0].send_level_db - CUE_LEVEL_MIN_DB).abs() < 1e-4);

    state.apply_action(HeadphoneCueAction::SetCueSendLevelDb {
        cue_index: 0,
        level_db: f32::NAN,
    });
    assert!(state.cues[0].send_level_db.is_finite());

    state.apply_action(HeadphoneCueAction::SetCuePan {
        cue_index: 1,
        pan: 4.0,
    });
    assert!((state.cues[1].pan - 1.0).abs() < 1e-4);

    state.apply_action(HeadphoneCueAction::SetCueWetMix {
        cue_index: 2,
        wet_mix: -3.0,
    });
    assert!((state.cues[2].wet_mix - 0.0).abs() < 1e-4);

    state.apply_action(HeadphoneCueAction::ToggleCuePreFader(0));
    assert!(!state.cues[0].pre_fader);
    state.apply_action(HeadphoneCueAction::ToggleCueSolo(1));
    assert!(state.any_cue_solo());
    state.apply_action(HeadphoneCueAction::ToggleCueMute(2));
    assert!(state.cues[2].mute);
    state.apply_action(HeadphoneCueAction::ToggleCueClick(1));
    assert!(state.cues[1].click_enabled);

    for preset in CrossfeedPreset::ALL {
        state.apply_action(HeadphoneCueAction::SelectCrossfeedPreset(preset));
        assert_eq!(state.crossfeed.preset, preset);
    }

    state.apply_action(HeadphoneCueAction::SetCrossfeedDepthDb(-99.0));
    assert!((state.crossfeed.feed_depth_db - CROSSFEED_DEPTH_MIN_DB).abs() < 1e-4);
    state.apply_action(HeadphoneCueAction::SetCrossfeedDepthDb(10.0));
    assert!((state.crossfeed.feed_depth_db - CROSSFEED_DEPTH_MAX_DB).abs() < 1e-4);

    state.apply_action(HeadphoneCueAction::SetCrossfeedCutoffHz(50.0));
    assert!((state.crossfeed.cutoff_hz - CROSSFEED_CUTOFF_MIN_HZ).abs() < 1e-4);
    state.apply_action(HeadphoneCueAction::SetCrossfeedCutoffHz(5000.0));
    assert!((state.crossfeed.cutoff_hz - CROSSFEED_CUTOFF_MAX_HZ).abs() < 1e-4);

    state.apply_action(HeadphoneCueAction::SetCrossfeedDelayUs(10.0));
    assert!((state.crossfeed.binaural_delay_us - CROSSFEED_DELAY_MIN_US).abs() < 1e-4);
    state.apply_action(HeadphoneCueAction::SetCrossfeedDelayUs(9000.0));
    assert!((state.crossfeed.binaural_delay_us - CROSSFEED_DELAY_MAX_US).abs() < 1e-4);

    state.apply_action(HeadphoneCueAction::UpdateStageTelemetry {
        left_energy: f32::INFINITY,
        right_energy: -1.0,
        correlation: 2.0,
    });
    assert!(state.crossfeed.left_energy.is_finite());
    assert!((state.crossfeed.right_energy - 0.0).abs() < 1e-4);
    assert!((state.crossfeed.correlation - 1.0).abs() < 1e-4);

    for mode in MonitorSimMode::ALL {
        state.apply_action(HeadphoneCueAction::SelectMonitorSimMode(mode));
        assert_eq!(state.monitor_sim_mode, mode);
        assert!(state.monitor_sim_enabled);
    }
    state.apply_action(HeadphoneCueAction::ToggleMonitorSimEnabled);
    assert!(!state.monitor_sim_enabled);
}

#[test]
fn headphone_cue_freq_response_curve_accuracy_and_bounds() {
    let mut state = HeadphoneCueState::new(DawThemeId::Dark);
    for mode in MonitorSimMode::ALL {
        state.apply_action(HeadphoneCueAction::SelectMonitorSimMode(mode));
        let curve = state.compute_freq_response();
        assert_eq!(curve.freqs_hz.len(), FREQ_RESPONSE_POINT_COUNT);
        assert!((curve.freqs_hz[0] - FREQ_MIN_HZ).abs() < 0.5);
        assert!((curve.freqs_hz[FREQ_RESPONSE_POINT_COUNT - 1] - FREQ_MAX_HZ).abs() < 20.0);

        for idx in 1..FREQ_RESPONSE_POINT_COUNT {
            assert!(curve.freqs_hz[idx] > curve.freqs_hz[idx - 1]);
        }
        for idx in 0..FREQ_RESPONSE_POINT_COUNT {
            assert!(curve.direct_db[idx].is_finite());
            assert!(curve.direct_db[idx] >= GAIN_MIN_DB && curve.direct_db[idx] <= GAIN_MAX_DB);
            assert!(curve.crossfeed_db[idx].is_finite());
            assert!(
                curve.crossfeed_db[idx] >= GAIN_MIN_DB && curve.crossfeed_db[idx] <= GAIN_MAX_DB
            );
        }
    }

    state.apply_action(HeadphoneCueAction::SelectMonitorSimMode(
        MonitorSimMode::Nearfield,
    ));
    state.apply_action(HeadphoneCueAction::SelectCrossfeedPreset(
        CrossfeedPreset::StandardStudio,
    ));
    let nf_curve = state.compute_freq_response();
    let low_cf = nf_curve.crossfeed_db[8];
    let high_cf = nf_curve.crossfeed_db[56];
    assert!(
        low_cf - high_cf >= 6.0,
        "head shadow lowpass attenuation expected >= 6 dB, got low={low_cf} high={high_cf}"
    );

    state.apply_action(HeadphoneCueAction::SelectMonitorSimMode(
        MonitorSimMode::MonoCube,
    ));
    let cube_curve = state.compute_freq_response();
    assert!(cube_curve.direct_db[36] > cube_curve.direct_db[2]);
}

#[test]
fn headphone_cue_hit_testing_and_drag_mapping() {
    let cue_metrics = CueMatrixMetrics::new(640.0, 620.0);
    for idx in 0..CUE_BUS_COUNT {
        let strip = cue_metrics.strip_rect(idx).expect("strip rect");
        let center = Vec2::new(
            strip.origin.x + strip.size.x * 0.5,
            strip.origin.y + strip.size.y * 0.5,
        );
        assert_eq!(hit_test_cue_strip(cue_metrics, center), Some(idx));

        let track = cue_metrics.fader_track_rect(idx).expect("fader track");
        let top_hit = hit_test_cue_fader_db(
            cue_metrics,
            Vec2::new(track.origin.x + track.size.x * 0.5, track.origin.y),
        );
        let bot_hit = hit_test_cue_fader_db(
            cue_metrics,
            Vec2::new(
                track.origin.x + track.size.x * 0.5,
                track.origin.y + track.size.y,
            ),
        );
        assert_eq!(top_hit.map(|(i, _)| i), Some(idx));
        assert!((top_hit.expect("top").1 - CUE_LEVEL_MAX_DB).abs() < 0.05);
        assert!((bot_hit.expect("bot").1 - CUE_LEVEL_MIN_DB).abs() < 0.05);
    }
    assert_eq!(hit_test_cue_strip(cue_metrics, Vec2::new(-5.0, -5.0)), None);

    let stage_metrics = HeadStageMetrics::new(560.0, 300.0);
    for (idx, preset) in CrossfeedPreset::ALL.into_iter().enumerate() {
        let rect = stage_metrics.preset_rect(idx).expect("preset rect");
        let hit = hit_test_crossfeed_preset(
            stage_metrics,
            Vec2::new(
                rect.origin.x + rect.size.x * 0.5,
                rect.origin.y + rect.size.y * 0.5,
            ),
        );
        assert_eq!(hit, Some(preset));
    }

    let curve_metrics = SpeakerCurveMetrics::new(560.0, 340.0);
    for (idx, mode) in MonitorSimMode::ALL.into_iter().enumerate() {
        let rect = curve_metrics.mode_pill_rect(idx).expect("mode pill");
        let hit = hit_test_monitor_mode(
            curve_metrics,
            Vec2::new(
                rect.origin.x + rect.size.x * 0.5,
                rect.origin.y + rect.size.y * 0.5,
            ),
        );
        assert_eq!(hit, Some(mode));
    }
    assert!(curve_metrics.freq_to_x(1000.0) > curve_metrics.freq_to_x(100.0));
    assert!(curve_metrics.db_to_y(6.0) < curve_metrics.db_to_y(-6.0));
}

#[test]
fn headphone_cue_full_frame_primitive_budget_guard() {
    let viewports = [
        (1280.0f32, 800.0f32),
        (1024.0f32, 720.0f32),
        (760.0f32, 520.0f32),
    ];
    for theme_id in DawThemeId::ALL {
        let mut state = HeadphoneCueState::new(theme_id);
        state.apply_action(HeadphoneCueAction::SetGlobalTalkbackLive(true));
        state.apply_action(HeadphoneCueAction::SelectCrossfeedPreset(
            CrossfeedPreset::WideNatural,
        ));
        for cue in &mut state.cues {
            cue.enabled = true;
            cue.receive_talkback = true;
            cue.click_enabled = true;
        }
        for (w, h) in viewports {
            let metrics = HeadphoneCueViewportMetrics::from_viewport(w, h);
            let cue_cmds = build_cue_matrix_draw_commands(
                &state,
                metrics.cue_matrix_width,
                (metrics.content_height - 30.0).max(320.0),
            );
            let stage_cmds = build_head_stage_draw_commands(
                &state,
                metrics.right_column_width,
                (metrics.head_stage_height - 28.0).max(142.0),
            );
            let curve_cmds = build_speaker_curve_draw_commands(
                &state,
                metrics.right_column_width,
                (metrics.speaker_curve_height - 28.0).max(162.0),
            );
            let total = count_headphone_cue_frame_primitives(&state, w, h);

            assert!(
                cue_cmds.len() <= MAX_CUE_MATRIX_PRIMITIVES,
                "cue matrix primitives {} exceeded {}",
                cue_cmds.len(),
                MAX_CUE_MATRIX_PRIMITIVES
            );
            assert!(
                stage_cmds.len() <= MAX_HEAD_STAGE_PRIMITIVES,
                "head stage primitives {} exceeded {}",
                stage_cmds.len(),
                MAX_HEAD_STAGE_PRIMITIVES
            );
            assert!(
                curve_cmds.len() <= MAX_SPEAKER_CURVE_PRIMITIVES,
                "speaker curve primitives {} exceeded {}",
                curve_cmds.len(),
                MAX_SPEAKER_CURVE_PRIMITIVES
            );
            assert_eq!(total, cue_cmds.len() + stage_cmds.len() + curve_cmds.len());
            assert!(
                total <= MAX_HEADPHONE_CUE_FRAME_PRIMITIVES,
                "total primitives {total} exceeded {MAX_HEADPHONE_CUE_FRAME_PRIMITIVES}"
            );
        }
    }
}

#[test]
fn headphone_cue_offscreen_render_dark_light_two_viewports_and_capture() {
    let capture_dir = std::env::var_os("HEADPHONE_CUE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "headphone_cue_dark_1280x800",
            DawThemeId::Dark,
            1280u32,
            800u32,
        ),
        (
            "headphone_cue_light_1280x800",
            DawThemeId::Light,
            1280u32,
            800u32,
        ),
        (
            "headphone_cue_dark_1024x720",
            DawThemeId::Dark,
            1024u32,
            720u32,
        ),
        (
            "headphone_cue_light_1024x720",
            DawThemeId::Light,
            1024u32,
            720u32,
        ),
    ];

    let mut rendered_1280 = Vec::new();
    for (name, theme_id, width, height) in cases {
        let app = HeadphoneCueTestApp::new(theme_id, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render headphone cue frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HEADPHONE_CUE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HEADPHONE_CUE_MATRIX_PANEL)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HEADPHONE_CUE_MATRIX_CANVAS)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HEADPHONE_STAGE_PANEL)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HEADPHONE_STAGE_CANVAS)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HEADPHONE_SPEAKER_PANEL)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HEADPHONE_SPEAKER_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save headphone cue png");
        }
        if width == 1280 {
            rendered_1280.push(img);
        }
    }

    if rendered_1280.len() == 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered_1280[0].diff_region_ratio(&rendered_1280[1], full_rect, 4) > 0.15);
    }
}
