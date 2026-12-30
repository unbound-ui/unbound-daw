use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::expression_map_studio_bridge::{
    ExpressionMapLockFreeBridge, feed_telemetry_to_views, sync_views_from_studio_state,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::expression_map_studio_ui::{
    COPY_STUDIO_ACC_HEADER_ZH, COPY_STUDIO_ACC_ROOT_ZH, COPY_STUDIO_SUBTITLE_ZH,
    COPY_STUDIO_TITLE_ZH, EXPRESSION_MAP_STUDIO_HARD_CEILING, EXPRESSION_MAP_STUDIO_TARGET_BUDGET,
    ExpressionMapStudioWorkspaceState, KEY_EXPRESSION_MAP_STUDIO_BODY,
    KEY_EXPRESSION_MAP_STUDIO_HEADER, KEY_EXPRESSION_MAP_STUDIO_ROOT,
    build_expression_map_studio_view, measure_expression_map_studio_render_stats,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::expression_map_compiler::{
    ArticulationSpanInput, LegatoConfig, TempoSegment, TimelineNoteInput,
};
use unbound_daw_core::expression_map_model::{ExpressionMapsStudioState, OrchestralSectionPreset};
use unbound_daw_core::expression_map_studio_bridge::{
    compile_preset_timeline, load_project_expression_maps, preset_by_section,
    store_project_expression_maps_optional,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::expression_map_rt_dsp::ExpressionMapRtConfig;
use unbound_daw_dsp::nodes::ExpressionMapStudioNode;

fn make_test_project() -> Project {
    let name = NonEmptyString::new("ExpressionMapStudioW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct ExpressionMapStudioHarnessApp {
    state: ExpressionMapStudioWorkspaceState,
    viewport: Vec2,
}

impl ExpressionMapStudioHarnessApp {
    fn new(state: ExpressionMapStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for ExpressionMapStudioHarnessApp {
    type State = ExpressionMapStudioWorkspaceState;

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
        build_expression_map_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_compiler_bridge_dsp_ui_and_undo_redo_roundtrip() {
    let mut project = make_test_project();
    let mut ws_state = ExpressionMapStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let lock_free = ExpressionMapLockFreeBridge::new();

    let mut studio = ExpressionMapsStudioState::default_with_builtin_presets();
    studio.global_lookahead_enabled = true;
    studio.refresh_checksum().expect("refresh checksum");
    store_project_expression_maps_optional(&mut project, Some(&studio)).expect("persist state");

    let loaded = load_project_expression_maps(&project)
        .expect("load state")
        .expect("state present");
    assert_eq!(loaded.presets.len(), 5);
    assert_eq!(
        loaded.checksum_fnv1a,
        loaded.compute_checksum().expect("checksum")
    );

    let strings = preset_by_section(&loaded, OrchestralSectionPreset::StringsSoloAndEnsemble)
        .expect("strings preset");
    let first_slot_id = *strings.slots.keys().next().expect("slot present");
    let compiled = compile_preset_timeline(
        strings,
        vec![TimelineNoteInput {
            note_id: 10,
            start_tick: 480,
            duration_ticks: 960,
            pitch: 62,
            velocity: 92,
            channel: 0,
            attribute_slot_ids: Vec::new(),
        }],
        vec![ArticulationSpanInput {
            start_tick: 0,
            end_tick: Some(3840),
            slot_id: first_slot_id,
            channel: Some(0),
        }],
        vec![TempoSegment {
            start_tick: 0,
            start_bpm: 120.0,
            end_bpm: None,
            time_signature_num: 4,
            time_signature_den: 4,
        }],
        960,
        48_000,
        0,
        LegatoConfig::default(),
        true,
    )
    .expect("compile timeline");
    assert!(!compiled.events.is_empty());

    let mut dsp_node =
        ExpressionMapStudioNode::new(48_000.0, ExpressionMapRtConfig::default(), false);
    lock_free.request_remote_pad(first_slot_id, 26, 0, 108);
    lock_free.set_cc_targets(0.82, 0.91, 0.44);
    assert!(lock_free.apply_pending_ui_commands_to_dsp(&mut dsp_node));

    let in_l = [0.4_f64; BLOCK_FRAMES];
    let in_r = [-0.4_f64; BLOCK_FRAMES];
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    for _ in 0..4 {
        dsp_node.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0..BLOCK_FRAMES);
    }
    lock_free.publish_from_dsp_node(&dsp_node);

    let snap = lock_free.snapshot();
    assert_eq!(snap.active_slot_id, first_slot_id);
    assert_eq!(snap.last_keyswitch_pitch, 26);
    assert!(snap.frame_counter >= 1);

    sync_views_from_studio_state(
        &loaded,
        &mut ws_state.lane_state,
        &mut ws_state.matrix_state,
    );
    feed_telemetry_to_views(&snap, &mut ws_state.lane_state, &mut ws_state.matrix_state);
    assert_eq!(
        ws_state.matrix_state.telemetry.active_slot_id,
        first_slot_id
    );

    let mut shell_bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    let _ = shell_bridge
        .expression_map_studio_commit("初始化演奏法映射库", Some(studio.clone()))
        .expect("commit initial state");
    let health = shell_bridge.expression_map_studio_health_check();
    assert!(health.present);
    assert!(health.valid_schema);
    assert!(health.checksum_valid);

    let mut updated = studio.clone();
    updated.global_lookahead_enabled = false;
    updated
        .refresh_checksum()
        .expect("refresh updated checksum");
    let _ = shell_bridge
        .expression_map_studio_commit("切换全局预读取", Some(updated.clone()))
        .expect("commit updated state");
    assert!(
        !shell_bridge
            .expression_map_studio_load()
            .expect("load updated")
            .expect("present")
            .global_lookahead_enabled
    );

    let _ = shell_bridge.expression_map_studio_undo().expect("undo");
    assert!(
        shell_bridge
            .expression_map_studio_load()
            .expect("load undo")
            .expect("present")
            .global_lookahead_enabled
    );

    let _ = shell_bridge.expression_map_studio_redo().expect("redo");
    assert!(
        !shell_bridge
            .expression_map_studio_load()
            .expect("load redo")
            .expect("present")
            .global_lookahead_enabled
    );
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.expression_map_studio_drawer_active);
    ws.layout.select_expression_map_studio_tab();
    assert!(ws.layout.expression_map_studio_drawer_active);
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
    assert!(summary.expression_map_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "expression_map_studio");

    let viewport = Vec2::new(1600.0, 960.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = ExpressionMapStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_expression_map_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= EXPRESSION_MAP_STUDIO_TARGET_BUDGET,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= EXPRESSION_MAP_STUDIO_HARD_CEILING);
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("EXPMAP_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create expression map studio capture dir");
    }

    let width = 1600_u32;
    let height = 960_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("expression_map_studio_dark_1600x960", DawThemeId::Dark),
        ("expression_map_studio_light_1600x960", DawThemeId::Light),
        (
            "expression_map_studio_warm_analog_1600x960",
            DawThemeId::WarmAnalog,
        ),
        (
            "expression_map_studio_high_contrast_1600x960",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = ExpressionMapStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = ExpressionMapStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render expression map studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_EXPRESSION_MAP_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_EXPRESSION_MAP_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_EXPRESSION_MAP_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save expression map studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_and_copy_guard_for_w2_expression_map_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/expression_map_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_expression_map_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/expression_map_studio_adapter.rs",
        "crates/unbound-daw/src/bridge/expression_map_studio_bridge.rs",
        "crates/unbound-daw/src/bridge/expression_map_studio_ops.rs",
        "crates/unbound-daw/src/views/expression_map_studio_ui/mod.rs",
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
        "EXPMAP", "RFC", "FDB", "DSP", "FFT", "Draw2d", "Rgba", "NaN", "FNV",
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
