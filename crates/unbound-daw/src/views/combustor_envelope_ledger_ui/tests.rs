use crate::views::combustor_envelope_ledger_ui::{
    COMBUSTOR_ENVELOPE_LEDGER_MAX_DRAW_COMMANDS, CombustorEnvelopeLedgerViewState,
    EnvelopeLedgerFilter, EnvelopeLedgerRowVm, EnvelopeLedgerViewport,
    THERMOACOUST_COMBINED_MAX_DRAW_COMMANDS, UI_COPY_CATALOG,
    render_combustor_envelope_ledger_view, sample_envelope_ledger_state,
};
use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

const W4_MAX_DRAW_COMMANDS_REF: usize = 1_150;
const GLOBAL_DUAL_VIEW_MAX_COMMANDS: usize = 2_400;

fn default_viewport() -> EnvelopeLedgerViewport {
    EnvelopeLedgerViewport {
        width: 1_280.0,
        height: 760.0,
    }
}

fn build_max_rows_state(count: usize) -> CombustorEnvelopeLedgerViewState {
    let mut rows = Vec::with_capacity(count);
    for idx in 0..count {
        let rank = (idx % 4) as u8;
        let grade = match rank {
            0 => "稳态安全",
            1 => "前兆关注",
            2 => "减负荷调优",
            _ => "紧急跳机",
        };
        rows.push(EnvelopeLedgerRowVm {
            record_id: 2_000 + idx as u64,
            condition_label_zh: format!("热声包线满载测试工况{}", idx + 1),
            load_pct: 60.0 + (idx % 40) as f32,
            equivalence_ratio: 0.50 + (idx % 15) as f32 * 0.01,
            pressure_kpa_rms: 1.5 + rank as f32 * 3.2,
            rayleigh_index: -0.20 + rank as f32 * 0.35,
            grade_label_zh: String::from(grade),
            severity_rank: rank,
            requires_emergency_trip: rank >= 3,
        });
    }
    CombustorEnvelopeLedgerViewState {
        campaign_code: String::from("满载压测批次"),
        standard_label_zh: String::from("燃气轮机燃烧动态监测与包线保护规范"),
        filter: EnvelopeLedgerFilter::AllRecords,
        selected_record_id: Some(2_003),
        checksum_hex: String::from("A1B2C3D4E5F60718"),
        rows,
    }
}

fn assert_no_rgba_in_commands(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            Draw2dCommand::RoundedRect { fill, border, .. } => {
                assert!(matches!(fill, Draw2dColor::Token(_)));
                assert!(matches!(border, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Line { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Text { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            _ => {}
        }
    }
}

#[test]
fn four_themes_render_parity() {
    let state = sample_envelope_ledger_state();
    let vp = default_viewport();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut baseline_total: Option<usize> = None;
    let mut baseline_rows: Option<usize> = None;
    for theme in themes {
        let (cmds, stats) = render_combustor_envelope_ledger_view(&state, vp, theme);
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        assert_eq!(stats.rows_rendered, state.rows.len());
        assert_no_rgba_in_commands(&cmds);
        match baseline_total {
            Some(prev) => assert_eq!(prev, stats.total_commands),
            None => baseline_total = Some(stats.total_commands),
        }
        match baseline_rows {
            Some(prev) => assert_eq!(prev, stats.rows_rendered),
            None => baseline_rows = Some(stats.rows_rendered),
        }
    }
}

#[test]
fn max_envelope_rows_budget_cap() {
    let state = build_max_rows_state(128);
    let tall_vp = EnvelopeLedgerViewport {
        width: 1_920.0,
        height: 2_160.0,
    };
    let (cmds, stats) = render_combustor_envelope_ledger_view(&state, tall_vp, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= COMBUSTOR_ENVELOPE_LEDGER_MAX_DRAW_COMMANDS);
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.rows_rendered > 0);
    assert_no_rgba_in_commands(&cmds);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let state = build_max_rows_state(128);
    let tall_vp = EnvelopeLedgerViewport {
        width: 1_920.0,
        height: 2_160.0,
    };
    let (_, stats) = render_combustor_envelope_ledger_view(&state, tall_vp, DawThemeId::Dark);
    let combined = W4_MAX_DRAW_COMMANDS_REF + stats.total_commands;
    assert!(combined <= THERMOACOUST_COMBINED_MAX_DRAW_COMMANDS);
    assert!(combined <= GLOBAL_DUAL_VIEW_MAX_COMMANDS);
}

#[test]
fn empty_rows_zh_copy() {
    let mut state = sample_envelope_ledger_state();
    state.rows.clear();
    let (cmds, stats) =
        render_combustor_envelope_ledger_view(&state, default_viewport(), DawThemeId::Dark);
    assert!(stats.within_budget);
    assert_eq!(stats.rows_rendered, 0);
    let expected_empty = "当前筛选条件下无燃烧室工况包线记录";
    let found_empty = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == expected_empty,
        _ => false,
    });
    assert!(found_empty);
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.is_empty());
        assert!(
            !value.chars().any(|ch| ch.is_ascii_alphabetic()),
            "UI_COPY_CATALOG contains ASCII letter for key {key}: {value}"
        );
    }
    let required_keys = [
        "panel_title",
        "filter_all",
        "filter_watch",
        "filter_runback",
        "filter_trip",
        "col_condition",
        "col_load_equiv",
        "col_pressure",
        "col_rayleigh",
        "col_grade",
        "action_pilot_tune",
        "action_runback",
        "action_export_csv",
        "label_checksum",
        "empty_rows",
    ];
    for req_key in required_keys {
        assert!(
            UI_COPY_CATALOG.iter().any(|(k, _)| *k == req_key),
            "missing required copy key {req_key}"
        );
    }
}

#[test]
fn no_rgba_token_only() {
    let mut state = sample_envelope_ledger_state();
    let filters = [
        EnvelopeLedgerFilter::AllRecords,
        EnvelopeLedgerFilter::WatchAndAbove,
        EnvelopeLedgerFilter::RunbackAndAbove,
        EnvelopeLedgerFilter::TripOnly,
    ];
    for filter in filters {
        state.filter = filter;
        let (cmds, stats) =
            render_combustor_envelope_ledger_view(&state, default_viewport(), DawThemeId::Light);
        assert!(stats.within_budget);
        assert_no_rgba_in_commands(&cmds);
    }
}

#[test]
fn filter_and_non_finite_metric_handling() {
    let mut state = sample_envelope_ledger_state();
    state.filter = EnvelopeLedgerFilter::TripOnly;
    let (trip_cmds, trip_stats) =
        render_combustor_envelope_ledger_view(&state, default_viewport(), DawThemeId::Dark);
    assert_eq!(trip_stats.rows_rendered, 1);
    assert_no_rgba_in_commands(&trip_cmds);

    state.filter = EnvelopeLedgerFilter::AllRecords;
    state.rows[0].load_pct = f32::NAN;
    state.rows[0].rayleigh_index = f32::INFINITY;
    let (nan_cmds, nan_stats) = render_combustor_envelope_ledger_view(
        &state,
        EnvelopeLedgerViewport {
            width: f32::NAN,
            height: f32::NEG_INFINITY,
        },
        DawThemeId::HighContrast,
    );
    assert!(nan_stats.within_budget);
    assert_no_rgba_in_commands(&nan_cmds);
}

#[test]
fn source_hygiene_guard() {
    let files = [
        ("mod.rs", include_str!("mod.rs")),
        ("copy.rs", include_str!("copy.rs")),
        ("state.rs", include_str!("state.rs")),
        ("render.rs", include_str!("render.rs")),
        ("tests.rs", include_str!("tests.rs")),
    ];
    let forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
        concat!("Draw2dColor::", "Rgba"),
    ];
    for (filename, content) in files {
        for token in forbidden {
            assert!(
                !content.contains(token),
                "forbidden token found in {filename}"
            );
        }
        for line in content.lines() {
            for word in line.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_')) {
                assert_ne!(word, concat!("g", "en"), "reserved keyword in {filename}");
            }
        }
    }
}
