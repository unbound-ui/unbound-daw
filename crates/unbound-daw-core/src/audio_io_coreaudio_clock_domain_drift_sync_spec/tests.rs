use super::{
    AudioDeviceId, ClockDomainError, ClockDomainId, ClockSourceKind, CompensationMode,
    CoreAudioClockDomainCoordinator, DeviceClockDescriptor, DriftTelemetrySample,
    MasterClockPolicy, ResamplerQualityTier, SyncHealthState,
};

fn make_device(
    id: u64,
    label: &str,
    domain: u32,
    source_kind: ClockSourceKind,
    jitter_ppm: f64,
    supports_hw_drift: bool,
) -> DeviceClockDescriptor {
    DeviceClockDescriptor {
        device_id: AudioDeviceId(id),
        label: String::from(label),
        domain_id: ClockDomainId(domain),
        source_kind,
        nominal_sample_rate_hz: 48_000.0,
        measured_sample_rate_hz: 48_000.0,
        supports_hw_drift_correction: supports_hw_drift,
        jitter_ppm,
        thermal_drift_ppm_per_sec: 0.01,
        priority_weight: 0,
        online: true,
        is_input: true,
        is_output: true,
    }
}

fn default_coord() -> Option<CoreAudioClockDomainCoordinator> {
    CoreAudioClockDomainCoordinator::new(MasterClockPolicy::default()).ok()
}

#[test]
fn master_selection_prefers_word_clock_over_usb_and_internal() {
    let Some(mut coord) = default_coord() else {
        assert!(false);
        return;
    };
    assert!(
        coord
            .register_device(make_device(
                1,
                "Built-in Output",
                10,
                ClockSourceKind::InternalCrystal,
                4.0,
                true
            ))
            .is_ok()
    );
    assert!(
        coord
            .register_device(make_device(
                2,
                "USB Headset",
                20,
                ClockSourceKind::UsbIsochronous,
                15.0,
                true
            ))
            .is_ok()
    );
    assert!(
        coord
            .register_device(make_device(
                3,
                "Studio Word Clock",
                30,
                ClockSourceKind::WordClock,
                1.2,
                true
            ))
            .is_ok()
    );

    let selected = coord.select_master_clock(100);
    assert_eq!(selected, Ok(AudioDeviceId(3)));
    assert_eq!(coord.active_master_id(), Some(AudioDeviceId(3)));
}

#[test]
fn virtual_loopback_rejected_when_policy_disallows() {
    let Some(mut coord) = default_coord() else {
        assert!(false);
        return;
    };
    assert!(
        coord
            .register_device(make_device(
                9,
                "Virtual Loopback",
                99,
                ClockSourceKind::VirtualLoopback,
                0.0,
                false
            ))
            .is_ok()
    );
    assert_eq!(
        coord.select_master_clock(0),
        Err(ClockDomainError::NoEligibleMasterClock)
    );
}

#[test]
fn hysteresis_and_dwell_time_prevent_master_flapping() {
    let policy = MasterClockPolicy {
        hysteresis_score_margin: 50,
        min_dwell_time_ms: 2_000,
        ..MasterClockPolicy::default()
    };
    let Ok(mut coord) = CoreAudioClockDomainCoordinator::new(policy) else {
        assert!(false);
        return;
    };
    assert!(
        coord
            .register_device(make_device(
                1,
                "AES Interface A",
                1,
                ClockSourceKind::AesEbu,
                2.0,
                true
            ))
            .is_ok()
    );
    assert_eq!(coord.select_master_clock(1_000), Ok(AudioDeviceId(1)));

    let better = make_device(2, "Word Clock B", 2, ClockSourceKind::WordClock, 1.0, true);
    assert!(coord.register_device(better).is_ok());

    assert_eq!(coord.select_master_clock(1_500), Ok(AudioDeviceId(1)));
    assert_eq!(coord.select_master_clock(3_500), Ok(AudioDeviceId(2)));
}

#[test]
fn drift_telemetry_classifies_health_and_compensation_tiers() {
    let Some(mut coord) = default_coord() else {
        assert!(false);
        return;
    };
    assert!(
        coord
            .register_device(make_device(
                1,
                "Master Interface",
                1,
                ClockSourceKind::WordClock,
                1.0,
                true
            ))
            .is_ok()
    );
    assert!(
        coord
            .register_device(make_device(
                2,
                "Secondary USB Mic",
                2,
                ClockSourceKind::UsbIsochronous,
                8.0,
                true
            ))
            .is_ok()
    );
    assert_eq!(coord.select_master_clock(100), Ok(AudioDeviceId(1)));

    let mild = DriftTelemetrySample {
        monotonic_ts_ms: 200,
        device_id: AudioDeviceId(2),
        domain_id: ClockDomainId(2),
        nominal_sample_rate_hz: 48_000.0,
        measured_sample_rate_hz: 48_001.2,
        phase_error_frames: 0.4,
        buffer_fill_ratio: 0.52,
        underrun_count: 0,
        overrun_count: 0,
    };
    assert_eq!(
        coord.ingest_drift_telemetry(mild),
        Ok(SyncHealthState::Drifting)
    );

    let Ok(plan_mild) = coord.plan_compensation_switch(AudioDeviceId(2), 200) else {
        assert!(false);
        return;
    };
    assert_eq!(
        plan_mild.to_mode,
        CompensationMode::CoreAudioDriftCorrection
    );
    assert_eq!(plan_mild.quality_tier, ResamplerQualityTier::BalancedCubic);
    assert!(coord.apply_compensation_switch(&plan_mild, 200).is_ok());

    let severe = DriftTelemetrySample {
        monotonic_ts_ms: 3_000,
        device_id: AudioDeviceId(2),
        domain_id: ClockDomainId(2),
        nominal_sample_rate_hz: 48_000.0,
        measured_sample_rate_hz: 48_005.0,
        phase_error_frames: 3.1,
        buffer_fill_ratio: 0.81,
        underrun_count: 0,
        overrun_count: 0,
    };
    assert_eq!(
        coord.ingest_drift_telemetry(severe),
        Ok(SyncHealthState::Slewing)
    );

    let Ok(plan_severe) = coord.plan_compensation_switch(AudioDeviceId(2), 3_000) else {
        assert!(false);
        return;
    };
    assert_eq!(plan_severe.to_mode, CompensationMode::AdaptiveSrcWindowed);
    assert_eq!(
        plan_severe.quality_tier,
        ResamplerQualityTier::HighPrecisionSinc
    );
    assert!(plan_severe.latency_delta_frames > 0);
}

#[test]
fn switch_respects_dwell_cooldown_and_crossfade_decay() {
    let Ok(mut coord) = CoreAudioClockDomainCoordinator::new(MasterClockPolicy {
        min_dwell_time_ms: 1_500,
        ..MasterClockPolicy::default()
    }) else {
        assert!(false);
        return;
    };
    assert!(
        coord
            .register_device(make_device(
                1,
                "Master",
                1,
                ClockSourceKind::WordClock,
                1.0,
                true
            ))
            .is_ok()
    );
    assert!(
        coord
            .register_device(make_device(
                2,
                "Follower",
                2,
                ClockSourceKind::UsbIsochronous,
                6.0,
                true
            ))
            .is_ok()
    );
    assert_eq!(coord.select_master_clock(0), Ok(AudioDeviceId(1)));

    let mild = DriftTelemetrySample {
        monotonic_ts_ms: 500,
        device_id: AudioDeviceId(2),
        domain_id: ClockDomainId(2),
        nominal_sample_rate_hz: 48_000.0,
        measured_sample_rate_hz: 48_001.0,
        phase_error_frames: 0.2,
        buffer_fill_ratio: 0.5,
        underrun_count: 0,
        overrun_count: 0,
    };
    assert!(coord.ingest_drift_telemetry(mild).is_ok());
    let Ok(plan) = coord.plan_compensation_switch(AudioDeviceId(2), 500) else {
        assert!(false);
        return;
    };
    assert!(coord.apply_compensation_switch(&plan, 500).is_ok());

    let severe = DriftTelemetrySample {
        monotonic_ts_ms: 1_000,
        device_id: AudioDeviceId(2),
        domain_id: ClockDomainId(2),
        nominal_sample_rate_hz: 48_000.0,
        measured_sample_rate_hz: 48_005.0,
        phase_error_frames: 2.0,
        buffer_fill_ratio: 0.72,
        underrun_count: 0,
        overrun_count: 0,
    };
    assert!(coord.ingest_drift_telemetry(severe).is_ok());

    let err = coord.plan_compensation_switch(AudioDeviceId(2), 1_000);
    assert_eq!(
        err,
        Err(ClockDomainError::SwitchDwellTimeActive {
            device_id: AudioDeviceId(2),
            remaining_ms: 1_000,
        })
    );

    assert_eq!(coord.advance_crossfade(ClockDomainId(2), 64), Ok(64));
    assert_eq!(coord.advance_crossfade(ClockDomainId(2), 64), Ok(0));
    assert_eq!(
        coord
            .domains()
            .get(&ClockDomainId(2))
            .map(|d| d.health_state),
        Some(SyncHealthState::Locked)
    );
}

#[test]
fn master_loss_promotes_best_surviving_device_and_updates_summary() {
    let Some(mut coord) = default_coord() else {
        assert!(false);
        return;
    };
    assert!(
        coord
            .register_device(make_device(
                1,
                "Word Clock Master",
                1,
                ClockSourceKind::WordClock,
                1.0,
                true
            ))
            .is_ok()
    );
    assert!(
        coord
            .register_device(make_device(
                2,
                "AES Backup",
                2,
                ClockSourceKind::AesEbu,
                2.0,
                true
            ))
            .is_ok()
    );
    assert!(
        coord
            .register_device(make_device(
                3,
                "Internal Backup",
                3,
                ClockSourceKind::InternalCrystal,
                3.0,
                true
            ))
            .is_ok()
    );

    assert_eq!(coord.select_master_clock(0), Ok(AudioDeviceId(1)));
    assert_eq!(
        coord.handle_master_loss(AudioDeviceId(1), 400),
        Ok(AudioDeviceId(2))
    );
    let summary = coord.sync_summary();
    assert_eq!(summary.total_devices, 3);
    assert_eq!(summary.online_devices, 2);
    assert_eq!(summary.active_master_device_id, Some(AudioDeviceId(2)));
    assert_eq!(summary.lost_domain_count, 1);
}

#[test]
fn validation_rejects_non_finite_and_out_of_range_inputs_with_chinese_errors() {
    let Some(mut coord) = default_coord() else {
        assert!(false);
        return;
    };
    let bad_dev = DeviceClockDescriptor {
        nominal_sample_rate_hz: 0.0,
        ..make_device(1, "Bad", 1, ClockSourceKind::InternalCrystal, 1.0, true)
    };
    let err = coord.register_device(bad_dev);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("采样率非法"));
    }

    assert!(
        coord
            .register_device(make_device(
                2,
                "Good",
                1,
                ClockSourceKind::InternalCrystal,
                1.0,
                true
            ))
            .is_ok()
    );
    let bad_tel = DriftTelemetrySample {
        monotonic_ts_ms: 10,
        device_id: AudioDeviceId(2),
        domain_id: ClockDomainId(1),
        nominal_sample_rate_hz: 48_000.0,
        measured_sample_rate_hz: 48_000.0,
        phase_error_frames: f64::NAN,
        buffer_fill_ratio: 0.5,
        underrun_count: 0,
        overrun_count: 0,
    };
    let err_tel = coord.ingest_drift_telemetry(bad_tel);
    assert!(err_tel.is_err());
    if let Err(e) = err_tel {
        assert!(e.to_string().contains("非有限数值"));
    }
}
