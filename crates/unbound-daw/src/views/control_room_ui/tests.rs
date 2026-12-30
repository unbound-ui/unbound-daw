use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::control_room_ui::big_knob::{
    BigKnobHitTarget, BigKnobMetrics, KEY_CR_BIG_KNOB_CANVAS, KEY_CR_BIG_KNOB_PANEL,
    MAX_BIG_KNOB_PRIMITIVES, build_big_knob_draw_commands, drag_delta_to_master_action,
    hit_test_big_knob, wheel_steps_to_master_action,
};
use crate::views::control_room_ui::copy::CONTROL_ROOM_UI_COPY_CATALOG;
use crate::views::control_room_ui::k_meter_view::{
    KEY_CR_K_METER_CANVAS, KEY_CR_K_METER_PANEL, KMeterHitTarget, KMeterMetrics,
    MAX_K_METER_PRIMITIVES, build_k_meter_draw_commands, hit_test_k_meter,
};
use crate::views::control_room_ui::layout::{ControlRoomLayoutMode, ControlRoomViewportMetrics};
use crate::views::control_room_ui::monitor_matrix::{
    KEY_CR_MATRIX_CANVAS, KEY_CR_MATRIX_PANEL, MAX_MONITOR_MATRIX_PRIMITIVES, MatrixHitTarget,
    MonitorMatrixMetrics, build_monitor_matrix_draw_commands, hit_test_monitor_matrix,
};
use crate::views::control_room_ui::theme_bridge::ControlRoomColors;
use crate::views::control_room_ui::view_model::{
    BandSoloMode, CUE_TARGET_COUNT, ChannelCheckMode, ControlRoomAction, ControlRoomViewState,
    KMeterTelemetry, KScaleMode, MASTER_LEVEL_MAX_DB, MASTER_LEVEL_MIN_DB, MASTER_LEVEL_REF_ALT_DB,
    MASTER_LEVEL_REF_DEFAULT_DB, MonitorSlotId, SLOT_TRIM_MAX_DB, SLOT_TRIM_MIN_DB, TalkbackMode,
};
use crate::views::control_room_ui::{
    KEY_CONTROL_ROOM_ROOT, MAX_CONTROL_ROOM_FRAME_PRIMITIVES, build_control_room_view,
    count_control_room_frame_primitives,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;

struct ControlRoomTestApp {
    state: ControlRoomViewState,
    width: f32,
    height: f32,
}

impl ControlRoomTestApp {
    fn new(theme_id: StudioThemeId, width: f32, height: f32) -> Self {
        let mut state = ControlRoomViewState::new(theme_id);
        state.apply_action(ControlRoomAction::SelectSlot(MonitorSlotId::SpeakerB));
        state.apply_action(ControlRoomAction::SelectBandSolo(BandSoloMode::LowMid));
        state.apply_action(ControlRoomAction::SetTalkbackMode(TalkbackMode::Latch));
        state.apply_action(ControlRoomAction::ToggleTalkback);
        state.apply_action(ControlRoomAction::SelectKScale(KScaleMode::K14));
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for ControlRoomTestApp {
    type State = ControlRoomViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<ControlRoomAction>(ctx) {
            state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_control_room_view(state, self.width, self.height, builder);
    }
}

fn control_room_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/control_room_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read control_room_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn rect_center(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn state_machine_slot_dim_mute_and_talkback_arbitration() {
    let mut state = ControlRoomViewState::default();
    assert_eq!(state.active_slot, MonitorSlotId::SpeakerA);

    state.apply_action(ControlRoomAction::SelectSlot(MonitorSlotId::SpeakerB));
    assert_eq!(state.active_slot, MonitorSlotId::SpeakerB);

    state.apply_action(ControlRoomAction::AdjustSlotTrimDb {
        slot: MonitorSlotId::SpeakerB,
        delta_db: 50.0,
    });
    assert!((state.active_slot_item().trim_db - SLOT_TRIM_MAX_DB).abs() < 1e-4);

    state.apply_action(ControlRoomAction::AdjustSlotTrimDb {
        slot: MonitorSlotId::SpeakerB,
        delta_db: -100.0,
    });
    assert!((state.active_slot_item().trim_db - SLOT_TRIM_MIN_DB).abs() < 1e-4);

    state.apply_action(ControlRoomAction::SetDimAmountDb(-18.0));
    state.apply_action(ControlRoomAction::ToggleDim);
    assert!((state.effective_dim_db() - (-18.0)).abs() < 1e-4);

    state.apply_action(ControlRoomAction::SetTalkbackDimDb(-24.0));
    state.apply_action(ControlRoomAction::ToggleTalkback);
    assert!((state.effective_dim_db() - (-24.0)).abs() < 1e-4);

    state.apply_action(ControlRoomAction::SelectSlot(MonitorSlotId::Headphones));
    assert!((state.effective_dim_db() - (-18.0)).abs() < 1e-4);

    state.apply_action(ControlRoomAction::ToggleMute);
    assert!((state.effective_dim_db() - MASTER_LEVEL_MIN_DB).abs() < 1e-4);
    assert!((state.effective_output_db() - MASTER_LEVEL_MIN_DB).abs() < 1e-4);
}

#[test]
fn talkback_auto_on_stop_and_cue_target_mask() {
    let mut state = ControlRoomViewState::default();
    state.apply_action(ControlRoomAction::SetTalkbackMode(TalkbackMode::AutoOnStop));
    assert!(state.talkback.is_effectively_active());

    state.apply_action(ControlRoomAction::UpdateTransportState {
        is_playing: true,
        is_recording: false,
    });
    assert!(!state.talkback.is_effectively_active());

    state.apply_action(ControlRoomAction::UpdateTransportState {
        is_playing: false,
        is_recording: true,
    });
    assert!(!state.talkback.is_effectively_active());

    state.apply_action(ControlRoomAction::UpdateTransportState {
        is_playing: false,
        is_recording: false,
    });
    assert!(state.talkback.is_effectively_active());

    let before = state.talkback.is_cue_targeted(2);
    state.apply_action(ControlRoomAction::ToggleTalkbackCueTarget(2));
    assert_eq!(state.talkback.is_cue_targeted(2), !before);
    assert!(state.talkback.targeted_cue_count() <= CUE_TARGET_COUNT);
}

#[test]
fn big_knob_gestures_clamping_and_reference_toggle() {
    let mut state = ControlRoomViewState::default();
    state.apply_action(ControlRoomAction::SetMasterLevelDb(f32::NAN));
    assert!(state.master_level_db.is_finite());

    state.apply_action(ControlRoomAction::SetMasterLevelDb(999.0));
    assert!((state.master_level_db - MASTER_LEVEL_MAX_DB).abs() < 1e-4);

    state.apply_action(ControlRoomAction::ResetMasterReference);
    assert!((state.master_level_db - MASTER_LEVEL_REF_DEFAULT_DB).abs() < 1e-4);

    state.apply_action(ControlRoomAction::ResetMasterReference);
    assert!((state.master_level_db - MASTER_LEVEL_REF_ALT_DB).abs() < 1e-4);

    let fine_drag = drag_delta_to_master_action(-20.0, true);
    let coarse_drag = drag_delta_to_master_action(-20.0, false);
    state.apply_action(fine_drag);
    let after_fine = state.master_level_db;
    state.apply_action(ControlRoomAction::SetMasterLevelDb(MASTER_LEVEL_REF_ALT_DB));
    state.apply_action(coarse_drag);
    let after_coarse = state.master_level_db;
    assert!((after_fine - MASTER_LEVEL_REF_ALT_DB) > 0.0);
    assert!((after_coarse - MASTER_LEVEL_REF_ALT_DB) > (after_fine - MASTER_LEVEL_REF_ALT_DB));

    state.apply_action(ControlRoomAction::SetMasterLevelDb(0.0));
    state.apply_action(wheel_steps_to_master_action(1.0, true));
    assert!((state.master_level_db - 0.1).abs() < 1e-4);
}

#[test]
fn hit_testing_covers_knob_matrix_band_solo_talkback_and_k_meter() {
    let knob_metrics = BigKnobMetrics::new(300.0, 560.0);
    assert_eq!(
        hit_test_big_knob(knob_metrics.center, 300.0, 560.0),
        Some(BigKnobHitTarget::Dial)
    );
    assert_eq!(
        hit_test_big_knob(rect_center(knob_metrics.lcd_rect), 300.0, 560.0),
        Some(BigKnobHitTarget::LcdReset)
    );
    assert_eq!(
        hit_test_big_knob(rect_center(knob_metrics.level_bar_rect), 300.0, 560.0),
        Some(BigKnobHitTarget::OutputBar)
    );

    let matrix_metrics = MonitorMatrixMetrics::new(560.0, 560.0);
    for (idx, slot) in MonitorSlotId::ALL.iter().enumerate() {
        assert_eq!(
            hit_test_monitor_matrix(rect_center(matrix_metrics.slot_rects[idx]), 560.0, 560.0),
            Some(MatrixHitTarget::Slot(*slot))
        );
    }
    assert_eq!(
        hit_test_monitor_matrix(rect_center(matrix_metrics.function_rects[0]), 560.0, 560.0),
        Some(MatrixHitTarget::Dim)
    );
    assert_eq!(
        hit_test_monitor_matrix(rect_center(matrix_metrics.function_rects[1]), 560.0, 560.0),
        Some(MatrixHitTarget::Mute)
    );
    assert_eq!(
        hit_test_monitor_matrix(rect_center(matrix_metrics.function_rects[2]), 560.0, 560.0),
        Some(MatrixHitTarget::Mono)
    );
    assert_eq!(
        hit_test_monitor_matrix(rect_center(matrix_metrics.function_rects[3]), 560.0, 560.0),
        Some(MatrixHitTarget::Side)
    );
    for (idx, band) in BandSoloMode::ALL.iter().enumerate() {
        assert_eq!(
            hit_test_monitor_matrix(rect_center(matrix_metrics.band_rects[idx]), 560.0, 560.0),
            Some(MatrixHitTarget::BandSolo(*band))
        );
    }
    assert_eq!(
        hit_test_monitor_matrix(rect_center(matrix_metrics.talkback_btn_rect), 560.0, 560.0),
        Some(MatrixHitTarget::TalkbackTrigger)
    );
    for (idx, mode) in TalkbackMode::ALL.iter().enumerate() {
        assert_eq!(
            hit_test_monitor_matrix(
                rect_center(matrix_metrics.talkback_mode_rects[idx]),
                560.0,
                560.0
            ),
            Some(MatrixHitTarget::TalkbackMode(*mode))
        );
    }
    for (idx, rect) in matrix_metrics.cue_target_rects.iter().enumerate() {
        assert_eq!(
            hit_test_monitor_matrix(rect_center(*rect), 560.0, 560.0),
            Some(MatrixHitTarget::CueTarget(idx))
        );
    }

    let meter_metrics = KMeterMetrics::new(260.0, 560.0);
    for (idx, scale) in KScaleMode::ALL.iter().enumerate() {
        assert_eq!(
            hit_test_k_meter(rect_center(meter_metrics.scale_rects[idx]), 260.0, 560.0),
            Some(KMeterHitTarget::Scale(*scale))
        );
    }
    assert_eq!(
        hit_test_k_meter(rect_center(meter_metrics.clip_rect), 260.0, 560.0),
        Some(KMeterHitTarget::ClipReset)
    );
}

#[test]
fn responsive_layout_handles_standard_and_compact_viewports() {
    let wide = ControlRoomViewportMetrics::from_viewport(1280.0, 800.0);
    assert_eq!(wide.mode, ControlRoomLayoutMode::ThreeColumn);
    assert!(wide.knob_width + wide.matrix_width + wide.meter_width <= wide.width);

    let medium = ControlRoomViewportMetrics::from_viewport(1024.0, 720.0);
    assert_eq!(medium.mode, ControlRoomLayoutMode::ThreeColumn);
    assert!(
        medium.knob_width >= 250.0 && medium.matrix_width >= 310.0 && medium.meter_width >= 220.0
    );

    let narrow = ControlRoomViewportMetrics::from_viewport(700.0, 540.0);
    assert_eq!(narrow.mode, ControlRoomLayoutMode::CompactTwoRow);
    assert!(narrow.top_row_height >= 200.0 && narrow.bottom_row_height >= 200.0);
}

#[test]
fn k_meter_telemetry_sanitizes_extremes_and_clears_clips() {
    let mut state = ControlRoomViewState::default();
    state.apply_action(ControlRoomAction::UpdateMeterTelemetry(KMeterTelemetry {
        rms_left_dbfs: f32::NAN,
        rms_right_dbfs: f32::INFINITY,
        peak_left_dbfs: 0.2,
        peak_right_dbfs: -3.0,
        peak_hold_left_dbfs: 0.2,
        peak_hold_right_dbfs: -1.0,
        correlation: 9.0,
        clip_left: false,
        clip_right: false,
    }));
    assert!(state.meter.rms_left_dbfs.is_finite());
    assert!(state.meter.rms_right_dbfs.is_finite());
    assert!(state.meter.clip_left);
    assert!(state.meter.any_clip());
    assert!((state.meter.correlation - 1.0).abs() < 1e-4);

    state.apply_action(ControlRoomAction::ClearClipIndicators);
    assert!(!state.meter.any_clip());
}

#[test]
fn control_room_full_frame_primitive_budget_guard() {
    let viewports = [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)];
    for theme_id in StudioThemeId::ALL {
        let mut state = ControlRoomViewState::new(theme_id);
        state.apply_action(ControlRoomAction::SetMasterLevelDb(MASTER_LEVEL_MAX_DB));
        state.apply_action(ControlRoomAction::ToggleDim);
        state.apply_action(ControlRoomAction::ToggleChannelCheck(
            ChannelCheckMode::SideDiff,
        ));
        state.apply_action(ControlRoomAction::SelectBandSolo(BandSoloMode::HighMid));
        state.apply_action(ControlRoomAction::ToggleTalkback);
        state.apply_action(ControlRoomAction::UpdateMeterTelemetry(KMeterTelemetry {
            rms_left_dbfs: -4.0,
            rms_right_dbfs: -3.5,
            peak_left_dbfs: 0.0,
            peak_right_dbfs: -0.2,
            peak_hold_left_dbfs: 0.0,
            peak_hold_right_dbfs: -0.1,
            correlation: 0.92,
            clip_left: true,
            clip_right: false,
        }));

        for (w, h) in viewports {
            let metrics = ControlRoomViewportMetrics::from_viewport(w, h);
            let knob_cmds = build_big_knob_draw_commands(
                &state,
                metrics.knob_width,
                (metrics.top_row_height - 28.0).max(190.0),
            );
            let matrix_cmds = build_monitor_matrix_draw_commands(
                &state,
                metrics.matrix_width,
                (metrics.bottom_row_height - 28.0).max(270.0),
            );
            let meter_cmds = build_k_meter_draw_commands(
                &state,
                metrics.meter_width,
                (metrics.top_row_height - 28.0).max(210.0),
            );
            let total = count_control_room_frame_primitives(&state, w, h);

            assert!(
                knob_cmds.len() <= MAX_BIG_KNOB_PRIMITIVES,
                "big knob primitives {} exceeded {}",
                knob_cmds.len(),
                MAX_BIG_KNOB_PRIMITIVES
            );
            assert!(
                matrix_cmds.len() <= MAX_MONITOR_MATRIX_PRIMITIVES,
                "matrix primitives {} exceeded {}",
                matrix_cmds.len(),
                MAX_MONITOR_MATRIX_PRIMITIVES
            );
            assert!(
                meter_cmds.len() <= MAX_K_METER_PRIMITIVES,
                "k-meter primitives {} exceeded {}",
                meter_cmds.len(),
                MAX_K_METER_PRIMITIVES
            );
            assert_eq!(
                total,
                knob_cmds.len() + matrix_cmds.len() + meter_cmds.len()
            );
            assert!(
                total <= MAX_CONTROL_ROOM_FRAME_PRIMITIVES,
                "total primitives {total} exceeded {MAX_CONTROL_ROOM_FRAME_PRIMITIVES}"
            );
        }
    }
}

#[test]
fn control_room_four_themes_contrast_and_hygiene_guard() {
    for theme_id in StudioThemeId::ALL {
        let colors = ControlRoomColors::for_theme(theme_id);
        assert!(
            contrast_ratio(colors.text_primary, colors.panel_bg) >= 4.5,
            "primary text contrast too low for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.card_bg) >= 4.5,
            "card text contrast too low for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5,
            "lcd digits contrast too low for {theme_id:?}"
        );
    }

    let rgba_token = ["Draw2dColor", "::", "Rgba"].concat();
    let hash_map_token = ["Hash", "Map"].concat();
    let hash_set_token = ["Hash", "Set"].concat();
    let unsafe_token = ["un", "safe "].concat();
    let extern_token = ["ex", "tern "].concat();
    let line_comment = ["/", "/"].concat();
    let block_comment = ["/", "*"].concat();

    for path in control_room_source_files() {
        let content = fs::read_to_string(&path).expect("read control_room_ui source");
        assert!(
            !content.contains(&rgba_token),
            "hardcoded {rgba_token} forbidden in {}",
            path.display()
        );
        assert!(
            !content.contains(&hash_map_token) && !content.contains(&hash_set_token),
            "unordered hash collection forbidden in {}",
            path.display()
        );
        assert!(
            !content.contains(&unsafe_token) && !content.contains(&extern_token),
            "low-level keyword forbidden in {}",
            path.display()
        );
        assert!(
            !content.contains(&line_comment) && !content.contains(&block_comment),
            "source comments forbidden in {}",
            path.display()
        );
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!CONTROL_ROOM_UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "DSP",
        "Biquad",
        "ITD",
        "ILD",
        "Buffer",
        "RT",
        "NaN",
        "Node",
        "BTreeMap",
        "Draw2d",
        "JSON",
        "ADR",
        "ViewBuilder",
        "OffscreenTestHarness",
    ];
    for &entry in CONTROL_ROOM_UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy must contain natural Chinese: {entry}"
        );
        for term in forbidden_jargon {
            assert!(
                !entry.contains(term),
                "forbidden jargon `{term}` in copy: {entry}"
            );
        }
    }
}

#[test]
fn control_room_offscreen_render_dark_light_two_viewports_and_capture() {
    let capture_dir = std::env::var_os("CONTROL_ROOM_UI_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "control_room_ui_dark_1280x800",
            StudioThemeId::MidnightStudio,
            1280u32,
            800u32,
        ),
        (
            "control_room_ui_light_1280x800",
            StudioThemeId::DaylightHighContrast,
            1280u32,
            800u32,
        ),
        (
            "control_room_ui_dark_1024x720",
            StudioThemeId::MidnightStudio,
            1024u32,
            720u32,
        ),
        (
            "control_room_ui_light_1024x720",
            StudioThemeId::DaylightHighContrast,
            1024u32,
            720u32,
        ),
    ];

    let mut rendered_1280 = Vec::new();
    for (name, theme_id, width, height) in cases {
        let app = ControlRoomTestApp::new(theme_id, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render control room ui frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_CONTROL_ROOM_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_CR_BIG_KNOB_PANEL)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_CR_BIG_KNOB_CANVAS)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_CR_MATRIX_PANEL)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_CR_MATRIX_CANVAS)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_CR_K_METER_PANEL)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_CR_K_METER_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save control room png");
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
