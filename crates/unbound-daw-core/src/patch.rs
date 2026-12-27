use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

use crate::id::{PatchEdgeId, PatchNodeId};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ValueError {
    #[error("string value must not be empty or whitespace-only")]
    EmptyString,
    #[error("floating-point value must be finite")]
    NonFiniteFloat,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct NonEmptyString(String);

impl NonEmptyString {
    pub fn new(value: impl Into<String>) -> Result<Self, ValueError> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(ValueError::EmptyString);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for NonEmptyString {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::new(raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(transparent)]
pub struct FiniteF64(f64);

impl FiniteF64 {
    pub const ZERO: Self = Self(0.0);

    pub fn new(value: f64) -> Result<Self, ValueError> {
        if !value.is_finite() {
            return Err(ValueError::NonFiniteFloat);
        }
        let normalized = if value == 0.0 { 0.0 } else { value };
        Ok(Self(normalized))
    }

    pub const fn get(self) -> f64 {
        self.0
    }
}

impl PartialEq for FiniteF64 {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for FiniteF64 {}

impl PartialOrd for FiniteF64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for FiniteF64 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl<'de> Deserialize<'de> for FiniteF64 {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = f64::deserialize(deserializer)?;
        Self::new(raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeKindId(NonEmptyString);

impl NodeKindId {
    pub fn new(value: impl Into<String>) -> Result<Self, ValueError> {
        NonEmptyString::new(value).map(Self)
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PortName(NonEmptyString);

impl PortName {
    pub fn new(value: impl Into<String>) -> Result<Self, ValueError> {
        NonEmptyString::new(value).map(Self)
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ParamKey(NonEmptyString);

impl ParamKey {
    pub fn new(value: impl Into<String>) -> Result<Self, ValueError> {
        NonEmptyString::new(value).map(Self)
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortKind {
    Audio,
    Control,
    Midi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortSpec {
    pub name: PortName,
    pub kind: PortKind,
    pub direction: PortDirection,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PortRef {
    pub node_id: PatchNodeId,
    pub port: PortName,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum ParamValue {
    Float(FiniteF64),
    Int(i64),
    Bool(bool),
    Enum(NonEmptyString),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParamSpec {
    Float {
        min: FiniteF64,
        max: FiniteF64,
        required: bool,
    },
    Int {
        min: i64,
        max: i64,
        required: bool,
    },
    Bool {
        required: bool,
    },
    Enum {
        variants: Vec<NonEmptyString>,
        required: bool,
    },
}

impl ParamSpec {
    pub fn is_required(&self) -> bool {
        match self {
            Self::Float { required, .. }
            | Self::Int { required, .. }
            | Self::Bool { required }
            | Self::Enum { required, .. } => *required,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeSpec {
    pub kind: NodeKindId,
    pub ports: Vec<PortSpec>,
    pub params: BTreeMap<ParamKey, ParamSpec>,
}

impl NodeSpec {
    pub fn find_port(&self, name: &PortName) -> Option<&PortSpec> {
        self.ports.iter().find(|port| &port.name == name)
    }
}

pub trait NodeRegistry {
    fn lookup(&self, kind: &NodeKindId) -> Option<&NodeSpec>;
}

#[derive(Debug, Clone, Default)]
pub struct StaticNodeRegistry {
    specs: BTreeMap<NodeKindId, NodeSpec>,
}

impl StaticNodeRegistry {
    pub fn new() -> Self {
        Self {
            specs: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, spec: NodeSpec) {
        self.specs.insert(spec.kind.clone(), spec);
    }

    pub fn iter_specs(&self) -> impl Iterator<Item = &NodeSpec> {
        self.specs.values()
    }
}

impl NodeRegistry for StaticNodeRegistry {
    fn lookup(&self, kind: &NodeKindId) -> Option<&NodeSpec> {
        self.specs.get(kind)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchNode {
    pub id: PatchNodeId,
    pub kind: NodeKindId,
    pub bypass: bool,
    pub params: BTreeMap<ParamKey, ParamValue>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchEdge {
    pub id: PatchEdgeId,
    pub from: PortRef,
    pub to: PortRef,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PatchError {
    #[error("patch output node {} does not exist", .0.get())]
    MissingOutputNode(PatchNodeId),
    #[error("patch node map key {} does not match node id {}", key.get(), node_id.get())]
    NodeIdMismatch {
        key: PatchNodeId,
        node_id: PatchNodeId,
    },
    #[error("patch edge map key {} does not match edge id {}", key.get(), edge_id.get())]
    EdgeIdMismatch {
        key: PatchEdgeId,
        edge_id: PatchEdgeId,
    },
    #[error("unknown node kind '{}' on node {}", kind.as_str(), node_id.get())]
    UnknownNodeKind {
        node_id: PatchNodeId,
        kind: NodeKindId,
    },
    #[error("missing required parameter '{}' on node {}", param.as_str(), node_id.get())]
    MissingRequiredParam {
        node_id: PatchNodeId,
        param: ParamKey,
    },
    #[error("unknown parameter '{}' on node {}", param.as_str(), node_id.get())]
    UnknownParam {
        node_id: PatchNodeId,
        param: ParamKey,
    },
    #[error("parameter '{}' type mismatch on node {}", param.as_str(), node_id.get())]
    ParamTypeMismatch {
        node_id: PatchNodeId,
        param: ParamKey,
    },
    #[error("parameter '{}' out of range on node {}", param.as_str(), node_id.get())]
    ParamOutOfRange {
        node_id: PatchNodeId,
        param: ParamKey,
    },
    #[error("edge {} references missing node {}", edge_id.get(), node_id.get())]
    DanglingNode {
        edge_id: PatchEdgeId,
        node_id: PatchNodeId,
    },
    #[error("edge {} references unknown port '{}' on node {}", edge_id.get(), port.as_str(), node_id.get())]
    UnknownPort {
        edge_id: PatchEdgeId,
        node_id: PatchNodeId,
        port: PortName,
    },
    #[error("edge {} uses port '{}' on node {} with wrong direction", edge_id.get(), port.as_str(), node_id.get())]
    InvalidPortDirection {
        edge_id: PatchEdgeId,
        node_id: PatchNodeId,
        port: PortName,
    },
    #[error("edge {} port kind mismatch: {:?} -> {:?}", edge_id.get(), from, to)]
    PortKindMismatch {
        edge_id: PatchEdgeId,
        from: PortKind,
        to: PortKind,
    },
    #[error("patch graph contains a cycle")]
    CycleDetected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchGraph {
    pub output_node: PatchNodeId,
    pub nodes: BTreeMap<PatchNodeId, PatchNode>,
    pub edges: BTreeMap<PatchEdgeId, PatchEdge>,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl PatchGraph {
    pub fn new(output_node: PatchNode) -> Self {
        let output_id = output_node.id;
        let mut nodes = BTreeMap::new();
        nodes.insert(output_id, output_node);
        Self {
            output_node: output_id,
            nodes,
            edges: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        }
    }

    pub fn validate(&self, registry: &dyn NodeRegistry) -> Result<(), PatchError> {
        if !self.nodes.contains_key(&self.output_node) {
            return Err(PatchError::MissingOutputNode(self.output_node));
        }

        let mut specs: BTreeMap<PatchNodeId, &NodeSpec> = BTreeMap::new();
        for (&key, node) in &self.nodes {
            if key != node.id {
                return Err(PatchError::NodeIdMismatch {
                    key,
                    node_id: node.id,
                });
            }
            let spec = registry
                .lookup(&node.kind)
                .ok_or_else(|| PatchError::UnknownNodeKind {
                    node_id: node.id,
                    kind: node.kind.clone(),
                })?;
            validate_node_params(node, spec)?;
            specs.insert(node.id, spec);
        }

        let mut indegree: BTreeMap<PatchNodeId, usize> =
            self.nodes.keys().map(|&id| (id, 0)).collect();
        let mut adjacency: BTreeMap<PatchNodeId, Vec<PatchNodeId>> =
            self.nodes.keys().map(|&id| (id, Vec::new())).collect();

        for (&key, edge) in &self.edges {
            if key != edge.id {
                return Err(PatchError::EdgeIdMismatch {
                    key,
                    edge_id: edge.id,
                });
            }
            let from_spec = specs
                .get(&edge.from.node_id)
                .ok_or(PatchError::DanglingNode {
                    edge_id: edge.id,
                    node_id: edge.from.node_id,
                })?;
            let to_spec = specs
                .get(&edge.to.node_id)
                .ok_or(PatchError::DanglingNode {
                    edge_id: edge.id,
                    node_id: edge.to.node_id,
                })?;
            let from_port =
                from_spec
                    .find_port(&edge.from.port)
                    .ok_or_else(|| PatchError::UnknownPort {
                        edge_id: edge.id,
                        node_id: edge.from.node_id,
                        port: edge.from.port.clone(),
                    })?;
            if from_port.direction != PortDirection::Output {
                return Err(PatchError::InvalidPortDirection {
                    edge_id: edge.id,
                    node_id: edge.from.node_id,
                    port: edge.from.port.clone(),
                });
            }
            let to_port =
                to_spec
                    .find_port(&edge.to.port)
                    .ok_or_else(|| PatchError::UnknownPort {
                        edge_id: edge.id,
                        node_id: edge.to.node_id,
                        port: edge.to.port.clone(),
                    })?;
            if to_port.direction != PortDirection::Input {
                return Err(PatchError::InvalidPortDirection {
                    edge_id: edge.id,
                    node_id: edge.to.node_id,
                    port: edge.to.port.clone(),
                });
            }
            if from_port.kind != to_port.kind {
                return Err(PatchError::PortKindMismatch {
                    edge_id: edge.id,
                    from: from_port.kind,
                    to: to_port.kind,
                });
            }
            if let Some(neighbors) = adjacency.get_mut(&edge.from.node_id) {
                neighbors.push(edge.to.node_id);
            }
            if let Some(count) = indegree.get_mut(&edge.to.node_id) {
                *count += 1;
            }
        }

        let mut ready: BTreeSet<PatchNodeId> = indegree
            .iter()
            .filter_map(|(&id, &deg)| if deg == 0 { Some(id) } else { None })
            .collect();
        let mut visited = 0usize;

        while let Some(node_id) = ready.pop_first() {
            visited += 1;
            if let Some(neighbors) = adjacency.get(&node_id) {
                for &next in neighbors {
                    if let Some(deg) = indegree.get_mut(&next) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(next);
                        }
                    }
                }
            }
        }

        if visited != self.nodes.len() {
            return Err(PatchError::CycleDetected);
        }

        Ok(())
    }
}

fn validate_node_params(node: &PatchNode, spec: &NodeSpec) -> Result<(), PatchError> {
    for (key, param_spec) in &spec.params {
        if param_spec.is_required() && !node.params.contains_key(key) {
            return Err(PatchError::MissingRequiredParam {
                node_id: node.id,
                param: key.clone(),
            });
        }
    }

    for (key, value) in &node.params {
        let param_spec = spec
            .params
            .get(key)
            .ok_or_else(|| PatchError::UnknownParam {
                node_id: node.id,
                param: key.clone(),
            })?;
        match (param_spec, value) {
            (ParamSpec::Float { min, max, .. }, ParamValue::Float(v)) => {
                if v < min || v > max {
                    return Err(PatchError::ParamOutOfRange {
                        node_id: node.id,
                        param: key.clone(),
                    });
                }
            }
            (ParamSpec::Int { min, max, .. }, ParamValue::Int(v)) => {
                if v < min || v > max {
                    return Err(PatchError::ParamOutOfRange {
                        node_id: node.id,
                        param: key.clone(),
                    });
                }
            }
            (ParamSpec::Bool { .. }, ParamValue::Bool(_)) => {}
            (ParamSpec::Enum { variants, .. }, ParamValue::Enum(v)) => {
                if !variants.contains(v) {
                    return Err(PatchError::ParamOutOfRange {
                        node_id: node.id,
                        param: key.clone(),
                    });
                }
            }
            _ => {
                return Err(PatchError::ParamTypeMismatch {
                    node_id: node.id,
                    param: key.clone(),
                });
            }
        }
    }

    Ok(())
}
