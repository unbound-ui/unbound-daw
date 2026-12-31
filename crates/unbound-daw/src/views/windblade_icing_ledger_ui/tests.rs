use super::copy::{UI_COPY_CATALOG, lookup_copy};
use super::render::{build_transparent_fill, render_windblade_icing_ledger_view};
use super::state::{
    COMBINED_MAX_DRAW2D_COMMANDS, ErosionStageVm, IcingLedgerFilter, IcingSeverityVm,
    W4_MAX_DRAW2D_COMMANDS, W5_MAX_DRAW2D_COMMANDS, WindbladeIcingLedgerViewState,
    WindbladeLedgerRowVm, WindbladeLedgerViewport,
};
use crate::views::studio_theme::DawThemeId;
use std::fs;
use std::path::Path;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

fn contains_ident_token(source: &str, needle: &str) -> bool {
    let mut start = 0usize;
    let bytes = source.as_bytes();
    let nbytes = needle.as_bytes();
    while start + nbytes.len() <= bytes.len() {
        if let Some(pos) = source[start..].find(needle) {
            let abs = start + pos;
            let before_ok =
                abs == 0 || !(bytes[abs - 1].is_ascii_alphanumeric() || bytes[abs - 1] == b'_');
            let after_idx = abs + nbytes.len();
            let after_ok = after_idx >= bytes.len()
                || !(bytes[after_idx].is_ascii_alphanumeric() || bytes[after_idx] == b'_');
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
    let state = WindbladeIcingLedgerViewState::sample_demo_state();
    let viewport = WindbladeLedgerViewport::new(1280.0, 760.0);
    let mut baseline: Option<usize> = None;
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_windblade_icing_ledger_view(&state, viewport, theme);
        assert!(stats.within_budget);
        assert!(cmds.len() <= W5_MAX_DRAW2D_COMMANDS);
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.rows_rendered > 0);
        match baseline {
            None => baseline = Some(cmds.len()),
            Some(prior) => assert_eq!(cmds.len(), prior),
        }
    }
}

#[test]
fn max_ledger_rows_budget_cap() {
    let mut state = WindbladeIcingLedgerViewState::sample_demo_state();
    state.rows.clear();
    for idx in 0..128_u64 {
        let severity = match idx % 4 {
            0 => IcingSeverityVm::Clear,
            1 => IcingSeverityVm::LightRime,
            2 => IcingSeverityVm::ModerateGlaze,
            _ => IcingSeverityVm::SevereShutdown,
        };
        let erosion = match idx % 4 {
            0 => ErosionStageVm::Nominal,
            1 => ErosionStageVm::EarlyPitting,
            2 => ErosionStageVm::ModerateDelamination,
            _ => ErosionStageVm::CriticalRepair,
        };
        let locked = matches!(severity, IcingSeverityVm::SevereShutdown)
            || (matches!(severity, IcingSeverityVm::ModerateGlaze) && idx % 2 == 0);
        state.rows.push(WindbladeLedgerRowVm {
            entry_id: 2000 + idx,
            timestamp_label: format!("{:02}:{:02}", (idx / 60) % 24, idx % 60),
            wind_speed_ms: 5.0 + (idx % 10) as f32,
            ambient_temp_c: 3.0 - (idx % 8) as f32,
            power_deficit_pct: (idx % 45) as f32,
            acoustic_icing_index: ((idx % 100) as f32) / 100.0,
            acoustic_erosion_index: (((idx * 3) % 100) as f32) / 100.0,
            icing_severity: severity,
            erosion_stage: erosion,
            ice_throw_gate_locked: locked,
        });
    }
    let (cmds, stats) = render_windblade_icing_ledger_view(
        &state,
        WindbladeLedgerViewport::new(1280.0, 1400.0),
        DawThemeId::Dark,
    );
    assert!(stats.within_budget);
    assert!(cmds.len() <= W5_MAX_DRAW2D_COMMANDS);
}

#[test]
fn combined_w4_w5_budget_cap() {
    assert_eq!(W4_MAX_DRAW2D_COMMANDS, 1150);
    assert_eq!(W5_MAX_DRAW2D_COMMANDS, 950);
    assert_eq!(COMBINED_MAX_DRAW2D_COMMANDS, 2100);
    assert!(W4_MAX_DRAW2D_COMMANDS + W5_MAX_DRAW2D_COMMANDS <= COMBINED_MAX_DRAW2D_COMMANDS);
    assert!(COMBINED_MAX_DRAW2D_COMMANDS <= 2400);
}

#[test]
fn ice_throw_gate_visual_state_consistency() {
    let viewport = WindbladeLedgerViewport::new(1280.0, 760.0);
    let locked_state = WindbladeIcingLedgerViewState::sample_demo_state();
    let mut open_state = WindbladeIcingLedgerViewState::sample_demo_state();
    open_state.active_gate_locked = false;
    open_state.filter = IcingLedgerFilter::All;

    for theme in DawThemeId::ALL {
        let (locked_cmds, locked_stats) =
            render_windblade_icing_ledger_view(&locked_state, viewport, theme);
        assert!(locked_stats.gate_locked_visual_active);
        let has_locked_copy = locked_cmds.iter().any(|cmd| match cmd {
            Draw2dCommand::Text { text, .. } => text.contains(lookup_copy("gate_locked")),
            _ => false,
        });
        assert!(has_locked_copy);

        let (open_cmds, open_stats) =
            render_windblade_icing_ledger_view(&open_state, viewport, theme);
        assert!(!open_stats.gate_locked_visual_active);
        let has_open_copy = open_cmds.iter().any(|cmd| match cmd {
            Draw2dCommand::Text { text, .. } => text.contains(lookup_copy("gate_open")),
            _ => false,
        });
        assert!(has_open_copy);
    }
}

#[test]
fn empty_entries_zh_copy() {
    let mut state = WindbladeIcingLedgerViewState::sample_demo_state();
    state.rows.clear();
    let (cmds, stats) = render_windblade_icing_ledger_view(
        &state,
        WindbladeLedgerViewport::new(1280.0, 760.0),
        DawThemeId::Dark,
    );
    assert!(stats.within_budget);
    assert_eq!(stats.rows_rendered, 0);
    let has_empty_text = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(lookup_copy("empty_entries")),
        _ => false,
    });
    assert!(has_empty_text);
    for &(_k, v) in UI_COPY_CATALOG {
        assert!(!v.is_empty());
        assert!(v.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
}

#[test]
fn no_rgba_token_only() {
    assert_eq!(build_transparent_fill(), Draw2dColor::Token(Token::NONE));
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("windblade_icing_ledger_ui");
    let rgba_lit = concat!("Draw2dColor", "::", "Rgba");
    let files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    for name in files {
        let content = match fs::read_to_string(dir.join(name)) {
            Ok(text) => text,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(!content.contains(rgba_lit));
    }

    let state = WindbladeIcingLedgerViewState::sample_demo_state();
    let viewport = WindbladeLedgerViewport::new(1280.0, 760.0);
    for theme in DawThemeId::ALL {
        let (cmds, _) = render_windblade_icing_ledger_view(&state, viewport, theme);
        let found_token_none = cmds.iter().any(|cmd| match cmd {
            Draw2dCommand::Rect { stroke, .. }
            | Draw2dCommand::RoundedRect { stroke, .. }
            | Draw2dCommand::Circle { stroke, .. } => *stroke == Draw2dColor::Token(Token::NONE),
            _ => false,
        });
        assert!(found_token_none);
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("windblade_icing_ledger_ui");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let rgba_lit = concat!("Draw2dColor", "::", "Rgba");
    let kw_unsafe = concat!("un", "safe");
    let kw_extern = concat!("ex", "tern");
    let kw_hashmap = concat!("Hash", "Map");
    let kw_hashset = concat!("Hash", "Set");
    let kw_u = concat!("un", "wrap");
    let kw_e = concat!("ex", "pect");
    let kw_p = concat!("pa", "nic!");
    let kw_t = concat!("to", "do!");
    let kw_un = concat!("unimple", "mented!");
    let kw_g = concat!("g", "en");

    if let Ok(rd) = entries {
        for item in rd.flatten() {
            let path = item.path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let content = match fs::read_to_string(&path) {
                Ok(text) => text,
                Err(_) => {
                    assert!(false);
                    continue;
                }
            };
            assert!(!content.contains(line_comment));
            assert!(!content.contains(block_comment));
            assert!(!contains_ident_token(&content, kw_unsafe));
            assert!(!contains_ident_token(&content, kw_extern));
            assert!(!contains_ident_token(&content, kw_hashmap));
            assert!(!contains_ident_token(&content, kw_hashset));
            assert!(!content.contains(kw_p));
            assert!(!content.contains(kw_t));
            assert!(!content.contains(kw_un));
            assert!(!contains_ident_token(&content, kw_g));
            assert!(!content.contains(rgba_lit));
            assert!(!content.contains(kw_u));
            assert!(!content.contains(kw_e));
        }
    }
}
