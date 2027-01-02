use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn sample_automation() -> Vec<AutomationMapping> {
    vec![
        AutomationMapping {
            param_id: 101,
            param_name: "低切频率".to_string(),
            lane_id: "lane_hpf_01".to_string(),
            normalized_default: 0.25,
            curve_points_count: 14,
        },
        AutomationMapping {
            param_id: 205,
            param_name: "湿声比例".to_string(),
            lane_id: "lane_mix_02".to_string(),
            normalized_default: 0.35,
            curve_points_count: 8,
        },
    ]
}

fn mk_track(
    id: &str,
    name: &str,
    role: TrackRole,
    parent: Option<&str>,
    slots: &[&str],
    sends: &[&str],
) -> TrackSkeleton {
    TrackSkeleton {
        track_id: id.to_string(),
        display_name: name.to_string(),
        role,
        parent_track_id: parent.map(str::to_string),
        channel_count: 2,
        plugin_slot_ids: slots.iter().map(|s| (*s).to_string()).collect(),
        send_targets: sends.iter().map(|s| (*s).to_string()).collect(),
        initial_gain_db: 0.0,
        initial_pan: 0.0,
    }
}

fn mk_plugin(
    slot_id: &str,
    uid: &str,
    name: &str,
    format: PluginFormat,
    min_version: SchemaVersion,
    is_sampler: bool,
    blob: &[u8],
    assets: &[&str],
) -> PluginDependency {
    PluginDependency {
        slot_id: slot_id.to_string(),
        plugin_uid: uid.to_string(),
        vendor: "UnboundAudio".to_string(),
        plugin_name: name.to_string(),
        format,
        min_version,
        is_sampler,
        state_checksum_fnv64: compute_fnv1a_64(blob),
        state_blob: blob.to_vec(),
        automation_mappings: sample_automation(),
        referenced_asset_ids: assets.iter().map(|s| (*s).to_string()).collect(),
        bypassed: false,
    }
}

fn mk_asset(
    id: &str,
    kind: AssetKind,
    rel: &str,
    data: &[u8],
    required: bool,
    origin: PlatformKind,
) -> AssetEntry {
    AssetEntry {
        asset_id: id.to_string(),
        kind,
        relative_path: rel.to_string(),
        byte_size: 262_144,
        checksum_fnv64: compute_fnv1a_64(data),
        required,
        original_platform: origin,
    }
}

fn run_audit(
    m: &ProjectTemplateBundleManifest,
    h: &HostEnvironment,
    root: &str,
) -> Result<TemplateCompatibilityAuditReport, String> {
    audit_and_plan_template_load(m, h, root, ConflictRenamePolicy::NumericSuffix)
        .map_err(|e| e.to_string())
}

fn build_valid_manifest() -> ProjectTemplateBundleManifest {
    let mut metadata = BTreeMap::new();
    metadata.insert("制作人".to_string(), "星海混音室".to_string());
    ProjectTemplateBundleManifest {
        manifest_id: "tpl-orch-hybrid-001".to_string(),
        template_name: "管弦混音母版".to_string(),
        schema_version: SchemaVersion::new(1, 2, 0),
        author_platform: PlatformKind::MacOs,
        sample_rate_policy: SampleRatePolicy::ResampleOnLoad {
            target_hz: 48_000,
            min_hz: 44_100,
            max_hz: 96_000,
        },
        bit_depth_policy: BitDepthPolicy::Float32,
        tempo_bpm: 124.0,
        time_signature_num: 4,
        time_signature_den: 4,
        tracks: vec![
            mk_track("trk_master", "主输出", TrackRole::MasterBus, None, &[], &[]),
            mk_track(
                "trk_aux_reverb",
                "大厅混响总线",
                TrackRole::AuxBus,
                Some("trk_master"),
                &["slot_conv_reverb"],
                &[],
            ),
            mk_track(
                "trk_piano",
                "主奏钢琴",
                TrackRole::MidiInstrument,
                Some("trk_master"),
                &["slot_piano_sampler"],
                &["trk_aux_reverb"],
            ),
        ],
        plugins: vec![
            mk_plugin(
                "slot_conv_reverb",
                "com.unbound.reverb.conv",
                "穹顶卷积混响",
                PluginFormat::Vst3,
                SchemaVersion::new(2, 1, 0),
                false,
                b"REVERB_PRESET_V1_HALL_LARGE",
                &["asset_ir_hall"],
            ),
            mk_plugin(
                "slot_piano_sampler",
                "com.unbound.sampler.grand",
                "音乐厅三角钢琴采样器",
                PluginFormat::Clap,
                SchemaVersion::new(1, 0, 0),
                true,
                b"SAMPLER_GRAND_PIANO_LAYER_4",
                &["asset_piano_c4"],
            ),
        ],
        assets: vec![
            mk_asset(
                "asset_ir_hall",
                AssetKind::ImpulseResponse,
                "ir\\halls\\concert_hall_a.wav",
                b"IR_HALL_DATA",
                true,
                PlatformKind::Windows,
            ),
            mk_asset(
                "asset_piano_c4",
                AssetKind::AudioSample,
                "samples/piano/grand_c4_vel120.flac",
                b"PIANO_C4_DATA",
                true,
                PlatformKind::MacOs,
            ),
        ],
        metadata,
    }
}

fn build_matching_host(platform: PlatformKind) -> HostEnvironment {
    let mut installed_plugins = BTreeMap::new();
    installed_plugins.insert(
        "com.unbound.reverb.conv".to_string(),
        HostInstalledPlugin {
            plugin_uid: "com.unbound.reverb.conv".to_string(),
            vendor: "UnboundAudio".to_string(),
            plugin_name: "穹顶卷积混响".to_string(),
            format: PluginFormat::Vst3,
            installed_version: SchemaVersion::new(2, 3, 1),
            is_sampler: false,
        },
    );
    installed_plugins.insert(
        "com.unbound.sampler.grand".to_string(),
        HostInstalledPlugin {
            plugin_uid: "com.unbound.sampler.grand".to_string(),
            vendor: "UnboundAudio".to_string(),
            plugin_name: "音乐厅三角钢琴采样器".to_string(),
            format: PluginFormat::Clap,
            installed_version: SchemaVersion::new(1, 4, 0),
            is_sampler: true,
        },
    );
    let mut available_asset_checksums = BTreeMap::new();
    available_asset_checksums.insert(
        "asset_ir_hall".to_string(),
        compute_fnv1a_64(b"IR_HALL_DATA"),
    );
    available_asset_checksums.insert(
        "asset_piano_c4".to_string(),
        compute_fnv1a_64(b"PIANO_C4_DATA"),
    );

    HostEnvironment {
        platform,
        host_schema_version: SchemaVersion::new(1, 4, 0),
        host_sample_rate_hz: 48_000,
        host_bit_depth: BitDepthPolicy::Float32,
        installed_plugins,
        available_asset_checksums,
        existing_template_names: BTreeSet::new(),
    }
}

#[test]
fn test_fully_compatible_manifest_audit_and_windows_remap() -> Result<(), String> {
    let report = run_audit(
        &build_valid_manifest(),
        &build_matching_host(PlatformKind::Windows),
        "D:\\DAW_Templates\\Bundle01",
    )?;
    assert_eq!(report.grade, CompatibilityGrade::FullyCompatible);
    assert!(report.ghost_placeholders.is_empty());
    assert_eq!(
        report
            .remapped_asset_paths
            .get("asset_ir_hall")
            .map(String::as_str),
        Some("D:\\DAW_Templates\\Bundle01\\ir\\halls\\concert_hall_a.wav")
    );
    assert_eq!(
        report
            .remapped_asset_paths
            .get("asset_piano_c4")
            .map(String::as_str),
        Some("D:\\DAW_Templates\\Bundle01\\samples\\piano\\grand_c4_vel120.flac")
    );
    assert!(report.summary_zh().contains("完全兼容"));
    Ok(())
}

#[test]
fn test_cross_platform_path_normalization_and_traversal_defense() {
    let slash_pair = format!("{}{}ir{}hall.wav", "assets", "/", "/");
    assert_eq!(
        normalize_relative_path(&slash_pair).map(|p| p.as_posix().to_string()),
        Ok("assets/ir/hall.wav".to_string())
    );
    for raw in [
        "../secret.key",
        "samples/../../etc/passwd",
        "samples\\..\\windows\\cmd.exe",
    ] {
        assert!(matches!(
            normalize_relative_path(raw),
            Err(BundleManifestError::UnsafeRelativePath(
                _,
                PathSecurityViolation::DirectoryTraversal
            ))
        ));
    }
    for raw in [
        "/etc/hosts",
        "C:\\Windows\\win.ini",
        "\\\\server\\share\\a.wav",
    ] {
        assert!(matches!(
            normalize_relative_path(raw),
            Err(BundleManifestError::UnsafeRelativePath(
                _,
                PathSecurityViolation::AbsoluteOrDrivePath
            ))
        ));
    }
    assert!(matches!(
        normalize_relative_path("samples/CON.wav"),
        Err(BundleManifestError::UnsafeRelativePath(
            _,
            PathSecurityViolation::WindowsReservedDeviceName(_)
        ))
    ));
    assert!(matches!(
        normalize_relative_path("samples/kick."),
        Err(BundleManifestError::UnsafeRelativePath(
            _,
            PathSecurityViolation::TrailingDotOrSpace(_)
        ))
    ));
}

#[test]
fn test_path_remap_with_macro_rules_across_three_platforms() -> Result<(), String> {
    let mut roots = BTreeMap::new();
    roots.insert(
        PlatformKind::Windows,
        "C:\\Users\\Studio\\IRLib".to_string(),
    );
    roots.insert(
        PlatformKind::MacOs,
        "/Users/studio/Library/IRLib".to_string(),
    );
    roots.insert(PlatformKind::Linux, "/home/studio/ir_lib".to_string());
    let rules = vec![PathRemapRule {
        prefix_token: "${USER_IR_LIB}".to_string(),
        target_roots: roots,
    }];

    let win = remap_path_with_rules(
        "${USER_IR_LIB}/cathedral/plate_01.wav",
        PlatformKind::Windows,
        "D:\\Fallback",
        &rules,
    )
    .map_err(|e| e.to_string())?;
    let mac = remap_path_with_rules(
        "${USER_IR_LIB}\\cathedral\\plate_01.wav",
        PlatformKind::MacOs,
        "/tmp/fallback",
        &rules,
    )
    .map_err(|e| e.to_string())?;
    let linux = remap_path_with_rules(
        "${USER_IR_LIB}/cathedral/plate_01.wav",
        PlatformKind::Linux,
        "/tmp/fallback",
        &rules,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(win, "C:\\Users\\Studio\\IRLib\\cathedral\\plate_01.wav");
    assert_eq!(mac, "/Users/studio/Library/IRLib/cathedral/plate_01.wav");
    assert_eq!(linux, "/home/studio/ir_lib/cathedral/plate_01.wav");
    Ok(())
}

#[test]
fn test_case_collision_blocks_windows_and_warns_linux() -> Result<(), String> {
    let mut manifest = build_valid_manifest();
    manifest.assets.push(mk_asset(
        "asset_piano_c4_upper",
        AssetKind::AudioSample,
        "Samples/Piano/Grand_C4_Vel120.flac",
        b"PIANO_C4_UPPER",
        false,
        PlatformKind::Linux,
    ));

    let mut win_host = build_matching_host(PlatformKind::Windows);
    win_host.available_asset_checksums.insert(
        "asset_piano_c4_upper".to_string(),
        compute_fnv1a_64(b"PIANO_C4_UPPER"),
    );
    assert_eq!(
        run_audit(&manifest, &win_host, "D:\\Bundles\\CaseTest")?.grade,
        CompatibilityGrade::IncompatibleBlocked
    );

    let mut linux_host = build_matching_host(PlatformKind::Linux);
    linux_host.available_asset_checksums.insert(
        "asset_piano_c4_upper".to_string(),
        compute_fnv1a_64(b"PIANO_C4_UPPER"),
    );
    let linux_report = run_audit(&manifest, &linux_host, "/opt/bundles/case_test")?;
    assert_eq!(linux_report.grade, CompatibilityGrade::DegradedRecoverable);
    assert_eq!(linux_report.count_by_severity(AuditSeverity::Warning), 1);
    Ok(())
}

#[test]
fn test_missing_plugin_ghost_degradation_and_lossless_restore() -> Result<(), String> {
    let manifest = build_valid_manifest();
    let mut host = build_matching_host(PlatformKind::Linux);
    host.installed_plugins.remove("com.unbound.reverb.conv");

    let report = run_audit(&manifest, &host, "/home/studio/bundles/orch")?;
    assert_eq!(report.grade, CompatibilityGrade::DegradedRecoverable);
    assert_eq!(report.ghost_placeholders.len(), 1);
    let ph = &report.ghost_placeholders[0];
    assert_eq!(ph.reason, DegradationReason::PluginNotInstalled);
    assert_eq!(ph.preserved_state_blob, b"REVERB_PRESET_V1_HALL_LARGE");
    assert_eq!(ph.preserved_automation_mappings.len(), 2);

    let verified: BTreeSet<String> = host.available_asset_checksums.keys().cloned().collect();
    assert!(matches!(
        try_restore_ghost_placeholder(ph, &host, &verified),
        Err(BundleManifestError::GhostRestoreRejected(_, _))
    ));

    host.installed_plugins.insert(
        "com.unbound.reverb.conv".to_string(),
        HostInstalledPlugin {
            plugin_uid: "com.unbound.reverb.conv".to_string(),
            vendor: "UnboundAudio".to_string(),
            plugin_name: "穹顶卷积混响".to_string(),
            format: PluginFormat::Vst3,
            installed_version: SchemaVersion::new(2, 2, 0),
            is_sampler: false,
        },
    );
    let restored =
        try_restore_ghost_placeholder(ph, &host, &verified).map_err(|e| e.to_string())?;
    assert_eq!(restored.restored_state_blob, b"REVERB_PRESET_V1_HALL_LARGE");
    assert_eq!(restored.restored_automation_mappings.len(), 2);
    Ok(())
}

#[test]
fn test_sampler_degrades_when_asset_missing_and_rejects_corrupted_restore() -> Result<(), String> {
    let manifest = build_valid_manifest();
    let mut host = build_matching_host(PlatformKind::MacOs);
    host.available_asset_checksums.remove("asset_piano_c4");

    let report = run_audit(&manifest, &host, "/Users/studio/Templates/Orch")?;
    assert_eq!(report.grade, CompatibilityGrade::DegradedRecoverable);
    let mut ph = report.ghost_placeholders[0].clone();
    assert!(matches!(
        ph.reason,
        DegradationReason::RequiredSamplerAssetsMissing { .. }
    ));

    ph.preserved_state_blob.push(0xFF);
    let mut verified = BTreeSet::new();
    verified.insert("asset_piano_c4".to_string());
    assert!(matches!(
        try_restore_ghost_placeholder(&ph, &host, &verified),
        Err(BundleManifestError::PluginStateChecksumMismatch(_, _, _))
    ));
    Ok(())
}

#[test]
fn test_audiounit_plugin_degrades_cleanly_on_windows() -> Result<(), String> {
    let mut manifest = build_valid_manifest();
    manifest.plugins[0].format = PluginFormat::AudioUnit;
    let report = run_audit(
        &manifest,
        &build_matching_host(PlatformKind::Windows),
        "D:\\Bundles\\AuCross",
    )?;
    assert_eq!(report.grade, CompatibilityGrade::DegradedRecoverable);
    assert_eq!(
        report.ghost_placeholders[0].reason,
        DegradationReason::FormatUnsupportedOnPlatform {
            required_format: PluginFormat::AudioUnit,
            host_platform: PlatformKind::Windows
        }
    );
    Ok(())
}

#[test]
fn test_conflict_rename_policies_are_deterministic() -> Result<(), String> {
    let mut existing = BTreeSet::new();
    existing.insert("管弦混音母版".to_string());
    existing.insert("管弦混音母版 (2)".to_string());
    existing.insert("管弦混音母版 [Windows]".to_string());

    assert_eq!(
        resolve_template_name_conflict(
            "管弦混音母版",
            &existing,
            ConflictRenamePolicy::NumericSuffix,
            PlatformKind::Windows
        )
        .map_err(|e| e.to_string())?
        .resolved_name,
        "管弦混音母版 (3)"
    );
    assert_eq!(
        resolve_template_name_conflict(
            "管弦混音母版",
            &existing,
            ConflictRenamePolicy::PlatformTagSuffix,
            PlatformKind::Windows
        )
        .map_err(|e| e.to_string())?
        .resolved_name,
        "管弦混音母版 [Windows] (2)"
    );
    assert_eq!(
        resolve_template_name_conflict(
            "管弦混音母版",
            &existing,
            ConflictRenamePolicy::TimestampTagSuffix(20270101),
            PlatformKind::Linux
        )
        .map_err(|e| e.to_string())?
        .resolved_name,
        "管弦混音母版_20270101"
    );
    assert!(matches!(
        resolve_template_name_conflict(
            "管弦混音母版",
            &existing,
            ConflictRenamePolicy::RejectOnConflict,
            PlatformKind::MacOs
        ),
        Err(BundleManifestError::TemplateNameConflictRejected(_))
    ));
    Ok(())
}

#[test]
fn test_schema_version_and_strict_sample_rate_blocking() -> Result<(), String> {
    let mut manifest = build_valid_manifest();
    manifest.schema_version = SchemaVersion::new(2, 0, 0);
    manifest.sample_rate_policy = SampleRatePolicy::Strict(96_000);
    let report = run_audit(
        &manifest,
        &build_matching_host(PlatformKind::Linux),
        "/home/studio/bundles/strict",
    )?;
    assert_eq!(report.grade, CompatibilityGrade::IncompatibleBlocked);
    assert_eq!(report.count_by_severity(AuditSeverity::Blocking), 2);
    Ok(())
}

#[test]
fn test_track_topology_cycle_and_self_send_rejected() {
    let mut manifest = build_valid_manifest();
    manifest.tracks[1].parent_track_id = Some("trk_piano".to_string());
    manifest.tracks[2].parent_track_id = Some("trk_aux_reverb".to_string());
    assert!(matches!(
        validate_manifest(&manifest),
        Err(BundleManifestError::InvalidTrackTopology(_, _))
    ));

    let mut manifest2 = build_valid_manifest();
    manifest2.tracks[1]
        .send_targets
        .push("trk_aux_reverb".to_string());
    assert!(matches!(
        validate_manifest(&manifest2),
        Err(BundleManifestError::InvalidTrackTopology(_, _))
    ));
}

#[test]
fn test_bit_depth_downgrade_and_resample_warnings() -> Result<(), String> {
    let mut host = build_matching_host(PlatformKind::MacOs);
    host.host_sample_rate_hz = 44_100;
    host.host_bit_depth = BitDepthPolicy::Int16;
    let report = run_audit(
        &build_valid_manifest(),
        &host,
        "/Users/studio/Templates/WarnCase",
    )?;
    assert_eq!(report.grade, CompatibilityGrade::DegradedRecoverable);
    assert_eq!(report.count_by_severity(AuditSeverity::Warning), 2);
    Ok(())
}

#[test]
fn test_required_asset_checksum_mismatch_blocks_load() -> Result<(), String> {
    let mut host = build_matching_host(PlatformKind::Linux);
    host.available_asset_checksums
        .insert("asset_ir_hall".to_string(), 0x1234_5678_9abc_def0);
    let report = run_audit(
        &build_valid_manifest(),
        &host,
        "/home/studio/bundles/corrupt",
    )?;
    assert_eq!(report.grade, CompatibilityGrade::IncompatibleBlocked);
    assert_eq!(report.count_by_severity(AuditSeverity::Blocking), 1);
    Ok(())
}
