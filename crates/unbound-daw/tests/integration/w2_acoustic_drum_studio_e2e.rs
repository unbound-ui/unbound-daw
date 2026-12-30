use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, Vec2, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::acoustic_drum_studio_bridge::{
    AcousticDrumLockFreeBridge, dispatch_console_hit_bridged, dispatch_console_knob_bridged,
    dispatch_stage_action_bridged, feed_telemetry_to_stage, sync_views_from_studio_state,
};
use unbound_daw::bridge::{ShellEngineBridge, UiEngineBridge};
use unbound_daw::control::inspect::ControlInspectSummary;
use unbound_daw::views::WorkspaceViewState;
use unbound_daw::views::acoustic_drum_bleed_console_ui::{
    AcousticDrumConsoleHit, ConsoleAbSlot, DrumKnobId, DrumRoomProfile, DrumShellMaterial,
};
use unbound_daw::views::acoustic_drum_kit_stage_ui::state::{
    AcousticDrumStageAction, DrumPieceKind, MicHandleKind,
};
use unbound_daw::views::acoustic_drum_studio_ui::{
    ACOUSTIC_DRUM_STUDIO_HARD_CEILING, ACOUSTIC_DRUM_STUDIO_TARGET_BUDGET,
    AcousticDrumStudioWorkspaceState, COPY_STUDIO_ACC_HEADER_ZH, COPY_STUDIO_ACC_ROOT_ZH,
    COPY_STUDIO_SUBTITLE_ZH, COPY_STUDIO_TITLE_ZH, KEY_ACOUSTIC_DRUM_STUDIO_BODY,
    KEY_ACOUSTIC_DRUM_STUDIO_HEADER, KEY_ACOUSTIC_DRUM_STUDIO_ROOT,
    build_acoustic_drum_studio_view, measure_acoustic_drum_studio_render_stats,
};
use unbound_daw::views::studio_theme::DawThemeId;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::acoustic_drum_model::{
    AbSlot, AcousticDrumStudioState, DrumPieceId, RoomProfileKind, ShellMaterialKind,
};
use unbound_daw_core::acoustic_drum_studio_bridge::{
    apply_commercial_preset_by_index_to_studio, load_or_default_acoustic_drum_project,
    save_and_verify_acoustic_drum_project,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::acoustic_drum_kit_dsp::AcousticDrumKitDsp;
use unbound_daw_dsp::nodes::acoustic_drum_studio_adapter::dsp_params_from_core_state;

fn make_test_project() -> Project {
    let name = NonEmptyString::new("AcousticDrumStudioW2E2E").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(122_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

struct AcousticDrumStudioHarnessApp {
    state: AcousticDrumStudioWorkspaceState,
    viewport: Vec2,
}

impl AcousticDrumStudioHarnessApp {
    fn new(state: AcousticDrumStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport: Vec2::new(width, height),
        }
    }
}

impl Application for AcousticDrumStudioHarnessApp {
    type State = AcousticDrumStudioWorkspaceState;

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
        build_acoustic_drum_studio_view(state, self.viewport, builder);
    }
}

#[test]
fn end_to_end_core_planner_bridge_dsp_ui_and_undo_redo_roundtrip() {
    let mut project = make_test_project();
    let mut ws_state = AcousticDrumStudioWorkspaceState::showcase_for_theme(DawThemeId::Dark);
    let bridge = AcousticDrumLockFreeBridge::new();

    let mut studio = AcousticDrumStudioState::default();
    let preset = apply_commercial_preset_by_index_to_studio(&mut studio, 5);
    let saved_checksum =
        save_and_verify_acoustic_drum_project(&mut project, &studio).expect("persist studio state");
    let loaded = load_or_default_acoustic_drum_project(&project).expect("reload studio state");
    assert_eq!(loaded, studio);
    assert_eq!(loaded.active_preset_id, preset.id);
    assert_ne!(saved_checksum, 0);

    ws_state.studio_state = loaded;
    sync_views_from_studio_state(
        &ws_state.studio_state,
        &mut ws_state.stage_state,
        &mut ws_state.console_state,
        48_000.0,
    );
    assert_eq!(ws_state.console_state.active_preset_id, 5);

    dispatch_stage_action_bridged(
        &mut ws_state.studio_state,
        &mut ws_state.stage_state,
        &mut ws_state.console_state,
        AcousticDrumStageAction::SelectPiece(DrumPieceKind::Snare),
        &bridge,
    );
    assert_eq!(ws_state.studio_state.selected_piece, DrumPieceId::Snare);

    dispatch_stage_action_bridged(
        &mut ws_state.studio_state,
        &mut ws_state.stage_state,
        &mut ws_state.console_state,
        AcousticDrumStageAction::MoveMic {
            mic: MicHandleKind::OverheadLeft,
            pos_norm: [0.34, 0.24],
        },
        &bridge,
    );

    dispatch_console_hit_bridged(
        &mut ws_state.studio_state,
        &mut ws_state.stage_state,
        &mut ws_state.console_state,
        AcousticDrumConsoleHit::SelectShellMaterial(DrumShellMaterial::Brass),
    );
    assert_eq!(
        ws_state
            .studio_state
            .active_engine()
            .piece(DrumPieceId::Snare)
            .shell_material,
        ShellMaterialKind::Brass
    );

    dispatch_console_hit_bridged(
        &mut ws_state.studio_state,
        &mut ws_state.stage_state,
        &mut ws_state.console_state,
        AcousticDrumConsoleHit::SelectRoomProfile(DrumRoomProfile::StoneLiveRoom),
    );
    assert_eq!(
        ws_state.studio_state.active_engine().geometry.room_profile,
        RoomProfileKind::StoneLiveRoom
    );

    dispatch_console_hit_bridged(
        &mut ws_state.studio_state,
        &mut ws_state.stage_state,
        &mut ws_state.console_state,
        AcousticDrumConsoleHit::SwitchAbSlot(ConsoleAbSlot::SlotB),
    );
    assert_eq!(ws_state.studio_state.active_slot, AbSlot::SlotB);

    dispatch_console_knob_bridged(
        &mut ws_state.studio_state,
        &mut ws_state.stage_state,
        &mut ws_state.console_state,
        DrumKnobId::GlobalBleed,
        0.70,
    );

    let params = dsp_params_from_core_state(&ws_state.studio_state);
    let mut dsp = AcousticDrumKitDsp::new(48_000.0);
    dsp.update_params(&params);

    let hit = bridge.pop_stage_hit().expect("stage hit queued");
    let mut buf_l = [0.0_f32; BLOCK_FRAMES];
    let mut buf_r = [0.0_f32; BLOCK_FRAMES];
    dsp.process_stereo(&[hit], &mut buf_l, &mut buf_r);
    let peak = buf_l
        .iter()
        .chain(buf_r.iter())
        .fold(0.0_f32, |acc, &v| acc.max(v.abs()));
    assert!(peak > 1e-4 && peak.is_finite());

    let telemetry = dsp.meter_snapshot();
    bridge.publish_telemetry(&telemetry);
    assert!(bridge.telemetry_sequence() >= 1);

    let snapped = bridge.read_telemetry();
    assert!(snapped.output_peak_l.is_finite());
    feed_telemetry_to_stage(&snapped, &mut ws_state.stage_state);
    assert!(
        ws_state
            .stage_state
            .modal_spectrum_db
            .iter()
            .all(|v| v.is_finite())
    );

    let mut shell = ShellEngineBridge::new().expect("create shell engine bridge");
    assert!(
        shell
            .acoustic_drum_studio_load()
            .expect("initial load")
            .is_none()
    );
    shell
        .acoustic_drum_studio_commit("保存原声鼓棚配置", Some(ws_state.studio_state.clone()))
        .expect("commit acoustic drum state");
    let loaded_from_shell = shell
        .acoustic_drum_studio_load()
        .expect("load after commit")
        .expect("state must exist");
    assert_eq!(loaded_from_shell, ws_state.studio_state);
    let health = shell.acoustic_drum_studio_health_check();
    assert!(health.present && health.checksum_valid);

    shell
        .acoustic_drum_studio_undo()
        .expect("undo acoustic drum commit");
    assert!(
        shell
            .acoustic_drum_studio_load()
            .expect("load after undo")
            .is_none()
    );

    shell
        .acoustic_drum_studio_redo()
        .expect("redo acoustic drum commit");
    assert_eq!(
        shell
            .acoustic_drum_studio_load()
            .expect("load after redo")
            .expect("restored state"),
        ws_state.studio_state
    );
}

#[test]
fn shell_workspace_tab_registration_and_primitive_budget_gate() {
    let mut ws = WorkspaceViewState::default();
    assert!(!ws.layout.acoustic_drum_studio_drawer_active);
    ws.layout.select_acoustic_drum_studio_tab();
    assert!(ws.layout.acoustic_drum_studio_drawer_active);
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
    assert!(summary.acoustic_drum_studio_drawer_active);
    assert_eq!(summary.active_drawer_tab, "acoustic_drum_studio");

    let viewport = Vec2::new(1600.0, 960.0);
    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = AcousticDrumStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_acoustic_drum_studio_render_stats(&state, viewport, theme_id);
        assert!(stats.total_primitives > 0);
        assert!(
            stats.total_primitives <= ACOUSTIC_DRUM_STUDIO_TARGET_BUDGET,
            "theme {:?} exceeded 2350 combined budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= ACOUSTIC_DRUM_STUDIO_HARD_CEILING);
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("ACDRUM_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create acoustic drum studio capture dir");
    }

    let width = 1600_u32;
    let height = 960_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("acoustic_drum_studio_dark_1600x960", DawThemeId::Dark),
        ("acoustic_drum_studio_light_1600x960", DawThemeId::Light),
        (
            "acoustic_drum_studio_warm_analog_1600x960",
            DawThemeId::WarmAnalog,
        ),
        (
            "acoustic_drum_studio_high_contrast_1600x960",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = AcousticDrumStudioWorkspaceState::showcase_for_theme(theme_id);
        let app = AcousticDrumStudioHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render acoustic drum studio composite workspace");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ACOUSTIC_DRUM_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ACOUSTIC_DRUM_STUDIO_HEADER)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ACOUSTIC_DRUM_STUDIO_BODY)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save acoustic drum studio png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_and_copy_guard_for_w2_acoustic_drum_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/acoustic_drum_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/synth_acoustic_drum_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/acoustic_drum_studio_adapter.rs",
        "crates/unbound-daw/src/bridge/acoustic_drum_studio_bridge.rs",
        "crates/unbound-daw/src/bridge/acoustic_drum_studio_ops.rs",
        "crates/unbound-daw/src/views/acoustic_drum_studio_ui/mod.rs",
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
        "ACDRUM", "RFC", "FDB", "DSP", "FFT", "Draw2d", "Rgba", "NaN", "FNV",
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
