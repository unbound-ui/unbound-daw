use std::collections::BTreeSet;
use std::f64::consts::PI;

use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::sidechain_routing::{
    KEY_DUCKING_SCOPE_CANVAS, KEY_FILTER_CURVE_CANVAS, KEY_PARALLEL_WIZARD_CARD,
    KEY_ROUTING_MATRIX_CARD, KEY_SIDECHAIN_SELECTOR_CARD, KEY_SIDECHAIN_WORKBENCH_ROOT,
    MAX_DUCKING_SCOPE_DRAW_COMMANDS, MAX_FILTER_CURVE_DRAW_COMMANDS, SidechainRoutingAction,
    SidechainRoutingHarnessApp, SidechainRoutingViewState, UI_COPY_CATALOG,
    build_ducking_scope_commands, build_sidechain_filter_curve_commands,
};
use unbound_daw_core::id::{BusId, TrackId};
use unbound_daw_core::sidechain_routing::{
    ParallelBusPresetKind, ParallelBusWizard, SidechainFilterMode, SidechainFilterSpec,
    SidechainNodeId, SidechainRoutingError, SidechainRoutingGraph, SidechainTapPoint,
};
use unbound_daw_dsp::sidechain_bus::{
    PhaseCoherenceStatus, SidechainBusConfig, SidechainBusProcessor, SidechainKeySourceBuffer,
    check_parallel_phase_coherence, db_to_linear,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

#[test]
fn ac1_sidechain_cycle_detection_blocks_direct_and_multihop_cycles_with_chinese_errors() {
    let mut graph = SidechainRoutingGraph::new();
    let t1 = SidechainNodeId::Track(TrackId::new(1));
    let t2 = SidechainNodeId::Track(TrackId::new(2));
    let t3 = SidechainNodeId::Track(TrackId::new(3));

    let self_err = graph
        .add_route(
            t1,
            t1,
            0,
            SidechainTapPoint::PreFader,
            0.0,
            SidechainFilterSpec::default(),
        )
        .expect_err("direct self loop must be rejected");
    assert!(matches!(self_err, SidechainRoutingError::SelfLoop { .. }));
    assert!(self_err.to_string().contains("自环"));

    graph
        .add_route(
            t1,
            t2,
            0,
            SidechainTapPoint::PostFader,
            0.0,
            SidechainFilterSpec::default(),
        )
        .expect("t1 -> t2");
    graph
        .add_route(
            t2,
            t3,
            0,
            SidechainTapPoint::PostFx,
            -1.0,
            SidechainFilterSpec::default(),
        )
        .expect("t2 -> t3");

    let cycle_err = graph
        .add_route(
            t3,
            t1,
            0,
            SidechainTapPoint::PostFader,
            0.0,
            SidechainFilterSpec::default(),
        )
        .expect_err("3-hop cycle t1 -> t2 -> t3 -> t1 must be rejected");
    match cycle_err {
        SidechainRoutingError::CycleDetected { path, summary } => {
            assert!(path.len() >= 4);
            assert!(summary.contains("轨道 1"));
            assert!(summary.contains("轨道 2"));
            assert!(summary.contains("轨道 3"));
        }
        other => panic!("expected CycleDetected, got {other:?}"),
    }

    let mut view_state = SidechainRoutingViewState::demo_populated(ThemeKind::Dark);
    view_state.apply_action(SidechainRoutingAction::SelectSource(t1));
    view_state.apply_action(SidechainRoutingAction::SelectTarget(t1));
    view_state.apply_action(SidechainRoutingAction::AddCurrentRoute);
    let banner = view_state
        .error_message
        .as_deref()
        .expect("view state must show Chinese cycle error");
    assert!(banner.contains("自环"));
}

#[test]
fn ac2_dsp_kick_ducks_bass_at_least_6db_and_zero_when_disabled_with_phase_check() {
    let sr = 48_000.0;
    let block_size = 1_024;
    let mut cfg = SidechainBusConfig::default();
    cfg.compressor.threshold_db = -26.0;
    cfg.compressor.ratio = 10.0;
    cfg.compressor.attack_ms = 1.0;
    cfg.compressor.release_ms = 85.0;
    cfg.compressor.knee_db = 0.0;
    cfg.filter = SidechainFilterSpec {
        mode: SidechainFilterMode::Off,
        cutoff_hz: 120.0,
        q: 0.707,
    };
    cfg.max_block_size = block_size;
    cfg.telemetry_hop_samples = 32;

    let mut proc = SidechainBusProcessor::new(cfg, sr).expect("processor");

    let mut bass_l = vec![0.0; block_size];
    let mut bass_r = vec![0.0; block_size];
    let mut kick_l = vec![0.0; block_size];
    let mut kick_r = vec![0.0; block_size];
    for i in 0..block_size {
        let t = i as f64 / sr;
        let bass = 0.55 * (2.0 * PI * 55.0 * t).sin();
        bass_l[i] = bass;
        bass_r[i] = bass;
        let kick = if (64..576).contains(&i) {
            let env = (-((i - 64) as f64) / 260.0).exp();
            0.95 * env * (2.0 * PI * 68.0 * t).sin()
        } else {
            0.0
        };
        kick_l[i] = kick;
        kick_r[i] = kick;
    }

    let mut out_l = vec![0.0; block_size];
    let mut out_r = vec![0.0; block_size];
    let sources = [SidechainKeySourceBuffer {
        left: &kick_l,
        right: &kick_r,
        gain_linear: db_to_linear(0.0),
    }];

    proc.process_block_rt(&bass_l, &bass_r, &sources, &mut out_l, &mut out_r)
        .expect("process keyed block");
    assert!(
        proc.compressor().peak_gain_reduction_db() >= 6.0,
        "expected >= 6 dB GR, got {:.2}",
        proc.compressor().peak_gain_reduction_db()
    );
    assert!(proc.telemetry().peak_gain_reduction_db() >= 6.0);

    proc.set_sidechain_enabled(false);
    proc.telemetry_mut().reset_peak();
    proc.process_block_rt(&bass_l, &bass_r, &sources, &mut out_l, &mut out_r)
        .expect("process disabled block");
    assert!(proc.telemetry().peak_gain_reduction_db().abs() < 1e-6);

    let report_aligned = check_parallel_phase_coherence(&bass_l, &bass_r, &out_l, &out_r, 0, 0);
    assert_eq!(report_aligned.status, PhaseCoherenceStatus::Aligned);
}

#[test]
fn ac3_parallel_bus_wizard_generates_routes_and_solo_safe_keeps_bus_audible() {
    let mut graph = SidechainRoutingGraph::new();
    let kick = TrackId::new(1);
    let snare = TrackId::new(2);
    let vocal = TrackId::new(3);
    let bass = TrackId::new(4);

    let drum_bus = ParallelBusWizard::apply_preset(
        &mut graph,
        ParallelBusPresetKind::DrumParallelCompression,
        vec![kick, snare],
        None,
    )
    .expect("drum parallel bus");
    let vocal_bus = ParallelBusWizard::apply_preset(
        &mut graph,
        ParallelBusPresetKind::VocalParallelExcitement,
        vec![vocal],
        None,
    )
    .expect("vocal parallel bus");
    let bass_bus = ParallelBusWizard::apply_preset(
        &mut graph,
        ParallelBusPresetKind::BassHighFreqDrive,
        vec![bass],
        None,
    )
    .expect("bass parallel bus");

    assert!(drum_bus.solo_safe);
    assert!(vocal_bus.solo_safe);
    assert!(bass_bus.solo_safe);

    let mut soloed_tracks = BTreeSet::new();
    soloed_tracks.insert(kick);
    let snap = graph.evaluate_parallel_audibility(
        &soloed_tracks,
        &BTreeSet::new(),
        &BTreeSet::<BusId>::new(),
        &BTreeSet::<BusId>::new(),
    );
    assert_eq!(snap.bus_audible.get(&drum_bus.bus_id), Some(&true));
    assert_eq!(snap.bus_audible.get(&vocal_bus.bus_id), Some(&false));
    assert_eq!(snap.bus_audible.get(&bass_bus.bus_id), Some(&false));
}

#[test]
fn ac4_view_dual_theme_offscreen_render_draw_budget_and_chinese_copy_guard() {
    let forbidden_terms = [
        "TODO",
        "FIXME",
        "ADR-",
        "M9-W2",
        "RFC",
        "crates/",
        "unbound-daw",
        "panic",
        "unwrap",
    ];
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "UI copy must be natural Chinese: {entry}"
        );
        for bad in forbidden_terms {
            assert!(
                !entry.contains(bad),
                "UI copy leaked forbidden term '{bad}': {entry}"
            );
        }
    }

    let state = SidechainRoutingViewState::demo_populated(ThemeKind::Dark);
    let filter_cmds = build_sidechain_filter_curve_commands(
        state.draft_filter,
        state.sample_rate_hz,
        ThemeKind::Dark,
        Vec2::new(420.0, 120.0),
    );
    assert!(!filter_cmds.is_empty());
    assert!(filter_cmds.len() <= MAX_FILTER_CURVE_DRAW_COMMANDS);

    let duck_cmds =
        build_ducking_scope_commands(&state.telemetry, ThemeKind::Dark, Vec2::new(420.0, 160.0));
    assert!(!duck_cmds.is_empty());
    assert!(duck_cmds.len() <= MAX_DUCKING_SCOPE_DRAW_COMMANDS);

    let capture_dir =
        std::env::var_os("SIDECHAIN_ROUTING_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        ("sidechain_1280x800_dark", 1280u32, 800u32, ThemeKind::Dark),
        (
            "sidechain_1280x800_light",
            1280u32,
            800u32,
            ThemeKind::Light,
        ),
        ("sidechain_1024x720_dark", 1024u32, 720u32, ThemeKind::Dark),
        (
            "sidechain_1024x720_light",
            1024u32,
            720u32,
            ThemeKind::Light,
        ),
    ];

    let mut dark_img = None;
    for (name, w, h, theme) in cases {
        let app = SidechainRoutingHarnessApp::populated(theme, w as f32, h as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render offscreen frame");

        for key in [
            KEY_SIDECHAIN_WORKBENCH_ROOT,
            KEY_SIDECHAIN_SELECTOR_CARD,
            KEY_FILTER_CURVE_CANVAS,
            KEY_DUCKING_SCOPE_CANVAS,
            KEY_PARALLEL_WIZARD_CARD,
            KEY_ROUTING_MATRIX_CARD,
        ] {
            let rect = harness
                .runtime_mut()
                .widget_rect(key)
                .expect("workbench widget rect");
            assert!(rect.size.x > 0.0 && rect.size.y > 0.0);
        }

        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save screenshot png");
        }

        if name == "sidechain_1280x800_dark" {
            dark_img = Some(img);
        } else if name == "sidechain_1280x800_light"
            && let Some(prev) = &dark_img
        {
            assert!(img.diff_region_ratio(prev, full_rect, 4) > 0.01);
        }
    }
}
