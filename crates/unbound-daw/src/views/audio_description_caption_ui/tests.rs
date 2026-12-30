use super::copy::copy_text;
use super::{
    AdCaptionViewAction, AdCaptionViewState, CaptionFilterMode, CaptionRowSeverity,
    CaptionTimelineRowView, MAX_AD_CAPTION_UI_PRIMITIVES, MAX_VISIBLE_CAPTION_ROWS,
    UI_COPY_CATALOG, count_ad_caption_primitives, reduce_ad_caption_action, render_ad_caption_view,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn sample_row(
    cue_id: u64,
    tag: &str,
    severity: CaptionRowSeverity,
    cps: f32,
) -> CaptionTimelineRowView {
    CaptionTimelineRowView {
        cue_id,
        timecode_label: format!("00:00:{cue_id:02}:00"),
        tag_label_zh: tag.to_string(),
        speaker_label_zh: "旁白员".to_string(),
        text_preview: "门外传来轻缓的脚步声".to_string(),
        cps_value: cps,
        severity,
        selected: false,
    }
}

fn full_load_state(row_count: usize) -> AdCaptionViewState {
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        let severity = match idx % 3 {
            0 => CaptionRowSeverity::Compliant,
            1 => CaptionRowSeverity::Warning,
            _ => CaptionRowSeverity::Violation,
        };
        let tag = if idx % 2 == 0 {
            "口述影像"
        } else {
            "听障字幕"
        };
        rows.push(sample_row(
            idx as u64 + 1,
            tag,
            severity,
            12.0 + idx as f32 * 0.5,
        ));
    }
    AdCaptionViewState {
        filter_mode: CaptionFilterMode::All,
        compliant_count: rows
            .iter()
            .filter(|r| r.severity == CaptionRowSeverity::Compliant)
            .count(),
        total_count: rows.len(),
        peak_cps: 19.5,
        ad_ducking_enabled: true,
        selected_cue_id: Some(1),
        rows,
    }
}

#[test]
fn full_load_16_rows_stays_within_primitive_budget() {
    let state = full_load_state(16);
    let (cmds, report) = render_ad_caption_view(&state, DawThemeId::Dark, 1280.0, 720.0);
    assert_eq!(report.visible_rows, MAX_VISIBLE_CAPTION_ROWS);
    assert_eq!(report.primitive_count, cmds.len());
    assert!(report.primitive_count <= MAX_AD_CAPTION_UI_PRIMITIVES);
    assert!(report.primitive_count <= 1200);
    assert!(report.within_budget);
}

#[test]
fn over_capacity_rows_are_capped_at_max_visible() {
    let state = full_load_state(24);
    let (cmds, report) = render_ad_caption_view(&state, DawThemeId::Dark, 1280.0, 720.0);
    assert_eq!(report.visible_rows, MAX_VISIBLE_CAPTION_ROWS);
    assert_eq!(report.primitive_count, cmds.len());
    assert!(report.within_budget);
}

#[test]
fn primitive_count_helper_matches_rendered_output() {
    let empty = AdCaptionViewState::default();
    let (empty_cmds, empty_report) =
        render_ad_caption_view(&empty, DawThemeId::Light, 960.0, 560.0);
    assert_eq!(count_ad_caption_primitives(&empty), empty_cmds.len());
    assert_eq!(empty_report.primitive_count, empty_cmds.len());

    let loaded = full_load_state(12);
    let (loaded_cmds, loaded_report) =
        render_ad_caption_view(&loaded, DawThemeId::WarmAnalog, 960.0, 560.0);
    assert_eq!(count_ad_caption_primitives(&loaded), loaded_cmds.len());
    assert_eq!(loaded_report.primitive_count, loaded_cmds.len());
}

#[test]
fn all_four_themes_render_non_empty_commands() {
    let state = full_load_state(8);
    for theme_id in DawThemeId::ALL {
        let (cmds, report) = render_ad_caption_view(&state, theme_id, 1024.0, 640.0);
        assert!(!cmds.is_empty());
        assert_eq!(report.visible_rows, 8);
        assert!(report.within_budget);
    }
}

#[test]
fn source_files_contain_no_rgba_literals() {
    let forbidden = concat!("Draw2dColor", "::", "Rgba");
    let sources = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("state.rs"),
        include_str!("render.rs"),
        include_str!("tests.rs"),
    ];
    for source in sources {
        assert!(!source.contains(forbidden));
    }
}

#[test]
fn copy_catalog_entries_are_non_empty_and_clean() {
    assert_eq!(UI_COPY_CATALOG.len(), 18);
    for &(key, value) in UI_COPY_CATALOG {
        assert!(!key.trim().is_empty());
        assert!(!value.trim().is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
        assert!(!value.contains("TODO"));
        assert!(!value.contains("FIXME"));
        assert!(!value.contains('#'));
        assert!(!value.contains("M16-K"));
        assert!(!value.contains("AUDIODESC"));
    }
    assert_eq!(copy_text("panel_title"), "口述影像与辅助字幕时间轴");
    assert_eq!(copy_text("action_export_vtt"), "导出 WebVTT");
    assert_eq!(copy_text("action_export_srt"), "导出 SRT");
    assert_eq!(copy_text("missing_key"), "");
}

#[test]
fn filter_mode_switching_is_idempotent() {
    let mut state = full_load_state(6);
    for mode in [
        CaptionFilterMode::All,
        CaptionFilterMode::AudioDescriptionOnly,
        CaptionFilterMode::SdhOnly,
        CaptionFilterMode::IssuesOnly,
    ] {
        reduce_ad_caption_action(&mut state, AdCaptionViewAction::SetFilter(mode));
        let first = state.clone();
        reduce_ad_caption_action(&mut state, AdCaptionViewAction::SetFilter(mode));
        assert_eq!(state, first);
    }
}

#[test]
fn select_cue_and_ducking_reduction_behave_consistently() {
    let mut state = full_load_state(4);
    let initial_ducking = state.ad_ducking_enabled;

    reduce_ad_caption_action(&mut state, AdCaptionViewAction::SelectCue(3));
    assert_eq!(state.selected_cue_id, Some(3));
    assert!(state.rows.iter().filter(|r| r.selected).count() == 1);
    let after_first = state.clone();
    reduce_ad_caption_action(&mut state, AdCaptionViewAction::SelectCue(3));
    assert_eq!(state, after_first);

    reduce_ad_caption_action(&mut state, AdCaptionViewAction::ToggleAdDucking);
    assert_eq!(state.ad_ducking_enabled, !initial_ducking);
    reduce_ad_caption_action(&mut state, AdCaptionViewAction::ToggleAdDucking);
    assert_eq!(state.ad_ducking_enabled, initial_ducking);
}

#[test]
fn export_actions_do_not_mutate_view_state() {
    let mut state = full_load_state(5);
    let snapshot = state.clone();
    reduce_ad_caption_action(&mut state, AdCaptionViewAction::RequestExportWebVtt);
    reduce_ad_caption_action(&mut state, AdCaptionViewAction::RequestExportSrt);
    assert_eq!(state, snapshot);
}

#[test]
fn filtering_counts_match_each_mode() {
    let mut state = AdCaptionViewState {
        rows: vec![
            sample_row(1, "口述影像", CaptionRowSeverity::Compliant, 12.0),
            sample_row(2, "口述影像", CaptionRowSeverity::Warning, 16.0),
            sample_row(3, "听障字幕", CaptionRowSeverity::Compliant, 11.0),
            sample_row(4, "声效描述", CaptionRowSeverity::Violation, 21.0),
        ],
        total_count: 4,
        compliant_count: 2,
        peak_cps: 21.0,
        ..AdCaptionViewState::default()
    };

    reduce_ad_caption_action(
        &mut state,
        AdCaptionViewAction::SetFilter(CaptionFilterMode::All),
    );
    assert_eq!(
        render_ad_caption_view(&state, DawThemeId::Dark, 960.0, 560.0)
            .1
            .visible_rows,
        4
    );

    reduce_ad_caption_action(
        &mut state,
        AdCaptionViewAction::SetFilter(CaptionFilterMode::AudioDescriptionOnly),
    );
    assert_eq!(
        render_ad_caption_view(&state, DawThemeId::Dark, 960.0, 560.0)
            .1
            .visible_rows,
        2
    );

    reduce_ad_caption_action(
        &mut state,
        AdCaptionViewAction::SetFilter(CaptionFilterMode::SdhOnly),
    );
    assert_eq!(
        render_ad_caption_view(&state, DawThemeId::Dark, 960.0, 560.0)
            .1
            .visible_rows,
        2
    );

    reduce_ad_caption_action(
        &mut state,
        AdCaptionViewAction::SetFilter(CaptionFilterMode::IssuesOnly),
    );
    assert_eq!(
        render_ad_caption_view(&state, DawThemeId::Dark, 960.0, 560.0)
            .1
            .visible_rows,
        2
    );
}

#[test]
fn empty_state_and_extreme_viewports_render_safely() {
    let empty = AdCaptionViewState::default();
    let (cmds_nan, report_nan) =
        render_ad_caption_view(&empty, DawThemeId::HighContrast, f32::NAN, f32::INFINITY);
    assert!(!cmds_nan.is_empty());
    assert_eq!(report_nan.visible_rows, 0);
    assert!(report_nan.within_budget);

    let (cmds_tiny, report_tiny) = render_ad_caption_view(&empty, DawThemeId::Dark, -10.0, 0.0);
    assert!(!cmds_tiny.is_empty());
    assert_eq!(report_tiny.visible_rows, 0);
    assert!(report_tiny.within_budget);
}

#[test]
fn all_severity_variants_render_cleanly_with_non_finite_cps() {
    let state = AdCaptionViewState {
        rows: vec![
            sample_row(1, "口述影像", CaptionRowSeverity::Compliant, f32::NAN),
            sample_row(2, "听障字幕", CaptionRowSeverity::Warning, f32::INFINITY),
            sample_row(3, "声效描述", CaptionRowSeverity::Violation, -5.0),
        ],
        total_count: 3,
        compliant_count: 1,
        peak_cps: f32::NAN,
        ad_ducking_enabled: false,
        selected_cue_id: None,
        filter_mode: CaptionFilterMode::All,
    };
    let (cmds, report) = render_ad_caption_view(&state, DawThemeId::HighContrast, 800.0, 480.0);
    assert!(!cmds.is_empty());
    assert_eq!(report.visible_rows, 3);
    assert_eq!(report.primitive_count, count_ad_caption_primitives(&state));
    assert!(report.within_budget);
}
