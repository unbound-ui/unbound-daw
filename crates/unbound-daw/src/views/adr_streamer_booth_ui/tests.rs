use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::adr_streamer_booth_ui::copy::{
    COPY_LIP_SYNC_BAD, COPY_LIP_SYNC_OK, COPY_LIP_SYNC_WARN, COPY_STATUS_BEEP_IDLE,
    COPY_STATUS_BEEP_ONE, COPY_STATUS_BEEP_THREE, COPY_STATUS_BEEP_TWO, UI_COPY_CATALOG,
    beep_status_label_zh, format_lip_sync_offset_zh, format_progress_percent_zh,
    format_rating_label_zh, format_take_label_zh, lip_sync_status_label_zh,
};
use crate::views::adr_streamer_booth_ui::layout::{
    AdrBoothLayoutMetrics, build_streamer_draw_commands, build_streamer_draw_commands_for_state,
    build_streamer_layout_budget, hit_test_booth_action,
};
use crate::views::adr_streamer_booth_ui::state::{
    ADR_STREAMER_PRIMITIVE_BUDGET, AdrBoothAction, AdrBoothState, AdrBoothTheme,
    AdrBoothThemeColors, AdrStreamerSnapshot, MAX_BEEP_INDEX, MAX_DIALOGUE_DISPLAY_CHARS,
    MAX_TAKE_RATING, clamped_beep_index, clamped_progress, clamped_rating_from_snapshot,
    truncated_dialogue_line,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn sample_snapshot() -> AdrStreamerSnapshot {
    AdrStreamerSnapshot {
        cue_code: "第一卷-08".to_string(),
        character_name: "林舟".to_string(),
        dialogue_line: "等灯亮到第三声，我们立刻出发。".to_string(),
        timecode_display: "01:12:04:16".to_string(),
        progress_0_to_1: 0.68,
        active_beep_index: 2,
        lip_sync_offset_ms: 8.5,
        take_number: 3,
        circle_take: true,
        record_armed: true,
    }
}

#[test]
fn test_budget_within_limit_across_resolutions() {
    let snap = sample_snapshot();
    for (w, h) in [(640, 480), (1280, 720), (1920, 1080), (3840, 2160)] {
        let report = build_streamer_layout_budget(&snap, w, h);
        assert_eq!(report.budget_limit, ADR_STREAMER_PRIMITIVE_BUDGET);
        assert_eq!(ADR_STREAMER_PRIMITIVE_BUDGET, 1150);
        assert!(report.total_primitives > 0);
        assert!(report.within_budget);
        assert!(report.total_primitives <= 1150);
    }
}

#[test]
fn test_all_four_themes_roundtrip_and_render() {
    let expected = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let snap = sample_snapshot();
    for (idx, theme) in AdrBoothTheme::ALL.iter().copied().enumerate() {
        let daw_id = theme.to_daw_theme_id();
        assert_eq!(daw_id, expected[idx]);
        assert_eq!(AdrBoothTheme::from_daw_theme_id(daw_id), theme);
        let colors = AdrBoothThemeColors::for_booth_theme(theme);
        assert_eq!(colors.theme_id, daw_id);
        let cmds = build_streamer_draw_commands(&snap, theme, 4, 1920, 1080);
        assert!(cmds.len() <= ADR_STREAMER_PRIMITIVE_BUDGET);
        assert!(!cmds.is_empty());
    }
}

#[test]
fn test_transparent_color_uses_token_none() {
    assert_eq!(
        AdrBoothThemeColors::transparent(),
        Draw2dColor::Token(Token::NONE)
    );
}

#[test]
fn test_beep_progression_and_clamping() {
    assert_eq!(clamped_beep_index(0), 0);
    assert_eq!(clamped_beep_index(1), 1);
    assert_eq!(clamped_beep_index(2), 2);
    assert_eq!(clamped_beep_index(3), 3);
    assert_eq!(clamped_beep_index(99), MAX_BEEP_INDEX);
    assert_eq!(beep_status_label_zh(0), COPY_STATUS_BEEP_IDLE);
    assert_eq!(beep_status_label_zh(1), COPY_STATUS_BEEP_ONE);
    assert_eq!(beep_status_label_zh(2), COPY_STATUS_BEEP_TWO);
    assert_eq!(beep_status_label_zh(3), COPY_STATUS_BEEP_THREE);
    assert_eq!(beep_status_label_zh(7), COPY_STATUS_BEEP_IDLE);
}

#[test]
fn test_progress_clamping_and_formatting() {
    assert_eq!(clamped_progress(-0.5), 0.0);
    assert_eq!(clamped_progress(0.0), 0.0);
    assert_eq!(clamped_progress(0.5), 0.5);
    assert_eq!(clamped_progress(1.0), 1.0);
    assert_eq!(clamped_progress(2.5), 1.0);
    assert_eq!(clamped_progress(f32::NAN), 0.0);
    assert_eq!(clamped_progress(f32::INFINITY), 0.0);
    assert_eq!(format_progress_percent_zh(0.5), "50%");
    assert_eq!(format_progress_percent_zh(1.4), "100%");
    assert_eq!(format_progress_percent_zh(-0.2), "0%");
}

#[test]
fn test_lip_sync_tolerance_classification_and_format() {
    assert_eq!(lip_sync_status_label_zh(0.0), COPY_LIP_SYNC_OK);
    assert_eq!(lip_sync_status_label_zh(-19.5), COPY_LIP_SYNC_OK);
    assert_eq!(lip_sync_status_label_zh(20.0), COPY_LIP_SYNC_OK);
    assert_eq!(lip_sync_status_label_zh(30.0), COPY_LIP_SYNC_WARN);
    assert_eq!(lip_sync_status_label_zh(-45.0), COPY_LIP_SYNC_WARN);
    assert_eq!(lip_sync_status_label_zh(50.0), COPY_LIP_SYNC_BAD);
    assert_eq!(lip_sync_status_label_zh(f32::NAN), COPY_LIP_SYNC_BAD);
    assert_eq!(format_lip_sync_offset_zh(4.2), "+4.2 毫秒");
    assert_eq!(format_lip_sync_offset_zh(-12.0), "-12.0 毫秒");
    assert_eq!(format_lip_sync_offset_zh(f32::NAN), "+0.0 毫秒");
}

#[test]
fn test_state_actions_toggle_and_bounds() {
    let mut state = AdrBoothState::new(AdrBoothTheme::Obsidian, AdrStreamerSnapshot::default());
    state.total_cues = 3;
    assert!(!state.snapshot.record_armed);
    state.apply_action(AdrBoothAction::ArmRecordToggle);
    assert!(state.snapshot.record_armed);
    state.apply_action(AdrBoothAction::ArmRecordToggle);
    assert!(!state.snapshot.record_armed);

    assert!(!state.snapshot.circle_take);
    state.apply_action(AdrBoothAction::ToggleCircleTake);
    assert!(state.snapshot.circle_take);

    state.apply_action(AdrBoothAction::PrevCue);
    assert_eq!(state.cue_index, 0);
    state.apply_action(AdrBoothAction::NextCue);
    state.apply_action(AdrBoothAction::NextCue);
    state.apply_action(AdrBoothAction::NextCue);
    assert_eq!(state.cue_index, 2);

    state.apply_action(AdrBoothAction::TriggerTestBeep);
    assert_eq!(state.snapshot.active_beep_index, 1);
    assert_eq!(state.test_beep_triggered, 1);
    state.apply_action(AdrBoothAction::TriggerTestBeep);
    state.apply_action(AdrBoothAction::TriggerTestBeep);
    assert_eq!(state.snapshot.active_beep_index, 3);
    state.apply_action(AdrBoothAction::TriggerTestBeep);
    assert_eq!(state.snapshot.active_beep_index, 1);
}

#[test]
fn test_rating_helpers_and_take_label() {
    let mut snap = sample_snapshot();
    assert_eq!(clamped_rating_from_snapshot(&snap), MAX_TAKE_RATING);
    snap.circle_take = false;
    snap.lip_sync_offset_ms = 10.0;
    assert_eq!(clamped_rating_from_snapshot(&snap), 4);
    snap.lip_sync_offset_ms = 35.0;
    assert_eq!(clamped_rating_from_snapshot(&snap), 3);
    snap.lip_sync_offset_ms = 80.0;
    assert_eq!(clamped_rating_from_snapshot(&snap), 1);
    assert_eq!(format_take_label_zh(5), "第 5 镜");
    assert_eq!(format_rating_label_zh(9), "5 / 5 星");
}

#[test]
fn test_hit_testing_all_five_actions() {
    let metrics = AdrBoothLayoutMetrics::from_viewport(1280, 720);
    let cases = [
        (metrics.btn_prev, AdrBoothAction::PrevCue),
        (metrics.btn_next, AdrBoothAction::NextCue),
        (metrics.btn_beep, AdrBoothAction::TriggerTestBeep),
        (metrics.btn_circle, AdrBoothAction::ToggleCircleTake),
        (metrics.btn_arm, AdrBoothAction::ArmRecordToggle),
    ];
    for (rect, expected) in cases {
        let cx = rect.origin.x + rect.size.x * 0.5;
        let cy = rect.origin.y + rect.size.y * 0.5;
        assert_eq!(hit_test_booth_action(&metrics, cx, cy), Some(expected));
    }
    assert_eq!(hit_test_booth_action(&metrics, 2.0, 2.0), None);
}

#[test]
fn test_deterministic_command_stream_across_calls() {
    let state = AdrBoothState::new(AdrBoothTheme::WarmTape, sample_snapshot());
    let first = build_streamer_draw_commands_for_state(&state, 1920, 1080);
    let second = build_streamer_draw_commands_for_state(&state, 1920, 1080);
    assert_eq!(first.len(), second.len());
    assert!(first.len() <= ADR_STREAMER_PRIMITIVE_BUDGET);
    let mut circles = 0usize;
    for cmd in &first {
        if matches!(cmd, Draw2dCommand::Circle { .. }) {
            circles += 1;
        }
    }
    assert_eq!(circles, 3);
}

#[test]
fn test_copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(UI_COPY_CATALOG.len() >= 30);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        assert!(
            !entry.chars().any(|c| c.is_ascii_alphabetic()),
            "unexpected ascii word in catalog entry: {entry}"
        );
    }
}

#[test]
fn test_long_dialogue_is_truncated_safely() {
    let long_text: String = "台".repeat(MAX_DIALOGUE_DISPLAY_CHARS + 50);
    let truncated = truncated_dialogue_line(&long_text);
    assert_eq!(truncated.chars().count(), MAX_DIALOGUE_DISPLAY_CHARS + 1);
    assert!(truncated.ends_with('…'));
    assert!(truncated_dialogue_line("   ").is_empty());
}

#[test]
fn test_zero_progress_renders_without_zero_width_bar() {
    let mut snap = sample_snapshot();
    snap.progress_0_to_1 = 0.0;
    snap.active_beep_index = 0;
    snap.dialogue_line = String::new();
    let report = build_streamer_layout_budget(&snap, 1280, 720);
    assert!(report.within_budget);
    assert!(report.total_primitives > 20);
    let with_fill = build_streamer_layout_budget(&sample_snapshot(), 1280, 720);
    assert!(with_fill.total_primitives >= report.total_primitives);
}

#[test]
fn test_static_hygiene_no_comments_or_forbidden_tokens() {
    let slash_slash = format!("{}{}", '/', '/');
    let slash_star = format!("{}{}", '/', '*');
    let star_slash = format!("{}{}", '*', '/');
    let rgba_token = format!("{}{}{}", "Draw2dColor", "::", "Rgba");
    let map_token = format!("{}{}", "Hash", "Map");
    let set_token = format!("{}{}", "Hash", "Set");
    let unsf_token = format!("{}{}", "un", "safe ");
    let ext_token = format!("{}{}", "ex", "tern ");
    let sources = [
        include_str!("mod.rs"),
        include_str!("state.rs"),
        include_str!("copy.rs"),
        include_str!("layout.rs"),
    ];
    for src in sources {
        assert!(!src.contains(&slash_slash));
        assert!(!src.contains(&slash_star));
        assert!(!src.contains(&star_slash));
        assert!(!src.contains(&rgba_token));
        assert!(!src.contains(&map_token));
        assert!(!src.contains(&set_token));
        assert!(!src.contains(&unsf_token));
        assert!(!src.contains(&ext_token));
    }
}
