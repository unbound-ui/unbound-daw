use super::*;

fn sample_env() -> HostEnvironmentInfo {
    HostEnvironmentInfo {
        app_version: "1.4.2".to_owned(),
        schema_version: 7,
        os_platform: OsPlatform::Linux,
        os_version: "6.8.0-generic".to_owned(),
        cpu_arch: "x86_64".to_owned(),
        sample_rate_hz: 48_000,
        buffer_size_frames: 256,
        audio_backend: "JACK".to_owned(),
        active_project_id: "proj_alpha_01".to_owned(),
        active_project_revision: 42,
        safe_mode_active: false,
    }
}

fn sample_artifact(id: &str, kind: ArtifactKind, path: &str, size: u64) -> ArtifactEntry {
    ArtifactEntry {
        artifact_id: id.to_owned(),
        kind,
        relative_path: path.to_owned(),
        byte_size: size,
        digest: fnv1a_64(path.as_bytes()),
        compressed: true,
        redacted: true,
        required_for_triage: kind.default_required(),
    }
}

fn build_sealed_manifest(
    id: &str,
    ts: u64,
    signal: CrashSignalKind,
    plugin_module: Option<&str>,
    plugin_id: Option<&str>,
) -> Result<CrashMinidumpManifest, RecoverySpecError> {
    let mut manifest = CrashMinidumpManifest::new(
        id.to_owned(),
        ts,
        120_000,
        signal,
        Some(0x0040_1200),
        plugin_module.map(str::to_owned),
        sample_env(),
    )?;
    if let (Some(mod_name), Some(pid)) = (plugin_module, plugin_id) {
        manifest.add_module(LoadedModuleRecord {
            module_name: mod_name.to_owned(),
            version: "2.1.0".to_owned(),
            base_address: 0x0040_0000,
            image_size: 0x0001_0000,
            is_third_party_plugin: true,
            plugin_id: Some(pid.to_owned()),
            signed: false,
        })?;
        manifest.add_thread(ThreadSnapshot {
            thread_id: 101,
            name: "audio-rt-0".to_owned(),
            role: ThreadRole::AudioRealtime,
            crashed: true,
            frames: vec![ThreadFrameSummary {
                frame_index: 0,
                module_name: mod_name.to_owned(),
                symbol_name: Some("process_block".to_owned()),
                instruction_offset: 0x1200,
                plugin_id: Some(pid.to_owned()),
                in_audio_callback: true,
            }],
        })?;
    } else {
        manifest.add_thread(ThreadSnapshot {
            thread_id: 101,
            name: "ui-main".to_owned(),
            role: ThreadRole::UiMain,
            crashed: true,
            frames: vec![],
        })?;
    }
    manifest.add_artifact(sample_artifact(
        "art_dump",
        ArtifactKind::MinidumpBinary,
        "dumps/core.dmp",
        4096,
    ))?;
    manifest.add_artifact(sample_artifact(
        "art_env",
        ArtifactKind::EnvironmentSummary,
        "dumps/env.json",
        512,
    ))?;
    manifest.add_artifact(sample_artifact(
        "art_tail",
        ArtifactKind::OperationJournalTail,
        "dumps/journal_tail.log",
        1024,
    ))?;
    manifest.infer_suspected_plugins();
    manifest.seal()?;
    Ok(manifest)
}

fn sample_plugin(id: &str, format: PluginFormat, signed: bool) -> PluginDescriptor {
    PluginDescriptor {
        plugin_id: id.to_owned(),
        display_name: format!("插件-{id}"),
        vendor: "示例厂商".to_owned(),
        version: "1.0.0".to_owned(),
        format,
        binary_module_name: format!("{id}.so"),
        signed,
        bypass_supported: true,
    }
}

fn sample_anchor(seq: u64, ts: u64, epoch: u64, chain_hash: u64) -> CheckpointAnchor {
    CheckpointAnchor {
        checkpoint_id: format!("chk_{epoch}_{seq}"),
        epoch,
        last_sequence: seq,
        chain_hash,
        timestamp_ms: ts,
        project_revision: 10,
        state_digest: ReplayStateModel::new().state_digest(),
        verified: true,
    }
}

fn build_journal_chain(
    epoch: u64,
    start_seq: u64,
    start_ts: u64,
    seed_hash: u64,
) -> Vec<JournalRecord> {
    let mut prev = seed_hash;
    let r1 = JournalRecord::new_sealed(
        start_seq + 1,
        start_ts + 10,
        epoch,
        JournalOpKind::TrackCreate,
        "trk_vocal".to_owned(),
        "主唱轨".to_owned(),
        prev,
        None,
    );
    prev = r1.record_checksum;
    let r2 = JournalRecord::new_sealed(
        start_seq + 2,
        start_ts + 20,
        epoch,
        JournalOpKind::MixerVolumeSet,
        "trk_vocal".to_owned(),
        "-300".to_owned(),
        prev,
        None,
    );
    prev = r2.record_checksum;
    let r3 = JournalRecord::new_sealed(
        start_seq + 3,
        start_ts + 30,
        epoch,
        JournalOpKind::PluginInsert,
        "inst_reverb_1".to_owned(),
        "plugin.bad_reverb".to_owned(),
        prev,
        Some("plugin.bad_reverb".to_owned()),
    );
    prev = r3.record_checksum;
    let r4 = JournalRecord::new_sealed(
        start_seq + 4,
        start_ts + 40,
        epoch,
        JournalOpKind::TempoChange,
        "project".to_owned(),
        "128000".to_owned(),
        prev,
        None,
    );
    vec![r1, r2, r3, r4]
}

#[test]
fn manifest_seal_verify_and_tamper_detection() -> Result<(), RecoverySpecError> {
    let mut manifest = build_sealed_manifest(
        "m_001",
        1_000_000,
        CrashSignalKind::PluginHostFault,
        Some("bad_reverb.so"),
        Some("plugin.bad_reverb"),
    )?;
    assert!(manifest.verify_integrity().is_ok());
    assert!(manifest.suspected_plugin_ids.contains("plugin.bad_reverb"));
    assert_eq!(manifest.total_artifact_bytes(), 5632);
    assert!(manifest.missing_required_artifacts().is_empty());
    let text = manifest.export_canonical_text();
    assert!(text.contains("MANIFEST_ID=m_001"));
    assert!(text.contains("SIGNAL=PLUGIN_HOST_FAULT"));
    manifest.uptime_ms = 999;
    assert!(matches!(
        manifest.verify_integrity(),
        Err(RecoverySpecError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn manifest_rejects_invalid_paths_and_env() -> Result<(), RecoverySpecError> {
    let mut env = sample_env();
    env.sample_rate_hz = 100;
    assert!(matches!(
        CrashMinidumpManifest::new(
            "m_bad_env".to_owned(),
            1000,
            500,
            CrashSignalKind::AbortSignal,
            None,
            None,
            env
        ),
        Err(RecoverySpecError::OutOfRange { .. })
    ));
    let mut manifest = CrashMinidumpManifest::new(
        "m_bad_path".to_owned(),
        1000,
        500,
        CrashSignalKind::AbortSignal,
        None,
        None,
        sample_env(),
    )?;
    assert!(matches!(
        manifest.add_artifact(sample_artifact(
            "a1",
            ArtifactKind::MinidumpBinary,
            "../escape.dmp",
            128
        )),
        Err(RecoverySpecError::InvalidFormat { .. })
    ));
    assert!(matches!(
        manifest.add_artifact(sample_artifact(
            "a2",
            ArtifactKind::MinidumpBinary,
            "/etc/passwd",
            128
        )),
        Err(RecoverySpecError::InvalidFormat { .. })
    ));
    Ok(())
}

#[test]
fn manifest_missing_required_artifacts_and_triage_summary() -> Result<(), RecoverySpecError> {
    let mut manifest = CrashMinidumpManifest::new(
        "m_partial".to_owned(),
        2_000,
        1_000,
        CrashSignalKind::AudioWatchdogTimeout,
        None,
        None,
        sample_env(),
    )?;
    manifest.add_artifact(sample_artifact(
        "art_only_dump",
        ArtifactKind::MinidumpBinary,
        "dumps/only.dmp",
        2048,
    ))?;
    manifest.seal()?;
    let summary = manifest.build_triage_summary();
    assert!(summary.integrity_verified);
    assert_eq!(summary.severity_rank, 4);
    assert!(
        summary
            .missing_required_kinds
            .contains(&ArtifactKind::EnvironmentSummary)
    );
    assert!(
        summary
            .missing_required_kinds
            .contains(&ArtifactKind::OperationJournalTail)
    );
    assert!(summary.headline_zh.contains("音频实时看门狗超时"));
    Ok(())
}

#[test]
fn vault_index_retention_prunes_old_and_respects_pin() -> Result<(), RecoverySpecError> {
    let mut vault = MinidumpVaultIndex::new();
    vault.register_manifest(&build_sealed_manifest(
        "m_old",
        1000,
        CrashSignalKind::Unknown,
        None,
        None,
    )?)?;
    vault.register_manifest(&build_sealed_manifest(
        "m_pinned",
        1500,
        CrashSignalKind::Unknown,
        None,
        None,
    )?)?;
    vault.register_manifest(&build_sealed_manifest(
        "m_new",
        5000,
        CrashSignalKind::Unknown,
        None,
        None,
    )?)?;
    vault.set_pinned("m_pinned", true)?;
    let policy = MinidumpRetentionPolicy {
        max_dumps: 2,
        max_total_bytes: 100_000,
        max_age_ms: 2_000,
        keep_pinned_count: 1,
    };
    let pruned = vault.prune_by_policy(5_500, &policy)?;
    assert_eq!(pruned.removed_ids, vec!["m_old".to_owned()]);
    assert_eq!(pruned.reclaimed_bytes, 5632);
    assert!(vault.get("m_pinned").is_some());
    assert!(vault.get("m_new").is_some());
    Ok(())
}

#[test]
fn safe_mode_registry_quarantines_repeat_crasher() -> Result<(), RecoverySpecError> {
    let mut reg = SafeModeRegistry::new();
    reg.register_plugin(sample_plugin(
        "plugin.bad_reverb",
        PluginFormat::Vst3,
        false,
    ))?;
    reg.register_plugin(sample_plugin(
        "builtin.eq",
        PluginFormat::InternalBuiltin,
        true,
    ))?;
    let cfg = SafeModeConfig::default_config();
    let m1 = build_sealed_manifest(
        "m_crash_1",
        10_000,
        CrashSignalKind::PluginHostFault,
        Some("plugin.bad_reverb.so"),
        Some("plugin.bad_reverb"),
    )?;
    reg.record_crash_from_manifest(&m1, &cfg)?;
    assert!(matches!(
        reg.quarantine_entry("plugin.bad_reverb")
            .map(|e| e.risk_level),
        Some(PluginRiskLevel::Watchlist)
    ));
    let m2 = build_sealed_manifest(
        "m_crash_2",
        20_000,
        CrashSignalKind::AudioWatchdogTimeout,
        Some("plugin.bad_reverb.so"),
        Some("plugin.bad_reverb"),
    )?;
    reg.record_crash_from_manifest(&m2, &cfg)?;
    assert!(matches!(
        reg.quarantine_entry("plugin.bad_reverb")
            .map(|e| e.risk_level),
        Some(PluginRiskLevel::Quarantined)
    ));
    let instances = vec![
        PluginInstanceRef {
            instance_id: "inst_1".to_owned(),
            plugin_id: "plugin.bad_reverb".to_owned(),
            track_id: "trk_1".to_owned(),
            slot_index: 0,
            was_bypassed: false,
        },
        PluginInstanceRef {
            instance_id: "inst_2".to_owned(),
            plugin_id: "builtin.eq".to_owned(),
            track_id: "trk_1".to_owned(),
            slot_index: 1,
            was_bypassed: false,
        },
    ];
    let decision = reg.plan_reopen(&cfg, 256, &instances, 25_000)?;
    assert!(decision.enter_safe_mode);
    assert_eq!(
        decision.chosen_profile,
        SafeModeProfile::DisableAllThirdParty
    );
    assert!(decision.blocked_plugins.contains_key("plugin.bad_reverb"));
    assert!(decision.allowed_plugins.contains("builtin.eq"));
    assert!(decision.bypassed_instances.contains_key("inst_1"));
    assert!(!decision.bypassed_instances.contains_key("inst_2"));
    assert_eq!(decision.effective_buffer_frames, 512);
    Ok(())
}

#[test]
fn safe_mode_manual_block_expire_and_transition_guard() -> Result<(), RecoverySpecError> {
    let mut reg = SafeModeRegistry::new();
    reg.manual_block("plugin.temp", false, Some(5000))?;
    reg.manual_block("plugin.perm", true, None)?;
    assert_eq!(reg.list_quarantined().len(), 2);
    let expired = reg.expire_quarantines(6000);
    assert_eq!(expired, vec!["plugin.temp".to_owned()]);
    assert_eq!(reg.list_quarantined().len(), 1);
    reg.clear_block("plugin.perm")?;
    assert!(reg.list_quarantined().is_empty());
    reg.transition_profile(SafeModeProfile::DiagnosticDryRun)?;
    assert!(matches!(
        reg.transition_profile(SafeModeProfile::Disabled),
        Err(RecoverySpecError::UnsafeModeTransition { .. })
    ));
    Ok(())
}

#[test]
fn journal_replay_clean_and_compact_checkpoint() -> Result<(), RecoverySpecError> {
    let engine = JournalReplayEngine::new();
    let anchor = sample_anchor(10, 1000, 1, 0x1234_5678);
    let records = build_journal_chain(1, 10, 1000, anchor.chain_hash);
    let cfg = ReplayValidationConfig::default_config();
    let (state, report) = engine.replay_from_checkpoint(
        &anchor,
        &records,
        &cfg,
        &BTreeSet::new(),
        ReplayStateModel::new(),
    )?;
    assert!(report.chain_integrity_ok);
    assert_eq!(report.applied_count, 4);
    assert_eq!(report.skipped_count, 0);
    assert_eq!(report.ending_sequence, 14);
    assert_eq!(
        state.tracks.get("trk_vocal").map(String::as_str),
        Some("主唱轨")
    );
    assert_eq!(state.mixer_volumes.get("trk_vocal"), Some(&-300));
    assert_eq!(state.tempo_bpm_milli, 128_000);
    let next_anchor =
        engine.compact_to_checkpoint("chk_next".to_owned(), 2, 2000, 11, &state, &report)?;
    assert!(next_anchor.validate().is_ok());
    assert_eq!(next_anchor.last_sequence, 14);
    assert_eq!(next_anchor.state_digest, state.state_digest());
    Ok(())
}

#[test]
fn journal_replay_skips_blocked_plugin_and_bad_checksum() -> Result<(), RecoverySpecError> {
    let engine = JournalReplayEngine::new();
    let anchor = sample_anchor(10, 1000, 1, 0xaaaa_bbbb);
    let mut records = build_journal_chain(1, 10, 1000, anchor.chain_hash);
    records[1].payload = "99999".to_owned();
    let mut cfg = ReplayValidationConfig::default_config();
    cfg.verify_chain_hash = false;
    cfg.skip_policy = BadRecordSkipPolicy::SkipCorruptContinue;
    let mut blocked = BTreeSet::new();
    blocked.insert("plugin.bad_reverb".to_owned());
    let (state, report) = engine.replay_from_checkpoint(
        &anchor,
        &records,
        &cfg,
        &blocked,
        ReplayStateModel::new(),
    )?;
    assert!(!report.chain_integrity_ok);
    assert_eq!(report.applied_count, 2);
    assert_eq!(report.skipped_count, 2);
    assert_eq!(state.tracks.len(), 1);
    assert!(state.plugins.is_empty());
    assert_eq!(state.tempo_bpm_milli, 128_000);
    let reasons: Vec<CorruptReason> = report.skipped_records.iter().map(|r| r.reason).collect();
    assert_eq!(
        reasons,
        vec![
            CorruptReason::ChecksumMismatch,
            CorruptReason::BlockedPluginOperation
        ]
    );
    Ok(())
}

#[test]
fn journal_replay_strict_abort_and_truncate_policies() -> Result<(), RecoverySpecError> {
    let engine = JournalReplayEngine::new();
    let anchor = sample_anchor(0, 0, 1, 0xdead_beef);
    let mut records = build_journal_chain(1, 0, 0, anchor.chain_hash);
    records[2].record_checksum ^= 0xff;
    let mut strict_cfg = ReplayValidationConfig::default_config();
    strict_cfg.skip_policy = BadRecordSkipPolicy::StrictAbort;
    assert!(matches!(
        engine.replay_from_checkpoint(
            &anchor,
            &records,
            &strict_cfg,
            &BTreeSet::new(),
            ReplayStateModel::new()
        ),
        Err(RecoverySpecError::ReplayAborted { sequence: 3, .. })
    ));
    let mut trunc_cfg = ReplayValidationConfig::default_config();
    trunc_cfg.skip_policy = BadRecordSkipPolicy::TruncateAtFirstBad;
    let (state, report) = engine.replay_from_checkpoint(
        &anchor,
        &records,
        &trunc_cfg,
        &BTreeSet::new(),
        ReplayStateModel::new(),
    )?;
    assert_eq!(report.applied_count, 2);
    assert_eq!(report.truncated_at_sequence, Some(3));
    assert_eq!(state.tempo_bpm_milli, 120_000);
    Ok(())
}

#[test]
fn journal_replay_budget_exceeded_aborts() -> Result<(), RecoverySpecError> {
    let engine = JournalReplayEngine::new();
    let anchor = sample_anchor(0, 0, 1, 0x1111_2222);
    let mut records = build_journal_chain(1, 0, 0, anchor.chain_hash);
    records[0].record_checksum ^= 1;
    records[1].record_checksum ^= 1;
    records[2].record_checksum ^= 1;
    let mut cfg = ReplayValidationConfig::default_config();
    cfg.verify_chain_hash = false;
    cfg.skip_policy = BadRecordSkipPolicy::SkipCorruptWithBudget {
        max_skipped: 5,
        max_consecutive_skipped: 2,
    };
    assert!(matches!(
        engine.replay_from_checkpoint(
            &anchor,
            &records,
            &cfg,
            &BTreeSet::new(),
            ReplayStateModel::new()
        ),
        Err(RecoverySpecError::ReplayAborted { sequence: 3, .. })
    ));
    Ok(())
}

#[test]
fn journal_replay_dry_run_leaves_state_unchanged() -> Result<(), RecoverySpecError> {
    let engine = JournalReplayEngine::new();
    let anchor = sample_anchor(5, 500, 1, 0x5555_6666);
    let records = build_journal_chain(1, 5, 500, anchor.chain_hash);
    let mut cfg = ReplayValidationConfig::default_config();
    cfg.dry_run_only = true;
    let initial = ReplayStateModel::new();
    let init_digest = initial.state_digest();
    let (state, report) =
        engine.replay_from_checkpoint(&anchor, &records, &cfg, &BTreeSet::new(), initial)?;
    assert!(report.dry_run);
    assert_eq!(report.applied_count, 4);
    assert_eq!(state.state_digest(), init_digest);
    Ok(())
}

#[test]
fn end_to_end_coordinator_recovery_flow() -> Result<(), RecoverySpecError> {
    let mut coordinator = CrashRecoveryCoordinator::new();
    coordinator.safe_mode.register_plugin(sample_plugin(
        "plugin.bad_reverb",
        PluginFormat::Vst3,
        false,
    ))?;
    coordinator.safe_mode.register_plugin(sample_plugin(
        "builtin.eq",
        PluginFormat::InternalBuiltin,
        true,
    ))?;
    let mut safe_cfg = SafeModeConfig::default_config();
    safe_cfg.max_consecutive_plugin_crashes = 1;
    let manifest = build_sealed_manifest(
        "m_e2e",
        10_000,
        CrashSignalKind::PluginHostFault,
        Some("plugin.bad_reverb.so"),
        Some("plugin.bad_reverb"),
    )?;
    let anchor = sample_anchor(0, 100, 1, 0x7777_8888);
    let records = build_journal_chain(1, 0, 100, anchor.chain_hash);
    let instances = vec![PluginInstanceRef {
        instance_id: "inst_reverb_1".to_owned(),
        plugin_id: "plugin.bad_reverb".to_owned(),
        track_id: "trk_vocal".to_owned(),
        slot_index: 0,
        was_bypassed: false,
    }];
    let plan = coordinator.execute_recovery_plan(RecoveryPlanRequest {
        manifest,
        safe_mode_config: safe_cfg,
        replay_config: ReplayValidationConfig::default_config(),
        anchor,
        journal_records: records,
        plugin_instances: instances,
        initial_state: ReplayStateModel::new(),
        now_ms: 12_000,
    })?;
    assert_eq!(plan.status, RecoveryStatus::RecoveredPartialSkipped);
    assert!(plan.safe_mode_decision.enter_safe_mode);
    assert!(
        plan.safe_mode_decision
            .blocked_plugins
            .contains_key("plugin.bad_reverb")
    );
    assert_eq!(plan.replay_report.applied_count, 3);
    assert_eq!(plan.replay_report.skipped_count, 1);
    assert!(!plan.user_advisories.is_empty());
    Ok(())
}

#[test]
fn journal_tail_and_error_display_chinese() {
    let rec = JournalRecord::new_sealed(
        1,
        100,
        1,
        JournalOpKind::TrackCreate,
        "trk_1".to_owned(),
        "鼓组".to_owned(),
        123,
        None,
    );
    let tail = JournalReplayEngine::build_recovery_journal_tail(&[rec], 5);
    assert_eq!(tail.len(), 1);
    assert!(tail[0].contains("有效"));
    assert!(tail[0].contains("创建轨道"));
    let err = RecoverySpecError::PluginBlocked {
        plugin_id: "plugin.x".to_owned(),
        reason: "连续崩溃".to_owned(),
    };
    let rendered = format!("{err}");
    assert!(rendered.contains("插件已被安全模式屏蔽"));
}
