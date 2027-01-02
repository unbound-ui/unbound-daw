use super::{
    AdaptiveGridPolicy, GridDivision, GridFamily, HysteresisAction, HysteresisConfig,
    MagneticPriorityTable, MagneticSnapEngine, MagneticTarget, MagneticTargetKind, SnapMode,
    SnapRequest, SnapSpecError, TimeBase, TimeSignature, ViewportScale, resolve_adaptive_grid,
};

fn build_default_engine() -> Result<MagneticSnapEngine, SnapSpecError> {
    MagneticSnapEngine::new(
        TimeBase::standard_four_four(),
        AdaptiveGridPolicy::default(),
        HysteresisConfig::default(),
        MagneticPriorityTable::default(),
    )
}

#[test]
fn time_base_and_signature_validation_zh() {
    let err_sig = TimeSignature::new(0, 4);
    assert!(err_sig.is_err());
    let msg = match err_sig.err() {
        Some(e) => e.to_string(),
        None => String::new(),
    };
    assert!(msg.contains("拍号"));

    let sig = match TimeSignature::new(6, 8) {
        Ok(s) => s,
        Err(_) => TimeSignature::default(),
    };
    let tb = match TimeBase::new(960, sig) {
        Ok(b) => b,
        Err(_) => TimeBase::standard_four_four(),
    };
    assert_eq!(tb.ticks_per_beat().ok(), Some(480));
    assert_eq!(tb.ticks_per_bar().ok(), Some(2880));

    let bbt = tb.tick_to_bar_beat(3360).ok();
    assert!(bbt.is_some());
    if let Some(pos) = bbt {
        assert_eq!(pos.bar, 2);
        assert_eq!(pos.beat, 2);
        assert_eq!(pos.tick, 0);
    }

    assert_eq!(
        tb.division_ticks(GridDivision::TripletEighth).ok(),
        Some(320)
    );
    assert_eq!(
        tb.division_ticks(GridDivision::DottedEighth).ok(),
        Some(720)
    );
}

#[test]
fn adaptive_pixel_density_subdivision_across_zoom_levels() {
    let tb = TimeBase::standard_four_four();
    let policy = AdaptiveGridPolicy {
        include_triplet_overlay: true,
        include_dotted_overlay: true,
        ..AdaptiveGridPolicy::default()
    };

    let very_zoomed_out = ViewportScale::new(0, 4.0);
    assert!(very_zoomed_out.is_ok());
    if let Ok(scale) = very_zoomed_out {
        let plan = resolve_adaptive_grid(tb, scale, &policy);
        assert!(plan.is_ok());
        if let Ok(p) = plan {
            assert!(matches!(p.major_division, GridDivision::MultiBar(_)));
        }
    }

    let medium_zoom = ViewportScale::new(0, 64.0);
    assert!(medium_zoom.is_ok());
    if let Ok(scale) = medium_zoom {
        let plan = resolve_adaptive_grid(tb, scale, &policy);
        assert!(plan.is_ok());
        if let Ok(p) = plan {
            assert_eq!(p.major_division, GridDivision::Quarter);
            assert_eq!(p.active_division, GridDivision::Sixteenth);
            assert_eq!(
                p.overlay_triplet_division,
                Some(GridDivision::TripletEighth)
            );
            assert_eq!(
                p.overlay_dotted_division,
                Some(GridDivision::DottedSixteenth)
            );
        }
    }

    let triplet_policy = AdaptiveGridPolicy {
        preferred_family: GridFamily::Triplet,
        ..AdaptiveGridPolicy::default()
    };
    if let Ok(scale) = ViewportScale::new(0, 48.0) {
        let plan = resolve_adaptive_grid(tb, scale, &triplet_policy);
        assert!(plan.is_ok());
        if let Ok(p) = plan {
            assert_eq!(p.active_division, GridDivision::TripletEighth);
            assert_eq!(p.active_division.family(), GridFamily::Triplet);
        }
    }

    let dotted_policy = AdaptiveGridPolicy {
        preferred_family: GridFamily::Dotted,
        ..AdaptiveGridPolicy::default()
    };
    if let Ok(scale) = ViewportScale::new(0, 32.0) {
        let plan = resolve_adaptive_grid(tb, scale, &dotted_policy);
        assert!(plan.is_ok());
        if let Ok(p) = plan {
            assert_eq!(p.active_division, GridDivision::DottedEighth);
            assert_eq!(p.active_division.family(), GridFamily::Dotted);
        }
    }
}

#[test]
fn absolute_vs_relative_snap_modes() {
    let mut engine = match build_default_engine() {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let scale = match ViewportScale::new(0, 96.0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let marker = MagneticTarget::new("m1", MagneticTargetKind::Marker, 1920, "副歌入口");
    assert!(marker.is_ok());
    if let Ok(m) = marker {
        assert!(engine.insert_target(m).is_ok());
    }

    let abs_req = SnapRequest::absolute(1900);
    let abs_dec = engine.evaluate_snap(scale, &abs_req);
    assert!(abs_dec.is_ok());
    if let Ok(d) = abs_dec {
        assert_eq!(d.snapped_tick, 1920);
        assert_eq!(d.relative_offset_preserved, 0);
        assert_eq!(d.action, HysteresisAction::Entered);
    }

    engine.reset_hysteresis();
    let rel_req = SnapRequest::relative(1020, 120, 60);
    let rel_dec = engine.evaluate_snap(scale, &rel_req);
    assert!(rel_dec.is_ok());
    if let Ok(d) = rel_dec {
        assert_eq!(d.snapped_tick, 1020);
        assert_eq!(d.relative_offset_preserved, 60);
    }

    engine.reset_hysteresis();
    let rel_fine_req = SnapRequest {
        pointer_tick: 1970,
        drag_origin_tick: 120,
        relative_offset_tick: 60,
        pointer_velocity_px_per_sec: 0.0,
        fine_bypass: false,
        mode: SnapMode::RelativePreserveFine,
    };
    let rel_fine_dec = engine.evaluate_snap(scale, &rel_fine_req);
    assert!(rel_fine_dec.is_ok());
    if let Ok(d) = rel_fine_dec {
        assert_eq!(d.snapped_tick, 1920);
        assert_eq!(d.relative_offset_preserved, 0);
    }

    let off_req = SnapRequest {
        mode: SnapMode::Off,
        ..SnapRequest::absolute(1900)
    };
    let off_dec = engine.evaluate_snap(scale, &off_req);
    assert!(off_dec.is_ok());
    if let Ok(d) = off_dec {
        assert_eq!(d.snapped_tick, 1900);
        assert_eq!(d.action, HysteresisAction::Bypassed);
    }
}

#[test]
fn dual_threshold_enter_and_release_hysteresis() {
    let tb = TimeBase::standard_four_four();
    let mut grid_policy = AdaptiveGridPolicy::default();
    grid_policy.forced_division = Some(GridDivision::Bar);
    let hyst = HysteresisConfig {
        enter_threshold_px: 8.0,
        release_threshold_px: 16.0,
        switch_margin_px: 2.0,
        escape_velocity_px_per_sec: 2000.0,
        magnet_strength_pct: 100.0,
    };
    let mut engine =
        match MagneticSnapEngine::new(tb, grid_policy, hyst, MagneticPriorityTable::default()) {
            Ok(e) => e,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
    let scale = match ViewportScale::new(0, 960.0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let outside = engine.evaluate_snap(scale, &SnapRequest::absolute(3849));
    assert!(outside.is_ok());
    if let Ok(d) = outside {
        assert_eq!(d.action, HysteresisAction::Unengaged);
        assert_eq!(d.snapped_tick, 3849);
    }

    let entered = engine.evaluate_snap(scale, &SnapRequest::absolute(3847));
    assert!(entered.is_ok());
    if let Ok(d) = entered {
        assert_eq!(d.action, HysteresisAction::Entered);
        assert_eq!(d.snapped_tick, 3840);
    }

    let held = engine.evaluate_snap(scale, &SnapRequest::absolute(3853));
    assert!(held.is_ok());
    if let Ok(d) = held {
        assert_eq!(d.action, HysteresisAction::HeldByHysteresis);
        assert_eq!(d.snapped_tick, 3840);
    }

    let released = engine.evaluate_snap(scale, &SnapRequest::absolute(3858));
    assert!(released.is_ok());
    if let Ok(d) = released {
        assert_eq!(d.action, HysteresisAction::ReleasedPastThreshold);
        assert_eq!(d.snapped_tick, 3858);
    }

    assert_eq!(engine.tracker().enter_count(), 1);
    assert_eq!(engine.tracker().hold_count(), 1);
    assert_eq!(engine.tracker().release_count(), 1);
}

#[test]
fn velocity_escape_and_invalid_hysteresis_order() {
    let bad = HysteresisConfig {
        enter_threshold_px: 12.0,
        release_threshold_px: 6.0,
        ..HysteresisConfig::default()
    };
    let err = bad.validate();
    assert!(err.is_err());
    let msg = match err.err() {
        Some(e) => e.to_string(),
        None => String::new(),
    };
    assert!(msg.contains("迟滞阈值顺序非法"));

    let mut engine = match build_default_engine() {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let scale = match ViewportScale::new(0, 960.0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let lock = engine.evaluate_snap(scale, &SnapRequest::absolute(961));
    assert!(lock.is_ok());
    assert!(engine.tracker().engaged().is_some());

    let fast_drag = SnapRequest {
        pointer_tick: 963,
        drag_origin_tick: 961,
        relative_offset_tick: 0,
        pointer_velocity_px_per_sec: 2200.0,
        fine_bypass: false,
        mode: SnapMode::Absolute,
    };
    let escaped = engine.evaluate_snap(scale, &fast_drag);
    assert!(escaped.is_ok());
    if let Ok(d) = escaped {
        assert_eq!(d.action, HysteresisAction::ReleasedByVelocity);
        assert_eq!(d.snapped_tick, 963);
    }
}

#[test]
fn magnetic_priority_arbitration_and_toggle() {
    let mut engine = match build_default_engine() {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let scale = match ViewportScale::new(0, 960.0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    if let Ok(t) = MagneticTarget::new(
        "clip_start",
        MagneticTargetKind::ClipStart,
        962,
        "人声片段起点",
    ) {
        assert!(engine.insert_target(t).is_ok());
    }
    if let Ok(t) = MagneticTarget::new("marker_a", MagneticTargetKind::Marker, 965, "主歌标记")
    {
        assert!(engine.insert_target(t).is_ok());
    }

    let dec = engine.evaluate_snap(scale, &SnapRequest::absolute(961));
    assert!(dec.is_ok());
    if let Ok(d) = dec {
        assert_eq!(d.snapped_tick, 965);
        assert_eq!(
            d.selected_target.as_ref().map(|t| t.kind),
            Some(MagneticTargetKind::Marker)
        );
    }

    engine
        .priorities_mut()
        .set_enabled(MagneticTargetKind::Marker, false);
    engine.reset_hysteresis();
    let dec2 = engine.evaluate_snap(scale, &SnapRequest::absolute(961));
    assert!(dec2.is_ok());
    if let Ok(d) = dec2 {
        assert_eq!(d.snapped_tick, 962);
        assert_eq!(
            d.selected_target.as_ref().map(|t| t.kind),
            Some(MagneticTargetKind::ClipStart)
        );
    }

    assert!(engine.remove_target("clip_start"));
    assert_eq!(engine.target_count(), 1);
}

#[test]
fn snapshot_checksum_roundtrip_and_tamper_detection() {
    let mut engine = match build_default_engine() {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    if let Ok(t) = MagneticTarget::new(
        "loop_in",
        MagneticTargetKind::LoopBoundary,
        3840,
        "循环起点",
    ) {
        assert!(engine.insert_target(t).is_ok());
    }

    let snap = engine.export_snapshot();
    let verified = engine.verify_snapshot(&snap);
    assert!(verified.is_ok());

    let tampered = snap.replace("3840", "3841");
    let failed = engine.verify_snapshot(&tampered);
    assert!(failed.is_err());
    let msg = match failed.err() {
        Some(e) => e.to_string(),
        None => String::new(),
    };
    assert!(msg.contains("校验和不匹配"));
}
