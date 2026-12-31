use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

use super::*;

#[test]
fn all_four_themes_render_distinctly_within_budget() {
    let state = ChordAssistantHudState::default();
    let mut baseline_cmds = None;
    let mut distinct_count = 0usize;

    for theme_id in DawThemeId::ALL {
        let mut cmds = Vec::new();
        let stats = ChordAssistantHudView::render_with_stats(
            &mut cmds,
            Rect::new(0.0, 0.0, 960.0, 560.0),
            StudioThemeTokens::for_theme(theme_id),
            &state,
        );
        assert!(stats.root_primitives >= 1);
        assert!(stats.header_primitives >= 3);
        assert!(stats.key_badge_primitives >= 3);
        assert!(stats.chord_card_primitives >= 6);
        assert!(stats.voice_leading_bar_primitives >= VOICE_LEADING_BAR_COUNT * 3);
        assert!(stats.total_primitives <= CHORD_ASSISTANT_HUD_MAX_PRIMITIVES);
        assert_eq!(cmds.len(), stats.total_primitives);

        if let Some(prev) = &baseline_cmds {
            if prev != &cmds {
                distinct_count += 1;
            }
        } else {
            baseline_cmds = Some(cmds);
        }
    }

    assert_eq!(distinct_count, 3);
}

#[test]
fn responsive_viewports_stay_within_budget() {
    let state = ChordAssistantHudState::default();
    for (w, h) in [(640.0_f32, 480.0_f32), (1280.0, 720.0), (2560.0, 1440.0)] {
        let cmds = build_chord_assistant_hud_commands(&state, Vec2::new(w, h), DawThemeId::Dark);
        assert!(cmds.len() <= CHORD_ASSISTANT_HUD_MAX_PRIMITIVES);
        assert!(cmds.len() > 40);
    }
}

#[test]
fn actions_update_selection_theme_hover_and_cycle() {
    let mut state = ChordAssistantHudState::default();
    assert_eq!(state.selected_index, 0);

    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SetTheme(DawThemeId::WarmAnalog),
    ));
    assert_eq!(state.theme_id, DawThemeId::WarmAnalog);
    assert!(!apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SetTheme(DawThemeId::WarmAnalog),
    ));

    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SelectChord(2),
    ));
    assert_eq!(state.selected_index, 2);

    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::CycleNextChord,
    ));
    assert_eq!(state.selected_index, 3);

    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::CyclePreviousChord,
    ));
    assert_eq!(state.selected_index, 2);

    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::HoverChord(Some(1)),
    ));
    assert_eq!(state.hovered_index, Some(1));

    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SetAuditioning(Some(4)),
    ));
    assert_eq!(state.auditioning_index, Some(4));

    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::ResetSelection,
    ));
    assert_eq!(state.selected_index, 0);
    assert_eq!(state.hovered_index, None);
    assert_eq!(state.auditioning_index, None);
}

#[test]
fn copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert!(entry.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)));
    }
}

#[test]
fn empty_recommendations_renders_safe_placeholder() {
    let mut state = ChordAssistantHudState::default();
    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SetRecommendations(Vec::new()),
    ));
    let mut cmds = Vec::new();
    let stats = ChordAssistantHudView::render_with_stats(
        &mut cmds,
        Rect::new(0.0, 0.0, 900.0, 520.0),
        StudioThemeTokens::for_theme(DawThemeId::HighContrast),
        &state,
    );
    assert!(stats.key_badge_primitives >= 3);
    assert!(stats.chord_card_primitives >= 3);
    assert!(stats.total_primitives <= CHORD_ASSISTANT_HUD_MAX_PRIMITIVES);
}

#[test]
fn voice_leading_scores_clamp_into_unit_range() {
    let low = VoiceLeadingScoreBar::new(VoiceLeadingMetric::OverallSmoothness, -0.5);
    let high = VoiceLeadingScoreBar::new(VoiceLeadingMetric::StepwiseMotion, 1.8);
    let nan = VoiceLeadingScoreBar::new(VoiceLeadingMetric::LeadingToneResolution, f32::NAN);

    assert_eq!(low.normalized_score(), 0.0);
    assert_eq!(high.normalized_score(), 1.0);
    assert_eq!(nan.normalized_score(), 0.0);
}
