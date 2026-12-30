use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::modfx_studio_bridge::{
    ModFxLockFreeBridge, dispatch_delay_canvas_intent_bridged, dispatch_mod_console_intent_bridged,
    feed_telemetry_to_modfx_views, sync_views_from_modfx_state,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::mod_fx_routing_console_ui::{
    ConsoleColorMode, MODFX_CONSOLE_MAX_PRIMITIVES, ModConsoleIntent,
};
use unbound_daw::views::modfx_studio_ui::{
    KEY_MODFX_STUDIO_BODY, KEY_MODFX_STUDIO_HEADER, KEY_MODFX_STUDIO_ROOT,
    MODFX_STUDIO_HARD_CEILING, MODFX_STUDIO_TARGET_BUDGET, ModFxStudioWorkspaceState,
    UI_COPY_CATALOG, build_modfx_studio_view, measure_modfx_studio_render_stats,
};
use unbound_daw::views::multitap_delay_canvas_ui::{
    DelayCanvasIntent, MODFX_CANVAS_MAX_PRIMITIVES,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::model::Project;
use unbound_daw_core::multitap_delay_mod_model::{MODFX_EXTENSION_KEY, ModFxProjectState};
use unbound_daw_core::multitap_mod_fx_studio_bridge::{
    DEFAULT_MODFX_BPM, DEFAULT_MODFX_SAMPLE_RATE_HZ, ModFxStudioCommand, ModFxUndoHistory,
    active_patch, compile_model_patch_plan, factory_preset_model_patches_24,
    load_or_default_mod_fx_project, save_and_verify_mod_fx_project,
};
use unbound_daw_core::multitap_rhythm_mod_planner::MODFX_FACTORY_PRESET_COUNT;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::RenderSeed;
use unbound_daw_dsp::multitap_bbd_mod_dsp::MultiTapBbdModDspEngine;
use unbound_daw_dsp::nodes::multitap_bbd_mod_adapter::{
    core_patch_to_dsp_snapshot, core_plan_to_dsp_plan,
};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("ModFxW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct ModFxStudioHarnessApp {
    state: ModFxStudioWorkspaceState,
    viewport: Vec2,
}

impl ModFxStudioHarnessApp {
    fn new(state: ModFxStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for ModFxStudioHarnessApp {
    type State = ModFxStudioWorkspaceState;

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
        let _ = build_modfx_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_24_presets_tap_drag_filter_curve_bridge_dsp_rt_parity_and_json_fnv1a() {
    let mut project = make_test_project();
    let presets = factory_preset_model_patches_24();
    assert_eq!(presets.len(), MODFX_FACTORY_PRESET_COUNT);

    let mut project_state = ModFxProjectState::default();
    let mut history = ModFxUndoHistory::new();
    for (idx, preset) in presets.iter().enumerate() {
        history
            .execute(
                &mut project_state,
                &ModFxStudioCommand::LoadFactoryPresetByIndex { index: idx },
            )
            .expect("load preset");
        assert_eq!(active_patch(&project_state).patch_id, preset.patch_id);
        let plan = compile_model_patch_plan(
            active_patch(&project_state),
            DEFAULT_MODFX_BPM,
            DEFAULT_MODFX_SAMPLE_RATE_HZ,
            0.0,
        )
        .expect("compile preset plan");
        assert_ne!(plan.plan_hash_fnv1a64, 0);
    }

    let mut workspace_state = ModFxStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    workspace_state.project_state = project_state;
    let bridge = ModFxLockFreeBridge::new();

    sync_views_from_modfx_state(
        &workspace_state.project_state,
        &mut workspace_state.canvas_state,
        &mut workspace_state.console_state,
    );
    let gen0 = bridge
        .compile_and_publish_state(
            &workspace_state.project_state,
            DEFAULT_MODFX_BPM,
            DEFAULT_MODFX_SAMPLE_RATE_HZ,
            0.0,
        )
        .expect("publish initial plan");
    assert!(gen0 >= 1);

    for tap_idx in 0..16u8 {
        let delay_norm = 0.06 + (f32::from(tap_idx) / 16.0) * 0.88;
        let gain_db = -1.5 - f32::from(tap_idx) * 0.75;
        let next_gen = dispatch_delay_canvas_intent_bridged(
            &mut workspace_state.project_state,
            &mut workspace_state.canvas_state,
            &mut workspace_state.console_state,
            &bridge,
            DelayCanvasIntent::MoveTap {
                tap_index: tap_idx,
                delay_norm,
                gain_db,
            },
            DEFAULT_MODFX_BPM,
            DEFAULT_MODFX_SAMPLE_RATE_HZ,
            0.25 * f64::from(tap_idx),
        )
        .expect("drag tap");
        assert!(next_gen > gen0);
    }

    let _ = dispatch_delay_canvas_intent_bridged(
        &mut workspace_state.project_state,
        &mut workspace_state.canvas_state,
        &mut workspace_state.console_state,
        &bridge,
        DelayCanvasIntent::SetFeedbackLowCutHz(140.0),
        DEFAULT_MODFX_BPM,
        DEFAULT_MODFX_SAMPLE_RATE_HZ,
        1.0,
    )
    .expect("drag feedback low cut");

    let _ = dispatch_delay_canvas_intent_bridged(
        &mut workspace_state.project_state,
        &mut workspace_state.canvas_state,
        &mut workspace_state.console_state,
        &bridge,
        DelayCanvasIntent::SetFeedbackHighCutHz(6800.0),
        DEFAULT_MODFX_BPM,
        DEFAULT_MODFX_SAMPLE_RATE_HZ,
        1.5,
    )
    .expect("drag feedback high cut");

    let _ = dispatch_delay_canvas_intent_bridged(
        &mut workspace_state.project_state,
        &mut workspace_state.canvas_state,
        &mut workspace_state.console_state,
        &bridge,
        DelayCanvasIntent::SetFeedbackResonanceQ(2.4),
        DEFAULT_MODFX_BPM,
        DEFAULT_MODFX_SAMPLE_RATE_HZ,
        2.0,
    )
    .expect("drag feedback resonance q");

    let _ = dispatch_mod_console_intent_bridged(
        &mut workspace_state.project_state,
        &mut workspace_state.canvas_state,
        &mut workspace_state.console_state,
        &bridge,
        ModConsoleIntent::SetColorMode(ConsoleColorMode::VintageBbd),
        DEFAULT_MODFX_BPM,
        DEFAULT_MODFX_SAMPLE_RATE_HZ,
        2.5,
    )
    .expect("set color mode");

    let _ = dispatch_mod_console_intent_bridged(
        &mut workspace_state.project_state,
        &mut workspace_state.canvas_state,
        &mut workspace_state.console_state,
        &bridge,
        ModConsoleIntent::SetDriveDb(8.5),
        DEFAULT_MODFX_BPM,
        DEFAULT_MODFX_SAMPLE_RATE_HZ,
        3.0,
    )
    .expect("set drive db");

    let seed = RenderSeed::new(2026_0855);
    let mut rt_engine =
        MultiTapBbdModDspEngine::new(DEFAULT_MODFX_SAMPLE_RATE_HZ, seed).expect("rt engine");
    assert!(bridge.apply_pending_plan_rt(&mut rt_engine));

    let final_patch = active_patch(&workspace_state.project_state);
    let final_core_plan = compile_model_patch_plan(
        final_patch,
        DEFAULT_MODFX_BPM,
        DEFAULT_MODFX_SAMPLE_RATE_HZ,
        3.0,
    )
    .expect("compile final plan");
    let dsp_patch = core_patch_to_dsp_snapshot(final_patch);
    let dsp_plan = core_plan_to_dsp_plan(&final_core_plan);

    let mut offline_engine =
        MultiTapBbdModDspEngine::new(DEFAULT_MODFX_SAMPLE_RATE_HZ, seed).expect("offline engine");
    offline_engine.apply_plan_and_params(&dsp_patch, &dsp_plan);

    const TOTAL_FRAMES: usize = 512;
    const CHUNK_FRAMES: usize = 64;
    let mut in_l = [0.0_f32; TOTAL_FRAMES];
    let mut in_r = [0.0_f32; TOTAL_FRAMES];
    let mut sc_l = [0.0_f32; TOTAL_FRAMES];
    let mut sc_r = [0.0_f32; TOTAL_FRAMES];
    for i in 0..TOTAL_FRAMES {
        let t = i as f32 / DEFAULT_MODFX_SAMPLE_RATE_HZ as f32;
        in_l[i] = 0.35 * (2.0 * std::f32::consts::PI * 330.0 * t).sin();
        in_r[i] = 0.32 * (2.0 * std::f32::consts::PI * 495.0 * t).cos();
        sc_l[i] = if i < 128 { 0.45 } else { 0.05 };
        sc_r[i] = sc_l[i];
    }

    let mut rt_out_l = [0.0_f32; TOTAL_FRAMES];
    let mut rt_out_r = [0.0_f32; TOTAL_FRAMES];
    let mut last_snap = None;
    for chunk in 0..(TOTAL_FRAMES / CHUNK_FRAMES) {
        let s = chunk * CHUNK_FRAMES;
        let e = s + CHUNK_FRAMES;
        let snap = rt_engine
            .process_block(
                &in_l[s..e],
                &in_r[s..e],
                Some(&sc_l[s..e]),
                Some(&sc_r[s..e]),
                &mut rt_out_l[s..e],
                &mut rt_out_r[s..e],
            )
            .expect("rt chunk");
        bridge.push_dsp_telemetry_rt(&snap);
        last_snap = Some(snap);
    }

    let mut off_out_l = [0.0_f32; TOTAL_FRAMES];
    let mut off_out_r = [0.0_f32; TOTAL_FRAMES];
    let _ = offline_engine
        .process_block(
            &in_l,
            &in_r,
            Some(&sc_l),
            Some(&sc_r),
            &mut off_out_l,
            &mut off_out_r,
        )
        .expect("offline block");

    let mut max_abs_diff = 0.0_f32;
    for i in 0..TOTAL_FRAMES {
        max_abs_diff = max_abs_diff.max((rt_out_l[i] - off_out_l[i]).abs());
        max_abs_diff = max_abs_diff.max((rt_out_r[i] - off_out_r[i]).abs());
    }
    assert!(
        max_abs_diff <= 1e-6,
        "RT chunked vs offline max_abs_diff exceeded 1e-6: {max_abs_diff}"
    );
    assert!(last_snap.is_some());
    assert!(bridge.telemetry_generation() >= 8);

    let pulled = bridge.pull_ui_telemetry();
    assert!(pulled.wet_peak_l.is_finite());
    assert!(pulled.ducking_gain_reduction_db.is_finite());
    feed_telemetry_to_modfx_views(
        &pulled,
        &mut workspace_state.canvas_state,
        &mut workspace_state.console_state,
    );
    assert!(
        workspace_state
            .canvas_state
            .feedback_filter_mag_db
            .iter()
            .all(|v| v.is_finite())
    );

    let saved_checksum =
        save_and_verify_mod_fx_project(&mut project, &workspace_state.project_state)
            .expect("save modfx project");
    assert_ne!(saved_checksum, 0);
    assert!(project.extra_fields.contains_key(MODFX_EXTENSION_KEY));

    let json_text = serde_json::to_string(&project).expect("serialize project json");
    let decoded_project: Project =
        serde_json::from_str(&json_text).expect("deserialize project json");
    let reloaded =
        load_or_default_mod_fx_project(&decoded_project).expect("reload modfx from json");
    assert_eq!(reloaded.checksum_fnv1a64, saved_checksum);
}

#[test]
fn shell_workspace_tab_registration_copy_guard_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.modfx_studio_drawer_active);
    ws.layout.select_modfx_studio_tab();
    assert!(ws.layout.modfx_studio_drawer_active);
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
    assert!(summary.modfx_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "modfx_studio");

    let banned = ["TODO", "FIXME", "RFC", "W1", "W2", "W3", "fx.", "debug"];
    for entry in UI_COPY_CATALOG {
        for kw in banned {
            assert!(
                !entry.contains(kw),
                "internal jargon {kw} leaked into UI copy: {entry}"
            );
        }
    }

    let viewport = Vec2::new(1280.0, 800.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = ModFxStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_modfx_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.canvas_stats.total_primitives <= MODFX_CANVAS_MAX_PRIMITIVES,
            "theme {:?} canvas primitives exceeded 1300: {}",
            theme_id,
            stats.canvas_stats.total_primitives
        );
        assert!(
            stats.console_stats.total_primitives <= MODFX_CONSOLE_MAX_PRIMITIVES,
            "theme {:?} console primitives exceeded 1050: {}",
            theme_id,
            stats.console_stats.total_primitives
        );
        assert!(
            stats.total_primitives <= MODFX_STUDIO_TARGET_BUDGET,
            "theme {:?} combined primitives exceeded 2350: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= MODFX_STUDIO_HARD_CEILING);
        eprintln!(
            "MODFX_STUDIO_PRIMITIVES theme={:?} header={} canvas={} console={} total={}",
            theme_id,
            stats.header_primitives,
            stats.canvas_stats.total_primitives,
            stats.console_stats.total_primitives,
            stats.total_primitives
        );
    }
}

#[test]
fn offscreen_render_four_themes_1280x800_visual_acceptance() {
    let capture_dir = std::env::var_os("MODFX_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create modfx studio capture dir");
    }

    let width = 1280_u32;
    let height = 800_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("modfx_studio_dark_1280x800", DawThemeId::Dark),
        ("modfx_studio_light_1280x800", DawThemeId::Light),
        ("modfx_studio_warm_analog_1280x800", DawThemeId::WarmAnalog),
        (
            "modfx_studio_high_contrast_1280x800",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = ModFxStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = ModFxStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render modfx studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MODFX_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MODFX_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MODFX_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save modfx studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_modfx_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/multitap_mod_fx_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_multitap_bbd_mod.rs",
        "crates/unbound-daw-dsp/src/nodes/multitap_bbd_mod_adapter.rs",
        "crates/unbound-daw/src/bridge/modfx_studio_bridge.rs",
        "crates/unbound-daw/src/views/modfx_studio_ui/mod.rs",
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
        let src = fs::read_to_string(&full_path).expect("read w2 modfx source file");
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
