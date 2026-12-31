use crate::views::studio_theme::DawThemeId;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    BearingSectorVm, BearingTargetViewport, HYDRO_BEARING_TARGET_MAX_DRAW_COMMANDS,
    HYDROSONAR_COMBINED_MAX_DRAW_COMMANDS, HydroBearingTargetViewState, TargetTrackRowVm,
    UI_COPY_CATALOG, render_hydro_bearing_target_view,
};

fn build_fixture(sector_count: usize, target_count: usize) -> HydroBearingTargetViewState {
    let mut sectors = Vec::with_capacity(sector_count);
    for i in 0..sector_count {
        let frac = if sector_count > 1 {
            (i as f32) / ((sector_count - 1) as f32)
        } else {
            0.5
        };
        let azimuth_deg = -180.0 + frac * 360.0;
        let energy_norm = ((i as f32 * 0.37).sin().abs() * 0.85 + 0.1).clamp(0.0, 1.0);
        sectors.push(BearingSectorVm {
            azimuth_deg,
            energy_norm,
        });
    }

    let mut targets = Vec::with_capacity(target_count);
    for i in 0..target_count {
        let detected = i % 3 != 2;
        let radial_velocity_m_s = match i % 3 {
            0 => 3.2 + (i as f32) * 0.4,
            1 => -2.1 - (i as f32) * 0.25,
            _ => 0.01,
        };
        let motion_label_zh = match i % 3 {
            0 => String::from("正在接近"),
            1 => String::from("正在远离"),
            _ => String::from("相对静止"),
        };
        targets.push(TargetTrackRowVm {
            target_id: format!("T-{:02}", i + 1),
            target_name: format!("水下目标{}", i + 1),
            bearing_deg: -150.0 + (i as f32) * 20.0,
            range_m: 1200.0 + (i as f32) * 450.0,
            signal_excess_db: if detected {
                6.5 + (i as f32) * 1.1
            } else {
                -3.2 - (i as f32) * 0.4
            },
            radial_velocity_m_s,
            motion_label_zh,
            detected,
        });
    }

    HydroBearingTargetViewState {
        mission_name: String::from("南海深水监听一号"),
        sectors,
        targets,
    }
}

fn transparent_stroke_is_token_none(cmd: &Draw2dCommand) -> bool {
    match cmd {
        Draw2dCommand::RoundedRect {
            stroke,
            stroke_width,
            ..
        }
        | Draw2dCommand::Circle {
            stroke,
            stroke_width,
            ..
        } => {
            if *stroke_width <= 0.0 {
                *stroke == Draw2dColor::Token(Token::NONE)
            } else {
                true
            }
        }
        _ => true,
    }
}

#[test]
fn four_themes_render_parity() {
    let state = build_fixture(36, 8);
    let viewport = BearingTargetViewport {
        width: 1120.0,
        height: 680.0,
    };
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut counts = Vec::with_capacity(4);
    let mut first_fills = Vec::with_capacity(4);
    for theme in themes {
        let (cmds, stats) = render_hydro_bearing_target_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert_eq!(stats.rows_rendered, 8);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= HYDRO_BEARING_TARGET_MAX_DRAW_COMMANDS);
        counts.push(stats.total_commands);
        if let Some(Draw2dCommand::RoundedRect { fill, .. }) = cmds.first() {
            first_fills.push(*fill);
        }
    }
    assert_eq!(counts.len(), 4);
    assert!(counts.iter().all(|&c| c == counts[0]));
    assert_eq!(first_fills.len(), 4);
    assert_ne!(first_fills[0], first_fills[1]);
    assert_ne!(first_fills[0], first_fills[2]);
    assert_ne!(first_fills[0], first_fills[3]);
    println!("four_themes_render_parity total_commands={}", counts[0]);
}

#[test]
fn combined_w4_w5_budget_cap() {
    let state = build_fixture(48, 24);
    let viewport = BearingTargetViewport {
        width: 1200.0,
        height: 760.0,
    };
    let (cmds, stats) = render_hydro_bearing_target_view(&state, viewport, DawThemeId::Dark);
    let w4_budget_cap: usize = 1150;
    assert_eq!(HYDRO_BEARING_TARGET_MAX_DRAW_COMMANDS, 950);
    assert_eq!(HYDROSONAR_COMBINED_MAX_DRAW_COMMANDS, 2100);
    assert_eq!(cmds.len(), stats.total_commands);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= HYDRO_BEARING_TARGET_MAX_DRAW_COMMANDS);
    assert!(w4_budget_cap + stats.total_commands <= HYDROSONAR_COMBINED_MAX_DRAW_COMMANDS);
    assert!(HYDROSONAR_COMBINED_MAX_DRAW_COMMANDS <= 2400);
    println!(
        "combined_w4_w5_budget_cap w5_total_commands={} rows_rendered={} combined_cap={}",
        stats.total_commands,
        stats.rows_rendered,
        w4_budget_cap + stats.total_commands
    );
}

#[test]
fn empty_targets_zh_copy() {
    let state = HydroBearingTargetViewState {
        mission_name: String::from("空海区巡检"),
        sectors: Vec::new(),
        targets: Vec::new(),
    };
    let viewport = BearingTargetViewport {
        width: 960.0,
        height: 600.0,
    };
    let (cmds, stats) = render_hydro_bearing_target_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.rows_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains("当前海区未检出被动声呐目标"),
        _ => false,
    });
    assert!(has_empty_copy);
    for (k, v) in UI_COPY_CATALOG {
        assert!(!k.is_empty());
        assert!(!v.is_empty());
        assert!(v.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        assert!(!v.chars().any(|c| c.is_ascii_alphabetic()));
    }
}

#[test]
fn no_rgba_token_only() {
    let state = build_fixture(32, 10);
    let viewport = BearingTargetViewport {
        width: 1024.0,
        height: 640.0,
    };
    for theme in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let (cmds, stats) = render_hydro_bearing_target_view(&state, viewport, theme);
        assert!(stats.within_budget);
        assert!(cmds.iter().all(transparent_stroke_is_token_none));
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("hydro_bearing_target_ui");
    let rgba_ctor = ["Draw2dColor", "::", "Rgba"].concat();
    for name in ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"] {
        let content = match std::fs::read_to_string(dir.join(name)) {
            Ok(text) => text,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(!content.contains(&rgba_ctor));
    }
}

#[test]
fn degenerate_viewports_safe() {
    let state = build_fixture(8, 4);
    for (w, h) in [
        (0.0, 0.0),
        (-10.0, 400.0),
        (400.0, -5.0),
        (f32::NAN, 400.0),
        (400.0, f32::INFINITY),
    ] {
        let viewport = BearingTargetViewport {
            width: w,
            height: h,
        };
        let (cmds, stats) = render_hydro_bearing_target_view(&state, viewport, DawThemeId::Dark);
        assert!(cmds.is_empty());
        assert_eq!(stats.total_commands, 0);
        assert_eq!(stats.rows_rendered, 0);
        assert!(stats.within_budget);
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("hydro_bearing_target_ui");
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
