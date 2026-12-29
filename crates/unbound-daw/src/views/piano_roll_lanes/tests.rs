use unbound_daw_core::id::NoteId;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::piano_roll_lanes::{
    CcCurvePointDisplay, ExprLaneKind, LANE_COLLAPSED_HEIGHT_PX, LANE_MAX_HEIGHT_PX,
    LANE_MIN_HEIGHT_PX, LANE_PITCH_BEND_CENTER, LANE_PITCH_BEND_MAX, LANE_PITCH_BEND_MIN,
    LaneDisplayMode, LaneEditTool, MultiChannelExprAction, MultiChannelExprState, RampCurveShape,
    UI_COPY_CATALOG, VelocityRampDraft, VelocityStemDisplay, evaluate_ramp_ratio,
    evaluate_segment_norm, format_lane_value, format_pitch_bend_semitones, hit_test_cc_node,
    hit_test_segment_tension_handle, hit_test_velocity_stem, interpolate_ramp_velocity,
    sample_cc_curve_polyline, segment_midpoint_handle_pos, simplify_freehand_points, velocity_to_y,
    y_to_cc_value, y_to_velocity,
};
use crate::views::viewmodel::PianoRollViewState;

#[test]
fn copy_catalog_is_pure_chinese_without_jargon() {
    let forbidden = [
        "TODO", "FIXME", "debug", "mock", "stub", "M5", "Wave", "JSON", "Bus", "RPC",
    ];
    for text in UI_COPY_CATALOG {
        assert!(!text.trim().is_empty());
        for word in forbidden {
            assert!(!text.contains(word));
        }
    }
    assert_eq!(format_lane_value(ExprLaneKind::Velocity, 100), "100");
    assert_eq!(format_lane_value(ExprLaneKind::PitchBend, 0), "0");
    assert_eq!(format_lane_value(ExprLaneKind::PitchBend, 2048), "+2048");
    assert_eq!(format_lane_value(ExprLaneKind::SustainCc64, 96), "踩下 (96)");
    assert_eq!(format_lane_value(ExprLaneKind::SustainCc64, 16), "松开 (16)");
    assert_eq!(format_pitch_bend_semitones(2.0), "+2.0 半音");
    assert_eq!(format_pitch_bend_semitones(-2.0), "-2.0 半音");
}

#[test]
fn lane_kind_normalize_and_bus_roundtrip() {
    for kind in ExprLaneKind::ALL {
        let min_v = kind.min_value();
        let max_v = kind.max_value();
        let def_v = kind.default_value();
        assert!((kind.normalize(min_v) - 0.0).abs() < 1e-5);
        assert!((kind.normalize(max_v) - 1.0).abs() < 1e-5);
        assert_eq!(kind.denormalize(0.0), min_v);
        assert_eq!(kind.denormalize(1.0), max_v);
        assert_eq!(kind.denormalize(f32::NAN), if kind.is_bipolar() { 0 } else { min_v });

        for sample in [min_v, def_v, max_v] {
            let encoded = kind.value_to_bus_f64(sample);
            let decoded = kind.bus_f64_to_value(encoded);
            assert!((decoded - sample).abs() <= 1);
        }
    }
    assert_eq!(
        ExprLaneKind::PitchBend.bus_f64_to_value(0.0),
        LANE_PITCH_BEND_CENTER
    );
    assert_eq!(
        ExprLaneKind::PitchBend.bus_f64_to_value(1.0),
        LANE_PITCH_BEND_MAX
    );
    assert_eq!(
        ExprLaneKind::PitchBend.bus_f64_to_value(-1.0),
        LANE_PITCH_BEND_MIN
    );
}

#[test]
fn velocity_ramp_linear_convex_concave_monotonicity() {
    let mid_lin = evaluate_ramp_ratio(0.5, RampCurveShape::Linear);
    let mid_convex = evaluate_ramp_ratio(0.5, RampCurveShape::ConvexCrescendo);
    let mid_concave = evaluate_ramp_ratio(0.5, RampCurveShape::ConcaveDecrescendo);
    assert!((mid_lin - 0.5).abs() < 1e-4);
    assert!(mid_convex < mid_lin);
    assert!(mid_concave > mid_lin);

    let draft_lin = VelocityRampDraft {
        start_tick: 0,
        end_tick: 1920,
        start_velocity: 40,
        end_velocity: 120,
        curve: RampCurveShape::Linear,
        active: true,
    };
    assert_eq!(interpolate_ramp_velocity(0, &draft_lin), 40);
    assert_eq!(interpolate_ramp_velocity(960, &draft_lin), 80);
    assert_eq!(interpolate_ramp_velocity(1920, &draft_lin), 120);

    let draft_rev = VelocityRampDraft {
        start_tick: 1920,
        end_tick: 0,
        start_velocity: 120,
        end_velocity: 40,
        curve: RampCurveShape::Linear,
        active: true,
    };
    assert_eq!(interpolate_ramp_velocity(0, &draft_rev), 40);
    assert_eq!(interpolate_ramp_velocity(960, &draft_rev), 80);
    assert_eq!(interpolate_ramp_velocity(1920, &draft_rev), 120);

    let draft_convex = VelocityRampDraft {
        curve: RampCurveShape::ConvexCrescendo,
        ..draft_lin
    };
    assert!(interpolate_ramp_velocity(960, &draft_convex) < 80);
}

#[test]
fn velocity_y_roundtrip_and_hit_test() {
    let lane_h = 120.0;
    let usable_h = lane_h - 16.0;
    for vel in [1_u8, 32, 64, 96, 127] {
        let y = velocity_to_y(vel, 8.0, usable_h);
        let back = y_to_velocity(y, lane_h);
        assert!(back.abs_diff(vel) <= 1);
    }

    let vs = PianoRollViewState::default();
    let stems = vec![
        VelocityStemDisplay {
            note_id: NoteId::new(11),
            tick: 480,
            pitch: 60,
            velocity: 100,
            ghost_velocity: None,
            selected: false,
            hovered: false,
        },
        VelocityStemDisplay {
            note_id: NoteId::new(12),
            tick: 960,
            pitch: 64,
            velocity: 50,
            ghost_velocity: None,
            selected: true,
            hovered: false,
        },
    ];
    let sx = vs.tick_to_x(480);
    let sy = velocity_to_y(100, 8.0, usable_h);
    assert_eq!(
        hit_test_velocity_stem(&stems, &vs, 640.0, lane_h, Vec2::new(sx, sy), 6.0),
        Some(NoteId::new(11))
    );
    assert_eq!(
        hit_test_velocity_stem(&stems, &vs, 640.0, lane_h, Vec2::new(sx, sy + 18.0), 6.0),
        Some(NoteId::new(11))
    );
}

#[test]
fn cc_segment_tension_polyline_and_hit_testing() {
    let mid_lin = evaluate_segment_norm(0.0, 1.0, 0.5, 0.0);
    let mid_pos = evaluate_segment_norm(0.0, 1.0, 0.5, 0.75);
    let mid_neg = evaluate_segment_norm(0.0, 1.0, 0.5, -0.75);
    assert!((mid_lin - 0.5).abs() < 1e-4);
    assert!(mid_pos < mid_lin);
    assert!(mid_neg > mid_lin);

    let vs = PianoRollViewState::default();
    let pts = vec![
        CcCurvePointDisplay {
            id_raw: 101,
            tick: 0,
            value: 0,
            normalized: 0.0,
            tension: 0.5,
            selected: false,
            hovered: false,
        },
        CcCurvePointDisplay {
            id_raw: 102,
            tick: 960,
            value: 127,
            normalized: 1.0,
            tension: 0.0,
            selected: true,
            hovered: false,
        },
    ];
    let smooth = sample_cc_curve_polyline(&pts, &vs, 640.0, 8.0, 104.0, false, 12);
    let stepped = sample_cc_curve_polyline(&pts, &vs, 640.0, 8.0, 104.0, true, 12);
    assert_eq!(smooth.len(), 13);
    assert_eq!(stepped.len(), 3);

    let mid = segment_midpoint_handle_pos(&pts[0], &pts[1], &vs, 8.0, 104.0);
    assert_eq!(
        hit_test_segment_tension_handle(&pts, &vs, 120.0, mid, 8.0),
        Some(0)
    );
    let node_x = vs.tick_to_x(960);
    let node_y = 8.0;
    assert_eq!(
        hit_test_cc_node(&pts, &vs, 120.0, Vec2::new(node_x, node_y), 8.0),
        Some(102)
    );
    assert_eq!(y_to_cc_value(ExprLaneKind::PitchBend, 60.0, 120.0), 0);
}

#[test]
fn freehand_douglas_peucker_simplification_reduces_redundant_points() {
    let mut raw = Vec::new();
    for i in 0..=40_u64 {
        raw.push((i * 24, ((i * 3).min(127)) as i32));
    }
    let simplified = simplify_freehand_points(&raw, 24.0, 2.5);
    assert!(simplified.len() <= 4);
    assert_eq!(simplified.first().copied(), raw.first().copied());
    assert_eq!(simplified.last().copied(), raw.last().copied());

    let peaked = vec![(0, 0), (480, 120), (960, 0)];
    let kept = simplify_freehand_points(&peaked, 24.0, 2.0);
    assert_eq!(kept, peaked);
}

#[test]
fn multi_stack_state_transitions_and_height_bounds() {
    let mut state = MultiChannelExprState::with_viewport(1280.0, 1.5, ThemeKind::Dark);
    assert!(state.is_narrow_viewport());
    assert_eq!(state.visible_lanes(), vec![ExprLaneKind::Velocity]);

    assert!(state.apply_ui_action(&MultiChannelExprAction::SetDisplayMode(
        LaneDisplayMode::MultiStack,
    )));
    assert_eq!(
        state.visible_lanes(),
        vec![ExprLaneKind::Velocity, ExprLaneKind::PitchBend]
    );

    assert!(state.apply_ui_action(&MultiChannelExprAction::ToggleLaneInStack(
        ExprLaneKind::ModWheelCc1,
    )));
    assert!(state.apply_ui_action(&MultiChannelExprAction::ToggleLaneInStack(
        ExprLaneKind::SustainCc64,
    )));
    assert_eq!(state.visible_lanes().len(), 4);

    assert!(state.apply_ui_action(&MultiChannelExprAction::ToggleLaneCollapsed(
        ExprLaneKind::ModWheelCc1,
    )));
    assert!(
        (state.effective_lane_height(ExprLaneKind::ModWheelCc1) - LANE_COLLAPSED_HEIGHT_PX).abs()
            < 1e-3
    );

    assert!(state.apply_ui_action(&MultiChannelExprAction::ToggleMaximizeLane(
        ExprLaneKind::PitchBend,
    )));
    assert_eq!(state.visible_lanes(), vec![ExprLaneKind::PitchBend]);
    assert!(state.apply_ui_action(&MultiChannelExprAction::ToggleMaximizeLane(
        ExprLaneKind::PitchBend,
    )));
    assert_eq!(state.visible_lanes().len(), 4);

    assert!(state.apply_ui_action(&MultiChannelExprAction::SetLaneHeight {
        lane: ExprLaneKind::Velocity,
        height_px: 500.0,
    }));
    assert!((state.slot(ExprLaneKind::Velocity).height_px - LANE_MAX_HEIGHT_PX).abs() < 1e-3);
    assert!(state.apply_ui_action(&MultiChannelExprAction::SetLaneHeight {
        lane: ExprLaneKind::Velocity,
        height_px: 10.0,
    }));
    assert!((state.slot(ExprLaneKind::Velocity).height_px - LANE_MIN_HEIGHT_PX).abs() < 1e-3);

    assert!(state.apply_ui_action(&MultiChannelExprAction::SelectTool(LaneEditTool::Ramp)));
    assert!(state.apply_ui_action(&MultiChannelExprAction::SelectRampCurve(
        RampCurveShape::ConvexCrescendo,
    )));
    assert!(state.apply_ui_action(&MultiChannelExprAction::ToggleSustainCurveMode));
    assert!(state.slot(ExprLaneKind::SustainCc64).sustain_smooth_curve);
}
