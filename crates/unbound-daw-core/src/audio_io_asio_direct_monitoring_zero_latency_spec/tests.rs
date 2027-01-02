use super::*;

fn sample_caps() -> AsioHardwareCaps {
    AsioHardwareCaps::standard_full_asio2("ASIO Fireface UCX II", 8, 8)
}

fn sample_track(id: u64, input: u16, output: u16) -> TrackMonitorBinding {
    TrackMonitorBinding {
        track_id: TrackId(id),
        name: format!("人声轨-{id}"),
        input_channel: ChannelIndex(input),
        layout: ChannelLayout::Mono,
        output_channel: ChannelIndex(output),
        fader_gain: GainDb::unity(),
        input_trim: GainDb::unity(),
        pan: PanPermille::center(),
        mute: false,
        solo: false,
        record_armed: true,
        input_monitoring_requested: false,
        has_low_latency_insert_chain: false,
        direct_monitor_state: DirectMonitorState::On,
        software_monitor_mode: SoftwareMonitorMode::RecordArmOnly,
        transport_rolling: false,
        is_punch_in: false,
        gain_link_mode: GainLinkMode::FollowTrackFader,
        relative_offset: GainDb::unity(),
        user_override_double_monitor: false,
    }
}

#[test]
fn gain_and_pan_asio_round_trip() {
    let unity = GainDb::unity();
    assert_eq!(unity.to_asio_raw(), 0x7fff_ffff);
    assert_eq!(GainDb::from_asio_raw(0x7fff_ffff).millidb(), 0);

    let muted = GainDb::muted();
    assert!(muted.is_muted());
    assert_eq!(muted.to_asio_raw(), 0);
    assert!(GainDb::from_asio_raw(0).is_muted());

    let minus6 = GainDb::new(-6_000);
    assert!(minus6.is_ok());
    if let Ok(g) = minus6 {
        let raw = g.to_asio_raw();
        let back = GainDb::from_asio_raw(raw);
        assert!((back.millidb() - g.millidb()).abs() <= 2);
    }

    assert!(GainDb::new(30_000).is_err());
    assert!(PanPermille::new(1500).is_err());

    let center = PanPermille::center();
    let center_raw = center.to_asio_raw();
    assert!((PanPermille::from_asio_raw(center_raw).value()).abs() <= 1);
    let (l, r) = center.stereo_gains_bps(PanLaw::EqualPowerMinus3Db);
    assert!((i32::from(l) - 7071).abs() <= 2);
    assert!((i32::from(r) - 7071).abs() <= 2);
}

#[test]
fn caps_validation_and_chinese_errors() {
    let mut caps = sample_caps();
    assert!(caps.validate().is_ok());
    assert!(caps.round_trip_latency_us() > 0);

    caps.driver_name = String::from("   ");
    let err = caps.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("不能为空"));
    }

    let mut caps2 = sample_caps();
    caps2.sample_rate_hz = 0;
    let err2 = caps2.validate().err();
    assert!(err2.is_some());
    if let Some(e) = err2 {
        assert!(e.to_string().contains("采样率"));
    }
}

#[test]
fn matrix_mono_stereo_routing_and_diff() {
    let caps = sample_caps();
    let mut matrix = DirectMonitorMatrix::new();
    let key = RouteKey::new(ChannelIndex(0), ChannelIndex(0));
    let route = DirectMonitorRoute::new(key, RouteOrigin::Manual);
    assert!(matrix.insert_route(&caps, route.clone()).is_ok());
    assert!(matrix.insert_route(&caps, route).is_err());

    assert!(
        matrix
            .insert_stereo_pair(
                &caps,
                ChannelIndex(2),
                ChannelIndex(2),
                GainDb::unity(),
                RouteOrigin::CueMixSend,
                None
            )
            .is_ok()
    );
    assert_eq!(matrix.len(), 3);

    assert!(
        matrix
            .insert_stereo_pair(
                &caps,
                ChannelIndex(3),
                ChannelIndex(4),
                GainDb::unity(),
                RouteOrigin::Manual,
                None
            )
            .is_err()
    );

    let prev = matrix.clone();
    matrix.set_output_mute(ChannelIndex(0), true);
    let diff = matrix.plan_command_diff(&prev);
    assert_eq!(diff.len(), 1);
    assert_eq!(diff[0].input, 0);
    assert_eq!(diff[0].state, 0);
}

#[test]
fn gain_linkage_and_hardware_clamp() {
    let caps = sample_caps();
    let mut track = sample_track(1, 0, 0);
    track.gain_link_mode = GainLinkMode::FollowBothSummed;
    if let Ok(fader) = GainDb::new(6_000) {
        track.fader_gain = fader;
    }
    if let Ok(trim) = GainDb::new(3_000) {
        track.input_trim = trim;
    }
    let linked = track.compute_linked_gain(&caps);
    assert!(linked.clamped_high);
    assert_eq!(linked.applied_gain.millidb(), 0);
    assert_eq!(linked.delta_millidb, -9_000);
}

#[test]
fn arbitration_prevents_double_monitoring() {
    let caps = sample_caps();
    let mut track = sample_track(10, 0, 0);

    let d1 = arbitrate_track_monitor(&track, &caps, ArbitrationPolicy::PreferHardwareZeroLatency);
    assert!(d1.is_ok());
    if let Ok(dec) = d1 {
        assert!(dec.hw_monitor_active);
        assert!(!dec.sw_monitor_active);
        assert_eq!(dec.action, DoubleMonitorAction::MuteSoftware);
        assert_eq!(dec.estimated_comb_delay_us, 0);
    }

    track.has_low_latency_insert_chain = true;
    let d2 = arbitrate_track_monitor(&track, &caps, ArbitrationPolicy::PreferSoftwareForEffects);
    assert!(d2.is_ok());
    if let Ok(dec) = d2 {
        assert!(!dec.hw_monitor_active);
        assert!(dec.sw_monitor_active);
        assert_eq!(dec.action, DoubleMonitorAction::MuteHardware);
    }

    let d3 = arbitrate_track_monitor(&track, &caps, ArbitrationPolicy::StrictExclusive);
    assert!(d3.is_err());

    track.user_override_double_monitor = true;
    let d4 = arbitrate_track_monitor(&track, &caps, ArbitrationPolicy::AllowUserOverride);
    assert!(d4.is_ok());
    if let Ok(dec) = d4 {
        assert!(dec.hw_monitor_active);
        assert!(dec.sw_monitor_active);
        assert_eq!(dec.action, DoubleMonitorAction::AllowLayered);
        assert!(dec.estimated_comb_delay_us > 0);
    }
}

#[test]
fn engine_reconcile_conflict_and_audit() {
    let caps = sample_caps();
    let engine = AsioDirectMonitorEngine::new(
        caps,
        ArbitrationPolicy::StrictExclusive,
        PanLaw::EqualPowerMinus3Db,
    );
    assert!(engine.is_ok());
    if let Ok(mut eng) = engine {
        let mut t1 = sample_track(1, 0, 0);
        t1.software_monitor_mode = SoftwareMonitorMode::Off;
        let mut t2 = sample_track(2, 0, 2);
        t2.software_monitor_mode = SoftwareMonitorMode::Off;
        assert!(eng.register_track(t1).is_ok());
        assert!(eng.register_track(t2).is_ok());
        let err = eng.reconcile().err();
        assert!(err.is_some());
        if let Some(e) = err {
            assert!(e.to_string().contains("独占"));
        }

        eng.policy = ArbitrationPolicy::PreferHardwareZeroLatency;
        let outcome = eng.reconcile();
        assert!(outcome.is_ok());
        let audit = eng.audit();
        assert_eq!(audit.shared_input_conflict_count, 1);
        assert!(audit.health_score_bps < 10_000);
        assert!(audit.summary_zh.contains("健康评分"));
    }
}

#[test]
fn snapshot_export_restore_and_tamper_detection() {
    let caps = sample_caps();
    let engine_res = AsioDirectMonitorEngine::new(
        caps,
        ArbitrationPolicy::PreferHardwareZeroLatency,
        PanLaw::EqualPowerMinus3Db,
    );
    assert!(engine_res.is_ok());
    if let Ok(mut eng) = engine_res {
        assert!(eng.register_track(sample_track(7, 0, 0)).is_ok());
        assert!(eng.reconcile().is_ok());
        let snap = eng.export_snapshot();
        let restored = AsioDirectMonitorEngine::restore_snapshot(snap.clone());
        assert!(restored.is_ok());

        let mut bad_ver = snap.clone();
        bad_ver.version = bad_ver.version.saturating_add(1);
        assert!(AsioDirectMonitorEngine::restore_snapshot(bad_ver).is_err());

        let mut bad_crc = snap;
        bad_crc.talkback_active = !bad_crc.talkback_active;
        let err = AsioDirectMonitorEngine::restore_snapshot(bad_crc).err();
        assert!(err.is_some());
        if let Some(e) = err {
            assert!(e.to_string().contains("校验和"));
        }
    }
}
