use super::{
    ChannelTrimState, CoalescePolicy, SpillProtectionMode, TrimOffsetBounds, TrimWriteEvent,
    VcaSpillTrimEngine, VcaTrimSpecError,
};

fn build_engine(window_ticks: u64, min_delta_db: f64) -> VcaSpillTrimEngine {
    let bounds = TrimOffsetBounds::default();
    let policy = CoalescePolicy {
        window_ticks,
        min_delta_db,
        preserve_boundary_points: true,
        max_pending_events: 1024,
    };
    VcaSpillTrimEngine::new(bounds, policy)
        .ok()
        .into_iter()
        .next()
        .unwrap_or_else(|| loop {})
}

#[test]
fn test_bounds_and_policy_validation() {
    let bad_bounds = TrimOffsetBounds {
        min_trim_db: 6.0,
        max_trim_db: -6.0,
        ..TrimOffsetBounds::default()
    };
    assert!(matches!(
        VcaSpillTrimEngine::new(bad_bounds, CoalescePolicy::default()),
        Err(VcaTrimSpecError::InvalidTrimRange { .. })
    ));

    let bad_policy = CoalescePolicy {
        window_ticks: 0,
        ..CoalescePolicy::default()
    };
    assert!(matches!(
        VcaSpillTrimEngine::new(TrimOffsetBounds::default(), bad_policy),
        Err(VcaTrimSpecError::InvalidCoalesceWindow { window_ticks: 0 })
    ));

    let nan_state = ChannelTrimState::new("ch_1", f64::NAN, 0.0);
    assert!(matches!(
        nan_state,
        Err(VcaTrimSpecError::NonFiniteValue(_))
    ));
}

#[test]
fn test_clamp_spill_protection_and_error_messages_zh() {
    let mut engine = build_engine(240, 0.05);
    assert!(
        engine
            .create_group("vca_drums", SpillProtectionMode::Clamp, 4)
            .is_ok()
    );
    let kick = ChannelTrimState::new("kick", 4.0, 0.0);
    let snare = ChannelTrimState::new("snare", -2.0, 0.0);
    assert!(kick.is_ok() && snare.is_ok());
    if let (Ok(k), Ok(s)) = (kick, snare) {
        assert!(engine.register_channel(k).is_ok());
        assert!(engine.register_channel(s).is_ok());
    }
    assert!(engine.assign_channel_to_group("vca_drums", "kick").is_ok());
    assert!(engine.assign_channel_to_group("vca_drums", "snare").is_ok());

    let report = engine.apply_vca_trim_delta("vca_drums", 100, 4.0);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.protected_channel_count, 1);
        assert_eq!(r.effective_group_scale, 1.0);
        if let Some(kick_res) = r.channel_results.get("kick") {
            assert!(kick_res.protected);
            assert!((kick_res.applied_effective_db - 6.0).abs() < 1e-6);
            assert!((kick_res.overflow_delta_db - 2.0).abs() < 1e-6);
        } else {
            assert!(false);
        }
        if let Some(snare_res) = r.channel_results.get("snare") {
            assert!(!snare_res.protected);
            assert!((snare_res.applied_effective_db - 2.0).abs() < 1e-6);
        } else {
            assert!(false);
        }
    }

    let protected = engine.spill_protected_channels();
    assert!(protected.contains("kick"));
    assert!(!protected.contains("snare"));

    let err_msg = VcaTrimSpecError::EmptyGroupId.to_string();
    assert!(err_msg.contains("VCA 编组标识不能为空"));
}

#[test]
fn test_proportional_fold_preserves_balance() {
    let mut engine = build_engine(240, 0.05);
    assert!(
        engine
            .create_group("vca_vox", SpillProtectionMode::ProportionalFold, 4)
            .is_ok()
    );
    if let (Ok(lead), Ok(bg)) = (
        ChannelTrimState::new("vox_lead", 4.0, 0.0),
        ChannelTrimState::new("vox_bg", 0.0, 0.0),
    ) {
        assert!(engine.register_channel(lead).is_ok());
        assert!(engine.register_channel(bg).is_ok());
    }
    assert!(
        engine
            .assign_channel_to_group("vca_vox", "vox_lead")
            .is_ok()
    );
    assert!(engine.assign_channel_to_group("vca_vox", "vox_bg").is_ok());

    let report = engine.apply_vca_trim_delta("vca_vox", 50, 4.0);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!((r.effective_group_scale - 0.5).abs() < 1e-6);
        assert_eq!(r.protected_channel_count, 2);
        if let (Some(lead_r), Some(bg_r)) = (
            r.channel_results.get("vox_lead"),
            r.channel_results.get("vox_bg"),
        ) {
            assert!((lead_r.applied_effective_db - 6.0).abs() < 1e-6);
            assert!((bg_r.applied_effective_db - 2.0).abs() < 1e-6);
        } else {
            assert!(false);
        }
    }
}

#[test]
fn test_reject_mode_is_atomic() {
    let mut engine = build_engine(240, 0.05);
    assert!(
        engine
            .create_group("vca_bus", SpillProtectionMode::Reject, 4)
            .is_ok()
    );
    if let (Ok(ch1), Ok(ch2)) = (
        ChannelTrimState::new("ch1", 5.0, 0.0),
        ChannelTrimState::new("ch2", 0.0, 0.0),
    ) {
        assert!(engine.register_channel(ch1).is_ok());
        assert!(engine.register_channel(ch2).is_ok());
    }
    assert!(engine.assign_channel_to_group("vca_bus", "ch1").is_ok());
    assert!(engine.assign_channel_to_group("vca_bus", "ch2").is_ok());

    let err = engine.apply_vca_trim_delta("vca_bus", 10, 2.0);
    assert!(matches!(
        err,
        Err(VcaTrimSpecError::SpillProtectionTriggered { .. })
    ));
    if let Ok(eff2) = engine.effective_channel_db("ch2") {
        assert!((eff2 - 0.0).abs() < 1e-6);
    } else {
        assert!(false);
    }
}

#[test]
fn test_coalesce_writeback_merges_and_filters_deadzone() {
    let mut engine = build_engine(100, 0.2);
    assert!(
        engine
            .record_channel_trim_event(TrimWriteEvent {
                tick: 100,
                channel_id: "ch_a".to_string(),
                delta_db: 0.5,
                source_group_id: Some("g1".to_string()),
            })
            .is_ok()
    );
    assert!(
        engine
            .record_channel_trim_event(TrimWriteEvent {
                tick: 150,
                channel_id: "ch_a".to_string(),
                delta_db: 0.7,
                source_group_id: Some("g1".to_string()),
            })
            .is_ok()
    );
    assert!(
        engine
            .record_channel_trim_event(TrimWriteEvent {
                tick: 300,
                channel_id: "ch_a".to_string(),
                delta_db: 0.05,
                source_group_id: Some("g1".to_string()),
            })
            .is_ok()
    );
    assert!(
        engine
            .record_channel_trim_event(TrimWriteEvent {
                tick: 500,
                channel_id: "ch_a".to_string(),
                delta_db: 0.4,
                source_group_id: Some("g1".to_string()),
            })
            .is_ok()
    );

    let flushed = engine.flush_coalesced_writeback();
    if let Some(points) = flushed.get("ch_a") {
        assert_eq!(points.len(), 2);
        assert_eq!(points[0].start_tick, 100);
        assert_eq!(points[0].end_tick, 150);
        assert_eq!(points[0].source_count, 2);
        assert!((points[0].accumulated_delta_db - 1.2).abs() < 1e-6);
        assert!(points[0].preserved_boundary);
        assert_eq!(points[1].start_tick, 500);
        assert!(points[1].preserved_boundary);
    } else {
        assert!(false);
    }
}

#[test]
fn test_timestamp_regression_and_duplicate_assignment() {
    let mut engine = build_engine(240, 0.05);
    assert!(
        engine
            .create_group("g1", SpillProtectionMode::Clamp, 1)
            .is_ok()
    );
    assert!(
        engine
            .create_group("g2", SpillProtectionMode::Clamp, 2)
            .is_ok()
    );
    if let (Ok(c1), Ok(c2)) = (
        ChannelTrimState::new("c1", 0.0, 0.0),
        ChannelTrimState::new("c2", 0.0, 0.0),
    ) {
        assert!(engine.register_channel(c1).is_ok());
        assert!(engine.register_channel(c2).is_ok());
    }
    assert!(engine.assign_channel_to_group("g1", "c1").is_ok());
    assert!(matches!(
        engine.assign_channel_to_group("g1", "c2"),
        Err(VcaTrimSpecError::MemberLimitExceeded { .. })
    ));
    assert!(matches!(
        engine.assign_channel_to_group("g2", "c1"),
        Err(VcaTrimSpecError::ChannelAlreadyAssigned { .. })
    ));

    assert!(engine.apply_vca_trim_delta("g1", 200, 1.0).is_ok());
    assert!(matches!(
        engine.apply_vca_trim_delta("g1", 100, 1.0),
        Err(VcaTrimSpecError::TimestampRegression {
            previous_tick: 200,
            current_tick: 100
        })
    ));
}
