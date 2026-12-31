use super::*;

fn sample_take(id: u64, label: &str, start: u64, end: u64) -> CompTakeInfo {
    CompTakeInfo {
        take_id: CompTakeId(id),
        label: label.to_owned(),
        start_frame: start,
        end_frame: end,
        pre_handle_frames: 1024,
        post_handle_frames: 1024,
        muted: false,
    }
}

fn build_lane() -> Result<CompLaneState, CompLaneError> {
    let mut lane = CompLaneState::new(CompLaneId(1), 48_000, CrossfadeSpec::default())?;
    lane.register_take(sample_take(1, "主唱第1遍", 0, 48_000))?;
    lane.register_take(sample_take(2, "主唱第2遍", 0, 48_000))?;
    lane.register_take(sample_take(3, "主唱第3遍", 0, 48_000))?;
    Ok(lane)
}

#[test]
fn overlap_split_and_trim_resolution() -> Result<(), CompLaneError> {
    let mut lane = build_lane()?;
    lane.swipe_select(CompTakeId(1), 0, 48_000, true)?;

    let split_res = lane.swipe_select(CompTakeId(2), 12_000, 24_000, true)?;
    assert_eq!(split_res.split_region_ids.len(), 1);
    assert_eq!(lane.regions().len(), 3);

    let ordered: Vec<&CompRegion> = lane.regions().values().collect();
    assert_eq!(ordered[0].take_id, CompTakeId(1));
    assert_eq!((ordered[0].start_frame, ordered[0].end_frame), (0, 12_000));
    assert_eq!(ordered[0].source_offset_frames, 0);

    assert_eq!(ordered[1].take_id, CompTakeId(2));
    assert_eq!(
        (ordered[1].start_frame, ordered[1].end_frame),
        (12_000, 24_000)
    );
    assert_eq!(ordered[1].source_offset_frames, 12_000);

    assert_eq!(ordered[2].take_id, CompTakeId(1));
    assert_eq!(
        (ordered[2].start_frame, ordered[2].end_frame),
        (24_000, 48_000)
    );
    assert_eq!(ordered[2].source_offset_frames, 24_000);

    let trim_res = lane.swipe_select(CompTakeId(3), 18_000, 30_000, true)?;
    assert_eq!(trim_res.trimmed_region_ids.len(), 2);
    let ordered_after: Vec<&CompRegion> = lane.regions().values().collect();
    assert_eq!(ordered_after.len(), 4);
    assert_eq!(ordered_after[1].end_frame, 18_000);
    assert_eq!(ordered_after[2].take_id, CompTakeId(3));
    assert_eq!(
        (ordered_after[2].start_frame, ordered_after[2].end_frame),
        (18_000, 30_000)
    );
    assert_eq!(ordered_after[3].start_frame, 30_000);
    assert_eq!(ordered_after[3].source_offset_frames, 30_000);
    Ok(())
}

#[test]
fn full_cover_and_contiguous_merge() -> Result<(), CompLaneError> {
    let mut lane = build_lane()?;
    lane.swipe_select(CompTakeId(1), 0, 10_000, true)?;
    lane.swipe_select(CompTakeId(2), 10_000, 20_000, true)?;
    let cover_res = lane.swipe_select(CompTakeId(1), 10_000, 20_000, true)?;
    assert_eq!(cover_res.removed_region_ids.len(), 1);
    assert!(cover_res.merged_adjacent);
    assert_eq!(lane.regions().len(), 1);
    assert!(lane.seams().is_empty());
    Ok(())
}

#[test]
fn auto_crossfade_seams_and_half_length_clamp() -> Result<(), CompLaneError> {
    let mut lane = build_lane()?;
    lane.swipe_select(CompTakeId(1), 0, 20_000, false)?;
    lane.swipe_select(CompTakeId(2), 20_000, 20_300, false)?;
    lane.swipe_select(CompTakeId(3), 20_300, 40_000, false)?;

    assert_eq!(lane.seams().len(), 2);
    for seam in lane.seams().values() {
        assert_eq!(seam.requested_frames, 480);
        assert_eq!(seam.applied_frames, 150);
        assert!(seam.clamped);
        assert_eq!(seam.curve, CrossfadeCurveKind::EqualPower);
    }

    let first_key = match lane.seams().keys().next().copied() {
        Some(key) => key,
        None => {
            return Err(CompLaneError::InvalidSelectionRange {
                start_frame: 0,
                end_frame: 0,
            });
        }
    };
    let updated = lane.set_seam_crossfade(
        first_key,
        CrossfadeSpec {
            duration_ms: 4.0,
            curve: CrossfadeCurveKind::SCurve,
            zero_cross_snap: false,
        },
    )?;
    assert_eq!(updated.requested_frames, 192);
    assert_eq!(updated.applied_frames, 150);
    assert!(updated.clamped);
    assert_eq!(updated.curve, CrossfadeCurveKind::SCurve);
    assert!(!updated.zero_cross_snap);
    Ok(())
}

#[test]
fn flatten_audit_digest_and_gap_accounting() -> Result<(), CompLaneError> {
    let mut lane = build_lane()?;
    lane.swipe_select(CompTakeId(1), 0, 10_000, true)?;
    lane.swipe_select(CompTakeId(2), 15_000, 25_000, true)?;
    lane.swipe_select(CompTakeId(3), 25_000, 35_000, true)?;

    let plan = lane.flatten_and_audit();
    assert_eq!(plan.audit.schema_version, TIMELINE_COMP_LANE_SPEC_SCHEMA);
    assert_eq!(plan.audit.take_count, 3);
    assert_eq!(plan.audit.active_region_count, 3);
    assert_eq!(plan.audit.flattened_clip_count, 3);
    assert_eq!(plan.audit.seam_count, 1);
    assert_eq!(plan.audit.clamped_seam_count, 0);
    assert_eq!(plan.audit.gap_count, 1);
    assert_eq!(plan.audit.total_covered_frames, 30_000);
    assert_eq!(
        plan.audit.take_usage_frames.get(&CompTakeId(1)),
        Some(&10_000)
    );
    assert_eq!(
        plan.audit.take_usage_frames.get(&CompTakeId(2)),
        Some(&10_000)
    );
    assert_eq!(
        plan.audit.take_usage_frames.get(&CompTakeId(3)),
        Some(&10_000)
    );
    assert_eq!(plan.audit.fnv1a_hex.len(), 16);

    lane.verify_audit_digest(plan.audit.fnv1a_64)?;
    let mismatch = lane.verify_audit_digest(plan.audit.fnv1a_64.wrapping_add(1));
    assert!(matches!(
        mismatch,
        Err(CompLaneError::AuditDigestMismatch { .. })
    ));

    let cleared = lane.clear_range(20_000, 30_000)?;
    assert_eq!(cleared, 2);
    let plan_after = lane.flatten_and_audit();
    assert_ne!(plan_after.audit.fnv1a_64, plan.audit.fnv1a_64);
    assert_eq!(plan_after.audit.gap_count, 2);
    assert_eq!(plan_after.audit.total_covered_frames, 20_000);
    Ok(())
}

#[test]
fn simplified_chinese_errors_and_validation() -> Result<(), CompLaneError> {
    let err_rate = CompLaneState::new(CompLaneId(1), 0, CrossfadeSpec::default());
    assert!(matches!(err_rate, Err(CompLaneError::InvalidSampleRate(0))));
    if let Err(err) = err_rate {
        assert!(err.to_string().contains("采样率"));
    }

    let err_nan = CrossfadeSpec {
        duration_ms: f64::NAN,
        curve: CrossfadeCurveKind::Linear,
        zero_cross_snap: true,
    }
    .validate();
    assert!(matches!(
        err_nan,
        Err(CompLaneError::NonFiniteCrossfadeParameter)
    ));
    if let Err(err) = err_nan {
        assert!(err.to_string().contains("非有限"));
    }

    let err_range = CrossfadeSpec {
        duration_ms: 80.0,
        curve: CrossfadeCurveKind::Logarithmic,
        zero_cross_snap: true,
    }
    .validate();
    assert!(matches!(
        err_range,
        Err(CompLaneError::InvalidCrossfadeDuration { .. })
    ));
    if let Err(err) = err_range {
        assert!(err.to_string().contains("毫秒"));
    }

    let mut lane = build_lane()?;
    let err_bounds = lane.swipe_select(CompTakeId(1), 10_000, 60_000, true);
    assert!(matches!(
        err_bounds,
        Err(CompLaneError::SelectionOutOfTakeBounds { .. })
    ));
    if let Err(err) = err_bounds {
        assert!(err.to_string().contains("超出"));
    }

    assert_eq!(CrossfadeCurveKind::EqualPower.label_zh(), "等功率");
    assert_eq!(CrossfadeCurveKind::Linear.label_zh(), "线性");
    assert_eq!(CrossfadeCurveKind::SCurve.label_zh(), "S形曲线");
    assert_eq!(CrossfadeCurveKind::Logarithmic.label_zh(), "对数");
    Ok(())
}
