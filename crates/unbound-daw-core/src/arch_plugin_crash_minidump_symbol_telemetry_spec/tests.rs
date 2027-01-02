use super::*;

fn sample_plugin_build_id() -> BuildId {
    BuildId::new("A1B2C3D4E5F60718").unwrap_or_else(|_| unreachable!())
}

fn sample_host_build_id() -> BuildId {
    BuildId::new("1122334455667788").unwrap_or_else(|_| unreachable!())
}

fn sample_sys_build_id() -> BuildId {
    BuildId::new("deadbeefcafebabe").unwrap_or_else(|_| unreachable!())
}

fn build_sample_repo() -> SymbolRepository {
    let mut repo = SymbolRepository::new();
    let plugin_pkg = SymbolPackage::build(
        sample_plugin_build_id(),
        SymbolFormat::Pdb,
        SymbolTrustLevel::OfficialSigned,
        vec![
            SymbolEntry {
                relative_addr: 0x1000,
                size_bytes: 0x400,
                symbol_name: "acme::DspFilter<float>::process_block+0x12".to_string(),
                source_file: Some("C:\\Users\\alice\\src\\dsp_filter.cpp".to_string()),
                line_number: Some(142),
                inlined: false,
            },
            SymbolEntry {
                relative_addr: 0x2000,
                size_bytes: 0x200,
                symbol_name: "acme::FilterState::reset".to_string(),
                source_file: Some("/home/bob/dsp/state.cpp".to_string()),
                line_number: Some(33),
                inlined: false,
            },
        ],
    );
    assert!(plugin_pkg.is_ok());
    if let Ok(pkg) = plugin_pkg {
        assert!(repo.register_package(pkg).is_ok());
    }
    let host_pkg = SymbolPackage::build(
        sample_host_build_id(),
        SymbolFormat::Pdb,
        SymbolTrustLevel::OfficialSigned,
        vec![SymbolEntry {
            relative_addr: 0x0500,
            size_bytes: 0x300,
            symbol_name: "daw::PluginHostBridge::invoke_process::h0123456789abcdef".to_string(),
            source_file: Some("/Users/dev/host/bridge.rs".to_string()),
            line_number: Some(88),
            inlined: false,
        }],
    );
    assert!(host_pkg.is_ok());
    if let Ok(pkg) = host_pkg {
        assert!(repo.register_package(pkg).is_ok());
    }
    repo
}

fn build_plugin_crash_snapshot(event_id: &str, ts_ms: u64, plugin_offset: u64) -> MinidumpSnapshot {
    let mut loaded_plugin_ids = BTreeSet::new();
    loaded_plugin_ids.insert("acme.filter".to_string());
    let mut extra_tags = BTreeMap::new();
    extra_tags.insert("audio_backend".to_string(), "wasapi_exclusive".to_string());
    extra_tags.insert(
        "secret_project_path".to_string(),
        "C:\\Users\\alice\\Desktop\\Secret.udaw".to_string(),
    );
    MinidumpSnapshot {
        header: MinidumpHeader {
            event_id: event_id.to_string(),
            timestamp_ms: ts_ms,
            os: PlatformOs::Windows,
            arch: PlatformArch::X86_64,
            host_version: "1.4.2".to_string(),
            signal: CrashSignal::AccessViolation,
            fault_address: Some(0xdead),
            thread_role: ThreadRole::AudioRealtime,
            isolation_mode: IsolationMode::OutOfProcessSandbox,
            sample_rate_hz: 48_000,
            buffer_size_frames: 256,
            plugin_instance_count: 6,
        },
        modules: vec![
            ModuleDescriptor {
                module_id: "host".to_string(),
                file_name: "C:\\Program Files\\UnboundDAW\\unbound-daw.exe".to_string(),
                plugin_format: None,
                vendor: "Unbound".to_string(),
                product_name: "Unbound DAW".to_string(),
                version: "1.4.2".to_string(),
                build_id: sample_host_build_id(),
                base_address: 0x0040_0000,
                size_bytes: 0x0010_0000,
                is_host_module: true,
                is_system_module: false,
                os: PlatformOs::Windows,
                arch: PlatformArch::X86_64,
            },
            ModuleDescriptor {
                module_id: "plugin_acme".to_string(),
                file_name: "C:\\Users\\alice\\VST3\\AcmeFilter.vst3".to_string(),
                plugin_format: Some(PluginFormat::Vst3),
                vendor: "AcmeAudio".to_string(),
                product_name: "AcmeFilter".to_string(),
                version: "2.1.0".to_string(),
                build_id: sample_plugin_build_id(),
                base_address: 0x1000_0000,
                size_bytes: 0x0005_0000,
                is_host_module: false,
                is_system_module: false,
                os: PlatformOs::Windows,
                arch: PlatformArch::X86_64,
            },
            ModuleDescriptor {
                module_id: "sys_ntdll".to_string(),
                file_name: "C:\\Windows\\System32\\ntdll.dll".to_string(),
                plugin_format: None,
                vendor: "Microsoft".to_string(),
                product_name: "NT Layer".to_string(),
                version: "10.0".to_string(),
                build_id: sample_sys_build_id(),
                base_address: 0x7ff0_0000,
                size_bytes: 0x0020_0000,
                is_host_module: false,
                is_system_module: true,
                os: PlatformOs::Windows,
                arch: PlatformArch::X86_64,
            },
        ],
        frames: vec![
            RawStackFrame {
                frame_index: 0,
                instruction_ptr: 0x7ff0_0100,
                return_addr: None,
                module_hint: None,
                is_signal_handler: true,
                is_leaf: true,
            },
            RawStackFrame {
                frame_index: 1,
                instruction_ptr: 0x1000_0000 + plugin_offset,
                return_addr: Some(0x0040_0520),
                module_hint: None,
                is_signal_handler: false,
                is_leaf: false,
            },
            RawStackFrame {
                frame_index: 2,
                instruction_ptr: 0x0040_0520,
                return_addr: Some(0x7ff0_0500),
                module_hint: None,
                is_signal_handler: false,
                is_leaf: false,
            },
        ],
        loaded_plugin_ids,
        extra_tags,
    }
}

#[test]
fn test_build_id_and_module_validation() {
    assert!(BuildId::new("ABCDEF0123456789").is_ok());
    let err = BuildId::new("bad!id");
    assert!(matches!(
        err,
        Err(SymbolTelemetryError::InvalidBuildId { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("构建标识"));
    }

    let conflict = ModuleDescriptor {
        module_id: "bad_mod".to_string(),
        file_name: "bad.vst3".to_string(),
        plugin_format: Some(PluginFormat::Clap),
        vendor: "V".to_string(),
        product_name: "P".to_string(),
        version: "1.0".to_string(),
        build_id: sample_plugin_build_id(),
        base_address: 0x1000,
        size_bytes: 0x100,
        is_host_module: true,
        is_system_module: false,
        os: PlatformOs::Linux,
        arch: PlatformArch::X86_64,
    };
    assert!(matches!(
        conflict.validate(),
        Err(SymbolTelemetryError::ModuleConflict { .. })
    ));
}

#[test]
fn test_symbol_repository_trust_level_and_lookup() {
    let mut repo = build_sample_repo();
    let lower_pkg = SymbolPackage::build(
        sample_plugin_build_id(),
        SymbolFormat::BreakpadSym,
        SymbolTrustLevel::Unverified,
        vec![SymbolEntry {
            relative_addr: 0x1000,
            size_bytes: 0x100,
            symbol_name: "unverified_fn".to_string(),
            source_file: None,
            line_number: None,
            inlined: false,
        }],
    );
    assert!(lower_pkg.is_ok());
    if let Ok(pkg) = lower_pkg {
        let replaced = repo.register_package(pkg);
        assert_eq!(replaced, Ok(false));
    }
    let entry = repo.resolve_module_rva(&sample_plugin_build_id(), 0x1050);
    assert!(entry.is_some());
    if let Some(found) = entry {
        assert!(found.symbol_name.contains("process_block"));
    }
    assert!(repo.verify_all().is_ok());
}

#[test]
fn test_symbolication_normalization_and_attribution() {
    let repo = build_sample_repo();
    let snap = build_plugin_crash_snapshot("evt-001", 1_700_000_000_000, 0x1080);
    let frames = symbolicate_snapshot(&snap, &repo, 128);
    assert!(frames.is_ok());
    if let Ok(list) = frames {
        assert_eq!(list.len(), 3);
        assert!(list[0].ignored_for_hash);
        assert!(list[1].is_plugin_module);
        assert!(list[1].is_symbolicated);
        assert_eq!(
            list[1].normalized_symbol,
            "acme::DspFilter<泛型>::process_block"
        );
        assert!(list[2].is_host_module);
        assert!(!list[2].normalized_symbol.contains("h0123456789abcdef"));

        let attr = attribute_crash(&snap.header, &list);
        assert_eq!(attr.confidence, AttributionConfidence::ExactPluginFrame);
        assert_eq!(attr.culprit_plugin.as_deref(), Some("AcmeFilter"));
        assert!(attr.score_bps >= 9_000);
    }
}

#[test]
fn test_fingerprint_stability_across_offsets_in_same_function() {
    let repo = build_sample_repo();
    let cfg = FingerprintConfig::default();
    let snap_a = build_plugin_crash_snapshot("evt-a", 1_700_000_000_100, 0x1020);
    let snap_b = build_plugin_crash_snapshot("evt-b", 1_700_000_000_200, 0x1190);
    let frames_a = symbolicate_snapshot(&snap_a, &repo, 128).unwrap_or_default();
    let frames_b = symbolicate_snapshot(&snap_b, &repo, 128).unwrap_or_default();
    let fp_a = generate_fingerprint(&snap_a.header, &frames_a, &cfg);
    let fp_b = generate_fingerprint(&snap_b.header, &frames_b, &cfg);
    assert!(fp_a.is_ok());
    assert!(fp_b.is_ok());
    if let (Ok(a), Ok(b)) = (fp_a, fp_b) {
        assert_eq!(a.hash_hex, b.hash_hex);
        assert_eq!(a.bucket_signature, b.bucket_signature);
        assert_eq!(a.hash_frame_count, 2);
    }
}

#[test]
fn test_privacy_redaction_and_consent_gate() {
    let mut privacy = PrivacyPolicy::default();
    privacy.consent = ConsentLevel::Disabled;
    let mut reg = TelemetryRegistry::new(privacy, FingerprintConfig::default(), 32)
        .unwrap_or_else(|_| unreachable!());
    let snap = build_plugin_crash_snapshot("evt-disabled", 1_700_000_000_300, 0x1020);
    assert!(matches!(
        reg.ingest_minidump(&snap),
        Err(SymbolTelemetryError::TelemetryRejectedByPolicy { .. })
    ));

    let mut full = PrivacyPolicy::default();
    full.consent = ConsentLevel::FullDiagnostics;
    full.strip_absolute_paths = false;
    full.redact_user_home = true;
    assert!(reg.update_privacy(full).is_ok());
    *reg.symbols_mut() = build_sample_repo();
    let rec = reg.ingest_minidump(&snap);
    assert!(rec.is_ok());
    if let Ok(r) = rec {
        assert!(r.tags.contains_key("audio_backend"));
        assert!(!r.tags.contains_key("secret_project_path"));
        assert!(
            r.frames[1]
                .source_file
                .as_deref()
                .is_some_and(|p| p.starts_with("<用户目录>/"))
        );
    }
}

#[test]
fn test_cluster_aggregation_quarantine_and_audit_summary() {
    let mut reg =
        TelemetryRegistry::new(PrivacyPolicy::default(), FingerprintConfig::default(), 100)
            .unwrap_or_else(|_| unreachable!());
    *reg.symbols_mut() = build_sample_repo();

    let mut fp = String::new();
    for i in 1..=3_u64 {
        let snap = build_plugin_crash_snapshot(&format!("evt-{i}"), 1_700_000_000_000 + i, 0x1040);
        let rec = reg.ingest_minidump(&snap);
        assert!(rec.is_ok());
        if let Ok(r) = rec {
            fp = r.fingerprint.hash_hex;
        }
    }

    let dup = build_plugin_crash_snapshot("evt-1", 1_700_000_000_999, 0x1040);
    assert!(matches!(
        reg.ingest_minidump(&dup),
        Err(SymbolTelemetryError::DuplicateCrashEvent { .. })
    ));

    let cluster = reg.get_cluster(&fp);
    assert!(cluster.is_ok());
    if let Ok(c) = cluster {
        assert_eq!(c.event_count, 3);
        assert!(c.quarantine_recommended);
        assert_eq!(c.severity, SeverityBand::Critical);
    }

    assert!(
        reg.set_cluster_status(&fp, ClusterStatus::ConfirmedPluginBug)
            .is_ok()
    );
    let audit = reg.audit();
    assert!(audit.consistent);
    assert_eq!(audit.total_events, 3);
    assert_eq!(audit.total_clusters, 1);
    assert_eq!(audit.quarantined_cluster_count, 1);
    assert_eq!(audit.checksum_mismatch_events, 0);

    let summary = reg.render_summary_zh();
    assert!(summary.contains("插件崩溃 Minidump 符号遥测与指纹归因摘要"));
    assert!(summary.contains("已确认插件缺陷"));
}
