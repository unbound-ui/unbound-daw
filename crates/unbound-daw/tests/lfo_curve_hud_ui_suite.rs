#[path = "../src/views/lfo_curve_hud_ui/mod.rs"]
pub mod lfo_curve_hud_ui_root;

mod views {
    pub mod studio_theme {
        pub use unbound_daw::views::studio_theme::palette;
        pub use unbound_daw::views::studio_theme::ssot;
    }

    pub use crate::lfo_curve_hud_ui_root as lfo_curve_hud_ui;
}

use std::collections::BTreeSet;

use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::lfo_curve_hud_ui::copy::{
    COPY_BTN_DEPTH_DOWN, COPY_BTN_DEPTH_UP, COPY_BTN_POLARITY_TOGGLE, COPY_BTN_RESET,
    COPY_BTN_STAGE_CYCLE, COPY_BTN_SYNC_TOGGLE, COPY_BTN_THEME_NEXT, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_SECTION_CONTROLS, COPY_SECTION_ENV, COPY_SECTION_LFO,
    COPY_STATUS_FREE, COPY_STATUS_READY, COPY_STATUS_SYNCED, UI_COPY_CATALOG, adsr_stage_label,
    format_curvature, format_depth_percent, format_duration_ms, format_phase_deg, format_rate_hz,
    format_sustain_percent, polarity_label, sync_mode_label, view_mode_label, waveform_label,
};
use crate::views::lfo_curve_hud_ui::{
    AdsrEnvelopeParams, AdsrStage, DEFAULT_LFO_RATE_HZ, DEPTH_STEP, ENV_SEGMENT_SAMPLE_COUNT,
    HudViewMode, KEY_LFO_CURVE_HUD_CANVAS, KEY_LFO_CURVE_HUD_ROOT, LFO_CURVE_HUD_MAX_PRIMITIVES,
    LFO_WAVE_SAMPLE_COUNT, LfoCurveHudAction, LfoCurveHudColors, LfoCurveHudHitTarget,
    LfoCurveHudLayout, LfoCurveHudState, LfoCurveHudView, LfoPolarity, LfoSyncMode, LfoWaveform,
    MIN_VIEWPORT_HEIGHT, MIN_VIEWPORT_WIDTH, apply_lfo_curve_hud_pointer,
    build_lfo_curve_hud_commands, hit_test_lfo_curve_hud, normalize_viewport, rect_contains,
    sample_envelope_curve_points, sample_lfo_curve_points, sample_lfo_normalized,
};

const EXPECTED_COPY_COUNT: usize = 52;

const TRADITIONAL_ONLY_CHARS: [char; 20] = [
    '網', '塊', '異', '數', '獨', '項', '體', '點', '換', '設', '預', '對', '調', '軌', '聲', '響',
    '線', '頻', '盪', '電',
];

fn rect_center(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn assert_approx(actual: f32, target: f32, tol: f32) {
    assert!(
        (actual - target).abs() <= tol,
        "target {target}, got {actual} (tol {tol})"
    );
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    if a.size.x <= 0.0 || a.size.y <= 0.0 || b.size.x <= 0.0 || b.size.y <= 0.0 {
        return false;
    }
    let eps = 0.05_f32;
    a.origin.x + eps < b.origin.x + b.size.x
        && a.origin.x + a.size.x - eps > b.origin.x
        && a.origin.y + eps < b.origin.y + b.size.y
        && a.origin.y + a.size.y - eps > b.origin.y
}

fn count_polylines(cmds: &[Draw2dCommand]) -> Vec<usize> {
    let mut lengths = Vec::new();
    for cmd in cmds {
        if let Draw2dCommand::Polyline { points, .. } = cmd {
            lengths.push(points.len());
        }
    }
    lengths
}

fn count_circles(cmds: &[Draw2dCommand]) -> usize {
    let mut count = 0usize;
    for cmd in cmds {
        if matches!(cmd, Draw2dCommand::Circle { .. }) {
            count += 1;
        }
    }
    count
}

fn collect_texts(cmds: &[Draw2dCommand]) -> Vec<&str> {
    let mut out = Vec::new();
    for cmd in cmds {
        if let Draw2dCommand::Text { text, .. } = cmd {
            out.push(text.as_str());
        }
    }
    out
}

#[test]
fn four_themes_match_studio_tokens_and_render_distinctly() {
    assert_eq!(DawThemeId::ALL.len(), 4);
    let mut palettes = Vec::with_capacity(DawThemeId::ALL.len());
    let mut rendered_by_theme = Vec::with_capacity(DawThemeId::ALL.len());
    let state = LfoCurveHudState::default();
    let viewport = Vec2::new(800.0, 560.0);

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let colors = LfoCurveHudColors::for_theme(theme_id);
        let from_tokens = LfoCurveHudColors::from_tokens(tokens);
        assert_eq!(colors, from_tokens);
        assert_eq!(colors.theme_id, theme_id);
        assert_eq!(colors.canvas_bg, tokens.surface.canvas);
        assert_eq!(colors.panel_bg, tokens.surface.panel);
        assert_eq!(colors.card_bg, tokens.surface.card);
        assert_eq!(colors.border_subtle, tokens.border.subtle);
        assert_eq!(colors.border_strong, tokens.border.strong);
        assert_eq!(colors.divider, tokens.border.divider);
        assert_eq!(colors.text_primary, tokens.text.primary);
        assert_eq!(colors.text_secondary, tokens.text.secondary);
        assert_eq!(colors.text_on_accent, tokens.text.on_accent);
        assert_eq!(colors.accent_primary, tokens.accent.primary);
        assert_eq!(colors.accent_soft, tokens.accent.soft);
        assert_eq!(colors.wave_stroke, tokens.waveform.peak_stroke);
        assert_eq!(colors.env_stroke, tokens.waveform.envelope_line);
        assert_eq!(colors.env_node, tokens.waveform.envelope_node);
        assert_eq!(colors.lcd_bg, tokens.lcd.background);
        assert_eq!(colors.lcd_digits, tokens.lcd.primary_digits);
        assert_eq!(colors.status_success, tokens.status.success);
        assert_eq!(colors.status_warning, tokens.status.warning);
        assert_eq!(colors.playhead, tokens.timeline.playhead);
        assert_eq!(
            LfoCurveHudColors::draw2d(colors.canvas_bg),
            colors.canvas_bg.to_draw2d()
        );

        palettes.push(colors);
        rendered_by_theme.push(build_lfo_curve_hud_commands(&state, viewport, theme_id));
    }

    for i in 0..palettes.len() {
        for j in (i + 1)..palettes.len() {
            assert_ne!(
                (
                    palettes[i].canvas_bg,
                    palettes[i].panel_bg,
                    palettes[i].accent_primary,
                    palettes[i].text_primary,
                ),
                (
                    palettes[j].canvas_bg,
                    palettes[j].panel_bg,
                    palettes[j].accent_primary,
                    palettes[j].text_primary,
                )
            );
            assert_eq!(rendered_by_theme[i].len(), rendered_by_theme[j].len());
            assert_ne!(rendered_by_theme[i], rendered_by_theme[j]);
        }
    }
}

#[test]
fn primitive_budget_and_curve_counts_hold_across_full_matrix() {
    let viewports = [
        Vec2::new(MIN_VIEWPORT_WIDTH, MIN_VIEWPORT_HEIGHT),
        Vec2::new(640.0, 480.0),
        Vec2::new(1280.0, 720.0),
        Vec2::new(2560.0, 1440.0),
    ];
    let polarities = [LfoPolarity::Bipolar, LfoPolarity::Unipolar];
    let expected_env_points = ENV_SEGMENT_SAMPLE_COUNT * 3 + 2;

    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        for mode in HudViewMode::ALL {
            for wf in LfoWaveform::ALL {
                for polarity in polarities {
                    for vp in viewports {
                        let state = LfoCurveHudState {
                            theme_id,
                            view_mode: mode,
                            waveform: wf,
                            polarity,
                            ..LfoCurveHudState::default()
                        };
                        let rect = normalize_viewport(vp);
                        let mut cmds = Vec::new();
                        let stats =
                            LfoCurveHudView::render_with_stats(&mut cmds, rect, theme, &state);
                        assert_eq!(stats.total_primitives, cmds.len());
                        assert!(stats.total_primitives > 0);
                        assert!(stats.total_primitives <= LFO_CURVE_HUD_MAX_PRIMITIVES);
                        assert_eq!(
                            1 + stats.header_primitives
                                + stats.lfo_primitives
                                + stats.envelope_primitives
                                + stats.controls_primitives,
                            stats.total_primitives
                        );

                        let polylines = count_polylines(&cmds);
                        let circles = count_circles(&cmds);
                        match mode {
                            HudViewMode::Split => {
                                assert!(stats.lfo_primitives > 0);
                                assert!(stats.envelope_primitives > 0);
                                assert_eq!(
                                    polylines,
                                    vec![LFO_WAVE_SAMPLE_COUNT, expected_env_points]
                                );
                                assert_eq!(circles, 6);
                            }
                            HudViewMode::LfoOnly => {
                                assert!(stats.lfo_primitives > 0);
                                assert_eq!(stats.envelope_primitives, 0);
                                assert_eq!(polylines, vec![LFO_WAVE_SAMPLE_COUNT]);
                                assert_eq!(circles, 1);
                            }
                            HudViewMode::EnvelopeOnly => {
                                assert_eq!(stats.lfo_primitives, 0);
                                assert!(stats.envelope_primitives > 0);
                                assert_eq!(polylines, vec![expected_env_points]);
                                assert_eq!(circles, 5);
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn viewport_normalization_and_keys_are_well_formed() {
    assert_ne!(KEY_LFO_CURVE_HUD_ROOT, 0);
    assert_ne!(KEY_LFO_CURVE_HUD_CANVAS, 0);
    assert_ne!(KEY_LFO_CURVE_HUD_ROOT, KEY_LFO_CURVE_HUD_CANVAS);

    let tiny = normalize_viewport(Vec2::new(10.0, -5.0));
    assert_eq!(tiny.origin.x, 0.0);
    assert_eq!(tiny.origin.y, 0.0);
    assert_eq!(tiny.size.x, MIN_VIEWPORT_WIDTH);
    assert_eq!(tiny.size.y, MIN_VIEWPORT_HEIGHT);

    let invalid = normalize_viewport(Vec2::new(f32::NAN, f32::INFINITY));
    assert!(invalid.size.x.is_finite() && invalid.size.x >= MIN_VIEWPORT_WIDTH);
    assert!(invalid.size.y.is_finite() && invalid.size.y >= MIN_VIEWPORT_HEIGHT);
}

#[test]
fn lfo_and_envelope_sampling_sanitize_inputs_and_preserve_bounds() {
    for wf in LfoWaveform::ALL {
        for step in 0..64 {
            let phase = step as f32 / 64.0;
            let bipolar = sample_lfo_normalized(wf, phase, LfoPolarity::Bipolar, 1.0);
            let unipolar = sample_lfo_normalized(wf, phase, LfoPolarity::Unipolar, 1.0);
            assert!((-1.0..=1.0).contains(&bipolar));
            assert!((0.0..=1.0).contains(&unipolar));
        }
    }

    assert_approx(
        sample_lfo_normalized(LfoWaveform::Sine, 0.0, LfoPolarity::Bipolar, 1.0),
        0.0,
        1e-5,
    );
    assert_approx(
        sample_lfo_normalized(LfoWaveform::Sine, 0.25, LfoPolarity::Bipolar, 1.0),
        1.0,
        1e-5,
    );
    assert_approx(
        sample_lfo_normalized(LfoWaveform::Sine, 0.75, LfoPolarity::Bipolar, 1.0),
        -1.0,
        1e-5,
    );
    assert_approx(
        sample_lfo_normalized(LfoWaveform::Square, 0.1, LfoPolarity::Bipolar, 1.0),
        1.0,
        1e-5,
    );
    assert_approx(
        sample_lfo_normalized(LfoWaveform::Square, 0.9, LfoPolarity::Bipolar, 1.0),
        -1.0,
        1e-5,
    );
    assert_approx(
        sample_lfo_normalized(LfoWaveform::SawUp, 0.0, LfoPolarity::Bipolar, 1.0),
        -1.0,
        1e-5,
    );
    assert_approx(
        sample_lfo_normalized(LfoWaveform::SawDown, 0.0, LfoPolarity::Bipolar, 1.0),
        1.0,
        1e-5,
    );
    assert_approx(
        sample_lfo_normalized(LfoWaveform::Triangle, 0.25, LfoPolarity::Bipolar, 1.0),
        1.0,
        1e-5,
    );
    assert_approx(
        sample_lfo_normalized(LfoWaveform::Triangle, 0.75, LfoPolarity::Bipolar, 1.0),
        -1.0,
        1e-5,
    );

    let invalid_state = LfoCurveHudState {
        rate_hz: f32::NAN,
        phase_offset: f32::INFINITY,
        depth: f32::NEG_INFINITY,
        playhead_phase: f32::NAN,
        ..LfoCurveHudState::default()
    };
    assert_approx(invalid_state.sanitized_rate_hz(), DEFAULT_LFO_RATE_HZ, 1e-5);
    assert_approx(invalid_state.sanitized_phase_offset(), 0.0, 1e-5);
    assert_approx(invalid_state.sanitized_depth(), 0.0, 1e-5);
    assert_approx(invalid_state.sanitized_playhead(), 0.0, 1e-5);

    let plot = Rect::new(24.0, 32.0, 360.0, 140.0);
    let min_pts = sample_lfo_curve_points(&invalid_state, plot, 0);
    assert_eq!(min_pts.len(), 2);
    for p in min_pts {
        assert!(p.x.is_finite() && p.y.is_finite());
    }

    let env = AdsrEnvelopeParams {
        attack_ms: f32::NAN,
        decay_ms: -10.0,
        sustain_level: 2.5,
        release_ms: 50_000.0,
        curvature: f32::INFINITY,
        active_stage: AdsrStage::Sustain,
    };
    let sanitized = env.sanitized();
    assert!(sanitized.attack_ms >= 1.0 && sanitized.attack_ms <= 5_000.0);
    assert!(sanitized.decay_ms >= 1.0 && sanitized.decay_ms <= 5_000.0);
    assert!((0.0..=1.0).contains(&sanitized.sustain_level));
    assert!(sanitized.release_ms >= 1.0 && sanitized.release_ms <= 8_000.0);
    assert!((-1.0..=1.0).contains(&sanitized.curvature));
    assert!(env.total_duration_ms().is_finite() && env.total_duration_ms() > 0.0);

    let (pts, anchors) = sample_envelope_curve_points(env, plot);
    assert_eq!(pts.len(), ENV_SEGMENT_SAMPLE_COUNT * 3 + 2);
    for idx in 0..4 {
        assert!(anchors[idx].x <= anchors[idx + 1].x);
    }
    for p in pts {
        assert!(p.x.is_finite() && p.y.is_finite());
    }
}

#[test]
fn layout_buttons_do_not_overlap_and_pointer_transitions_cover_all_controls() {
    let viewport = Vec2::new(800.0, 560.0);
    let rect = normalize_viewport(viewport);
    let split = LfoCurveHudLayout::compute(rect, HudViewMode::Split);

    let all_controls = [
        split.mode_btn_rects[0],
        split.mode_btn_rects[1],
        split.mode_btn_rects[2],
        split.waveform_btn_rects[0],
        split.waveform_btn_rects[1],
        split.waveform_btn_rects[2],
        split.waveform_btn_rects[3],
        split.waveform_btn_rects[4],
        split.waveform_btn_rects[5],
        split.polarity_btn_rect,
        split.sync_btn_rect,
        split.stage_btn_rect,
        split.depth_down_btn_rect,
        split.depth_up_btn_rect,
        split.theme_btn_rect,
        split.reset_btn_rect,
    ];
    for btn in all_controls {
        assert!(rect_contains(rect, rect_center(btn)));
    }
    for i in 0..all_controls.len() {
        for j in (i + 1)..all_controls.len() {
            assert!(!rects_overlap(all_controls[i], all_controls[j]));
        }
    }

    let mut state = LfoCurveHudState::default();
    assert_eq!(
        hit_test_lfo_curve_hud(&state, viewport, Vec2::new(-10.0, -10.0)),
        None
    );
    assert_eq!(
        hit_test_lfo_curve_hud(&state, viewport, Vec2::new(f32::NAN, 20.0)),
        None
    );
    assert_eq!(state.last_action_count, 0);

    for wf in LfoWaveform::ALL {
        let hit = apply_lfo_curve_hud_pointer(
            &mut state,
            viewport,
            rect_center(split.waveform_btn_rects[wf.index()]),
        );
        assert_eq!(hit, Some(LfoCurveHudHitTarget::Waveform(wf)));
        assert_eq!(state.waveform, wf);
    }

    assert_eq!(
        apply_lfo_curve_hud_pointer(&mut state, viewport, rect_center(split.polarity_btn_rect)),
        Some(LfoCurveHudHitTarget::PolarityToggle)
    );
    assert_eq!(state.polarity, LfoPolarity::Unipolar);
    assert_eq!(
        apply_lfo_curve_hud_pointer(&mut state, viewport, rect_center(split.polarity_btn_rect)),
        Some(LfoCurveHudHitTarget::PolarityToggle)
    );
    assert_eq!(state.polarity, LfoPolarity::Bipolar);

    assert_eq!(
        apply_lfo_curve_hud_pointer(&mut state, viewport, rect_center(split.sync_btn_rect)),
        Some(LfoCurveHudHitTarget::SyncToggle)
    );
    assert_eq!(state.sync_mode, LfoSyncMode::TempoSync);
    assert_eq!(
        apply_lfo_curve_hud_pointer(&mut state, viewport, rect_center(split.sync_btn_rect)),
        Some(LfoCurveHudHitTarget::SyncToggle)
    );
    assert_eq!(state.sync_mode, LfoSyncMode::FreeHz);

    let start_stage = state.envelope.active_stage;
    for _ in 0..5 {
        assert_eq!(
            apply_lfo_curve_hud_pointer(&mut state, viewport, rect_center(split.stage_btn_rect)),
            Some(LfoCurveHudHitTarget::StageCycle)
        );
    }
    assert_eq!(state.envelope.active_stage, start_stage);

    for _ in 0..25 {
        let _ = apply_lfo_curve_hud_pointer(
            &mut state,
            viewport,
            rect_center(split.depth_up_btn_rect),
        );
    }
    assert_approx(state.depth, 1.0, 1e-5);
    for _ in 0..30 {
        let _ = apply_lfo_curve_hud_pointer(
            &mut state,
            viewport,
            rect_center(split.depth_down_btn_rect),
        );
    }
    assert_approx(state.depth, -1.0, 1e-5);
    state.apply_action(LfoCurveHudAction::AdjustDepth(DEPTH_STEP));
    assert_approx(state.depth, -1.0 + DEPTH_STEP, 1e-5);
    state.apply_action(LfoCurveHudAction::SetPhaseOffset(f32::NAN));
    assert_approx(state.phase_offset, 0.0, 1e-5);

    let mut seen_themes = Vec::new();
    for _ in 0..4 {
        assert_eq!(
            apply_lfo_curve_hud_pointer(&mut state, viewport, rect_center(split.theme_btn_rect)),
            Some(LfoCurveHudHitTarget::ThemeNext)
        );
        seen_themes.push(state.theme_id);
    }
    assert_eq!(seen_themes.len(), 4);
    assert_eq!(state.theme_id, DawThemeId::Dark);

    assert_eq!(
        apply_lfo_curve_hud_pointer(&mut state, viewport, rect_center(split.mode_btn_rects[2])),
        Some(LfoCurveHudHitTarget::ViewMode(HudViewMode::EnvelopeOnly))
    );
    assert_eq!(
        hit_test_lfo_curve_hud(
            &state,
            viewport,
            rect_center(split.waveform_btn_rects[0]),
        ),
        None
    );

    state.apply_action(LfoCurveHudAction::CycleTheme);
    let kept_theme = state.theme_id;
    assert_eq!(
        apply_lfo_curve_hud_pointer(&mut state, viewport, rect_center(split.reset_btn_rect)),
        Some(LfoCurveHudHitTarget::Reset)
    );
    assert_eq!(state.theme_id, kept_theme);
    assert_eq!(state.waveform, LfoWaveform::Sine);
    assert_eq!(state.view_mode, HudViewMode::Split);
    assert_eq!(state.polarity, LfoPolarity::Bipolar);
    assert_eq!(state.sync_mode, LfoSyncMode::FreeHz);
    assert!(state.last_action_count > 0);
}

#[test]
fn copy_catalog_has_52_unique_simplified_chinese_entries_and_renders_core_labels() {
    assert_eq!(UI_COPY_CATALOG.len(), EXPECTED_COPY_COUNT);
    let mut seen = BTreeSet::new();
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert_eq!(*entry, entry.trim());
        assert!(seen.insert(*entry));
        assert!(entry.chars().all(|ch| !ch.is_ascii_alphabetic()));
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
        for trad in TRADITIONAL_ONLY_CHARS {
            assert!(!entry.contains(trad));
        }
    }

    for mode in HudViewMode::ALL {
        assert!(seen.contains(view_mode_label(mode)));
    }
    for wf in LfoWaveform::ALL {
        assert!(seen.contains(waveform_label(wf)));
    }
    for polarity in [LfoPolarity::Bipolar, LfoPolarity::Unipolar] {
        assert!(seen.contains(polarity_label(polarity)));
    }
    for sync in [LfoSyncMode::FreeHz, LfoSyncMode::TempoSync] {
        assert!(seen.contains(sync_mode_label(sync)));
    }
    for stage in [
        AdsrStage::Idle,
        AdsrStage::Attack,
        AdsrStage::Decay,
        AdsrStage::Sustain,
        AdsrStage::Release,
    ] {
        assert!(seen.contains(adsr_stage_label(stage)));
    }

    let formatted = [
        format_rate_hz(f32::NAN),
        format_rate_hz(100.0),
        format_phase_deg(f32::INFINITY),
        format_phase_deg(0.5),
        format_depth_percent(f32::NEG_INFINITY),
        format_depth_percent(0.75),
        format_duration_ms(f32::NAN),
        format_duration_ms(250.0),
        format_sustain_percent(f32::INFINITY),
        format_sustain_percent(0.6),
        format_curvature(f32::NAN),
        format_curvature(-0.5),
    ];
    for text in formatted {
        assert!(!text.trim().is_empty());
        assert!(text.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }

    let viewport = Vec2::new(800.0, 560.0);
    let mut state = LfoCurveHudState::default();
    let initial_cmds = build_lfo_curve_hud_commands(&state, viewport, state.theme_id);
    let initial_texts = collect_texts(&initial_cmds);
    for required in [
        COPY_PANEL_TITLE,
        COPY_PANEL_SUBTITLE,
        COPY_SECTION_LFO,
        COPY_SECTION_ENV,
        COPY_SECTION_CONTROLS,
        COPY_BTN_POLARITY_TOGGLE,
        COPY_BTN_SYNC_TOGGLE,
        COPY_BTN_STAGE_CYCLE,
        COPY_BTN_DEPTH_DOWN,
        COPY_BTN_DEPTH_UP,
        COPY_BTN_THEME_NEXT,
        COPY_BTN_RESET,
        COPY_STATUS_READY,
    ] {
        assert!(initial_texts.contains(&required));
    }

    state.apply_action(LfoCurveHudAction::ToggleSyncMode);
    let synced_cmds = build_lfo_curve_hud_commands(&state, viewport, state.theme_id);
    assert!(collect_texts(&synced_cmds).contains(&COPY_STATUS_SYNCED));

    state.apply_action(LfoCurveHudAction::ToggleSyncMode);
    let free_cmds = build_lfo_curve_hud_commands(&state, viewport, state.theme_id);
    assert!(collect_texts(&free_cmds).contains(&COPY_STATUS_FREE));
}

#[test]
fn integration_suite_respects_engineering_redlines() {
    let source = include_str!("lfo_curve_hud_ui_suite.rs");
    let forbidden = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["Draw2dColor", "::Rgba"].concat(),
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["un", "implemented!"].concat(),
    ];
    for needle in forbidden {
        assert!(!source.contains(&needle));
    }
}
