use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::bridge::acoustic_drum_studio_bridge::{
    apply_console_hit_to_core_and_views, apply_console_knob_to_core_and_views,
    apply_stage_hit_to_core_and_views, apply_stage_mic_drag_to_core_and_views,
    apply_telemetry_to_stage_view, build_dsp_params_from_core_state, sync_views_from_core_state,
};
use unbound_daw::views::acoustic_drum_bleed_console_ui::{
    AcousticDrumConsoleHit, AcousticDrumConsoleViewState, ConsoleAbSlot, DrumKnobId,
    DrumRoomProfile, DrumShellMaterial,
};
use unbound_daw::views::acoustic_drum_kit_stage_ui::state::{
    AcousticDrumStageHit, AcousticDrumStageViewState, DrumPieceKind, MicHandleKind,
};
use unbound_daw::views::acoustic_drum_studio_ui::{
    ACDRUM_STUDIO_COMBINED_MAX_PRIMITIVES, ACDRUM_STUDIO_HARD_CEILING_PRIMITIVES,
    AcousticDrumStudioHarnessApp, AcousticDrumStudioWorkspaceState, KEY_ACOUSTIC_DRUM_STUDIO_BODY,
    KEY_ACOUSTIC_DRUM_STUDIO_HEADER, KEY_ACOUSTIC_DRUM_STUDIO_ROOT, UI_COPY_CATALOG,
    measure_acoustic_drum_studio_render_stats,
};
use unbound_daw::views::layout::WorkspaceLayoutState;
use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_daw_audio::create_acoustic_drum_rt_channel;
use unbound_daw_core::acoustic_drum_model::{AbSlot, DrumPieceId, RoomProfileKind};
use unbound_daw_core::acoustic_drum_studio_bridge::showcase_acoustic_drum_studio_state;
use unbound_daw_dsp::nodes::acoustic_drum_studio::AcousticDrumStudioProcessor;
use unbound_ui::math::{Rect, Vec2};

#[test]
fn w2_acoustic_drum_bidirectional_bridge_and_rt_telemetry() {
    let mut core = showcase_acoustic_drum_studio_state();
    let mut stage = AcousticDrumStageViewState::full_load_showcase();
    let mut console = AcousticDrumConsoleViewState::full_load_showcase();
    sync_views_from_core_state(&core, &mut stage, &mut console);

    let hit_ev = apply_stage_hit_to_core_and_views(
        AcousticDrumStageHit::DrumPiece(DrumPieceKind::Kick),
        &mut core,
        &mut stage,
        &mut console,
    )
    .expect("audition drum hit event");
    assert_eq!(core.selected_piece, DrumPieceId::Kick);
    assert_eq!(hit_ev.piece_index, 0);

    apply_stage_mic_drag_to_core_and_views(
        MicHandleKind::OverheadLeft,
        [0.24, 0.12],
        &mut core,
        &mut stage,
        &mut console,
    );
    assert!(core.active_engine().geometry.overhead_spread_m > 1.0);

    apply_console_hit_to_core_and_views(
        AcousticDrumConsoleHit::SelectRoomProfile(DrumRoomProfile::ConcertHall),
        &mut core,
        &mut stage,
        &mut console,
    );
    assert_eq!(
        core.active_engine().geometry.room_profile,
        RoomProfileKind::ConcertHall
    );

    apply_console_hit_to_core_and_views(
        AcousticDrumConsoleHit::SelectShellMaterial(DrumShellMaterial::Brass),
        &mut core,
        &mut stage,
        &mut console,
    );
    apply_console_knob_to_core_and_views(
        DrumKnobId::GlobalBleed,
        0.80,
        &mut core,
        &mut stage,
        &mut console,
    );
    assert!((core.active_engine().global_bleed_scale - 1.2).abs() < 1e-4);

    apply_console_hit_to_core_and_views(
        AcousticDrumConsoleHit::SwitchAbSlot(ConsoleAbSlot::SlotB),
        &mut core,
        &mut stage,
        &mut console,
    );
    assert_eq!(core.active_slot, AbSlot::SlotB);

    let dsp_params = build_dsp_params_from_core_state(&core);
    let mut proc = AcousticDrumStudioProcessor::new(48_000.0);
    proc.update_dsp_params(&dsp_params);
    let (mut rt_proc, mut consumer) = create_acoustic_drum_rt_channel(proc);
    rt_proc.trigger_hit(hit_ev);
    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];
    rt_proc.process_rt_block(&mut out_l, &mut out_r);

    let snap = consumer.pull_latest();
    apply_telemetry_to_stage_view(&snap, &mut stage);
    assert!(stage.master_peak_l.is_finite() && stage.master_peak_r.is_finite());

    let mut layout = WorkspaceLayoutState::default();
    layout.select_acoustic_drum_studio_tab();
    assert!(layout.acoustic_drum_studio_drawer_active);
    assert!(layout.bottom_drawer_open);
}

#[test]
fn ui_copy_zero_internal_jargon_guard_for_w2_acdrum_studio() {
    let forbidden = [
        "ACDRUM",
        "RFC",
        "M12",
        "W4",
        "W5",
        "Bessel",
        "Helmholtz",
        "Bleed",
        "Draw2d",
        "Rgba",
        "NaN",
        "TODO",
    ];
    for copy in UI_COPY_CATALOG {
        assert!(!copy.is_empty());
        for bad in forbidden {
            assert!(
                !copy.contains(bad),
                "forbidden internal token {bad} leaked in {copy}"
            );
        }
    }
}

#[test]
fn w2_acoustic_drum_studio_render_4_themes_and_budget_guard() {
    let width = 1280u32;
    let height = 1140u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);

    let capture_dir = std::env::var_os("UNBOUND_DAW_ACDRUM_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create acdrum visual capture dir");
    }

    let cases = [
        ("acoustic_drum_studio_dark_1280x1140", DawThemeId::Dark),
        ("acoustic_drum_studio_light_1280x1140", DawThemeId::Light),
        (
            "acoustic_drum_studio_warm_analog_1280x1140",
            DawThemeId::WarmAnalog,
        ),
        (
            "acoustic_drum_studio_high_contrast_1280x1140",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = AcousticDrumStudioWorkspaceState::showcase_for_theme(theme_id);
        let stats = measure_acoustic_drum_studio_render_stats(
            &state,
            Vec2::new(width as f32, height as f32),
            theme_id,
        );
        assert!(
            stats.total_primitives <= ACDRUM_STUDIO_COMBINED_MAX_PRIMITIVES,
            "combined primitives {} exceeded {}",
            stats.total_primitives,
            ACDRUM_STUDIO_COMBINED_MAX_PRIMITIVES
        );
        assert!(stats.total_primitives <= ACDRUM_STUDIO_HARD_CEILING_PRIMITIVES);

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
fn source_hygiene_guard_for_w2_acdrum_files() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let prod_files = [
        "crates/unbound-daw-core/src/acoustic_drum_studio_bridge/mod.rs",
        "crates/unbound-daw-dsp/src/registry/synth_acoustic_drum_studio.rs",
        "crates/unbound-daw-dsp/src/nodes/acoustic_drum_studio.rs",
        "crates/unbound-daw-audio/src/acoustic_drum_rt.rs",
        "crates/unbound-daw/src/bridge/acoustic_drum_studio_bridge.rs",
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
    let forbidden_unimplemented = ["un", "implemented!("].concat();
    let forbidden_rgba = ["Draw2dColor::", "Rgba"].concat();
    let forbidden_rgba8 = ["Rgba8::", "new"].concat();

    for rel in prod_files {
        let full_path = workspace_root.join(rel);
        let src = fs::read_to_string(&full_path).expect("read w2 acdrum source file");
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
