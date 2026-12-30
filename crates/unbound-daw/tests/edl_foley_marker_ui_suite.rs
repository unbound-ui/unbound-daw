#[allow(dead_code)]
#[path = "."]
mod views {
    #[path = "../src/views/studio_theme"]
    pub mod studio_theme {
        pub mod copy;
        pub mod palette;
        pub mod preset;
        pub mod ssot;

        pub use ssot::{DawThemeId, StudioThemeTokens};
    }

    #[path = "../src/views/edl_foley_marker_ui/mod.rs"]
    pub mod edl_foley_marker_ui;
}

use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use views::edl_foley_marker_ui::copy::{
    COPY_ALIGNED_BADGE, COPY_BTN_CONFIRM, COPY_BTN_CONFIRMED, COPY_BTN_DRY_RUN_EXPORT,
    COPY_DRY_RUN_BLOCKED, COPY_DRY_RUN_READY, COPY_EMPTY_CONFORM, COPY_EMPTY_MARKERS,
    COPY_FOOTER_HINT, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_SECTION_CONFORM,
    COPY_SECTION_MARKERS, COPY_SECTION_STRIP, COPY_UNALIGNED_BADGE, UI_COPY_CATALOG,
    format_alignment_summary_zh, format_marker_count_zh, format_overflow_zh,
    marker_filter_label_zh,
};
use views::edl_foley_marker_ui::layout::{
    EdlFoleyColors, EdlFoleyLayoutMetrics, MAX_STRIP_MARKERS, MAX_VISIBLE_CONFORM_ROWS,
    MAX_VISIBLE_MARKER_ROWS, build_edl_foley_draw_commands, build_edl_foley_layout_budget,
    hit_test_edl_foley_panel,
};
use views::edl_foley_marker_ui::state::{
    ConformRowSummary, EDL_FOLEY_MARKER_PRIMITIVE_BUDGET, EdlFoleyPanelAction,
    EdlFoleyPanelSnapshot, FoleyMarkerRowSummary, MarkerFilterKind, aligned_conform_count,
    apply_edl_foley_action, confirmed_marker_count, filtered_markers, unaligned_conform_count,
};
use views::studio_theme::{DawThemeId, StudioThemeTokens};

fn make_snapshot(conform_count: usize, marker_count: usize) -> EdlFoleyPanelSnapshot {
    let layers = ["脚步", "衣物", "道具", "撞击", "自定义"];
    let conform_rows = (0..conform_count)
        .map(|idx| ConformRowSummary {
            event_no: (idx + 1) as u32,
            clip_name: format!("场次镜头_{:03}", idx + 1),
            src_tc: format!("01:{:02}:{:02}:00", (idx / 60) % 60, idx % 60),
            rec_tc: format!("01:{:02}:{:02}:00", (idx / 60) % 60, idx % 60),
            change_label_zh: if idx % 3 == 0 {
                String::from("滑移")
            } else {
                String::from("对齐")
            },
            aligned: idx % 3 != 0,
        })
        .collect();

    let marker_rows = (0..marker_count)
        .map(|idx| FoleyMarkerRowSummary {
            marker_id: (idx + 1) as u64,
            tc: format!("01:{:02}:{:02}:{:02}", (idx / 60) % 60, idx % 60, idx % 24),
            layer_label_zh: String::from(layers[idx % layers.len()]),
            ucs_category: format!("拟音编码-{:03}", idx % 100),
            confirmed: idx % 2 == 0,
        })
        .collect();

    EdlFoleyPanelSnapshot {
        doc_title: String::from("第一卷锁画场记"),
        format_label_zh: String::from("剪辑表"),
        filter: MarkerFilterKind::All,
        conform_rows,
        marker_rows,
        dry_run_ready: false,
    }
}

fn theme_palette_allowlist(theme_id: DawThemeId) -> [Draw2dColor; 25] {
    let colors = EdlFoleyColors::for_theme(theme_id);
    [
        colors.transparent,
        colors.canvas_bg,
        colors.panel_bg,
        colors.card_bg,
        colors.row_alt_bg,
        colors.border_subtle,
        colors.border_strong,
        colors.text_primary,
        colors.text_secondary,
        colors.text_on_accent,
        colors.accent_primary,
        colors.accent_soft,
        colors.status_ok,
        colors.status_ok_soft,
        colors.status_warn,
        colors.status_warn_soft,
        colors.lcd_bg,
        colors.lcd_border,
        colors.lcd_digits,
        colors.track_bar_bg,
        colors.layer_footsteps,
        colors.layer_cloth,
        colors.layer_props,
        colors.layer_impacts,
        colors.layer_custom,
    ]
}

fn assert_all_colors_are_theme_scoped(cmds: &[Draw2dCommand], theme_id: DawThemeId) {
    let allowed = theme_palette_allowlist(theme_id);
    let check_color = |color: &Draw2dColor| {
        if let Draw2dColor::Token(token) = color {
            assert_eq!(*token, Token::NONE);
        } else {
            assert!(allowed.contains(color));
        }
    };

    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                check_color(fill);
                check_color(stroke);
            }
            Draw2dCommand::Line { color, .. }
            | Draw2dCommand::Polyline { color, .. }
            | Draw2dCommand::Text { color, .. } => {
                check_color(color);
            }
            _ => {}
        }
    }
}

fn contains_text(cmds: &[Draw2dCommand], needle: &str) -> bool {
    cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(needle),
        _ => false,
    })
}

fn count_transparent_fills_and_strokes(cmds: &[Draw2dCommand]) -> (usize, usize) {
    let mut fills = 0usize;
    let mut strokes = 0usize;
    for cmd in cmds {
        if let Draw2dCommand::RoundedRect { fill, stroke, .. } = cmd {
            if *fill == Draw2dColor::Token(Token::NONE) {
                fills += 1;
            }
            if *stroke == Draw2dColor::Token(Token::NONE) {
                strokes += 1;
            }
        }
    }
    (fills, strokes)
}

#[test]
fn primitive_budget_constant_and_layout_caps_match_spec() {
    assert_eq!(EDL_FOLEY_MARKER_PRIMITIVE_BUDGET, 950);
    assert_eq!(MAX_VISIBLE_CONFORM_ROWS, 16);
    assert_eq!(MAX_VISIBLE_MARKER_ROWS, 16);
    assert_eq!(MAX_STRIP_MARKERS, 36);
}

#[test]
fn multi_resolution_primitive_budget_holds_for_empty_normal_and_overflow_snapshots() {
    let viewports = [
        (320_u32, 240_u32),
        (640, 480),
        (1280, 720),
        (1920, 1080),
        (2560, 1440),
        (3840, 2160),
    ];
    let snapshots = [
        EdlFoleyPanelSnapshot::default(),
        make_snapshot(4, 5),
        make_snapshot(16, 16),
        make_snapshot(1000, 1000),
    ];

    for snapshot in &snapshots {
        for (w, h) in viewports {
            let report = build_edl_foley_layout_budget(snapshot, w, h);
            let cmds = build_edl_foley_draw_commands(snapshot, DawThemeId::Dark, w, h);
            assert!(report.within_budget);
            assert_eq!(report.budget_limit, EDL_FOLEY_MARKER_PRIMITIVE_BUDGET);
            assert_eq!(report.total_primitives, cmds.len());
            assert!(report.total_primitives > 0);
            assert!(report.total_primitives <= EDL_FOLEY_MARKER_PRIMITIVE_BUDGET);
            assert_all_colors_are_theme_scoped(&cmds, DawThemeId::Dark);
        }
    }
}

#[test]
fn overflow_snapshot_emits_viewport_clip_notice() {
    let snapshot = make_snapshot(1000, 1000);
    let metrics = EdlFoleyLayoutMetrics::new(1920, 1080);
    let cmds = build_edl_foley_draw_commands(&snapshot, DawThemeId::Dark, 1920, 1080);

    assert!(cmds.len() <= EDL_FOLEY_MARKER_PRIMITIVE_BUDGET);
    assert!(contains_text(
        &cmds,
        &format_overflow_zh(metrics.visible_conform_rows, 1000)
    ));
    assert!(contains_text(
        &cmds,
        &format_overflow_zh(metrics.visible_marker_rows, 1000)
    ));
}

#[test]
fn empty_snapshot_renders_empty_hints_and_blocked_badge() {
    let snapshot = EdlFoleyPanelSnapshot::default();
    let cmds = build_edl_foley_draw_commands(&snapshot, DawThemeId::Light, 1280, 720);

    assert!(cmds.len() <= EDL_FOLEY_MARKER_PRIMITIVE_BUDGET);
    assert!(contains_text(&cmds, COPY_PANEL_TITLE));
    assert!(contains_text(&cmds, COPY_PANEL_SUBTITLE));
    assert!(contains_text(&cmds, COPY_SECTION_CONFORM));
    assert!(contains_text(&cmds, COPY_SECTION_MARKERS));
    assert!(contains_text(&cmds, COPY_SECTION_STRIP));
    assert!(contains_text(&cmds, COPY_EMPTY_CONFORM));
    assert!(contains_text(&cmds, COPY_EMPTY_MARKERS));
    assert!(contains_text(&cmds, COPY_DRY_RUN_BLOCKED));
    assert!(contains_text(&cmds, COPY_FOOTER_HINT));
    assert!(contains_text(&cmds, COPY_BTN_DRY_RUN_EXPORT));
}

#[test]
fn all_four_themes_round_trip_with_studio_theme_tokens() {
    assert_eq!(DawThemeId::ALL.len(), 4);
    let snapshot = make_snapshot(8, 8);
    let mut rendered = Vec::with_capacity(4);

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let colors = EdlFoleyColors::for_theme(theme_id);

        assert_eq!(colors.theme_id, theme_id);
        assert_eq!(colors.transparent, Draw2dColor::Token(Token::NONE));
        assert_eq!(colors.canvas_bg, tokens.surface.canvas.to_draw2d());
        assert_eq!(colors.panel_bg, tokens.surface.panel.to_draw2d());
        assert_eq!(colors.card_bg, tokens.surface.card.to_draw2d());
        assert_eq!(colors.row_alt_bg, tokens.surface.overlay.to_draw2d());
        assert_eq!(colors.border_subtle, tokens.border.subtle.to_draw2d());
        assert_eq!(colors.border_strong, tokens.border.strong.to_draw2d());
        assert_eq!(colors.text_primary, tokens.text.primary.to_draw2d());
        assert_eq!(colors.text_secondary, tokens.text.secondary.to_draw2d());
        assert_eq!(colors.text_on_accent, tokens.text.on_accent.to_draw2d());
        assert_eq!(colors.accent_primary, tokens.accent.primary.to_draw2d());
        assert_eq!(colors.accent_soft, tokens.accent.soft.to_draw2d());
        assert_eq!(colors.status_ok, tokens.status.success.to_draw2d());
        assert_eq!(
            colors.status_ok_soft,
            tokens.status.success_soft.to_draw2d()
        );
        assert_eq!(colors.status_warn, tokens.status.warning.to_draw2d());
        assert_eq!(
            colors.status_warn_soft,
            tokens.status.warning_soft.to_draw2d()
        );
        assert_eq!(colors.lcd_bg, tokens.lcd.background.to_draw2d());
        assert_eq!(colors.lcd_border, tokens.lcd.border.to_draw2d());
        assert_eq!(colors.lcd_digits, tokens.lcd.primary_digits.to_draw2d());
        assert_eq!(
            colors.track_bar_bg,
            tokens.acoustic_meter.track_bg.to_draw2d()
        );
        assert_eq!(
            colors.layer_footsteps,
            tokens.tracks[0].accent_bar.to_draw2d()
        );
        assert_eq!(colors.layer_cloth, tokens.tracks[1].accent_bar.to_draw2d());
        assert_eq!(colors.layer_props, tokens.tracks[2].accent_bar.to_draw2d());
        assert_eq!(
            colors.layer_impacts,
            tokens.tracks[4].accent_bar.to_draw2d()
        );
        assert_eq!(colors.layer_custom, tokens.tracks[6].accent_bar.to_draw2d());

        assert_eq!(colors.layer_color("脚步"), colors.layer_footsteps);
        assert_eq!(colors.layer_color("衣物"), colors.layer_cloth);
        assert_eq!(colors.layer_color("道具"), colors.layer_props);
        assert_eq!(colors.layer_color("撞击"), colors.layer_impacts);
        assert_eq!(colors.layer_color("环境"), colors.layer_custom);

        let cmds = build_edl_foley_draw_commands(&snapshot, theme_id, 1280, 720);
        assert!(cmds.len() <= EDL_FOLEY_MARKER_PRIMITIVE_BUDGET);
        assert_all_colors_are_theme_scoped(&cmds, theme_id);
        rendered.push(cmds);
    }

    assert_ne!(rendered[0], rendered[1]);
    assert_ne!(rendered[0], rendered[2]);
    assert_ne!(rendered[0], rendered[3]);
    assert_ne!(rendered[1], rendered[2]);
    assert_ne!(rendered[1], rendered[3]);
    assert_ne!(rendered[2], rendered[3]);
}

#[test]
fn transparent_fills_and_strokes_use_token_none_exclusively() {
    let snapshot = make_snapshot(6, 6);
    for theme_id in DawThemeId::ALL {
        let cmds = build_edl_foley_draw_commands(&snapshot, theme_id, 1280, 720);
        assert_all_colors_are_theme_scoped(&cmds, theme_id);
        let (transparent_fills, transparent_strokes) = count_transparent_fills_and_strokes(&cmds);
        assert!(transparent_fills > 0);
        assert!(transparent_strokes > 0);
    }
}

#[test]
fn hit_test_covers_filters_confirm_rows_dry_run_and_invalid_coords() {
    let mut snapshot = make_snapshot(6, 10);
    for (w, h) in [(640_u32, 480_u32), (1280, 720), (1920, 1080)] {
        let metrics = EdlFoleyLayoutMetrics::new(w, h);

        for (idx, expected) in MarkerFilterKind::ALL.iter().enumerate() {
            let rect = metrics.filter_button_rect(idx);
            let hit = hit_test_edl_foley_panel(
                &snapshot,
                w,
                h,
                rect.origin.x + rect.size.x * 0.5,
                rect.origin.y + rect.size.y * 0.5,
            );
            assert_eq!(hit, Some(EdlFoleyPanelAction::SetFilter(*expected)));
        }

        let dry_rect = metrics.dry_run_button_rect;
        assert_eq!(
            hit_test_edl_foley_panel(
                &snapshot,
                w,
                h,
                dry_rect.origin.x + dry_rect.size.x * 0.5,
                dry_rect.origin.y + dry_rect.size.y * 0.5,
            ),
            Some(EdlFoleyPanelAction::RunDryRunExport)
        );
    }

    let metrics = EdlFoleyLayoutMetrics::new(1280, 720);
    let row0 = metrics.confirm_button_rect(0);
    assert_eq!(
        hit_test_edl_foley_panel(
            &snapshot,
            1280,
            720,
            row0.origin.x + row0.size.x * 0.5,
            row0.origin.y + row0.size.y * 0.5,
        ),
        Some(EdlFoleyPanelAction::ConfirmMarker(1))
    );

    assert!(apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::SetFilter(MarkerFilterKind::UnconfirmedOnly)
    ));
    let expected_first_unconfirmed = filtered_markers(&snapshot)[0].marker_id;
    assert_eq!(
        hit_test_edl_foley_panel(
            &snapshot,
            1280,
            720,
            row0.origin.x + row0.size.x * 0.5,
            row0.origin.y + row0.size.y * 0.5,
        ),
        Some(EdlFoleyPanelAction::ConfirmMarker(
            expected_first_unconfirmed
        ))
    );

    let bad_coords = [
        (-10.0_f32, 10.0_f32),
        (5000.0, 5000.0),
        (f32::NAN, 20.0),
        (20.0, f32::INFINITY),
        (f32::NEG_INFINITY, f32::NAN),
    ];
    for (x, y) in bad_coords {
        assert_eq!(hit_test_edl_foley_panel(&snapshot, 1280, 720, x, y), None);
    }

    let empty = EdlFoleyPanelSnapshot::default();
    assert_eq!(
        hit_test_edl_foley_panel(
            &empty,
            1280,
            720,
            row0.origin.x + row0.size.x * 0.5,
            row0.origin.y + row0.size.y * 0.5,
        ),
        None
    );
}

#[test]
fn state_transitions_and_dry_run_export_gate_work_deterministically() {
    let mut empty = EdlFoleyPanelSnapshot::default();
    assert!(!apply_edl_foley_action(
        &mut empty,
        EdlFoleyPanelAction::RunDryRunExport
    ));
    assert!(!empty.dry_run_ready);

    let mut snapshot = make_snapshot(10, 15);
    assert_eq!(aligned_conform_count(&snapshot), 6);
    assert_eq!(unaligned_conform_count(&snapshot), 4);
    assert_eq!(
        aligned_conform_count(&snapshot) + unaligned_conform_count(&snapshot),
        10
    );

    for (idx, filter) in MarkerFilterKind::ALL.iter().enumerate() {
        assert_eq!(filter.index(), idx);
        let changed =
            apply_edl_foley_action(&mut snapshot, EdlFoleyPanelAction::SetFilter(*filter));
        if idx == 0 {
            assert!(!changed);
        } else {
            assert!(changed);
            assert!(!apply_edl_foley_action(
                &mut snapshot,
                EdlFoleyPanelAction::SetFilter(*filter)
            ));
        }
        assert_eq!(snapshot.filter, *filter);
    }

    assert!(apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::SetFilter(MarkerFilterKind::Footsteps)
    ));
    assert_eq!(filtered_markers(&snapshot).len(), 3);
    assert!(apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::SetFilter(MarkerFilterKind::Cloth)
    ));
    assert_eq!(filtered_markers(&snapshot).len(), 3);
    assert!(apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::SetFilter(MarkerFilterKind::Props)
    ));
    assert_eq!(filtered_markers(&snapshot).len(), 3);
    assert!(apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::SetFilter(MarkerFilterKind::Impacts)
    ));
    assert_eq!(filtered_markers(&snapshot).len(), 3);

    let confirmed_before = confirmed_marker_count(&snapshot);
    assert!(!apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::ConfirmMarker(9999)
    ));
    assert!(apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::ConfirmMarker(2)
    ));
    assert_eq!(confirmed_marker_count(&snapshot), confirmed_before + 1);
    assert!(!apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::ConfirmMarker(2)
    ));

    assert!(!apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::RunDryRunExport
    ));
    for row in &mut snapshot.conform_rows {
        row.aligned = true;
    }
    assert!(!apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::RunDryRunExport
    ));
    for row in &mut snapshot.marker_rows {
        row.confirmed = true;
    }
    assert!(apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::RunDryRunExport
    ));
    assert!(snapshot.dry_run_ready);
    assert!(!apply_edl_foley_action(
        &mut snapshot,
        EdlFoleyPanelAction::RunDryRunExport
    ));

    let ready_cmds = build_edl_foley_draw_commands(&snapshot, DawThemeId::Dark, 1280, 720);
    assert!(contains_text(&ready_cmds, COPY_DRY_RUN_READY));
    assert!(contains_text(&ready_cmds, COPY_BTN_CONFIRMED));
    assert!(contains_text(&ready_cmds, COPY_ALIGNED_BADGE));
}

#[test]
fn ui_copy_catalog_is_100_percent_simplified_chinese_and_unique() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for (idx, entry) in UI_COPY_CATALOG.iter().enumerate() {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        for other in &UI_COPY_CATALOG[idx + 1..] {
            assert_ne!(entry, other);
        }
    }

    for (idx, filter) in MarkerFilterKind::ALL.iter().enumerate() {
        let label = marker_filter_label_zh(*filter);
        assert!(!label.trim().is_empty());
        assert!(
            label
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!label.chars().any(|ch| ch.is_ascii_alphabetic()));
        for other_filter in &MarkerFilterKind::ALL[idx + 1..] {
            assert_ne!(label, marker_filter_label_zh(*other_filter));
        }
    }

    assert_eq!(format_alignment_summary_zh(6, 4), "对齐 6 · 偏差 4");
    assert_eq!(format_marker_count_zh(12, 100), "显示 12 / 共 100 条");
    assert_eq!(
        format_overflow_zh(16, 1000),
        "已按视口裁剪显示 16 / 1000 条"
    );

    let snapshot = make_snapshot(4, 4);
    let cmds = build_edl_foley_draw_commands(&snapshot, DawThemeId::Dark, 1280, 720);
    assert!(contains_text(&cmds, COPY_UNALIGNED_BADGE));
    assert!(contains_text(&cmds, COPY_BTN_CONFIRM));
}
