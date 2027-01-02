use super::*;

fn sample_identity(id: &str) -> Result<PluginIdentity, QuarantineError> {
    PluginIdentity::new(
        id,
        "UnboundAudio",
        "测试混响器",
        "1.2.3",
        PluginFormat::Vst3,
        "deadbeef01234567",
    )
}

fn sample_dump(ts: u64, payload: &[u8]) -> Result<Vec<u8>, QuarantineError> {
    build_minidump_envelope(1, 3, ts, payload)
}

#[test]
fn minidump_header_and_checksum_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let raw = sample_dump(1000, b"crash_frame_registers_ok")?;
    let header = verify_minidump_envelope(&raw)?;
    assert_eq!(header.version, 1);
    assert_eq!(header.stream_count, 3);
    assert_eq!(header.captured_at_secs, 1000);
    assert_eq!(header.payload_len, 24);

    let mut tampered = raw.clone();
    if let Some(last) = tampered.last_mut() {
        *last ^= 0x55;
    }
    assert!(matches!(
        verify_minidump_envelope(&tampered),
        Err(QuarantineError::ChecksumMismatch { .. })
    ));

    let short = vec![0u8; 10];
    assert!(matches!(
        verify_minidump_envelope(&short),
        Err(QuarantineError::InvalidMinidumpHeader { .. })
    ));
    Ok(())
}

#[test]
fn quarantine_fence_blocks_traversal_and_oversize() -> Result<(), Box<dyn std::error::Error>> {
    let fence = QuarantineFencePolicy {
        max_dump_bytes: 128,
        max_dumps_per_plugin: 2,
        max_total_bytes: 256,
        retention_secs: 600,
        allow_eviction_on_pressure: true,
        quarantine_root_label: "safe_vault".to_string(),
    };
    let mut vault = QuarantineVault::new(fence)?;
    let valid_dump = sample_dump(100, b"small")?;

    let bad_path = vault.store_minidump(
        "plug_a",
        "../evil.dmp",
        &valid_dump,
        CrashSignal::Segfault,
        100,
    );
    assert!(matches!(
        bad_path,
        Err((
            MinidumpStatus::RejectedPathTraversal,
            QuarantineError::PathTraversalDetected { .. }
        ))
    ));

    let bad_device =
        vault.store_minidump("plug_a", "CON.dmp", &valid_dump, CrashSignal::Abort, 101);
    assert!(matches!(
        bad_device,
        Err((
            MinidumpStatus::RejectedPathTraversal,
            QuarantineError::PathTraversalDetected { .. }
        ))
    ));

    let big_payload = vec![7u8; 200];
    let big_dump = sample_dump(102, &big_payload)?;
    let oversize = vault.store_minidump("plug_a", "big.dmp", &big_dump, CrashSignal::Segfault, 102);
    assert!(matches!(
        oversize,
        Err((
            MinidumpStatus::RejectedOversize,
            QuarantineError::DumpTooLarge { .. }
        ))
    ));

    assert_eq!(vault.rejected_count(), 3);
    assert_eq!(vault.dump_count(), 0);
    Ok(())
}

#[test]
fn vault_eviction_respects_pin_and_retention() -> Result<(), Box<dyn std::error::Error>> {
    let fence = QuarantineFencePolicy {
        max_dump_bytes: 128,
        max_dumps_per_plugin: 2,
        max_total_bytes: 512,
        retention_secs: 500,
        allow_eviction_on_pressure: true,
        quarantine_root_label: "vault_evict".to_string(),
    };
    let mut vault = QuarantineVault::new(fence)?;

    let d1 = match vault.store_minidump(
        "p1",
        "d1.dmp",
        &sample_dump(10, b"a")?,
        CrashSignal::Abort,
        10,
    ) {
        Ok(v) => v,
        Err((_, e)) => return Err(Box::new(e)),
    };
    vault.pin_dump(&d1.dump_id, true)?;
    let d2 = match vault.store_minidump(
        "p1",
        "d2.dmp",
        &sample_dump(20, b"b")?,
        CrashSignal::Abort,
        20,
    ) {
        Ok(v) => v,
        Err((_, e)) => return Err(Box::new(e)),
    };
    let d3 = match vault.store_minidump(
        "p1",
        "d3.dmp",
        &sample_dump(30, b"c")?,
        CrashSignal::Abort,
        30,
    ) {
        Ok(v) => v,
        Err((_, e)) => return Err(Box::new(e)),
    };

    assert!(vault.get_dump(&d1.dump_id).is_some());
    assert!(vault.get_dump(&d2.dump_id).is_none());
    assert!(vault.get_dump(&d3.dump_id).is_some());
    assert_eq!(vault.evicted_count(), 1);

    let removed = vault.sweep_expired(600);
    assert_eq!(removed, 1);
    assert!(vault.get_dump(&d1.dump_id).is_some());
    assert!(vault.get_dump(&d3.dump_id).is_none());
    Ok(())
}

#[test]
fn circuit_breaker_trips_recovers_and_escalates() -> Result<(), Box<dyn std::error::Error>> {
    let fence = QuarantineFencePolicy::default();
    let circuit = CircuitBreakerPolicy {
        window_secs: 120,
        crash_weight_threshold: 3,
        base_cooldown_secs: 60,
        max_cooldown_secs: 300,
        backoff_multiplier: 2,
        half_open_max_probes: 2,
        recovery_success_threshold: 2,
        max_trips_before_quarantine: 2,
    };
    let mut coord = QuarantineCoordinator::new(fence, circuit)?;
    let id = sample_identity("reverb_pro")?;

    let p1 = coord.ingest_crash(CrashEventInput {
        identity: id.clone(),
        signal: CrashSignal::Segfault,
        raw_filename: "c1.dmp",
        minidump_envelope: &sample_dump(100, b"frame1")?,
        fault_module: "reverb.vst3",
        now_secs: 100,
    })?;
    assert_eq!(p1.circuit_state, CircuitState::Closed);
    assert_eq!(p1.minidump_status, MinidumpStatus::Quarantined);

    let p2 = coord.ingest_crash(CrashEventInput {
        identity: id.clone(),
        signal: CrashSignal::Segfault,
        raw_filename: "c2.dmp",
        minidump_envelope: &sample_dump(110, b"frame2")?,
        fault_module: "reverb.vst3",
        now_secs: 110,
    })?;
    assert_eq!(p2.circuit_state, CircuitState::Open);
    assert_eq!(p2.cooldown_remaining_secs, 60);
    assert!(!p2.auto_reload_allowed);

    let blocked = coord.evaluate_load_permission("reverb_pro", 140)?;
    assert!(!blocked.allowed_in_process);
    assert!(!blocked.allowed_in_sandbox);
    assert_eq!(blocked.cooldown_remaining_secs, 30);

    let sandbox_ok = coord.evaluate_load_permission("reverb_pro", 170)?;
    assert!(!sandbox_ok.allowed_in_process);
    assert!(sandbox_ok.allowed_in_sandbox);
    assert_eq!(sandbox_ok.state, CircuitState::HalfOpen);

    let p3 = coord.ingest_crash(CrashEventInput {
        identity: id,
        signal: CrashSignal::StackOverflow,
        raw_filename: "c3.dmp",
        minidump_envelope: &sample_dump(175, b"frame3")?,
        fault_module: "reverb.vst3",
        now_secs: 175,
    })?;
    assert_eq!(p3.circuit_state, CircuitState::PermanentlyQuarantined);
    assert_eq!(p3.bypass_mode, BypassMode::HostProcessRestartRequired);

    let denied = coord.evaluate_load_permission("reverb_pro", 500)?;
    assert!(!denied.allowed_in_process);
    assert!(!denied.allowed_in_sandbox);

    coord.operator_reset_plugin("reverb_pro", 510, "已升级插件补丁")?;
    let after_reset = coord.evaluate_load_permission("reverb_pro", 511)?;
    assert!(after_reset.allowed_in_process);
    assert_eq!(after_reset.state, CircuitState::Closed);
    Ok(())
}

#[test]
fn half_open_probe_recovery_and_clock_guard() -> Result<(), Box<dyn std::error::Error>> {
    let fence = QuarantineFencePolicy::default();
    let circuit = CircuitBreakerPolicy {
        window_secs: 120,
        crash_weight_threshold: 2,
        base_cooldown_secs: 30,
        max_cooldown_secs: 120,
        backoff_multiplier: 2,
        half_open_max_probes: 3,
        recovery_success_threshold: 2,
        max_trips_before_quarantine: 3,
    };
    let mut coord = QuarantineCoordinator::new(fence, circuit)?;
    let id = sample_identity("synth_lead")?;

    coord.ingest_crash(CrashEventInput {
        identity: id,
        signal: CrashSignal::AccessViolation,
        raw_filename: "s1.mdmp",
        minidump_envelope: &sample_dump(200, b"synth_dump")?,
        fault_module: "synth.vst3",
        now_secs: 200,
    })?;

    let (_, promoted) = coord.advance_and_sweep(235)?;
    assert_eq!(promoted, 1);

    let s1 = coord.record_probe_success("synth_lead", 240)?;
    assert_eq!(s1, CircuitState::HalfOpen);
    let s2 = coord.record_probe_success("synth_lead", 245)?;
    assert_eq!(s2, CircuitState::Closed);

    assert!(matches!(
        coord.advance_and_sweep(100),
        Err(QuarantineError::ClockRegression { .. })
    ));

    let report = coord.export_chinese_report();
    assert!(report.contains("隔离仓概况"));
    assert!(report.contains("synth_lead"));
    assert!(report.contains("闭合正常"));
    Ok(())
}
