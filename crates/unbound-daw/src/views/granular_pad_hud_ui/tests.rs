use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use super::{
    GRANULAR_PAD_HUD_MAX_PRIMITIVES, GrainParticle, GranularPadAction, GranularPadButton,
    GranularPadHudColors, GranularPadHudLayout, GranularPadHudState, GranularPadHudView,
    GranularPadMode, MAX_GRAIN_PARTICLES, UI_COPY_CATALOG, build_granular_pad_hud_commands,
    button_to_action, hit_test_button, normalize_viewport, pointer_to_pad_xy,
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
            x: (0.2 + t * 0.6).clamp(0.0, 1.0),
            y: (0.3 + (t * 0.5).sin().abs() * 0.5).clamp(0.0, 1.0),
            size: 0.25 + (idx % 5) as f32 * 0.15,
            energy: 0.4 + (idx % 4) as f32 * 0.18,
            pan: -0.8 + t * 1.6,
        });
    }
    out
}

#[test]
fn copy_catalog_is_non_empty_unique_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for (idx, item) in UI_COPY_CATALOG.iter().enumerate() {
        assert!(!item.trim().is_empty());
        assert!(!item.chars().any(|ch| ch.is_ascii_alphabetic()));
        for prev in UI_COPY_CATALOG.iter().take(idx) {
            assert_ne!(item, prev);
        }
    }
}

#[test]
fn renders_all_four_themes_within_primitive_budget() {
    let mut state = GranularPadHudState::default();
    state.particles = sample_particles(16);
    let viewport = Vec2::new(720.0, 460.0);

    for theme_id in all_themes() {
        let cmds = build_granular_pad_hud_commands(&state, viewport, theme_id);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= GRANULAR_PAD_HUD_MAX_PRIMITIVES);
    }

    let dark = GranularPadHudColors::from_tokens(StudioThemeTokens::for_theme(DawThemeId::Dark));
    let light = GranularPadHudColors::from_tokens(StudioThemeTokens::for_theme(DawThemeId::Light));
    assert_ne!(dark.canvas_bg, light.canvas_bg);
    assert_ne!(dark.text_primary, light.text_primary);
}

#[test]
fn responsive_viewports_and_particle_cap_stay_within_budget() {
    let mut state = GranularPadHudState::default();
    state.particles = sample_particles(MAX_GRAIN_PARTICLES + 24);
    let viewports = [
        Vec2::new(360.0, 280.0),
        Vec2::new(520.0, 380.0),
        Vec2::new(720.0, 460.0),
        Vec2::new(1280.0, 720.0),
    ];

    for vp in viewports {
        let mut cmds = Vec::new();
        let theme = StudioThemeTokens::for_theme(DawThemeId::WarmAnalog);
        let stats =
            GranularPadHudView::render_with_stats(&mut cmds, normalize_viewport(vp), theme, &state);
        assert_eq!(stats.total_primitives, cmds.len());
        assert!(stats.total_primitives <= GRANULAR_PAD_HUD_MAX_PRIMITIVES);
    }
}

#[test]
fn non_finite_inputs_and_zero_viewport_are_sanitized() {
    let state = GranularPadHudState {
        pad_x: f32::NAN,
        pad_y: f32::INFINITY,
        spread: f32::NEG_INFINITY,
        grain_size_ms: f32::NAN,
        pitch_semitones: f32::INFINITY,
        stereo_width: f32::NAN,
        mix: -5.0,
        particles: vec![GrainParticle {
            x: f32::NAN,
            y: f32::INFINITY,
            size: f32::NEG_INFINITY,
            energy: f32::NAN,
            pan: 9.0,
        }],
        ..GranularPadHudState::default()
    };

    let cmds =
        build_granular_pad_hud_commands(&state, Vec2::new(f32::NAN, 0.0), DawThemeId::HighContrast);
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
fn pointer_mapping_hit_testing_and_actions_behave_consistently() {
    let layout = GranularPadHudLayout::compute(Rect::new(0.0, 0.0, 720.0, 460.0));
    let pad = layout.pad_area_rect;
    let center = Vec2::new(
        pad.origin.x + pad.size.x * 0.25,
        pad.origin.y + pad.size.y * 0.25,
    );
    let mapped = pointer_to_pad_xy(center, pad);
    assert_eq!(mapped, Some((0.25, 0.75)));
    assert_eq!(pointer_to_pad_xy(Vec2::new(-5.0, -5.0), pad), None);
    assert_eq!(pointer_to_pad_xy(Vec2::new(f32::NAN, 10.0), pad), None);

    let freeze_btn = layout.buttons[0];
    let hit = hit_test_button(
        Vec2::new(
            freeze_btn.origin.x + freeze_btn.size.x * 0.5,
            freeze_btn.origin.y + freeze_btn.size.y * 0.5,
        ),
        &layout,
    );
    assert_eq!(hit, Some(GranularPadButton::Freeze));

    let mut state = GranularPadHudState::default();
    if let Some(btn) = hit {
        state.apply_action(button_to_action(btn));
    }
    assert!(state.frozen);
    assert_eq!(state.mode, GranularPadMode::Freeze);

    state.apply_action(GranularPadAction::TriggerBurst);
    assert_eq!(state.burst_count, 1);
    assert!(state.last_burst_active);
    assert_eq!(state.mode, GranularPadMode::Burst);

    state.apply_action(GranularPadAction::CycleMode);
    assert_eq!(state.mode, GranularPadMode::Shimmer);

    state.apply_action(GranularPadAction::ResetPad);
    assert!(!state.frozen);
    assert!(!state.last_burst_active);
    assert_eq!(state.mode, GranularPadMode::Cloud);
    assert_eq!(state.pad_x, 0.5);
    assert_eq!(state.pad_y, 0.5);
}
