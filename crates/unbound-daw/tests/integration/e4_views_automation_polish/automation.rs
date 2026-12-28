use unbound_daw::views::timeline::{
    AutomationHit, TIMELINE_RULER_HEIGHT_PX, build_lane_curve_points,
    build_timeline_draw_commands_with_theme, hit_test_automation_point,
    hit_test_automation_segment,
};
use unbound_daw::views::viewmodel::{
    AutomationTargetPreset, MAX_FRAME_PRIMITIVES_BUDGET, TimelineViewState, WorkspaceAction,
    automation_target_label, automation_value_to_y, compile_workspace_action,
    evaluate_automation_segment, format_automation_value, y_to_automation_value,
};
use unbound_daw_core::automation::{AutomationCurve, AutomationTarget};
use unbound_daw_core::bus::Actor;
use unbound_daw_core::patch::FiniteF64;
use unbound_daw_core::timebase::PPQ;
use unbound_daw_dsp::DspNodeRegistry;
use unbound_ui::widgets::Draw2dCommand;

use super::new_demo_bus;

#[test]
fn automation_curve_coordinates_rendering_hit_test_and_transactions() {
    let mut bus = new_demo_bus();
    let track_id = *bus.snapshot().tracks.keys().next().expect("track");
    let target = AutomationTarget::TrackGainDb { track_id };

    assert_eq!(automation_target_label(&target), "音量");
    assert_eq!(AutomationTargetPreset::TrackGainDb.label(), "音量");
    assert!(format_automation_value(&target, -3.2).contains("dB"));

    let lane_top = TIMELINE_RULER_HEIGHT_PX;
    let lane_h = 52.0;
    for val in [-60.0, -24.0, -6.0, 0.0, 6.0] {
        let y = automation_value_to_y(val, &target, lane_top, lane_h);
        let back = y_to_automation_value(y, &target, lane_top, lane_h);
        assert!((back - val).abs() < 0.15);
    }

    let linear_mid = evaluate_automation_segment(0, -12.0, 960, 0.0, AutomationCurve::Linear, 480);
    assert!((linear_mid - (-6.0)).abs() < 1e-6);
    let step_mid = evaluate_automation_segment(0, -12.0, 960, 0.0, AutomationCurve::Step, 480);
    assert!((step_mid - (-12.0)).abs() < 1e-6);
    let exp_mid = evaluate_automation_segment(
        0,
        0.0,
        960,
        1.0,
        AutomationCurve::Exponential {
            tension: FiniteF64::new(0.5).expect("tension"),
        },
        480,
    );
    assert!(exp_mid > 0.0 && exp_mid < 0.5);

    let create_lane_tx = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::EnsureTrackAutomationLane {
            track_id,
            target: target.clone(),
        },
        Actor::Human,
    )
    .expect("compile lane")
    .expect("tx");
    bus.dispatch(create_lane_tx, &DspNodeRegistry::new())
        .expect("commit lane");
    let lane_id = *bus.snapshot().automation_lanes.keys().next().expect("lane");

    for (tick, val, curve) in [
        (0_u64, -18.0_f64, AutomationCurve::Linear),
        (
            2 * PPQ,
            -3.0,
            AutomationCurve::Exponential {
                tension: FiniteF64::new(0.4).expect("t"),
            },
        ),
        (4 * PPQ, -12.0, AutomationCurve::Step),
    ] {
        let tx = compile_workspace_action(
            &bus.snapshot(),
            &WorkspaceAction::UpsertAutomationPoint {
                lane_id,
                point_id: None,
                tick,
                value: val,
                curve,
            },
            Actor::Human,
        )
        .expect("compile pt")
        .expect("tx");
        bus.dispatch(tx, &DspNodeRegistry::new())
            .expect("commit pt");
    }

    let snap = bus.snapshot();
    let lane = snap.automation_lanes.get(&lane_id).expect("lane");
    assert_eq!(lane.points.len(), 3);

    let mut tl = TimelineViewState {
        selected_track_id: Some(track_id),
        ..TimelineViewState::default()
    };
    tl.automation.visible = true;
    tl.automation.selected_lane_id = Some(lane_id);

    let curve_pts = build_lane_curve_points(lane, &tl, lane_top, lane_h, 0, 4 * PPQ, 640.0);
    assert!(curve_pts.len() >= 10);

    let cmds =
        build_timeline_draw_commands_with_theme(&bus.snapshot(), &tl, 0, 640.0, 240.0, None, true);
    assert!(cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Draw2dCommand::Polyline { .. }))
    );
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Draw2dCommand::Circle { .. }))
    );

    let first_pt = lane.points.values().next().expect("pt");
    let px = tl.tick_to_x(first_pt.tick.get());
    let py = automation_value_to_y(first_pt.value.get(), &lane.target, lane_top, lane_h);
    let hit_pt = hit_test_automation_point(&bus.snapshot(), &tl, px, py);
    assert_eq!(hit_pt, Some((lane_id, first_pt.id)));

    let mid_x = tl.tick_to_x(PPQ);
    let mid_y = automation_value_to_y(-10.5, &lane.target, lane_top, lane_h);
    let seg_hit = hit_test_automation_segment(&bus.snapshot(), &tl, mid_x, mid_y);
    assert!(matches!(seg_hit, Some(AutomationHit::Segment { .. })));

    tl.automation.begin_point_drag(lane_id, first_pt);
    tl.automation.update_point_drag(PPQ, -6.0, &lane.target);
    let drag_action = tl.automation.commit_point_drag().expect("commit drag");
    let drag_tx = compile_workspace_action(&bus.snapshot(), &drag_action, Actor::Human)
        .expect("compile drag")
        .expect("tx");
    bus.dispatch(drag_tx, &DspNodeRegistry::new())
        .expect("commit drag tx");
    let snap_after = bus.snapshot();
    let updated_pt = snap_after
        .automation_lanes
        .get(&lane_id)
        .expect("lane")
        .points
        .get(&first_pt.id)
        .expect("pt");
    assert_eq!(updated_pt.tick.get(), PPQ);
    assert!((updated_pt.value.get() - (-6.0)).abs() < 1e-6);

    let rm_tx = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::RemoveAutomationPoint {
            lane_id,
            point_id: first_pt.id,
        },
        Actor::Human,
    )
    .expect("compile rm")
    .expect("tx");
    bus.dispatch(rm_tx, &DspNodeRegistry::new())
        .expect("commit rm");
    assert_eq!(
        bus.snapshot()
            .automation_lanes
            .get(&lane_id)
            .expect("lane")
            .points
            .len(),
        2
    );
}
