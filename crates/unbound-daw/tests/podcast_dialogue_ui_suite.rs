use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_daw::views::podcast_dialogue_ui::{
    DEFAULT_VIEWPORT_DURATION_MS, DuckingPointVm, MAX_DUCKING_DEPTH_DB,
    MAX_RENDERED_DUCKING_POINTS, MAX_RENDERED_SPEAKERS, MAX_RENDERED_TRIM_CANDIDATES,
    MAX_RENDERED_VAD_RIBBONS, MIN_DUCKING_DEPTH_DB, PODCAST_DIALOGUE_MAX_PRIMITIVES,
    PodcastDialogueAction, PodcastDialogueLayout, PodcastDialogueView, PodcastDialogueViewState,
    Point, SpeakerLaneVm, SpeakerRoleKind, TrimPreviewIntervalVm, UI_COPY_CATALOG,
    VoiceActivityRibbonVm, copy, format_duration_ms_zh, format_gain_db_zh, format_ruler_time_ms,
    format_saved_summary_zh, rect_contains_point,
};
use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

fn standard_bounds() -> Rect {
    Rect::new(0.0, 0.0, 1280.0, 720.0)
}

fn rect_center(rect: Rect) -> Point {
    Point::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn empty_state(viewport_duration_ms: u64) -> PodcastDialogueViewState {
    PodcastDialogueViewState {
        speakers: Vec::new(),
        vad_ribbons: Vec::new(),
        trim_candidates: Vec::new(),
        ducking_envelope_points: Vec::new(),
        show_trim_preview: true,
        show_ducking_overlay: true,
        total_saved_ms: 0,
        playhead_ms: 0,
        viewport_duration_ms,
    }
}

fn make_speaker(idx: usize, role: SpeakerRoleKind, name: &str) -> SpeakerLaneVm {
    SpeakerLaneVm {
        track_id: format!("trk_{idx}"),
        display_name: name.to_string(),
        role,
        color_slot: (idx % 8) as u8,
        selected: idx == 0,
        dugan_gain_db: -(idx as f64) * 1.2,
        level_dbfs: -18.0 - (idx as f64),
        speaking_active: idx % 2 == 0,
    }
}

fn assert_command_finite_and_within_bounds(cmd: &Draw2dCommand, bounds: Rect) {
    let eps = 0.05_f32;
    let min_x = bounds.origin.x - eps;
    let min_y = bounds.origin.y - eps;
    let max_x = bounds.origin.x + bounds.size.x + eps;
    let max_y = bounds.origin.y + bounds.size.y + eps;

    match cmd {
        Draw2dCommand::RoundedRect { rect, radii, .. } => {
            assert!(rect.origin.x.is_finite() && rect.origin.y.is_finite());
            assert!(rect.size.x.is_finite() && rect.size.y.is_finite());
            assert!(radii.iter().all(|r| r.is_finite()));
            assert!(rect.origin.x >= min_x && rect.origin.y >= min_y);
            assert!(rect.origin.x + rect.size.x <= max_x);
            assert!(rect.origin.y + rect.size.y <= max_y);
        }
        Draw2dCommand::Rect { rect, .. } => {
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

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn four_themes_stress_fixture_stays_within_budget_and_distinct() {
    let state = PodcastDialogueViewState::stress_fixture();
    let bounds = standard_bounds();
    let mut canvas_colors = BTreeSet::new();
    let mut accent_colors = BTreeSet::new();

    assert_eq!(DawThemeId::ALL.len(), 4);

    for theme in DawThemeId::ALL {
        let mut commands = Vec::new();
        let report = PodcastDialogueView::render(&state, bounds, theme, &mut commands);

        assert_eq!(report.theme, theme);
        assert_eq!(report.total_primitives, commands.len());
        assert!(report.total_primitives > 0);
        assert!(report.total_primitives <= PODCAST_DIALOGUE_MAX_PRIMITIVES);
        assert!(!report.budget_clamped);
        assert_eq!(report.rendered_speakers, MAX_RENDERED_SPEAKERS);
        assert_eq!(report.rendered_vad_ribbons, MAX_RENDERED_VAD_RIBBONS);
        assert_eq!(
            report.rendered_trim_candidates,
            MAX_RENDERED_TRIM_CANDIDATES
        );
        assert_eq!(report.rendered_ducking_points, MAX_RENDERED_DUCKING_POINTS);

        for cmd in &commands {
            assert_command_finite_and_within_bounds(cmd, bounds);
        }

        if let Some(Draw2dCommand::RoundedRect { fill, .. }) = commands.first() {
            canvas_colors.insert(format!("{fill:?}"));
        }
        if let Some(Draw2dCommand::Polyline { color, .. }) = commands
            .iter()
            .find(|cmd| matches!(cmd, Draw2dCommand::Polyline { .. }))
        {
            accent_colors.insert(format!("{color:?}"));
        }
    }

    assert_eq!(canvas_colors.len(), DawThemeId::ALL.len());
    assert!(accent_colors.len() >= 2);
}

#[test]
fn oversized_stress_collections_clamp_to_max_rendered_limits() {
    let roles = [
        SpeakerRoleKind::Host,
        SpeakerRoleKind::CoHost,
        SpeakerRoleKind::Guest,
        SpeakerRoleKind::Narrator,
        SpeakerRoleKind::MusicBed,
        SpeakerRoleKind::Sfx,
    ];
    let speakers: Vec<SpeakerLaneVm> = (0..12)
        .map(|i| make_speaker(i, roles[i % roles.len()], "发言轨道"))
        .collect();
    let vad_ribbons: Vec<VoiceActivityRibbonVm> = (0..96)
        .map(|i| VoiceActivityRibbonVm {
            speaker_index: i % MAX_RENDERED_SPEAKERS,
            start_ms: (i as u64) * 1_500,
            end_ms: (i as u64) * 1_500 + 1_100,
            confidence: 0.85,
            peak_dbfs: -16.0,
        })
        .collect();
    let trim_candidates: Vec<TrimPreviewIntervalVm> = (0..48)
        .map(|i| TrimPreviewIntervalVm {
            start_ms: (i as u64) * 3_000,
            end_ms: (i as u64) * 3_000 + 900,
            saved_ms: 800,
            exempt: i % 4 == 0,
            mean_energy_dbfs: -58.0,
        })
        .collect();
    let ducking_envelope_points: Vec<DuckingPointVm> = (0..200)
        .map(|i| DuckingPointVm {
            time_ms: (i as u64) * 900,
            total_duck_db: -((i % 18) as f64),
            voice_band_duck_db: -((i % 22) as f64),
        })
        .collect();

    let state = PodcastDialogueViewState {
        speakers,
        vad_ribbons,
        trim_candidates,
        ducking_envelope_points,
        show_trim_preview: true,
        show_ducking_overlay: true,
        total_saved_ms: 0,
        playhead_ms: 45_000,
        viewport_duration_ms: 180_000,
    };

    for theme in DawThemeId::ALL {
        let mut commands = Vec::new();
        let report = PodcastDialogueView::render(&state, standard_bounds(), theme, &mut commands);
        assert_eq!(report.rendered_speakers, MAX_RENDERED_SPEAKERS);
        assert_eq!(report.rendered_vad_ribbons, MAX_RENDERED_VAD_RIBBONS);
        assert_eq!(
            report.rendered_trim_candidates,
            MAX_RENDERED_TRIM_CANDIDATES
        );
        assert_eq!(report.rendered_ducking_points, MAX_RENDERED_DUCKING_POINTS);
        assert!(report.total_primitives <= PODCAST_DIALOGUE_MAX_PRIMITIVES);
        assert_eq!(report.total_primitives, commands.len());
    }
}

#[test]
fn extreme_and_non_finite_bounds_render_safely() {
    let state = PodcastDialogueViewState::studio_showcase();
    let cases = [
        Rect::new(0.0, 0.0, 120.0, 80.0),
        Rect::new(40.0, 24.0, 360.0, 260.0),
        Rect::new(f32::NAN, f32::INFINITY, f32::NAN, f32::NEG_INFINITY),
    ];

    for raw_bounds in cases {
        let layout = PodcastDialogueLayout::compute(&state, raw_bounds);
        assert!(layout.root.size.x >= 360.0);
        assert!(layout.root.size.y >= 260.0);

        let mut commands = Vec::new();
        let report =
            PodcastDialogueView::render(&state, raw_bounds, DawThemeId::WarmAnalog, &mut commands);
        assert!(report.total_primitives > 0);
        assert!(report.total_primitives <= PODCAST_DIALOGUE_MAX_PRIMITIVES);
        for cmd in &commands {
            assert_command_finite_and_within_bounds(cmd, layout.root);
        }
    }
}

#[test]
fn vad_ribbon_boundaries_skip_invalid_speakers_and_sanitize_metrics() {
    let speakers = vec![
        make_speaker(0, SpeakerRoleKind::Host, "林岚"),
        make_speaker(1, SpeakerRoleKind::Guest, "周明"),
    ];
    let vad_ribbons = vec![
        VoiceActivityRibbonVm {
            speaker_index: 2,
            start_ms: 1_000,
            end_ms: 4_000,
            confidence: 0.9,
            peak_dbfs: -15.0,
        },
        VoiceActivityRibbonVm {
            speaker_index: 0,
            start_ms: 15_000,
            end_ms: 5_000,
            confidence: f32::NAN,
            peak_dbfs: f32::INFINITY,
        },
        VoiceActivityRibbonVm {
            speaker_index: 1,
            start_ms: 95_000,
            end_ms: 180_000,
            confidence: 5.0,
            peak_dbfs: -12.0,
        },
        VoiceActivityRibbonVm {
            speaker_index: 0,
            start_ms: 30_000,
            end_ms: 30_000,
            confidence: -2.0,
            peak_dbfs: -40.0,
        },
    ];

    let state = PodcastDialogueViewState {
        speakers,
        vad_ribbons,
        trim_candidates: Vec::new(),
        ducking_envelope_points: Vec::new(),
        show_trim_preview: false,
        show_ducking_overlay: false,
        total_saved_ms: 0,
        playhead_ms: 10_000,
        viewport_duration_ms: DEFAULT_VIEWPORT_DURATION_MS,
    };

    let bounds = standard_bounds();
    let mut commands = Vec::new();
    let report = PodcastDialogueView::render(&state, bounds, DawThemeId::Dark, &mut commands);

    assert_eq!(report.rendered_speakers, 2);
    assert_eq!(report.rendered_vad_ribbons, 3);
    assert_eq!(report.trim_preview_primitives, 0);
    assert_eq!(report.ducking_overlay_primitives, 0);
    for cmd in &commands {
        assert_command_finite_and_within_bounds(cmd, bounds);
    }

    let empty = PodcastDialogueViewState {
        vad_ribbons: state.vad_ribbons.clone(),
        ..empty_state(60_000)
    };
    let mut empty_cmds = Vec::new();
    let empty_report =
        PodcastDialogueView::render(&empty, bounds, DawThemeId::Light, &mut empty_cmds);
    assert_eq!(empty_report.rendered_speakers, 0);
    assert_eq!(empty_report.rendered_vad_ribbons, 0);
    assert_eq!(empty_report.vad_ribbon_primitives, 0);
    assert!(empty_cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == copy::LABEL_EMPTY_SPEAKERS,
        _ => false,
    }));
}

#[test]
fn trim_candidate_boundaries_exempt_toggles_and_saturation() {
    let mut state = PodcastDialogueViewState {
        speakers: vec![make_speaker(0, SpeakerRoleKind::Host, "主讲")],
        vad_ribbons: Vec::new(),
        trim_candidates: vec![
            TrimPreviewIntervalVm {
                start_ms: 12_000,
                end_ms: 12_000,
                saved_ms: 1_500,
                exempt: false,
                mean_energy_dbfs: -55.0,
            },
            TrimPreviewIntervalVm {
                start_ms: 40_000,
                end_ms: 25_000,
                saved_ms: 2_200,
                exempt: false,
                mean_energy_dbfs: -60.0,
            },
            TrimPreviewIntervalVm {
                start_ms: 118_000,
                end_ms: 150_000,
                saved_ms: u64::MAX,
                exempt: false,
                mean_energy_dbfs: -57.0,
            },
        ],
        ducking_envelope_points: Vec::new(),
        show_trim_preview: true,
        show_ducking_overlay: true,
        total_saved_ms: 0,
        playhead_ms: 0,
        viewport_duration_ms: DEFAULT_VIEWPORT_DURATION_MS,
    };

    state.recompute_total_saved_ms();
    assert_eq!(state.total_saved_ms, u64::MAX);
    assert_eq!(state.effective_saved_ms(), u64::MAX);

    let bounds = standard_bounds();
    let layout = PodcastDialogueLayout::compute(&state, bounds);
    for cand in &state.trim_candidates {
        let r = layout.trim_candidate_rect(
            cand.start_ms,
            cand.end_ms,
            state.safe_viewport_duration_ms(),
        );
        assert!(r.size.x >= 6.0);
        assert!(r.origin.x >= layout.timeline_lanes.origin.x);
        assert!(
            r.origin.x + r.size.x
                <= layout.timeline_lanes.origin.x + layout.timeline_lanes.size.x + 0.05
        );
    }

    let mut commands = Vec::new();
    let report =
        PodcastDialogueView::render(&state, bounds, DawThemeId::HighContrast, &mut commands);
    assert_eq!(report.rendered_trim_candidates, 3);
    for cmd in &commands {
        assert_command_finite_and_within_bounds(cmd, bounds);
    }

    state.apply_action(&PodcastDialogueAction::ToggleTrimCandidateExempt { index: 99 });
    assert_eq!(state.effective_saved_ms(), u64::MAX);

    state.apply_action(&PodcastDialogueAction::ToggleTrimCandidateExempt { index: 2 });
    assert_eq!(state.effective_saved_ms(), 3_700);

    state.apply_action(&PodcastDialogueAction::UndoSilenceTrimPreview);
    assert!(!state.show_trim_preview);
    assert!(state.trim_candidates[2].exempt);

    let mut hidden_cmds = Vec::new();
    let hidden_report =
        PodcastDialogueView::render(&state, bounds, DawThemeId::Dark, &mut hidden_cmds);
    assert_eq!(hidden_report.rendered_trim_candidates, 0);
    assert_eq!(hidden_report.trim_preview_primitives, 0);

    let first_rect = layout.trim_candidate_rect(
        state.trim_candidates[0].start_ms,
        state.trim_candidates[0].end_ms,
        state.safe_viewport_duration_ms(),
    );
    let act_hidden = PodcastDialogueView::hit_test(&state, bounds, rect_center(first_rect));
    assert!(matches!(
        act_hidden,
        Some(PodcastDialogueAction::SeekPlayheadMs { .. })
    ));

    state.apply_action(&PodcastDialogueAction::ApplyOneClickSilenceTrim);
    assert!(state.show_trim_preview);
    assert!(state.trim_candidates[2].exempt);
    assert_eq!(state.effective_saved_ms(), 3_700);

    let act_visible = PodcastDialogueView::hit_test(&state, bounds, rect_center(first_rect));
    assert_eq!(
        act_visible,
        Some(PodcastDialogueAction::ToggleTrimCandidateExempt { index: 0 })
    );

    state.apply_action(&PodcastDialogueAction::ToggleTrimCandidateExempt { index: 0 });
    state.apply_action(&PodcastDialogueAction::ToggleTrimCandidateExempt { index: 1 });
    assert_eq!(state.effective_saved_ms(), 0);

    let mut fallback_state = empty_state(60_000);
    fallback_state.total_saved_ms = 4_200;
    assert_eq!(fallback_state.effective_saved_ms(), 4_200);
}

#[test]
fn ducking_envelope_and_action_clamping_boundaries() {
    let bounds = standard_bounds();

    let mut single_point_state = empty_state(60_000);
    single_point_state
        .speakers
        .push(make_speaker(0, SpeakerRoleKind::Host, "主讲"));
    single_point_state
        .ducking_envelope_points
        .push(DuckingPointVm {
            time_ms: 15_000,
            total_duck_db: f64::NAN,
            voice_band_duck_db: f64::INFINITY,
        });
    let mut single_cmds = Vec::new();
    let single_report = PodcastDialogueView::render(
        &single_point_state,
        bounds,
        DawThemeId::Dark,
        &mut single_cmds,
    );
    assert_eq!(single_report.rendered_ducking_points, 1);
    assert!(
        !single_cmds
            .iter()
            .any(|c| matches!(c, Draw2dCommand::Polyline { .. }))
    );
    assert!(
        single_cmds
            .iter()
            .filter(|c| matches!(c, Draw2dCommand::Circle { .. }))
            .count()
            >= 2
    );
    for cmd in &single_cmds {
        assert_command_finite_and_within_bounds(cmd, bounds);
    }

    let mut extreme_state = empty_state(0);
    assert_eq!(extreme_state.safe_viewport_duration_ms(), 1_000);
    extreme_state
        .speakers
        .push(make_speaker(0, SpeakerRoleKind::Host, "主讲"));
    extreme_state.ducking_envelope_points = vec![
        DuckingPointVm {
            time_ms: 0,
            total_duck_db: -100.0,
            voice_band_duck_db: 50.0,
        },
        DuckingPointVm {
            time_ms: 5_000,
            total_duck_db: -12.0,
            voice_band_duck_db: -18.0,
        },
    ];
    extreme_state.apply_action(&PodcastDialogueAction::SeekPlayheadMs {
        position_ms: 99_999,
    });
    assert_eq!(extreme_state.playhead_ms, 1_000);

    extreme_state.apply_action(&PodcastDialogueAction::UpdateDuckingDepthDb { depth_db: -100.0 });
    assert_eq!(
        extreme_state.inferred_ducking_depth_db(),
        MIN_DUCKING_DEPTH_DB
    );

    extreme_state.apply_action(&PodcastDialogueAction::UpdateDuckingDepthDb { depth_db: 0.0 });
    let raised_depth = extreme_state.inferred_ducking_depth_db();
    assert!(raised_depth > MIN_DUCKING_DEPTH_DB && raised_depth <= MAX_DUCKING_DEPTH_DB);

    extreme_state.apply_action(&PodcastDialogueAction::UpdateDuckingDepthDb { depth_db: f64::NAN });
    for pt in &extreme_state.ducking_envelope_points {
        assert!(
            pt.total_duck_db.is_finite() && pt.total_duck_db >= -36.0 && pt.total_duck_db <= 0.0
        );
        assert!(
            pt.voice_band_duck_db.is_finite()
                && pt.voice_band_duck_db >= -36.0
                && pt.voice_band_duck_db <= 0.0
        );
    }

    extreme_state.apply_action(&PodcastDialogueAction::SelectSpeakerTrack {
        track_id: "nonexistent".to_string(),
    });
    assert!(extreme_state.speakers.iter().all(|s| !s.selected));

    assert!(!rect_contains_point(Rect::ZERO, Point::new(0.0, 0.0)));
    assert!(!rect_contains_point(bounds, Point::new(f32::NAN, 10.0)));
}

#[test]
fn chinese_copy_catalog_and_formatters_prevent_leaks() {
    let hash_map_tok = format!("{}{}", "Hash", "Map");
    let hash_set_tok = format!("{}{}", "Hash", "Set");
    let disallowed_u_tok = format!("{}{}", "un", "safe");
    let unwrap_tok = format!("{}{}", "un", "wrap");
    let expect_tok = format!("{}{}", "ex", "pect");
    let panic_tok = format!("{}{}", "pan", "ic");
    let forbidden = [
        "TODO",
        "FIXME",
        "ADR-",
        "PODCAST-W",
        "Draw2d",
        "ViewModel",
        "Struct",
        hash_map_tok.as_str(),
        hash_set_tok.as_str(),
        unwrap_tok.as_str(),
        expect_tok.as_str(),
        panic_tok.as_str(),
        disallowed_u_tok.as_str(),
        "NULL",
        "NaN",
        "Inf",
        "stub",
        "mock",
        "placeholder",
        "LOREM",
    ];

    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(contains_cjk(entry));
        for bad in forbidden {
            assert!(!entry.contains(bad), "unexpected token {bad} in {entry}");
        }
    }

    let roles = [
        SpeakerRoleKind::Host,
        SpeakerRoleKind::CoHost,
        SpeakerRoleKind::Guest,
        SpeakerRoleKind::Narrator,
        SpeakerRoleKind::MusicBed,
        SpeakerRoleKind::Sfx,
    ];
    for role in roles {
        let label = role.label_zh();
        assert!(contains_cjk(label));
        assert!(label.chars().all(|c| !c.is_ascii_alphabetic()));
    }

    assert_eq!(format_duration_ms_zh(0), "0.0秒");
    assert_eq!(format_duration_ms_zh(2_500), "2.5秒");
    assert_eq!(format_duration_ms_zh(125_400), "2分5.4秒");
    assert_eq!(format_ruler_time_ms(0), "00:00");
    assert_eq!(format_ruler_time_ms(65_000), "01:05");
    assert_eq!(format_gain_db_zh(3.24), "+3.2分贝");
    assert_eq!(format_gain_db_zh(0.0), "0.0分贝");
    assert_eq!(format_gain_db_zh(-6.5), "-6.5分贝");
    assert_eq!(format_gain_db_zh(f64::NAN), "0.0分贝");
    assert_eq!(format_gain_db_zh(f64::INFINITY), "0.0分贝");
    assert_eq!(format_gain_db_zh(f64::NEG_INFINITY), "0.0分贝");
    assert!(format_saved_summary_zh(7_800).contains("预计精简时长"));
    assert!(format_saved_summary_zh(7_800).contains("7.8秒"));
}

#[test]
fn rendered_text_across_all_modes_has_zero_jargon_or_id_leaks() {
    let hash_map_tok = format!("{}{}", "Hash", "Map");
    let hash_set_tok = format!("{}{}", "Hash", "Set");
    let unwrap_tok = format!("{}{}", "un", "wrap");
    let leak_tokens = [
        "TODO",
        "FIXME",
        "ADR-",
        "PODCAST-W",
        "Draw2d",
        "ViewModel",
        "Struct",
        hash_map_tok.as_str(),
        hash_set_tok.as_str(),
        unwrap_tok.as_str(),
        "NaN",
        "inf",
        "null",
        "spk_",
        "speaker_",
        "trk_",
    ];

    let mut trim_hidden = PodcastDialogueViewState::studio_showcase();
    trim_hidden.show_trim_preview = false;
    let mut duck_hidden = PodcastDialogueViewState::studio_showcase();
    duck_hidden.show_ducking_overlay = false;

    let states = [
        PodcastDialogueViewState::studio_showcase(),
        PodcastDialogueViewState::stress_fixture(),
        empty_state(60_000),
        trim_hidden,
        duck_hidden,
    ];

    for state in &states {
        for theme in DawThemeId::ALL {
            let mut commands = Vec::new();
            let _report =
                PodcastDialogueView::render(state, standard_bounds(), theme, &mut commands);
            for cmd in commands {
                if let Draw2dCommand::Text { text, .. } = cmd {
                    assert!(!text.trim().is_empty());
                    for leak in leak_tokens {
                        assert!(!text.contains(leak), "leaked {leak} in {text}");
                    }
                }
            }
        }
    }
}

#[test]
fn target_module_and_suite_respect_static_redlines() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let line_comment = format!("{}{}", "/", "/");
    let block_comment = format!("{}{}", "/", "*");
    let hardcoded_rgba = format!("{}{}", "Draw2dColor::", "Rgba");
    let hash_map_tok = format!("{}{}", "Hash", "Map");
    let hash_set_tok = format!("{}{}", "Hash", "Set");
    let disallowed_u_tok = format!("{}{}", "un", "safe");
    let disallowed_e_tok = format!("{}{}", "ex", "tern");
    let unwrap_tok = format!("{}{}", ".un", "wrap(");
    let expect_tok = format!("{}{}", ".ex", "pect(");
    let panic_tok = format!("{}{}", "pan", "ic!(");

    let files = [
        manifest_dir.join("src/views/podcast_dialogue_ui/mod.rs"),
        manifest_dir.join("src/views/podcast_dialogue_ui/state.rs"),
        manifest_dir.join("src/views/podcast_dialogue_ui/copy.rs"),
        manifest_dir.join("src/views/podcast_dialogue_ui/render.rs"),
        manifest_dir.join("src/views/podcast_dialogue_ui/hit_test.rs"),
        manifest_dir.join("tests/podcast_dialogue_ui_suite.rs"),
    ];

    for path in files {
        let name = path.display().to_string();
        let read_result = fs::read_to_string(&path);
        assert!(read_result.is_ok(), "missing file {name}");
        if let Ok(content) = read_result {
            assert!(!content.contains(&line_comment), "line comment in {name}");
            assert!(!content.contains(&block_comment), "block comment in {name}");
            assert!(!content.contains(&hardcoded_rgba), "rgba literal in {name}");
            assert!(!content.contains(&hash_map_tok), "hash map in {name}");
            assert!(!content.contains(&hash_set_tok), "hash set in {name}");
            assert!(
                !content.contains(&disallowed_u_tok),
                "{disallowed_u_tok} token in {name}"
            );
            assert!(
                !content.contains(&disallowed_e_tok),
                "{disallowed_e_tok} token in {name}"
            );
            assert!(
                !content.contains(&unwrap_tok),
                "{unwrap_tok} call in {name}"
            );
            assert!(
                !content.contains(&expect_tok),
                "{expect_tok} call in {name}"
            );
            assert!(!content.contains(&panic_tok), "{panic_tok} macro in {name}");
        }
    }
}
