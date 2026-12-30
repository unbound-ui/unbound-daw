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

    #[path = "../src/views/adr_streamer_booth_ui/mod.rs"]
    pub mod adr_streamer_booth_ui;
}

use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use views::adr_streamer_booth_ui::copy::{
    COPY_BEEP_LABEL_1, COPY_BEEP_LABEL_2, COPY_BEEP_LABEL_3, COPY_BTN_ARM_OFF, COPY_BTN_ARM_ON,
    COPY_BTN_CIRCLE_OFF, COPY_BTN_CIRCLE_ON, COPY_BTN_NEXT_CUE, COPY_BTN_PREV_CUE,
    COPY_BTN_TEST_BEEP, COPY_EMPTY_DIALOGUE, COPY_FOOTER_HINT, COPY_LIP_SYNC_BAD, COPY_LIP_SYNC_OK,
    COPY_LIP_SYNC_WARN, COPY_STATUS_BEEP_IDLE, COPY_STATUS_BEEP_ONE, COPY_STATUS_BEEP_THREE,
    COPY_STATUS_BEEP_TWO, UI_COPY_CATALOG, beep_lamp_label_zh, beep_status_label_zh,
    format_lip_sync_offset_zh, format_progress_percent_zh, format_rating_label_zh,
    format_take_label_zh, lip_sync_status_label_zh,
};
use views::adr_streamer_booth_ui::layout::{
    AdrBoothLayoutMetrics, build_streamer_draw_commands, build_streamer_draw_commands_for_state,
    build_streamer_layout_budget, hit_test_booth_action,
};
use views::adr_streamer_booth_ui::state::{
    ADR_STREAMER_PRIMITIVE_BUDGET, AdrBoothAction, AdrBoothState, AdrBoothTheme,
    AdrBoothThemeColors, AdrStreamerSnapshot, MAX_BEEP_INDEX, MAX_DIALOGUE_DISPLAY_CHARS,
    MAX_TAKE_RATING, STREAMER_TICK_COUNT, clamped_beep_index, clamped_progress,
    clamped_rating_from_snapshot, truncated_dialogue_line,
};
use views::studio_theme::{DawThemeId, StudioThemeTokens};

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

fn contains_text(cmds: &[Draw2dCommand], needle: &str) -> bool {
    cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(needle),
        _ => false,
    })
}

fn count_circles(cmds: &[Draw2dCommand]) -> usize {
    cmds.iter()
        .filter(|cmd| matches!(cmd, Draw2dCommand::Circle { .. }))
        .count()
}

fn count_transparent_token_strokes(cmds: &[Draw2dCommand]) -> usize {
    cmds.iter()
        .filter(|cmd| {
            matches!(
                cmd,
                Draw2dCommand::RoundedRect {
                    stroke: Draw2dColor::Token(Token::NONE),
                    ..
                } | Draw2dCommand::Rect {
                    stroke: Draw2dColor::Token(Token::NONE),
                    ..
                } | Draw2dCommand::Circle {
                    stroke: Draw2dColor::Token(Token::NONE),
                    ..
                }
            )
        })
        .count()
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.origin.x < b.origin.x + b.size.x
        && a.origin.x + a.size.x > b.origin.x
        && a.origin.y < b.origin.y + b.size.y
        && a.origin.y + a.size.y > b.origin.y
}

#[test]
fn multi_resolution_primitive_budget_stays_within_limit() {
    assert_eq!(ADR_STREAMER_PRIMITIVE_BUDGET, 1150);
    let viewports = [
        (0, 0),
        (320, 240),
        (640, 480),
        (1280, 720),
        (1920, 1080),
        (2560, 1440),
        (3840, 2160),
    ];
    let progresses = [-1.0_f32, 0.0, 0.33, 0.68, 0.92, 1.0, 2.5, f32::NAN];
    let long_line = "台".repeat(MAX_DIALOGUE_DISPLAY_CHARS + 120);

    for (w, h) in viewports {
        for progress in progresses {
            let mut snap = sample_snapshot();
            snap.progress_0_to_1 = progress;
            snap.dialogue_line = long_line.clone();
            let report = build_streamer_layout_budget(&snap, w, h);
            assert_eq!(report.budget_limit, ADR_STREAMER_PRIMITIVE_BUDGET);
            assert!(report.total_primitives > 0);
            assert!(report.within_budget);
            assert!(report.total_primitives <= 1150);
        }
    }

    let snap = sample_snapshot();
    for theme in AdrBoothTheme::ALL {
        for rating in [0u8, 1, 3, 5, 9] {
            let cmds = build_streamer_draw_commands(&snap, theme, rating, 1920, 1080);
            assert!(!cmds.is_empty());
            assert!(cmds.len() <= ADR_STREAMER_PRIMITIVE_BUDGET);
        }
    }
}

#[test]
fn four_themes_roundtrip_and_match_studio_theme_tokens() {
    let expected = [
        (AdrBoothTheme::Obsidian, DawThemeId::Dark),
        (AdrBoothTheme::Daylight, DawThemeId::Light),
        (AdrBoothTheme::WarmTape, DawThemeId::WarmAnalog),
        (AdrBoothTheme::HighContrast, DawThemeId::HighContrast),
    ];
    assert_eq!(AdrBoothTheme::ALL.len(), 4);

    let snap = sample_snapshot();
    let mut rendered_sets = Vec::with_capacity(4);

    for (booth_theme, daw_id) in expected {
        assert_eq!(booth_theme.to_daw_theme_id(), daw_id);
        assert_eq!(AdrBoothTheme::from_daw_theme_id(daw_id), booth_theme);

        let tokens = StudioThemeTokens::for_theme(daw_id);
        let from_id = AdrBoothThemeColors::for_theme(daw_id);
        let from_booth = AdrBoothThemeColors::for_booth_theme(booth_theme);
        assert_eq!(from_id, from_booth);
        assert_eq!(from_id.theme_id, daw_id);
        assert_eq!(from_id.canvas_bg, tokens.surface.canvas);
        assert_eq!(from_id.panel_bg, tokens.surface.panel);
        assert_eq!(from_id.card_bg, tokens.surface.card);
        assert_eq!(from_id.overlay_bg, tokens.surface.overlay);
        assert_eq!(from_id.border_subtle, tokens.border.subtle);
        assert_eq!(from_id.border_strong, tokens.border.strong);
        assert_eq!(from_id.control_border, tokens.border.control_border);
        assert_eq!(from_id.focus_ring, tokens.border.focus_ring);
        assert_eq!(from_id.text_primary, tokens.text.primary);
        assert_eq!(from_id.text_secondary, tokens.text.secondary);
        assert_eq!(from_id.text_disabled, tokens.text.disabled);
        assert_eq!(from_id.text_on_accent, tokens.text.on_accent);
        assert_eq!(from_id.accent_primary, tokens.accent.primary);
        assert_eq!(from_id.accent_soft, tokens.accent.soft);
        assert_eq!(from_id.accent_selection_fill, tokens.accent.selection_fill);
        assert_eq!(
            from_id.accent_selection_border,
            tokens.accent.selection_border
        );
        assert_eq!(from_id.status_success, tokens.status.success);
        assert_eq!(from_id.status_success_soft, tokens.status.success_soft);
        assert_eq!(from_id.status_warning, tokens.status.warning);
        assert_eq!(from_id.status_warning_soft, tokens.status.warning_soft);
        assert_eq!(from_id.status_error, tokens.status.error);
        assert_eq!(from_id.status_error_soft, tokens.status.error_soft);
        assert_eq!(from_id.lcd_bg, tokens.lcd.background);
        assert_eq!(from_id.lcd_border, tokens.lcd.border);
        assert_eq!(from_id.lcd_digits, tokens.lcd.primary_digits);
        assert_eq!(from_id.lcd_label, tokens.lcd.secondary_label);
        assert_eq!(from_id.lcd_glow, tokens.lcd.active_glow);
        assert_eq!(from_id.meter_track, tokens.acoustic_meter.track_bg);

        let cmds = build_streamer_draw_commands(&snap, booth_theme, 4, 1920, 1080);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= ADR_STREAMER_PRIMITIVE_BUDGET);
        rendered_sets.push(cmds);
    }

    for i in 0..rendered_sets.len() {
        for j in (i + 1)..rendered_sets.len() {
            assert_ne!(rendered_sets[i], rendered_sets[j]);
        }
    }
}

#[test]
fn transparent_stroke_uses_token_none_in_api_and_commands() {
    assert_eq!(
        AdrBoothThemeColors::transparent(),
        Draw2dColor::Token(Token::NONE)
    );
    let snap = sample_snapshot();
    for theme in AdrBoothTheme::ALL {
        let cmds = build_streamer_draw_commands(&snap, theme, 3, 1280, 720);
        assert!(count_transparent_token_strokes(&cmds) >= 3);
    }
}

#[test]
fn beep_lamps_and_progress_clamping_behave_deterministically() {
    assert_eq!(MAX_BEEP_INDEX, 3);
    assert_eq!(clamped_beep_index(0), 0);
    assert_eq!(clamped_beep_index(1), 1);
    assert_eq!(clamped_beep_index(2), 2);
    assert_eq!(clamped_beep_index(3), 3);
    assert_eq!(clamped_beep_index(4), 3);
    assert_eq!(clamped_beep_index(u8::MAX), 3);

    assert_eq!(beep_status_label_zh(0), COPY_STATUS_BEEP_IDLE);
    assert_eq!(beep_status_label_zh(1), COPY_STATUS_BEEP_ONE);
    assert_eq!(beep_status_label_zh(2), COPY_STATUS_BEEP_TWO);
    assert_eq!(beep_status_label_zh(3), COPY_STATUS_BEEP_THREE);
    assert_eq!(beep_status_label_zh(4), COPY_STATUS_BEEP_IDLE);
    assert_eq!(beep_status_label_zh(u8::MAX), COPY_STATUS_BEEP_IDLE);

    assert_eq!(beep_lamp_label_zh(1), COPY_BEEP_LABEL_1);
    assert_eq!(beep_lamp_label_zh(2), COPY_BEEP_LABEL_2);
    assert_eq!(beep_lamp_label_zh(3), COPY_BEEP_LABEL_3);
    assert_eq!(beep_lamp_label_zh(99), COPY_BEEP_LABEL_3);

    let metrics = AdrBoothLayoutMetrics::from_viewport(1280, 720);
    let (c1, r1) = metrics.beep_lamp_center(1);
    let (c2, r2) = metrics.beep_lamp_center(2);
    let (c3, r3) = metrics.beep_lamp_center(3);
    assert!(c1.x < c2.x && c2.x < c3.x);
    assert!(r1 > 0.0 && r2 > 0.0 && r3 > 0.0);

    assert_eq!(clamped_progress(-10.0), 0.0);
    assert_eq!(clamped_progress(-0.01), 0.0);
    assert_eq!(clamped_progress(0.0), 0.0);
    assert_eq!(clamped_progress(0.5), 0.5);
    assert_eq!(clamped_progress(1.0), 1.0);
    assert_eq!(clamped_progress(1.01), 1.0);
    assert_eq!(clamped_progress(f32::NAN), 0.0);
    assert_eq!(clamped_progress(f32::INFINITY), 0.0);
    assert_eq!(clamped_progress(f32::NEG_INFINITY), 0.0);

    assert_eq!(format_progress_percent_zh(-0.5), "0%");
    assert_eq!(format_progress_percent_zh(0.5), "50%");
    assert_eq!(format_progress_percent_zh(1.5), "100%");
    assert_eq!(format_progress_percent_zh(f32::NAN), "0%");

    let mut zero_snap = sample_snapshot();
    zero_snap.progress_0_to_1 = 0.0;
    zero_snap.active_beep_index = 0;
    zero_snap.dialogue_line = String::new();
    let zero_cmds = build_streamer_draw_commands(&zero_snap, AdrBoothTheme::Obsidian, 0, 1280, 720);
    assert_eq!(count_circles(&zero_cmds), 3);
    assert!(contains_text(&zero_cmds, COPY_EMPTY_DIALOGUE));
    assert!(contains_text(&zero_cmds, COPY_STATUS_BEEP_IDLE));
    assert!(contains_text(&zero_cmds, "0%"));

    let mut half_snap = zero_snap.clone();
    half_snap.progress_0_to_1 = 0.5;
    let half_cmds = build_streamer_draw_commands(&half_snap, AdrBoothTheme::Obsidian, 0, 1280, 720);
    assert!(half_cmds.len() == zero_cmds.len() + 1);
    assert!(STREAMER_TICK_COUNT == 12);
}

#[test]
fn lip_sync_offset_classification_and_colors_match_thresholds() {
    let ok_values = [0.0_f32, 12.5, -19.9, 20.0, -20.0];
    let warn_values = [20.1_f32, -20.1, 35.0, 45.0, -45.0];
    let bad_values = [
        45.1_f32,
        -45.1,
        120.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];

    for theme in AdrBoothTheme::ALL {
        let colors = AdrBoothThemeColors::for_booth_theme(theme);
        for offset in ok_values {
            assert_eq!(lip_sync_status_label_zh(offset), COPY_LIP_SYNC_OK);
            assert_eq!(colors.lip_sync_color(offset), colors.status_success);
            assert_eq!(
                colors.lip_sync_soft_color(offset),
                colors.status_success_soft
            );
        }
        for offset in warn_values {
            assert_eq!(lip_sync_status_label_zh(offset), COPY_LIP_SYNC_WARN);
            assert_eq!(colors.lip_sync_color(offset), colors.status_warning);
            assert_eq!(
                colors.lip_sync_soft_color(offset),
                colors.status_warning_soft
            );
        }
        for offset in bad_values {
            assert_eq!(lip_sync_status_label_zh(offset), COPY_LIP_SYNC_BAD);
            assert_eq!(colors.lip_sync_color(offset), colors.status_error);
            assert_eq!(colors.lip_sync_soft_color(offset), colors.status_error_soft);
        }
    }

    assert_eq!(format_lip_sync_offset_zh(0.0), "+0.0 毫秒");
    assert_eq!(format_lip_sync_offset_zh(4.2), "+4.2 毫秒");
    assert_eq!(format_lip_sync_offset_zh(-12.5), "-12.5 毫秒");
    assert_eq!(format_lip_sync_offset_zh(f32::NAN), "+0.0 毫秒");
    assert_eq!(format_lip_sync_offset_zh(f32::INFINITY), "+0.0 毫秒");

    let mut snap = sample_snapshot();
    snap.circle_take = true;
    snap.lip_sync_offset_ms = 99.0;
    assert_eq!(clamped_rating_from_snapshot(&snap), MAX_TAKE_RATING);
    snap.circle_take = false;
    snap.lip_sync_offset_ms = 20.0;
    assert_eq!(clamped_rating_from_snapshot(&snap), 4);
    snap.lip_sync_offset_ms = -45.0;
    assert_eq!(clamped_rating_from_snapshot(&snap), 3);
    snap.lip_sync_offset_ms = 45.1;
    assert_eq!(clamped_rating_from_snapshot(&snap), 1);
    snap.lip_sync_offset_ms = f32::NAN;
    assert_eq!(clamped_rating_from_snapshot(&snap), 1);
}

#[test]
fn action_button_hit_testing_and_state_machine_cover_all_controls() {
    for (w, h) in [(640, 480), (1280, 720), (1920, 1080), (3840, 2160)] {
        let metrics = AdrBoothLayoutMetrics::from_viewport(w, h);
        let buttons = [
            (metrics.btn_prev, AdrBoothAction::PrevCue),
            (metrics.btn_next, AdrBoothAction::NextCue),
            (metrics.btn_beep, AdrBoothAction::TriggerTestBeep),
            (metrics.btn_circle, AdrBoothAction::ToggleCircleTake),
            (metrics.btn_arm, AdrBoothAction::ArmRecordToggle),
        ];

        for i in 0..buttons.len() {
            let (rect, expected) = buttons[i];
            let cx = rect.origin.x + rect.size.x * 0.5;
            let cy = rect.origin.y + rect.size.y * 0.5;
            assert_eq!(hit_test_booth_action(&metrics, cx, cy), Some(expected));
            assert_eq!(
                hit_test_booth_action(&metrics, rect.origin.x + 1.0, rect.origin.y + 1.0),
                Some(expected)
            );
            assert_eq!(
                hit_test_booth_action(
                    &metrics,
                    rect.origin.x + rect.size.x - 1.0,
                    rect.origin.y + rect.size.y - 1.0
                ),
                Some(expected)
            );
            for j in (i + 1)..buttons.len() {
                assert!(!rects_overlap(rect, buttons[j].0));
            }
        }

        assert_eq!(hit_test_booth_action(&metrics, -10.0, -10.0), None);
        assert_eq!(hit_test_booth_action(&metrics, 2.0, 2.0), None);
        assert_eq!(
            hit_test_booth_action(&metrics, metrics.width + 50.0, metrics.height + 50.0),
            None
        );
        assert_eq!(hit_test_booth_action(&metrics, f32::NAN, 100.0), None);
        assert_eq!(hit_test_booth_action(&metrics, 100.0, f32::INFINITY), None);
    }

    let mut state = AdrBoothState::new(AdrBoothTheme::Obsidian, AdrStreamerSnapshot::default());
    state.total_cues = 0;
    state.apply_action(AdrBoothAction::NextCue);
    assert_eq!(state.cue_index, 0);
    state.apply_action(AdrBoothAction::PrevCue);
    assert_eq!(state.cue_index, 0);

    state.total_cues = 2;
    state.apply_action(AdrBoothAction::NextCue);
    assert_eq!(state.cue_index, 1);
    state.apply_action(AdrBoothAction::NextCue);
    assert_eq!(state.cue_index, 1);
    state.apply_action(AdrBoothAction::PrevCue);
    assert_eq!(state.cue_index, 0);

    assert!(!state.snapshot.record_armed);
    state.apply_action(AdrBoothAction::ArmRecordToggle);
    assert!(state.snapshot.record_armed);
    let armed_cmds = build_streamer_draw_commands_for_state(&state, 1280, 720);
    assert!(contains_text(&armed_cmds, COPY_BTN_ARM_ON));
    state.apply_action(AdrBoothAction::ArmRecordToggle);
    assert!(!state.snapshot.record_armed);
    let disarmed_cmds = build_streamer_draw_commands_for_state(&state, 1280, 720);
    assert!(contains_text(&disarmed_cmds, COPY_BTN_ARM_OFF));

    assert!(!state.snapshot.circle_take);
    state.apply_action(AdrBoothAction::ToggleCircleTake);
    assert!(state.snapshot.circle_take);
    let circle_cmds = build_streamer_draw_commands_for_state(&state, 1280, 720);
    assert!(contains_text(&circle_cmds, COPY_BTN_CIRCLE_ON));
    state.apply_action(AdrBoothAction::ToggleCircleTake);
    assert!(!state.snapshot.circle_take);
    let uncircle_cmds = build_streamer_draw_commands_for_state(&state, 1280, 720);
    assert!(contains_text(&uncircle_cmds, COPY_BTN_CIRCLE_OFF));

    assert!(contains_text(&uncircle_cmds, COPY_BTN_PREV_CUE));
    assert!(contains_text(&uncircle_cmds, COPY_BTN_NEXT_CUE));
    assert!(contains_text(&uncircle_cmds, COPY_BTN_TEST_BEEP));
    assert!(contains_text(&uncircle_cmds, COPY_FOOTER_HINT));

    state.apply_action(AdrBoothAction::TriggerTestBeep);
    assert_eq!(state.snapshot.active_beep_index, 1);
    state.apply_action(AdrBoothAction::TriggerTestBeep);
    assert_eq!(state.snapshot.active_beep_index, 2);
    state.apply_action(AdrBoothAction::TriggerTestBeep);
    assert_eq!(state.snapshot.active_beep_index, 3);
    state.apply_action(AdrBoothAction::TriggerTestBeep);
    assert_eq!(state.snapshot.active_beep_index, 1);
    assert_eq!(state.test_beep_triggered, 4);

    state.set_rating(0);
    assert_eq!(state.take_rating, 0);
    state.set_rating(4);
    assert_eq!(state.take_rating, 4);
    state.set_rating(99);
    assert_eq!(state.take_rating, MAX_TAKE_RATING);
}

#[test]
fn copy_catalog_is_simplified_chinese_and_boundary_sanitizers_work() {
    assert_eq!(UI_COPY_CATALOG.len(), 40);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
    }

    assert!(truncated_dialogue_line("").is_empty());
    assert!(truncated_dialogue_line("   \t\n  ").is_empty());

    let exact_line = "词".repeat(MAX_DIALOGUE_DISPLAY_CHARS);
    assert_eq!(truncated_dialogue_line(&exact_line), exact_line);
    assert_eq!(
        truncated_dialogue_line(&format!("  {exact_line}  ")),
        exact_line
    );

    let overflow_line = "词".repeat(MAX_DIALOGUE_DISPLAY_CHARS + 10);
    let truncated = truncated_dialogue_line(&overflow_line);
    assert_eq!(truncated.chars().count(), MAX_DIALOGUE_DISPLAY_CHARS + 1);
    assert!(truncated.ends_with('…'));

    assert_eq!(format_take_label_zh(0), "第 0 镜");
    assert_eq!(format_take_label_zh(12), "第 12 镜");
    assert_eq!(format_rating_label_zh(0), "0 / 5 星");
    assert_eq!(format_rating_label_zh(3), "3 / 5 星");
    assert_eq!(format_rating_label_zh(5), "5 / 5 星");
    assert_eq!(format_rating_label_zh(u8::MAX), "5 / 5 星");

    let state = AdrBoothState::new(AdrBoothTheme::WarmTape, sample_snapshot());
    let first = build_streamer_draw_commands_for_state(&state, 1920, 1080);
    let second = build_streamer_draw_commands_for_state(&state, 1920, 1080);
    assert_eq!(first, second);
}
