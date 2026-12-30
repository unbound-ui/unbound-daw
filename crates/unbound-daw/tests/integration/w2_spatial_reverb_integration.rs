use std::fs;
use std::path::PathBuf;

use unbound_app::AppRuntime;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::app::DawApp;
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge, UiEngineCommand};
use unbound_daw::config::LaunchConfig;
use unbound_daw::views::acoustic_room_floorplan_ui::{
    AcousticRoomFloorplanIntent, AcousticRoomFloorplanView, WallFace, WallMaterialPreset,
};
use unbound_daw::views::ir_envelope_waterfall_ui::{
    IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES, IrCanvasEvent, IrCanvasViewMode, IrEnvelopeWaterfallView,
};
use unbound_daw::views::reverb_decay_console_ui::{
    ConsoleFaderId, ReverbDecayConsoleAction, ReverbDecayConsoleView,
};
use unbound_daw::views::reverb_room_designer_ui::{
    REVERB_ROOM_DESIGNER_MAX_PRIMITIVES, ReverbRoomDesignerView, RoomDesignerEvent,
};
use unbound_daw::views::spatial_reverb_studio_view::{
    KEY_SPATIAL_REVERB_MODE_BAR, KEY_SPATIAL_REVERB_STUDIO_ROOT, MAX_MODE_SWITCH_BAR_PRIMITIVES,
    MODE_SWITCH_BAR_HEIGHT_PX, SPATIAL_REVERB_STUDIO_COMBINED_BUDGET,
    SPATIAL_REVERB_STUDIO_HARD_CAP, SpatialReverbEngineTab, SpatialReverbStudioState,
    build_spatial_reverb_studio_view_with_stats, push_mode_switch_bar_commands,
};
use unbound_daw::views::studio_theme::ssot::{DawThemeId, tokens_for};
use unbound_daw::views::viewmodel::WorkspaceAction;
use unbound_daw_audio::SpatialReverbEngineTelemetry;
use unbound_daw_core::convolution_reverb_studio::IrChannelTopology;
use unbound_daw_dsp::SpatialReverbEngineMode;
use unbound_ui::math::{Rect, Vec2};

struct SpatialReverbConvModeTestApp {
    state: SpatialReverbStudioState,
    width: f32,
    height: f32,
    last_total_primitives: usize,
}

impl SpatialReverbConvModeTestApp {
    fn new(state: SpatialReverbStudioState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
            last_total_primitives: 0,
        }
    }
}

impl Application for SpatialReverbConvModeTestApp {
    type State = SpatialReverbStudioState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let stats = build_spatial_reverb_studio_view_with_stats(
            state,
            Vec2::new(self.width, self.height),
            builder,
        );
        self.last_total_primitives = stats.total_primitives;
    }
}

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
    assert!(health.iso3382_metrics.is_some());
    assert!(health.diagnostic.is_none());

    let mut rt_params = studio.build_rt_params();
    rt_params.rt60_mid_s = 2.85;
    rt_params.dry_wet_pct = 58.0;
    let telemetry = bridge
        .spatial_reverb_update_tail_rt(rt_params)
        .expect("rt tail update");
    assert!(telemetry.active);
    assert!(telemetry.active_partitions > 0);
    assert!(telemetry.conv_active);

    rt_params.engine_mode = SpatialReverbEngineMode::TrueStereoConvIr;
    let conv_telemetry = bridge
        .spatial_reverb_update_tail_rt(rt_params)
        .expect("rt conv mode hot swap");
    assert!(conv_telemetry.active);
    assert_eq!(
        conv_telemetry.engine_mode,
        SpatialReverbEngineMode::TrueStereoConvIr
    );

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
        let _ = app.apply_workspace_action(
            state,
            WorkspaceAction::SpatialReverbSelectEngineTab(SpatialReverbEngineTab::TrueStereoConvIr),
        );
        assert_eq!(
            app.workspace().spatial_reverb_studio.active_tab,
            SpatialReverbEngineTab::TrueStereoConvIr
        );
        let _ = app.apply_workspace_action(
            state,
            WorkspaceAction::SpatialReverbConvCanvasEvent(IrCanvasEvent::SelectViewMode(
                IrCanvasViewMode::DualSplit,
            )),
        );
        let _ = app.apply_workspace_action(
            state,
            WorkspaceAction::SpatialReverbConvRoomEvent(RoomDesignerEvent::SetTopology(
                IrChannelTopology::TrueStereo4Ch,
            )),
        );
    }

    let _ = runtime.frame(0.016);

    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let body_h = 860.0 - MODE_SWITCH_BAR_HEIGHT_PX;
    for theme_id in themes {
        let theme = tokens_for(theme_id);
        let mut studio = SpatialReverbStudioState::new(theme_id);

        let mut bar_cmds = Vec::new();
        let bar_prims = push_mode_switch_bar_commands(theme, &studio, 1680.0, &mut bar_cmds);
        assert!(bar_prims <= MAX_MODE_SWITCH_BAR_PRIMITIVES);

        let mut fp_cmds = Vec::new();
        let fp_stats = AcousticRoomFloorplanView::render_with_stats(
            &mut fp_cmds,
            Rect::new(0.0, 0.0, 920.0, body_h),
            theme,
            &studio.floorplan,
        );
        let mut dc_cmds = Vec::new();
        let dc_stats = ReverbDecayConsoleView::render_with_stats(
            &mut dc_cmds,
            Rect::new(0.0, 0.0, 752.0, body_h),
            theme,
            &studio.decay_console,
        );
        let mode1_body = fp_stats.total_primitives + dc_stats.total_primitives;
        assert!(mode1_body <= SPATIAL_REVERB_STUDIO_COMBINED_BUDGET);
        assert!(bar_prims + mode1_body <= 2374);
        assert!(bar_prims + mode1_body <= SPATIAL_REVERB_STUDIO_HARD_CAP);

        studio.set_active_tab(SpatialReverbEngineTab::TrueStereoConvIr);
        let mut bar2_cmds = Vec::new();
        let bar2_prims = push_mode_switch_bar_commands(theme, &studio, 1680.0, &mut bar2_cmds);
        assert!(bar2_prims <= MAX_MODE_SWITCH_BAR_PRIMITIVES);

        let mut wf_cmds = Vec::new();
        let ui_tel = studio.ui_conv_telemetry();
        let wf_stats = IrEnvelopeWaterfallView::render_with_stats(
            &mut wf_cmds,
            Rect::new(0.0, 0.0, 920.0, body_h),
            theme,
            &studio.conv_state,
            &studio.conv_waterfall_slices,
            &studio.conv_ir_preview_peaks,
            &ui_tel,
            &studio.conv_waterfall_ui,
        );
        let mut rd_cmds = Vec::new();
        let rd_stats = ReverbRoomDesignerView::render_with_stats(
            &mut rd_cmds,
            Rect::new(0.0, 0.0, 752.0, body_h),
            theme,
            &studio.conv_state,
            &studio.conv_iso3382,
            &studio.conv_telemetry,
            &studio.conv_room_designer_ui,
        );
        assert!(wf_stats.total_primitives <= IR_ENVELOPE_WATERFALL_MAX_PRIMITIVES);
        assert!(rd_stats.total_primitives <= REVERB_ROOM_DESIGNER_MAX_PRIMITIVES);
        let mode2_total = bar2_prims + wf_stats.total_primitives + rd_stats.total_primitives;
        assert!(
            mode2_total <= 2374,
            "mode 2 conv studio exceeded 2374: {mode2_total}"
        );
        assert!(mode2_total <= SPATIAL_REVERB_STUDIO_HARD_CAP);
        assert!(mode2_total > 0);
    }
}

#[test]
fn w2_spatial_reverb_mode2_convrv_4theme_visual_acceptance() {
    let capture_dir = std::env::var_os("SPATIAL_REVERB_CONVRV_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create convrv visual capture dir");
    }

    let cases = [
        ("merge_581_788_convrv_dark_1680x860", DawThemeId::Dark),
        ("merge_581_788_convrv_light_1680x860", DawThemeId::Light),
        (
            "merge_581_788_convrv_warm_analog_1680x860",
            DawThemeId::WarmAnalog,
        ),
        (
            "merge_581_788_convrv_high_contrast_1680x860",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let mut state = SpatialReverbStudioState::new(theme_id);
        state.set_active_tab(SpatialReverbEngineTab::TrueStereoConvIr);
        state.sync_telemetry(SpatialReverbEngineTelemetry {
            active: true,
            engine_mode: SpatialReverbEngineMode::TrueStereoConvIr,
            mode_crossfade_norm: 1.0,
            early_rms_db: -16.2,
            late_rms_db: -20.4,
            wet_peak_l_db: -8.4,
            wet_peak_r_db: -8.9,
            crossfade_progress: 1.0,
            active_partitions: 64,
            effective_rt60_mid_s: 2.08,
            total_frames_processed: 12_288,
            conv_active: true,
            conv_ir_frames: 76_800,
            conv_ducking_gr_db: 2.6,
            conv_cpu_load_pct: 3.9,
        });

        let app = SpatialReverbConvModeTestApp::new(state, 1680.0, 860.0);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1680, 860) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render mode 2 convrv spatial reverb studio frame");

        let full_rect = Rect::new(0.0, 0.0, 1680.0, 860.0);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPATIAL_REVERB_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPATIAL_REVERB_MODE_BAR)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save mode 2 convrv visual png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        let full_rect = Rect::new(0.0, 0.0, 1680.0, 860.0);
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
    }
}
