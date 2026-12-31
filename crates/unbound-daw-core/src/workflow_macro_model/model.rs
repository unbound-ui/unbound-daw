use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::workflow_macro_model::error::WorkflowMacroError;
use crate::workflow_macro_model::persistence::{
    compute_library_digest_hex, compute_macro_digest_hex,
};
use crate::workflow_macro_model::validation::{
    validate_library, validate_macro, validate_macro_id,
};

pub const WORKFLOW_MACRO_SCHEMA_VERSION: u32 = 1;
pub const WORKFLOW_MACRO_STORAGE_KEY: &str = "workflow_macro_model_v1";
pub const MAX_MACROS_PER_LIBRARY: usize = 256;
pub const MAX_STEPS_PER_MACRO: usize = 64;
pub const MAX_CALL_DEPTH: usize = 8;
pub const MAX_ID_LEN: usize = 128;
pub const MAX_NAME_LEN: usize = 128;
pub const MAX_DESC_LEN: usize = 512;
pub const MAX_LABEL_LEN: usize = 128;
pub const MAX_PARAM_TEXT_LEN: usize = 512;
pub const MAX_PARAMS_PER_STEP: usize = 32;
pub const MAX_GUARDS_PER_MACRO: usize = 16;
pub const MAX_UNDO_HISTORY: usize = 64;
pub const CALL_MACRO_COMMAND_PREFIX: &str = "macro.call:";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct MacroId(pub String);

impl MacroId {
    pub fn new(raw: impl Into<String>) -> Result<Self, WorkflowMacroError> {
        let id = Self(raw.into());
        validate_macro_id(&id)?;
        Ok(id)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum MacroScope {
    #[default]
    Global,
    Arrange,
    Mixer,
    PianoRoll,
    Transport,
    Studio,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MacroParamValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

impl MacroParamValue {
    pub fn normalized(&self) -> Result<Self, WorkflowMacroError> {
        match self {
            Self::Bool(v) => Ok(Self::Bool(*v)),
            Self::Int(v) => Ok(Self::Int(*v)),
            Self::Float(v) => {
                if !v.is_finite() {
                    return Err(WorkflowMacroError::NonFiniteFloatParam {
                        macro_id: String::new(),
                        step_id: String::new(),
                        param_key: String::new(),
                    });
                }
                let normalized = if *v == 0.0 { 0.0 } else { *v };
                Ok(Self::Float(normalized))
            }
            Self::Text(v) => Ok(Self::Text(v.clone())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MacroGuard {
    RequiresSelection,
    RequiresStoppedTransport,
    RequiresTrackCountAtLeast(u32),
    RequiresScope(MacroScope),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroStep {
    pub step_id: String,
    pub command_id: String,
    #[serde(default)]
    pub params: BTreeMap<String, MacroParamValue>,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub continue_on_error: bool,
    #[serde(default)]
    pub label: String,
}

impl MacroStep {
    pub fn new(step_id: impl Into<String>, command_id: impl Into<String>) -> Self {
        Self {
            step_id: step_id.into(),
            command_id: command_id.into(),
            params: BTreeMap::new(),
            depends_on: Vec::new(),
            continue_on_error: false,
            label: String::new(),
        }
    }

    pub fn called_macro_target(&self) -> Option<&str> {
        self.command_id.strip_prefix(CALL_MACRO_COMMAND_PREFIX)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkflowMacro {
    pub id: MacroId,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub scope: MacroScope,
    #[serde(default)]
    pub guards: Vec<MacroGuard>,
    #[serde(default)]
    pub steps: Vec<MacroStep>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub digest_hex: String,
}

fn default_enabled() -> bool {
    true
}

impl WorkflowMacro {
    pub fn new(id: MacroId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            description: String::new(),
            scope: MacroScope::Global,
            guards: Vec::new(),
            steps: Vec::new(),
            enabled: true,
            digest_hex: String::new(),
        }
    }

    pub fn compute_digest_hex(&self) -> Result<String, WorkflowMacroError> {
        compute_macro_digest_hex(self)
    }

    pub fn refresh_digest(&mut self) -> Result<String, WorkflowMacroError> {
        validate_macro(self)?;
        let digest = compute_macro_digest_hex(self)?;
        self.digest_hex = digest.clone();
        Ok(digest)
    }

    pub fn topological_step_order(&self) -> Result<Vec<usize>, WorkflowMacroError> {
        crate::workflow_macro_model::validation::topological_step_order(self)
    }

    pub fn called_macro_ids(&self) -> BTreeSet<MacroId> {
        let mut called = BTreeSet::new();
        for step in &self.steps {
            if let Some(target) = step.called_macro_target() {
                called.insert(MacroId(target.to_string()));
            }
        }
        called
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkflowMacroLibrary {
    pub schema_version: u32,
    pub macros: BTreeMap<MacroId, WorkflowMacro>,
    #[serde(skip)]
    undo_stack: Vec<BTreeMap<MacroId, WorkflowMacro>>,
    #[serde(skip)]
    redo_stack: Vec<BTreeMap<MacroId, WorkflowMacro>>,
}

impl Default for WorkflowMacroLibrary {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkflowMacroLibrary {
    pub fn new() -> Self {
        Self {
            schema_version: WORKFLOW_MACRO_SCHEMA_VERSION,
            macros: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.macros.len()
    }

    pub fn is_empty(&self) -> bool {
        self.macros.is_empty()
    }

    pub fn get_macro(&self, id: &MacroId) -> Option<&WorkflowMacro> {
        self.macros.get(id)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn history_depth(&self) -> (usize, usize) {
        (self.undo_stack.len(), self.redo_stack.len())
    }

    pub fn insert_macro(
        &mut self,
        mut macro_def: WorkflowMacro,
    ) -> Result<String, WorkflowMacroError> {
        validate_macro(&macro_def)?;
        let digest = compute_macro_digest_hex(&macro_def)?;
        macro_def.digest_hex = digest.clone();

        let is_new = !self.macros.contains_key(&macro_def.id);
        if is_new && self.macros.len() >= MAX_MACROS_PER_LIBRARY {
            return Err(WorkflowMacroError::LibraryCapacityExceeded {
                max: MAX_MACROS_PER_LIBRARY,
            });
        }

        let mut candidate = Self {
            schema_version: self.schema_version,
            macros: self.macros.clone(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        };
        candidate.macros.insert(macro_def.id.clone(), macro_def);
        validate_library(&candidate)?;

        self.push_undo_snapshot();
        self.macros = candidate.macros;
        self.redo_stack.clear();
        Ok(digest)
    }

    pub fn remove_macro(&mut self, id: &MacroId) -> Result<WorkflowMacro, WorkflowMacroError> {
        if !self.macros.contains_key(id) {
            return Err(WorkflowMacroError::MacroNotFound {
                id: id.as_str().to_string(),
            });
        }

        let mut candidate = self.macros.clone();
        let removed = candidate.remove(id);
        match removed {
            Some(item) => {
                self.push_undo_snapshot();
                self.macros = candidate;
                self.redo_stack.clear();
                Ok(item)
            }
            None => Err(WorkflowMacroError::MacroNotFound {
                id: id.as_str().to_string(),
            }),
        }
    }

    pub fn set_macro_enabled(
        &mut self,
        id: &MacroId,
        enabled: bool,
    ) -> Result<String, WorkflowMacroError> {
        let mut updated = match self.macros.get(id) {
            Some(existing) => existing.clone(),
            None => {
                return Err(WorkflowMacroError::MacroNotFound {
                    id: id.as_str().to_string(),
                });
            }
        };
        updated.enabled = enabled;
        self.insert_macro(updated)
    }

    pub fn undo(&mut self) -> Result<bool, WorkflowMacroError> {
        match self.undo_stack.pop() {
            Some(previous) => {
                let current = std::mem::replace(&mut self.macros, previous);
                self.redo_stack.push(current);
                if self.redo_stack.len() > MAX_UNDO_HISTORY {
                    self.redo_stack.remove(0);
                }
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub fn redo(&mut self) -> Result<bool, WorkflowMacroError> {
        match self.redo_stack.pop() {
            Some(next) => {
                let current = std::mem::replace(&mut self.macros, next);
                self.undo_stack.push(current);
                if self.undo_stack.len() > MAX_UNDO_HISTORY {
                    self.undo_stack.remove(0);
                }
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub fn validate_all(&self) -> Result<(), WorkflowMacroError> {
        validate_library(self)
    }

    pub fn compute_digest_hex(&self) -> Result<String, WorkflowMacroError> {
        compute_library_digest_hex(self)
    }

    pub fn to_json(&self) -> Result<String, WorkflowMacroError> {
        crate::workflow_macro_model::persistence::to_json(self)
    }

    pub fn from_json(raw: &str) -> Result<Self, WorkflowMacroError> {
        crate::workflow_macro_model::persistence::from_json(raw)
    }

    pub fn to_storage_envelope(
        &self,
    ) -> Result<BTreeMap<String, serde_json::Value>, WorkflowMacroError> {
        crate::workflow_macro_model::persistence::to_storage_envelope(self)
    }

    pub fn from_storage_envelope(
        envelope: &BTreeMap<String, serde_json::Value>,
    ) -> Result<Self, WorkflowMacroError> {
        crate::workflow_macro_model::persistence::from_storage_envelope(envelope)
    }

    fn push_undo_snapshot(&mut self) {
        self.undo_stack.push(self.macros.clone());
        if self.undo_stack.len() > MAX_UNDO_HISTORY {
            self.undo_stack.remove(0);
        }
    }
}
