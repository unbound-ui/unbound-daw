use std::collections::BTreeMap;

use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vinyl_groove_spiral_ui::copy::{GrooveSpiralCopyKey, UI_COPY_CATALOG, copy_for};
use crate::views::vinyl_groove_spiral_ui::render::{
    GROOVE_SPIRAL_MAX_PRIMITIVES, build_groove_spiral_draw_commands,
};
use crate::views::vinyl_groove_spiral_ui::state::{
    SpiralBandViewItem, SpiralViewError, VinylGrooveSpiralState,
};

fn primitive_cost(commands: &[Draw2dCommand]) -> usize {
    commands
        .iter()
        .map(|cmd| match cmd {
            Draw2dCommand::Polyline { points, closed, .. } => {
                if points.len() < 2 {
                    0
                } else {
                    points.len() - 1 + usize::from(*closed && points.len() >= 3)
                }
            }
            _ => 1,
        })
        .sum()
}

fn sample_state(band_count: usize) -> VinylGrooveSpiralState {
    let mut bands = Vec::with_capacity(band_count);
    for idx in 0..band_count {
        let step = 1.0 / band_count.max(1) as f32;
        let end = (1.0 - idx as f32 * step).clamp(0.0, 1.0);
        let start = (end - step).clamp(0.0, 1.0);
        let risk = (idx as f32 / band_count.max(1) as f32).clamp(0.0, 1.0);
        let pitch = (0.3 + 0.65 * (1.0 - risk)).clamp(0.0, 1.0);
        bands.push(SpiralBandViewItem {
            track_id: format!("t-{idx}"),
            label: format!("曲目 {idx}"),
            start_radius_norm: start,
            end_radius_norm: end,
            pitch_lpi_norm: pitch,
            inner_risk_score: risk,
        });
    }
    let mut bands_by_side = BTreeMap::new();
    bands_by_side.insert(String::from("A"), bands.clone());
    bands_by_side.insert(String::from("B"), bands);
    VinylGrooveSpiralState {
        active_side_key: String::from("A"),
        utilization_ratio: 0.88,
        has_capacity_warning: true,
        bands_by_side,
        selected_track_id: Some(String::from("t-1")),
    }
}

#[test]
fn copy_catalog_contains_all_keys_in_simplified_chinese() {
    let expected = [
        GrooveSpiralCopyKey::PanelTitle,
        GrooveSpiralCopyKey::SideALabel,
        GrooveSpiralCopyKey::SideBLabel,
        GrooveSpiralCopyKey::InnerRiskLegend,
        GrooveSpiralCopyKey::PitchCurveLegend,
        GrooveSpiralCopyKey::CapacityWarningBadge,
    ];
    assert_eq!(UI_COPY_CATALOG.len(), expected.len());
    for key in expected {
        let text = copy_for(key);
        assert!(!text.is_empty());
        assert!(text.chars().any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)));
    }
}

#[test]
fn rejects_empty_or_non_finite_canvas() {
    let state = VinylGrooveSpiralState::default();
    for (w, h) in [
        (0.0, 300.0),
        (400.0, 0.0),
        (-10.0, 300.0),
        (400.0, -5.0),
        (f32::NAN, 300.0),
        (400.0, f32::INFINITY),
    ] {
        assert_eq!(
            build_groove_spiral_draw_commands(&state, DawThemeId::Dark, w, h),
            Err(SpiralViewError::EmptyCanvas)
        );
    }
}

#[test]
fn builds_for_all_four_themes_within_budget_and_uses_token_none() {
    let state = sample_state(6);
    for theme_id in DawThemeId::ALL {
        let res = build_groove_spiral_draw_commands(&state, theme_id, 640.0, 360.0);
        assert!(res.is_ok());
        if let Ok(commands) = res {
            assert!(!commands.is_empty());
            assert!(primitive_cost(&commands) <= GROOVE_SPIRAL_MAX_PRIMITIVES);
            let has_token_none = commands.iter().any(|cmd| match cmd {
                Draw2dCommand::Rect { stroke, .. }
                | Draw2dCommand::RoundedRect { stroke, .. }
                | Draw2dCommand::Circle { stroke, .. } => {
                    *stroke == Draw2dColor::Token(Token::NONE)
                }
                _ => false,
            });
            assert!(has_token_none);
        }
    }
}

#[test]
fn heavy_band_load_respects_primitive_budget() {
    let state = sample_state(64);
    let res = build_groove_spiral_draw_commands(&state, DawThemeId::WarmAnalog, 800.0, 480.0);
    assert!(res.is_ok());
    if let Ok(commands) = res {
        assert!(primitive_cost(&commands) <= GROOVE_SPIRAL_MAX_PRIMITIVES);
    }
}

#[test]
fn empty_side_and_narrow_viewport_render_cleanly() {
    let mut state = sample_state(3);
    state.active_side_key = String::from("C");
    state.has_capacity_warning = false;
    state.selected_track_id = None;
    let res = build_groove_spiral_draw_commands(&state, DawThemeId::Light, 280.0, 380.0);
    assert!(res.is_ok());
    if let Ok(commands) = res {
        assert!(!commands.is_empty());
        assert!(primitive_cost(&commands) <= GROOVE_SPIRAL_MAX_PRIMITIVES);
    }
}
