use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_CHANNEL_INDEX: u16 = 256;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_ALLOWED_DRIFT_PPM: f64 = 500.0;
const MAX_ALLOWED_RATIO: f64 = 8.0;
const MIN_BRIDGE_BUFFER_FRAMES: u32 = 64;
const MAX_BRIDGE_BUFFER_FRAMES: u32 = 16_384;
const HOWL_DBFS_CEILING: f64 = -0.5;
const SAFE_LOOP_GAIN_DB: f64 = -3.0;
const MIN_ATTENUATION_DB: f64 = -60.0;
const MIN_HOLD_FRAMES: u64 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VirtualEndpointRole {
    ApplicationOutput,
    ApplicationInput,
    LoopbackBridge,
    HardwareMonitor,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VirtualCableEndpoint {
    pub endpoint_id: String,
    pub app_name: String,
    pub role: VirtualEndpointRole,
    pub channel_count: u16,
    pub sample_rate_hz: u32,
    pub clock_domain: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelMappingRule {
    pub rule_id: String,
    pub source_endpoint_id: String,
    pub target_endpoint_id: String,
    pub channel_pairs: BTreeMap<u16, u16>,
    pub trim_db: f64,
    pub invert_phase: bool,
    pub mute: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockBridgeMode {
    BitTransparent,
    SynchronousRatio,
    AsynchronousDriftCompensated,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClockBridgeSpec {
    pub source_rate_hz: u32,
    pub target_rate_hz: u32,
    pub source_domain: String,
    pub target_domain: String,
    pub drift_ppm: f64,
    pub base_buffer_frames: u32,
    pub safety_headroom_frames: u32,
    pub mode: ClockBridgeMode,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClockBridgePlan {
    pub resample_ratio: f64,
    pub mode: ClockBridgeMode,
    pub recommended_ring_frames: u32,
    pub added_latency_ms: f64,
    pub requires_asrc: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EchoGuardState {
    Armed,
    Attenuating,
    Tripped,
    Cooldown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EchoGuardThresholds {
    pub loop_gain_warn_db: f64,
    pub loop_gain_trip_db: f64,
    pub peak_trip_dbfs: f64,
    pub rms_warn_dbfs: f64,
    pub correlation_trip_threshold: f64,
    pub spectral_crest_trip_db: f64,
    pub attenuation_step_db: f64,
    pub release_step_db: f64,
    pub trip_hold_frames: u64,
    pub cooldown_frames: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EchoTelemetryFrame {
    pub frame_index: u64,
    pub sample_rate_hz: u32,
    pub frame_count: u32,
    pub estimated_loop_gain_db: f64,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub feedback_correlation: f64,
    pub spectral_crest_db: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakerAction {
    PassThrough,
    ApplyAttenuation,
    EmergencyMute,
    HoldMuted,
    GradualRestore,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EchoGuardDecision {
    pub state: EchoGuardState,
    pub action: BreakerAction,
    pub applied_attenuation_db: f64,
    pub trip_count: u32,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EchoGuardController {
    thresholds: EchoGuardThresholds,
    state: EchoGuardState,
    applied_attenuation_db: f64,
    hold_remaining_frames: u64,
    cooldown_remaining_frames: u64,
    trip_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopologyAuditReport {
    pub detected_cycles: Vec<Vec<String>>,
    pub disconnected_rule_ids: BTreeSet<String>,
    pub active_rule_ids: BTreeSet<String>,
    pub isolated_endpoints: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoopbackGuardSpec {
    pub endpoints: BTreeMap<String, VirtualCableEndpoint>,
    pub rules: Vec<ChannelMappingRule>,
    pub thresholds: EchoGuardThresholds,
    pub base_buffer_frames: u32,
    pub drift_ppm_overrides: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoopbackGuardEvaluation {
    pub topology: TopologyAuditReport,
    pub bridge_plans: BTreeMap<String, ClockBridgePlan>,
    pub warnings: Vec<String>,
    pub overall_safe: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoopbackSpecError {
    EmptyIdentifier(String),
    InvalidChannelCount {
        endpoint_id: String,
        channel_count: u16,
    },
    InvalidSampleRate {
        endpoint_id: String,
        sample_rate_hz: u32,
    },
    UnknownEndpoint {
        rule_id: String,
        endpoint_id: String,
    },
    EmptyChannelMapping {
        rule_id: String,
    },
    ChannelOutOfRange {
        rule_id: String,
        endpoint_id: String,
        channel: u16,
        limit: u16,
    },
    ChannelCollision {
        target_endpoint_id: String,
        target_channel: u16,
        existing_rule_id: String,
        incoming_rule_id: String,
    },
    InvalidGainValue {
        rule_id: String,
        trim_db: String,
    },
    InvalidClockBridge {
        reason: String,
    },
    InvalidThresholds {
        reason: String,
    },
    InvalidTelemetry {
        reason: String,
    },
}

impl fmt::Display for LoopbackSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(field) => {
                write!(f, "标识符字段不能为空：{field}")
            }
            Self::InvalidChannelCount {
                endpoint_id,
                channel_count,
            } => {
                write!(
                    f,
                    "端点 {endpoint_id} 的声道数无效：{channel_count}，允许范围为 1..={MAX_CHANNEL_INDEX}"
                )
            }
            Self::InvalidSampleRate {
                endpoint_id,
                sample_rate_hz,
            } => {
                write!(
                    f,
                    "端点 {endpoint_id} 的采样率无效：{sample_rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}"
                )
            }
            Self::UnknownEndpoint {
                rule_id,
                endpoint_id,
            } => {
                write!(f, "映射规则 {rule_id} 引用了未知端点：{endpoint_id}")
            }
            Self::EmptyChannelMapping { rule_id } => {
                write!(f, "映射规则 {rule_id} 未配置任何声道配对")
            }
            Self::ChannelOutOfRange {
                rule_id,
                endpoint_id,
                channel,
                limit,
            } => {
                write!(
                    f,
                    "映射规则 {rule_id} 在端点 {endpoint_id} 上的声道索引 {channel} 超出范围 0..{limit}"
                )
            }
            Self::ChannelCollision {
                target_endpoint_id,
                target_channel,
                existing_rule_id,
                incoming_rule_id,
            } => {
                write!(
                    f,
                    "目标端点 {target_endpoint_id} 的声道 {target_channel} 存在写入冲突：{existing_rule_id} 与 {incoming_rule_id}"
                )
            }
            Self::InvalidGainValue { rule_id, trim_db } => {
                write!(f, "映射规则 {rule_id} 的增益修剪值无效：{trim_db} dB")
            }
            Self::InvalidClockBridge { reason } => {
                write!(f, "采样率跨时钟桥接配置无效：{reason}")
            }
            Self::InvalidThresholds { reason } => {
                write!(f, "回声抑制熔断阈值无效：{reason}")
            }
            Self::InvalidTelemetry { reason } => {
                write!(f, "回声遥测帧数据无效：{reason}")
            }
        }
    }
}

impl std::error::Error for LoopbackSpecError {}

pub fn validate_endpoint(endpoint: &VirtualCableEndpoint) -> Result<(), LoopbackSpecError> {
    if endpoint.endpoint_id.trim().is_empty() {
        return Err(LoopbackSpecError::EmptyIdentifier(
            "endpoint_id".to_string(),
        ));
    }
    if endpoint.app_name.trim().is_empty() {
        return Err(LoopbackSpecError::EmptyIdentifier("app_name".to_string()));
    }
    if endpoint.clock_domain.trim().is_empty() {
        return Err(LoopbackSpecError::EmptyIdentifier(
            "clock_domain".to_string(),
        ));
    }
    if endpoint.channel_count == 0 || endpoint.channel_count > MAX_CHANNEL_INDEX {
        return Err(LoopbackSpecError::InvalidChannelCount {
            endpoint_id: endpoint.endpoint_id.clone(),
            channel_count: endpoint.channel_count,
        });
    }
    if endpoint.sample_rate_hz < MIN_SAMPLE_RATE_HZ || endpoint.sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(LoopbackSpecError::InvalidSampleRate {
            endpoint_id: endpoint.endpoint_id.clone(),
            sample_rate_hz: endpoint.sample_rate_hz,
        });
    }
    Ok(())
}

pub fn validate_channel_mappings(
    endpoints: &BTreeMap<String, VirtualCableEndpoint>,
    rules: &[ChannelMappingRule],
) -> Result<(), LoopbackSpecError> {
    let mut seen_rule_ids = BTreeSet::new();
    let mut claimed_targets: BTreeMap<(String, u16), String> = BTreeMap::new();

    for rule in rules {
        if rule.rule_id.trim().is_empty() {
            return Err(LoopbackSpecError::EmptyIdentifier("rule_id".to_string()));
        }
        if !seen_rule_ids.insert(rule.rule_id.clone()) {
            return Err(LoopbackSpecError::InvalidClockBridge {
                reason: format!("存在重复的映射规则标识：{}", rule.rule_id),
            });
        }
        if !rule.trim_db.is_finite() || rule.trim_db < MIN_ATTENUATION_DB || rule.trim_db > 24.0 {
            return Err(LoopbackSpecError::InvalidGainValue {
                rule_id: rule.rule_id.clone(),
                trim_db: format!("{:.2}", rule.trim_db),
            });
        }
        if rule.channel_pairs.is_empty() {
            return Err(LoopbackSpecError::EmptyChannelMapping {
                rule_id: rule.rule_id.clone(),
            });
        }

        let source = endpoints.get(&rule.source_endpoint_id).ok_or_else(|| {
            LoopbackSpecError::UnknownEndpoint {
                rule_id: rule.rule_id.clone(),
                endpoint_id: rule.source_endpoint_id.clone(),
            }
        })?;
        let target = endpoints.get(&rule.target_endpoint_id).ok_or_else(|| {
            LoopbackSpecError::UnknownEndpoint {
                rule_id: rule.rule_id.clone(),
                endpoint_id: rule.target_endpoint_id.clone(),
            }
        })?;

        for (&src_ch, &dst_ch) in &rule.channel_pairs {
            if src_ch >= source.channel_count {
                return Err(LoopbackSpecError::ChannelOutOfRange {
                    rule_id: rule.rule_id.clone(),
                    endpoint_id: source.endpoint_id.clone(),
                    channel: src_ch,
                    limit: source.channel_count,
                });
            }
            if dst_ch >= target.channel_count {
                return Err(LoopbackSpecError::ChannelOutOfRange {
                    rule_id: rule.rule_id.clone(),
                    endpoint_id: target.endpoint_id.clone(),
                    channel: dst_ch,
                    limit: target.channel_count,
                });
            }
            if !rule.mute {
                let key = (target.endpoint_id.clone(), dst_ch);
                if let Some(existing_rule_id) = claimed_targets.get(&key) {
                    return Err(LoopbackSpecError::ChannelCollision {
                        target_endpoint_id: target.endpoint_id.clone(),
                        target_channel: dst_ch,
                        existing_rule_id: existing_rule_id.clone(),
                        incoming_rule_id: rule.rule_id.clone(),
                    });
                }
                claimed_targets.insert(key, rule.rule_id.clone());
            }
        }
    }

    Ok(())
}

pub fn plan_clock_bridge(spec: &ClockBridgeSpec) -> Result<ClockBridgePlan, LoopbackSpecError> {
    if spec.source_rate_hz < MIN_SAMPLE_RATE_HZ || spec.source_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(LoopbackSpecError::InvalidClockBridge {
            reason: format!("源采样率 {} Hz 超出允许范围", spec.source_rate_hz),
        });
    }
    if spec.target_rate_hz < MIN_SAMPLE_RATE_HZ || spec.target_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(LoopbackSpecError::InvalidClockBridge {
            reason: format!("目标采样率 {} Hz 超出允许范围", spec.target_rate_hz),
        });
    }
    if spec.source_domain.trim().is_empty() || spec.target_domain.trim().is_empty() {
        return Err(LoopbackSpecError::InvalidClockBridge {
            reason: "时钟域名称不能为空".to_string(),
        });
    }
    if !spec.drift_ppm.is_finite() || spec.drift_ppm.abs() > MAX_ALLOWED_DRIFT_PPM {
        return Err(LoopbackSpecError::InvalidClockBridge {
            reason: format!(
                "时钟漂移 {:.2} ppm 超出安全上限 ±{MAX_ALLOWED_DRIFT_PPM:.1} ppm",
                spec.drift_ppm
            ),
        });
    }
    if spec.base_buffer_frames < MIN_BRIDGE_BUFFER_FRAMES
        || spec.base_buffer_frames > MAX_BRIDGE_BUFFER_FRAMES
    {
        return Err(LoopbackSpecError::InvalidClockBridge {
            reason: format!("基础缓冲区帧数 {} 超出允许范围", spec.base_buffer_frames),
        });
    }

    let ratio = f64::from(spec.target_rate_hz) / f64::from(spec.source_rate_hz);
    let normalized_ratio = if ratio >= 1.0 { ratio } else { 1.0 / ratio };
    if normalized_ratio > MAX_ALLOWED_RATIO {
        return Err(LoopbackSpecError::InvalidClockBridge {
            reason: format!("重采样倍率 {normalized_ratio:.2} 超过上限 {MAX_ALLOWED_RATIO:.1}"),
        });
    }

    let same_domain = spec.source_domain == spec.target_domain;
    let same_rate = spec.source_rate_hz == spec.target_rate_hz;
    let requires_asrc = !same_domain || spec.drift_ppm.abs() > 0.5;

    let effective_mode = if same_domain && same_rate && !requires_asrc {
        ClockBridgeMode::BitTransparent
    } else if same_domain && !requires_asrc {
        ClockBridgeMode::SynchronousRatio
    } else {
        ClockBridgeMode::AsynchronousDriftCompensated
    };

    let drift_margin = (f64::from(spec.base_buffer_frames) * spec.drift_ppm.abs() / 1_000_000.0
        * 4.0)
        .ceil() as u32;
    let raw_frames = spec
        .base_buffer_frames
        .saturating_mul(if requires_asrc { 3 } else { 2 })
        .saturating_add(spec.safety_headroom_frames)
        .saturating_add(drift_margin);
    let scaled_frames = (f64::from(raw_frames) * ratio.max(1.0)).ceil() as u32;
    let clamped_frames = scaled_frames.clamp(MIN_BRIDGE_BUFFER_FRAMES, MAX_BRIDGE_BUFFER_FRAMES);
    let added_latency_ms = f64::from(clamped_frames) / f64::from(spec.target_rate_hz) * 1_000.0;

    Ok(ClockBridgePlan {
        resample_ratio: ratio,
        mode: effective_mode,
        recommended_ring_frames: clamped_frames,
        added_latency_ms,
        requires_asrc,
    })
}

pub fn audit_and_break_loops(
    endpoints: &BTreeMap<String, VirtualCableEndpoint>,
    rules: &[ChannelMappingRule],
) -> TopologyAuditReport {
    let mut adjacency: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut connected_nodes = BTreeSet::new();

    for rule in rules {
        if rule.mute {
            continue;
        }
        adjacency
            .entry(rule.source_endpoint_id.clone())
            .or_default()
            .push((rule.target_endpoint_id.clone(), rule.rule_id.clone()));
        connected_nodes.insert(rule.source_endpoint_id.clone());
        connected_nodes.insert(rule.target_endpoint_id.clone());
    }

    for edges in adjacency.values_mut() {
        edges.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    }

    let mut color: BTreeMap<String, u8> = BTreeMap::new();
    let mut stack_nodes: Vec<String> = Vec::new();
    let mut detected_cycles: Vec<Vec<String>> = Vec::new();
    let mut disconnected_rule_ids = BTreeSet::new();

    let mut sorted_nodes: Vec<String> = endpoints.keys().cloned().collect();
    sorted_nodes.sort();

    for node in sorted_nodes {
        if color.get(&node).copied().unwrap_or(0) == 0 {
            dfs_break_cycles(
                &node,
                &adjacency,
                &mut color,
                &mut stack_nodes,
                &mut detected_cycles,
                &mut disconnected_rule_ids,
            );
        }
    }

    let mut active_rule_ids = BTreeSet::new();
    for rule in rules {
        if !rule.mute && !disconnected_rule_ids.contains(&rule.rule_id) {
            active_rule_ids.insert(rule.rule_id.clone());
        }
    }

    let mut isolated_endpoints = BTreeSet::new();
    for endpoint_id in endpoints.keys() {
        if !connected_nodes.contains(endpoint_id) {
            isolated_endpoints.insert(endpoint_id.clone());
        }
    }

    TopologyAuditReport {
        detected_cycles,
        disconnected_rule_ids,
        active_rule_ids,
        isolated_endpoints,
    }
}

fn dfs_break_cycles(
    node: &str,
    adjacency: &BTreeMap<String, Vec<(String, String)>>,
    color: &mut BTreeMap<String, u8>,
    stack_nodes: &mut Vec<String>,
    detected_cycles: &mut Vec<Vec<String>>,
    disconnected_rule_ids: &mut BTreeSet<String>,
) {
    color.insert(node.to_string(), 1);
    stack_nodes.push(node.to_string());

    if let Some(edges) = adjacency.get(node) {
        for (target, rule_id) in edges {
            if disconnected_rule_ids.contains(rule_id) {
                continue;
            }
            let target_color = color.get(target).copied().unwrap_or(0);
            if target_color == 1 {
                let start_idx = stack_nodes
                    .iter()
                    .position(|n| n == target)
                    .unwrap_or(stack_nodes.len());
                let mut cycle: Vec<String> = stack_nodes[start_idx..].to_vec();
                cycle.push(target.clone());
                detected_cycles.push(cycle);
                disconnected_rule_ids.insert(rule_id.clone());
            } else if target_color == 0 {
                dfs_break_cycles(
                    target,
                    adjacency,
                    color,
                    stack_nodes,
                    detected_cycles,
                    disconnected_rule_ids,
                );
            }
        }
    }

    stack_nodes.pop();
    color.insert(node.to_string(), 2);
}

impl EchoGuardController {
    pub fn new(thresholds: EchoGuardThresholds) -> Result<Self, LoopbackSpecError> {
        validate_thresholds(&thresholds)?;
        Ok(Self {
            thresholds,
            state: EchoGuardState::Armed,
            applied_attenuation_db: 0.0,
            hold_remaining_frames: 0,
            cooldown_remaining_frames: 0,
            trip_count: 0,
        })
    }

    pub fn current_state(&self) -> EchoGuardState {
        self.state
    }

    pub fn applied_attenuation_db(&self) -> f64 {
        self.applied_attenuation_db
    }

    pub fn trip_count(&self) -> u32 {
        self.trip_count
    }

    pub fn process_frame(
        &mut self,
        frame: &EchoTelemetryFrame,
    ) -> Result<EchoGuardDecision, LoopbackSpecError> {
        validate_telemetry(frame)?;
        let span = u64::from(frame.frame_count);

        let hard_trip = frame.estimated_loop_gain_db >= self.thresholds.loop_gain_trip_db
            || frame.peak_dbfs >= self.thresholds.peak_trip_dbfs
            || (frame.feedback_correlation >= self.thresholds.correlation_trip_threshold
                && frame.spectral_crest_db >= self.thresholds.spectral_crest_trip_db);

        let soft_warn = frame.estimated_loop_gain_db >= self.thresholds.loop_gain_warn_db
            || frame.rms_dbfs >= self.thresholds.rms_warn_dbfs;

        if hard_trip {
            let was_tripped = self.state == EchoGuardState::Tripped;
            self.state = EchoGuardState::Tripped;
            self.applied_attenuation_db = MIN_ATTENUATION_DB;
            self.hold_remaining_frames = self.thresholds.trip_hold_frames;
            self.cooldown_remaining_frames = self.thresholds.cooldown_frames;
            if !was_tripped {
                self.trip_count = self.trip_count.saturating_add(1);
            }
            return Ok(EchoGuardDecision {
                state: self.state,
                action: BreakerAction::EmergencyMute,
                applied_attenuation_db: self.applied_attenuation_db,
                trip_count: self.trip_count,
                reason: "检测到啸叫或正反馈超限，触发回声反馈紧急熔断".to_string(),
            });
        }

        match self.state {
            EchoGuardState::Tripped => {
                if self.hold_remaining_frames > span {
                    self.hold_remaining_frames -= span;
                    return Ok(EchoGuardDecision {
                        state: self.state,
                        action: BreakerAction::HoldMuted,
                        applied_attenuation_db: self.applied_attenuation_db,
                        trip_count: self.trip_count,
                        reason: "熔断保持期内维持静音保护".to_string(),
                    });
                }
                self.hold_remaining_frames = 0;
                self.state = EchoGuardState::Cooldown;
                Ok(EchoGuardDecision {
                    state: self.state,
                    action: BreakerAction::GradualRestore,
                    applied_attenuation_db: self.applied_attenuation_db,
                    trip_count: self.trip_count,
                    reason: "熔断保持期结束，进入冷却恢复阶段".to_string(),
                })
            }
            EchoGuardState::Cooldown => {
                if soft_warn {
                    self.state = EchoGuardState::Attenuating;
                    self.applied_attenuation_db = (self.applied_attenuation_db
                        - self.thresholds.attenuation_step_db)
                        .max(MIN_ATTENUATION_DB);
                    return Ok(EchoGuardDecision {
                        state: self.state,
                        action: BreakerAction::ApplyAttenuation,
                        applied_attenuation_db: self.applied_attenuation_db,
                        trip_count: self.trip_count,
                        reason: "冷却期内检测到回声风险回升，重新施加衰减".to_string(),
                    });
                }
                self.cooldown_remaining_frames =
                    self.cooldown_remaining_frames.saturating_sub(span);
                self.applied_attenuation_db =
                    (self.applied_attenuation_db + self.thresholds.release_step_db).min(0.0);
                if self.cooldown_remaining_frames == 0 && self.applied_attenuation_db >= -0.01 {
                    self.applied_attenuation_db = 0.0;
                    self.state = EchoGuardState::Armed;
                }
                Ok(EchoGuardDecision {
                    state: self.state,
                    action: BreakerAction::GradualRestore,
                    applied_attenuation_db: self.applied_attenuation_db,
                    trip_count: self.trip_count,
                    reason: "信号稳定，正在平滑恢复通路增益".to_string(),
                })
            }
            EchoGuardState::Attenuating => {
                if soft_warn {
                    self.applied_attenuation_db = (self.applied_attenuation_db
                        - self.thresholds.attenuation_step_db)
                        .max(MIN_ATTENUATION_DB);
                    return Ok(EchoGuardDecision {
                        state: self.state,
                        action: BreakerAction::ApplyAttenuation,
                        applied_attenuation_db: self.applied_attenuation_db,
                        trip_count: self.trip_count,
                        reason: "环路增益或响度持续偏高，继续递增衰减".to_string(),
                    });
                }
                self.applied_attenuation_db =
                    (self.applied_attenuation_db + self.thresholds.release_step_db).min(0.0);
                if self.applied_attenuation_db >= -0.01 {
                    self.applied_attenuation_db = 0.0;
                    self.state = EchoGuardState::Armed;
                }
                Ok(EchoGuardDecision {
                    state: self.state,
                    action: BreakerAction::GradualRestore,
                    applied_attenuation_db: self.applied_attenuation_db,
                    trip_count: self.trip_count,
                    reason: "风险解除，正在释放抑制衰减".to_string(),
                })
            }
            EchoGuardState::Armed => {
                if soft_warn {
                    self.state = EchoGuardState::Attenuating;
                    self.applied_attenuation_db = (self.applied_attenuation_db
                        - self.thresholds.attenuation_step_db)
                        .max(MIN_ATTENUATION_DB);
                    return Ok(EchoGuardDecision {
                        state: self.state,
                        action: BreakerAction::ApplyAttenuation,
                        applied_attenuation_db: self.applied_attenuation_db,
                        trip_count: self.trip_count,
                        reason: "触发预警门限，提前进入回声抑制衰减".to_string(),
                    });
                }
                Ok(EchoGuardDecision {
                    state: self.state,
                    action: BreakerAction::PassThrough,
                    applied_attenuation_db: 0.0,
                    trip_count: self.trip_count,
                    reason: "通路处于安全工作区间，正常直通".to_string(),
                })
            }
        }
    }
}

pub fn validate_thresholds(thresholds: &EchoGuardThresholds) -> Result<(), LoopbackSpecError> {
    if !thresholds.loop_gain_warn_db.is_finite() || !thresholds.loop_gain_trip_db.is_finite() {
        return Err(LoopbackSpecError::InvalidThresholds {
            reason: "环路增益门限必须为有限数值".to_string(),
        });
    }
    if thresholds.loop_gain_warn_db >= thresholds.loop_gain_trip_db {
        return Err(LoopbackSpecError::InvalidThresholds {
            reason: "预警增益门限必须严格低于熔断增益门限".to_string(),
        });
    }
    if thresholds.loop_gain_trip_db > HOWL_DBFS_CEILING {
        return Err(LoopbackSpecError::InvalidThresholds {
            reason: format!("熔断增益门限不应高于 {HOWL_DBFS_CEILING:.1} dB"),
        });
    }
    if !thresholds.peak_trip_dbfs.is_finite() || !thresholds.rms_warn_dbfs.is_finite() {
        return Err(LoopbackSpecError::InvalidThresholds {
            reason: "峰值与均方根门限必须为有限数值".to_string(),
        });
    }
    if thresholds.rms_warn_dbfs >= thresholds.peak_trip_dbfs {
        return Err(LoopbackSpecError::InvalidThresholds {
            reason: "均方根预警门限必须低于峰值熔断门限".to_string(),
        });
    }
    if !thresholds.correlation_trip_threshold.is_finite()
        || thresholds.correlation_trip_threshold <= 0.0
        || thresholds.correlation_trip_threshold > 1.0
    {
        return Err(LoopbackSpecError::InvalidThresholds {
            reason: "反馈相关性熔断阈值必须位于 (0, 1] 区间".to_string(),
        });
    }
    if !thresholds.spectral_crest_trip_db.is_finite() || thresholds.spectral_crest_trip_db <= 0.0 {
        return Err(LoopbackSpecError::InvalidThresholds {
            reason: "频谱峰值因子熔断阈值必须为正数".to_string(),
        });
    }
    if !thresholds.attenuation_step_db.is_finite()
        || thresholds.attenuation_step_db <= 0.0
        || !thresholds.release_step_db.is_finite()
        || thresholds.release_step_db <= 0.0
    {
        return Err(LoopbackSpecError::InvalidThresholds {
            reason: "衰减与恢复步长必须为正数".to_string(),
        });
    }
    if thresholds.trip_hold_frames < MIN_HOLD_FRAMES || thresholds.cooldown_frames < MIN_HOLD_FRAMES
    {
        return Err(LoopbackSpecError::InvalidThresholds {
            reason: format!("熔断保持帧数与冷却帧数均不得低于 {MIN_HOLD_FRAMES}"),
        });
    }
    Ok(())
}

fn validate_telemetry(frame: &EchoTelemetryFrame) -> Result<(), LoopbackSpecError> {
    if frame.sample_rate_hz < MIN_SAMPLE_RATE_HZ || frame.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(LoopbackSpecError::InvalidTelemetry {
            reason: format!("遥测采样率 {} Hz 超出允许范围", frame.sample_rate_hz),
        });
    }
    if frame.frame_count == 0 {
        return Err(LoopbackSpecError::InvalidTelemetry {
            reason: "遥测帧长度不能为零".to_string(),
        });
    }
    if !frame.estimated_loop_gain_db.is_finite()
        || !frame.peak_dbfs.is_finite()
        || !frame.rms_dbfs.is_finite()
        || !frame.feedback_correlation.is_finite()
        || !frame.spectral_crest_db.is_finite()
    {
        return Err(LoopbackSpecError::InvalidTelemetry {
            reason: "遥测指标包含非有限数值".to_string(),
        });
    }
    if frame.feedback_correlation < 0.0 || frame.feedback_correlation > 1.0 {
        return Err(LoopbackSpecError::InvalidTelemetry {
            reason: "反馈相关性必须位于 [0, 1] 区间".to_string(),
        });
    }
    Ok(())
}

pub fn evaluate_loopback_virtual_cable_guard(
    spec: &LoopbackGuardSpec,
) -> Result<LoopbackGuardEvaluation, LoopbackSpecError> {
    validate_thresholds(&spec.thresholds)?;
    for endpoint in spec.endpoints.values() {
        validate_endpoint(endpoint)?;
    }
    validate_channel_mappings(&spec.endpoints, &spec.rules)?;

    let topology = audit_and_break_loops(&spec.endpoints, &spec.rules);
    let mut bridge_plans = BTreeMap::new();
    let mut warnings = Vec::new();

    if !topology.detected_cycles.is_empty() {
        warnings.push(format!(
            "检测到 {} 条环回闭环路径，已自动断开 {} 条回边规则",
            topology.detected_cycles.len(),
            topology.disconnected_rule_ids.len()
        ));
    }
    if !topology.isolated_endpoints.is_empty() {
        warnings.push(format!(
            "存在 {} 个未接入有效路由的孤立端点",
            topology.isolated_endpoints.len()
        ));
    }

    for rule in &spec.rules {
        if rule.mute || topology.disconnected_rule_ids.contains(&rule.rule_id) {
            continue;
        }
        let source = spec
            .endpoints
            .get(&rule.source_endpoint_id)
            .ok_or_else(|| LoopbackSpecError::UnknownEndpoint {
                rule_id: rule.rule_id.clone(),
                endpoint_id: rule.source_endpoint_id.clone(),
            })?;
        let target = spec
            .endpoints
            .get(&rule.target_endpoint_id)
            .ok_or_else(|| LoopbackSpecError::UnknownEndpoint {
                rule_id: rule.rule_id.clone(),
                endpoint_id: rule.target_endpoint_id.clone(),
            })?;

        let drift_ppm = spec
            .drift_ppm_overrides
            .get(&rule.rule_id)
            .copied()
            .unwrap_or(0.0);
        let bridge_mode = if source.clock_domain != target.clock_domain {
            ClockBridgeMode::AsynchronousDriftCompensated
        } else if source.sample_rate_hz != target.sample_rate_hz {
            ClockBridgeMode::SynchronousRatio
        } else {
            ClockBridgeMode::BitTransparent
        };
        let plan = plan_clock_bridge(&ClockBridgeSpec {
            source_rate_hz: source.sample_rate_hz,
            target_rate_hz: target.sample_rate_hz,
            source_domain: source.clock_domain.clone(),
            target_domain: target.clock_domain.clone(),
            drift_ppm,
            base_buffer_frames: spec.base_buffer_frames,
            safety_headroom_frames: 64,
            mode: bridge_mode,
        })?;

        if rule.trim_db > SAFE_LOOP_GAIN_DB {
            warnings.push(format!(
                "映射规则 {} 的增益修剪 {:.2} dB 高于建议安全上限 {SAFE_LOOP_GAIN_DB:.1} dB",
                rule.rule_id, rule.trim_db
            ));
        }
        if rule.invert_phase {
            warnings.push(format!(
                "映射规则 {} 启用了反相输出，请注意多路混音抵消风险",
                rule.rule_id
            ));
        }
        if plan.mode == ClockBridgeMode::AsynchronousDriftCompensated {
            warnings.push(format!(
                "映射规则 {} 跨越不同时钟域，已启用异步重采样桥接（附加延迟 {:.2} ms）",
                rule.rule_id, plan.added_latency_ms
            ));
        }

        bridge_plans.insert(rule.rule_id.clone(), plan);
    }

    let overall_safe = topology.detected_cycles.is_empty();
    Ok(LoopbackGuardEvaluation {
        topology,
        bridge_plans,
        warnings,
        overall_safe,
    })
}

#[cfg(test)]
mod tests;
