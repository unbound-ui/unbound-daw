use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

use super::*;

#[test]
fn four_themes_by_two_viewports_stay_within_primitive_budget() {
    let state = PitchPreviewHudState {
        semitone_shift: 3.5,
        fine_cents: -12.0,
        formant_compensation: true,
        formant_shift_semitones: -1.5,
        audition_slot: AuditionSlot::ProcessedB,
        cpu_load_ratio: 0.42,
        latency_ms: 8.6,
        latency_budget_ms: 16.0,
        transient_protection: true,
        bypass: false,
        theme_id: DawThemeId::Dark,
    };

    for (w, h) in [(640.0_f32, 480.0_f32), (1280.0_f32, 720.0_f32)] {
        let mut baseline = None;
        let mut distinct_from_first = 0usize;

        for theme_id in DawThemeId::ALL {
            let mut cmds = Vec::new();
            let stats = PitchPreviewHudView::render_with_stats(
                &mut cmds,
                Rect::new(0.0, 0.0, w, h),
                StudioThemeTokens::for_theme(theme_id),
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

            if let Some(first) = &baseline {
                if first != &cmds {
                    distinct_from_first += 1;
                }
            } else {
                baseline = Some(cmds);
            }
        }

        assert_eq!(distinct_from_first, 3);
    }
}

#[test]
fn command_builder_supports_compact_and_wide_viewports() {
    let state = PitchPreviewHudState::default();
    for (w, h) in [(480.0_f32, 360.0_f32), (1280.0_f32, 720.0_f32), (2560.0_f32, 1440.0_f32)] {
        let cmds = build_pitch_preview_hud_commands(&state, Vec2::new(w, h), DawThemeId::WarmAnalog);
        assert!(cmds.len() > 40);
        assert!(cmds.len() <= PITCH_PREVIEW_HUD_MAX_PRIMITIVES);
    }
}

#[test]
fn actions_clamp_and_sanitize_non_finite_values() {
    let mut state = PitchPreviewHudState::default();

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetSemitoneShift(99.0));
    assert!((state.semitone_shift - MAX_SEMITONE_SHIFT).abs() < f32::EPSILON);

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetSemitoneShift(f32::NAN));
    assert!((state.semitone_shift - 0.0).abs() < f32::EPSILON);

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetFineCents(-250.0));
    assert!((state.fine_cents - MIN_CENTS_FINE).abs() < f32::EPSILON);

    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SetFineCents(f32::INFINITY),
    );
    assert!((state.fine_cents - 0.0).abs() < f32::EPSILON);

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetFormantShift(30.0));
    assert!((state.formant_shift_semitones - MAX_FORMANT_SHIFT).abs() < f32::EPSILON);

    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SetFormantCompensation(false),
    );
    assert!(!state.formant_compensation);

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::ToggleAuditionSlot);
    assert_eq!(state.audition_slot, AuditionSlot::OriginalA);
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::ToggleAuditionSlot);
    assert_eq!(state.audition_slot, AuditionSlot::ProcessedB);

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetSemitoneShift(7.0));
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetFineCents(15.0));
    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::ResetPitch);
    assert!((state.semitone_shift - 0.0).abs() < f32::EPSILON);
    assert!((state.fine_cents - 0.0).abs() < f32::EPSILON);
    assert!((state.formant_shift_semitones - 0.0).abs() < f32::EPSILON);
}

#[test]
fn budget_status_tracks_cpu_and_latency_thresholds() {
    let mut state = PitchPreviewHudState::default();
    assert_eq!(state.budget_status(), BudgetStatus::Healthy);

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetCpuLoadRatio(0.75));
    assert_eq!(state.budget_status(), BudgetStatus::Elevated);

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetCpuLoadRatio(0.95));
    assert_eq!(state.budget_status(), BudgetStatus::OverBudget);

    apply_pitch_preview_hud_action(&mut state, PitchPreviewHudAction::SetCpuLoadRatio(0.20));
    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SetLatency {
            latency_ms: 12.5,
            budget_ms: 16.0,
        },
    );
    assert_eq!(state.budget_status(), BudgetStatus::Elevated);

    apply_pitch_preview_hud_action(
        &mut state,
        PitchPreviewHudAction::SetLatency {
            latency_ms: 18.0,
            budget_ms: 16.0,
        },
    );
    assert_eq!(state.budget_status(), BudgetStatus::OverBudget);
}

#[test]
fn copy_catalog_is_simplified_chinese_without_internal_jargon() {
    let forbidden = [
        "HUD",
        "CPU",
        "FFT",
        "DSP",
        "Draw2d",
        "Token",
        "Timestretch",
        "Vocoder",
        "ADR",
        "PR",
        "Issue",
        "RFC",
    ];
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)),
            "copy entry must contain Simplified Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "copy entry must not contain forbidden jargon '{token}': {entry}"
            );
        }
    }
}
