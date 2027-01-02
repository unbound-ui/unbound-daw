use super::{
    BusRouteSpec, ChannelCueState, CuePreviewEngine, CuePreviewError, CueRouteMode, CueSourceKind,
    MonitorVolumeConfig, OutputPortPair, SoloMutexPolicy, db_to_linear, evaluate_monitor_gains,
    plan_volume_ramp_samples,
};

fn sample_bus(bus_id: u16, left: u16, right: u16, mode: CueRouteMode) -> BusRouteSpec {
    BusRouteSpec {
        bus_id,
        label: format!("耳机母线-{bus_id}"),
        output_ports: OutputPortPair { left, right },
        route_mode: mode,
        blend_ratio: 0.5,
        split_swap_lr: false,
        isolate_from_master: true,
        sample_rate_hz: 48_000,
    }
}

fn sample_channel(id: u32, group: u16, kind: CueSourceKind) -> ChannelCueState {
    ChannelCueState {
        channel_id: id,
        label: format!("通道-{id}"),
        source_kind: kind,
        mutex_group: group,
        cue_active: false,
        solo_safe: false,
        trim_db: 0.0,
        locked: false,
    }
}

#[test]
fn output_port_pair_rejects_identical_and_detects_overlap() {
    let err = OutputPortPair::new(3, 3);
    assert!(matches!(err, Err(CuePreviewError::InvalidPortPair { .. })));
    let a = OutputPortPair { left: 1, right: 2 };
    let b = OutputPortPair { left: 2, right: 3 };
    let c = OutputPortPair { left: 3, right: 4 };
    assert!(a.overlaps(b));
    assert!(!a.overlaps(c));
}

#[test]
fn engine_rejects_headphone_bus_overlapping_master_output() {
    let main_pair = OutputPortPair { left: 1, right: 2 };
    let conflicting = sample_bus(1, 2, 4, CueRouteMode::CueOnly);
    let err = CuePreviewEngine::new(main_pair, conflicting, MonitorVolumeConfig::default());
    assert!(matches!(
        err,
        Err(CuePreviewError::PortConflictWithMaster { bus_id: 1, .. })
    ));
}

#[test]
fn monitor_gains_respect_mute_dim_and_ceiling() {
    let bus = sample_bus(1, 3, 4, CueRouteMode::CueOnly);
    let mut vol = MonitorVolumeConfig {
        cue_level_db: 6.0,
        master_monitor_db: -6.0,
        dim_attenuation_db: -18.0,
        safety_ceiling_db: 0.0,
        dim_active: false,
        mono_fold: false,
        headphone_mute: false,
        ramp_ms: 10.0,
    };
    let clamped = evaluate_monitor_gains(&bus, &vol);
    let Ok(frame) = clamped else {
        assert!(false, "预期增益计算成功");
        return;
    };
    assert!(frame.limited_by_ceiling);
    assert!((frame.cue_left - 1.0).abs() < 1e-4);
    assert_eq!(frame.master_left, 0.0);
    assert_eq!(frame.ramp_samples, 480);

    vol.dim_active = true;
    let Ok(dim_frame) = evaluate_monitor_gains(&bus, &vol) else {
        assert!(false, "预期衰减增益计算成功");
        return;
    };
    assert!(!dim_frame.limited_by_ceiling);
    let Ok(expected) = db_to_linear(-12.0) else {
        assert!(false, "预期分贝转换成功");
        return;
    };
    assert!((dim_frame.cue_left - expected).abs() < 1e-4);

    vol.headphone_mute = true;
    let Ok(muted) = evaluate_monitor_gains(&bus, &vol) else {
        assert!(false, "预期静音增益计算成功");
        return;
    };
    assert_eq!(muted.cue_left, 0.0);
    assert_eq!(muted.cue_right, 0.0);
}

#[test]
fn blend_mix_and_split_mono_route_modes() {
    let mut bus = sample_bus(1, 3, 4, CueRouteMode::BlendMix);
    bus.blend_ratio = 0.5;
    let vol = MonitorVolumeConfig {
        cue_level_db: 0.0,
        master_monitor_db: 0.0,
        safety_ceiling_db: 0.0,
        ..MonitorVolumeConfig::default()
    };
    let Ok(blend) = evaluate_monitor_gains(&bus, &vol) else {
        assert!(false, "预期混听计算成功");
        return;
    };
    let power = blend.cue_left * blend.cue_left + blend.master_left * blend.master_left;
    assert!((power - 1.0).abs() < 1e-4);

    bus.route_mode = CueRouteMode::SplitMono;
    bus.split_swap_lr = false;
    let Ok(split) = evaluate_monitor_gains(&bus, &vol) else {
        assert!(false, "预期左右分声道计算成功");
        return;
    };
    assert!((split.cue_left - 1.0).abs() < 1e-4);
    assert_eq!(split.cue_right, 0.0);
    assert_eq!(split.master_left, 0.0);
    assert!((split.master_right - 1.0).abs() < 1e-4);

    bus.split_swap_lr = true;
    let Ok(swapped) = evaluate_monitor_gains(&bus, &vol) else {
        assert!(false, "预期交换分声道计算成功");
        return;
    };
    assert_eq!(swapped.cue_left, 0.0);
    assert!((swapped.cue_right - 1.0).abs() < 1e-4);
    assert!((swapped.master_left - 1.0).abs() < 1e-4);
    assert_eq!(swapped.master_right, 0.0);
}

#[test]
fn exclusive_single_mutex_preserves_solo_safe_channel() {
    let Ok(mut engine) = CuePreviewEngine::new(
        OutputPortPair { left: 1, right: 2 },
        sample_bus(1, 3, 4, CueRouteMode::CueOnly),
        MonitorVolumeConfig::default(),
    ) else {
        assert!(false, "预期引擎初始化成功");
        return;
    };
    let mut click = sample_channel(10, 1, CueSourceKind::MetronomeClick);
    click.solo_safe = true;
    assert!(engine.register_channel(click).is_ok());
    assert!(
        engine
            .register_channel(sample_channel(1, 1, CueSourceKind::TrackPreFader))
            .is_ok()
    );
    assert!(
        engine
            .register_channel(sample_channel(2, 1, CueSourceKind::ClipPreview))
            .is_ok()
    );

    assert!(engine.set_channel_cue(10, true).is_ok());
    assert!(engine.set_channel_cue(1, true).is_ok());
    let Ok(ev) = engine.set_channel_cue(2, true) else {
        assert!(false, "预期互斥切换成功");
        return;
    };
    assert_eq!(ev.cleared_channels, vec![1]);
    let active = engine.active_cue_channels();
    assert!(active.contains(&10));
    assert!(active.contains(&2));
    assert!(!active.contains(&1));
}

#[test]
fn group_exclusive_mutex_only_clears_same_group() {
    let Ok(mut engine) = CuePreviewEngine::new(
        OutputPortPair { left: 1, right: 2 },
        sample_bus(1, 3, 4, CueRouteMode::CueOnly),
        MonitorVolumeConfig::default(),
    ) else {
        assert!(false, "预期引擎初始化成功");
        return;
    };
    assert!(
        engine
            .set_solo_policy(SoloMutexPolicy::GroupExclusive)
            .is_ok()
    );
    assert!(
        engine
            .register_channel(sample_channel(1, 1, CueSourceKind::TrackPreFader))
            .is_ok()
    );
    assert!(
        engine
            .register_channel(sample_channel(2, 1, CueSourceKind::TrackPostFader))
            .is_ok()
    );
    assert!(
        engine
            .register_channel(sample_channel(3, 2, CueSourceKind::ReturnAux))
            .is_ok()
    );

    assert!(engine.set_channel_cue(1, true).is_ok());
    assert!(engine.set_channel_cue(3, true).is_ok());
    let Ok(ev) = engine.set_channel_cue(2, true) else {
        assert!(false, "预期同组互斥切换成功");
        return;
    };
    assert_eq!(ev.cleared_channels, vec![1]);
    let active = engine.active_cue_channels();
    assert!(active.contains(&2));
    assert!(active.contains(&3));
    assert!(!active.contains(&1));
}

#[test]
fn foh_solo_lock_blocks_additive_multi_and_locked_channel_guard() {
    let Ok(mut engine) = CuePreviewEngine::new(
        OutputPortPair { left: 1, right: 2 },
        sample_bus(1, 3, 4, CueRouteMode::CueOnly),
        MonitorVolumeConfig::default(),
    ) else {
        assert!(false, "预期引擎初始化成功");
        return;
    };
    let err = engine.set_solo_policy(SoloMutexPolicy::AdditiveMulti);
    assert!(matches!(
        err,
        Err(CuePreviewError::FohSoloLockViolation { .. })
    ));

    engine.set_foh_solo_lock(false);
    assert!(
        engine
            .set_solo_policy(SoloMutexPolicy::AdditiveMulti)
            .is_ok()
    );
    engine.set_foh_solo_lock(true);
    assert_eq!(
        engine.summary().solo_policy,
        SoloMutexPolicy::SoloInPlaceLocked
    );

    assert!(
        engine
            .register_channel(sample_channel(5, 1, CueSourceKind::TalkbackMic))
            .is_ok()
    );
    assert!(engine.set_channel_locked(5, true).is_ok());
    assert!(matches!(
        engine.set_channel_cue(5, true),
        Err(CuePreviewError::ChannelLocked { channel_id: 5 })
    ));
}

#[test]
fn bus_switching_summary_fingerprint_and_ramp_validation() {
    let Ok(mut engine) = CuePreviewEngine::new(
        OutputPortPair { left: 1, right: 2 },
        sample_bus(1, 3, 4, CueRouteMode::CueOnly),
        MonitorVolumeConfig::default(),
    ) else {
        assert!(false, "预期引擎初始化成功");
        return;
    };
    let fp1 = engine.state_fingerprint();
    let bus2 = sample_bus(2, 5, 6, CueRouteMode::MasterOnly);
    assert!(engine.register_bus(bus2).is_ok());
    assert!(engine.select_active_bus(2).is_ok());
    let fp2 = engine.state_fingerprint();
    assert_ne!(fp1, fp2);

    let summary = engine.summary();
    assert_eq!(summary.active_bus_id, 2);
    assert_eq!(summary.bus_count, 2);
    assert_eq!(summary.route_mode, CueRouteMode::MasterOnly);

    assert!(matches!(
        plan_volume_ramp_samples(22_050, 8.0),
        Err(CuePreviewError::UnsupportedSampleRate {
            sample_rate_hz: 22_050
        })
    ));
    assert!(matches!(
        plan_volume_ramp_samples(48_000, f32::NAN),
        Err(CuePreviewError::OutOfRange { .. })
    ));
    assert_eq!(CueSourceKind::TalkbackMic.label_zh(), "对讲话筒");
    assert!(
        CuePreviewError::BusNotFound { bus_id: 9 }
            .to_string()
            .contains("未找到指定耳机母线")
    );
}
