use std::fs;
use std::path::Path;

use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::DawThemeId;

use super::{
    COMBUSTOR_MODAL_MAX_DRAW_COMMANDS, CombustorModalLcoViewState, CombustorModalTab,
    CombustorModalViewport, CombustorModeBarVm, UI_COPY_CATALOG, render_combustor_modal_lco_view,
};

fn build_full_load_state() -> CombustorModalLcoViewState {
    let spectrum_bins_norm: Vec<f32> = (0..32_usize)
        .map(|idx| {
            let phase = idx as f32 * 0.42;
            (0.22 + 0.62 * phase.sin().abs() + if idx == 9 || idx == 18 { 0.16 } else { 0.0 })
                .clamp(0.05, 0.96)
        })
        .collect();

    let mode_specs = [
        (
            "一阶纵向轰鸣",
            54.0_f32,
            3.8_f32,
            -0.24_f32,
            -112.0_f32,
            false,
        ),
        ("一阶纵向嗡鸣", 182.0_f32, 6.4_f32, 0.62_f32, 38.0_f32, true),
        ("一阶周向旋转", 246.0_f32, 8.9_f32, 0.78_f32, 24.0_f32, true),
        (
            "二阶周向驻波",
            412.0_f32,
            4.1_f32,
            0.18_f32,
            74.0_f32,
            false,
        ),
        (
            "二阶纵向嗡鸣",
            528.0_f32,
            2.9_f32,
            -0.45_f32,
            128.0_f32,
            false,
        ),
        (
            "三阶纵向尖啸",
            740.0_f32,
            5.2_f32,
            0.41_f32,
            -52.0_f32,
            true,
        ),
        (
            "一阶径向模态",
            1180.0_f32,
            1.9_f32,
            -0.63_f32,
            -142.0_f32,
            false,
        ),
        (
            "二阶径向尖啸",
            2140.0_f32,
            2.4_f32,
            0.09_f32,
            82.0_f32,
            false,
        ),
    ];

    let tracked_modes = mode_specs
        .iter()
        .enumerate()
        .map(
            |(idx, (label, freq, press, rayleigh, lag, over_warn))| CombustorModeBarVm {
                mode_id: (idx + 1) as u16,
                label_zh: String::from(*label),
                eigenfrequency_hz: *freq,
                pressure_kpa_rms: *press,
                rayleigh_index: *rayleigh,
                phase_lag_deg: *lag,
                over_warn_limit: *over_warn,
            },
        )
        .collect();

    CombustorModalLcoViewState {
        unit_name_zh: String::from("一号联合循环重型燃机燃烧室"),
        active_tab: CombustorModalTab::ModalSpectrum,
        broadband_pressure_kpa_rms: 4.82,
        global_rayleigh_index: 0.62,
        dominant_phase_lag_deg: 38.4,
        lco_growth_rate_per_s: 0.85,
        precursor_alert_active: true,
        trip_alert_active: false,
        spectrum_bins_norm,
        tracked_modes,
    }
}

#[test]
fn four_themes_render_parity() {
    let state = build_full_load_state();
    let viewport = CombustorModalViewport::default_desktop();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut baseline_count: Option<usize> = None;
    for theme in themes {
        let (commands, stats) = render_combustor_modal_lco_view(&state, viewport, theme);
        assert!(!commands.is_empty());
        assert_eq!(commands.len(), stats.total_commands);
        assert!(stats.within_budget);
        match baseline_count {
            Some(expected) => assert_eq!(commands.len(), expected),
            None => baseline_count = Some(commands.len()),
        }
    }
}

#[test]
fn max_modal_and_polar_budget_cap() {
    let state = build_full_load_state();
    let viewport = CombustorModalViewport::default_desktop();
    let (commands, stats) = render_combustor_modal_lco_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.spectrum_bars_rendered, 32);
    assert_eq!(stats.modes_rendered, 8);
    assert!(stats.within_budget);
    assert!(commands.len() <= COMBUSTOR_MODAL_MAX_DRAW_COMMANDS);
}

#[test]
fn empty_telemetry_zh_copy() {
    let state = CombustorModalLcoViewState::empty();
    let viewport = CombustorModalViewport::default_desktop();
    let (commands, stats) = render_combustor_modal_lco_view(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats.spectrum_bars_rendered, 0);
    assert_eq!(stats.modes_rendered, 0);
    assert!(stats.within_budget);
    let has_empty_notice = commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains("当前暂无燃烧室压力与释热同步采集数据"),
        _ => false,
    });
    assert!(has_empty_notice);
}

#[test]
fn no_rgba_token_only() {
    let dir = Path::new(file!()).parent();
    assert!(dir.is_some());
    let Some(dir_path) = dir else {
        return;
    };
    let ctor = ["Draw2dColor::", "Rgba"].concat();
    for file_name in ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"] {
        let content_res = fs::read_to_string(dir_path.join(file_name));
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            return;
        };
        assert!(!content.contains(&ctor));
    }

    let state = build_full_load_state();
    let viewport = CombustorModalViewport::default_desktop();
    let (commands, _) = render_combustor_modal_lco_view(&state, viewport, DawThemeId::Dark);
    let mut found_none = false;
    for cmd in &commands {
        if let Draw2dCommand::Rect { stroke, .. } = cmd
            && *stroke == Draw2dColor::Token(Token::NONE)
        {
            found_none = true;
        }
    }
    assert!(found_none);

    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.trim().is_empty());
        assert!(value.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(file!()).parent();
    assert!(dir.is_some());
    let Some(dir_path) = dir else {
        return;
    };
    let entries_res = fs::read_dir(dir_path);
    assert!(entries_res.is_ok());
    let Ok(entries) = entries_res else {
        return;
    };
    let forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pa", "nic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    for entry_res in entries {
        assert!(entry_res.is_ok());
        let Ok(entry) = entry_res else {
            return;
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            return;
        };
        for needle in forbidden {
            assert!(!content.contains(needle));
        }
        for line in content.lines() {
            let trimmed = line.trim();
            assert!(!trimmed.starts_with(concat!("let ", "ge", "n")));
            assert!(!trimmed.starts_with(concat!("fn ", "ge", "n")));
        }
    }
}
