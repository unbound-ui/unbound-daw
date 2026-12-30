use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::Draw2dCommand;

use super::{
    CustodyEventRowVm, FORENSIC_CUSTODY_AUDIT_DRAW2D_BUDGET, FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS,
    FORENSIC_ENF_COMBINED_DRAW2D_BUDGET, ForensicCustodyAuditAction, ForensicCustodyAuditState,
    UI_COPY_CATALOG, build_forensic_custody_audit_commands, reduce_forensic_custody_audit_action,
};

fn build_fixture_state(event_count: usize) -> ForensicCustodyAuditState {
    let mut events = Vec::with_capacity(event_count);
    for idx in 0..event_count {
        events.push(CustodyEventRowVm {
            seq_index: idx as u32,
            action_label_zh: String::from("检材哈希复核"),
            operator_badge_id: format!("JD-{:04}", idx + 100),
            summary_zh: format!("第 {} 步非破坏性审计核验通过", idx + 1),
            link_hash_short_hex: format!("A1B2C{:03X}", idx),
            verified: true,
        });
    }
    ForensicCustodyAuditState {
        case_number: String::from("SF-2026-01461"),
        laboratory_name: String::from("声像司法鉴定中心"),
        exhibit_readonly_locked: true,
        chain_intact: true,
        sealed: false,
        notch_enabled: true,
        notch_harmonics: 4,
        presence_boost_db: 2.5,
        selected_event_index: Some(0),
        events,
    }
}

#[test]
fn four_themes_full_load_within_budget() {
    let state = build_fixture_state(FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS);
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    for theme in themes {
        let (cmds, stats) = build_forensic_custody_audit_commands(&state, theme, 960.0, 680.0);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.primitive_count);
        assert_eq!(stats.rendered_events, FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS);
        assert!(stats.within_budget);
        assert!(stats.primitive_count <= FORENSIC_CUSTODY_AUDIT_DRAW2D_BUDGET);
    }
    assert_eq!(FORENSIC_CUSTODY_AUDIT_DRAW2D_BUDGET, 950);
    assert_eq!(FORENSIC_ENF_COMBINED_DRAW2D_BUDGET, 2100);
    assert!(FORENSIC_ENF_COMBINED_DRAW2D_BUDGET <= 2400);
}

#[test]
fn events_clamped_to_max_visible() {
    let state = build_fixture_state(24);
    let (cmds, stats) =
        build_forensic_custody_audit_commands(&state, DawThemeId::Dark, 960.0, 820.0);
    assert_eq!(stats.rendered_events, FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS);
    assert!(stats.within_budget);
    assert_eq!(cmds.len(), stats.primitive_count);
}

#[test]
fn degenerate_viewports_safe() {
    let state = build_fixture_state(4);
    for (w, h) in [
        (0.0, 0.0),
        (-10.0, 400.0),
        (400.0, -5.0),
        (f32::NAN, 400.0),
        (400.0, f32::INFINITY),
    ] {
        let (cmds, stats) = build_forensic_custody_audit_commands(&state, DawThemeId::Dark, w, h);
        assert!(cmds.is_empty());
        assert_eq!(stats.primitive_count, 0);
        assert_eq!(stats.rendered_events, 0);
        assert!(stats.within_budget);
    }
}

#[test]
fn reduce_actions_deterministic_and_seal_guarded() {
    let mut state = build_fixture_state(6);

    reduce_forensic_custody_audit_action(&mut state, ForensicCustodyAuditAction::SelectEvent(3));
    assert_eq!(state.selected_event_index, Some(3));

    reduce_forensic_custody_audit_action(&mut state, ForensicCustodyAuditAction::SelectEvent(99));
    assert_eq!(state.selected_event_index, None);

    reduce_forensic_custody_audit_action(&mut state, ForensicCustodyAuditAction::ToggleNotchFilter);
    assert!(!state.notch_enabled);

    reduce_forensic_custody_audit_action(
        &mut state,
        ForensicCustodyAuditAction::AdjustPresenceBoostDb(20.0),
    );
    assert_eq!(state.presence_boost_db, 12.0);

    reduce_forensic_custody_audit_action(
        &mut state,
        ForensicCustodyAuditAction::AdjustPresenceBoostDb(-30.0),
    );
    assert_eq!(state.presence_boost_db, -6.0);

    reduce_forensic_custody_audit_action(
        &mut state,
        ForensicCustodyAuditAction::AdjustPresenceBoostDb(f32::NAN),
    );
    assert_eq!(state.presence_boost_db, -6.0);

    reduce_forensic_custody_audit_action(&mut state, ForensicCustodyAuditAction::RequestSealCase);
    assert!(state.sealed);

    reduce_forensic_custody_audit_action(&mut state, ForensicCustodyAuditAction::ToggleNotchFilter);
    assert!(!state.notch_enabled);

    reduce_forensic_custody_audit_action(
        &mut state,
        ForensicCustodyAuditAction::AdjustPresenceBoostDb(5.0),
    );
    assert_eq!(state.presence_boost_db, -6.0);

    state.events[2].verified = false;
    reduce_forensic_custody_audit_action(
        &mut state,
        ForensicCustodyAuditAction::RequestHashReverify,
    );
    assert!(!state.chain_intact);
}

#[test]
fn ui_copy_catalog_pure_simplified_chinese() {
    let required_keys = [
        "panel_title",
        "readonly_badge",
        "chain_intact_badge",
        "chain_broken_badge",
        "sealed_badge",
        "notch_control_label",
        "bandpass_control_label",
        "action_verify_hash",
        "action_seal_case",
        "action_export_court_report",
    ];
    for key in required_keys {
        assert!(UI_COPY_CATALOG.iter().any(|(k, _)| *k == key));
    }
    for (k, v) in UI_COPY_CATALOG {
        assert!(!k.is_empty());
        assert!(!v.is_empty());
        assert!(v.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        assert!(!v.chars().any(|c| c.is_ascii_alphabetic()));
    }
}

#[test]
fn theme_switching_changes_rendered_commands() {
    let state = build_fixture_state(4);
    let (dark_cmds, _) =
        build_forensic_custody_audit_commands(&state, DawThemeId::Dark, 800.0, 600.0);
    let (light_cmds, _) =
        build_forensic_custody_audit_commands(&state, DawThemeId::Light, 800.0, 600.0);
    let (warm_cmds, _) =
        build_forensic_custody_audit_commands(&state, DawThemeId::WarmAnalog, 800.0, 600.0);
    let (hc_cmds, _) =
        build_forensic_custody_audit_commands(&state, DawThemeId::HighContrast, 800.0, 600.0);

    let first_fill = |cmds: &[Draw2dCommand]| match cmds.first() {
        Some(Draw2dCommand::RoundedRect { fill, .. }) => Some(*fill),
        _ => None,
    };
    assert_ne!(first_fill(&dark_cmds), first_fill(&light_cmds));
    assert_ne!(first_fill(&dark_cmds), first_fill(&warm_cmds));
    assert_ne!(first_fill(&dark_cmds), first_fill(&hc_cmds));
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("forensic_custody_audit_view");
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let rgba_ctor = ["Draw2dColor", "::", "Rgba"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let call_uw = ["un", "wrap("].concat();
    let call_ex = ["ex", "pect("].concat();
    let call_pn = ["pan", "ic!("].concat();
    let call_td = ["to", "do!("].concat();
    let call_ui = ["unimple", "mented!("].concat();
    let kw_g = ["g", "en"].concat();

    let prod_files = ["mod.rs", "copy.rs", "state.rs", "render.rs"];
    let all_files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];

    for name in all_files {
        let path = dir.join(name);
        let content = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(!content.contains(&slash_slash));
        assert!(!content.contains(&slash_star));
        assert!(!content.contains(&star_slash));
        assert!(!content.contains(&rgba_ctor));
        assert!(!content.contains(&kw_u));
        assert!(!content.contains(&kw_e));
        assert!(!content.contains(&kw_hm));
        assert!(!content.contains(&kw_hs));
        let has_g_ident = content
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|tok| tok == kw_g);
        assert!(!has_g_ident);
        if prod_files.contains(&name) {
            assert!(!content.contains(&call_uw));
            assert!(!content.contains(&call_ex));
            assert!(!content.contains(&call_pn));
            assert!(!content.contains(&call_td));
            assert!(!content.contains(&call_ui));
        }
    }
}
