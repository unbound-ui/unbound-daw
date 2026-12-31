use std::collections::BTreeSet;

use unbound_ui::math::{Rect, Vec2};

use super::{
    AdsrEnvelopeParams, AdsrStage, HudViewMode, LFO_CURVE_HUD_MAX_PRIMITIVES,
    LFO_WAVE_SAMPLE_COUNT, LfoCurveHudColors, LfoCurveHudHitTarget, LfoCurveHudLayout,
    LfoCurveHudState, LfoCurveHudView, LfoPolarity, LfoSyncMode, LfoWaveform, UI_COPY_CATALOG,
    apply_lfo_curve_hud_pointer, build_lfo_curve_hud_commands, hit_test_lfo_curve_hud,
    normalize_viewport, sample_envelope_curve_points, sample_lfo_curve_points,
    sample_lfo_normalized,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn rect_center(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn primitive_budget_holds_for_all_themes_and_modes() {
    let state_base = LfoCurveHudState::default();
    let viewports = [
        Vec2::new(320.0, 260.0),
        Vec2::new(640.0, 480.0),
        Vec2::new(1280.0, 720.0),
    ];

    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        for mode in HudViewMode::ALL {
            for wf in LfoWaveform::ALL {
                for vp in viewports {
                    let mut state = state_base;
                    state.theme_id = theme_id;
                    state.view_mode = mode;
                    state.waveform = wf;
                    let rect = normalize_viewport(vp);
                    let mut cmds = Vec::new();
                    let stats = LfoCurveHudView::render_with_stats(&mut cmds, rect, theme, &state);
                    assert_eq!(stats.total_primitives, cmds.len());
                    assert!(stats.total_primitives <= LFO_CURVE_HUD_MAX_PRIMITIVES);
                    assert!(stats.total_primitives > 0);
                }
            }
        }
    }
}

#[test]
fn all_four_themes_produce_distinct_color_palettes() {
    let palettes: Vec<LfoCurveHudColors> = DawThemeId::ALL
        .into_iter()
        .map(LfoCurveHudColors::for_theme)
        .collect();
    for i in 0..palettes.len() {
        for j in (i + 1)..palettes.len() {
            assert_ne!(
                (
                    palettes[i].canvas_bg,
                    palettes[i].panel_bg,
                    palettes[i].accent_primary
                ),
                (
                    palettes[j].canvas_bg,
                    palettes[j].panel_bg,
                    palettes[j].accent_primary
                )
            );
        }
    }

    let state = LfoCurveHudState::default();
    let vp = Vec2::new(720.0, 520.0);
    let dark_cmds = build_lfo_curve_hud_commands(&state, vp, DawThemeId::Dark);
    let light_cmds = build_lfo_curve_hud_commands(&state, vp, DawThemeId::Light);
    assert_eq!(dark_cmds.len(), light_cmds.len());
    assert_ne!(dark_cmds[0], light_cmds[0]);
}

#[test]
fn lfo_sampling_respects_polarity_bounds_and_sanitizes_invalid_values() {
    for wf in LfoWaveform::ALL {
        for step in 0..32 {
            let phase = step as f32 / 32.0;
            let bipolar = sample_lfo_normalized(wf, phase, LfoPolarity::Bipolar, 1.0);
            assert!(bipolar >= -1.0 && bipolar <= 1.0);
            let unipolar = sample_lfo_normalized(wf, phase, LfoPolarity::Unipolar, 1.0);
            assert!(unipolar >= 0.0 && unipolar <= 1.0);
        }
    }

    let nan_val = sample_lfo_normalized(
        LfoWaveform::Sine,
        f32::NAN,
        LfoPolarity::Bipolar,
        f32::INFINITY,
    );
    assert!(nan_val.is_finite());

    let state = LfoCurveHudState {
        phase_offset: f32::NAN,
        depth: f32::NEG_INFINITY,
        rate_hz: f32::NAN,
        playhead_phase: f32::INFINITY,
        ..LfoCurveHudState::default()
    };
    let pts = sample_lfo_curve_points(
        &state,
        Rect::new(0.0, 0.0, 300.0, 120.0),
        LFO_WAVE_SAMPLE_COUNT,
    );
    assert_eq!(pts.len(), LFO_WAVE_SAMPLE_COUNT);
    for p in pts {
        assert!(p.x.is_finite() && p.y.is_finite());
    }
}

#[test]
fn envelope_curve_clamps_and_orders_anchor_points() {
    let params = AdsrEnvelopeParams {
        attack_ms: f32::NAN,
        decay_ms: -20.0,
        sustain_level: 1.8,
        release_ms: 999_999.0,
        curvature: f32::INFINITY,
        active_stage: AdsrStage::Decay,
    };
    let plot = Rect::new(10.0, 20.0, 400.0, 140.0);
    let (pts, anchors) = sample_envelope_curve_points(params, plot);
    assert!(pts.len() >= 10);
    for idx in 0..4 {
        assert!(anchors[idx].x <= anchors[idx + 1].x);
    }
    for p in pts {
        assert!(p.x.is_finite() && p.y.is_finite());
    }
}

#[test]
fn pointer_hit_test_and_state_transitions_cover_all_controls() {
    let mut state = LfoCurveHudState::default();
    let vp = Vec2::new(800.0, 560.0);
    let layout = LfoCurveHudLayout::compute(normalize_viewport(vp), state.view_mode);

    assert_eq!(
        hit_test_lfo_curve_hud(&state, vp, Vec2::new(f32::NAN, 10.0)),
        None
    );

    let wf_target = apply_lfo_curve_hud_pointer(
        &mut state,
        vp,
        rect_center(layout.waveform_btn_rects[LfoWaveform::Square.index()]),
    );
    assert_eq!(
        wf_target,
        Some(LfoCurveHudHitTarget::Waveform(LfoWaveform::Square))
    );
    assert_eq!(state.waveform, LfoWaveform::Square);

    assert_eq!(
        apply_lfo_curve_hud_pointer(&mut state, vp, rect_center(layout.polarity_btn_rect)),
        Some(LfoCurveHudHitTarget::PolarityToggle)
    );
    assert_eq!(state.polarity, LfoPolarity::Unipolar);

    assert_eq!(
        apply_lfo_curve_hud_pointer(&mut state, vp, rect_center(layout.sync_btn_rect)),
        Some(LfoCurveHudHitTarget::SyncToggle)
    );
    assert_eq!(state.sync_mode, LfoSyncMode::TempoSync);

    let prev_stage = state.envelope.active_stage;
    assert_eq!(
        apply_lfo_curve_hud_pointer(&mut state, vp, rect_center(layout.stage_btn_rect)),
        Some(LfoCurveHudHitTarget::StageCycle)
    );
    assert_eq!(state.envelope.active_stage, prev_stage.next());

    let prev_depth = state.depth;
    assert_eq!(
        apply_lfo_curve_hud_pointer(&mut state, vp, rect_center(layout.depth_up_btn_rect)),
        Some(LfoCurveHudHitTarget::DepthUp)
    );
    assert!(state.depth >= prev_depth);

    assert_eq!(
        apply_lfo_curve_hud_pointer(&mut state, vp, rect_center(layout.depth_down_btn_rect)),
        Some(LfoCurveHudHitTarget::DepthDown)
    );

    assert_eq!(
        apply_lfo_curve_hud_pointer(&mut state, vp, rect_center(layout.theme_btn_rect)),
        Some(LfoCurveHudHitTarget::ThemeNext)
    );
    assert_eq!(state.theme_id, DawThemeId::Light);

    assert_eq!(
        apply_lfo_curve_hud_pointer(&mut state, vp, rect_center(layout.mode_btn_rects[2])),
        Some(LfoCurveHudHitTarget::ViewMode(HudViewMode::EnvelopeOnly))
    );
    assert_eq!(state.view_mode, HudViewMode::EnvelopeOnly);

    assert_eq!(
        apply_lfo_curve_hud_pointer(&mut state, vp, rect_center(layout.reset_btn_rect)),
        Some(LfoCurveHudHitTarget::Reset)
    );
    assert_eq!(state.waveform, LfoWaveform::Sine);
    assert_eq!(state.theme_id, DawThemeId::Light);
}

#[test]
fn copy_catalog_is_pure_simplified_chinese_and_unique() {
    let mut seen = BTreeSet::new();
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(seen.insert(*entry));
        assert!(entry.chars().all(|ch| !ch.is_ascii_alphabetic()));
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn module_sources_respect_engineering_redlines() {
    let files = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("tests.rs"),
    ];
    let forbidden_unsafe = ["un", "safe"].concat();
    let forbidden_extern = ["ex", "tern"].concat();
    let forbidden_hashmap = ["Hash", "Map"].concat();
    let forbidden_hashset = ["Hash", "Set"].concat();
    let forbidden_rgba = ["Draw2dColor", "::Rgba"].concat();
    let forbidden_line_comment = ["/", "/"].concat();
    let forbidden_block_comment = ["/", "*"].concat();
    let forbidden_unwrap = ["un", "wrap("].concat();
    let forbidden_expect = ["ex", "pect("].concat();
    let forbidden_panic = ["pan", "ic!"].concat();

    for source in files {
        assert!(!source.contains(&forbidden_unsafe));
        assert!(!source.contains(&forbidden_extern));
        assert!(!source.contains(&forbidden_hashmap));
        assert!(!source.contains(&forbidden_hashset));
        assert!(!source.contains(&forbidden_rgba));
        assert!(!source.contains(&forbidden_line_comment));
        assert!(!source.contains(&forbidden_block_comment));
        assert!(!source.contains(&forbidden_unwrap));
        assert!(!source.contains(&forbidden_expect));
        assert!(!source.contains(&forbidden_panic));
    }
}
