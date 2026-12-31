use std::path::Path;

use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::dam_seepage_monitor_ui::{
    DAM_MONITOR_MAX_DRAW_COMMANDS, DamSeepageMonitorViewState, UI_COPY_CATALOG, copy_text,
    render_dam_seepage_monitor_view,
};
use crate::views::studio_theme::DawThemeId;

fn build_full_load_state(bin_count: usize) -> DamSeepageMonitorViewState {
    let mut bins = Vec::with_capacity(bin_count);
    for idx in 0..bin_count {
        let phase = idx as f32 / bin_count.max(1) as f32;
        let energy = (0.18 + 0.78 * (phase * 9.4).sin().abs()).clamp(0.05, 0.99);
        bins.push(energy);
    }
    DamSeepageMonitorViewState {
        dam_name_zh: String::from("长江上游拱坝示范枢纽"),
        reservoir_level_m: 184.5,
        seepage_flow_l_s: 68.4,
        current_b_value: 0.79,
        shear_crack_ratio: 0.64,
        ae_triggered: true,
        piping_active: true,
        spectrum_bins_norm: bins,
    }
}

fn is_token_only(color: &Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
}

fn command_uses_only_tokens(cmd: &Draw2dCommand) -> bool {
    match cmd {
        Draw2dCommand::Rect { fill, stroke, .. } => is_token_only(fill) && is_token_only(stroke),
        Draw2dCommand::RoundedRect { fill, stroke, .. } => {
            is_token_only(fill) && is_token_only(stroke)
        }
        Draw2dCommand::Circle { fill, stroke, .. } => is_token_only(fill) && is_token_only(stroke),
        Draw2dCommand::Line { color, .. } => is_token_only(color),
        Draw2dCommand::Polyline { color, .. } => is_token_only(color),
        Draw2dCommand::Text { color, .. } => is_token_only(color),
        _ => true,
    }
}

#[test]
fn four_themes_render_parity() {
    let state = build_full_load_state(48);
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut baseline: Option<usize> = None;
    for theme in themes {
        let (commands, count) = render_dam_seepage_monitor_view(&state, 1280.0, 760.0, theme);
        assert_eq!(commands.len(), count);
        assert!(count <= DAM_MONITOR_MAX_DRAW_COMMANDS);
        match baseline {
            None => baseline = Some(count),
            Some(expected) => assert_eq!(count, expected),
        }
    }
}

#[test]
fn draw2d_within_1150() {
    let state = build_full_load_state(256);
    let (commands, count) =
        render_dam_seepage_monitor_view(&state, 1280.0, 760.0, DawThemeId::Dark);
    assert_eq!(commands.len(), count);
    assert!(count > 0);
    assert!(count <= DAM_MONITOR_MAX_DRAW_COMMANDS);
    println!("full_load_draw2d_count={count}");
}

#[test]
fn no_rgba_token_none_only() {
    let state = build_full_load_state(64);
    for theme in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let (commands, _) = render_dam_seepage_monitor_view(&state, 1280.0, 760.0, theme);
        for cmd in &commands {
            assert!(command_uses_only_tokens(cmd));
        }
    }
}

#[test]
fn ui_copy_catalog_pure_zh() {
    assert!(UI_COPY_CATALOG.len() >= 11);
    for &(key, val) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!val.is_empty());
        assert!(val.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
    assert_eq!(copy_text("panel_title"), "大坝渗漏与微震声发射监测台");
    assert_eq!(
        copy_text("empty_telemetry"),
        "当前暂无大坝渗漏与微震采集数据"
    );
}

#[test]
fn empty_telemetry_shows_zh_copy() {
    let state = DamSeepageMonitorViewState::empty();
    let (commands, count) =
        render_dam_seepage_monitor_view(&state, 1280.0, 760.0, DawThemeId::Dark);
    assert_eq!(commands.len(), count);
    assert!(count <= DAM_MONITOR_MAX_DRAW_COMMANDS);
    println!("empty_draw2d_count={count}");
    let expected = copy_text("empty_telemetry");
    let found = commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == expected,
        _ => false,
    });
    assert!(found);
}

#[test]
fn sanitize_non_finite_inputs_stay_within_budget() {
    let state = DamSeepageMonitorViewState {
        dam_name_zh: String::from("异常数值回归测试坝"),
        reservoir_level_m: f32::NAN,
        seepage_flow_l_s: f32::INFINITY,
        current_b_value: f32::NEG_INFINITY,
        shear_crack_ratio: f32::NAN,
        ae_triggered: false,
        piping_active: false,
        spectrum_bins_norm: vec![f32::NAN, f32::INFINITY, -5.0, 9.0],
    };
    let (commands, count) =
        render_dam_seepage_monitor_view(&state, f32::NAN, f32::INFINITY, DawThemeId::HighContrast);
    assert_eq!(commands.len(), count);
    assert!(count <= DAM_MONITOR_MAX_DRAW_COMMANDS);
    for cmd in &commands {
        assert!(command_uses_only_tokens(cmd));
    }
}

fn contains_ident(haystack: &str, target: &str) -> bool {
    let bytes = haystack.as_bytes();
    let t_bytes = target.as_bytes();
    if t_bytes.is_empty() || bytes.len() < t_bytes.len() {
        return false;
    }
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut i = 0;
    while i + t_bytes.len() <= bytes.len() {
        if &bytes[i..i + t_bytes.len()] == t_bytes {
            let left_ok = i == 0 || !is_word(bytes[i - 1]);
            let right_ok = i + t_bytes.len() == bytes.len() || !is_word(bytes[i + t_bytes.len()]);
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
        .join("dam_seepage_monitor_ui");
    let banned_substrings = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    let gen_ident = concat!("g", "en");
    let entries = std::fs::read_dir(&dir);
    assert!(entries.is_ok());
    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                assert!(!text.is_empty());
                for pat in &banned_substrings {
                    assert!(!text.contains(pat), "forbidden pattern found in {:?}", path);
                }
                assert!(
                    !contains_ident(&text, gen_ident),
                    "reserved ident found in {:?}",
                    path
                );
            }
        }
    }
}
