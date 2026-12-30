mod views {
    #[path = "../src/views/granular_pad_hud_ui/mod.rs"]
    pub mod granular_pad_hud_ui;
    pub use unbound_daw::views::studio_theme;
}

use std::collections::BTreeSet;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::granular_pad_hud_ui::copy::{
    COPY_BTN_ACTIVE_OFF, COPY_BTN_ACTIVE_ON, COPY_BTN_BURST, COPY_BTN_FREEZE, COPY_BTN_MODE,
    COPY_BTN_RESET, COPY_BTN_UNFREEZE, COPY_MODE_BURST, COPY_MODE_CLOUD, COPY_MODE_FREEZE,
    COPY_MODE_SHIMMER, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_PREFIX_TRIGGER,
    COPY_STATE_ACTIVE, COPY_STATE_FROZEN, COPY_STATE_IDLE, COPY_STATUS_BURST, COPY_STATUS_FROZEN,
    COPY_STATUS_READY, active_button_label, engine_state_label, format_grain_count, format_ms,
    format_percent, format_semitones, freeze_button_label, mode_label,
};
use crate::views::granular_pad_hud_ui::{
    CONTROL_BUTTON_COUNT, DEFAULT_VIEWPORT_H, DEFAULT_VIEWPORT_W, GRANULAR_PAD_HUD_MAX_PRIMITIVES,
    GrainParticle, GranularPadAction, GranularPadButton, GranularPadHudColors,
    GranularPadHudLayout, GranularPadHudState, GranularPadHudView, GranularPadMode,
    KEY_GRANULAR_PAD_HUD_CANVAS, KEY_GRANULAR_PAD_HUD_ROOT, MAX_GRAIN_PARTICLES, MIN_VIEWPORT_H,
    MIN_VIEWPORT_W, PAD_GRID_LINES, UI_COPY_CATALOG, build_granular_pad_hud_commands,
    button_to_action, hit_test_button, normalize_viewport, pointer_to_pad_xy, sanitize_range,
    sanitize_unit,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn all_themes() -> [DawThemeId; 4] {
    [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ]
}

fn sample_particles(count: usize) -> Vec<GrainParticle> {
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let t = (idx as f32) / (count.max(1) as f32);
        out.push(GrainParticle {
            x: (0.15 + t * 0.7).clamp(0.0, 1.0),
            y: (0.2 + (t * 0.8).sin().abs() * 0.65).clamp(0.0, 1.0),
            size: 0.2 + (idx % 5) as f32 * 0.16,
            energy: 0.35 + (idx % 4) as f32 * 0.2,
            pan: -0.9 + t * 1.8,
        });
    }
    out
}

fn count_circle_primitives(cmds: &[Draw2dCommand]) -> usize {
    cmds.iter()
        .filter(|cmd| matches!(cmd, Draw2dCommand::Circle { .. }))
        .count()
}

fn rect_center(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn assert_xy_close(actual: Option<(f32, f32)>, expected_x: f32, expected_y: f32) {
    assert!(actual.is_some());
    if let Some((x, y)) = actual {
        assert!((x - expected_x).abs() < 1e-4);
        assert!((y - expected_y).abs() < 1e-4);
    }
}

fn rendered_debug_blob(cmds: &[Draw2dCommand]) -> String {
    let mut out = String::new();
    for cmd in cmds {
        out.push_str(&format!("{cmd:?}\n"));
    }
    out
}

#[test]
fn default_state_constants_and_keys_are_valid() {
    let state = GranularPadHudState::default();
    assert_eq!(state.theme_id, DawThemeId::Dark);
    assert_eq!(state.mode, GranularPadMode::Cloud);
    assert!(state.active);
    assert!(!state.frozen);
    assert_eq!(state.burst_count, 0);
    assert!(!state.last_burst_active);
    assert!(state.particles.is_empty());

    assert_eq!(MAX_GRAIN_PARTICLES, 48);
    assert_eq!(GRANULAR_PAD_HUD_MAX_PRIMITIVES, 320);
    assert_eq!(CONTROL_BUTTON_COUNT, 5);
    assert_eq!(PAD_GRID_LINES, 4);
    assert_eq!(MIN_VIEWPORT_W, 360.0);
    assert_eq!(MIN_VIEWPORT_H, 280.0);
    assert_eq!(DEFAULT_VIEWPORT_W, 720.0);
    assert_eq!(DEFAULT_VIEWPORT_H, 460.0);

    assert_ne!(KEY_GRANULAR_PAD_HUD_ROOT, 0);
    assert_ne!(KEY_GRANULAR_PAD_HUD_CANVAS, 0);
    assert_ne!(KEY_GRANULAR_PAD_HUD_ROOT, KEY_GRANULAR_PAD_HUD_CANVAS);
}

#[test]
fn xy_pad_pointer_mapping_and_button_hit_testing() {
    let layout = GranularPadHudLayout::compute(Rect::new(0.0, 0.0, 720.0, 460.0));
    let pad = layout.pad_area_rect;

    assert_xy_close(
        pointer_to_pad_xy(Vec2::new(pad.origin.x, pad.origin.y), pad),
        0.0,
        1.0,
    );
    assert_xy_close(
        pointer_to_pad_xy(Vec2::new(pad.origin.x + pad.size.x, pad.origin.y), pad),
        1.0,
        1.0,
    );
    assert_xy_close(
        pointer_to_pad_xy(Vec2::new(pad.origin.x, pad.origin.y + pad.size.y), pad),
        0.0,
        0.0,
    );
    assert_xy_close(
        pointer_to_pad_xy(
            Vec2::new(pad.origin.x + pad.size.x, pad.origin.y + pad.size.y),
            pad,
        ),
        1.0,
        0.0,
    );
    assert_xy_close(pointer_to_pad_xy(rect_center(pad), pad), 0.5, 0.5);
    assert_xy_close(
        pointer_to_pad_xy(
            Vec2::new(
                pad.origin.x + pad.size.x * 0.25,
                pad.origin.y + pad.size.y * 0.25,
            ),
            pad,
        ),
        0.25,
        0.75,
    );

    assert_eq!(
        pointer_to_pad_xy(Vec2::new(pad.origin.x - 1.0, pad.origin.y), pad),
        None
    );
    assert_eq!(
        pointer_to_pad_xy(
            Vec2::new(pad.origin.x + pad.size.x + 1.0, pad.origin.y),
            pad
        ),
        None
    );
    assert_eq!(
        pointer_to_pad_xy(Vec2::new(pad.origin.x, pad.origin.y - 1.0), pad),
        None
    );
    assert_eq!(
        pointer_to_pad_xy(
            Vec2::new(pad.origin.x, pad.origin.y + pad.size.y + 1.0),
            pad
        ),
        None
    );
    assert_eq!(pointer_to_pad_xy(Vec2::new(f32::NAN, 10.0), pad), None);
    assert_eq!(pointer_to_pad_xy(Vec2::new(10.0, f32::INFINITY), pad), None);
    assert_eq!(
        pointer_to_pad_xy(Vec2::new(5.0, 5.0), Rect::new(0.0, 0.0, 0.0, 100.0)),
        None
    );
    assert_eq!(
        pointer_to_pad_xy(Vec2::new(5.0, 5.0), Rect::new(0.0, 0.0, 100.0, -10.0)),
        None
    );

    let expected_buttons = [
        (GranularPadButton::Freeze, GranularPadAction::ToggleFreeze),
        (
            GranularPadButton::ToggleActive,
            GranularPadAction::ToggleActive,
        ),
        (GranularPadButton::Burst, GranularPadAction::TriggerBurst),
        (GranularPadButton::CycleMode, GranularPadAction::CycleMode),
        (GranularPadButton::Reset, GranularPadAction::ResetPad),
    ];

    for (idx, (button, action)) in expected_buttons.iter().enumerate() {
        let hit = hit_test_button(rect_center(layout.buttons[idx]), &layout);
        assert_eq!(hit, Some(*button));
        assert_eq!(button_to_action(*button), *action);
    }

    assert_eq!(hit_test_button(Vec2::new(-1.0, -1.0), &layout), None);
    assert_eq!(hit_test_button(Vec2::new(f32::NAN, 10.0), &layout), None);
    assert_eq!(hit_test_button(rect_center(pad), &layout), None);
}

#[test]
fn actions_mode_transitions_and_parameter_clamping() {
    let mut state = GranularPadHudState::default();

    state.apply_action(GranularPadAction::TriggerBurst);
    assert!(state.active);
    assert_eq!(state.burst_count, 1);
    assert!(state.last_burst_active);
    assert_eq!(state.mode, GranularPadMode::Burst);

    state.apply_action(GranularPadAction::MovePad { x: 1.8, y: -0.4 });
    assert_eq!(state.pad_x, 1.0);
    assert_eq!(state.pad_y, 0.0);
    assert!(!state.last_burst_active);

    state.apply_action(GranularPadAction::MovePad {
        x: f32::NAN,
        y: f32::NEG_INFINITY,
    });
    assert_eq!(state.pad_x, 1.0);
    assert_eq!(state.pad_y, 0.0);

    state.apply_action(GranularPadAction::ToggleFreeze);
    assert!(state.frozen);
    assert_eq!(state.mode, GranularPadMode::Freeze);

    state.apply_action(GranularPadAction::ToggleFreeze);
    assert!(!state.frozen);
    assert_eq!(state.mode, GranularPadMode::Cloud);

    state.apply_action(GranularPadAction::CycleMode);
    assert_eq!(state.mode, GranularPadMode::Freeze);
    assert!(state.frozen);
    state.apply_action(GranularPadAction::CycleMode);
    assert_eq!(state.mode, GranularPadMode::Burst);
    assert!(!state.frozen);
    state.apply_action(GranularPadAction::CycleMode);
    assert_eq!(state.mode, GranularPadMode::Shimmer);
    assert!(!state.frozen);
    state.apply_action(GranularPadAction::CycleMode);
    assert_eq!(state.mode, GranularPadMode::Cloud);
    assert!(!state.frozen);

    state.apply_action(GranularPadAction::ToggleActive);
    assert!(!state.active);
    state.apply_action(GranularPadAction::SetGrainSizeMs(2500.0));
    assert_eq!(state.grain_size_ms, 1000.0);
    state.apply_action(GranularPadAction::SetGrainSizeMs(1.0));
    assert_eq!(state.grain_size_ms, 5.0);
    state.apply_action(GranularPadAction::SetPitchSemitones(36.0));
    assert_eq!(state.pitch_semitones, 24.0);
    state.apply_action(GranularPadAction::SetPitchSemitones(-36.0));
    assert_eq!(state.pitch_semitones, -24.0);
    state.apply_action(GranularPadAction::SetSpread(5.0));
    assert_eq!(state.spread, 1.0);
    state.apply_action(GranularPadAction::SetStereoWidth(-2.0));
    assert_eq!(state.stereo_width, 0.0);
    state.apply_action(GranularPadAction::SetMix(f32::INFINITY));
    assert_eq!(state.mix, 0.65);

    state.apply_action(GranularPadAction::ResetPad);
    assert_eq!(state.pad_x, 0.5);
    assert_eq!(state.pad_y, 0.5);
    assert_eq!(state.spread, 0.2);
    assert_eq!(state.pitch_semitones, 0.0);
    assert!(!state.frozen);
    assert!(!state.last_burst_active);
    assert_eq!(state.mode, GranularPadMode::Cloud);
}

#[test]
fn particle_cap_enforced_at_48_in_state_and_render() {
    let mut empty_state = GranularPadHudState::default();
    empty_state.pad_y = 0.0;
    assert_eq!(empty_state.active_grain_count(), 0);
    empty_state.pad_y = 0.5;
    assert_eq!(empty_state.active_grain_count(), 24);
    empty_state.pad_y = 1.0;
    assert_eq!(empty_state.active_grain_count(), MAX_GRAIN_PARTICLES);

    let mut capped_state = GranularPadHudState::default();
    capped_state.particles = sample_particles(MAX_GRAIN_PARTICLES);

    let mut overflow_state = GranularPadHudState::default();
    overflow_state.particles = sample_particles(MAX_GRAIN_PARTICLES + 42);

    assert_eq!(overflow_state.active_grain_count(), MAX_GRAIN_PARTICLES);
    assert_eq!(
        overflow_state.sanitized().particles.len(),
        MAX_GRAIN_PARTICLES
    );

    let viewport = Vec2::new(720.0, 460.0);
    let empty_cmds = build_granular_pad_hud_commands(&empty_state, viewport, DawThemeId::Dark);
    let capped_cmds = build_granular_pad_hud_commands(&capped_state, viewport, DawThemeId::Dark);
    let overflow_cmds =
        build_granular_pad_hud_commands(&overflow_state, viewport, DawThemeId::Dark);

    let empty_circles = count_circle_primitives(&empty_cmds);
    let capped_circles = count_circle_primitives(&capped_cmds);
    let overflow_circles = count_circle_primitives(&overflow_cmds);

    assert_eq!(empty_circles, 2);
    assert_eq!(capped_circles, empty_circles + MAX_GRAIN_PARTICLES);
    assert_eq!(overflow_circles, capped_circles);
    assert!(overflow_cmds.len() <= GRANULAR_PAD_HUD_MAX_PRIMITIVES);

    let bad_particle = GrainParticle {
        x: f32::NAN,
        y: 2.0,
        size: -1.0,
        energy: f32::INFINITY,
        pan: -5.0,
    }
    .sanitized();
    assert_eq!(bad_particle.x, 0.5);
    assert_eq!(bad_particle.y, 1.0);
    assert_eq!(bad_particle.size, 0.1);
    assert_eq!(bad_particle.energy, 0.5);
    assert_eq!(bad_particle.pan, -1.0);
}

#[test]
fn four_themes_render_distinctly_within_primitive_budget() {
    let mut state = GranularPadHudState::default();
    state.particles = sample_particles(MAX_GRAIN_PARTICLES);
    let viewport = normalize_viewport(Vec2::new(720.0, 460.0));

    let mut distinct_bgs = BTreeSet::new();
    for theme_id in all_themes() {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let colors = GranularPadHudColors::from_tokens(tokens);
        assert_eq!(colors.theme_id, theme_id);
        assert_eq!(colors.canvas_bg, tokens.surface.canvas);
        assert_eq!(colors.text_primary, tokens.text.primary);
        assert_eq!(colors.accent_primary, tokens.accent.primary);
        distinct_bgs.insert(colors.canvas_bg.to_rgba_array());

        let mut cmds = Vec::new();
        let stats = GranularPadHudView::render_with_stats(&mut cmds, viewport, tokens, &state);
        assert!(!cmds.is_empty());
        assert_eq!(stats.total_primitives, cmds.len());
        assert_eq!(
            1 + stats.header_primitives
                + stats.pad_primitives
                + stats.metrics_primitives
                + stats.controls_primitives,
            stats.total_primitives
        );
        assert!(stats.total_primitives <= GRANULAR_PAD_HUD_MAX_PRIMITIVES);
    }

    assert!(distinct_bgs.len() >= 2);
    let dark = GranularPadHudColors::from_tokens(StudioThemeTokens::for_theme(DawThemeId::Dark));
    let light = GranularPadHudColors::from_tokens(StudioThemeTokens::for_theme(DawThemeId::Light));
    assert_ne!(dark.canvas_bg, light.canvas_bg);
    assert_ne!(dark.text_primary, light.text_primary);
}

#[test]
fn responsive_viewports_and_layout_invariants() {
    let mut state = GranularPadHudState::default();
    state.particles = sample_particles(MAX_GRAIN_PARTICLES + 16);

    let clamped = normalize_viewport(Vec2::new(120.0, 80.0));
    assert_eq!(clamped.size.x, MIN_VIEWPORT_W);
    assert_eq!(clamped.size.y, MIN_VIEWPORT_H);

    let fallback = normalize_viewport(Vec2::new(0.0, f32::NAN));
    assert_eq!(fallback.size.x, DEFAULT_VIEWPORT_W);
    assert_eq!(fallback.size.y, DEFAULT_VIEWPORT_H);

    let compact = GranularPadHudLayout::compute(Rect::new(0.0, 0.0, 360.0, 280.0));
    assert!(compact.metrics_rect.origin.y >= compact.pad_panel_rect.origin.y + compact.pad_panel_rect.size.y);

    let wide = GranularPadHudLayout::compute(Rect::new(0.0, 0.0, 1280.0, 720.0));
    assert!(wide.metrics_rect.origin.x >= wide.pad_panel_rect.origin.x + wide.pad_panel_rect.size.x);

    for idx in 0..CONTROL_BUTTON_COUNT {
        let btn = wide.buttons[idx];
        assert!(btn.origin.x >= wide.controls_rect.origin.x);
        assert!(btn.origin.x + btn.size.x <= wide.controls_rect.origin.x + wide.controls_rect.size.x);
        if idx + 1 < CONTROL_BUTTON_COUNT {
            assert!(btn.origin.x + btn.size.x <= wide.buttons[idx + 1].origin.x);
        }
    }

    let viewports = [
        Vec2::new(360.0, 280.0),
        Vec2::new(520.0, 380.0),
        Vec2::new(720.0, 460.0),
        Vec2::new(1280.0, 720.0),
    ];

    for vp in viewports {
        for theme_id in all_themes() {
            let cmds = build_granular_pad_hud_commands(&state, vp, theme_id);
            assert!(!cmds.is_empty());
            assert!(cmds.len() <= GRANULAR_PAD_HUD_MAX_PRIMITIVES);
        }
    }
}

#[test]
fn non_finite_inputs_emit_only_finite_primitives() {
    assert_eq!(sanitize_unit(f32::NAN, 0.3), 0.3);
    assert_eq!(sanitize_unit(f32::NAN, f32::INFINITY), 0.5);
    assert_eq!(sanitize_range(f32::INFINITY, 5.0, 100.0, f32::NAN), 5.0);

    let state = GranularPadHudState {
        pad_x: f32::NAN,
        pad_y: f32::INFINITY,
        spread: f32::NEG_INFINITY,
        grain_size_ms: f32::NAN,
        pitch_semitones: f32::INFINITY,
        stereo_width: f32::NAN,
        mix: -3.0,
        particles: vec![GrainParticle {
            x: f32::NAN,
            y: f32::INFINITY,
            size: f32::NEG_INFINITY,
            energy: f32::NAN,
            pan: 5.0,
        }],
        ..GranularPadHudState::default()
    };

    let cmds = build_granular_pad_hud_commands(
        &state,
        Vec2::new(f32::NAN, -20.0),
        DawThemeId::HighContrast,
    );
    assert!(!cmds.is_empty());

    for cmd in &cmds {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect.origin.x.is_finite());
                assert!(rect.origin.y.is_finite());
                assert!(rect.size.x.is_finite());
                assert!(rect.size.y.is_finite());
            }
            Draw2dCommand::Circle { center, radius, .. } => {
                assert!(center.x.is_finite());
                assert!(center.y.is_finite());
                assert!(radius.is_finite());
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite());
                assert!(start.y.is_finite());
                assert!(end.x.is_finite());
                assert!(end.y.is_finite());
            }
            _ => {}
        }
    }
}

#[test]
fn copy_catalog_has_unique_simplified_chinese_entries_and_formatters() {
    assert_eq!(UI_COPY_CATALOG.len(), 40);

    let mut seen = BTreeSet::new();
    let mut cjk_count = 0usize;
    for item in UI_COPY_CATALOG {
        assert!(!item.trim().is_empty());
        assert!(!item.chars().any(|ch| ch.is_ascii_alphabetic()));
        let has_cjk = item.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch));
        assert!(has_cjk || *item == "％");
        if has_cjk {
            cjk_count += 1;
        }
        assert!(seen.insert(*item));
    }
    assert_eq!(cjk_count, 39);

    assert_eq!(mode_label(GranularPadMode::Cloud), COPY_MODE_CLOUD);
    assert_eq!(mode_label(GranularPadMode::Freeze), COPY_MODE_FREEZE);
    assert_eq!(mode_label(GranularPadMode::Burst), COPY_MODE_BURST);
    assert_eq!(mode_label(GranularPadMode::Shimmer), COPY_MODE_SHIMMER);

    assert_eq!(engine_state_label(false, false), COPY_STATE_IDLE);
    assert_eq!(engine_state_label(true, true), COPY_STATE_FROZEN);
    assert_eq!(engine_state_label(true, false), COPY_STATE_ACTIVE);

    assert_eq!(freeze_button_label(false), COPY_BTN_FREEZE);
    assert_eq!(freeze_button_label(true), COPY_BTN_UNFREEZE);
    assert_eq!(active_button_label(true), COPY_BTN_ACTIVE_ON);
    assert_eq!(active_button_label(false), COPY_BTN_ACTIVE_OFF);

    assert_eq!(format_percent(0.42), "42％");
    assert_eq!(format_percent(1.5), "100％");
    assert_eq!(format_percent(-0.2), "0％");
    assert_eq!(format_ms(85.4), "85毫秒");
    assert_eq!(format_ms(f32::NAN), "1毫秒");
    assert_eq!(format_semitones(0.0), "0.0半音");
    assert_eq!(format_semitones(3.5), "+3.5半音");
    assert_eq!(format_semitones(-7.2), "-7.2半音");
    assert_eq!(format_semitones(f32::INFINITY), "0.0半音");
    assert_eq!(format_grain_count(48), "48颗");

    let mut state = GranularPadHudState::default();
    let default_blob = rendered_debug_blob(&build_granular_pad_hud_commands(
        &state,
        Vec2::new(720.0, 460.0),
        DawThemeId::Dark,
    ));
    assert!(default_blob.contains(COPY_PANEL_TITLE));
    assert!(default_blob.contains(COPY_PANEL_SUBTITLE));
    assert!(default_blob.contains(COPY_BTN_BURST));
    assert!(default_blob.contains(COPY_BTN_MODE));
    assert!(default_blob.contains(COPY_BTN_RESET));

    state.apply_action(GranularPadAction::ToggleFreeze);
    let frozen_blob = rendered_debug_blob(&build_granular_pad_hud_commands(
        &state,
        Vec2::new(720.0, 460.0),
        DawThemeId::Dark,
    ));
    assert!(frozen_blob.contains(COPY_STATUS_FROZEN));
    assert!(frozen_blob.contains(COPY_STATE_FROZEN));

    state.apply_action(GranularPadAction::TriggerBurst);
    state.frozen = false;
    let burst_blob = rendered_debug_blob(&build_granular_pad_hud_commands(
        &state,
        Vec2::new(720.0, 460.0),
        DawThemeId::Dark,
    ));
    assert!(burst_blob.contains(COPY_STATUS_BURST));
    assert!(burst_blob.contains(COPY_PREFIX_TRIGGER));

    state.last_burst_active = false;
    let ready_blob = rendered_debug_blob(&build_granular_pad_hud_commands(
        &state,
        Vec2::new(720.0, 460.0),
        DawThemeId::Dark,
    ));
    assert!(ready_blob.contains(COPY_STATUS_READY));
}
