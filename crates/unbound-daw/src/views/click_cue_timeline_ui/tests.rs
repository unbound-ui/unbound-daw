use std::collections::BTreeSet;

use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::DawThemeId;

use super::{
    BeatAccentLevel, ClickCueTimelineViewState, ClickSubdivisionKind, ClickTimelineSection,
    CountInIndicatorState, CueVoiceMarker, CueVoiceMarkerKind, DRAW2D_PRIMITIVE_BUDGET,
    UI_COPY_CATALOG, build_click_cue_timeline_primitives, lookup_copy,
};

fn is_token_color(color: Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
}

fn collect_token_raw_ids(primitives: &[Draw2dCommand]) -> BTreeSet<u16> {
    let mut ids = BTreeSet::new();
    let mut record = |color: Draw2dColor| {
        assert!(is_token_color(color));
        if let Draw2dColor::Token(token) = color {
            ids.insert(token.raw());
        }
    };
    for cmd in primitives {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                record(*fill);
                record(*stroke);
            }
            Draw2dCommand::Line { color, .. }
            | Draw2dCommand::Polyline { color, .. }
            | Draw2dCommand::Text { color, .. } => {
                record(*color);
            }
            _ => {
                assert!(false);
            }
        }
    }
    ids
}

#[test]
fn all_four_themes_render_with_token_colors_only() {
    let state = ClickCueTimelineViewState::default();
    let viewport = [0.0, 0.0, 1280.0, 320.0];
    let mut signatures = BTreeSet::new();

    for theme in DawThemeId::ALL {
        let primitives = build_click_cue_timeline_primitives(&state, theme, viewport);
        assert!(!primitives.is_empty());
        assert!(primitives.len() <= DRAW2D_PRIMITIVE_BUDGET);
        let token_set = collect_token_raw_ids(&primitives);
        assert!(!token_set.is_empty());
        let signature: Vec<u16> = token_set.into_iter().collect();
        signatures.insert(signature);
    }

    assert_eq!(signatures.len(), DawThemeId::ALL.len());
}

#[test]
fn primitive_budget_enforced_under_extreme_density() {
    let mut sections = Vec::new();
    let mut cue_markers = Vec::new();

    for idx in 0..64u32 {
        let start_bar = idx * 4 + 1;
        let mut drops = BTreeSet::new();
        drops.insert(start_bar + 1);
        drops.insert(start_bar + 2);
        sections.push(ClickTimelineSection {
            section_id: format!("sec-{idx}"),
            label_zh: format!("段落{}", idx + 1),
            start_bar,
            bar_count: 4,
            bpm: 90.0 + (idx as f32),
            time_sig_num: 4,
            time_sig_den: 4,
            subdivision: ClickSubdivisionKind::Sixteenth,
            accent_pattern: vec![
                BeatAccentLevel::Downbeat,
                BeatAccentLevel::Ghost,
                BeatAccentLevel::Primary,
                BeatAccentLevel::Normal,
            ],
            drop_click_bars: drops,
            count_in_bars: 2,
        });
        cue_markers.push(CueVoiceMarker {
            cue_id: format!("cue-a-{idx}"),
            bar: start_bar,
            beat: 0.0,
            pre_roll_beats: 2.0,
            kind: CueVoiceMarkerKind::SectionIntro,
            text_zh: format!("提示{}", idx + 1),
            duck_backing_db: -6.0,
        });
        cue_markers.push(CueVoiceMarker {
            cue_id: format!("cue-b-{idx}"),
            bar: start_bar + 2,
            beat: 2.0,
            pre_roll_beats: 1.0,
            kind: CueVoiceMarkerKind::TransitionWarning,
            text_zh: format!("转段{}", idx + 1),
            duck_backing_db: -4.0,
        });
    }

    let state = ClickCueTimelineViewState {
        song_title_zh: String::from("高密度压测曲目"),
        sections,
        cue_markers,
        playhead_bar: 12.25,
        visible_start_bar: 1.0,
        visible_bar_span: 256.0,
        is_playing: true,
        selected_section_id: Some(String::from("sec-2")),
        selected_cue_id: Some(String::from("cue-a-2")),
        count_in: CountInIndicatorState {
            active: true,
            total_bars: 4,
            current_bar: 2,
            current_beat: 4,
            beats_per_bar: 4,
        },
    };

    for theme in DawThemeId::ALL {
        let primitives =
            build_click_cue_timeline_primitives(&state, theme, [0.0, 0.0, 1920.0, 420.0]);
        assert!(!primitives.is_empty());
        assert!(primitives.len() <= DRAW2D_PRIMITIVE_BUDGET);
        let _ = collect_token_raw_ids(&primitives);
    }
}

#[test]
fn degenerate_and_non_finite_viewports_return_empty() {
    let state = ClickCueTimelineViewState::default();
    let bad_viewports = [
        [0.0, 0.0, 0.0, 300.0],
        [0.0, 0.0, 800.0, 0.0],
        [0.0, 0.0, -120.0, 300.0],
        [f32::NAN, 0.0, 800.0, 300.0],
        [0.0, f32::INFINITY, 800.0, 300.0],
        [0.0, 0.0, f32::NEG_INFINITY, 300.0],
    ];

    for vp in bad_viewports {
        let primitives = build_click_cue_timeline_primitives(&state, DawThemeId::Dark, vp);
        assert!(primitives.is_empty());
    }
}

#[test]
fn ui_copy_catalog_is_100_percent_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let mut keys = BTreeSet::new();

    for &(key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(keys.insert(key));
        assert!(!value.is_empty());
        assert_eq!(lookup_copy(key), value);

        let has_han = value
            .chars()
            .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch));
        assert!(has_han);

        let has_ascii_latin = value.chars().any(|ch| ch.is_ascii_alphabetic());
        assert!(!has_ascii_latin);

        let has_internal_marker = value.chars().any(|ch| matches!(ch, '#' | '/' | '\\'));
        assert!(!has_internal_marker);
    }

    assert_eq!(lookup_copy("click_cue.nonexistent"), "");
}

#[test]
fn drop_bar_stripes_cue_flags_and_count_in_render() {
    let mut base_state = ClickCueTimelineViewState::default();
    base_state.count_in.active = false;
    for sec in &mut base_state.sections {
        sec.drop_click_bars.clear();
    }
    base_state.cue_markers.clear();

    let base_prims = build_click_cue_timeline_primitives(
        &base_state,
        DawThemeId::WarmAnalog,
        [0.0, 0.0, 1280.0, 320.0],
    );
    let full_state = ClickCueTimelineViewState::default();
    let full_prims = build_click_cue_timeline_primitives(
        &full_state,
        DawThemeId::WarmAnalog,
        [0.0, 0.0, 1280.0, 320.0],
    );

    assert!(full_prims.len() > base_prims.len());
    assert!(full_prims.len() <= DRAW2D_PRIMITIVE_BUDGET);

    let count_lines = |list: &[Draw2dCommand]| {
        list.iter()
            .filter(|cmd| matches!(cmd, Draw2dCommand::Line { .. }))
            .count()
    };
    let count_circles = |list: &[Draw2dCommand]| {
        list.iter()
            .filter(|cmd| matches!(cmd, Draw2dCommand::Circle { .. }))
            .count()
    };

    assert!(count_lines(&full_prims) > count_lines(&base_prims));
    assert!(count_circles(&full_prims) > count_circles(&base_prims));
}
