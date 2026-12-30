use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

use super::*;

#[test]
fn all_four_themes_render_distinctly_within_primitive_budget() {
    let state = ScaleHudState::default();
    let mut first_theme_cmds = None;
    let mut distinct_count = 0usize;

    for theme_id in DawThemeId::ALL {
        let mut cmds = Vec::new();
        let stats = ScaleViewportHudView::render_with_stats(
            &mut cmds,
            Rect::new(0.0, 0.0, 1280.0, 720.0),
            StudioThemeTokens::for_theme(theme_id),
            &state,
        );
        assert!(stats.total_primitives > 128);
        assert!(stats.total_primitives <= SCALE_HUD_MAX_PRIMITIVES);
        assert_eq!(cmds.len(), stats.total_primitives);

        if let Some(prev) = &first_theme_cmds {
            if prev != &cmds {
                distinct_count += 1;
            }
        } else {
            first_theme_cmds = Some(cmds);
        }
    }
    assert_eq!(distinct_count, 3);
}

#[test]
fn responsive_viewports_stay_within_budget() {
    let state = ScaleHudState::default();
    for (w, h) in [(640.0_f32, 480.0_f32), (1280.0, 720.0), (2560.0, 1440.0)] {
        let cmds = build_scale_viewport_hud_commands(&state, Vec2::new(w, h), DawThemeId::Dark);
        assert!(cmds.len() <= SCALE_HUD_MAX_PRIMITIVES);
        assert!(cmds.len() > 140);
    }
}

#[test]
fn actions_update_metrics_pressure_and_lod_selection() {
    let mut state = ScaleHudState::default();
    assert_eq!(state.memory_pressure(), MemoryPressureLevel::Normal);

    apply_scale_hud_action(
        &mut state,
        ScaleHudAction::UpdateMetrics {
            cache_hit_rate: 0.91,
            stream_bandwidth_mb_s: 120.5,
            resident_memory_mib: 210.0,
            active_track_count: 128,
            total_underruns: 2,
        },
    );
    assert_eq!(state.memory_pressure(), MemoryPressureLevel::SoftExceeded);
    assert_eq!(state.active_track_count, 128);
    assert_eq!(state.total_underruns, 2);

    apply_scale_hud_action(&mut state, ScaleHudAction::SelectLodTier(4));
    assert_eq!(state.active_lod_tier, 4);
    assert!(state.lod_tiers[4].active_in_viewport);
    assert!(!state.lod_tiers[2].active_in_viewport);

    apply_scale_hud_action(
        &mut state,
        ScaleHudAction::SetTrackStatus {
            track_index: 0,
            status: TrackStreamStatus::Underrun,
            buffer_fill_ratio: 0.0,
        },
    );
    assert_eq!(state.track_tiles[0].status, TrackStreamStatus::Underrun);
}

#[test]
fn copy_catalog_is_100_percent_simplified_chinese_without_jargon() {
    let forbidden = ["LOD", "Cache", "RingBuffer", "Viewport", "AssetId", "HUD"];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)),
            "copy entry must contain Simplified Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "copy entry must not leak internal jargon '{token}': {entry}"
            );
        }
    }
}
