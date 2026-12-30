use unbound_daw::views::pitch_preview_hud_ui::copy::{
    COPY_AUDITION_ORIGINAL, COPY_AUDITION_PROCESSED, COPY_BYPASS_ACTIVE, COPY_BYPASS_INACTIVE,
    COPY_FORMANT_OFF, COPY_FORMANT_ON, COPY_STATUS_BYPASSED, COPY_STATUS_ELEVATED,
    COPY_STATUS_HEALTHY, COPY_STATUS_OVER_BUDGET, COPY_TRANSIENT_OFF, COPY_TRANSIENT_ON,
    UI_COPY_CATALOG, audition_slot_label, budget_status_label, bypass_state_label,
    formant_state_label, format_cents, format_formant_shift, format_latency_budget, format_percent,
    format_semitones, transient_state_label,
};
use unbound_daw::views::pitch_preview_hud_ui::{
    AuditionSlot, BudgetStatus, DEFAULT_LATENCY_BUDGET_MS, KEY_PITCH_PREVIEW_HUD_CANVAS,
    KEY_PITCH_PREVIEW_HUD_ROOT, MAX_CENTS_FINE, MAX_FORMANT_SHIFT, MAX_LATENCY_BUDGET_MS,
    MAX_SEMITONE_SHIFT, MIN_CENTS_FINE, MIN_FORMANT_SHIFT, MIN_SEMITONE_SHIFT,
    PITCH_PREVIEW_HUD_MAX_PRIMITIVES, PitchPreviewHudAction, PitchPreviewHudColors,
    PitchPreviewHudLayoutMetrics, PitchPreviewHudState, PitchPreviewHudView,
    apply_pitch_preview_hud_action, build_pitch_preview_hud_commands,
};
use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

fn approx_eq(lhs: f32, rhs: f32) -> bool {
    (lhs - rhs).abs() <= 1e-4
}

fn rect_is_finite(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
}

fn has_cjk(text: &str) -> bool {
    text.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn leaked_dev_tokens() -> [&'static str; 20] {
    [
        concat!("TO", "DO"),
        concat!("TB", "D"),
        concat!("FIX", "ME"),
        concat!("ADR", "-"),
        concat!("PR", " #"),
        concat!("Issue", " #"),
        concat!("RF", "C"),
        concat!("HU", "D"),
        concat!("CP", "U"),
        concat!("FF", "T"),
        concat!("DS", "P"),
        concat!("Draw", "2d"),
        concat!("To", "ken"),
        concat!("Time", "stretch"),
        concat!("Voco", "der"),
        concat!("un", "safe"),
        concat!("pan", "ic"),
        concat!(".r", "s"),
        concat!("cra", "tes/"),
        concat!("sr", "c/"),
    ]
}

fn assert_no_leaked_dev_copy(text: &str) {
    for token in leaked_dev_tokens() {
        assert!(!text.contains(token), "leaked token '{token}' in: {text}");
    }
}

fn assert_all_commands_finite(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect_is_finite(*rect));
            }
            Draw2dCommand::Text { bounds, text, .. } => {
                assert!(rect_is_finite(*bounds));
                assert!(!text.trim().is_empty());
                assert_no_leaked_dev_copy(text);
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
            }
            Draw2dCommand::Polyline { points, .. } => {
                for pt in points {
                    assert!(pt.x.is_finite() && pt.y.is_finite());
                }
            }
            Draw2dCommand::Circle { center, radius, .. } => {
                assert!(center.x.is_finite() && center.y.is_finite() && radius.is_finite());
            }
            _ => {}
        }
    }
}

fn collect_rendered_texts(commands: &[Draw2dCommand]) -> Vec<&str> {
    let mut texts = Vec::new();
    for cmd in commands {
        if let Draw2dCommand::Text { text, .. } = cmd {
            texts.push(text.as_str());
        }
    }
    texts
}

#[test]
fn four_themes_by_two_viewports_respect_budget_and_distinct_palettes() {
    let state = PitchPreviewHudState {
        theme_id: DawThemeId::Dark,
        semitone_shift: 4.5,
        fine_cents: -18.0,
        formant_compensation: true,
        formant_shift_semitones: -2.0,
        audition_slot: AuditionSlot::ProcessedB,
        cpu_load_ratio: 0.48,
        latency_ms: 9.2,
        latency_budget_ms: DEFAULT_LATENCY_BUDGET_MS,
        transient_protection: true,
        bypass: false,
    };

    for (width, height) in [(640.0_f32, 480.0_f32), (1280.0_f32, 720.0_f32)] {
        let mut rendered_sets = Vec::new();
        let mut palette_sets = Vec::new();

        for theme_id in DawThemeId::ALL {
            let mut cmds = Vec::new();
            let tokens = StudioThemeTokens::for_theme(theme_id);
            let colors = PitchPreviewHudColors::for_theme(theme_id);
            let stats = PitchPreviewHudView::render_with_stats(
                &mut cmds,
                Rect::new(0.0, 0.0, width, height),
                tokens,
                &state,
            );

            assert!(stats.total_primitives > 40);
            assert!(stats.total_primitives <= PITCH_PREVIEW_HUD_MAX_PRIMITIVES);
            assert_eq!(cmds.len(), stats.total_primitives);
            assert_eq!(
                1 + stats.header_primitives
                    + stats.pitch_meter_primitives
                    + stats.controls_primitives
                    + stats.budget_primitives,
                stats.total_primitives
            );
            assert_all_commands_finite(&cmds);

            let built =
                build_pitch_preview_hud_commands(&state, Vec2::new(width, height), theme_id);
            assert_eq!(built.len(), cmds.len());
            assert_eq!(built, cmds);

            rendered_sets.push(cmds);
            palette_sets.push(colors);
        }

        assert_eq!(rendered_sets.len(), 4);
        for i in 0..rendered_sets.len() {
            for j in (i + 1)..rendered_sets.len() {
                assert_ne!(rendered_sets[i], rendered_sets[j]);
                assert_ne!(palette_sets[i].canvas_bg, palette_sets[j].canvas_bg);
            }
        }
    }
}

#[test]
fn layout_metrics_and_viewport_clamping_handle_extremes() {
    let viewports = [
        Rect::new(0.0, 0.0, 0.0, 0.0),
        Rect::new(10.0, 20.0, 120.0, 100.0),
        Rect::new(0.0, 0.0, 640.0, 480.0),
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        Rect::new(0.0, 0.0, 2560.0, 1440.0),
    ];

    for rect in viewports {
        let metrics = PitchPreviewHudLayoutMetrics::compute(rect);
        assert!(rect_is_finite(metrics.root_rect));
        assert!(rect_is_finite(metrics.header_rect));
        assert!(rect_is_finite(metrics.pitch_rect));
        assert!(rect_is_finite(metrics.controls_rect));
        assert!(rect_is_finite(metrics.budget_rect));
        assert!(metrics.root_rect.size.x >= 480.0);
        assert!(metrics.root_rect.size.y >= 360.0);
        assert!(
            metrics.header_rect.origin.y + metrics.header_rect.size.y
                < metrics.pitch_rect.origin.y
        );
        assert!(
            metrics.pitch_rect.origin.y + metrics.pitch_rect.size.y
                < metrics.controls_rect.origin.y
        );
        assert!(
            metrics.controls_rect.origin.y + metrics.controls_rect.size.y
                < metrics.budget_rect.origin.y
        );
    }

    let state = PitchPreviewHudState::default();
    let tiny = build_pitch_preview_hud_commands(&state, Vec2::new(-50.0, -20.0), DawThemeId::Light);
    assert!(tiny.len() > 40);
    assert!(tiny.len() <= PITCH_PREVIEW_HUD_MAX_PRIMITIVES);
    assert_all_commands_finite(&tiny);
}

#[test]
fn formant_switch_and_shift_boundaries_update_state_and_rendered_text() {
    let mut state = PitchPreviewHudState::default();
    assert!(state.formant_compensation);

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetFormantShift(99.0));
    assert!(approx_eq(state.formant_shift_semitones, MAX_FORMANT_SHIFT));

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetFormantShift(-99.0));
    assert!(approx_eq(state.formant_shift_semitones, MIN_FORMANT_SHIFT));

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetFormantShift(f32::NAN));
    assert!(approx_eq(state.formant_shift_semitones, 0.0));

    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SetFormantShift(f32::INFINITY),
    );
    assert!(approx_eq(state.formant_shift_semitones, 0.0));

    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SetFormantShift(f32::NEG_INFINITY),
    );
    assert!(approx_eq(state.formant_shift_semitones, 0.0));

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetFormantShift(3.5));
    let on_cmds =
        build_pitch_preview_hud_commands(&state, Vec2::new(1280.0, 720.0), DawThemeId::Dark);
    let on_texts = collect_rendered_texts(&on_cmds);
    let expected_on = format!("{} ({})", COPY_FORMANT_ON, format_formant_shift(3.5));
    assert!(on_texts.contains(&expected_on.as_str()));

    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SetFormantCompensation(false),
    );
    assert!(!state.formant_compensation);
    assert!(approx_eq(state.formant_shift_semitones, 3.5));

    let off_cmds =
        build_pitch_preview_hud_commands(&state, Vec2::new(1280.0, 720.0), DawThemeId::Dark);
    let off_texts = collect_rendered_texts(&off_cmds);
    assert!(off_texts.contains(&COPY_FORMANT_OFF));
    assert!(!off_texts.contains(&expected_on.as_str()));

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetFormantCompensation(true));
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetBypass(true));
    let bypassed_cmds =
        build_pitch_preview_hud_commands(&state, Vec2::new(1280.0, 720.0), DawThemeId::Dark);
    assert_ne!(on_cmds, bypassed_cmds);
    assert!(state.formant_compensation);
    assert!(approx_eq(state.formant_shift_semitones, 3.5));
}

#[test]
fn audition_ab_toggle_and_select_preserve_isolation_and_visual_swap() {
    let mut state = PitchPreviewHudState {
        theme_id: DawThemeId::WarmAnalog,
        semitone_shift: -5.0,
        fine_cents: 22.0,
        formant_compensation: true,
        formant_shift_semitones: -1.5,
        audition_slot: AuditionSlot::ProcessedB,
        cpu_load_ratio: 0.35,
        latency_ms: 6.0,
        latency_budget_ms: DEFAULT_LATENCY_BUDGET_MS,
        transient_protection: false,
        bypass: false,
    };

    let cmds_b =
        build_pitch_preview_hud_commands(&state, Vec2::new(640.0, 480.0), DawThemeId::WarmAnalog);
    let texts_b = collect_rendered_texts(&cmds_b);
    assert!(texts_b.contains(&COPY_AUDITION_ORIGINAL));
    assert!(texts_b.contains(&COPY_AUDITION_PROCESSED));

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::ToggleAuditionSlot);
    assert_eq!(state.audition_slot, AuditionSlot::OriginalA);
    assert!(approx_eq(state.semitone_shift, -5.0));
    assert!(approx_eq(state.fine_cents, 22.0));
    assert!(state.formant_compensation);
    assert!(approx_eq(state.formant_shift_semitones, -1.5));
    assert!(!state.transient_protection);
    assert!(!state.bypass);

    let cmds_a =
        build_pitch_preview_hud_commands(&state, Vec2::new(640.0, 480.0), DawThemeId::WarmAnalog);
    assert_eq!(cmds_a.len(), cmds_b.len());
    assert_ne!(cmds_a, cmds_b);

    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SelectAuditionSlot(AuditionSlot::OriginalA),
    );
    assert_eq!(state.audition_slot, AuditionSlot::OriginalA);

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::ToggleAuditionSlot);
    assert_eq!(state.audition_slot, AuditionSlot::ProcessedB);

    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SelectAuditionSlot(AuditionSlot::ProcessedB),
    );
    assert_eq!(state.audition_slot, AuditionSlot::ProcessedB);

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::ResetPitch);
    assert!(approx_eq(state.semitone_shift, 0.0));
    assert!(approx_eq(state.fine_cents, 0.0));
    assert!(approx_eq(state.formant_shift_semitones, 0.0));
    assert_eq!(state.audition_slot, AuditionSlot::ProcessedB);
    assert!(state.formant_compensation);
    assert!(!state.transient_protection);
    assert!(!state.bypass);
}

#[test]
fn pitch_clamping_sanitization_and_budget_thresholds_hold() {
    let mut state = PitchPreviewHudState::default();

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetSemitoneShift(120.0));
    assert!(approx_eq(state.semitone_shift, MAX_SEMITONE_SHIFT));
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetSemitoneShift(-120.0));
    assert!(approx_eq(state.semitone_shift, MIN_SEMITONE_SHIFT));
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetSemitoneShift(f32::NAN));
    assert!(approx_eq(state.semitone_shift, 0.0));

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetFineCents(500.0));
    assert!(approx_eq(state.fine_cents, MAX_CENTS_FINE));
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetFineCents(-500.0));
    assert!(approx_eq(state.fine_cents, MIN_CENTS_FINE));
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetFineCents(f32::INFINITY));
    assert!(approx_eq(state.fine_cents, 0.0));

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetCpuLoadRatio(0.69));
    assert_eq!(state.budget_status(), BudgetStatus::Healthy);
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetCpuLoadRatio(0.70));
    assert_eq!(state.budget_status(), BudgetStatus::Elevated);
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetCpuLoadRatio(0.89));
    assert_eq!(state.budget_status(), BudgetStatus::Elevated);
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetCpuLoadRatio(0.90));
    assert_eq!(state.budget_status(), BudgetStatus::OverBudget);

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetCpuLoadRatio(f32::NAN));
    assert!(approx_eq(state.cpu_load_ratio, 0.0));
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetCpuLoadRatio(-0.5));
    assert!(approx_eq(state.cpu_load_ratio, 0.0));
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetCpuLoadRatio(2.0));
    assert!(approx_eq(state.cpu_load_ratio, 1.0));

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetCpuLoadRatio(0.10));
    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SetLatency {
            latency_ms: 11.9,
            budget_ms: 16.0,
        },
    );
    assert_eq!(state.budget_status(), BudgetStatus::Healthy);

    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SetLatency {
            latency_ms: 12.0,
            budget_ms: 16.0,
        },
    );
    assert_eq!(state.budget_status(), BudgetStatus::Elevated);

    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SetLatency {
            latency_ms: 16.1,
            budget_ms: 16.0,
        },
    );
    assert_eq!(state.budget_status(), BudgetStatus::OverBudget);

    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SetLatency {
            latency_ms: 999.0,
            budget_ms: 999.0,
        },
    );
    assert!(approx_eq(state.latency_ms, MAX_LATENCY_BUDGET_MS * 2.0));
    assert!(approx_eq(state.latency_budget_ms, MAX_LATENCY_BUDGET_MS));
    assert!(approx_eq(state.latency_ratio(), 1.5));

    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SetLatency {
            latency_ms: f32::NAN,
            budget_ms: f32::NAN,
        },
    );
    assert!(approx_eq(state.latency_ms, 0.0));
    assert!(approx_eq(state.latency_budget_ms, DEFAULT_LATENCY_BUDGET_MS));
}

#[test]
fn transient_protection_and_bypass_override_rendered_status_badge() {
    let mut state = PitchPreviewHudState::default();
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetCpuLoadRatio(0.96));
    assert_eq!(state.budget_status(), BudgetStatus::OverBudget);

    let active_cmds =
        build_pitch_preview_hud_commands(&state, Vec2::new(1280.0, 720.0), DawThemeId::Dark);
    let active_texts = collect_rendered_texts(&active_cmds);
    assert!(active_texts.contains(&COPY_TRANSIENT_ON));
    assert!(active_texts.contains(&COPY_BYPASS_INACTIVE));
    assert!(active_texts.contains(&COPY_STATUS_OVER_BUDGET));

    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SetTransientProtection(false),
    );
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetBypass(true));

    let bypassed_cmds =
        build_pitch_preview_hud_commands(&state, Vec2::new(1280.0, 720.0), DawThemeId::Dark);
    let bypassed_texts = collect_rendered_texts(&bypassed_cmds);
    assert!(bypassed_texts.contains(&COPY_TRANSIENT_OFF));
    assert!(bypassed_texts.contains(&COPY_BYPASS_ACTIVE));
    assert!(bypassed_texts.contains(&COPY_STATUS_BYPASSED));
    assert!(!bypassed_texts.contains(&COPY_STATUS_OVER_BUDGET));

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetBypass(false));
    let restored_cmds =
        build_pitch_preview_hud_commands(&state, Vec2::new(1280.0, 720.0), DawThemeId::Dark);
    let restored_texts = collect_rendered_texts(&restored_cmds);
    assert!(restored_texts.contains(&COPY_BYPASS_INACTIVE));
    assert!(restored_texts.contains(&COPY_STATUS_OVER_BUDGET));
}

#[test]
fn copy_catalog_and_formatters_enforce_simplified_chinese_without_leaks() {
    assert_eq!(UI_COPY_CATALOG.len(), 28);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(has_cjk(entry), "expected Simplified Chinese copy: {entry}");
        assert_no_leaked_dev_copy(entry);
    }

    assert_eq!(audition_slot_label(AuditionSlot::OriginalA), COPY_AUDITION_ORIGINAL);
    assert_eq!(audition_slot_label(AuditionSlot::ProcessedB), COPY_AUDITION_PROCESSED);
    assert_eq!(formant_state_label(true), COPY_FORMANT_ON);
    assert_eq!(formant_state_label(false), COPY_FORMANT_OFF);
    assert_eq!(transient_state_label(true), COPY_TRANSIENT_ON);
    assert_eq!(transient_state_label(false), COPY_TRANSIENT_OFF);
    assert_eq!(bypass_state_label(true), COPY_BYPASS_ACTIVE);
    assert_eq!(bypass_state_label(false), COPY_BYPASS_INACTIVE);
    assert_eq!(budget_status_label(BudgetStatus::Healthy, false), COPY_STATUS_HEALTHY);
    assert_eq!(budget_status_label(BudgetStatus::Elevated, false), COPY_STATUS_ELEVATED);
    assert_eq!(budget_status_label(BudgetStatus::OverBudget, false), COPY_STATUS_OVER_BUDGET);
    assert_eq!(budget_status_label(BudgetStatus::Healthy, true), COPY_STATUS_BYPASSED);
    assert_eq!(budget_status_label(BudgetStatus::OverBudget, true), COPY_STATUS_BYPASSED);

    assert_eq!(format_semitones(0.0), "+0.0 半音");
    assert_eq!(format_semitones(99.0), "+24.0 半音");
    assert_eq!(format_semitones(-99.0), "-24.0 半音");
    assert_eq!(format_semitones(f32::NAN), "+0.0 半音");

    assert_eq!(format_cents(0.0), "+0 音分");
    assert_eq!(format_cents(180.0), "+100 音分");
    assert_eq!(format_cents(-180.0), "-100 音分");
    assert_eq!(format_cents(f32::INFINITY), "+0 音分");

    assert_eq!(format_formant_shift(24.0), "+12.0 半音");
    assert_eq!(format_formant_shift(-24.0), "-12.0 半音");
    assert_eq!(format_formant_shift(f32::NEG_INFINITY), "+0.0 半音");

    assert_eq!(format_percent(0.425), "42.5%");
    assert_eq!(format_percent(-0.2), "0.0%");
    assert_eq!(format_percent(1.8), "100.0%");
    assert_eq!(format_percent(f32::NAN), "0.0%");

    assert_eq!(format_latency_budget(5.4, 16.0), "5.4 / 16.0 毫秒");
    assert_eq!(format_latency_budget(-2.0, 0.0), "0.0 / 1.0 毫秒");
    assert_eq!(format_latency_budget(f32::NAN, f32::NAN), "0.0 / 16.0 毫秒");

    for formatted in [
        format_semitones(3.5),
        format_cents(-12.0),
        format_formant_shift(1.5),
        format_latency_budget(8.0, 16.0),
    ] {
        assert!(has_cjk(&formatted));
        assert_no_leaked_dev_copy(&formatted);
    }

    assert_ne!(KEY_PITCH_PREVIEW_HUD_ROOT, 0);
    assert_ne!(KEY_PITCH_PREVIEW_HUD_CANVAS, 0);
    assert_ne!(KEY_PITCH_PREVIEW_HUD_ROOT, KEY_PITCH_PREVIEW_HUD_CANVAS);
}
