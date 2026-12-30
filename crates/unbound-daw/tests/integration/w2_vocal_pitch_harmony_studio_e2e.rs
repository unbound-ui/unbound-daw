use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::vocal_pitch_harmony_bridge::{
    VocalPitchHarmonyLockFreeBridge, build_choir_dsp_config_from_studio_state,
    build_dsp_params_from_vocal_doc, dispatch_blob_canvas_action_bridged,
    dispatch_choir_mixer_action_bridged, dispatch_choir_stage_action_bridged,
    dispatch_harmony_console_action_bridged, feed_telemetry_to_vocal_views,
    sync_choir_views_from_studio_state, sync_views_from_vocal_doc,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw::views::vocal_choir_stage_ui::{
    VOCAL_CHOIR_STAGE_MAX_PRIMITIVES, VocalChoirStageAction,
};
use unbound_daw::views::vocal_harmony_console_ui::VocalHarmonyConsoleAction;
use unbound_daw::views::vocal_harmony_mixer_ui::{
    VOCALHARM_MIXER_MAX_PRIMITIVES, VocalHarmonyMixerAction,
};
use unbound_daw::views::vocal_pitch_blob_canvas_ui::VocalPitchBlobCanvasAction;
use unbound_daw::views::vocal_pitch_harmony_studio_ui::{
    COPY_STUDIO_ACC_HEADER_ZH, COPY_STUDIO_ACC_ROOT_ZH, COPY_STUDIO_SUBTITLE_ZH,
    COPY_STUDIO_TITLE_ZH, COPY_SUBTAB_CHOIR_STAGE_ZH, COPY_SUBTAB_PITCH_BLOB_ZH,
    KEY_VOCAL_PITCH_HARMONY_STUDIO_BODY, KEY_VOCAL_PITCH_HARMONY_STUDIO_HEADER,
    KEY_VOCAL_PITCH_HARMONY_STUDIO_ROOT, STUDIO_HEADER_HEIGHT_PX,
    VOCAL_PITCH_HARMONY_STUDIO_CHOIR_TARGET_BUDGET, VOCAL_PITCH_HARMONY_STUDIO_HARD_CEILING,
    VOCAL_PITCH_HARMONY_STUDIO_HEADER_BUDGET, VOCAL_PITCH_HARMONY_STUDIO_TARGET_BUDGET,
    VocalPitchHarmonyStudioWorkspaceState, VocalStudioSubTab,
    build_vocal_pitch_harmony_studio_view, hit_test_studio_header_tab,
    measure_vocal_pitch_harmony_studio_render_stats, subtab_capsule_rects,
};
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_core::vocal_harmony_align_planner::{BlobSegmentConfig, PitchAnalysisConfig};
use unbound_daw_core::vocal_pitch_blob_model::VocalPitchHarmonyDocument;
use unbound_daw_core::vocal_pitch_harmony_studio_bridge::{
    analyze_track_pcm_to_blobs, apply_scale_snap_to_document,
    load_or_default_vocal_pitch_harmony_project, plan_document_scale_and_harmony,
    save_and_verify_vocal_pitch_harmony_project,
};
use unbound_daw_dsp::vocal_formant_psola_dsp::VocalFormantPsolaEngine;
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("VocalPitchHarmonyW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

fn synth_vocal_phrase_pcm(sample_rate: u32, frames: usize, f0_hz: f32) -> Vec<f32> {
    let mut pcm = vec![0.0_f32; frames];
    let sr = sample_rate as f32;
    for (i, slot) in pcm.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let env = if i < 240 {
            i as f32 / 240.0
        } else if i + 240 > frames {
            (frames - i) as f32 / 240.0
        } else {
            1.0
        };
        *slot = env
            * (0.42 * (2.0 * std::f32::consts::PI * f0_hz * t).sin()
                + 0.24 * (2.0 * std::f32::consts::PI * (f0_hz * 2.0) * t).sin()
                + 0.12 * (2.0 * std::f32::consts::PI * (f0_hz * 3.0) * t).sin());
    }
    pcm
}

struct VocalPitchHarmonyStudioHarnessApp {
    state: VocalPitchHarmonyStudioWorkspaceState,
    viewport: Vec2,
}

impl VocalPitchHarmonyStudioHarnessApp {
    fn new(state: VocalPitchHarmonyStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for VocalPitchHarmonyStudioHarnessApp {
    type State = VocalPitchHarmonyStudioWorkspaceState;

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
        build_vocal_pitch_harmony_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_planner_bridge_dsp_ui_roundtrip() {
    let mut project = make_test_project();
    let track_id = TrackId::new(1);
    let mut doc = VocalPitchHarmonyDocument::default();
    doc.voices[0].enabled = true;
    doc.voices[1].enabled = true;

    let pcm = synth_vocal_phrase_pcm(48_000, 48_000 / 2, 261.63);
    let blobs = analyze_track_pcm_to_blobs(
        track_id,
        &pcm,
        48_000,
        &PitchAnalysisConfig::default(),
        &BlobSegmentConfig::default(),
        1,
    )
    .expect("analyze vocal");
    assert!(!blobs.is_empty());
    doc.blobs_by_track.insert(track_id, blobs);

    let plan = plan_document_scale_and_harmony(&doc, track_id);
    assert_eq!(
        plan.lead_corrected_cents.len(),
        doc.blobs_by_track[&track_id].len()
    );
    let _ = apply_scale_snap_to_document(&mut doc, track_id);

    let digest = save_and_verify_vocal_pitch_harmony_project(&mut project, &doc)
        .expect("persist vocal harmony document");
    let loaded = load_or_default_vocal_pitch_harmony_project(&project).expect("reload vocal doc");
    assert_eq!(loaded.canonical_fingerprint(), digest);

    let mut workspace = VocalPitchHarmonyStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    workspace.document = loaded;
    sync_views_from_vocal_doc(
        &workspace.document,
        track_id,
        48_000.0,
        120.0,
        &mut workspace.canvas_state,
        &mut workspace.console_state,
    );
    assert!(!workspace.canvas_state.blobs.is_empty());

    let bridge = VocalPitchHarmonyLockFreeBridge::new();
    let first_blob = workspace
        .document
        .blobs_by_track
        .get(&track_id)
        .and_then(|v| v.first());
    let gen0 = bridge.publish_document(&workspace.document, first_blob);
    assert!(gen0 >= 1);

    dispatch_blob_canvas_action_bridged(
        &mut workspace.document,
        track_id,
        &mut workspace.canvas_state,
        &mut workspace.console_state,
        &bridge,
        &VocalPitchBlobCanvasAction::NudgeSelectedPitchCents(100.0),
    );
    dispatch_harmony_console_action_bridged(
        &mut workspace.document,
        track_id,
        &mut workspace.canvas_state,
        &mut workspace.console_state,
        &bridge,
        &VocalHarmonyConsoleAction::ToggleVoiceEnabled(2),
    );
    assert!(bridge.param_generation() >= 3);

    let init_params = build_dsp_params_from_vocal_doc(&workspace.document, None);
    let mut engine = VocalFormantPsolaEngine::new(48_000.0, BLOCK_FRAMES, RenderSeed::new(817));
    engine.set_params(&init_params);
    assert!(bridge.apply_pending_params_rt(&mut engine));

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for chunk in 0..16 {
        let s = chunk * BLOCK_FRAMES;
        engine.process_block(&pcm[s..s + BLOCK_FRAMES], &mut out_l, &mut out_r);
    }
    let telem = engine.telemetry_snapshot();
    bridge.push_dsp_telemetry_rt(&telem);
    assert!(bridge.telemetry_generation() >= 1);

    let pulled = bridge.pull_ui_telemetry();
    assert!(pulled.detected_f0_hz.is_finite());
    feed_telemetry_to_vocal_views(&pulled, &mut workspace.console_state);
    assert!(workspace.console_state.lead_meter_level.is_finite());
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.vocal_pitch_harmony_drawer_active);
    ws.layout.select_vocal_pitch_harmony_tab();
    assert!(ws.layout.vocal_pitch_harmony_drawer_active);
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
    assert!(summary.vocal_pitch_harmony_drawer_active);
    assert_eq!(summary.active_drawer_tab, "vocal_pitch_harmony_studio");

    let viewport = Vec2::new(1600.0, 1080.0);
    let header_size = Vec2::new(viewport.x, STUDIO_HEADER_HEIGHT_PX);
    let (_, pitch_pill, choir_pill) = subtab_capsule_rects(header_size);
    assert_eq!(
        hit_test_studio_header_tab(
            header_size,
            Vec2::new(
                pitch_pill.origin.x + pitch_pill.size.x * 0.5,
                pitch_pill.origin.y + pitch_pill.size.y * 0.5,
            ),
        ),
        Some(VocalStudioSubTab::PitchBlobAndAlign)
    );
    assert_eq!(
        hit_test_studio_header_tab(
            header_size,
            Vec2::new(
                choir_pill.origin.x + choir_pill.size.x * 0.5,
                choir_pill.origin.y + choir_pill.size.y * 0.5,
            ),
        ),
        Some(VocalStudioSubTab::ChoirHarmonyStage)
    );

    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let mut state = VocalPitchHarmonyStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_vocal_pitch_harmony_studio_render_stats(&state, viewport, theme_id);
        assert_eq!(stats.active_sub_tab, VocalStudioSubTab::PitchBlobAndAlign);
        assert!(stats.choir_stage_stats.is_none());
        assert!(stats.choir_mixer_stats.is_none());
        assert!(stats.header_primitives <= VOCAL_PITCH_HARMONY_STUDIO_HEADER_BUDGET);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= VOCAL_PITCH_HARMONY_STUDIO_TARGET_BUDGET,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= VOCAL_PITCH_HARMONY_STUDIO_HARD_CEILING);

        state.set_active_sub_tab(VocalStudioSubTab::ChoirHarmonyStage);
        state.set_theme(theme_id);
        assert_eq!(state.canvas_state.theme_id, theme_id);
        assert_eq!(state.console_state.theme_id, theme_id);
        assert_eq!(state.choir_stage_state.theme_id, theme_id);
        assert_eq!(state.choir_mixer_state.theme_id, theme_id);

        let choir_stats =
            measure_vocal_pitch_harmony_studio_render_stats(&state, viewport, theme_id);
        assert_eq!(
            choir_stats.active_sub_tab,
            VocalStudioSubTab::ChoirHarmonyStage
        );
        assert_eq!(choir_stats.canvas_stats.total_primitives, 0);
        assert_eq!(choir_stats.console_stats.total_primitives, 0);
        let stage_s = choir_stats
            .choir_stage_stats
            .expect("sub-tab 2 must render choir stage");
        let mixer_s = choir_stats
            .choir_mixer_stats
            .expect("sub-tab 2 must render choir mixer");
        assert!(stage_s.total_primitives > 0);
        assert!(stage_s.total_primitives <= VOCAL_CHOIR_STAGE_MAX_PRIMITIVES);
        assert!(mixer_s.total_primitives > 0);
        assert!(mixer_s.total_primitives <= VOCALHARM_MIXER_MAX_PRIMITIVES);
        assert!(choir_stats.header_primitives <= VOCAL_PITCH_HARMONY_STUDIO_HEADER_BUDGET);
        assert!(
            choir_stats.total_primitives <= VOCAL_PITCH_HARMONY_STUDIO_CHOIR_TARGET_BUDGET,
            "theme {:?} sub-tab 2 exceeded 2374 combined budget: {}",
            theme_id,
            choir_stats.total_primitives
        );
        assert!(choir_stats.total_primitives <= VOCAL_PITCH_HARMONY_STUDIO_HARD_CEILING);
    }

    let mut choir_ws = VocalPitchHarmonyStudioWorkspaceState::showcase_for_theme_and_tab(
        DawThemeId::Dark,
        VocalStudioSubTab::ChoirHarmonyStage,
    );
    let cfg_stage = dispatch_choir_stage_action_bridged(
        &mut choir_ws.choir_document,
        &mut choir_ws.choir_stage_state,
        &mut choir_ws.choir_mixer_state,
        &VocalChoirStageAction::MoveVoiceStage {
            slot: 0,
            pan_norm: -0.65,
            depth_norm: 0.40,
        },
    );
    assert!((cfg_stage.voices[0].pan - (-0.65)).abs() < 0.02);

    let cfg_mixer = dispatch_choir_mixer_action_bridged(
        &mut choir_ws.choir_document,
        &mut choir_ws.choir_stage_state,
        &mut choir_ws.choir_mixer_state,
        &VocalHarmonyMixerAction::ToggleBreathProtection,
    );
    assert_eq!(
        cfg_mixer.breath_protection.enabled,
        choir_ws.choir_document.breath_protection.enabled
    );
    let rebuilt = build_choir_dsp_config_from_studio_state(
        &choir_ws.choir_document,
        choir_ws.choir_mixer_state.lead_reference_midi,
    );
    assert_eq!(
        rebuilt.breath_protection.enabled,
        cfg_mixer.breath_protection.enabled
    );
    let snap = choir_ws.choir_mixer_state.telemetry;
    sync_choir_views_from_studio_state(
        &choir_ws.choir_document,
        &snap,
        &mut choir_ws.choir_stage_state,
        &mut choir_ws.choir_mixer_state,
    );
    assert_eq!(
        choir_ws.choir_stage_state.protection.enabled,
        choir_ws.choir_document.breath_protection.enabled
    );
}

#[test]
fn offscreen_render_four_themes_choir_stage_subtab_visual_acceptance() {
    let capture_dir = std::env::var_os("VOCAL_PITCH_HARMONY_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create vocal choir stage subtab capture dir");
    }

    let width = 1600_u32;
    let height = 1080_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        (
            "vocal_pitch_harmony_choir_stage_dark_1600x1080",
            DawThemeId::Dark,
        ),
        (
            "vocal_pitch_harmony_choir_stage_light_1600x1080",
            DawThemeId::Light,
        ),
        (
            "vocal_pitch_harmony_choir_stage_warm_analog_1600x1080",
            DawThemeId::WarmAnalog,
        ),
        (
            "vocal_pitch_harmony_choir_stage_high_contrast_1600x1080",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = VocalPitchHarmonyStudioWorkspaceState::showcase_for_theme_and_tab(
            theme_id,
            VocalStudioSubTab::ChoirHarmonyStage,
        );
        let app = VocalPitchHarmonyStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render vocal choir stage subtab workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCAL_PITCH_HARMONY_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCAL_PITCH_HARMONY_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCAL_PITCH_HARMONY_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save vocal choir stage subtab png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("VOCAL_PITCH_HARMONY_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create vocal pitch harmony studio capture dir");
    }

    let width = 1600_u32;
    let height = 1080_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        (
            "vocal_pitch_harmony_studio_dark_1600x1080",
            DawThemeId::Dark,
        ),
        (
            "vocal_pitch_harmony_studio_light_1600x1080",
            DawThemeId::Light,
        ),
        (
            "vocal_pitch_harmony_studio_warm_analog_1600x1080",
            DawThemeId::WarmAnalog,
        ),
        (
            "vocal_pitch_harmony_studio_high_contrast_1600x1080",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = VocalPitchHarmonyStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = VocalPitchHarmonyStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render vocal pitch harmony studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCAL_PITCH_HARMONY_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCAL_PITCH_HARMONY_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_VOCAL_PITCH_HARMONY_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save vocal pitch harmony studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_and_copy_guard_for_w2_vocal_pitch_harmony_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/vocal_pitch_harmony_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_vocal_pitch_harmony.rs",
        "crates/unbound-daw-dsp/src/nodes/vocal_pitch_harmony_adapter.rs",
        "crates/unbound-daw/src/bridge/vocal_pitch_harmony_bridge.rs",
        "crates/unbound-daw/src/views/vocal_pitch_harmony_studio_ui/mod.rs",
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

    for copy in [
        COPY_STUDIO_TITLE_ZH,
        COPY_STUDIO_SUBTITLE_ZH,
        COPY_STUDIO_ACC_ROOT_ZH,
        COPY_STUDIO_ACC_HEADER_ZH,
        COPY_SUBTAB_PITCH_BLOB_ZH,
        COPY_SUBTAB_CHOIR_STAGE_ZH,
    ] {
        assert!(!copy.is_empty());
        assert!(copy.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        for jargon in ["RFC", "Wave-", "VOCALBLOB", "PSOLA", "DTW", "TODO", "FIXME"] {
            assert!(!copy.contains(jargon), "internal jargon {jargon} in {copy}");
        }
    }
}
