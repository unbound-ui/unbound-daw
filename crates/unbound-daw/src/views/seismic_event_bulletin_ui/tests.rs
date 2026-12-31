use std::fs;
use std::path::Path;

use crate::views::studio_theme::DawThemeId;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_EMPTY_ENTRIES, COPY_FILTER_CONFIRMED, COPY_FILTER_ESCALATED, COPY_FILTER_PENDING,
    COPY_FILTER_REJECTED, UI_COPY_CATALOG,
};
use super::render::render_seismic_event_bulletin_view;
use super::state::{
    BulletinFilter, BulletinRowItem, BulletinViewport, INFRASOUND_COMBINED_MAX_DRAW_COMMANDS,
    SEISMIC_BULLETIN_MAX_DRAW_COMMANDS, SeismicEventBulletinAction, SeismicEventBulletinViewState,
    apply_bulletin_action, visible_rows,
};

fn sample_state(row_count: usize) -> SeismicEventBulletinViewState {
    let kinds = [
        "火山喷发",
        "火流星空爆",
        "人工爆破",
        "强震P/S波",
        "台风微压",
        "未分类瞬态",
    ];
    let reviews = [
        COPY_FILTER_PENDING,
        COPY_FILTER_CONFIRMED,
        COPY_FILTER_REJECTED,
        COPY_FILTER_ESCALATED,
    ];
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        rows.push(BulletinRowItem {
            event_id: 1001 + idx as u64,
            kind_label_zh: String::from(kinds[idx % kinds.len()]),
            arrival_label: format!(
                "2026-12-31 06:{:02}:{:02}.{:03}",
                idx % 60,
                (idx * 7) % 60,
                (idx * 137) % 1000
            ),
            azimuth_deg: (35.0 + idx as f32 * 41.5) % 360.0,
            peak_pressure_pa: 0.85 + (idx % 6) as f32 * 1.15,
            review_label_zh: String::from(reviews[idx % reviews.len()]),
        });
    }
    let selected_event_id = rows.first().map(|item| item.event_id);
    SeismicEventBulletinViewState {
        filter: BulletinFilter::All,
        selected_event_id,
        rows,
        alert_count: 2,
        checksum_hex: String::from("0xA4F9C21D8B3077E5"),
    }
}

fn manifest_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("seismic_event_bulletin_ui")
}

#[test]
fn four_themes_render_parity() {
    let state = sample_state(10);
    let viewport = BulletinViewport::default();
    let mut baseline_count: Option<usize> = None;
    let mut baseline_rows: Option<usize> = None;
    let mut first_fills = Vec::new();

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_seismic_event_bulletin_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.total_commands <= SEISMIC_BULLETIN_MAX_DRAW_COMMANDS);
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
fn combined_w4_w5_budget_cap() {
    let w4_budget: usize = 1150;
    assert_eq!(SEISMIC_BULLETIN_MAX_DRAW_COMMANDS, 950);
    assert_eq!(INFRASOUND_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert!(
        w4_budget + SEISMIC_BULLETIN_MAX_DRAW_COMMANDS <= INFRASOUND_COMBINED_MAX_DRAW_COMMANDS
    );
    assert!(INFRASOUND_COMBINED_MAX_DRAW_COMMANDS <= 2400);

    let heavy_state = sample_state(80);
    let tall_viewport = BulletinViewport {
        width: 1440.0,
        height: 2200.0,
    };
    let (cmds, stats) =
        render_seismic_event_bulletin_view(&heavy_state, tall_viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert!(cmds.len() <= SEISMIC_BULLETIN_MAX_DRAW_COMMANDS);
    assert!(w4_budget + cmds.len() <= INFRASOUND_COMBINED_MAX_DRAW_COMMANDS);
}

#[test]
fn ui_copy_and_empty_state_zh() {
    let required_keys = [
        "title",
        "filter_all",
        "filter_pending",
        "filter_confirmed",
        "filter_rejected",
        "filter_escalated",
        "action_confirm",
        "action_reject",
        "action_escalate",
        "empty_entries",
        "label_checksum",
        "label_alerts",
    ];
    assert_eq!(UI_COPY_CATALOG.len(), required_keys.len());
    for key in required_keys {
        let matched = UI_COPY_CATALOG.iter().find(|&&(k, _)| k == key);
        assert!(matched.is_some());
    }
    for &(_, text) in UI_COPY_CATALOG {
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }

    let empty_state = SeismicEventBulletinViewState::default();
    let (cmds, stats) = render_seismic_event_bulletin_view(
        &empty_state,
        BulletinViewport::default(),
        DawThemeId::Dark,
    );
    assert!(!cmds.is_empty());
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);
    let has_empty = cmds
        .iter()
        .any(|cmd| format!("{cmd:?}").contains(COPY_EMPTY_ENTRIES));
    assert!(has_empty);
}

#[test]
fn filter_and_review_actions() {
    let mut state = sample_state(8);
    assert_eq!(visible_rows(&state).len(), 8);

    assert!(apply_bulletin_action(
        &mut state,
        SeismicEventBulletinAction::ChangeFilter(BulletinFilter::PendingOnly),
    ));
    assert_eq!(visible_rows(&state).len(), 2);

    assert!(
        apply_bulletin_action(&mut state, SeismicEventBulletinAction::SelectEvent(1001),)
            || state.selected_event_id == Some(1001)
    );
    assert!(apply_bulletin_action(
        &mut state,
        SeismicEventBulletinAction::ConfirmSelected,
    ));
    assert_eq!(state.rows[0].review_label_zh, COPY_FILTER_CONFIRMED);

    assert!(apply_bulletin_action(
        &mut state,
        SeismicEventBulletinAction::RejectSelected,
    ));
    assert_eq!(state.rows[0].review_label_zh, COPY_FILTER_REJECTED);

    let prev_alerts = state.alert_count;
    assert!(apply_bulletin_action(
        &mut state,
        SeismicEventBulletinAction::EscalateSelected,
    ));
    assert_eq!(state.rows[0].review_label_zh, COPY_FILTER_ESCALATED);
    assert_eq!(state.alert_count, prev_alerts + 1);
}

#[test]
fn no_rgba_token_only() {
    let dir = manifest_dir();
    let files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    let color_ctor = ["Draw2dColor::", "Rgba"].concat();
    for name in files {
        let content = match fs::read_to_string(dir.join(name)) {
            Ok(text) => text,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(!content.contains(&color_ctor));
    }

    let state = sample_state(6);
    let (cmds, _) =
        render_seismic_event_bulletin_view(&state, BulletinViewport::default(), DawThemeId::Dark);
    let found_token_none = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Circle { stroke, .. } => *stroke == Draw2dColor::Token(Token::NONE),
        _ => false,
    });
    assert!(found_token_none);
}

#[test]
fn degenerate_viewport_returns_empty() {
    let state = sample_state(4);
    let bad_viewports = [
        BulletinViewport {
            width: 0.0,
            height: 760.0,
        },
        BulletinViewport {
            width: 1280.0,
            height: -12.0,
        },
        BulletinViewport {
            width: f32::NAN,
            height: 760.0,
        },
    ];
    for vp in bad_viewports {
        let (cmds, stats) = render_seismic_event_bulletin_view(&state, vp, DawThemeId::Dark);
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
        let content = match fs::read_to_string(dir.join(name)) {
            Ok(text) => text,
            Err(_) => {
                assert!(false);
                return;
            }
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
