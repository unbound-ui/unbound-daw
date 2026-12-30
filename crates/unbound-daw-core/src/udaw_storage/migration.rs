use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::error::UdawStorageError;
use crate::persistence::SCHEMA_VERSION_V1;

pub const CURRENT_SCHEMA_VERSION: u32 = SCHEMA_VERSION_V1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForwardVersionMode {
    Reject,
    ReadOnlyDegraded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DocumentAccessMode {
    ReadWrite,
    ReadOnlyForwardDegraded {
        source_schema_version: u32,
        supported_schema_version: u32,
    },
}

impl DocumentAccessMode {
    pub const fn is_read_only(&self) -> bool {
        matches!(self, Self::ReadOnlyForwardDegraded { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppliedMigrationStep {
    pub from_version: u32,
    pub to_version: u32,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationOutcome {
    pub value: serde_json::Value,
    pub original_schema_version: u32,
    pub final_schema_version: u32,
    pub applied_steps: Vec<AppliedMigrationStep>,
    pub access_mode: DocumentAccessMode,
}

pub trait SchemaMigrationStep: Send + Sync {
    fn source_version(&self) -> u32;
    fn target_version(&self) -> u32;
    fn description(&self) -> &str;
    fn migrate(&self, root: &mut serde_json::Map<String, serde_json::Value>) -> Result<(), String>;
}

pub struct FieldRenameMigrationStep {
    from_version: u32,
    to_version: u32,
    description: String,
    object_path: Vec<String>,
    old_key: String,
    new_key: String,
}

impl FieldRenameMigrationStep {
    pub fn new(
        from_version: u32,
        to_version: u32,
        description: impl Into<String>,
        object_path: Vec<String>,
        old_key: impl Into<String>,
        new_key: impl Into<String>,
    ) -> Self {
        Self {
            from_version,
            to_version,
            description: description.into(),
            object_path,
            old_key: old_key.into(),
            new_key: new_key.into(),
        }
    }
}

impl SchemaMigrationStep for FieldRenameMigrationStep {
    fn source_version(&self) -> u32 {
        self.from_version
    }

    fn target_version(&self) -> u32 {
        self.to_version
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn migrate(&self, root: &mut serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
        let Some(target) = resolve_object_mut(root, &self.object_path) else {
            return Ok(());
        };
        if let Some(val) = target.remove(&self.old_key) {
            target.entry(self.new_key.clone()).or_insert(val);
        }
        Ok(())
    }
}

pub struct FieldDefaultMigrationStep {
    from_version: u32,
    to_version: u32,
    description: String,
    object_path: Vec<String>,
    key: String,
    default_value: serde_json::Value,
}

impl FieldDefaultMigrationStep {
    pub fn new(
        from_version: u32,
        to_version: u32,
        description: impl Into<String>,
        object_path: Vec<String>,
        key: impl Into<String>,
        default_value: serde_json::Value,
    ) -> Self {
        Self {
            from_version,
            to_version,
            description: description.into(),
            object_path,
            key: key.into(),
            default_value,
        }
    }
}

impl SchemaMigrationStep for FieldDefaultMigrationStep {
    fn source_version(&self) -> u32 {
        self.from_version
    }

    fn target_version(&self) -> u32 {
        self.to_version
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn migrate(&self, root: &mut serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
        let Some(target) = resolve_object_mut(root, &self.object_path) else {
            return Ok(());
        };
        target
            .entry(self.key.clone())
            .or_insert_with(|| self.default_value.clone());
        Ok(())
    }
}

type MigrationFn = Box<
    dyn Fn(&mut serde_json::Map<String, serde_json::Value>) -> Result<(), String> + Send + Sync,
>;

pub struct FnMigrationStep {
    from_version: u32,
    to_version: u32,
    description: String,
    transform: MigrationFn,
}

impl FnMigrationStep {
    pub fn new<F>(
        from_version: u32,
        to_version: u32,
        description: impl Into<String>,
        transform: F,
    ) -> Self
    where
        F: Fn(&mut serde_json::Map<String, serde_json::Value>) -> Result<(), String>
            + Send
            + Sync
            + 'static,
    {
        Self {
            from_version,
            to_version,
            description: description.into(),
            transform: Box::new(transform),
        }
    }
}

impl SchemaMigrationStep for FnMigrationStep {
    fn source_version(&self) -> u32 {
        self.from_version
    }

    fn target_version(&self) -> u32 {
        self.to_version
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn migrate(&self, root: &mut serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
        (self.transform)(root)
    }
}

pub struct MigrationEdge {
    step: Box<dyn SchemaMigrationStep>,
}

pub struct MigrationRegistry {
    target_version: u32,
    edges: BTreeMap<u32, MigrationEdge>,
}

impl Default for MigrationRegistry {
    fn default() -> Self {
        Self::new(CURRENT_SCHEMA_VERSION)
    }
}

impl MigrationRegistry {
    pub fn new(target_version: u32) -> Self {
        Self {
            target_version,
            edges: BTreeMap::new(),
        }
    }

    pub const fn target_version(&self) -> u32 {
        self.target_version
    }

    pub fn register_step(
        &mut self,
        step: Box<dyn SchemaMigrationStep>,
    ) -> Result<(), UdawStorageError> {
        let from = step.source_version();
        let to = step.target_version();
        if to <= from {
            return Err(UdawStorageError::InvalidMigrationStep { from, to });
        }
        if self.edges.contains_key(&from) {
            return Err(UdawStorageError::DuplicateMigrationStep { from });
        }
        self.edges.insert(from, MigrationEdge { step });
        Ok(())
    }

    pub fn plan_path(&self, from: u32) -> Result<Vec<u32>, UdawStorageError> {
        if from == self.target_version {
            return Ok(Vec::new());
        }
        if from > self.target_version {
            return Err(UdawStorageError::UnsupportedSchemaVersion {
                found: from,
                current: self.target_version,
            });
        }

        let mut visited = BTreeSet::new();
        let mut cursor = from;
        let mut path = Vec::new();

        while cursor < self.target_version {
            if !visited.insert(cursor) {
                return Err(UdawStorageError::MigrationCycleDetected {
                    from: cursor,
                    to: self.target_version,
                });
            }
            let Some(edge) = self.edges.get(&cursor) else {
                return Err(UdawStorageError::MigrationStepMissing {
                    from: cursor,
                    target: self.target_version,
                });
            };
            let next = edge.step.target_version();
            if next <= cursor || next > self.target_version {
                return Err(UdawStorageError::MigrationStepMissing {
                    from: cursor,
                    target: self.target_version,
                });
            }
            path.push(cursor);
            cursor = next;
        }

        Ok(path)
    }

    pub fn migrate_json_value(
        &self,
        mut value: serde_json::Value,
        forward_mode: ForwardVersionMode,
    ) -> Result<MigrationOutcome, UdawStorageError> {
        let root_obj = value
            .as_object_mut()
            .ok_or(UdawStorageError::InvalidPayloadRoot)?;
        let original_schema_version = parse_schema_version(root_obj)?;

        if original_schema_version > self.target_version {
            return match forward_mode {
                ForwardVersionMode::Reject => Err(UdawStorageError::UnsupportedSchemaVersion {
                    found: original_schema_version,
                    current: self.target_version,
                }),
                ForwardVersionMode::ReadOnlyDegraded => Ok(MigrationOutcome {
                    value,
                    original_schema_version,
                    final_schema_version: original_schema_version,
                    applied_steps: Vec::new(),
                    access_mode: DocumentAccessMode::ReadOnlyForwardDegraded {
                        source_schema_version: original_schema_version,
                        supported_schema_version: self.target_version,
                    },
                }),
            };
        }

        if original_schema_version == self.target_version {
            return Ok(MigrationOutcome {
                value,
                original_schema_version,
                final_schema_version: original_schema_version,
                applied_steps: Vec::new(),
                access_mode: DocumentAccessMode::ReadWrite,
            });
        }

        let plan = self.plan_path(original_schema_version)?;
        let mut applied_steps = Vec::with_capacity(plan.len());
        let mut current_version = original_schema_version;

        for step_from in plan {
            let Some(edge) = self.edges.get(&step_from) else {
                return Err(UdawStorageError::MigrationStepMissing {
                    from: step_from,
                    target: self.target_version,
                });
            };
            let to = edge.step.target_version();
            edge.step
                .migrate(root_obj)
                .map_err(|reason| UdawStorageError::MigrationFailed {
                    from: step_from,
                    to,
                    reason,
                })?;
            root_obj.insert("schema_version".to_owned(), serde_json::Value::from(to));
            applied_steps.push(AppliedMigrationStep {
                from_version: step_from,
                to_version: to,
                description: edge.step.description().to_owned(),
            });
            current_version = to;
        }

        Ok(MigrationOutcome {
            value,
            original_schema_version,
            final_schema_version: current_version,
            applied_steps,
            access_mode: DocumentAccessMode::ReadWrite,
        })
    }
}

pub fn parse_schema_version(
    root: &serde_json::Map<String, serde_json::Value>,
) -> Result<u32, UdawStorageError> {
    let raw = root
        .get("schema_version")
        .ok_or(UdawStorageError::MissingSchemaVersion)?;
    raw.as_u64()
        .and_then(|num| u32::try_from(num).ok())
        .ok_or_else(|| UdawStorageError::InvalidSchemaVersion {
            raw: raw.to_string(),
        })
}

fn resolve_object_mut<'a>(
    root: &'a mut serde_json::Map<String, serde_json::Value>,
    path: &[String],
) -> Option<&'a mut serde_json::Map<String, serde_json::Value>> {
    let mut current = root;
    for segment in path {
        let next = current.get_mut(segment)?;
        current = next.as_object_mut()?;
    }
    Some(current)
}
