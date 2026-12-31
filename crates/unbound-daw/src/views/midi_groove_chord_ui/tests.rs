use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::Draw2dColor;
use unbound_ui::widgets::Draw2dCommand;

use super::copy::UI_COPY_CATALOG;
use super::render::render_midi_groove_chord_view;
use super::state::{
    AUTHORITATIVE_PPQ, COMPILED_MPE_POINTS, CompiledMpeLanePreview, FollowConstraintMode,
    GrooveChordUiError, GrooveChordViewport, GrooveGridDisplayMode, MAIN_ROLL_MAX_DRAW_COMMANDS,
    MIDI_GROOVE_CHORD_MAX_DRAW_COMMANDS, MPE_LANES_MAX_DRAW_COMMANDS, MidiGrooveChordViewState,
    MpeCurveMode, MpeLaneKind, QuantizeGridKind, groove_offset_for_step, lookup_active_segment,
    normalize_legacy_tick, pitch_class_allowed,
};

fn is_token_color(color: Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
}

#[test]
fn ppq_alignment_and_legacy_scaling() -> Result<(), GrooveChordUiError> {
    assert_eq!(AUTHORITATIVE_PPQ, 960);
    assert_eq!(normalize_legacy_tick(480, 480)?, 960);
    assert_eq!(normalize_legacy_tick(-240, 480)?, -480);
    assert_eq!(normalize_legacy_tick(960, 960)?, 960);
    assert_eq!(
        normalize_legacy_tick(100, 0),
        Err(GrooveChordUiError::UnsupportedLegacyPpq { actual: 0 })
    );
    Ok(())
}

#[test]
fn quantize_grid_steps_match_960_ppq() {
    assert_eq!(QuantizeGridKind::Quarter.step_ticks(), 960);
    assert_eq!(QuantizeGridKind::QuarterTriplet.step_ticks(), 640);
    assert_eq!(QuantizeGridKind::Eighth.step_ticks(), 480);
    assert_eq!(QuantizeGridKind::EighthTriplet.step_ticks(), 320);
    assert_eq!(QuantizeGridKind::Sixteenth.step_ticks(), 240);
    assert_eq!(QuantizeGridKind::SixteenthTriplet.step_ticks(), 160);
    assert_eq!(QuantizeGridKind::ThirtySecond.step_ticks(), 120);
    assert_eq!(QuantizeGridKind::ThirtySecondTriplet.step_ticks(), 80);
    assert_eq!(QuantizeGridKind::SixtyFourth.step_ticks(), 60);
    assert_eq!(QuantizeGridKind::SixtyFourthTriplet.step_ticks(), 40);
    assert!(QuantizeGridKind::SixteenthTriplet.is_triplet());
    assert!(!QuantizeGridKind::Sixteenth.is_triplet());
}

#[test]
fn chord_track_lookup_and_follow_constraints() {
    let state = MidiGrooveChordViewState::sample_default();
    let seg_opt = lookup_active_segment(&state.chord_segments, AUTHORITATIVE_PPQ * 5);
    assert!(seg_opt.is_some());
    if let Some(seg) = seg_opt {
        assert_eq!(seg.label, "Dm7");
        assert!(pitch_class_allowed(
            seg,
            62,
            FollowConstraintMode::ChordToneFollow
        ));
        assert!(!pitch_class_allowed(
            seg,
            61,
            FollowConstraintMode::SnapToScale
        ));
        assert!(pitch_class_allowed(
            seg,
            61,
            FollowConstraintMode::HighlightOnly
        ));
    }
    assert!(lookup_active_segment(&state.chord_segments, AUTHORITATIVE_PPQ * 99).is_none());
}

#[test]
fn groove_offsets_are_deterministic() {
    let a = groove_offset_for_step(42, 3, 58.0, 85.0, QuantizeGridKind::Sixteenth);
    let b = groove_offset_for_step(42, 3, 58.0, 85.0, QuantizeGridKind::Sixteenth);
    assert_eq!(a, b);
}

#[test]
fn compiled_mpe_lane_samples_without_allocation() {
    let mut lane = CompiledMpeLanePreview::flat(MpeLaneKind::PitchBend, MpeCurveMode::Linear);
    assert!((lane.sample_normalized(0.5) - 0.0).abs() < f32::EPSILON);
    lane.active = true;
    for i in 0..COMPILED_MPE_POINTS {
        lane.samples[i] = (i as f32) / ((COMPILED_MPE_POINTS - 1) as f32) * 12.0;
    }
    let mid = lane.sample_normalized(0.5);
    assert!((mid - 6.0).abs() < 0.01);
    assert!((lane.sample_normalized(f32::NAN) - 0.0).abs() < f32::EPSILON);
}

#[test]
fn copy_catalog_contains_non_empty_chinese_entries() {
    assert!(UI_COPY_CATALOG.len() >= 40);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
}

#[test]
fn renders_all_four_themes_within_budget_and_tokens_only() {
    let mut state = MidiGrooveChordViewState::sample_default();
    let viewport = GrooveChordViewport::default();
    for theme in DawThemeId::ALL {
        state.display_mode = GrooveGridDisplayMode::DualOverlay;
        let (cmds, stats) = render_midi_groove_chord_view(&state, viewport, theme);
        assert!(stats.main_commands <= MAIN_ROLL_MAX_DRAW_COMMANDS);
        assert!(stats.lane_commands <= MPE_LANES_MAX_DRAW_COMMANDS);
        assert!(stats.total_commands <= MIDI_GROOVE_CHORD_MAX_DRAW_COMMANDS);
        assert!(!stats.clamped);
        assert!(stats.visible_chords > 0);
        assert!(stats.visible_notes > 0);
        for cmd in &cmds {
            match cmd {
                Draw2dCommand::Rect { fill, stroke, .. }
                | Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                    assert!(is_token_color(*fill));
                    assert!(is_token_color(*stroke));
                }
                Draw2dCommand::Line { color, .. } => {
                    assert!(is_token_color(*color));
                }
                Draw2dCommand::Text { color, .. } => {
                    assert!(is_token_color(*color));
                }
                _ => {}
            }
        }
    }
}

#[test]
fn scale_folding_reduces_visible_rows() {
    let mut state = MidiGrooveChordViewState::sample_default();
    let viewport = GrooveChordViewport::default();
    let (_, stats_unfolded) = render_midi_groove_chord_view(&state, viewport, DawThemeId::Dark);
    state.fold_in_scale = true;
    let (_, stats_folded) = render_midi_groove_chord_view(&state, viewport, DawThemeId::Dark);
    assert!(stats_folded.visible_rows < stats_unfolded.visible_rows);
}
