use crate::views::project_diff_merge_ui::copy::UI_COPY_CATALOG;
use crate::views::project_diff_merge_ui::{
    BranchNodeVm, DiffCategoryFilter, MergeStrategyChoice, PROJECT_DIFF_MERGE_MAX_PRIMITIVES,
    ProjectDiffMergeColors, ProjectDiffMergeUiState, SelectiveTrackRowVm, SemanticDiffRowVm,
    count_project_diff_merge_primitives,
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
fn full_load_primitives_within_budget_across_all_four_themes() {
    let branches: Vec<BranchNodeVm> = (0..16)
        .map(|i| BranchNodeVm {
            branch_id: i as u64 + 1,
            snapshot_id: 100 + i as u64,
            branch_name_zh: format!("方案分支{}", i + 1),
            kind_label_zh: "缩混".to_string(),
            snapshot_label_zh: format!("快照{}", i + 1),
            is_active: i == 0,
            depth_indent: (i % 3) as u8,
            tag_summary_zh: "审阅".to_string(),
        })
        .collect();
    let diff_rows: Vec<SemanticDiffRowVm> = (0..16)
        .map(|i| SemanticDiffRowVm {
            row_id: format!("row.{i}"),
            category: DiffCategoryFilter::MixerChain,
            track_name: format!("轨道{}", i + 1),
            change_kind_zh: "参数变更".to_string(),
            left_value_zh: "-3.0 dB".to_string(),
            right_value_zh: "+0.5 dB".to_string(),
            has_conflict: i % 2 == 0,
            selected_strategy: if i % 4 == 0 {
                None
            } else {
                Some(MergeStrategyChoice::KeepCurrent)
            },
        })
        .collect();
    let selective_tracks: Vec<SelectiveTrackRowVm> = (0..8)
        .map(|i| SelectiveTrackRowVm {
            track_id: i as u64 + 1,
            track_name: format!("轨道{}", i + 1),
            import_selected: i % 2 == 0,
            mask_midi: true,
            mask_audio: i % 2 == 1,
            mask_automation: true,
            mask_mixer: false,
            mask_plugins: true,
        })
        .collect();

    for theme_id in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let state = ProjectDiffMergeUiState {
            theme_id,
            branches: branches.clone(),
            selected_left_snapshot: Some(100),
            selected_right_snapshot: Some(101),
            active_filter: DiffCategoryFilter::All,
            diff_rows: diff_rows.clone(),
            selective_tracks: selective_tracks.clone(),
            unresolved_conflict_count: 4,
        };
        let stats = count_project_diff_merge_primitives(&state, 1600.0, 900.0);
        assert!(
            stats.total_primitives <= PROJECT_DIFF_MERGE_MAX_PRIMITIVES,
            "theme {:?} exceeded budget: {}",
            theme_id,
            stats.total_primitives
        );
        assert!(stats.total_primitives > 0);

        let colors = ProjectDiffMergeColors::for_theme(theme_id);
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
        "ProjectDiffMerge",
        "BranchNodeVm",
        "SemanticDiffRowVm",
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
        "/src/views/project_diff_merge_ui"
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
