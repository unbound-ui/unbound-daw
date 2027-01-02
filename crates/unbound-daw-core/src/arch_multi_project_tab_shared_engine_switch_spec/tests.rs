use super::{
    AudioDeviceProfile, BufferSizeFrames, EngineEpoch, EngineResourceBudget, EngineRoutingMode,
    MultiProjectTabCoordinator, ProjectResourceFootprint, ProjectTabId, SampleRateHz,
    SuspensionPolicy, SwitchStage, SwitchTrigger, TabEngineError, TabEngineSwitchConfig,
    TabLifecycleState, TabPriority, TransportSnapshot, compute_drain_gain_db,
};

fn build_studio_coordinator() -> Result<MultiProjectTabCoordinator, TabEngineError> {
    let config = TabEngineSwitchConfig::default_studio()?;
    let sr = SampleRateHz::new(48_000)?;
    let buf = BufferSizeFrames::new(256)?;
    let profile = AudioDeviceProfile::new(sr, buf, 2, 2, false)?;
    MultiProjectTabCoordinator::new(config, profile)
}

fn open_ready_tab(
    coord: &mut MultiProjectTabCoordinator,
    title: &str,
    uri: &str,
    memory_mb: u32,
    cpu_pct: u32,
    sr_hz: u32,
    buf_frames: u32,
    priority: TabPriority,
) -> Result<ProjectTabId, TabEngineError> {
    let footprint = ProjectResourceFootprint::new(16, 6, memory_mb, cpu_pct, 90, false)?;
    let sr = SampleRateHz::new(sr_hz)?;
    let buf = BufferSizeFrames::new(buf_frames)?;
    let id = coord.open_tab(title, uri, footprint, sr, buf, priority)?;
    coord.mark_tab_ready(id)?;
    Ok(id)
}

#[test]
fn identifier_and_audio_profile_validation() -> Result<(), TabEngineError> {
    assert!(ProjectTabId::new(0).is_err());
    let tab_id = ProjectTabId::new(42)?;
    assert_eq!(tab_id.get(), 42);
    assert_eq!(tab_id.to_string(), "42");

    let epoch = EngineEpoch::initial();
    assert_eq!(epoch.get(), 1);
    assert_eq!(epoch.next().get(), 2);

    assert!(SampleRateHz::new(1_000).is_err());
    assert!(SampleRateHz::new(768_000).is_err());
    let sr = SampleRateHz::new(96_000)?;
    assert_eq!(sr.get(), 96_000);
    assert_eq!(sr.to_string(), "96000 Hz");

    assert!(BufferSizeFrames::new(8).is_err());
    assert!(BufferSizeFrames::new(300).is_err());
    assert!(BufferSizeFrames::new(32_768).is_err());
    let buf = BufferSizeFrames::new(512)?;
    assert_eq!(buf.get(), 512);
    assert_eq!(buf.to_string(), "512 帧");

    assert!(AudioDeviceProfile::new(sr, buf, 0, 2, false).is_err());
    assert!(AudioDeviceProfile::new(sr, buf, 2, 200, false).is_err());
    let profile = AudioDeviceProfile::new(sr, buf, 8, 4, true)?;
    assert!(profile.latency_ms_estimate() > 5.0);
    assert!(profile.latency_ms_estimate() < 6.0);

    let err = TabEngineError::InvalidSampleRate { hz: 1234 };
    assert!(err.to_string().contains("采样率"));
    let err2 = TabEngineError::NoPendingSwitch;
    assert!(err2.to_string().contains("切换事务"));
    Ok(())
}

#[test]
fn budget_and_config_validation_reject_invalid_values() -> Result<(), TabEngineError> {
    let mut bad_budget = EngineResourceBudget::default_desktop();
    bad_budget.max_open_tabs = 0;
    assert!(bad_budget.validate().is_err());

    let mut bad_warm = EngineResourceBudget::default_desktop();
    bad_warm.max_warm_dsp_tabs = bad_warm.max_open_tabs + 1;
    assert!(bad_warm.validate().is_err());

    let mut bad_mem = EngineResourceBudget::default_desktop();
    bad_mem.max_total_memory_mb = 128;
    assert!(bad_mem.validate().is_err());

    let mut bad_cpu = EngineResourceBudget::default_desktop();
    bad_cpu.max_active_cpu_percent = 101;
    assert!(bad_cpu.validate().is_err());

    let mut bad_fade = EngineResourceBudget::default_desktop();
    bad_fade.tail_fade_ms = bad_fade.drain_timeout_ms + 10;
    assert!(bad_fade.validate().is_err());

    let mut cfg = TabEngineSwitchConfig::default_studio()?;
    cfg.allowed_sample_rates.clear();
    assert!(cfg.validate().is_err());

    let mut cfg2 = TabEngineSwitchConfig::default_studio()?;
    cfg2.max_switch_history = 0;
    assert!(cfg2.validate().is_err());

    assert!(ProjectResourceFootprint::new(4, 2, 100, 120, 10, false).is_err());
    assert!(TransportSnapshot::validated(0, false, false, f64::NAN).is_err());
    assert!(TransportSnapshot::validated(0, false, false, 5.0).is_err());
    assert!(TransportSnapshot::validated(0, false, false, 1200.0).is_err());
    let snap = TransportSnapshot::validated(4_096, true, true, 128.0)?;
    assert_eq!(snap.playhead_frame, 4_096);
    assert!(snap.playing);
    Ok(())
}

#[test]
fn open_tabs_duplicate_uri_and_reorder() -> Result<(), TabEngineError> {
    let mut coord = build_studio_coordinator()?;
    assert!(
        coord
            .open_tab(
                "   ",
                "project:a.udaw",
                ProjectResourceFootprint::lightweight_stereo(),
                SampleRateHz::new(48_000)?,
                BufferSizeFrames::new(256)?,
                TabPriority::RecentWarm,
            )
            .is_err()
    );

    let t1 = open_ready_tab(
        &mut coord,
        "主歌编曲",
        "project:projects/verse.udaw",
        512,
        20,
        48_000,
        256,
        TabPriority::Foreground,
    )?;
    let t2 = open_ready_tab(
        &mut coord,
        "副歌混音",
        "project:projects/chorus.udaw",
        640,
        25,
        48_000,
        256,
        TabPriority::RecentWarm,
    )?;
    let t3 = open_ready_tab(
        &mut coord,
        "母带工程",
        "project:projects/master.udaw",
        768,
        30,
        96_000,
        512,
        TabPriority::PinnedKeepWarm,
    )?;

    assert_eq!(coord.open_tab_count(), 3);
    assert_eq!(
        coord.tab(t1).map(|r| r.priority),
        Some(TabPriority::RecentWarm)
    );
    assert_eq!(coord.tab(t3).map(|r| r.needs_device_reconfig), Some(true));

    let dup = coord.open_tab(
        "重复工程",
        "project:projects/verse.udaw",
        ProjectResourceFootprint::lightweight_stereo(),
        SampleRateHz::new(48_000)?,
        BufferSizeFrames::new(256)?,
        TabPriority::IdleCold,
    );
    assert!(matches!(
        dup,
        Err(TabEngineError::DuplicateProjectUri { .. })
    ));

    assert!(coord.reorder_tab(t3, 3).is_err());
    coord.reorder_tab(t3, 0)?;
    assert_eq!(coord.tab_order(), &[t3, t1, t2]);
    Ok(())
}

#[test]
fn drain_curve_is_monotonic_and_bounded() {
    let start = compute_drain_gain_db(0, 100);
    let mid = compute_drain_gain_db(50, 100);
    let near_end = compute_drain_gain_db(95, 100);
    let done = compute_drain_gain_db(100, 100);
    let zero_dur = compute_drain_gain_db(0, 0);

    assert_eq!(start, 0.0);
    assert!(mid < start);
    assert!(near_end < mid);
    assert!(done <= near_end);
    assert_eq!(done, -120.0);
    assert_eq!(zero_dur, -120.0);
}

#[test]
fn switch_lifecycle_drain_commit_and_cancel() -> Result<(), TabEngineError> {
    let mut coord = build_studio_coordinator()?;
    let t1 = open_ready_tab(
        &mut coord,
        "工程一",
        "project:p1.udaw",
        512,
        20,
        48_000,
        256,
        TabPriority::RecentWarm,
    )?;
    let t2 = open_ready_tab(
        &mut coord,
        "工程二",
        "project:p2.udaw",
        512,
        22,
        48_000,
        256,
        TabPriority::RecentWarm,
    )?;

    let plan1 = coord.request_switch(t1, SwitchTrigger::UserClickTab)?;
    assert_eq!(plan1.from_tab, None);
    assert_eq!(plan1.to_tab, t1);
    assert_eq!(coord.active_tab(), Some(t1));
    assert_eq!(
        coord.tab(t1).map(|r| r.state),
        Some(TabLifecycleState::Active)
    );
    assert_eq!(coord.tab(t1).map(|r| r.gain_attenuation_db), Some(0.0));

    coord.update_tab_transport(t1, TransportSnapshot::validated(1024, true, false, 120.0)?)?;
    assert!(
        coord
            .request_switch(t1, SwitchTrigger::KeyboardShortcut)
            .is_err()
    );

    let plan2 = coord.request_switch(t2, SwitchTrigger::KeyboardShortcut)?;
    assert_eq!(plan2.from_tab, Some(t1));
    assert!(plan2.drain_duration_ms > 0);
    assert_eq!(
        coord.tab(t1).map(|r| r.state),
        Some(TabLifecycleState::Draining)
    );
    assert!(coord.pending_switch().is_some());
    assert!(matches!(
        coord.request_switch(t2, SwitchTrigger::ApiSwitchRequest),
        Err(TabEngineError::SwitchAlreadyPending { .. })
    ));

    coord.cancel_pending_switch()?;
    assert!(coord.pending_switch().is_none());
    assert_eq!(coord.active_tab(), Some(t1));
    assert_eq!(
        coord.tab(t1).map(|r| r.state),
        Some(TabLifecycleState::Active)
    );
    assert_eq!(coord.tab(t1).map(|r| r.transport.playing), Some(true));

    let plan3 = coord.request_switch(t2, SwitchTrigger::UserClickTab)?;
    let mid_stage = coord.advance_drain_tick(plan3.drain_duration_ms / 2)?;
    assert_eq!(mid_stage, SwitchStage::DrainingOutgoing);
    let final_stage = coord.advance_drain_tick(plan3.drain_duration_ms)?;
    assert_eq!(final_stage, SwitchStage::Committed);

    assert_eq!(coord.active_tab(), Some(t2));
    assert_eq!(
        coord.tab(t1).map(|r| r.state),
        Some(TabLifecycleState::SuspendedMuted)
    );
    assert_eq!(coord.tab(t1).map(|r| r.dsp_frozen), Some(true));
    assert_eq!(coord.tab(t1).map(|r| r.transport.playing), Some(false));
    assert_eq!(coord.tab(t1).map(|r| r.gain_attenuation_db), Some(-120.0));
    assert_eq!(coord.switch_history().len(), 2);
    Ok(())
}

#[test]
fn background_policies_and_exclusive_hardware_conflict() -> Result<(), TabEngineError> {
    let mut coord = build_studio_coordinator()?;
    let fp1 = ProjectResourceFootprint::new(10, 4, 512, 20, 60, false)?;
    let fp2 = ProjectResourceFootprint::new(10, 4, 512, 20, 60, false)?;
    let fp3 = ProjectResourceFootprint::new(12, 5, 512, 20, 60, true)?;
    let sr = SampleRateHz::new(48_000)?;
    let buf = BufferSizeFrames::new(256)?;

    let t1 = coord.open_tab(
        "播放页",
        "project:bg1.udaw",
        fp1,
        sr,
        buf,
        TabPriority::RecentWarm,
    )?;
    let t2 = coord.open_tab(
        "计量页",
        "project:bg2.udaw",
        fp2,
        sr,
        buf,
        TabPriority::RecentWarm,
    )?;
    let t3 = coord.open_tab(
        "独占页",
        "project:bg3.udaw",
        fp3,
        sr,
        buf,
        TabPriority::RecentWarm,
    )?;
    coord.mark_tab_ready(t1)?;
    coord.mark_tab_ready(t2)?;
    coord.mark_tab_ready(t3)?;

    coord.set_tab_background_policy(t1, SuspensionPolicy::KeepPlayingBackground)?;
    coord.set_tab_background_policy(t2, SuspensionPolicy::MuteKeepMetering)?;
    coord.set_tab_background_policy(t3, SuspensionPolicy::KeepPlayingBackground)?;
    coord.set_tab_routing_mode(t1, EngineRoutingMode::MultiTabMixBus)?;

    coord.request_switch(t1, SwitchTrigger::UserClickTab)?;
    coord.request_switch(t2, SwitchTrigger::UserClickTab)?;
    coord.commit_switch_immediately()?;

    assert_eq!(
        coord.tab(t1).map(|r| r.state),
        Some(TabLifecycleState::BackgroundPlayable)
    );
    assert!(coord.background_audio_tabs().contains(&t1));
    assert_eq!(
        coord.tab(t2).map(|r| r.state),
        Some(TabLifecycleState::Active)
    );

    coord.set_tab_background_policy(t1, SuspensionPolicy::MuteAndFreezeDsp)?;
    assert_eq!(
        coord.tab(t1).map(|r| r.state),
        Some(TabLifecycleState::SuspendedMuted)
    );
    assert!(!coord.background_audio_tabs().contains(&t1));

    coord.request_switch(t1, SwitchTrigger::UserClickTab)?;
    coord.commit_switch_immediately()?;
    coord.set_tab_background_policy(t1, SuspensionPolicy::KeepPlayingBackground)?;
    let excl_to_t3 = coord.plan_switch(t3, SwitchTrigger::ApiSwitchRequest);
    assert!(matches!(
        excl_to_t3,
        Err(TabEngineError::ExclusiveHardwareConflict { .. })
    ));

    coord.set_tab_background_policy(t3, SuspensionPolicy::MuteAndFreezeDsp)?;
    coord.request_switch(t3, SwitchTrigger::UserClickTab)?;
    coord.commit_switch_immediately()?;
    assert_eq!(
        coord.tab(t1).map(|r| r.state),
        Some(TabLifecycleState::BackgroundPlayable)
    );

    coord.set_tab_background_policy(t2, SuspensionPolicy::KeepPlayingBackground)?;
    let excl_from_t3 = coord.plan_switch(t2, SwitchTrigger::ApiSwitchRequest);
    assert!(matches!(
        excl_from_t3,
        Err(TabEngineError::ExclusiveHardwareConflict { .. })
    ));
    Ok(())
}

#[test]
fn device_reconfig_cpu_budget_and_warm_eviction() -> Result<(), TabEngineError> {
    let mut cfg = TabEngineSwitchConfig::default_studio()?;
    cfg.budget.max_warm_dsp_tabs = 2;
    cfg.budget.max_active_cpu_percent = 60;
    let sr48 = SampleRateHz::new(48_000)?;
    let buf256 = BufferSizeFrames::new(256)?;
    let mut coord =
        MultiProjectTabCoordinator::new(cfg, AudioDeviceProfile::new(sr48, buf256, 2, 2, false)?)?;

    let t1 = open_ready_tab(
        &mut coord,
        "页一",
        "project:w1.udaw",
        400,
        20,
        48_000,
        256,
        TabPriority::IdleCold,
    )?;
    let t2 = open_ready_tab(
        &mut coord,
        "页二",
        "project:w2.udaw",
        400,
        20,
        48_000,
        256,
        TabPriority::RecentWarm,
    )?;
    let t3 = open_ready_tab(
        &mut coord,
        "页三",
        "project:w3.udaw",
        400,
        45,
        96_000,
        512,
        TabPriority::RecentWarm,
    )?;

    coord.set_tab_background_policy(t1, SuspensionPolicy::MuteKeepMetering)?;
    coord.set_tab_background_policy(t2, SuspensionPolicy::KeepPlayingBackground)?;

    coord.request_switch(t1, SwitchTrigger::UserClickTab)?;
    coord.advance_clock(100);
    coord.request_switch(t2, SwitchTrigger::UserClickTab)?;
    coord.commit_switch_immediately()?;
    coord.advance_clock(100);

    let cpu_err = coord.request_switch(t3, SwitchTrigger::UserClickTab);
    assert!(matches!(
        cpu_err,
        Err(TabEngineError::BudgetCpuExceeded { .. })
    ));

    coord.set_tab_background_policy(t2, SuspensionPolicy::MuteAndFreezeDsp)?;
    let plan = coord.request_switch(t3, SwitchTrigger::UserClickTab)?;
    assert!(plan.reconfig.sample_rate_changed);
    assert!(plan.reconfig.buffer_size_changed);
    assert_eq!(plan.reconfig.target_sample_rate.get(), 96_000);
    assert_eq!(plan.reconfig.target_buffer_size.get(), 512);
    coord.commit_switch_immediately()?;

    assert_eq!(coord.device_profile().sample_rate.get(), 96_000);
    assert_eq!(coord.device_profile().buffer_size.get(), 512);
    assert_eq!(coord.tab(t1).map(|r| r.needs_device_reconfig), Some(true));

    let mismatched = coord.apply_device_profile(AudioDeviceProfile::new(
        SampleRateHz::new(44_100)?,
        BufferSizeFrames::new(128)?,
        2,
        2,
        false,
    )?)?;
    assert_eq!(mismatched.len(), 3);
    assert!(
        coord
            .apply_device_profile(AudioDeviceProfile::new(
                SampleRateHz::new(32_000)?,
                BufferSizeFrames::new(128)?,
                2,
                2,
                false,
            )?)
            .is_err()
    );
    Ok(())
}

#[test]
fn idle_suspend_memory_release_close_fallback_and_fingerprint() -> Result<(), TabEngineError> {
    let mut coord = build_studio_coordinator()?;
    let t1 = open_ready_tab(
        &mut coord,
        "冷备一",
        "project:m1.udaw",
        1024,
        15,
        48_000,
        256,
        TabPriority::IdleCold,
    )?;
    let t2 = open_ready_tab(
        &mut coord,
        "热备二",
        "project:m2.udaw",
        1024,
        15,
        48_000,
        256,
        TabPriority::RecentWarm,
    )?;
    let t3 = open_ready_tab(
        &mut coord,
        "置顶三",
        "project:m3.udaw",
        512,
        15,
        48_000,
        256,
        TabPriority::PinnedKeepWarm,
    )?;

    coord.request_switch(t2, SwitchTrigger::UserClickTab)?;
    coord.advance_clock(500);
    coord.set_tab_dirty(t2, true)?;
    assert!(matches!(
        coord.close_tab(t2, false),
        Err(TabEngineError::DirtyTabCloseDenied { .. })
    ));

    let suspended = coord.suspend_idle_tabs(400);
    assert!(suspended.contains(&t1));
    assert!(!suspended.contains(&t3));

    let before_mem = coord.total_memory_mb();
    let released = coord.release_cold_tabs_for_memory(1_800);
    assert_eq!(released, vec![t1]);
    assert!(coord.total_memory_mb() < before_mem);
    assert_eq!(coord.tab(t1).map(|r| r.plugin_memory_released), Some(true));

    let fp_before = coord.compute_state_fingerprint();
    let fallback = coord.close_tab(t2, true)?;
    assert!(fallback.is_some());
    assert_eq!(coord.open_tab_count(), 2);
    assert_ne!(coord.compute_state_fingerprint(), fp_before);

    let health = coord.audit_health();
    assert!(health.is_healthy());
    let summary = coord.export_switch_summary();
    assert!(summary.contains("多工程共享引擎摘要"));
    assert!(summary.contains("健康"));

    let fault_target = t3;
    coord.mark_tab_faulted(fault_target, "插件崩溃触发故障隔离")?;
    assert_eq!(
        coord.tab(fault_target).map(|r| r.state),
        Some(TabLifecycleState::Faulted)
    );
    coord.mark_tab_ready(fault_target)?;
    assert_eq!(
        coord.tab(fault_target).map(|r| r.state),
        Some(TabLifecycleState::Ready)
    );
    Ok(())
}
