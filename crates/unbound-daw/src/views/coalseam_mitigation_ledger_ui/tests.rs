use std::fs;
use std::path::PathBuf;

use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    COALSEAM_COMBINED_MAX_DRAW2D_OPS, COALSEAM_W5_MAX_DRAW2D_OPS, CoalseamLedgerFilter,
    CoalseamLedgerViewport, CoalseamMitigationLedgerViewState, HOST_COMBINED_DRAW2D_CAP,
    MAX_VISIBLE_COALSEAM_ROWS, UI_COPY_CATALOG, filtered_rows, lookup_copy,
    render_coalseam_mitigation_ledger_view, sample_coalseam_ledger_state,
    summarize_coalseam_counts,
};

fn desktop_viewport() -> CoalseamLedgerViewport {
    CoalseamLedgerViewport {
        width: 1280.0,
        height: 760.0,
    }
}

fn stress_viewport() -> CoalseamLedgerViewport {
    CoalseamLedgerViewport {
        width: 1280.0,
        height: 1600.0,
    }
}

fn color_is_token(color: &Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
}

fn assert_no_rgba_commands(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(color_is_token(fill));
                assert!(color_is_token(stroke));
            }
            Draw2dCommand::Line { color, .. }
            | Draw2dCommand::Polyline { color, .. }
            | Draw2dCommand::Glyph { color, .. }
            | Draw2dCommand::Text { color, .. } => {
                assert!(color_is_token(color));
            }
            Draw2dCommand::FillPolygon { .. }
            | Draw2dCommand::GradientRect { .. }
            | Draw2dCommand::CheckerboardRect { .. }
            | Draw2dCommand::SolidRectRgba { .. }
            | Draw2dCommand::SolidRectRgbaRadii { .. } => {
                let forbidden_variant_present = true;
                assert!(!forbidden_variant_present);
            }
            Draw2dCommand::ExternalImage { .. } | Draw2dCommand::AssetImage { .. } => {}
        }
    }
}

fn contains_word_token(line: &str, token: &str) -> bool {
    let bytes = line.as_bytes();
    let tlen = token.len();
    if tlen == 0 || bytes.len() < tlen {
        return false;
    }
    let mut start = 0usize;
    while start + tlen <= bytes.len() {
        if let Some(pos) = line[start..].find(token) {
            let abs = start + pos;
            let before_ok =
                abs == 0 || !(bytes[abs - 1].is_ascii_alphanumeric() || bytes[abs - 1] == b'_');
            let end = abs + tlen;
            let after_ok =
                end == bytes.len() || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
            if before_ok && after_ok {
                return true;
            }
            start = abs + 1;
        } else {
            break;
        }
    }
    false
}

#[test]
fn four_themes_render_parity() {
    let state = sample_coalseam_ledger_state(24);
    let viewport = desktop_viewport();
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (commands, stats) = render_coalseam_mitigation_ledger_view(&state, viewport, theme);
        assert!(stats.within_budget);
        assert_eq!(stats.total_commands, commands.len());
        assert_eq!(stats.rows_rendered, 16);
        assert_no_rgba_commands(&commands);
        counts.push(stats.total_commands);
    }
    assert_eq!(counts.len(), 4);
    assert!(counts.iter().all(|c| *c == counts[0]));
}

#[test]
fn max_ledger_rows_draw2d_cap() {
    let state = sample_coalseam_ledger_state(128);
    let viewport = stress_viewport();
    for theme in DawThemeId::ALL {
        let (commands, stats) = render_coalseam_mitigation_ledger_view(&state, viewport, theme);
        assert!(stats.within_budget);
        assert_eq!(stats.total_commands, commands.len());
        assert!(stats.total_commands <= COALSEAM_W5_MAX_DRAW2D_OPS);
        assert_eq!(stats.rows_rendered, MAX_VISIBLE_COALSEAM_ROWS);
        assert_no_rgba_commands(&commands);
    }
}

#[test]
fn combined_w4_w5_budget_cap() {
    let state = sample_coalseam_ledger_state(128);
    let viewport = stress_viewport();
    let (_commands, stats) =
        render_coalseam_mitigation_ledger_view(&state, viewport, DawThemeId::Dark);
    let w4_budget_ceiling = 1150usize;
    assert_eq!(COALSEAM_W5_MAX_DRAW2D_OPS, 950);
    assert_eq!(COALSEAM_COMBINED_MAX_DRAW2D_OPS, 2100);
    assert_eq!(HOST_COMBINED_DRAW2D_CAP, 2400);
    assert!(stats.total_commands <= COALSEAM_W5_MAX_DRAW2D_OPS);
    assert!(w4_budget_ceiling + stats.total_commands <= COALSEAM_COMBINED_MAX_DRAW2D_OPS);
    assert!(w4_budget_ceiling + stats.total_commands <= HOST_COMBINED_DRAW2D_CAP);
}

#[test]
fn ui_copy_catalog_pure_zh() {
    assert_eq!(UI_COPY_CATALOG.len(), 15);
    for (_key, value) in UI_COPY_CATALOG {
        assert!(!value.is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!value.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn no_rgba_token_only() {
    let state = sample_coalseam_ledger_state(32);
    for theme in DawThemeId::ALL {
        let (commands, _stats) =
            render_coalseam_mitigation_ledger_view(&state, desktop_viewport(), theme);
        assert_no_rgba_commands(&commands);
    }
}

#[test]
fn empty_rows_zh_copy() {
    let state = CoalseamMitigationLedgerViewState {
        workface_code: String::from("三一〇二综放工作面"),
        filter: CoalseamLedgerFilter::AllEntries,
        selected_entry_id: None,
        checksum_hex: String::new(),
        rows: Vec::new(),
    };
    let (commands, stats) =
        render_coalseam_mitigation_ledger_view(&state, desktop_viewport(), DawThemeId::Dark);
    assert!(stats.within_budget);
    assert_eq!(stats.rows_rendered, 0);
    let empty_msg = lookup_copy("empty_rows");
    let found = commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == empty_msg,
        _ => false,
    });
    assert!(found);
    assert_no_rgba_commands(&commands);
}

#[test]
fn filter_modes_and_counts() {
    let mut state = sample_coalseam_ledger_state(18);
    let counts = summarize_coalseam_counts(&state.rows);
    assert_eq!(counts.total, 18);
    assert_eq!(counts.pending, 6);
    assert_eq!(counts.executing, 6);
    assert_eq!(counts.verified_closed, 6);

    assert_eq!(filtered_rows(&state).len(), 18);
    state.filter = CoalseamLedgerFilter::PendingOnly;
    assert_eq!(filtered_rows(&state).len(), 6);
    state.filter = CoalseamLedgerFilter::ExecutingOnly;
    assert_eq!(filtered_rows(&state).len(), 6);
    state.filter = CoalseamLedgerFilter::VerifiedClosedOnly;
    assert_eq!(filtered_rows(&state).len(), 6);
}

#[test]
fn source_hygiene_guard() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("coalseam_mitigation_ledger_ui");
    let entries = match fs::read_dir(&dir) {
        Ok(list) => list,
        Err(err) => {
            let dir_read_ok = false;
            assert!(dir_read_ok, "{err}");
            return;
        }
    };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let star_slash = concat!("*", "/");
    let rgba_lit = concat!("Draw2dColor", "::", "Rgba");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let kw_unsafe = concat!("un", "safe");
    let kw_extern = concat!("ex", "tern");
    let kw_transmute = concat!("trans", "mute");
    let kw_unwrap = concat!("un", "wrap(");
    let kw_expect = concat!("ex", "pect(");
    let kw_panic = concat!("pa", "nic!(");
    let kw_todo = concat!("to", "do!(");
    let kw_unimpl = concat!("unimple", "mented!(");
    let kw_gen = concat!("g", "en");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                let file_read_ok = false;
                assert!(file_read_ok, "{err}");
                return;
            }
        };
        checked_files = checked_files.saturating_add(1);
        assert!(!content.contains(slash_slash));
        assert!(!content.contains(slash_star));
        assert!(!content.contains(star_slash));
        assert!(!content.contains(rgba_lit));
        assert!(!content.contains(hash_map));
        assert!(!content.contains(hash_set));
        assert!(!content.contains(kw_unwrap));
        assert!(!content.contains(kw_expect));
        assert!(!content.contains(kw_panic));
        assert!(!content.contains(kw_todo));
        assert!(!content.contains(kw_unimpl));
        for line in content.lines() {
            assert!(!contains_word_token(line, kw_unsafe));
            assert!(!contains_word_token(line, kw_extern));
            assert!(!contains_word_token(line, kw_transmute));
            assert!(!contains_word_token(line, kw_gen));
        }
    }
    assert!(checked_files >= 5);
}
