use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::control_surface_studio_bridge::{
    ControlSurfaceLockFreeBridge, apply_deck_action_and_sync, apply_matrix_action_and_sync,
    apply_rt_telemetry_to_deck, ingest_mcu_bytes_to_deck, ingest_osc_datagram_to_views,
    sync_views_from_core_state,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::control_surface_deck_ui::ControlSurfaceDeckAction;
use unbound_daw::views::control_surface_studio_ui::{
    CONTROL_SURFACE_STUDIO_COMBINED_MAX_PRIMITIVES, CONTROL_SURFACE_STUDIO_HARD_CEILING_PRIMITIVES,
    ControlSurfaceStudioWorkspaceState, KEY_CONTROL_SURFACE_STUDIO_BODY,
    KEY_CONTROL_SURFACE_STUDIO_HEADER, KEY_CONTROL_SURFACE_STUDIO_ROOT, UI_COPY_CATALOG,
    build_control_surface_studio_view, measure_control_surface_studio_render_stats,
};
use unbound_daw::views::midi_learn_matrix_ui::{
    MidiLearnMatrixAction, ResponseCurveKind, TakeoverMode as UiTakeoverMode,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_audio::create_control_surface_rt_channel;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::control_surface_studio_bridge::{
    ControlSurfaceLoadStatus, encode_outbound_mcu_fader, encode_outbound_osc_param,
    load_project_control_surface_or_fallback, showcase_control_surface_state,
    store_project_control_surface_optional,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::control_surface_takeover::ControlSurfaceTakeoverProcessor;
use unbound_daw_dsp::surface_takeover_dsp::{HardwareInputEvent, HardwareInputKind};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("ControlSurfaceStudioW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct ControlSurfaceStudioHarnessApp {
    state: ControlSurfaceStudioWorkspaceState,
    viewport: Vec2,
}

impl ControlSurfaceStudioHarnessApp {
    fn new(state: ControlSurfaceStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for ControlSurfaceStudioHarnessApp {
    type State = ControlSurfaceStudioWorkspaceState;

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
        build_control_surface_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_protocol_dsp_bridge_ui_loopback() {
    let mut project = make_test_project();
    let core_initial = showcase_control_surface_state();
    store_project_control_surface_optional(&mut project, Some(&core_initial))
        .expect("persist control surface state");
    let (loaded, status) = load_project_control_surface_or_fallback(&project);
    assert_eq!(status, ControlSurfaceLoadStatus::Loaded);

    let mut ws_state = ControlSurfaceStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    ws_state.core_state = loaded;
    sync_views_from_core_state(
        &ws_state.core_state,
        &mut ws_state.deck_state,
        &mut ws_state.matrix_state,
    );
    assert_eq!(ws_state.matrix_state.mappings.len(), 6);

    apply_deck_action_and_sync(
        &mut ws_state.core_state,
        &mut ws_state.deck_state,
        &ControlSurfaceDeckAction::ShiftBank { delta_tracks: 8 },
    );
    assert_eq!(
        ws_state.core_state.bank.offset,
        ws_state.deck_state.bank_offset
    );

    apply_matrix_action_and_sync(
        &mut ws_state.core_state,
        &mut ws_state.matrix_state,
        &MidiLearnMatrixAction::SetResponseCurve(ResponseCurveKind::Exp),
    );
    apply_matrix_action_and_sync(
        &mut ws_state.core_state,
        &mut ws_state.matrix_state,
        &MidiLearnMatrixAction::SetTakeoverMode(UiTakeoverMode::ValueScaling),
    );

    let mcu_bytes = encode_outbound_mcu_fader(0, 0.88).expect("encode mcu fader");
    assert_eq!(
        ingest_mcu_bytes_to_deck(&mcu_bytes, &mut ws_state.deck_state),
        1
    );

    let osc_bytes =
        encode_outbound_osc_param("/mixer/master/volume", 0.64).expect("encode osc master");
    let osc_handled = ingest_osc_datagram_to_views(
        &osc_bytes,
        &ws_state.core_state,
        &mut ws_state.deck_state,
        &mut ws_state.matrix_state,
    );
    assert!(osc_handled >= 1);
    assert!((ws_state.deck_state.master.fader_norm - 0.64).abs() < 1e-4);

    let bridge = ControlSurfaceLockFreeBridge::new();
    let gen_views = bridge.publish_from_views(&ws_state.deck_state, &ws_state.matrix_state);
    assert!(gen_views >= 1);

    let mut proc = ControlSurfaceTakeoverProcessor::new(48_000.0);
    proc.enqueue_hardware_event(
        0,
        HardwareInputEvent::new(0, HardwareInputKind::HostTargetChanged(0.52)),
    );
    let (mut rt, mut ui_rx) = create_control_surface_rt_channel(proc);
    let in_l = [0.25_f32; BLOCK_FRAMES];
    let in_r = [0.25_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..8 {
        rt.process_rt_block(&in_l, &in_r, &mut out_l, &mut out_r);
    }
    let rt_snap = ui_rx.pull_latest();
    let gen_rt = bridge.publish_rt_telemetry(&rt_snap);
    assert!(gen_rt > gen_views);
    apply_rt_telemetry_to_deck(&rt_snap, &mut ws_state.deck_state);

    let bridge_snap = bridge.snapshot();
    assert!(bridge_snap.strip_faders.iter().all(|v| v.is_finite()));
    assert!(bridge_snap.master_fader.is_finite());
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.control_surface_studio_drawer_active);
    ws.layout.select_control_surface_studio_tab();
    assert!(ws.layout.control_surface_studio_drawer_active);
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
    assert!(summary.control_surface_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "control_surface_studio");

    let viewport = Vec2::new(1280.0, 1060.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        for state in [
            ControlSurfaceStudioWorkspaceState::showcase_for_theme(theme_id),
            ControlSurfaceStudioWorkspaceState::full_load_stress_for_theme(theme_id),
        ] {
            let stats = measure_control_surface_studio_render_stats(&state, viewport, theme_id);
            assert!(stats.total_primitives > 0);
            assert!(
                stats.total_primitives <= CONTROL_SURFACE_STUDIO_COMBINED_MAX_PRIMITIVES,
                "theme {:?} exceeded 2350 combined budget: {}",
                theme_id,
                stats.total_primitives
            );
            assert!(stats.total_primitives <= CONTROL_SURFACE_STUDIO_HARD_CEILING_PRIMITIVES);
        }
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("UNBOUND_DAW_W2_SURFACE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create control surface studio capture dir");
    }

    let width = 1280_u32;
    let height = 1060_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("control_surface_studio_dark_1280x1060", DawThemeId::Dark),
        ("control_surface_studio_light_1280x1060", DawThemeId::Light),
        (
            "control_surface_studio_warm_analog_1280x1060",
            DawThemeId::WarmAnalog,
        ),
        (
            "control_surface_studio_high_contrast_1280x1060",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = ControlSurfaceStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = ControlSurfaceStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render control surface studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_CONTROL_SURFACE_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_CONTROL_SURFACE_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_CONTROL_SURFACE_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save control surface studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_and_copy_guard_for_w2_surface_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/control_surface_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_control_surface_takeover.rs",
        "crates/unbound-daw-dsp/src/nodes/control_surface_takeover.rs",
        "crates/unbound-daw-audio/src/control_surface_rt.rs",
        "crates/unbound-daw/src/bridge/control_surface_studio_bridge.rs",
        "crates/unbound-daw/src/views/control_surface_studio_ui/mod.rs",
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
    let forbidden_rgba = ["Draw2dColor::", "Rgba"].concat();
    let forbidden_rgba8 = ["Rgba8::", "new"].concat();

    let has_keyword = |text: &str, kw: &str| {
        text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|tok| tok == kw)
    };

    for rel in prod_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read w2 surface source file");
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
        assert!(!src.contains(&forbidden_rgba), "hardcoded Rgba in {rel}");
        assert!(!src.contains(&forbidden_rgba8), "hardcoded Rgba8 in {rel}");
    }

    for copy in UI_COPY_CATALOG {
        assert!(!copy.is_empty());
        assert!(copy.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        for jargon in [
            "RFC", "Wave-", "MCU", "OSC", "NRPN", "SysEx", "FNV", "DSP", "Draw2d", "Rgba", "NaN",
            "TODO", "FIXME", "M12", "W4", "W5",
        ] {
            assert!(!copy.contains(jargon), "internal jargon {jargon} in {copy}");
        }
    }
}
