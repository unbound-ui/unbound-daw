use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::hardware_redundancy_failover::error::RedundancyError;
use crate::hardware_redundancy_failover::failover_fsm::{
    FailoverAuditEvent, FailoverDecision, compare_primary_authority, pick_preferred_primary,
    push_audit_event, remaining_cooldown_ms, select_standby_candidate,
};
use crate::hardware_redundancy_failover::persistence::{
    decode_redundancy_json, encode_redundancy_json,
};
use crate::hardware_redundancy_failover::topology::{
    FailoverMode, FailoverReason, NodeHealthStatus, NodeHeartbeat, NodeRole, NodeRuntimeState,
    RedundancyConfig,
};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RedundancyWatchdog {
    config: RedundancyConfig,
    nodes: BTreeMap<String, NodeRuntimeState>,
    active_node_id: Option<String>,
    reference_sample_rate_hz: u32,
    reference_buffer_frames: u32,
    split_brain_fenced: bool,
    last_switch_ms: Option<u64>,
    next_audit_seq: u64,
    audit_log: Vec<FailoverAuditEvent>,
}

impl RedundancyWatchdog {
    pub fn new(config: RedundancyConfig) -> Result<Self, RedundancyError> {
        config.validate()?;
        let initial_primary = pick_preferred_primary(&config.nodes).cloned();
        let active_node_id = initial_primary.as_ref().map(|spec| spec.node_id.clone());
        let (reference_sample_rate_hz, reference_buffer_frames) = initial_primary
            .as_ref()
            .or_else(|| config.nodes.first())
            .map_or((48_000, 128), |spec| {
                (spec.sample_rate_hz, spec.buffer_frames)
            });

        let mut nodes = BTreeMap::new();
        for spec in &config.nodes {
            nodes.insert(
                spec.node_id.clone(),
                NodeRuntimeState::from_spec(spec.clone()),
            );
        }

        Ok(Self {
            config,
            nodes,
            active_node_id,
            reference_sample_rate_hz,
            reference_buffer_frames,
            split_brain_fenced: false,
            last_switch_ms: None,
            next_audit_seq: 1,
            audit_log: Vec::new(),
        })
    }

    pub fn config(&self) -> &RedundancyConfig {
        &self.config
    }

    pub fn active_node_id(&self) -> Option<&str> {
        self.active_node_id.as_deref()
    }

    pub fn is_split_brain_fenced(&self) -> bool {
        self.split_brain_fenced
    }

    pub fn audit_log(&self) -> &[FailoverAuditEvent] {
        &self.audit_log
    }

    pub fn node_state(&self, node_id: &str) -> Option<&NodeRuntimeState> {
        self.nodes.get(node_id)
    }

    pub fn nodes(&self) -> &BTreeMap<String, NodeRuntimeState> {
        &self.nodes
    }

    pub fn set_failover_mode(&mut self, mode: FailoverMode) {
        self.config.policy.failover_mode = mode;
    }

    pub fn ingest_heartbeat(&mut self, beat: NodeHeartbeat) -> Vec<FailoverDecision> {
        let mut decisions = Vec::new();
        let Some(existing_state) = self.nodes.get(&beat.node_id).cloned() else {
            decisions.push(FailoverDecision::CandidateRejected {
                node_id: beat.node_id,
                reason: "未知节点心跳，已忽略".to_string(),
            });
            return decisions;
        };

        let mut next_state = existing_state.clone();
        next_state.last_heartbeat_ms = Some(beat.timestamp_ms);
        next_state.last_sequence = beat.sequence;
        next_state.missed_beats = 0;
        next_state.last_xrun_count = beat.xrun_count;
        next_state.last_clock_drift_ppm = beat.clock_drift_ppm;
        next_state.last_cpu_load_permille = beat.cpu_load_permille;

        if next_state.health == NodeHealthStatus::Isolated {
            next_state.status_detail = "节点处于隔离状态，等待人工确认恢复".to_string();
            self.nodes.insert(beat.node_id.clone(), next_state);
            decisions.push(FailoverDecision::CandidateRejected {
                node_id: beat.node_id,
                reason: "节点已隔离，拒绝接管活动角色".to_string(),
            });
            return decisions;
        }

        let spec_mismatch = beat.sample_rate_hz != self.reference_sample_rate_hz
            || beat.buffer_frames != self.reference_buffer_frames;
        let xrun_exceeded = beat.xrun_count > self.config.policy.xrun_spike_limit;
        let drift_exceeded =
            beat.clock_drift_ppm.unsigned_abs() > u32::from(self.config.policy.max_clock_drift_ppm);

        let mut health_reason: Option<FailoverReason> = None;
        let target_health = if spec_mismatch {
            health_reason = Some(FailoverReason::AudioSpecMismatch);
            next_state.status_detail = format!(
                "音频参数不匹配：期望 {}Hz/{}帧，实际 {}Hz/{}帧",
                self.reference_sample_rate_hz,
                self.reference_buffer_frames,
                beat.sample_rate_hz,
                beat.buffer_frames
            );
            NodeHealthStatus::Degraded
        } else if xrun_exceeded {
            health_reason = Some(FailoverReason::XrunSpike);
            next_state.status_detail = format!(
                "欠载毛刺超限：{} > {}",
                beat.xrun_count, self.config.policy.xrun_spike_limit
            );
            NodeHealthStatus::Degraded
        } else if drift_exceeded {
            health_reason = Some(FailoverReason::ClockDriftExceeded);
            next_state.status_detail = format!(
                "时钟漂移超限：{}ppm > {}ppm",
                beat.clock_drift_ppm.unsigned_abs(),
                self.config.policy.max_clock_drift_ppm
            );
            NodeHealthStatus::Degraded
        } else {
            next_state.status_detail = "心跳正常".to_string();
            NodeHealthStatus::Healthy
        };

        let old_health = next_state.health;
        next_state.health = target_health;
        self.nodes.insert(beat.node_id.clone(), next_state);

        if old_health != target_health {
            let reason_text = self
                .nodes
                .get(&beat.node_id)
                .map_or_else(String::new, |s| s.status_detail.clone());
            decisions.push(FailoverDecision::NodeHealthChanged {
                node_id: beat.node_id.clone(),
                from: old_health,
                to: target_health,
                reason: reason_text,
            });
        }

        if spec_mismatch {
            decisions.push(FailoverDecision::CandidateRejected {
                node_id: beat.node_id.clone(),
                reason: "采样率或缓冲帧数不匹配，禁止晋升为活动节点".to_string(),
            });
        }

        if beat.reported_role == NodeRole::Primary && self.config.policy.fencing_enabled {
            let active_id_opt = self.active_node_id.clone();
            if let Some(active_id) = active_id_opt
                && active_id != beat.node_id
            {
                let active_state_opt = self.nodes.get(&active_id).cloned();
                let incoming_state_opt = self.nodes.get(&beat.node_id).cloned();
                if let (Some(active_state), Some(incoming_state)) =
                    (active_state_opt, incoming_state_opt)
                    && active_state.health != NodeHealthStatus::Offline
                    && active_state.health != NodeHealthStatus::Isolated
                {
                    let loser_id =
                        match compare_primary_authority(&incoming_state.spec, &active_state.spec) {
                            std::cmp::Ordering::Less => active_id.clone(),
                            std::cmp::Ordering::Greater | std::cmp::Ordering::Equal => {
                                beat.node_id.clone()
                            }
                        };
                    let winner_id = if loser_id == active_id {
                        beat.node_id.clone()
                    } else {
                        active_id.clone()
                    };

                    if let Some(loser_state) = self.nodes.get_mut(&loser_id) {
                        let prev = loser_state.health;
                        loser_state.health = NodeHealthStatus::Isolated;
                        loser_state.split_brain_flagged = true;
                        loser_state.status_detail =
                            format!("检测到双主冲突，已由节点 {winner_id} 胜出并隔离本节点");
                        if prev != NodeHealthStatus::Isolated {
                            decisions.push(FailoverDecision::NodeHealthChanged {
                                node_id: loser_id.clone(),
                                from: prev,
                                to: NodeHealthStatus::Isolated,
                                reason: "裂脑防护自动隔离".to_string(),
                            });
                        }
                    }

                    self.split_brain_fenced = true;
                    decisions.push(FailoverDecision::NodeFenced {
                        node_id: loser_id.clone(),
                        winner_node_id: winner_id.clone(),
                        reason: format!("检测到双主心跳冲突，按优先级与节点标识隔离 {loser_id}"),
                    });

                    if loser_id == active_id {
                        let event = push_audit_event(
                            &mut self.audit_log,
                            &mut self.next_audit_seq,
                            beat.timestamp_ms,
                            loser_id,
                            winner_id.clone(),
                            FailoverReason::SplitBrainFenced,
                            self.config.policy.heartbeat_interval_ms,
                        );
                        self.active_node_id = Some(winner_id);
                        self.last_switch_ms = Some(beat.timestamp_ms);
                        decisions.push(FailoverDecision::Promoted { event });
                    }
                    return decisions;
                }
            }
        }

        if let Some(reason) = health_reason
            && self.active_node_id.as_deref() == Some(beat.node_id.as_str())
        {
            self.evaluate_failover(&beat.node_id, reason, beat.timestamp_ms, &mut decisions);
        }

        decisions
    }

    pub fn poll_timeouts(&mut self, now_ms: u64) -> Vec<FailoverDecision> {
        let mut decisions = Vec::new();
        let interval = u64::from(self.config.policy.heartbeat_interval_ms);
        let threshold = u32::from(self.config.policy.missed_threshold);
        let node_ids: Vec<String> = self.nodes.keys().cloned().collect();
        let mut timed_out_active: Option<String> = None;

        for node_id in node_ids {
            let Some(state) = self.nodes.get_mut(&node_id) else {
                continue;
            };
            if matches!(
                state.health,
                NodeHealthStatus::Isolated | NodeHealthStatus::Offline
            ) {
                continue;
            }
            let Some(last_ts) = state.last_heartbeat_ms else {
                continue;
            };
            let elapsed = now_ms.saturating_sub(last_ts);
            let missed = u32::try_from(elapsed / interval).unwrap_or(u32::MAX);
            state.missed_beats = missed;

            if missed >= threshold {
                let prev = state.health;
                state.health = NodeHealthStatus::MissedHeartbeat;
                state.status_detail = format!("连续丢失 {missed} 次心跳，超过阈值 {threshold}");
                if prev != NodeHealthStatus::MissedHeartbeat {
                    decisions.push(FailoverDecision::NodeHealthChanged {
                        node_id: node_id.clone(),
                        from: prev,
                        to: NodeHealthStatus::MissedHeartbeat,
                        reason: state.status_detail.clone(),
                    });
                }
                if self.active_node_id.as_deref() == Some(node_id.as_str()) {
                    timed_out_active = Some(node_id);
                }
            }
        }

        if let Some(active_id) = timed_out_active {
            self.evaluate_failover(
                &active_id,
                FailoverReason::HeartbeatTimeout,
                now_ms,
                &mut decisions,
            );
        }

        decisions
    }

    pub fn trigger_manual_failover(
        &mut self,
        target_node_id: &str,
        now_ms: u64,
    ) -> Result<FailoverAuditEvent, RedundancyError> {
        let target_state = self
            .nodes
            .get(target_node_id)
            .ok_or_else(|| RedundancyError::NodeNotFound {
                node_id: target_node_id.to_string(),
            })?
            .clone();

        if self.active_node_id.as_deref() == Some(target_node_id) {
            return Err(RedundancyError::AlreadyActive {
                node_id: target_node_id.to_string(),
            });
        }
        if self.config.policy.failover_mode == FailoverMode::LockedOnPrimary {
            return Err(RedundancyError::LockedOnPrimary {
                target_node_id: target_node_id.to_string(),
            });
        }
        if !target_state.spec.role.can_become_active()
            || !target_state.health.is_promotable()
            || target_state.split_brain_flagged
        {
            return Err(RedundancyError::NodeNotEligible {
                node_id: target_node_id.to_string(),
                status: target_state.health.label_zh().to_string(),
            });
        }
        if target_state.spec.sample_rate_hz != self.reference_sample_rate_hz
            || target_state.spec.buffer_frames != self.reference_buffer_frames
        {
            return Err(RedundancyError::AudioSpecMismatch {
                node_id: target_node_id.to_string(),
                expected_rate_hz: self.reference_sample_rate_hz,
                expected_frames: self.reference_buffer_frames,
                actual_rate_hz: target_state.spec.sample_rate_hz,
                actual_frames: target_state.spec.buffer_frames,
            });
        }

        let remaining =
            remaining_cooldown_ms(self.last_switch_ms, now_ms, self.config.policy.cooldown_ms);
        if remaining > 0 {
            return Err(RedundancyError::CooldownActive {
                remaining_ms: remaining,
            });
        }

        let from_node = self.active_node_id.clone().unwrap_or_default();
        self.active_node_id = Some(target_node_id.to_string());
        self.last_switch_ms = Some(now_ms);
        let event = push_audit_event(
            &mut self.audit_log,
            &mut self.next_audit_seq,
            now_ms,
            from_node,
            target_node_id.to_string(),
            FailoverReason::ManualSwitch,
            self.config.policy.heartbeat_interval_ms,
        );
        Ok(event)
    }

    pub fn acknowledge_recovery(
        &mut self,
        node_id: &str,
        now_ms: u64,
    ) -> Result<(), RedundancyError> {
        let state = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| RedundancyError::NodeNotFound {
                node_id: node_id.to_string(),
            })?;
        state.health = NodeHealthStatus::Healthy;
        state.missed_beats = 0;
        state.split_brain_flagged = false;
        state.last_heartbeat_ms = Some(now_ms);
        state.status_detail = "已人工确认恢复健康".to_string();

        self.split_brain_fenced = self.nodes.values().any(|item| item.split_brain_flagged);
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, RedundancyError> {
        encode_redundancy_json(self)
    }

    pub fn from_extra_field_json(raw: &str) -> Result<Self, RedundancyError> {
        decode_redundancy_json(raw)
    }

    fn evaluate_failover(
        &mut self,
        from_node: &str,
        reason: FailoverReason,
        now_ms: u64,
        decisions: &mut Vec<FailoverDecision>,
    ) {
        match self.config.policy.failover_mode {
            FailoverMode::LockedOnPrimary => {
                decisions.push(FailoverDecision::PrimaryLockedSuppressed {
                    node_id: from_node.to_string(),
                    reason,
                });
                return;
            }
            FailoverMode::ManualConfirm => {
                if let Some(target_id) = select_standby_candidate(
                    &self.nodes,
                    from_node,
                    self.reference_sample_rate_hz,
                    self.reference_buffer_frames,
                ) {
                    decisions.push(FailoverDecision::ManualConfirmRequired {
                        from_node: from_node.to_string(),
                        target_node: target_id,
                        reason,
                    });
                } else {
                    decisions.push(FailoverDecision::NoStandbyAvailable {
                        from_node: from_node.to_string(),
                        reason,
                    });
                }
                return;
            }
            FailoverMode::Automatic => {}
        }

        let remaining =
            remaining_cooldown_ms(self.last_switch_ms, now_ms, self.config.policy.cooldown_ms);
        if remaining > 0 {
            decisions.push(FailoverDecision::CooldownSuppressed {
                node_id: from_node.to_string(),
                remaining_ms: remaining,
                reason,
            });
            return;
        }

        let Some(target_id) = select_standby_candidate(
            &self.nodes,
            from_node,
            self.reference_sample_rate_hz,
            self.reference_buffer_frames,
        ) else {
            decisions.push(FailoverDecision::NoStandbyAvailable {
                from_node: from_node.to_string(),
                reason,
            });
            return;
        };

        self.active_node_id = Some(target_id.clone());
        self.last_switch_ms = Some(now_ms);
        let event = push_audit_event(
            &mut self.audit_log,
            &mut self.next_audit_seq,
            now_ms,
            from_node.to_string(),
            target_id,
            reason,
            self.config.policy.heartbeat_interval_ms,
        );
        decisions.push(FailoverDecision::Promoted { event });
    }
}
