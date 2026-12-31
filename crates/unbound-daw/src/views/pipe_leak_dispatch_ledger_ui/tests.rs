use std::collections::BTreeSet;
use std::path::Path;

use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{COPY_EMPTY_ROWS, UI_COPY_CATALOG, copy_value};
use super::render::render_pipe_leak_dispatch_ledger_view;
use super::state::{
    PIPE_DISPATCH_LEDGER_MAX_DRAW_COMMANDS, PIPELEAK_COMBINED_MAX_DRAW_COMMANDS,
    PipeDispatchFilter, PipeDispatchLedgerViewport, PipeDispatchRowVm,
    PipeLeakDispatchLedgerViewState,
};

fn build_sample_rows(count: usize) -> Vec<PipeDispatchRowVm> {
    let mut rows = Vec::with_capacity(count);
    for idx in 0..count {
        let tier = (idx % 4) as u8;
        let (severity_label_zh, response_sla_hours, requires_emergency_isolation) = match tier {
            3 => ("应急隔离", 2_u16, true),
            2 => ("优先开挖", 8_u16, false),
            1 => ("计划复核", 24_u16, false),
            _ => ("持续监测", 72_u16, false),
        };
        rows.push(PipeDispatchRowVm {
            event_id: (idx as u64) + 1001,
            segment_label_zh: format!("北环主干供水管段-{}", idx + 1),
            chainage_m: 120.5 + (idx as f32) * 37.25,
            leak_rate_lpm: 4.5 + (tier as f32) * 14.2 + (idx % 5) as f32 * 1.3,
            coherence_score: 0.72 + (tier as f32) * 0.07,
            response_sla_hours,
            severity_label_zh: severity_label_zh.to_string(),
            severity_rank: tier,
            requires_emergency_isolation,
        });
    }
    rows
}

fn build_sample_state(count: usize) -> PipeLeakDispatchLedgerViewState {
    PipeLeakDispatchLedgerViewState {
        patrol_batch_code: "PL-2026-0418-N01".to_string(),
        standard_label_zh: "城镇供水管网漏损控制及评定标准".to_string(),
        filter: PipeDispatchFilter::AllEvents,
        selected_event_id: if count > 0 { Some(1001) } else { None },
        checksum_hex: "9a4f2c81e7b03d55".to_string(),
        rows: build_sample_rows(count),
    }
}

fn first_canvas_fill_signature(cmds: &[Draw2dCommand]) -> Option<String> {
    for cmd in cmds {
        if let Draw2dCommand::RoundedRect { fill, .. } = cmd {
            return Some(format!("{fill:?}"));
        }
    }
    None
}

fn contains_identifier_token(source: &str, target: &str) -> bool {
    let mut current = String::new();
    for ch in source.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            current.push(ch);
        } else {
            if current == target {
                return true;
            }
            current.clear();
        }
    }
    current == target
}

#[test]
fn four_themes_render_parity() {
    let state = build_sample_state(12);
    let viewport = PipeDispatchLedgerViewport::default();
    let mut counts = Vec::new();
    let mut canvas_fills = BTreeSet::new();

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_pipe_leak_dispatch_ledger_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.within_budget);
        assert!(stats.rows_rendered > 0);
        counts.push(cmds.len());
        if let Some(sig) = first_canvas_fill_signature(&cmds) {
            canvas_fills.insert(sig);
        }
    }

    assert_eq!(counts.len(), 4);
    for count in &counts {
        assert_eq!(*count, counts[0]);
    }
    assert_eq!(canvas_fills.len(), 4);
}

#[test]
fn max_dispatch_rows_budget_cap() {
    let state = build_sample_state(128);
    let large_viewport = PipeDispatchLedgerViewport {
        width: 1920.0,
        height: 4000.0,
    };
    let (cmds, stats) =
        render_pipe_leak_dispatch_ledger_view(&state, large_viewport, DawThemeId::Dark);
    assert!(cmds.len() <= PIPE_DISPATCH_LEDGER_MAX_DRAW_COMMANDS);
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.within_budget);
    assert!(stats.rows_rendered > 0);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let state = build_sample_state(128);
    let viewport = PipeDispatchLedgerViewport {
        width: 1920.0,
        height: 4000.0,
    };
    let (cmds, stats) = render_pipe_leak_dispatch_ledger_view(&state, viewport, DawThemeId::Dark);
    let w4_upper_bound: usize = 1150;
    let combined = w4_upper_bound + cmds.len();
    assert!(stats.within_budget);
    assert!(combined <= PIPELEAK_COMBINED_MAX_DRAW_COMMANDS);
    assert!(combined <= 2400);
}

#[test]
fn empty_rows_zh_copy() {
    assert_eq!(UI_COPY_CATALOG.len(), 15);
    for &(key, val) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!val.is_empty());
        assert!(!val.bytes().any(|b| b.is_ascii_alphabetic()));
        assert_eq!(copy_value(key), val);
    }

    let state = PipeLeakDispatchLedgerViewState::default();
    let viewport = PipeDispatchLedgerViewport::default();
    let (cmds, stats) = render_pipe_leak_dispatch_ledger_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);

    let has_empty_copy = cmds
        .iter()
        .any(|cmd| format!("{cmd:?}").contains(COPY_EMPTY_ROWS));
    assert!(has_empty_copy);
}

#[test]
fn no_rgba_token_only() {
    let state = build_sample_state(12);
    let viewport = PipeDispatchLedgerViewport::default();
    let (cmds, _) = render_pipe_leak_dispatch_ledger_view(&state, viewport, DawThemeId::Dark);
    let has_token_none = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::RoundedRect { fill, stroke, .. }
        | Draw2dCommand::Circle { fill, stroke, .. } => {
            matches!(fill, Draw2dColor::Token(_)) || matches!(stroke, Draw2dColor::Token(_))
        }
        _ => false,
    });
    assert!(has_token_none);
}

#[test]
fn filter_modes_and_degenerate_viewport() {
    let mut state = build_sample_state(16);
    state.filter = PipeDispatchFilter::AllEvents;
    assert_eq!(state.filtered_rows().len(), 16);
    state.filter = PipeDispatchFilter::InspectAndAbove;
    assert_eq!(state.filtered_rows().len(), 12);
    state.filter = PipeDispatchFilter::ExcavationAndAbove;
    assert_eq!(state.filtered_rows().len(), 8);
    state.filter = PipeDispatchFilter::EmergencyOnly;
    assert_eq!(state.filtered_rows().len(), 4);

    let degenerate = PipeDispatchLedgerViewport {
        width: 0.0,
        height: -10.0,
    };
    let (cmds, stats) = render_pipe_leak_dispatch_ledger_view(&state, degenerate, DawThemeId::Dark);
    assert!(cmds.is_empty());
    assert_eq!(stats.total_commands, 0);
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("pipe_leak_dispatch_ledger_ui");
    let files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];

    let forbidden_substrings = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["Draw2dColor::", "Rgba"].concat(),
        [".un", "wrap("].concat(),
        [".ex", "pect("].concat(),
        ["pa", "nic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
    ];
    let forbidden_ident = ["ge", "n"].concat();

    for file_name in files {
        let path = dir.join(file_name);
        let read_result = std::fs::read_to_string(&path);
        assert!(read_result.is_ok(), "failed to read {file_name}");
        if let Ok(content) = read_result {
            for pattern in &forbidden_substrings {
                assert!(
                    !content.contains(pattern.as_str()),
                    "forbidden pattern in {file_name}"
                );
            }
            assert!(
                !contains_identifier_token(&content, &forbidden_ident),
                "forbidden identifier in {file_name}"
            );
        }
    }
}
