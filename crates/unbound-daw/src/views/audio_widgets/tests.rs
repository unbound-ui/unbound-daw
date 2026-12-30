use std::f32::consts::PI;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::audio_widgets::bypass_switch::{
    BypassSwitchSpec, BypassSwitchState, build_bypass_switch_draw_commands,
};
use crate::views::audio_widgets::copy::{
    COPY_BYPASS_ACTIVE, COPY_BYPASS_BYPASSED, COPY_INLINE_EDIT_INVALID, UI_COPY_CATALOG,
};
use crate::views::audio_widgets::fader::{
    FADER_FINE_PRECISION_SCALE, FADER_MAX_DB, FADER_MIN_DB, FADER_UNITY_DB, FaderCurve,
    FaderCurvePoint, FaderDiffOverlay, FaderError, FaderSpec, FaderState, STANDARD_FADER_TICKS,
    build_fader_draw_commands,
};
use crate::views::audio_widgets::inline_edit::{
    InlineEditError, ParamUnit, parse_inline_param_value,
};
use crate::views::audio_widgets::knob::{
    KNOB_ARC_START_DEG, KNOB_ARC_SWEEP_DEG, KNOB_FINE_PRECISION_SCALE, KnobError, KnobKeyCommand,
    KnobMode, KnobModulationArc, KnobModulationKind, KnobSpec, KnobState, build_knob_draw_commands,
    knob_norm_to_angle_rad,
};
use crate::views::audio_widgets::led_meter::{
    LED_METER_CLIP_THRESHOLD_DBFS, LED_METER_DEFAULT_FLOOR_DBFS, LED_METER_RED_THRESHOLD_DBFS,
    LED_METER_YELLOW_THRESHOLD_DBFS, LedMeterError, LedMeterSpec, LedMeterState, LedSegmentZone,
    MeterChannelMode, MeterOrientation, build_led_meter_draw_commands, clip_lamp_rect,
};
use crate::views::audio_widgets::value_bubble::{
    VALUE_BUBBLE_FINE_WIDTH_PX, VALUE_BUBBLE_WIDTH_PX, build_value_bubble_draw_commands,
    compute_value_bubble_bounds,
};
use crate::views::audio_widgets::{
    AudioWidgetAction, AudioWidgetError, AudioWidgetShowcaseState, AudioWidgetViewportMetrics,
    KEY_BYPASS_MAIN, KEY_FADER_CHANNEL, KEY_KNOB_CUTOFF, KEY_KNOB_EQ_GAIN, KEY_KNOB_PAN,
    KEY_METER_STEREO, apply_audio_widget_action, build_audio_widgets_showcase,
};

struct AudioWidgetsHarnessApp {
    state: AudioWidgetShowcaseState,
    metrics: AudioWidgetViewportMetrics,
}

impl AudioWidgetsHarnessApp {
    fn new(theme: ThemeKind, width: f32, height: f32, scale: f32) -> Self {
        Self {
            state: AudioWidgetShowcaseState::new(theme).expect("create audio widget showcase"),
            metrics: AudioWidgetViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for AudioWidgetsHarnessApp {
    type State = AudioWidgetShowcaseState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<AudioWidgetAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_audio_widgets_showcase(state, self.metrics, builder);
    }
}

#[test]
fn knob_arc_geometry_covers_270_degrees_and_bipolar_center() {
    let start_rad = knob_norm_to_angle_rad(0.0);
    let mid_rad = knob_norm_to_angle_rad(0.5);
    let end_rad = knob_norm_to_angle_rad(1.0);

    assert!((start_rad - KNOB_ARC_START_DEG * PI / 180.0).abs() < 1e-5);
    assert!(((end_rad - start_rad) - KNOB_ARC_SWEEP_DEG * PI / 180.0).abs() < 1e-4);
    assert!((mid_rad - 270.0 * PI / 180.0).abs() < 1e-4);

    let pan_spec = KnobSpec::new(
        1,
        "声像",
        ParamUnit::Pan,
        KnobMode::Bipolar { center_value: 0.0 },
        -1.0,
        1.0,
        0.0,
        0.05,
        KNOB_FINE_PRECISION_SCALE,
        56.0,
    )
    .expect("valid bipolar pan knob");
    let mut pan_state = KnobState::new(pan_spec, -0.4).expect("pan state");
    pan_state.interaction.hovered = true;
    pan_state.interaction.focused = true;

    let cmds = build_knob_draw_commands(&pan_state, true, Vec2::new(68.0, 68.0));
    let polyline_count = cmds
        .iter()
        .filter(|c| matches!(c, Draw2dCommand::Polyline { .. }))
        .count();
    let circle_count = cmds
        .iter()
        .filter(|c| matches!(c, Draw2dCommand::Circle { .. }))
        .count();
    let line_count = cmds
        .iter()
        .filter(|c| matches!(c, Draw2dCommand::Line { .. }))
        .count();
    assert_eq!(polyline_count, 2);
    assert!(circle_count >= 3);
    assert_eq!(line_count, 2);
}

#[test]
fn knob_shift_fine_precision_drag_wheel_and_double_click_reset() {
    let spec = KnobSpec::new(
        2,
        "均衡增益",
        ParamUnit::Decibel,
        KnobMode::Bipolar { center_value: 0.0 },
        -18.0,
        18.0,
        0.0,
        0.05,
        KNOB_FINE_PRECISION_SCALE,
        56.0,
    )
    .expect("valid eq knob");
    let mut knob = KnobState::new(spec, 0.0).expect("init eq knob");

    knob.begin_drag(100.0);
    assert!(knob.drag_to(60.0, false));
    let coarse_delta = knob.value;
    knob.end_drag();

    assert!(knob.double_click_reset());
    assert!(knob.value.abs() < 1e-9);

    knob.begin_drag(100.0);
    assert!(knob.drag_to(60.0, true));
    let fine_delta = knob.value;
    assert!(knob.interaction.fine_mode);
    knob.end_drag();

    assert!((coarse_delta / fine_delta - 10.0).abs() < 1e-5);

    knob.double_click_reset();
    assert!(knob.apply_wheel(1.0, false));
    let wheel_coarse = knob.value;
    knob.double_click_reset();
    assert!(knob.apply_wheel(1.0, true));
    let wheel_fine = knob.value;
    assert!((wheel_coarse / wheel_fine - 10.0).abs() < 1e-5);

    assert!(matches!(
        knob.set_value(f64::NAN),
        Err(KnobError::NonFiniteValue(_))
    ));
    assert!(matches!(
        KnobSpec::new(
            3,
            "无效",
            ParamUnit::Raw,
            KnobMode::Unipolar,
            10.0,
            1.0,
            5.0,
            0.05,
            10.0,
            48.0,
        ),
        Err(KnobError::InvalidRange { .. })
    ));
}

#[test]
fn inline_numeric_parser_handles_units_and_rejects_invalid_with_chinese_feedback() {
    assert!(
        (parse_inline_param_value("-6.5 dB", ParamUnit::Decibel, -60.0, 6.0).expect("db") - (-6.5))
            .abs()
            < 1e-6
    );
    assert!(
        (parse_inline_param_value("-∞ dB", ParamUnit::Decibel, -60.0, 6.0).expect("neg inf")
            - (-60.0))
            .abs()
            < 1e-6
    );
    assert!(
        (parse_inline_param_value("1.2 kHz", ParamUnit::Hertz, 20.0, 20_000.0).expect("khz")
            - 1200.0)
            .abs()
            < 1e-6
    );
    assert!(
        (parse_inline_param_value("440Hz", ParamUnit::Hertz, 20.0, 20_000.0).expect("hz") - 440.0)
            .abs()
            < 1e-6
    );
    assert!(
        (parse_inline_param_value("L35", ParamUnit::Pan, -1.0, 1.0).expect("L35") - (-0.35)).abs()
            < 1e-6
    );
    assert!(
        (parse_inline_param_value("R20", ParamUnit::Pan, -1.0, 1.0).expect("R20") - 0.20).abs()
            < 1e-6
    );
    assert!((parse_inline_param_value("C", ParamUnit::Pan, -1.0, 1.0).expect("C")).abs() < 1e-6);
    assert!(
        (parse_inline_param_value("45%", ParamUnit::Percent, 0.0, 100.0).expect("45%") - 45.0)
            .abs()
            < 1e-6
    );
    assert!(
        (parse_inline_param_value("45%", ParamUnit::Percent, 0.0, 1.0).expect("45% unit") - 0.45)
            .abs()
            < 1e-6
    );

    let err_fmt = parse_inline_param_value("abc", ParamUnit::Decibel, -60.0, 6.0)
        .expect_err("must reject garbage");
    assert_eq!(err_fmt, InlineEditError::InvalidFormat);
    assert_eq!(err_fmt.chinese_message(), COPY_INLINE_EDIT_INVALID);

    let err_nan = parse_inline_param_value("NaN", ParamUnit::Decibel, -60.0, 6.0)
        .expect_err("must reject NaN");
    assert_eq!(err_nan, InlineEditError::NonFinite);

    let err_range = parse_inline_param_value("24 dB", ParamUnit::Decibel, -18.0, 18.0)
        .expect_err("must reject out of range");
    assert!(matches!(err_range, InlineEditError::OutOfRange { .. }));
    assert!(err_range.chinese_message().contains("超出允许范围"));
}

#[test]
fn fader_logarithmic_curve_roundtrip_resolution_and_diff_overlay() {
    let curve = FaderCurve::console_standard();
    for db in [
        -60.0_f64, -48.0, -36.0, -24.0, -18.0, -12.0, -6.0, -3.0, 0.0, 3.0, 6.0,
    ] {
        let norm = curve.db_to_norm(db);
        let back = curve.norm_to_db(norm);
        assert!(
            (back - db).abs() < 1e-6,
            "roundtrip mismatch at {db} dB: norm={norm}, back={back}"
        );
    }

    let resolution_around_unity = (curve.db_to_norm(0.0) - curve.db_to_norm(-6.0)) / 6.0;
    let resolution_near_floor = (curve.db_to_norm(-48.0) - curve.db_to_norm(-60.0)) / 12.0;
    assert!(resolution_around_unity > resolution_near_floor * 3.0);

    let custom_curve = FaderCurve::from_points(vec![
        FaderCurvePoint {
            db: -40.0,
            norm: 0.0,
        },
        FaderCurvePoint {
            db: 0.0,
            norm: 0.75,
        },
        FaderCurvePoint { db: 6.0, norm: 1.0 },
    ])
    .expect("custom injected curve");
    assert!((custom_curve.db_to_norm(0.0) - 0.75).abs() < 1e-6);

    assert!(matches!(
        FaderCurve::from_points(vec![
            FaderCurvePoint { db: 0.0, norm: 0.0 },
            FaderCurvePoint {
                db: -6.0,
                norm: 1.0
            },
        ]),
        Err(FaderError::NonMonotonicCurve)
    ));

    let spec = FaderSpec::new(
        10,
        "主推子",
        FADER_UNITY_DB,
        curve,
        STANDARD_FADER_TICKS.to_vec(),
        FADER_FINE_PRECISION_SCALE,
        200.0,
        88.0,
    )
    .expect("valid fader spec");
    let mut fader = FaderState::new(spec, -6.0).expect("fader state");
    fader.set_diff_overlay(Some(FaderDiffOverlay {
        before_db: -12.0,
        after_db: -6.0,
    }));

    let cmds_with_diff = build_fader_draw_commands(&fader, true, Vec2::new(88.0, 200.0));
    fader.set_diff_overlay(None);
    let cmds_without_diff = build_fader_draw_commands(&fader, true, Vec2::new(88.0, 200.0));
    assert!(cmds_with_diff.len() > cmds_without_diff.len());

    assert!(fader.apply_wheel(1.0, false));
    assert!((fader.gain_db - (-5.0)).abs() < 1e-6);
    assert!(fader.apply_wheel(1.0, true));
    assert!((fader.gain_db - (-4.9)).abs() < 1e-6);
    assert!(fader.double_click_reset());
    assert!((fader.gain_db - FADER_UNITY_DB).abs() < 1e-6);
    assert!(matches!(
        fader.set_db(f64::INFINITY),
        Err(FaderError::NonFiniteGain(_))
    ));
    assert_eq!(fader.spec.curve.min_db(), FADER_MIN_DB);
    assert_eq!(fader.spec.curve.max_db(), FADER_MAX_DB);
}

#[test]
fn led_meter_zones_peak_hold_falloff_rms_and_clip_reset() {
    let spec = LedMeterSpec::new(
        20,
        "立体声电平",
        MeterOrientation::Vertical,
        MeterChannelMode::Stereo,
        24,
        LED_METER_DEFAULT_FLOOR_DBFS,
        LED_METER_YELLOW_THRESHOLD_DBFS,
        LED_METER_RED_THRESHOLD_DBFS,
        LED_METER_CLIP_THRESHOLD_DBFS,
        1.0,
        20.0,
        0.5,
    )
    .expect("valid led meter spec");

    assert_eq!(spec.segment_zone(-18.0), LedSegmentZone::Green);
    assert_eq!(spec.segment_zone(-12.0), LedSegmentZone::Yellow);
    assert_eq!(spec.segment_zone(-6.0), LedSegmentZone::Yellow);
    assert_eq!(spec.segment_zone(-3.0), LedSegmentZone::Red);
    assert_eq!(spec.segment_zone(0.0), LedSegmentZone::Red);

    let mut meter = LedMeterState::new(spec);
    meter.update_stereo(1.05, 0.5, 0.4, 0.25, 0.016);
    assert!(meter.is_clipped());
    assert!(meter.left.clipped);
    assert!(!meter.right.clipped);
    assert!((meter.left.hold_dbfs - 0.0).abs() < 1e-4);
    assert!(meter.left.rms_dbfs.is_finite());

    meter.update_stereo(0.0, 0.0, 0.0, 0.0, 0.5);
    assert!((meter.left.hold_dbfs - 0.0).abs() < 1e-4);

    meter.update_stereo(0.0, 0.0, 0.0, 0.0, 1.0);
    assert!((meter.left.hold_dbfs - (-10.0)).abs() < 1e-3);

    assert!(meter.reset_clip());
    assert!(!meter.is_clipped());
    assert!(!meter.reset_clip());

    meter.update_stereo(f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, f32::NAN);
    assert!(!meter.is_clipped());

    let v_cmds = build_led_meter_draw_commands(&meter, true, Vec2::new(72.0, 196.0));
    assert!(v_cmds.len() >= 48);

    let h_spec = LedMeterSpec::new(
        21,
        "单声道电平",
        MeterOrientation::Horizontal,
        MeterChannelMode::Mono,
        20,
        -60.0,
        -12.0,
        -3.0,
        0.0,
        1.0,
        24.0,
        0.4,
    )
    .expect("horizontal mono spec");
    let mut h_meter = LedMeterState::new(h_spec);
    h_meter.update_mono(0.7, 0.35, 0.016);
    let h_cmds = build_led_meter_draw_commands(&h_meter, false, Vec2::new(220.0, 44.0));
    assert!(h_cmds.len() >= 22);

    assert!(matches!(
        LedMeterSpec::new(
            22,
            "错误",
            MeterOrientation::Vertical,
            MeterChannelMode::Mono,
            2,
            -60.0,
            -12.0,
            -3.0,
            0.0,
            1.0,
            24.0,
            0.4,
        ),
        Err(LedMeterError::InvalidSegmentCount(2))
    ));
}

#[test]
fn bypass_switch_toggles_focus_ring_and_accessible_copy() {
    let spec = BypassSwitchSpec::new(30, "均衡器电源", true, false);
    let mut sw = BypassSwitchState::new(spec, true);
    assert_eq!(sw.status_text(), COPY_BYPASS_ACTIVE);
    assert!(sw.accessible_name().contains(COPY_BYPASS_ACTIVE));

    let active_cmds = build_bypass_switch_draw_commands(&sw, true, Vec2::new(56.0, 36.0));
    sw.set_focused(true);
    let focused_cmds = build_bypass_switch_draw_commands(&sw, true, Vec2::new(56.0, 36.0));
    assert_eq!(focused_cmds.len(), active_cmds.len() + 1);

    let next_active = sw.toggle();
    assert!(!next_active);
    assert_eq!(sw.status_text(), COPY_BYPASS_BYPASSED);
    assert!(sw.accessible_name().contains(COPY_BYPASS_BYPASSED));

    let bypassed_cmds = build_bypass_switch_draw_commands(&sw, false, Vec2::new(56.0, 36.0));
    assert!(bypassed_cmds.len() < focused_cmds.len());

    assert!(sw.reset_to_default());
    assert!(sw.active);
}

#[test]
fn offscreen_runtime_renders_dark_light_hidpi_and_invalidates_on_mutations() {
    let viewports = [
        (1280.0_f32, 800.0_f32, 1.5_f32),
        (1024.0_f32, 720.0_f32, 1.5_f32),
    ];
    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for (w, h, scale) in viewports {
            let app = AudioWidgetsHarnessApp::new(theme, w, h, scale);
            let mut runtime = AppRuntime::new(app, Vec2::new(w, h));
            runtime.enable_debug_sanitizers(true);
            let frame0 = runtime.frame(0.0);
            assert!(frame0.primitives > 0);

            let mut state = AudioWidgetShowcaseState::new(theme).expect("showcase state");
            state.stereo_meter.update_stereo(1.1, 0.8, 0.5, 0.4, 0.016);
            assert!(state.stereo_meter.is_clipped());

            let rev0 = state.revision;
            assert!(
                apply_audio_widget_action(
                    &mut state,
                    &mut runtime,
                    AudioWidgetAction::KnobWheel {
                        widget_id: KEY_KNOB_PAN,
                        steps: 1.0,
                        shift_held: true,
                    },
                )
                .expect("fine pan wheel")
            );
            assert!(state.revision > rev0);

            assert!(
                apply_audio_widget_action(
                    &mut state,
                    &mut runtime,
                    AudioWidgetAction::CommitKnobInlineEdit {
                        widget_id: KEY_KNOB_CUTOFF,
                        raw_text: "2.4 kHz".to_string(),
                    },
                )
                .expect("commit 2.4 kHz")
            );
            assert!((state.cutoff_knob.value - 2400.0).abs() < 1e-4);

            let prior_eq = state.eq_gain_knob.value;
            let err = apply_audio_widget_action(
                &mut state,
                &mut runtime,
                AudioWidgetAction::CommitKnobInlineEdit {
                    widget_id: KEY_KNOB_EQ_GAIN,
                    raw_text: "invalid_val".to_string(),
                },
            )
            .expect_err("invalid inline edit must fail");
            assert!(matches!(
                err,
                AudioWidgetError::InlineEdit(InlineEditError::InvalidFormat)
            ));
            assert!((state.eq_gain_knob.value - prior_eq).abs() < 1e-9);
            assert!(state.eq_gain_knob.inline_editor.last_error.is_some());

            assert!(
                apply_audio_widget_action(
                    &mut state,
                    &mut runtime,
                    AudioWidgetAction::ResetFader {
                        widget_id: KEY_FADER_CHANNEL,
                    },
                )
                .expect("reset fader")
            );
            assert!((state.channel_fader.gain_db - FADER_UNITY_DB).abs() < 1e-9);

            assert!(
                apply_audio_widget_action(
                    &mut state,
                    &mut runtime,
                    AudioWidgetAction::ResetMeterClip {
                        widget_id: KEY_METER_STEREO,
                    },
                )
                .expect("reset meter clip")
            );
            assert!(!state.stereo_meter.is_clipped());

            assert!(
                apply_audio_widget_action(
                    &mut state,
                    &mut runtime,
                    AudioWidgetAction::ToggleBypass {
                        widget_id: KEY_BYPASS_MAIN,
                    },
                )
                .expect("toggle bypass")
            );
            assert!(!state.main_bypass.active);

            let frame1 = runtime.frame(0.016);
            assert!(frame1.primitives > 0);
        }
    }
}

#[test]
fn ui_copy_catalog_has_zero_internal_tokens() {
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "unbound-webview",
        concat!("Vul", "kan"),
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
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}

#[test]
fn knob_shift_mid_drag_reanchor_prevents_value_jump() {
    let spec = KnobSpec::new(
        40,
        "干湿比",
        ParamUnit::Percent,
        KnobMode::Unipolar,
        0.0,
        100.0,
        50.0,
        0.05,
        KNOB_FINE_PRECISION_SCALE,
        56.0,
    )
    .expect("valid mix knob");
    let mut knob = KnobState::new(spec, 50.0).expect("init mix knob");

    knob.begin_drag(200.0);
    assert!(knob.drag_to(160.0, false));
    let before_shift_on = knob.value;
    assert!((before_shift_on - 75.0).abs() < 1e-4);

    knob.drag_to(160.0, true);
    assert!((knob.value - before_shift_on).abs() < 1e-4);

    assert!(knob.drag_to(140.0, true));
    let after_fine = knob.value;
    assert!((after_fine - (before_shift_on + 1.25)).abs() < 1e-4);

    knob.drag_to(140.0, false);
    assert!((knob.value - after_fine).abs() < 1e-4);

    assert!(knob.drag_to(124.0, false));
    assert!((knob.value - (after_fine + 10.0)).abs() < 1e-4);
    knob.end_drag();
}

#[test]
fn fader_shift_mid_drag_reanchor_prevents_gain_jump() {
    let spec = FaderSpec::new(
        41,
        "通道推子",
        FADER_UNITY_DB,
        FaderCurve::console_standard(),
        STANDARD_FADER_TICKS.to_vec(),
        FADER_FINE_PRECISION_SCALE,
        196.0,
        88.0,
    )
    .expect("valid fader");
    let mut fader = FaderState::new(spec, -12.0).expect("init fader");

    fader.begin_drag(200.0);
    assert!(fader.drag_to(170.0, false));
    let before_shift_on = fader.gain_db;

    fader.drag_to(170.0, true);
    assert!((fader.gain_db - before_shift_on).abs() < 1e-4);

    assert!(fader.drag_to(150.0, true));
    let after_fine = fader.gain_db;
    assert!(after_fine > before_shift_on);

    fader.drag_to(150.0, false);
    assert!((fader.gain_db - after_fine).abs() < 1e-4);
    fader.end_drag();
}

#[test]
fn bipolar_knob_and_fader_magnetic_detent_snaps_and_bypasses_on_shift() {
    let pan_spec = KnobSpec::new(
        42,
        "声像",
        ParamUnit::Pan,
        KnobMode::Bipolar { center_value: 0.0 },
        -1.0,
        1.0,
        0.0,
        0.05,
        KNOB_FINE_PRECISION_SCALE,
        56.0,
    )
    .expect("valid pan");
    let mut pan = KnobState::new(pan_spec, -0.25).expect("init pan");
    pan.begin_drag(100.0);
    pan.drag_to(82.0, false);
    assert!(pan.interaction.detent_snapped);
    assert!(pan.value.abs() < 1e-9);

    pan.drag_to(82.0, true);
    assert!(pan.drag_to(70.0, true));
    assert!(!pan.interaction.detent_snapped);
    assert!(pan.value > 0.0);
    pan.end_drag();

    let fader_spec = FaderSpec::new(
        43,
        "通道推子",
        FADER_UNITY_DB,
        FaderCurve::console_standard(),
        STANDARD_FADER_TICKS.to_vec(),
        FADER_FINE_PRECISION_SCALE,
        196.0,
        88.0,
    )
    .expect("valid fader");
    let mut fader = FaderState::new(fader_spec, -3.0).expect("init fader");
    let travel_px = 196.0 - 28.0;
    let delta_to_unity_px = ((fader.spec.curve.db_to_norm(0.0) - fader.norm()) * travel_px) as f32;
    fader.begin_drag(150.0);
    fader.drag_to(150.0 - delta_to_unity_px + 2.0, false);
    assert!(fader.detent_snapped);
    assert!((fader.gain_db - 0.0).abs() < 1e-9);

    fader.drag_to(150.0 - delta_to_unity_px + 2.0, true);
    assert!(fader.drag_to(150.0 - delta_to_unity_px - 8.0, true));
    assert!(!fader.detent_snapped);
    assert!(fader.gain_db > 0.0);
    fader.end_drag();
}

#[test]
fn fader_inline_edit_and_double_click_cap_or_slot_reset() {
    let spec = FaderSpec::new(
        44,
        "通道推子",
        FADER_UNITY_DB,
        FaderCurve::console_standard(),
        STANDARD_FADER_TICKS.to_vec(),
        FADER_FINE_PRECISION_SCALE,
        196.0,
        88.0,
    )
    .expect("valid fader");
    let mut fader = FaderState::new(spec, -3.0).expect("init fader");
    let canvas_size = Vec2::new(88.0, 196.0);

    fader.open_inline_edit();
    assert!(fader.inline_editor.active);
    let parsed = fader.commit_inline_edit("-6.5 dB").expect("valid db");
    assert!((parsed - (-6.5)).abs() < 1e-6);
    assert!((fader.gain_db - (-6.5)).abs() < 1e-6);
    assert!(!fader.inline_editor.active);

    let err = fader
        .commit_inline_edit("bad_db")
        .expect_err("invalid db rejected");
    assert_eq!(err, InlineEditError::InvalidFormat);
    assert!((fader.gain_db - (-6.5)).abs() < 1e-6);

    let cap = fader.cap_rect_for_canvas(canvas_size);
    let cap_center = Vec2::new(
        cap.origin.x + cap.size.x * 0.5,
        cap.origin.y + cap.size.y * 0.5,
    );
    assert!(fader.double_click_track_at(cap_center, canvas_size));
    assert!((fader.gain_db - 0.0).abs() < 1e-6);

    fader.set_db(-12.0).expect("set -12");
    let slot = fader.track_slot_rect_for_canvas(canvas_size);
    let slot_point = Vec2::new(slot.origin.x + slot.size.x * 0.5, slot.origin.y + 8.0);
    assert!(fader.double_click_track_at(slot_point, canvas_size));
    assert!((fader.gain_db - 0.0).abs() < 1e-6);

    fader.set_db(-12.0).expect("set -12 again");
    assert!(!fader.double_click_track_at(Vec2::new(2.0, 2.0), canvas_size));
    assert!((fader.gain_db - (-12.0)).abs() < 1e-6);
}

#[test]
fn knob_modulation_outer_arc_and_keyboard_stepping() {
    let spec = KnobSpec::new(
        45,
        "截止频率",
        ParamUnit::Hertz,
        KnobMode::Unipolar,
        20.0,
        20_000.0,
        1_000.0,
        0.05,
        KNOB_FINE_PRECISION_SCALE,
        56.0,
    )
    .expect("valid cutoff");
    let mut knob = KnobState::new(spec, 5_000.0).expect("init cutoff");

    let base_polylines = build_knob_draw_commands(&knob, true, Vec2::new(68.0, 68.0))
        .iter()
        .filter(|c| matches!(c, Draw2dCommand::Polyline { .. }))
        .count();
    assert_eq!(base_polylines, 2);

    knob.set_modulation_arc(Some(KnobModulationArc {
        amount_norm: 0.2,
        kind: KnobModulationKind::Modulation,
    }));
    let mod_polylines = build_knob_draw_commands(&knob, true, Vec2::new(68.0, 68.0))
        .iter()
        .filter(|c| matches!(c, Draw2dCommand::Polyline { .. }))
        .count();
    assert_eq!(mod_polylines, 3);

    knob.set_modulation_arc(Some(KnobModulationArc {
        amount_norm: -0.15,
        kind: KnobModulationKind::Automation,
    }));
    let auto_polylines = build_knob_draw_commands(&knob, false, Vec2::new(68.0, 68.0))
        .iter()
        .filter(|c| matches!(c, Draw2dCommand::Polyline { .. }))
        .count();
    assert_eq!(auto_polylines, 3);

    let start_val = knob.value;
    assert!(knob.apply_key(KnobKeyCommand::StepUp, false));
    let coarse_step = knob.value - start_val;
    assert!(knob.apply_key(KnobKeyCommand::StepDown, false));
    assert!((knob.value - start_val).abs() < 1e-4);

    assert!(knob.apply_key(KnobKeyCommand::StepUp, true));
    let fine_step = knob.value - start_val;
    assert!((coarse_step / fine_step - 10.0).abs() < 1e-4);

    assert!(knob.apply_key(KnobKeyCommand::Reset, false));
    assert!((knob.value - 1_000.0).abs() < 1e-6);
}

#[test]
fn led_meter_iec_log_scale_and_clickable_clip_lamp() {
    let spec = LedMeterSpec::new(
        46,
        "立体声电平",
        MeterOrientation::Vertical,
        MeterChannelMode::Stereo,
        24,
        LED_METER_DEFAULT_FLOOR_DBFS,
        LED_METER_YELLOW_THRESHOLD_DBFS,
        LED_METER_RED_THRESHOLD_DBFS,
        LED_METER_CLIP_THRESHOLD_DBFS,
        1.0,
        24.0,
        0.35,
    )
    .expect("valid iec meter");

    assert!((spec.dbfs_to_norm(-60.0) - 0.0).abs() < 1e-5);
    assert!((spec.dbfs_to_norm(-24.0) - 0.35).abs() < 1e-5);
    assert!((spec.dbfs_to_norm(-12.0) - 0.65).abs() < 1e-5);
    assert!((spec.dbfs_to_norm(-6.0) - 0.825).abs() < 1e-5);
    assert!((spec.dbfs_to_norm(0.0) - 1.0).abs() < 1e-5);

    for db in [-60.0_f32, -36.0, -24.0, -18.0, -12.0, -6.0, -3.0, 0.0] {
        let norm = spec.dbfs_to_norm(db);
        let back = spec.norm_to_dbfs(norm);
        assert!((back - db).abs() < 1e-3);
    }

    let high_density = (spec.dbfs_to_norm(0.0) - spec.dbfs_to_norm(-6.0)) / 6.0;
    let low_density = (spec.dbfs_to_norm(-24.0) - spec.dbfs_to_norm(-60.0)) / 36.0;
    assert!(high_density > low_density * 2.5);

    let mut meter = LedMeterState::new(spec);
    let canvas_size = Vec2::new(62.0, 156.0);
    meter.update_stereo(1.08, 0.5, 0.4, 0.3, 0.016);
    assert!(meter.is_clipped());

    assert!(!meter.click_at(Vec2::new(30.0, 100.0), canvas_size));
    assert!(meter.is_clipped());

    let lamp = clip_lamp_rect(&meter.spec, canvas_size);
    let lamp_center = Vec2::new(
        lamp.origin.x + lamp.size.x * 0.5,
        lamp.origin.y + lamp.size.y * 0.5,
    );
    assert!(meter.click_at(lamp_center, canvas_size));
    assert!(!meter.is_clipped());
}

#[test]
fn value_bubble_model_and_bounds_stay_within_viewport() {
    let spec = KnobSpec::new(
        47,
        "均衡增益",
        ParamUnit::Decibel,
        KnobMode::Bipolar { center_value: 0.0 },
        -18.0,
        18.0,
        0.0,
        0.05,
        KNOB_FINE_PRECISION_SCALE,
        56.0,
    )
    .expect("valid eq");
    let mut knob = KnobState::new(spec, 3.0).expect("init eq");
    assert!(!knob.value_bubble().visible);

    knob.interaction.hovered = true;
    let hover_bubble = knob.value_bubble();
    assert!(hover_bubble.visible);
    assert!((hover_bubble.bubble_size().x - VALUE_BUBBLE_WIDTH_PX).abs() < 1e-4);
    assert!(hover_bubble.delta_text.contains('Δ'));

    knob.begin_drag(100.0);
    knob.drag_to(90.0, true);
    let fine_bubble = knob.value_bubble();
    assert!(fine_bubble.fine_mode);
    assert!((fine_bubble.bubble_size().x - VALUE_BUBBLE_FINE_WIDTH_PX).abs() < 1e-4);
    assert!(fine_bubble.accessible_summary().contains("精调 ×0.1"));

    let cmds = build_value_bubble_draw_commands(&fine_bubble, true, fine_bubble.bubble_size());
    assert!(cmds.len() >= 6);

    let viewport = unbound_ui::math::Rect::new(0.0, 0.0, 320.0, 240.0);
    let top_edge_anchor = unbound_ui::math::Rect::new(260.0, 2.0, 60.0, 48.0);
    let bounds = compute_value_bubble_bounds(top_edge_anchor, viewport, fine_bubble.bubble_size());
    assert!(bounds.origin.x >= 4.0);
    assert!(bounds.origin.x + bounds.size.x <= viewport.size.x);
    assert!(bounds.origin.y >= 4.0);
    assert!(bounds.origin.y + bounds.size.y <= viewport.size.y);
}
