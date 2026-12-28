use unbound_daw::bridge::UiEngineBridge;
use unbound_daw::views::tempo_track::{
    TEMPO_TRACK_DEFAULT_HEIGHT_PX, TEMPO_TRACK_MAX_BPM_MILLI, TEMPO_TRACK_MIN_BPM_MILLI,
    TEMPO_TRACK_NARROW_HEIGHT_PX, TempoPointDragPreview, TempoTrackAction, TempoTrackViewState,
    bpm_to_y, build_clip_stretch_action, build_tempo_curve_op, build_tempo_remove_op,
    build_tempo_track_draw_commands, build_tempo_upsert_op, build_time_signature_remove_op,
    build_time_signature_upsert_op, clamp_bpm_milli, dispatch_tempo_track_action,
    effective_lane_height_px, format_time_signature_badge, hit_test_tempo_point,
    hit_test_time_signature_marker, lane_x_to_tick, parse_bpm_input_milli, stretch_mode_label,
    tempo_curve_label, tick_to_lane_x, y_to_bpm_milli,
};
use unbound_daw_core::bus::Actor;
use unbound_daw_core::id::{ClipId, TrackId};
use unbound_daw_core::tempo_map::{
    AudioStretchMode, StretchRatioMilli, TempoCurve, TempoMap, TempoPoint, TimeSignaturePoint,
};
use unbound_daw_core::tempo_ops::{
    TIME_SIGNATURE_ALLOWED_DENOMINATORS, TempoWriteOp, TimeSignatureWriteOp,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, PPQ, Tick, TimeSignature};
use unbound_daw_dsp::build_demo_project;
use unbound_ui::math::Vec2;
use unbound_ui::widgets::Draw2dCommand;

use super::helpers::{RecordingTempoBridge, sample_export_summary};

#[test]
fn tempo_track_geometry_ops_hit_test_and_bridge_dispatch_work_deterministically() {
    assert_eq!(clamp_bpm_milli(5_000).get(), TEMPO_TRACK_MIN_BPM_MILLI);
    assert_eq!(clamp_bpm_milli(999_000).get(), TEMPO_TRACK_MAX_BPM_MILLI);
    assert_eq!(
        parse_bpm_input_milli("10.0").map(BpmMilli::get),
        Some(20_000)
    );
    assert_eq!(
        parse_bpm_input_milli("420.5").map(BpmMilli::get),
        Some(300_000)
    );
    assert_eq!(
        parse_bpm_input_milli("128.5").map(BpmMilli::get),
        Some(128_500)
    );
    assert_eq!(parse_bpm_input_milli(""), None);
    assert_eq!(parse_bpm_input_milli("abc"), None);

    let y_high = bpm_to_y(240.0, 100.0);
    let y_low = bpm_to_y(60.0, 100.0);
    assert!(y_high < y_low);
    let roundtrip = y_to_bpm_milli(bpm_to_y(135.0, 100.0), 100.0);
    assert!((roundtrip.get() as i32 - 135_000).abs() <= 500);

    let x = tick_to_lane_x(PPQ * 4, 0, 0.05);
    assert_eq!(lane_x_to_tick(x, 0, 0.05), Tick::new(PPQ * 4));

    assert_eq!(build_tempo_remove_op(Tick::ZERO), None);
    assert_eq!(
        build_tempo_remove_op(Tick::new(PPQ * 4)),
        Some(TempoWriteOp::RemovePoint {
            tick: Tick::new(PPQ * 4)
        })
    );
    assert_eq!(
        build_tempo_upsert_op(Tick::new(PPQ * 2), 999_999, TempoCurve::Linear),
        TempoWriteOp::UpsertPoint {
            tick: Tick::new(PPQ * 2),
            bpm_milli: clamp_bpm_milli(TEMPO_TRACK_MAX_BPM_MILLI),
            curve: TempoCurve::Linear,
        }
    );
    assert_eq!(
        build_tempo_curve_op(Tick::ZERO, TempoCurve::Linear),
        TempoWriteOp::SetCurve {
            tick: Tick::ZERO,
            curve: TempoCurve::Linear
        }
    );

    assert_eq!(build_time_signature_upsert_op(0, 4, 4), None);
    assert_eq!(build_time_signature_upsert_op(2, 0, 4), None);
    assert_eq!(build_time_signature_upsert_op(2, 33, 4), None);
    assert_eq!(build_time_signature_upsert_op(2, 4, 3), None);
    assert_eq!(build_time_signature_remove_op(Tick::ZERO), None);
    assert_eq!(
        build_time_signature_remove_op(Tick::new(PPQ * 4)),
        Some(TimeSignatureWriteOp::RemovePoint {
            tick: Tick::new(PPQ * 4)
        })
    );
    for denom in TIME_SIGNATURE_ALLOWED_DENOMINATORS {
        let op = build_time_signature_upsert_op(3, 7, denom);
        assert!(op.is_some());
    }
    let ts_32 = TimeSignature::new(7, BeatUnit::ThirtySecond).expect("valid 7/32");
    assert_eq!(format_time_signature_badge(ts_32), "7/32");

    assert_eq!(stretch_mode_label(AudioStretchMode::Off), "关闭伸缩");
    assert_eq!(stretch_mode_label(AudioStretchMode::Wsola), "时域平滑");
    assert_eq!(
        stretch_mode_label(AudioStretchMode::TransientPhaseVocoder),
        "瞬态保护"
    );
    assert_eq!(tempo_curve_label(TempoCurve::Step), "阶跃");
    assert_eq!(tempo_curve_label(TempoCurve::Linear), "斜坡");

    let map = TempoMap::new(
        vec![
            TempoPoint {
                tick: Tick::ZERO,
                bpm_milli: clamp_bpm_milli(120_000),
                curve: TempoCurve::Linear,
            },
            TempoPoint {
                tick: Tick::new(PPQ * 4),
                bpm_milli: clamp_bpm_milli(148_000),
                curve: TempoCurve::Step,
            },
        ],
        vec![
            TimeSignaturePoint {
                tick: Tick::ZERO,
                time_signature: TimeSignature::new(4, BeatUnit::Quarter).expect("4/4"),
            },
            TimeSignaturePoint {
                tick: Tick::new(PPQ * 4),
                time_signature: TimeSignature::new(6, BeatUnit::Eighth).expect("6/8"),
            },
        ],
    )
    .expect("valid tempo map");

    let pt_x = tick_to_lane_x(PPQ * 4, 0, 0.05);
    let pt_y = bpm_to_y(148.0, 88.0);
    assert_eq!(
        hit_test_tempo_point(&map, Vec2::new(pt_x + 2.0, pt_y - 2.0), 0, 0.05, 88.0),
        Some(Tick::new(PPQ * 4))
    );
    assert_eq!(
        hit_test_tempo_point(&map, Vec2::new(500.0, 80.0), 0, 0.05, 88.0),
        None
    );
    assert_eq!(
        hit_test_time_signature_marker(&map, Vec2::new(pt_x + 6.0, 10.0), 0, 0.05),
        Some(Tick::new(PPQ * 4))
    );
    assert_eq!(
        hit_test_time_signature_marker(&map, Vec2::new(pt_x + 6.0, 40.0), 0, 0.05),
        None
    );

    let mut view_state = TempoTrackViewState {
        expanded: true,
        selected_tempo_tick: Some(PPQ * 4),
        selected_time_signature_tick: Some(PPQ * 4),
        drag_preview: Some(TempoPointDragPreview {
            tick: Tick::new(PPQ * 4),
            bpm_milli: clamp_bpm_milli(152_000),
            curve: TempoCurve::Step,
        }),
        ..TempoTrackViewState::default()
    };
    assert_eq!(
        effective_lane_height_px(1280.0, &view_state),
        TEMPO_TRACK_DEFAULT_HEIGHT_PX
    );
    assert_eq!(
        effective_lane_height_px(1024.0, &view_state),
        TEMPO_TRACK_NARROW_HEIGHT_PX
    );

    let cmds_dark =
        build_tempo_track_draw_commands(&map, &view_state, 0, 0.05, PPQ * 2, 800.0, 88.0, true);
    let cmds_light =
        build_tempo_track_draw_commands(&map, &view_state, 0, 0.05, PPQ * 2, 800.0, 88.0, false);
    assert!(
        cmds_dark
            .iter()
            .any(|c| matches!(c, Draw2dCommand::Polyline { .. }))
    );
    assert!(
        cmds_dark
            .iter()
            .any(|c| matches!(c, Draw2dCommand::Circle { .. }))
    );
    assert_eq!(cmds_dark.len(), cmds_light.len());

    view_state.selected_stretch_mode = AudioStretchMode::TransientPhaseVocoder;
    let project = build_demo_project().expect("demo project");
    let mut bridge = RecordingTempoBridge::new(project, Some(sample_export_summary(false)));
    let tempo_op = build_tempo_upsert_op(Tick::new(PPQ * 4), 132_000, TempoCurve::Linear);
    let ts_op = build_time_signature_upsert_op(2, 7, 8).expect("valid 7/8");
    let stretch_action = build_clip_stretch_action(
        TrackId::new(1),
        ClipId::new(10),
        AudioStretchMode::TransientPhaseVocoder,
        Some(StretchRatioMilli::new(1_250).expect("1.25x")),
    );

    dispatch_tempo_track_action(
        &mut bridge,
        TempoTrackAction::ApplyTempoOp(tempo_op.clone()),
        Actor::Human,
    )
    .expect("tempo op dispatched");
    dispatch_tempo_track_action(
        &mut bridge,
        TempoTrackAction::ApplyTimeSignatureOp(ts_op.clone()),
        Actor::Human,
    )
    .expect("ts op dispatched");
    dispatch_tempo_track_action(&mut bridge, stretch_action, Actor::Human)
        .expect("stretch action dispatched");

    assert_eq!(bridge.tempo_ops, vec![tempo_op]);
    assert_eq!(bridge.ts_ops, vec![ts_op]);
    assert_eq!(bridge.stretch_calls.len(), 1);
    assert_eq!(bridge.stretch_calls[0].0, TrackId::new(1));
    assert_eq!(bridge.stretch_calls[0].1, ClipId::new(10));
    assert_eq!(
        bridge.stretch_calls[0].2,
        AudioStretchMode::TransientPhaseVocoder
    );
    assert!(bridge.last_export_summary().is_some());
}
