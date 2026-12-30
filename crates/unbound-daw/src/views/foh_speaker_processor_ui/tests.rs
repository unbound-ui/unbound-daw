use std::fs;
use std::path::PathBuf;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dColor;

use crate::views::foh_speaker_processor_ui::{
    FOH_COMBINED_HARD_CEILING, FOH_MAX_DB, FOH_MAX_DELAY_MS, FOH_MIN_DB, FOH_MIN_DELAY_MS,
    FOH_PRESET_COUNT, FOH_PROCESSOR_MAX_PRIMITIVES, FOH_RESPONSE_POINT_COUNT, FOH_WAY_COUNT,
    FohProcessorAction, FohProcessorColors, FohProcessorLayoutMetrics, FohProcessorViewState,
    LINEARRAY_COMBINED_MAX_PRIMITIVES, LINEARRAY_W4_MAX_PRIMITIVES, UI_COPY_CATALOG,
    apply_foh_processor_action, compute_fnv1a_64, evaluate_way_lr4_magnitude_db,
    hit_test_foh_processor_action, render_foh_processor_ui,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn module_source_files() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("foh_speaker_processor_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read foh_speaker_processor_ui dir");
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.origin.x < b.origin.x + b.size.x
        && a.origin.x + a.size.x > b.origin.x
        && a.origin.y < b.origin.y + b.size.y
        && a.origin.y + a.size.y > b.origin.y
}

fn rect_within(inner: Rect, outer: Rect) -> bool {
    inner.origin.x >= outer.origin.x - 0.5
        && inner.origin.y >= outer.origin.y - 0.5
        && inner.origin.x + inner.size.x <= outer.origin.x + outer.size.x + 0.5
        && inner.origin.y + inner.size.y <= outer.origin.y + outer.size.y + 0.5
}

#[test]
fn source_hygiene_guard() {
    let files = module_source_files();
    assert!(files.len() >= 7);
    let slash_slash = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let draw2d_rgba = ["Draw2dColor", "::Rgba"].concat();
    let hash_map = ["Hash", "Map"].concat();
    let hash_set = ["Hash", "Set"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let unwrap_call = [".un", "wrap("].concat();
    let expect_call = [".ex", "pect("].concat();
    let panic_macro = ["pa", "nic!("].concat();
    let todo_macro = ["to", "do!("].concat();
    let unimpl_macro = ["unimple", "mented!("].concat();

    for path in files {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        let src = fs::read_to_string(&path).expect("read rs file");
        assert!(
            !src.contains(&slash_slash),
            "forbidden line comment in {name}"
        );
        assert!(
            !src.contains(&block_open) && !src.contains(&block_close),
            "forbidden block comment in {name}"
        );
        assert!(
            !src.contains(&draw2d_rgba),
            "forbidden color literal in {name}"
        );
        assert!(!src.contains(&hash_map), "forbidden hash map in {name}");
        assert!(!src.contains(&hash_set), "forbidden hash set in {name}");
        assert!(!src.contains(&kw_u), "forbidden keyword u in {name}");
        assert!(!src.contains(&kw_e), "forbidden keyword e in {name}");

        if name != "tests.rs" {
            assert!(
                !src.contains(&unwrap_call),
                "forbidden unwrap() in production file {name}"
            );
            assert!(
                !src.contains(&expect_call),
                "forbidden expect() in production file {name}"
            );
            assert!(
                !src.contains(&panic_macro),
                "forbidden panic!() in production file {name}"
            );
            assert!(
                !src.contains(&todo_macro),
                "forbidden todo!() in production file {name}"
            );
            assert!(
                !src.contains(&unimpl_macro),
                "forbidden unimplemented!() in production file {name}"
            );
        }
    }
}

#[test]
fn foh_processor_ui_budget_combined_and_copy_guard() {
    assert_eq!(FOH_PROCESSOR_MAX_PRIMITIVES, 950);
    assert_eq!(LINEARRAY_W4_MAX_PRIMITIVES, 1150);
    assert_eq!(LINEARRAY_COMBINED_MAX_PRIMITIVES, 2100);
    assert!(LINEARRAY_COMBINED_MAX_PRIMITIVES <= FOH_COMBINED_HARD_CEILING);
    assert!(
        LINEARRAY_W4_MAX_PRIMITIVES + FOH_PROCESSOR_MAX_PRIMITIVES
            <= LINEARRAY_COMBINED_MAX_PRIMITIVES
    );

    let forbidden_terms = [
        "LINEARRAY",
        "RFC",
        "M16",
        "LR4",
        "CSA",
        "FBR",
        "DSP",
        "Draw2d",
        "Rgba",
        "NaN",
    ];
    assert_eq!(UI_COPY_CATALOG.len(), 20);
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry.chars().all(|c| !c.is_ascii_alphabetic()),
            "non-Chinese ASCII letter found in UI_COPY_CATALOG entry: {entry}"
        );
        for term in forbidden_terms {
            assert!(
                !entry.contains(term),
                "forbidden jargon {term} found in UI_COPY_CATALOG entry: {entry}"
            );
        }
    }

    let state = FohProcessorViewState::default();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let resolutions = [
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        Rect::new(0.0, 0.0, 1920.0, 1080.0),
    ];
    for theme in themes {
        for bounds in resolutions {
            let (cmds, report) = render_foh_processor_ui(&state, bounds, theme);
            assert_eq!(cmds.len(), report.primitive_count);
            assert!(report.within_budget);
            assert!(report.primitive_count <= FOH_PROCESSOR_MAX_PRIMITIVES);
            assert!(report.primitive_count + LINEARRAY_W4_MAX_PRIMITIVES <= 2100);
            assert!(report.primitive_count + LINEARRAY_W4_MAX_PRIMITIVES <= 2400);
        }
    }
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    let themes = [
        (DawThemeId::Dark, 4.5),
        (DawThemeId::Light, 4.5),
        (DawThemeId::WarmAnalog, 4.5),
        (DawThemeId::HighContrast, 7.0),
    ];
    for (theme, min_ratio) in themes {
        let colors = FohProcessorColors::for_theme(theme);
        let panel_ratio = contrast_ratio(colors.text_primary, colors.panel_bg);
        let card_ratio = contrast_ratio(colors.text_primary, colors.card_bg);
        let lcd_ratio = contrast_ratio(colors.lcd_digits, colors.lcd_bg);
        assert!(
            panel_ratio >= min_ratio,
            "panel text contrast {panel_ratio:.2} < {min_ratio:.1} for {theme:?}"
        );
        assert!(
            card_ratio >= min_ratio,
            "card text contrast {card_ratio:.2} < {min_ratio:.1} for {theme:?}"
        );
        assert!(
            lcd_ratio >= min_ratio,
            "lcd text contrast {lcd_ratio:.2} < {min_ratio:.1} for {theme:?}"
        );
    }
}

#[test]
fn transparent_color_uses_token_none() {
    assert_eq!(
        FohProcessorColors::transparent(),
        Draw2dColor::Token(Token::NONE)
    );
}

#[test]
fn layout_non_overlapping_and_contained() {
    for bounds in [
        Rect::new(0.0, 0.0, 960.0, 600.0),
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        Rect::new(0.0, 0.0, 1920.0, 1080.0),
    ] {
        let layout = FohProcessorLayoutMetrics::compute(bounds);
        assert!(rect_within(layout.header_rect, layout.root_rect));
        assert!(rect_within(layout.master_mute_rect, layout.header_rect));
        assert!(rect_within(layout.preset_bar_rect, layout.root_rect));
        assert!(rect_within(layout.plot_panel_rect, layout.root_rect));
        assert!(rect_within(layout.plot_area_rect, layout.plot_panel_rect));
        assert!(rect_within(layout.strips_rect, layout.root_rect));
        assert!(rect_within(layout.footer_rect, layout.root_rect));
        assert!(!rects_overlap(layout.header_rect, layout.preset_bar_rect));
        assert!(!rects_overlap(
            layout.preset_bar_rect,
            layout.plot_panel_rect
        ));
        assert!(!rects_overlap(layout.plot_panel_rect, layout.strips_rect));
        assert!(!rects_overlap(layout.strips_rect, layout.footer_rect));
        for i in 0..FOH_WAY_COUNT {
            assert!(rect_within(layout.strip_rects[i], layout.strips_rect));
            for j in (i + 1)..FOH_WAY_COUNT {
                assert!(!rects_overlap(layout.strip_rects[i], layout.strip_rects[j]));
            }
        }
        for i in 0..FOH_PRESET_COUNT {
            assert!(rect_within(layout.preset_rects[i], layout.preset_bar_rect));
            for j in (i + 1)..FOH_PRESET_COUNT {
                assert!(!rects_overlap(
                    layout.preset_rects[i],
                    layout.preset_rects[j]
                ));
            }
        }
    }
}

#[test]
fn interactive_actions_and_sanitization() {
    let mut state = FohProcessorViewState::default();
    assert_eq!(state.selected_way, 0);

    assert!(apply_foh_processor_action(
        &mut state,
        FohProcessorAction::SelectWay { way_index: 2 }
    ));
    assert_eq!(state.selected_way, 2);
    assert!(!apply_foh_processor_action(
        &mut state,
        FohProcessorAction::SelectWay { way_index: 2 }
    ));

    assert!(apply_foh_processor_action(
        &mut state,
        FohProcessorAction::ToggleWayMute { way_index: 1 }
    ));
    assert!(state.ways[1].muted);

    assert!(apply_foh_processor_action(
        &mut state,
        FohProcessorAction::ToggleWayPolarity { way_index: 3 }
    ));
    assert!(state.ways[3].polarity_inverted);

    assert!(apply_foh_processor_action(
        &mut state,
        FohProcessorAction::AdjustWayDelayMs {
            way_index: 0,
            delay_ms: 999.0
        }
    ));
    assert!((state.ways[0].delay_ms - FOH_MAX_DELAY_MS).abs() < 1e-4);
    assert!(!apply_foh_processor_action(
        &mut state,
        FohProcessorAction::AdjustWayDelayMs {
            way_index: 0,
            delay_ms: f32::NAN
        }
    ));
    assert!(apply_foh_processor_action(
        &mut state,
        FohProcessorAction::AdjustWayDelayMs {
            way_index: 0,
            delay_ms: -20.0
        }
    ));
    assert!((state.ways[0].delay_ms - FOH_MIN_DELAY_MS).abs() < 1e-4);

    assert!(apply_foh_processor_action(
        &mut state,
        FohProcessorAction::AdjustWayGainDb {
            way_index: 0,
            gain_db: 50.0
        }
    ));
    assert!((state.ways[0].gain_db - FOH_MAX_DB).abs() < 1e-4);
    assert!(apply_foh_processor_action(
        &mut state,
        FohProcessorAction::AdjustWayGainDb {
            way_index: 0,
            gain_db: -50.0
        }
    ));
    assert!((state.ways[0].gain_db - FOH_MIN_DB).abs() < 1e-4);
    assert!(!apply_foh_processor_action(
        &mut state,
        FohProcessorAction::AdjustWayGainDb {
            way_index: 0,
            gain_db: f32::INFINITY
        }
    ));

    assert!(apply_foh_processor_action(
        &mut state,
        FohProcessorAction::ToggleMasterMute
    ));
    assert!(state.master_mute);
    assert!(
        state
            .response_curve_db
            .iter()
            .all(|&v| (v - FOH_MIN_DB).abs() < 1e-4)
    );

    assert!(apply_foh_processor_action(
        &mut state,
        FohProcessorAction::ApplyCalibrationPreset { preset_index: 2 }
    ));
    assert!(!state.master_mute);
    assert_eq!(state.active_preset_index, 2);
}

#[test]
fn response_curve_and_hit_test_roundtrip() {
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let layout = FohProcessorLayoutMetrics::compute(bounds);
    let state = FohProcessorViewState::with_preset(1);
    assert_eq!(state.response_curve_db.len(), FOH_RESPONSE_POINT_COUNT);
    assert!(state.response_curve_db.iter().all(|v| v.is_finite()));
    let muted_sub = {
        let mut w = state.ways[0];
        w.muted = true;
        w
    };
    assert!(evaluate_way_lr4_magnitude_db(&muted_sub, 60.0) <= FOH_MIN_DB + 0.01);

    let center = |r: Rect| Vec2::new(r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5);
    assert_eq!(
        hit_test_foh_processor_action(&state, bounds, center(layout.master_mute_rect)),
        Some(FohProcessorAction::ToggleMasterMute)
    );
    assert_eq!(
        hit_test_foh_processor_action(&state, bounds, center(layout.preset_rects[3])),
        Some(FohProcessorAction::ApplyCalibrationPreset { preset_index: 3 })
    );
    assert_eq!(
        hit_test_foh_processor_action(
            &state,
            bounds,
            Vec2::new(
                layout.strip_rects[2].origin.x + 14.0,
                layout.strip_rects[2].origin.y + 14.0
            )
        ),
        Some(FohProcessorAction::SelectWay { way_index: 2 })
    );
    assert_ne!(compute_fnv1a_64(b"foh_a"), compute_fnv1a_64(b"foh_b"));
}
