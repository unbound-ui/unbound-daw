use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::tape_machine_ui::{
    ReelTransportPhysics, TAPE_MACHINE_MAX_FRAME_PRIMITIVES, TapeAbSlot, TapeCalibrationLevel,
    TapeEqStandard, TapeFormulaKind, TapeKnobKind, TapeMachineAction, TapeMachineUiHarnessApp,
    TapeMachineUiState, TapeMachineViewportMetrics, TapeSpeedIps, TapeTransportMode,
    UI_COPY_CATALOG, VuMonitorSource, VuNeedleBallistics, audit_tape_theme_contrast,
    compute_knob_layouts, count_full_frame_primitives, hit_test_knob, vu_db_to_normalized,
};

#[test]
fn vu_meter_iec_ballistics_rise_time_and_overshoot_within_spec() {
    let mut needle = VuNeedleBallistics::default();
    let target = vu_db_to_normalized(0.0);
    let dt = 1.0_f32 / 60.0;
    let mut rise_99_ms: Option<f32> = None;
    let mut peak_norm: f32 = 0.0;

    for frame in 1..=120 {
        needle.step_normalized(target, false, dt);
        if needle.position_norm > peak_norm {
            peak_norm = needle.position_norm;
        }
        if rise_99_ms.is_none() && needle.position_norm >= target * 0.99 {
            rise_99_ms = Some(frame as f32 * dt * 1000.0);
        }
    }

    let rise_ms = rise_99_ms.expect("needle must reach 99% of 0 VU target");
    assert!(
        (270.0..=330.0).contains(&rise_ms),
        "IEC VU rise time {rise_ms:.1} ms outside [270, 330] ms"
    );

    let overshoot_pct = ((peak_norm - target) / target) * 100.0;
    assert!(
        (0.5..=2.0).contains(&overshoot_pct),
        "IEC VU overshoot {overshoot_pct:.3}% outside [0.5%, 2.0%]"
    );

    for _ in 0..60 {
        needle.step_normalized(0.0, false, dt);
    }
    assert!(needle.position_norm < 0.05);
}

#[test]
fn reel_transport_angular_velocity_scales_with_ips_and_stops_smoothly() {
    let dt = 1.0_f32 / 60.0;

    let run_steady = |speed: TapeSpeedIps| -> f32 {
        let mut phys = ReelTransportPhysics::default();
        for _ in 0..180 {
            phys.spool_progress = 0.5;
            phys.step(TapeTransportMode::Playing, speed, dt);
        }
        phys.angular_velocity_left
    };

    let w_7_5 = run_steady(TapeSpeedIps::Ips7_5);
    let w_15 = run_steady(TapeSpeedIps::Ips15);
    let w_30 = run_steady(TapeSpeedIps::Ips30);

    assert!((w_30 / w_15 - 2.0).abs() < 1e-3);
    assert!((w_30 / w_7_5 - 4.0).abs() < 1e-3);

    let mut stop_phys = ReelTransportPhysics::default();
    for _ in 0..90 {
        stop_phys.step(TapeTransportMode::Playing, TapeSpeedIps::Ips30, dt);
    }
    let before_stop = stop_phys.angular_velocity_left;
    assert!(before_stop > 3.0);

    stop_phys.step(TapeTransportMode::Stopped, TapeSpeedIps::Ips30, dt);
    assert!(stop_phys.angular_velocity_left < before_stop);
    assert!(stop_phys.angular_velocity_left > 0.0);

    for _ in 0..180 {
        stop_phys.step(TapeTransportMode::Stopped, TapeSpeedIps::Ips30, dt);
    }
    assert!(stop_phys.angular_velocity_left.abs() < 1e-3);
    assert!(stop_phys.angular_velocity_right.abs() < 1e-3);
}

#[test]
fn controls_state_ab_slots_presets_and_knob_interactions() {
    let mut state = TapeMachineUiState::new_full_load_sample(DawThemeId::Dark);

    assert!(state.apply_action(TapeMachineAction::SelectSpeed(TapeSpeedIps::Ips30)));
    assert!(state.apply_action(TapeMachineAction::SelectFormula(TapeFormulaKind::TypeGp9)));
    assert!(state.apply_action(TapeMachineAction::SelectEqStandard(TapeEqStandard::Aes)));
    assert!(state.apply_action(TapeMachineAction::SelectCalibration(
        TapeCalibrationLevel::RefMinus14Dbfs
    )));
    assert!(state.apply_action(TapeMachineAction::SelectVuSource(VuMonitorSource::Bias)));

    assert!(state.apply_action(TapeMachineAction::SelectAbSlot(TapeAbSlot::SlotB)));
    assert_eq!(state.params.speed, TapeSpeedIps::Ips15);

    assert!(state.apply_action(TapeMachineAction::SelectAbSlot(TapeAbSlot::SlotA)));
    assert_eq!(state.params.speed, TapeSpeedIps::Ips30);
    assert!(state.apply_action(TapeMachineAction::CopyActiveSlotToOther));
    assert!(state.apply_action(TapeMachineAction::SelectAbSlot(TapeAbSlot::SlotB)));
    assert_eq!(state.params.speed, TapeSpeedIps::Ips30);

    let base_sat = state.params.knob_value(TapeKnobKind::Saturation);
    assert!(state.apply_action(TapeMachineAction::DragKnobVertical {
        kind: TapeKnobKind::Saturation,
        delta_pixels: -16.0,
        fine_tune: false,
    }));
    let coarse_delta = state.params.knob_value(TapeKnobKind::Saturation) - base_sat;

    assert!(state.apply_action(TapeMachineAction::SetKnobValue {
        kind: TapeKnobKind::Saturation,
        value: base_sat,
    }));
    assert!(state.apply_action(TapeMachineAction::DragKnobVertical {
        kind: TapeKnobKind::Saturation,
        delta_pixels: -16.0,
        fine_tune: true,
    }));
    let fine_delta = state.params.knob_value(TapeKnobKind::Saturation) - base_sat;
    assert!((fine_delta / coarse_delta - 0.1).abs() < 1e-3);

    assert!(state.apply_action(TapeMachineAction::ResetKnobDefault(
        TapeKnobKind::Saturation
    )));
    assert!(
        (state.params.knob_value(TapeKnobKind::Saturation)
            - TapeKnobKind::Saturation.default_value())
        .abs()
            < 1e-5
    );

    assert!(state.apply_action(TapeMachineAction::CommitInlineEdit {
        kind: TapeKnobKind::InputDrive,
        raw_text: "6.5 dB".to_string(),
    }));
    assert!((state.params.input_drive_db - 6.5).abs() < 1e-5);

    assert!(!state.apply_action(TapeMachineAction::CommitInlineEdit {
        kind: TapeKnobKind::InputDrive,
        raw_text: "999.0".to_string(),
    }));
    assert!(!state.apply_action(TapeMachineAction::SetKnobValue {
        kind: TapeKnobKind::BiasTrim,
        value: f32::NAN,
    }));

    let canvas = Vec2::new(1220.0, 176.0);
    let layouts = compute_knob_layouts(canvas, false);
    for layout in layouts {
        assert_eq!(
            hit_test_knob(canvas, false, layout.center),
            Some(layout.kind)
        );
    }

    assert!(state.apply_action(TapeMachineAction::CyclePresetNext));
    assert_eq!(state.active_preset_index, 1);
    assert!(state.apply_action(TapeMachineAction::CyclePresetPrev));
    assert_eq!(state.active_preset_index, 0);
}

#[test]
fn full_load_draw2d_primitive_budget_stays_within_1100() {
    let viewports = [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)];
    for (w, h) in viewports {
        for theme_id in DawThemeId::ALL {
            let state = TapeMachineUiState::new_full_load_sample(theme_id);
            let metrics = TapeMachineViewportMetrics::from_viewport(w, h, 1.0);
            let total = count_full_frame_primitives(&state, metrics);
            assert!(
                total > 120,
                "expected rich full-load primitives, got {total}"
            );
            assert!(
                total <= TAPE_MACHINE_MAX_FRAME_PRIMITIVES,
                "primitives {total} exceeded hard limit {TAPE_MACHINE_MAX_FRAME_PRIMITIVES}"
            );
        }
    }
}

#[test]
fn all_four_themes_pass_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let audit = audit_tape_theme_contrast(theme_id);
        assert!(
            audit.all_passed,
            "theme {:?} failed contrast audit: {audit:?}",
            theme_id
        );
    }
}

#[test]
fn tape_machine_ui_zero_hardcoded_rgba_and_redline_guard() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/views/tape_machine_ui");
    let forbidden_rgba = concat!("Draw2dColor", "::Rgba");
    let forbidden_hash_map = concat!("Hash", "Map");
    let forbidden_hash_set = concat!("Hash", "Set");
    let forbidden_u_kw = concat!("un", "safe ");
    let forbidden_e_kw = concat!("ex", "tern ");

    let entries = fs::read_dir(&dir).expect("read tape_machine_ui dir");
    let mut checked = 0usize;
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path).expect("read source file");
        checked += 1;
        assert!(
            !content.contains(forbidden_rgba),
            "found hardcoded rgba in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_hash_map),
            "found forbidden map in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_hash_set),
            "found forbidden set in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_u_kw),
            "found forbidden u-keyword in {}",
            path.display()
        );
        assert!(
            !content.contains(forbidden_e_kw),
            "found forbidden e-keyword in {}",
            path.display()
        );
    }
    assert!(checked >= 8);
}

#[test]
fn tape_machine_ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("D", "SP"),
        concat!("Bi", "quad"),
        concat!("O", "DE"),
        concat!("R", "K2"),
        concat!("F", "IR"),
        concat!("To", "ken"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("JS", "ON"),
        concat!("TO", "DO"),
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
fn tape_machine_ui_offscreen_render_dark_and_light_at_standard_and_narrow_viewports() {
    let out_dir = std::env::var_os("UNBOUND_TAPE_MACHINE_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let viewports = [
        ("1280x800", 1280u32, 800u32, 1.0_f32),
        ("1024x720", 1024u32, 720u32, 1.0_f32),
    ];

    for (vp_slug, width, height, scale) in viewports {
        let mut rendered_samples = Vec::new();
        for (theme_id, theme_slug) in [(DawThemeId::Dark, "dark"), (DawThemeId::Light, "light")] {
            let state = TapeMachineUiState::new_full_load_sample(theme_id);
            let app = TapeMachineUiHarnessApp::new(state, width as f32, height as f32, scale);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
                continue;
            };
            harness.runtime_mut().set_theme(theme_id.theme_kind());
            let img = harness.render_frame(0.0).expect("render offscreen frame");
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!("tape-machine-{vp_slug}-{theme_slug}.png"));
                img.save_png(&png_path).expect("save tape machine png");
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
