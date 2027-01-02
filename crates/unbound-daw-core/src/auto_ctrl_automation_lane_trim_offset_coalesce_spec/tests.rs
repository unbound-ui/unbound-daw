use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn bounds_validation_and_clamping() -> Result<(), TrimOffsetCoalesceError> {
    assert!(ParameterBounds::new(1.0, 1.0).is_err());
    assert!(ParameterBounds::new(2.0, 1.0).is_err());
    assert!(ParameterBounds::new(f64::NAN, 1.0).is_err());
    assert!(ParameterBounds::new(0.0, f64::INFINITY).is_err());

    let bounds = ParameterBounds::new(-60.0, 12.0)?;
    assert!(bounds.contains(-12.0));
    assert!(!bounds.contains(13.0));
    let (low, cl, ch, ov_low) = bounds.clamp_with_overflow(-72.0);
    assert!(approx_eq(low, -60.0, 1e-9));
    assert!(cl && !ch);
    assert!(approx_eq(ov_low, -12.0, 1e-9));

    let (high, cl2, ch2, ov_high) = bounds.clamp_with_overflow(18.5);
    assert!(approx_eq(high, 12.0, 1e-9));
    assert!(!cl2 && ch2);
    assert!(approx_eq(ov_high, 6.5, 1e-9));

    let norm = bounds.normalize(-24.0)?;
    assert!(approx_eq(norm, 0.5, 1e-9));
    Ok(())
}

#[test]
fn stacked_layers_priority_and_fade_envelope() -> Result<(), TrimOffsetCoalesceError> {
    let bounds = ParameterBounds::new(0.0, 100.0)?;
    let mut lane = AutomationLane::new(10, String::from("音量主轨"), bounds);
    lane.insert_point(AutomationPoint::new(1, 0, 50.0)?)?;
    lane.insert_point(AutomationPoint::new(2, 50, 50.0)?)?;
    lane.insert_point(AutomationPoint::new(3, 100, 50.0)?)?;
    lane.insert_point(AutomationPoint::new(4, 200, 50.0)?)?;

    let layer_add = TrimOffsetLayer::new(
        1,
        String::from("局部抬升"),
        10,
        OffsetCombineMode::Additive,
        0,
        200,
        10.0,
        1.0,
        100,
    )?;
    let layer_scale = TrimOffsetLayer::new(
        2,
        String::from("比例微调"),
        20,
        OffsetCombineMode::RelativeScale,
        0,
        200,
        0.5,
        1.0,
        0,
    )?;
    lane.add_layer(layer_scale)?;
    lane.add_layer(layer_add)?;

    let samples = lane.evaluate_all()?;
    assert_eq!(samples.len(), 4);
    assert!(approx_eq(samples[0].clamped_value, 75.0, 1e-9));
    assert!(approx_eq(samples[1].clamped_value, 82.5, 1e-9));
    assert!(approx_eq(samples[2].clamped_value, 90.0, 1e-9));
    assert!(approx_eq(samples[3].clamped_value, 75.0, 1e-9));
    assert_eq!(samples[1].applied_layer_ids, vec![1, 2]);
    Ok(())
}

#[test]
fn multiplicative_gain_and_clamping_report() -> Result<(), TrimOffsetCoalesceError> {
    let bounds = ParameterBounds::new(0.0, 2.0)?;
    let mut lane = AutomationLane::new(20, String::from("增益轨"), bounds);
    lane.insert_point(AutomationPoint::new(1, 0, 1.5)?)?;
    lane.insert_point(AutomationPoint::new(2, 10, 0.25)?)?;

    assert!(
        TrimOffsetLayer::new(
            1,
            String::from("非法乘性"),
            0,
            OffsetCombineMode::MultiplicativeGain,
            0,
            100,
            0.0,
            1.0,
            0,
        )
        .is_err()
    );

    let gain = TrimOffsetLayer::new(
        1,
        String::from("整体翻倍"),
        0,
        OffsetCombineMode::MultiplicativeGain,
        0,
        100,
        2.0,
        1.0,
        0,
    )?;
    lane.add_layer(gain)?;

    let policy = CoalescePolicy::default();
    let (summary, samples) = lane.preview_coalesce(&policy)?;
    assert_eq!(summary.processed_points, 2);
    assert_eq!(summary.modified_points, 2);
    assert_eq!(summary.clamped_high_count, 1);
    assert_eq!(summary.clamped_low_count, 0);
    assert!(approx_eq(summary.max_abs_overflow, 1.0, 1e-9));
    assert!(approx_eq(samples[0].clamped_value, 2.0, 1e-9));
    assert!(approx_eq(samples[1].clamped_value, 0.5, 1e-9));
    Ok(())
}

#[test]
fn coalesce_deduplicate_preserve_disabled_and_undo() -> Result<(), TrimOffsetCoalesceError> {
    let bounds = ParameterBounds::new(0.0, 1.0)?;
    let mut engine = TrimOffsetCoalesceEngine::new(8, 128, 16);
    let lane = AutomationLane::new(1, String::from("滤波器截止"), bounds);
    engine.register_lane(lane)?;
    engine.add_point(1, AutomationPoint::new(1, 0, 0.9)?)?;
    engine.add_point(1, AutomationPoint::new(2, 10, 0.95)?)?;
    engine.add_point(1, AutomationPoint::new(3, 20, 0.98)?)?;
    engine.add_point(1, AutomationPoint::new(4, 30, 0.2)?)?;

    let active = TrimOffsetLayer::new(
        1,
        String::from("推满上限"),
        1,
        OffsetCombineMode::Additive,
        0,
        20,
        0.5,
        1.0,
        0,
    )?;
    let mut disabled = TrimOffsetLayer::new(
        2,
        String::from("暂存禁用"),
        2,
        OffsetCombineMode::Additive,
        0,
        30,
        -0.1,
        1.0,
        0,
    )?;
    disabled.enabled = false;
    engine.add_layer(1, active)?;
    engine.add_layer(1, disabled)?;

    let policy = CoalescePolicy {
        preserve_disabled_layers: true,
        clear_applied_layers: true,
        merge_adjacent_same_value: true,
        value_epsilon: 1e-6,
        clamp_strategy: ClampStrategy::SaturateWithReport,
    };
    let result = engine.coalesce_lane(1, &policy)?;
    assert_eq!(result.summary.clamped_high_count, 3);
    assert_eq!(result.summary.deduplicated_points, 1);
    assert_eq!(result.summary.remaining_layer_count, 1);
    assert_eq!(engine.lane(1)?.points.len(), 3);
    assert!(engine.lane(1)?.layers.contains_key(&2));
    assert!(!engine.lane(1)?.layers.contains_key(&1));

    let undone = engine.undo_last_coalesce(1)?;
    assert!(undone);
    assert_eq!(engine.lane(1)?.points.len(), 4);
    assert_eq!(engine.lane(1)?.layers.len(), 2);
    Ok(())
}

#[test]
fn batch_coalesce_readonly_guard_and_checksum() -> Result<(), TrimOffsetCoalesceError> {
    let bounds = ParameterBounds::new(-1.0, 1.0)?;
    let mut engine = TrimOffsetCoalesceEngine::new(4, 64, 8);
    engine.register_lane(AutomationLane::new(1, String::from("声像左"), bounds))?;
    engine.register_lane(AutomationLane::new(2, String::from("声像右"), bounds))?;
    engine.add_point(1, AutomationPoint::new(1, 0, 0.0)?)?;
    engine.add_point(2, AutomationPoint::new(1, 0, 0.5)?)?;
    engine.add_layer(
        1,
        TrimOffsetLayer::new(
            10,
            String::from("偏移左"),
            0,
            OffsetCombineMode::Additive,
            0,
            10,
            -0.3,
            1.0,
            0,
        )?,
    )?;
    engine.add_layer(
        2,
        TrimOffsetLayer::new(
            20,
            String::from("偏移右"),
            0,
            OffsetCombineMode::Additive,
            0,
            10,
            0.8,
            1.0,
            0,
        )?,
    )?;

    let policy = CoalescePolicy::default();
    assert!(engine.coalesce_batch(&[], &policy).is_err());

    engine.lane_mut(2)?.set_locked(true);
    let err = engine.coalesce_batch(&[1, 2], &policy);
    assert!(matches!(
        err,
        Err(TrimOffsetCoalesceError::ReadOnlyLane { lane_id: 2 })
    ));
    assert_eq!(engine.lane(1)?.layers.len(), 1);

    engine.lane_mut(2)?.set_locked(false);
    let report = engine.coalesce_batch(&[2, 1], &policy)?;
    assert_eq!(report.lane_results.len(), 2);
    assert_eq!(report.total_modified_points, 2);
    assert_eq!(report.total_clamped_high, 1);
    assert_ne!(report.batch_checksum, 0);
    assert!(approx_eq(engine.lane(1)?.points[&1].base_value, -0.3, 1e-9));
    assert!(approx_eq(engine.lane(2)?.points[&1].base_value, 1.0, 1e-9));
    Ok(())
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let err = TrimOffsetCoalesceError::ReadOnlyLane { lane_id: 7 };
    assert!(err.to_string().contains("只读锁定状态"));
    let err2 = TrimOffsetCoalesceError::EmptyCoalesceBatch;
    assert!(err2.to_string().contains("不能为空"));
    let err3 = TrimOffsetCoalesceError::InvalidWeight { weight: -1.0 };
    assert!(err3.to_string().contains("权重无效"));
}
