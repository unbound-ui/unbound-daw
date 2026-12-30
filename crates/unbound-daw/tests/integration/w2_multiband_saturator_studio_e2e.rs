use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::multiband_saturator_bridge::{
    MultibandSaturatorLockFreeBridge, dispatch_canvas_action_bridged,
    dispatch_console_action_bridged, feed_telemetry_to_canvas, sync_views_from_studio_state,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::multiband_exciter_canvas_ui::ExciterCanvasAction;
use unbound_daw::views::multiband_saturator_studio_ui::{
    KEY_MULTIBAND_SATURATOR_STUDIO_BODY, KEY_MULTIBAND_SATURATOR_STUDIO_HEADER,
    KEY_MULTIBAND_SATURATOR_STUDIO_ROOT, MULTIBAND_SATURATOR_STUDIO_HARD_CEILING,
    MULTIBAND_SATURATOR_STUDIO_TARGET_BUDGET, MultibandSaturatorStudioWorkspaceState,
    build_multiband_saturator_studio_view, measure_multiband_saturator_studio_render_stats,
};
use unbound_daw::views::saturator_topology_console_ui::SaturatorConsoleAction;
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::model::Project;
use unbound_daw_core::multiband_saturator_bridge::{
    apply_commercial_preset_to_studio, load_or_default_saturator_project,
    save_and_verify_saturator_project,
};
use unbound_daw_core::multiband_saturator_model::{AbSlot, SaturatorStudioState};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::multiband_adaa_saturator_dsp::MultibandAdaaSaturatorDsp;
use unbound_daw_dsp::nodes::multiband_saturator_adapter::dsp_params_from_core_state;

fn make_test_project() -> Project {
    let name = NonEmptyString::new("MultibandSaturatorW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct MultibandSaturatorStudioHarnessApp {
    state: MultibandSaturatorStudioWorkspaceState,
    viewport: Vec2,
}

impl MultibandSaturatorStudioHarnessApp {
    fn new(state: MultibandSaturatorStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for MultibandSaturatorStudioHarnessApp {
    type State = MultibandSaturatorStudioWorkspaceState;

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
        build_multiband_saturator_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_planner_bridge_dsp_ui_and_undo_redo_roundtrip() {
    let mut project = make_test_project();
    let mut ws_state = MultibandSaturatorStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = MultibandSaturatorLockFreeBridge::new();

    let mut studio = SaturatorStudioState::default();
    apply_commercial_preset_to_studio(&mut studio, 4).expect("apply commercial preset 4");
    let saved_checksum =
        save_and_verify_saturator_project(&mut project, &studio).expect("persist studio state");
    let loaded = load_or_default_saturator_project(&project).expect("reload studio state");
    assert_eq!(loaded, studio);
    assert_ne!(saved_checksum, 0);

    ws_state.studio_state = loaded;
    sync_views_from_studio_state(
        &ws_state.studio_state,
        &mut ws_state.canvas_state,
        &mut ws_state.console_state,
    );
    assert_eq!(ws_state.console_state.active_preset_id, 3);

    let gen0 = bridge.publish_studio_state(&ws_state.studio_state);
    assert!(gen0 >= 1);

    dispatch_canvas_action_bridged(
        &mut ws_state.studio_state,
        &mut ws_state.canvas_state,
        &mut ws_state.console_state,
        &bridge,
        ExciterCanvasAction::DragSplitHz {
            split_index: 1,
            hz: 1_450.0,
        },
    );
    assert!((ws_state.studio_state.active_engine().split_hz[1] - 1_450.0).abs() < 1.0);
    assert!((ws_state.canvas_state.split_hz[1] - 1_450.0).abs() < 1.0);

    dispatch_console_action_bridged(
        &mut ws_state.studio_state,
        &mut ws_state.canvas_state,
        &mut ws_state.console_state,
        &bridge,
        SaturatorConsoleAction::SetDriveDb(1, 18.0),
    );
    assert!((ws_state.studio_state.active_engine().bands[1].drive_db - 18.0).abs() < 0.05);
    assert!((ws_state.canvas_state.bands[1].drive_db - 18.0).abs() < 0.05);

    dispatch_console_action_bridged(
        &mut ws_state.studio_state,
        &mut ws_state.canvas_state,
        &mut ws_state.console_state,
        &bridge,
        SaturatorConsoleAction::SwitchAbSlot(1),
    );
    assert_eq!(ws_state.studio_state.active_slot, AbSlot::SlotB);
    assert_eq!(ws_state.console_state.active_slot, 1);

    dispatch_console_action_bridged(
        &mut ws_state.studio_state,
        &mut ws_state.canvas_state,
        &mut ws_state.console_state,
        &bridge,
        SaturatorConsoleAction::SelectPreset(11),
    );
    assert_eq!(ws_state.studio_state.active_engine().active_preset_id, 12);
    assert_eq!(ws_state.console_state.active_preset_id, 11);

    let initial_params = dsp_params_from_core_state(&ws_state.studio_state);
    let mut dsp = MultibandAdaaSaturatorDsp::new(48_000.0);
    dsp.update_params(&initial_params);
    assert!(bridge.apply_pending_params_rt(&mut dsp));
    assert!(!bridge.apply_pending_params_rt(&mut dsp));

    let mut buf_l = [0.0_f32; BLOCK_FRAMES];
    let mut buf_r = [0.0_f32; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let t = i as f32 / 48_000.0;
        buf_l[i] = 0.35 * (2.0 * std::f32::consts::PI * 220.0 * t).sin();
        buf_r[i] = 0.30 * (2.0 * std::f32::consts::PI * 880.0 * t).cos();
    }
    dsp.process_block(&mut buf_l, &mut buf_r);
    let telemetry = dsp.meter_snapshot();
    bridge.push_dsp_telemetry_rt(&telemetry);
    assert!(bridge.telemetry_generation() >= 1);

    let snapped = bridge.pull_ui_telemetry();
    assert!(snapped.total_thd_pct.is_finite());
    feed_telemetry_to_canvas(&snapped, &mut ws_state.canvas_state);
    assert!(
        ws_state
            .canvas_state
            .post_spectrum_db
            .iter()
            .all(|v| v.is_finite())
    );

    let mut shell = ShellEngineBridge::new().expect("create shell engine bridge");
    assert!(
        shell
            .multiband_saturator_load()
            .expect("initial load")
            .is_none()
    );
    shell
        .multiband_saturator_commit("保存多段染色配置", Some(ws_state.studio_state.clone()))
        .expect("commit saturator state");
    let loaded_from_shell = shell
        .multiband_saturator_load()
        .expect("load after commit")
        .expect("state must exist");
    assert_eq!(loaded_from_shell, ws_state.studio_state);
    let health = shell.multiband_saturator_health_check();
    assert!(health.present && health.checksum_valid);

    shell
        .multiband_saturator_undo()
        .expect("undo saturator commit");
    assert!(
        shell
            .multiband_saturator_load()
            .expect("load after undo")
            .is_none()
    );

    shell
        .multiband_saturator_redo()
        .expect("redo saturator commit");
    assert_eq!(
        shell
            .multiband_saturator_load()
            .expect("load after redo")
            .expect("restored state"),
        ws_state.studio_state
    );
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.multiband_saturator_drawer_active);
    ws.layout.select_multiband_saturator_tab();
    assert!(ws.layout.multiband_saturator_drawer_active);
    assert!(ws.layout.bottom_drawer_open);

    let shell_bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    let snapshot = shell_bridge.snapshot();
    let telemetry = shell_bridge.workspace_telemetry();
    let collab = shell_bridge.collab_status();
    let summary = ControlInspectSummary::from_workspace(
        &snapshot,
        &make_test_project(),
        unbound_app::prelude::ThemeKind::Dark,
        &ws,
        &telemetry,
        &collab,
        None,
        0,
    );
    assert!(summary.multiband_saturator_drawer_active);
    assert_eq!(summary.active_drawer_tab, "multiband_saturator_studio");

    let viewport = Vec2::new(1600.0, 960.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = MultibandSaturatorStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_multiband_saturator_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= MULTIBAND_SATURATOR_STUDIO_TARGET_BUDGET,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= MULTIBAND_SATURATOR_STUDIO_HARD_CEILING);
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("MULTIBAND_SATURATOR_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create multiband saturator studio capture dir");
    }

    let width = 1600_u32;
    let height = 960_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("multiband_saturator_studio_dark_1600x960", DawThemeId::Dark),
        (
            "multiband_saturator_studio_light_1600x960",
            DawThemeId::Light,
        ),
        (
            "multiband_saturator_studio_warm_analog_1600x960",
            DawThemeId::WarmAnalog,
        ),
        (
            "multiband_saturator_studio_high_contrast_1600x960",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = MultibandSaturatorStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = MultibandSaturatorStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render multiband saturator studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MULTIBAND_SATURATOR_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MULTIBAND_SATURATOR_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MULTIBAND_SATURATOR_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save multiband saturator studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_and_copy_guard_for_w2_multiband_saturator_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/multiband_saturator_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_multiband_saturator.rs",
        "crates/unbound-daw-dsp/src/nodes/multiband_saturator_adapter.rs",
        "crates/unbound-daw/src/bridge/multiband_saturator_bridge.rs",
        "crates/unbound-daw/src/bridge/multiband_saturator_ops.rs",
        "crates/unbound-daw/src/views/multiband_saturator_studio_ui/mod.rs",
    ];

    let forbidden_comment = ["/", "/"].concat();
    let forbidden_block = ["/", "*"].concat();
    let forbidden_unsafe = ["un", "safe"].concat();
    let forbidden_extern = ["ex", "tern"].concat();
    let forbidden_hashmap = ["Hash", "Map"].concat();
    let forbidden_hashset = ["Hash", "Set"].concat();
    let forbidden_unwrap = [".un", "wrap("].concat();
    let forbidden_expect = [".ex", "pect("].concat();
    let forbidden_panic = ["pa", "nic!("].concat();
    let forbidden_todo = ["to", "do!("].concat();
    let forbidden_unimpl = ["unimple", "mented!("].concat();
    let forbidden_rgba = ["Draw2dColor::", "Rgba"].concat();

    let has_keyword = |text: &str, kw: &str| {
        text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|tok| tok == kw)
    };

    for rel in prod_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read w2 source file");
        assert!(
            !src.contains(&forbidden_comment),
            "line comment found in {rel}"
        );
        assert!(
            !src.contains(&forbidden_block),
            "block comment found in {rel}"
        );
        assert!(
            !has_keyword(&src, &forbidden_unsafe),
            "forbidden kw1 found in {rel}"
        );
        assert!(
            !has_keyword(&src, &forbidden_extern),
            "forbidden kw2 found in {rel}"
        );
        assert!(
            !src.contains(&forbidden_hashmap),
            "forbidden map found in {rel}"
        );
        assert!(
            !src.contains(&forbidden_hashset),
            "forbidden set found in {rel}"
        );
        assert!(!src.contains(&forbidden_unwrap), "unwrap found in {rel}");
        assert!(!src.contains(&forbidden_expect), "expect found in {rel}");
        assert!(!src.contains(&forbidden_panic), "panic found in {rel}");
        assert!(!src.contains(&forbidden_todo), "todo found in {rel}");
        assert!(
            !src.contains(&forbidden_unimpl),
            "unimplemented found in {rel}"
        );
        assert!(!src.contains(&forbidden_rgba), "hardcoded Rgba in {rel}");
    }

    let ui_copy_constants = [
        unbound_daw::views::multiband_saturator_studio_ui::COPY_STUDIO_TITLE_ZH,
        unbound_daw::views::multiband_saturator_studio_ui::COPY_STUDIO_SUBTITLE_ZH,
        unbound_daw::views::multiband_saturator_studio_ui::COPY_STUDIO_ACC_ROOT_ZH,
        unbound_daw::views::multiband_saturator_studio_ui::COPY_STUDIO_ACC_HEADER_ZH,
    ];
    let banned_jargon = [
        "SATEXC", "RFC", "ADAA", "LR4", "THD", "RMS", "JFET", "FFT", "Draw2d", "Rgba", "NaN",
    ];
    for copy in ui_copy_constants {
        for term in banned_jargon {
            assert!(
                !copy.contains(term),
                "internal jargon {term} found in user copy: {copy}"
            );
        }
    }
}
