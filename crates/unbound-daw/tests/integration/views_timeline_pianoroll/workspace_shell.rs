use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::KeyboardA11yHarness;
use unbound_daw::app::DawAppState;
use unbound_daw::bridge::{
    EngineSnapshot, EngineStatus, ExportState, MeterLevels, SynthParamsSnapshot, TransportState,
};
use unbound_daw::views::layout::{
    BottomDrawerTab, KEY_BOTTOM_DRAWER_TABS, KEY_BOTTOM_DRAWER_TOGGLE, ToastNotice,
};
use unbound_daw::views::meters::WorkspaceTelemetry;
use unbound_daw::views::viewmodel::WorkspaceAction;
use unbound_daw::views::{WorkspaceShellContext, WorkspaceViewState, build_workspace_shell};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use super::{commit_action, new_test_bus};

struct WorkspaceHarnessApp;

struct WorkspaceHarnessState {
    app_state: DawAppState,
    project: Project,
    workspace: WorkspaceViewState,
}

impl Application for WorkspaceHarnessApp {
    type State = WorkspaceHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let mut bus = new_test_bus();
        commit_action(
            &mut bus,
            &WorkspaceAction::AddTrack {
                name: "合成主音".to_string(),
                color_index: 0,
            },
        );
        let tid = *bus.snapshot().tracks.keys().next().expect("track");
        commit_action(
            &mut bus,
            &WorkspaceAction::AddMidiClip {
                track_id: tid,
                name: "乐段 1".to_string(),
                start_tick: 0,
                duration_ticks: 4 * PPQ,
            },
        );
        let cid = *bus.snapshot().tracks[&tid]
            .clips
            .keys()
            .next()
            .expect("clip");
        commit_action(
            &mut bus,
            &WorkspaceAction::AddMidiNote {
                track_id: tid,
                clip_id: cid,
                start_offset: 0,
                duration: 480,
                pitch: 60,
                velocity: 100,
            },
        );

        let snapshot = EngineSnapshot {
            project_name: "测试工程".to_string(),
            project_revision: 1,
            transport: TransportState::Stopped,
            loop_enabled: true,
            bpm_milli: 120_000,
            playhead_tick: 480,
            bar: 1,
            beat: 1,
            tick_in_beat: 480,
            sample_rate_hz: 48_000,
            meters: MeterLevels {
                left_peak: 0.4,
                right_peak: 0.35,
                left_rms: 0.25,
                right_rms: 0.22,
            },
            can_undo: true,
            can_redo: false,
            undo_depth: 1,
            redo_depth: 0,
            status: EngineStatus::Ready,
            active_track_index: 0,
            tracks: Vec::new(),
            synth_params: SynthParamsSnapshot::default(),
            export_state: ExportState::Idle,
            last_actor: None,
        };

        let mut workspace = WorkspaceViewState::default();
        workspace.timeline.selected_track_id = Some(tid);
        workspace.timeline.selected_clip_id = Some(cid);
        workspace.telemetry = WorkspaceTelemetry {
            dsp_load_percent: 12.0,
            xrun_count: 0,
            swap_deferred_count: 0,
            track_meters: Vec::new(),
            bus_meters: Vec::new(),
        };
        workspace.layout.toast_notice = Some(ToastNotice {
            message: "已导出 demo.wav".to_string(),
            detail: Some("384 KB".to_string()),
            is_error: false,
        });

        WorkspaceHarnessState {
            app_state: DawAppState {
                snapshot,
                theme: ThemeKind::Dark,
                export_dir: PathBuf::from("/tmp"),
                notice_message: None,
            },
            project: (*bus.snapshot()).clone(),
            workspace,
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if matches!(event, AppEvent::Click { .. })
            && let Some(action) = event.action::<WorkspaceAction>(ctx)
        {
            match action {
                WorkspaceAction::SetBottomDrawerTab(tab) => {
                    state.workspace.layout.select_bottom_tab(tab);
                    return EventOutcome::new(state.workspace.invalidation.notify_layout_change());
                }
                WorkspaceAction::ToggleBottomDrawer => {
                    state.workspace.layout.toggle_bottom_drawer();
                    return EventOutcome::new(state.workspace.invalidation.notify_layout_change());
                }
                _ => {}
            }
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let ctx = WorkspaceShellContext {
            app_state: &state.app_state,
            project: &state.project,
            workspace: &state.workspace,
            viewport_width: 1280.0,
            viewport_height: 800.0,
            effective_scale: 1.0,
        };
        build_workspace_shell(&ctx, view);
    }
}

#[test]
fn workspace_shell_drawer_tabs_collapse_a11y_and_dual_theme_smoke() {
    let mut runtime = AppRuntime::new(WorkspaceHarnessApp, Vec2::new(1280.0, 800.0));
    runtime.set_theme(ThemeKind::Dark);
    let dark_report = runtime.frame(0.0);
    assert!(dark_report.primitives > 0);
    assert!(runtime.widget_rect(KEY_BOTTOM_DRAWER_TABS).is_some());

    for tab in BottomDrawerTab::ALL {
        let (_, state) = runtime.application_and_state_mut();
        state.workspace.layout.select_bottom_tab(tab);
        let report = runtime.frame(1.0 / 60.0);
        assert!(report.primitives > 0);
    }

    runtime.set_theme(ThemeKind::Light);
    let light_report = runtime.frame(1.0 / 60.0);
    assert!(light_report.primitives > 0);

    let mut a11y = KeyboardA11yHarness::new(WorkspaceHarnessApp, 1280, 800);
    let _ = a11y.settle_frame();
    let _ = a11y.tab();
    let _ = a11y.click_node(KEY_BOTTOM_DRAWER_TOGGLE);
    let _ = a11y.settle_frame();
    assert!(!a11y.state().workspace.layout.bottom_drawer_open);

    let _ = a11y.click_node(KEY_BOTTOM_DRAWER_TOGGLE);
    let _ = a11y.settle_frame();
    assert!(a11y.state().workspace.layout.bottom_drawer_open);
}
