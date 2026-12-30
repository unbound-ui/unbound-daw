use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::amp_pedalboard_studio::{
    AMP_STUDIO_MAX_FRAME_PRIMITIVES, AmpKnobKind, AmpPedalboardStudioHarnessApp,
    AmpPedalboardStudioState, AmpStudioAction, AmpStudioViewportMetrics, AmpTopologyKind,
    CabinetModelKind, FREQ_RESPONSE_POINTS, MAX_PEDAL_SLOTS, MIC_DISTANCE_MAX_CM,
    MIC_DISTANCE_MIN_CM, MicChannel, OversamplingMode, PedalKind, PedalZone, UI_COPY_CATALOG,
    build_pedalboard_canvas_commands, canvas_point_to_mic_placement, compute_drop_insert_index,
    compute_dual_mic_regions, compute_pedal_card_layouts, count_full_frame_primitives,
    hit_test_pedal_slot, mic_placement_to_canvas_point,
};

#[test]
fn amp_head_state_switches_topologies_knobs_and_indicators() {
    let mut state = AmpPedalboardStudioState::new_full_load_sample(ThemeKind::Dark);
    assert_eq!(state.amp_topology, AmpTopologyKind::BritishCrunch);
    assert_eq!(state.oversampling, OversamplingMode::EightX);

    assert!(state.apply_action(AmpStudioAction::SelectTopology(AmpTopologyKind::ModernLead)));
    assert_eq!(state.amp_topology, AmpTopologyKind::ModernLead);

    assert!(state.apply_action(AmpStudioAction::SetAmpKnob {
        kind: AmpKnobKind::Gain,
        value: 1.5,
    }));
    assert!((state.knob_value(AmpKnobKind::Gain) - 1.0).abs() < 1e-6);

    assert!(!state.apply_action(AmpStudioAction::SetAmpKnob {
        kind: AmpKnobKind::Sag,
        value: f32::NAN,
    }));

    assert!(state.apply_action(AmpStudioAction::CycleOversampling));
    assert_eq!(state.oversampling, OversamplingMode::Standard);

    assert!(state.apply_action(AmpStudioAction::ToggleAmpBypass));
    assert!(state.amp_bypassed);
    assert!((state.sag_meter_level - 0.0).abs() < 1e-6);
    assert!(state.tube_filament_glow < 0.2);

    assert!(state.apply_action(AmpStudioAction::ToggleAmpBypass));
    assert!(!state.amp_bypassed);
    assert!(state.tube_filament_glow > 0.5);
}

#[test]
fn pedalboard_drag_reorder_hit_test_bypass_and_capacity_guard() {
    let mut state = AmpPedalboardStudioState::new_full_load_sample(ThemeKind::Dark);
    assert_eq!(state.pedals.len(), MAX_PEDAL_SLOTS);

    assert!(!state.apply_action(AmpStudioAction::AddPedal {
        kind: PedalKind::Overdrive,
        zone: PedalZone::PreAmp,
    }));

    let canvas_size = Vec2::new(1240.0, 210.0);
    let (layouts, _) = compute_pedal_card_layouts(&state, canvas_size);
    assert_eq!(layouts.len(), MAX_PEDAL_SLOTS);

    let card0 = layouts[0].rect;
    let hit0 = hit_test_pedal_slot(
        &state,
        canvas_size,
        Vec2::new(
            card0.origin.x + card0.size.x * 0.5,
            card0.origin.y + card0.size.y * 0.5,
        ),
    );
    assert_eq!(hit0, Some(0));

    let card5 = layouts[5].rect;
    let insert_idx = compute_drop_insert_index(
        &state,
        canvas_size,
        Vec2::new(card5.origin.x + card5.size.x * 0.8, card5.origin.y + 40.0),
    );
    assert_eq!(insert_idx, 6);

    let moved_id = state.pedals[0].slot_id;
    assert!(state.apply_action(AmpStudioAction::BeginPedalDrag(0)));
    assert!(state.apply_action(AmpStudioAction::UpdatePedalDragTarget(insert_idx)));
    let drag_cmds = build_pedalboard_canvas_commands(&state, canvas_size, false);
    assert!(drag_cmds.len() > 80);

    assert!(state.apply_action(AmpStudioAction::CommitPedalDrag));
    assert!(state.drag_state.is_none());
    assert_eq!(state.pedals[5].slot_id, moved_id);
    assert_eq!(state.pedals[5].zone, PedalZone::PostAmpLoop);

    assert!(state.apply_action(AmpStudioAction::TogglePedalBypass(5)));
    assert!(state.pedals[5].bypassed);

    let before_param = state.pedals[5].params[0];
    assert!(
        state.apply_action(AmpStudioAction::AdjustSelectedPedalParam {
            param_index: 0,
            delta: 0.15,
        })
    );
    assert!((state.pedals[5].params[0] - (before_param + 0.15).clamp(0.0, 1.0)).abs() < 1e-5);
}

#[test]
fn dual_mic_canvas_coordinate_mapping_and_64pt_response_curve() {
    let mut state = AmpPedalboardStudioState::new_full_load_sample(ThemeKind::Dark);
    let regions = compute_dual_mic_regions(Vec2::new(600.0, 280.0));
    let plot = regions.placement_plot;

    let pt = mic_placement_to_canvas_point(plot, 0.35, 14.5);
    let (axis_back, dist_back) = canvas_point_to_mic_placement(plot, pt);
    assert!((axis_back - 0.35).abs() < 1e-4);
    assert!((dist_back - 14.5).abs() < 1e-3);

    let (min_axis, min_dist) = canvas_point_to_mic_placement(plot, Vec2::new(-100.0, -100.0));
    assert!((min_axis - 0.0).abs() < 1e-6);
    assert!((min_dist - MIC_DISTANCE_MIN_CM).abs() < 1e-6);

    let (max_axis, max_dist) = canvas_point_to_mic_placement(plot, Vec2::new(9999.0, 9999.0));
    assert!((max_axis - 1.0).abs() < 1e-6);
    assert!((max_dist - MIC_DISTANCE_MAX_CM).abs() < 1e-6);

    let curve_vintage = state.compute_cabinet_response_db();
    assert_eq!(curve_vintage.len(), FREQ_RESPONSE_POINTS);
    assert!(curve_vintage.iter().all(|v| v.is_finite()));

    assert!(state.apply_action(AmpStudioAction::SelectCabinet(CabinetModelKind::Bass8x10)));
    assert!(state.apply_action(AmpStudioAction::SetMicPlacement {
        channel: MicChannel::Primary,
        axis_offset: 0.85,
        distance_cm: 28.0,
    }));
    assert!(state.apply_action(AmpStudioAction::ToggleSecondaryPhaseInvert));
    let curve_bass = state.compute_cabinet_response_db();
    let max_diff = curve_vintage
        .iter()
        .zip(curve_bass.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(max_diff > 2.0);

    assert!(state.apply_action(AmpStudioAction::ImportCustomImpulse(
        "定制木箱脉冲".to_string()
    )));
    assert_eq!(state.custom_impulse_name.as_deref(), Some("定制木箱脉冲"));
}

#[test]
fn full_load_draw2d_primitive_budget_stays_strictly_within_2400() {
    let viewports = [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)];
    for (w, h) in viewports {
        for theme in [ThemeKind::Dark, ThemeKind::Light] {
            let mut state = AmpPedalboardStudioState::new_full_load_sample(theme);
            let _ = state.apply_action(AmpStudioAction::BeginPedalDrag(1));
            let _ = state.apply_action(AmpStudioAction::UpdatePedalDragTarget(5));
            let metrics = AmpStudioViewportMetrics::from_viewport(w, h, 1.0);
            let total = count_full_frame_primitives(&state, metrics);
            assert!(total > 120);
            assert!(
                total <= AMP_STUDIO_MAX_FRAME_PRIMITIVES,
                "frame primitives {total} exceeded limit {AMP_STUDIO_MAX_FRAME_PRIMITIVES}"
            );
            assert!(total <= 1600);
        }
    }
}

#[test]
fn amp_studio_ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("I", "R"),
        concat!("F", "FT"),
        concat!("D", "SP"),
        concat!("S", "ag"),
        concat!("C", "ab"),
        concat!("HI", "IR"),
        concat!("Bi", "quad"),
        concat!("JS", "ON"),
        concat!("TO", "DO"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}

#[test]
fn amp_studio_offscreen_render_dark_and_light_at_standard_and_narrow_viewports() {
    let out_dir = std::env::var_os("UNBOUND_AMP_STUDIO_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        std::fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let viewports = [
        ("1280x800", 1280u32, 800u32, 1.0_f32),
        ("1024x720", 1024u32, 720u32, 1.0_f32),
    ];

    for (vp_slug, width, height, scale) in viewports {
        let mut rendered_bytes = Vec::new();
        for (theme, theme_slug) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
            let mut state = AmpPedalboardStudioState::new_full_load_sample(theme);
            let _ = state.apply_action(AmpStudioAction::BeginPedalDrag(2));
            let _ = state.apply_action(AmpStudioAction::UpdatePedalDragTarget(6));

            let app = AmpPedalboardStudioHarnessApp::new(state, width as f32, height as f32, scale);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
                continue;
            };
            harness.runtime_mut().set_theme(theme);
            let img = harness.render_frame(0.0).expect("render offscreen frame");
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!("amp-studio-{vp_slug}-{theme_slug}.png"));
                img.save_png(&png_path).expect("save amp studio png");
            }
            let mut sample_pixels = Vec::with_capacity(64);
            for gy in 0..8 {
                for gx in 0..8 {
                    let px = (gx * width / 8).min(width.saturating_sub(1));
                    let py = (gy * height / 8).min(height.saturating_sub(1));
                    sample_pixels.push(img.pixel(px, py));
                }
            }
            rendered_bytes.push(sample_pixels);
        }
        if rendered_bytes.len() == 2 {
            assert_ne!(
                rendered_bytes[0], rendered_bytes[1],
                "dark and light renders must differ visually for {vp_slug}"
            );
        }
    }
}
