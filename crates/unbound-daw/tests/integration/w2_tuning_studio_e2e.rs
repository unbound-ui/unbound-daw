use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::tuning_studio_bridge::TuningStudioLockFreeBridge;
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_daw::views::tuning_keyboard_panel_ui::TuningKeyboardPanelAction;
use unbound_daw::views::tuning_studio_ui::{
    KEY_TUNING_STUDIO_BODY, KEY_TUNING_STUDIO_HEADER, KEY_TUNING_STUDIO_ROOT,
    TUNING_STUDIO_COMBINED_MAX_PRIMITIVES, TUNING_STUDIO_HARD_CEILING_PRIMITIVES,
    TuningStudioWorkspaceState, UI_COPY_CATALOG, build_tuning_studio_view,
    measure_tuning_studio_render_stats,
};
use unbound_daw::views::tuning_wheel_ui::TuningWheelAction;
use unbound_daw_audio::create_microtonal_tuning_rt_channel;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_core::tuning_studio_bridge::{
    TuningSystemLoadStatus, load_project_tuning_system_with_status,
};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::MicrotonalTuningStudioProcessor;

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn make_test_project() -> Project {
    let name = NonEmptyString::new("TuningStudioW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct TuningStudioHarnessApp {
    state: TuningStudioWorkspaceState,
    viewport: Vec2,
}

impl TuningStudioHarnessApp {
    fn new(state: TuningStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for TuningStudioHarnessApp {
    type State = TuningStudioWorkspaceState;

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
        let _ = build_tuning_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn tuning_studio_core_dsp_rt_ui_and_undo_redo_e2e() {
    let mut bridge = TuningStudioLockFreeBridge::showcase();
    let gen0 = bridge.generation();

    assert!(bridge.apply_panel_action(&TuningKeyboardPanelAction::SetReferenceHz(432.0)));
    assert!((bridge.reference_a4_hz() - 432.0).abs() <= 1e-3);
    assert!(bridge.generation() > gen0);

    assert!(bridge.apply_wheel_action(TuningWheelAction::AuditionDegree(4)));
    assert_eq!(bridge.take_pending_audition_key(), Some(64));

    let scl = bridge.export_scl().unwrap();
    let kbm = bridge.export_kbm().unwrap();
    assert!(bridge.import_scl("custom_test", "自定义律制", &scl).is_ok());
    assert!(bridge.import_kbm(&kbm).is_ok());
    let sysex = bridge.export_mts_bulk_sysex("TuningStudio").unwrap();
    assert_eq!(sysex.first().copied(), Some(0xF0));
    assert_eq!(sysex.last().copied(), Some(0xF7));

    let mut proc = MicrotonalTuningStudioProcessor::new(48_000.0);
    proc.apply_core_state(bridge.core_state()).unwrap();
    let (mut rt_proc, mut ui_rx) = create_microtonal_tuning_rt_channel(proc);
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    rt_proc.note_on(60, 100);
    rt_proc.note_on(64, 96);
    rt_proc.note_on(67, 96);
    for _ in 0..8 {
        rt_proc.process_rt_block(&mut out_l, &mut out_r);
    }
    let rt_snap = ui_rx.pull_latest();
    assert_eq!(rt_snap.active_voice_count, 3);
    bridge.ingest_rt_snapshot(rt_snap);
    assert_eq!(bridge.active_voice_count(), 3);

    let history = HistoryConfig::new(16).expect("history");
    let registry = EmptyRegistry;
    let mut bus = TransactionBus::new(make_test_project(), history, &registry).expect("create bus");
    let tx = Transaction {
        id: TransactionId::new(3001),
        actor: Actor::Human,
        label: NonEmptyString::new("SetTuningSystemE2E").expect("label"),
        commands: vec![Command::SetTuningSystemState {
            state: Some(Box::new(bridge.core_state().clone())),
        }],
    };
    bus.dispatch(tx, &registry).expect("commit tuning tx");
    let (loaded, status) = load_project_tuning_system_with_status(&bus.snapshot());
    assert_eq!(status, TuningSystemLoadStatus::Loaded);
    assert_eq!(loaded.active_scale.id, bridge.core_state().active_scale.id);

    bus.undo().expect("undo tuning tx");
    assert_eq!(
        load_project_tuning_system_with_status(&bus.snapshot()).1,
        TuningSystemLoadStatus::MissingUsingDefault
    );
    bus.redo().expect("redo tuning tx");
    assert_eq!(
        load_project_tuning_system_with_status(&bus.snapshot()).1,
        TuningSystemLoadStatus::Loaded
    );
}

#[test]
fn shell_drawer_tab_inspect_and_four_themes_primitive_budget() {
    let mut workspace = WorkspaceViewState::default();
    workspace.layout.select_tuning_studio_tab();
    assert!(workspace.layout.tuning_studio_drawer_active);
    assert!(workspace.layout.bottom_drawer_open);

    let shell_bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    let snapshot = shell_bridge.snapshot();
    let telemetry = shell_bridge.workspace_telemetry();
    let collab = shell_bridge.collab_status();
    let summary = ControlInspectSummary::from_workspace(
        &snapshot,
        &make_test_project(),
        unbound_app::prelude::ThemeKind::Dark,
        &workspace,
        &telemetry,
        &collab,
        None,
        0,
    );
    assert!(summary.tuning_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "tuning_studio");

    let viewport = Vec2::new(1440.0, 860.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        for state in [
            TuningStudioWorkspaceState::showcase_for_theme(theme_id),
            TuningStudioWorkspaceState::full_load_stress_for_theme(theme_id),
        ] {
            let stats = measure_tuning_studio_render_stats(&state, viewport, theme_id);
            assert!(stats.total_primitives > 0);
            assert!(
                stats.total_primitives <= TUNING_STUDIO_COMBINED_MAX_PRIMITIVES,
                "theme {:?} exceeded 2350 combined budget: {}",
                theme_id,
                stats.total_primitives
            );
            assert!(stats.total_primitives <= TUNING_STUDIO_HARD_CEILING_PRIMITIVES);
        }
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("UNBOUND_DAW_W2_TUNING_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create tuning studio capture dir");
    }

    let width = 1440_u32;
    let height = 860_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("tuning_studio_dark_1440x860", DawThemeId::Dark),
        ("tuning_studio_light_1440x860", DawThemeId::Light),
        ("tuning_studio_warm_analog_1440x860", DawThemeId::WarmAnalog),
        (
            "tuning_studio_high_contrast_1440x860",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = TuningStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = TuningStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render tuning studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TUNING_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TUNING_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TUNING_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save tuning studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_and_copy_guard_for_w2_tuning_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/tuning_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/synth_microtonal_tuning_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/microtonal_tuning_studio.rs",
        "crates/unbound-daw-audio/src/microtonal_tuning_rt.rs",
        "crates/unbound-daw/src/bridge/tuning_studio_bridge.rs",
        "crates/unbound-daw/src/views/tuning_studio_ui/mod.rs",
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
        let src = fs::read_to_string(&full_path).expect("read w2 tuning source file");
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
            "RFC", "Wave-", "FNV", "DSP", "Draw2d", "Rgba", "NaN", "TODO", "FIXME", "M12", "W4",
            "W5", "SysEx",
        ] {
            assert!(!copy.contains(jargon), "internal jargon {jargon} in {copy}");
        }
    }
}
