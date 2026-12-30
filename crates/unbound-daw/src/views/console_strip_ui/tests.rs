use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::console_strip_ui::{
    CONSOLE_STRIP_MAX_FRAME_PRIMITIVES, CalibrationRef, CompareSlot, ConsoleCompMode,
    ConsoleEqTopology, ConsoleKnobId, ConsoleSignalOrder, ConsoleStripAction,
    ConsoleStripHarnessApp, ConsoleStripPalette, ConsoleStripSnapshot, ConsoleStripViewState,
    ConsoleStripViewportMetrics, ConsoleTopologyKind, EqBandIndex, EqBandShape, EqBandState,
    FINE_DRAG_MULTIPLIER, FetRatioStep, KnobHitZone, UI_COPY_CATALOG, apply_vertical_drag,
    build_strip_knob_specs, compute_eq_gr_regions, count_full_frame_primitives, effective_band_q,
    evaluate_band_magnitude_db, evaluate_comp_transfer_db, evaluate_composite_eq_db,
    evaluate_hpf_magnitude_db, evaluate_lpf_magnitude_db, freq_to_x, gain_to_y, hit_test_eq_handle,
    hit_test_layered_knob, sample_composite_curve_db, snap_stepped_detent, x_to_freq, y_to_gain,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn zero_hardcoded_rgba_and_redlines_guard() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let module_dir = manifest_dir.join("src/views/console_strip_ui");
    let entries = fs::read_dir(&module_dir).expect("read console_strip_ui dir");

    let pat_rgba = concat!("Draw2dColor::", "Rgba");
    let pat_u = concat!("uns", "afe ");
    let pat_e = concat!("ext", "ern ");
    let pat_hm = concat!("Hash", "Map");
    let pat_hs = concat!("Hash", "Set");

    let mut checked = 0usize;
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let source = fs::read_to_string(&path).expect("read rs file");
        assert!(
            !source.contains(pat_rgba),
            "hardcoded rgba found in {}",
            path.display()
        );
        assert!(
            !source.contains(pat_u),
            "redline u found in {}",
            path.display()
        );
        assert!(
            !source.contains(pat_e),
            "redline e found in {}",
            path.display()
        );
        assert!(
            !source.contains(pat_hm),
            "redline hm found in {}",
            path.display()
        );
        assert!(
            !source.contains(pat_hs),
            "redline hs found in {}",
            path.display()
        );
        checked += 1;
    }
    assert!(checked >= 7);
}

#[test]
fn console_strip_ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("D", "SP"),
        concat!("Bi", "quad"),
        concat!("O", "DE"),
        concat!("R", "K2"),
        concat!("F", "IR"),
        concat!("Tok", "en"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("JS", "ON"),
        concat!("TO", "DO"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
        concat!("Lava", "pipe"),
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
fn four_theme_wcag_contrast_audit_passes() {
    for theme_id in DawThemeId::ALL {
        let palette = ConsoleStripPalette::from_theme(theme_id);
        let min_body = theme_id.min_body_contrast_ratio();
        let min_ui = theme_id.min_ui_contrast_ratio();
        for (slot, fg, bg, is_body) in palette.contrast_audit_pairs() {
            let ratio = contrast_ratio(fg, bg);
            let required = if is_body { min_body } else { min_ui };
            assert!(
                ratio >= required,
                "theme {:?} slot {slot} contrast {ratio:.2} < {required:.2}",
                theme_id
            );
        }
    }
}

#[test]
fn eq_curve_analytical_consistency_and_proportional_q_narrowing() {
    let ref_freqs = [
        30.0_f32, 60.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
    ];
    for topo in ConsoleTopologyKind::ALL {
        let mut snap = ConsoleStripSnapshot::sample_mix_bus();
        snap.topology = topo;
        snap.eq_topology = topo.default_eq_topology();
        let sampled = sample_composite_curve_db(&snap, &ref_freqs);
        assert_eq!(sampled.len(), ref_freqs.len());
        for (&freq, &val) in ref_freqs.iter().zip(sampled.iter()) {
            let expected =
                evaluate_hpf_magnitude_db(freq, snap.preamp.hpf_freq_hz, snap.preamp.hpf_enabled)
                    + evaluate_lpf_magnitude_db(
                        freq,
                        snap.preamp.lpf_freq_hz,
                        snap.preamp.lpf_enabled,
                    )
                    + snap
                        .eq_bands
                        .iter()
                        .map(|b| evaluate_band_magnitude_db(b, freq, snap.eq_topology))
                        .sum::<f32>();
            assert!(
                (val - expected).abs() <= 0.05,
                "EQ error exceeded 0.05 dB at {freq} Hz for {:?}: {val} vs {expected}",
                topo
            );
            assert!((val - evaluate_composite_eq_db(&snap, freq)).abs() <= 1e-5);
        }
    }

    let q_at_3 = effective_band_q(1.0, 3.0, ConsoleEqTopology::ProportionalQ);
    let q_at_12 = effective_band_q(1.0, 12.0, ConsoleEqTopology::ProportionalQ);
    assert!(q_at_12 > q_at_3 * 1.5);

    let band_3 = EqBandState {
        band: EqBandIndex::HighMid,
        enabled: true,
        shape: EqBandShape::Bell,
        freq_hz: 1_000.0,
        gain_db: 3.0,
        q: 1.0,
        default_freq_hz: 1_000.0,
        default_gain_db: 0.0,
        default_q: 1.0,
    };
    let band_12 = EqBandState {
        gain_db: 12.0,
        ..band_3
    };
    let rel_at_1500_3 =
        evaluate_band_magnitude_db(&band_3, 1_500.0, ConsoleEqTopology::ProportionalQ) / 3.0;
    let rel_at_1500_12 =
        evaluate_band_magnitude_db(&band_12, 1_500.0, ConsoleEqTopology::ProportionalQ) / 12.0;
    assert!(rel_at_1500_12 < rel_at_1500_3);

    let regions = compute_eq_gr_regions(Vec2::new(1240.0, 260.0));
    let x = freq_to_x(regions.eq_plot, 1_250.0);
    let f_back = x_to_freq(regions.eq_plot, x);
    assert!((f_back - 1_250.0).abs() < 1.0);
    let y = gain_to_y(regions.eq_plot, 6.5);
    let g_back = y_to_gain(regions.eq_plot, y);
    assert!((g_back - 6.5).abs() < 1e-3);

    let snap = ConsoleStripSnapshot::sample_mix_bus();
    let hmf = snap.eq_bands[2];
    let pt = Vec2::new(
        freq_to_x(regions.eq_plot, hmf.freq_hz),
        gain_to_y(regions.eq_plot, hmf.gain_db),
    );
    assert_eq!(
        hit_test_eq_handle(&snap, Vec2::new(1240.0, 260.0), pt),
        Some(EqBandIndex::HighMid)
    );

    let out_unity = evaluate_comp_transfer_db(&snap.dynamics, -30.0);
    assert!((out_unity - (-30.0)).abs() < 0.2);
    let out_compressed = evaluate_comp_transfer_db(&snap.dynamics, 0.0);
    assert!(out_compressed < -4.0);
}

#[test]
fn layered_knob_hit_test_fine_drag_double_click_reset_and_stepped_detents() {
    let mut state = ConsoleStripViewState::new_full_load_sample(DawThemeId::Dark);
    let specs = build_strip_knob_specs(&state, Vec2::new(1240.0, 290.0), false);
    assert_eq!(specs.len(), 11);

    let knob = &specs[0];
    assert_eq!(
        hit_test_layered_knob(knob, knob.center),
        Some(KnobHitZone::InnerCore)
    );
    let outer_pt = Vec2::new(
        knob.center.x + (knob.inner_radius + knob.outer_radius) * 0.5,
        knob.center.y,
    );
    assert_eq!(
        hit_test_layered_knob(knob, outer_pt),
        Some(KnobHitZone::OuterRing)
    );
    let outside_pt = Vec2::new(knob.center.x + knob.outer_radius + 12.0, knob.center.y);
    assert_eq!(hit_test_layered_knob(knob, outside_pt), None);

    let coarse = apply_vertical_drag(0.5, -28.0, 140.0, false) - 0.5;
    let fine = apply_vertical_drag(0.5, -28.0, 140.0, true) - 0.5;
    assert!((fine - coarse * FINE_DRAG_MULTIPLIER).abs() < 1e-6);

    assert_eq!(snap_stepped_detent(0.0, 5), 0);
    assert_eq!(snap_stepped_detent(0.5, 5), 2);
    assert_eq!(snap_stepped_detent(1.0, 5), 4);

    let before_gain = state.active().eq_bands[2].gain_db;
    assert!(before_gain.abs() > 1.0);
    assert!(state.undo_stack.is_empty());

    assert!(
        state.apply_action(ConsoleStripAction::DoubleClickResetKnob {
            knob: ConsoleKnobId::EqHighMid,
            zone: KnobHitZone::InnerCore,
        })
    );
    assert!(state.active().eq_bands[2].gain_db.abs() < 1e-5);
    assert_eq!(state.undo_stack.len(), 1);

    assert!(state.apply_action(ConsoleStripAction::Undo));
    assert!((state.active().eq_bands[2].gain_db - before_gain).abs() < 1e-5);

    assert!(state.apply_action(ConsoleStripAction::Redo));
    assert!(state.active().eq_bands[2].gain_db.abs() < 1e-5);

    assert!(state.apply_action(ConsoleStripAction::SelectTopology(
        ConsoleTopologyKind::Classic1073
    )));
    assert!(state.apply_action(ConsoleStripAction::DragLayeredKnob {
        knob: ConsoleKnobId::EqLow,
        zone: KnobHitZone::OuterRing,
        delta_y_px: -40.0,
        fine: false,
    }));
    let lf = state.active().eq_bands[0].freq_hz;
    assert!([35.0, 60.0, 110.0, 220.0].contains(&lf));
}

#[test]
fn signal_order_ab_slots_monitoring_and_nan_rejection() {
    let mut state = ConsoleStripViewState::new_full_load_sample(DawThemeId::Dark);
    assert_eq!(
        state.active().signal_order,
        ConsoleSignalOrder::PreFilterEqDyn
    );
    assert!(state.apply_action(ConsoleStripAction::ToggleSignalOrder));
    assert_eq!(
        state.active().signal_order,
        ConsoleSignalOrder::PreFilterDynEq
    );

    assert_eq!(state.active_slot, CompareSlot::SlotA);
    assert!(state.apply_action(ConsoleStripAction::SelectCompareSlot(CompareSlot::SlotB)));
    assert_eq!(state.active_slot, CompareSlot::SlotB);
    assert_eq!(state.active().topology, ConsoleTopologyKind::Classic1073);

    assert!(state.apply_action(ConsoleStripAction::CopyActiveSlotToInactive));
    assert_eq!(state.slot_a.topology, ConsoleTopologyKind::Classic1073);

    assert!(state.apply_action(ConsoleStripAction::ToggleDeltaMonitor));
    assert!(state.delta_monitor);
    assert!(state.apply_action(ConsoleStripAction::ToggleEqualLoudnessBypass));
    assert!(state.equal_loudness_bypass);

    assert_eq!(state.active().calibration, CalibrationRef::RefMinus18);
    assert!(state.apply_action(ConsoleStripAction::CycleCalibration));
    assert_eq!(state.active().calibration, CalibrationRef::RefMinus14);

    assert!(state.apply_action(ConsoleStripAction::SelectCompMode(ConsoleCompMode::Fet)));
    assert!(state.apply_action(ConsoleStripAction::SetSteppedRatio(
        FetRatioStep::AllButtons
    )));
    assert_eq!(
        state.active().dynamics.fet_ratio_step,
        FetRatioStep::AllButtons
    );

    assert!(!state.apply_action(ConsoleStripAction::DragLayeredKnob {
        knob: ConsoleKnobId::PreampDrive,
        zone: KnobHitZone::InnerCore,
        delta_y_px: f32::NAN,
        fine: false,
    }));
    assert!(!state.apply_action(ConsoleStripAction::DragEqHandle {
        band: EqBandIndex::LowMid,
        freq_hz: f32::INFINITY,
        gain_db: 3.0,
    }));
}

#[test]
fn full_load_draw2d_primitive_budget_strictly_within_1250() {
    let viewports = [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)];
    for (w, h) in viewports {
        for theme_id in DawThemeId::ALL {
            let state = ConsoleStripViewState::new_full_load_sample(theme_id);
            let metrics = ConsoleStripViewportMetrics::from_viewport(w, h, 1.0);
            let total = count_full_frame_primitives(&state, metrics);
            assert!(total > 120, "primitive count {total} unexpectedly low");
            assert!(
                total <= CONSOLE_STRIP_MAX_FRAME_PRIMITIVES,
                "primitive count {total} exceeded limit {CONSOLE_STRIP_MAX_FRAME_PRIMITIVES}"
            );
        }
    }
}

#[test]
fn console_strip_offscreen_render_dark_and_light_at_standard_and_narrow_viewports() {
    let out_dir = std::env::var_os("UNBOUND_CONSOLE_STRIP_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let viewports = [
        ("1280x800", 1280u32, 800u32, 1.0_f32),
        ("1024x720", 1024u32, 720u32, 1.0_f32),
    ];

    for (vp_slug, width, height, scale) in viewports {
        let mut rendered_samples = Vec::new();
        for (theme_id, theme_kind, theme_slug) in [
            (DawThemeId::Dark, ThemeKind::Dark, "dark"),
            (DawThemeId::Light, ThemeKind::Light, "light"),
        ] {
            let state = ConsoleStripViewState::new_full_load_sample(theme_id);
            let app = ConsoleStripHarnessApp::new(state, width as f32, height as f32, scale);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
                continue;
            };
            harness.runtime_mut().set_theme(theme_kind);
            let img = harness.render_frame(0.0).expect("render offscreen frame");
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!("console-strip-{vp_slug}-{theme_slug}.png"));
                img.save_png(&png_path).expect("save console strip png");
            }

            let mut sample_pixels = Vec::with_capacity(64);
            for gy in 0..8 {
                for gx in 0..8 {
                    let px = (gx * width / 8).min(width.saturating_sub(1));
                    let py = (gy * height / 8).min(height.saturating_sub(1));
                    sample_pixels.push(img.pixel(px, py));
                }
            }
            rendered_samples.push(sample_pixels);
        }
        if rendered_samples.len() == 2 {
            assert_ne!(
                rendered_samples[0], rendered_samples[1],
                "dark and light renders must differ visually for {vp_slug}"
            );
        }
    }
}
