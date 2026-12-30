use std::fs;
use std::path::Path;

use unbound_ui::math::{Rect, Vec2};

use crate::views::foh_speaker_processor_ui::{
    FOH_PROCESSOR_MAX_PRIMITIVES, FohProcessorAction, FohProcessorColors,
    FohProcessorLayoutMetrics, FohProcessorViewState, LINEARRAY_COMBINED_MAX_PRIMITIVES,
    UI_COPY_CATALOG, build_foh_speaker_processor_commands, hit_test_foh_speaker_processor,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

const EXPECTED_COPY_COUNT: usize = 20;
const W4_MAX_PRIMITIVES: usize = 1150;
const COMBINED_HARD_LIMIT: usize = 2400;

fn center_of(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn foh_processor_ui_budget_combined_and_copy_guard() {
    assert_eq!(FOH_PROCESSOR_MAX_PRIMITIVES, 950);
    assert_eq!(LINEARRAY_COMBINED_MAX_PRIMITIVES, 2100);
    assert!(FOH_PROCESSOR_MAX_PRIMITIVES + W4_MAX_PRIMITIVES <= LINEARRAY_COMBINED_MAX_PRIMITIVES);
    assert!(LINEARRAY_COMBINED_MAX_PRIMITIVES <= COMBINED_HARD_LIMIT);

    let state = FohProcessorViewState::full_load_fixture();
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);

    for theme_id in DawThemeId::ALL {
        let (cmds, report) = build_foh_speaker_processor_commands(&state, bounds, theme_id);
        assert!(report.within_budget);
        assert_eq!(report.primitive_count, cmds.len());
        assert!(report.primitive_count <= FOH_PROCESSOR_MAX_PRIMITIVES);
        assert!(report.primitive_count + W4_MAX_PRIMITIVES <= LINEARRAY_COMBINED_MAX_PRIMITIVES);
        assert!(report.primitive_count > 120);

        let colors = FohProcessorColors::for_theme(theme_id);
        let min_ratio = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        let ratio = contrast_ratio(colors.text_primary, colors.panel_bg);
        assert!(ratio >= min_ratio);
    }

    assert_eq!(UI_COPY_CATALOG.len(), EXPECTED_COPY_COUNT);
    let banned_terms = [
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
        "FOH",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().all(|ch| !ch.is_ascii_alphabetic()));
        for banned in banned_terms {
            assert!(!entry.contains(banned));
        }
    }
}

#[test]
fn api_contract_and_actions_roundtrip() {
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let layout = FohProcessorLayoutMetrics::from_bounds(bounds);
    let mut state = FohProcessorViewState::default();

    assert_eq!(
        hit_test_foh_speaker_processor(center_of(layout.master_mute_rect), bounds),
        Some(FohProcessorAction::ToggleMasterMute)
    );
    state.apply_action(FohProcessorAction::ToggleMasterMute);
    assert!(state.master_mute);
    state.apply_action(FohProcessorAction::ToggleMasterMute);
    assert!(!state.master_mute);

    assert_eq!(
        hit_test_foh_speaker_processor(center_of(layout.preset_rects[2]), bounds),
        Some(FohProcessorAction::ApplyCalibrationPreset { preset_index: 2 })
    );
    state.apply_action(FohProcessorAction::ApplyCalibrationPreset { preset_index: 2 });
    assert_eq!(state.active_preset_index, 2);

    state.apply_action(FohProcessorAction::SelectWay { way_index: 3 });
    assert_eq!(state.selected_way, 3);
    state.apply_action(FohProcessorAction::SelectWay { way_index: 9 });
    assert_eq!(state.selected_way, 3);

    assert_eq!(
        hit_test_foh_speaker_processor(center_of(layout.way_strips[1].polarity_btn_rect), bounds),
        Some(FohProcessorAction::ToggleWayPolarity { way_index: 1 })
    );
    state.apply_action(FohProcessorAction::ToggleWayPolarity { way_index: 1 });
    assert!(state.ways[1].polarity_inverted);

    assert_eq!(
        hit_test_foh_speaker_processor(center_of(layout.way_strips[0].mute_btn_rect), bounds),
        Some(FohProcessorAction::ToggleWayMute { way_index: 0 })
    );
    state.apply_action(FohProcessorAction::ToggleWayMute { way_index: 0 });
    assert!(state.ways[0].muted);

    state.apply_action(FohProcessorAction::AdjustWayDelayMs {
        way_index: 2,
        delay_ms: 999.0,
    });
    assert_eq!(state.ways[2].delay_ms, 250.0);
    state.apply_action(FohProcessorAction::AdjustWayDelayMs {
        way_index: 2,
        delay_ms: f32::NAN,
    });
    assert_eq!(state.ways[2].delay_ms, 250.0);

    state.apply_action(FohProcessorAction::AdjustWayGainDb {
        way_index: 2,
        gain_db: -80.0,
    });
    assert_eq!(state.ways[2].gain_db, -24.0);
    state.apply_action(FohProcessorAction::AdjustWayGainDb {
        way_index: 2,
        gain_db: f32::INFINITY,
    });
    assert_eq!(state.ways[2].gain_db, -24.0);
}

#[test]
fn lr4_crossover_composite_curve_sanity() {
    let mut state = FohProcessorViewState::default();
    state.apply_action(FohProcessorAction::ApplyCalibrationPreset { preset_index: 1 });
    let sub_before = state.response_curve_db[4];
    state.apply_action(FohProcessorAction::ToggleWayMute { way_index: 0 });
    let sub_after = state.response_curve_db[4];
    assert!(sub_after < sub_before - 10.0);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("foh_speaker_processor_ui");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let mut checked = 0usize;
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let draw2d_rgba = ["Draw2dColor", "::", "Rgba"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let banned_prod = [
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pa", "nic!("].concat(),
        ["to", "do!("].concat(),
        ["unim", "plemented!("].concat(),
    ];

    if let Ok(read_dir) = entries {
        for item in read_dir.flatten() {
            let path = item.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                continue;
            }
            let file_name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            let content = fs::read_to_string(&path).unwrap_or_default();
            assert!(!content.contains(&slash_slash));
            assert!(!content.contains(&slash_star));
            assert!(!content.contains(&kw_u));
            assert!(!content.contains(&kw_e));
            assert!(!content.contains(&kw_hm));
            assert!(!content.contains(&kw_hs));
            assert!(!content.contains(&draw2d_rgba));
            if file_name != "tests.rs" {
                for pat in &banned_prod {
                    assert!(!content.contains(pat));
                }
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 7);
}
