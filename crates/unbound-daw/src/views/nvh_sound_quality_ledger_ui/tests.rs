use super::copy::{UI_COPY_CATALOG, lookup_copy};
use super::render::render_nvh_sound_quality_ledger_view;
use super::state::{
    AUTONVH_COMBINED_MAX_DRAW_COMMANDS, NVH_SQ_LEDGER_MAX_DRAW_COMMANDS,
    NvhSoundQualityLedgerViewState, SqLedgerFilter, SqLedgerRowVm, SqLedgerViewport,
    W4_NVH_CAMPBELL_MAX_DRAW_COMMANDS,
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
    let state = NvhSoundQualityLedgerViewState::sample_demo_state();
    let viewport = SqLedgerViewport::new(1280.0, 760.0);
    let mut baseline: Option<usize> = None;
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_nvh_sound_quality_ledger_view(&state, viewport, theme);
        assert!(stats.within_budget);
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
    let mut rows = Vec::new();
    for idx in 0..128_u64 {
        let exceeded = idx % 5 == 0;
        rows.push(SqLedgerRowVm {
            run_id: 400 + idx,
            condition_label_zh: format!("加速扫频工况编号{}", idx),
            loudness_sone: if exceeded { 26.4 } else { 15.2 },
            sharpness_acum: if exceeded { 2.55 } else { 1.62 },
            tonal_prominence_db: if exceeded { 13.5 } else { 5.4 },
            grade_label_zh: String::from(if exceeded { "不合格" } else { "合格" }),
            exceeded,
        });
    }
    let state = NvhSoundQualityLedgerViewState {
        campaign_code: String::from("EV-NVH-MAX-LOAD"),
        filter: SqLedgerFilter::All,
        selected_run_id: Some(405),
        checksum_hex: String::from("0x1234567890abcdef"),
        rows,
    };
    let (cmds, stats) = render_nvh_sound_quality_ledger_view(
        &state,
        SqLedgerViewport::new(1280.0, 1400.0),
        DawThemeId::Dark,
    );
    assert!(stats.within_budget);
    assert!(cmds.len() <= NVH_SQ_LEDGER_MAX_DRAW_COMMANDS);
}

#[test]
fn combined_w4_w5_budget_cap() {
    assert_eq!(NVH_SQ_LEDGER_MAX_DRAW_COMMANDS, 950);
    assert_eq!(W4_NVH_CAMPBELL_MAX_DRAW_COMMANDS, 1150);
    assert_eq!(AUTONVH_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert!(
        W4_NVH_CAMPBELL_MAX_DRAW_COMMANDS + NVH_SQ_LEDGER_MAX_DRAW_COMMANDS
            <= AUTONVH_COMBINED_MAX_DRAW_COMMANDS
    );
    assert!(AUTONVH_COMBINED_MAX_DRAW_COMMANDS <= 2400);
}

#[test]
fn empty_rows_zh_copy() {
    let mut state = NvhSoundQualityLedgerViewState::sample_demo_state();
    state.rows.clear();
    let (cmds, stats) = render_nvh_sound_quality_ledger_view(
        &state,
        SqLedgerViewport::new(1280.0, 760.0),
        DawThemeId::Dark,
    );
    assert!(stats.within_budget);
    assert_eq!(stats.rows_rendered, 0);
    let has_empty_text = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(lookup_copy("empty_rows")),
        _ => false,
    });
    assert!(has_empty_text);
    for &(_k, v) in UI_COPY_CATALOG {
        assert!(!v.is_empty());
        assert!(v.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
}

#[test]
fn filter_selection_accuracy() {
    let mut state = NvhSoundQualityLedgerViewState::sample_demo_state();
    let total = state.rows.len();
    state.filter = SqLedgerFilter::PassedOnly;
    let passed = state.filtered_rows().len();
    state.filter = SqLedgerFilter::FailedOnly;
    let failed = state.filtered_rows().len();
    assert!(passed > 0);
    assert!(failed > 0);
    assert_eq!(passed + failed, total);
}

#[test]
fn no_rgba_token_only() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("nvh_sound_quality_ledger_ui");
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

    let state = NvhSoundQualityLedgerViewState::sample_demo_state();
    let viewport = SqLedgerViewport::new(1280.0, 760.0);
    for theme in DawThemeId::ALL {
        let (cmds, _) = render_nvh_sound_quality_ledger_view(&state, viewport, theme);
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
        .join("nvh_sound_quality_ledger_ui");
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
