use super::{
    AdaptiveGridError, AdaptiveGridResolver, DensityThresholdConfig, GridDivision,
    GridDivisionFamily, GridLineKind, GridSubdivisionMode, TimeSignature, TripletSwitchRule,
    ZoomViewportState,
};

fn fmt_err(err: AdaptiveGridError) -> String {
    err.to_string()
}

#[test]
fn straight_and_triplet_tick_calculations_match_ppq() -> Result<(), String> {
    let ts = TimeSignature::default();
    let ppq = 960;
    assert_eq!(GridDivision::Bar1.ticks(ppq, ts).map_err(fmt_err)?, 3840);
    assert_eq!(GridDivision::Quarter.ticks(ppq, ts).map_err(fmt_err)?, 960);
    assert_eq!(GridDivision::Eighth.ticks(ppq, ts).map_err(fmt_err)?, 480);
    assert_eq!(
        GridDivision::Sixteenth.ticks(ppq, ts).map_err(fmt_err)?,
        240
    );
    assert_eq!(
        GridDivision::QuarterTriplet
            .ticks(ppq, ts)
            .map_err(fmt_err)?,
        640
    );
    assert_eq!(
        GridDivision::EighthTriplet
            .ticks(ppq, ts)
            .map_err(fmt_err)?,
        320
    );
    assert_eq!(
        GridDivision::SixteenthTriplet
            .ticks(ppq, ts)
            .map_err(fmt_err)?,
        160
    );
    assert_eq!(
        GridDivision::QuarterDotted
            .ticks(ppq, ts)
            .map_err(fmt_err)?,
        1440
    );
    Ok(())
}

#[test]
fn compound_meter_auto_switches_to_triplet_when_dense_enough() -> Result<(), String> {
    let mut resolver = AdaptiveGridResolver::default();
    let vp = ZoomViewportState {
        ppq: 960,
        pixels_per_tick: 0.08,
        viewport_start_tick: 0,
        viewport_width_px: 1200.0,
        time_signature: TimeSignature {
            numerator: 6,
            denominator: 8,
        },
    };
    assert!(vp.time_signature.is_compound());
    let resolved = resolver.resolve(&vp).map_err(fmt_err)?;
    assert_eq!(resolved.family, GridDivisionFamily::Triplet);
    assert!(resolved.triplet_switched);
    assert!(resolved.active_division.is_triplet());
    Ok(())
}

#[test]
fn triplet_falls_back_to_straight_when_zoomed_far_out() -> Result<(), String> {
    let mut resolver = AdaptiveGridResolver::default();
    resolver.triplet_rule.prefer_triplet_hint = true;
    let vp = ZoomViewportState {
        ppq: 960,
        pixels_per_tick: 0.004,
        viewport_start_tick: 0,
        viewport_width_px: 1200.0,
        time_signature: TimeSignature::default(),
    };
    let resolved = resolver.resolve(&vp).map_err(fmt_err)?;
    assert_eq!(resolved.family, GridDivisionFamily::Straight);
    assert!(!resolved.triplet_switched);
    assert_eq!(resolved.active_division, GridDivision::Bar1);
    Ok(())
}

#[test]
fn hysteresis_holds_previous_division_near_threshold() -> Result<(), String> {
    let config = DensityThresholdConfig {
        min_major_line_px: 28.0,
        min_minor_line_px: 14.0,
        min_label_px: 56.0,
        hysteresis_ratio: 0.2,
        fade_band_px: 12.0,
        max_visible_lines: 512,
    };
    let mut resolver =
        AdaptiveGridResolver::new(config, TripletSwitchRule::default()).map_err(fmt_err)?;
    let vp_initial = ZoomViewportState {
        ppq: 960,
        pixels_per_tick: 15.0 / 240.0,
        viewport_start_tick: 0,
        viewport_width_px: 1000.0,
        time_signature: TimeSignature::default(),
    };
    let first = resolver.resolve(&vp_initial).map_err(fmt_err)?;
    assert_eq!(first.active_division, GridDivision::Sixteenth);

    let vp_jitter_down = ZoomViewportState {
        pixels_per_tick: 13.0 / 240.0,
        ..vp_initial
    };
    let held = resolver.resolve(&vp_jitter_down).map_err(fmt_err)?;
    assert_eq!(held.active_division, GridDivision::Sixteenth);
    assert!(held.hysteresis_held);

    let vp_far_down = ZoomViewportState {
        pixels_per_tick: 10.0 / 240.0,
        ..vp_initial
    };
    let dropped = resolver.resolve(&vp_far_down).map_err(fmt_err)?;
    assert_eq!(dropped.active_division, GridDivision::Eighth);
    assert!(!dropped.hysteresis_held);
    Ok(())
}

#[test]
fn fixed_mode_overrides_adaptive_density() -> Result<(), String> {
    let mut resolver = AdaptiveGridResolver::default();
    resolver.mode = GridSubdivisionMode::Fixed(GridDivision::EighthTriplet);
    let vp = ZoomViewportState {
        ppq: 960,
        pixels_per_tick: 0.01,
        viewport_start_tick: 0,
        viewport_width_px: 800.0,
        time_signature: TimeSignature::default(),
    };
    let resolved = resolver.resolve(&vp).map_err(fmt_err)?;
    assert_eq!(resolved.active_division, GridDivision::EighthTriplet);
    assert_eq!(resolved.family, GridDivisionFamily::Triplet);
    assert!(resolved.triplet_switched);
    Ok(())
}

#[test]
fn visible_lines_respect_budget_and_ordering() -> Result<(), String> {
    let config = DensityThresholdConfig {
        max_visible_lines: 12,
        ..DensityThresholdConfig::default()
    };
    let mut resolver =
        AdaptiveGridResolver::new(config, TripletSwitchRule::default()).map_err(fmt_err)?;
    let vp = ZoomViewportState {
        ppq: 960,
        pixels_per_tick: 0.1,
        viewport_start_tick: 0,
        viewport_width_px: 2000.0,
        time_signature: TimeSignature::default(),
    };
    let (resolved, lines) = resolver.build_visible_lines(&vp).map_err(fmt_err)?;
    assert!(resolved.truncated_by_budget);
    assert_eq!(lines.len(), 12);
    assert_eq!(lines[0].tick, 0);
    assert_eq!(lines[0].kind, GridLineKind::Bar);
    for pair in lines.windows(2) {
        assert!(pair[0].tick < pair[1].tick);
        assert!(pair[0].x_px < pair[1].x_px);
    }
    Ok(())
}

#[test]
fn snap_tick_rounds_to_nearest_straight_and_triplet_grid() -> Result<(), String> {
    let resolver = AdaptiveGridResolver::default();
    let vp = ZoomViewportState::default();
    let snapped_down = resolver
        .snap_tick(400, &vp, GridDivision::Quarter)
        .map_err(fmt_err)?;
    let snapped_up = resolver
        .snap_tick(520, &vp, GridDivision::Quarter)
        .map_err(fmt_err)?;
    assert_eq!(snapped_down, 0);
    assert_eq!(snapped_up, 960);

    let triplet_snap = resolver
        .snap_tick(300, &vp, GridDivision::EighthTriplet)
        .map_err(fmt_err)?;
    assert_eq!(triplet_snap, 320);
    Ok(())
}

#[test]
fn manual_family_switch_guard_rejects_insufficient_triplet_density() -> Result<(), String> {
    let mut resolver = AdaptiveGridResolver::default();
    let vp_tiny = ZoomViewportState {
        ppq: 960,
        pixels_per_tick: 0.002,
        viewport_start_tick: 0,
        viewport_width_px: 1200.0,
        time_signature: TimeSignature::default(),
    };
    let err = match resolver.switch_family_with_guard(GridDivisionFamily::Triplet, &vp_tiny) {
        Ok(_) => return Err("预期因密度不足而拒绝切换至三连音".to_string()),
        Err(e) => e,
    };
    let msg = err.to_string();
    assert!(msg.contains("三连音"));
    Ok(())
}

#[test]
fn validation_errors_use_simplified_chinese_messages() {
    let bad_ts = TimeSignature {
        numerator: 4,
        denominator: 3,
    };
    assert!(
        bad_ts
            .validate()
            .err()
            .is_some_and(|e| e.to_string().contains("拍号无效"))
    );

    let bad_cfg = DensityThresholdConfig {
        hysteresis_ratio: 0.6,
        ..DensityThresholdConfig::default()
    };
    assert!(
        bad_cfg
            .validate()
            .err()
            .is_some_and(|e| e.to_string().contains("迟滞系数"))
    );

    let bad_vp = ZoomViewportState {
        ppq: 16,
        ..ZoomViewportState::default()
    };
    assert!(
        bad_vp
            .validate()
            .err()
            .is_some_and(|e| e.to_string().contains("PPQ"))
    );
}

#[test]
fn density_curve_audit_refines_monotonically_with_zoom() -> Result<(), String> {
    let resolver = AdaptiveGridResolver::default();
    let base = ZoomViewportState {
        ppq: 960,
        pixels_per_tick: 0.005,
        viewport_start_tick: 0,
        viewport_width_px: 1280.0,
        time_signature: TimeSignature::default(),
    };
    let factors = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0];
    let curve = resolver
        .audit_density_curve(&base, &factors)
        .map_err(fmt_err)?;
    assert_eq!(curve.len(), factors.len());
    for pair in curve.windows(2) {
        let prev_ticks = pair[0]
            .active_division
            .ticks(base.ppq, base.time_signature)
            .map_err(fmt_err)?;
        let next_ticks = pair[1]
            .active_division
            .ticks(base.ppq, base.time_signature)
            .map_err(fmt_err)?;
        assert!(next_ticks <= prev_ticks);
    }
    Ok(())
}
