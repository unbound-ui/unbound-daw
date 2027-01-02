use super::{
    DynamicObjectSpec, ObjectPriority, SpatialAudioFormat, SpatialAudioObjectPool,
    SpatialPoolConfig, SpatialPoolError, SpatialPosition, StaticBedChannel, StaticBedLayout,
};

fn build_config(
    format: SpatialAudioFormat,
    layout: StaticBedLayout,
    max_dynamic_objects: u32,
    reserved_critical_slots: u32,
    allow_priority_stealing: bool,
) -> SpatialPoolConfig {
    SpatialPoolConfig {
        format,
        static_bed_mask: layout.bed_mask(),
        max_dynamic_objects,
        reserved_critical_slots,
        allow_priority_stealing,
        sample_rate_hz: 48_000,
        max_frame_count: 480,
    }
}

#[test]
fn format_limits_and_height_support() {
    assert_eq!(
        SpatialAudioFormat::WindowsSonicForHeadphones.max_static_bed_channels(),
        8
    );
    assert!(!SpatialAudioFormat::WindowsSonicForHeadphones.supports_height_bed());
    assert!(SpatialAudioFormat::DolbyAtmosForHeadphones.supports_height_bed());
    assert_eq!(
        SpatialAudioFormat::StereoFallback.default_dynamic_object_limit(),
        0
    );
    assert_eq!(StaticBedLayout::Surround714.channel_count(), 12);
    assert_eq!(StaticBedLayout::Surround71.channel_count(), 8);
}

#[test]
fn config_validation_rejects_invalid_inputs() {
    let mut bad_rate = SpatialPoolConfig::from_layout(
        SpatialAudioFormat::WindowsSonicForHeadphones,
        StaticBedLayout::Surround71,
    );
    bad_rate.sample_rate_hz = 32_000;
    assert_eq!(
        bad_rate.validate(),
        Err(SpatialPoolError::InvalidSampleRate(32_000))
    );

    let mut bad_frames = SpatialPoolConfig::from_layout(
        SpatialAudioFormat::WindowsSonicForHeadphones,
        StaticBedLayout::Surround71,
    );
    bad_frames.max_frame_count = 16;
    assert_eq!(
        bad_frames.validate(),
        Err(SpatialPoolError::InvalidFrameCount(16))
    );

    let mut bad_mask = SpatialPoolConfig::from_layout(
        SpatialAudioFormat::WindowsSonicForHeadphones,
        StaticBedLayout::Stereo,
    );
    bad_mask.static_bed_mask |= 0x8000_0000;
    assert_eq!(
        bad_mask.validate(),
        Err(SpatialPoolError::UnknownStaticBedBit(0x8000_0000))
    );

    let height_on_sonic = SpatialPoolConfig::from_layout(
        SpatialAudioFormat::WindowsSonicForHeadphones,
        StaticBedLayout::Surround714,
    );
    assert_eq!(
        height_on_sonic.validate(),
        Err(SpatialPoolError::FormatDoesNotSupportHeightBed(
            SpatialAudioFormat::WindowsSonicForHeadphones
        ))
    );

    let mut bad_dyn = SpatialPoolConfig::from_layout(
        SpatialAudioFormat::DtsHeadphoneX,
        StaticBedLayout::Surround71,
    );
    bad_dyn.max_dynamic_objects = 96;
    assert_eq!(
        bad_dyn.validate(),
        Err(SpatialPoolError::DynamicObjectLimitExceeded {
            requested: 96,
            max_allowed: 64
        })
    );

    let mut bad_reserve = SpatialPoolConfig::from_layout(
        SpatialAudioFormat::DtsHeadphoneX,
        StaticBedLayout::Surround71,
    );
    bad_reserve.max_dynamic_objects = 4;
    bad_reserve.reserved_critical_slots = 5;
    assert_eq!(
        bad_reserve.validate(),
        Err(SpatialPoolError::ReservedSlotsExceedLimit {
            reserved: 5,
            max_dynamic: 4
        })
    );
}

#[test]
fn allocate_release_and_snapshot_accounting() {
    let config = build_config(
        SpatialAudioFormat::DolbyAtmosForHeadphones,
        StaticBedLayout::Surround714,
        4,
        1,
        true,
    );
    let pool_result = SpatialAudioObjectPool::new(config);
    assert!(pool_result.is_ok());
    let mut pool = match pool_result {
        Ok(value) => value,
        Err(_) => return,
    };

    assert_eq!(pool.total_channel_budget(), 16);
    assert_eq!(pool.static_bed_channels().len(), 12);

    let first = pool.allocate_dynamic(DynamicObjectSpec::new(
        10,
        "主唱".to_string(),
        ObjectPriority::Normal,
    ));
    assert!(first.is_ok());
    let second = pool.allocate_dynamic(DynamicObjectSpec::new(
        11,
        "鼓组".to_string(),
        ObjectPriority::High,
    ));
    assert!(second.is_ok());

    let dup = pool.allocate_dynamic(DynamicObjectSpec::new(
        10,
        "重复对象".to_string(),
        ObjectPriority::Normal,
    ));
    assert_eq!(dup, Err(SpatialPoolError::DuplicateObjectId(10)));

    let snap = pool.snapshot();
    assert_eq!(snap.active_dynamic_objects, 2);
    assert_eq!(snap.available_dynamic_slots, 2);
    assert_eq!(snap.static_bed_channels, 12);
    assert_eq!(
        snap.active_by_priority.get(&ObjectPriority::Normal),
        Some(&1)
    );
    assert_eq!(snap.active_by_priority.get(&ObjectPriority::High), Some(&1));
    assert_eq!(pool.active_total_objects(), 14);

    let released = pool.release_dynamic(10);
    assert!(released.is_ok());
    assert_eq!(pool.slot_of(10), None);
    assert_eq!(pool.snapshot().available_dynamic_slots, 3);
    assert_eq!(
        pool.release_dynamic(999),
        Err(SpatialPoolError::ObjectNotFound(999))
    );
}

#[test]
fn reserved_critical_slots_and_priority_stealing() {
    let config = build_config(
        SpatialAudioFormat::WindowsSonicForHeadphones,
        StaticBedLayout::Surround71,
        3,
        1,
        true,
    );
    let mut pool = match SpatialAudioObjectPool::new(config) {
        Ok(value) => value,
        Err(_) => return,
    };

    assert!(
        pool.allocate_dynamic(DynamicObjectSpec::new(
            1,
            "环境风声".to_string(),
            ObjectPriority::Ambient,
        ))
        .is_ok()
    );
    assert!(
        pool.allocate_dynamic(DynamicObjectSpec::new(
            2,
            "脚步声".to_string(),
            ObjectPriority::Low,
        ))
        .is_ok()
    );

    let blocked_normal = pool.allocate_dynamic(DynamicObjectSpec::new(
        3,
        "对话".to_string(),
        ObjectPriority::Normal,
    ));
    assert!(blocked_normal.is_ok());
    let outcome = match blocked_normal {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(outcome.evicted_id, Some(1));
    assert_eq!(pool.get_dynamic(1), None);
    assert_eq!(pool.snapshot().total_evictions, 1);

    let blocked_ambient = pool.allocate_dynamic(DynamicObjectSpec::new(
        4,
        "远景噪声".to_string(),
        ObjectPriority::Ambient,
    ));
    assert_eq!(
        blocked_ambient,
        Err(SpatialPoolError::ReservedSlotProtected {
            requested_id: 4,
            priority: ObjectPriority::Ambient
        })
    );

    let critical_ok = pool.allocate_dynamic(DynamicObjectSpec::new(
        5,
        "告警提示音".to_string(),
        ObjectPriority::Critical,
    ));
    assert!(critical_ok.is_ok());
    let critical_outcome = match critical_ok {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(critical_outcome.evicted_id, None);
    assert_eq!(pool.snapshot().available_dynamic_slots, 0);
}

#[test]
fn stealing_disabled_exhausts_pool() {
    let config = build_config(
        SpatialAudioFormat::WindowsSonicForHeadphones,
        StaticBedLayout::Stereo,
        1,
        0,
        false,
    );
    let mut pool = match SpatialAudioObjectPool::new(config) {
        Ok(value) => value,
        Err(_) => return,
    };

    assert!(
        pool.allocate_dynamic(DynamicObjectSpec::new(
            1,
            "背景床".to_string(),
            ObjectPriority::Ambient,
        ))
        .is_ok()
    );
    let exhausted = pool.allocate_dynamic(DynamicObjectSpec::new(
        2,
        "关键语音".to_string(),
        ObjectPriority::Critical,
    ));
    assert_eq!(
        exhausted,
        Err(SpatialPoolError::PoolExhausted {
            requested_id: 2,
            active_count: 1,
            max_dynamic: 1
        })
    );
}

#[test]
fn updates_and_spec_validation() {
    let config = build_config(
        SpatialAudioFormat::DolbyAtmosForHomeTheater,
        StaticBedLayout::Surround51,
        4,
        0,
        true,
    );
    let mut pool = match SpatialAudioObjectPool::new(config) {
        Ok(value) => value,
        Err(_) => return,
    };

    assert_eq!(
        pool.allocate_dynamic(DynamicObjectSpec::new(
            1,
            "   ".to_string(),
            ObjectPriority::Normal,
        )),
        Err(SpatialPoolError::InvalidLabel(1))
    );

    let mut bad_pos = DynamicObjectSpec::new(2, "飞行物".to_string(), ObjectPriority::High);
    bad_pos.position = SpatialPosition {
        x: f32::NAN,
        y: 0.0,
        z: 1.0,
    };
    assert_eq!(
        pool.allocate_dynamic(bad_pos),
        Err(SpatialPoolError::InvalidPosition(2))
    );

    let mut bad_gain = DynamicObjectSpec::new(3, "爆音".to_string(), ObjectPriority::High);
    bad_gain.gain = 2.5;
    assert_eq!(
        pool.allocate_dynamic(bad_gain),
        Err(SpatialPoolError::InvalidGain(3))
    );

    assert!(
        pool.allocate_dynamic(DynamicObjectSpec::new(
            7,
            "雨滴".to_string(),
            ObjectPriority::Low,
        ))
        .is_ok()
    );
    assert!(
        pool.update_position(
            7,
            SpatialPosition {
                x: -0.5,
                y: 0.8,
                z: 0.2
            }
        )
        .is_ok()
    );
    assert!(pool.update_gain(7, 0.75).is_ok());
    assert!(pool.update_priority(7, ObjectPriority::High).is_ok());
    assert!(pool.set_active(7, false).is_ok());

    let stored = match pool.get_dynamic(7) {
        Some(value) => value,
        None => return,
    };
    assert_eq!(stored.priority, ObjectPriority::High);
    assert!(!stored.active);
    assert!((stored.gain - 0.75).abs() < 1e-6);
}

#[test]
fn reconfigure_shrink_evicts_lowest_priority_first() {
    let config = build_config(
        SpatialAudioFormat::DolbyAtmosForHeadphones,
        StaticBedLayout::Surround714,
        4,
        0,
        true,
    );
    let mut pool = match SpatialAudioObjectPool::new(config) {
        Ok(value) => value,
        Err(_) => return,
    };

    assert!(
        pool.allocate_dynamic(DynamicObjectSpec::new(
            1,
            "关键".to_string(),
            ObjectPriority::Critical,
        ))
        .is_ok()
    );
    assert!(
        pool.allocate_dynamic(DynamicObjectSpec::new(
            2,
            "环境一".to_string(),
            ObjectPriority::Ambient,
        ))
        .is_ok()
    );
    assert!(
        pool.allocate_dynamic(DynamicObjectSpec::new(
            3,
            "环境二".to_string(),
            ObjectPriority::Ambient,
        ))
        .is_ok()
    );
    assert!(
        pool.allocate_dynamic(DynamicObjectSpec::new(
            4,
            "高优".to_string(),
            ObjectPriority::High,
        ))
        .is_ok()
    );

    let smaller = build_config(
        SpatialAudioFormat::DolbyAtmosForHeadphones,
        StaticBedLayout::Surround71,
        2,
        0,
        true,
    );
    let evicted = match pool.reconfigure(smaller) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(evicted, vec![2, 3]);
    let ids = pool.active_object_ids();
    assert!(ids.contains(&1));
    assert!(ids.contains(&4));
    assert_eq!(pool.snapshot().max_dynamic_objects, 2);
    assert_eq!(pool.snapshot().available_dynamic_slots, 0);

    for id in [1_u32, 4_u32] {
        let slot = pool.slot_of(id);
        assert!(matches!(slot, Some(0) | Some(1)));
    }
    assert!(StaticBedChannel::TopFrontLeft.is_height_channel());
    assert!(pool.snapshot().format.display_name().contains("Atmos"));
    pool.clear_dynamic();
    assert_eq!(pool.snapshot().active_dynamic_objects, 0);
}
