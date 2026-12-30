use crate::views::stipa_ans_monitor_ui::{
    STIPA_ANS_MONITOR_DRAW2D_BUDGET, STIPA_MONITOR_BAND_COUNT, StipaAnsMonitorAction,
    UI_COPY_CATALOG, VOICEALARM_COMBINED_DRAW2D_BUDGET, build_stipa_ans_monitor_commands,
    copy_text, reduce_stipa_ans_monitor_action, sample_stipa_ans_monitor_state,
};
use crate::views::studio_theme::DawThemeId;

#[test]
fn all_four_themes_render_within_budget_and_combined_limit() {
    let state = sample_stipa_ans_monitor_state();
    for theme_id in DawThemeId::ALL {
        let (cmds, stats) = build_stipa_ans_monitor_commands(&state, theme_id, 960.0, 540.0);
        assert!(!cmds.is_empty());
        assert_eq!(stats.primitive_count, cmds.len());
        assert_eq!(stats.rendered_bands, STIPA_MONITOR_BAND_COUNT);
        assert!(stats.within_budget);
        assert!(stats.primitive_count <= STIPA_ANS_MONITOR_DRAW2D_BUDGET);
        assert!(1150 + stats.primitive_count <= VOICEALARM_COMBINED_DRAW2D_BUDGET);
        assert!(VOICEALARM_COMBINED_DRAW2D_BUDGET <= 2400);
    }
}

#[test]
fn degenerate_viewport_returns_empty_commands_safely() {
    let state = sample_stipa_ans_monitor_state();
    for &(w, h) in &[
        (0.0, 0.0),
        (-10.0, 400.0),
        (f32::NAN, 400.0),
        (800.0, f32::INFINITY),
    ] {
        let (cmds, stats) = build_stipa_ans_monitor_commands(&state, DawThemeId::Dark, w, h);
        assert!(cmds.is_empty());
        assert_eq!(stats.primitive_count, 0);
        assert_eq!(stats.rendered_bands, 0);
        assert!(stats.within_budget);
    }
}

#[test]
fn action_reducer_transitions_deterministically() {
    let mut state = sample_stipa_ans_monitor_state();
    assert_eq!(state.selected_band, Some(3));
    reduce_stipa_ans_monitor_action(&mut state, StipaAnsMonitorAction::SelectOctaveBand(3));
    assert_eq!(state.selected_band, None);
    reduce_stipa_ans_monitor_action(&mut state, StipaAnsMonitorAction::SelectOctaveBand(5));
    assert_eq!(state.selected_band, Some(5));
    reduce_stipa_ans_monitor_action(&mut state, StipaAnsMonitorAction::SelectOctaveBand(99));
    assert_eq!(state.selected_band, Some(5));

    assert!(state.ans_enabled);
    state.ans_frozen_on_paging = true;
    reduce_stipa_ans_monitor_action(&mut state, StipaAnsMonitorAction::ToggleAnsTracking);
    assert!(!state.ans_enabled);
    assert!(!state.ans_frozen_on_paging);
    reduce_stipa_ans_monitor_action(&mut state, StipaAnsMonitorAction::ToggleAnsTracking);
    assert!(state.ans_enabled);

    assert!(!state.test_signal_active);
    reduce_stipa_ans_monitor_action(&mut state, StipaAnsMonitorAction::ToggleTestSignal);
    assert!(state.test_signal_active);

    reduce_stipa_ans_monitor_action(&mut state, StipaAnsMonitorAction::RequestExportReport);
    assert!(state.test_signal_active);
}

#[test]
fn ui_copy_catalog_is_non_empty_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    assert_eq!(copy_text("panel_title"), "语音清晰度与环境噪声自适应监测台");
    for &(key, text) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn source_hygiene_guard() {
    let files = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("state.rs"),
        include_str!("render.rs"),
        include_str!("tests.rs"),
    ];
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let rgba_lit = concat!("Draw2dColor::", "Rgba");
    let uns_kw = concat!("un", "safe");
    let ext_kw = concat!("ext", "ern");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".exp", "ect(");
    let panic_macro = concat!("pan", "ic!");
    let todo_macro = concat!("to", "do!");
    let unimpl_macro = concat!("unimple", "mented!");

    let forbidden = [
        line_comment,
        block_comment,
        rgba_lit,
        uns_kw,
        ext_kw,
        hash_map,
        hash_set,
        unwrap_call,
        expect_call,
        panic_macro,
        todo_macro,
        unimpl_macro,
    ];

    for source in files {
        for needle in forbidden {
            assert!(!source.contains(needle));
        }
        for token in source.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
            assert_ne!(token, concat!("g", "en"));
        }
    }
}
