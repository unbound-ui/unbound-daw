use std::fs;
use std::path::Path;

use crate::views::studio_theme::DawThemeId;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_EMPTY_RECORDS, COPY_FILTER_CONFIRMED, COPY_FILTER_PENDING, COPY_FILTER_REJECTED,
    COPY_STATE_UNCERTAIN, UI_COPY_CATALOG,
};
use super::render::render_bioacoustic_species_log_view;
use super::state::{
    BIOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS, BIOACOUSTIC_SPECIES_LOG_MAX_DRAW_COMMANDS,
    BioacousticSpeciesLogAction, BioacousticSpeciesLogViewState, SpeciesLogFilter,
    SpeciesLogRowItem, SpeciesLogViewport,
};

fn sample_state(row_count: usize) -> BioacousticSpeciesLogViewState {
    let species_names = [
        "大山雀",
        "红嘴蓝鹊",
        "棕头鸦雀",
        "黑枕黄鹂",
        "白颊噪鹛",
        "林雕鸮",
        "中华秋沙鸭",
        "泽蛙",
    ];
    let states = [
        COPY_FILTER_PENDING,
        COPY_FILTER_CONFIRMED,
        COPY_FILTER_REJECTED,
        COPY_STATE_UNCERTAIN,
    ];
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        rows.push(SpeciesLogRowItem {
            record_id: (idx + 1) as u64,
            species_name_zh: String::from(species_names[idx % species_names.len()]),
            timestamp_label: format!("06:{:02}:{:02}", (idx * 3) % 60, (idx * 17) % 60),
            peak_freq_hz: 2150.0 + (idx % 12) as f32 * 420.0,
            snr_db: 6.5 + (idx % 9) as f32 * 2.1,
            state_label_zh: String::from(states[idx % states.len()]),
        });
    }
    BioacousticSpeciesLogViewState {
        filter: SpeciesLogFilter::All,
        selected_record_id: rows.first().map(|row| row.record_id),
        rows,
        alert_count: 2,
        checksum_hex: String::from("0x9A4F2C81E7B3051D"),
    }
}

fn manifest_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("bioacoustic_species_log_ui")
}

#[test]
fn ui_copy_and_theme_matrix() {
    let required_keys = [
        "title",
        "filter_all",
        "filter_pending",
        "filter_confirmed",
        "filter_rejected",
        "action_confirm",
        "action_reject",
        "action_uncertain",
        "empty_records",
        "label_checksum",
        "label_alerts",
    ];
    for req in required_keys {
        let found = UI_COPY_CATALOG.iter().find(|&&(k, _)| k == req);
        assert!(found.is_some());
    }

    for &(_, text) in UI_COPY_CATALOG {
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }

    let state = sample_state(8);
    let viewport = SpeciesLogViewport::default();
    let w4_budget: usize = 1150;
    let mut baseline_count: Option<usize> = None;
    let mut baseline_rows: Option<usize> = None;
    let mut first_fills = Vec::new();

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_bioacoustic_species_log_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.total_commands <= BIOACOUSTIC_SPECIES_LOG_MAX_DRAW_COMMANDS);
        assert!(w4_budget + stats.total_commands <= BIOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS);
        assert!(BIOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS <= 2400);

        match baseline_count {
            None => baseline_count = Some(stats.total_commands),
            Some(expected) => assert_eq!(stats.total_commands, expected),
        }
        match baseline_rows {
            None => baseline_rows = Some(stats.rows_rendered),
            Some(expected) => assert_eq!(stats.rows_rendered, expected),
        }

        let first_fill = match cmds.first() {
            Some(Draw2dCommand::RoundedRect { fill, .. }) => Some(*fill),
            _ => None,
        };
        assert!(first_fill.is_some());
        first_fills.push(first_fill);
    }

    assert_ne!(first_fills[0], first_fills[1]);
    assert_ne!(first_fills[0], first_fills[2]);
    assert_ne!(first_fills[0], first_fills[3]);
}

#[test]
fn heavy_load_stays_within_budget() {
    let w4_budget: usize = 1150;
    assert_eq!(BIOACOUSTIC_SPECIES_LOG_MAX_DRAW_COMMANDS, 950);
    assert_eq!(BIOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert!(w4_budget + BIOACOUSTIC_SPECIES_LOG_MAX_DRAW_COMMANDS <= 2100);

    let heavy_state = sample_state(80);
    let tall_viewport = SpeciesLogViewport {
        width: 1440.0,
        height: 2200.0,
    };
    let (cmds, stats) =
        render_bioacoustic_species_log_view(&heavy_state, tall_viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert!(cmds.len() <= BIOACOUSTIC_SPECIES_LOG_MAX_DRAW_COMMANDS);
    assert!(w4_budget + cmds.len() <= BIOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS);
}

#[test]
fn filter_and_action_state_transitions() {
    let mut state = sample_state(4);
    assert_eq!(state.filtered_rows().len(), 4);
    assert_eq!(state.count_by_filter(SpeciesLogFilter::PendingOnly), 2);
    assert_eq!(state.count_by_filter(SpeciesLogFilter::ConfirmedOnly), 1);
    assert_eq!(state.count_by_filter(SpeciesLogFilter::RejectedOnly), 1);

    assert!(
        state.apply_action(BioacousticSpeciesLogAction::ChangeFilter(
            SpeciesLogFilter::PendingOnly
        ))
    );
    assert_eq!(state.filtered_rows().len(), 2);

    assert!(state.apply_action(BioacousticSpeciesLogAction::SelectRecord(4)));
    assert!(state.apply_action(BioacousticSpeciesLogAction::SelectRecord(1)));
    assert!(state.apply_action(BioacousticSpeciesLogAction::ConfirmSelected));
    assert_eq!(state.count_by_filter(SpeciesLogFilter::ConfirmedOnly), 2);

    assert!(state.apply_action(BioacousticSpeciesLogAction::MarkUncertainSelected));
    assert_eq!(state.count_by_filter(SpeciesLogFilter::PendingOnly), 2);

    assert!(state.apply_action(BioacousticSpeciesLogAction::RejectSelected));
    assert_eq!(state.count_by_filter(SpeciesLogFilter::RejectedOnly), 2);
}

#[test]
fn empty_records_zh_copy() {
    let state = sample_state(0);
    let viewport = SpeciesLogViewport::default();
    let (cmds, stats) = render_bioacoustic_species_log_view(&state, viewport, DawThemeId::Light);

    assert!(!cmds.is_empty());
    assert_eq!(stats.rows_rendered, 0);
    assert_eq!(stats.filtered_count, 0);
    assert!(stats.within_budget);

    let mut found_empty_copy = false;
    for cmd in &cmds {
        if format!("{cmd:?}").contains(COPY_EMPTY_RECORDS) {
            found_empty_copy = true;
            break;
        }
    }
    assert!(found_empty_copy);
}

#[test]
fn no_rgba_token_only() {
    let state = sample_state(6);
    let viewport = SpeciesLogViewport::default();
    let (cmds, _) = render_bioacoustic_species_log_view(&state, viewport, DawThemeId::Dark);
    let mut found_token_none = false;
    for cmd in &cmds {
        if let Draw2dCommand::Circle { stroke, .. } = cmd {
            if *stroke == Draw2dColor::Token(Token::NONE) {
                found_token_none = true;
            }
        }
    }
    assert!(found_token_none);
}

#[test]
fn degenerate_viewport_returns_empty() {
    let state = sample_state(4);
    let bad_viewports = [
        SpeciesLogViewport {
            width: 0.0,
            height: 760.0,
        },
        SpeciesLogViewport {
            width: 1280.0,
            height: -20.0,
        },
        SpeciesLogViewport {
            width: f32::NAN,
            height: 760.0,
        },
    ];
    for vp in bad_viewports {
        let (cmds, stats) = render_bioacoustic_species_log_view(&state, vp, DawThemeId::Dark);
        assert!(cmds.is_empty());
        assert_eq!(stats.total_commands, 0);
        assert_eq!(stats.rows_rendered, 0);
        assert!(stats.within_budget);
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = manifest_dir();
    let files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    let c_sl = ["/", "/"].concat();
    let c_bs = ["/", "*"].concat();
    let c_be = ["*", "/"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let color_ctor = ["Draw2dColor::", "Rgba"].concat();
    let call_uw = [".un", "wrap("].concat();
    let call_ex = [".ex", "pect("].concat();
    let call_pn = ["pan", "ic!"].concat();
    let call_td = ["to", "do!"].concat();
    let call_ui = ["unimple", "mented!"].concat();
    let kw_g = ["g", "en"].concat();

    for name in files {
        let result = fs::read_to_string(dir.join(name));
        assert!(result.is_ok());
        let Ok(content) = result else {
            return;
        };
        assert!(!content.contains(&c_sl));
        assert!(!content.contains(&c_bs));
        assert!(!content.contains(&c_be));
        assert!(!content.contains(&kw_u));
        assert!(!content.contains(&kw_e));
        assert!(!content.contains(&kw_hm));
        assert!(!content.contains(&kw_hs));
        assert!(!content.contains(&color_ctor));
        assert!(!content.contains(&call_uw));
        assert!(!content.contains(&call_ex));
        assert!(!content.contains(&call_pn));
        assert!(!content.contains(&call_td));
        assert!(!content.contains(&call_ui));
        let has_reserved_ident = content
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|tok| tok == kw_g);
        assert!(!has_reserved_ident);
    }
}
