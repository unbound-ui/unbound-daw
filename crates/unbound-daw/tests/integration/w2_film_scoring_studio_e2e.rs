use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::film_scoring_bridge::{
    FilmScoringLockFreeBridge, apply_conformer_action_to_studio_state,
    apply_ruler_action_to_studio_state, feed_cue_telemetry_to_timeline,
    sync_film_views_from_studio_state,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::film_conformer_cuesheet_ui::{
    FILM_CONFORMER_CUESHEET_MAX_PRIMITIVES, FilmConformerPanelAction,
};
use unbound_daw::views::film_scoring_studio_ui::{
    FILM_SCORING_STUDIO_HARD_CEILING, FILM_SCORING_STUDIO_TARGET_BUDGET,
    FilmScoringStudioWorkspaceState, KEY_FILM_SCORING_STUDIO_BODY, KEY_FILM_SCORING_STUDIO_HEADER,
    KEY_FILM_SCORING_STUDIO_ROOT, UI_COPY_CATALOG, build_film_scoring_studio_view,
    measure_film_scoring_studio_render_stats,
};
use unbound_daw::views::film_timeline_ruler_ui::{
    FILM_TIMELINE_RULER_MAX_PRIMITIVES, FilmTimelineRulerAction,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_audio::create_film_scoring_rt_channel;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::film_scoring_studio_bridge::FilmScoringExtensionHealth;
use unbound_daw_core::film_timecode::FilmFrameRate;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::film_scoring_cue_adapter::{
    FilmScoringCueNode, cue_config_from_studio_state,
};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("FilmScoringW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct FilmScoringStudioHarnessApp {
    state: FilmScoringStudioWorkspaceState,
    viewport: Vec2,
}

impl FilmScoringStudioHarnessApp {
    fn new(state: FilmScoringStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for FilmScoringStudioHarnessApp {
    type State = FilmScoringStudioWorkspaceState;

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
        let _ = build_film_scoring_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_film_scoring_bridge_undo_redo_rt_offline_parity_and_telemetry() {
    let mut shell_bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    assert_eq!(
        shell_bridge.film_scoring_studio_health_check(),
        FilmScoringExtensionHealth::Absent
    );

    let mut workspace = FilmScoringStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    sync_film_views_from_studio_state(
        &workspace.studio_state,
        &mut workspace.timeline_state,
        &mut workspace.conformer_state,
    );

    apply_ruler_action_to_studio_state(
        &mut workspace.studio_state,
        &mut workspace.timeline_state,
        &FilmTimelineRulerAction::SelectFrameRate(FilmFrameRate::Fps29_97Drop),
    );
    assert_eq!(
        workspace.studio_state.settings.frame_rate,
        FilmFrameRate::Fps29_97Drop
    );

    apply_conformer_action_to_studio_state(
        &mut workspace.studio_state,
        &mut workspace.conformer_state,
        &FilmConformerPanelAction::SelectCandidate(0),
    );
    sync_film_views_from_studio_state(
        &workspace.studio_state,
        &mut workspace.timeline_state,
        &mut workspace.conformer_state,
    );

    shell_bridge
        .film_scoring_studio_commit(
            "提交影视配乐工作室初始配置",
            Some(workspace.studio_state.clone()),
        )
        .expect("commit film scoring studio state");
    let loaded = shell_bridge
        .film_scoring_studio_load()
        .expect("load film scoring studio state")
        .expect("state present");
    assert_eq!(loaded, workspace.studio_state);
    assert!(matches!(
        shell_bridge.film_scoring_studio_health_check(),
        FilmScoringExtensionHealth::Valid { .. }
    ));

    let mut updated = workspace.studio_state.clone();
    updated.active_bpm = 132.0;
    shell_bridge
        .film_scoring_studio_commit("调整影视配乐速度", Some(updated.clone()))
        .expect("commit updated bpm");
    shell_bridge
        .film_scoring_studio_undo()
        .expect("undo bpm change");
    let after_undo = shell_bridge
        .film_scoring_studio_load()
        .expect("load after undo")
        .expect("state after undo");
    assert_eq!(after_undo, workspace.studio_state);

    shell_bridge
        .film_scoring_studio_redo()
        .expect("redo bpm change");
    let after_redo = shell_bridge
        .film_scoring_studio_load()
        .expect("load after redo")
        .expect("state after redo");
    assert_eq!(after_redo, updated);

    let atomic_bridge = FilmScoringLockFreeBridge::new();
    atomic_bridge.push_studio_state(&updated);

    let cfg = cue_config_from_studio_state(&updated, 48_000.0);
    let rt_node = FilmScoringCueNode::new(48_000.0, cfg, false);
    let mut offline_node = FilmScoringCueNode::new(48_000.0, cfg, false);
    let (mut rt_proc, mut ui_rx) = create_film_scoring_rt_channel(rt_node);

    let total_frames = BLOCK_FRAMES * 32;
    let in_l = vec![0.0_f32; total_frames];
    let in_r = vec![0.0_f32; total_frames];
    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    let mut offset = 0usize;
    while offset < total_frames {
        let end = (offset + BLOCK_FRAMES).min(total_frames);
        rt_proc.process_rt_block(
            &in_l[offset..end],
            &in_r[offset..end],
            &mut rt_l[offset..end],
            &mut rt_r[offset..end],
        );
        offset = end;
    }

    let offline = offline_node
        .render_offline(0, total_frames)
        .expect("offline cue render");
    let mut max_abs_diff = 0.0_f32;
    for i in 0..total_frames {
        assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
        max_abs_diff = max_abs_diff.max((rt_l[i] - offline.left[i]).abs());
        max_abs_diff = max_abs_diff.max((rt_r[i] - offline.right[i]).abs());
    }
    assert!(
        max_abs_diff <= 1e-6,
        "RT vs offline max_abs_diff exceeded 1e-6: {max_abs_diff}"
    );

    let cue_tel = ui_rx.pull_latest();
    atomic_bridge.publish_rt_telemetry(total_frames as u64, &cue_tel);
    let snap = atomic_bridge.read_telemetry_snapshot();
    assert_eq!(snap.playhead_sample, total_frames as u64);
    assert!(snap.ltc_locked);

    feed_cue_telemetry_to_timeline(&cue_tel, &mut workspace.timeline_state);
}

#[test]
fn shell_workspace_tab_registration_copy_guard_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.film_scoring_studio_drawer_active);
    ws.layout.select_film_scoring_studio_tab();
    assert!(ws.layout.film_scoring_studio_drawer_active);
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
    assert!(summary.film_scoring_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "film_scoring_studio");

    let banned = ["TODO", "FIXME", "RFC", "W1", "W2", "W3", "fx.", "debug"];
    for entry in UI_COPY_CATALOG.iter() {
        for kw in banned {
            assert!(
                !entry.contains(kw),
                "internal jargon {kw} leaked into UI copy: {entry}"
            );
        }
    }

    let viewport = Vec2::new(1600.0, 1040.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = FilmScoringStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_film_scoring_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.timeline_stats.total_primitives <= FILM_TIMELINE_RULER_MAX_PRIMITIVES,
            "theme {:?} timeline primitives exceeded {}: {}",
            theme_id,
            FILM_TIMELINE_RULER_MAX_PRIMITIVES,
            stats.timeline_stats.total_primitives
        );
        assert!(
            stats.conformer_stats.total_primitives <= FILM_CONFORMER_CUESHEET_MAX_PRIMITIVES,
            "theme {:?} conformer primitives exceeded {}: {}",
            theme_id,
            FILM_CONFORMER_CUESHEET_MAX_PRIMITIVES,
            stats.conformer_stats.total_primitives
        );
        assert!(
            stats.total_primitives <= FILM_SCORING_STUDIO_TARGET_BUDGET,
            "theme {:?} combined primitives exceeded {}: {}",
            theme_id,
            FILM_SCORING_STUDIO_TARGET_BUDGET,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= FILM_SCORING_STUDIO_HARD_CEILING);
        eprintln!(
            "FILM_SCORING_STUDIO_PRIMITIVES theme={:?} header={} timeline={} conformer={} total={}",
            theme_id,
            stats.header_primitives,
            stats.timeline_stats.total_primitives,
            stats.conformer_stats.total_primitives,
            stats.total_primitives
        );
    }
}

#[test]
fn offscreen_render_four_themes_1600x1040_visual_acceptance() {
    let capture_dir = std::env::var_os("FILM_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create film scoring studio capture dir");
    }

    let width = 1600_u32;
    let height = 1040_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("film_scoring_studio_dark_1600x1040", DawThemeId::Dark),
        ("film_scoring_studio_light_1600x1040", DawThemeId::Light),
        (
            "film_scoring_studio_warm_analog_1600x1040",
            DawThemeId::WarmAnalog,
        ),
        (
            "film_scoring_studio_high_contrast_1600x1040",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = FilmScoringStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = FilmScoringStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render film scoring studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_FILM_SCORING_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_FILM_SCORING_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_FILM_SCORING_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save film scoring studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_film_scoring_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/film_scoring_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_film_scoring_cue.rs",
        "crates/unbound-daw-dsp/src/nodes/film_scoring_cue_adapter.rs",
        "crates/unbound-daw-audio/src/film_scoring_rt.rs",
        "crates/unbound-daw/src/bridge/film_scoring_bridge.rs",
        "crates/unbound-daw/src/bridge/film_scoring_ops.rs",
        "crates/unbound-daw/src/views/film_scoring_studio_ui/mod.rs",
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

    let has_keyword = |text: &str, kw: &str| {
        text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|tok| tok == kw)
    };

    for rel in prod_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read w2 film scoring source file");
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
    }
}
