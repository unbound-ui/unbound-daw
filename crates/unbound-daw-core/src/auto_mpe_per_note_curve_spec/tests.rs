use super::{
    CurveInterpolation, MpeChannelPool, MpeCurvePoint, MpeCurveSpecError, MpeExpression3d,
    MpePerNoteCurve, MpeReleaseDecayMode, MpeReleasePolicy, MpeVoiceState, MpeZoneKind,
    MpeZoneSpec,
};

fn approx_eq(left: f64, right: f64, tol: f64) -> bool {
    (left - right).abs() <= tol
}

#[test]
fn zone_lower_and_upper_channels_are_disjoint_from_master() -> Result<(), MpeCurveSpecError> {
    let lower = MpeZoneSpec::new(MpeZoneKind::Lower, 4, 48.0)?;
    assert_eq!(lower.master_channel(), 1);
    assert_eq!(lower.member_channels(), vec![2, 3, 4, 5]);
    assert!(lower.contains_channel(1));
    assert!(!lower.is_member_channel(1));
    assert!(lower.is_member_channel(5));
    assert!(!lower.is_member_channel(6));

    let upper = MpeZoneSpec::new(MpeZoneKind::Upper, 3, 24.0)?;
    assert_eq!(upper.master_channel(), 16);
    assert_eq!(upper.member_channels(), vec![13, 14, 15]);
    assert!(upper.contains_channel(16));
    assert!(!upper.is_member_channel(16));
    assert!(upper.is_member_channel(13));
    assert!(!upper.is_member_channel(12));
    Ok(())
}

#[test]
fn zone_rejects_invalid_member_count_and_pitch_bend_range() {
    assert_eq!(
        MpeZoneSpec::new(MpeZoneKind::Lower, 0, 48.0),
        Err(MpeCurveSpecError::InvalidZoneMemberCount { count: 0 })
    );
    assert_eq!(
        MpeZoneSpec::new(MpeZoneKind::Upper, 16, 48.0),
        Err(MpeCurveSpecError::InvalidZoneMemberCount { count: 16 })
    );
    assert!(matches!(
        MpeZoneSpec::new(MpeZoneKind::Lower, 4, 0.0),
        Err(MpeCurveSpecError::InvalidPitchBendRange { .. })
    ));
    assert!(matches!(
        MpeZoneSpec::new(MpeZoneKind::Lower, 4, 97.0),
        Err(MpeCurveSpecError::InvalidPitchBendRange { .. })
    ));
    assert!(matches!(
        MpeZoneSpec::new(MpeZoneKind::Lower, 4, f64::NAN),
        Err(MpeCurveSpecError::InvalidPitchBendRange { .. })
    ));
}

#[test]
fn pitch_bend_14bit_and_cc7_roundtrip() -> Result<(), MpeCurveSpecError> {
    let zone = MpeZoneSpec::lower_default();
    assert_eq!(zone.encode_pitch_bend_14bit(0.0)?, 8192);
    assert_eq!(zone.encode_pitch_bend_14bit(48.0)?, 16383);
    assert_eq!(zone.encode_pitch_bend_14bit(-48.0)?, 0);

    let decoded_center = zone.decode_pitch_bend_14bit(8192)?;
    assert!(approx_eq(decoded_center, 0.0, 1e-9));
    let decoded_up = zone.decode_pitch_bend_14bit(16383)?;
    assert!(approx_eq(decoded_up, 48.0, 1e-6));
    let decoded_down = zone.decode_pitch_bend_14bit(0)?;
    assert!(approx_eq(decoded_down, -48.0, 1e-6));

    assert_eq!(MpeZoneSpec::encode_cc7_normalized(0.0)?, 0);
    assert_eq!(MpeZoneSpec::encode_cc7_normalized(1.0)?, 127);
    let mid = MpeZoneSpec::decode_cc7_normalized(64)?;
    assert!(approx_eq(mid, 64.0 / 127.0, 1e-9));
    Ok(())
}

#[test]
fn interpolation_modes_match_spec() -> Result<(), MpeCurveSpecError> {
    let a = MpeExpression3d::new(-2.0, 0.2, 0.1)?;
    let b = MpeExpression3d::new(2.0, 1.0, 0.9)?;

    let step_mid = MpeExpression3d::interpolate(a, b, 0.5, CurveInterpolation::Step)?;
    assert_eq!(step_mid, a);
    let step_end = MpeExpression3d::interpolate(a, b, 1.0, CurveInterpolation::Step)?;
    assert_eq!(step_end, b);

    let lin_mid = MpeExpression3d::interpolate(a, b, 0.5, CurveInterpolation::Linear)?;
    assert!(approx_eq(lin_mid.pitch_bend_semitones, 0.0, 1e-9));
    assert!(approx_eq(lin_mid.pressure, 0.6, 1e-9));
    assert!(approx_eq(lin_mid.brightness, 0.5, 1e-9));

    let smooth_q = MpeExpression3d::interpolate(a, b, 0.25, CurveInterpolation::SmoothStep)?;
    let target_w = 0.25 * 0.25 * (3.0 - 2.0 * 0.25);
    assert!(approx_eq(
        smooth_q.pressure,
        0.2 + (1.0 - 0.2) * target_w,
        1e-9
    ));

    let curved_pos =
        MpeExpression3d::interpolate(a, b, 0.5, CurveInterpolation::Curved { tension: 0.5 })?;
    let curved_neg =
        MpeExpression3d::interpolate(a, b, 0.5, CurveInterpolation::Curved { tension: -0.5 })?;
    assert!(curved_pos.pressure < lin_mid.pressure);
    assert!(curved_neg.pressure > lin_mid.pressure);
    Ok(())
}

#[test]
fn curve_sampling_clamping_and_uniform_grid() -> Result<(), MpeCurveSpecError> {
    let p0 = MpeCurvePoint::new(
        10.0,
        MpeExpression3d::new(0.0, 0.2, 0.3)?,
        CurveInterpolation::Linear,
    )?;
    let p1 = MpeCurvePoint::new(
        30.0,
        MpeExpression3d::new(4.0, 0.8, 0.7)?,
        CurveInterpolation::Step,
    )?;
    let p2 = MpeCurvePoint::new(
        50.0,
        MpeExpression3d::new(-2.0, 0.4, 0.9)?,
        CurveInterpolation::Linear,
    )?;
    let curve = MpePerNoteCurve::new(101, 60, vec![p0, p1, p2], 48.0)?;

    assert_eq!(curve.sample_at(0.0)?, p0.expression);
    assert_eq!(curve.sample_at(80.0)?, p2.expression);

    let mid = curve.sample_at(20.0)?;
    assert!(approx_eq(mid.pitch_bend_semitones, 2.0, 1e-9));
    assert!(approx_eq(mid.pressure, 0.5, 1e-9));
    assert!(approx_eq(mid.brightness, 0.5, 1e-9));

    let hold = curve.sample_at(45.0)?;
    assert_eq!(hold, p1.expression);

    assert!(approx_eq(curve.duration_ms(), 40.0, 1e-9));
    assert!(approx_eq(curve.peak_pressure(), 0.8, 1e-9));
    assert!(approx_eq(curve.max_abs_pitch_bend(), 4.0, 1e-9));

    let grid = curve.sample_uniform(10.0, 50.0, 10.0)?;
    assert_eq!(grid.len(), 5);
    assert!(approx_eq(grid[0].0, 10.0, 1e-9));
    assert!(approx_eq(grid[4].0, 50.0, 1e-9));

    let sliced = curve.slice(15.0, 40.0)?;
    assert_eq!(sliced.len(), 3);
    assert!(approx_eq(sliced[0].time_ms, 15.0, 1e-9));
    assert!(approx_eq(sliced[1].time_ms, 30.0, 1e-9));
    assert!(approx_eq(sliced[2].time_ms, 40.0, 1e-9));
    Ok(())
}

#[test]
fn curve_rejects_empty_and_non_monotonic_points() -> Result<(), MpeCurveSpecError> {
    assert_eq!(
        MpePerNoteCurve::new(1, 60, vec![], 48.0),
        Err(MpeCurveSpecError::EmptyCurve)
    );
    let p0 = MpeCurvePoint::new(
        20.0,
        MpeExpression3d::new(0.0, 0.5, 0.5)?,
        CurveInterpolation::Linear,
    )?;
    let p1 = MpeCurvePoint::new(
        20.0,
        MpeExpression3d::new(1.0, 0.5, 0.5)?,
        CurveInterpolation::Linear,
    )?;
    assert_eq!(
        MpePerNoteCurve::new(1, 60, vec![p0, p1], 48.0),
        Err(MpeCurveSpecError::NonMonotonicTime {
            index: 1,
            previous_ms: 20.0,
            current_ms: 20.0,
        })
    );
    let err_text = MpeCurveSpecError::EmptyCurve.to_string();
    assert!(err_text.contains("控制点"));
    Ok(())
}

#[test]
fn channel_pool_release_tail_decay_and_reset() -> Result<(), MpeCurveSpecError> {
    let zone = MpeZoneSpec::new(MpeZoneKind::Lower, 2, 48.0)?;
    let policy = MpeReleasePolicy::new(100.0, MpeReleaseDecayMode::LinearFade, true, 0.2, true)?;
    let mut pool = MpeChannelPool::new(zone, policy)?;

    let init = MpeExpression3d::new(6.0, 0.8, 0.9)?;
    let alloc = pool.allocate_note(1, 64, init)?;
    assert_eq!(alloc.channel, 2);
    assert_eq!(alloc.stolen_note_id, None);
    assert_eq!(pool.active_count(), 1);
    assert_eq!(pool.idle_count(), 1);

    let immediate = pool.release_note(1)?;
    assert!(immediate.is_none());
    assert_eq!(pool.active_count(), 0);
    assert_eq!(pool.releasing_count(), 1);

    let done_early = pool.advance_to(50.0)?;
    assert!(done_early.is_empty());
    let mid = pool.sample_slot_expression(2, 50.0)?;
    assert!(approx_eq(mid.pitch_bend_semitones, 6.0, 1e-9));
    assert!(approx_eq(mid.pressure, 0.4, 1e-9));
    assert!(approx_eq(mid.brightness, 0.55, 1e-9));

    let done_end = pool.advance_to(100.0)?;
    assert_eq!(done_end.len(), 1);
    assert_eq!(done_end[0].channel, 2);
    assert_eq!(done_end[0].note_id, 1);
    assert_eq!(pool.idle_count(), 2);
    assert_eq!(pool.slots()[0].state, MpeVoiceState::Idle);
    assert_eq!(
        pool.slots()[0].last_expression,
        MpeExpression3d::neutral(0.2)?
    );
    Ok(())
}

#[test]
fn channel_pool_voice_stealing_prefers_releasing_then_oldest_active()
-> Result<(), MpeCurveSpecError> {
    let zone = MpeZoneSpec::new(MpeZoneKind::Lower, 2, 48.0)?;
    let policy = MpeReleasePolicy::new(200.0, MpeReleaseDecayMode::SmoothFade, false, 0.0, true)?;
    let mut pool = MpeChannelPool::new(zone, policy)?;

    let e = MpeExpression3d::new(0.0, 0.5, 0.5)?;
    let a1 = pool.allocate_note(10, 60, e)?;
    let _ = pool.advance_to(10.0)?;
    let a2 = pool.allocate_note(20, 62, e)?;
    assert_ne!(a1.channel, a2.channel);

    let _ = pool.advance_to(20.0)?;
    let _ = pool.release_note(20)?;

    let a3 = pool.allocate_note(30, 64, e)?;
    assert_eq!(a3.channel, a2.channel);
    assert_eq!(a3.stolen_note_id, Some(20));

    let _ = pool.advance_to(30.0)?;
    let a4 = pool.allocate_note(40, 67, e)?;
    assert_eq!(a4.channel, a1.channel);
    assert_eq!(a4.stolen_note_id, Some(10));

    let cleared = pool.release_all()?;
    assert_eq!(cleared.len(), 2);
    assert_eq!(pool.idle_count(), 2);
    Ok(())
}

#[test]
fn channel_pool_rejects_steal_when_disabled_and_time_regression() -> Result<(), MpeCurveSpecError> {
    let zone = MpeZoneSpec::new(MpeZoneKind::Upper, 1, 48.0)?;
    let policy = MpeReleasePolicy::new(50.0, MpeReleaseDecayMode::HoldLast, true, 0.5, false)?;
    let mut pool = MpeChannelPool::new(zone, policy)?;

    let e = MpeExpression3d::new(0.0, 0.7, 0.6)?;
    let _ = pool.allocate_note(1, 72, e)?;
    assert_eq!(
        pool.allocate_note(2, 74, e),
        Err(MpeCurveSpecError::NoChannelAvailable)
    );
    let _ = pool.advance_to(25.0)?;
    assert!(matches!(
        pool.advance_to(10.0),
        Err(MpeCurveSpecError::TimeRegression { .. })
    ));
    Ok(())
}
