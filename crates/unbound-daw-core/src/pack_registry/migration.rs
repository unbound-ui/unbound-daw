use crate::model::Project;
use crate::pack_registry::registry::compute_fnv1a_64;
use crate::pack_registry::types::{
    M12_PACK_DEPENDENCIES_KEY, MigrationItemStatus, MigrationPlan, MigrationPlanItem,
    PACK_REGISTRY_SCHEMA_VERSION_V1, PackDependencyRef, PackRegistryError, PackRegistryIndexV1,
    ProjectPackDependenciesV1,
};

pub const M12_WHITEBOX_FALLBACK_KEY: &str = "m12_whitebox_fallbacks";

pub struct ArchiveMigrationEngine;

impl ArchiveMigrationEngine {
    #[must_use]
    pub fn normalize_cross_platform_rel_path(raw: &str) -> String {
        let replaced = raw.replace('\\', "/");
        let mut parts = Vec::new();
        for seg in replaced.split('/') {
            if !seg.is_empty() && seg != "." {
                parts.push(seg);
            }
        }
        parts.join("/")
    }

    #[must_use]
    pub fn compute_deps_checksum(deps: &ProjectPackDependenciesV1) -> u64 {
        let mut clone = deps.clone();
        clone.checksum_fnv1a = 0;
        let bytes = serde_json::to_vec(&clone).unwrap_or_default();
        compute_fnv1a_64(&bytes)
    }

    pub fn write_pack_dependencies(
        project: &mut Project,
        dependencies: Vec<PackDependencyRef>,
    ) -> Result<ProjectPackDependenciesV1, PackRegistryError> {
        let normalized_deps: Vec<PackDependencyRef> = dependencies
            .into_iter()
            .map(|mut dep| {
                dep.relative_asset_paths = dep
                    .relative_asset_paths
                    .iter()
                    .map(|p| Self::normalize_cross_platform_rel_path(p))
                    .collect();
                dep
            })
            .collect();

        let mut payload = ProjectPackDependenciesV1 {
            schema_version: PACK_REGISTRY_SCHEMA_VERSION_V1,
            dependencies: normalized_deps,
            checksum_fnv1a: 0,
        };
        payload.checksum_fnv1a = Self::compute_deps_checksum(&payload);
        let value = serde_json::to_value(&payload)?;
        project
            .extra_fields
            .insert(M12_PACK_DEPENDENCIES_KEY.to_string(), value);
        Ok(payload)
    }

    pub fn read_pack_dependencies(
        project: &Project,
    ) -> Result<ProjectPackDependenciesV1, PackRegistryError> {
        let Some(value) = project.extra_fields.get(M12_PACK_DEPENDENCIES_KEY) else {
            let mut empty = ProjectPackDependenciesV1 {
                schema_version: PACK_REGISTRY_SCHEMA_VERSION_V1,
                dependencies: Vec::new(),
                checksum_fnv1a: 0,
            };
            empty.checksum_fnv1a = Self::compute_deps_checksum(&empty);
            return Ok(empty);
        };
        let parsed: ProjectPackDependenciesV1 = serde_json::from_value(value.clone())?;
        if parsed.schema_version != PACK_REGISTRY_SCHEMA_VERSION_V1 {
            return Err(PackRegistryError::UnsupportedSchemaVersion(
                parsed.schema_version,
            ));
        }
        let actual = Self::compute_deps_checksum(&parsed);
        if parsed.checksum_fnv1a != actual {
            return Err(PackRegistryError::ChecksumMismatch {
                expected: parsed.checksum_fnv1a,
                actual,
            });
        }
        Ok(parsed)
    }

    pub fn plan_migration(
        project: &Project,
        registry: &PackRegistryIndexV1,
        allow_builtin_fallback: bool,
    ) -> Result<MigrationPlan, PackRegistryError> {
        let deps = Self::read_pack_dependencies(project)?;
        let default_builtin = registry
            .builtin_preset_ids
            .iter()
            .next()
            .cloned()
            .unwrap_or_else(|| "builtin.whitebox.default_synth".to_string());

        let mut items = Vec::with_capacity(deps.dependencies.len());
        let mut missing_pack_count = 0_usize;
        let mut fallback_ready_count = 0_usize;

        for dep in deps.dependencies {
            let normalized_paths: Vec<String> = dep
                .relative_asset_paths
                .iter()
                .map(|p| Self::normalize_cross_platform_rel_path(p))
                .collect();

            if let Some(installed) = registry.packs.get(&dep.pack_id) {
                if installed.active.semver == dep.min_semver
                    && installed.active.manifest_sha256 == dep.manifest_sha256
                {
                    items.push(MigrationPlanItem {
                        pack_id: dep.pack_id,
                        required_min_semver: dep.min_semver,
                        installed_semver: Some(installed.active.semver),
                        status: MigrationItemStatus::MatchedExact,
                        normalized_paths,
                        fallback_builtin_preset_id: None,
                    });
                } else if installed.active.semver.is_compatible_with(dep.min_semver) {
                    items.push(MigrationPlanItem {
                        pack_id: dep.pack_id,
                        required_min_semver: dep.min_semver,
                        installed_semver: Some(installed.active.semver),
                        status: MigrationItemStatus::CompatibleUpgrade,
                        normalized_paths,
                        fallback_builtin_preset_id: None,
                    });
                } else if allow_builtin_fallback {
                    fallback_ready_count += 1;
                    items.push(MigrationPlanItem {
                        pack_id: dep.pack_id,
                        required_min_semver: dep.min_semver,
                        installed_semver: Some(installed.active.semver),
                        status: MigrationItemStatus::FallbackToBuiltinWhitebox,
                        normalized_paths,
                        fallback_builtin_preset_id: Some(default_builtin.clone()),
                    });
                } else {
                    missing_pack_count += 1;
                    items.push(MigrationPlanItem {
                        pack_id: dep.pack_id,
                        required_min_semver: dep.min_semver,
                        installed_semver: Some(installed.active.semver),
                        status: MigrationItemStatus::NeedsPackInstall,
                        normalized_paths,
                        fallback_builtin_preset_id: None,
                    });
                }
            } else if allow_builtin_fallback {
                fallback_ready_count += 1;
                items.push(MigrationPlanItem {
                    pack_id: dep.pack_id,
                    required_min_semver: dep.min_semver,
                    installed_semver: None,
                    status: MigrationItemStatus::FallbackToBuiltinWhitebox,
                    normalized_paths,
                    fallback_builtin_preset_id: Some(default_builtin.clone()),
                });
            } else {
                missing_pack_count += 1;
                items.push(MigrationPlanItem {
                    pack_id: dep.pack_id,
                    required_min_semver: dep.min_semver,
                    installed_semver: None,
                    status: MigrationItemStatus::NeedsPackInstall,
                    normalized_paths,
                    fallback_builtin_preset_id: None,
                });
            }
        }

        Ok(MigrationPlan {
            items,
            missing_pack_count,
            fallback_ready_count,
        })
    }

    pub fn apply_builtin_whitebox_fallback(
        project: &mut Project,
        plan: &MigrationPlan,
    ) -> Result<usize, PackRegistryError> {
        let mut applied = Vec::new();
        for item in &plan.items {
            if item.status == MigrationItemStatus::FallbackToBuiltinWhitebox
                && let Some(fallback_id) = &item.fallback_builtin_preset_id
            {
                applied.push((item.pack_id.clone(), fallback_id.clone()));
            }
        }
        let count = applied.len();
        if count > 0 {
            project.extra_fields.insert(
                M12_WHITEBOX_FALLBACK_KEY.to_string(),
                serde_json::to_value(&applied)?,
            );
        }
        Ok(count)
    }
}
