use unbound_daw_dsp::nodes::NoteSource;
use unbound_daw_dsp::nodes::fm_synth::{FM4_OPERATOR_COUNT, all_fm_algorithms};
use unbound_daw_dsp::nodes::granular::{GranularParams, GranularSynth, GranularWindowKind};
use unbound_daw_dsp::nodes::wavetable::{WarpMode, WavetableBankKind};
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::synth_visualizers::{
    FM_TOPOLOGY_MAX_PRIMITIVES, FmTopologyAction, FmTopologyVisualizerState,
    GRANULAR_CLOUD_MAX_PRIMITIVES, GranularCloudAction, GranularCloudVisualizerState,
    UI_COPY_CATALOG, WAVETABLE_2D_MAX_PRIMITIVES, WAVETABLE_3D_MAX_PRIMITIVES, WavetableRenderMode,
    WavetableVisualizerAction, WavetableVisualizerState, build_fm_topology_draw_commands,
    build_granular_draw_commands, build_wavetable_draw_commands, compute_topology_layout,
};

#[test]
fn wavetable_3d_and_2d_stay_within_single_frame_primitive_budget() {
    let mut state = WavetableVisualizerState::default();
    let size = Vec2::new(600.0, 260.0);
    let warps = [
        WarpMode::None,
        WarpMode::BendPlus,
        WarpMode::BendMinus,
        WarpMode::Asym,
        WarpMode::Fold,
        WarpMode::HardSync,
    ];

    for kind in WavetableBankKind::ALL {
        let _ = state.apply_action(WavetableVisualizerAction::SetBank(kind));
        for warp in warps {
            let _ = state.apply_action(WavetableVisualizerAction::SetWarpMode(warp));
            let _ = state.apply_action(WavetableVisualizerAction::SetWarpAmount(0.45));
            let _ = state.apply_action(WavetableVisualizerAction::SetModulatedMorph(Some(0.72)));

            let _ = state.apply_action(WavetableVisualizerAction::SetRenderMode(
                WavetableRenderMode::Isometric3D,
            ));
            for theme in [ThemeKind::Dark, ThemeKind::Light] {
                let cmds = build_wavetable_draw_commands(&state, size, theme);
                assert!(cmds.len() < WAVETABLE_3D_MAX_PRIMITIVES);
                assert!(cmds.len() >= 10);
            }

            let _ = state.apply_action(WavetableVisualizerAction::SetRenderMode(
                WavetableRenderMode::Contour2D,
            ));
            for theme in [ThemeKind::Dark, ThemeKind::Light] {
                let cmds = build_wavetable_draw_commands(&state, size, theme);
                assert!(cmds.len() < WAVETABLE_2D_MAX_PRIMITIVES);
                assert!(cmds.len() >= 6);
            }
        }
    }
}

#[test]
fn wavetable_cache_reuses_precomputed_frames_and_drag_updates_morph_warp() {
    let mut state = WavetableVisualizerState::default();
    let initial_rebuilds = state.cache_rebuilds();
    state.refresh_cache();
    assert_eq!(state.cache_rebuilds(), initial_rebuilds);

    assert!(state.apply_action(WavetableVisualizerAction::SetMorph(0.60)));
    assert_eq!(state.cache_rebuilds(), initial_rebuilds);

    let rect = Rect::new(0.0, 0.0, 400.0, 200.0);
    assert!(
        state.apply_action(WavetableVisualizerAction::BeginCanvasDrag {
            pointer: Vec2::new(100.0, 100.0),
            canvas_rect: rect,
        })
    );
    assert!(
        state.apply_action(WavetableVisualizerAction::UpdateCanvasDrag {
            pointer: Vec2::new(200.0, 50.0),
            canvas_rect: rect,
            fine_tune: false,
        })
    );
    assert!((state.morph - 0.85).abs() < 1e-4);
    assert!((state.warp_amount - 0.25).abs() < 1e-4);
    assert!(state.cache_rebuilds() > initial_rebuilds);
    assert!(state.apply_action(WavetableVisualizerAction::EndCanvasDrag));
}

#[test]
fn fm_all_eight_topologies_auto_layout_without_overlap_and_hit_test() {
    let mut state = FmTopologyVisualizerState::default();
    let size = Vec2::new(580.0, 240.0);
    let canvas_rect = Rect::new(10.0, 20.0, size.x, size.y);

    for &alg in all_fm_algorithms() {
        let _ = state.apply_action(FmTopologyAction::SelectAlgorithm(alg));
        let topo = state.topology();
        let boxes = compute_topology_layout(topo, size);
        let carriers = boxes.iter().filter(|b| b.is_carrier).count();
        assert_eq!(carriers, alg.carrier_count());

        for i in 0..FM4_OPERATOR_COUNT {
            for j in (i + 1)..FM4_OPERATOR_COUNT {
                let a = boxes[i].rect;
                let b = boxes[j].rect;
                let separated = a.origin.x + a.size.x <= b.origin.x + 0.5
                    || b.origin.x + b.size.x <= a.origin.x + 0.5
                    || a.origin.y + a.size.y <= b.origin.y + 0.5
                    || b.origin.y + b.size.y <= a.origin.y + 0.5;
                assert!(separated);
            }
        }

        for item in &boxes {
            let center = Vec2::new(
                canvas_rect.origin.x + item.rect.origin.x + item.rect.size.x * 0.5,
                canvas_rect.origin.y + item.rect.origin.y + item.rect.size.y * 0.5,
            );
            let _ = state.apply_action(FmTopologyAction::ClickCanvas {
                pointer: center,
                canvas_rect,
            });
            assert_eq!(state.focused_operator, item.op_index);
        }

        let cmds = build_fm_topology_draw_commands(&state, size, ThemeKind::Dark);
        assert!(cmds.len() <= FM_TOPOLOGY_MAX_PRIMITIVES);
        assert!(cmds.len() >= 10);
    }
}

#[test]
fn granular_cloud_renders_live_synth_snapshot_and_all_windows() {
    let mut synth = GranularSynth::new(GranularParams::default(), 48_000.0, RenderSeed::new(42));
    synth.note_on(60, 112, NoteSource::Sequence);
    let mut out_l = [0.0; BLOCK_FRAMES];
    let mut out_r = [0.0; BLOCK_FRAMES];
    for _ in 0..24 {
        synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
    }
    let snapshot = synth.capture_grain_snapshot();
    assert!(snapshot.active_count > 0);

    let mut state = GranularCloudVisualizerState::default();
    assert!(state.apply_action(GranularCloudAction::UpdateCloudSnapshot(Box::new(snapshot))));

    let size = Vec2::new(960.0, 180.0);
    for window in GranularWindowKind::ALL {
        let _ = state.apply_action(GranularCloudAction::SetWindowKind(window));
        for theme in [ThemeKind::Dark, ThemeKind::Light] {
            let cmds = build_granular_draw_commands(&state, size, theme);
            assert!(cmds.len() <= GRANULAR_CLOUD_MAX_PRIMITIVES);
            assert!(cmds.len() >= 10);
        }
    }

    assert!(state.apply_action(GranularCloudAction::ToggleFreeze));
    assert!(state.params.freeze);
    assert!(state.cloud.frozen);
}

#[test]
fn chinese_ui_copy_catalog_is_complete_and_clean() {
    assert!(UI_COPY_CATALOG.len() >= 60);
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
}
