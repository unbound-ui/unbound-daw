use super::*;

fn approx_eq(left: f64, right: f64, tol: f64) -> bool {
    (left - right).abs() <= tol
}

fn tid(value: u32) -> Result<TrackId, CrossfaderSpecError> {
    TrackId::new(value)
}

fn sid(value: u32) -> Result<SceneId, CrossfaderSpecError> {
    SceneId::new(value)
}

#[test]
fn metadata_accessors_and_ids() -> Result<(), CrossfaderSpecError> {
    assert_eq!(spec_version(), 1);
    assert!(max_tracks() >= 64);
    assert!(max_scenes() >= 32);
    assert!(max_audit_events() >= 64);
    assert_eq!(default_sample_rate_hz(), 48_000);
    assert!(approx_eq(default_ramp_ms(), 12.0, 1e-6));
    assert!(approx_eq(default_dead_zone_half(), 0.02, 1e-6));

    assert!(TrackId::new(0).is_err());
    assert!(SceneId::new(0).is_err());
    let track = tid(7)?;
    let scene = sid(3)?;
    assert_eq!(track.get(), 7);
    assert_eq!(scene.get(), 3);
    assert!(format!("{track}").contains("轨道#7"));
    assert!(format!("{scene}").contains("场景#3"));
    Ok(())
}

#[test]
fn bus_assign_labels_and_helpers() {
    let all = CrossfaderBusAssign::all();
    assert_eq!(all.len(), 3);
    assert_eq!(CrossfaderBusAssign::GroupA.label_zh(), "A 组");
    assert_eq!(CrossfaderBusAssign::GroupB.label_zh(), "B 组");
    assert_eq!(CrossfaderBusAssign::Thru.label_zh(), "直通");

    assert!(CrossfaderBusAssign::GroupA.is_crossfaded());
    assert!(CrossfaderBusAssign::GroupB.is_crossfaded());
    assert!(!CrossfaderBusAssign::Thru.is_crossfaded());

    assert_eq!(
        CrossfaderBusAssign::GroupA.opposite(),
        CrossfaderBusAssign::GroupB
    );
    assert_eq!(
        CrossfaderBusAssign::GroupB.opposite(),
        CrossfaderBusAssign::GroupA
    );
    assert_eq!(
        CrossfaderBusAssign::Thru.opposite(),
        CrossfaderBusAssign::Thru
    );

    for assign in all {
        let w = assign.unit_weights();
        assert!(w.is_finite());
        assert!(approx_eq(w.sum(), 1.0, 1e-9));
        assert!(!format!("{assign}").is_empty());
    }
}

#[test]
fn curve_law_endpoints_and_properties() {
    for law in CrossfaderCurveLaw::all() {
        let mut cfg = CrossfaderCurveConfig::for_law(law);
        cfg.dead_zone_half = 0.0;
        let left = evaluate_curve_law(0.0, &cfg);
        let right = evaluate_curve_law(1.0, &cfg);
        let mid = evaluate_curve_law(0.5, &cfg);

        assert!(left.is_finite());
        assert!(right.is_finite());
        assert!(mid.is_finite());
        assert!(approx_eq(left.gain_a, 1.0, 1e-6));
        assert!(approx_eq(left.gain_b, 0.0, 1e-6));
        assert!(approx_eq(right.gain_a, 0.0, 1e-6));
        assert!(approx_eq(right.gain_b, 1.0, 1e-6));
        assert!(approx_eq(left.thru_gain, 1.0, 1e-9));
        assert!(approx_eq(mid.thru_gain, 1.0, 1e-9));
        assert!(approx_eq(right.thru_gain, 1.0, 1e-9));
        assert!(approx_eq(mid.gain_a, mid.gain_b, 1e-6));
        assert!(!law.label_zh().is_empty());
        assert!(!format!("{law}").is_empty());
    }
}

#[test]
fn equal_power_and_constant_power_preserve_energy() {
    for law in [
        CrossfaderCurveLaw::EqualPower,
        CrossfaderCurveLaw::ConstantPower,
    ] {
        assert!(law.preserves_power_sum());
        let mut cfg = CrossfaderCurveConfig::for_law(law);
        cfg.dead_zone_half = 0.0;
        for step in 0..=100 {
            let pos = step as f64 / 100.0;
            let gains = evaluate_curve_law(pos, &cfg);
            assert!(approx_eq(gains.power_sum(), 1.0, 1e-6));
        }
    }
}

#[test]
fn linear_curve_preserves_amplitude_sum() {
    assert!(!CrossfaderCurveLaw::Linear.preserves_power_sum());
    let mut cfg = CrossfaderCurveConfig::for_law(CrossfaderCurveLaw::Linear);
    cfg.dead_zone_half = 0.0;
    for step in 0..=50 {
        let pos = step as f64 / 50.0;
        let gains = evaluate_curve_law(pos, &cfg);
        assert!(approx_eq(gains.amplitude_sum(), 1.0, 1e-6));
    }
}

#[test]
fn sharp_cut_vs_smooth_vs_slow_cut_midpoint_ordering() {
    let mut sharp = CrossfaderCurveConfig::for_law(CrossfaderCurveLaw::SharpCut);
    sharp.dead_zone_half = 0.0;
    let mut smooth = CrossfaderCurveConfig::for_law(CrossfaderCurveLaw::SmoothTransition);
    smooth.dead_zone_half = 0.0;
    let mut slow = CrossfaderCurveConfig::for_law(CrossfaderCurveLaw::SlowCut);
    slow.dead_zone_half = 0.0;
    slow.dip_depth_db = 6.0;

    let g_sharp = evaluate_curve_law(0.5, &sharp);
    let g_smooth = evaluate_curve_law(0.5, &smooth);
    let g_slow = evaluate_curve_law(0.5, &slow);

    assert!(g_sharp.gain_a > g_smooth.gain_a);
    assert!(g_smooth.gain_a > g_slow.gain_a);
    assert!(g_sharp.gain_a > 0.9);
    assert!(approx_eq(g_smooth.gain_a, 0.5, 1e-6));
}

#[test]
fn dead_zone_and_polarity_reversal() {
    let mut cfg = CrossfaderCurveConfig::for_law(CrossfaderCurveLaw::Linear);
    cfg.dead_zone_half = 0.05;

    let inside = evaluate_curve_law(0.47, &cfg);
    assert!(inside.in_dead_zone);
    assert!(approx_eq(inside.effective_position, 0.5, 1e-6));

    let inside_hi = evaluate_curve_law(0.54, &cfg);
    assert!(inside_hi.in_dead_zone);
    assert!(approx_eq(inside_hi.effective_position, 0.5, 1e-6));

    let outside_low = evaluate_curve_law(0.225, &cfg);
    assert!(!outside_low.in_dead_zone);
    assert!(approx_eq(outside_low.effective_position, 0.25, 1e-6));

    cfg.dead_zone_half = 0.0;
    cfg.polarity = CrossfaderPolarity::Normal;
    let normal_q = evaluate_curve_law(0.2, &cfg);
    cfg.polarity = CrossfaderPolarity::Reversed;
    let rev_q = evaluate_curve_law(0.2, &cfg);
    assert!(approx_eq(normal_q.gain_a, rev_q.gain_b, 1e-6));
    assert!(approx_eq(normal_q.gain_b, rev_q.gain_a, 1e-6));
    assert_eq!(CrossfaderPolarity::Normal.label_zh(), "正向");
    assert_eq!(CrossfaderPolarity::Reversed.label_zh(), "反转");
}

#[test]
fn sanitize_unit_and_ramp_math() {
    let (v_nan, m_nan) = sanitize_unit(f64::NAN);
    assert!(approx_eq(v_nan, 0.5, 1e-9));
    assert!(m_nan);

    let (v_inf, m_inf) = sanitize_unit(f64::INFINITY);
    assert!(approx_eq(v_inf, 0.5, 1e-9));
    assert!(m_inf);

    let (v_lo, m_lo) = sanitize_unit(-0.3);
    assert!(approx_eq(v_lo, 0.0, 1e-9));
    assert!(m_lo);

    let (v_hi, m_hi) = sanitize_unit(1.4);
    assert!(approx_eq(v_hi, 1.0, 1e-9));
    assert!(m_hi);

    assert!(approx_eq(db_to_linear(0.0), 1.0, 1e-9));
    assert!(approx_eq(db_to_linear(f64::NAN), 1.0, 1e-9));
    assert!(db_to_linear(-6.0) < 0.55 && db_to_linear(-6.0) > 0.45);

    for shape in [
        RampShape::Linear,
        RampShape::EqualPowerCosine,
        RampShape::SmoothStep,
    ] {
        assert!(!shape.label_zh().is_empty());
        assert!(approx_eq(evaluate_ramp_fraction(0.0, shape), 0.0, 1e-6));
        assert!(approx_eq(evaluate_ramp_fraction(1.0, shape), 1.0, 1e-6));
        let w = interpolate_bus_weights(
            CrossfaderBusAssign::GroupA,
            CrossfaderBusAssign::GroupB,
            0.5,
            shape,
        );
        assert!(w.is_finite());
        assert!(approx_eq(w.weight_a, w.weight_b, 1e-6));
        assert!(approx_eq(w.weight_thru, 0.0, 1e-9));
    }
}

#[test]
fn config_validation_returns_chinese_errors() {
    let bad_dz = CrossfaderCurveConfig {
        dead_zone_half: 0.45,
        ..CrossfaderCurveConfig::default()
    };
    assert!(bad_dz.validate().is_err());

    let bad_shaping = CrossfaderCurveConfig {
        curve_shaping: 0.01,
        ..CrossfaderCurveConfig::default()
    };
    assert!(bad_shaping.validate().is_err());

    let bad_dip = CrossfaderCurveConfig {
        dip_depth_db: 30.0,
        ..CrossfaderCurveConfig::default()
    };
    assert!(bad_dip.validate().is_err());

    let bad_ramp = HotSwitchRampConfig {
        ramp_ms: 0.1,
        sample_rate_hz: 48_000,
        shape: RampShape::Linear,
    };
    assert!(bad_ramp.validate().is_err());

    let bad_sr = HotSwitchRampConfig {
        ramp_ms: 10.0,
        sample_rate_hz: 1_000,
        shape: RampShape::Linear,
    };
    assert!(bad_sr.validate().is_err());

    if let Err(err) = bad_dz.validate() {
        assert!(format!("{err}").contains("中心死区"));
    }
}

#[test]
fn hot_switch_ramp_lifecycle_and_step_progression() -> Result<(), CrossfaderSpecError> {
    let ramp = HotSwitchRampConfig {
        ramp_ms: 10.0,
        sample_rate_hz: 48_000,
        shape: RampShape::EqualPowerCosine,
    };
    assert_eq!(ramp.ramp_frames(), 480);

    let mut engine = CrossfaderSpecEngine::with_config(
        CrossfaderCurveConfig::for_law(CrossfaderCurveLaw::EqualPower),
        ramp,
        SceneCrossfaderRestorePolicy::RestoreAssignmentsAndCurve,
    )?;
    let t1 = tid(1)?;
    engine.register_track(t1, CrossfaderBusAssign::GroupA)?;
    engine.set_position(0.0);

    let phase = engine.assign_track(t1, CrossfaderBusAssign::GroupB)?;
    assert_eq!(phase, AssignTransitionPhase::Ramping);

    if let Some(state) = engine.track_state(t1) {
        assert!(state.is_ramping());
        assert!(approx_eq(state.progress(), 0.0, 1e-6));
    }

    engine.advance_frames(240);
    if let Some(state) = engine.track_state(t1) {
        assert!(state.is_ramping());
        assert!(approx_eq(state.progress(), 0.5, 1e-6));
        assert!(approx_eq(
            state.weights.weight_a,
            state.weights.weight_b,
            1e-6
        ));
    }

    engine.advance_frames(240);
    if let Some(state) = engine.track_state(t1) {
        assert!(!state.is_ramping());
        assert_eq!(state.current_assign, CrossfaderBusAssign::GroupB);
        assert_eq!(state.switch_count, 1);
        assert!(approx_eq(state.weights.weight_b, 1.0, 1e-6));
    }

    let gain_after = engine.track_effective_gain(t1)?;
    assert!(approx_eq(gain_after, 0.0, 1e-6));
    let (ga, gb, gt) = engine.track_bus_gains(t1)?;
    assert!(approx_eq(ga, 0.0, 1e-6));
    assert!(approx_eq(gb, 0.0, 1e-6));
    assert!(approx_eq(gt, 0.0, 1e-6));
    engine.validate_invariants()?;
    Ok(())
}

#[test]
fn track_lock_and_batch_assign_and_unregister() -> Result<(), CrossfaderSpecError> {
    let mut engine = CrossfaderSpecEngine::new();
    let t1 = tid(1)?;
    let t2 = tid(2)?;
    let t3 = tid(3)?;
    engine.register_track(t1, CrossfaderBusAssign::GroupA)?;
    engine.register_track(t2, CrossfaderBusAssign::GroupB)?;
    engine.register_track(t3, CrossfaderBusAssign::Thru)?;

    assert!(
        engine
            .register_track(t1, CrossfaderBusAssign::Thru)
            .is_err()
    );

    engine.set_track_locked(t1, true)?;
    assert!(
        engine
            .assign_track(t1, CrossfaderBusAssign::GroupB)
            .is_err()
    );
    assert!(
        engine
            .assign_track_immediate(t1, CrossfaderBusAssign::Thru)
            .is_err()
    );
    assert!(
        engine
            .batch_assign_tracks(&[
                (t1, CrossfaderBusAssign::GroupB),
                (t2, CrossfaderBusAssign::GroupA),
            ])
            .is_err()
    );

    engine.set_track_locked(t1, false)?;
    let count = engine.batch_assign_tracks(&[
        (t1, CrossfaderBusAssign::GroupB),
        (t2, CrossfaderBusAssign::Thru),
    ])?;
    assert_eq!(count, 2);

    engine.advance_frames(1_000);
    let removed = engine.unregister_track(t3)?;
    assert_eq!(removed, CrossfaderBusAssign::Thru);
    assert!(engine.unregister_track(t3).is_err());
    assert_eq!(engine.track_ids(), vec![t1, t2]);
    engine.validate_invariants()?;
    Ok(())
}

#[test]
fn position_controls_sanitization_and_smooth_fade() -> Result<(), CrossfaderSpecError> {
    let mut engine = CrossfaderSpecEngine::new();
    assert!(engine.set_position_strict(f64::NAN).is_err());
    assert!(approx_eq(engine.set_position(f64::INFINITY), 0.5, 1e-9));
    assert_eq!(engine.telemetry().sanitized_non_finite_count, 1);

    assert!(approx_eq(engine.nudge_position(f64::NAN), 0.5, 1e-9));
    assert_eq!(engine.telemetry().sanitized_non_finite_count, 2);

    engine.nudge_position(-0.25);
    assert!(approx_eq(engine.raw_position(), 0.25, 1e-6));
    engine.center_position();
    assert!(approx_eq(engine.raw_position(), 0.5, 1e-6));

    engine.move_position_smooth(1.0, 20.0)?;
    assert!(engine.is_position_fading());
    engine.advance_frames(480);
    assert!(engine.raw_position() > 0.5 && engine.raw_position() < 1.0);
    engine.advance_frames(1_000);
    assert!(!engine.is_position_fading());
    assert!(approx_eq(engine.raw_position(), 1.0, 1e-6));
    Ok(())
}

#[test]
fn scene_capture_update_recall_policies_and_delete() -> Result<(), CrossfaderSpecError> {
    let mut engine = CrossfaderSpecEngine::new();
    let t1 = tid(1)?;
    let t2 = tid(2)?;
    let t3 = tid(3)?;
    let s1 = sid(1)?;
    let s2 = sid(2)?;

    engine.register_track(t1, CrossfaderBusAssign::GroupA)?;
    engine.register_track(t2, CrossfaderBusAssign::GroupB)?;
    engine.register_track(t3, CrossfaderBusAssign::Thru)?;
    engine.set_position(0.2);
    engine.set_curve_law(CrossfaderCurveLaw::SharpCut);

    let snap1 = engine.capture_scene(s1, "主歌场景", None)?;
    assert_eq!(snap1.revision, 1);
    assert_eq!(engine.active_scene(), Some(s1));
    assert!(engine.capture_scene(s1, "重复", None).is_err());
    assert!(engine.capture_scene(s2, "   ", None).is_err());

    engine.assign_track_immediate(t1, CrossfaderBusAssign::GroupB)?;
    engine.assign_track_immediate(t2, CrossfaderBusAssign::GroupA)?;
    engine.set_position(0.85);
    engine.set_curve_law(CrossfaderCurveLaw::Linear);
    let updated = engine.update_scene_snapshot(s1)?;
    assert_eq!(updated.revision, 2);

    engine.assign_track_immediate(t1, CrossfaderBusAssign::GroupA)?;
    engine.set_track_locked(t2, true)?;
    engine.unregister_track(t3)?;
    engine.set_position(0.1);
    engine.set_curve_law(CrossfaderCurveLaw::EqualPower);

    let sum_preserve = engine.recall_scene(s1, Some(SceneCrossfaderRestorePolicy::PreserveLive))?;
    assert_eq!(sum_preserve.updated_track_count, 0);
    assert!(!sum_preserve.curve_restored);
    assert!(!sum_preserve.position_updated);

    let sum_assign = engine.recall_scene(
        s1,
        Some(SceneCrossfaderRestorePolicy::RestoreAssignmentsOnly),
    )?;
    assert_eq!(sum_assign.updated_track_count, 1);
    assert_eq!(sum_assign.skipped_locked_count, 1);
    assert_eq!(sum_assign.missing_track_count, 1);
    assert!(!sum_assign.curve_restored);

    engine.advance_frames(1_000);
    engine.assign_track_immediate(t1, CrossfaderBusAssign::GroupA)?;
    let sum_curve = engine.recall_scene(
        s1,
        Some(SceneCrossfaderRestorePolicy::RestoreAssignmentsAndCurve),
    )?;
    assert!(sum_curve.curve_restored);
    assert!(!sum_curve.position_updated);
    assert_eq!(engine.curve_config().law, CrossfaderCurveLaw::Linear);

    engine.advance_frames(1_000);
    let sum_full =
        engine.recall_scene(s1, Some(SceneCrossfaderRestorePolicy::RestoreFullSnapshot))?;
    assert!(sum_full.curve_restored);
    assert!(sum_full.position_updated);
    assert!(approx_eq(engine.raw_position(), 0.85, 1e-6));

    engine.set_position(0.0);
    let sum_fade = engine.recall_scene(
        s1,
        Some(SceneCrossfaderRestorePolicy::FadeToSnapshotPosition),
    )?;
    assert!(sum_fade.fade_started);
    engine.advance_frames(1_000);
    assert!(approx_eq(engine.raw_position(), 0.85, 1e-6));

    let deleted = engine.delete_scene(s1)?;
    assert_eq!(deleted.name, "主歌场景");
    assert_eq!(engine.active_scene(), None);
    assert!(engine.scene_snapshot(s1).is_none());
    assert_eq!(engine.scene_ids().len(), 0);
    assert!(engine.delete_scene(s1).is_err());
    engine.validate_invariants()?;
    Ok(())
}

#[test]
fn curve_table_telemetry_audit_and_export() -> Result<(), CrossfaderSpecError> {
    let mut engine = CrossfaderSpecEngine::new();
    let t1 = tid(1)?;
    let s1 = sid(1)?;
    engine.register_track(t1, CrossfaderBusAssign::GroupA)?;
    engine.set_dead_zone_half(0.03)?;
    engine.toggle_polarity();
    engine.set_ramp_config(HotSwitchRampConfig {
        ramp_ms: 8.0,
        sample_rate_hz: 48_000,
        shape: RampShape::SmoothStep,
    })?;
    engine.set_default_restore_policy(SceneCrossfaderRestorePolicy::RestoreFullSnapshot);
    assert_eq!(
        engine.default_restore_policy(),
        SceneCrossfaderRestorePolicy::RestoreFullSnapshot
    );
    engine.capture_scene(s1, "副歌", None)?;

    assert!(engine.sample_curve_table(1).is_err());
    let table = engine.sample_curve_table(11)?;
    assert_eq!(table.len(), 11);
    for entry in &table {
        assert!(entry.is_finite());
    }

    let telemetry = engine.telemetry();
    assert_eq!(telemetry.total_tracks, 1);
    assert_eq!(telemetry.group_a_count, 1);
    assert_eq!(telemetry.scene_count, 1);
    assert!(!engine.audit_events().is_empty());

    let exported = engine.export_state_text();
    assert!(exported.contains("版本=1"));
    assert!(exported.contains("场景:1=副歌"));
    assert!(exported.contains("轨道:1=A 组"));

    engine.clear_audit_events();
    assert!(engine.audit_events().is_empty());
    engine.validate_invariants()?;
    Ok(())
}
