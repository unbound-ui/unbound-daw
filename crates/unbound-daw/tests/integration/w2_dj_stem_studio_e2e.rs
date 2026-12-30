use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::ShellEngineBridge;
use unbound_daw::bridge::UiEngineBridge;
use unbound_daw::bridge::dj_stem_studio_bridge::{
    DjPerformanceAction, DjStemStudioLockFreeBridge, dispatch_mixer_action_bridged,
    dispatch_performance_action_bridged, dispatch_turntable_action_bridged,
    feed_telemetry_to_views,
};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::dj_stem_mixer_ui::UI_COPY_CATALOG as MIXER_UI_COPY_CATALOG;
use unbound_daw::views::dj_stem_mixer_ui::{
    CrossfaderCurve as MixerCrossfaderCurve, DjStemMixerUiAction,
};
use unbound_daw::views::dj_stem_studio_ui::{
    DJ_STEM_STUDIO_COMBINED_MAX_PRIMITIVES, DJ_STEM_STUDIO_HARD_CEILING_PRIMITIVES,
    DjStemStudioWorkspaceState, KEY_DJ_STEM_STUDIO_BODY, KEY_DJ_STEM_STUDIO_HEADER,
    KEY_DJ_STEM_STUDIO_ROOT, UI_COPY_CATALOG as STUDIO_UI_COPY_CATALOG, build_dj_stem_studio_view,
    measure_dj_stem_studio_render_stats,
};
use unbound_daw::views::dj_turntable_deck_ui::UI_COPY_CATALOG as TURNTABLE_UI_COPY_CATALOG;
use unbound_daw::views::dj_turntable_deck_ui::{DeckId, DeckViewMode, DjTurntableUiAction};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::dj_deck_model::{
    CrossfaderCurve as CoreCrossfaderCurve, DJ_STEM_EXTRA_FIELD_KEY, DeckSlot, StemKind,
};
use unbound_daw_core::dj_stem_studio_bridge::{
    dj_stem_health_check, evaluate_studio_harmonic_pair, load_project_dj_stem_state,
    plan_studio_transition, save_project_dj_stem_state, solve_studio_deck_sync,
};
use unbound_daw_core::dj_sync_harmonic_planner::{CamelotKey, SyncMode, TransitionStyle};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::dj_stem_remix_dsp::StereoAudioBufferView;
use unbound_daw_dsp::nodes::dj_stem_studio::DjStemStudioProcessor;

fn make_test_project() -> Project {
    let name = NonEmptyString::new("DjStemStudioW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(128_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

fn make_stereo_sine(frames: usize, freq_hz: f32, amp: f32) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f32 / 48_000.0;
        let s = (2.0 * std::f32::consts::PI * freq_hz * t).sin() * amp;
        left.push(s);
        right.push(s * 0.92);
    }
    (left, right)
}

struct DjStemStudioHarnessApp {
    state: DjStemStudioWorkspaceState,
    viewport: Vec2,
}

impl DjStemStudioHarnessApp {
    fn new(state: DjStemStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for DjStemStudioHarnessApp {
    type State = DjStemStudioWorkspaceState;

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
        build_dj_stem_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_planner_bridge_dsp_ui_roundtrip() {
    let mut project = make_test_project();
    let mut ws_state = DjStemStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = DjStemStudioLockFreeBridge::new();

    let fp0 = save_project_dj_stem_state(&mut project, &ws_state.core_state)
        .expect("persist dj stem state");
    assert_ne!(fp0, 0);
    assert!(project.extra_fields.contains_key(DJ_STEM_EXTRA_FIELD_KEY));

    let reloaded = load_project_dj_stem_state(&project).expect("reload dj stem state");
    assert_eq!(
        reloaded.master_bpm_milli,
        ws_state.core_state.master_bpm_milli
    );

    let health = dj_stem_health_check(&project);
    assert!(health.valid);
    assert!(health.present_in_project);
    assert_eq!(health.fingerprint_fnv1a64, fp0);

    let sync_sol = solve_studio_deck_sync(
        &ws_state.core_state,
        DeckSlot::B,
        SyncMode::BeatSync,
        48_000,
    )
    .expect("solve deck B sync");
    assert!(sync_sol.playback_rate_ratio.is_finite() && sync_sol.playback_rate_ratio > 0.0);

    let key_a = CamelotKey::new(
        8,
        unbound_daw_core::dj_sync_harmonic_planner::CamelotMode::MinorA,
    )
    .expect("8A");
    let key_b = CamelotKey::new(
        9,
        unbound_daw_core::dj_sync_harmonic_planner::CamelotMode::MinorA,
    )
    .expect("9A");
    let harmonic = evaluate_studio_harmonic_pair(key_a, key_b);
    assert!(harmonic.score_0_to_100 >= 80);

    let plan = plan_studio_transition(
        &ws_state.core_state,
        TransitionStyle::BassSwap,
        16,
        0,
        48_000,
    )
    .expect("plan bass swap transition");
    assert!(!plan.keyframes.is_empty());

    let fp_w4 = dispatch_turntable_action_bridged(
        &mut project,
        &mut ws_state.core_state,
        &mut ws_state.turntable_state,
        &mut ws_state.mixer_state,
        &bridge,
        &DjTurntableUiAction::SetViewMode(DeckViewMode::TwoDeck),
    )
    .expect("dispatch W4 turntable view mode");
    assert_ne!(fp_w4, 0);
    assert_eq!(ws_state.turntable_state.view_mode, DeckViewMode::TwoDeck);

    let fp_w5 = dispatch_mixer_action_bridged(
        &mut project,
        &mut ws_state.core_state,
        &mut ws_state.turntable_state,
        &mut ws_state.mixer_state,
        &bridge,
        &DjStemMixerUiAction::SetCrossfaderCurve(MixerCrossfaderCurve::FastCutScratch),
    )
    .expect("dispatch W5 crossfader curve");
    assert_ne!(fp_w5, 0);
    assert_eq!(
        ws_state.core_state.crossfader_curve,
        CoreCrossfaderCurve::FastCutScratch
    );

    let fp_perf = dispatch_performance_action_bridged(
        &mut project,
        &mut ws_state.core_state,
        &mut ws_state.turntable_state,
        &mut ws_state.mixer_state,
        &bridge,
        DjPerformanceAction::SetDeckStemGain {
            deck: DeckSlot::A,
            stem: StemKind::Vocals,
            gain: 0.72,
        },
    )
    .expect("dispatch performance action");
    assert_ne!(fp_perf, 0);

    let _ = dispatch_turntable_action_bridged(
        &mut project,
        &mut ws_state.core_state,
        &mut ws_state.turntable_state,
        &mut ws_state.mixer_state,
        &bridge,
        &DjTurntableUiAction::TriggerHotCue {
            deck: DeckId::A,
            cue_index: 2,
        },
    )
    .expect("trigger hot cue");

    let total_frames = BLOCK_FRAMES * 6;
    let (a_l, a_r) = make_stereo_sine(total_frames + 1024, 180.0, 0.45);
    let (b_l, b_r) = make_stereo_sine(total_frames + 1024, 440.0, 0.35);
    let sources = [
        Some(StereoAudioBufferView::new(&a_l, &a_r)),
        Some(StereoAudioBufferView::new(&b_l, &b_r)),
        None,
        None,
    ];

    let mut rt_proc = DjStemStudioProcessor::from_core_state(48_000.0, &ws_state.core_state);
    assert!(bridge.apply_pending_params_rt(&mut rt_proc));
    let mut off_proc = rt_proc.clone();

    let mut rt_master_l = vec![0.0_f32; total_frames];
    let mut rt_master_r = vec![0.0_f32; total_frames];
    let mut rt_cue_l = vec![0.0_f32; total_frames];
    let mut rt_cue_r = vec![0.0_f32; total_frames];

    for chunk in 0..(total_frames / BLOCK_FRAMES) {
        let s = chunk * BLOCK_FRAMES;
        let e = s + BLOCK_FRAMES;
        let tel = rt_proc.process_dual_bus_block(
            &sources,
            &mut rt_master_l[s..e],
            &mut rt_master_r[s..e],
            &mut rt_cue_l[s..e],
            &mut rt_cue_r[s..e],
        );
        bridge.push_dsp_telemetry_rt(&tel);
    }

    let snapped = bridge.pull_ui_telemetry();
    feed_telemetry_to_views(
        &snapped,
        &mut ws_state.turntable_state,
        &mut ws_state.mixer_state,
    );
    assert!(bridge.telemetry_generation() >= 6);

    let offline = off_proc.render_offline_dual_bus(&sources, total_frames);
    let mut max_diff = 0.0_f32;
    for i in 0..total_frames {
        assert!(rt_master_l[i].is_finite() && rt_master_r[i].is_finite());
        assert!(rt_cue_l[i].is_finite() && rt_cue_r[i].is_finite());
        max_diff = max_diff
            .max((rt_master_l[i] - offline.master_l[i]).abs())
            .max((rt_master_r[i] - offline.master_r[i]).abs())
            .max((rt_cue_l[i] - offline.cue_l[i]).abs())
            .max((rt_cue_r[i] - offline.cue_r[i]).abs());
    }
    assert!(
        max_diff <= 1e-6,
        "RT vs offline dual-bus diff exceeded 1e-6: {max_diff}"
    );
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.dj_stem_studio_drawer_active);
    ws.layout.select_dj_stem_studio_tab();
    assert!(ws.layout.dj_stem_studio_drawer_active);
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
    assert!(summary.dj_stem_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "dj_stem_studio");

    let viewport = Vec2::new(1640.0, 1360.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = DjStemStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_dj_stem_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= DJ_STEM_STUDIO_COMBINED_MAX_PRIMITIVES,
            "theme {:?} showcase exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= DJ_STEM_STUDIO_HARD_CEILING_PRIMITIVES);

        let stress = DjStemStudioWorkspaceState::full_load_stress_for_theme(theme_id);
        let stress_stats = measure_dj_stem_studio_render_stats(&stress, viewport, theme_id);
        assert!(
            stress_stats.total_primitives <= DJ_STEM_STUDIO_COMBINED_MAX_PRIMITIVES,
            "theme {:?} stress exceeded 2350 combined budget: {}",
            theme_id,
            stress_stats.total_primitives
        );
        assert!(stress_stats.total_primitives <= DJ_STEM_STUDIO_HARD_CEILING_PRIMITIVES);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        "Wave-1",
        "Wave-2",
        "RFC",
        "DSP",
        "JSON",
        "API",
        "TODO",
        "FIXME",
        "W4",
        "W5",
        "M12",
        "extra_fields",
        "struct",
        "enum",
    ];
    let catalogs: [&[&str]; 3] = [
        STUDIO_UI_COPY_CATALOG,
        TURNTABLE_UI_COPY_CATALOG,
        MIXER_UI_COPY_CATALOG,
    ];
    for catalog in catalogs {
        for &entry in catalog {
            assert!(!entry.trim().is_empty(), "empty UI copy entry");
            for term in forbidden {
                assert!(
                    !entry.contains(term),
                    "forbidden internal jargon '{term}' found in UI copy '{entry}'"
                );
            }
        }
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("DJ_STEM_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create dj stem studio capture dir");
    }

    let width = 1640_u32;
    let height = 1360_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("dj_stem_studio_dark_1640x1360", DawThemeId::Dark),
        ("dj_stem_studio_light_1640x1360", DawThemeId::Light),
        (
            "dj_stem_studio_warm_analog_1640x1360",
            DawThemeId::WarmAnalog,
        ),
        (
            "dj_stem_studio_high_contrast_1640x1360",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = DjStemStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = DjStemStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render dj stem studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DJ_STEM_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DJ_STEM_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DJ_STEM_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save dj stem studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_dj_stem_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/dj_stem_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_dj_stem_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/dj_stem_studio.rs",
        "crates/unbound-daw/src/bridge/dj_stem_studio_bridge.rs",
        "crates/unbound-daw/src/views/dj_stem_studio_ui/mod.rs",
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
    let forbidden_unimplemented = ["un", "implemented!("].concat();
    let forbidden_rgba = ["Draw2dColor::", "Rgba"].concat();
    let forbidden_rgba8 = ["Rgba8::", "new"].concat();

    for rel in prod_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read w2 dj stem source file");
        assert!(
            !src.contains(&forbidden_comment),
            "line comment found in {rel}"
        );
        assert!(
            !src.contains(&forbidden_block),
            "block comment found in {rel}"
        );
        assert!(!src.contains(&forbidden_unsafe), "unsafe found in {rel}");
        assert!(!src.contains(&forbidden_extern), "extern found in {rel}");
        assert!(!src.contains(&forbidden_hashmap), "HashMap found in {rel}");
        assert!(!src.contains(&forbidden_hashset), "HashSet found in {rel}");
        assert!(!src.contains(&forbidden_unwrap), "unwrap found in {rel}");
        assert!(!src.contains(&forbidden_expect), "expect found in {rel}");
        assert!(!src.contains(&forbidden_panic), "panic found in {rel}");
        assert!(!src.contains(&forbidden_todo), "todo found in {rel}");
        assert!(
            !src.contains(&forbidden_unimplemented),
            "unimplemented found in {rel}"
        );
        assert!(!src.contains(&forbidden_rgba), "hardcoded Rgba in {rel}");
        assert!(
            !src.contains(&forbidden_rgba8),
            "hardcoded Rgba8::new in {rel}"
        );
    }
}
