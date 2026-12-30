use unbound_daw::views::ai_assist_ab_preview_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BTN_COMMIT_DRAFT, COPY_BTN_RESTORE_SELECTED,
    COPY_DIFF_EMPTY, COPY_LOUDNESS_MATCH_LABEL, COPY_LOUDNESS_MATCH_OFF, COPY_LOUDNESS_MATCH_ON,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_SLOT_ACTIVE_BADGE_A, COPY_SLOT_ACTIVE_BADGE_B,
    COPY_SLOT_BASELINE_A, COPY_SLOT_TWEAKED_B, COPY_SNAPSHOT_CURRENT_BADGE,
    COPY_SNAPSHOT_SELECTED_BADGE, COPY_STATUS_COMMIT_BLOCKED, COPY_STATUS_COMMITTED,
    COPY_STATUS_LOUDNESS_OFF, COPY_STATUS_LOUDNESS_ON, COPY_STATUS_READY,
    COPY_STATUS_RESTORE_BLOCKED, COPY_STATUS_RESTORED, COPY_STATUS_SWITCHED_A,
    COPY_STATUS_SWITCHED_B, COPY_TIMELINE_EMPTY, UI_COPY_CATALOG, format_diff_count_badge,
    format_diff_overflow, format_snapshot_count_badge, format_snapshot_param_count,
    format_snapshot_sequence, format_trim_db,
};
use unbound_daw::views::ai_assist_ab_preview_ui::layout::rect_contains;
use unbound_daw::views::ai_assist_ab_preview_ui::{
    AB_SWITCH_BAR_BUDGET, ACTION_BAR_BUDGET, AiAssistAbColors, AiAssistAbLayout,
    COMBINED_UI_BUDGET_CEILING, COMBINED_W4_BUDGET_ALLOCATION, DIFF_TABLE_BUDGET,
    KEY_AI_ASSIST_AB_CANVAS, KEY_AI_ASSIST_AB_ROOT, MAX_VISIBLE_DIFF_ROWS,
    MAX_VISIBLE_SNAPSHOT_NODES, MIN_VIEWPORT_HEIGHT, MIN_VIEWPORT_WIDTH,
    MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET, MixAbActionOutcome, MixAbDiffEntry, MixAbHitTarget,
    MixAbRollbackEvent, MixAbRollbackViewModel, MixAbSlotDisplay, MixRollbackEntry,
    TIMELINE_BUDGET, build_ai_assist_ab_preview_commands, render_mix_ab_rollback_panel,
    sample_demo_view_model,
};
use unbound_daw::views::studio_theme::contrast::contrast_ratio;
use unbound_daw::views::studio_theme::preset::StudioThemeId;
use unbound_daw::views::studio_theme::ssot::DawThemeId;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

fn rect_is_finite(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
}

fn rect_center(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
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

fn leaked_dev_tokens() -> [&'static str; 18] {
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
        concat!(".r", "s"),
        concat!("cra", "tes/"),
        concat!("sr", "c/"),
    ]
}

fn assert_no_leaked_dev_copy(text: &str) {
    for token in leaked_dev_tokens() {
        assert!(!text.contains(token), "leaked token '{token}' in: {text}");
    }
}

fn assert_commands_finite_and_clean(commands: &[Draw2dCommand]) {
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

fn rounded_rect_fill_at(commands: &[Draw2dCommand], target: Rect) -> Option<Draw2dColor> {
    for cmd in commands {
        if let Draw2dCommand::RoundedRect { rect, fill, .. } = cmd {
            let same_origin = (rect.origin.x - target.origin.x).abs() <= 1e-3
                && (rect.origin.y - target.origin.y).abs() <= 1e-3;
            let same_size = (rect.size.x - target.size.x).abs() <= 1e-3
                && (rect.size.y - target.size.y).abs() <= 1e-3;
            if same_origin && same_size {
                return Some(*fill);
            }
        }
    }
    None
}

fn make_diff_entry(idx: usize, delta_text: &str) -> MixAbDiffEntry {
    MixAbDiffEntry {
        canonical_key: format!("track_{idx}:eq:band_{idx}"),
        track_label: format!("轨道 {}", idx + 1),
        param_label: String::from("增益微调"),
        before_text: String::from("-2.0 分贝"),
        after_text: String::from("-1.5 分贝"),
        delta_text: String::from(delta_text),
    }
}

fn make_snapshot_entry(seq: u64, is_current: bool) -> MixRollbackEntry {
    MixRollbackEntry {
        snapshot_id: format!("snap-{seq:02}"),
        sequence_no: seq,
        label: format!("快照节点 {seq}"),
        param_count: (seq as usize) + 2,
        is_current,
    }
}

#[test]
fn ab_slot_switching_updates_state_copy_and_active_fill() {
    let mut vm = sample_demo_view_model();
    let colors = AiAssistAbColors::for_theme(DawThemeId::Dark);
    let layout = AiAssistAbLayout::compute(
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        vm.visible_diff_count(),
        vm.visible_snapshot_count(),
    );

    assert_eq!(vm.active_slot, MixAbSlotDisplay::TweakedB);
    let (cmds_b, stats_b) =
        build_ai_assist_ab_preview_commands(&vm, DawThemeId::Dark, 1280.0, 720.0);
    let texts_b = collect_rendered_texts(&cmds_b);
    assert!(texts_b.iter().any(|t| t.contains(COPY_SLOT_ACTIVE_BADGE_B)));
    assert!(!texts_b.iter().any(|t| t.contains(COPY_SLOT_ACTIVE_BADGE_A)));
    assert_eq!(
        rounded_rect_fill_at(&cmds_b, layout.slot_a_rect),
        Some(AiAssistAbColors::draw2d(colors.card_bg))
    );
    assert_eq!(
        rounded_rect_fill_at(&cmds_b, layout.slot_b_rect),
        Some(AiAssistAbColors::draw2d(colors.accent_primary))
    );

    let out_a = vm.apply_event(MixAbRollbackEvent::SwitchSlot(MixAbSlotDisplay::BaselineA));
    assert_eq!(
        out_a,
        MixAbActionOutcome::StateChanged {
            status_text: COPY_STATUS_SWITCHED_A,
        }
    );
    assert_eq!(vm.active_slot, MixAbSlotDisplay::BaselineA);
    assert!(vm.loudness_match_enabled);
    assert_eq!(vm.selected_snapshot_id.as_deref(), Some("snap-06"));
    assert!(vm.can_commit_draft);

    let (cmds_a, stats_a) =
        build_ai_assist_ab_preview_commands(&vm, DawThemeId::Dark, 1280.0, 720.0);
    let texts_a = collect_rendered_texts(&cmds_a);
    assert!(texts_a.iter().any(|t| t.contains(COPY_SLOT_ACTIVE_BADGE_A)));
    assert!(!texts_a.iter().any(|t| t.contains(COPY_SLOT_ACTIVE_BADGE_B)));
    assert_eq!(
        rounded_rect_fill_at(&cmds_a, layout.slot_a_rect),
        Some(AiAssistAbColors::draw2d(colors.accent_primary))
    );
    assert_eq!(
        rounded_rect_fill_at(&cmds_a, layout.slot_b_rect),
        Some(AiAssistAbColors::draw2d(colors.card_bg))
    );
    assert_eq!(stats_a.total_primitives, stats_b.total_primitives);

    let out_a_again = vm.apply_event(MixAbRollbackEvent::SwitchSlot(MixAbSlotDisplay::BaselineA));
    assert_eq!(
        out_a_again,
        MixAbActionOutcome::StateChanged {
            status_text: COPY_STATUS_SWITCHED_A,
        }
    );
    assert_eq!(vm.active_slot, MixAbSlotDisplay::BaselineA);

    let out_b = vm.apply_event(MixAbRollbackEvent::SwitchSlot(MixAbSlotDisplay::TweakedB));
    assert_eq!(
        out_b,
        MixAbActionOutcome::StateChanged {
            status_text: COPY_STATUS_SWITCHED_B,
        }
    );
    assert_eq!(vm.active_slot, MixAbSlotDisplay::TweakedB);
}

#[test]
fn loudness_match_toggle_commit_and_restore_state_machine() {
    let mut vm = MixAbRollbackViewModel::default();
    assert_eq!(vm.active_slot, MixAbSlotDisplay::BaselineA);
    assert!(vm.loudness_match_enabled);
    assert_eq!(vm.status_message(), COPY_STATUS_COMMIT_BLOCKED);
    assert!(!vm.can_restore_selected());
    assert_eq!(vm.selected_snapshot_index(), None);

    assert_eq!(
        vm.apply_event(MixAbRollbackEvent::CommitDraft),
        MixAbActionOutcome::Blocked {
            status_text: COPY_STATUS_COMMIT_BLOCKED,
        }
    );
    assert_eq!(
        vm.apply_event(MixAbRollbackEvent::RestoreSelectedSnapshot),
        MixAbActionOutcome::Blocked {
            status_text: COPY_STATUS_RESTORE_BLOCKED,
        }
    );

    let out_off = vm.apply_event(MixAbRollbackEvent::ToggleLoudnessMatch);
    assert_eq!(
        out_off,
        MixAbActionOutcome::StateChanged {
            status_text: COPY_STATUS_LOUDNESS_OFF,
        }
    );
    assert!(!vm.loudness_match_enabled);

    let (cmds_off, _) =
        build_ai_assist_ab_preview_commands(&vm, DawThemeId::Light, 1280.0, 720.0);
    let expected_off = format!("{COPY_LOUDNESS_MATCH_LABEL} {COPY_LOUDNESS_MATCH_OFF}");
    assert!(
        collect_rendered_texts(&cmds_off)
            .iter()
            .any(|t| *t == expected_off)
    );

    let out_on = vm.apply_event(MixAbRollbackEvent::ToggleLoudnessMatch);
    assert_eq!(
        out_on,
        MixAbActionOutcome::StateChanged {
            status_text: COPY_STATUS_LOUDNESS_ON,
        }
    );
    assert!(vm.loudness_match_enabled);

    let (cmds_on, _) = build_ai_assist_ab_preview_commands(&vm, DawThemeId::Light, 1280.0, 720.0);
    let expected_on = format!("{COPY_LOUDNESS_MATCH_LABEL} {COPY_LOUDNESS_MATCH_ON}");
    assert!(
        collect_rendered_texts(&cmds_on)
            .iter()
            .any(|t| *t == expected_on)
    );

    vm.rollback_entries = vec![
        make_snapshot_entry(1, false),
        make_snapshot_entry(2, false),
        make_snapshot_entry(3, true),
    ];
    vm.selected_snapshot_id = Some(String::from("snap-missing"));
    assert_eq!(vm.selected_snapshot_index(), None);
    assert!(!vm.can_restore_selected());
    assert_eq!(
        vm.apply_event(MixAbRollbackEvent::RestoreSelectedSnapshot),
        MixAbActionOutcome::Blocked {
            status_text: COPY_STATUS_RESTORE_BLOCKED,
        }
    );

    assert_eq!(
        vm.apply_event(MixAbRollbackEvent::SelectSnapshot(1)),
        MixAbActionOutcome::StateChanged {
            status_text: COPY_STATUS_READY,
        }
    );
    assert_eq!(vm.selected_snapshot_id.as_deref(), Some("snap-02"));
    assert_eq!(vm.selected_snapshot_index(), Some(1));
    assert!(vm.can_restore_selected());
    assert_eq!(vm.status_message(), COPY_STATUS_READY);
    assert_eq!(
        vm.apply_event(MixAbRollbackEvent::RestoreSelectedSnapshot),
        MixAbActionOutcome::RestoreRequested {
            snapshot_index: 1,
            status_text: COPY_STATUS_RESTORED,
        }
    );

    vm.can_commit_draft = true;
    assert_eq!(
        vm.apply_event(MixAbRollbackEvent::CommitDraft),
        MixAbActionOutcome::CommitRequested {
            status_text: COPY_STATUS_COMMITTED,
        }
    );
}

#[test]
fn four_themes_are_distinct_accessible_and_within_budgets() {
    let vm = sample_demo_view_model();
    let palettes: Vec<AiAssistAbColors> = DawThemeId::ALL
        .into_iter()
        .map(AiAssistAbColors::for_theme)
        .collect();
    let studio_ids = [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ];
    for sid in studio_ids {
        let mapped = AiAssistAbColors::for_studio_theme(sid);
        let direct = AiAssistAbColors::for_theme(DawThemeId::from_studio_theme_id(sid));
        assert_eq!(mapped, direct);
    }

    for lhs in 0..palettes.len() {
        let ratio = contrast_ratio(palettes[lhs].text_primary, palettes[lhs].panel_bg);
        assert!(
            ratio >= 4.5,
            "theme {:?} contrast {ratio:.2} below 4.5",
            palettes[lhs].theme_id
        );
        for rhs in (lhs + 1)..palettes.len() {
            assert_ne!(palettes[lhs].canvas_bg, palettes[rhs].canvas_bg);
            assert_ne!(palettes[lhs].panel_bg, palettes[rhs].panel_bg);
        }
    }

    let mut baseline_count = None;
    let mut root_fills = Vec::new();
    for theme_id in DawThemeId::ALL {
        let (cmds, stats) =
            build_ai_assist_ab_preview_commands(&vm, theme_id, 1280.0, 720.0);
        assert_eq!(cmds.len(), stats.total_primitives);
        assert!(stats.total_primitives > 0);
        assert!(stats.switch_bar_primitives <= AB_SWITCH_BAR_BUDGET);
        assert!(stats.diff_table_primitives <= DIFF_TABLE_BUDGET);
        assert!(stats.timeline_primitives <= TIMELINE_BUDGET);
        assert!(stats.action_bar_primitives <= ACTION_BAR_BUDGET);
        assert!(stats.total_primitives <= MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET);
        assert_eq!(
            1 + stats.switch_bar_primitives
                + stats.diff_table_primitives
                + stats.timeline_primitives
                + stats.action_bar_primitives,
            stats.total_primitives
        );
        assert_eq!(
            render_mix_ab_rollback_panel(&vm, theme_id, 1280.0, 720.0),
            stats.total_primitives
        );
        assert_commands_finite_and_clean(&cmds);

        let count = stats.total_primitives;
        match baseline_count {
            None => baseline_count = Some(count),
            Some(expected) => assert_eq!(count, expected),
        }

        if let Some(fill) = rounded_rect_fill_at(&cmds, Rect::new(0.0, 0.0, 1280.0, 720.0)) {
            root_fills.push(fill);
        }
    }

    assert_eq!(root_fills.len(), 4);
    for lhs in 0..root_fills.len() {
        for rhs in (lhs + 1)..root_fills.len() {
            assert_ne!(root_fills[lhs], root_fills[rhs]);
        }
    }
    assert!(
        COMBINED_W4_BUDGET_ALLOCATION + MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET
            <= COMBINED_UI_BUDGET_CEILING
    );
}

#[test]
fn copy_catalog_and_formatters_enforce_simplified_chinese_without_leaks() {
    assert!(UI_COPY_CATALOG.len() >= 30);
    assert_ne!(KEY_AI_ASSIST_AB_ROOT, 0);
    assert_ne!(KEY_AI_ASSIST_AB_CANVAS, 0);
    assert_ne!(KEY_AI_ASSIST_AB_ROOT, KEY_AI_ASSIST_AB_CANVAS);

    let mut seen_keys: Vec<&str> = Vec::with_capacity(UI_COPY_CATALOG.len());
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.trim().is_empty());
        assert!(!seen_keys.contains(key), "duplicate copy key: {key}");
        seen_keys.push(key);
        assert!(!value.trim().is_empty());
        assert!(has_cjk(value), "entry {key} missing CJK: {value}");
        assert_no_leaked_dev_copy(value);
    }

    for constant in [
        COPY_PANEL_TITLE,
        COPY_PANEL_SUBTITLE,
        COPY_ACC_ROOT,
        COPY_ACC_CANVAS,
        COPY_SLOT_BASELINE_A,
        COPY_SLOT_TWEAKED_B,
        COPY_DIFF_EMPTY,
        COPY_TIMELINE_EMPTY,
        COPY_SNAPSHOT_CURRENT_BADGE,
        COPY_SNAPSHOT_SELECTED_BADGE,
        COPY_BTN_COMMIT_DRAFT,
        COPY_BTN_RESTORE_SELECTED,
    ] {
        assert!(has_cjk(constant));
        assert_no_leaked_dev_copy(constant);
    }

    assert_eq!(format_trim_db(0.0), "补偿 0.0 分贝");
    assert_eq!(format_trim_db(-0.0), "补偿 0.0 分贝");
    assert_eq!(format_trim_db(1.25), "补偿 +1.2 分贝");
    assert_eq!(format_trim_db(-0.6), "补偿 -0.6 分贝");
    assert_eq!(format_trim_db(f32::NAN), "补偿 0.0 分贝");
    assert_eq!(format_trim_db(f32::INFINITY), "补偿 0.0 分贝");
    assert_eq!(format_trim_db(f32::NEG_INFINITY), "补偿 0.0 分贝");

    assert_eq!(format_diff_count_badge(5, 5), "共 5 项变更");
    assert_eq!(format_diff_count_badge(10, 14), "显示 10 项，共 14 项");
    assert_eq!(format_diff_overflow(4), "另有 4 项参数变更未展开");
    assert_eq!(format_snapshot_sequence(3), "第 3 版");
    assert_eq!(format_snapshot_param_count(8), "8 项参数");
    assert_eq!(format_snapshot_count_badge(6, 6), "共 6 个快照");
    assert_eq!(format_snapshot_count_badge(8, 12), "最近 8 版，共 12 版");

    for formatted in [
        format_trim_db(0.5),
        format_diff_count_badge(10, 12),
        format_diff_overflow(2),
        format_snapshot_sequence(1),
        format_snapshot_param_count(4),
        format_snapshot_count_badge(8, 10),
    ] {
        assert!(has_cjk(&formatted));
        assert_no_leaked_dev_copy(&formatted);
    }
}

#[test]
fn empty_and_overflow_lists_clamp_caps_and_render_boundary_copy() {
    let empty_vm = MixAbRollbackViewModel::default();
    assert_eq!(empty_vm.visible_diff_count(), 0);
    assert_eq!(empty_vm.overflow_diff_count(), 0);
    assert_eq!(empty_vm.visible_snapshot_count(), 0);

    let (empty_cmds, empty_stats) =
        build_ai_assist_ab_preview_commands(&empty_vm, DawThemeId::Dark, 1280.0, 720.0);
    assert!(empty_stats.total_primitives <= MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET);
    assert_commands_finite_and_clean(&empty_cmds);
    let empty_texts = collect_rendered_texts(&empty_cmds);
    assert!(empty_texts.contains(&COPY_DIFF_EMPTY));
    assert!(empty_texts.contains(&COPY_TIMELINE_EMPTY));

    let overflow_diffs = (0..(MAX_VISIBLE_DIFF_ROWS + 7))
        .map(|idx| match idx % 3 {
            0 => make_diff_entry(idx, "+0.5 分贝"),
            1 => make_diff_entry(idx, "-0.8 分贝"),
            _ => make_diff_entry(idx, "0.0 分贝"),
        })
        .collect();
    let overflow_snaps = (1..=(MAX_VISIBLE_SNAPSHOT_NODES + 5))
        .map(|seq| make_snapshot_entry(seq as u64, seq == MAX_VISIBLE_SNAPSHOT_NODES + 5))
        .collect();
    let overflow_vm = MixAbRollbackViewModel {
        active_slot: MixAbSlotDisplay::TweakedB,
        loudness_match_enabled: true,
        loudness_trim_db: f32::NAN,
        diff_entries: overflow_diffs,
        rollback_entries: overflow_snaps,
        selected_snapshot_id: Some(String::from("snap-02")),
        can_commit_draft: true,
    };

    assert_eq!(overflow_vm.visible_diff_count(), MAX_VISIBLE_DIFF_ROWS);
    assert_eq!(overflow_vm.overflow_diff_count(), 7);
    assert_eq!(
        overflow_vm.visible_snapshot_count(),
        MAX_VISIBLE_SNAPSHOT_NODES
    );

    let (over_cmds, over_stats) =
        build_ai_assist_ab_preview_commands(&overflow_vm, DawThemeId::HighContrast, 1280.0, 720.0);
    assert!(over_stats.total_primitives <= MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET);
    assert_commands_finite_and_clean(&over_cmds);
    let over_texts = collect_rendered_texts(&over_cmds);
    assert!(over_texts.contains(&format_diff_overflow(7).as_str()));
    assert!(over_texts.contains(&"补偿 0.0 分贝"));
}

#[test]
fn viewport_boundaries_and_non_finite_rects_stay_safe_and_non_overlapping() {
    let cases = [
        Rect::new(0.0, 0.0, 0.0, 0.0),
        Rect::new(-20.0, -10.0, 320.0, 240.0),
        Rect::new(0.0, 0.0, 800.0, 560.0),
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        Rect::new(0.0, 0.0, 3840.0, 2160.0),
        Rect::new(f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN),
    ];

    for viewport in cases {
        let layout = AiAssistAbLayout::compute(
            viewport,
            MAX_VISIBLE_DIFF_ROWS + 4,
            MAX_VISIBLE_SNAPSHOT_NODES + 4,
        );
        assert!(rect_is_finite(layout.root_rect));
        assert!(layout.root_rect.size.x >= MIN_VIEWPORT_WIDTH);
        assert!(layout.root_rect.size.y >= MIN_VIEWPORT_HEIGHT);
        assert!(rect_within(layout.switch_bar_rect, layout.root_rect));
        assert!(rect_within(layout.diff_table_rect, layout.root_rect));
        assert!(rect_within(layout.timeline_rect, layout.root_rect));
        assert!(rect_within(layout.action_bar_rect, layout.root_rect));
        assert!(!rects_overlap(layout.diff_table_rect, layout.timeline_rect));
        assert!(!rects_overlap(layout.switch_bar_rect, layout.diff_table_rect));
        assert!(!rects_overlap(layout.diff_table_rect, layout.action_bar_rect));
        assert!(!rects_overlap(layout.timeline_rect, layout.action_bar_rect));
        assert!(layout.diff_row_rects.len() <= MAX_VISIBLE_DIFF_ROWS);
        assert!(layout.snapshot_node_rects.len() <= MAX_VISIBLE_SNAPSHOT_NODES);
    }

    let stacked = AiAssistAbLayout::compute(Rect::new(0.0, 0.0, 800.0, 600.0), 4, 4);
    assert!(
        stacked.timeline_rect.origin.y
            >= stacked.diff_table_rect.origin.y + stacked.diff_table_rect.size.y
    );

    let wide = AiAssistAbLayout::compute(Rect::new(0.0, 0.0, 1280.0, 720.0), 4, 4);
    assert!(
        wide.timeline_rect.origin.x >= wide.diff_table_rect.origin.x + wide.diff_table_rect.size.x
    );
}

#[test]
fn hit_test_and_select_snapshot_bounds_reject_invalid_inputs() {
    let mut vm = sample_demo_view_model();
    let layout = AiAssistAbLayout::compute(
        Rect::new(0.0, 0.0, 1280.0, 760.0),
        vm.visible_diff_count(),
        vm.visible_snapshot_count(),
    );

    assert_eq!(
        layout.hit_test(rect_center(layout.slot_a_rect)),
        Some(MixAbHitTarget::SlotBaselineA)
    );
    assert_eq!(
        layout.hit_test(rect_center(layout.slot_b_rect)),
        Some(MixAbHitTarget::SlotTweakedB)
    );
    assert_eq!(
        layout.hit_test(rect_center(layout.loudness_toggle_rect)),
        Some(MixAbHitTarget::LoudnessMatchToggle)
    );
    assert_eq!(
        layout.hit_test(rect_center(layout.commit_button_rect)),
        Some(MixAbHitTarget::CommitDraftButton)
    );
    assert_eq!(
        layout.hit_test(rect_center(layout.restore_button_rect)),
        Some(MixAbHitTarget::RestoreSelectedButton)
    );

    for (idx, row_rect) in layout.diff_row_rects.iter().enumerate() {
        assert_eq!(
            layout.hit_test(rect_center(*row_rect)),
            Some(MixAbHitTarget::DiffRow(idx))
        );
    }
    for (idx, node_rect) in layout.snapshot_node_rects.iter().enumerate() {
        assert_eq!(
            layout.hit_test(rect_center(*node_rect)),
            Some(MixAbHitTarget::SnapshotNode(idx))
        );
    }

    assert!(rect_contains(layout.slot_a_rect, layout.slot_a_rect.origin));
    assert!(!rect_contains(
        layout.slot_a_rect,
        Vec2::new(layout.slot_a_rect.origin.x - 0.1, layout.slot_a_rect.origin.y)
    ));
    assert_eq!(layout.hit_test(Vec2::new(f32::NAN, 10.0)), None);
    assert_eq!(layout.hit_test(Vec2::new(10.0, f32::INFINITY)), None);
    assert_eq!(layout.hit_test(Vec2::new(-5.0, 5.0)), None);
    assert_eq!(layout.hit_test(Vec2::new(9000.0, 9000.0)), None);

    let len = vm.rollback_entries.len();
    for bad_idx in [len, len + 10, usize::MAX] {
        assert_eq!(
            vm.apply_event(MixAbRollbackEvent::SelectSnapshot(bad_idx)),
            MixAbActionOutcome::Blocked {
                status_text: COPY_STATUS_RESTORE_BLOCKED,
            }
        );
    }
    assert_eq!(vm.selected_snapshot_id.as_deref(), Some("snap-06"));
}
