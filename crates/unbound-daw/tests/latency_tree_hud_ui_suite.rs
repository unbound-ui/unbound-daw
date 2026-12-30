mod views {
    pub mod studio_theme {
        pub use unbound_daw::views::studio_theme::palette;
        pub use unbound_daw::views::studio_theme::ssot;
    }

    #[path = "../src/views/latency_tree_hud_ui/mod.rs"]
    pub mod latency_tree_hud_ui;
}

use unbound_ui::widgets::Draw2dCommand;
use views::latency_tree_hud_ui::copy::{
    COPY_ALERT_CRITICAL_PREFIX, COPY_ALERT_CRITICAL_SUFFIX, COPY_ALERT_OK,
    COPY_ALERT_WARNING_PREFIX, COPY_ALERT_WARNING_SUFFIX, COPY_BTN_CYCLE_THEME,
    COPY_BTN_UNIT_TO_MS, COPY_BTN_UNIT_TO_SAMPLES, COPY_BTN_WARNING_ONLY_OFF,
    COPY_BTN_WARNING_ONLY_ON, COPY_EMPTY_LIST, COPY_KIND_AUX, COPY_KIND_BUS, COPY_KIND_MASTER,
    COPY_KIND_PLUGIN, COPY_KIND_TRACK, COPY_STATUS_CRITICAL, COPY_STATUS_NORMAL,
    COPY_STATUS_WARNING, COPY_SUMMARY_CRITICAL, COPY_SUMMARY_NODES, COPY_SUMMARY_WARNING,
    COPY_THEME_DARK, COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT, COPY_THEME_WARM_ANALOG,
    COPY_UNIT_HZ, COPY_UNIT_MS, COPY_UNIT_SAMPLES, format_alert_message, format_count_label,
    format_ms, format_sample_rate, format_samples,
};
use views::latency_tree_hud_ui::{
    DEFAULT_SAMPLE_RATE_HZ, LatencyDisplayUnit, LatencyNodeKind, LatencySeverity,
    LatencyTreeHudAction, LatencyTreeHudState, LatencyTreeNode, MAX_LATENCY_TREE_HUD_COMMANDS,
    UI_COPY_CATALOG, compute_latency_tree_hud_layout, hit_test_latency_tree_hud,
    render_latency_tree_hud_commands, render_latency_tree_hud_for_theme,
};
use views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn collect_rendered_texts(cmds: &[Draw2dCommand]) -> Vec<String> {
    let mut texts = Vec::new();
    for cmd in cmds {
        if let Draw2dCommand::Text { text, .. } = cmd {
            texts.push(text.clone());
        }
    }
    texts
}

fn contains_exact_text(texts: &[String], target: &str) -> bool {
    texts.iter().any(|entry| entry == target)
}

fn contains_substring_text(texts: &[String], needle: &str) -> bool {
    texts.iter().any(|entry| entry.contains(needle))
}

fn first_rounded_rect_fill_debug(cmds: &[Draw2dCommand]) -> Option<String> {
    for cmd in cmds {
        if let Draw2dCommand::RoundedRect { fill, .. } = cmd {
            return Some(format!("{fill:?}"));
        }
    }
    None
}

fn is_cjk_ideograph(ch: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&ch)
}

#[test]
fn copy_catalog_has_exact_57_simplified_chinese_entries() {
    assert_eq!(UI_COPY_CATALOG.len(), 57);
    let mut distinct: Vec<&str> = Vec::new();
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert!(entry.chars().any(is_cjk_ideograph));
        if !distinct.contains(entry) {
            distinct.push(entry);
        }
    }
    assert_eq!(distinct.len(), 55);
    assert_eq!(COPY_SUMMARY_WARNING, COPY_STATUS_WARNING);
    assert_eq!(COPY_SUMMARY_CRITICAL, COPY_STATUS_CRITICAL);

    assert_eq!(LatencyNodeKind::Master.label_zh(), COPY_KIND_MASTER);
    assert_eq!(LatencyNodeKind::Bus.label_zh(), COPY_KIND_BUS);
    assert_eq!(LatencyNodeKind::Aux.label_zh(), COPY_KIND_AUX);
    assert_eq!(LatencyNodeKind::Track.label_zh(), COPY_KIND_TRACK);
    assert_eq!(LatencyNodeKind::InsertPlugin.label_zh(), COPY_KIND_PLUGIN);

    assert_eq!(LatencySeverity::Normal.label_zh(), COPY_STATUS_NORMAL);
    assert_eq!(LatencySeverity::Warning.label_zh(), COPY_STATUS_WARNING);
    assert_eq!(LatencySeverity::Critical.label_zh(), COPY_STATUS_CRITICAL);
}

#[test]
fn copy_formatters_emit_chinese_and_sanitize_non_finite() {
    assert_eq!(format_ms(0.0), format!("0.00 {COPY_UNIT_MS}"));
    assert_eq!(format_ms(-3.5), format!("0.00 {COPY_UNIT_MS}"));
    assert_eq!(format_ms(f32::NAN), format!("0.00 {COPY_UNIT_MS}"));
    assert_eq!(format_ms(f32::INFINITY), format!("0.00 {COPY_UNIT_MS}"));
    assert_eq!(format_ms(12.34), format!("12.34 {COPY_UNIT_MS}"));

    assert_eq!(format_samples(0), format!("0 {COPY_UNIT_SAMPLES}"));
    assert_eq!(format_samples(1344), format!("1344 {COPY_UNIT_SAMPLES}"));
    assert!(format_sample_rate(48_000).contains(COPY_UNIT_HZ));
    assert!(format_sample_rate(48_000).contains("48000"));
    assert_eq!(
        format_count_label(COPY_SUMMARY_NODES, 8),
        format!("{COPY_SUMMARY_NODES} 8")
    );

    assert_eq!(format_alert_message(0, 0), COPY_ALERT_OK);
    let warn_msg = format_alert_message(2, 0);
    assert!(warn_msg.starts_with(COPY_ALERT_WARNING_PREFIX));
    assert!(warn_msg.ends_with(COPY_ALERT_WARNING_SUFFIX));
    assert!(warn_msg.contains('2'));

    let crit_msg = format_alert_message(2, 1);
    assert!(crit_msg.starts_with(COPY_ALERT_CRITICAL_PREFIX));
    assert!(crit_msg.ends_with(COPY_ALERT_CRITICAL_SUFFIX));
    assert!(crit_msg.contains('1'));
}

#[test]
fn four_themes_cycle_and_render_distinct_themed_commands() {
    let mut state = LatencyTreeHudState::default();
    let expected_labels = [
        (DawThemeId::Dark, COPY_THEME_DARK),
        (DawThemeId::Light, COPY_THEME_LIGHT),
        (DawThemeId::WarmAnalog, COPY_THEME_WARM_ANALOG),
        (DawThemeId::HighContrast, COPY_THEME_HIGH_CONTRAST),
    ];

    let layout = compute_latency_tree_hud_layout(&state, 960.0, 620.0);
    let theme_hit = hit_test_latency_tree_hud(
        &state,
        960.0,
        620.0,
        layout.theme_button_rect.origin.x + 8.0,
        layout.theme_button_rect.origin.y + 8.0,
    );
    assert_eq!(theme_hit, Some(LatencyTreeHudAction::CycleTheme));

    let mut visited_themes = Vec::new();
    let mut canvas_fills = Vec::new();

    for (expected_theme, expected_label) in expected_labels {
        assert_eq!(state.theme_id, expected_theme);
        let tokens = StudioThemeTokens::for_theme(expected_theme);
        let direct = render_latency_tree_hud_commands(&state, tokens, 960.0, 620.0);
        let wrapped = render_latency_tree_hud_for_theme(&state, 960.0, 620.0);
        assert!(!direct.is_empty());
        assert_eq!(direct.len(), wrapped.len());
        assert!(direct.len() <= MAX_LATENCY_TREE_HUD_COMMANDS);

        let texts = collect_rendered_texts(&direct);
        let expected_button = format!("{COPY_BTN_CYCLE_THEME}·{expected_label}");
        assert!(contains_exact_text(&texts, &expected_button));

        let fill_debug = first_rounded_rect_fill_debug(&direct);
        assert!(fill_debug.is_some());
        if let Some(fill) = fill_debug {
            canvas_fills.push(fill);
        }

        visited_themes.push(state.theme_id);
        state.apply_action(LatencyTreeHudAction::CycleTheme);
    }

    assert_eq!(visited_themes.len(), 4);
    assert_eq!(state.theme_id, DawThemeId::Dark);
    assert_eq!(canvas_fills.len(), 4);
    for (idx, fill) in canvas_fills.iter().enumerate() {
        for other in &canvas_fills[(idx + 1)..] {
            assert_ne!(fill, other);
        }
    }
}

#[test]
fn filter_warning_only_updates_visibility_and_rendered_controls() {
    let mut state = LatencyTreeHudState::default();
    assert!(!state.warning_only);
    assert_eq!(state.visible_nodes().len(), 8);

    let initial_layout = compute_latency_tree_hud_layout(&state, 960.0, 620.0);
    let filter_hit = hit_test_latency_tree_hud(
        &state,
        960.0,
        620.0,
        initial_layout.warning_only_button_rect.origin.x + 8.0,
        initial_layout.warning_only_button_rect.origin.y + 8.0,
    );
    assert_eq!(filter_hit, Some(LatencyTreeHudAction::ToggleWarningOnly));

    let initial_texts = collect_rendered_texts(&render_latency_tree_hud_for_theme(&state, 960.0, 620.0));
    assert!(contains_exact_text(&initial_texts, COPY_BTN_WARNING_ONLY_OFF));

    state.apply_action(LatencyTreeHudAction::ToggleWarningOnly);
    assert!(state.warning_only);
    let filtered = state.visible_nodes();
    assert!(!filtered.is_empty());
    assert!(filtered.len() < 8);
    for node in &filtered {
        assert!(!node.bypassed);
        assert_ne!(state.classify_node(node), LatencySeverity::Normal);
    }

    let filtered_texts = collect_rendered_texts(&render_latency_tree_hud_for_theme(&state, 960.0, 620.0));
    assert!(contains_exact_text(&filtered_texts, COPY_BTN_WARNING_ONLY_ON));

    state.warning_threshold_ms = 500.0;
    state.critical_threshold_ms = 1000.0;
    assert!(state.visible_nodes().is_empty());
    let empty_texts = collect_rendered_texts(&render_latency_tree_hud_for_theme(&state, 960.0, 620.0));
    assert!(contains_exact_text(&empty_texts, COPY_EMPTY_LIST));

    state.apply_action(LatencyTreeHudAction::ToggleWarningOnly);
    assert!(!state.warning_only);
    assert_eq!(state.visible_nodes().len(), 8);
}

#[test]
fn unit_toggle_switches_ms_and_samples_and_updates_readouts() {
    let mut state = LatencyTreeHudState::default();
    assert_eq!(state.unit, LatencyDisplayUnit::Milliseconds);

    let layout = compute_latency_tree_hud_layout(&state, 960.0, 620.0);
    let unit_hit = hit_test_latency_tree_hud(
        &state,
        960.0,
        620.0,
        layout.unit_button_rect.origin.x + 8.0,
        layout.unit_button_rect.origin.y + 8.0,
    );
    assert_eq!(unit_hit, Some(LatencyTreeHudAction::ToggleUnit));

    let ms_texts = collect_rendered_texts(&render_latency_tree_hud_for_theme(&state, 960.0, 620.0));
    assert!(contains_exact_text(&ms_texts, COPY_BTN_UNIT_TO_SAMPLES));
    assert!(contains_substring_text(&ms_texts, COPY_UNIT_MS));

    state.apply_action(LatencyTreeHudAction::ToggleUnit);
    assert_eq!(state.unit, LatencyDisplayUnit::Samples);

    let sample_texts = collect_rendered_texts(&render_latency_tree_hud_for_theme(&state, 960.0, 620.0));
    assert!(contains_exact_text(&sample_texts, COPY_BTN_UNIT_TO_MS));
    assert!(contains_substring_text(&sample_texts, COPY_UNIT_SAMPLES));

    state.apply_action(LatencyTreeHudAction::ToggleUnit);
    assert_eq!(state.unit, LatencyDisplayUnit::Milliseconds);
}

#[test]
fn collapse_and_expand_hierarchy_with_hit_test_and_cycle_guard() {
    let mut state = LatencyTreeHudState::default();
    assert!(state.has_children(1));
    assert!(state.has_children(2));
    assert!(state.has_children(3));
    assert!(!state.has_children(4));
    assert!(state.has_children(5));
    assert!(!state.has_children(8));

    let layout = compute_latency_tree_hud_layout(&state, 960.0, 620.0);
    assert_eq!(layout.rows.len(), 8);
    for row in &layout.rows {
        if let Some(expand_rect) = row.expand_button_rect {
            let hit = hit_test_latency_tree_hud(
                &state,
                960.0,
                620.0,
                expand_rect.origin.x + 4.0,
                expand_rect.origin.y + 4.0,
            );
            assert_eq!(hit, Some(LatencyTreeHudAction::ToggleExpand(row.node_id)));
        }
        let select_hit = hit_test_latency_tree_hud(
            &state,
            960.0,
            620.0,
            row.readout_rect.origin.x + 4.0,
            row.readout_rect.origin.y + 4.0,
        );
        assert_eq!(select_hit, Some(LatencyTreeHudAction::SelectNode(row.node_id)));
    }

    state.apply_action(LatencyTreeHudAction::ToggleExpand(2));
    assert_eq!(state.visible_nodes().len(), 6);
    if let Some(node_3) = state.nodes.iter().find(|n| n.id == 3) {
        assert!(state.is_node_ancestor_collapsed(node_3));
    } else {
        assert!(state.nodes.iter().any(|n| n.id == 3));
    }
    if let Some(node_4) = state.nodes.iter().find(|n| n.id == 4) {
        assert!(state.is_node_ancestor_collapsed(node_4));
    } else {
        assert!(state.nodes.iter().any(|n| n.id == 4));
    }

    state.apply_action(LatencyTreeHudAction::ToggleExpand(5));
    assert_eq!(state.visible_nodes().len(), 5);

    state.apply_action(LatencyTreeHudAction::ToggleWarningOnly);
    let over_threshold_while_collapsed = state.visible_nodes().len();
    assert!(over_threshold_while_collapsed >= 2);
    state.apply_action(LatencyTreeHudAction::ToggleWarningOnly);

    state.apply_action(LatencyTreeHudAction::ToggleExpand(1));
    assert_eq!(state.visible_nodes().len(), 1);

    state.apply_action(LatencyTreeHudAction::ToggleExpand(1));
    state.apply_action(LatencyTreeHudAction::ToggleExpand(2));
    state.apply_action(LatencyTreeHudAction::ToggleExpand(5));
    assert_eq!(state.visible_nodes().len(), 8);

    let prev_selected = state.selected_node_id;
    state.apply_action(LatencyTreeHudAction::SelectNode(999_999));
    assert_eq!(state.selected_node_id, prev_selected);
    state.apply_action(LatencyTreeHudAction::SelectNode(6));
    assert_eq!(state.selected_node_id, Some(6));

    let mut cyclic = LatencyTreeHudState {
        theme_id: DawThemeId::Dark,
        sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
        warning_threshold_ms: 10.0,
        critical_threshold_ms: 25.0,
        unit: LatencyDisplayUnit::Milliseconds,
        warning_only: false,
        selected_node_id: None,
        nodes: vec![
            LatencyTreeNode {
                id: 10,
                parent_id: Some(11),
                label: String::from(COPY_KIND_BUS),
                kind: LatencyNodeKind::Bus,
                depth: 0,
                own_latency_samples: 64,
                path_latency_samples: 64,
                compensation_delay_samples: 0,
                bypassed: false,
                expanded: false,
            },
            LatencyTreeNode {
                id: 11,
                parent_id: Some(10),
                label: String::from(COPY_KIND_TRACK),
                kind: LatencyNodeKind::Track,
                depth: 1,
                own_latency_samples: 32,
                path_latency_samples: 32,
                compensation_delay_samples: 0,
                bypassed: false,
                expanded: true,
            },
        ],
    };
    cyclic.recompute_compensation();
    assert!(cyclic.is_node_ancestor_collapsed(&cyclic.nodes[1]));
}

#[test]
fn compensation_alignment_and_non_finite_resilience() {
    let mut state = LatencyTreeHudState::default();
    state.recompute_compensation();
    let summary = state.summary();
    assert_eq!(summary.total_nodes, 8);
    assert_eq!(summary.max_path_samples, 1344);
    assert_eq!(
        summary.over_threshold_count,
        summary.warning_count + summary.critical_count
    );
    for node in &state.nodes {
        if node.bypassed {
            assert_eq!(node.compensation_delay_samples, 0);
        } else {
            assert_eq!(node.total_aligned_samples(), summary.max_path_samples);
        }
    }

    state.nodes.clear();
    state.sample_rate_hz = 0;
    state.warning_threshold_ms = f32::NAN;
    state.critical_threshold_ms = f32::INFINITY;
    assert_eq!(state.safe_sample_rate(), DEFAULT_SAMPLE_RATE_HZ);

    let cmds = render_latency_tree_hud_for_theme(&state, f32::NAN, -100.0);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MAX_LATENCY_TREE_HUD_COMMANDS);
    assert_eq!(
        hit_test_latency_tree_hud(&state, 800.0, 600.0, f32::NAN, 10.0),
        None
    );
    assert_eq!(
        hit_test_latency_tree_hud(&state, 800.0, 600.0, f32::INFINITY, 10.0),
        None
    );
    assert_eq!(
        hit_test_latency_tree_hud(&state, 800.0, 600.0, -50.0, -50.0),
        None
    );
}
