use std::fs;
use std::path::Path;

use crate::views::interp_console_view::copy::{
    format_countdown_secs, format_relay_hop_label, lookup_copy,
};
use crate::views::interp_console_view::{
    BoothMatrixRowVm, ConsoleViewport, INTERP_CONSOLE_MAX_DRAW_COMMANDS, InterpConsoleViewState,
    SeatQueueCardVm, UI_COPY_CATALOG, render_interp_console_view,
};
use crate::views::studio_theme::DawThemeId;

fn sample_full_32_booth_state(
    override_active: bool,
    cough_muted_even: bool,
) -> InterpConsoleViewState {
    let mut seat_queue = Vec::with_capacity(16);
    for idx in 0..16_u16 {
        seat_queue.push(SeatQueueCardVm {
            seat_id: idx + 1,
            seat_label: format!("席位 {:02}", idx + 1),
            delegation: format!("代表团 {}", idx + 1),
            is_chairman: idx == 0,
            is_live: idx < 3,
            remaining_secs: 180 + u32::from(idx) * 15,
        });
    }

    let mut booth_rows = Vec::with_capacity(32);
    for idx in 0..32_u8 {
        booth_rows.push(BoothMatrixRowVm {
            booth_id: idx + 1,
            booth_label: format!("语种间{:02}", idx + 1),
            source_label: if idx < 8 {
                "原声".to_string()
            } else {
                format!("中继{}", (idx % 6) + 1)
            },
            output_a_label: format!("CH{:02}", idx + 1),
            output_b_label: "EN".to_string(),
            output_c_label: "ZH".to_string(),
            relay_hops: idx % 3,
            cough_muted: cough_muted_even && idx % 2 == 0,
            handover_remaining_secs: if idx % 5 == 0 { 180 } else { 1500 },
        });
    }

    InterpConsoleViewState {
        conference_title: "国际联合大会全会".to_string(),
        chairman_override_active: override_active,
        active_mic_count: 3,
        max_open_mics: 8,
        floor_language_label: "中文原声".to_string(),
        seat_queue,
        booth_rows,
        selected_booth_id: Some(1),
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(needle) {
        let abs = start + rel;
        let before_ok = haystack[..abs]
            .chars()
            .next_back()
            .is_none_or(|c| !is_ident_char(c));
        let after_pos = abs + needle.len();
        let after_ok = haystack[after_pos..]
            .chars()
            .next()
            .is_none_or(|c| !is_ident_char(c));
        if before_ok && after_ok {
            return true;
        }
        start = abs + needle.len();
    }
    false
}

#[test]
fn four_themes_render_parity() {
    let state = sample_full_32_booth_state(false, false);
    let viewport = ConsoleViewport::new(1440.0, 900.0);
    let mut baseline_count = None;
    let mut debug_dumps = Vec::new();

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_interp_console_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= INTERP_CONSOLE_MAX_DRAW_COMMANDS);
        assert_eq!(stats.queue_cards_rendered, 16);
        assert_eq!(stats.booth_rows_rendered, 32);

        if let Some(count) = baseline_count {
            assert_eq!(stats.total_commands, count);
        } else {
            baseline_count = Some(stats.total_commands);
        }
        debug_dumps.push(format!("{:?}", cmds));
    }

    assert_ne!(debug_dumps[0], debug_dumps[1]);
    assert_ne!(debug_dumps[0], debug_dumps[2]);
    assert_ne!(debug_dumps[0], debug_dumps[3]);
    assert_ne!(debug_dumps[1], debug_dumps[2]);
}

#[test]
fn max_32_booths_budget_cap() {
    let state = sample_full_32_booth_state(true, true);
    let viewport = ConsoleViewport::new(1600.0, 1080.0);
    let (cmds, stats) = render_interp_console_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= 1150);
    assert_eq!(stats.booth_rows_rendered, 32);
    assert_eq!(stats.queue_cards_rendered, 16);
}

#[test]
fn empty_state_zh_copy() {
    let state = InterpConsoleViewState::empty("测试大会", "中文");
    let viewport = ConsoleViewport::new(1280.0, 720.0);
    let (cmds, stats) = render_interp_console_view(&state, viewport, DawThemeId::Light);
    assert!(stats.within_budget);
    assert_eq!(stats.queue_cards_rendered, 0);
    assert_eq!(stats.booth_rows_rendered, 0);
    let dumped = format!("{:?}", cmds);
    assert!(dumped.contains(lookup_copy("empty_queue")));
    assert!(dumped.contains(lookup_copy("empty_booths")));
    assert!(dumped.contains(lookup_copy("title")));
}

#[test]
fn no_rgba_token_only() {
    let state = sample_full_32_booth_state(false, false);
    let viewport = ConsoleViewport::new(1280.0, 720.0);
    let (cmds, stats) = render_interp_console_view(&state, viewport, DawThemeId::WarmAnalog);
    assert!(stats.within_budget);
    let dumped = format!("{:?}", cmds);
    assert!(dumped.contains("Token("));
    assert!(dumped.contains("NONE"));
}

#[test]
fn ui_copy_catalog_zh_completeness() {
    let required_keys = [
        "title",
        "tab_floor",
        "tab_relay",
        "chairman_override",
        "cough_mute",
        "handover_timer",
        "open_mics_badge",
        "booth_bus_a",
        "booth_bus_b",
        "booth_bus_c",
        "relay_hop_direct",
        "relay_hop_single",
        "relay_hop_double",
        "empty_queue",
    ];
    for key in required_keys {
        let value = lookup_copy(key);
        assert!(!value.is_empty());
        assert!(contains_cjk(value));
    }
    for (_, value) in UI_COPY_CATALOG {
        assert!(!value.is_empty());
        assert!(contains_cjk(value));
    }
    assert_eq!(format_countdown_secs(90), "01:30");
    assert_eq!(format_relay_hop_label(0), "直译原声");
    assert_eq!(format_relay_hop_label(1), "单跳中继");
    assert_eq!(format_relay_hop_label(2), "双跳中继");
}

#[test]
fn chairman_override_and_cough_mute_visuals() {
    let normal = sample_full_32_booth_state(false, false);
    let overridden = sample_full_32_booth_state(true, true);
    let viewport = ConsoleViewport::new(1280.0, 800.0);
    let (cmds_normal, stats_normal) =
        render_interp_console_view(&normal, viewport, DawThemeId::HighContrast);
    let (cmds_override, stats_override) =
        render_interp_console_view(&overridden, viewport, DawThemeId::HighContrast);
    assert!(stats_normal.within_budget);
    assert!(stats_override.within_budget);
    assert_ne!(format!("{:?}", cmds_normal), format!("{:?}", cmds_override));
}

#[test]
fn degenerate_viewport_safe() {
    let state = sample_full_32_booth_state(false, false);
    let cases = [
        ConsoleViewport::new(0.0, 0.0),
        ConsoleViewport::new(-100.0, -50.0),
        ConsoleViewport::new(f32::NAN, f32::INFINITY),
    ];
    for viewport in cases {
        let (cmds, stats) = render_interp_console_view(&state, viewport, DawThemeId::Dark);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
    }
}

#[test]
fn source_hygiene_guard() {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let view_dir = Path::new(manifest_dir)
        .join("src")
        .join("views")
        .join("interp_console_view");
    let entries = match fs::read_dir(&view_dir) {
        Ok(dir) => dir,
        Err(err) => {
            assert!(false, "read_dir failed: {}", err);
            return;
        }
    };

    let comment_line = concat!("/", "/");
    let comment_block_open = concat!("/", "*");
    let comment_block_close = concat!("*", "/");
    let banned_tokens = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("Draw2dColor", "::", "Rgba"),
    ];
    let reserved_kw = concat!("g", "en");

    let mut checked_files = 0usize;
    for entry in entries {
        let entry = match entry {
            Ok(item) => item,
            Err(err) => {
                assert!(false, "dir entry failed: {}", err);
                return;
            }
        };
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let source = match fs::read_to_string(&path) {
            Ok(content) => content,
            Err(err) => {
                assert!(false, "read_to_string failed: {}", err);
                return;
            }
        };
        checked_files += 1;

        assert!(!source.contains(comment_line));
        assert!(!source.contains(comment_block_open));
        assert!(!source.contains(comment_block_close));
        for banned in banned_tokens {
            assert!(!source.contains(banned));
        }
        assert!(!contains_word(&source, reserved_kw));
    }

    assert!(checked_files >= 5);
}
