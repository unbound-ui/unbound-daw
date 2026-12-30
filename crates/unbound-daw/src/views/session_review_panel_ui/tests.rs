use crate::views::project_diff_merge_ui::{
    PROJECT_DIFF_MERGE_MAX_PRIMITIVES, ProjectDiffMergeUiState, count_project_diff_merge_primitives,
};
use crate::views::session_review_panel_ui::copy::UI_COPY_CATALOG;
use crate::views::session_review_panel_ui::{
    AbcAuditionBarVm, AuditionSlotUi, COLLAB_WORKBENCH_COMBINED_MAX_PRIMITIVES,
    ReviewAnnotationRowVm, ReviewStatusUi, SESSION_REVIEW_PANEL_MAX_PRIMITIVES,
    SessionReviewColors, SessionReviewPanelState, count_session_review_primitives,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::DawThemeId;

fn relative_luminance(c: Rgba8) -> f64 {
    let channel = |v: u8| {
        let s = f64::from(v) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
}

fn contrast_ratio(a: Rgba8, b: Rgba8) -> f64 {
    let l1 = relative_luminance(a);
    let l2 = relative_luminance(b);
    let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[test]
fn full_load_and_combined_primitive_budget_across_all_four_themes() {
    const {
        assert!(
            PROJECT_DIFF_MERGE_MAX_PRIMITIVES + SESSION_REVIEW_PANEL_MAX_PRIMITIVES
                <= COLLAB_WORKBENCH_COMBINED_MAX_PRIMITIVES
        );
    }

    let annotations: Vec<ReviewAnnotationRowVm> = (0..12)
        .map(|i| ReviewAnnotationRowVm {
            annotation_id: i as u64 + 1,
            bar_beat_text: format!("{}.1.000", i + 1),
            timecode_text: format!("00:{:02}.000", i * 4),
            author_name: "混音师".to_string(),
            category_zh: "混音平衡".to_string(),
            status: match i % 3 {
                0 => ReviewStatusUi::Open,
                1 => ReviewStatusUi::InProgress,
                _ => ReviewStatusUi::Resolved,
            },
            body_preview_zh: format!("第 {} 小节动态与低频需微调", i + 1),
            selected: i == 0,
        })
        .collect();

    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = SessionReviewPanelState {
            theme_id,
            audition: AbcAuditionBarVm {
                active_slot: AuditionSlotUi::DeltaAB,
                blind_mode_enabled: true,
                ..AbcAuditionBarVm::default()
            },
            status_filter: None,
            annotations: annotations.clone(),
            open_count: 4,
            in_progress_count: 4,
            resolved_count: 4,
        };
        let stats = count_session_review_primitives(&state, 760.0, 900.0);
        assert!(
            stats.total_primitives <= SESSION_REVIEW_PANEL_MAX_PRIMITIVES,
            "theme {:?} exceeded W5 budget: {}",
            theme_id,
            stats.total_primitives
        );

        let w4_state = ProjectDiffMergeUiState {
            theme_id,
            ..ProjectDiffMergeUiState::default()
        };
        let w4_stats = count_project_diff_merge_primitives(&w4_state, 1000.0, 900.0);
        assert!(
            w4_stats.total_primitives + stats.total_primitives
                <= COLLAB_WORKBENCH_COMBINED_MAX_PRIMITIVES
        );

        let colors = SessionReviewColors::for_theme(theme_id);
        let body_cr = contrast_ratio(colors.text_primary, colors.card_bg);
        let min_cr = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        assert!(
            body_cr >= min_cr,
            "theme {:?} text/card contrast {:.2} < {:.1}",
            theme_id,
            body_cr,
            min_cr
        );
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        "COLLAB-",
        "Wave-1",
        "Wave-2",
        "SessionReviewPanel",
        "AbcAuditionBarVm",
        "TODO",
        "FIXME",
    ];
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "copy entry '{entry}' contains forbidden jargon '{token}'"
            );
        }
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/views/session_review_panel_ui"
    );
    let entries = std::fs::read_dir(dir).expect("read_dir");
    for entry in entries {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let content = std::fs::read_to_string(&path).expect("read");
        let is_test = path.file_name().and_then(|n| n.to_str()) == Some("tests.rs");
        let block_open = concat!("/", "*");
        let unsafe_kw = concat!("un", "safe ");
        let extern_kw = concat!("ex", "tern ");
        let hash_map = concat!("Hash", "Map");
        let hash_set = concat!("Hash", "Set");
        let rgba_tok = concat!("Draw2dColor::", "Rgba");
        for (line_no, line) in content.lines().enumerate() {
            let trimmed = line.trim();
            assert!(
                !trimmed.starts_with(concat!("/", "/")),
                "{path:?}:{} has line comment",
                line_no + 1
            );
            assert!(
                !trimmed.contains(block_open),
                "{path:?}:{} has block comment",
                line_no + 1
            );
            assert!(
                !trimmed.contains(unsafe_kw),
                "{path:?}:{} has unsafe",
                line_no + 1
            );
            assert!(
                !trimmed.contains(extern_kw),
                "{path:?}:{} has extern",
                line_no + 1
            );
            assert!(
                !trimmed.contains(hash_map),
                "{path:?}:{} has forbidden map",
                line_no + 1
            );
            assert!(
                !trimmed.contains(hash_set),
                "{path:?}:{} has forbidden set",
                line_no + 1
            );
            assert!(
                !trimmed.contains(rgba_tok),
                "{path:?}:{} has hardcoded Rgba",
                line_no + 1
            );
            if !is_test {
                assert!(
                    !trimmed.contains(concat!(".un", "wrap(")),
                    "{path:?}:{} has unwrap",
                    line_no + 1
                );
                assert!(
                    !trimmed.contains(concat!(".ex", "pect(")),
                    "{path:?}:{} has expect",
                    line_no + 1
                );
                assert!(
                    !trimmed.contains(concat!("pan", "ic!(")),
                    "{path:?}:{} has panic",
                    line_no + 1
                );
                assert!(
                    !trimmed.contains(concat!("to", "do!(")),
                    "{path:?}:{} has todo",
                    line_no + 1
                );
            }
        }
    }
}
