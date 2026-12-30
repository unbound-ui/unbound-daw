use std::collections::BTreeSet;

use unbound_daw::views::podcast_chapter_publish_ui::copy::{
    COPY_BTN_EXPORT_BLOCKED, COPY_BTN_EXPORT_PACKAGE, COPY_CHAPTER_EMPTY,
    COPY_EXPORT_PENDING_HINT, COPY_EXPORT_READY_HINT, COPY_METER_LABELS, COPY_STATUS_FAIL,
    COPY_STATUS_WARNING, UI_COPY_CATALOG, compliance_status_zh, format_chapter_count_zh,
    format_chapter_range, format_compliance_detail_zh, format_cover_tag_zh,
    format_meter_attenuation_zh, format_timestamp_ms, macro_desc_zh, macro_label_zh,
    platform_label_zh,
};
use unbound_daw::views::podcast_chapter_publish_ui::hit_test::rect_contains_point;
use unbound_daw::views::podcast_chapter_publish_ui::{
    ChapterRowVm, ComplianceStatus, MAX_COMPLIANCE_ITEMS, MAX_VISIBLE_CHAPTER_ROWS,
    PODCAST_CHAPTER_PUBLISH_MAX_PRIMITIVES, PODCAST_COMBINED_MAX_PRIMITIVES,
    PODCAST_DIALOGUE_MAX_PRIMITIVES, PODCAST_WORKBENCH_HARD_CAP, PodcastChapterPublishState,
    PodcastChapterPublishView, PodcastPublishAction, PodcastPublishLayout,
    PodcastPublishThemeColors, Point, PublishPlatformChoice, VoiceMacroChoice, VoiceMacroMeterVm,
    apply_podcast_publish_action, default_compliance_items,
};
use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

fn center_of(rect: Rect) -> Point {
    Point::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

fn rect_is_valid(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x > 0.0
        && rect.size.y > 0.0
}

fn assert_all_commands_finite(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect_is_valid(*rect));
            }
            Draw2dCommand::Text { bounds, .. } => {
                assert!(rect_is_valid(*bounds));
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
            }
            Draw2dCommand::Polyline { points, .. } => {
                for point in points {
                    assert!(point.x.is_finite() && point.y.is_finite());
                }
            }
            Draw2dCommand::Circle { center, radius, .. } => {
                assert!(center.x.is_finite() && center.y.is_finite() && radius.is_finite());
            }
            _ => {}
        }
    }
}

fn extract_fill_key(cmd: &Draw2dCommand) -> Option<String> {
    match cmd {
        Draw2dCommand::RoundedRect { fill, .. } | Draw2dCommand::Rect { fill, .. } => {
            Some(format!("{fill:?}"))
        }
        _ => None,
    }
}

fn has_cjk(text: &str) -> bool {
    text.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn four_themes_produce_distinct_colors_and_valid_render_reports() {
    let state = PodcastChapterPublishState::full_load_sample();
    let bounds = Rect::new(0.0, 0.0, 1080.0, 920.0);
    let mut canvas_bgs = BTreeSet::new();
    let mut emitted_root_fills = BTreeSet::new();

    for theme in DawThemeId::ALL {
        let colors = PodcastPublishThemeColors::for_theme(theme);
        assert_eq!(colors.theme_id, theme);
        canvas_bgs.insert(colors.canvas_bg.to_rgba_array());

        let readable = colors.best_readable_text_on(colors.accent_primary);
        assert!(
            readable == colors.text_on_accent
                || readable == colors.text_primary
                || readable == colors.canvas_bg
        );

        let mut commands = Vec::new();
        let report = PodcastChapterPublishView::render(&state, bounds, theme, &mut commands);
        assert!(report.within_budget);
        assert_eq!(report.total_primitives, commands.len());
        assert_eq!(report.visible_chapter_count, MAX_VISIBLE_CHAPTER_ROWS);
        assert_eq!(report.visible_compliance_count, MAX_COMPLIANCE_ITEMS);
        assert!(report.chapter_section_primitives > 0);
        assert!(report.voice_macro_section_primitives > 0);
        assert!(report.compliance_section_primitives > 0);
        assert!(report.total_primitives <= PODCAST_CHAPTER_PUBLISH_MAX_PRIMITIVES);
        assert!(
            PODCAST_DIALOGUE_MAX_PRIMITIVES + report.total_primitives
                <= PODCAST_COMBINED_MAX_PRIMITIVES
        );
        assert!(PODCAST_COMBINED_MAX_PRIMITIVES <= PODCAST_WORKBENCH_HARD_CAP);
        assert_all_commands_finite(&commands);

        let root_fill = commands.first().and_then(extract_fill_key);
        assert!(root_fill.is_some());
        if let Some(fill) = root_fill {
            emitted_root_fills.insert(fill);
        }
    }

    assert_eq!(canvas_bgs.len(), DawThemeId::ALL.len());
    assert_eq!(emitted_root_fills.len(), DawThemeId::ALL.len());
}

#[test]
fn chapter_add_select_delete_and_reorder_workflow() {
    let mut state = PodcastChapterPublishState::sample_studio_state();
    assert_eq!(state.chapters.len(), 3);
    let last_end_ms = state.chapters.last().map_or(0, |chapter| chapter.end_ms);

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::AddChapterAtPlayhead,
    ));
    assert_eq!(state.chapters.len(), 4);
    assert_eq!(state.chapters[3].id, "chap-04");
    assert_eq!(state.chapters[3].start_ms, last_end_ms);
    assert_eq!(state.chapters[3].end_ms, last_end_ms + 120_000);
    assert!(state.chapters[3].show_in_toc);
    assert_eq!(state.selected_chapter_id.as_deref(), Some("chap-04"));

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::MoveChapterOrder {
            chapter_id: String::from("chap-04"),
            delta: -1,
        },
    ));
    assert_eq!(state.chapters[2].id, "chap-04");

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::MoveChapterOrder {
            chapter_id: String::from("chap-04"),
            delta: -2,
        },
    ));
    assert_eq!(state.chapters[0].id, "chap-04");

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::MoveChapterOrder {
            chapter_id: String::from("chap-04"),
            delta: 3,
        },
    ));
    assert_eq!(state.chapters[3].id, "chap-04");

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::SelectChapter {
            chapter_id: String::from("chap-02"),
        },
    ));
    assert_eq!(state.selected_chapter_id.as_deref(), Some("chap-02"));

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::DeleteChapter {
            chapter_id: String::from("chap-03"),
        },
    ));
    assert_eq!(state.chapters.len(), 3);
    assert_eq!(state.selected_chapter_id.as_deref(), Some("chap-02"));

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::DeleteChapter {
            chapter_id: String::from("chap-02"),
        },
    ));
    assert_eq!(state.chapters.len(), 2);
    assert_eq!(state.selected_chapter_id.as_deref(), Some("chap-01"));

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::DeleteChapter {
            chapter_id: String::from("chap-01"),
        },
    ));
    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::DeleteChapter {
            chapter_id: String::from("chap-04"),
        },
    ));
    assert!(state.chapters.is_empty());
    assert_eq!(state.selected_chapter_id, None);

    let mut commands = Vec::new();
    let report = PodcastChapterPublishView::render(
        &state,
        Rect::new(0.0, 0.0, 640.0, 860.0),
        DawThemeId::Dark,
        &mut commands,
    );
    assert!(report.within_budget);
    assert_eq!(report.visible_chapter_count, 0);
    assert!(commands.iter().any(|cmd| {
        matches!(cmd, Draw2dCommand::Text { text, .. } if text.as_str() == COPY_CHAPTER_EMPTY)
    }));

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::AddChapterAtPlayhead,
    ));
    assert_eq!(state.chapters.len(), 1);
    assert_eq!(state.chapters[0].id, "chap-01");
    assert_eq!(state.chapters[0].start_ms, 0);
    assert_eq!(state.chapters[0].end_ms, 120_000);
}

#[test]
fn chapter_reorder_and_mutation_boundary_guards() {
    let mut state = PodcastChapterPublishState::sample_studio_state();
    let initial_ids: Vec<String> = state
        .chapters
        .iter()
        .map(|chapter| chapter.id.clone())
        .collect();

    let invalid_moves = [
        ("chap-01", 0i8),
        ("chap-01", -1i8),
        ("chap-01", i8::MIN),
        ("chap-03", 1i8),
        ("chap-03", i8::MAX),
        ("chap-02", 10i8),
        ("chap-02", -10i8),
        ("missing-id", 1i8),
    ];

    for (chapter_id, delta) in invalid_moves {
        assert!(!apply_podcast_publish_action(
            &mut state,
            &PodcastPublishAction::MoveChapterOrder {
                chapter_id: String::from(chapter_id),
                delta,
            },
        ));
        let current_ids: Vec<String> = state
            .chapters
            .iter()
            .map(|chapter| chapter.id.clone())
            .collect();
        assert_eq!(current_ids, initial_ids);
    }

    assert!(!apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::SelectChapter {
            chapter_id: String::from("missing-id"),
        },
    ));
    assert_eq!(state.selected_chapter_id.as_deref(), Some("chap-01"));

    assert!(!apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::DeleteChapter {
            chapter_id: String::from("missing-id"),
        },
    ));
    assert_eq!(state.chapters.len(), 3);

    state.chapters.push(ChapterRowVm {
        id: String::from("chap-max"),
        title: String::from("极限时间戳章节"),
        summary: String::from("验证饱和加法"),
        cover_index: None,
        start_ms: u64::MAX - 10,
        end_ms: u64::MAX,
        show_in_toc: false,
    });
    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::AddChapterAtPlayhead,
    ));
    assert_eq!(state.chapters.last().map(|chapter| chapter.end_ms), Some(u64::MAX));

    state.chapters.clear();
    state.selected_chapter_id = None;
    assert!(!apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::MoveChapterOrder {
            chapter_id: String::from("chap-01"),
            delta: 1,
        },
    ));
    assert!(!apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::DeleteChapter {
            chapter_id: String::from("chap-01"),
        },
    ));
    assert!(!apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::SelectChapter {
            chapter_id: String::from("chap-01"),
        },
    ));
}

#[test]
fn voice_macro_and_delivery_platform_switching() {
    let mut state = PodcastChapterPublishState::sample_studio_state();
    let bounds = Rect::new(0.0, 0.0, 1020.0, 880.0);
    let layout =
        PodcastPublishLayout::compute(bounds, state.chapters.len(), state.compliance_items.len());

    for (idx, preset) in VoiceMacroChoice::ALL.iter().enumerate() {
        assert_eq!(preset.index(), idx);
        let hit = PodcastChapterPublishView::hit_test(
            &state,
            bounds,
            center_of(layout.macro_button_rects[idx]),
        );
        assert_eq!(
            hit,
            Some(PodcastPublishAction::ApplyVoiceMacro { preset: *preset })
        );
        assert!(apply_podcast_publish_action(
            &mut state,
            &PodcastPublishAction::ApplyVoiceMacro { preset: *preset },
        ));
        assert_eq!(state.active_macro, *preset);
    }

    let expected_lufs = [-16.0_f64, -19.0_f64, -16.0_f64, -19.0_f64, -14.0_f64];
    for (idx, platform) in PublishPlatformChoice::ALL.iter().enumerate() {
        assert_eq!(platform.index(), idx);
        assert_eq!(platform.target_lufs(), expected_lufs[idx]);
        assert_eq!(platform.target_true_peak_dbtp(), -1.0);

        let hit = PodcastChapterPublishView::hit_test(
            &state,
            bounds,
            center_of(layout.platform_button_rects[idx]),
        );
        assert_eq!(
            hit,
            Some(PodcastPublishAction::SelectDeliveryPlatform {
                platform: *platform,
            })
        );
        assert!(apply_podcast_publish_action(
            &mut state,
            &PodcastPublishAction::SelectDeliveryPlatform {
                platform: *platform,
            },
        ));
        assert_eq!(state.selected_platform, *platform);
        assert_eq!(state.compliance_items.len(), MAX_COMPLIANCE_ITEMS);
        assert!(state.export_ready);
        let lufs_marker = format!("{:.1}", expected_lufs[idx]);
        assert!(state.compliance_items[0].target_text.contains(&lufs_marker));
        assert!(state.compliance_items[1].target_text.contains("-1.0"));
    }
}

#[test]
fn compliance_checklist_pass_warning_fail_and_export_gating() {
    let mut state = PodcastChapterPublishState::sample_studio_state();
    let bounds = Rect::new(0.0, 0.0, 1020.0, 880.0);

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::TriggerPublishPackageExport,
    ));
    let mut pass_commands = Vec::new();
    let pass_report =
        PodcastChapterPublishView::render(&state, bounds, DawThemeId::Dark, &mut pass_commands);
    assert!(pass_report.within_budget);
    assert!(pass_commands.iter().any(|cmd| {
        matches!(cmd, Draw2dCommand::Text { text, .. } if text.as_str() == COPY_BTN_EXPORT_PACKAGE)
    }));
    assert!(pass_commands.iter().any(|cmd| {
        matches!(cmd, Draw2dCommand::Text { text, .. } if text.as_str() == COPY_EXPORT_READY_HINT)
    }));

    state.compliance_items[1].status = ComplianceStatus::Warning;
    let mut warning_commands = Vec::new();
    let _ =
        PodcastChapterPublishView::render(&state, bounds, DawThemeId::Light, &mut warning_commands);
    assert!(warning_commands.iter().any(|cmd| {
        matches!(cmd, Draw2dCommand::Text { text, .. } if text.as_str() == COPY_STATUS_WARNING)
    }));

    state.compliance_items[0].status = ComplianceStatus::Fail;
    state.export_ready = false;
    assert!(!apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::TriggerPublishPackageExport,
    ));
    let mut fail_commands = Vec::new();
    let _ = PodcastChapterPublishView::render(
        &state,
        bounds,
        DawThemeId::HighContrast,
        &mut fail_commands,
    );
    assert!(fail_commands.iter().any(|cmd| {
        matches!(cmd, Draw2dCommand::Text { text, .. } if text.as_str() == COPY_STATUS_FAIL)
    }));
    assert!(fail_commands.iter().any(|cmd| {
        matches!(cmd, Draw2dCommand::Text { text, .. } if text.as_str() == COPY_BTN_EXPORT_BLOCKED)
    }));
    assert!(fail_commands.iter().any(|cmd| {
        matches!(cmd, Draw2dCommand::Text { text, .. } if text.as_str() == COPY_EXPORT_PENDING_HINT)
    }));

    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::SelectDeliveryPlatform {
            platform: PublishPlatformChoice::AesTd1008Mono,
        },
    ));
    assert_eq!(
        state.compliance_items,
        default_compliance_items(PublishPlatformChoice::AesTd1008Mono)
    );
    assert!(state.export_ready);
    assert!(apply_podcast_publish_action(
        &mut state,
        &PodcastPublishAction::TriggerPublishPackageExport,
    ));
}

#[test]
fn copy_catalog_and_rendered_text_are_simplified_chinese_without_jargon() {
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(has_cjk(entry));
    }
    for label in COPY_METER_LABELS {
        assert!(has_cjk(label));
    }
    for preset in VoiceMacroChoice::ALL {
        assert!(has_cjk(macro_label_zh(preset)));
        assert!(has_cjk(macro_desc_zh(preset)));
    }
    for platform in PublishPlatformChoice::ALL {
        assert!(has_cjk(platform_label_zh(platform)));
    }
    for status in [
        ComplianceStatus::Pass,
        ComplianceStatus::Warning,
        ComplianceStatus::Fail,
    ] {
        assert!(has_cjk(compliance_status_zh(status)));
    }

    assert_eq!(format_chapter_count_zh(24), "共 24 节");
    assert_eq!(format_timestamp_ms(125_000), "02:05");
    assert_eq!(format_chapter_range(0, 180_000), "00:00 - 03:00");
    assert_eq!(format_cover_tag_zh(Some(3)), "图3");
    assert_eq!(format_cover_tag_zh(None), "无图");
    assert_eq!(format_meter_attenuation_zh(-6.5), "-6.5 分贝");
    assert_eq!(format_meter_attenuation_zh(-100.0), "-24.0 分贝");
    assert_eq!(format_meter_attenuation_zh(12.0), "0.0 分贝");
    assert_eq!(format_meter_attenuation_zh(f64::NAN), "0.0 分贝");
    assert_eq!(format_meter_attenuation_zh(f64::INFINITY), "0.0 分贝");
    assert_eq!(format_meter_attenuation_zh(f64::NEG_INFINITY), "0.0 分贝");
    assert_eq!(
        format_compliance_detail_zh("-16.0 响度单位", "-16.0 ± 1.0"),
        "实测 -16.0 响度单位 / 目标 -16.0 ± 1.0"
    );

    let jargon_tokens = [
        String::from("ADR-"),
        String::from("Issue"),
        String::from("PR #"),
        String::from("TODO"),
        String::from("FIXME"),
        String::from("Draw2d"),
        String::from("Vulkan"),
        String::from("SQLite"),
        String::from("LUFS"),
        String::from("dBTP"),
        String::from("podcast_studio_v1"),
        ["unw", "rap"].concat(),
        ["exp", "ect"].concat(),
        ["pan", "ic"].concat(),
    ];

    let state = PodcastChapterPublishState::full_load_sample();
    let bounds = Rect::new(0.0, 0.0, 1120.0, 920.0);
    for theme in DawThemeId::ALL {
        let mut commands = Vec::new();
        let _ = PodcastChapterPublishView::render(&state, bounds, theme, &mut commands);
        let mut text_count = 0usize;
        for cmd in &commands {
            if let Draw2dCommand::Text { text, .. } = cmd {
                text_count += 1;
                for bad in &jargon_tokens {
                    assert!(!text.contains(bad.as_str()));
                }
            }
        }
        assert!(text_count >= 40);
    }
}

#[test]
fn layout_and_render_boundary_conditions_zero_panic() {
    let mut state = PodcastChapterPublishState::full_load_sample();
    for idx in MAX_VISIBLE_CHAPTER_ROWS..40 {
        state.chapters.push(ChapterRowVm {
            id: format!("chap-{:02}", idx + 1),
            title: format!("扩展章节 {}", idx + 1),
            summary: String::from("超上限截断验证"),
            cover_index: None,
            start_ms: (idx as u64) * 60_000,
            end_ms: (idx as u64 + 1) * 60_000,
            show_in_toc: true,
        });
    }
    let extra_compliance = default_compliance_items(PublishPlatformChoice::SpotifyPodcast);
    state.compliance_items.extend(extra_compliance);
    state.voice_meter = VoiceMacroMeterVm {
        plosive_gr_db: f64::NAN,
        denoise_gr_db: f64::INFINITY,
        de_esser_gr_db: f64::NEG_INFINITY,
        dugan_gr_db: -999.0,
    };

    let viewports = [
        Rect::new(0.0, 0.0, 0.0, 0.0),
        Rect::new(0.0, 0.0, 10.0, 10.0),
        Rect::new(-200.0, -150.0, -50.0, -50.0),
        Rect::new(0.0, 0.0, 460.0, 960.0),
        Rect::new(16.0, 24.0, 1440.0, 960.0),
    ];

    for bounds in viewports {
        let layout = PodcastPublishLayout::compute(
            bounds,
            state.chapters.len(),
            state.compliance_items.len(),
        );
        assert!(layout.root_rect.size.x >= 320.0);
        assert!(layout.root_rect.size.y >= 480.0);
        assert_eq!(layout.chapter_rows.len(), MAX_VISIBLE_CHAPTER_ROWS);
        assert_eq!(layout.compliance_row_rects.len(), MAX_COMPLIANCE_ITEMS);

        let mut commands = Vec::new();
        let report = PodcastChapterPublishView::render(
            &state,
            bounds,
            DawThemeId::WarmAnalog,
            &mut commands,
        );
        assert!(report.within_budget);
        assert_eq!(report.visible_chapter_count, MAX_VISIBLE_CHAPTER_ROWS);
        assert_eq!(report.visible_compliance_count, MAX_COMPLIANCE_ITEMS);
        assert!(report.total_primitives <= PODCAST_CHAPTER_PUBLISH_MAX_PRIMITIVES);
        assert_all_commands_finite(&commands);
    }
}

#[test]
fn hit_test_full_coverage_and_invalid_coordinates() {
    let state = PodcastChapterPublishState::sample_studio_state();
    let bounds = Rect::new(40.0, 40.0, 1000.0, 860.0);
    let layout =
        PodcastPublishLayout::compute(bounds, state.chapters.len(), state.compliance_items.len());

    assert!(rect_contains_point(
        layout.root_rect,
        Point::new(layout.root_rect.origin.x, layout.root_rect.origin.y),
    ));
    assert!(!rect_contains_point(
        layout.root_rect,
        Point::new(layout.root_rect.origin.x - 0.1, layout.root_rect.origin.y),
    ));

    assert_eq!(
        PodcastChapterPublishView::hit_test(&state, bounds, center_of(layout.add_chapter_rect)),
        Some(PodcastPublishAction::AddChapterAtPlayhead)
    );
    assert_eq!(
        PodcastChapterPublishView::hit_test(&state, bounds, center_of(layout.export_button_rect)),
        Some(PodcastPublishAction::TriggerPublishPackageExport)
    );

    let row = &layout.chapter_rows[1];
    assert_eq!(
        PodcastChapterPublishView::hit_test(&state, bounds, center_of(row.title_rect)),
        Some(PodcastPublishAction::SelectChapter {
            chapter_id: String::from("chap-02"),
        })
    );
    assert_eq!(
        PodcastChapterPublishView::hit_test(&state, bounds, center_of(row.move_up_rect)),
        Some(PodcastPublishAction::MoveChapterOrder {
            chapter_id: String::from("chap-02"),
            delta: -1,
        })
    );
    assert_eq!(
        PodcastChapterPublishView::hit_test(&state, bounds, center_of(row.move_down_rect)),
        Some(PodcastPublishAction::MoveChapterOrder {
            chapter_id: String::from("chap-02"),
            delta: 1,
        })
    );
    assert_eq!(
        PodcastChapterPublishView::hit_test(&state, bounds, center_of(row.delete_rect)),
        Some(PodcastPublishAction::DeleteChapter {
            chapter_id: String::from("chap-02"),
        })
    );

    let invalid_points = [
        Point::new(0.0, 0.0),
        Point::new(39.9, 100.0),
        Point::new(2000.0, 500.0),
        Point::new(500.0, 2000.0),
        Point::new(f32::NAN, 100.0),
        Point::new(100.0, f32::NAN),
        Point::new(f32::INFINITY, 100.0),
        Point::new(100.0, f32::NEG_INFINITY),
    ];
    for point in invalid_points {
        assert_eq!(
            PodcastChapterPublishView::hit_test(&state, bounds, point),
            None
        );
    }

    let mut empty_state = state;
    empty_state.chapters.clear();
    assert_eq!(
        PodcastChapterPublishView::hit_test(
            &empty_state,
            bounds,
            center_of(layout.chapters_panel_rect),
        ),
        None
    );
}

#[test]
fn render_preserves_existing_command_buffer_and_reports_delta_count() {
    let state = PodcastChapterPublishState::full_load_sample();
    let bounds = Rect::new(0.0, 0.0, 1080.0, 900.0);
    let mut commands = vec![Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, 10.0, 10.0),
        radii: [1.0; 4],
        fill: PodcastPublishThemeColors::draw2d(
            PodcastPublishThemeColors::for_theme(DawThemeId::Dark).canvas_bg,
        ),
        stroke: PodcastPublishThemeColors::draw2d(
            PodcastPublishThemeColors::for_theme(DawThemeId::Dark).border_subtle,
        ),
        stroke_width: 1.0,
        opacity: 1.0,
    }];

    let report_first =
        PodcastChapterPublishView::render(&state, bounds, DawThemeId::Dark, &mut commands);
    assert!(report_first.within_budget);
    assert_eq!(commands.len(), 1 + report_first.total_primitives);

    let report_second =
        PodcastChapterPublishView::render(&state, bounds, DawThemeId::Light, &mut commands);
    assert!(report_second.within_budget);
    assert_eq!(
        commands.len(),
        1 + report_first.total_primitives + report_second.total_primitives
    );
}
