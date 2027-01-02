use super::*;

fn make_asset(
    id: &str,
    path: &str,
    category: AssetCategory,
    origin: AssetOrigin,
    payload: &[u8],
) -> (AssetNode, Vec<u8>) {
    let digest = mix_digest_hex(payload);
    let node = AssetNode::new(id, path, category, origin, payload.len() as u64, digest);
    (node, payload.to_vec())
}

fn build_sample_project() -> (
    DependencyClosureCollector,
    BTreeMap<String, Vec<u8>>,
    Vec<ReferenceSite>,
) {
    let mut collector = DependencyClosureCollector::new();
    let mut payloads = BTreeMap::new();

    let (proj, p_proj) = make_asset(
        "proj_main",
        "/Users/demo/Songs/NightDrive/project.udaw",
        AssetCategory::ProjectDescriptor,
        AssetOrigin::Internal,
        b"udaw-project-descriptor-v1",
    );
    let (kick1, p_kick1) = make_asset(
        "sample_kick_a",
        "/Samples/Drums/Kick.wav",
        AssetCategory::Sample,
        AssetOrigin::ExternalUserLibrary,
        b"RIFF-KICK-A-PCM-DATA",
    );
    let (kick2, p_kick2) = make_asset(
        "sample_kick_b",
        "/Samples/Acoustic/Kick.wav",
        AssetCategory::Sample,
        AssetOrigin::ExternalAbsolute,
        b"RIFF-KICK-B-DIFFERENT-PCM",
    );
    let (kick_dup, p_kick_dup) = make_asset(
        "sample_kick_dup",
        "/Cache/Temp/KickCopy.wav",
        AssetCategory::Sample,
        AssetOrigin::TemporaryCache,
        b"RIFF-KICK-A-PCM-DATA",
    );
    let (ir, p_ir) = make_asset(
        "ir_hall",
        "C:\\Studio\\Impulse\\ConcertHall.ir",
        AssetCategory::ImpulseResponse,
        AssetOrigin::ExternalAbsolute,
        b"IR-HALL-CONVOLUTION-KERNEL",
    );
    let (wt, p_wt) = make_asset(
        "wt_saw",
        "/Wavetables/VintageSaw.wt",
        AssetCategory::Wavetable,
        AssetOrigin::ExternalUserLibrary,
        b"WT-VINTAGE-SAW-2048",
    );
    let (factory, p_factory) = make_asset(
        "sys_piano",
        "/Factory/GrandPiano.sf2",
        AssetCategory::Sample,
        AssetOrigin::SystemFactory,
        b"FACTORY-PIANO-BANK",
    );
    let (unused, p_unused) = make_asset(
        "unused_snare",
        "/Samples/Unused/Snare.wav",
        AssetCategory::AudioClip,
        AssetOrigin::ExternalUserLibrary,
        b"UNUSED-SNARE-BYTES",
    );

    let items = vec![
        (proj, p_proj),
        (kick1, p_kick1),
        (kick2, p_kick2),
        (kick_dup, p_kick_dup),
        (ir, p_ir),
        (wt, p_wt),
        (factory, p_factory),
        (unused, p_unused),
    ];

    for (node, data) in items {
        payloads.insert(node.asset_id.clone(), data);
        let res = collector.register_node(node);
        assert!(res.is_ok());
    }

    assert!(
        collector
            .add_edge(AssetDependencyEdge::new(
                "proj_main",
                "sample_kick_a",
                "drum_rack",
                true
            ))
            .is_ok()
    );
    assert!(
        collector
            .add_edge(AssetDependencyEdge::new(
                "proj_main",
                "sample_kick_b",
                "drum_rack",
                true
            ))
            .is_ok()
    );
    assert!(
        collector
            .add_edge(AssetDependencyEdge::new(
                "proj_main",
                "sample_kick_dup",
                "layered_kick",
                true
            ))
            .is_ok()
    );
    assert!(
        collector
            .add_edge(AssetDependencyEdge::new(
                "proj_main",
                "ir_hall",
                "reverb_send",
                true
            ))
            .is_ok()
    );
    assert!(
        collector
            .add_edge(AssetDependencyEdge::new(
                "proj_main",
                "wt_saw",
                "synth_osc",
                true
            ))
            .is_ok()
    );
    assert!(
        collector
            .add_edge(AssetDependencyEdge::new(
                "proj_main",
                "sys_piano",
                "factory_ref",
                false
            ))
            .is_ok()
    );

    let sites = vec![
        ReferenceSite::new(
            "site_kick_a",
            "proj_main",
            "Project/project.udaw",
            "sample_kick_a",
            "/Samples/Drums/Kick.wav",
            "tracks[0].clips[0].path",
        ),
        ReferenceSite::new(
            "site_kick_b",
            "proj_main",
            "Project/project.udaw",
            "sample_kick_b",
            "/Samples/Acoustic/Kick.wav",
            "tracks[0].clips[1].path",
        ),
        ReferenceSite::new(
            "site_kick_dup",
            "proj_main",
            "Project/project.udaw",
            "sample_kick_dup",
            "/Cache/Temp/KickCopy.wav",
            "tracks[1].clips[0].path",
        ),
        ReferenceSite::new(
            "site_ir",
            "proj_main",
            "Project/project.udaw",
            "ir_hall",
            "C:\\Studio\\Impulse\\ConcertHall.ir",
            "buses[0].reverb.ir_path",
        ),
        ReferenceSite::new(
            "site_wt",
            "proj_main",
            "Project/project.udaw",
            "wt_saw",
            "/Wavetables/VintageSaw.wt",
            "tracks[2].synth.wt_path",
        ),
    ];

    (collector, payloads, sites)
}

#[test]
fn test_error_display_and_labels_are_simplified_chinese() {
    let err = ArchiveError::new(
        ArchiveErrorCode::PathEscape,
        "../secret.wav",
        "禁止访问上级目录",
    );
    let rendered = err.to_string();
    assert!(rendered.contains("路径越界逃逸出归档根目录"));
    assert!(rendered.contains("../secret.wav"));
    assert!(rendered.contains("禁止访问上级目录"));
    let empty_subject = ArchiveError::new(ArchiveErrorCode::EmptyInput, "", "输入为空");
    assert!(empty_subject.to_string().starts_with("[归档输入为空]"));
    assert_eq!(AssetCategory::AudioClip.label(), "音频片段");
    assert_eq!(AssetCategory::Sample.bucket_dir(), "Samples");
    assert_eq!(
        AssetCategory::from_extension("FLAC"),
        AssetCategory::AudioClip
    );
    assert_eq!(
        AssetCategory::from_extension("ir"),
        AssetCategory::ImpulseResponse
    );
    assert_eq!(
        AssetCategory::from_extension("unknown"),
        AssetCategory::Other
    );
    assert!(AssetCategory::Wavetable.is_binary_media());
    assert!(!AssetCategory::Metadata.is_binary_media());
    assert!(!AssetOrigin::SystemFactory.should_collect_by_default());
    assert!(AssetOrigin::ExternalUserLibrary.should_collect_by_default());
    assert_eq!(AssetOrigin::TemporaryCache.label(), "临时缓存");
    assert_eq!(CollisionStrategy::FolderPrefix.label(), "源目录前缀消歧");
    assert_eq!(
        IntegrityIssueCode::DigestMismatch.label(),
        "文件内容摘要不一致"
    );
    assert_eq!(
        RollbackActionKind::ReleaseBundleLock.label(),
        "释放归档目录锁"
    );
}

#[test]
fn test_policy_and_layout_validation() {
    let default_policy = ArchivePolicy::default();
    assert!(default_policy.validate().is_ok());
    let strict = ArchivePolicy::strict_portable();
    assert!(strict.validate().is_ok());
    assert!(strict.collect_system_factory);

    let mut bad = ArchivePolicy::default();
    bad.max_asset_count = 0;
    assert_eq!(
        bad.validate().err().map(|e| e.code),
        Some(ArchiveErrorCode::CountLimitExceeded)
    );
    bad.max_asset_count = 10;
    bad.max_bundle_bytes = 0;
    assert_eq!(
        bad.validate().err().map(|e| e.code),
        Some(ArchiveErrorCode::SizeLimitExceeded)
    );
    bad.max_bundle_bytes = 1024;
    bad.max_dependency_depth = 0;
    assert_eq!(
        bad.validate().err().map(|e| e.code),
        Some(ArchiveErrorCode::DepthLimitExceeded)
    );
    bad.max_dependency_depth = 4;
    bad.max_segment_len = 8;
    assert_eq!(
        bad.validate().err().map(|e| e.code),
        Some(ArchiveErrorCode::InvalidPath)
    );
    bad.max_segment_len = 32;
    bad.max_path_len = 16;
    assert_eq!(
        bad.validate().err().map(|e| e.code),
        Some(ArchiveErrorCode::InvalidPath)
    );
    bad.max_path_len = 64;
    bad.schema_version = 0;
    assert_eq!(
        bad.validate().err().map(|e| e.code),
        Some(ArchiveErrorCode::ManifestSchemaMismatch)
    );

    let layout = BundleLayoutConfig::default();
    assert!(layout.validate().is_ok());
    assert_eq!(layout.project_relative_path(), "Project/project.udaw");
    assert_eq!(layout.manifest_relative_path(), "bundle_manifest.json");
}

#[test]
fn test_digest_helpers_and_verification() {
    let data_a = b"unbound-daw-audio-frame-001";
    let data_b = b"unbound-daw-audio-frame-002";
    assert_ne!(fnv1a_64(data_a), fnv1a_64(data_b));
    assert_ne!(crc32_ieee(data_a), crc32_ieee(data_b));
    let hex_a = mix_digest_hex(data_a);
    assert_eq!(hex_a.len(), 24);
    assert!(verify_digest_pair(data_a, &hex_a));
    assert!(verify_digest_pair(data_a, &hex_a.to_ascii_uppercase()));
    assert!(!verify_digest_pair(data_b, &hex_a));
}

#[test]
fn test_path_normalization_sanitization_and_relative_math() {
    assert_eq!(
        normalize_posix_path("C:\\Studio\\Audio\\.\\Drum\\..\\Kick.wav").ok(),
        Some("/Studio/Audio/Kick.wav".to_string())
    );
    assert_eq!(
        normalize_posix_path(&format!("Samples{s}{s}Acoustic{s}{s}{s}Snare.wav", s = '/')).ok(),
        Some("Samples/Acoustic/Snare.wav".to_string())
    );
    assert_eq!(
        ensure_relative_inside_root("../escape.wav")
            .err()
            .map(|e| e.code),
        Some(ArchiveErrorCode::PathEscape)
    );
    assert_eq!(
        ensure_relative_inside_root("/abs/file.wav")
            .err()
            .map(|e| e.code),
        Some(ArchiveErrorCode::PathEscape)
    );
    assert!(is_windows_reserved_name("CON.wav"));
    assert!(is_windows_reserved_name("lpt1.ir"));
    assert!(!is_windows_reserved_name("console.wav"));
    assert_eq!(
        sanitize_path_segment("CON.wav", 64).ok(),
        Some("_CON.wav".to_string())
    );
    assert_eq!(
        sanitize_path_segment("bad:name*with?.wav", 64).ok(),
        Some("bad_name_with_.wav".to_string())
    );
    assert_eq!(
        compute_relative_path("Project", "Samples/Kick.wav").ok(),
        Some("../Samples/Kick.wav".to_string())
    );
    assert_eq!(
        compute_relative_path("Samples/Drums", "Samples/Kick.wav").ok(),
        Some("../Kick.wav".to_string())
    );
    assert!(paths_equal_under_policy(
        "Samples/Kick.wav",
        "samples/kick.WAV",
        PlatformSensitivity::CaseInsensitive
    ));
    assert!(!paths_equal_under_policy(
        "Samples/Kick.wav",
        "samples/kick.WAV",
        PlatformSensitivity::CaseSensitive
    ));
    assert_eq!(file_name_of("C:\\a\\b\\c.wav"), "c.wav");
    assert_eq!(parent_folder_hint("/Samples/Drums/Kick.wav"), "Drums");
}

#[test]
fn test_dependency_closure_collection_pruning_and_cycle_detection() {
    let (collector, _payloads, _sites) = build_sample_project();
    assert_eq!(collector.node_count(), 8);
    assert_eq!(collector.edge_count(), 6);
    assert!(collector.node("proj_main").is_some());

    let policy = ArchivePolicy::default();
    let closure = collector
        .collect_closure(&["proj_main".to_string()], &policy)
        .ok();
    assert!(closure.is_some());
    let closure = closure.unwrap_or_else(|| ClosureResult {
        collected_ids: Vec::new(),
        collected_nodes: Vec::new(),
        skipped_system_ids: BTreeSet::new(),
        pruned_unused_ids: BTreeSet::new(),
        missing_asset_ids: BTreeSet::new(),
        total_bytes: 0,
        unique_digest_bytes: 0,
        max_depth_reached: 0,
        cycle_edges: Vec::new(),
    });
    assert_eq!(closure.collected_nodes.len(), 6);
    assert!(closure.skipped_system_ids.contains("sys_piano"));
    assert!(closure.pruned_unused_ids.contains("unused_snare"));
    assert!(closure.dedup_savings_bytes() > 0);
    assert_eq!(
        closure.count_by_category().get(&AssetCategory::Sample),
        Some(&3)
    );
    assert!(
        closure
            .bytes_by_category()
            .contains_key(&AssetCategory::ImpulseResponse)
    );

    let mut cyc = DependencyClosureCollector::new();
    let (a, _) = make_asset(
        "a",
        "/a.preset",
        AssetCategory::Preset,
        AssetOrigin::Internal,
        b"a",
    );
    let (b, _) = make_asset(
        "b",
        "/b.preset",
        AssetCategory::Preset,
        AssetOrigin::Internal,
        b"b",
    );
    assert!(cyc.register_node(a).is_ok());
    assert!(cyc.register_node(b).is_ok());
    assert!(
        cyc.add_edge(AssetDependencyEdge::new("a", "b", "ref", true))
            .is_ok()
    );
    assert!(
        cyc.add_edge(AssetDependencyEdge::new("b", "a", "ref", true))
            .is_ok()
    );
    let cyc_err = cyc.collect_closure(&["a".to_string()], &policy).err();
    assert_eq!(
        cyc_err.map(|e| e.code),
        Some(ArchiveErrorCode::DependencyCycle)
    );

    let mut miss = DependencyClosureCollector::new();
    let (root, _) = make_asset(
        "r",
        "/r.udaw",
        AssetCategory::ProjectDescriptor,
        AssetOrigin::Internal,
        b"root",
    );
    let (ghost, _) = make_asset(
        "g",
        "/g.wav",
        AssetCategory::AudioClip,
        AssetOrigin::ExternalAbsolute,
        b"ghost",
    );
    assert!(miss.register_node(root).is_ok());
    assert!(miss.register_node(ghost.with_availability(false)).is_ok());
    assert!(
        miss.add_edge(AssetDependencyEdge::new("r", "g", "audio", true))
            .is_ok()
    );
    let miss_err = miss.collect_closure(&["r".to_string()], &policy).err();
    assert_eq!(
        miss_err.map(|e| e.code),
        Some(ArchiveErrorCode::MissingAsset)
    );
}

#[test]
fn test_collision_resolution_strategies_and_deduplication() {
    let (n1, _) = make_asset(
        "k1",
        "/LibA/Kick.wav",
        AssetCategory::Sample,
        AssetOrigin::ExternalUserLibrary,
        b"kick-content-1",
    );
    let (n2, _) = make_asset(
        "k2",
        "/LibB/kick.wav",
        AssetCategory::Sample,
        AssetOrigin::ExternalUserLibrary,
        b"kick-content-2",
    );
    let (n3, _) = make_asset(
        "k3",
        "/LibC/Kick.wav",
        AssetCategory::Sample,
        AssetOrigin::ExternalUserLibrary,
        b"kick-content-1",
    );

    let nodes = vec![n1, n2, n3];
    let mut resolver = CollisionResolver::new();
    let report = resolver.resolve_all(&nodes, &ArchivePolicy::default()).ok();
    assert!(report.is_some());
    if let Some(rep) = report {
        assert_eq!(rep.unique_bundle_files, 2);
        assert_eq!(rep.deduplicated_count, 1);
        assert_eq!(rep.collisions.len(), 2);
        assert!(rep.entries[1].archive_rel_path.contains("LibB_kick"));
        assert_eq!(rep.entries[2].deduplicated_to.as_deref(), Some("k1"));
    }

    let mut num_policy = ArchivePolicy::default();
    num_policy.collision_strategy = CollisionStrategy::NumericSuffix;
    num_policy.deduplicate_identical_content = false;
    let mut num_resolver = CollisionResolver::new();
    let num_rep = num_resolver.resolve_all(&nodes, &num_policy).ok();
    assert!(num_rep.is_some());
    if let Some(rep) = num_rep {
        assert_eq!(rep.unique_bundle_files, 3);
        assert!(rep.entries[1].archive_rel_path.contains("_001"));
        assert!(rep.entries[2].archive_rel_path.contains("_002"));
    }

    let mut dig_policy = ArchivePolicy::default();
    dig_policy.collision_strategy = CollisionStrategy::DigestSuffix;
    dig_policy.deduplicate_identical_content = false;
    let mut dig_resolver = CollisionResolver::new();
    let dig_rep = dig_resolver.resolve_all(&nodes, &dig_policy).ok();
    assert!(dig_rep.is_some());
    if let Some(rep) = dig_rep {
        assert_eq!(rep.unique_bundle_files, 3);
        assert_ne!(
            rep.entries[0].archive_rel_path,
            rep.entries[1].archive_rel_path
        );
    }
}

#[test]
fn test_full_bundle_execution_manifest_integrity_and_tamper_detection() {
    let (collector, payloads, sites) = build_sample_project();
    let orchestrator = ArchiveBundleOrchestrator::new();
    let request = BundleExecutionRequest {
        bundle_id: "bundle-2027-001".to_string(),
        project_name: "NightDrive".to_string(),
        created_epoch_ms: 1_800_000_000_000,
        roots: vec!["proj_main".to_string()],
        sites,
        payloads,
        layout: BundleLayoutConfig::default(),
        policy: ArchivePolicy::default(),
        failure_injection: None,
    };

    let exec_res = orchestrator.execute(&collector, &request);
    assert!(exec_res.is_ok());
    if let Ok(done) = exec_res {
        assert_eq!(done.final_phase, ArchivePhase::Committed);
        assert!(done.integrity_report.passed);
        assert_eq!(done.integrity_report.error_count(), 0);
        assert_eq!(done.integrity_report.warning_count(), 0);
        assert_eq!(done.manifest.header.deduplicated_count, 1);
        assert_eq!(done.manifest.header.total_unique_files, 5);
        assert!(done.rewrite_plan.idempotent_verified);
        assert!(
            done.rewrite_plan
                .lookup_original("../Samples/Kick.wav")
                .is_some()
        );
        let summary = summarize_bundle(&done);
        assert!(summary.contains("bundle-2027-001"));
        assert!(summary.contains("校验通过"));

        let mut tampered_files = done.bundle_files.clone();
        if let Some(first_key) = tampered_files.keys().next().cloned() {
            if let Some(bytes) = tampered_files.get_mut(&first_key) {
                bytes.push(0xaa);
            }
        }
        let verifier = ManifestVerifier::new();
        let bad_report = verifier.verify(
            &done.manifest,
            &tampered_files,
            ArchivePolicy::default().schema_version,
            PlatformSensitivity::CaseInsensitive,
        );
        assert!(!bad_report.passed);
        assert!(bad_report.error_count() >= 2);

        let mut orphan_files = done.bundle_files.clone();
        orphan_files.insert("Assets/orphan.bin".to_string(), vec![1, 2, 3]);
        let orphan_report = verifier.verify(
            &done.manifest,
            &orphan_files,
            ArchivePolicy::default().schema_version,
            PlatformSensitivity::CaseInsensitive,
        );
        assert!(orphan_report.passed);
        assert_eq!(orphan_report.warning_count(), 1);
    }
}

#[test]
fn test_transactional_rollback_and_sticky_partial_failure() {
    let (collector, payloads, sites) = build_sample_project();
    let orchestrator = ArchiveBundleOrchestrator::new();

    for phase in [
        ArchivePhase::Planning,
        ArchivePhase::Staging,
        ArchivePhase::Copying,
        ArchivePhase::Rewriting,
        ArchivePhase::Verifying,
        ArchivePhase::Committing,
    ] {
        let req = BundleExecutionRequest {
            bundle_id: format!("rollback-{}", phase.label()),
            project_name: "NightDrive".to_string(),
            created_epoch_ms: 1_800_000_000_000,
            roots: vec!["proj_main".to_string()],
            sites: sites.clone(),
            payloads: payloads.clone(),
            layout: BundleLayoutConfig::default(),
            policy: ArchivePolicy::default(),
            failure_injection: Some(FailureInjection::at(phase, "模拟阶段故障")),
        };
        let (res, final_phase) = orchestrator.execute_with_rollback_inspection(&collector, &req);
        assert_eq!(
            res.err().map(|e| e.code),
            Some(ArchiveErrorCode::InjectedFailure)
        );
        assert_eq!(final_phase, ArchivePhase::RolledBack);
    }

    let mut tx = ArchiveTransaction::new("tx-sticky", "ArchiveBundle.staging");
    assert!(tx.transition(ArchivePhase::Planning).is_ok());
    assert!(tx.transition(ArchivePhase::Staging).is_ok());
    tx.acquire_lock();
    tx.register_staging_dir();
    assert!(tx.transition(ArchivePhase::Copying).is_ok());
    tx.record_copied_file("Samples/Kick.wav");
    tx.record_copied_file("Samples/Snare.wav");
    assert!(tx.transition(ArchivePhase::Rewriting).is_ok());
    tx.record_reference_rewrite("site_1", "/orig/kick.wav", "../Samples/Kick.wav");
    let partial = tx.rollback(Some("Samples/Kick.wav"));
    assert!(partial.is_ok());
    if let Ok(outcome) = partial {
        assert!(!outcome.is_clean());
        assert!(outcome.lock_released);
        assert!(outcome.remaining_staged_files.contains("Samples/Kick.wav"));
        assert!(!outcome.remaining_staged_files.contains("Samples/Snare.wav"));
        assert_eq!(
            outcome
                .restored_references
                .get("site_1")
                .map(String::as_str),
            Some("/orig/kick.wav")
        );
        assert_eq!(tx.phase, ArchivePhase::Failed);
    }

    let mut committed_tx = ArchiveTransaction::new("tx-done", "ArchiveBundle.staging");
    assert!(committed_tx.transition(ArchivePhase::Planning).is_ok());
    assert!(committed_tx.transition(ArchivePhase::Staging).is_ok());
    assert!(committed_tx.transition(ArchivePhase::Copying).is_ok());
    assert!(committed_tx.transition(ArchivePhase::Rewriting).is_ok());
    assert!(committed_tx.transition(ArchivePhase::Verifying).is_ok());
    assert!(committed_tx.transition(ArchivePhase::Committing).is_ok());
    assert!(committed_tx.transition(ArchivePhase::Committed).is_ok());
    assert!(committed_tx.phase.is_terminal());
    assert_eq!(
        committed_tx.rollback(None).err().map(|e| e.code),
        Some(ArchiveErrorCode::TransactionAlreadyCommitted)
    );
}
