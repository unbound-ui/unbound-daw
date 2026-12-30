use serde::{Deserialize, Serialize};

use crate::keymap::types::{BuiltinCommandId, KeymapError, MacroId};

pub const MIN_MACRO_STEPS: usize = 2;
pub const MAX_MACRO_STEPS: usize = 5;
pub const MAX_MACRO_EXPANSION_STEPS: usize = 32;
pub const MAX_MACRO_CALL_DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "target", rename_all = "snake_case")]
pub enum MacroStep {
    Builtin(BuiltinCommandId),
    InvokeMacro(MacroId),
}

impl MacroStep {
    pub fn display_label(&self, catalog: &[ActionMacro]) -> String {
        match self {
            Self::Builtin(cmd) => cmd.title_zh().to_string(),
            Self::InvokeMacro(id) => catalog
                .iter()
                .find(|m| &m.id == id)
                .map(|m| format!("调用宏：{}", m.name))
                .unwrap_or_else(|| format!("调用宏：{}", id.as_str())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionMacro {
    pub id: MacroId,
    pub name: String,
    pub steps: Vec<MacroStep>,
}

impl ActionMacro {
    pub fn new(
        id: MacroId,
        name: impl Into<String>,
        steps: Vec<MacroStep>,
    ) -> Result<Self, KeymapError> {
        let name = name.into().trim().to_string();
        let macro_def = Self { id, name, steps };
        validate_macro(&macro_def)?;
        Ok(macro_def)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroExecutionPlan {
    pub steps: Vec<BuiltinCommandId>,
    pub visited_macros: Vec<MacroId>,
}

pub fn validate_macro(macro_def: &ActionMacro) -> Result<(), KeymapError> {
    if macro_def.name.trim().is_empty() {
        return Err(KeymapError::EmptyMacroName);
    }
    let count = macro_def.steps.len();
    if !(MIN_MACRO_STEPS..=MAX_MACRO_STEPS).contains(&count) {
        return Err(KeymapError::MacroStepCountOutOfRange {
            min: MIN_MACRO_STEPS,
            max: MAX_MACRO_STEPS,
            actual: count,
        });
    }
    Ok(())
}

pub fn expand_macro(
    macro_id: &MacroId,
    catalog: &[ActionMacro],
    max_steps: usize,
) -> Result<MacroExecutionPlan, KeymapError> {
    let limit = max_steps.min(MAX_MACRO_EXPANSION_STEPS);
    let mut call_stack = Vec::new();
    let mut visited_macros = Vec::new();
    let mut steps = Vec::new();
    expand_recursive(
        macro_id,
        catalog,
        limit,
        &mut call_stack,
        &mut visited_macros,
        &mut steps,
    )?;
    Ok(MacroExecutionPlan {
        steps,
        visited_macros,
    })
}

fn expand_recursive(
    macro_id: &MacroId,
    catalog: &[ActionMacro],
    max_steps: usize,
    call_stack: &mut Vec<MacroId>,
    visited_macros: &mut Vec<MacroId>,
    out_steps: &mut Vec<BuiltinCommandId>,
) -> Result<(), KeymapError> {
    if let Some(pos) = call_stack.iter().position(|id| id == macro_id) {
        let mut chain: Vec<&str> = call_stack[pos..].iter().map(MacroId::as_str).collect();
        chain.push(macro_id.as_str());
        return Err(KeymapError::MacroCycleDetected {
            chain: chain.join(" -> "),
        });
    }
    if call_stack.len() >= MAX_MACRO_CALL_DEPTH {
        return Err(KeymapError::MacroMaxStepsExceeded { limit: max_steps });
    }
    let macro_def = catalog
        .iter()
        .find(|m| &m.id == macro_id)
        .ok_or_else(|| KeymapError::MacroNotFound(macro_id.as_str().to_string()))?;
    validate_macro(macro_def)?;

    call_stack.push(macro_id.clone());
    visited_macros.push(macro_id.clone());

    for step in &macro_def.steps {
        match step {
            MacroStep::Builtin(cmd) => {
                if out_steps.len() >= max_steps {
                    call_stack.pop();
                    return Err(KeymapError::MacroMaxStepsExceeded { limit: max_steps });
                }
                out_steps.push(*cmd);
            }
            MacroStep::InvokeMacro(child_id) => {
                expand_recursive(
                    child_id,
                    catalog,
                    max_steps,
                    call_stack,
                    visited_macros,
                    out_steps,
                )?;
            }
        }
    }

    call_stack.pop();
    Ok(())
}

pub fn default_sample_macros() -> Vec<ActionMacro> {
    let mut macros = Vec::new();
    if let Ok(id) = MacroId::new("split_fade_rename")
        && let Ok(m) = ActionMacro::new(
            id,
            "切分并淡入淡出整理",
            vec![
                MacroStep::Builtin(BuiltinCommandId::SplitAtPlayhead),
                MacroStep::Builtin(BuiltinCommandId::AddMicroFade),
                MacroStep::Builtin(BuiltinCommandId::NormalizeClipName),
            ],
        )
    {
        macros.push(m);
    }
    if let Ok(id) = MacroId::new("quantize_legato")
        && let Ok(m) = ActionMacro::new(
            id,
            "快速量化并连音对齐",
            vec![
                MacroStep::Builtin(BuiltinCommandId::QuantizeNotes),
                MacroStep::Builtin(BuiltinCommandId::LegatoNotes),
            ],
        )
    {
        macros.push(m);
    }
    macros
}
