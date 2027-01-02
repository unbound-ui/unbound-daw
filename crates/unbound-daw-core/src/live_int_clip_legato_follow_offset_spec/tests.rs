use super::{
    ClipLegatoSpec, ClipPlaybackMode, LegatoQuantization, LegatoSessionCatalog, LegatoSpecError,
    LegatoSwitchRequest, LegatoTargetOutcome, TimeSignatureSpec, align_trigger_tick,
    resolve_legato_switch,
};

fn base_time_sig() -> TimeSignatureSpec {
    TimeSignatureSpec {
        beats_per_bar: 4,
        ppq: 480,
    }
}

fn loop_clip(id: &str, start: u64, end: u64, loop_start: u64, loop_end: u64) -> ClipLegatoSpec {
    ClipLegatoSpec {
        clip_id: id.to_string(),
        start_tick: start,
        end_tick: end,
        loop_start_tick: loop_start,
        loop_end_tick: loop_end,
        playback_mode: ClipPlaybackMode::Loop,
        offset_inherit_enabled: true,
    }
}

fn oneshot_clip(id: &str, start: u64, end: u64) -> ClipLegatoSpec {
    ClipLegatoSpec {
        clip_id: id.to_string(),
        start_tick: start,
        end_tick: end,
        loop_start_tick: start,
        loop_end_tick: end,
        playback_mode: ClipPlaybackMode::OneShot,
        offset_inherit_enabled: true,
    }
}

#[test]
fn test_quantized_trigger_alignment_and_exact_grid() {
    let ts = base_time_sig();
    assert_eq!(
        align_trigger_tick(700, LegatoQuantization::None, ts),
        Ok((700, 0))
    );
    assert_eq!(
        align_trigger_tick(480, LegatoQuantization::Beat1, ts),
        Ok((480, 0))
    );
    assert_eq!(
        align_trigger_tick(500, LegatoQuantization::Beat1, ts),
        Ok((960, 460))
    );
    assert_eq!(
        align_trigger_tick(2000, LegatoQuantization::Bar1, ts),
        Ok((3840, 1840))
    );
}

#[test]
fn test_legato_offset_inheritance_without_wrap() {
    let source = loop_clip("src", 0, 3840, 0, 3840);
    let target = loop_clip("dst", 1000, 4840, 1000, 4840);
    let req = LegatoSwitchRequest {
        source_clip_id: "src".to_string(),
        target_clip_id: "dst".to_string(),
        source_playhead_rel_tick: 600,
        transport_tick: 600,
        quantization: LegatoQuantization::Beat1,
        preserve_source_offset: true,
    };
    let plan = resolve_legato_switch(&source, &target, &req, base_time_sig());
    let expected = Ok(super::LegatoSwitchPlan {
        source_clip_id: "src".to_string(),
        target_clip_id: "dst".to_string(),
        trigger_tick: 960,
        quantize_wait_ticks: 360,
        projected_source_offset_ticks: 960,
        resolved_target_offset_ticks: Some(960),
        loop_wrap_count: 0,
        outcome: LegatoTargetOutcome::Continued,
    });
    assert_eq!(plan, expected);
}

#[test]
fn test_legato_loop_wrap_with_nonzero_loop_start() {
    let source = loop_clip("src", 0, 3840, 0, 3840);
    let target = loop_clip("dst", 100, 1500, 300, 1100);
    let req = LegatoSwitchRequest {
        source_clip_id: "src".to_string(),
        target_clip_id: "dst".to_string(),
        source_playhead_rel_tick: 2100,
        transport_tick: 1920,
        quantization: LegatoQuantization::Bar1,
        preserve_source_offset: true,
    };
    let plan = resolve_legato_switch(&source, &target, &req, base_time_sig());
    assert!(plan.is_ok());
    if let Ok(ok_plan) = plan {
        assert_eq!(ok_plan.projected_source_offset_ticks, 2100);
        assert_eq!(ok_plan.resolved_target_offset_ticks, Some(500));
        assert_eq!(ok_plan.loop_wrap_count, 2);
        assert_eq!(ok_plan.outcome, LegatoTargetOutcome::WrappedInLoop);
    }
}

#[test]
fn test_legato_oneshot_overrun_stops_at_end() {
    let source = loop_clip("src", 0, 3840, 0, 3840);
    let target = oneshot_clip("hit", 0, 1000);
    let overrun_req = LegatoSwitchRequest {
        source_clip_id: "src".to_string(),
        target_clip_id: "hit".to_string(),
        source_playhead_rel_tick: 1000,
        transport_tick: 960,
        quantization: LegatoQuantization::Beat1,
        preserve_source_offset: true,
    };
    let overrun = resolve_legato_switch(&source, &target, &overrun_req, base_time_sig());
    assert!(overrun.is_ok());
    if let Ok(plan) = overrun {
        assert_eq!(plan.resolved_target_offset_ticks, None);
        assert_eq!(plan.outcome, LegatoTargetOutcome::StoppedAtEnd);
    }

    let valid_req = LegatoSwitchRequest {
        source_clip_id: "src".to_string(),
        target_clip_id: "hit".to_string(),
        source_playhead_rel_tick: 500,
        transport_tick: 480,
        quantization: LegatoQuantization::Beat1,
        preserve_source_offset: true,
    };
    let valid = resolve_legato_switch(&source, &target, &valid_req, base_time_sig());
    assert!(valid.is_ok());
    if let Ok(plan) = valid {
        assert_eq!(plan.resolved_target_offset_ticks, Some(500));
        assert_eq!(plan.outcome, LegatoTargetOutcome::Continued);
    }
}

#[test]
fn test_legato_disabled_offset_inherit_resets_to_zero() {
    let source = loop_clip("src", 0, 3840, 0, 3840);
    let mut target = loop_clip("dst", 0, 1920, 0, 1920);
    target.offset_inherit_enabled = false;
    let req = LegatoSwitchRequest {
        source_clip_id: "src".to_string(),
        target_clip_id: "dst".to_string(),
        source_playhead_rel_tick: 900,
        transport_tick: 900,
        quantization: LegatoQuantization::Beat2,
        preserve_source_offset: true,
    };
    let plan = resolve_legato_switch(&source, &target, &req, base_time_sig());
    assert!(plan.is_ok());
    if let Ok(ok_plan) = plan {
        assert_eq!(ok_plan.projected_source_offset_ticks, 0);
        assert_eq!(ok_plan.resolved_target_offset_ticks, Some(0));
        assert_eq!(ok_plan.outcome, LegatoTargetOutcome::Continued);
    }
}

#[test]
fn test_validation_rejects_invalid_ranges_and_chinese_errors() {
    let bad_ts = TimeSignatureSpec {
        beats_per_bar: 0,
        ppq: 480,
    };
    let ts_err = bad_ts.validate();
    assert!(matches!(
        ts_err,
        Err(LegatoSpecError::InvalidTimebase { .. })
    ));
    if let Err(err) = ts_err {
        assert!(err.to_string().contains("每小节拍数必须大于零"));
    }

    let bad_loop = loop_clip("bad", 100, 1000, 50, 900);
    let loop_err = bad_loop.validate();
    assert!(matches!(
        loop_err,
        Err(LegatoSpecError::InvalidLoopRange { .. })
    ));
    if let Err(err) = loop_err {
        assert!(
            err.to_string()
                .contains("循环区间必须完全位于片段起止区间内")
        );
    }

    let source = loop_clip("src", 0, 1000, 0, 1000);
    let target = loop_clip("dst", 0, 1000, 0, 1000);
    let oob_req = LegatoSwitchRequest {
        source_clip_id: "src".to_string(),
        target_clip_id: "dst".to_string(),
        source_playhead_rel_tick: 1200,
        transport_tick: 0,
        quantization: LegatoQuantization::None,
        preserve_source_offset: true,
    };
    let oob_err = resolve_legato_switch(&source, &target, &oob_req, base_time_sig());
    assert!(matches!(
        oob_err,
        Err(LegatoSpecError::SourcePlayheadOutOfBounds { .. })
    ));
    if let Err(err) = oob_err {
        assert!(err.to_string().contains("相对播放头越界"));
    }
}

#[test]
fn test_catalog_register_duplicate_and_batch_switch() {
    let mut catalog = match LegatoSessionCatalog::new(base_time_sig()) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建目录失败: {err}");
            return;
        }
    };
    assert_eq!(
        catalog.register_clip(loop_clip("a", 0, 1920, 0, 1920)),
        Ok(())
    );
    assert_eq!(
        catalog.register_clip(loop_clip("b", 0, 960, 0, 960)),
        Ok(())
    );
    assert!(matches!(
        catalog.register_clip(loop_clip("a", 0, 960, 0, 960)),
        Err(LegatoSpecError::DuplicateClipId { .. })
    ));
    assert_eq!(catalog.mark_playing("a"), Ok(()));
    assert!(catalog.active_clip_ids().contains("a"));
    assert!(matches!(
        catalog.mark_playing("missing"),
        Err(LegatoSpecError::ClipNotFound { .. })
    ));
    let batch = vec![LegatoSwitchRequest {
        source_clip_id: "a".to_string(),
        target_clip_id: "b".to_string(),
        source_playhead_rel_tick: 1100,
        transport_tick: 960,
        quantization: LegatoQuantization::Beat1,
        preserve_source_offset: true,
    }];
    let results = catalog.evaluate_batch(&batch);
    assert!(results.is_ok());
    if let Ok(plans) = results {
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].resolved_target_offset_ticks, Some(140));
        assert_eq!(plans[0].outcome, LegatoTargetOutcome::WrappedInLoop);
    }
}

#[test]
fn test_source_loop_wrap_before_target_projection() {
    let source = loop_clip("src", 0, 1000, 200, 1000);
    let target = oneshot_clip("dst", 0, 900);
    let req = LegatoSwitchRequest {
        source_clip_id: "src".to_string(),
        target_clip_id: "dst".to_string(),
        source_playhead_rel_tick: 900,
        transport_tick: 300,
        quantization: LegatoQuantization::Beat1,
        preserve_source_offset: true,
    };
    let plan = resolve_legato_switch(&source, &target, &req, base_time_sig());
    assert!(plan.is_ok());
    if let Ok(ok_plan) = plan {
        assert_eq!(ok_plan.quantize_wait_ticks, 180);
        assert_eq!(ok_plan.projected_source_offset_ticks, 280);
        assert_eq!(ok_plan.resolved_target_offset_ticks, Some(280));
        assert_eq!(ok_plan.outcome, LegatoTargetOutcome::Continued);
    }
}
