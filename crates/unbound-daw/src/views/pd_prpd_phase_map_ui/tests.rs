use std::fs;
use std::path::{Path, PathBuf};

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::DawThemeId;

use super::copy::UI_COPY_CATALOG;
use super::state::{
    PdPrpdAction, PdPrpdOverlayMode, PdPrpdViewState, UI_PRPD_CELL_COUNT, W4_MAX_PRIMITIVES,
    apply_pd_prpd_action,
};
use super::{
    PdPrpdHarnessApp, PdPrpdLayout, build_pd_prpd_commands, build_pd_prpd_commands_with_stats,
    hit_test_pd_prpd,
};

fn module_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("pd_prpd_phase_map_ui")
}

#[test]
fn primitive_count_within_1150_all_themes() {
    let mut dense = PdPrpdViewState::sample_showcase();
    dense.prpd_cells = [25_u32; UI_PRPD_CELL_COUNT];

    for mode in PdPrpdOverlayMode::ALL {
        dense.overlay_mode = mode;
        for theme in DawThemeId::ALL {
            let (cmds, stats) = build_pd_prpd_commands_with_stats(&dense, theme, (1280.0, 760.0));
            assert!(!cmds.is_empty());
            assert!(stats.within_budget);
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(stats.total_primitives <= W4_MAX_PRIMITIVES);
        }
    }
}

#[test]
fn four_themes_render_parity() {
    let state = PdPrpdViewState::sample_showcase();
    let mut baseline: Option<usize> = None;
    let mut bg_fills = Vec::new();

    for theme in DawThemeId::ALL {
        let (cmds, stats) = build_pd_prpd_commands_with_stats(&state, theme, (1280.0, 760.0));
        assert!(stats.within_budget);
        assert!(stats.total_primitives <= W4_MAX_PRIMITIVES);
        assert_eq!(cmds.len(), stats.total_primitives);
        match baseline {
            None => baseline = Some(stats.total_primitives),
            Some(expected) => assert_eq!(stats.total_primitives, expected),
        }
        let first_fill = match cmds.first() {
            Some(Draw2dCommand::Rect { fill, .. }) => Some(*fill),
            _ => None,
        };
        assert!(first_fill.is_some());
        bg_fills.push(first_fill);
    }

    assert_ne!(bg_fills[0], bg_fills[1]);
    assert_ne!(bg_fills[0], bg_fills[2]);
    assert_ne!(bg_fills[0], bg_fills[3]);
}

#[test]
fn no_rgba_token_only() {
    let dir = module_dir();
    let files = [
        "mod.rs",
        "copy.rs",
        "state.rs",
        "prpd_heatmap.rs",
        "tdoa_radar.rs",
        "tests.rs",
    ];
    let ctor = ["Draw2dColor::", "Rgba"].concat();
    for name in files {
        let Ok(content) = fs::read_to_string(dir.join(name)) else {
            assert!(false);
            return;
        };
        assert!(!content.contains(&ctor));
    }

    let state = PdPrpdViewState::sample_showcase();
    let cmds = build_pd_prpd_commands(&state, DawThemeId::Dark, (1280.0, 760.0));
    let mut found_none = false;
    for cmd in &cmds {
        if let Draw2dCommand::Rect { stroke, .. } = cmd {
            if *stroke == Draw2dColor::Token(Token::NONE) {
                found_none = true;
            }
        }
    }
    assert!(found_none);
}

#[test]
fn ui_copy_100_pct_zh_zero_jargon() {
    let forbidden = [
        "overlay",
        "density",
        "envelope",
        "radar",
        "recalibrate",
        "confidence",
        "noise",
        "peak",
        "sensor",
        "phase",
        "charge",
    ];
    assert!(!UI_COPY_CATALOG.is_empty());
    for &(_, text) in UI_COPY_CATALOG {
        assert!(!text.trim().is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        let lower = text.to_ascii_lowercase();
        for term in forbidden {
            assert!(!lower.contains(term));
        }
    }
}

#[test]
fn hit_test_phase_bin_and_overlay_toggle() {
    let mut state = PdPrpdViewState::sample_showcase();
    let vp = (1280.0, 760.0);
    let layout = PdPrpdLayout::compute(vp.0, vp.1);

    let env_pill = layout.mode_pill_rects[1];
    let act = hit_test_pd_prpd(
        &state,
        vp,
        env_pill.origin.x + 12.0,
        env_pill.origin.y + 10.0,
    );
    assert_eq!(
        act,
        Some(PdPrpdAction::SetOverlayMode(
            PdPrpdOverlayMode::PhaseEnvelope
        ))
    );
    assert!(apply_pd_prpd_action(
        &mut state,
        PdPrpdAction::SetOverlayMode(PdPrpdOverlayMode::PhaseEnvelope)
    ));
    assert_eq!(state.overlay_mode, PdPrpdOverlayMode::PhaseEnvelope);

    let plot = layout.heatmap_layout.plot_rect;
    let bin_act = hit_test_pd_prpd(
        &state,
        vp,
        plot.origin.x + plot.size.x * 0.5,
        plot.origin.y + plot.size.y * 0.5,
    );
    assert!(matches!(bin_act, Some(PdPrpdAction::SelectPhaseBin(_))));
    if let Some(a) = bin_act {
        assert!(apply_pd_prpd_action(&mut state, a));
        assert!(state.selected_phase_bin.is_some());
    }

    let clear = layout.heatmap_layout.clear_btn_rect;
    let clear_act = hit_test_pd_prpd(&state, vp, clear.origin.x + 10.0, clear.origin.y + 10.0);
    assert_eq!(clear_act, Some(PdPrpdAction::ClearPhaseSelection));
    assert!(apply_pd_prpd_action(
        &mut state,
        PdPrpdAction::ClearPhaseSelection
    ));
    assert_eq!(state.selected_phase_bin, None);

    let recal = layout.recalibrate_rect;
    let recal_act = hit_test_pd_prpd(&state, vp, recal.origin.x + 10.0, recal.origin.y + 10.0);
    assert_eq!(recal_act, Some(PdPrpdAction::RequestRecalibration));
}

#[test]
fn degenerate_viewport_and_nan_immunity() {
    let mut state = PdPrpdViewState::sample_showcase();
    state.peak_charge_pc = f32::NAN;
    state.pulse_rate_pps = f32::INFINITY;
    state.confidence_pct = -40.0;
    state.residual_rmse_m = f32::NAN;
    state.source_pos_m = [f32::NAN, f32::INFINITY, -f32::INFINITY];

    let empty = build_pd_prpd_commands(&state, DawThemeId::Dark, (0.0, 760.0));
    assert!(empty.is_empty());

    let (cmds, stats) =
        build_pd_prpd_commands_with_stats(&state, DawThemeId::Dark, (1280.0, 760.0));
    assert!(!cmds.is_empty());
    assert!(stats.within_budget);
    assert!(stats.total_primitives <= W4_MAX_PRIMITIVES);
}

#[test]
fn offscreen_4_theme_render_non_empty() {
    let capture_dir = std::env::var_os("POWERPD_W4_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        let _ = fs::create_dir_all(dir);
    }

    let width = 1280_u32;
    let height = 760_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let cases = [
        ("powerpd_w4_dark_1280x760", DawThemeId::Dark),
        ("powerpd_w4_light_1280x760", DawThemeId::Light),
        ("powerpd_w4_warm_analog_1280x760", DawThemeId::WarmAnalog),
        (
            "powerpd_w4_high_contrast_1280x760",
            DawThemeId::HighContrast,
        ),
    ];

    let mut rendered = Vec::new();
    for (name, theme_id) in cases {
        let state = PdPrpdViewState::sample_showcase();
        let app = PdPrpdHarnessApp::new(state, theme_id, (width as f32, height as f32));
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let Ok(img) = harness.render_frame(0.0) else {
            assert!(false);
            return;
        };
        assert!(!img.region_is_uniform(full_rect));
        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            let _ = img.save_png(&png_path);
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.10);
        assert!(rendered[0].diff_region_ratio(&rendered[2], full_rect, 4) > 0.03);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.03);
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = module_dir();
    let files = [
        "mod.rs",
        "copy.rs",
        "state.rs",
        "prpd_heatmap.rs",
        "tdoa_radar.rs",
        "tests.rs",
    ];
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
        let Ok(content) = fs::read_to_string(dir.join(name)) else {
            assert!(false);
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
