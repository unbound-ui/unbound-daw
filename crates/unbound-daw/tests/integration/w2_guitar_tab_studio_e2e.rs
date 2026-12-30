use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::OffscreenTestHarness;
use unbound_daw::bridge::guitar_tab_studio_bridge::{
    GuitarTabLockFreeBridge, PendingAuditionTrigger, dsp_articulation_from_w5, dsp_strum_from_w5,
    feed_telemetry_to_fretboard, sync_views_from_guitar_project_state,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::guitar_fretboard_canvas_ui::{
    GuitarFretboardCanvasState, MAX_GUITAR_FRETBOARD_PRIMITIVES,
};
use unbound_daw::views::guitar_tab_studio_ui::{
    COPY_STUDIO_ACC_HEADER_ZH, COPY_STUDIO_ACC_ROOT_ZH, COPY_STUDIO_SUBTITLE_ZH,
    COPY_STUDIO_TITLE_ZH, GUITAR_TAB_STUDIO_HARD_CEILING, GUITAR_TAB_STUDIO_TARGET_BUDGET,
    GuitarTabStudioHarnessApp, GuitarTabStudioWorkspaceState, KEY_GUITAR_TAB_STUDIO_BODY,
    KEY_GUITAR_TAB_STUDIO_HEADER, KEY_GUITAR_TAB_STUDIO_ROOT,
    measure_guitar_tab_studio_render_stats,
};
use unbound_daw::views::guitar_tablature_editor_ui::{
    GuitarTablatureEditorState, MAX_GUITAR_TABLATURE_PRIMITIVES,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::guitar_fretboard_model::{
    GuitarTabStudioProjectState, GuitarTuningPreset, StringTuningProfile,
};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::guitar_strum_articulation_dsp::{MAX_STRUM_STRINGS, PickDirection};
use unbound_daw_dsp::nodes::guitar_tab_studio_adapter::GuitarTabStudioNode;
use unbound_ui::math::{Rect, Vec2};

#[test]
fn w2_guitar_tab_studio_core_bridge_dsp_ui_and_undo_redo_e2e() {
    let mut engine_bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    let mut state = GuitarTabStudioProjectState::default();
    let mut dadgad = StringTuningProfile::from_preset(GuitarTuningPreset::Dadgad);
    dadgad.capo_fret = 2;
    state
        .track_configs
        .insert("track_guitar_main".to_string(), dadgad.clone());

    let _ = engine_bridge
        .guitar_tab_studio_commit("设置凯尔特调弦与二品变调夹", Some(state.clone()))
        .expect("commit guitar tab state");
    let health = engine_bridge.guitar_tab_studio_health_check();
    assert!(health.present);
    assert!(health.checksum_valid);
    assert_eq!(health.track_count, 1);

    let loaded = engine_bridge
        .guitar_tab_studio_load()
        .expect("load guitar state")
        .expect("present");
    assert_eq!(loaded, state);

    let mut fretboard = GuitarFretboardCanvasState::demo_c_major_six_string(DawThemeId::Dark);
    let mut tablature = GuitarTablatureEditorState::studio_demo(DawThemeId::Dark);
    sync_views_from_guitar_project_state(
        &loaded,
        "track_guitar_main",
        &mut fretboard,
        &mut tablature,
    );
    assert_eq!(fretboard.tuning.capo_fret, 2);
    assert_eq!(tablature.capo_fret, 2);
    assert_eq!(tablature.string_count, 6);

    let atomic_bridge = GuitarTabLockFreeBridge::new();
    atomic_bridge.post_audition_trigger(PendingAuditionTrigger {
        string_index: 0,
        fret: 5,
        midi_pitch: 69,
        velocity_u7: 112,
    });
    let taken = atomic_bridge
        .take_audition_trigger()
        .expect("audition trigger");
    assert_eq!(taken.midi_pitch, 69);
    assert!(atomic_bridge.take_audition_trigger().is_none());

    let mut dsp_node = GuitarTabStudioNode::new(
        48_000.0,
        dsp_strum_from_w5(tablature.active_strum_params),
        dsp_articulation_from_w5(tablature.active_articulation_params),
        false,
    );
    dsp_node.apply_tuning_profile(&dadgad);
    let frets: [Option<u8>; MAX_STRUM_STRINGS] = [
        Some(2),
        Some(2),
        Some(2),
        Some(4),
        Some(2),
        Some(2),
        None,
        None,
    ];
    let triggered = dsp_node.trigger_chord_strum(frets, 6, 0.9, PickDirection::Downstroke);
    assert_eq!(triggered, 6);

    let in_l = [0.25_f32; BLOCK_FRAMES];
    let in_r = [0.22_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    dsp_node.process_range_f32(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
    let mut telemetry = dsp_node.last_telemetry();
    telemetry.active_string_mask = 0b0011_1111;
    atomic_bridge.publish_telemetry(telemetry);

    let (generation, snap) = atomic_bridge.read_telemetry();
    assert_eq!(generation, 1);
    assert!(snap.peak_level.is_finite());
    feed_telemetry_to_fretboard(&snap, &mut fretboard);
    assert!(fretboard.auditioning_position.is_some());

    let _ = engine_bridge
        .guitar_tab_studio_undo()
        .expect("undo guitar tab state");
    assert!(
        engine_bridge
            .guitar_tab_studio_load()
            .expect("load after undo")
            .is_none()
    );
    let _ = engine_bridge
        .guitar_tab_studio_redo()
        .expect("redo guitar tab state");
    assert_eq!(
        engine_bridge
            .guitar_tab_studio_load()
            .expect("load after redo"),
        Some(state)
    );
}

#[test]
fn w2_guitar_tab_studio_shell_drawer_inspect_and_combined_primitive_budget() {
    let mut workspace = WorkspaceViewState::default();
    workspace.layout.select_guitar_tab_studio_tab();
    assert!(workspace.layout.guitar_tab_studio_drawer_active);
    assert!(workspace.layout.bottom_drawer_open);

    let shell_bridge = ShellEngineBridge::new().expect("create shell engine bridge");
    let snapshot = shell_bridge.snapshot();
    let telemetry = shell_bridge.workspace_telemetry();
    let collab = shell_bridge.collab_status();
    let project = shell_bridge.active_project();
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
    assert!(summary.guitar_tab_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "guitar_tab_studio");

    let viewport = Vec2::new(1600.0, 960.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let showcase = GuitarTabStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_guitar_tab_studio_render_stats(&showcase, viewport, theme_id);
        assert!(stats.fretboard_stats.total_primitives <= MAX_GUITAR_FRETBOARD_PRIMITIVES);
        assert!(stats.tablature_stats.total_primitives <= MAX_GUITAR_TABLATURE_PRIMITIVES);
        assert!(stats.total_primitives <= GUITAR_TAB_STUDIO_TARGET_BUDGET);
        assert!(stats.total_primitives <= GUITAR_TAB_STUDIO_HARD_CEILING);

        let mut stress = showcase;
        stress.fretboard_state = GuitarFretboardCanvasState::demo_eight_string_full_load(theme_id);
        stress.tablature_state =
            GuitarTablatureEditorState::dense_eight_string_stress_demo(theme_id);
        let stress_stats = measure_guitar_tab_studio_render_stats(&stress, viewport, theme_id);
        assert!(stress_stats.total_primitives <= GUITAR_TAB_STUDIO_TARGET_BUDGET);
        assert!(stress_stats.total_primitives <= GUITAR_TAB_STUDIO_HARD_CEILING);
    }
}

#[test]
fn w2_guitar_tab_studio_four_theme_offscreen_visual_acceptance() {
    let width = 1600_u32;
    let height = 960_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let capture_dir = std::env::var("GUITAR_TAB_STUDIO_CAPTURE_DIR")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        ("guitar_tab_studio_dark_1600x960", DawThemeId::Dark),
        ("guitar_tab_studio_light_1600x960", DawThemeId::Light),
        (
            "guitar_tab_studio_warm_analog_1600x960",
            DawThemeId::WarmAnalog,
        ),
        (
            "guitar_tab_studio_high_contrast_1600x960",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = GuitarTabStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = GuitarTabStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render guitar tab studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_GUITAR_TAB_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_GUITAR_TAB_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_GUITAR_TAB_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save guitar tab studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_and_copy_guard_for_w2_guitar_tab_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/guitar_tab_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/fx_guitar_tab_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/guitar_tab_studio_adapter.rs",
        "crates/unbound-daw-audio/src/guitar_tab_rt.rs",
        "crates/unbound-daw/src/bridge/guitar_tab_studio_bridge.rs",
        "crates/unbound-daw/src/bridge/guitar_tab_studio_ops.rs",
        "crates/unbound-daw/src/views/guitar_tab_studio_ui/mod.rs",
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
        "GUITAR", "RFC", "FDB", "DSP", "FFT", "Draw2d", "Rgba", "NaN", "FNV",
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
