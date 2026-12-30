use std::collections::BTreeSet;

use unbound_daw::views::chord_assistant_hud_ui::copy::{
    COPY_EMPTY_RECOMMENDATIONS, COPY_KEY_CONFIDENCE_LABEL, COPY_KEY_RELATIVE_LABEL,
    COPY_QUALITY_DOMINANT_SEVENTH, COPY_QUALITY_HALF_DIMINISHED, COPY_QUALITY_MAJOR_SEVENTH,
    COPY_QUALITY_MAJOR_TRIAD, COPY_QUALITY_MINOR_SEVENTH, COPY_QUALITY_MINOR_TRIAD,
    UI_COPY_CATALOG, format_chord_meta, format_key_badge_title, format_key_confidence,
    format_percent_int, format_relative_key, harmonic_role_label, scale_quality_label,
    tension_level_label, voice_leading_metric_label,
};
use unbound_daw::views::chord_assistant_hud_ui::{
    CHORD_ASSISTANT_HUD_MAX_PRIMITIVES, ChordAssistantHudAction, ChordAssistantHudColors,
    ChordAssistantHudLayout, ChordAssistantHudState, ChordAssistantHudView, HarmonicRole,
    KEY_CHORD_ASSISTANT_HUD_CANVAS, KEY_CHORD_ASSISTANT_HUD_ROOT, KeyContextBadge,
    MAX_RECOMMENDED_CHORDS, RecommendedChordCard, ScaleQuality, TensionLevel,
    VOICE_LEADING_BAR_COUNT, VoiceLeadingMetric, VoiceLeadingScoreBar,
    apply_chord_assistant_action, build_chord_assistant_hud_commands,
};
use unbound_daw::views::studio_theme::contrast::contrast_ratio;
use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

fn rect_is_finite(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
}

fn rect_within(inner: Rect, outer: Rect) -> bool {
    inner.origin.x >= outer.origin.x - 1e-3
        && inner.origin.y >= outer.origin.y - 1e-3
        && inner.origin.x + inner.size.x <= outer.origin.x + outer.size.x + 1e-3
        && inner.origin.y + inner.size.y <= outer.origin.y + outer.size.y + 1e-3
}

fn rects_overlap(lhs: Rect, rhs: Rect) -> bool {
    lhs.origin.x < rhs.origin.x + rhs.size.x - 1e-3
        && lhs.origin.x + lhs.size.x > rhs.origin.x + 1e-3
        && lhs.origin.y < rhs.origin.y + rhs.size.y - 1e-3
        && lhs.origin.y + lhs.size.y > rhs.origin.y + 1e-3
}

fn has_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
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
        concat!("CP", "U"),
        concat!("DS", "P"),
        concat!("Draw", "2d"),
        concat!("To", "ken"),
        concat!("un", "safe"),
        concat!("pan", "ic"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("MIDIGROOVE", "-W5"),
        concat!(".r", "s"),
        concat!("cra", "tes/"),
        concat!("sr", "c/"),
    ]
}

fn assert_no_leaked_dev_copy(text: &str) {
    let lower = text.to_ascii_lowercase();
    for token in leaked_dev_tokens() {
        let lower_token = token.to_ascii_lowercase();
        assert!(
            !lower.contains(&lower_token),
            "forbidden dev token '{token}' found in copy: {text}"
        );
    }
}

fn assert_commands_are_finite(commands: &[Draw2dCommand]) {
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

fn sample_card(index: usize, overall: f32) -> RecommendedChordCard {
    RecommendedChordCard {
        index,
        roman_numeral: format!("I{}", index + 1),
        symbol: format!("C{}maj7", index + 1),
        quality_label: match index % 6 {
            0 => COPY_QUALITY_MAJOR_SEVENTH,
            1 => COPY_QUALITY_MINOR_SEVENTH,
            2 => COPY_QUALITY_DOMINANT_SEVENTH,
            3 => COPY_QUALITY_HALF_DIMINISHED,
            4 => COPY_QUALITY_MAJOR_TRIAD,
            _ => COPY_QUALITY_MINOR_TRIAD,
        },
        role: match index % 4 {
            0 => HarmonicRole::Tonic,
            1 => HarmonicRole::Subdominant,
            2 => HarmonicRole::Dominant,
            _ => HarmonicRole::Borrowed,
        },
        tension: match index % 3 {
            0 => TensionLevel::Low,
            1 => TensionLevel::Medium,
            _ => TensionLevel::High,
        },
        confidence: 0.80,
        common_tones: 2,
        avg_semitone_step: 1.25,
        voice_leading_bars: [
            VoiceLeadingScoreBar::new(VoiceLeadingMetric::OverallSmoothness, overall),
            VoiceLeadingScoreBar::new(VoiceLeadingMetric::CommonToneRetention, 0.78),
            VoiceLeadingScoreBar::new(VoiceLeadingMetric::StepwiseMotion, 0.86),
            VoiceLeadingScoreBar::new(VoiceLeadingMetric::BassContinuity, 0.74),
            VoiceLeadingScoreBar::new(VoiceLeadingMetric::LeadingToneResolution, 0.90),
        ],
    }
}

#[test]
fn four_themes_render_distinctly_with_accessible_contrast_and_budgets() {
    let state = ChordAssistantHudState::default();
    let mut palettes = Vec::with_capacity(DawThemeId::ALL.len());
    let mut rendered = Vec::with_capacity(DawThemeId::ALL.len());

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let from_tokens = ChordAssistantHudColors::from_tokens(tokens);
        let direct = ChordAssistantHudColors::for_theme(theme_id);
        assert_eq!(from_tokens, direct);
        assert_eq!(direct.theme_id, theme_id);

        let body_ratio = contrast_ratio(direct.text_primary, direct.panel_bg);
        assert!(
            body_ratio >= 4.5,
            "theme {theme_id:?} primary text contrast too low: {body_ratio:.2}"
        );

        let mut cmds = Vec::new();
        let stats = ChordAssistantHudView::render_with_stats(
            &mut cmds,
            Rect::new(0.0, 0.0, 960.0, 560.0),
            tokens,
            &state,
        );
        assert!(stats.root_primitives >= 1);
        assert!(stats.header_primitives >= 3);
        assert!(stats.key_badge_primitives >= 3);
        assert!(stats.chord_card_primitives >= MAX_RECOMMENDED_CHORDS);
        assert!(stats.voice_leading_bar_primitives >= VOICE_LEADING_BAR_COUNT * 3);
        assert!(stats.footer_primitives >= 1);
        assert!(stats.total_primitives <= CHORD_ASSISTANT_HUD_MAX_PRIMITIVES);
        assert_eq!(stats.total_primitives, cmds.len());
        assert_commands_are_finite(&cmds);

        palettes.push(direct);
        rendered.push(cmds);
    }

    for i in 0..DawThemeId::ALL.len() {
        for j in (i + 1)..DawThemeId::ALL.len() {
            assert_ne!(palettes[i], palettes[j]);
            assert_ne!(rendered[i], rendered[j]);
        }
    }
}

#[test]
fn six_default_chord_cards_layout_and_action_state_machine() {
    let mut state = ChordAssistantHudState::default();
    assert_eq!(state.recommendations.len(), MAX_RECOMMENDED_CHORDS);
    assert_eq!(MAX_RECOMMENDED_CHORDS, 6);
    assert_eq!(state.selected_index, 0);
    assert_eq!(state.hovered_index, None);
    assert_eq!(state.auditioning_index, None);

    for (idx, card) in state.recommendations.iter().enumerate() {
        assert_eq!(card.index, idx);
        assert!(!card.roman_numeral.trim().is_empty());
        assert!(!card.symbol.trim().is_empty());
        assert!(has_cjk(card.quality_label));
        assert_eq!(card.voice_leading_bars.len(), VOICE_LEADING_BAR_COUNT);
        let overall = card.overall_score();
        assert!((0.0..=1.0).contains(&overall));
    }

    for viewport in [
        Rect::new(0.0, 0.0, 960.0, 560.0),
        Rect::new(0.0, 0.0, 640.0, 480.0),
    ] {
        let layout = ChordAssistantHudLayout::compute(viewport);
        let card_rects: Vec<Rect> = (0..MAX_RECOMMENDED_CHORDS)
            .map(|idx| layout.card_rect(idx, MAX_RECOMMENDED_CHORDS))
            .collect();
        for (i, rect) in card_rects.iter().enumerate() {
            assert!(rect_is_finite(*rect));
            assert!(rect_within(*rect, layout.cards_section_rect));
            for other in card_rects.iter().skip(i + 1) {
                assert!(!rects_overlap(*rect, *other));
            }
        }
    }

    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SetTheme(DawThemeId::WarmAnalog),
    ));
    assert!(!apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SetTheme(DawThemeId::WarmAnalog),
    ));
    assert_eq!(state.theme_id, DawThemeId::WarmAnalog);

    let custom_badge = KeyContextBadge {
        root_name: String::from("G"),
        scale_quality: ScaleQuality::Dorian,
        key_signature_label: String::from("一升号"),
        confidence: 0.88,
        relative_key_label: String::from("F 大调"),
    };
    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SetKeyBadge(custom_badge.clone()),
    ));
    assert!(!apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SetKeyBadge(custom_badge),
    ));

    assert!(!apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SelectChord(0),
    ));
    assert!(!apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SelectChord(MAX_RECOMMENDED_CHORDS),
    ));
    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SelectChord(5),
    ));
    assert_eq!(state.selected_index, 5);
    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::CycleNextChord,
    ));
    assert_eq!(state.selected_index, 0);
    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::CyclePreviousChord,
    ));
    assert_eq!(state.selected_index, 5);

    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::HoverChord(Some(2)),
    ));
    assert!(!apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::HoverChord(Some(2)),
    ));
    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::HoverChord(Some(99)),
    ));
    assert_eq!(state.hovered_index, None);

    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SetAuditioning(Some(3)),
    ));
    assert!(!apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SetAuditioning(Some(3)),
    ));
    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SetAuditioning(Some(99)),
    ));
    assert_eq!(state.auditioning_index, None);

    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::ResetSelection,
    ));
    assert!(!apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::ResetSelection,
    ));
    assert_eq!(state.selected_index, 0);
}

#[test]
fn recommendations_truncate_at_six_and_empty_state_renders_placeholder() {
    let mut state = ChordAssistantHudState::default();
    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SelectChord(4),
    ));

    let overflow_cards: Vec<RecommendedChordCard> =
        (0..9).map(|idx| sample_card(idx, 0.72)).collect();
    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SetRecommendations(overflow_cards),
    ));
    assert_eq!(state.recommendations.len(), MAX_RECOMMENDED_CHORDS);
    assert_eq!(state.selected_index, 4);
    assert_eq!(state.hovered_index, None);
    assert_eq!(state.auditioning_index, None);

    assert!(apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SetRecommendations(Vec::new()),
    ));
    assert!(state.recommendations.is_empty());
    assert_eq!(state.selected_index, 0);
    assert!(state.selected_card().is_none());
    assert!(!apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::SelectChord(0),
    ));
    assert!(!apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::CycleNextChord,
    ));
    assert!(!apply_chord_assistant_action(
        &mut state,
        ChordAssistantHudAction::CyclePreviousChord,
    ));

    let cmds = build_chord_assistant_hud_commands(
        &state,
        Vec2::new(920.0, 540.0),
        DawThemeId::HighContrast,
    );
    assert!(cmds.len() <= CHORD_ASSISTANT_HUD_MAX_PRIMITIVES);
    assert_commands_are_finite(&cmds);
    let texts = collect_rendered_texts(&cmds);
    assert!(texts.iter().any(|t| *t == COPY_EMPTY_RECOMMENDATIONS));
}

#[test]
fn voice_leading_score_clamping_and_semantic_color_mapping() {
    let cases = [
        (-100.0_f32, 0.0_f32),
        (-0.5_f32, 0.0_f32),
        (-0.0_f32, 0.0_f32),
        (0.0_f32, 0.0_f32),
        (0.64_f32, 0.64_f32),
        (0.85_f32, 0.85_f32),
        (1.0_f32, 1.0_f32),
        (1.8_f32, 1.0_f32),
        (f32::INFINITY, 0.0_f32),
        (f32::NEG_INFINITY, 0.0_f32),
        (f32::NAN, 0.0_f32),
    ];

    for (raw, expected) in cases {
        let bar = VoiceLeadingScoreBar::new(VoiceLeadingMetric::OverallSmoothness, raw);
        assert_eq!(bar.normalized_score(), expected);

        let card = sample_card(0, raw);
        assert_eq!(card.overall_score(), expected);
    }

    let colors = ChordAssistantHudColors::for_theme(DawThemeId::Dark);
    assert_eq!(colors.score_color(0.95), colors.meter_green);
    assert_eq!(colors.score_color(0.85), colors.meter_green);
    assert_eq!(colors.score_color(0.84), colors.meter_yellow);
    assert_eq!(colors.score_color(0.65), colors.meter_yellow);
    assert_eq!(colors.score_color(0.64), colors.meter_red);
    assert_eq!(colors.score_color(-0.2), colors.meter_red);
    assert_eq!(colors.score_color(f32::NAN), colors.meter_red);

    assert_eq!(colors.role_accent(HarmonicRole::Tonic), colors.status_success);
    assert_eq!(
        colors.role_accent(HarmonicRole::Subdominant),
        colors.accent_primary
    );
    assert_eq!(
        colors.role_accent(HarmonicRole::Dominant),
        colors.status_warning
    );
    assert_eq!(
        colors.role_accent(HarmonicRole::Borrowed),
        colors.status_collab_diff
    );

    assert_eq!(colors.tension_color(TensionLevel::Low), colors.meter_green);
    assert_eq!(
        colors.tension_color(TensionLevel::Medium),
        colors.meter_yellow
    );
    assert_eq!(colors.tension_color(TensionLevel::High), colors.meter_red);
}

#[test]
fn copy_catalog_and_formatters_are_simplified_chinese_without_leaks() {
    assert_ne!(KEY_CHORD_ASSISTANT_HUD_ROOT, 0);
    assert_ne!(KEY_CHORD_ASSISTANT_HUD_CANVAS, 0);
    assert_ne!(KEY_CHORD_ASSISTANT_HUD_ROOT, KEY_CHORD_ASSISTANT_HUD_CANVAS);

    assert_eq!(UI_COPY_CATALOG.len(), 40);
    let mut seen = BTreeSet::new();
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(has_cjk(entry));
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert_no_leaked_dev_copy(entry);
        assert!(seen.insert(*entry), "duplicate copy entry: {entry}");
    }

    for quality in [
        ScaleQuality::Major,
        ScaleQuality::Minor,
        ScaleQuality::Dorian,
        ScaleQuality::Mixolydian,
    ] {
        let label = scale_quality_label(quality);
        assert!(seen.contains(label));
        let title = format_key_badge_title("C", quality);
        assert!(title.contains(label));
        assert_no_leaked_dev_copy(&title);
    }

    for role in [
        HarmonicRole::Tonic,
        HarmonicRole::Subdominant,
        HarmonicRole::Dominant,
        HarmonicRole::Borrowed,
    ] {
        assert!(seen.contains(harmonic_role_label(role)));
    }

    for tension in [TensionLevel::Low, TensionLevel::Medium, TensionLevel::High] {
        assert!(seen.contains(tension_level_label(tension)));
    }

    for metric in [
        VoiceLeadingMetric::OverallSmoothness,
        VoiceLeadingMetric::CommonToneRetention,
        VoiceLeadingMetric::StepwiseMotion,
        VoiceLeadingMetric::BassContinuity,
        VoiceLeadingMetric::LeadingToneResolution,
    ] {
        assert!(seen.contains(voice_leading_metric_label(metric)));
    }

    assert_eq!(format_percent_int(-1.0), "0%");
    assert_eq!(format_percent_int(f32::NAN), "0%");
    assert_eq!(format_percent_int(f32::INFINITY), "0%");
    assert_eq!(format_percent_int(0.846), "85%");
    assert_eq!(format_percent_int(2.5), "100%");

    let confidence_text = format_key_confidence(0.94);
    assert!(confidence_text.starts_with(COPY_KEY_CONFIDENCE_LABEL));
    assert!(confidence_text.contains("94%"));
    assert_no_leaked_dev_copy(&confidence_text);

    let relative_text = format_relative_key("A 小调");
    assert!(relative_text.starts_with(COPY_KEY_RELATIVE_LABEL));
    assert_no_leaked_dev_copy(&relative_text);

    let meta_valid = format_chord_meta(2, 1.5);
    assert!(has_cjk(&meta_valid));
    assert!(meta_valid.contains("1.5"));
    assert_no_leaked_dev_copy(&meta_valid);

    let meta_nan = format_chord_meta(1, f32::NAN);
    assert!(meta_nan.contains("0.0"));
    assert_no_leaked_dev_copy(&meta_nan);

    let meta_neg = format_chord_meta(0, -3.2);
    assert!(meta_neg.contains("0.0"));
    assert_no_leaked_dev_copy(&meta_neg);
}

#[test]
fn responsive_and_clamped_viewports_stay_within_budget() {
    let state = ChordAssistantHudState::default();
    let viewports = [
        Vec2::new(-100.0, -50.0),
        Vec2::new(0.0, 0.0),
        Vec2::new(320.0, 260.0),
        Vec2::new(640.0, 480.0),
        Vec2::new(1280.0, 720.0),
        Vec2::new(2560.0, 1440.0),
    ];

    for size in viewports {
        let cmds = build_chord_assistant_hud_commands(&state, size, DawThemeId::Light);
        assert!(cmds.len() <= CHORD_ASSISTANT_HUD_MAX_PRIMITIVES);
        assert!(cmds.len() > 40);
        assert_commands_are_finite(&cmds);
    }
}
