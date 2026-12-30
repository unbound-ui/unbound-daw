use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::adaptive_music_bridge::{
    AdaptiveMusicLockFreeBridge, feed_adaptive_telemetry_to_views,
    sync_adaptive_views_from_document,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::adaptive_music_graph_ui::AdaptiveMusicGraphUiState;
use unbound_daw::views::adaptive_music_studio_ui::{
    ADAPTIVE_MUSIC_STUDIO_HARD_CEILING, ADAPTIVE_MUSIC_STUDIO_TARGET_BUDGET,
    AdaptiveMusicStudioWorkspaceState, COPY_STUDIO_ACC_HEADER_ZH, COPY_STUDIO_ACC_ROOT_ZH,
    COPY_STUDIO_SUBTITLE_ZH, COPY_STUDIO_TITLE_ZH, KEY_ADAPTIVE_MUSIC_STUDIO_BODY,
    KEY_ADAPTIVE_MUSIC_STUDIO_HEADER, KEY_ADAPTIVE_MUSIC_STUDIO_ROOT,
    build_adaptive_music_studio_view, measure_adaptive_music_studio_render_stats,
};
use unbound_daw::views::rtpc_transition_panel_ui::RtpcTransitionPanelState;
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::adaptive_music_studio_bridge::{
    AdaptiveMusicExtensionHealth, audit_adaptive_music_document,
    default_adaptive_music_showcase_document, export_document_scenario_csv,
    export_document_scenario_json, run_document_scenario_script,
};
use unbound_daw_core::adaptive_transition_planner::{ScenarioEventAction, ScenarioScriptEvent};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::adaptive_music_rt_dsp::CrossfadeCurveKind;
use unbound_daw_dsp::nodes::AdaptiveMusicStudioNode;
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("游戏交互动态音乐端到端工程").expect("valid name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct AdaptiveMusicStudioHarnessApp {
    state: AdaptiveMusicStudioWorkspaceState,
    viewport: Vec2,
}

impl AdaptiveMusicStudioHarnessApp {
    fn new(state: AdaptiveMusicStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for AdaptiveMusicStudioHarnessApp {
    type State = AdaptiveMusicStudioWorkspaceState;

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
        build_adaptive_music_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn core_planner_bridge_dsp_ui_and_undo_redo_end_to_end() {
    let mut doc = default_adaptive_music_showcase_document().expect("showcase doc");
    assert!(audit_adaptive_music_document(&doc).is_empty());

    let events = vec![
        ScenarioScriptEvent {
            time_samples: 2_400,
            action: ScenarioEventAction::SetRtpc {
                rtpc_id: 1,
                value: 82.0,
            },
            note_zh: "战斗烈度拉升".to_string(),
        },
        ScenarioScriptEvent {
            time_samples: 9_600,
            action: ScenarioEventAction::SetState {
                group_id: 1,
                value_id: 3,
            },
            note_zh: "切入遭遇战".to_string(),
        },
        ScenarioScriptEvent {
            time_samples: 19_200,
            action: ScenarioEventAction::TriggerStinger { stinger_id: 1 },
            note_zh: "暴击提示音".to_string(),
        },
    ];
    let timeline =
        run_document_scenario_script(&doc, &events, 48_000, 96_000).expect("scenario replay");
    let json_text = export_document_scenario_json(&timeline).expect("export json");
    let csv_text = export_document_scenario_csv(&timeline);
    assert!(json_text.contains("checksum_fnv1a"));
    assert!(csv_text.contains("sequence_index"));

    let lf_bridge = AdaptiveMusicLockFreeBridge::new();
    lf_bridge.set_rtpc_target_norm(0, 0.88);
    lf_bridge.request_segment_transition(2, 128);
    lf_bridge.request_stinger_trigger(0);

    let mut rt_cmds = Vec::new();
    lf_bridge.drain_rt_commands(64, &mut rt_cmds);
    assert_eq!(rt_cmds.len(), 3);

    let mut dsp_node = AdaptiveMusicStudioNode::new(
        48_000.0,
        RenderSeed::new(0xAD49_0650),
        CrossfadeCurveKind::EqualPowerCosSin,
        24.0,
        18.0,
        -6.0,
        false,
    )
    .expect("create dsp node");
    for &cmd in &rt_cmds {
        assert!(dsp_node.push_rt_command(cmd));
    }

    let in_l = [0.0_f64; BLOCK_FRAMES];
    let in_r = [0.0_f64; BLOCK_FRAMES];
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    for _ in 0..4 {
        dsp_node.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0..BLOCK_FRAMES);
    }
    let tel = dsp_node.last_telemetry();
    lf_bridge.publish_telemetry(tel);
    let snap = lf_bridge.read_telemetry();
    assert_eq!(snap.active_segment_id, tel.active_segment_id);

    let mut graph_state = AdaptiveMusicGraphUiState::demo_showcase(DawThemeId::Dark);
    let mut panel_state = RtpcTransitionPanelState::demo_full_load(DawThemeId::Dark);
    sync_adaptive_views_from_document(&doc, &mut graph_state, &mut panel_state);
    feed_adaptive_telemetry_to_views(&snap, &mut graph_state, &mut panel_state);
    assert!(!graph_state.nodes.is_empty());
    assert!(!panel_state.faders.is_empty());

    let mut shell_bridge = ShellEngineBridge::new().expect("create shell bridge");
    assert_eq!(
        shell_bridge.adaptive_music_studio_health_check(),
        AdaptiveMusicExtensionHealth::Missing
    );
    let _ = shell_bridge
        .adaptive_music_studio_commit("初始化交互动态音乐工程", Some(doc.clone()))
        .expect("commit doc");
    assert!(matches!(
        shell_bridge.adaptive_music_studio_health_check(),
        AdaptiveMusicExtensionHealth::Valid {
            schema_version: 1,
            segment_count: 5,
            ..
        }
    ));

    doc.title_zh = "首领战交互配乐修订".to_string();
    doc.refresh_checksum().expect("refresh checksum");
    let _ = shell_bridge
        .adaptive_music_studio_commit("更新交互音乐标题", Some(doc.clone()))
        .expect("commit update");
    assert_eq!(
        shell_bridge
            .adaptive_music_studio_load()
            .expect("load updated")
            .expect("present")
            .title_zh,
        "首领战交互配乐修订"
    );

    let _ = shell_bridge.adaptive_music_studio_undo().expect("undo");
    assert_eq!(
        shell_bridge
            .adaptive_music_studio_load()
            .expect("load undo")
            .expect("present")
            .title_zh,
        "商业级游戏交互动态音乐工程"
    );

    let _ = shell_bridge.adaptive_music_studio_redo().expect("redo");
    assert_eq!(
        shell_bridge
            .adaptive_music_studio_load()
            .expect("load redo")
            .expect("present")
            .title_zh,
        "首领战交互配乐修订"
    );
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.adaptive_music_studio_drawer_active);
    ws.layout.select_adaptive_music_studio_tab();
    assert!(ws.layout.adaptive_music_studio_drawer_active);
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
    assert!(summary.adaptive_music_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "adaptive_music_studio");

    let viewport = Vec2::new(1600.0, 960.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = AdaptiveMusicStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_adaptive_music_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= ADAPTIVE_MUSIC_STUDIO_TARGET_BUDGET,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= ADAPTIVE_MUSIC_STUDIO_HARD_CEILING);
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("ADAPTIVE_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create adaptive music studio capture dir");
    }

    let width = 1600_u32;
    let height = 960_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("adaptive_music_studio_dark_1600x960", DawThemeId::Dark),
        ("adaptive_music_studio_light_1600x960", DawThemeId::Light),
        (
            "adaptive_music_studio_warm_analog_1600x960",
            DawThemeId::WarmAnalog,
        ),
        (
            "adaptive_music_studio_high_contrast_1600x960",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = AdaptiveMusicStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = AdaptiveMusicStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render adaptive music studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ADAPTIVE_MUSIC_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ADAPTIVE_MUSIC_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ADAPTIVE_MUSIC_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save adaptive music studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_and_copy_guard_for_w2_adaptive_music_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/adaptive_music_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_adaptive_music_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/adaptive_music_studio_adapter.rs",
        "crates/unbound-daw/src/bridge/adaptive_music_bridge.rs",
        "crates/unbound-daw/src/bridge/adaptive_music_studio_ops.rs",
        "crates/unbound-daw/src/views/adaptive_music_studio_ui/mod.rs",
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
        COPY_STUDIO_TITLE_ZH,
        COPY_STUDIO_SUBTITLE_ZH,
        COPY_STUDIO_ACC_ROOT_ZH,
        COPY_STUDIO_ACC_HEADER_ZH,
    ];
    let banned_jargon = [
        "ADAPTIVE", "RFC", "FDB", "DSP", "FFT", "Draw2d", "Rgba", "NaN", "FNV", "RTPC",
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
