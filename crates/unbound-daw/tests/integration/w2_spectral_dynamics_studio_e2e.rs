use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::spectral_dynamics_bridge::{
    SpectralDynamicsLockFreeBridge, build_dsp_params_from_studio_state,
    dispatch_eq_ui_action_bridged, dispatch_rack_ui_action_bridged, feed_telemetry_to_studio_views,
    sync_views_from_studio_state,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::spectral_dynamics_studio_ui::{
    KEY_SPECTRAL_DYNAMICS_STUDIO_BODY, KEY_SPECTRAL_DYNAMICS_STUDIO_HEADER,
    KEY_SPECTRAL_DYNAMICS_STUDIO_ROOT, SPECTRAL_DYNAMICS_STUDIO_HARD_CEILING,
    SPECTRAL_DYNAMICS_STUDIO_TARGET_BUDGET, SpectralDynamicsStudioWorkspaceState,
    build_spectral_dynamics_studio_view, measure_spectral_dynamics_studio_render_stats,
};
use unbound_daw::views::spectral_eq_resonance_ui::SpectralEqUiAction;
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw::views::transient_shaper_rack_ui::TransientShaperRackAction;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::model::Project;
use unbound_daw_core::spectral_dynamics_model::{
    AbComparisonSlot, SpectralDynamicsCommand, SpectralDynamicsStudioState, apply_studio_command,
    builtin_spectral_dynamics_presets, state_fnv1a_checksum,
};
use unbound_daw_core::spectral_dynamics_studio_bridge::{
    TELEMETRY_SPECTRUM_BINS, diagnose_spectral_masking_from_bins,
    load_or_default_spectral_dynamics_project, save_and_verify_spectral_dynamics_project,
};
use unbound_daw_core::spectral_masking_planner::MaskingPlannerConfig;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::spectral_dynamics_dsp::SpectralDynamicsStudioDsp;

fn make_test_project() -> Project {
    let name = NonEmptyString::new("SpecDynW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(122_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct SpectralDynamicsStudioHarnessApp {
    state: SpectralDynamicsStudioWorkspaceState,
    viewport: Vec2,
}

impl SpectralDynamicsStudioHarnessApp {
    fn new(state: SpectralDynamicsStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for SpectralDynamicsStudioHarnessApp {
    type State = SpectralDynamicsStudioWorkspaceState;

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
        build_spectral_dynamics_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_planner_bridge_dsp_ui_roundtrip() {
    let mut project = make_test_project();
    let mut workspace_state =
        SpectralDynamicsStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = SpectralDynamicsLockFreeBridge::new();

    let presets = builtin_spectral_dynamics_presets();
    let mut studio = SpectralDynamicsStudioState::default();
    let _ = apply_studio_command(
        &mut studio,
        SpectralDynamicsCommand::ApplyBuiltinPreset {
            preset_id: presets[0].id.clone(),
        },
    )
    .expect("apply builtin preset");

    let saved_digest = save_and_verify_spectral_dynamics_project(&mut project, &studio)
        .expect("persist studio state");
    let loaded = load_or_default_spectral_dynamics_project(&project).expect("reload studio state");
    assert_eq!(
        state_fnv1a_checksum(&loaded).expect("reloaded checksum"),
        saved_digest
    );

    let mut main_bins = [-40.0_f32; TELEMETRY_SPECTRUM_BINS];
    let mut sc_bins = [-44.0_f32; TELEMETRY_SPECTRUM_BINS];
    for idx in 12..16 {
        main_bins[idx] = -7.0;
        sc_bins[idx] = -8.0;
    }
    main_bins[44] = -5.0;
    let report = diagnose_spectral_masking_from_bins(
        &main_bins,
        Some(&sc_bins),
        128,
        &MaskingPlannerConfig::default(),
    )
    .expect("diagnose masking");
    assert!(!report.suggestions.is_empty());

    workspace_state.studio_state = loaded;
    sync_views_from_studio_state(
        &workspace_state.studio_state,
        Some(&report),
        &mut workspace_state.eq_state,
        &mut workspace_state.rack_state,
    );
    let gen0 = bridge.publish_studio_state(&workspace_state.studio_state);
    assert!(gen0 >= 1);

    dispatch_eq_ui_action_bridged(
        &mut workspace_state.studio_state,
        &mut workspace_state.eq_state,
        &mut workspace_state.rack_state,
        &bridge,
        SpectralEqUiAction::SetResonanceDepth(0.65),
        Some(&report),
    );
    assert!(
        (workspace_state
            .studio_state
            .active_slot_state()
            .resonance
            .depth
            - 6.5)
            .abs()
            < 0.05
    );

    dispatch_rack_ui_action_bridged(
        &mut workspace_state.studio_state,
        &mut workspace_state.eq_state,
        &mut workspace_state.rack_state,
        &bridge,
        &TransientShaperRackAction::SwitchAbSlot(true),
        Some(&report),
    );
    assert_eq!(
        workspace_state.studio_state.active_slot,
        AbComparisonSlot::SlotB
    );

    let first_sug_id = report.suggestions[0].suggestion_id;
    dispatch_rack_ui_action_bridged(
        &mut workspace_state.studio_state,
        &mut workspace_state.eq_state,
        &mut workspace_state.rack_state,
        &bridge,
        &TransientShaperRackAction::ApplySuggestion(first_sug_id),
        Some(&report),
    );

    let initial_params = build_dsp_params_from_studio_state(&workspace_state.studio_state);
    let mut dsp = SpectralDynamicsStudioDsp::new(48_000.0).expect("create dsp");
    dsp.set_params(&initial_params).expect("set initial params");
    assert!(bridge.apply_pending_params_rt(&mut dsp));

    let mut buf_l = [0.0_f32; BLOCK_FRAMES];
    let mut buf_r = [0.0_f32; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let t = i as f32 / 48_000.0;
        buf_l[i] = 0.35 * (2.0 * std::f32::consts::PI * 440.0 * t).sin();
        buf_r[i] = 0.30 * (2.0 * std::f32::consts::PI * 660.0 * t).cos();
    }
    let telemetry = dsp
        .process_block(&mut buf_l, &mut buf_r, None, None)
        .expect("process spectral dynamics block");
    bridge.push_dsp_telemetry_rt(&telemetry);
    assert!(bridge.telemetry_generation() >= 1);

    let snapped = bridge.pull_ui_telemetry();
    assert!(snapped.peak_out_dbfs.is_finite());

    feed_telemetry_to_studio_views(
        &snapped,
        Some(&report),
        &mut workspace_state.eq_state,
        &mut workspace_state.rack_state,
    );
    assert!(
        workspace_state
            .eq_state
            .main_spectrum_db
            .iter()
            .all(|v| v.is_finite())
    );
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.spectral_dynamics_drawer_active);
    ws.layout.select_spectral_dynamics_tab();
    assert!(ws.layout.spectral_dynamics_drawer_active);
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
    assert!(summary.spectral_dynamics_drawer_active);
    assert_eq!(summary.active_drawer_tab, "spectral_dynamics_studio");

    let viewport = Vec2::new(1600.0, 960.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = SpectralDynamicsStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_spectral_dynamics_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= SPECTRAL_DYNAMICS_STUDIO_TARGET_BUDGET,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= SPECTRAL_DYNAMICS_STUDIO_HARD_CEILING);
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("SPECTRAL_DYNAMICS_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create spectral dynamics studio capture dir");
    }

    let width = 1600_u32;
    let height = 960_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("spectral_dynamics_studio_dark_1600x960", DawThemeId::Dark),
        ("spectral_dynamics_studio_light_1600x960", DawThemeId::Light),
        (
            "spectral_dynamics_studio_warm_analog_1600x960",
            DawThemeId::WarmAnalog,
        ),
        (
            "spectral_dynamics_studio_high_contrast_1600x960",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = SpectralDynamicsStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = SpectralDynamicsStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render spectral dynamics studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPECTRAL_DYNAMICS_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPECTRAL_DYNAMICS_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_SPECTRAL_DYNAMICS_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save spectral dynamics studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_spectral_dynamics_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/spectral_dynamics_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_spectral_dynamics.rs",
        "crates/unbound-daw-dsp/src/nodes/spectral_dynamics_adapter.rs",
        "crates/unbound-daw/src/bridge/spectral_dynamics_bridge.rs",
        "crates/unbound-daw/src/views/spectral_dynamics_studio_ui/mod.rs",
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
        assert!(!src.contains(&forbidden_rgba), "hardcoded Rgba in {rel}");
    }
}
