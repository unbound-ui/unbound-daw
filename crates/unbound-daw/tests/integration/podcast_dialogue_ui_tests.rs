use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_daw::views::podcast_dialogue_ui::{
    MAX_DUCKING_DEPTH_DB, MAX_RENDERED_DUCKING_POINTS, MAX_RENDERED_SPEAKERS,
    MAX_RENDERED_TRIM_CANDIDATES, MAX_RENDERED_VAD_RIBBONS, MIN_DUCKING_DEPTH_DB,
    PODCAST_DIALOGUE_MAX_PRIMITIVES, PodcastDialogueAction, PodcastDialogueLayout,
    PodcastDialogueView, PodcastDialogueViewState, Point, UI_COPY_CATALOG, copy,
};
use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_ui::math::Rect;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

fn default_bounds() -> Rect {
    Rect::new(0.0, 0.0, 1280.0, 720.0)
}

fn rect_center(rect: Rect) -> Point {
    Point::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn assert_command_within_bounds(cmd: &Draw2dCommand, bounds: Rect) {
    let eps = 0.05_f32;
    let min_x = bounds.origin.x - eps;
    let min_y = bounds.origin.y - eps;
    let max_x = bounds.origin.x + bounds.size.x + eps;
    let max_y = bounds.origin.y + bounds.size.y + eps;

    match cmd {
        Draw2dCommand::RoundedRect { rect, .. } | Draw2dCommand::Rect { rect, .. } => {
            assert!(rect.origin.x.is_finite() && rect.origin.y.is_finite());
            assert!(rect.size.x.is_finite() && rect.size.y.is_finite());
            assert!(rect.origin.x >= min_x && rect.origin.y >= min_y);
            assert!(rect.origin.x + rect.size.x <= max_x);
            assert!(rect.origin.y + rect.size.y <= max_y);
        }
        Draw2dCommand::Line { start, end, .. } => {
            assert!(start.x.is_finite() && start.y.is_finite());
            assert!(end.x.is_finite() && end.y.is_finite());
            assert!(start.x >= min_x && start.x <= max_x);
            assert!(start.y >= min_y && start.y <= max_y);
            assert!(end.x >= min_x && end.x <= max_x);
            assert!(end.y >= min_y && end.y <= max_y);
        }
        Draw2dCommand::Polyline { points, .. } => {
            for pt in points {
                assert!(pt.x.is_finite() && pt.y.is_finite());
                assert!(pt.x >= min_x && pt.x <= max_x);
                assert!(pt.y >= min_y && pt.y <= max_y);
            }
        }
        Draw2dCommand::Circle { center, radius, .. } => {
            assert!(center.x.is_finite() && center.y.is_finite() && radius.is_finite());
            assert!(center.x >= min_x && center.x <= max_x);
            assert!(center.y >= min_y && center.y <= max_y);
        }
        Draw2dCommand::Text { bounds: tb, .. } => {
            assert!(tb.origin.x.is_finite() && tb.origin.y.is_finite());
            assert!(tb.size.x.is_finite() && tb.size.y.is_finite());
            assert!(tb.origin.x >= min_x && tb.origin.y >= min_y);
            assert!(tb.origin.x + tb.size.x <= max_x);
            assert!(tb.origin.y + tb.size.y <= max_y);
        }
        _ => {}
    }
}

#[test]
fn stress_fixture_respects_primitive_budget_across_all_four_themes() {
    let state = PodcastDialogueViewState::stress_fixture();
    let bounds = default_bounds();

    for theme in DawThemeId::ALL {
        let mut commands = Vec::new();
        let report = PodcastDialogueView::render(&state, bounds, theme, &mut commands);
        assert_eq!(report.theme, theme);
        assert_eq!(report.total_primitives, commands.len());
        assert!(report.total_primitives > 0);
        assert!(
            report.total_primitives <= PODCAST_DIALOGUE_MAX_PRIMITIVES,
            "theme {:?} exceeded budget: {} > {}",
            theme,
            report.total_primitives,
            PODCAST_DIALOGUE_MAX_PRIMITIVES
        );
        assert!(!report.budget_clamped);
        assert_eq!(report.rendered_speakers, MAX_RENDERED_SPEAKERS);
        assert_eq!(report.rendered_vad_ribbons, MAX_RENDERED_VAD_RIBBONS);
        assert_eq!(
            report.rendered_trim_candidates,
            MAX_RENDERED_TRIM_CANDIDATES
        );
        assert_eq!(report.rendered_ducking_points, MAX_RENDERED_DUCKING_POINTS);
    }
}

#[test]
fn all_four_themes_produce_distinct_background_colors() {
    let state = PodcastDialogueViewState::studio_showcase();
    let bounds = default_bounds();
    let mut bg_colors = BTreeSet::new();

    for theme in DawThemeId::ALL {
        let mut commands = Vec::new();
        let _report = PodcastDialogueView::render(&state, bounds, theme, &mut commands);
        let first_bg = commands.iter().find_map(|cmd| match cmd {
            Draw2dCommand::RoundedRect {
                fill: Draw2dColor::Rgba(rgba),
                ..
            } => Some(*rgba),
            _ => None,
        });
        assert!(first_bg.is_some());
        if let Some(rgba) = first_bg {
            bg_colors.insert(rgba);
        }
    }

    assert_eq!(bg_colors.len(), DawThemeId::ALL.len());
}

#[test]
fn all_draw_commands_stay_within_bounds_and_finite() {
    let state = PodcastDialogueViewState::stress_fixture();
    let bounds = Rect::new(24.0, 16.0, 1080.0, 620.0);

    for theme in DawThemeId::ALL {
        let mut commands = Vec::new();
        let _report = PodcastDialogueView::render(&state, bounds, theme, &mut commands);
        for cmd in &commands {
            assert_command_within_bounds(cmd, bounds);
        }
    }
}

#[test]
fn render_hides_trim_preview_when_disabled() {
    let mut state = PodcastDialogueViewState::studio_showcase();
    state.show_trim_preview = false;
    let mut commands = Vec::new();

    let report =
        PodcastDialogueView::render(&state, default_bounds(), DawThemeId::Dark, &mut commands);
    assert_eq!(report.rendered_trim_candidates, 0);
    assert_eq!(report.trim_preview_primitives, 0);
}

#[test]
fn render_hides_ducking_overlay_when_disabled() {
    let mut state = PodcastDialogueViewState::studio_showcase();
    state.show_ducking_overlay = false;
    let mut commands = Vec::new();

    let report = PodcastDialogueView::render(
        &state,
        default_bounds(),
        DawThemeId::WarmAnalog,
        &mut commands,
    );
    assert_eq!(report.rendered_ducking_points, 0);
    assert_eq!(report.ducking_overlay_primitives, 0);
}

#[test]
fn render_empty_state_shows_chinese_placeholder() {
    let state = PodcastDialogueViewState {
        speakers: Vec::new(),
        vad_ribbons: Vec::new(),
        trim_candidates: Vec::new(),
        ducking_envelope_points: Vec::new(),
        show_trim_preview: true,
        show_ducking_overlay: true,
        total_saved_ms: 0,
        playhead_ms: 0,
        viewport_duration_ms: 60_000,
    };

    let mut commands = Vec::new();
    let report =
        PodcastDialogueView::render(&state, default_bounds(), DawThemeId::Light, &mut commands);
    assert_eq!(report.rendered_speakers, 0);
    let has_placeholder = commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == copy::LABEL_EMPTY_SPEAKERS,
        _ => false,
    });
    assert!(has_placeholder);
}

#[test]
fn render_appends_to_existing_command_buffer_accurately() {
    let state = PodcastDialogueViewState::studio_showcase();
    let bounds = default_bounds();
    let mut commands = Vec::new();
    let first = PodcastDialogueView::render(&state, bounds, DawThemeId::Dark, &mut commands);
    let second =
        PodcastDialogueView::render(&state, bounds, DawThemeId::HighContrast, &mut commands);

    assert_eq!(
        commands.len(),
        first.total_primitives + second.total_primitives
    );
    assert!(first.total_primitives <= PODCAST_DIALOGUE_MAX_PRIMITIVES);
    assert!(second.total_primitives <= PODCAST_DIALOGUE_MAX_PRIMITIVES);
}

#[test]
fn hit_test_selects_each_speaker_track_header() {
    let state = PodcastDialogueViewState::studio_showcase();
    let bounds = default_bounds();
    let layout = PodcastDialogueLayout::compute(&state, bounds);

    for (idx, speaker) in state.speakers.iter().enumerate() {
        let pt = rect_center(layout.speaker_header_rect(idx));
        let action = PodcastDialogueView::hit_test(&state, bounds, pt);
        assert_eq!(
            action,
            Some(PodcastDialogueAction::SelectSpeakerTrack {
                track_id: speaker.track_id.clone(),
            })
        );
    }
}

#[test]
fn hit_test_toggles_trim_candidate_exempt_and_recomputes_saved_time() {
    let mut state = PodcastDialogueViewState::studio_showcase();
    let bounds = default_bounds();
    let layout = PodcastDialogueLayout::compute(&state, bounds);
    let initial_saved = state.effective_saved_ms();

    let first_candidate = &state.trim_candidates[0];
    let candidate_rect = layout.trim_candidate_rect(
        first_candidate.start_ms,
        first_candidate.end_ms,
        state.safe_viewport_duration_ms(),
    );
    let action = PodcastDialogueView::hit_test(&state, bounds, rect_center(candidate_rect));
    assert_eq!(
        action,
        Some(PodcastDialogueAction::ToggleTrimCandidateExempt { index: 0 })
    );

    if let Some(act) = action {
        state.apply_action(&act);
    }
    assert!(state.trim_candidates[0].exempt);
    assert_eq!(
        state.effective_saved_ms(),
        initial_saved - state.trim_candidates[0].saved_ms
    );
}

#[test]
fn hit_test_apply_and_undo_silence_trim_buttons() {
    let mut state = PodcastDialogueViewState::studio_showcase();
    let bounds = default_bounds();
    let layout = PodcastDialogueLayout::compute(&state, bounds);

    let apply_act =
        PodcastDialogueView::hit_test(&state, bounds, rect_center(layout.apply_trim_button));
    assert_eq!(
        apply_act,
        Some(PodcastDialogueAction::ApplyOneClickSilenceTrim)
    );

    let undo_act =
        PodcastDialogueView::hit_test(&state, bounds, rect_center(layout.undo_trim_button));
    assert_eq!(
        undo_act,
        Some(PodcastDialogueAction::UndoSilenceTrimPreview)
    );

    state.apply_action(&PodcastDialogueAction::UndoSilenceTrimPreview);
    assert!(!state.show_trim_preview);
    state.apply_action(&PodcastDialogueAction::ApplyOneClickSilenceTrim);
    assert!(state.show_trim_preview);
}

#[test]
fn hit_test_ducking_depth_slider_maps_linearly_to_db_range() {
    let state = PodcastDialogueViewState::studio_showcase();
    let bounds = default_bounds();
    let layout = PodcastDialogueLayout::compute(&state, bounds);
    let mid_y = layout.ducking_slider.origin.y + layout.ducking_slider.size.y * 0.5;

    let left = PodcastDialogueView::hit_test(
        &state,
        bounds,
        Point::new(layout.ducking_slider.origin.x + 1.0, mid_y),
    );
    let center = PodcastDialogueView::hit_test(&state, bounds, rect_center(layout.ducking_slider));
    let right = PodcastDialogueView::hit_test(
        &state,
        bounds,
        Point::new(
            layout.ducking_slider.origin.x + layout.ducking_slider.size.x - 1.0,
            mid_y,
        ),
    );

    let extract_db = |act: Option<PodcastDialogueAction>| match act {
        Some(PodcastDialogueAction::UpdateDuckingDepthDb { depth_db }) => depth_db,
        _ => 0.0,
    };
    let d_left = extract_db(left);
    let d_center = extract_db(center);
    let d_right = extract_db(right);

    assert!(d_left >= MIN_DUCKING_DEPTH_DB && d_left < d_center);
    assert!(d_center < d_right && d_right <= MAX_DUCKING_DEPTH_DB);
}

#[test]
fn hit_test_ruler_and_timeline_seek_playhead() {
    let mut state = PodcastDialogueViewState::studio_showcase();
    let bounds = default_bounds();
    let layout = PodcastDialogueLayout::compute(&state, bounds);

    let ruler_mid = rect_center(layout.ruler);
    let ruler_act = PodcastDialogueView::hit_test(&state, bounds, ruler_mid);
    match ruler_act {
        Some(PodcastDialogueAction::SeekPlayheadMs { position_ms }) => {
            let expected = state.safe_viewport_duration_ms() / 2;
            let diff = position_ms.abs_diff(expected);
            assert!(diff <= 200);
            state.apply_action(&PodcastDialogueAction::SeekPlayheadMs { position_ms });
            assert_eq!(state.playhead_ms, position_ms);
        }
        other => panic!("expected SeekPlayheadMs, got {other:?}"),
    }
}

#[test]
fn hit_test_outside_bounds_and_non_finite_points_return_none() {
    let state = PodcastDialogueViewState::studio_showcase();
    let bounds = Rect::new(100.0, 50.0, 960.0, 540.0);

    assert_eq!(
        PodcastDialogueView::hit_test(&state, bounds, Point::new(10.0, 10.0)),
        None
    );
    assert_eq!(
        PodcastDialogueView::hit_test(&state, bounds, Point::new(1200.0, 300.0)),
        None
    );
    assert_eq!(
        PodcastDialogueView::hit_test(&state, bounds, Point::new(f32::NAN, 120.0)),
        None
    );
    assert_eq!(
        PodcastDialogueView::hit_test(&state, bounds, Point::new(200.0, f32::INFINITY)),
        None
    );
}

#[test]
fn hit_test_trim_interval_falls_through_to_seek_when_preview_hidden() {
    let mut state = PodcastDialogueViewState::studio_showcase();
    state.show_trim_preview = false;
    let bounds = default_bounds();
    let layout = PodcastDialogueLayout::compute(&state, bounds);

    let first_candidate = &state.trim_candidates[0];
    let rect = layout.trim_candidate_rect(
        first_candidate.start_ms,
        first_candidate.end_ms,
        state.safe_viewport_duration_ms(),
    );
    let act = PodcastDialogueView::hit_test(&state, bounds, rect_center(rect));
    assert!(matches!(
        act,
        Some(PodcastDialogueAction::SeekPlayheadMs { .. })
    ));
}

#[test]
fn simplified_chinese_copy_catalog_and_zero_jargon_audit() {
    let forbidden_terms = [
        "TODO",
        "FIXME",
        "ADR-",
        "PODCAST-W",
        "Draw2d",
        "ViewModel",
        "Struct",
        "HashMap",
        "unwrap",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        for bad in forbidden_terms {
            assert!(!entry.contains(bad), "unexpected jargon {bad} in {entry}");
        }
    }

    let state = PodcastDialogueViewState::studio_showcase();
    let mut commands = Vec::new();
    let _report =
        PodcastDialogueView::render(&state, default_bounds(), DawThemeId::Dark, &mut commands);
    let rendered_texts: Vec<String> = commands
        .into_iter()
        .filter_map(|cmd| match cmd {
            Draw2dCommand::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect();

    assert!(
        rendered_texts
            .iter()
            .any(|t| t.contains("多说话人对白编辑台"))
    );
    assert!(
        rendered_texts
            .iter()
            .any(|t| t.contains("一键预览静音裁剪"))
    );
    assert!(
        rendered_texts
            .iter()
            .any(|t| t.contains("背景配乐避让曲线"))
    );
    assert!(rendered_texts.iter().any(|t| t.contains("预计精简时长")));
    assert!(rendered_texts.iter().any(|t| t.contains("主持人")));
    assert!(rendered_texts.iter().any(|t| t.contains("嘉宾")));
}

#[test]
fn source_files_contain_zero_hardcoded_rgba_comments_unsafe_or_hash_collections() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let module_dir = manifest_dir.join("src/views/podcast_dialogue_ui");
    let files = ["mod.rs", "state.rs", "copy.rs", "render.rs", "hit_test.rs"];

    let line_comment = format!("{}{}", "/", "/");
    let block_comment = format!("{}{}", "/", "*");
    let hardcoded_rgba = format!("{}{}", "Draw2dColor::", "Rgba");
    let hash_map_tok = format!("{}{}", "Hash", "Map");
    let hash_set_tok = format!("{}{}", "Hash", "Set");
    let unsafe_tok = format!("{}{}", "un", "safe");
    let unwrap_tok = format!("{}{}", ".un", "wrap(");
    let expect_tok = format!("{}{}", ".ex", "pect(");
    let panic_tok = format!("{}{}", "pan", "ic!(");

    for name in files {
        let path = module_dir.join(name);
        let content = fs::read_to_string(&path).expect("module file must exist");
        assert!(!content.contains(&line_comment), "found comment in {name}");
        assert!(
            !content.contains(&block_comment),
            "found block comment in {name}"
        );
        assert!(
            !content.contains(&hardcoded_rgba),
            "found hardcoded rgba in {name}"
        );
        assert!(!content.contains(&hash_map_tok), "found HashMap in {name}");
        assert!(!content.contains(&hash_set_tok), "found HashSet in {name}");
        assert!(!content.contains(&unsafe_tok), "found unsafe in {name}");
        assert!(!content.contains(&unwrap_tok), "found unwrap in {name}");
        assert!(!content.contains(&expect_tok), "found expect in {name}");
        assert!(!content.contains(&panic_tok), "found panic! in {name}");
    }
}
