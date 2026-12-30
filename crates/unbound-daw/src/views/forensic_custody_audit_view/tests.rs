use crate::views::forensic_custody_audit_view::{
    CustodyEventRowVm, FORENSIC_CUSTODY_AUDIT_DRAW2D_BUDGET, FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS,
    FORENSIC_ENF_COMBINED_DRAW2D_BUDGET, ForensicCustodyAuditAction, ForensicCustodyAuditState,
    PRESENCE_BOOST_MAX_DB, PRESENCE_BOOST_MIN_DB, UI_COPY_CATALOG,
    build_forensic_custody_audit_commands, reduce_forensic_custody_audit_action,
};
use crate::views::studio_theme::DawThemeId;
use std::fs;
use std::path::Path;

fn sample_full_load_state() -> ForensicCustodyAuditState {
    let mut events = Vec::with_capacity(FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS);
    for idx in 0..FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS {
        events.push(CustodyEventRowVm {
            seq_index: idx as u32 + 1,
            action_label_zh: "哈希复核".to_string(),
            operator_badge_id: format!("鉴{}", 1000 + idx),
            summary_zh: format!("第{}号检材状态核验完成", idx + 1),
            link_hash_short_hex: format!("{:08x}", 0xA1B2_0000u32 + idx as u32),
            verified: true,
        });
    }
    ForensicCustodyAuditState {
        case_number: "司鉴2026-0198".to_string(),
        laboratory_name: "声像司法鉴定中心".to_string(),
        exhibit_readonly_locked: true,
        chain_intact: true,
        sealed: false,
        notch_enabled: true,
        notch_harmonics: 4,
        presence_boost_db: 3.5,
        selected_event_index: Some(0),
        events,
    }
}

#[test]
fn all_four_themes_render_within_budget_full_load() {
    let state = sample_full_load_state();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = build_forensic_custody_audit_commands(&state, theme, 1280.0, 720.0);
        assert!(!cmds.is_empty());
        assert_eq!(stats.rendered_events, FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS);
        assert_eq!(stats.primitive_count, cmds.len());
        assert!(stats.within_budget);
        assert!(stats.primitive_count <= FORENSIC_CUSTODY_AUDIT_DRAW2D_BUDGET);
    }
    assert_eq!(FORENSIC_CUSTODY_AUDIT_DRAW2D_BUDGET, 950);
    assert_eq!(FORENSIC_ENF_COMBINED_DRAW2D_BUDGET, 2100);
    assert!(FORENSIC_ENF_COMBINED_DRAW2D_BUDGET <= 2400);
}

#[test]
fn degenerate_viewports_return_safely() {
    let state = sample_full_load_state();
    for (w, h) in [
        (0.0, 0.0),
        (-32.0, 480.0),
        (f32::NAN, 320.0),
        (640.0, f32::INFINITY),
    ] {
        let (cmds, stats) = build_forensic_custody_audit_commands(&state, DawThemeId::Dark, w, h);
        assert!(cmds.is_empty());
        assert_eq!(stats.primitive_count, 0);
        assert_eq!(stats.rendered_events, 0);
        assert!(stats.within_budget);
    }
}

#[test]
fn reducer_select_clamp_and_seal_guards() {
    let mut state = sample_full_load_state();
    reduce_forensic_custody_audit_action(&mut state, ForensicCustodyAuditAction::SelectEvent(3));
    assert_eq!(state.selected_event_index, Some(3));

    reduce_forensic_custody_audit_action(&mut state, ForensicCustodyAuditAction::SelectEvent(99));
    assert_eq!(state.selected_event_index, Some(3));

    reduce_forensic_custody_audit_action(
        &mut state,
        ForensicCustodyAuditAction::AdjustPresenceBoostDb(50.0),
    );
    assert_eq!(state.presence_boost_db, PRESENCE_BOOST_MAX_DB);

    reduce_forensic_custody_audit_action(
        &mut state,
        ForensicCustodyAuditAction::AdjustPresenceBoostDb(-100.0),
    );
    assert_eq!(state.presence_boost_db, PRESENCE_BOOST_MIN_DB);

    reduce_forensic_custody_audit_action(
        &mut state,
        ForensicCustodyAuditAction::AdjustPresenceBoostDb(f32::NAN),
    );
    assert_eq!(state.presence_boost_db, PRESENCE_BOOST_MIN_DB);

    reduce_forensic_custody_audit_action(&mut state, ForensicCustodyAuditAction::ToggleNotchFilter);
    assert!(!state.notch_enabled);

    state.chain_intact = false;
    reduce_forensic_custody_audit_action(&mut state, ForensicCustodyAuditAction::RequestSealCase);
    assert!(!state.sealed);

    state.chain_intact = true;
    state.exhibit_readonly_locked = false;
    reduce_forensic_custody_audit_action(&mut state, ForensicCustodyAuditAction::RequestSealCase);
    assert!(!state.sealed);

    state.exhibit_readonly_locked = true;
    reduce_forensic_custody_audit_action(&mut state, ForensicCustodyAuditAction::RequestSealCase);
    assert!(state.sealed);

    reduce_forensic_custody_audit_action(&mut state, ForensicCustodyAuditAction::ToggleNotchFilter);
    assert!(!state.notch_enabled);

    reduce_forensic_custody_audit_action(
        &mut state,
        ForensicCustodyAuditAction::AdjustPresenceBoostDb(4.0),
    );
    assert_eq!(state.presence_boost_db, PRESENCE_BOOST_MIN_DB);

    reduce_forensic_custody_audit_action(
        &mut state,
        ForensicCustodyAuditAction::RequestExportCourtReport,
    );
    assert!(state.sealed);
}

#[test]
fn reducer_hash_reverify_updates_chain_intact() {
    let mut state = sample_full_load_state();
    state.chain_intact = false;
    reduce_forensic_custody_audit_action(
        &mut state,
        ForensicCustodyAuditAction::RequestHashReverify,
    );
    assert!(state.chain_intact);

    if let Some(first) = state.events.first_mut() {
        first.verified = false;
    }
    reduce_forensic_custody_audit_action(
        &mut state,
        ForensicCustodyAuditAction::RequestHashReverify,
    );
    assert!(!state.chain_intact);
}

#[test]
fn ui_copy_catalog_is_simplified_chinese_and_non_empty() {
    assert_eq!(UI_COPY_CATALOG.len(), 10);
    for &(key, text) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!text.is_empty());
        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}

fn contains_ident(haystack: &str, ident: &str) -> bool {
    let bytes = haystack.as_bytes();
    let needle = ident.as_bytes();
    let mut i = 0usize;
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let left_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            let right_idx = i + needle.len();
            let right_ok = right_idx == bytes.len()
                || !(bytes[right_idx].is_ascii_alphanumeric() || bytes[right_idx] == b'_');
            if left_ok && right_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("forensic_custody_audit_view");
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let rgba_literal = concat!("Draw2dColor", "::Rgba");
    let forbidden_tokens = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("pan", "ic"),
        concat!("to", "do"),
        concat!("unimple", "mented"),
    ];
    let gen_ident = concat!("g", "en");

    for file_name in ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"] {
        let path = dir.join(file_name);
        let content = fs::read_to_string(&path).unwrap_or_default();
        assert!(!content.is_empty(), "missing file: {file_name}");
        assert!(!content.contains(line_comment), "comment in {file_name}");
        assert!(!content.contains(block_comment), "comment in {file_name}");
        assert!(!content.contains(rgba_literal), "rgba in {file_name}");
        assert!(
            !contains_ident(&content, gen_ident),
            "reserved ident in {file_name}"
        );
        for token in forbidden_tokens {
            assert!(!contains_ident(&content, token), "{token} in {file_name}");
        }
    }
}
