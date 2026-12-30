use std::collections::BTreeMap;

use super::UI_COPY_CATALOG;
use super::allocator::{CanvasBudgetAllocator, CanvasDemand, CanvasRole, ProtectedQuota};
use super::config::{
    DEFAULT_DEGRADE_TRIGGER_FRAMES, DEFAULT_HARD_PRIMITIVE_LIMIT, DEFAULT_RECOVERY_BUDGET_RATIO,
    DEFAULT_RECOVERY_HYSTERESIS_FRAMES, DEFAULT_SOFT_PRIMITIVE_LIMIT, FRAME_BUDGET_60FPS_MS,
    FRAME_BUDGET_120FPS_MS, FrameBudgetConfig, FrameBudgetConfigError, TargetFrameRate,
};
use super::guard::{DegradationReason, DegradationTier, FrameBudgetGuard, FrameGuardDecision};
use super::timing_ring::{FRAME_TIMING_RING_CAPACITY, FrameTimingRing};

fn assert_copy_type<T: Copy>() {}

#[test]
fn config_defaults_and_validation_enforce_bounds() {
    let cfg60 = FrameBudgetConfig::for_60fps();
    assert_eq!(cfg60.target_frame_rate, TargetFrameRate::Fps60);
    assert!((cfg60.frame_budget_ms() - FRAME_BUDGET_60FPS_MS).abs() < 1e-4);
    assert_eq!(cfg60.soft_primitive_limit, DEFAULT_SOFT_PRIMITIVE_LIMIT);
    assert_eq!(cfg60.hard_primitive_limit, DEFAULT_HARD_PRIMITIVE_LIMIT);
    assert_eq!(cfg60.degrade_trigger_frames, DEFAULT_DEGRADE_TRIGGER_FRAMES);
    assert_eq!(
        cfg60.recovery_hysteresis_frames,
        DEFAULT_RECOVERY_HYSTERESIS_FRAMES
    );
    assert!((cfg60.recovery_budget_ratio - DEFAULT_RECOVERY_BUDGET_RATIO).abs() < 1e-6);

    let cfg120 = FrameBudgetConfig::for_120fps();
    assert_eq!(cfg120.target_frame_rate, TargetFrameRate::Fps120);
    assert!((cfg120.frame_budget_ms() - FRAME_BUDGET_120FPS_MS).abs() < 1e-4);

    assert_eq!(
        FrameBudgetConfig::new(TargetFrameRate::Fps60, 0, 3200, 3, 30, 0.70),
        Err(FrameBudgetConfigError::ZeroSoftPrimitiveLimit)
    );
    assert_eq!(
        FrameBudgetConfig::new(TargetFrameRate::Fps60, 2400, 2000, 3, 30, 0.70),
        Err(FrameBudgetConfigError::HardLimitBelowSoftLimit)
    );
    assert_eq!(
        FrameBudgetConfig::new(TargetFrameRate::Fps60, 2400, 3200, 0, 30, 0.70),
        Err(FrameBudgetConfigError::ZeroDegradeTriggerFrames)
    );
    assert_eq!(
        FrameBudgetConfig::new(TargetFrameRate::Fps60, 2400, 3200, 3, 0, 0.70),
        Err(FrameBudgetConfigError::ZeroRecoveryHysteresisFrames)
    );
    assert_eq!(
        FrameBudgetConfig::new(TargetFrameRate::Fps60, 2400, 3200, 3, 30, 1.0),
        Err(FrameBudgetConfigError::InvalidRecoveryBudgetRatio)
    );
}

#[test]
fn timing_ring_computes_deterministic_p50_p95_p99_and_fps() {
    let mut ring = FrameTimingRing::new();
    assert!(ring.is_empty());
    assert_eq!(ring.capacity(), FRAME_TIMING_RING_CAPACITY);

    for i in 1..=120_u32 {
        ring.record_frame(i as f32 * 0.1, 1000 + i);
    }
    assert_eq!(ring.len(), 120);
    assert_eq!(ring.total_recorded(), 120);

    let stats = ring.stats();
    assert_eq!(stats.sample_count, 120);
    assert!((stats.p50_ms - 6.0).abs() < 1e-3);
    assert!((stats.p95_ms - 11.4).abs() < 1e-3);
    assert!((stats.p99_ms - 11.9).abs() < 1e-3);
    assert!((stats.avg_ms - 6.05).abs() < 1e-2);
    assert!((stats.measured_fps - (1000.0 / 6.05)).abs() < 0.2);
    assert_eq!(stats.max_primitives, 1120);

    for _ in 0..120 {
        ring.record_frame(10.0, 800);
    }
    assert_eq!(ring.len(), 120);
    assert_eq!(ring.total_recorded(), 240);
    let steady = ring.stats();
    assert!((steady.p50_ms - 10.0).abs() < 1e-4);
    assert!((steady.p95_ms - 10.0).abs() < 1e-4);
    assert!((steady.p99_ms - 10.0).abs() < 1e-4);
    assert!((steady.measured_fps - 100.0).abs() < 1e-2);
}

#[test]
fn single_frame_primitive_overflow_degrades_within_one_frame_and_clamps_budget() {
    let mut guard = FrameBudgetGuard::for_60fps();
    assert_eq!(guard.tier(), DegradationTier::Full);

    let decision = guard.record_frame(10.0, 2401);
    assert!(decision.tier_changed);
    assert_eq!(decision.previous_tier, DegradationTier::Full);
    assert_eq!(decision.current_tier, DegradationTier::TrimDecor);
    assert_eq!(decision.reason, DegradationReason::PrimitiveOverflow);
    assert!(decision.effective_primitive_budget <= DEFAULT_SOFT_PRIMITIVE_LIMIT);

    let demands = sample_heavy_multi_canvas_demands();
    let plan = guard.allocate_canvases(&demands);
    assert!(plan.total_allocated <= DEFAULT_SOFT_PRIMITIVE_LIMIT);
    assert!(plan.total_allocated <= decision.effective_primitive_budget);
}

#[test]
fn sustained_three_frame_overrun_degrades_for_both_60fps_and_120fps() {
    let mut guard60 = FrameBudgetGuard::for_60fps();
    let d1 = guard60.record_frame(18.0, 1500);
    let d2 = guard60.record_frame(18.5, 1500);
    assert!(!d1.tier_changed);
    assert!(!d2.tier_changed);
    assert_eq!(guard60.tier(), DegradationTier::Full);

    let d3 = guard60.record_frame(17.2, 1500);
    assert!(d3.tier_changed);
    assert_eq!(d3.current_tier, DegradationTier::TrimDecor);
    assert_eq!(d3.reason, DegradationReason::SustainedFrameOverrun);
    assert!(d3.effective_primitive_budget <= DEFAULT_SOFT_PRIMITIVE_LIMIT);

    let mut guard120 = FrameBudgetGuard::for_120fps();
    assert!(!guard120.record_frame(9.0, 1200).tier_changed);
    assert!(!guard120.record_frame(8.8, 1200).tier_changed);
    let d3_120 = guard120.record_frame(8.5, 1200);
    assert!(d3_120.tier_changed);
    assert_eq!(d3_120.current_tier, DegradationTier::TrimDecor);
    assert_eq!(d3_120.reason, DegradationReason::SustainedFrameOverrun);
    assert!(d3_120.effective_primitive_budget <= DEFAULT_SOFT_PRIMITIVE_LIMIT);
}

#[test]
fn hysteresis_requires_30_consecutive_frames_below_70_percent_and_blocks_oscillation() {
    let mut guard = FrameBudgetGuard::for_60fps();
    let _ = guard.record_frame(10.0, 2800);
    assert_eq!(guard.tier(), DegradationTier::TrimDecor);

    for _ in 0..29 {
        let d = guard.record_frame(10.0, 1200);
        assert!(!d.tier_changed);
        assert_eq!(d.current_tier, DegradationTier::TrimDecor);
    }

    let spike = guard.record_frame(13.0, 1200);
    assert!(!spike.tier_changed);
    assert_eq!(spike.consecutive_recovery_frames, 0);

    for step in 1..=29 {
        let d = guard.record_frame(11.0, 1500);
        assert!(!d.tier_changed);
        assert_eq!(d.consecutive_recovery_frames, step);
    }

    let recovered = guard.record_frame(11.0, 1500);
    assert!(recovered.tier_changed);
    assert_eq!(recovered.previous_tier, DegradationTier::TrimDecor);
    assert_eq!(recovered.current_tier, DegradationTier::Full);
    assert_eq!(recovered.reason, DegradationReason::Recovered);
}

#[test]
fn multi_canvas_allocator_respects_focus_weights_and_global_budget_cap() {
    let allocator = CanvasBudgetAllocator::new();
    let mut weights = BTreeMap::new();
    weights.insert(CanvasRole::Timeline, 30);
    weights.insert(CanvasRole::PianoRoll, 30);
    weights.insert(CanvasRole::Spectrum, 15);
    weights.insert(CanvasRole::Meters, 15);
    weights.insert(CanvasRole::Minimap, 10);
    let custom = CanvasBudgetAllocator::with_weights(weights, 2);

    let demands = [
        CanvasDemand::new(
            CanvasRole::Timeline,
            true,
            false,
            3000,
            ProtectedQuota::standard_interactive(),
        ),
        CanvasDemand::new(
            CanvasRole::PianoRoll,
            true,
            true,
            3000,
            ProtectedQuota::standard_interactive(),
        ),
        CanvasDemand::new(
            CanvasRole::Spectrum,
            true,
            false,
            1800,
            ProtectedQuota::none(),
        ),
        CanvasDemand::new(
            CanvasRole::Meters,
            true,
            false,
            1200,
            ProtectedQuota::none(),
        ),
        CanvasDemand::new(
            CanvasRole::Minimap,
            true,
            false,
            1000,
            ProtectedQuota::none(),
        ),
    ];

    let plan_default = allocator.allocate(
        DEFAULT_SOFT_PRIMITIVE_LIMIT,
        DegradationTier::Full,
        &demands,
    );
    assert!(plan_default.total_allocated <= DEFAULT_SOFT_PRIMITIVE_LIMIT);

    let plan_custom = custom.allocate(
        DEFAULT_SOFT_PRIMITIVE_LIMIT,
        DegradationTier::Full,
        &demands,
    );
    assert!(plan_custom.total_allocated <= DEFAULT_SOFT_PRIMITIVE_LIMIT);

    let timeline_alloc = plan_custom.allocation_for(CanvasRole::Timeline);
    let piano_alloc = plan_custom.allocation_for(CanvasRole::PianoRoll);
    assert!(timeline_alloc.is_some());
    assert!(piano_alloc.is_some());
    if let (Some(tl), Some(pr)) = (timeline_alloc, piano_alloc) {
        assert!(pr.content_quota > tl.content_quota);
    }
}

#[test]
fn interactive_safe_preserves_100_percent_core_interactive_elements() {
    let mut guard = FrameBudgetGuard::for_120fps();
    for _ in 0..4 {
        let _ = guard.record_frame(14.0, 4200);
    }
    assert_eq!(guard.tier(), DegradationTier::InteractiveSafe);
    assert!(guard.effective_primitive_budget() <= DEFAULT_SOFT_PRIMITIVE_LIMIT);

    let demands = sample_heavy_multi_canvas_demands();
    let plan = guard.allocate_canvases(&demands);
    assert!(plan.total_allocated <= guard.effective_primitive_budget());
    assert!(plan.total_allocated <= DEFAULT_SOFT_PRIMITIVE_LIMIT);
    assert!((plan.protected_retention_ratio(&demands) - 1.0).abs() < 1e-6);

    for demand in &demands {
        if !demand.visible {
            continue;
        }
        let alloc = plan.allocation_for(demand.role);
        assert!(alloc.is_some());
        if let Some(a) = alloc {
            assert_eq!(a.protected_quota, demand.protected_elements);
        }
    }
}

#[test]
fn steady_state_record_frame_is_fixed_footprint_zero_heap_allocation() {
    assert_copy_type::<FrameTimingRing>();
    assert_copy_type::<FrameGuardDecision>();

    let mut guard = FrameBudgetGuard::for_60fps();
    let initial_stack_size = std::mem::size_of_val(&guard);

    for frame in 0..10_000_u32 {
        let ms = if frame % 2 == 0 { 8.0 } else { 10.0 };
        let primitives = 1200 + (frame % 200);
        let decision = guard.record_frame(ms, primitives);
        assert!(decision.preserves_playhead);
        assert!(decision.preserves_selection_box);
        assert!(decision.preserves_drag_preview);
        assert!(decision.preserves_ruler_major_ticks);
    }

    assert_eq!(std::mem::size_of_val(&guard), initial_stack_size);
    assert_eq!(guard.timing_ring().len(), FRAME_TIMING_RING_CAPACITY);
    assert_eq!(guard.timing_ring().total_recorded(), 10_000);
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "LOD",
        "DirtyRect",
        "Draw2d",
        "Tier",
        "Hysteresis",
        "Budget",
        "FrameBudget",
        "unbound-ui",
        "Vulkan",
        "FFI",
        "MCP",
        "PPQ",
        "ViewBuilder",
    ];
    for &entry in UI_COPY_CATALOG {
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "UI 文案应包含自然简体中文: {entry}"
        );
        for banned in forbidden {
            assert!(
                !entry.contains(banned),
                "UI 文案不得包含内部工程术语 {banned}: {entry}"
            );
        }
    }
}

fn sample_heavy_multi_canvas_demands() -> [CanvasDemand; 5] {
    [
        CanvasDemand::new(
            CanvasRole::Timeline,
            true,
            true,
            4096,
            ProtectedQuota::standard_interactive(),
        ),
        CanvasDemand::new(
            CanvasRole::PianoRoll,
            true,
            false,
            4096,
            ProtectedQuota::standard_interactive(),
        ),
        CanvasDemand::new(
            CanvasRole::Spectrum,
            true,
            false,
            1200,
            ProtectedQuota::none(),
        ),
        CanvasDemand::new(CanvasRole::Meters, true, false, 800, ProtectedQuota::none()),
        CanvasDemand::new(
            CanvasRole::Minimap,
            true,
            false,
            600,
            ProtectedQuota::none(),
        ),
    ]
}
