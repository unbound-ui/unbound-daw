use super::{
    AlertCode, AuditCategory, CrossfadeCurve, DirectorCheckpoint, DirectorPhase,
    DualRigFailoverDirector, FailoverDecisionKind, FailoverMode, FailoverPolicy, FailoverTrigger,
    ProbeChannelKind, ProbeSample, ProbeVerdict, RigId, RigIdentity, RigRole, SpecError,
    StandbyReadiness, compute_curve_gains, default_crossfade_duration_ms,
    default_failback_cooldown_ms, default_heartbeat_interval_ms, default_heartbeat_timeout_ms,
    max_audit_events, max_clock_drift_ppm, max_dropout_frames, max_jitter_ms,
    max_probe_history_per_rig, max_timeline_checkpoints, min_pilot_snr_db, module_ext_key,
    schema_version,
};

fn rig_a_id() -> RigIdentity {
    RigIdentity {
        rig_id: RigId::RigA,
        label: "主舞台机位 A".to_string(),
        audio_interface_name: "Dante-PCIeR-Main".to_string(),
        sample_rate_hz: 48_000,
        buffer_size_samples: 128,
        channel_count: 64,
        network_zone: "dante-primary-vlan10".to_string(),
        firmware_version: "4.2.1".to_string(),
    }
}

fn rig_b_id() -> RigIdentity {
    RigIdentity {
        rig_id: RigId::RigB,
        label: "备舞台机位 B".to_string(),
        audio_interface_name: "Dante-PCIeR-Backup".to_string(),
        sample_rate_hz: 48_000,
        buffer_size_samples: 128,
        channel_count: 64,
        network_zone: "dante-secondary-vlan20".to_string(),
        firmware_version: "4.2.1".to_string(),
    }
}

fn make_director(policy: FailoverPolicy) -> DualRigFailoverDirector {
    match DualRigFailoverDirector::new(policy, rig_a_id(), rig_b_id(), 1_000) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            loop {}
        }
    }
}

fn warm_both_rigs_healthy(director: &mut DualRigFailoverDirector, start_ms: u64, rounds: u64) {
    let mut seq = 1u64;
    for r in 0..rounds {
        let ts = start_ms + r * 20;
        for rig in [RigId::RigA, RigId::RigB] {
            for ch in ProbeChannelKind::all() {
                let sample = ProbeSample::nominal(rig, ch, seq, ts);
                let res = director.ingest_probe(sample);
                assert!(res.is_ok());
                seq += 1;
            }
        }
    }
}

#[test]
fn test_module_accessors_and_defaults() {
    assert_eq!(schema_version(), 1);
    assert_eq!(
        module_ext_key(),
        "live_int_redundant_dual_rig_heartbeat_failover_spec_v1"
    );
    assert_eq!(default_heartbeat_interval_ms(), 20);
    assert_eq!(default_heartbeat_timeout_ms(), 80);
    assert_eq!(default_crossfade_duration_ms(), 8);
    assert_eq!(default_failback_cooldown_ms(), 30_000);
    assert_eq!(max_audit_events(), 512);
    assert_eq!(max_probe_history_per_rig(), 256);
    assert_eq!(max_timeline_checkpoints(), 256);
    assert!((min_pilot_snr_db() - 36.0).abs() < 1e-6);
    assert!((max_clock_drift_ppm() - 25.0).abs() < 1e-6);
    assert!((max_jitter_ms() - 4.5).abs() < 1e-6);
    assert_eq!(max_dropout_frames(), 3);
}

#[test]
fn test_enum_labels_and_roundtrip_codes() {
    assert_eq!(RigId::RigA.other(), RigId::RigB);
    assert_eq!(RigId::RigB.other(), RigId::RigA);
    assert_eq!(RigId::parse_code("RIG_A"), Some(RigId::RigA));
    assert_eq!(RigId::parse_code("B"), Some(RigId::RigB));
    assert_eq!(RigId::parse_code("UNKNOWN"), None);
    assert!(!RigId::RigA.label_zh().is_empty());
    assert!(!RigRole::PrimaryActive.label_zh().is_empty());
    assert!(StandbyReadiness::ArmedHot.can_accept_cut());
    assert!(StandbyReadiness::DegradedArm.can_accept_cut());
    assert!(!StandbyReadiness::Fenced.can_accept_cut());
    assert!(!StandbyReadiness::NotSynced.can_accept_cut());
    assert_eq!(ProbeChannelKind::all().len(), 6);
    for ch in ProbeChannelKind::all() {
        assert!(!ch.as_code().is_empty());
        assert!(!ch.label_zh().is_empty());
    }
    assert_eq!(
        DirectorPhase::parse_code(DirectorPhase::SteadyDualLock.as_code()),
        Some(DirectorPhase::SteadyDualLock)
    );
    assert_eq!(
        DirectorPhase::parse_code(DirectorPhase::Crossfading.as_code()),
        Some(DirectorPhase::Crossfading)
    );
    assert_eq!(DirectorPhase::parse_code("INVALID"), None);
    assert!(!FailoverMode::AutomaticSeamless.label_zh().is_empty());
    assert!(
        !FailoverDecisionKind::ExecuteSeamlessCut
            .label_zh()
            .is_empty()
    );
    assert!(!CrossfadeCurve::EqualPowerSineCosine.label_zh().is_empty());
    assert!(!AlertCode::SplitBrainDetected.label_zh().is_empty());
    assert!(!AuditCategory::FailoverCut.label_zh().is_empty());
}

#[test]
fn test_policy_validation_rejects_bad_configs() {
    let mut p = FailoverPolicy::default_seamless();
    assert!(p.validate().is_ok());

    p.heartbeat_timeout_ms = p.heartbeat_interval_ms;
    assert!(matches!(p.validate(), Err(SpecError::InvalidPolicy(_))));

    let mut p2 = FailoverPolicy::conservative_guarded();
    p2.pilot_tone_freq_hz = 10.0;
    assert!(matches!(p2.validate(), Err(SpecError::InvalidPolicy(_))));

    let mut p3 = FailoverPolicy::manual_broadcast();
    p3.emergency_cut_ms = p3.crossfade_duration_ms + 10;
    assert!(matches!(p3.validate(), Err(SpecError::InvalidPolicy(_))));

    let mut p4 = FailoverPolicy::default_seamless();
    p4.min_standby_health_score = 1500;
    assert!(matches!(p4.validate(), Err(SpecError::InvalidPolicy(_))));

    let mut p5 = FailoverPolicy::default_seamless();
    p5.split_brain_lease_ms = 10;
    assert!(matches!(p5.validate(), Err(SpecError::InvalidPolicy(_))));

    let mut p6 = FailoverPolicy::default_seamless();
    p6.channel_thresholds.clear();
    assert!(matches!(p6.validate(), Err(SpecError::InvalidPolicy(_))));
}

#[test]
fn test_rig_identity_validation_and_compatibility() {
    let mut bad_a = rig_a_id();
    bad_a.sample_rate_hz = 22_050;
    assert!(matches!(
        bad_a.validate(),
        Err(SpecError::InvalidRigIdentity(_))
    ));

    let mut bad_buf = rig_a_id();
    bad_buf.buffer_size_samples = 100;
    assert!(matches!(
        bad_buf.validate(),
        Err(SpecError::InvalidRigIdentity(_))
    ));

    let mut mismatch_b = rig_b_id();
    mismatch_b.sample_rate_hz = 96_000;
    assert!(matches!(
        RigIdentity::verify_pair_compatible(&rig_a_id(), &mismatch_b),
        Err(SpecError::RigConfigMismatch(_))
    ));

    let mut mismatch_ch = rig_b_id();
    mismatch_ch.channel_count = 32;
    assert!(matches!(
        RigIdentity::verify_pair_compatible(&rig_a_id(), &mismatch_ch),
        Err(SpecError::RigConfigMismatch(_))
    ));
}

#[test]
fn test_probe_sample_validation_rejects_non_finite() {
    let mut s = ProbeSample::nominal(RigId::RigA, ProbeChannelKind::AudioPilotTone, 1, 1000);
    assert!(s.validate().is_ok());

    s.latency_ms = f64::NAN;
    assert!(matches!(
        s.validate(),
        Err(SpecError::InvalidProbeSample(_))
    ));

    let mut s2 = ProbeSample::nominal(RigId::RigA, ProbeChannelKind::AudioPilotTone, 2, 1000);
    s2.pilot_snr_db = f64::INFINITY;
    assert!(matches!(
        s2.validate(),
        Err(SpecError::InvalidProbeSample(_))
    ));

    let mut s3 = ProbeSample::nominal(RigId::RigA, ProbeChannelKind::NetworkHeartbeat, 3, 1000);
    s3.packet_loss_permille = 1200;
    assert!(matches!(
        s3.validate(),
        Err(SpecError::InvalidProbeSample(_))
    ));
}

#[test]
fn test_healthy_dual_rig_reaches_steady_dual_lock() {
    let mut director = make_director(FailoverPolicy::default_seamless());
    warm_both_rigs_healthy(&mut director, 1_000, 4);

    assert_eq!(director.active_rig(), RigId::RigA);
    assert_eq!(director.phase(), DirectorPhase::SteadyDualLock);
    assert_eq!(director.rig_state(RigId::RigA).health_score_permille, 1000);
    assert_eq!(director.rig_state(RigId::RigB).health_score_permille, 1000);
    assert_eq!(director.rig_state(RigId::RigB).role, RigRole::HotStandby);
    assert_eq!(
        director.rig_state(RigId::RigB).readiness,
        StandbyReadiness::ArmedHot
    );

    let tick_res = director.tick(1_100);
    assert!(tick_res.is_ok());
    let diag = director.diagnostics(1_100);
    assert_eq!(diag.health_delta_permille, 0);
    assert_eq!(diag.total_cuts, 0);
    assert!(director.verify_invariants().is_ok());
}

#[test]
fn test_heartbeat_timeout_triggers_seamless_failover() {
    let mut director = make_director(FailoverPolicy::default_seamless());
    warm_both_rigs_healthy(&mut director, 1_000, 3);

    for ch in ProbeChannelKind::all() {
        let s = ProbeSample::nominal(RigId::RigB, ch, 500, 1_100);
        assert!(director.ingest_probe(s).is_ok());
    }
    let decision = match director.tick(1_130) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "tick 错误: {}", e);
            return;
        }
    };
    assert_eq!(decision.kind, FailoverDecisionKind::ExecuteSeamlessCut);
    assert_eq!(decision.active_rig, RigId::RigB);
    assert_eq!(decision.trigger, Some(FailoverTrigger::HeartbeatTimeout));
    assert_eq!(director.epoch(), 2);
    assert_eq!(director.fencing_token(), 2);

    let cmds = director.drain_commands();
    assert_eq!(cmds.len(), 1);
    assert_eq!(cmds[0].from_rig, RigId::RigA);
    assert_eq!(cmds[0].to_rig, RigId::RigB);
    assert_eq!(cmds[0].duration_ms, 8);
    assert!(director.drain_commands().is_empty());

    let gains_mid = director.current_crossfade_gains(1_134);
    assert!(gains_mid.is_some());
    if let Some(g) = gains_mid {
        assert!((g.power_sum - 1.0).abs() < 1e-6);
    }

    assert!(director.tick(1_150).is_ok());
    assert!(director.current_crossfade_gains(1_150).is_none());
    assert!(director.verify_invariants().is_ok());
}

#[test]
fn test_pilot_tone_loss_triggers_emergency_cut() {
    let mut director = make_director(FailoverPolicy::default_seamless());
    warm_both_rigs_healthy(&mut director, 1_000, 3);

    let mut bad_pilot =
        ProbeSample::nominal(RigId::RigA, ProbeChannelKind::AudioPilotTone, 900, 1_080);
    bad_pilot.pilot_rms_dbfs = -75.0;
    bad_pilot.pilot_snr_db = 12.0;

    let decision = match director.ingest_probe(bad_pilot) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "ingest 错误: {}", e);
            return;
        }
    };
    assert_eq!(decision.kind, FailoverDecisionKind::ExecuteEmergencyCut);
    assert_eq!(decision.active_rig, RigId::RigB);
    assert_eq!(decision.trigger, Some(FailoverTrigger::PilotToneLoss));
    let cmds = director.drain_commands();
    assert_eq!(cmds.len(), 1);
    assert_eq!(cmds[0].duration_ms, 2);
}

#[test]
fn test_audio_dropout_burst_triggers_emergency_cut() {
    let mut director = make_director(FailoverPolicy::default_seamless());
    warm_both_rigs_healthy(&mut director, 1_000, 3);

    let mut burst =
        ProbeSample::nominal(RigId::RigA, ProbeChannelKind::DanteStreamHealth, 901, 1_080);
    burst.dropout_frames = 5;

    let decision = match director.ingest_probe(burst) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "ingest 错误: {}", e);
            return;
        }
    };
    assert_eq!(decision.kind, FailoverDecisionKind::ExecuteEmergencyCut);
    assert_eq!(decision.active_rig, RigId::RigB);
    assert_eq!(decision.trigger, Some(FailoverTrigger::AudioDropoutBurst));
}

#[test]
fn test_unready_standby_rejects_cut_into_single_rig_emergency() {
    let mut director = make_director(FailoverPolicy::default_seamless());
    for ch in ProbeChannelKind::all() {
        let s = ProbeSample::nominal(RigId::RigA, ch, 1, 1_000);
        assert!(director.ingest_probe(s).is_ok());
    }

    let mut bad_pilot =
        ProbeSample::nominal(RigId::RigA, ProbeChannelKind::AudioPilotTone, 2, 1_020);
    bad_pilot.pilot_snr_db = 8.0;
    let decision = match director.ingest_probe(bad_pilot) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "ingest 错误: {}", e);
            return;
        }
    };
    assert_eq!(decision.kind, FailoverDecisionKind::RejectStandbyUnready);
    assert_eq!(director.active_rig(), RigId::RigA);
    assert_eq!(director.phase(), DirectorPhase::SingleRigEmergency);
    assert!(decision.alerts.contains(&AlertCode::SingleRigOnly));
}

#[test]
fn test_manual_confirm_mode_ack_and_reject_and_expiry() {
    let mut director = make_director(FailoverPolicy::manual_broadcast());
    warm_both_rigs_healthy(&mut director, 1_000, 3);

    let mut bad_pilot =
        ProbeSample::nominal(RigId::RigA, ProbeChannelKind::AudioPilotTone, 50, 1_080);
    bad_pilot.pilot_freq_hz = 19_000.0;
    let req = match director.ingest_probe(bad_pilot) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "ingest 错误: {}", e);
            return;
        }
    };
    assert_eq!(req.kind, FailoverDecisionKind::RequestOperatorConfirm);
    assert_eq!(director.phase(), DirectorPhase::ConfirmPending);
    let conf_id = match req.confirmation {
        Some(c) => c.confirmation_id,
        None => {
            assert!(false, "缺少确认单");
            return;
        }
    };

    let reject_res = director.reject_pending_cut(conf_id, 1_100, "主输出声音监听正常");
    assert!(reject_res.is_ok());
    assert_eq!(director.active_rig(), RigId::RigA);
    assert!(matches!(
        director.confirm_pending_cut(conf_id, 1_120),
        Err(SpecError::ConfirmationNotFound(_))
    ));

    let mut bad_pilot2 =
        ProbeSample::nominal(RigId::RigA, ProbeChannelKind::AudioPilotTone, 51, 1_130);
    bad_pilot2.pilot_snr_db = 10.0;
    let req2 = match director.ingest_probe(bad_pilot2) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "ingest 错误: {}", e);
            return;
        }
    };
    let conf_id2 = match req2.confirmation {
        Some(c) => c.confirmation_id,
        None => {
            assert!(false, "缺少确认单2");
            return;
        }
    };
    let ack = match director.confirm_pending_cut(conf_id2, 1_200) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "确认失败: {}", e);
            return;
        }
    };
    assert_eq!(ack.active_rig, RigId::RigB);
    assert_eq!(ack.kind, FailoverDecisionKind::ExecuteEmergencyCut);
}

#[test]
fn test_locked_mode_suppresses_auto_failover() {
    let mut policy = FailoverPolicy::default_seamless();
    policy.mode = FailoverMode::LockedPrimary;
    let mut director = make_director(policy);
    warm_both_rigs_healthy(&mut director, 1_000, 3);

    let mut bad = ProbeSample::nominal(RigId::RigA, ProbeChannelKind::AudioPilotTone, 100, 1_080);
    bad.pilot_snr_db = 4.0;
    let d = match director.ingest_probe(bad) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "ingest 错误: {}", e);
            return;
        }
    };
    assert_eq!(d.kind, FailoverDecisionKind::HoldCurrent);
    assert_eq!(director.active_rig(), RigId::RigA);
}

#[test]
fn test_crossfade_curves_and_equal_power_conservation() {
    for step in 0..=10 {
        let t = (step as f64) / 10.0;
        let eq = compute_curve_gains(CrossfadeCurve::EqualPowerSineCosine, t);
        assert!((eq.power_sum - 1.0).abs() < 1e-9);
        let lin = compute_curve_gains(CrossfadeCurve::LinearRamp, t);
        assert!((lin.outgoing_gain + lin.incoming_gain - 1.0).abs() < 1e-9);
        let sc = compute_curve_gains(CrossfadeCurve::SCurveSmooth, t);
        assert!((sc.outgoing_gain + sc.incoming_gain - 1.0).abs() < 1e-9);
    }
    let hc_early = compute_curve_gains(CrossfadeCurve::HardCutZeroCross, 0.25);
    assert!((hc_early.outgoing_gain - 1.0).abs() < 1e-9);
    assert!(hc_early.incoming_gain.abs() < 1e-9);
    let hc_late = compute_curve_gains(CrossfadeCurve::HardCutZeroCross, 0.75);
    assert!(hc_late.outgoing_gain.abs() < 1e-9);
    assert!((hc_late.incoming_gain - 1.0).abs() < 1e-9);
}

#[test]
fn test_split_brain_arbitration_and_fencing_release() {
    let mut director = make_director(FailoverPolicy::default_seamless());
    warm_both_rigs_healthy(&mut director, 1_000, 3);

    let renew_ok = director.renew_lease_claim(RigId::RigA, 1, 1_080);
    assert!(renew_ok.is_ok());

    let conflict = match director.renew_lease_claim(RigId::RigB, 1, 1_090) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "仲裁失败: {}", e);
            return;
        }
    };
    assert_eq!(conflict.kind, FailoverDecisionKind::FenceStalePrimary);
    assert_eq!(director.active_rig(), RigId::RigA);
    assert_eq!(
        director.rig_state(RigId::RigB).role,
        RigRole::IsolatedFenced
    );
    assert_eq!(director.split_brain_records().len(), 1);
    assert_eq!(director.diagnostics(1_090).total_split_brains, 1);

    assert!(director.release_fenced_rig(RigId::RigB, 1_120).is_ok());
    assert_eq!(
        director.rig_state(RigId::RigB).role,
        RigRole::StandbyWarming
    );
}

#[test]
fn test_maintenance_mode_and_manual_cut() {
    let mut director = make_director(FailoverPolicy::default_seamless());
    warm_both_rigs_healthy(&mut director, 1_000, 3);

    let cut = match director.set_maintenance_mode(RigId::RigA, true, 1_100) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "维护切机失败: {}", e);
            return;
        }
    };
    assert_eq!(cut.active_rig, RigId::RigB);
    assert_eq!(
        director.rig_state(RigId::RigA).role,
        RigRole::MaintenanceOffline
    );

    assert!(matches!(
        director.set_maintenance_mode(RigId::RigB, true, 1_110),
        Err(SpecError::MaintenanceRejected(_))
    ));

    assert!(
        director
            .set_maintenance_mode(RigId::RigA, false, 1_120)
            .is_ok()
    );
    warm_both_rigs_healthy(&mut director, 1_130, 3);
    let back = match director.request_manual_cut(RigId::RigA, 1_200, "主备演练回切") {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "人工回切失败: {}", e);
            return;
        }
    };
    assert_eq!(back.active_rig, RigId::RigA);
}

#[test]
fn test_auto_failback_after_cooldown() {
    let mut policy = FailoverPolicy::default_seamless();
    policy.allow_auto_failback = true;
    policy.failback_cooldown_ms = 500;
    policy.heartbeat_timeout_ms = 200;
    policy.split_brain_lease_ms = 300;
    let mut director = make_director(policy);
    warm_both_rigs_healthy(&mut director, 1_000, 3);

    let mut bad_a = ProbeSample::nominal(RigId::RigA, ProbeChannelKind::AudioPilotTone, 99, 1_080);
    bad_a.pilot_snr_db = 5.0;
    let cut = director.ingest_probe(bad_a);
    assert!(cut.is_ok());
    assert_eq!(director.active_rig(), RigId::RigB);

    warm_both_rigs_healthy(&mut director, 1_200, 4);
    assert_eq!(director.active_rig(), RigId::RigB);
    assert!(director.diagnostics(1_260).failback_remaining_ms > 0);

    warm_both_rigs_healthy(&mut director, 1_550, 3);
    let fb = match director.tick(1_600) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "回切 tick 失败: {}", e);
            return;
        }
    };
    assert_eq!(fb.active_rig, RigId::RigA);
    assert_eq!(fb.trigger, Some(FailoverTrigger::AutoFailbackCooldown));
}

#[test]
fn test_checkpoint_kv_roundtrip_and_audit_report() {
    let mut director = make_director(FailoverPolicy::default_seamless());
    warm_both_rigs_healthy(&mut director, 1_000, 3);
    let cp = director.capture_checkpoint(1_100);
    let encoded = cp.encode_kv();
    let decoded = match DirectorCheckpoint::decode_kv(&encoded) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "解码失败: {}", e);
            return;
        }
    };
    assert_eq!(decoded, cp);

    assert!(matches!(
        DirectorCheckpoint::decode_kv("schema=99\nactive_rig=RIG_A"),
        Err(SpecError::CodecFormatError(_))
    ));
    let status = director.format_status_zh(1_100);
    assert!(status.contains("主机位 A"));
    let report = director.format_audit_report_zh(5);
    assert!(!report.is_empty());
    assert_eq!(
        director.rig_state(RigId::RigA).overall_verdict,
        ProbeVerdict::Healthy
    );
    assert!(director.probe_history(RigId::RigA).len() > 0);
}
