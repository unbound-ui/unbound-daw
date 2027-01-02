use super::*;

fn setup_basic_manager() -> Result<SidechainBusGcManager, SidechainGcError> {
    let mut mgr = SidechainBusGcManager::new(GcPolicy::default_studio())?;
    mgr.register_track(TrackId(1), "底鼓")?;
    mgr.register_track(TrackId(2), "贝斯")?;
    mgr.register_track(TrackId(3), "人声")?;
    mgr.register_plugin(
        PluginInstanceId(10),
        TrackId(1),
        "瞬态整形",
        ChannelLayout::Stereo,
        false,
    )?;
    mgr.register_plugin(
        PluginInstanceId(20),
        TrackId(2),
        "侧链压缩器",
        ChannelLayout::Stereo,
        true,
    )?;
    mgr.register_plugin(
        PluginInstanceId(30),
        TrackId(3),
        "动态均衡器",
        ChannelLayout::Stereo,
        true,
    )?;
    mgr.create_bus(SidechainBusId(100), ChannelLayout::Stereo)?;
    Ok(mgr)
}

#[test]
fn policy_validation_and_chinese_errors() {
    let mut invalid = GcPolicy::default_studio();
    invalid.idle_grace_blocks = 0;
    let err = match SidechainBusGcManager::new(invalid) {
        Ok(_) => {
            assert!(false);
            return;
        }
        Err(e) => e,
    };
    let text = err.to_string();
    assert!(text.contains("回收策略无效"));
    assert!(text.contains("大于零"));

    let mut invalid_threshold = GcPolicy::default_studio();
    invalid_threshold.silence_threshold_mb = 50;
    assert!(SidechainBusGcManager::new(invalid_threshold).is_err());

    let mut ok_mgr = match SidechainBusGcManager::new(GcPolicy::aggressive_live()) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(ok_mgr.register_track(TrackId(1), "  ").is_err());
    assert!(ok_mgr.policy().strict_channel_compatibility);
}

#[test]
fn source_removal_auto_disconnects_and_reclaims_bus() {
    let mut mgr = match setup_basic_manager() {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        mgr.connect_route(
            RouteEdgeId(1000),
            SidechainBusId(100),
            TrackId(1),
            Some(PluginInstanceId(10)),
            PluginInstanceId(20),
            -600,
            true,
            false,
        )
        .is_ok()
    );

    let report = match mgr.remove_track(TrackId(1)) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(report.routes_disconnected, 1);
    assert_eq!(report.buses_disconnected, 1);
    assert_eq!(report.buses_reclaimed, 0);

    let bus_after = match mgr.bus(SidechainBusId(100)) {
        Some(b) => b,
        None => {
            assert!(false);
            return;
        }
    };
    assert_eq!(bus_after.state, BusLifecycleState::Disconnected);

    assert!(mgr.advance_block(32).is_ok());
    let gc_report = match mgr.run_gc_sweep(GcTriggerKind::SilenceSweep) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(gc_report.buses_reclaimed, 1);

    let bus_reclaimed = match mgr.bus(SidechainBusId(100)) {
        Some(b) => b,
        None => {
            assert!(false);
            return;
        }
    };
    assert_eq!(bus_reclaimed.state, BusLifecycleState::Reclaimed);

    let stats = mgr.stats();
    assert_eq!(stats.reclaimed_buses, 1);
    assert_eq!(stats.active_routes, 0);
}

#[test]
fn silence_idle_grace_recovery_and_timeout_disconnect() {
    let mut mgr = match setup_basic_manager() {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        mgr.connect_route(
            RouteEdgeId(1001),
            SidechainBusId(100),
            TrackId(1),
            None,
            PluginInstanceId(20),
            0,
            false,
            false,
        )
        .is_ok()
    );

    assert!(mgr.advance_block(16).is_ok());
    let r1 = match mgr.run_gc_sweep(GcTriggerKind::SilenceSweep) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(r1.routes_moved_to_grace, 1);
    assert_eq!(
        mgr.route(RouteEdgeId(1001)).map(|r| r.state),
        Some(BusLifecycleState::IdleGrace)
    );

    assert!(mgr.set_track_signal(TrackId(1), -1200, false).is_ok());
    assert!(mgr.advance_block(20).is_ok());
    let r2 = match mgr.run_gc_sweep(GcTriggerKind::SilenceSweep) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(r2.routes_restored_active, 1);
    assert_eq!(
        mgr.route(RouteEdgeId(1001)).map(|r| r.state),
        Some(BusLifecycleState::Active)
    );

    assert!(mgr.set_track_signal(TrackId(1), -14400, false).is_ok());
    assert!(mgr.advance_block(36).is_ok());
    let r3 = match mgr.run_gc_sweep(GcTriggerKind::SilenceSweep) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(r3.routes_moved_to_grace, 1);

    assert!(mgr.advance_block(52).is_ok());
    let r4 = match mgr.run_gc_sweep(GcTriggerKind::SilenceSweep) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(r4.routes_disconnected, 1);
    assert_eq!(r4.buses_disconnected, 1);
}

#[test]
fn plugin_crash_bypass_timeout_and_sidechain_disable() {
    let mut mgr = match setup_basic_manager() {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        mgr.create_bus(SidechainBusId(101), ChannelLayout::Stereo)
            .is_ok()
    );
    assert!(
        mgr.connect_route(
            RouteEdgeId(2001),
            SidechainBusId(100),
            TrackId(1),
            None,
            PluginInstanceId(20),
            0,
            true,
            false,
        )
        .is_ok()
    );
    assert!(
        mgr.connect_route(
            RouteEdgeId(2002),
            SidechainBusId(101),
            TrackId(1),
            None,
            PluginInstanceId(30),
            0,
            true,
            false,
        )
        .is_ok()
    );

    assert!(mgr.set_plugin_bypass(PluginInstanceId(20), true).is_ok());
    assert!(mgr.advance_block(24).is_ok());
    let sweep = match mgr.run_gc_sweep(GcTriggerKind::PluginLifecycleEvent) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(sweep.routes_disconnected, 1);
    assert_eq!(
        mgr.route(RouteEdgeId(2001))
            .and_then(|r| r.disconnect_reason),
        Some(DisconnectReason::DestinationBypassedTimeout)
    );

    let crash_report = match mgr.remove_plugin(PluginInstanceId(30), true) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(crash_report.routes_disconnected, 1);
    assert_eq!(
        mgr.route(RouteEdgeId(2002))
            .and_then(|r| r.disconnect_reason),
        Some(DisconnectReason::PluginCrashedOrUnloaded)
    );
}

#[test]
fn cycle_prevention_layout_check_and_pinned_protection() {
    let mut mgr = match setup_basic_manager() {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        mgr.create_bus(SidechainBusId(200), ChannelLayout::Surround51)
            .is_ok()
    );
    assert!(
        mgr.connect_route(
            RouteEdgeId(3001),
            SidechainBusId(200),
            TrackId(1),
            None,
            PluginInstanceId(20),
            0,
            true,
            false,
        )
        .is_err()
    );

    assert!(
        mgr.connect_route(
            RouteEdgeId(3002),
            SidechainBusId(100),
            TrackId(1),
            None,
            PluginInstanceId(20),
            0,
            true,
            true,
        )
        .is_ok()
    );

    assert!(
        mgr.register_plugin(
            PluginInstanceId(11),
            TrackId(1),
            "反馈压缩",
            ChannelLayout::Stereo,
            true,
        )
        .is_ok()
    );
    let cycle_err = mgr.connect_route(
        RouteEdgeId(3003),
        SidechainBusId(100),
        TrackId(2),
        None,
        PluginInstanceId(11),
        0,
        true,
        false,
    );
    match cycle_err {
        Err(SidechainGcError::CycleIntroduced { .. }) => {}
        _ => assert!(false),
    }

    assert!(mgr.advance_block(100).is_ok());
    let sweep = match mgr.run_gc_sweep(GcTriggerKind::SilenceSweep) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(sweep.routes_disconnected, 0);
    assert!(mgr.reclaim_bus_now(SidechainBusId(100)).is_err());

    assert!(mgr.set_route_pinned(RouteEdgeId(3002), false).is_ok());
    assert!(mgr.disconnect_route_manual(RouteEdgeId(3002)).is_ok());
    assert!(mgr.reclaim_bus_now(SidechainBusId(100)).is_ok());
    assert_eq!(
        mgr.bus(SidechainBusId(100)).map(|b| b.state),
        Some(BusLifecycleState::Reclaimed)
    );
}

#[test]
fn integrity_audit_and_deterministic_fingerprint() {
    let mut mgr_a = match setup_basic_manager() {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut mgr_b = match setup_basic_manager() {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        mgr_a
            .connect_route(
                RouteEdgeId(4001),
                SidechainBusId(100),
                TrackId(1),
                None,
                PluginInstanceId(20),
                -300,
                true,
                false,
            )
            .is_ok()
    );
    assert!(
        mgr_b
            .connect_route(
                RouteEdgeId(4001),
                SidechainBusId(100),
                TrackId(1),
                None,
                PluginInstanceId(20),
                -300,
                true,
                false,
            )
            .is_ok()
    );
    let audit_a = mgr_a.audit_integrity();
    let audit_b = mgr_b.audit_integrity();
    assert!(audit_a.is_clean);
    assert_eq!(audit_a.fingerprint, audit_b.fingerprint);

    assert!(
        mgr_a
            .change_plugin_layout(PluginInstanceId(20), ChannelLayout::Surround51)
            .is_ok()
    );
    let audit_mismatch = mgr_a.audit_integrity();
    assert!(!audit_mismatch.is_clean);
    assert_eq!(audit_mismatch.layout_mismatches, vec![RouteEdgeId(4001)]);
}

#[test]
fn non_monotonic_block_and_history_trim() {
    let mut policy = GcPolicy::default_studio();
    policy.max_history_entries = 2;
    let mut mgr = match SidechainBusGcManager::new(policy) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(mgr.advance_block(10).is_ok());
    assert!(mgr.advance_block(5).is_err());

    assert!(mgr.register_track(TrackId(1), "鼓组").is_ok());
    assert!(mgr.register_track(TrackId(2), "合成器").is_ok());
    assert!(
        mgr.register_plugin(
            PluginInstanceId(20),
            TrackId(2),
            "闪避器",
            ChannelLayout::Stereo,
            true,
        )
        .is_ok()
    );
    assert!(
        mgr.create_bus(SidechainBusId(1), ChannelLayout::Stereo)
            .is_ok()
    );
    assert!(
        mgr.create_bus(SidechainBusId(2), ChannelLayout::Stereo)
            .is_ok()
    );
    assert!(
        mgr.create_bus(SidechainBusId(3), ChannelLayout::Stereo)
            .is_ok()
    );
    assert!(mgr.reclaim_bus_now(SidechainBusId(1)).is_ok());
    assert!(mgr.reclaim_bus_now(SidechainBusId(2)).is_ok());
    assert!(mgr.reclaim_bus_now(SidechainBusId(3)).is_ok());
    assert_eq!(mgr.history().len(), 2);
}
