use std::collections::BTreeSet;

use unbound_daw_core::bus::{HistoryConfig, TransactionBus};
use unbound_daw_core::id::{ClipId, NoteId, TrackId};
use unbound_daw_dsp::{DspNodeRegistry, build_demo_project};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::piano_roll_lanes::{
    ActiveTensionDrag, CC_MAX, CC_MIN, CcHitTarget, ExprLaneChannel, LANE_COLLAPSED_HEIGHT_PX,
    LANE_DEFAULT_HEIGHT_PX, LANE_MAX_HEIGHT_PX, LANE_MIN_HEIGHT_PX, LaneViewMode,
    MultiChannelExprState, PITCH_BEND_DEFAULT, PITCH_BEND_MAX, PITCH_BEND_MIN,
    PianoRollLanesAction, RampCurvature, SUSTAIN_PEDAL_THRESHOLD, UI_COPY_CATALOG, VELOCITY_MAX,
    VELOCITY_MIN, VelocityRampDraft, build_cc_curve_draw_commands,
    build_velocity_ramp_draw_commands, cc_norm_to_y, collect_cc_curve_points,
    collect_velocity_stems, commit_cc_point, commit_erase_cc_points_in_range,
    commit_freehand_cc_stroke, commit_segment_tension, commit_velocity_ramp,
    commit_zero_pitch_bend, compute_lane_stack_layout, evaluate_tension_segment,
    evaluate_velocity_ramp, format_channel_value, hit_test_cc_curve, hit_test_velocity_stem,
    sample_cc_curve_polyline, simplify_freehand_points, tension_from_drag_y, velocity_to_y,
    y_to_cc_value, y_to_velocity,
};
use crate::views::viewmodel::{MAX_FRAME_PRIMITIVES_BUDGET, PianoRollViewState};

fn make_demo_bus() -> (TransactionBus, DspNodeRegistry, TrackId, ClipId) {
    let project = (*build_demo_project().expect("demo project")).clone();
    let registry = DspNodeRegistry::new();
    let (track_id, clip_id) = project
        .tracks
        .values()
        .find_map(|t| {
            t.clips
                .values()
                .find(|c| c.notes.len() >= 2)
                .map(|c| (t.id, c.id))
        })
        .expect("demo clip with notes");
    let bus = TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry)
        .expect("init bus");
    (bus, registry, track_id, clip_id)
}

#[test]
fn velocity_ramp_interpolation_and_clamping() {
    let linear = VelocityRampDraft::new(0, 960, 20, 120, RampCurvature::Linear);
    assert_eq!(evaluate_velocity_ramp(linear, 0), 20);
    assert_eq!(evaluate_velocity_ramp(linear, 480), 70);
    assert_eq!(evaluate_velocity_ramp(linear, 960), 120);

    let convex = VelocityRampDraft::new(0, 960, 20, 120, RampCurvature::CrescendoConvex);
    let concave = VelocityRampDraft::new(0, 960, 20, 120, RampCurvature::DecrescendoConcave);
    let mid_linear = evaluate_velocity_ramp(linear, 480);
    let mid_convex = evaluate_velocity_ramp(convex, 480);
    let mid_concave = evaluate_velocity_ramp(concave, 480);
    assert!(mid_convex > mid_linear);
    assert!(mid_concave < mid_linear);

    let reversed = VelocityRampDraft::new(960, 0, 120, 20, RampCurvature::Linear);
    assert_eq!(evaluate_velocity_ramp(reversed, 0), 20);
    assert_eq!(evaluate_velocity_ramp(reversed, 960), 120);

    let clamped = VelocityRampDraft::new(0, 480, 0, 255, RampCurvature::Linear);
    assert_eq!(clamped.start_velocity, VELOCITY_MIN as u8);
    assert_eq!(clamped.end_velocity, VELOCITY_MAX as u8);
    assert!(evaluate_velocity_ramp(clamped, 0) >= VELOCITY_MIN as u8);
    assert!(evaluate_velocity_ramp(clamped, 480) <= VELOCITY_MAX as u8);
}

#[test]
fn pitch_bend_cc1_and_sustain_coordinate_roundtrips() {
    let pb = ExprLaneChannel::PitchBend;
    assert!(pb.is_bipolar());
    assert!((pb.normalize(0) - 0.5).abs() < 0.001);
    assert_eq!(pb.denormalize(0.0), PITCH_BEND_MIN);
    assert_eq!(pb.denormalize(1.0), PITCH_BEND_MAX);
    assert_eq!(pb.bus_f64_to_value(pb.value_to_bus_f64(4096)), 4096);
    assert_eq!(pb.bus_f64_to_value(pb.value_to_bus_f64(-4096)), -4096);
    assert_eq!(pb.bus_f64_to_value(pb.value_to_bus_f64(0)), 0);

    let h = 104.0_f32;
    let usable = h - 16.0;
    let center_y = cc_norm_to_y(0.5, 8.0, usable);
    assert!(y_to_cc_value(pb, center_y, h).abs() <= 2);

    let cc1 = ExprLaneChannel::ModWheelCc1;
    assert!(!cc1.is_bipolar());
    for v in [CC_MIN, 32, 64, 96, CC_MAX] {
        let rt = cc1.bus_f64_to_value(cc1.value_to_bus_f64(v));
        assert!((rt - v).abs() <= 1);
    }

    let cc64 = ExprLaneChannel::SustainCc64;
    let y_pressed = cc_norm_to_y(cc64.normalize(127), 8.0, usable);
    let y_released = cc_norm_to_y(cc64.normalize(0), 8.0, usable);
    assert_eq!(y_to_cc_value(cc64, y_pressed, h), 127);
    assert_eq!(y_to_cc_value(cc64, y_released, h), 0);
    assert!(format_channel_value(cc64, SUSTAIN_PEDAL_THRESHOLD, 2).contains("踩下"));
    assert!(format_channel_value(cc64, SUSTAIN_PEDAL_THRESHOLD - 1, 2).contains("抬起"));
    assert!(format_channel_value(pb, PITCH_BEND_MAX, 2).contains("+2.0"));
    assert_eq!(format_channel_value(pb, 0, 2), "零位");

    let vel_y = velocity_to_y(100, 8.0, usable);
    assert!((i32::from(y_to_velocity(vel_y, h)) - 100).abs() <= 1);
}

#[test]
fn douglas_peucker_simplifies_dense_freehand_stroke_stably() {
    let mut dense = Vec::new();
    for i in 0..=40 {
        let tick = i * 24;
        let val = if i <= 20 {
            (i * 6) as i32
        } else {
            ((40 - i) * 6) as i32
        };
        dense.push((tick, val));
    }
    let simplified = simplify_freehand_points(&dense, ExprLaneChannel::ModWheelCc1, 0.02);
    assert!(simplified.len() < dense.len() / 2);
    assert_eq!(simplified.first().copied(), Some((0, 0)));
    assert_eq!(simplified.last().copied(), Some((960, 0)));
    assert!(simplified.iter().any(|&(t, v)| t == 480 && v == 120));

    let repeated = simplify_freehand_points(&simplified, ExprLaneChannel::ModWheelCc1, 0.02);
    assert_eq!(repeated, simplified);
}

#[test]
fn tension_curve_and_hit_testing_accuracy() {
    let (mut bus, registry, track_id, clip_id) = make_demo_bus();
    commit_cc_point(
        &mut bus,
        &registry,
        track_id,
        clip_id,
        ExprLaneChannel::ModWheelCc1,
        0,
        10,
        0.5,
    )
    .expect("p0");
    commit_cc_point(
        &mut bus,
        &registry,
        track_id,
        clip_id,
        ExprLaneChannel::ModWheelCc1,
        960,
        120,
        0.0,
    )
    .expect("p1");

    let project = bus.snapshot();
    let clip = project.tracks[&track_id].clips.get(&clip_id);
    let sel = BTreeSet::new();
    let pts = collect_cc_curve_points(
        &project,
        track_id,
        clip,
        ExprLaneChannel::ModWheelCc1,
        &sel,
        None,
    );
    assert_eq!(pts.len(), 2);

    let view_state = PianoRollViewState::default();
    let w = 640.0_f32;
    let h = 104.0_f32;
    let usable_h = h - 16.0;

    let p0_x = view_state.tick_to_x(pts[0].tick).clamp(1.0, w - 1.0);
    let p0_y = cc_norm_to_y(pts[0].normalized, 8.0, usable_h);
    let hit_node = hit_test_cc_curve(&pts, &view_state, w, h, Vec2::new(p0_x, p0_y), 8.0, 8.0);
    assert_eq!(hit_node, Some(CcHitTarget::Node(pts[0].point_id)));

    let p1_x = view_state.tick_to_x(pts[1].tick).clamp(1.0, w - 1.0);
    let mx = (p0_x + p1_x) * 0.5;
    let mid_norm =
        evaluate_tension_segment(pts[0].normalized, pts[1].normalized, pts[0].tension, 0.5);
    let my = cc_norm_to_y(mid_norm, 8.0, usable_h);
    let hit_handle = hit_test_cc_curve(&pts, &view_state, w, h, Vec2::new(mx, my), 6.0, 9.0);
    assert_eq!(
        hit_handle,
        Some(CcHitTarget::TensionHandle {
            left_point_id: pts[0].point_id,
            right_point_id: pts[1].point_id,
        })
    );

    let recovered = tension_from_drag_y(pts[0].normalized, pts[1].normalized, my, 8.0, usable_h);
    assert!((recovered - 0.5).abs() < 0.08);

    let poly = sample_cc_curve_polyline(&pts, &view_state, w, h);
    assert!(poly.len() > 2);
}

#[test]
fn velocity_stem_hit_test_and_ghost_preview() {
    let (bus, _, track_id, clip_id) = make_demo_bus();
    let project = bus.snapshot();
    let clip = project.tracks[&track_id].clips.get(&clip_id);
    let sel = BTreeSet::new();
    let draft = VelocityRampDraft::new(0, 1920, 32, 120, RampCurvature::CrescendoConvex);
    let stems = collect_velocity_stems(clip, &sel, Some(draft));
    assert!(!stems.is_empty());
    assert!(stems.iter().any(|s| s.ghost_velocity.is_some()));

    let view_state = PianoRollViewState::default();
    let first = stems[0];
    let sx = view_state.tick_to_x(first.tick);
    let sy = velocity_to_y(first.velocity, 8.0, 104.0 - 16.0);
    let hit = hit_test_velocity_stem(&stems, &view_state, 104.0, Vec2::new(sx, sy), 8.0);
    assert_eq!(hit, Some(first.note_id));
}

#[test]
fn transaction_bus_atomic_commit_and_undo_redo_roundtrip() {
    let (mut bus, registry, track_id, clip_id) = make_demo_bus();
    let before_notes = bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .clone();
    let sel_notes: BTreeSet<NoteId> = BTreeSet::new();

    let draft = VelocityRampDraft::new(0, 100_000, 30, 122, RampCurvature::CrescendoConvex);
    let outcome = commit_velocity_ramp(&mut bus, &registry, track_id, clip_id, &sel_notes, draft)
        .expect("commit ramp");
    assert!(outcome.is_some());
    let after_notes = bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .clone();
    assert_ne!(before_notes, after_notes);

    let _ = bus.undo().expect("undo ramp");
    assert_eq!(
        bus.snapshot().tracks[&track_id].clips[&clip_id].notes,
        before_notes
    );
    let _ = bus.redo().expect("redo ramp");
    assert_eq!(
        bus.snapshot().tracks[&track_id].clips[&clip_id].notes,
        after_notes
    );

    let stroke: Vec<(u64, i32)> = (0..=16).map(|i| (i * 60, (i * 7) as i32)).collect();
    let cc_out = commit_freehand_cc_stroke(
        &mut bus,
        &registry,
        track_id,
        clip_id,
        ExprLaneChannel::SustainCc64,
        &stroke,
        0.02,
    )
    .expect("commit freehand");
    assert!(cc_out.is_some());

    let pts_after = collect_cc_curve_points(
        &bus.snapshot(),
        track_id,
        bus.snapshot().tracks[&track_id].clips.get(&clip_id),
        ExprLaneChannel::SustainCc64,
        &BTreeSet::new(),
        None,
    );
    assert!(pts_after.len() >= 2);

    let left_id = pts_after[0].point_id;
    assert!(
        commit_segment_tension(
            &mut bus,
            &registry,
            track_id,
            clip_id,
            ExprLaneChannel::SustainCc64,
            left_id,
            -0.6,
        )
        .expect("tension")
        .is_some()
    );
    let pts_curved = collect_cc_curve_points(
        &bus.snapshot(),
        track_id,
        bus.snapshot().tracks[&track_id].clips.get(&clip_id),
        ExprLaneChannel::SustainCc64,
        &BTreeSet::new(),
        None,
    );
    assert!((pts_curved[0].tension + 0.6).abs() < 0.01);

    assert!(
        commit_erase_cc_points_in_range(
            &mut bus,
            &registry,
            track_id,
            clip_id,
            ExprLaneChannel::SustainCc64,
            0,
            10_000,
        )
        .expect("erase")
        .is_some()
    );
    let _ = bus.undo().expect("undo erase");

    assert!(
        commit_zero_pitch_bend(&mut bus, &registry, track_id, clip_id)
            .expect("zero pb")
            .is_some()
    );
    let pb_pts = collect_cc_curve_points(
        &bus.snapshot(),
        track_id,
        bus.snapshot().tracks[&track_id].clips.get(&clip_id),
        ExprLaneChannel::PitchBend,
        &BTreeSet::new(),
        None,
    );
    assert!(!pb_pts.is_empty());
    assert!(pb_pts.iter().all(|p| p.value == PITCH_BEND_DEFAULT));
}

#[test]
fn multi_channel_stack_layout_and_primitive_budgets() {
    let mut state = MultiChannelExprState::with_viewport(1024.0, 1.5, ThemeKind::Dark);
    assert!(state.is_narrow_viewport());

    state.set_channel_visible(ExprLaneChannel::ModWheelCc1, true);
    state.set_channel_visible(ExprLaneChannel::SustainCc64, true);
    let stacked = compute_lane_stack_layout(&state, 960.0, 320.0);
    assert_eq!(stacked.len(), 4);
    for pair in stacked.windows(2) {
        assert!(pair[1].y_offset_px >= pair[0].y_offset_px + pair[0].height_px);
    }

    state.toggle_channel_collapsed(ExprLaneChannel::ModWheelCc1);
    let with_collapsed = compute_lane_stack_layout(&state, 960.0, 320.0);
    let mod_layout = with_collapsed
        .iter()
        .find(|l| l.channel == ExprLaneChannel::ModWheelCc1)
        .expect("mod lane");
    assert!((mod_layout.height_px - LANE_COLLAPSED_HEIGHT_PX).abs() < 0.01);

    state.adjust_channel_height(ExprLaneChannel::Velocity, 500.0);
    assert!((state.slot(ExprLaneChannel::Velocity).height_px - LANE_MAX_HEIGHT_PX).abs() < 0.01);
    state.adjust_channel_height(ExprLaneChannel::Velocity, -500.0);
    assert!((state.slot(ExprLaneChannel::Velocity).height_px - LANE_MIN_HEIGHT_PX).abs() < 0.01);

    state.view_mode = LaneViewMode::Single;
    state.active_channel = ExprLaneChannel::PitchBend;
    let single = compute_lane_stack_layout(&state, 960.0, 180.0);
    assert_eq!(single.len(), 1);
    assert_eq!(single[0].channel, ExprLaneChannel::PitchBend);
    assert!(single[0].height_px >= LANE_DEFAULT_HEIGHT_PX);

    let (mut bus, registry, track_id, clip_id) = make_demo_bus();
    let _ = state.execute_action_on_bus(
        &mut bus,
        &registry,
        track_id,
        clip_id,
        &BTreeSet::new(),
        &PianoRollLanesAction::ZeroPitchBend,
    );
    let view_state = PianoRollViewState::default();
    let project = bus.snapshot();
    let clip = project.tracks[&track_id].clips.get(&clip_id);

    for is_dark in [true, false] {
        let stems = collect_velocity_stems(
            clip,
            &BTreeSet::new(),
            Some(VelocityRampDraft::new(
                0,
                1920,
                40,
                120,
                RampCurvature::Linear,
            )),
        );
        let vel_cmds = build_velocity_ramp_draw_commands(
            &stems,
            Some(VelocityRampDraft::new(
                0,
                1920,
                40,
                120,
                RampCurvature::Linear,
            )),
            None,
            &view_state,
            480,
            0,
            4,
            640.0,
            104.0,
            is_dark,
        );
        assert!(!vel_cmds.is_empty());
        assert!(vel_cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);
        assert!(
            vel_cmds
                .iter()
                .any(|c| matches!(c, Draw2dCommand::Polyline { .. }))
        );

        let pb_pts = collect_cc_curve_points(
            &project,
            track_id,
            clip,
            ExprLaneChannel::PitchBend,
            &BTreeSet::new(),
            Some(ActiveTensionDrag {
                channel: ExprLaneChannel::PitchBend,
                left_point_id: unbound_daw_core::id::AutomationPointId::new(1),
                tension: 0.3,
            }),
        );
        let pb_cmds = build_cc_curve_draw_commands(
            ExprLaneChannel::PitchBend,
            &pb_pts,
            None,
            None,
            2,
            &view_state,
            480,
            0,
            4,
            640.0,
            104.0,
            is_dark,
        );
        assert!(!pb_cmds.is_empty());
        assert!(pb_cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);
    }
}

#[test]
fn ui_copy_catalog_is_clean_natural_chinese() {
    let forbidden: Vec<String> = [
        ("A", "DR"),
        ("Is", "sue"),
        ("P", "R"),
        ("unbound", "-ui"),
        ("Vul", "kan"),
        ("F", "FI"),
        ("M", "CP"),
        ("P", "PQ"),
        ("Ti", "ck"),
        ("C", "C1"),
        ("C", "C64"),
        ("Velo", "city"),
        ("Pitch", "Bend"),
        ("View", "Builder"),
    ]
    .into_iter()
    .map(|(a, b)| format!("{a}{b}"))
    .collect();
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "UI 文案必须包含中文: {entry}"
        );
        for word in &forbidden {
            assert!(
                !entry.contains(word.as_str()),
                "UI 文案不得包含内部或非自然术语 `{word}`: {entry}"
            );
        }
    }
}
