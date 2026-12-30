use std::f64::consts::PI;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::automation_pro::{
    AutomationDrawTool, AutomationProAction, AutomationProNavKey, AutomationProViewportMetrics,
    AutomationProWorkbenchState, KEY_AUTO_PRO_CANVAS, KEY_AUTO_PRO_FOLLOW_CLIP_BTN,
    KEY_AUTO_PRO_ROOT, KEY_AUTO_PRO_STAMP_APPLY_BTN, KEY_AUTO_PRO_SUBLANE_LIST,
    KEY_AUTO_PRO_TOOLBAR, UI_COPY_CATALOG, build_automation_pro_canvas_commands,
    build_automation_pro_workbench,
};
use unbound_daw_core::automation::AutomationTarget;
use unbound_daw_core::automation_pro::{
    BeatDivision, BezierControlPoints, FollowClipEdit, FollowClipMode, FreehandStrokeSample,
    LfoStampConfig, MultiLaneStack, MultiLaneSubtrack, ProAutomationLane, ProAutomationPoint,
    ProCurveKind, RangeTransformOp, RhythmModifier, StampFadeEnvelope, StampWaveform,
    ThinningConfig, TimeStretchAnchor, ValueBounds, apply_follow_clip_edit, cycle_ticks,
    evaluate_lane_at_tick, evaluate_pro_curve, preview_range_transform, sample_pro_curve_segment,
    stamp_into_lane, stamp_lfo_waveform, thin_freehand_stroke,
};
use unbound_daw_core::id::{AutomationLaneId, TrackId};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, PPQ, Tick, TickRange, TimeSignature};
use unbound_ui::math::Rect;
use unbound_ui::theme::ThemeKind;

struct AutomationProTestApp {
    state: AutomationProWorkbenchState,
    metrics: AutomationProViewportMetrics,
}

impl AutomationProTestApp {
    fn new(theme: ThemeKind, width: f32, height: f32) -> Self {
        let mut state = AutomationProWorkbenchState::new(theme);
        let _ = state.apply_action(AutomationProAction::PreviewTransform(
            RangeTransformOp::Tilt {
                start_delta: -0.06,
                end_delta: 0.14,
            },
        ));
        Self {
            state,
            metrics: AutomationProViewportMetrics::from_viewport(width, height, 1.0),
        }
    }
}

impl Application for AutomationProTestApp {
    type State = AutomationProWorkbenchState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<AutomationProAction>(ctx)
            && state.apply_action(action).is_ok()
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_automation_pro_workbench(state, self.metrics, builder);
    }
}

#[test]
fn freehand_200_point_stroke_rdp_thinning_meets_compression_and_error_bounds() {
    let sample_count = 200usize;
    let total_ticks = PPQ * 4 * 2;
    let samples: Vec<FreehandStrokeSample> = (0..sample_count)
        .map(|i| {
            let p = i as f64 / (sample_count - 1) as f64;
            let tick = Tick::new((p * total_ticks as f64).round() as u64);
            let value = 0.5 + 0.35 * (p * PI * 2.0).sin() + 0.08 * (p * PI).cos();
            FreehandStrokeSample { tick, value }
        })
        .collect();

    let cfg = ThinningConfig::new(0.015, 0, ValueBounds::NORMALIZED).expect("valid config");
    let report = thin_freehand_stroke(&samples, cfg).expect("thin stroke");

    assert_eq!(report.original_count, 200);
    assert!(
        report.compression_ratio >= 0.70,
        "expected >= 70% compression, got {:.2}% ({} -> {})",
        report.compression_ratio * 100.0,
        report.original_count,
        report.simplified_count
    );
    assert!(
        report.max_vertical_error <= 0.015,
        "expected max vertical error <= 1.5%, got {:.4}",
        report.max_vertical_error
    );
    for pair in report.points.windows(2) {
        assert!(pair[0].tick < pair[1].tick);
        assert!(pair[0].value.is_finite());
    }
}

#[test]
fn cubic_bezier_s_curve_and_core_lane_round_trip_preserve_curves() {
    let bezier = ProCurveKind::CubicBezier(BezierControlPoints::EASE_IN_OUT);
    let scurve = ProCurveKind::SCurve { steepness: 0.6 };

    let bez_samples = sample_pro_curve_segment(Tick::new(0), 0.0, Tick::new(PPQ), 1.0, bezier, 17)
        .expect("bezier samples");
    assert_eq!(bez_samples.len(), 17);
    assert!((bez_samples[0].1 - 0.0).abs() < 1e-9);
    assert!((bez_samples[16].1 - 1.0).abs() < 1e-9);
    assert!((bez_samples[8].1 - 0.5).abs() < 0.05);

    let sc_mid = evaluate_pro_curve(0.0, 1.0, 0.5, scurve);
    assert!((sc_mid - 0.5).abs() < 1e-6);
    assert!(evaluate_pro_curve(0.0, 1.0, 0.25, scurve) < 0.25);
    assert!(evaluate_pro_curve(0.0, 1.0, 0.75, scurve) > 0.75);

    let lane = ProAutomationLane::new(
        AutomationLaneId::new(42),
        AutomationTarget::TrackGainDb {
            track_id: TrackId::new(1),
        },
        ValueBounds::GAIN_DB,
        vec![
            ProAutomationPoint {
                tick: Tick::new(0),
                value: -12.0,
                curve: bezier,
            },
            ProAutomationPoint {
                tick: Tick::new(PPQ * 2),
                value: 0.0,
                curve: scurve,
            },
            ProAutomationPoint {
                tick: Tick::new(PPQ * 4),
                value: -6.0,
                curve: ProCurveKind::Step,
            },
        ],
    );

    let core_lane = lane.to_core_lane(100).expect("convert to core lane");
    let round_tripped = ProAutomationLane::from_core_lane(&core_lane, ValueBounds::GAIN_DB);
    assert_eq!(round_tripped.points.len(), 3);
    assert_eq!(round_tripped.points[0].curve, bezier);
    assert_eq!(round_tripped.points[1].curve, scurve);
    assert_eq!(round_tripped.points[2].curve, ProCurveKind::Step);
}

#[test]
fn all_six_lfo_waveforms_align_to_beat_grid_across_bpms_and_time_signatures() {
    let bpms = [90_000_u32, 128_000, 174_000];
    let sigs = [
        TimeSignature::new(4, BeatUnit::Quarter).expect("4/4"),
        TimeSignature::new(3, BeatUnit::Quarter).expect("3/4"),
        TimeSignature::new(6, BeatUnit::Eighth).expect("6/8"),
    ];
    let range = TickRange::new(Tick::new(PPQ * 4), Tick::new(PPQ * 4 * 3)).expect("range");
    let fade = StampFadeEnvelope::new(0.2, 0.2).expect("fade");

    for &bpm_raw in &bpms {
        let bpm = BpmMilli::new(bpm_raw).expect("bpm");
        for &sig in &sigs {
            for &wf in &StampWaveform::ALL {
                for &div in &BeatDivision::ALL {
                    for &rhythm in &RhythmModifier::ALL {
                        let cfg = LfoStampConfig {
                            waveform: wf,
                            range,
                            bpm_milli: bpm,
                            time_signature: sig,
                            division: div,
                            rhythm,
                            phase_turns: 0.0,
                            depth: 0.9,
                            center_offset: 0.5,
                            fade,
                            bounds: ValueBounds::NORMALIZED,
                            subdivisions_per_cycle: 8,
                        };
                        let pts = stamp_lfo_waveform(&cfg).expect("stamp waveform");
                        assert!(pts.len() >= 2);
                        assert_eq!(pts[0].tick, range.start());
                        assert_eq!(pts.last().expect("last").tick, range.end());
                        assert!((pts[0].value - 0.5).abs() < 1e-6);
                        assert!((pts.last().expect("last").value - 0.5).abs() < 1e-6);

                        let period = cycle_ticks(div, rhythm, sig);
                        let expected_cycle_tick = range.start().get() + period;
                        if expected_cycle_tick <= range.end().get() {
                            assert!(
                                pts.iter().any(|p| p.tick.get() == expected_cycle_tick),
                                "missing grid-aligned tick {expected_cycle_tick} for {wf:?} {div:?} {rhythm:?}"
                            );
                        }

                        for pair in pts.windows(2) {
                            assert!(pair[0].tick < pair[1].tick);
                            assert!(ValueBounds::NORMALIZED.contains(pair[0].value));
                            assert!(ValueBounds::NORMALIZED.contains(pair[1].value));
                        }
                    }
                }
            }
        }
    }

    let existing = vec![
        ProAutomationPoint {
            tick: Tick::new(0),
            value: 0.2,
            curve: ProCurveKind::Linear,
        },
        ProAutomationPoint {
            tick: Tick::new(PPQ * 16),
            value: 0.8,
            curve: ProCurveKind::Linear,
        },
    ];
    let pump_cfg = LfoStampConfig {
        waveform: StampWaveform::SidechainPump,
        range,
        bpm_milli: BpmMilli::new(128_000).expect("128 bpm"),
        time_signature: sigs[0],
        division: BeatDivision::Quarter,
        rhythm: RhythmModifier::Straight,
        phase_turns: 0.0,
        depth: 1.0,
        center_offset: 0.5,
        fade: StampFadeEnvelope::NONE,
        bounds: ValueBounds::NORMALIZED,
        subdivisions_per_cycle: 8,
    };
    let merged = stamp_into_lane(&existing, &pump_cfg).expect("stamp into lane");
    assert_eq!(merged[0].tick, Tick::new(0));
    assert_eq!(merged.last().expect("last").tick, Tick::new(PPQ * 16));
    let at_beat = evaluate_lane_at_tick(&merged, range.start()).expect("beat start");
    assert!(at_beat < 0.05);
}

#[test]
fn range_transform_box_all_six_ops_deterministic_and_clamped() {
    let bounds = ValueBounds::NORMALIZED;
    let range = TickRange::new(Tick::new(PPQ), Tick::new(PPQ * 5)).expect("range");
    let base = vec![
        ProAutomationPoint {
            tick: Tick::new(0),
            value: 0.3,
            curve: ProCurveKind::Linear,
        },
        ProAutomationPoint {
            tick: Tick::new(PPQ),
            value: 0.2,
            curve: ProCurveKind::Linear,
        },
        ProAutomationPoint {
            tick: Tick::new(PPQ * 2),
            value: 0.4,
            curve: ProCurveKind::Linear,
        },
        ProAutomationPoint {
            tick: Tick::new(PPQ * 3),
            value: 0.6,
            curve: ProCurveKind::Linear,
        },
        ProAutomationPoint {
            tick: Tick::new(PPQ * 5),
            value: 0.9,
            curve: ProCurveKind::Linear,
        },
        ProAutomationPoint {
            tick: Tick::new(PPQ * 8),
            value: 0.5,
            curve: ProCurveKind::Linear,
        },
    ];

    let trim = preview_range_transform(
        &base,
        range,
        RangeTransformOp::Trim { delta_value: 0.3 },
        bounds,
    )
    .expect("trim");
    assert_eq!(trim.affected_count, 4);
    assert_eq!(trim.clamped_count, 1);
    assert!((trim.transformed[0].value - 0.3).abs() < 1e-9);
    assert!((trim.transformed[1].value - 0.5).abs() < 1e-9);
    assert!((trim.transformed[4].value - 1.0).abs() < 1e-9);

    let scale = preview_range_transform(
        &base,
        range,
        RangeTransformOp::VerticalScale {
            factor: 0.5,
            pivot_value: 0.5,
        },
        bounds,
    )
    .expect("scale");
    assert!((scale.transformed[1].value - 0.35).abs() < 1e-9);
    assert!((scale.transformed[4].value - 0.7).abs() < 1e-9);

    let tilt = preview_range_transform(
        &base,
        range,
        RangeTransformOp::Tilt {
            start_delta: -0.1,
            end_delta: 0.1,
        },
        bounds,
    )
    .expect("tilt");
    assert!((tilt.transformed[1].value - 0.1).abs() < 1e-9);
    assert!((tilt.transformed[3].value - 0.6).abs() < 1e-9);
    assert!((tilt.transformed[4].value - 1.0).abs() < 1e-9);

    let stretch = preview_range_transform(
        &base,
        range,
        RangeTransformOp::TimeStretch {
            ratio: 0.5,
            anchor: TimeStretchAnchor::Start,
        },
        bounds,
    )
    .expect("stretch");
    assert_eq!(stretch.transformed[1].tick, Tick::new(PPQ));
    assert_eq!(stretch.transformed[4].tick, Tick::new(PPQ * 3));

    let flip = preview_range_transform(
        &base,
        range,
        RangeTransformOp::VerticalFlip { pivot_value: None },
        bounds,
    )
    .expect("flip");
    assert!((flip.transformed[1].value - 0.8).abs() < 1e-9);
    assert!((flip.transformed[4].value - 0.1).abs() < 1e-9);

    let collinear = vec![
        ProAutomationPoint {
            tick: Tick::new(PPQ),
            value: 0.2,
            curve: ProCurveKind::Linear,
        },
        ProAutomationPoint {
            tick: Tick::new(PPQ * 2),
            value: 0.4,
            curve: ProCurveKind::Linear,
        },
        ProAutomationPoint {
            tick: Tick::new(PPQ * 3),
            value: 0.6,
            curve: ProCurveKind::Linear,
        },
        ProAutomationPoint {
            tick: Tick::new(PPQ * 4),
            value: 0.8,
            curve: ProCurveKind::Linear,
        },
    ];
    let prune = preview_range_transform(
        &collinear,
        range,
        RangeTransformOp::PruneRedundant { tolerance: 0.005 },
        bounds,
    )
    .expect("prune");
    assert_eq!(prune.pruned_count, 2);
    assert_eq!(prune.transformed.len(), 2);

    let db_pts = vec![ProAutomationPoint {
        tick: Tick::new(PPQ * 2),
        value: 8.0,
        curve: ProCurveKind::Linear,
    }];
    let db_trim = preview_range_transform(
        &db_pts,
        range,
        RangeTransformOp::Trim { delta_value: 10.0 },
        ValueBounds::GAIN_DB,
    )
    .expect("db clamp");
    assert!((db_trim.transformed[0].value - 12.0).abs() < 1e-9);
    assert_eq!(db_trim.clamped_count, 1);
}

#[test]
fn follow_clip_move_copy_delete_preserves_interior_and_boundary_anchors() {
    let bounds = ValueBounds::NORMALIZED;
    let clip_src = TickRange::new(Tick::new(PPQ * 2), Tick::new(PPQ * 6)).expect("clip src");
    let points = vec![
        ProAutomationPoint {
            tick: Tick::new(0),
            value: 0.1,
            curve: ProCurveKind::Linear,
        },
        ProAutomationPoint {
            tick: Tick::new(PPQ * 4),
            value: 0.9,
            curve: ProCurveKind::Linear,
        },
        ProAutomationPoint {
            tick: Tick::new(PPQ * 8),
            value: 0.1,
            curve: ProCurveKind::Linear,
        },
    ];

    let disabled = apply_follow_clip_edit(
        &points,
        FollowClipEdit::Move {
            source: clip_src,
            target_start: Tick::new(PPQ * 10),
        },
        FollowClipMode::Disabled,
        bounds,
    )
    .expect("disabled follow");
    assert_eq!(disabled.points, points);
    assert_eq!(disabled.moved_or_copied_count, 0);

    let moved = apply_follow_clip_edit(
        &points,
        FollowClipEdit::Move {
            source: clip_src,
            target_start: Tick::new(PPQ * 10),
        },
        FollowClipMode::Enabled,
        bounds,
    )
    .expect("move clip");
    assert!(moved.boundary_anchors_inserted >= 2);
    let moved_peak = evaluate_lane_at_tick(&moved.points, Tick::new(PPQ * 12)).expect("moved peak");
    assert!((moved_peak - 0.9).abs() < 1e-6);

    let copied = apply_follow_clip_edit(
        &points,
        FollowClipEdit::Copy {
            source: clip_src,
            target_start: Tick::new(PPQ * 10),
        },
        FollowClipMode::Enabled,
        bounds,
    )
    .expect("copy clip");
    let orig_peak = evaluate_lane_at_tick(&copied.points, Tick::new(PPQ * 4)).expect("orig peak");
    let copy_peak = evaluate_lane_at_tick(&copied.points, Tick::new(PPQ * 12)).expect("copy peak");
    assert!((orig_peak - 0.9).abs() < 1e-6);
    assert!((copy_peak - 0.9).abs() < 1e-6);

    let deleted = apply_follow_clip_edit(
        &points,
        FollowClipEdit::Delete { source: clip_src },
        FollowClipMode::Enabled,
        bounds,
    )
    .expect("delete clip");
    assert!(deleted.boundary_anchors_inserted >= 2);
    assert!(
        !deleted
            .points
            .iter()
            .any(|p| p.tick.get() > clip_src.start().get() && p.tick.get() < clip_src.end().get())
    );
    let start_anchor =
        evaluate_lane_at_tick(&deleted.points, clip_src.start()).expect("start anchor");
    assert!((start_anchor - 0.5).abs() < 1e-6);

    let mut stack = MultiLaneStack::new(true);
    stack
        .add_subtrack(MultiLaneSubtrack {
            lane_id: AutomationLaneId::new(1),
            target: AutomationTarget::TrackGainDb {
                track_id: TrackId::new(1),
            },
            display_name: "音量".to_string(),
            color_index: 0,
            height_px: 72.0,
            visible: true,
            follow_clip: FollowClipMode::Enabled,
            bounds,
            points: points.clone(),
        })
        .expect("add subtrack");
    let affected = stack
        .apply_follow_clip_to_all(FollowClipEdit::Copy {
            source: clip_src,
            target_start: Tick::new(PPQ * 10),
        })
        .expect("apply to stack");
    assert!(affected >= 3);
}

#[test]
fn workbench_ui_dual_theme_accessibility_and_chinese_copy() {
    for copy in UI_COPY_CATALOG {
        assert!(!copy.trim().is_empty());
        assert!(
            copy.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "UI copy must contain natural Chinese: {copy}"
        );
    }

    let mut state = AutomationProWorkbenchState::new(ThemeKind::Dark);
    state
        .apply_action(AutomationProAction::HandleNavKey(
            AutomationProNavKey::NextTool,
        ))
        .expect("next tool");
    assert_eq!(state.active_tool, AutomationDrawTool::RangeTransform);

    state
        .apply_action(AutomationProAction::HandleNavKey(
            AutomationProNavKey::NudgeUp,
        ))
        .expect("nudge preview");
    assert!(state.transform_preview.is_some());

    state
        .apply_action(AutomationProAction::HandleNavKey(
            AutomationProNavKey::CommitPreview,
        ))
        .expect("commit preview");
    assert!(state.transform_preview.is_none());

    state
        .apply_action(AutomationProAction::ApplyWaveStamp)
        .expect("stamp waveform");
    let cmds = build_automation_pro_canvas_commands(&state, 800.0, 320.0);
    assert!(cmds.len() > 16);

    let capture_dir = std::env::var_os("AUTO_PRO_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        ("dark_1280x760", 1280u32, 760u32, ThemeKind::Dark),
        ("light_1280x760", 1280u32, 760u32, ThemeKind::Light),
    ];
    let mut dark_img = None;
    for (name, w, h, theme) in cases {
        let app = AutomationProTestApp::new(theme, w as f32, h as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render frame");

        for key in [
            KEY_AUTO_PRO_ROOT,
            KEY_AUTO_PRO_TOOLBAR,
            KEY_AUTO_PRO_FOLLOW_CLIP_BTN,
            KEY_AUTO_PRO_STAMP_APPLY_BTN,
            KEY_AUTO_PRO_SUBLANE_LIST,
            KEY_AUTO_PRO_CANVAS,
        ] {
            let rect = harness
                .runtime_mut()
                .widget_rect(key)
                .expect("expected widget rect");
            assert!(rect.size.x > 0.0 && rect.size.y > 0.0);
        }

        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save screenshot png");
        }

        if theme == ThemeKind::Dark {
            dark_img = Some(img);
        } else if let Some(prev_dark) = &dark_img {
            assert!(img.diff_region_ratio(prev_dark, full_rect, 4) > 0.01);
        }
    }
}
