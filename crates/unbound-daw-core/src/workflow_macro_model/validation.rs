use std::collections::{BTreeMap, BTreeSet};

use crate::workflow_macro_model::error::WorkflowMacroError;
use crate::workflow_macro_model::model::{
    MAX_CALL_DEPTH, MAX_DESC_LEN, MAX_GUARDS_PER_MACRO, MAX_ID_LEN, MAX_LABEL_LEN,
    MAX_MACROS_PER_LIBRARY, MAX_NAME_LEN, MAX_PARAM_TEXT_LEN, MAX_PARAMS_PER_STEP,
    MAX_STEPS_PER_MACRO, MacroId, MacroParamValue, WORKFLOW_MACRO_SCHEMA_VERSION, WorkflowMacro,
    WorkflowMacroLibrary,
};

pub fn validate_macro_id(id: &MacroId) -> Result<(), WorkflowMacroError> {
    let raw = id.as_str();
    if raw.trim().is_empty() {
        return Err(WorkflowMacroError::EmptyMacroId);
    }
    if raw.len() > MAX_ID_LEN {
        return Err(WorkflowMacroError::MacroIdTooLong {
            len: raw.len(),
            max: MAX_ID_LEN,
        });
    }
    if !raw
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'))
    {
        return Err(WorkflowMacroError::InvalidMacroId {
            id: raw.to_string(),
        });
    }
    Ok(())
}

pub fn validate_macro(macro_def: &WorkflowMacro) -> Result<(), WorkflowMacroError> {
    validate_macro_id(&macro_def.id)?;
    let macro_id = macro_def.id.as_str();

    if macro_def.name.trim().is_empty() {
        return Err(WorkflowMacroError::EmptyMacroName);
    }
    if macro_def.name.len() > MAX_NAME_LEN {
        return Err(WorkflowMacroError::FieldTooLong {
            field: "name".to_string(),
            len: macro_def.name.len(),
            max: MAX_NAME_LEN,
        });
    }
    if macro_def.description.len() > MAX_DESC_LEN {
        return Err(WorkflowMacroError::FieldTooLong {
            field: "description".to_string(),
            len: macro_def.description.len(),
            max: MAX_DESC_LEN,
        });
    }
    if macro_def.guards.len() > MAX_GUARDS_PER_MACRO {
        return Err(WorkflowMacroError::GuardCountExceeded {
            macro_id: macro_id.to_string(),
            count: macro_def.guards.len(),
            max: MAX_GUARDS_PER_MACRO,
        });
    }
    if macro_def.steps.len() > MAX_STEPS_PER_MACRO {
        return Err(WorkflowMacroError::StepCountExceeded {
            macro_id: macro_id.to_string(),
            count: macro_def.steps.len(),
            max: MAX_STEPS_PER_MACRO,
        });
    }

    let mut seen_steps = BTreeSet::new();
    for step in &macro_def.steps {
        if step.step_id.trim().is_empty() {
            return Err(WorkflowMacroError::EmptyStepId {
                macro_id: macro_id.to_string(),
            });
        }
        if step.step_id.len() > MAX_ID_LEN {
            return Err(WorkflowMacroError::FieldTooLong {
                field: "step_id".to_string(),
                len: step.step_id.len(),
                max: MAX_ID_LEN,
            });
        }
        if !seen_steps.insert(step.step_id.clone()) {
            return Err(WorkflowMacroError::DuplicateStepId {
                macro_id: macro_id.to_string(),
                step_id: step.step_id.clone(),
            });
        }
        if step.command_id.trim().is_empty() {
            return Err(WorkflowMacroError::EmptyCommandId {
                macro_id: macro_id.to_string(),
                step_id: step.step_id.clone(),
            });
        }
        if step.command_id.len() > MAX_ID_LEN {
            return Err(WorkflowMacroError::FieldTooLong {
                field: "command_id".to_string(),
                len: step.command_id.len(),
                max: MAX_ID_LEN,
            });
        }
        if step.label.len() > MAX_LABEL_LEN {
            return Err(WorkflowMacroError::FieldTooLong {
                field: "label".to_string(),
                len: step.label.len(),
                max: MAX_LABEL_LEN,
            });
        }
        if step.params.len() > MAX_PARAMS_PER_STEP {
            return Err(WorkflowMacroError::ParamCountExceeded {
                macro_id: macro_id.to_string(),
                step_id: step.step_id.clone(),
                count: step.params.len(),
                max: MAX_PARAMS_PER_STEP,
            });
        }
        if let Some(target) = step.called_macro_target() {
            let target_id = MacroId(target.to_string());
            if validate_macro_id(&target_id).is_err() {
                return Err(WorkflowMacroError::InvalidCallTarget {
                    macro_id: macro_id.to_string(),
                    target: target.to_string(),
                });
            }
        }
        for (key, value) in &step.params {
            if key.trim().is_empty() {
                return Err(WorkflowMacroError::EmptyParamKey {
                    macro_id: macro_id.to_string(),
                    step_id: step.step_id.clone(),
                });
            }
            if key.len() > MAX_ID_LEN {
                return Err(WorkflowMacroError::FieldTooLong {
                    field: "param_key".to_string(),
                    len: key.len(),
                    max: MAX_ID_LEN,
                });
            }
            match value {
                MacroParamValue::Float(v) if !v.is_finite() => {
                    return Err(WorkflowMacroError::NonFiniteFloatParam {
                        macro_id: macro_id.to_string(),
                        step_id: step.step_id.clone(),
                        param_key: key.clone(),
                    });
                }
                MacroParamValue::Text(text) if text.len() > MAX_PARAM_TEXT_LEN => {
                    return Err(WorkflowMacroError::FieldTooLong {
                        field: format!("param.{key}"),
                        len: text.len(),
                        max: MAX_PARAM_TEXT_LEN,
                    });
                }
                _ => {}
            }
        }
    }

    let _ = topological_step_order(macro_def)?;
    Ok(())
}

pub fn topological_step_order(macro_def: &WorkflowMacro) -> Result<Vec<usize>, WorkflowMacroError> {
    let macro_id = macro_def.id.as_str();
    let mut index_by_id: BTreeMap<&str, usize> = BTreeMap::new();
    for (idx, step) in macro_def.steps.iter().enumerate() {
        index_by_id.insert(step.step_id.as_str(), idx);
    }

    let mut indegree: Vec<usize> = vec![0; macro_def.steps.len()];
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); macro_def.steps.len()];

    for (idx, step) in macro_def.steps.iter().enumerate() {
        let mut seen_deps = BTreeSet::new();
        for dep in &step.depends_on {
            if dep == &step.step_id {
                return Err(WorkflowMacroError::SelfDependency {
                    macro_id: macro_id.to_string(),
                    step_id: step.step_id.clone(),
                });
            }
            if !seen_deps.insert(dep.as_str()) {
                return Err(WorkflowMacroError::DuplicateDependency {
                    macro_id: macro_id.to_string(),
                    step_id: step.step_id.clone(),
                    dependency: dep.clone(),
                });
            }
            match index_by_id.get(dep.as_str()) {
                Some(&dep_idx) => {
                    indegree[idx] += 1;
                    dependents[dep_idx].push(idx);
                }
                None => {
                    return Err(WorkflowMacroError::MissingDependency {
                        macro_id: macro_id.to_string(),
                        step_id: step.step_id.clone(),
                        dependency: dep.clone(),
                    });
                }
            }
        }
    }

    let mut ready: BTreeSet<(&str, usize)> = BTreeSet::new();
    for (idx, &deg) in indegree.iter().enumerate() {
        if deg == 0 {
            ready.insert((macro_def.steps[idx].step_id.as_str(), idx));
        }
    }

    let mut order = Vec::with_capacity(macro_def.steps.len());
    while let Some((_, current)) = ready.pop_first() {
        order.push(current);
        for &next in &dependents[current] {
            indegree[next] -= 1;
            if indegree[next] == 0 {
                ready.insert((macro_def.steps[next].step_id.as_str(), next));
            }
        }
    }

    if order.len() != macro_def.steps.len() {
        return Err(WorkflowMacroError::StepDagCycle {
            macro_id: macro_id.to_string(),
        });
    }
    Ok(order)
}

pub fn validate_library(library: &WorkflowMacroLibrary) -> Result<(), WorkflowMacroError> {
    if library.schema_version != WORKFLOW_MACRO_SCHEMA_VERSION {
        return Err(WorkflowMacroError::UnsupportedSchemaVersion {
            found: library.schema_version,
            expected: WORKFLOW_MACRO_SCHEMA_VERSION,
        });
    }
    if library.macros.len() > MAX_MACROS_PER_LIBRARY {
        return Err(WorkflowMacroError::LibraryCapacityExceeded {
            max: MAX_MACROS_PER_LIBRARY,
        });
    }

    for (key, macro_def) in &library.macros {
        if key != &macro_def.id {
            return Err(WorkflowMacroError::InvalidMacroId {
                id: key.as_str().to_string(),
            });
        }
        validate_macro(macro_def)?;
    }

    validate_call_graph(library)
}

fn validate_call_graph(library: &WorkflowMacroLibrary) -> Result<(), WorkflowMacroError> {
    let mut state: BTreeMap<MacroId, u8> = BTreeMap::new();
    let mut stack: Vec<(MacroId, Vec<MacroId>, usize, usize)> = Vec::new();
    let mut active_path: Vec<MacroId> = Vec::new();

    for root_id in library.macros.keys() {
        if state.get(root_id).copied().unwrap_or(0) != 0 {
            continue;
        }
        let root_children = match library.macros.get(root_id) {
            Some(m) => m.called_macro_ids().into_iter().collect::<Vec<_>>(),
            None => continue,
        };
        state.insert(root_id.clone(), 1);
        active_path.push(root_id.clone());
        stack.push((root_id.clone(), root_children, 0, 1));

        while let Some(frame) = stack.last_mut() {
            if frame.3 > MAX_CALL_DEPTH {
                return Err(WorkflowMacroError::CallDepthExceeded {
                    macro_id: frame.0.as_str().to_string(),
                    depth: frame.3,
                    max: MAX_CALL_DEPTH,
                });
            }
            if frame.2 >= frame.1.len() {
                let finished = frame.0.clone();
                state.insert(finished, 2);
                active_path.pop();
                stack.pop();
                continue;
            }

            let next_id = frame.1[frame.2].clone();
            let next_depth = frame.3 + 1;
            frame.2 += 1;

            if !library.macros.contains_key(&next_id) {
                continue;
            }

            match state.get(&next_id).copied().unwrap_or(0) {
                1 => {
                    let mut chain: Vec<&str> = active_path.iter().map(MacroId::as_str).collect();
                    chain.push(next_id.as_str());
                    return Err(WorkflowMacroError::MacroCallCycle {
                        chain: chain.join(" -> "),
                    });
                }
                2 => {}
                _ => {
                    if next_depth > MAX_CALL_DEPTH {
                        return Err(WorkflowMacroError::CallDepthExceeded {
                            macro_id: next_id.as_str().to_string(),
                            depth: next_depth,
                            max: MAX_CALL_DEPTH,
                        });
                    }
                    let children = match library.macros.get(&next_id) {
                        Some(m) => m.called_macro_ids().into_iter().collect::<Vec<_>>(),
                        None => Vec::new(),
                    };
                    state.insert(next_id.clone(), 1);
                    active_path.push(next_id.clone());
                    stack.push((next_id, children, 0, next_depth));
                }
            }
        }
    }

    Ok(())
}
