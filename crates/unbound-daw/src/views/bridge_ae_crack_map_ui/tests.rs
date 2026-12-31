use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS, CrackMapViewState, UI_COPY_CATALOG,
    render_bridge_ae_crack_map,
};

fn fixture_state(
    theme_id: DawThemeId,
    point_count: usize,
    wire_break_count: usize,
) -> CrackMapViewState {
    CrackMapViewState {
        theme_id,
        selected_member: String::from("南塔斜拉索一号"),
        b_value: 1.14,
        tensile_ratio: 0.54,
        shear_ratio: 0.28,
        wire_break_count,
        point_count,
    }
}

fn assert_command_colors_token_only(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(matches!(fill, Draw2dColor::Token(_)));
                assert!(matches!(stroke, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Line { color, .. }
            | Draw2dCommand::Polyline { color, .. }
            | Draw2dCommand::Text { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            _ => {}
        }
    }
}

#[test]
fn four_theme_draw2d_budget() {
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let state = fixture_state(theme, 260, 6);
        let tokens = StudioThemeTokens::for_theme(theme);
        let mut cmds = Vec::new();
        render_bridge_ae_crack_map(&state, tokens, &mut cmds);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS);
        assert_command_colors_token_only(&cmds);
        counts.push(cmds.len());
    }
    assert_eq!(BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS, 1150);
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn oversize_point_budget_cap() {
    let state = fixture_state(DawThemeId::Dark, 9999, 64);
    let tokens = StudioThemeTokens::for_theme(DawThemeId::Dark);
    let mut cmds = Vec::new();
    render_bridge_ae_crack_map(&state, tokens, &mut cmds);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS);
    assert_command_colors_token_only(&cmds);
}

#[test]
fn empty_state_zh_copy() {
    let state = fixture_state(DawThemeId::Dark, 0, 0);
    let tokens = StudioThemeTokens::for_theme(DawThemeId::Dark);
    let mut cmds = Vec::new();
    render_bridge_ae_crack_map(&state, tokens, &mut cmds);
    assert!(cmds.len() <= BRIDGE_AE_CRACK_MAP_MAX_DRAW_CMDS);
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "暂无声发射撞击记录",
        _ => false,
    });
    assert!(has_empty_copy);
}

#[test]
fn ui_copy_catalog_pure_zh() {
    for (k, v) in UI_COPY_CATALOG {
        assert!(!k.is_empty());
        assert!(!v.is_empty());
        assert!(v.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        assert!(!v.chars().any(|c| c.is_ascii_alphabetic()));
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("bridge_ae_crack_map_ui");
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let rgba_ctor = ["Draw2dColor", "::", "Rgba"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_tr = ["trans", "mute"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let call_uw = ["un", "wrap("].concat();
    let call_ex = ["ex", "pect("].concat();
    let call_pn = ["pan", "ic!("].concat();
    let call_td = ["to", "do!("].concat();
    let call_ui = ["unimple", "mented!("].concat();
    let kw_g = ["g", "en"].concat();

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
        assert!(!content.contains(&kw_tr));
        assert!(!content.contains(&kw_hm));
        assert!(!content.contains(&kw_hs));
        assert!(!content.contains(&call_uw));
        assert!(!content.contains(&call_ex));
        assert!(!content.contains(&call_pn));
        assert!(!content.contains(&call_td));
        assert!(!content.contains(&call_ui));
        let has_g_ident = content
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|tok| tok == kw_g);
        assert!(!has_g_ident);
    }
}
