use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::content_pack::PackVersion;
use crate::model::Project;
use crate::pack_registry::{
    ArchiveMigrationEngine, ConflictResolutionPolicy, DiskQuotaConfig, M12_PACK_DEPENDENCIES_KEY,
    MAX_ROLLBACK_VERSIONS, MigrationItemStatus, PackConflictKind, PackDependencyRef,
    PackInstallRequest, PackRegistryError, PackRegistryIndexV1,
};
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_request(
    pack_id: &str,
    major: u16,
    minor: u16,
    patch: u16,
    disk_bytes: u64,
    assets: &[&str],
) -> PackInstallRequest {
    PackInstallRequest {
        pack_id: pack_id.to_string(),
        display_name_zh: format!("扩展包 {pack_id}"),
        publisher_zh: "无界官方音色工坊".to_string(),
        semver: PackVersion::new(major, minor, patch),
        manifest_sha256: format!("sha256-{pack_id}-{major}-{minor}-{patch}"),
        installed_at_unix_ms: 1_760_000_000_000 + u64::from(minor) * 1000,
        disk_bytes,
        asset_ids: assets.iter().map(|s| (*s).to_string()).collect(),
    }
}

#[test]
fn lifecycle_install_upgrade_rollback_uninstall_and_zero_quota_drift() {
    let mut builtins = BTreeSet::new();
    builtins.insert("builtin.synth.init".to_string());
    let mut reg = PackRegistryIndexV1::new(DiskQuotaConfig::default(), builtins);

    let r1 = reg
        .install_or_upgrade(
            make_request("pack.analog", 1, 0, 0, 10_000, &["p1", "p2"]),
            ConflictResolutionPolicy::SkipConflicting,
        )
        .unwrap();
    assert_eq!(r1.active_version, PackVersion::new(1, 0, 0));
    assert_eq!(reg.total_disk_bytes(), 10_000);

    reg.install_or_upgrade(
        make_request("pack.analog", 1, 1, 0, 12_000, &["p1", "p2", "p3"]),
        ConflictResolutionPolicy::SkipConflicting,
    )
    .unwrap();
    reg.install_or_upgrade(
        make_request("pack.analog", 1, 2, 0, 15_000, &["p1", "p2", "p3", "p4"]),
        ConflictResolutionPolicy::SkipConflicting,
    )
    .unwrap();
    reg.install_or_upgrade(
        make_request("pack.analog", 1, 3, 0, 20_000, &["p1", "p5"]),
        ConflictResolutionPolicy::SkipConflicting,
    )
    .unwrap();
    reg.install_or_upgrade(
        make_request("pack.analog", 1, 4, 0, 25_000, &["p1", "p6"]),
        ConflictResolutionPolicy::SkipConflicting,
    )
    .unwrap();

    let rec = reg.packs.get("pack.analog").unwrap();
    assert_eq!(rec.rollback_history.len(), MAX_ROLLBACK_VERSIONS);
    assert_eq!(reg.total_disk_bytes(), 12_000 + 15_000 + 20_000 + 25_000);

    let rolled = reg.rollback_to_previous("pack.analog").unwrap();
    assert_eq!(rolled, PackVersion::new(1, 3, 0));
    assert_eq!(reg.total_disk_bytes(), 12_000 + 15_000 + 20_000);

    let rolled_specific = reg
        .rollback_to_version("pack.analog", PackVersion::new(1, 1, 0))
        .unwrap();
    assert_eq!(rolled_specific, PackVersion::new(1, 1, 0));
    assert_eq!(reg.total_disk_bytes(), 12_000 + 15_000);

    let json = reg.to_verified_json().unwrap();
    let restored = PackRegistryIndexV1::from_verified_json(&json).unwrap();
    assert_eq!(restored.total_disk_bytes(), reg.total_disk_bytes());

    let tampered = json.replace("pack.analog", "pack.tamper");
    assert!(matches!(
        PackRegistryIndexV1::from_verified_json(&tampered),
        Err(PackRegistryError::ChecksumMismatch { .. })
    ));

    let freed = reg.uninstall("pack.analog").unwrap();
    assert_eq!(freed, 12_000 + 15_000);
    assert_eq!(reg.total_disk_bytes(), 0);
}

#[test]
fn quota_enforcement_and_builtin_preset_protection() {
    let mut builtins = BTreeSet::new();
    builtins.insert("builtin.factory.piano".to_string());
    let quota = DiskQuotaConfig {
        soft_warn_bytes: 500,
        hard_limit_bytes: 1000,
    };
    let mut reg = PackRegistryIndexV1::new(quota, builtins);

    let err = reg
        .install_or_upgrade(
            make_request("pack.huge", 1, 0, 0, 1250, &["a1"]),
            ConflictResolutionPolicy::SkipConflicting,
        )
        .unwrap_err();
    assert!(matches!(
        err,
        PackRegistryError::DiskQuotaExceeded {
            overflow_bytes: 250,
            hard_limit_bytes: 1000
        }
    ));
    assert_eq!(reg.total_disk_bytes(), 0);

    let builtin_err = reg
        .install_or_upgrade(
            make_request("pack.bad", 1, 0, 0, 300, &["builtin.factory.piano"]),
            ConflictResolutionPolicy::OverwriteExisting,
        )
        .unwrap_err();
    assert!(matches!(
        builtin_err,
        PackRegistryError::BuiltinPresetProtected(ref id) if id == "builtin.factory.piano"
    ));

    let renamed = reg
        .install_or_upgrade(
            make_request("pack.safe", 1, 0, 0, 600, &["builtin.factory.piano", "x1"]),
            ConflictResolutionPolicy::KeepRenamedCopy,
        )
        .unwrap();
    assert!(renamed.quota_status.soft_exceeded);
    assert!(!renamed.quota_status.hard_exceeded);
    assert!(
        renamed
            .resolved_asset_ids
            .contains("builtin.factory.piano@pack.safe")
    );

    let conflict_scan = reg.scan_conflicts(&make_request(
        "pack.other",
        1,
        0,
        0,
        200,
        &["x1", "builtin.factory.piano"],
    ));
    assert!(
        conflict_scan
            .conflicts
            .iter()
            .any(|c| c.kind == PackConflictKind::InstalledPresetCollision)
    );
    assert!(
        conflict_scan
            .conflicts
            .iter()
            .any(|c| c.kind == PackConflictKind::BuiltinPresetProtected)
    );
}

#[test]
fn offline_migration_covers_all_four_states_and_cross_platform_paths() {
    let mut builtins = BTreeSet::new();
    builtins.insert("builtin.whitebox.lead".to_string());
    let mut reg = PackRegistryIndexV1::new(DiskQuotaConfig::default(), builtins);

    reg.install_or_upgrade(
        make_request("pack.exact", 1, 0, 0, 1000, &["e1"]),
        ConflictResolutionPolicy::SkipConflicting,
    )
    .unwrap();
    reg.install_or_upgrade(
        make_request("pack.upgraded", 1, 3, 0, 1000, &["u1"]),
        ConflictResolutionPolicy::SkipConflicting,
    )
    .unwrap();

    let mut project = Project::new(
        NonEmptyString::new("m12_migration_test").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let deps = vec![
        PackDependencyRef {
            pack_id: "pack.exact".to_string(),
            min_semver: PackVersion::new(1, 0, 0),
            asset_ids: BTreeSet::from(["e1".to_string()]),
            manifest_sha256: "sha256-pack.exact-1-0-0".to_string(),
            relative_asset_paths: vec![r"presets\synth\lead.json".to_string()],
        },
        PackDependencyRef {
            pack_id: "pack.upgraded".to_string(),
            min_semver: PackVersion::new(1, 1, 0),
            asset_ids: BTreeSet::from(["u1".to_string()]),
            manifest_sha256: "sha256-old".to_string(),
            relative_asset_paths: vec![r"presets\\fx\\chain.json".to_string()],
        },
        PackDependencyRef {
            pack_id: "pack.missing".to_string(),
            min_semver: PackVersion::new(2, 0, 0),
            asset_ids: BTreeSet::from(["m1".to_string()]),
            manifest_sha256: "sha256-missing".to_string(),
            relative_asset_paths: vec![r"./drums\kit.json".to_string()],
        },
    ];

    ArchiveMigrationEngine::write_pack_dependencies(&mut project, deps).unwrap();
    let read_back = ArchiveMigrationEngine::read_pack_dependencies(&project).unwrap();
    assert_eq!(read_back.dependencies.len(), 3);
    assert_eq!(
        read_back.dependencies[0].relative_asset_paths[0],
        "presets/synth/lead.json"
    );
    assert_eq!(
        read_back.dependencies[2].relative_asset_paths[0],
        "drums/kit.json"
    );

    let strict_plan = ArchiveMigrationEngine::plan_migration(&project, &reg, false).unwrap();
    assert_eq!(
        strict_plan.items[0].status,
        MigrationItemStatus::MatchedExact
    );
    assert_eq!(
        strict_plan.items[1].status,
        MigrationItemStatus::CompatibleUpgrade
    );
    assert_eq!(
        strict_plan.items[2].status,
        MigrationItemStatus::NeedsPackInstall
    );
    assert_eq!(strict_plan.missing_pack_count, 1);

    let fallback_plan = ArchiveMigrationEngine::plan_migration(&project, &reg, true).unwrap();
    assert_eq!(
        fallback_plan.items[2].status,
        MigrationItemStatus::FallbackToBuiltinWhitebox
    );
    assert_eq!(fallback_plan.fallback_ready_count, 1);
    let applied =
        ArchiveMigrationEngine::apply_builtin_whitebox_fallback(&mut project, &fallback_plan)
            .unwrap();
    assert_eq!(applied, 1);

    if let Some(val) = project.extra_fields.get_mut(M12_PACK_DEPENDENCIES_KEY)
        && let Some(obj) = val.as_object_mut()
    {
        obj.insert("checksum_fnv1a".to_string(), serde_json::json!(12345_u64));
    }
    assert!(matches!(
        ArchiveMigrationEngine::read_pack_dependencies(&project),
        Err(PackRegistryError::ChecksumMismatch { .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/pack_registry");
    let entries = fs::read_dir(&dir).unwrap();
    let mut checked = BTreeSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).unwrap();
        assert!(!content.contains(concat!("/", "/")), "comment in {name}");
        assert!(
            !content.contains(concat!("/", "*")),
            "block comment in {name}"
        );
        if name != "tests.rs" {
            for forbidden in [
                "unsafe",
                "extern ",
                concat!("Hash", "Map"),
                concat!("Hash", "Set"),
                ".unwrap(",
                ".expect(",
                "panic!(",
                "todo!(",
                "unimplemented!(",
            ] {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token {forbidden} in {name}"
                );
            }
        }
        checked.insert(name);
    }
    assert!(checked.len() >= 5);
}
