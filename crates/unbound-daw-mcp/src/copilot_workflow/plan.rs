use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::error::CopilotWorkflowError;

pub const MAX_WORKFLOW_STEPS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WorkflowRiskLevel {
    ReadOnly,
    Mutating,
    Destructive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConfirmationPolicy {
    AutoApproveReadOnly,
    ConfirmMutatingAndDestructive,
    ConfirmDestructiveOnly,
    ConfirmEveryStep,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum WorkflowPrecondition {
    MinTrackCount(usize),
    MaxTrackCount(usize),
    TrackExists(String),
    TrackNotFrozen(String),
    ExpectedRevision(u64),
    AcousticTruePeakBelowDb(f64),
    StateFlagEquals { key: String, expected: bool },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkflowStep {
    pub step_id: String,
    pub title: String,
    pub tool_name: String,
    pub arguments: Value,
    pub risk: WorkflowRiskLevel,
    pub depends_on: Vec<String>,
    pub preconditions: Vec<WorkflowPrecondition>,
    pub requires_confirmation: bool,
    pub rollback_tool_name: Option<String>,
    pub rollback_arguments: Option<Value>,
}

impl WorkflowStep {
    pub fn new(
        step_id: &str,
        title: &str,
        tool_name: &str,
        arguments: Value,
        risk: WorkflowRiskLevel,
    ) -> Self {
        Self {
            step_id: step_id.to_string(),
            title: title.to_string(),
            tool_name: tool_name.to_string(),
            arguments,
            risk,
            depends_on: Vec::new(),
            preconditions: Vec::new(),
            requires_confirmation: matches!(risk, WorkflowRiskLevel::Destructive),
            rollback_tool_name: None,
            rollback_arguments: None,
        }
    }

    pub fn with_dependency(mut self, dep_step_id: &str) -> Self {
        self.depends_on.push(dep_step_id.to_string());
        self
    }

    pub fn with_precondition(mut self, precondition: WorkflowPrecondition) -> Self {
        self.preconditions.push(precondition);
        self
    }

    pub fn with_confirmation(mut self, required: bool) -> Self {
        self.requires_confirmation = required;
        self
    }

    pub fn with_rollback(mut self, tool_name: &str, arguments: Value) -> Self {
        self.rollback_tool_name = Some(tool_name.to_string());
        self.rollback_arguments = Some(arguments);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CopilotWorkflowPlan {
    pub plan_id: String,
    pub goal: String,
    pub expected_revision: Option<u64>,
    pub idempotency_key: Option<String>,
    pub confirmation_policy: ConfirmationPolicy,
    pub steps: Vec<WorkflowStep>,
}

impl CopilotWorkflowPlan {
    pub fn new(plan_id: &str, goal: &str, confirmation_policy: ConfirmationPolicy) -> Self {
        Self {
            plan_id: plan_id.to_string(),
            goal: goal.to_string(),
            expected_revision: None,
            idempotency_key: None,
            confirmation_policy,
            steps: Vec::new(),
        }
    }

    pub fn with_expected_revision(mut self, revision: u64) -> Self {
        self.expected_revision = Some(revision);
        self
    }

    pub fn with_idempotency_key(mut self, key: &str) -> Self {
        self.idempotency_key = Some(key.to_string());
        self
    }

    pub fn with_step(mut self, step: WorkflowStep) -> Self {
        self.steps.push(step);
        self
    }

    pub fn effective_risk(&self) -> WorkflowRiskLevel {
        let mut max_risk = WorkflowRiskLevel::ReadOnly;
        for step in &self.steps {
            if step.risk > max_risk {
                max_risk = step.risk;
            }
        }
        max_risk
    }

    pub fn validate_structure(&self) -> Result<(), CopilotWorkflowError> {
        if self.plan_id.trim().is_empty() {
            return Err(CopilotWorkflowError::EmptyPlanId);
        }
        if self.steps.is_empty() {
            return Err(CopilotWorkflowError::EmptySteps);
        }
        if self.steps.len() > MAX_WORKFLOW_STEPS {
            return Err(CopilotWorkflowError::TooManySteps {
                actual: self.steps.len(),
                max: MAX_WORKFLOW_STEPS,
            });
        }

        let mut seen_ids = BTreeSet::new();
        for step in &self.steps {
            if !seen_ids.insert(step.step_id.clone()) {
                return Err(CopilotWorkflowError::DuplicateStepId {
                    step_id: step.step_id.clone(),
                });
            }
        }

        for step in &self.steps {
            for dep in &step.depends_on {
                if !seen_ids.contains(dep) {
                    return Err(CopilotWorkflowError::UnknownDependency {
                        step_id: step.step_id.clone(),
                        depends_on: dep.clone(),
                    });
                }
            }
        }

        let _ = self.topological_order()?;
        Ok(())
    }

    pub fn topological_order(&self) -> Result<Vec<usize>, CopilotWorkflowError> {
        let mut index_by_id = BTreeMap::new();
        for (idx, step) in self.steps.iter().enumerate() {
            index_by_id.insert(step.step_id.as_str(), idx);
        }

        let mut indegree = vec![0usize; self.steps.len()];
        let mut dependents: BTreeMap<usize, Vec<usize>> = BTreeMap::new();

        for (idx, step) in self.steps.iter().enumerate() {
            let mut unique_deps = BTreeSet::new();
            for dep_id in &step.depends_on {
                if let Some(&dep_idx) = index_by_id.get(dep_id.as_str()) {
                    if unique_deps.insert(dep_idx) {
                        indegree[idx] += 1;
                        dependents.entry(dep_idx).or_default().push(idx);
                    }
                } else {
                    return Err(CopilotWorkflowError::UnknownDependency {
                        step_id: step.step_id.clone(),
                        depends_on: dep_id.clone(),
                    });
                }
            }
        }

        let mut ready = BTreeSet::new();
        for (idx, &deg) in indegree.iter().enumerate() {
            if deg == 0 {
                ready.insert(idx);
            }
        }

        let mut ordered = Vec::with_capacity(self.steps.len());
        while let Some(next_idx) = ready.pop_first() {
            ordered.push(next_idx);
            if let Some(children) = dependents.get(&next_idx) {
                for &child_idx in children {
                    indegree[child_idx] = indegree[child_idx].saturating_sub(1);
                    if indegree[child_idx] == 0 {
                        ready.insert(child_idx);
                    }
                }
            }
        }

        if ordered.len() != self.steps.len() {
            let cycle_step_id = self
                .steps
                .iter()
                .enumerate()
                .find(|(idx, _)| indegree[*idx] > 0)
                .map(|(_, s)| s.step_id.clone())
                .unwrap_or_default();
            return Err(CopilotWorkflowError::CyclicDependency { cycle_step_id });
        }

        Ok(ordered)
    }

    pub fn canonical_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        fnv1a_update(&mut hash, self.plan_id.as_bytes());
        fnv1a_update(&mut hash, self.goal.as_bytes());
        if let Some(rev) = self.expected_revision {
            fnv1a_update(&mut hash, &rev.to_le_bytes());
        }
        for step in &self.steps {
            fnv1a_update(&mut hash, step.step_id.as_bytes());
            fnv1a_update(&mut hash, step.tool_name.as_bytes());
            if let Ok(serialized) = serde_json::to_string(&step.arguments) {
                fnv1a_update(&mut hash, serialized.as_bytes());
            }
        }
        hash
    }
}

pub fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}
