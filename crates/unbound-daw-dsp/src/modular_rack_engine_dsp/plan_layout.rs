use thiserror::Error;

pub const MAX_MACROS: usize = 8;
pub const MAX_PORTS_PER_NODE: usize = 4;
pub const MAX_PARAMS_PER_NODE: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalDomain {
    Audio,
    PitchVOct,
    Gate,
    Trigger,
    CvBipolar,
    CvUnipolar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModularNodeKind {
    Vco,
    Vcf,
    Adsr,
    Lfo,
    Vca,
    SampleAndHold,
    Mixer,
    DelayOneSample,
    OutputSink,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledNodeSpec {
    pub node_id: u32,
    pub kind: ModularNodeKind,
    pub base_params: [f32; MAX_PARAMS_PER_NODE],
    pub input_domains: [SignalDomain; MAX_PORTS_PER_NODE],
    pub output_domains: [SignalDomain; MAX_PORTS_PER_NODE],
}

impl CompiledNodeSpec {
    pub fn new(
        node_id: u32,
        kind: ModularNodeKind,
        base_params: [f32; MAX_PARAMS_PER_NODE],
    ) -> Self {
        Self {
            node_id,
            kind,
            base_params,
            input_domains: [SignalDomain::Audio; MAX_PORTS_PER_NODE],
            output_domains: [SignalDomain::Audio; MAX_PORTS_PER_NODE],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledCableEdge {
    pub cable_id: u32,
    pub src_node_idx: usize,
    pub src_port: usize,
    pub dst_node_idx: usize,
    pub dst_port: usize,
    pub gain: f32,
    pub feedback_delay_edge: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroCurve {
    Linear,
    Exponential,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MacroBindingSpec {
    pub macro_index: usize,
    pub target_node_idx: usize,
    pub target_param_idx: usize,
    pub min_val: f32,
    pub max_val: f32,
    pub curve: MacroCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionSegmentKind {
    AcyclicDag,
    FeedbackDomain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionSegment {
    pub kind: ExecutionSegmentKind,
    pub node_indices: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoftLimiterConfig {
    pub threshold: f32,
    pub drive: f32,
    pub enabled: bool,
}

impl Default for SoftLimiterConfig {
    fn default() -> Self {
        Self {
            threshold: 0.98,
            drive: 1.0,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledPlanLayout {
    pub sample_rate_hz: f32,
    pub nodes: Vec<CompiledNodeSpec>,
    pub edges: Vec<CompiledCableEdge>,
    pub macro_bindings: Vec<MacroBindingSpec>,
    pub segments: Vec<ExecutionSegment>,
    pub master_limiter: SoftLimiterConfig,
    pub feedback_limiter: SoftLimiterConfig,
    pub macro_smoothing_tau_ms: f32,
    pub telemetry_ports: Vec<(usize, usize)>,
}

impl CompiledPlanLayout {
    pub fn validate(&self) -> Result<(), PlanValidationError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz < 1.0 {
            return Err(PlanValidationError::InvalidSampleRate);
        }
        let node_count = self.nodes.len();
        for edge in &self.edges {
            if edge.src_node_idx >= node_count || edge.dst_node_idx >= node_count {
                return Err(PlanValidationError::EdgeNodeOutOfBounds {
                    cable_id: edge.cable_id,
                });
            }
            if edge.src_port >= MAX_PORTS_PER_NODE || edge.dst_port >= MAX_PORTS_PER_NODE {
                return Err(PlanValidationError::EdgePortOutOfBounds {
                    cable_id: edge.cable_id,
                });
            }
        }
        for binding in &self.macro_bindings {
            if binding.macro_index >= MAX_MACROS {
                return Err(PlanValidationError::MacroIndexOutOfBounds {
                    macro_index: binding.macro_index,
                });
            }
            if binding.target_node_idx >= node_count {
                return Err(PlanValidationError::MacroTargetNodeOutOfBounds {
                    node_idx: binding.target_node_idx,
                });
            }
            if binding.target_param_idx >= MAX_PARAMS_PER_NODE {
                return Err(PlanValidationError::MacroTargetParamOutOfBounds {
                    param_idx: binding.target_param_idx,
                });
            }
        }
        for seg in &self.segments {
            for &node_idx in &seg.node_indices {
                if node_idx >= node_count {
                    return Err(PlanValidationError::SegmentNodeOutOfBounds { node_idx });
                }
            }
        }
        for &(node_idx, port_idx) in &self.telemetry_ports {
            if node_idx >= node_count || port_idx >= MAX_PORTS_PER_NODE {
                return Err(PlanValidationError::TelemetryPortOutOfBounds { node_idx, port_idx });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum PlanValidationError {
    #[error("invalid sample rate")]
    InvalidSampleRate,
    #[error("edge node index out of bounds for cable {cable_id}")]
    EdgeNodeOutOfBounds { cable_id: u32 },
    #[error("edge port index out of bounds for cable {cable_id}")]
    EdgePortOutOfBounds { cable_id: u32 },
    #[error("macro index {macro_index} out of bounds")]
    MacroIndexOutOfBounds { macro_index: usize },
    #[error("macro target node index {node_idx} out of bounds")]
    MacroTargetNodeOutOfBounds { node_idx: usize },
    #[error("macro target param index {param_idx} out of bounds")]
    MacroTargetParamOutOfBounds { param_idx: usize },
    #[error("segment node index {node_idx} out of bounds")]
    SegmentNodeOutOfBounds { node_idx: usize },
    #[error("telemetry port ({node_idx}, {port_idx}) out of bounds")]
    TelemetryPortOutOfBounds { node_idx: usize, port_idx: usize },
}
