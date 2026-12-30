use unbound_app::AppRuntime;
use unbound_daw::app::DawApp;
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge, UiEngineCommand};
use unbound_daw::config::LaunchConfig;
use unbound_daw::views::acoustic_room_floorplan_ui::{
    AcousticRoomFloorplanIntent, AcousticRoomFloorplanView, WallFace, WallMaterialPreset,
};
use unbound_daw::views::reverb_decay_console_ui::{
    ConsoleFaderId, ReverbDecayConsoleAction, ReverbDecayConsoleView,
};
use unbound_daw::views::spatial_reverb_studio_view::{
    SPATIAL_REVERB_STUDIO_COMBINED_BUDGET, SpatialReverbStudioState,
};
use unbound_daw::views::studio_theme::ssot::{DawThemeId, tokens_for};
use unbound_daw::views::viewmodel::WorkspaceAction;
use unbound_ui::math::{Rect, Vec2};

#[test]
fn w2_spatial_reverb_bridge_commit_undo_redo_and_rt_telemetry() {
    let mut bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    let studio = SpatialReverbStudioState::new(DawThemeId::Dark);
    let core_state = studio.build_core_state();

    let snap = bridge
        .spatial_reverb_commit("集成测试写入空间混响", Some(core_state.clone()))
        .expect("commit spatial reverb state");
    assert!(snap.can_undo);

    let loaded = bridge
        .spatial_reverb_load()
        .expect("load spatial reverb state")
        .expect("state should be present");
    assert_eq!(loaded.checksum_fnv1a, core_state.checksum_fnv1a);

    let health = bridge.spatial_reverb_health_check();
    assert!(health.present);
    assert!(health.checksum_valid);
    assert!(health.ir_synth_valid);
    assert!(health.ray_count > 0);
    assert!(health.partition_count > 0);
    assert!(health.diagnostic.is_none());

    let mut rt_params = studio.build_rt_params();
    rt_params.rt60_mid_s = 2.85;
    rt_params.dry_wet_pct = 58.0;
    let telemetry = bridge
        .spatial_reverb_update_tail_rt(rt_params)
        .expect("rt tail update");
    assert!(telemetry.active);
    assert!(telemetry.active_partitions > 0);

    let _ = bridge.dispatch(UiEngineCommand::Undo).expect("undo");
    assert!(
        bridge
            .spatial_reverb_load()
            .expect("load after undo")
            .is_none()
    );

    let _ = bridge.dispatch(UiEngineCommand::Redo).expect("redo");
    assert!(
        bridge
            .spatial_reverb_load()
            .expect("load after redo")
            .is_some()
    );
}

#[test]
fn w2_spatial_reverb_workspace_shell_routing_and_joint_budget() {
    let app = DawApp::new(LaunchConfig::default()).expect("create daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1680.0, 960.0));
    let _ = runtime.frame(0.0);

    {
        let (app, state) = runtime.application_and_state_mut();
        let _ = app.apply_workspace_action(state, WorkspaceAction::SelectSpatialReverbStudioTab);
        assert!(app.workspace().layout.spatial_reverb_studio_drawer_active);

        let _ = app.apply_workspace_action(
            state,
            WorkspaceAction::SpatialReverbFloorplanIntent(
                AcousticRoomFloorplanIntent::SetWallMaterial {
                    face: WallFace::Left,
                    preset: WallMaterialPreset::HeavyVelvet,
                },
            ),
        );
        let _ = app.apply_workspace_action(
            state,
            WorkspaceAction::SpatialReverbConsoleAction(ReverbDecayConsoleAction::SetFaderNorm {
                fader: ConsoleFaderId::DryWet,
                norm: 0.55,
            }),
        );
        let _ = app.apply_workspace_action(state, WorkspaceAction::SpatialReverbCommitState);
    }

    let _ = runtime.frame(0.016);

    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    for theme_id in themes {
        let theme = tokens_for(theme_id);
        let studio = SpatialReverbStudioState::new(theme_id);
        let mut fp_cmds = Vec::new();
        let fp_stats = AcousticRoomFloorplanView::render_with_stats(
            &mut fp_cmds,
            Rect::new(0.0, 0.0, 920.0, 860.0),
            theme,
            &studio.floorplan,
        );
        let mut dc_cmds = Vec::new();
        let dc_stats = ReverbDecayConsoleView::render_with_stats(
            &mut dc_cmds,
            Rect::new(0.0, 0.0, 752.0, 860.0),
            theme,
            &studio.decay_console,
        );
        let total = fp_stats.total_primitives + dc_stats.total_primitives;
        assert!(
            total <= SPATIAL_REVERB_STUDIO_COMBINED_BUDGET,
            "joint spatial reverb studio exceeded 2350: {total}"
        );
        assert!(total <= 2400);
        assert!(total > 0);
    }
}
