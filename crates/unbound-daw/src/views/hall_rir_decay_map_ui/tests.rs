use crate::views::studio_theme::DawThemeId;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    DecayMapTab, DecayMapViewport, HALL_RIR_DECAY_MAP_MAX_DRAW_COMMANDS, HallPointMarkerVm,
    HallRirDecayMapViewState, ModeBarVm, UI_COPY_CATALOG, render_hall_rir_decay_map_view,
};

fn build_fixture_state(point_count: usize, mode_count: usize) -> HallRirDecayMapViewState {
    let mut edc_curve_db = [0.0_f32; 64];
    for (idx, slot) in edc_curve_db.iter_mut().enumerate() {
        let t = idx as f32 / 63.0;
        let ripple = (t * 14.0).sin() * 0.45;
        *slot = (-58.0 * t + ripple).clamp(-60.0, 0.0);
    }
    let mut points = Vec::with_capacity(point_count);
    for idx in 0..point_count {
        let cols = 8usize;
        let row = idx / cols;
        let col = idx % cols;
        let norm_x = (col as f32 + 0.5) / cols as f32;
        let norm_y =
            ((row as f32 + 0.5) / ((point_count.div_ceil(cols)).max(1) as f32)).clamp(0.0, 1.0);
        points.push(HallPointMarkerVm {
            point_id: (idx + 1) as u32,
            zone_label: format!("池座区 {}", idx + 1),
            norm_x,
            norm_y,
            mid_t30_s: 1.68 + ((idx * 7) % 11) as f32 * 0.06,
            c80_db: -0.8 + ((idx * 5) % 9) as f32 * 0.45,
            sti_score: 0.52 + ((idx * 3) % 8) as f32 * 0.03,
            inr_valid: idx % 13 != 0,
        });
    }
    let mut modes = Vec::with_capacity(mode_count);
    for idx in 0..mode_count {
        modes.push(ModeBarVm {
            freq_hz: 24.0 + idx as f32 * 3.1,
            is_axial: idx % 4 == 0,
            is_clustered: idx == 9 || idx == 10 || idx == 21,
        });
    }
    HallRirDecayMapViewState {
        hall_title: String::from("国家交响音乐厅主厅十八测点实测快照"),
        active_tab: DecayMapTab::OctaveDecayCurve,
        selected_band_index: 2,
        schroeder_freq_hz: 84.5,
        bonello_monotonic: false,
        mid_t30_s: 1.94,
        mid_edt_s: 1.88,
        mid_c80_db: 1.2,
        mid_d50_ratio: 0.465,
        mean_sti: 0.62,
        edc_curve_db,
        points,
        modes,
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
fn four_themes_render_parity() {
    let state = build_fixture_state(32, 24);
    let viewport = DecayMapViewport {
        width: 1280.0,
        height: 760.0,
    };
    let mut counts = Vec::new();
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_hall_rir_decay_map_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.total_commands);
        assert_eq!(stats.points_rendered, 32);
        assert_eq!(stats.modes_rendered, 24);
        assert!(stats.within_budget);
        assert!(stats.total_commands <= HALL_RIR_DECAY_MAP_MAX_DRAW_COMMANDS);
        counts.push(stats.total_commands);
    }
    assert_eq!(counts[0], counts[1]);
    assert_eq!(counts[0], counts[2]);
    assert_eq!(counts[0], counts[3]);
}

#[test]
fn max_64_points_and_modes_budget_cap() {
    let state = build_fixture_state(64, 48);
    let viewport = DecayMapViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_hall_rir_decay_map_view(&state, viewport, DawThemeId::Dark);
    assert!(!cmds.is_empty());
    assert_eq!(cmds.len(), stats.total_commands);
    assert_eq!(stats.points_rendered, 64);
    assert_eq!(stats.modes_rendered, 48);
    assert!(stats.within_budget);
    assert!(stats.total_commands <= HALL_RIR_DECAY_MAP_MAX_DRAW_COMMANDS);
    assert_eq!(HALL_RIR_DECAY_MAP_MAX_DRAW_COMMANDS, 1150);
}

#[test]
fn empty_points_zh_copy() {
    let mut state = build_fixture_state(0, 0);
    state.active_tab = DecayMapTab::SeatHeatmap;
    state.bonello_monotonic = true;
    let viewport = DecayMapViewport {
        width: 1280.0,
        height: 760.0,
    };
    let (cmds, stats) = render_hall_rir_decay_map_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.points_rendered, 0);
    assert_eq!(stats.modes_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_copy = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == "当前尚未导入厅堂脉冲响应测点",
        _ => false,
    });
    assert!(has_empty_copy);
}

#[test]
fn no_rgba_token_only() {
    let state = build_fixture_state(64, 48);
    let viewport = DecayMapViewport {
        width: 1280.0,
        height: 760.0,
    };
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_hall_rir_decay_map_view(&state, viewport, theme);
        assert!(stats.within_budget);
        assert_command_colors_token_only(&cmds);
    }
}

#[test]
fn ui_copy_pure_zh_guard() {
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
        .join("hall_rir_decay_map_ui");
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
