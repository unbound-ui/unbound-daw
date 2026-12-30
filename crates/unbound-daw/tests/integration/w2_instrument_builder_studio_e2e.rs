use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{Rect, Vec2};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::instrument_builder_bridge::{
    apply_keyzone_action_to_document, apply_loop_editor_action_to_document,
    build_rt_zone_descriptors, sync_views_from_core_document, voice_config_from_core_document,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::instrument_builder_studio_ui::{
    INSTRUMENT_BUILDER_STUDIO_COMBINED_MAX_PRIMITIVES,
    INSTRUMENT_BUILDER_STUDIO_HARD_CEILING_PRIMITIVES, InstrumentBuilderStudioHarnessApp,
    InstrumentBuilderStudioWorkspaceState, KEY_INSTRUMENT_BUILDER_STUDIO_BODY,
    KEY_INSTRUMENT_BUILDER_STUDIO_HEADER, KEY_INSTRUMENT_BUILDER_STUDIO_ROOT,
    UI_COPY_CATALOG as STUDIO_UI_COPY_CATALOG, measure_instrument_builder_studio_render_stats,
};
use unbound_daw::views::keyzone_mapper_ui::{
    KeyzoneMapperAction, KeyzoneMapperUiState, UI_COPY_CATALOG as KEYZONE_UI_COPY_CATALOG,
};
use unbound_daw::views::loop_editor_autosampler_ui::{
    LoopEditorAutoSamplerAction, LoopEditorAutoSamplerUiState,
    UI_COPY_CATALOG as LOOP_EDITOR_UI_COPY_CATALOG,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::instrument_builder::{
    AutoSamplerScanPlan, INSTRUMENT_BUILDER_EXTENSION_KEY, export_sfz_v2, parse_sfz_v2,
};
use unbound_daw_core::instrument_builder_studio_bridge::{
    instrument_builder_health_check, load_project_instrument_builder,
    save_project_instrument_builder,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::nodes::multisample_builder::{
    MultisampleBuilderProcessor, run_offline_autosampler_pipeline,
};
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

fn make_e2e_project() -> Project {
    let name = NonEmptyString::new("InstrumentBuilderE2E").expect("valid name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn e2e_autosampler_sfz_persistence_dsp_and_bridge_roundtrip() {
    let plan = AutoSamplerScanPlan {
        instrument_name_zh: String::from("音乐厅三角钢琴"),
        low_midi_key: 48,
        high_midi_key: 72,
        pitch_step_semitones: 12,
        velocity_layers: vec![64, 127],
        round_robin_takes: 1,
        capture_release_triggers: false,
        sustain_duration_ms: 400,
        release_tail_ms: 100,
        pre_roll_ms: 12,
        auto_trim_silence_db: -60.0,
        auto_detect_loop: true,
        auto_yin_tune: true,
    };
    let batch =
        run_offline_autosampler_pipeline(&plan, 48_000.0, 12.0).expect("offline autosampler");
    let mut doc = batch.document;

    let sfz_text = export_sfz_v2(&doc).expect("export sfz");
    let reparsed = parse_sfz_v2(&sfz_text).expect("parse sfz");
    assert_eq!(reparsed.zones.len(), doc.zones.len());

    assert!(apply_keyzone_action_to_document(
        &mut doc,
        &KeyzoneMapperAction::BatchAdjustTuneCents(3),
    ));
    assert!(apply_loop_editor_action_to_document(
        &mut doc,
        &LoopEditorAutoSamplerAction::ToggleLegatoGlide,
    ));

    let mut project = make_e2e_project();
    let checksum = save_project_instrument_builder(&mut project, &doc).expect("save project");
    assert_ne!(checksum, 0);
    assert!(
        project
            .extra_fields
            .contains_key(INSTRUMENT_BUILDER_EXTENSION_KEY)
    );
    let loaded = load_project_instrument_builder(&project)
        .expect("load project")
        .expect("doc present");
    assert_eq!(loaded, doc);
    let health = instrument_builder_health_check(&project);
    assert!(health.valid);

    let rt_zones = build_rt_zone_descriptors(&loaded, 48_000, 4);
    assert_eq!(rt_zones.len(), loaded.zones.len());
    let voice_cfg = voice_config_from_core_document(&loaded);
    assert!(voice_cfg.validate().is_ok());

    let mut dsp = MultisampleBuilderProcessor::new(48_000.0, RenderSeed::new(11));
    dsp.note_on(60, 110);
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    dsp.process_range_f32(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
    let telemetry = dsp.telemetry_snapshot();
    assert!(telemetry.active_voice_count > 0);

    let mut kz_ui = KeyzoneMapperUiState::new_demo_state(DawThemeId::Dark);
    let mut le_ui = LoopEditorAutoSamplerUiState::new_full_load_sample(DawThemeId::Dark);
    sync_views_from_core_document(
        &loaded,
        Some(telemetry),
        batch.reports.first().map(|r| &r.seam_overlay),
        &mut kz_ui,
        &mut le_ui,
    );
    assert_eq!(kz_ui.zones.len(), loaded.zones.len());
    assert!(le_ui.loop_editor.seam_correlation >= 0.95);
}

#[test]
fn workspace_shell_drawer_tab_and_inspect_summary_wired() {
    let mut workspace = WorkspaceViewState::default();
    workspace.layout.select_instrument_builder_studio_tab();
    assert!(workspace.layout.instrument_builder_studio_drawer_active);
    assert!(workspace.layout.bottom_drawer_open);

    let project = make_e2e_project();
    let bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    let snapshot = bridge.snapshot();
    let telemetry = bridge.workspace_telemetry();
    let collab = bridge.collab_status();
    let summary = ControlInspectSummary::from_workspace(
        &snapshot,
        &project,
        unbound_app::prelude::ThemeKind::Dark,
        &workspace,
        &telemetry,
        &collab,
        None,
        0,
    );
    assert!(summary.instrument_builder_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "instrument_builder_studio");
}

#[test]
fn four_themes_primitive_budget_and_zero_internal_jargon_copy() {
    let viewport = Vec2::new(1680.0, 760.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let showcase = InstrumentBuilderStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_instrument_builder_studio_render_stats(&showcase, viewport, theme_id);
        assert!(stats.total_primitives > 100);
        assert!(
            stats.total_primitives <= INSTRUMENT_BUILDER_STUDIO_COMBINED_MAX_PRIMITIVES,
            "showcase theme {theme_id:?} primitives {} > {}",
            stats.total_primitives,
            INSTRUMENT_BUILDER_STUDIO_COMBINED_MAX_PRIMITIVES
        );
        assert!(stats.total_primitives <= INSTRUMENT_BUILDER_STUDIO_HARD_CEILING_PRIMITIVES);

        let full_load = InstrumentBuilderStudioWorkspaceState::full_load_for_theme(theme_id);
        let full_stats =
            measure_instrument_builder_studio_render_stats(&full_load, viewport, theme_id);
        assert!(
            full_stats.total_primitives <= INSTRUMENT_BUILDER_STUDIO_COMBINED_MAX_PRIMITIVES,
            "full load theme {theme_id:?} primitives {} > {}",
            full_stats.total_primitives,
            INSTRUMENT_BUILDER_STUDIO_COMBINED_MAX_PRIMITIVES
        );
    }

    let forbidden_terms = [
        "AUTOSAMP",
        "RFC",
        "Wave-1",
        "Wave-2",
        "W2-",
        "TODO",
        "FIXME",
        "extra_fields",
        "fnv1a",
        "rtrb",
        "triple_buffer",
    ];
    for catalog in [
        STUDIO_UI_COPY_CATALOG,
        KEYZONE_UI_COPY_CATALOG,
        LOOP_EDITOR_UI_COPY_CATALOG,
    ] {
        for &entry in catalog {
            assert!(!entry.trim().is_empty());
            for term in forbidden_terms {
                assert!(
                    !entry.contains(term),
                    "internal jargon `{term}` leaked in UI copy `{entry}`"
                );
            }
        }
    }
}

#[test]
fn offscreen_vulkan_four_theme_visual_render_and_optional_capture() {
    let capture_dir = std::env::var_os("UNBOUND_DAW_CAPTURE_W2_AUTOSAMP_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create w2 autosamp capture dir");
    }

    let width = 1680u32;
    let height = 760u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("instrument_builder_studio_dark_1680x760", DawThemeId::Dark),
        (
            "instrument_builder_studio_light_1680x760",
            DawThemeId::Light,
        ),
        (
            "instrument_builder_studio_warm_analog_1680x760",
            DawThemeId::WarmAnalog,
        ),
        (
            "instrument_builder_studio_high_contrast_1680x760",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = InstrumentBuilderStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = InstrumentBuilderStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render instrument builder studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_INSTRUMENT_BUILDER_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_INSTRUMENT_BUILDER_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_INSTRUMENT_BUILDER_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save instrument builder studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard_for_w2_instrument_builder_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/instrument_builder_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/inst_multisample_builder.rs",
        "crates/unbound-daw-dsp/src/nodes/multisample_builder.rs",
        "crates/unbound-daw-audio/src/instrument_builder_rt.rs",
        "crates/unbound-daw/src/bridge/instrument_builder_bridge.rs",
        "crates/unbound-daw/src/views/instrument_builder_studio_ui/mod.rs",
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
        let src = fs::read_to_string(&full_path).expect("read w2 instrument builder source file");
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
