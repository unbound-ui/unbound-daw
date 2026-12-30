use crate::workspace_perspective::{ActiveStudioSlotId, CommercialPerspectiveId};

use super::{
    ACTIVE_STUDIO_PRIMITIVE_CEILING, AdaptiveLayoutSolverPort, AdaptiveViewportInput,
    CommercialAdaptiveLayoutSolver, NAV_CHROME_PRIMITIVE_CEILING, OVERLAY_PRIMITIVE_CEILING,
    StudioLayoutMode, ViewportTier, WORKSPACE_TOTAL_PRIMITIVE_CEILING, snap_hidpi_px,
};

#[test]
fn six_standard_resolutions_times_five_perspectives_zero_overlap_and_in_bounds() {
    let solver = CommercialAdaptiveLayoutSolver;
    let viewports = [
        (1024.0_f32, 720.0_f32, 1.0_f32, ViewportTier::CompactNarrow),
        (1280.0_f32, 800.0_f32, 1.5_f32, ViewportTier::CompactNarrow),
        (
            1440.0_f32,
            900.0_f32,
            2.0_f32,
            ViewportTier::StandardDesktop,
        ),
        (
            1920.0_f32,
            1080.0_f32,
            1.25_f32,
            ViewportTier::StandardDesktop,
        ),
        (2560.0_f32, 1440.0_f32, 1.5_f32, ViewportTier::UltrawideOr4k),
        (3840.0_f32, 2160.0_f32, 2.0_f32, ViewportTier::UltrawideOr4k),
    ];

    for (w, h, scale, expected_tier) in viewports {
        assert_eq!(solver.classify_tier(w, scale), expected_tier);
        for perspective in CommercialPerspectiveId::ALL {
            for bottom_expanded in [true, false] {
                let grid = solver.solve_grid(AdaptiveViewportInput {
                    width_px: w,
                    height_px: h,
                    scale_factor: scale,
                    perspective,
                    active_slot: perspective.default_slot(),
                    bottom_drawer_expanded: bottom_expanded,
                    requested_left_open: true,
                    requested_right_open: true,
                });
                assert_eq!(grid.tier, expected_tier);
                assert!(grid.all_finite());
                assert!(grid.all_within_viewport());
                assert!(!grid.has_overlap());
                assert!(grid.main_canvas_rect.width > 0.0);
                assert!(grid.main_canvas_rect.height > 0.0);
                assert_eq!(grid.bottom_drawer_visible, bottom_expanded);
            }
        }
    }
}

#[test]
fn compact_narrow_auto_collapses_sidebars_and_switches_to_single_column() {
    let solver = CommercialAdaptiveLayoutSolver;
    let grid = solver.solve_grid(AdaptiveViewportInput {
        width_px: 1024.0,
        height_px: 720.0,
        scale_factor: 1.0,
        perspective: CommercialPerspectiveId::Arrangement,
        active_slot: ActiveStudioSlotId::PianoRoll,
        bottom_drawer_expanded: true,
        requested_left_open: true,
        requested_right_open: true,
    });
    assert_eq!(grid.tier, ViewportTier::CompactNarrow);
    assert_eq!(grid.studio_mode, StudioLayoutMode::SingleColumnTabbed);
    assert!(!grid.left_sidebar_visible);
    assert!(!grid.right_sidebar_visible);
    assert!(grid.overflow_collapsed);
    assert!((grid.main_canvas_rect.width - 1024.0).abs() <= 1e-3);
}

#[test]
fn ultrawide_4k_enables_three_column_mode_and_expanded_sidebars() {
    let solver = CommercialAdaptiveLayoutSolver;
    let grid = solver.solve_grid(AdaptiveViewportInput {
        width_px: 3840.0,
        height_px: 2160.0,
        scale_factor: 2.0,
        perspective: CommercialPerspectiveId::Arrangement,
        active_slot: ActiveStudioSlotId::PianoRoll,
        bottom_drawer_expanded: true,
        requested_left_open: true,
        requested_right_open: true,
    });
    assert_eq!(grid.tier, ViewportTier::UltrawideOr4k);
    assert_eq!(grid.studio_mode, StudioLayoutMode::ExpandedWideThreeColumn);
    assert!(grid.left_sidebar_visible);
    assert!(grid.right_sidebar_visible);
    assert!(!grid.overflow_collapsed);
    assert!(!grid.has_overlap());
}

#[test]
fn nan_inf_and_negative_inputs_produce_safe_finite_grid() {
    let solver = CommercialAdaptiveLayoutSolver;
    let grid = solver.solve_grid(AdaptiveViewportInput {
        width_px: f32::NAN,
        height_px: f32::INFINITY,
        scale_factor: -2.0,
        perspective: CommercialPerspectiveId::Mixing,
        active_slot: ActiveStudioSlotId::Mixer,
        bottom_drawer_expanded: true,
        requested_left_open: true,
        requested_right_open: true,
    });
    assert!(grid.all_finite());
    assert!(grid.all_within_viewport());
    assert!(!grid.has_overlap());
}

#[test]
fn hidpi_snapping_aligns_coordinates_to_physical_pixels() {
    for scale in [1.0_f32, 1.25, 1.5, 2.0, 3.0] {
        for raw in [12.3_f32, 44.7, 239.1, 1024.4] {
            let snapped = snap_hidpi_px(raw, scale);
            let physical = snapped * scale;
            assert!((physical - physical.round()).abs() <= 1e-4);
        }
    }
}

#[test]
fn budget_allocator_enforces_2400_ceiling_and_zero_for_inactive_slots() {
    let solver = CommercialAdaptiveLayoutSolver;
    for tier in ViewportTier::ALL {
        for active in ActiveStudioSlotId::ALL {
            let budget = solver.allocate_draw2d_budget(tier, active);
            assert!(budget.is_within_hard_ceiling());
            assert!(budget.nav_chrome_budget <= NAV_CHROME_PRIMITIVE_CEILING);
            assert!(budget.overlay_budget <= OVERLAY_PRIMITIVE_CEILING);
            assert!(budget.active_studio_budget <= ACTIVE_STUDIO_PRIMITIVE_CEILING);
            assert!(budget.total_budget <= WORKSPACE_TOTAL_PRIMITIVE_CEILING);
            assert_eq!(budget.slot_budget(active), budget.active_studio_budget);

            for other in ActiveStudioSlotId::ALL {
                if other != active {
                    assert_eq!(budget.slot_budget(other), 0);
                }
            }
        }
    }
}
