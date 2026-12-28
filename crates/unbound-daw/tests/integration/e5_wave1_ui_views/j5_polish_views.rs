use unbound_app::prelude::AppRuntime;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::audio_to_patch::{
    SOUND_MATCH_SPECTRUM_HEIGHT_PX, build_sound_match_spectrum_commands,
    resolve_candidate_sub_scores, resolve_spectrum_band_pairs,
};
use unbound_daw::views::layout::{
    HiDpiLayoutMetrics, RECOVERY_BANNER_BUTTON_GAP_PX, RECOVERY_BANNER_NARROW_WIDTH_PX,
    RecoveryBannerLayoutMode, compute_recovery_banner_layout,
};
use unbound_daw::views::timeline::{
    AutomationHit, TIMELINE_RULER_HEIGHT_PX, automation_curve_draw_color,
    build_timeline_draw_commands_full, clamp_capsule_rect, hit_test_automation_tension_handle,
};
use unbound_daw::views::viewmodel::{
    TimelineViewState, TransientAutomationTensionDrag, WorkspaceAction, compile_workspace_action,
    format_tension_label,
};
use unbound_daw_core::automation::{AutomationCurve, AutomationTarget};
use unbound_daw_core::bus::Actor;
use unbound_daw_core::timebase::PPQ;
use unbound_daw_dsp::{DspNodeRegistry, build_demo_project};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dCommand;

use super::helpers::{
    E5ShellHarnessApp, new_demo_bus, sample_audio_to_patch_snapshot, sample_recovery_candidate,
};

#[test]
fn j5_automation_capsule_tension_handles_light_and_hidpi_metrics() {
    let m100 = HiDpiLayoutMetrics::for_scale(1.0);
    let m125 = HiDpiLayoutMetrics::for_scale(1.25);
    let m150 = HiDpiLayoutMetrics::for_scale(1.5);
    assert!(m150.effective_progress_width(900.0) <= m100.effective_progress_width(900.0));
    assert!(m150.effective_progress_width(900.0) >= 140.0);
    assert!(m125.recovery_button_gap_px >= RECOVERY_BANNER_BUTTON_GAP_PX);

    let dark_c = automation_curve_draw_color(true, true);
    let light_c = automation_curve_draw_color(true, false);
    assert_ne!(dark_c, light_c);

    let clamped = clamp_capsule_rect(
        Vec2::new(2.0, 4.0),
        Vec2::new(90.0, 22.0),
        400.0,
        200.0,
        TIMELINE_RULER_HEIGHT_PX,
    );
    assert!(clamped.origin.x >= 4.0);
    assert!(clamped.origin.y >= TIMELINE_RULER_HEIGHT_PX + 2.0);
    assert!(clamped.origin.x + clamped.width() <= 396.0);
    assert!(clamped.origin.y + clamped.height() <= 196.0);

    assert_eq!(format_tension_label(0.01), "张力 0.00");
    assert!(format_tension_label(0.45).contains("+0.45"));

    let mut bus = new_demo_bus();
    let registry = DspNodeRegistry::new();
    let track_id = *bus.snapshot().tracks.keys().next().expect("track");
    let target = AutomationTarget::TrackGainDb { track_id };

    let create_lane = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::EnsureTrackAutomationLane {
            track_id,
            target: target.clone(),
        },
        Actor::Human,
    )
    .expect("compile lane")
    .expect("create lane");
    bus.dispatch(create_lane, &registry).expect("commit lane");

    let lane_id = *bus.snapshot().automation_lanes.keys().next().expect("lane");
    for (tick, val) in [(0, -12.0), (PPQ * 4, 0.0)] {
        let tx = compile_workspace_action(
            &bus.snapshot(),
            &WorkspaceAction::UpsertAutomationPoint {
                lane_id,
                point_id: None,
                tick,
                value: val,
                curve: AutomationCurve::Linear,
            },
            Actor::Human,
        )
        .expect("compile point")
        .expect("upsert point");
        bus.dispatch(tx, &registry).expect("commit point");
    }

    let first_point = bus.snapshot().automation_lanes[&lane_id]
        .points
        .values()
        .next()
        .cloned()
        .expect("first point");
    let first_point_id = first_point.id;

    let mut view_state = TimelineViewState::default();
    view_state
        .automation
        .begin_tension_drag(lane_id, &first_point);
    view_state.automation.update_tension_drag_by_dy(28.0, 56.0);
    let tension_action = view_state
        .automation
        .commit_tension_drag()
        .expect("tension action");
    let bezier_tx = compile_workspace_action(&bus.snapshot(), &tension_action, Actor::Human)
        .expect("compile bezier")
        .expect("bezier tx");
    bus.dispatch(bezier_tx, &registry).expect("commit bezier");
    assert!(matches!(
        bus.snapshot().automation_lanes[&lane_id].points[&first_point_id].curve,
        AutomationCurve::Exponential { .. }
    ));

    let updated_first = bus.snapshot().automation_lanes[&lane_id].points[&first_point_id].clone();
    view_state
        .automation
        .begin_tension_drag(lane_id, &updated_first);
    if let Some(drag) = view_state.automation.active_tension_drag.as_mut() {
        drag.preview_tension = 0.01;
    }
    let snap_linear_action = view_state
        .automation
        .commit_tension_drag()
        .expect("snap linear action");
    let snap_linear_tx =
        compile_workspace_action(&bus.snapshot(), &snap_linear_action, Actor::Human)
            .expect("compile snap linear")
            .expect("snap linear");
    bus.dispatch(snap_linear_tx, &registry)
        .expect("commit snap linear");
    assert_eq!(
        bus.snapshot().automation_lanes[&lane_id].points[&first_point_id].curve,
        AutomationCurve::Linear
    );

    view_state.automation.visible = true;
    view_state.automation.selected_lane_id = Some(lane_id);
    view_state.automation.active_tension_drag = Some(TransientAutomationTensionDrag {
        lane_id,
        left_point_id: first_point_id,
        left_tick: 0,
        left_value: -12.0,
        origin_tension: 0.0,
        preview_tension: 0.55,
    });

    let cmds = build_timeline_draw_commands_full(
        &bus.snapshot(),
        &view_state,
        0,
        960.0,
        420.0,
        None,
        None,
        None,
        None,
        false,
    );
    assert!(cmds.iter().any(|c| matches!(c, Draw2dCommand::Text { .. })));

    let hit = hit_test_automation_tension_handle(
        &bus.snapshot(),
        &view_state,
        160.0,
        TIMELINE_RULER_HEIGHT_PX + 28.0,
    );
    if let Some(h) = hit {
        assert!(matches!(h, AutomationHit::TensionHandle { .. }));
    }
}

#[test]
fn j5_sound_match_spectrum_and_narrow_recovery_banner_render_cleanly() {
    let project = (*build_demo_project().expect("demo")).clone();
    let track_id = *project.tracks.keys().next().expect("track");
    let snap = sample_audio_to_patch_snapshot(track_id);
    let cand = &snap.candidates[0];
    let pairs = resolve_spectrum_band_pairs(cand);
    assert_eq!(pairs.len(), 8);
    let sub = resolve_candidate_sub_scores(cand);
    assert!((sub.pitch_pct - 94.5).abs() < 0.01);
    assert!((sub.brightness_pct - 88.0).abs() < 0.01);
    assert!((sub.loudness_pct - 91.2).abs() < 0.01);

    let spec_cmds =
        build_sound_match_spectrum_commands(cand, 360.0, SOUND_MATCH_SPECTRUM_HEIGHT_PX, false);
    assert!(spec_cmds.len() >= 16);

    let (narrow_mode, narrow_gap, _) =
        compute_recovery_banner_layout(RECOVERY_BANNER_NARROW_WIDTH_PX - 120.0, 1.0);
    assert_eq!(narrow_mode, RecoveryBannerLayoutMode::NarrowTwoRow);
    assert!(narrow_gap >= RECOVERY_BANNER_BUTTON_GAP_PX);

    let (wide_mode, wide_gap, _) =
        compute_recovery_banner_layout(RECOVERY_BANNER_NARROW_WIDTH_PX + 100.0, 1.0);
    assert_eq!(wide_mode, RecoveryBannerLayoutMode::WideSingleRow);
    assert!(wide_gap >= RECOVERY_BANNER_BUTTON_GAP_PX);

    let mut workspace = WorkspaceViewState::default();
    workspace.layout.bottom_drawer_open = true;
    workspace.layout.sound_match_drawer_active = true;
    workspace.audio_to_patch = Some(snap);
    workspace.recovery_candidate = Some(sample_recovery_candidate());

    for (theme, width, height) in [
        (ThemeKind::Dark, 1440.0, 900.0),
        (ThemeKind::Light, 960.0, 720.0),
    ] {
        let mut runtime = AppRuntime::new(
            E5ShellHarnessApp {
                project: project.clone(),
                workspace: workspace.clone(),
                theme,
                viewport_width: width,
                viewport_height: height,
            },
            Vec2::new(width, height),
        );
        runtime.set_theme(theme);
        let report = runtime.frame(0.0);
        assert!(report.primitives > 0);
    }
}
